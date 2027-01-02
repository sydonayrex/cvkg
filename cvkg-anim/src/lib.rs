//! Spring-physics animation engine for CVKG.
//!
//! Provides RK4 spring solvers, easing, keyframe/spring hybrids, momentum,
//! timelines, and scroll-linked progress drivers for UI motion.
//!
//! # CVKG Agentic Development Guidelines (v1.2)
//!
//! All AI agents contributing to this crate MUST follow ALL seven rules:
//!
//! ── Karpathy Guidelines (1–4) ────────────────────────────────────────────
//! 1. THINK FIRST     -- State assumptions. Surface ambiguity. Push back on complexity.
//! 2. STAY SIMPLE     -- Minimum code. No speculative features. No unasked-for abstractions.
//! 3. BE SURGICAL     -- Touch only what's required. Own your orphans. Don't improve neighbors.
//! 4. VERIFY GOALS    -- Turn tasks into checkable criteria. Loop until they pass. Never commit broken.
//!
//! ── CVKG Extended Protocols (5–7) ────────────────────────────────────────
//! 5. TRIPLE-PASS     -- Read the target, its surrounding context, and its full call graph
//!                      at least THREE TIMES before making any edit or revision.
//! 6. COMMENT ALL     -- Every major pub fn, unsafe block, and non-trivial algorithm in
//!                      every .rs/.ts/.h/.wgsl file MUST have a descriptive doc comment.
//!                      Comments describe WHY and WHAT CONTRACT, not HOW mechanically.
//! 7. MONITOR LOOPS   -- Check every tool call / command for progress every 30 seconds.
//!                      After 3 consecutive identical failures, stop, write BLOCKED.md,
//!                      and move to unblocked work. Never silently accept a broken state.
#![allow(
    clippy::needless_range_loop,
    clippy::too_many_arguments,
    clippy::manual_range_contains
)]

//! # Sleipnir Animation Engine
//!
//! Provides high-fidelity physics-based animation and transition systems for CVKG.

use std::sync::Arc;
use std::time::Duration;
pub mod advanced_particles;
pub mod behavior;
pub mod geometry;
pub mod growth;
pub mod particles;
pub mod shader_anim;
pub mod skeletal;
pub use particles::*;

pub mod momentum;
pub mod morph;
pub mod physics;

pub mod cut;
pub use cut::{
    RecordingAudioSink, ScreeningEvent, ScreeningHarness, ScreeningMode, Shot, ShotFrame,
    Soundtrack, SoundtrackCue, demo_procedural_short, screening_check_audio_only,
    screening_check_muted,
};
pub mod direction;
pub use direction::{Beat, BeatTable, MotionIntent, effective_animation_duration};
pub mod easing;
pub use easing::Easing;
pub mod spring_snap;

pub mod verlet;

/// Sleipnir spring parameters for the physics solver
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringParams {
    pub stiffness: f32,
    pub damping: f32,
    pub mass: f32,
}

impl SpringParams {
    /// Tactile press / release / toggle feedback (~150ms).
    pub fn snappy() -> Self {
        Self {
            stiffness: 800.0,
            damping: 30.0,
            mass: 0.4,
        }
    }
    /// Hover enter, tab switch, focus ring (~200ms).
    pub fn fluid() -> Self {
        Self {
            stiffness: 400.0,
            damping: 22.0,
            mass: 0.5,
        }
    }
    /// Modal open, drawer slide, panel expand (~300ms).
    pub fn heavy() -> Self {
        Self {
            stiffness: 200.0,
            damping: 18.0,
            mass: 0.8,
        }
    }
    /// Error shake, playful settle (~400ms).
    pub fn bouncy() -> Self {
        Self {
            stiffness: 300.0,
            damping: 12.0,
            mass: 0.6,
        }
    }
}

impl Default for SpringParams {
    fn default() -> Self {
        Self::fluid()
    }
}

impl From<cvkg_core::spring::SpringParams> for SpringParams {
    fn from(p: cvkg_core::spring::SpringParams) -> Self {
        Self {
            stiffness: p.stiffness,
            damping: p.damping,
            mass: p.mass,
        }
    }
}

impl From<SpringParams> for cvkg_core::spring::SpringParams {
    fn from(p: SpringParams) -> Self {
        Self {
            stiffness: p.stiffness,
            damping: p.damping,
            mass: p.mass,
        }
    }
}

/// A discrete keyframe in a hybrid animation path
#[derive(Debug, Clone, PartialEq)]
pub struct Keyframe {
    pub value: f32,
    pub time: Duration,
    pub easing: Easing,
}

