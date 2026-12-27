//! Newline-delimited JSON harness over the gallery's headless software session.
//!
//! ```bash
//! cargo run -p cvkg-gallery --features headless --bin cvkg-gallery-session
//! ```
//!
//! Send one JSON command per line on stdin. Responses are one JSON object (or
//! array, for batched commands) per line on stdout. A ready banner is printed
//! to stderr so stdout remains machine-readable.

use cvkg::headless::{SoftwareSession, run_json_lines};
use cvkg_gallery::GalleryApp;
use std::io::{self, Write};

fn usage() -> ! {
    eprintln!(
        "usage: cvkg-gallery-session [--width N] [--height N]\n\
         Reads newline-delimited JSON commands from stdin and writes JSON responses to stdout."
    );
    std::process::exit(2)
}

fn main() -> io::Result<()> {
    let mut width = 1440u32;
    let mut height = 900u32;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--width" => {
                width = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or_else(|| usage());
            }
            "--height" => {
                height = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or_else(|| usage());
            }
            "--help" | "-h" => usage(),
            other => {
                eprintln!("unknown argument: {other}");
                usage();
            }
        }
    }
    if width == 0 || height == 0 {
        usage();
    }

    let mut session = SoftwareSession::new(GalleryApp::new(), width, height);
    session.render();
    eprintln!("cvkg-gallery-session ready ({width}x{height}); send JSON commands on stdin");
    io::stderr().flush()?;

    let stdin = io::stdin();
    let stdout = io::stdout();
    run_json_lines(&mut session, stdin.lock(), stdout.lock())
}
