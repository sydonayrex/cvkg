//! Observable-beat direction and motion-purpose auditing.
//!
//! Separates a shot's local action frames from the cut's global placement and
//! makes the "motion must earn its frames" rule checkable in code.

use std::time::Duration;

/// One observable change performed by an actor in a procedural shot.
///
/// Write the change before building the shot: a verb against an object plus the
/// visible difference a viewer can point to, with integer frame bounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Beat {
    /// The actor (character, hand, component) that performs the action.
    pub actor: String,
    /// The action verb (e.g. "measure", "release", "catch").
    pub verb: String,
    /// The object the action is directed at.
    pub object: String,
    /// The observable difference on screen; must not be empty or a feeling.
    pub visible_change: String,
    /// First frame of the action in the shot's local frame clock (inclusive).
    pub start_frame: u32,
    /// First frame after the action in the shot's local frame clock (exclusive).
    pub end_frame: u32,
}

impl Beat {
    /// Create a beat with explicit local integer frame bounds.
    pub fn new(
        actor: impl Into<String>,
        verb: impl Into<String>,
        object: impl Into<String>,
        visible_change: impl Into<String>,
        start_frame: u32,
        end_frame: u32,
    ) -> Self {
        Self {
            actor: actor.into(),
            verb: verb.into(),
            object: object.into(),
            visible_change: visible_change.into(),
            start_frame,
            end_frame,
        }
    }

    /// Length of the beat in local frames.
    pub fn length_frames(&self) -> u32 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    /// Whether the beat has all required fields and a positive integer duration.
    ///
    /// Observable-ness itself is a directing discipline (see
    /// `docs/procedural-motion-design.md`); this checks that the fields are
    /// populated and the frame bounds are non-degenerate.
    pub fn is_valid(&self) -> bool {
        !self.actor.trim().is_empty()
            && !self.verb.trim().is_empty()
            && !self.object.trim().is_empty()
            && !self.visible_change.trim().is_empty()
            && self.start_frame < self.end_frame
    }

    /// Normalized local progress (0..=1) at `frame` on the shot's local clock.
    pub fn local_progress_at(&self, frame: u32) -> f32 {
        let len = self.length_frames();
        if len == 0 {
            return 1.0;
        }
        (frame.saturating_sub(self.start_frame) as f32 / len as f32).clamp(0.0, 1.0)
    }
}

/// An ordered cut of beats sharing one delivery frame rate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeatTable {
    /// Delivery frame rate used to convert beat frames into durations.
    pub fps: u32,
    /// Ordered beats in source-local frame time.
    pub beats: Vec<Beat>,
    /// Where this shot begins on the cut's global frame clock.
    pub cut_offset_frames: u32,
}

impl BeatTable {
    /// Create a beat table at `fps` with `cut_offset_frames` global placement.
    pub fn new(fps: u32, cut_offset_frames: u32) -> Self {
        Self {
            fps: fps.max(1),
            beats: Vec::new(),
            cut_offset_frames,
        }
    }

    /// Append a beat to the source-local sequence.
    pub fn push(&mut self, beat: Beat) {
        self.beats.push(beat);
    }

    /// Global frame at which a local `frame` lands after the cut is placed.
    pub fn global_frame(&self, frame: u32) -> u32 {
        self.cut_offset_frames.saturating_add(frame)
    }

    /// Duration of the table's source-local span.
    pub fn duration(&self) -> Duration {
        let end = self
            .beats
            .last()
            .map(|b| b.end_frame)
            .unwrap_or(self.cut_offset_frames);
        Duration::from_secs_f32(end as f32 / self.fps as f32)
    }

    /// Validate that all beats are observable, non-overlapping, and ordered.
    pub fn validate(&self) -> Result<(), String> {
        if self.fps == 0 {
            return Err("fps must be positive".into());
        }
        let mut prev_end = 0;
        for (i, beat) in self.beats.iter().enumerate() {
            if !beat.is_valid() {
                return Err(format!("beat {i} is not observable or has zero length"));
            }
            if beat.start_frame < prev_end {
                return Err(format!(
                    "beat {i} starts at {} before previous beat ends at {prev_end}",
                    beat.start_frame
                ));
            }
            prev_end = beat.end_frame;
        }
        Ok(())
    }

    /// Find the active beat at a local `frame`, if any.
    pub fn beat_at(&self, frame: u32) -> Option<&Beat> {
        self.beats
            .iter()
            .find(|b| frame >= b.start_frame && frame < b.end_frame)
    }
}