/// High-level Animation Primitive
#[derive(Debug, Clone)]
pub enum Animation {
    /// No animation (instant)
    Ginnungagap,
    /// Linear animation
    Linear { duration: Duration },
    /// Organic spring animation
    Sleipnir(SpringParams),
    /// Hybrid: Keyframe path followed by a Spring settle
    Hybrid {
        keyframes: Vec<Keyframe>,
        settle: SpringParams,
    },
    /// Coordination: Multiple animations in parallel
    Parallel(Vec<Animation>),
    /// Coordination: Multiple animations in sequence
    Sequence(Vec<Animation>),
    /// Coordination: Staggered start for multiple animations
    Stagger {
        animations: Vec<Animation>,
        interval: Duration,
    },
    /// Bifrost transition (Glass-aware fade)
    BifrostFade { duration: Duration },
    /// Mjolnir transition (Geometric slice)
    MjolnirSlice { duration: Duration },
    /// Mjolnir transition (Physical shatter)
    MjolnirShatter {
        duration: Duration,
        pieces: u32,
        force: f32,
    },
    /// Inertial Momentum (Friction/Decay solver)
    Momentum {
        initial_velocity: f32,
        friction: f32,
    },
}

impl Animation {
    /// Effective duration after the reduced-motion gate (zero when reduced).
    ///
    /// Motion purpose is not inferred from the variant; use
    /// [`ActiveAnimation::with_intent`] / [`MotionIntent`] at the call site.
    pub fn effective_duration(&self, reduced_motion: bool) -> Duration {
        let base = match self {
            Animation::Ginnungagap | Animation::Sleipnir(_) | Animation::Momentum { .. } => {
                Duration::ZERO
            }
            Animation::Linear { duration }
            | Animation::BifrostFade { duration }
            | Animation::MjolnirSlice { duration }
            | Animation::MjolnirShatter { duration, .. } => *duration,
            Animation::Hybrid { keyframes, .. } => {
                keyframes.last().map_or(Duration::ZERO, |k| k.time)
            }
            Animation::Parallel(parts) | Animation::Sequence(parts) => parts
                .iter()
                .map(|p| p.effective_duration(reduced_motion))
                .max()
                .unwrap_or(Duration::ZERO),
            Animation::Stagger {
                animations,
                interval,
            } => {
                let n = animations.len().saturating_sub(1) as u32;
                let max_part = animations
                    .iter()
                    .map(|p| p.effective_duration(reduced_motion))
                    .max()
                    .unwrap_or(Duration::ZERO);
                max_part.saturating_add(interval.saturating_mul(n))
            }
        };
        direction::effective_animation_duration(base, reduced_motion)
    }
}

/// Abstract driver for animation progress (Time-based or Scroll/Scalar-based)
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProgressDriver {
    Time(Duration),
    Scalar(f32),
}

impl ProgressDriver {
    pub fn delta_time_secs(&self) -> f32 {
        match self {
            ProgressDriver::Time(dt) => dt.as_secs_f32(),
            ProgressDriver::Scalar(ds) => *ds, // Use scalar diff as "dt" for generic progression
        }
    }
}

/// Tactile "Rubber Banding" utility for scroll/drag physics.
/// Maps an unbounded input value to a bounded range with elastic resistance.
pub struct RubberBand {
    /// Minimum bound of the valid range
    pub min: f32,
    /// Maximum bound of the valid range
    pub max: f32,
    /// Resistance constant (higher = stiffer)
    pub constant: f32,
}

impl RubberBand {
    /// Create a new RubberBand solver with default resistance.
    pub fn new(min: f32, max: f32) -> Self {
        Self {
            min,
            max,
            constant: 0.55,
        }
    }

    /// Calculate the resisted value for an input that may exceed bounds.
    pub fn solve(&self, input: f32) -> f32 {
        if input < self.min {
            self.min - self.apply_resistance(self.min - input)
        } else if input > self.max {
            self.max + self.apply_resistance(input - self.max)
        } else {
            input
        }
    }

    fn apply_resistance(&self, delta: f32) -> f32 {
        // A zero/non-finite constant would divide by zero or produce NaN.
        // The limit as c -> 0 of atan(c*delta)/c is delta.
        if !self.constant.is_finite() || self.constant.abs() < 1e-6 {
            return delta;
        }
        // Logarithmic resistance similar to iOS/WebKit
        (delta * self.constant).atan() * (1.0 / self.constant)
    }
}

/// Motion controller that handles lifecycle events and state transitions.
pub struct Motion {
    /// The target animation sequence or spring
    pub animation: Animation,
    /// Callback triggered when the animation starts
    pub on_start: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Callback triggered when the physics settle at the target
    pub on_settle: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Callback triggered if the animation is interrupted by a new target
    pub on_interrupt: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl Motion {
    /// Create a new Motion controller for an animation.
    pub fn new(animation: Animation) -> Self {
        Self {
            animation,
            on_start: None,
            on_settle: None,
            on_interrupt: None,
        }
    }
}

/// SpringSolver implements a 4th-order Runge-Kutta (RK4) integration for springs.
/// This provides superior stability for high-fidelity interactive motion.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringSolver {
    params: SpringParams,
    target: f32,
    state: SolverState,
    /// When true, tick() snaps to target instantly (accessibility: reduce motion).
    reduce_motion: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct SolverState {
    x: f32,
    v: f32,
}

impl SpringSolver {
    /// Create a new solver with a target value and starting state.
    pub fn new(params: SpringParams, target: f32, current: f32) -> Self {
        Self {
            params,
            target,
            state: SolverState { x: current, v: 0.0 },
            reduce_motion: false,
        }
    }

