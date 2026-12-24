# Interface Recipes for CVKG Desktop UI

Concrete patterns used to build the `demos/ui-replicas` shells and the
`cvkg_agent_liquid` interface prototype. Treat dimensions as a starting point
and recalculate from the actual canvas size.

## 1. Placing views by hand: `view_at`

Symptom of the missing helper: text inside cards lands at roughly double the
expected offset, and nested components scatter outside their panels.

Cause: `Text`, `Surface`, stacks, and card components push their own vnode with
the rect they receive. If the caller already passes an absolute rect while the
renderer's translation stack is at the panel origin, the position is applied
twice.

Add this to `demos/ui-replicas/src/ui.rs`:

```rust
pub fn view_at<V: View>(r: &mut dyn Renderer, view: V, rect: Rect) {
    r.push_vnode(rect, "ReplicaView");
    view.render(r, Rect::new(0.0, 0.0, rect.width, rect.height));
    r.pop_vnode();
}
```

Use it for `Text`, `Icon`, `Surface`, and every shared component:

```rust
view_at(r, t("Agent chat", 21.0, hex(TEXT)), Rect::new(x, y, 260.0, 28.0));
view_at(r, SessionList::new(entries).selected("s1"), Rect::new(ix, ly, iw, lh));
```

Raw renderer calls (`fill_rounded_rect`, `stroke_rounded_rect`, `draw_svg_with_offset`)
at the root stay in absolute coordinates because the origin is `(0, 0)` there.
A vnode pushed inside the drawing section would shift them, so keep raw fills
outside `view_at`.

## 2. Text centered in controls

`draw_text_raw` uses the top of the line box as `y` in the software renderer.
Components that placed labels at `y + 20` inside a 32 px control appeared below
the control background.

```rust
let line_h = font_size * 1.2;
let text_y = box_rect.y + (box_rect.height - line_h) * 0.5;
renderer.draw_text_raw(label, box_rect.x + 12.0, text_y, font_size, color);
```

Wrap this in a local `fit_label` helper when a label could overflow:

```rust
fn fit_label(renderer: &mut dyn Renderer, text: &str, size: f32, max_width: f32) -> String {
    if renderer.measure_text(text, size).0 <= max_width {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let mut candidate = out.clone();
        candidate.push(ch);
        candidate.push('…');
        if renderer.measure_text(&candidate, size).0 > max_width {
            break;
        }
        out.push(ch);
    }
    format!("{out}…")
}
```

For preview scenes, `ui::text_width` uses the real Inter shaper and is suitable
for laying out fixed strings. Do not use `chars().count() * 7.0` to reserve
space; it breaks with wide glyphs and ellipses.

## 3. Theme setup for shared components

If a prototype uses `SessionList`, `ApprovalCard`, `ToolCallCard`,
`ActivityCenter`, `DiffView`, or `CodeBlockView`, install a matching palette
for the frame and clear it afterwards.

```rust
pub(crate) fn install_liquid_theme() {
    let color = |value: u32| {
        let [r, g, b, _] = hex(value);
        Color::new(r, g, b, 1.0)
    };
    let surface = Color::new(0x10 as f32 / 255.0, 0x19 as f32 / 255.0, 0x23 as f32 / 255.0, 0.92);
    set_current_theme(SemanticColors {
        primary: color(0xdbe8f4),
        secondary: color(0x93a6b8),
        accent: color(0xbfdcf2),
        background: color(0x05070b),
        surface,
        error: color(0xff9f98),
        warning: color(0xf0cd82),
        success: color(0x9be3c0),
        text: color(0xf1f6fb),
        text_dim: color(0x8a9bab),
    });
}
```

Call `install_liquid_theme()` before rendering and `clear_current_theme()`
afterwards.

Theme helper behavior to account for:

- `theme::surface_elevated()` scales `surface` by 1.15.
- `theme::text_muted()` scales `text` by 0.6.
- `theme::border()` scales `surface` by 0.6.
- Decision buttons in `ApprovalCard` use `theme::accent()`, `theme::success()`,
    and `theme::error_color()` with black label text, so those three state
    colors must be bright pastels rather than saturated dark colors.

