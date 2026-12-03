//! Entry point: native implementation lives in `native_main.rs`.
#[cfg(not(target_arch = "wasm32"))]
mod native_main;
#[cfg(not(target_arch = "wasm32"))]
fn main() {
    if let Err(e) = native_main::run() {
        eprintln!("cvkg-webkit-server: {e}");
        std::process::exit(1);
    }
}
#[cfg(target_arch = "wasm32")]
fn main() {}