    pub fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    /// Set the starting velocity for the solver.
    pub fn with_velocity(mut self, velocity: f32) -> Self {
        self.state.v = velocity;
        self
    }

    /// Set the reduce-motion flag. When true, tick() snaps to target instantly.
    pub fn set_reduce_motion(&mut self, reduce: bool) {
        self.reduce_motion = reduce;
    }

    /// Advance the simulation by dt seconds using RK4 integration.
    /// When reduce_motion is enabled, snaps to target value instantly.
    pub fn tick(&mut self, dt: f32) -> f32 {
        // A stalled or bogus frame delta must not poison the solver state.
        if !dt.is_finite() || dt <= 0.0 {
            return self.state.x;
        }
        if self.reduce_motion {
            self.state.x = self.target;
            self.state.v = 0.0;
            return self.state.x;
        }
        // Substep long frames so a stiff spring cannot blow up after a hitch.
        // Clamp dt to the maximum total sub-stepped window so extreme hitches
        // cannot produce oversized step_dt values.
        const MAX_STEP: f32 = 1.0 / 60.0;
        const MAX_STEPS: u32 = 16;
        let clamped_dt = dt.min(MAX_STEP * MAX_STEPS as f32);
        let steps = ((clamped_dt / MAX_STEP).ceil() as u32).clamp(1, MAX_STEPS);
        let step_dt = clamped_dt / steps as f32;
        for _ in 0..steps {
            self.integrate(step_dt);
        }
        self.state.x
    }

    /// One RK4 step of the spring ODE.
    fn integrate(&mut self, dt: f32) {
        let a = self.evaluate(self.state, 0.0, SolverState { x: 0.0, v: 0.0 });
        let b = self.evaluate(self.state, dt * 0.5, a);
        let c = self.evaluate(self.state, dt * 0.5, b);
        let d = self.evaluate(self.state, dt, c);

        let dxdt = 1.0 / 6.0 * (a.x + 2.0 * (b.x + c.x) + d.x);
        let dvdt = 1.0 / 6.0 * (a.v + 2.0 * (b.v + c.v) + d.v);

        self.state.x += dxdt * dt;
        self.state.v += dvdt * dt;
    }

    fn evaluate(&self, initial: SolverState, dt: f32, d: SolverState) -> SolverState {
        let state = SolverState {
            x: initial.x + d.x * dt,
            v: initial.v + d.v * dt,
        };
        let force =
            -self.params.stiffness * (state.x - self.target) - self.params.damping * state.v;
        // Protect against division by zero; mass must be positive.
        let mass = self.params.mass.max(0.001);
        SolverState {
            x: state.v,
            v: force / mass,
        }
    }

    /// Current spring position; useful for frame-indexed deterministic seeking.
    pub fn position(&self) -> f32 {
        self.state.x
    }

    pub fn is_settled(&self) -> bool {
        (self.state.x - self.target).abs() < 0.001 && self.state.v.abs() < 0.001
    }
}

/// Active animation state tracker
#[derive(Debug, Clone)]
pub struct ActiveAnimation {
    pub animation: Animation,
    pub elapsed: Duration,
    pub is_finished: bool,
    pub current_value: f32,

    // Internal state for complex animations
    solver: Option<SpringSolver>,
    /// Persisted decay solver for `Animation::Momentum` so velocity/position
    /// carry across ticks (re-creating it each frame would reset the
    /// integration and kill the inertial glide).
    decay: Option<crate::momentum::DecaySolver>,
    child_states: Vec<ActiveAnimation>,
    current_index: usize,
    /// Caller-declared purpose; when set, unjustified motion snaps to its end value.
    intent: Option<MotionIntent>,
    /// When true, effective animation duration collapses to zero.
    reduced_motion: bool,
}

impl ActiveAnimation {
    pub fn new(animation: Animation) -> Self {
        Self {
            animation,
            elapsed: Duration::ZERO,
            is_finished: false,
            current_value: 0.0,
            solver: None,
            decay: None,
            child_states: Vec::new(),
            current_index: 0,
            intent: None,
            reduced_motion: false,
        }
    }

    /// Create an animation bound to a caller-declared motion purpose.
    ///
    /// Unjustified (`MotionIntent::Decorative`) motion is rejected by snapping
    /// immediately to `end_val` instead of animating.
    pub fn with_intent(animation: Animation, intent: MotionIntent) -> Self {
        let mut active = Self::new(animation);
        active.intent = Some(intent);
        active
    }

