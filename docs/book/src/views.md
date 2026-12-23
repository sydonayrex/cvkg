# The View model

`cvkg_core::View` is the building block of every UI element. The trait is
deliberately small; complexity comes from composition.

```rust
pub trait View: Send {
    type Body: View;
    fn body(self) -> Self::Body;
    // render / intrinsic_size / event handling have defaults
}
```

## Composite views

A composite view returns another view from `body()`:

```rust
struct Page;

impl View for Page {
    type Body = VStack;

    fn body(self) -> Self::Body {
        VStack::new(16.0)
            .child(Text::new("Orders").font_size(24.0))
            .child(Text::new("42 open tickets"))
    }
}
```

`Page` is a view; `VStack` is a view; the renderer evaluates the chain.

## Primitive views

A primitive draws directly and has no child body. It uses `Never` as its body
type and implements `render`:

```rust
use cvkg_core::Never;

struct Rule;

impl View for Rule {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!("primitive views render directly")
    }
}
```

The important rule: `body()` must be pure. Keep mutable data in `Signal` or
`State<T>` fields, never in local variables computed inside `body()`.

## Composition patterns

- **Builder children:** `VStack::new(8.0).child(a).child(b)`.
- **`AnyView`:** type-erased view for heterogeneous lists and stored views.
- **`hamr!`:** a JSX-like macro that expands nested blocks to `.child()` calls:

  ```rust
  hamr! {
      VStack::new(16.0) {
          Text::new("Hello")
          Button::new("Click", || {})
      }
  }
  ```

- **`#[derive(View)]` / `#[view_component]`:** generate the trait impl for
  struct-based components.

## Where views live

| Concern | Crate |
|---|---|
| `View` trait, geometry, events, ARIA | `cvkg-core` |
| Widgets and layouts | `cvkg-components` |
| Diffing and reactive signals | `cvkg-vdom` |
| Facade and prelude | `cvkg` |

Next: [Layout](layout.md).
