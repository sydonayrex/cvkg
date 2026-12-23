# Layout

CVKG uses the `cvkg-layout` crate (a Taffy-based flexbox/grid engine) behind a
small set of composable views.

## Stacks

```rust
VStack::new(8.0)          // vertical, 8px gap
    .child(Text::new("one"))
    .child(Text::new("two"));

HStack::new(8.0)          // horizontal
    .child(Button::new("Cancel", || {}))
    .child(Button::new("Save", || {}));
```

`ZStack::new()` overlays children (its `width`, `height` and `bg_color` fields
are public). `ScrollView::new(content)` scrolls one child.

## Grid

```rust
use cvkg_components::grid::GridTrack;

Grid::new(
    vec![GridTrack::flex(1.0), GridTrack::flex(1.0)],
    vec![GridTrack::auto()],
)
.child(card_a)
.child(card_b);
```

## Flex

```rust
use cvkg_core::Orientation;

FlexBox::new(Orientation::Horizontal, 12.0)
    .child(panel_a)
    .child(panel_b);
```

## Lazy containers

Long lists should not build every child:

```rust
LazyVStack::new(8.0)
    .child(row_a)
    .child(row_b);
```

For a fully virtualized list see `VirtualList` in
`cvkg-components/src/virtual_list.rs`.

## Sizing

Views negotiate a `SizeProposal`; `intrinsic_size` returns their preferred
size. Modifiers such as padding, width and aspect ratio wrap the proposal. Use
`Resizable` or `AspectRatio` for responsive shells.

## Scroll and viewport

`ScrollView` owns a scroll offset and clips to its viewport. Large data sets
should combine a lazy container with virtualization.

## Layout debugging

The `hit_test_demo` example shows pointer-to-layout mapping:

```bash
cargo run -p cvkg --features native --example hit_test_demo
```

Next: [State and reactivity](state.md).
