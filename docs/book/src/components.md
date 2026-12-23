# Components and the prelude

## One import

```rust
use cvkg::prelude::*;
```

The prelude re-exports the core types (`View`, `Signal`, `State`, `Binding`,
`Rect`, …) and the component library under standard English names.

## Finding a component

CVKG grew a large library, so it ships three discovery paths:

1. **The index:** `COMPONENTS.md` at the repository root lists every type that
   implements `View`, grouped by category, with its English name first and the
   original Norse name in parentheses.
2. **The gallery:** `cargo run -p cvkg-gallery` gives a searchable sidebar
   with categories, live previews for curated components, docs-only pages for
   the rest, and a props inspector.
3. **The CLI:** `cvkg component list` and `cvkg component add <Name>` copy a
   component's source into your project.

## Naming

Components historically carried Norse names (`BifrostTabs`, `GeriDialog`).
English aliases now exist for every one of them (`Tabs`, `Dialog`):

```rust
let a = cvkg_components::BifrostTabs::new(...);
let b = cvkg_components::Tabs::new(...);        // same type
```

When an English name was already taken, the index shows the exported alias:
for example `MediaTimeline` (the media timeline) vs `Timeline` (the generic
timeline), and `SkeletonPlaceholder` vs `Skeleton`. `docs/naming-map.md` lists
every mapping.

## Composing

Components are ordinary views and compose with `child`:

```rust
let card: Card<Text> = Card::new()
    .header(Text::new("Release"))
    .content(Text::new("80% complete"));

VStack::new(8.0)
    .child(card)
    .child(Progress::new(0.8))
    .child(Button::new("Publish", || {}))
```

## Where to read the source

| Module | Contents |
|---|---|
| `cvkg-components/src/interactive/` | buttons, inputs, selects, sliders |
| `cvkg-components/src/container/` | stacks, scroll, modal, disclosure |
| `cvkg-components/src/feedback/` | alerts, progress, skeletons |
| `cvkg-components/src/visual/` | media, carousels, decorative views |
| `cvkg-components/src/chrome/` | toolbars, sidebars, docking chrome |

Next: [Forms and validation](forms.md).