## 4. Dark backdrop without light bubbles

Avoid nested ellipses or radial "glow blobs" on the backdrop. When panels are
translucent they leak through as stray light bubbles over dark regions. Use a
smooth vertical falloff drawn per pixel row:

```rust
fn draw_backdrop(r: &mut dyn Renderer, rect: Rect) {
    let top = [0x10 as f32 / 255.0, 0x17 as f32 / 255.0, 0x22 as f32 / 255.0];
    let mid = [0x0a as f32 / 255.0, 0x0e as f32 / 255.0, 0x15 as f32 / 255.0];
    let bot = [0x05 as f32 / 255.0, 0x07 as f32 / 255.0, 0x0b as f32 / 255.0];
    let rows = rect.height.max(1.0) as u32;
    for row in 0..rows {
        let t = row as f32 / (rows - 1).max(1) as f32;
        let (from, to, k) = if t < 0.5 { (top, mid, t * 2.0) } else { (mid, bot, (t - 0.5) * 2.0) };
        let color = [
            from[0] + (to[0] - from[0]) * k,
            from[1] + (to[1] - from[1]) * k,
            from[2] + (to[2] - from[2]) * k,
            1.0,
        ];
        r.fill_rect(Rect::new(rect.x, rect.y + row as f32, rect.width, 1.0), color);
    }
}
```

Coarse bands (5 to 10 px tall) show visible horizontal striping. One fill per
pixel row is fast enough for a 1680x980 still and stays smooth.

## 5. Glass primitives

Keep glass surfaces quiet and consistent:

- Panel: fill `alpha(hex(0x0e1622), 0.78)`, top sheen `alpha(white, 0.05)` over
    about 26 percent of the height, bottom bounce `alpha(accent, 0.03)`, bright
    top rim `alpha(white, 0.45)`, dark bottom rim, one accent glint on the top
    edge, border `alpha(white, 0.15)`, and a faint inner stroke.
- Main content surface: `alpha(hex(0x090e15), 0.82)`, very light top sheen,
    top rim, one accent glint, hairline border.
- Glass well (kanban column, inspector, callout): `alpha(hex(0x070c13), 0.42)`
    with `alpha(white, 0.11)` border.
- Glass card: `alpha(white, 0.075)` fill with `alpha(white, 0.16)` border and a
    1 px top highlight; selected card uses `alpha(accent, 0.14)` fill and
    `alpha(accent, 0.72)` border.
- Frosted primary pill: sky half `#c9deee`, compressed specular highlight
    `alpha(#f8fcff, 0.9)`, horizon glint white, cool accent rim hint, dark text
    `#0a0f14`. Keep text contrast above 4.5:1.

Avoid colored decorative rim glints in multiple hues. One accent hue plus white
keeps the interface calm.

## 6. Workspace geometry (1680 x 980 reference)

```text
pad 24
top bar:    x=24,  y=24,  w=1632, h=64,  radius 18
body y=104, body h=852
left:       x=24,  w=316, radius 22
center:     x=356, w=788, radius 22
right:      x=1160, w=496, radius 22
```

Left column:

- header at +20, search field at +78 (w = 280, h = 38)
- `SessionList` starts at +128; each row is 56 px with 6 px gaps and 8 px
    panel padding. Height = `16 + rows * 56 + (rows - 1) * 6`.
- utility dock pinned to bottom: `y = panel_h - 18 - dock_h`, width = inner
    width (280), height = 174 for 5 rows of 30 px with 2 px gaps and 8 px top
    and bottom padding.

Dock rows:

```text
row height 30, icon x = +14 (16 px), label x = +40 (11.5 px)
right edge = width - 14
Settings  gear        "Settings"             chevron-right
Branch    git-branch  "main"                 "clean" (green)
Issues    circle-dot  "Issues"               badge "3"
Usage     bar-chart   "Usage"                meter + "72%"
Theme      moon       "Theme"                sun/knob toggle
```

