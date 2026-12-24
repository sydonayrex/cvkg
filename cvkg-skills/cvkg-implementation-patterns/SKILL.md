---
name: cvkg-implementation-patterns
description: "CVKG-specific implementation patterns learned from real sessions"
---

# CVKG Implementation Patterns

## File Organization

**NEVER create files named `modern_missing.rs`, `misc.rs`, `extras.rs`, `new_components.rs`, or any other "hodge-podge" name.** Every component file must be named after the domain/function it covers:

| Domain | File Name |
|--------|-----------|
| Dialogs/Overlays | `dialog.rs` |
| Layout primitives | `layout_primitives.rs` |
| Navigation | `navigation.rs` |
| Form controls | `form_controls.rs` |
| Display/Typography | `display.rs` |
| Text animation | `text_anim.rs` |
| Agent/AI chat | `agent_chat.rs` |
| Material 3 | `m3_components.rs` |
| Advanced layout | `layout_components.rs` |
| Multimedia | `multimedia.rs` |
| UX patterns | `patterns.rs` |

If a file grows beyond ~1200 lines, split into sub-modules.

## Component Pattern

Every CVKG component follows this pattern:

```rust
#[derive(Clone)]
pub struct ComponentName {
    pub field: String,
    // ... all pub fields
}

impl ComponentName {
    pub fn new() -> Self { /* sensible defaults */ }
    
    // Builder methods return Self
    pub fn field(mut self, value: impl Into<String>) -> Self {
        self.field = value.into();
        self  // NEVER forget this
    }
}

impl View for ComponentName {
    type Body = Never;
    fn body(self) -> Self::Body { unreachable!() }
    
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "ComponentName");
        // Actual drawing logic using theme::* helpers
        renderer.pop_vnode();
    }
    
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, proposal: SizeProposal) -> Size {
        Size { width: proposal.width.unwrap_or(DEFAULT_W), height: DEFAULT_H }
    }
}
```

## Key Rules

1. Theme exclusively through `theme::*` helpers - no hardcoded colors
2. Builder methods MUST return `Self` (E0308 if forgotten)
3. All fields `pub` for user configuration
4. Wrap render bodies in `push_vnode`/`pop_vnode` for hit testing
5. Use `register_handler` for interactive components
6. `intrinsic_size()` returns reasonable defaults

## Modern Layout and Text APIs

- Use `Surface::new(content)` for cards, panels, pills, prompts, and buttons.
  `radius`, `background`, `border`, `width`, `height`, `padding`,
  `padding_xy`, and `on_click` live on `Surface`; a plain `VStack`/`HStack` has
  no `.radius()` or `.width()` builder. Use `.frame(...)` for fixed-size
  non-surface boxes.
- Prefer `Alignment::Stretch` on vertical stacks that should fill the width,
  `Distribution::SpaceBetween` for toolbars, and `Distribution::Center` for
  centered badges. `View::padding_xy(horizontal, vertical)` and
  `View::padding_sides(top, right, bottom, left)` apply to any view.
- Use `NavigationSplitView` with `sidebar_background`, `detail_background`,
  `divider_color`, `divider_width(1.0)`, and `chrome(false)` for fixed desktop
  shells without collapse chrome.
- `Text` is shaped, measured, and wrapped by the text engine. Use `.wrap(true)`
  for paragraphs, `.wrap(false)` for labels, `.truncate(true)` for ellipsis,
  plus `.text_align`, `.letter_spacing`, `.line_height`, `.family`,
  `.monospace`, and `.weight`. Do not manually split strings or pad widths to
  force a wrap; the layout has a 0.5px subpixel wrap tolerance.
- Fonts are bundled (Noto Sans Regular/Bold, Noto Sans Mono, Noto Serif), so
  screenshots are deterministic across native, software, wasm, and headless
  renders.
- Avatars and colored project dots are fixed-diameter `Surface` circles:
  `Surface::new(hcenter(0.0).child(label)).width(d).height(d).padding(0.0).radius(d / 2.0)`.
  Do not derive a circle from text padding, and verify the label is centered
  on both axes in the rendered crop.
- Use bundled `Icon` names from `cvkg-icons` instead of unicode glyphs where a
  matching icon exists. Cache the `IconRegistry` rather than rebuilding it per
  icon.
- For desktop/CLI visual work, load the `cvkg-desktop-ui` skill and render
  `demos/ui-replicas`; fix framework gaps rather than adding app-specific draw
  hacks.

## Related Specialized Skills

- Use `cvkg-employment` first for broad CVKG work spanning rendering, components, design, app architecture, WebAssembly, demos, verification, or Git delivery.
- Use `cvkg-desktop-ui` for desktop and CLI/TUI screens, app shells, UI prototypes, shaped typography, icon/label placement, liquid-glass and calm composition rules, centered badges/avatars, and the ui-replicas screenshot review loop.
- Use `wgsl-wgpu-shader-pipeline` for shader, bind group, and pipeline debugging beyond CVKG-specific conventions.
- Use `rendering-architecture-audit` for GPU architecture audits and capability mapping.

## Audit Philosophy

When auditing existing code:
- READ every file to verify render bodies have actual drawing logic
- Do NOT delete code just because it looks unfamiliar -- investigate first
- "Placeholder" fields (like `pub placeholder: String`) are legitimate UI features, not code stubs
- Empty-looking render bodies may have early returns (`if !self.open { return; }`) that are correct
- Check `lib.rs` exports to verify components are properly wired up
- Use `cargo clippy --fix --lib -p <crate> --allow-dirty` to auto-fix issues across all crates

## Verification Protocol (FULL)

After implementing or auditing components:
1. `cargo check --workspace` - zero errors
2. `cargo clippy --workspace` - zero errors (run `cargo clippy --fix --lib -p <crate> --allow-dirty` first)
3. `cargo fmt --check` - zero formatting issues (run `cargo fmt` first)
4. `cargo test --workspace` - zero failures
5. Read every file to verify render bodies have actual drawing logic
6. Check each module is registered in `lib.rs` with `pub mod` and `pub use`

## Common Pitfalls

- `if-same_then_else`: Clippy catches identical branches -- eliminate dead branches
- Approximate TAU: Use `std::f32::consts::TAU` instead of `6.28`
- Unused fields in existing code: These are pre-existing and should NOT be removed unless explicitly tasked
- Count components by parsing `pub struct` definitions across all files, don't rely on filenames alone
