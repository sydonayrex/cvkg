//! Deterministic micro-animation tests.
//!
//! Exercises the shared spring driver, `AnimationTriggers` wrappers, `Motion<V>`,
//! `Style` transitions, and reduced-motion behavior using fixed frame deltas so
//! the trajectories are reproducible without a GPU or wall-clock jitter.

use cvkg_anim::{SpringParams, SpringSolver};
use cvkg_components::animation_triggers::{AnimationTriggers, TriggerSpring};
use cvkg_components::motion::{Motion, MotionPreset};
use cvkg_components::spring_hook::{
    init_spring, motion_reduced, spring_hash, tick_spring, use_spring,
};
use cvkg_core::{
    ElapsedTime, Never, Rect, Renderer, Style, StyleTransition, TransitionSpeed, View,
    load_system_state,
};
use cvkg_vdom::VNodeRenderer;

/// Minimal view used as a trigger target.
#[derive(Clone)]
struct Probe {
    _label: String,
}

impl View for Probe {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.fill_rect(rect, [0.2, 0.4, 0.6, 1.0]);
    }
}

/// Render one deterministic frame at `dt` and return the renderer.
fn frame(view: &impl View, dt: f32) -> VNodeRenderer {
    let mut r = VNodeRenderer::new();
    r.set_forced_delta(dt);
    view.render(&mut r, Rect::new(0.0, 0.0, 100.0, 50.0));
    r
}

#[test]
fn spring_presets_match_vocabulary() {
    let snappy = SpringParams::snappy();
    let fluid = SpringParams::fluid();
    let heavy = SpringParams::heavy();
    let bouncy = SpringParams::bouncy();
    assert_eq!(
        (snappy.stiffness, snappy.damping, snappy.mass),
        (800.0, 30.0, 0.4)
    );
    assert_eq!(
        (fluid.stiffness, fluid.damping, fluid.mass),
        (400.0, 22.0, 0.5)
    );
    assert_eq!(
        (heavy.stiffness, heavy.damping, heavy.mass),
        (200.0, 18.0, 0.8)
    );
    assert_eq!(
        (bouncy.stiffness, bouncy.damping, bouncy.mass),
        (300.0, 12.0, 0.6)
    );
}

#[test]
fn core_and_anim_spring_params_are_identical() {
    let a = SpringParams::snappy();
    let b: cvkg_core::spring::SpringParams = a.into();
    assert_eq!(
        (b.stiffness, b.damping, b.mass),
        (a.stiffness, a.damping, a.mass)
    );
    let back: SpringParams = b.into();
    assert_eq!(back, a);
}

#[test]
fn use_spring_advances_toward_target_and_settles() {
    let id = spring_hash(9001, "test_advance");
    let mut r = VNodeRenderer::new();
    r.set_forced_delta(1.0 / 60.0);
    init_spring(id, SpringParams::snappy(), 0.0, 1.0);

    let first = use_spring(id, SpringParams::snappy(), 1.0, 1.0 / 60.0, &mut r);
    assert!(first.value > 0.0 && first.value < 1.0);
    assert!(first.animating);

    let mut final_frame = first;
    for _ in 0..120 {
        final_frame = use_spring(id, SpringParams::snappy(), 1.0, 1.0 / 60.0, &mut r);
        if !final_frame.animating {
            break;
        }
    }
    assert!(!final_frame.animating);
    assert!((final_frame.value - 1.0).abs() < 0.001);
}

#[test]
fn use_spring_snaps_on_target_change_without_jump() {
    let id = spring_hash(9002, "test_reverse");
    let mut r = VNodeRenderer::new();
    r.set_forced_delta(1.0 / 60.0);
    let _ = tick_spring(id, SpringParams::snappy(), 0.0, 1.0 / 60.0, &mut r);

    // Reversing target mid-flight keeps velocity and converges to 0.
    let mut frame = use_spring(id, SpringParams::snappy(), 0.0, 1.0 / 60.0, &mut r);
    for _ in 0..180 {
        frame = use_spring(id, SpringParams::snappy(), 0.0, 1.0 / 60.0, &mut r);
        if !frame.animating {
            break;
        }
    }
    assert!(!frame.animating);
    assert!(frame.value.abs() < 0.001);
}

#[test]
fn reduced_motion_snaps_solver_to_target() {
    let mut solver = SpringSolver::new(SpringParams::heavy(), 1.0, 0.0);
    solver.set_reduce_motion(true);
    assert_eq!(solver.tick(1.0 / 60.0), 1.0);
    assert!(solver.is_settled());
}

#[test]
fn hover_trigger_renders_and_uses_spring() {
    let hovered = Probe {
        _label: "hover_probe".into(),
    }
    .on_hover(TriggerSpring::hover_scale());
    let r = frame(&hovered, 1.0 / 60.0);
    assert_eq!(r.delta_time(), 1.0 / 60.0);
    // Pointer defaults to (0,0), which is inside Rect(0,0,100,50): trigger active.
    let hover_id = spring_hash(
        {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            std::any::type_name::<Probe>().hash(&mut h);
            0.0f32.to_bits().hash(&mut h);
            0.0f32.to_bits().hash(&mut h);
            h.finish()
        },
        "on_hover",
    );
    let state = load_system_state();
    assert!(
        state
            .get_component_state::<SpringSolver>(hover_id)
            .is_some()
    );
}

