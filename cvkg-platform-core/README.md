# cvkg-platform-core

The platform contract shared by CVKG render targets.

## Purpose

Defines the `Platform` trait that each render host implements, so code that needs to know where it is running depends on one small interface instead of a specific backend.

```rust
pub trait Platform: Send + Sync {
    fn name(&self) -> &'static str;
    fn is_headless(&self) -> bool;
}
```

## Boundaries

This crate has no rendering, windowing or GPU code and no dependencies. Concrete platforms live in `cvkg-platform-native` and `cvkg-platform-web`.

## Implementations

| Crate | Type | `name()` | Headless |
|---|---|---|---|
| cvkg-platform-native | `NativePlatform` | `native` | No |
| cvkg-platform-web | `WebPlatform` | `web` | Yes |

## Usage

```rust
use cvkg_platform_core::Platform;

fn describe(platform: &dyn Platform) -> String {
    format!("{} (headless: {})", platform.name(), platform.is_headless())
}
```

## Testing

```bash
cargo test -p cvkg-platform-core
```

The trait has no behavior of its own; the platform crates test their markers.
