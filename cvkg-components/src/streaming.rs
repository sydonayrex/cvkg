//! Robust SSE streaming client for agent backends.
//!
//! Replaces hand-rolled `TcpStream` + string-parsing clients with a reusable
//! SDK: auth headers, bounded reconnect with backoff, structured JSON events,
//! cooperative cancellation, a typed error taxonomy, and channel backpressure.
//!
//! # Scope
//!
//! HTTP (plaintext) only; TLS termination is an app-layer concern. The URL is
//! parsed as `http://host[:port]/path`. JSON event payloads follow common
//! agent-backend conventions (`delta`/`content`/`text` for text, `tool_call`
//! for tool invocations); unrecognised payloads pass through as
//! [`StreamEvent::Unknown`] rather than being dropped.
//!
//! # Example
//!
//! ```no_run
//! use cvkg_components::streaming::{StreamConfig, Auth, ReconnectPolicy, stream};
//! use std::time::{Duration, Instant};
//!
//! let cfg = StreamConfig {
//!     url: "http://127.0.0.1:11434/v1/stream".to_string(),
//!     auth: Some(Auth::Bearer("token".to_string())),
//!     reconnect: ReconnectPolicy { max_attempts: 3, base_delay: Duration::from_millis(100), cap: Duration::from_secs(2) },
//!     request_timeout: Duration::from_secs(10),
//! };
//! let (rx, handle) = stream(cfg, r#"{"prompt":"hi"}"#);
//! // Consume events until StreamEvent::Done or Error, then optionally:
//! // handle.cancel();
//! ```

use serde_json::Value;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// Authentication for backend requests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Auth {
    /// `Authorization: Bearer <token>` header.
    Bearer(String),
}

impl Auth {
    fn apply(&self, req: &mut String) {
        match self {
            Auth::Bearer(t) => {
                req.push_str(&format!("Authorization: Bearer {}\r\n", t));
            }
        }
    }
}

/// Reconnect behaviour when the connection drops mid-stream.
#[derive(Debug, Clone, Copy)]
pub struct ReconnectPolicy {
    /// Total connection attempts allowed (1 = no retry).
    pub max_attempts: usize,
    /// Base delay before the first retry.
    pub base_delay: Duration,
    /// Upper bound for exponential growth.
    pub cap: Duration,
}

impl Default for ReconnectPolicy {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            base_delay: Duration::from_millis(200),
            cap: Duration::from_secs(4),
        }
    }
}

impl ReconnectPolicy {
    fn delay_for(&self, attempt: usize) -> Duration {
        let factor = 2u32.pow(u32::try_from(attempt.saturating_sub(1).min(16)).unwrap_or(16));
        let d = self.base_delay.saturating_mul(factor);
        d.min(self.cap)
    }
}

/// Typed errors for the streaming pipeline.
#[derive(Debug, thiserror::Error)]
pub enum StreamError {
    /// Connection/read/write failures.
    #[error("transport: {0}")]
    Transport(#[source] std::io::Error),
    /// Malformed SSE framing or header block.
    #[error("protocol: {0}")]
    Protocol(String),
    /// Non-2xx HTTP response from the server.
    #[error("server error {code}: {message}")]
    Server { code: u16, message: String },
    /// User cancelled the stream.
    #[error("stream cancelled")]
    Cancelled,
    /// All reconnect attempts were exhausted.
    #[error("reconnect exhausted after {attempts} attempts")]
    RetryExhausted { attempts: usize },
}

impl Clone for StreamError {
    fn clone(&self) -> Self {
        match self {
            StreamError::Transport(e) => {
                StreamError::Transport(std::io::Error::new(e.kind(), e.to_string()))
            }
            StreamError::Protocol(m) => StreamError::Protocol(m.clone()),
            StreamError::Server { code, message } => StreamError::Server {
                code: *code,
                message: message.clone(),
            },
            StreamError::Cancelled => StreamError::Cancelled,
            StreamError::RetryExhausted { attempts } => StreamError::RetryExhausted {
                attempts: *attempts,
            },
        }
    }
}

impl PartialEq for StreamError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (StreamError::Transport(a), StreamError::Transport(b)) => a.kind() == b.kind(),
            (StreamError::Protocol(a), StreamError::Protocol(b)) => a == b,
            (
                StreamError::Server {
                    code: c1,
                    message: m1,
                },
                StreamError::Server {
                    code: c2,
                    message: m2,
                },
            ) => c1 == c2 && m1 == m2,
            (StreamError::Cancelled, StreamError::Cancelled) => true,
            (
                StreamError::RetryExhausted { attempts: a },
                StreamError::RetryExhausted { attempts: b },
            ) => a == b,
            _ => false,
        }
    }
}