    /// Apply the reduced-motion gate to this animation and its children.
    pub fn set_reduced_motion(&mut self, reduced_motion: bool) {
        self.reduced_motion = reduced_motion;
        for child in &mut self.child_states {
            child.set_reduced_motion(reduced_motion);
        }
    }

    /// Effective duration under the caller's intent and reduced-motion gate.
    pub fn effective_duration(&self) -> Duration {
        if self.reduced_motion || self.intent.is_some_and(|i| !i.is_justified()) {
            Duration::ZERO
        } else {
            self.animation.effective_duration(false)
        }
    }

    pub fn update(&mut self, dt: ProgressDriver, start_val: f32, end_val: f32) -> f32 {
        if self.is_finished {
            return end_val;
        }
        if self.reduced_motion || self.intent.is_some_and(|i| !i.is_justified()) {
            self.is_finished = true;
            self.current_value = end_val;
            return end_val;
        }

        match dt {
            ProgressDriver::Time(duration) => {
                self.elapsed += duration;
            }
            ProgressDriver::Scalar(t) => {
                // Scalar directly controls absolute progress timeline instead of elapsed time.
                // We'll map elapsed time strictly to the scalar seconds.

                // RESTRICTION: Scroll Timelines (Scalar) only apply to Keyframe/Linear animations.
                // If this is a physics animation (Sleipnir, Momentum, etc.), we ignore the scalar scrub.
                match &self.animation {
                    Animation::Linear { .. }
                    | Animation::Hybrid { .. }
                    | Animation::BifrostFade { .. }
                    | Animation::MjolnirSlice { .. } => {
                        self.elapsed = Duration::from_secs_f32(t);
                    }
                    _ => {
                        return self.current_value; // Ignore scroll scrubbing on physics!
                    }
                }
            }
        }

        let dt_secs = dt.delta_time_secs();
        let t = self.elapsed.as_secs_f32();

        match &self.animation {
            Animation::Ginnungagap => {
                self.is_finished = true;
                self.current_value = end_val;
            }
            Animation::Linear { duration } => {
                let d = duration.as_secs_f32();
                if t >= d {
                    self.is_finished = true;
                    self.current_value = end_val;
                } else {
                    self.current_value = start_val + (end_val - start_val) * (t / d);
                }
            }
            Animation::Sleipnir(params) => {
                let solver = self
                    .solver
                    .get_or_insert_with(|| SpringSolver::new(*params, end_val, start_val));
                // Retarget a persistent solver when the requested end value changes.
                solver.set_target(end_val);
                self.current_value = solver.tick(dt_secs);
                if solver.is_settled() {
                    self.is_finished = true;
                }
            }
            Animation::Sequence(anims) => {
                if self.current_index >= anims.len() {
                    self.is_finished = true;
                    self.current_value = end_val;
                } else {
                    if self.child_states.is_empty() {
                        self.child_states = anims
                            .iter()
                            .map(|a| ActiveAnimation::new(a.clone()))
                            .collect();
                    }

                    let child = &mut self.child_states[self.current_index];
                    self.current_value = child.update(dt, start_val, end_val);

                    if child.is_finished {
                        self.current_index += 1;
                        if self.current_index >= anims.len() {
                            self.is_finished = true;
                        }
                    }
                }
            }
            Animation::Parallel(anims) => {
                if self.child_states.is_empty() {
                    self.child_states = anims
                        .iter()
                        .map(|a| ActiveAnimation::new(a.clone()))
                        .collect();
                }

                let mut all_finished = true;
                let mut sum_val = 0.0;
                for child in &mut self.child_states {
                    sum_val += child.update(dt, start_val, end_val);
                    if !child.is_finished {
                        all_finished = false;
                    }
                }

                self.current_value = if !anims.is_empty() {
                    sum_val / anims.len() as f32
                } else {
                    end_val
                };
                if all_finished {
                    self.is_finished = true;
                }
            }
            Animation::Hybrid { keyframes, settle } => {
                // Phase 1: Walk through keyframes in order.
                if self.current_index < keyframes.len() {
                    let prev_value = if self.current_index == 0 {
                        start_val
                    } else {
                        keyframes[self.current_index - 1].value
                    };

                    let kf = &keyframes[self.current_index];
                    let kf_start_time = if self.current_index == 0 {
                        0.0
                    } else {
                        keyframes[self.current_index - 1].time.as_secs_f32()
                    };
                    let kf_end_time = kf.time.as_secs_f32();
                    let kf_duration = (kf_end_time - kf_start_time).max(0.001);
                    let local_t = ((t - kf_start_time) / kf_duration).clamp(0.0, 1.0);
                    let eased_t = kf.easing.evaluate(local_t);

                    self.current_value = prev_value + (kf.value - prev_value) * eased_t;

                    if local_t >= 1.0 {
                        self.current_index += 1;
                        if self.current_index >= keyframes.len() {
                            self.solver =
                                Some(SpringSolver::new(*settle, end_val, self.current_value));
                        }
                    }
                } else {
                    let solver = self.solver.get_or_insert_with(|| {
                        SpringSolver::new(*settle, end_val, self.current_value)
                    });
                    solver.set_target(end_val);
                    self.current_value = solver.tick(dt_secs);
                    if solver.is_settled() {
                        self.is_finished = true;
                    }
                }
            }
            Animation::Stagger {
                animations,
                interval,
            } => {
                if self.child_states.is_empty() {
                    self.child_states = animations
                        .iter()
                        .map(|a| ActiveAnimation::new(a.clone()))
                        .collect();
                }

                let interval_secs = interval.as_secs_f32();
                let mut all_finished = true;
                let mut sum_val = 0.0;

                for (i, child) in self.child_states.iter_mut().enumerate() {
                    let delay = interval_secs * i as f32;
                    if t >= delay {
                        sum_val += child.update(dt, start_val, end_val);
                    } else {
                        // Unstarted children must still contribute their initial
                        // value, otherwise they drag the average toward zero.
                        child.current_value = start_val;
                        sum_val += start_val;
                    }
                    if !child.is_finished {
                        all_finished = false;
                    }
                }

                self.current_value = if !animations.is_empty() {
                    sum_val / animations.len() as f32
                } else {
                    end_val
                };
                if all_finished {
                    self.is_finished = true;
                }
            }
            Animation::BifrostFade { duration } => {
                let d = duration.as_secs_f32();
                if t >= d {
                    self.is_finished = true;
                    self.current_value = end_val;
                } else {
                    let progress = (t / d).clamp(0.0, 1.0);
                    let base_t = Easing::EaseInOut.evaluate(progress);
                    let fade_factor = if progress < 0.5 {
                        1.0 - 2.0 * progress
                    } else {
                        2.0 * progress - 1.0
                    };
                    let opacity = 0.5 + 0.5 * fade_factor;
                    self.current_value = start_val + (end_val - start_val) * base_t * opacity;
                }
            }
            Animation::MjolnirSlice { duration } => {
                let d = duration.as_secs_f32();
                if t >= d {
                    self.is_finished = true;
                    self.current_value = end_val;
                } else {
                    let progress = Easing::EaseInOut.evaluate((t / d).clamp(0.0, 1.0));
                    self.current_value = start_val + (end_val - start_val) * progress;
                }
            }
            Animation::MjolnirShatter {
                duration,
                pieces,
                force,
            } => {
                let piece_count = (*pieces as usize).max(1);
                let force_val = *force;
                let stiff = force_val.max(1.0) * 10.0;

                if self.child_states.is_empty() {
                    for i in 0..piece_count {
                        let offset = ((i as f32 + 1.0) / piece_count as f32) * force_val * 0.1;
                        let piece_start = end_val + offset * (if i % 2 == 0 { 1.0 } else { -1.0 });
                        let params = SpringParams {
                            stiffness: stiff,
                            damping: 8.0,
                            mass: 1.0,
                        };
                        let mut child = ActiveAnimation::new(Animation::Sleipnir(params));
                        child.solver = Some(SpringSolver::new(params, end_val, piece_start));
                        self.child_states.push(child);
                    }
                }

                let total_d = duration.as_secs_f32();
                if t >= total_d {
                    self.is_finished = true;
                    self.current_value = end_val;
                    for child in &mut self.child_states {
                        child.is_finished = true;
                        child.current_value = end_val;
                    }
                } else {
                    let mut sum_val = 0.0;
                    let mut all_finished = true;
                    for child in &mut self.child_states {
                        // P0-1: a child registered without a solver must not
                        // abort the whole composition tick. Keep its current
                        // value and treat it as already settled.
                        let Some(solver) = child.solver.as_mut() else {
                            continue;
                        };
                        child.current_value = solver.tick(dt_secs);
                        if !solver.is_settled() {
                            all_finished = false;
                        }
                        sum_val += child.current_value;
                    }
                    self.current_value = if piece_count > 0 {
                        sum_val / piece_count as f32
                    } else {
                        end_val
                    };
                    if all_finished {
                        self.is_finished = true;
                    }
                }
            }
            Animation::Momentum {
                initial_velocity,
                friction,
            } => {
                // Advance the decay simulation using DecaySolver from momentum.rs
                // to calculate inertial momentum progress.
                //
                // The solver MUST persist across ticks so its velocity/position
                // integrate frame-to-frame. Re-creating it every tick (the old
                // code) reset velocity to `initial_velocity` and position to
                // `current_value` each frame, collapsing the inertial glide into
                // a plain constant-velocity step.
                let solver = self.decay.get_or_insert_with(|| {
                    crate::momentum::DecaySolver::new(
                        *initial_velocity,
                        *friction,
                        self.current_value,
                    )
                });
                self.current_value = solver.tick(dt_secs);
                if solver.velocity.abs() < 0.1 {
                    self.is_finished = true;
                }
            }
        }
        self.current_value
    }
}

pub trait AnimationValue: Sized + Clone + PartialEq {
    fn lerp(&self, other: &Self, t: f32) -> Self;
    fn distance(&self, other: &Self) -> f32;
}

impl AnimationValue for f32 {
    fn lerp(&self, other: &Self, t: f32) -> Self {
        self + (other - self) * t
    }
    fn distance(&self, other: &Self) -> f32 {
        (self - other).abs()
    }
}

impl AnimationValue for [f32; 4] {
    fn lerp(&self, other: &Self, t: f32) -> Self {
        std::array::from_fn(|i| self[i] + (other[i] - self[i]) * t)
    }
    fn distance(&self, other: &Self) -> f32 {
        self.iter()
            .zip(other.iter())
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>()
            .sqrt()
    }
}

impl AnimationValue for [f32; 2] {
    fn lerp(&self, other: &Self, t: f32) -> Self {
        std::array::from_fn(|i| self[i] + (other[i] - self[i]) * t)
    }
    fn distance(&self, other: &Self) -> f32 {
        self.iter()
            .zip(other.iter())
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f32>()
            .sqrt()
    }
}

/// Runtime rectangle used by layout-driven animations.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AnimRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl AnimationValue for AnimRect {
    fn lerp(&self, other: &Self, t: f32) -> Self {
        Self {
            x: self.x.lerp(&other.x, t),
            y: self.y.lerp(&other.y, t),
            width: self.width.lerp(&other.width, t),
            height: self.height.lerp(&other.height, t),
        }
    }
    fn distance(&self, other: &Self) -> f32 {
        [self.x, self.y, self.width, self.height].distance(&[
            other.x,
            other.y,
            other.width,
            other.height,
        ])
    }
}

