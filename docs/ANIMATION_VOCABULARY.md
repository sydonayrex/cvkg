# CVKG Animation Vocabulary

**Version:** 1.0
**Status:** Active
**Scope:** All CVKG component `render()` methods, animation callbacks, and spring-based transitions.

---

## Physics Parameters

All CVKG animations use spring physics defined by `SpringParams` (in `cvkg-anim` and mirrored in `cvkg-core::spring` with `From` conversions):

- `stiffness` — how strongly the spring pulls toward target (N/m equivalent)
- `damping` — how much oscillation is absorbed (0 = no damping, 1 = critical)
- `mass` — virtual weight of the animated property (higher = slower, heavier feel)

Duration is emergent from these parameters — no hardcoded durations.

---

## Standard Presets

| Preset | Stiffness | Damping | Mass | Effective Duration | Use For |
|--------|-----------|---------|------|-------------------|---------|
| `snappy` | 800 | 30 | 0.4 | ~150ms | Button press, toggle, tooltip, chevron rotate |
| `fluid` | 400 | 22 | 0.5 | ~200ms | Hover enter, tab switch, dropdown open, focus ring |
| `heavy` | 200 | 18 | 0.8 | ~300ms | Modal open, drawer slide, panel expand, toast enter |
| `bouncy` | 300 | 12 | 0.6 | ~400ms | Error shake, achievement unlock, playful transitions |

Defined in `Theme::motion` field as `MotionScale { snappy, fluid, heavy, bouncy }`.

---

## Interaction-to-Animation Mapping

### Button / Interactive Controls
| Interaction | Preset | Rationale |
|-------------|-------|-----------|
| Press (mouse down) | snappy | Immediate tactile feedback |
| Release (mouse up) | snappy | Quick return to rest |
| Hover enter | fluid | Subtle awareness, not jarring |
| Hover exit | fluid | Gentle fade |
| Focus ring appear | fluid | Draw attention without startling |
| Disabled state transition | snappy | Instant clarity |

### Overlay / Sheet / Modal
| Interaction | Preset | Rationale |
|-------------|-------|-----------|
| Open / appear | heavy | Authoritative entrance, sense of weight |
| Close / dismiss | snappy | Fast removal, user expects quick exit |
| Backdrop fade in | fluid | Smooth context shift |
| Backdrop fade out | snappy | Quick cleanup |

### Tab Bar / Navigation
| Interaction | Preset | Rationale |
|-------------|-------|-----------|
| Indicator slide | fluid | Spatial continuity, track user's eye |
| Tab content crossfade | fluid | Smooth content replacement |
| Navigate back | snappy | Quick dismissal |

### List / Table
| Interaction | Preset | Rationale |
|-------------|-------|-----------|
| Item entrance (stagger) | snappy | Fast list population, 30-50ms stagger |
| Item hover | fluid | Subtle highlight |
| Item selection | snappy | Instant confirmation |
| Delete / remove | snappy | Fast cleanup |
| Reorder / drag | heavy | Sense of weight while dragging |
| Drop into place | bouncy | Satisfying settle |

### Toast / Notification
| Interaction | Preset | Rationale |
|-------------|-------|-----------|
| Enter | heavy | Attention-grabbing, must be noticed |
| Auto-dismiss countdown | — | No animation, just timer |
| Manual dismiss | snappy | Quick removal |
| Stack reordering | fluid | Smooth repositioning |

### Form / Input
| Interaction | Preset | Rationale |
|-------------|-------|-----------|
| Focus enter | fluid | Smooth transition to active state |
| Focus exit | snappy | Quick deactivation |
| Validation error appear | bouncy | Draw attention to error |
| Validation success appear | snappy | Quick confirmation |
| Character counter update | — | No animation, just text change |

---

## Interaction routing

