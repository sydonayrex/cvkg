# Procedural Motion Design in CVKG

Two disciplines govern CVKG's procedural animation and short-film work:
**directing an observable change**, and **justifying every motion**.

## 1. Direct the observable change first

Before building a shot or an animated component, write the beat down in
observable terms. Feelings ("she feels human", "it feels premium") are not
animatable; verbs against objects are.

| Field | Question | Example |
|---|---|---|
| Character / actor | What acts? | Mechanical hand |
| Verb | What does it do? | Measure, then open |
| Object of attention | On what? | An apple, then a falling seed |
| Visible change | What can a viewer see change? | Fingers close to the apple's width; later they open unprompted |
| Frame / time | At which integer frame? | `f=120` hold, `f=180` release |

Rules:

1. **Cut before polishing a room.** Assemble inexpensive frames at the delivery
   frame rate with the intended soundtrack. Keep a recap, reaction, or payoff
   only if it adds information the previous shot could not give.
2. **Separate source actions from editorial order.** A shot owns its local time,
   camera, and performance. The cut owns its position and duration. A music cue
   may belong to the global clock while a key contact belongs to the actor's
   local clock; for a reordered cut, verify both.
3. **Give each repeated image a different job.** The same object or face should
   reveal something new on its return, not simply repeat.
4. **Screen the result.** Play the rough cut muted: can a viewer say what the
   actor wanted, what it did, and what changed? Then listen without picture for
   clipped tails, repeated cues, or a cadence arriving before the gesture.

In code, a beat is a `cvkg_anim::Beat` in a `BeatTable`, with integer frame
bounds (`start_frame..end_frame`), an optional global-clock `cut_offset_frames`,
and a required `visible_change` (the director makes it observable).
`BeatTable::validate` rejects empty fields, zero-length, overlapping, or
out-of-order beats. `cvkg_anim::Shot` binds a `BeatTable` to an `Animation` and
evaluates it deterministically from beat progress on a local integer frame
clock; `ScreeningHarness` places shots on a global frame clock, fires
`Soundtrack` cues through `cvkg_core::play_sound`, and supports `Muted` /
`AudioOnly` screening. `demo_procedural_short()` is a runnable example.

## 2. Motion must earn its frames

Every animation in CVKG must do at least one of three jobs:

- **Guide attention** (onboarding, key action, focus ring)
- **Communicate state** (loading, success, error, press, open/closed)
- **Preserve spatial continuity** (shared-element or navigation transition)

If it does none of these, remove it. Decoration is not a purpose.

Additional constraints:

- **Accessibility:** respect `cvkg_core::is_reduced_motion()`; effective
  animation duration collapses to zero (`effective_duration`) and beats hold
  their end state without movement.
- **Performance:** prefer responsiveness over smoothness. Animate transform and
  opacity, not layout properties (`width`, `height`, `top`, `left`).
- **Restraint:** no infinite loops without a state to communicate; keep list
  stagger ≤ 0.1s; avoid animating large/full-viewport containers.

`cvkg_anim::MotionIntent` is declared at the call site, not inferred from the
`Animation` enum variant. `cvkg_components::spring_hook::motion_gate(intent)`
(and `tick_gated_spring` / `use_gated_spring`) enforces `is_justified()` plus
reduced motion across `cvkg-components`; `cvkg_anim::ActiveAnimation::with_intent`
enforces the same gate for the animation engine. CI runs
`scripts/check_motion_gate.py` to prevent bypasses.

## 3. QA gate

Before shipping a procedural scene or animated component:

- [ ] Every beat has an actor, verb, object of attention, visible change, and integer frame.
- [ ] Source-local time and cut-global time both check out after any reordering.
- [ ] Rough cut screened muted, then audio-only; no clipped tails or early cadences.
- [ ] Each animation passes `is_justified()` and collapses cleanly under reduced motion.
- [ ] No layout-property animation, decorative infinite loops, or excessive stagger.