/// Structured events emitted by [`stream`].
#[derive(Debug, Clone, PartialEq)]
pub enum StreamEvent {
    /// Incremental text fragment.
    Delta { text: String },
    /// Tool invocation reported by the backend.
    ToolCall {
        id: String,
        name: String,
        args: Value,
    },
    /// End of stream (e.g. `[DONE]`).
    Done,
    /// Terminal error; the stream ends after this.
    Error(StreamError),
    /// Unrecognised payload, passed through verbatim.
    Unknown { event: Option<String>, data: String },
}

/// Handle for a running stream: cancel cooperatively, observe drops.
#[derive(Debug, Clone)]
pub struct StreamHandle {
    cancel: Arc<AtomicBool>,
    dropped: Arc<AtomicUsize>,
}

impl StreamHandle {
    /// Request cancellation. The reader thread aborts at its next event
    /// boundary and emits [`StreamEvent::Error`] with [`StreamError::Cancelled`].
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }

    /// Number of events dropped because the bounded channel was full.
    pub fn dropped_events(&self) -> usize {
        self.dropped.load(Ordering::SeqCst)
    }

    /// Construct a standalone handle for cooperative cancellation tests and
    /// app-layer streams that manage their own reader thread.
    pub fn new_for_test() -> Self {
        Self {
            cancel: Arc::new(AtomicBool::new(false)),
            dropped: Arc::new(AtomicUsize::new(0)),
        }
    }
}

/// Consume a [`StreamEvent`] receiver into a [`crate::token_stream::TokenStream`]
/// and [`crate::agent_run::RunEventReducer`] until done, error, channel close,
/// or cooperative cancellation.
///
/// Checking `StreamHandle::is_cancelled()` between events lets a UI cancel
/// button stop delivery deterministically at an event boundary (no thread
/// kill), and marks the reducer cancelled so downstream views reflect it.
pub fn pump_stream(
    rx: mpsc::Receiver<StreamEvent>,
    tokens: &crate::token_stream::TokenStream,
    reducer: &mut crate::agent_run::RunEventReducer,
) {
    for event in rx {
        if tokens.is_cancelled() {
            reducer.mark_cancelled();
            tokens.finish();
            break;
        }
        if let StreamEvent::Delta { text } = &event {
            tokens.push_token(text);
        }
        reducer.apply(&event);
        if matches!(event, StreamEvent::Done | StreamEvent::Error(_)) {
            tokens.finish();
            break;
        }
    }
}

/// Client configuration for [`stream`].
#[derive(Debug, Clone)]
pub struct StreamConfig {
    /// `http://host[:port]/path` endpoint.
    pub url: String,
    /// Optional auth header.
    pub auth: Option<Auth>,
    /// Reconnect behaviour on transport failure.
    pub reconnect: ReconnectPolicy,
    /// Per-connection read/write timeout.
    pub request_timeout: Duration,
}

/// Parsed endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Endpoint {
    host: String,
    port: u16,
    path: String,
}

/// Parse `http://host[:port]/path`. Returns `None` for non-HTTP schemes or
/// malformed URLs (which surface as [`StreamError::Protocol`]).
fn parse_endpoint(url: &str) -> Option<Endpoint> {
    let rest = url.strip_prefix("http://")?;
    let (authority, path) = match rest.find('/') {
        Some(i) => rest.split_at(i),
        None => (rest, "/"),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse().ok()?),
        None => (authority.to_string(), 80),
    };
    Some(Endpoint {
        host,
        port,
        path: path.to_string(),
    })
}