// ── English aliases for Norse-named animation types ──
/// Standard English alias of [`RunicParticle`].
pub type Particle = RunicParticle;
/// Standard English alias of [`RunicEmitter`].
pub type Emitter = RunicEmitter;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rubber_band_solving() {
        let rb = RubberBand::new(0.0, 100.0);

        // Inside bounds
        assert_eq!(rb.solve(50.0), 50.0);

        // Above bounds
        let over = rb.solve(150.0);
        assert!(over > 100.0);
        assert!(over < 150.0); // Resistance applied

        // Below bounds
        let under = rb.solve(-50.0);
        assert!(under < 0.0);
        assert!(under > -50.0); // Resistance applied
    }

    #[test]
    fn test_sleipnir_solver_convergence() {
        let params = SpringParams::snappy();
        let mut solver = SpringSolver::new(params, 100.0, 0.0);

        // Initial state
        assert!(!solver.is_settled());

        // Simulate some ticks
        for _ in 0..100 {
            solver.tick(0.016);
        }

        assert!(solver.is_settled());
        assert!((solver.state.x - 100.0).abs() < 0.01);
    }

    #[test]
    fn test_animation_sequence_execution() {
        let anims = vec![
            Animation::Linear {
                duration: Duration::from_millis(100),
            },
            Animation::Linear {
                duration: Duration::from_millis(100),
            },
        ];
        let mut active = ActiveAnimation::new(Animation::Sequence(anims));

        // Update first animation halfway
        active.update(ProgressDriver::Time(Duration::from_millis(50)), 0.0, 100.0);
        assert!(!active.is_finished);
        assert_eq!(active.current_index, 0);

        // Complete first animation
        active.update(ProgressDriver::Time(Duration::from_millis(60)), 0.0, 100.0);
        assert!(!active.is_finished);
        assert_eq!(active.current_index, 1);

        // Complete second animation
        active.update(ProgressDriver::Time(Duration::from_millis(100)), 0.0, 100.0);
        assert!(active.is_finished);
    }

    #[test]
    fn test_momentum_integrates_across_frames() {
        // Regression test for bug A1: `Animation::Momentum` used to
        // re-create the `DecaySolver` on every tick, which reset the
        // velocity and start position each frame. That collapsed the inertial
        // glide into a plain constant-velocity step and the value never
        // settled. The solver must persist across ticks.
        let mut active = ActiveAnimation::new(Animation::Momentum {
            initial_velocity: 200.0,
            friction: 0.9,
        });

        let dt = Duration::from_millis(16); // ~60Hz
        let start = 0.0;
        let end = 1000.0; // unattainable target-free glide

        // Sample the advance per frame.
        let mut prev = start;
        let mut first_step = 0.0_f32;
        let mut last_step = 0.0_f32;
        let mut last = start;
        for i in 0..40 {
            let v = active.update(ProgressDriver::Time(dt), start, end);
            let step = (v - prev).abs();
            if i == 0 {
                first_step = step;
            }
            last_step = step;
            last = v;
            prev = v;
        }

        // (1) The first frame must integrate one tick of the initial
        // velocity: ~200 * 0.016 = 3.2, not the old broken
        // per-frame value that re-seeded every tick.
        assert!(
            first_step > 1.0 && first_step < 8.0,
            "first-frame advance should reflect initial velocity (~3.2), got {first_step}"
        );

        // (2) THE KEY REGRESSION: with the old bug the solver was
        // re-created every tick, so `current_value` only ever advanced
        // by a single frame's constant step and never accumulated. The
        // fixed version integrates across frames, so after 40 frames it
        // has travelled far beyond one frame's worth.
        let one_frame = first_step;
        assert!(
            last > one_frame * 5.0,
            "momentum must accumulate across frames (regression A1), last={last}, one_frame={one_frame}"
        );

        // (3) With friction the per-frame step tapers (inertial decay):
        // the final-frame step must be smaller than the first-frame step.
        assert!(
            last_step < first_step,
            "momentum step should taper with friction, first={first_step}, last={last_step}"
        );

        // (4) Over a long run it must settle (velocity decays below 0.1).
        for _ in 0..2000 {
            active.update(ProgressDriver::Time(dt), start, end);
            if active.is_finished {
                break;
            }
        }
        assert!(
            active.is_finished,
            "momentum animation should finish once velocity decays"
        );
    }
}

