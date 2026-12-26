# Getting started

## 1. Add CVKG to a project

Pick **one** rendering feature:

```toml
[dependencies]
cvkg = { version = "0.5", features = ["native"] } # desktop (winit)
# cvkg = { version = "0.5", features = ["gpu"] }  # direct wgpu
# cvkg = { version = "0.5", features = ["web"] }  # WASM in the browser
```

The features are mutually exclusive. Enabling more than one is a
compile-time error.

On Linux the native backend needs the windowing and audio system libraries:

```bash
sudo apt-get install -y libwayland-dev libx11-dev libxkbcommon-dev \
    libasound2-dev libfontconfig1-dev pkg-config
```

## 2. Write a view

Every UI is a type implementing `View`. A component with state usually holds a
`Signal`:

```rust
use cvkg::prelude::*;

#[derive(Clone)]
struct Counter {
    count: Signal<i32>,
}

impl Default for Counter {
    fn default() -> Self {
        Self { count: use_signal(|| 0) }
    }
}

impl View for Counter {
    type Body = VStack;

    fn body(self) -> Self::Body {
        let dec = self.count.clone();
        let inc = self.count.clone();
        let label = self.count.clone();
        VStack::new(12.0)
            .child(Text::new(format!("Count: {}", label.get())).font_size(28.0))
            .child(
                HStack::new(8.0)
                    .child(Button::new("-", move || dec.set(dec.get() - 1)))
                    .child(Button::new("+", move || inc.set(inc.get() + 1))),
            )
    }
}

fn main() {
    cvkg::native::NativeRenderer::run(Counter::default(), None);
}
```

## 3. Run it

```bash
cargo run
```

In the repository, the same example is available directly:

```bash
cargo run -p cvkg --features native --example counter
```

## 4. Where to go next

- [The View model](views.md) explains composite vs primitive views.
- [Layout](layout.md) covers stacks, grids and scrolling.
- [State and reactivity](state.md) covers `Signal`, `State<T>` and bindings.