/// Why an animation exists. Decorative motion is not a valid purpose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MotionIntent {
    /// Direct the viewer's attention to a key action or affordance.
    GuideAttention,
    /// Communicate a state change (loading, success, error, press, open/closed).
    CommunicateState,
    /// Preserve spatial continuity across a layout or navigation change.
    PreserveContinuity,
    /// Purely decorative; fails the CVKG motion gate.
    Decorative,
}

impl MotionIntent {
    /// Whether this purpose earns the animation's frames.
    pub fn is_justified(self) -> bool {
        !matches!(self, Self::Decorative)
    }
}

/// Effective duration for an animation step, collapsed under reduced motion.
///
/// Motion purpose is declared by the caller (`MotionGate` / `ActiveAnimation::with_intent`),
/// not inferred from the `Animation` variant.

/// Effective animation duration after applying the reduced-motion gate.
/// Returns zero when `reduced_motion` is true so animations hold their end state.
pub fn effective_animation_duration(duration: Duration, reduced_motion: bool) -> Duration {
    if reduced_motion {
        Duration::ZERO
    } else {
        duration
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_beat() -> Beat {
        Beat::new(
            "hand",
            "measure",
            "apple",
            "fingers close to apple width",
            0,
            60,
        )
    }

    #[test]
    fn beat_requires_fields_and_positive_length() {
        assert!(sample_beat().is_valid());
        let mut empty_change = sample_beat();
        empty_change.visible_change = "  ".into();
        assert!(!empty_change.is_valid());
        let mut empty_actor = sample_beat();
        empty_actor.actor.clear();
        assert!(!empty_actor.is_valid());
        let mut empty = sample_beat();
        empty.end_frame = empty.start_frame;
        assert!(!empty.is_valid());
    }

    #[test]
    fn beat_local_progress_clamps_to_unit_interval() {
        let beat = sample_beat();
        assert_eq!(beat.local_progress_at(0), 0.0);
        assert_eq!(beat.local_progress_at(30), 0.5);
        assert_eq!(beat.local_progress_at(90), 1.0);
    }

    #[test]
    fn beat_table_validates_order_and_global_offset() {
        let mut table = BeatTable::new(60, 120);
        table.push(Beat::new(
            "hand",
            "measure",
            "apple",
            "fingers close",
            0,
            60,
        ));
        table.push(Beat::new(
            "hand",
            "open",
            "seed",
            "fingers release",
            60,
            120,
        ));
        assert_eq!(table.validate(), Ok(()));
        assert_eq!(table.global_frame(30), 150);
        assert_eq!(table.duration(), Duration::from_secs(2));
        assert_eq!(table.beat_at(60).unwrap().verb, "open");
        assert!(table.beat_at(120).is_none());

        let mut overlapping = table.clone();
        overlapping.beats[1].start_frame = 59;
        assert!(overlapping.validate().is_err());
    }

    #[test]
    fn motion_intent_is_context_declared_not_variant_inferred() {
        // The same animation variant can be justified or decorative depending on
        // the caller-declared intent (no static variant auto-labeling).
        let intent = MotionIntent::CommunicateState;
        assert!(intent.is_justified());
        assert!(!MotionIntent::Decorative.is_justified());
        assert!(MotionIntent::GuideAttention.is_justified());
        assert!(MotionIntent::PreserveContinuity.is_justified());
    }

    #[test]
    fn reduced_motion_collapses_duration() {
        let d = Duration::from_millis(250);
        assert_eq!(effective_animation_duration(d, false), d);
        assert_eq!(effective_animation_duration(d, true), Duration::ZERO);
    }

    #[test]
    fn animation_effective_duration_respects_reduced_motion_only() {
        use crate::Animation;
        let fade = Animation::BifrostFade {
            duration: Duration::from_millis(200),
        };
        // Duration is a physical property of the animation; purpose is declared by caller.
        assert_eq!(fade.effective_duration(false), Duration::from_millis(200));
        assert_eq!(fade.effective_duration(true), Duration::ZERO);

        let stagger = Animation::Stagger {
            animations: vec![fade.clone(), fade.clone()],
            interval: Duration::from_millis(50),
        };
        assert_eq!(
            stagger.effective_duration(false),
            Duration::from_millis(250)
        );
        assert_eq!(stagger.effective_duration(true), Duration::ZERO);
    }

    #[test]
    fn beat_table_clamps_zero_fps_and_rejects_empty_fields() {
        let mut table = BeatTable::new(0, 0);
        assert_eq!(table.fps, 1);
        table.push(sample_beat());
        assert_eq!(table.validate(), Ok(()));

        let mut table = BeatTable::new(60, 0);
        let mut beat = sample_beat();
        beat.verb.clear();
        table.push(beat);
        assert!(table.validate().is_err());
    }
}
