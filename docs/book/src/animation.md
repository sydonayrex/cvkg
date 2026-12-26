# Animation and motion

CVKG animates UI state changes with RK4 spring physics (`cvkg-anim`) rather than
fixed-duration tweens, so motion retains velocity when a target changes
mid-flight.

## Springs

```rust
use cvkg_anim::{SpringParams, SpringSolver};

let mut solver = SpringSolver::new(SpringParams::snappy(), 1.0, 0.0); // params, target, current
let value = solver.tick(1.0 / 60.0);
```

`SpringParams` provides four presets (`snappy`, `fluid`, `heavy`, `bouncy`) that
match `Theme::motion`. `cvkg_core::spring::SpringParams` mirrors the same values
with `From` conversions between the two types.

The four presets settle at different speeds and overshoot amounts (sampled from
`SpringSolver` at 50ms intervals, target = 1.0):

```mermaid
xychart-beta
    title "Spring preset response (target = 1.0, 50ms steps)"
    x-axis ["0ms", "50ms", "100ms", "150ms", "200ms", "250ms", "300ms", "350ms", "400ms"]
    y-axis "progress" 0 --> 1.3
    line [0, 0.73, 0.99, 1.01, 1.0, 1.0, 1.0, 1.0, 1.0]
    line [0, 0.47, 0.89, 1.01, 1.02, 1.01, 1.0, 1.0, 1.0]
    line [0, 0.21, 0.56, 0.83, 0.98, 1.03, 1.04, 1.03, 1.01]
    line [0, 0.42, 0.99, 1.21, 1.14, 1.02, 0.96, 0.97, 0.99]
```

Series order: `snappy`, `fluid`, `heavy`, `bouncy`. `snappy` reaches the target
around 100ms; `bouncy` overshoots to ~1.21 at 150ms before settling.

For components, the shared `use_spring` hook in `cvkg_components::spring_hook`
handles solver persistence, `renderer.delta_time()`, and `request_redraw()`:

```rust
use cvkg_components::spring_hook::{spring_hash, use_spring};

let frame = use_spring(
    spring_hash(state_hash, "hover"),
    cvkg_anim::SpringParams::fluid(),
    target,
    renderer.delta_time(),
    renderer,
);
let progress = frame.value;
```

```mermaid
graph LR
    State["Interaction state<br/>hover / press / focus / mount"] --> Hook["use_spring<br/>persistent solver by hash"]
    Clock["Renderer::delta_time"] --> Hook
    Hook --> Solver["SpringSolver<br/>RK4 + reduce_motion"]
    Solver --> Frame["SpringFrame<br/>value + animating"]
    Frame --> Redraw["request_redraw while animating<br/>about_to_wait checks has_active_springs"]
    Frame --> View["View::render<br/>transform / opacity / Style::blend"]

    classDef input fill:#0d4a4f,stroke:#33ffff,color:#e8f0f7
    classDef core fill:#1b2733,stroke:#33ffff,color:#e8f0f7
    classDef sink fill:#18202b,stroke:#3a4552,color:#c9d4e0
    class State,Clock input
    class Hook,Solver core
    class Frame,Redraw,View sink
```

## Motion presets and triggers

`cvkg-components` exposes a `Motion` vocabulary with named presets. Calling
`.play()` drives progress automatically per frame:

```rust
use cvkg::prelude::*;

let motion = Motion::fade_in(Text::new("Hello")).play();
let explicit = Motion::new(Text::new("Hello"), MotionPreset::SlideUp).play();
```

Declarative triggers bind a `TriggerSpring` to pointer or lifecycle state:

```rust
use cvkg::prelude::*;

let view = Button::new("Hover me", || {})
    .on_hover(TriggerSpring::hover_scale())
    .on_enter(TriggerSpring::enter());
```

The full interaction-to-preset mapping is in `docs/ANIMATION_VOCABULARY.md`.

## Reduced motion

`cvkg_core::is_reduced_motion()` checks the OS preference, and
`NO_ANIMATIONS=1` disables motion for tests and CI. `SpringSolver` snaps to its
target when reduced motion is enabled, so most components do not need to branch.
Time-based transitions and `Style::blend()` also settle immediately.

## Physics-based effects

`cvkg-physics` adds rigid-body simulation for shatter and particle effects:

```bash
cargo run -p cvkg --features native --example physics_3d_demo
cargo run -p cvkg --features native --example shatter_demo
```

## Performance

- Animate only layout-affecting values that participate in damage tracking.
- Prefer springs over per-frame allocations.
- The `daw_perf` and `interactive_daw` examples exercise high-frame-rate
  animation workloads.

Next: [Testing](testing.md).