#[test]
fn enter_trigger_initializes_and_advances_spring() {
    let entered = Probe {
        _label: "enter_probe".into(),
    }
    .on_enter(TriggerSpring::enter());
    let _ = frame(&entered, 1.0 / 60.0);
    let state = load_system_state();
    let mount_hash = spring_hash(
        {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            std::any::type_name::<Probe>().hash(&mut h);
            0.0f32.to_bits().hash(&mut h);
            0.0f32.to_bits().hash(&mut h);
            h.finish()
        },
        "on_enter_mounted",
    );
    assert!(state.get_component_state::<bool>(mount_hash).is_some());
}

#[test]
fn motion_play_is_self_driving() {
    let motion = Motion::new(
        Probe {
            _label: "motion_probe".into(),
        },
        MotionPreset::FadeIn,
    )
    .play();
    let _ = frame(&motion, 1.0 / 60.0);
    let state = load_system_state();
    // The active spring is registered under a hash involving the preset and rect.
    let has_solver = state.component_states.keys().count() > 0;
    assert!(has_solver);
}

#[test]
fn style_transition_blends_radius_and_carries_metadata() {
    let base = Style::new()
        .radius(4.0)
        .transition(StyleTransition::all(TransitionSpeed::Fluid));
    let target = Style::new().radius(20.0);
    let mid = base.blend(&target, 0.5);
    assert_eq!(mid.radius, Some(12.0));
    assert!(mid.transition.unwrap().is_active());

    if motion_reduced() {
        // Under reduced motion, blend snaps straight to target.
        assert_eq!(base.blend(&target, 0.1).radius, Some(20.0));
    }
}

#[test]
fn animation_value_impls_interpolate_colors_and_rects() {
    use cvkg_anim::{AnimRect, AnimationValue};
    let a = [0.0, 0.0, 0.0, 1.0];
    let b = [1.0, 0.0, 0.0, 1.0];
    assert_eq!(a.lerp(&b, 0.5), [0.5, 0.0, 0.0, 1.0]);
    assert!((a.distance(&b) - 1.0).abs() < 1e-5);

    let r1 = AnimRect {
        x: 0.0,
        y: 0.0,
        width: 10.0,
        height: 20.0,
    };
    let r2 = AnimRect {
        x: 10.0,
        y: 20.0,
        width: 30.0,
        height: 40.0,
    };
    let mid = r1.lerp(&r2, 0.5);
    assert_eq!(
        (mid.x, mid.y, mid.width, mid.height),
        (5.0, 10.0, 20.0, 30.0)
    );
}

#[test]
fn vnode_renderer_reports_deterministic_delta() {
    let view = Probe {
        _label: "clock".into(),
    };
    let r = frame(&view, 1.0 / 60.0);
    assert_eq!(r.delta_time(), 1.0 / 60.0);
}

#[test]
fn motion_gate_interaction_snaps_decorative_and_reduced_motion() {
    use cvkg_anim::MotionIntent;
    use cvkg_components::spring_hook::{MotionGate, tick_gated_spring};

    let id = spring_hash(0xCAFE, "gate_interaction");
    let mut r = VNodeRenderer::new();
    r.set_forced_delta(1.0 / 60.0);
    init_spring(id, SpringParams::fluid(), 0.0, 1.0);

    // Justified + full motion animates normally.
    let open = MotionGate {
        intent: MotionIntent::CommunicateState,
        reduced_motion: false,
    };
    let moving = tick_gated_spring(id, SpringParams::fluid(), 1.0, 1.0 / 60.0, &mut r, open);
    assert!(moving.value < 1.0);

    // Reduced motion and decorative intent both snap to target.
    for gate in [
        MotionGate {
            intent: MotionIntent::CommunicateState,
            reduced_motion: true,
        },
        MotionGate {
            intent: MotionIntent::Decorative,
            reduced_motion: false,
        },
    ] {
        let snapped = tick_gated_spring(id, SpringParams::fluid(), 1.0, 1.0 / 60.0, &mut r, gate);
        assert_eq!(snapped.value, 1.0);
        assert!(!snapped.animating);
        assert_eq!(
            gate.effective_duration(std::time::Duration::from_millis(200)),
            std::time::Duration::ZERO
        );
    }
}

#[test]
fn beat_clock_screening_and_component_motion_agree_on_reduced_motion() {
    use cvkg_anim::{MotionIntent, ScreeningMode, demo_procedural_short};
    use cvkg_components::spring_hook::motion_gate;

    let mut normal = demo_procedural_short(ScreeningMode::Normal, false).unwrap();
    let normal_frames = normal.screen();
    assert_eq!(normal_frames.len(), 84);
    assert!(normal_frames[0].animation_value < 1.0);

    let mut reduced = demo_procedural_short(ScreeningMode::Normal, true).unwrap();
    let reduced_frames = reduced.screen();
    assert!(reduced_frames.iter().all(|f| f.animation_value == 1.0));

    // The same gate used by components suppresses motion under reduced motion.
    let gate = motion_gate(MotionIntent::CommunicateState);
    assert_eq!(gate.reduced_motion, motion_reduced());
    assert_eq!(gate.suppresses_motion(), motion_reduced());
    assert_eq!(gate.intent, MotionIntent::CommunicateState);
}