Every row shares the same glass fill. Do not draw a bright header strip behind
the icons and leave the labels on a dark strip below it.

Center column:

- header at +20, conversation starts at +92
- composer pinned at `panel_h - composer_h - 20`, height 112
- chat input box: 12 px inset, height 52, radius 13, dark fill
    `alpha(hex(0x05090f), 0.72)`, focus halo `alpha(accent, 0.18)` 2 px outside,
    accent border `alpha(accent, 0.72)`, draft text at inset 16 px plus a
    2 x 20 px accent caret after the measured text
- controls inside the input: Send frosted pill (84 x 34) right aligned with
    8 px inset; Attach media button (icon + label, 34 px high) directly left
    with an 8 px gap
- quiet metadata row below: y = composer_y + 74, height 26
  - left: sparkles icon + model ("CVKG Forge 2") + "·" + service
    ("via CVKG Cloud") + chevron-down
  - right: context ring (20 px) then policy dropdown (shield + "Autopilot" +
    chevron-down) aligned to the right inset

Do not put a toolbar above the conversation as well. Move model, service,
policy, and context into or below the composer instead.

Context ring:

- draw a track circle and a partial arc path from 12 o'clock clockwise using
    `M 12 3.5 A 8.5 8.5 0 <large> 1 <x> <y>`; do not depend on dashed stroke
    support in SVG backends
- hover card content: "Context usage", "128k total", progress bar,
    "48k used" and "80k available"
- keep the hover card hidden in idle screenshots via a constant such as
    `SHOW_CONTEXT_TOOLTIP = false`, and document how to enable it for a hover
    demonstration

Right column:

- header at +20, kanban columns at +84, column height 316
- three equal columns from `(inner_w - 2 * 10) / 3`
- column header: dot, name, count; cards start at +38
- card: height 76, title 12.5, detail 11.5, tag pill and owner initials on the
    bottom row
- next-action callout at +416, height 50: gold semantic accent only here
- selected-task inspector at +480, height 304: label, title, live tag, meta
    columns, `CodeBlockView` preview, secondary action buttons
- footer hint at `panel_h - 32`
- do not add a separate workflow chain or agent roster duplicating board and
    inspector state

## 7. Diff and code review in flow

- `DiffView::new(parse_unified_diff(src))` renders file headers, hunk headers,
    line numbers, and add/remove rows. Place it above `ApprovalCard` in the
    conversation. A compact patch of 3 to 4 changed lines gives a clear review
    without crowding the composer.
- `CodeBlockView::new(code, Some("rust"))` renders a language header, line
    numbers, and monospace code. Use it in the selected-task inspector for the
    snippet being edited.
- Both components draw line text with `draw_text_raw`, so their row text must
    be centered with `(line_h - font_size * 1.2) * 0.5` after fixing the
    software renderer convention. Check a crop after changing them.
- `DiffView` expects a rect tall enough for `padding_y * 2 + rows * 18`; if the
    rect is short, later lines are clipped cleanly. Compute the intended row
    count and pass a matching height.

## 8. Review loop checklist

1. Render full PNG plus 2x crops of dock, composer, header, and inspector.
2. Check every text cluster against its background: no overlap, no clipped
    baselines, no stray light shapes behind translucent panels.
3. Check hierarchy: the chat input should be the most obvious editable element,
    Send the brightest action, and metadata visually quieter than content.
4. Check icon/text grouping: each icon should touch its label's visual block;
    no icon-only primary controls; status dots have text labels.
5. Check redundancy: one panel per purpose; remove repeated status displays.
6. Check contrast numerically for new colors with WCAG formulas before
    shipping.
7. Run `cargo fmt -p ui-replicas -p cvkg-components`,
    `cargo clippy -p ui-replicas --all-targets -- -D warnings`, and
    `cargo test -p cvkg-components` for shared changes.
