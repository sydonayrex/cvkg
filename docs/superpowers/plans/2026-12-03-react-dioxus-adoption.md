# React/Dioxus Adoption Friction Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make CVKG approachable for a standard React or Dioxus developer by adding an English-first, stateful, app-author on-ramp without breaking the existing low-level engine API.

**Architecture:** Keep the existing View/Renderer/VDOM engine intact (redesign-existing-projects: no rewrite, work with existing stack). Add an additive "app-author" layer: English modifier aliases on `View`, a blessed signal-style state path re-exported through `cvkg::prelude`, a copy-paste counter quickstart in README, and feature-gating/hiding of stub components. Existing Norse names remain as aliases/deprecated wrappers, not removals, until a major version.

**Tech Stack:** Rust 2024 workspace, `cvkg-core` View trait, `cvkg-macros` (`#[View]`/`view_component`), `cvkg-vdom` signals, `cvkg-components` prelude, `cargo test --workspace --lib --tests --no-fail-fast`, `cargo clippy --workspace --all-targets --no-deps`.

## Global Constraints

- **No breaking removals in 0.x:** Norse method/component names remain callable; add English names and deprecation notes, do not delete existing public APIs.
- **No new `#[allow(...)]`:** fix warnings properly.
- **One blessed state story in docs/examples:** `cvkg::prelude` exports one recommended reactive path; low-level `State/Binding/AppState` remain available but are not the on-ramp.
- **App-first docs:** README first runnable example is a stateful counter < 40 lines; architecture diagram moves below quickstart.
- **Verification:** every task runs `cargo fmt --all --check`, relevant `cargo test -p <crate>`, and final `cargo clippy --workspace --all-targets --no-deps` + full workspace tests.
- **UX regression lens:** every new example/API must have a "first 30 seconds" check: can a React/Dioxus user identify entry point, state update, and render loop without reading engine internals.

## Design Lenses (required)

- **`$writing-plans`:** bite-sized TDD tasks, exact paths/commands, no hand-waving; each task produces verifiable behavior.
- **`$redesign-existing-projects`:** scan → diagnose → fix. No rewrite; preserve engine power. Add an app-author on-ramp over existing low-level contracts; keep Norse APIs working.
- **`$uxaudit`:** optimize first-30-seconds discoverability, naming clarity, getting-started flow, and stateful example quality. Treat confusing naming/stub discoverability as UX issues, not just docs debt.

> **Repo note:** `docs/superpowers/plans/` is matched by `.gitignore` (`plans/`). Force-add with `git add -f ...` if the plan should be tracked, or move it to `docs/guides/` for versioned docs.

---

## File Structure

| File | Responsibility |
|---|---|
| Modify: `cvkg-core/src/view.rs` | Add English-first modifier aliases (`glass`, `glow`, `clip`, `shatter`, `shared_element`) delegating to existing Norse methods. Keep Norse methods. |
| Modify: `cvkg/src/lib.rs` | Re-export blessed state/signal API in prelude; add app-author docs; keep existing exports. |
| Modify: `cvkg-components/src/prelude.rs` | Ensure English names are the primary documented exports; Norse aliases remain. |
| Modify: `cvkg-components/src/advanced.rs` | Gate stub components behind `experimental-stubs` feature or mark clearly; remove dead fields/warnings. |
| Modify: `cvkg-components/Cargo.toml` | Add `experimental-stubs` feature (off by default). |
| Modify: `README.md` | Add "5-minute counter" quickstart before architecture; add "For React/Dioxus users" mapping table. |
| Create: `cvkg/examples/counter.rs` | Minimal stateful counter example using blessed on-ramp. |
| Create: `docs/guides/react-dioxus-migration.md` | Concept mapping: React/Dioxus -> CVKG. |
| Test: `cvkg-core/tests/view_english_aliases.rs` | Verifies English aliases compile and produce same modifier types. |
| Test: `cvkg/tests/prelude_counter.rs` (or example compile test) | Verifies counter/on-ramp compiles. |

---

### Task 1: English-first View Modifier Aliases

**Files:**
- Modify: `cvkg-core/src/view.rs`
- Test: `cvkg-core/tests/view_english_aliases.rs`

**Interfaces:**
- Consumes: existing `View` trait, `FrostedGlassModifier`, `NeonGlowModifier`, `GeometricClipModifier`, `FragmentModifier`, `SharedElementModifier`, `ModifiedView`.
- Produces: `fn glass(...)`, `fn glow(...)`, `fn clip(...)`, `fn shatter(...)`, `fn shared_element(...)` on `View` with same signatures/return types as Norse equivalents.

