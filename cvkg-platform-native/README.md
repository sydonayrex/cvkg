# cvkg-platform-native

Native desktop platform marker for CVKG.

## Purpose

`NativePlatform` implements `cvkg_platform_core::Platform` for a host backed by a native window and GPU device: `name()` returns `native` and `is_headless()` returns false.

```rust
use cvkg_platform_core::Platform;
use cvkg_platform_native::NativePlatform;

assert_eq!(NativePlatform.name(), "native");
assert!(!NativePlatform.is_headless());
```

## Boundaries

A marker only. Windowing and events live in `cvkg-render-native`; this crate just reports the target's identity to shared code.

## Testing

```bash
cargo test -p cvkg-platform-native
```