```mermaid
graph TD
    Event["Interaction state change"] --> Kind{"Category"}
    Kind -->|Press / release / toggle / disabled| Snappy["snappy<br/>800 / 30 / 0.4"]
    Kind -->|Hover / focus / tab indicator / crossfade| Fluid["fluid<br/>400 / 22 / 0.5"]
    Kind -->|Modal open / toast enter / drag| Heavy["heavy<br/>200 / 18 / 0.8"]
    Kind -->|Error shake / drop settle| Bouncy["bouncy<br/>300 / 12 / 0.6"]
    Snappy --> Reduce{"reduce_motion?"}
    Fluid --> Reduce
    Heavy --> Reduce
    Bouncy --> Reduce
    Reduce -->|Yes| Snap["Snap to target<br/>no interpolation"]
    Reduce -->|No| Spring["SpringSolver::tick(delta_time)<br/>request_redraw while unsettled"]

    classDef decision fill:#2b2116,stroke:#f5c451,color:#f7ecd8
    classDef preset fill:#0d4a4f,stroke:#33ffff,color:#e8f0f7
    classDef out fill:#18202b,stroke:#3a4552,color:#c9d4e0
    class Kind,Reduce decision
    class Snappy,Fluid,Heavy,Bouncy preset
    class Event,Snap,Spring out
```

---

## Implementation Rules

1. **Use the named presets.** Call `cvkg_anim::SpringParams::{snappy|fluid|heavy|bouncy}()`, or read the matching field from `cvkg_themes::Theme.motion` (`MotionScale`).
2. **Never hardcode spring params** in component render methods.
3. **Match the table above**. If your interaction isn't listed, use `fluid` as default.
4. **Stagger list items** at 30-50ms intervals using `theme::motion::snappy`.
5. **Exit animations** should be shorter than enter (~60-70% of enter duration).
6. **When in doubt**, use `fluid`. It's the safest default.

---

## Reduced Motion

When `AccessibilityOverrides.reduce_motion` is true:
- Replace all spring animations with instant transitions (value = target, no interpolation)
- Skip stagger delays
- Disable parallax, bounce, and decorative motion
- Keep essential state changes (focus rings, error indicators) but make them instant

---

## Motion Gate (enforced)

Every animated component must declare a `cvkg_anim::MotionIntent` at the call site:

| Intent | Job |
|---|---|
| `GuideAttention` | Direct the viewer's attention to a key action or affordance |
| `CommunicateState` | Communicate loading, success, error, press, open/closed |
| `PreserveContinuity` | Preserve spatial continuity across layout or navigation changes |
| `Decorative` | Fails the gate — removes the motion (snaps to end value) |

- Components in `cvkg-components` use `spring_hook::motion_gate(intent)`, which consults `MotionIntent::is_justified()` and backs `MotionGate::suppresses_motion()`, `effective_duration()`, and `tick_gated_spring()`. Direct `cvkg_core::is_reduced_motion()` calls in component production code are rejected by `scripts/check_motion_gate.py` in CI.
- `cvkg_anim::ActiveAnimation::with_intent(animation, intent)` enforces the same gate when an animation is evaluated: unjustified or reduced-motion animations snap to `end_val`.
- `Animation::effective_duration(reduced_motion)` returns zero under reduced motion.

---

## Procedural Shorts / Beat Clock

For code-rendered procedural shorts, `cvkg-anim::direction` and `cvkg-anim::cut`
provide the directing clock:

- `Beat` records an observable change (`actor`, `verb`, `object`, `visible_change`) with integer `start_frame..end_frame` bounds; `BeatTable::validate()` rejects empty fields, zero-length, overlapping or out-of-order beats.
- `Shot` binds a `BeatTable`, an `Animation` and a declared `MotionIntent` to a local integer frame clock; `evaluate_frame()` seeks the animation deterministically from the beat's local progress.
- `ScreeningHarness` places shots on a global integer frame clock, fires `Soundtrack` cues via `cvkg_core::play_sound`, and supports `ScreeningMode::{Normal, Muted, AudioOnly}` for screening.
- See `docs/procedural-motion-design.md` for the full directing method and QA checklist.

---

## How to Add a New Preset

1. Add variant to `MotionScale` struct in `cvkg-themes/src/lib.rs`
2. Add constructor to `SpringParams` in `cvkg-anim/src/lib.rs` and its mirror in `cvkg-core/src/spring.rs`
3. Document it in this file
4. Add test in `cvkg-components/tests/animation_test.rs`
5. Get design steward approval (see `docs/DESIGN_STEWARD.md`)

---

*Last updated: 2026-12-31*