- [ ] **Step 1: Write the failing test**

Create `cvkg-core/tests/view_english_aliases.rs`:

```rust
use cvkg_core::{Rect, Renderer, Size, SizeProposal, View};

#[derive(Clone)]
struct Dummy;
impl View for Dummy {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body { unreachable!() }
    fn render(&self, _: &mut dyn Renderer, _: Rect) {}
    fn intrinsic_size(&self, _: &mut dyn Renderer, _: SizeProposal) -> Size { Size::ZERO }
}

#[test]
fn english_aliases_compile() {
    let _ = Dummy.glass(8.0, 1.0, 0.5);
    let _ = Dummy.glow("#ff00ff", 4.0, 1.0);
    let _ = Dummy.clip(0.5, 0.0);
    let _ = Dummy.shatter(8, 1.0);
    let _ = Dummy.shared_element("hero");
}

#[test]
fn english_aliases_match_norse_types() {
    fn takes_glass<M>(_: cvkg_core::ModifiedView<Dummy, M>) {}
    let _ = |v: Dummy| {
        // Both should return ModifiedView<Dummy, FrostedGlassModifier>
        let a = v.clone().bifrost(8.0, 1.0, 0.5);
        let b = v.glass(8.0, 1.0, 0.5);
        takes_glass(a);
        takes_glass(b);
    };
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p cvkg-core --test view_english_aliases -v`
Expected: FAIL with "no method named `glass` found..."

- [ ] **Step 3: Write minimal implementation**

In `cvkg-core/src/view.rs`, add English aliases after Norse methods (keep Norse methods unchanged):

```rust
    /// English alias for [`View::bifrost`]. Applies a frosted-glass blur effect.
    fn glass(
        self,
        blur: f32,
        saturation: f32,
        opacity: f32,
    ) -> ModifiedView<Self, FrostedGlassModifier> {
        self.bifrost(blur, saturation, opacity)
    }

    /// English alias for [`View::gungnir`]. Applies a neon/glow effect.
    fn glow(
        self,
        color: impl Into<String>,
        radius: f32,
        intensity: f32,
    ) -> ModifiedView<Self, NeonGlowModifier> {
        self.gungnir(color, radius, intensity)
    }

    /// English alias for [`View::mjolnir_slice`]. Applies a geometric clip.
    fn clip(self, angle: f32, offset: f32) -> ModifiedView<Self, GeometricClipModifier> {
        self.mjolnir_slice(angle, offset)
    }

    /// English alias for [`View::mjolnir_shatter`]. Applies a shatter transition.
    fn shatter(self, pieces: u32, force: f32) -> ModifiedView<Self, FragmentModifier> {
        self.mjolnir_shatter(pieces, force)
    }

    /// English alias for [`View::bifrost_bridge`]. Marks a shared-element transition.
    fn shared_element(self, id: impl Into<String>) -> ModifiedView<Self, SharedElementModifier> {
        self.bifrost_bridge(id)
    }
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test -p cvkg-core --test view_english_aliases -v`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add cvkg-core/src/view.rs cvkg-core/tests/view_english_aliases.rs
git commit -m "feat(core): add English View modifier aliases"
```

---

### Task 2: Blessed State On-Ramp in Prelude

**Files:**
- Modify: `cvkg/src/lib.rs`
- Test: `cvkg/tests/prelude_state.rs`

**Interfaces:**
- Consumes: `cvkg_vdom::signals::{create_signal, create_effect, Signal}` (actual API in `cvkg-vdom/src/signals.rs`).
- Produces: `cvkg::prelude::{create_signal, create_effect, Signal, use_signal}`; `use_signal` is a Dioxus-friendly convenience wrapper returning `Signal<T>`.

- [ ] **Step 1: Write the failing test**

Create `cvkg/tests/prelude_state.rs`:

```rust
use cvkg::prelude::*;

#[test]
fn prelude_exports_blessed_state() {
    // Blessed path: Dioxus-familiar signal handle.
    let count = use_signal(|| 0_i32);
    assert_eq!(count.get(), 0);
    count.set(1);
    assert_eq!(count.get(), 1);
}

