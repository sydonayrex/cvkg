---
name: cvkg-desktop-ui
description: "Design and build CVKG desktop, CLI/TUI, and app-shell interfaces and UI prototypes: layout recipes, liquid glass over dark, legibility and contrast, icon and label placement, calm composition, shared component use, headless screenshot review, and ui-replicas conventions."
---

# CVKG Desktop UI

Use this skill for desktop app shells, CLI/TUI screens, settings/chat/workspace
layouts, and visual replicas or prototypes built with CVKG views. The job is to
compose real CVKG views, render them headlessly, inspect the PNGs and crops, and
fix shared framework or component gaps instead of adding app-specific drawing
hacks.

Borrow UX and visual-design considerations from any design skill, but keep the
implementation CVKG-native. Do not import another stack's requirements (React,
Tailwind, shadcn, or third-party design-system packages) into CVKG scenes.
Apply the reasoning, not the third-party program.

## Read the surface first

Before writing code, state a one-line design read:

> Reading this as: `<surface kind>` for `<audience>`, with a `<vibe>` language,
> leaning toward `<CVKG visual family>`.

Decide the visual density, the single accent hue, and whether the screen is a
working tool or a showcase. Check existing scenes in `demos/ui-replicas` before
inventing a new shell (see "Interface prototypes and replicas" below).

## Ground rules

### 1. Legibility comes before decoration

- Keep body text at 12 to 14 px in dense desktop shells, headings at 20 to
    24 px, and essential metadata at 10.5 to 11.5 px. Do not drop labels that
    carry meaning below about 9.5 px.
- Put text on calm, solid or low-variance surfaces. Do not place body text over
    variable translucent backgrounds where contrast can drop below WCAG AA:
    4.5:1 for normal text, 3:1 for large text and UI boundaries.
- Check muted tokens against their actual background. In CVKG theme helpers
    `text_muted` is `0.6 * text` and `border` is `0.6 * surface`; choose theme
    colors so muted copy still clears 4.5:1 on the rendered surface.
- Never signal state by color alone. Pair colored dots with text labels
    ("Running", "Waiting approval", "Done") and explicit values ("4/4", "72%",
    "48k used / 80k available").
- Use real measurements (`text_width` or `renderer.measure_text`) with an
    ellipsis clamp before text can collide with timestamps, badges, or edges.
    Do not estimate widths from character counts.
- `draw_text_raw` positions `y` as the top of the line box in the software
    renderer. Center vertically with `(box_height - font_size * 1.2) / 2`.
    Use `Text` views for wrapped paragraphs and shaped baselines.

### 2. Put symbols and text in the same visual space

- Icons and labels belong together on one surface and usually in one row or
    tight stack. Never put icons on a light band and their labels on a separate
    darker band.
- A utility dock should be one uniform glass surface. Each row keeps its icon
    and label together on the left, with status, value, or toggle aligned on the
    right. Example: gear + "Settings"; branch icon + "main" + "clean";
    issue icon + "Issues" + count badge "3"; chart icon + "Usage" + meter +
    "72%"; moon icon + "Theme" + toggle.
- Buttons and pills keep icon and label inside the same bounded control with a
    visible affordance. Primary actions should not be unlabeled icons. Every
    interactive control has a visible boundary plus hover, focus, and active
    states; secondary actions stay bordered or filled instead of becoming naked
    text, and hover cards never stand in for an always-visible label.
- Avatars, dots, and badges are fixed-diameter shapes with centered labels.
    Use fixed `width` and `height` plus `hcenter(0.0)` and verify with a crop.
- Prefer bundled `Icon` names from `cvkg-icons`. When a glyph is missing from
    the registry, use one small, consistent stroke SVG set rather than mixed
    icon families or emoji.
- If an icon sits above its label in a stacked control, keep both on one
    surface. Do not let a sheen band or divider fall between them.

### 3. Reduce busyness and visual redundancy

- One primary action per region. Give it the single bright/frosted pill or
    accent fill. Everything else stays quiet.
- One region, one job. Remove panels that repeat the same state. Example: a
    kanban board with task columns plus a selected-task inspector is enough.
    Do not also render a separate workflow chain, agent roster, and status
    legend that restate the same progress.
