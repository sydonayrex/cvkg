//! Runnable procedural-short demo: beat-driven cut clock + soundtrack + motion gate.
//!
//! Run with: `cargo run -p cvkg-anim --example procedural_short_demo`

use cvkg_anim::{
    ScreeningMode, demo_procedural_short, screening_check_audio_only, screening_check_muted,
};

fn main() {
    let mut harness = demo_procedural_short(ScreeningMode::Normal, false)
        .expect("demo procedural short must construct");
    let frames = harness.screen();
    println!("normal frames: {}", frames.len());
    for frame in frames.iter().take(3) {
        if let Some(beat) = &frame.active_beat {
            println!(
                "frame {:>2} beat={}..{} value={:.2} change={}",
                frame.global_frame,
                beat.start_frame,
                beat.end_frame,
                frame.animation_value,
                beat.visible_change
            );
        }
    }

    let visible = screening_check_muted().expect("muted screening must report visible beats");
    println!("muted visible beats: {}", visible.len());
    for line in &visible {
        println!("  - {line}");
    }

    let heard = screening_check_audio_only().expect("audio-only screening must report cues");
    println!("audio-only cues: {}", heard.len());
    for line in &heard {
        println!("  - {line}");
    }

    let mut reduced = demo_procedural_short(ScreeningMode::Normal, true)
        .expect("reduced-motion demo must construct");
    let reduced_frames = reduced.screen();
    let snapped = reduced_frames
        .iter()
        .all(|f| (f.animation_value - 1.0).abs() < f32::EPSILON);
    println!("reduced motion snaps to end: {snapped}");
    assert!(snapped, "reduced motion must snap animation to end value");
}