#[test]
fn prelude_exports_solid_style_signal() {
    let (count, set_count) = create_signal(0_i32);
    assert_eq!(count(), 0);
    set_count(2);
    assert_eq!(count(), 2);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p cvkg --test prelude_state -v`
Expected: FAIL with unresolved import/method (until wired).

- [ ] **Step 3: Write minimal implementation**

In `cvkg/src/lib.rs`, add a convenience wrapper in `pub mod prelude` (or a small module re-exported by prelude). Inspect `cvkg-vdom/src/signals.rs` confirms `Signal::new/get/set` and `create_signal/create_effect` exist.

```rust
    // === Blessed reactive state (React/Dioxus-style on-ramp) ===
    // Use these for app state. Low-level State/Binding remain available for engine authors.
    pub use cvkg_vdom::signals::{create_effect, create_signal, Signal};

    /// Dioxus-familiar alias: returns a `Signal<T>` handle.
    /// Equivalent to `Signal::new(initial())`.
    pub fn use_signal<T: Clone + 'static>(initial: impl FnOnce() -> T) -> Signal<T> {
        Signal::new(initial())
    }
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test -p cvkg --test prelude_state -v`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add cvkg/src/lib.rs cvkg/tests/prelude_state.rs
git commit -m "feat(prelude): export blessed signal state on-ramp"
```

---

### Task 3: App-First README Quickstart

**Files:**
- Modify: `README.md`
- Create: `cvkg/examples/counter.rs`

**Interfaces:**
- Consumes: `cvkg::prelude::*`, blessed signal API from Task 2, `NativeRenderer::run`.
- Produces: copy-paste counter example in README and `cvkg/examples/counter.rs`.

- [ ] **Step 1: Write the failing example compile test**

Run: `cargo check -p cvkg --example counter`
Expected: FAIL with "no example target named `counter`" (or missing file).

- [ ] **Step 2: Create the counter example**

Create `cvkg/examples/counter.rs`:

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

Adapt the exact signal/read/set API to the real `cvkg_vdom::signals` API discovered in Task 2. The example must compile.

- [ ] **Step 3: Run example check**

Run: `cargo check -p cvkg --example counter`
Expected: PASS

- [ ] **Step 4: Update README**

Edit `README.md`: insert an "App-First Quickstart" section before the architecture mermaid, containing the counter example and a React/Dioxus mapping table:

```markdown
## App-First Quickstart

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

### For React / Dioxus Users

| React / Dioxus | CVKG |
|---|---|
| `useState` / `use_signal` | `use_signal` / `Signal<T>` |
| JSX / RSX | `View` trait + builder children |
| `onClick` | `Button::new(label, move || ...)` |
| `className` / style | `.padding()`, `.background()`, `.glass()` |
| component function | `impl View for MyComponent` or `view_component!` macro |
```

Keep the existing architecture mermaid below it under "Architecture".

- [ ] **Step 5: Commit**

```bash
git add README.md cvkg/examples/counter.rs
git commit -m "docs: add app-first counter quickstart for React/Dioxus users"
```

---

### Task 4: Hide Stub Components Behind Feature Gate

**Files:**
- Modify: `cvkg-components/Cargo.toml`
- Modify: `cvkg-components/src/advanced.rs`
- Modify: `cvkg-components/src/lib.rs` / `cvkg-components/src/prelude.rs` (only if these stubs are re-exported; verify first)
- Test: `cargo check -p cvkg-components` and `cargo check -p cvkg-components --features experimental-stubs`

**Interfaces:**
- Produces: stub components `GullinStat/RatatoKey/HuginContextMenu/SkollTime/HatiSwipe` compiled only with `experimental-stubs` feature; default build excludes them from discoverable surface.

- [ ] **Step 1: Confirm re-exports and baseline**

Run:
- `rg -rn "GullinStat|RatatoKey|HuginContextMenu|SkollTime|HatiSwipe" cvkg-components/src`
- `cargo check -p cvkg-components --no-default-features`
Expected: stubs found only in `advanced.rs` (confirm before gating); baseline check passes.

- [ ] **Step 2: Add feature**

In `cvkg-components/Cargo.toml`:

```toml
[features]
default = []
experimental-stubs = []
```

- [ ] **Step 3: Gate stubs**

In `cvkg-components/src/advanced.rs`, wrap each stub struct and its `impl`/`Default`/helpers with `#[cfg(feature = "experimental-stubs")]`. Remove `#[allow(dead_code)]` on stub fields by deleting the dead stub code behind the gate (preferred) or by making fields used in the gated impl. Do not add new `#[allow]`.

