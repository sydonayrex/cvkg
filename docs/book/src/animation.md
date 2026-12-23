# Animation and motion

CVKG animates with spring physics (`cvkg-anim`) rather than fixed-duration
tweens, so motion follows momentum and settles naturally.

## Springs

```rust
use cvkg_anim::{Spring, SpringParams};

let spring = Spring::new(SpringParams::snappy(), 0.0, 220.0); // params, target, current
```

Springs can be attached to layout values (offset, scale, opacity) and are
advanced once per frame by the render loop.

## Motion presets

`cvkg-components` exposes a `Motion` vocabulary with named presets:

```rust
use cvkg::prelude::*;

let motion = Motion::fade_in(Text::new("Hello"));       // preset helper
let explicit = Motion::new(Text::new("Hello"), MotionPreset::SlideUp);
```

The full vocabulary is documented in `docs/ANIMATION_VOCABULARY.md`.

## Reduced motion

```rust
if cvkg_core::is_reduced_motion() {
    // skip the animation and render the final state
}
```

Springs in CVKG snap to their target under reduced motion at the solver level,
so components do not need to branch everywhere.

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
