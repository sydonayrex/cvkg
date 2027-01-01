//! WASI activation verification for `cvkg_webkit_server::wasm_server`.
//!
//! The original version of this test built `demos/niflheim-wasi` (package
//! `niflheim-wasi-demo`) for `wasm32-wasip1` and loaded the resulting
//! `.wasm` file. That demo package was removed from the workspace in
//! `b5ae79fa` ("stop tracking demos"), so the build step can never succeed
//! on a fresh checkout and the test failed before exercising any server
//! code.
//!
//! The demo's WASI shell exported only three no-op functions — `cvkg_init`,
//! `cvkg_update`, and `cvkg_render` — which is exactly what
//! `NativeWasmServer::load_module` / `tick` look up. This test therefore
//! embeds an equivalent WAT module, compiles it with the `wat` crate at
//! test time, writes it to a temp file, and drives the same
//! `load_module` + `tick` path. No target install or demo crate is needed,
//! and the test still fails if `load_module`/`tick` regress.
//!
//! A second test asserts that `load_module` rejects a corrupt file and
//! that `tick` errors when no session has been loaded.

use cvkg_webkit_server::wasm_server::NativeWasmServer;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Minimal guest exporting the same entry points as the removed
/// `niflheim-wasi` demo shell.
const DEMO_WAT: &str = r#"
(module
  (func (export "cvkg_init"))
  (func (export "cvkg_update"))
  (func (export "cvkg_render"))
)
"#;

fn write_temp_wasm(bytes: &[u8]) -> PathBuf {
    // Unique per call: the two tests in this file run in parallel threads of
    // the same process, so a pid-only name would let them clobber each other.
    let n = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "cvkg-niflheim-wasi-{}-{}.wasm",
        std::process::id(),
        n
    ));
    std::fs::write(&path, bytes).expect("write temp wasm fixture");
    path
}

#[tokio::test]
async fn test_niflheim_wasi_activation() -> anyhow::Result<()> {
    let wasm_bytes = wat::parse_str(DEMO_WAT)?;
    let wasm_path = write_temp_wasm(&wasm_bytes);

    println!("[Verification] Initializing NativeWasmServer...");
    let server = NativeWasmServer::new()?;

    println!("[Verification] Loading Niflheim module...");
    server.load_module(&wasm_path, true)?;

    println!("[Verification] Executing first tick...");
    server.tick()?;

    let _ = std::fs::remove_file(&wasm_path);
    println!("[Verification] SUCCESS: Niflheim WASI demo activated and ticked.");
    Ok(())
}

#[tokio::test]
async fn test_wasi_server_rejects_corrupt_module_and_tick_without_session() -> anyhow::Result<()> {
    let server = NativeWasmServer::new()?;

    // tick() with no session loaded must error, not panic.
    assert!(server.tick().is_err(), "tick without a session must fail");

    // A non-WASM file must be rejected by load_module.
    let bad_path = write_temp_wasm(b"not a wasm module");
    assert!(
        server.load_module(&bad_path, true).is_err(),
        "load_module must reject corrupt bytes"
    );
    let _ = std::fs::remove_file(&bad_path);
    Ok(())
}