- Make the main input unmistakable: a clearly bounded, focused text entry box
    with a visible caret or draft text, a secondary attach control and primary
    Send inside it, and at most one quiet metadata row underneath. Avoid
    stacked toolbars above and below the composer.
- Put model, service, and policy controls in or directly under the composer as
    quiet inline controls. Use a compact dropdown that shows the current
    policy ("Autopilot") instead of a wide segmented strip.
- Hide hover cards, menus, and tooltips in the idle default state. Show them
    only for an interaction state or when the view is explicitly demonstrating
    hover.
- Remove decorative noise: no multicolor backdrop orbs, concentric glow blobs,
    or stray light bubbles showing through panels. No competing gradients,
    decorative particles, emoji, em dashes, random purple neon gradients, or
    fake filler metrics.
- Prefer whitespace, alignment, and rhythm over extra card borders. Use one
    corner-radius family (for example controls 9 to 11 px, cards 12 to 16 px,
    panels 18 to 22 px, pills full radius) and one accent hue across the screen.
    Semantic colors (green, gold, red) are for real state only.

### 4. Liquid glass over dark, done cleanly

- Backdrop: a near-black base with a smooth vertical falloff, slightly lit at
    the top and darker below. Draw it in 1 px rows or another truly smooth
    method. Do not put colored glow blobs behind glass panels; they read as
    odd light bubbles over dark areas.
- Panels: smoked translucent glass fill (roughly 0.75 to 0.85 alpha over the
    dark backdrop), subtle full-width top sheen, thin bright top rim, dark
    underside, and one cool accent glint. Avoid opaque light patches.
- Wells and cards: recessed dark-glass wells for board columns and inspectors,
    light glass cards (white at about 0.06 to 0.08 alpha with a 1 px alpha
    border) for items, and one accent-tinted selected card with a clear border.
- Primary pills: a bright frosted ramp with dark text for contrast, a small
    top specular highlight, and a faint horizon glint. Keep accent color on rim
    hints, not across large fills.
- Never let transparency bleed text over variable areas. If text sits on glass,
    give it a calm inner surface or enough panel opacity.

## CVKG implementation rules

### Compose with real views and shared helpers

- Build fixed-size roots from `View`s and stack helpers. `demos/ui-replicas/src/ui.rs`
    already provides `t`, `strong`, `para`, `ellipsize`, `mono`, `gi`,
    `gi_strong`, `vstack`, `hstack`, `between`, `hcenter`, `vcenter`, `panel`,
    `pill`, `view_at`, `hex`, `alpha`, and `text_width`.
- Use `NavigationSplitView` for split shells (`chrome(false)` for fixed screens),
    `Surface` for cards, pills, and inputs, and `VStack`/`HStack` alignment
    (`Alignment::Stretch`, `Center`, `SpaceBetween`) inside stacks.
- Load and install a dedicated `SemanticColors` theme with
    `set_current_theme(...)` before rendering shared components in a
    prototype, then call `clear_current_theme()` afterwards. This keeps
    `SessionList`, `ApprovalCard`, `ToolCallCard`, `ActivityCenter`, `DiffView`,
    and `CodeBlockView` consistent without per-component color hacks.

### Place views through the vnode origin

CVKG renderers keep a translation stack. `push_vnode(rect)` shifts the current
origin to that rect, and children must render in local coordinates starting at
`(0, 0)`. Calling `Text` or a card component with an absolute rect while it also
pushes its own vnode applies the offset twice, which scatters text and cards
across the screen.

Use `view_at`:

```rust
pub fn view_at<V: View>(r: &mut dyn Renderer, view: V, rect: Rect) {
    r.push_vnode(rect, "ReplicaView");
    view.render(r, Rect::new(0.0, 0.0, rect.width, rect.height));
    r.pop_vnode();
}
```

Raw renderer fills at the root can keep absolute coordinates. Prefer a proper
layout stack for new screens, and use `view_at` when placing a view by hand.

### Fix shared gaps, not single scenes

- If text overflows, add or use width clamping and measured truncation in the
    component.
- If a shared component renders text off-center, fix its vertical math and
    intrinsic height, then update its showcase screenshot.