/// Stream `body` (JSON request payload) from the configured endpoint.
///
/// Returns a receiver of [`StreamEvent`]s and a [`StreamHandle`]. The reader
/// runs on a dedicated thread; the channel is bounded (256) and events are
/// dropped (counted on the handle) when the consumer falls behind.
///
/// ```no_run
/// use cvkg_components::streaming::{StreamConfig, stream};
/// let (rx, handle) = stream(
///     StreamConfig {
///         url: "http://127.0.0.1:9999/v1/stream".to_string(),
///         auth: None,
///         reconnect: Default::default(),
///         request_timeout: std::time::Duration::from_secs(5),
///     },
///     "{}",
/// );
/// let _ = handle;
/// let _ = rx.recv();
/// ```
pub fn stream(config: StreamConfig, body: &str) -> (mpsc::Receiver<StreamEvent>, StreamHandle) {
    let body = body.to_string();
    let (tx, rx) = mpsc::sync_channel(256);
    let cancel = Arc::new(AtomicBool::new(false));
    let dropped = Arc::new(AtomicUsize::new(0));
    let handle = StreamHandle {
        cancel: cancel.clone(),
        dropped: dropped.clone(),
    };

    std::thread::spawn(move || {
        let endpoint = match parse_endpoint(&config.url) {
            Some(e) => e,
            None => {
                let _ = tx.send(StreamEvent::Error(StreamError::Protocol(
                    "url is not http://host[:port]/path".to_string(),
                )));
                return;
            }
        };

        let mut last_event_id: Option<String> = None;
        let mut attempt = 0usize;

        loop {
            attempt += 1;
            if cancel.load(Ordering::SeqCst) {
                let _ = tx.send(StreamEvent::Error(StreamError::Cancelled));
                return;
            }

            let resume = last_event_id.clone();
            let outcome = connect_and_read(
                &endpoint,
                &config,
                &body,
                resume.as_deref(),
                &cancel,
                &tx,
                &dropped,
                &mut last_event_id,
            );

            match outcome {
                ReadOutcome::Completed => return,
                ReadOutcome::Cancelled => {
                    let _ = tx.send(StreamEvent::Error(StreamError::Cancelled));
                    return;
                }
                ReadOutcome::Transport(_err) => {
                    if attempt >= config.reconnect.max_attempts {
                        let _ = tx.send(StreamEvent::Error(StreamError::RetryExhausted {
                            attempts: attempt,
                        }));
                        return;
                    }
                    std::thread::sleep(config.reconnect.delay_for(attempt));
                }
                ReadOutcome::Fatal(err) => {
                    let _ = tx.send(StreamEvent::Error(err));
                    return;
                }
            }
        }
    });

    (rx, handle)
}

/// What happened during one connection attempt.
enum ReadOutcome {
    /// Stream finished normally (Done/Error already sent).
    Completed,
    /// User cancelled.
    Cancelled,
    /// Transport failure — retryable.
    Transport(std::io::Error),
    /// Protocol/server failure — not retryable.
    Fatal(StreamError),
}

