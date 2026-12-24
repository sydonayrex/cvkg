---
name: cvkg-desktop-ui
description: "Build desktop, CLI/TUI, and app-shell screens with CVKG views: stacks, NavigationSplitView, Surface panels, shaped text, icons, centered avatar badges, software-rendered screenshots, and the ui-replicas quality bar."
---

# CVKG Desktop UI

Use this skill for desktop app shells, CLI/TUI screens, settings and chat
layouts, and visual replicas built with CVKG views. The goal is to compose real
`View`s, render them headlessly, inspect the PNGs, and fix framework gaps when
a screen is awkward to express.

## Quality Bar

`demos/ui-replicas` contains thirteen screens built only from CVKG views:

- Desktop: Pi, Claude, Codex, Hermes Kanban, Hermes Chat, T3 Code, Hermes Issues.
- CLI/TUI: OpenCode, Grok, Crush, Kilo, Gemini, Incident.

Shared shell helpers and palette live in `demos/ui-replicas/src/ui.rs`; desktop
scenes are in `src/scenes.rs`; the light Issues board is in `src/issue_scene.rs`;
CLI scenes are in `src/cli_scenes.rs`. Keep
replicas app-agnostic: if a layout needs an app-specific drawing hack, add or
fix the reusable primitive instead.

## Screenshot Loop

1. Build the screen from `View`s and shared shell helpers.
2. Render all replicas:
   ```bash
   cargo run -q -p ui-replicas -- demos/ui-replicas/screenshots
   ```
3. View the actual PNGs (crop localized areas when checking alignment or
   overlap). Do not claim visual correctness from a successful build alone.
4. Adjust layout, spacing, or type scale, then re-render and re-inspect.
5. Run the checks in Verification.

## App Shell Recipe

Start with a fixed-size root surface, then place the shell inside it:

```rust
Surface::new(
    vstack(0.0)
        .child(top_bar)
        .child(content_row.flex(1.0))
        .child(status_bar),
)
.width(1280.0)
.height(800.0)
.padding(0.0)
.radius(0.0)
.background(hex(0x1f1f23))
```

Useful stack defaults (usually wrapped once in `ui.rs`):

- `VStack`: `Alignment::Stretch` + `Distribution::Leading` so sections fill the
  width and stack from the top.
- `HStack`: `Alignment::Center` + `Distribution::Leading` for icon/label rows.
- `between(spacing)`: `SpaceBetween` + `Center` for title bars and toolbars.
- `hcenter` / `vcenter`: centered groups. Use these inside badges and avatars.

Spacing controls:

- `View::padding_xy(horizontal, vertical)` and
  `View::padding_sides(top, right, bottom, left)` work on any view.
- `Surface::padding`, `padding_xy`, `width`, `height`, `radius`, `background`,
  `border`, and `on_click` define cards, pills, inputs, and buttons.
- `Surface` owns `radius`; a generic modified view such as `HStack`/`VStack`
  does not. Wrap the content in `Surface::new(...)` when you need a radius.
- Use `.frame(Some(width), Some(height))` for fixed non-surface boxes.
- Use `flex(1.0)` on a child that should take remaining space in a stack.

Split panes:

```rust
NavigationSplitView::new(sidebar, detail)
    .sidebar_width(260.0)
    .sidebar_background(hex(0x18181b))
    .detail_background(hex(0x202024))
    .divider_color(hex(0x2a2a30))
    .divider_width(1.0)
    .chrome(false)
```

`chrome(false)` removes the interactive collapse handle and keeps only the
hairline divider for fixed app-shell layouts.

## Typography

CVKG bundles and loads Noto Sans Regular/Bold, Noto Sans Mono, and Noto Serif,
so headless, software, wasm, and native renders share deterministic typography.
`Text` measurement uses the real shaper.

Builder methods:

- `.font_size`, `.color`, `.bold`, `.weight`
- `.wrap(true)` for paragraphs; `.wrap(false)` for single-line labels
- `.truncate(true)` for single-line ellipsis
- `.text_align(...)`, `.letter_spacing(...)`, `.line_height(...)`
- `.family(...)`, `.monospace()`

Common helpers:

- `t(text, size, color)` - single-line label (`wrap(false)`).
- `strong(text, size, color)` - single-line bold.
- `para(text, size, color)` - wrapping paragraph (`wrap(true)`).
- `ellipsize(text, size, color)` - single-line truncating text.
- `mono(text, size, color)` - inline code/terminal text.

Text layout owns baselines, line-box height, alignment, wrapping, and truncation.
Wrapping allows 0.5px subpixel width tolerance so a line measured at one width
does not re-flow its final word onto a phantom line when re-shaped at its own
measured width. Do not add manual width slack or split strings to work around
this in screens.

## Icons

Use the bundled registry through `Icon` rather than text glyphs:

```rust
// `icons()` returns a cached &'static IconRegistry (see ui.rs).
Icon::new(icons(), "heart")
    .size(13.0)
    .with_color(color)
    .decorative()
```

The default set includes app-shell glyphs (folder, book, compass, puzzle,
sparkles, paperclip, mic, terminal, code, layers, kanban, monitor, heart, and
more). Wrap lookups in a cached helper as `ui.rs` does; do not rebuild the
registry per icon.

## Circular Avatars and Badges

Colored project dots and user avatars are fixed-size circles with centered
labels. Do not size them from padding around the text, and do not leave the
label in a top-aligned stack.

```rust
fn avatar(label: &'static str, diameter: f32, bg: [f32; 4], fg: [f32; 4]) -> Surface<HStack> {
    Surface::new(hcenter(0.0).child(strong(label, 10.0, fg)))
        .width(diameter)
        .height(diameter)
        .padding(0.0)
        .radius(diameter / 2.0)
        .background(bg)
}
```

- Fixed `width` and `height` equal to the diameter make centering exact on both
  axes; radius is half the diameter.
- `hcenter(0.0)` uses `Alignment::Center` vertically and
  `Distribution::Center` horizontally.
- If any text appears inside a colored dot/avatar/badge, it must be centered
  in the circle. Check a crop after rendering.
- Prefer an `Icon` over a unicode glyph when a symbol exists in the registry.

## Rendering and Framework Fixes

The software renderer supports the same layout path as screenshots and
includes a clip-rect stack, 2D translate/scale transforms (for `ScrollView`),
SVG rendering via `usvg`/`tiny-skia`, and a rounded-rect stroke SDF for borders.
When a screenshot shows clipped or misplaced content, reproduce the path
through `SoftwareRenderer` and fix the shared primitive or renderer rather than
special-casing one replica.

Typical framework fixes from replica work:

- Text line boxes and baselines belong in `cvkg-runic-text` and `Text`.
- `Alignment::Stretch`, `padding_xy`, `padding_sides`, and `Surface` belong in
  layout/components.
- Clip/transform/SVG/stroke behavior belongs in the renderer.
- App-specific coordinates and text tweaks belong in the replica scene only.

## Verification

Targeted checks for UI component/replica work:

```bash
cargo fmt --all --check
cargo clippy -p cvkg-runic-text -p cvkg-icons -p cvkg-components -p ui-replicas --all-targets -- -D warnings
cargo test -p cvkg-runic-text --lib
cargo test -p cvkg-components --lib
cargo test -p cvkg-test --test visual_regression
cargo run -q -p ui-replicas -- demos/ui-replicas/screenshots
```

Only update a golden snapshot when the visual change is intentional and the new
render has been inspected.

## Related Skills

- `cvkg-employment` for broad CVKG work and routing.
- `cvkg-implementation-patterns` for component structure and audit rules.