- If a screen needs behavior shared by other scenes, add it to the reusable
    component (`SessionList::selected`, two-line rows, `ActivityCenter` rows)
    and cover it with tests.
- Match the framework's real primitives: `Text` wrapping/truncation, theme
    tokens, `IconRegistry`, renderer clip and stroke support.

## Reference recipes

See `references/interface-recipes.md` for concrete CVKG code and geometry:

- `view_at` and the double-translation diagnosis
- text centering and ellipsis helpers
- per-row dark gradient, glass panel/card/well/pill primitives
- theme setup for shared components
- three-column workspace dimensions, utility dock, composer, kanban board and
    selected-task inspector
- diff and code viewers in review flows
- visual review rubric and screenshot loop

## Interface prototypes and replicas

`demos/ui-replicas` is the visual quality bar. Desktop shells live in
`src/scenes.rs` (`claude_desktop`, `codex_desktop`, `pi_desktop`,
`hermes_kanban`, `t3_code`, `hermes_chat`), the light issue board in
`src/cvkg_issues.rs`, CLI harnesses in `src/cli_scenes.rs`, the component
showcase in `src/agent_components_scene.rs`, and the liquid interface prototype
in `src/agent_liquid_scene.rs` (`cvkg_agent_liquid`).

Common requirements the existing demos surface for coding and task interfaces:

- model/service information and policy or mode control near the composer
- an attachment or media entry point
- git branch/working-tree status, issue counts, and usage or context telemetry
- explicit approval actions plus a readable diff review surface
- code and diff viewers embedded in the work flow
- a kanban board with clear counts, owner markers, and selected-task detail
- one obvious text entry field with quiet surrounding controls

Do not copy any reference product's branding, proprietary names, or exact
screen composition. Take the interaction requirements and rebuild them with
CVKG views.

## Rendering loop and review gate

1. Read the existing scene code and shared helpers first. Write the design read,
    identify the target screens, and note the bar from the review rubric below.
    Reference images and existing demos set the minimum bar; take principles,
    never copy one screen 1:1.
2. Build or update the scene with shared primitives and components. If the
    screen needs a workaround, fix the primitive or component instead.
3. Render:
    ```bash
    cargo run -q -p ui-replicas -- demos/ui-replicas/screenshots
    ```
4. View the full PNG and crops of the top bar, dock, composer, rows, and cards.
    Do not claim visual correctness from a successful build alone.
5. Write a concrete critique: is the input immediately obvious? Do any icons
    sit apart from their labels? Any stray light shapes, overlaps, clipping, or
    low-contrast text? Any redundant panels? Is the next action clear?
6. Fix, re-render, and re-inspect. Keep a short list of what changed and what
    still needs work.
7. Update screenshots for intentional visual changes, update `CHANGELOG.md`
    and the scene README, run checks, then commit and push.

Review rubric:

- **Hierarchy and composition:** primary action obvious, clear reading order,
    no dead zones competing with content.
- **Legibility and contrast:** AA contrast on body and muted text, no clipped
    or colliding labels, readable metadata.
- **Material and color discipline:** one accent, glass highlights restrained,
    semantic colors only for state, no glow blobs or stray light bubbles.
- **Symbol and text cohesion:** icons and labels share a surface and remain
    aligned.
- **Calm density:** no duplicate status panels, one obvious chat input, quiet
    metadata, hover states hidden when idle.
- **CVKG fidelity:** real components, shared helpers, framework gaps fixed in
    the shared layer.

## Verification

```bash
cargo fmt -p ui-replicas -p cvkg-components
cargo clippy -p ui-replicas --all-targets -- -D warnings
cargo test -p cvkg-components
cargo run -q -p ui-replicas -- demos/ui-replicas/screenshots
git status --short
```

For shared component changes, run the relevant component tests. Check the
existing clippy baseline before treating unrelated warnings as yours. Only
update a golden snapshot when the visual change is intentional and the new
render has been inspected.

## Related Skills

- `cvkg-employment` for broad CVKG work and routing.
- `cvkg-implementation-patterns` for component structure and audit rules.
- General design skills (`frontend-design`, `design-taste-frontend`,
    `ux-expert`, `humanizer`) for reasoning about taste, copy, and hierarchy,
    never for adding third-party framework requirements to CVKG.