#[cfg(test)]
mod spring_guard_tests {
    use super::{SpringParams, SpringSolver};

    #[test]
    fn non_finite_or_negative_dt_is_ignored() {
        let mut solver = SpringSolver::new(SpringParams::fluid(), 10.0, 0.0);
        assert_eq!(solver.tick(f32::NAN), 0.0);
        assert_eq!(solver.tick(f32::INFINITY), 0.0);
        assert_eq!(solver.tick(-0.5), 0.0);
        assert!(!solver.is_settled());
    }
}

#[cfg(test)]
mod stability_tests {
    use super::{SpringParams, SpringSolver};
    use crate::easing::Easing;

    #[test]
    fn long_frames_stay_stable() {
        let mut solver = SpringSolver::new(SpringParams::snappy(), 100.0, 0.0);
        for _ in 0..240 {
            let x = solver.tick(0.25);
            assert!(x.is_finite(), "spring diverged: {x}");
        }
        assert!((solver.tick(1.0 / 60.0) - 100.0).abs() < 1.0);
    }

    #[test]
    fn one_easing_type_is_exported() {
        // The root re-export and the easing module are the same type now.
        let root: super::Easing = Easing::EaseIn;
        assert_eq!(root.evaluate(0.5), Easing::EaseIn.evaluate(0.5));
        // Cubic, CSS-compatible: 0.5^3.
        assert!((root.evaluate(0.5) - 0.125).abs() < 1e-6);
    }
}