If `advanced` itself is publicly exported, confirm no default-build docs/examples depend on these five names; if they do, update them to non-stub components.

- [ ] **Step 4: Verify**

Run:
- `cargo check -p cvkg-components`
- `cargo check -p cvkg-components --features experimental-stubs`
- `cargo test -p cvkg-components --lib`
- `rg -rn "#\[allow\(dead_code\)\]" cvkg-components/src/advanced.rs` (should not grow)
Expected: all PASS; no new dead_code allows.

- [ ] **Step 5: Commit**

```bash
git add cvkg-components/Cargo.toml cvkg-components/src/advanced.rs cvkg-components/src/lib.rs cvkg-components/src/prelude.rs
git commit -m "feat(components): gate stub components behind experimental-stubs"
```

---

### Task 5: Migration Guide

**Files:**
- Create: `docs/guides/react-dioxus-migration.md`

- [ ] **Step 1: Write guide with concrete mappings**

```markdown
# React / Dioxus → CVKG Migration Guide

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

CVKG has Norse-themed names in engine internals. The app-author prelude exposes English names. Prefer: `glass()` not `bifrost()`, `glow()` not `gungnir()`, `Tabs` not `BifrostTabs`.

## When You Need Low-Level Control

Drop to `render(&mut dyn Renderer, Rect)` for custom drawing. This is equivalent to a canvas/custom painter - use sparingly.
```

- [ ] **Step 2: Verify links/paths referenced exist**

Run: `rg -n "counter.rs|prelude" docs/guides/react-dioxus-migration.md`
Expected: references match real files.

- [ ] **Step 3: Commit**

```bash
git add docs/guides/react-dioxus-migration.md
git commit -m "docs: add React/Dioxus migration guide"
```

---

### Task 6: Verification & UX Regression Pass

**Files:**
- No code changes unless regressions found.
- Test: workspace gates.

- [ ] **Step 1: Format/lint/test**

Run:
- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets --no-deps`
- `cargo test --workspace --lib --tests --no-fail-fast`
Expected: all pass, 0 clippy warnings.

- [ ] **Step 2: App-author smoke checks**

Run:
- `cargo check -p cvkg --example counter`
- `cargo check -p cvkg --example declarative_dashboard`
Expected: PASS.

- [ ] **Step 3: UX regression checklist (uxaudit lens, manual)**

Record in plan PR/commit note:
- First 30 seconds: README shows runnable counter before architecture.
- One blessed state path: docs use `use_signal`/`Signal`, not mixed `State/Binding/AppState`.
- English-first: modifier examples use `glass/glow/clip/shatter/shared_element`.
- No stub discoverability in default build: experimental stubs gated.
- No broken existing Norse API: Norse methods still compile.
- Discoverability: a React/Dioxus user can find state, event, and render entry points from README without reading engine internals.

- [ ] **Step 4: Commit verification note (if needed)**

```bash
git add -A
git commit -m "chore: verify React/Dioxus adoption on-ramp"
```

---

## Deferred / Follow-up (explicit, not in this plan)

These findings from the adoption-friction review are real but deferred to avoid risky 0.x breakage; track as separate issues/plans:

| Finding | Why deferred | Follow-up |
|---|---|---|
| **Fat `View` trait** | Splitting trait/moving methods is breaking for impls and bounds. | Design additive `ViewExt`/sealed helper traits or 0.2 migration; keep `View` thin for core, modifiers via extension traits. |
| **Mutually-exclusive `gpu/native/web` feature gate** | Changing default/features can break existing builds; compile_error is intentional. | **Partially addressed:** README + migration guide now show explicit feature selection. Still deferred: starter templates / default-feature change (needs semver decision). |
| **Two state models deep unification** (`State/Binding/AppState` vs vdom signals) | Engine internals rely on both; removal is breaking. | Keep Task 2 blessed-path docs; plan gradual adapter/deprecation only after signal runtime covers engine use cases. |
| **Thin props/hooks layer** | `view_component!` macro exists but ergonomics need design. | **Partially addressed:** migration guide has props-style `impl View` example and blessed-state pattern. Still deferred: `#[component]`/macro ergonomics pass after signal runtime stabilizes. |
| **Stub component deletion** | Some may become real; deletion is breaking if anyone enabled them. | After `experimental-stubs` cycle, either implement or remove in next breaking release with changelog. |
