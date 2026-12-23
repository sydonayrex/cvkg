# cvkg-platform-web

Browser platform marker for CVKG.

## Purpose

`WebPlatform` implements `cvkg_platform_core::Platform` for a host that renders into a browser canvas: `name()` returns `web` and `is_headless()` returns true, because there is no native window surface.

```rust
use cvkg_platform_core::Platform;
use cvkg_platform_web::WebPlatform;

assert_eq!(WebPlatform.name(), "web");
assert!(WebPlatform.is_headless());
```

## Boundaries

A marker only. The wasm rendering path lives in `cvkg-render-gpu`; this crate reports the target's identity.

## Testing

```bash
cargo test -p cvkg-platform-web
```