#[cfg(test)]
mod audit_regression_tests {
    use super::*;
    use crate::spring_snap::{HapticBinding, SpringSnapEvent};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn stagger_average_includes_unstarted_children_at_start_value() {
        let mut active = ActiveAnimation::new(Animation::Stagger {
            animations: vec![
                Animation::Linear {
                    duration: Duration::from_millis(100),
                },
                Animation::Linear {
                    duration: Duration::from_millis(100),
                },
            ],
            interval: Duration::from_millis(1000),
        });
        let v = active.update(ProgressDriver::Time(Duration::from_millis(1)), 10.0, 20.0);
        // Child 0 just started near 10; child 1 has not started and must also
        // contribute 10, so the average must stay near 10 (not ~5).
        assert!(
            v >= 9.9,
            "stagger average should include pending children, got {v}"
        );
    }

    #[test]
    fn sleipnir_retargets_persistent_solver() {
        let mut active = ActiveAnimation::new(Animation::Sleipnir(SpringParams::snappy()));
        let dt = ProgressDriver::Time(Duration::from_millis(16));
        for _ in 0..3 {
            active.update(dt, 0.0, 100.0);
        }
        // Retarget to a negative end value before the solver has settled.
        for _ in 0..240 {
            active.update(dt, 0.0, -100.0);
        }
        assert!(
            active.current_value < -90.0,
            "spring solver should follow retargeted end value, got {}",
            active.current_value
        );
    }

    #[test]
    fn haptic_binding_respects_enabled_flags() {
        let count = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&count);
        let binding = HapticBinding::default().with_callback(Arc::new(move |_e| {
            counter.fetch_add(1, Ordering::SeqCst);
        }));
        binding.process(SpringSnapEvent::Overshoot { depth: 0.5 });
        binding.process(SpringSnapEvent::DirectionChange { velocity: -1.0 });
        assert_eq!(count.load(Ordering::SeqCst), 0);
        binding.process(SpringSnapEvent::CrossedTarget);
        assert_eq!(count.load(Ordering::SeqCst), 1);
        binding.process(SpringSnapEvent::None);
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn path_morpher_degenerate_paths_do_not_hang_or_panic() {
        use crate::morph::{PathCommand, PathMorpher};
        use crate::physics::Vec3;
        let from = vec![PathCommand::MoveTo(Vec3::new(0.0, 0.0, 0.0))];
        let to = vec![
            PathCommand::MoveTo(Vec3::new(1.0, 0.0, 0.0)),
            PathCommand::LineTo(Vec3::new(2.0, 0.0, 0.0)),
        ];
        let morpher = PathMorpher::new(from, to);
        let out = morpher.lerp(0.5);
        assert!(!out.is_empty());
    }

