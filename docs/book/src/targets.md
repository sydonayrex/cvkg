# Targets and platforms

CVKG runs on desktop and in the browser from the same Rust view tree.

## Renderer features

| Feature | Backend | Use |
|---|---|---|
| `native` | `cvkg-render-native` (winit) | desktop windows and events |
| `gpu` | `cvkg-render-gpu` (wgpu) | direct GPU surface |
| `web` | `cvkg-render-gpu` + WASM | browser canvas |
| `headless` | none | tests, servers, generative UI |

Enable exactly one rendering backend.

## Desktop

```bash
cargo run -p cvkg --features native --example counter
cargo run -p demos/berserker
```

The native renderer owns the event loop, keyboard/IME handling, and window
focus events. On Linux it needs the X11/Wayland and fontconfig libraries listed
in [Getting started](getting-started.md).

## Web

```bash
rustup target add wasm32-unknown-unknown
wasm-pack build --target web
```

See `docs/howto/build-for-web.md` for the full flow. `demos/adele-web` is the
reference web demo; the browser smoke workflow builds it with `wasm-pack` and
runs a Playwright DOM check.

## Headless

`headless` builds the VDOM and components without a window, which is what the
conformance and generative-UI tests use.

## Platform support today

- Desktop: Linux, macOS and Windows through `winit`.
- Web: `wasm32-unknown-unknown`.
- Mobile (iOS/Android): not supported yet; `docs/platform-ios-feasibility.md`
  analyzes what a port would require.
- Platform services (file dialogs, menus) live in `cvkg-platform-core` with
  native and web implementations.

## Software fallback

`cvkg-render-software` is a CPU renderer used for headless rendering, CI and
environments without a GPU.

Next: [Contributing](contributing.md).
