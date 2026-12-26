# React / Dioxus → CVKG Migration Guide

## Feature Selection (required)

CVKG requires exactly one rendering feature:

```toml
[dependencies]
cvkg = { version = "0.5", features = ["native"] } # desktop; or "gpu" / "web"
```

## Mental Model

| Concept | React | Dioxus | CVKG |
|---|---|---|---|
| UI unit | Component function | Component function | `impl View` / `view_component!` |
| Local state | `useState` | `use_signal` | `use_signal` (blessed prelude) |
| Props | function args | props struct | struct fields / builder methods |
| Events | `onClick={...}` | `onclick: ...` | `Button::new(label, move || ...)` |
| Conditional | `{cond && <X/>}` | `if cond { rsx!{...} }` | normal Rust `if`/`match` in `body()` |
| Lists | `.map()` | iterator in rsx | `.children(vec![...])` / iterators |
| Effects | `useEffect` | `use_effect` | `cvkg_vdom` effects (advanced) |

## First Counter

```rust
use cvkg::prelude::*;

#[derive(Clone)]
struct Counter { count: Signal<i32> }

impl Default for Counter {
    fn default() -> Self { Self { count: use_signal(|| 0) } }
}

impl View for Counter {
    type Body = VStack;
    fn body(self) -> Self::Body {
        let dec = self.count.clone();
        let inc = self.count.clone();
        let label = self.count.clone();
        VStack::new(12.0)
            .child(Text::new(format!("Count: {}", label.get())).font_size(28.0))
            .child(HStack::new(8.0)
                .child(Button::new("-", move || dec.set(dec.get() - 1)))
                .child(Button::new("+", move || inc.set(inc.get() + 1))))
    }
}

fn main() { cvkg::native::NativeRenderer::run(Counter::default(), None); }
```

## Naming

CVKG has Norse-themed names in engine internals. The app-author prelude exposes English names. Prefer:

- `glass()` not `bifrost()`
- `glow()` not `gungnir()`
- `clip()` not `mjolnir_slice()`
- `shatter()` not `mjolnir_shatter()`
- `shared_element()` not `bifrost_bridge()`
- `Tabs` not `BifrostTabs` (components prelude)

Norse names remain for compatibility in 0.x, but docs/examples should use English.

## State Model

- **Blessed app path:** `use_signal`, `Signal`, `create_signal`, `create_effect` from `cvkg::prelude`.
- **Engine-level path:** `State`, `Binding`, `AppState` remain available for low-level/engine use. Do not mix in onboarding docs unless necessary.

## Props-Style Component

```rust
use cvkg::prelude::*;

#[derive(Clone)]
struct Greeting { name: String }

impl View for Greeting {
    type Body = Text;
    fn body(self) -> Self::Body {
        Text::new(format!("Hello, {}!", self.name)).font_size(20.0)
    }
}
```

## When You Need Low-Level Control

Drop to `render(&mut dyn Renderer, Rect)` for custom drawing. This is equivalent to a canvas/custom painter - use sparingly.
