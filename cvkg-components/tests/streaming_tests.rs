//! Streaming SDK tests against in-process mock SSE servers.
//! Covers WS-S1 of plans/remaining-open-items-plan-2026-12-22.md.

use cvkg_components::streaming::{
    Auth, ReconnectPolicy, StreamConfig, StreamError, StreamEvent, stream,
};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;

fn config_at(addr: std::net::SocketAddr) -> StreamConfig {
    StreamConfig {
        url: format!("http://{}{}", addr, "/v1/stream"),
        auth: None,
        reconnect: ReconnectPolicy {
            max_attempts: 1,
            base_delay: Duration::from_millis(1),
            cap: Duration::from_millis(1),
        },
        request_timeout: Duration::from_secs(5),
    }
}

/// Spawn a mock server that accepts one connection and writes `response`.
fn spawn_mock(response: Vec<u8>) -> (std::net::SocketAddr, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let handle = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            // Consume whatever the client sent (best-effort).
            let mut req = vec![0u8; 8192];
            let _ = stream.read(&mut req);
            let _ = stream.write_all(&response);
            let _ = stream.flush();
        }
    });
    (addr, handle)
}

fn sse_response(events: &[&str]) -> Vec<u8> {
    let mut out = String::from("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n");
    for e in events {
        out.push_str(e);
        out.push_str("\r\n\r\n");
    }
    out.into_bytes()
}

#[test]
fn delta_sequence_and_done() {
    let (addr, h) = spawn_mock(sse_response(&[
        r#"data: {"choices":[{"delta":{"content":"Hello"}}]}"#,
        r#"data: {"choices":[{"delta":{"content":" world"}}]}"#,
        "data: [DONE]",
    ]));
    let (rx, handle) = stream(config_at(addr), "{}");

    let mut texts = String::new();
    let mut saw_done = false;
    loop {
        match rx.recv() {
            Ok(StreamEvent::Delta { text }) => {
                texts.push_str(&text);
            }
            Ok(StreamEvent::Done) => {
                saw_done = true;
                break;
            }
            Ok(StreamEvent::Error(e)) => panic!("unexpected error: {:?}", e),
            Ok(other) => panic!("unexpected event: {:?}", other),
            Err(_) => break,
        }
    }
    assert_eq!(texts, "Hello world");
    assert!(saw_done);
    assert!(!handle.is_cancelled());
    let _ = h.join();
}

#[test]
fn tool_calls_and_unknown_passthrough() {
    let (addr, h) = spawn_mock(sse_response(&[
        "event: tool\ndata: {\"tool_call\":{\"id\":\"t1\",\"name\":\"read_file\",\"arguments\":{\"path\":\"a.rs\"}}}",
        "data: not-json-at-all",
        "data: [DONE]",
    ]));
    let (rx, _) = stream(config_at(addr), "{}");

    let mut saw_tool = false;
    let mut saw_unknown = false;
    loop {
        match rx.recv() {
            Ok(StreamEvent::ToolCall { name, id, .. }) => {
                assert_eq!(name, "read_file");
                assert_eq!(id, "t1");
                saw_tool = true;
            }
            Ok(StreamEvent::Unknown { data, .. }) => {
                assert_eq!(data, "not-json-at-all");
                saw_unknown = true;
            }
            Ok(StreamEvent::Done) => break,
            Ok(StreamEvent::Error(e)) => panic!("{:?}", e),
            Ok(_) => {}
            Err(_) => break,
        }
    }
    assert!(saw_tool && saw_unknown);
    let _ = h.join();
}

#[test]
fn server_error_status_surfaces_typed() {
    let (addr, h) =
        spawn_mock(b"HTTP/1.1 500 Internal Server Error\r\n\r\nbackend exploded".to_vec());
    let (rx, _) = stream(config_at(addr), "{}");
    match rx.recv() {
        Ok(StreamEvent::Error(StreamError::Server { code, message })) => {
            assert_eq!(code, 500);
            assert!(message.contains("backend exploded") || message.contains("500"));
        }
        other => panic!("expected Server error, got {:?}", other),
    }
    let _ = h.join();
}