/// One connection attempt: send request, parse SSE until Done/cancel/failure.
#[allow(clippy::too_many_arguments)]
fn connect_and_read(
    endpoint: &Endpoint,
    config: &StreamConfig,
    body: &str,
    last_event_id: Option<&str>,
    cancel: &AtomicBool,
    tx: &mpsc::SyncSender<StreamEvent>,
    dropped: &AtomicUsize,
    last_event_id_out: &mut Option<String>,
) -> ReadOutcome {
    let addrs = format!("{}:{}", endpoint.host, endpoint.port);
    let stream = match addrs.to_socket_addrs() {
        Ok(mut iter) => match iter.next() {
            Some(addr) => TcpStream::connect(addr),
            None => {
                return ReadOutcome::Fatal(StreamError::Protocol(
                    "host did not resolve".to_string(),
                ));
            }
        },
        Err(e) => return ReadOutcome::Transport(e),
    };
    let mut stream = match stream {
        Ok(s) => s,
        Err(e) => return ReadOutcome::Transport(e),
    };
    // Short poll interval keeps cancellation responsive; the overall
    // request budget is tracked via `started` elapsed time below.
    if stream
        .set_read_timeout(Some(Duration::from_millis(50)))
        .is_err()
    {
        return ReadOutcome::Transport(std::io::Error::other("failed to set read timeout"));
    }

    let mut req = format!(
        "POST {} HTTP/1.1\r\nHost: {}:{}\r\nContent-Type: application/json\r\nAccept: text/event-stream\r\nConnection: close\r\nContent-Length: {}\r\n",
        endpoint.path,
        endpoint.host,
        endpoint.port,
        body.len()
    );
    if let Some(auth) = &config.auth {
        auth.apply(&mut req);
    }
    if let Some(id) = last_event_id {
        req.push_str(&format!("Last-Event-ID: {}\r\n", id));
    }
    req.push_str("\r\n");
    req.push_str(body);

    if stream.write_all(req.as_bytes()).is_err() {
        return ReadOutcome::Transport(std::io::Error::new(
            std::io::ErrorKind::BrokenPipe,
            "failed to write request",
        ));
    }

    // Status line. Poll-based reads keep cancellation responsive.
    let mut buf = Vec::new();
    let mut byte = [0u8; 1];
    let mut started = Instant::now();
    loop {
        if cancel.load(Ordering::SeqCst) {
            return ReadOutcome::Cancelled;
        }
        match stream.read(&mut byte) {
            Ok(0) => {
                return ReadOutcome::Transport(std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "connection closed before headers",
                ));
            }
            Ok(_) => {
                buf.push(byte[0]);
                if buf.len() >= 4 && buf.ends_with(b"\r\n\r\n") {
                    break;
                }
                if buf.len() > 64 * 1024 {
                    return ReadOutcome::Fatal(StreamError::Protocol(
                        "response headers too large".to_string(),
                    ));
                }
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if started.elapsed() >= config.request_timeout {
                    return ReadOutcome::Transport(std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        "read timeout",
                    ));
                }
                // Loop top re-checks cancellation on the next poll.
            }
            Err(e) => return ReadOutcome::Transport(e),
        }
    }

    let headers = String::from_utf8_lossy(&buf).to_string();
    let mut lines = headers.lines();
    let status_line = lines.next().unwrap_or("");
    let status_code: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    if !(200..300).contains(&status_code) {
        // Drain a small body for the message (best-effort).
        let mut peek = [0u8; 512];
        let _ = stream.read(&mut peek);
        let msg = String::from_utf8_lossy(&peek).trim().to_string();
        return ReadOutcome::Fatal(StreamError::Server {
            code: status_code,
            message: if msg.is_empty() {
                format!("HTTP {}", status_code)
            } else {
                msg
            },
        });
    }

    // SSE parse over the remainder + stream.
    let mut event_name: Option<String> = None;
    let mut data = String::new();
    let mut chunk = [0u8; 4096];
    let mut text_acc: Vec<u8> = Vec::new();

    // Copy any body bytes already read inside the header buffer.
    // (Header parse consumed up to \r\n\r\n; remaining bytes were appended to buf.)
    // We re-derive them below by tracking header end offset.
    let header_end = buf
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|p| p + 4)
        .unwrap_or(buf.len());
    text_acc.extend_from_slice(&buf[header_end.min(buf.len())..]);

    loop {
        if cancel.load(Ordering::SeqCst) {
            return ReadOutcome::Cancelled;
        }
        match stream.read(&mut chunk) {
            Ok(0) => break, // EOF: finish current event, then Done.
            Ok(n) => {
                text_acc.extend_from_slice(&chunk[..n]);
                started = Instant::now();
                // Process complete lines.
                let mut consumed = 0usize;
                while let Some(nl) = find_newline(&text_acc[consumed..]) {
                    let line = String::from_utf8_lossy(&text_acc[consumed..consumed + nl])
                        .trim_end_matches('\r')
                        .to_string();
                    consumed += nl + 1;
                    if line.is_empty() {
                        // Event boundary.
                        if !data.is_empty() {
                            let evt = classify(event_name.take(), &data, dropped, tx);
                            if matches!(evt, StreamEvent::Error(_)) {
                                return ReadOutcome::Completed;
                            }
                            data.clear();
                            event_name = None;
                        }
                    } else if let Some(rest) = line.strip_prefix("data:") {
                        let trimmed = rest.strip_prefix(' ').unwrap_or(rest);
                        if !data.is_empty() {
                            data.push('\n');
                        }
                        data.push_str(trimmed);
                    } else if let Some(rest) = line.strip_prefix("event:") {
                        event_name = Some(rest.trim().to_string());
                    } else if let Some(rest) = line.strip_prefix("id:") {
                        *last_event_id_out = Some(rest.trim().to_string());
                    }
                    // Comments (":" prefix) and unknown fields ignored.
                }
                text_acc.drain(..consumed);
            }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if started.elapsed() >= config.request_timeout {
                    return ReadOutcome::Transport(std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        "read timeout",
                    ));
                }
                // Loop top re-checks cancellation on the next poll.
            }
            Err(e) => return ReadOutcome::Transport(e),
        }
    }

    // Final event if data remains.
    if !data.is_empty() {
        let evt = classify(event_name.take(), &data, dropped, tx);
        if matches!(evt, StreamEvent::Error(_)) {
            return ReadOutcome::Completed;
        }
    }
    ReadOutcome::Completed
}