    #[test]
    fn runic_emitter_non_positive_spawn_rate_is_safe() {
        let mut emitter = RunicEmitter::new(cvkg_core::Rect::new(0.0, 0.0, 100.0, 100.0));
        emitter.spawn_rate = 0.0;
        emitter.update(Duration::from_secs(1));
        emitter.spawn_rate = -5.0;
        emitter.update(Duration::from_secs(1));
        assert!(emitter.particles.is_empty());
    }

    #[test]
    fn rubber_band_zero_constant_and_decay_negative_dt_are_safe() {
        let rb = RubberBand {
            min: 0.0,
            max: 100.0,
            constant: 0.0,
        };
        let v = rb.solve(150.0);
        assert!(v.is_finite());
        assert!((v - 150.0).abs() < 1e-4);

        let mut decay = crate::momentum::DecaySolver::new(100.0, 0.95, 5.0);
        assert_eq!(decay.tick(-1.0), 5.0);
        assert_eq!(decay.tick(f32::NAN), 5.0);
    }

    #[test]
    fn ragdoll_blend_half_converges_to_half_not_quarter() {
        let mut blender = skeletal::RagdollBlender::new(1);
        blender.set_animated(&[(glam::Vec3::ZERO, glam::Quat::IDENTITY)]);
        blender.set_physics(&[(glam::Vec3::X, glam::Quat::IDENTITY)]);
        blender.blend(0.5);
        for _ in 0..300 {
            blender.update(0.016);
        }
        let x = blender.output()[0].0.x;
        assert!((x - 0.5).abs() < 0.05, "expected half blend, got x={x}");
    }

    #[test]
    fn terrain_erosion_retains_water_on_flat_ground() {
        let w = 4;
        let h = 4;
        let hm = vec![1.0; w * h];
        let hardness = vec![1.0; w * h]; // no dissolution, flat terrain
        let mut erosion =
            geometry::TerrainErosion::new(w, h, hm, hardness, 0.5, 0.1, 1.0, 0.1, 0.0, 0.0, 1.0);
        erosion.step();
        let total: f32 = erosion.water.iter().sum();
        assert!(
            total > 0.0,
            "flat terrain should not lose all water, total={total}"
        );
    }

    #[test]
    fn vegetation_wind_handles_instances_appended_via_mut() {
        let mut wind = geometry::VegetationWind::from_positions(
            geometry::WindParams::default(),
            &[glam::Vec2::ZERO],
            0.2,
            1.0,
        );
        wind.instances_mut().push(geometry::WindInstance {
            position: glam::Vec2::new(5.0, 5.0),
            phase_offset: 1.0,
            stiffness: 0.2,
            height: 1.0,
        });
        let offsets = wind.update(0.016);
        assert_eq!(offsets.len(), 2);
    }

    #[test]
    fn vat_zero_frames_playback_is_safe() {
        let vat = shader_anim::VertexAnimationTexture::new(0, 4, &[], &[], 1.0);
        let frame = vat.playback(0.5);
        assert_eq!(frame.frame_index, 0);
        assert_eq!(frame.blend, 0.0);
    }
}

#[cfg(test)]
mod advanced_particle_audit_tests {
    use super::advanced_particles::*;
    use std::time::Duration;

    #[test]
    fn soa_particle_zero_spawn_rate_and_zero_initial_life_are_safe() {
        let mut sys = SoaParticleSystem::new(8);
        sys.spawn_rate = 0.0;
        sys.update(Duration::from_millis(16));
        assert_eq!(sys.count, 0);

        sys.active = false;
        sys.spawn(1.0, 2.0, 0.0, 0.0, 0.0, [1.0; 4], 1.0);
        sys.update(Duration::from_millis(16));
        // Dead immediately or normalized safely; no NaN values remain.
        assert!(sys.count == 0 || (sys.r[0].is_finite() && sys.scale[0].is_finite()));
    }

    #[test]
    fn spring_solver_clamps_extreme_dt() {
        let mut solver = super::SpringSolver::new(super::SpringParams::default(), 0.0, 100.0);
        let pos = solver.tick(1000.0);
        assert!(pos.is_finite(), "huge dt must not blow up spring: {pos}");
        let pos_nan = solver.tick(f32::NAN);
        assert_eq!(pos_nan, pos);
        let pos_neg = solver.tick(-1.0);
        assert_eq!(pos_neg, pos);
    }
}