#[test]
fn cancel_mid_stream_yields_cancelled() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let _ = stream.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n\
                  data: {\"delta\":{\"content\":\"partial\"}}\r\n\r\n",
            );
            let _ = stream.flush();
            // Hold the connection open; client must cancel out of the poll loop.
            std::thread::sleep(Duration::from_secs(3));
        }
    });

    let mut cfg = config_at(addr);
    cfg.request_timeout = Duration::from_secs(30); // would otherwise block
    let (rx, handle) = stream(cfg, "{}");

    // Wait for the first delta, then cancel.
    let first = rx.recv().expect("first event");
    assert!(matches!(first, StreamEvent::Delta { .. }));
    handle.cancel();
    assert!(handle.is_cancelled());

    let second = rx.recv().expect("terminal event after cancel");
    assert!(matches!(second, StreamEvent::Error(StreamError::Cancelled)));
    let _ = server.join();
}

#[test]
fn transport_failure_exhausts_retries() {
    // Server accepts and immediately closes: connection dies before headers.
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        if let Ok((_stream, _)) = listener.accept() {
            // Drop immediately.
        }
    });

    let mut cfg = config_at(addr);
    cfg.reconnect = ReconnectPolicy {
        max_attempts: 1,
        base_delay: Duration::from_millis(1),
        cap: Duration::from_millis(1),
    };
    let (rx, _) = stream(cfg, "{}");
    match rx.recv() {
        Ok(StreamEvent::Error(StreamError::RetryExhausted { attempts })) => {
            assert_eq!(attempts, 1);
        }
        other => panic!("expected RetryExhausted, got {:?}", other),
    }
    let _ = server.join();
}

#[test]
fn backpressure_drops_instead_of_blocking() {
    // 400 events with no consumer draining: the bounded channel (256) must
    // drop and count rather than deadlock the reader.
    let mut events: Vec<String> = Vec::with_capacity(402);
    for i in 0..400 {
        events.push(format!(r#"data: {{"delta":{{"content":"chunk{}"}}}}"#, i));
    }
    events.push("data: [DONE]".to_string());
    let refs: Vec<&str> = events.iter().map(|s| s.as_str()).collect();
    let (addr, h) = spawn_mock(sse_response(&refs));
    let (rx, handle) = stream(config_at(addr), "{}");
    // Do not drain rx; wait (bounded) for the reader to hit the full channel
    // and start dropping.
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    let mut dropped = 0;
    while handle.dropped_events() == 0 && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
        dropped = handle.dropped_events();
    }
    assert!(
        dropped > 0,
        "expected drops under backpressure, got {}",
        dropped
    );
    // Remaining events still arrive.
    let mut count = 1;
    while rx.recv().is_ok() {
        count += 1;
    }
    assert!(
        count <= 258,
        "received {} events, expected bounded delivery",
        count
    );
    let _ = h.join();
}

#[test]
fn auth_header_is_sent() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let captured = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let cap = captured.clone();
    let server = std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = vec![0u8; 4096];
            let mut total = 0;
            // Read until we have the full header block.
            while total < buf.len() {
                match stream.read(&mut buf[total..]) {
                    Ok(0) => break,
                    Ok(n) => {
                        total += n;
                        if buf[..total].windows(4).any(|w| w == b"\r\n\r\n") {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            let req = String::from_utf8_lossy(&buf[..total]).to_string();
            *cap.lock().unwrap() = req;
            let _ = stream.write_all(b"HTTP/1.1 200 OK\r\n\r\ndata: [DONE]\r\n\r\n");
        }
    });

    let mut cfg = config_at(addr);
    cfg.auth = Some(Auth::Bearer("secret-token".to_string()));
    let (rx, _) = stream(cfg, "{}");
    let _ = rx.recv_timeout(Duration::from_secs(5));
    let _ = server.join();
    let req = captured.lock().unwrap().clone();
    assert!(req.contains("Authorization: Bearer secret-token"));
}

#[test]
fn non_http_url_is_protocol_error() {
    let (rx, _) = stream(
        StreamConfig {
            url: "ftp://bad.example/stream".to_string(),
            auth: None,
            reconnect: ReconnectPolicy {
                max_attempts: 1,
                base_delay: Duration::from_millis(1),
                cap: Duration::from_millis(1),
            },
            request_timeout: Duration::from_secs(1),
        },
        "{}",
    );
    match rx.recv() {
        Ok(StreamEvent::Error(StreamError::Protocol(m))) => {
            assert!(m.contains("http://"));
        }
        other => panic!("expected Protocol error, got {:?}", other),
    }
}