/// Index of the first `\n` in `haystack`.
fn find_newline(haystack: &[u8]) -> Option<usize> {
    haystack.iter().position(|&b| b == b'\n')
}

/// Classify one SSE `data:` payload into a [`StreamEvent`], sending it on `tx`.
/// Returns the sent event (also counts drops on backpressure).
fn classify(
    event: Option<String>,
    data: &str,
    dropped: &AtomicUsize,
    tx: &mpsc::SyncSender<StreamEvent>,
) -> StreamEvent {
    let evt = if data == "[DONE]" {
        StreamEvent::Done
    } else if let Ok(v) = serde_json::from_str::<Value>(data) {
        classify_json(event.as_deref(), &v, data)
    } else {
        StreamEvent::Unknown {
            event,
            data: data.to_string(),
        }
    };
    if tx.try_send(evt.clone()).is_err() {
        dropped.fetch_add(1, Ordering::Relaxed);
    }
    evt
}

/// Map a parsed JSON payload onto a structured event.
fn classify_json(event: Option<&str>, v: &Value, raw: &str) -> StreamEvent {
    // OpenAI-style: choices[0].delta.content / .text
    if let Some(s) = v
        .get("delta")
        .and_then(|d| d.get("content"))
        .and_then(|c| c.as_str())
    {
        return StreamEvent::Delta {
            text: s.to_string(),
        };
    }
    if let Some(s) = v
        .get("choices")
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
        .and_then(|ch| ch.get("delta"))
        .and_then(|d| d.get("content"))
        .and_then(|c| c.as_str())
    {
        return StreamEvent::Delta {
            text: s.to_string(),
        };
    }
    // Generic single-field payloads.
    for field in ["text", "content", "delta", "message"] {
        if let Some(s) = v.get(field).and_then(|x| x.as_str()) {
            return StreamEvent::Delta {
                text: s.to_string(),
            };
        }
    }
    // Tool calls.
    if let Some(tc) = v.get("tool_call") {
        let id = tc
            .get("id")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let name = tc
            .get("name")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let args = tc.get("arguments").cloned().unwrap_or(Value::Null);
        return StreamEvent::ToolCall { id, name, args };
    }
    if let Some(name) = v.get("name").and_then(|x| x.as_str()) {
        let id = v
            .get("id")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let args = v.get("arguments").cloned().unwrap_or(Value::Null);
        return StreamEvent::ToolCall {
            id,
            name: name.to_string(),
            args,
        };
    }
    // Error payloads from the server.
    if let Some(err) = v.get("error") {
        let message = err
            .get("message")
            .and_then(|x| x.as_str())
            .unwrap_or("unknown server error")
            .to_string();
        let code = err.get("code").and_then(|x| x.as_u64()).unwrap_or(0) as u16;
        return StreamEvent::Error(StreamError::Server { code, message });
    }
    StreamEvent::Unknown {
        event: event.map(|s| s.to_string()),
        data: raw.to_string(),
    }
}
