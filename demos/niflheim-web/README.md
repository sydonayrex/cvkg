# demos/niflheim-web

A legacy prebuilt WebAssembly showcase of the CVKG component suite.

## Current state

- The folder contains only a `wasm-pack` output (`pkg/`, built from an older
  CVKG version) and this README. The Rust source is not in the tree.
- The bundled wasm currently panics at startup with a duplicate logger
  initialization (`SetLoggerError`), so it cannot be used as-is. Verified
  2026-12-23 in Chromium.

Use [`demos/adele-web`](../adele-web/README.md) for the working web demo: it
builds from source and its DOM smoke test runs in CI.

## Dependencies of the old package

- `cvkg-core`: view trait and state
- `cvkg-render-gpu`: GPU rendering
- `cvkg-components`: widget library
- `wasm-bindgen`: WASM glue

## How to revive it

The last source revision is in git history before the directory was deleted
(`git show 7abad13^:demos/niflheim-web/src/lib.rs`). Restore `src/` and
`Cargo.toml`, port them to the current API, then rebuild:

```bash
rustup target add wasm32-unknown-unknown
cd demos/niflheim-web
wasm-pack build --target web
python3 -m http.server 8080 --dir pkg
```
