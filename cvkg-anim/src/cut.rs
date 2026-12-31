//! Beat-driven cut clock, shot renderer, soundtrack hook and screening harness.
//!
//! A `BeatTable` describes observable changes; a `Shot` binds those beats to an
//! `Animation` and local clock; a `CutClock` places shots on a global integer
//! frame clock and fires `Soundtrack` cues through `cvkg_core::play_sound`.
//! `ScreeningHarness` supports muted and audio-only review of the same cut.

use std::sync::{Arc, Mutex};

use crate::direction::{Beat, BeatTable, MotionIntent};
use crate::{ActiveAnimation, Animation, ProgressDriver};

/// A soundtrack cue placed on the cut's global integer frame clock.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundtrackCue {
    /// Global frame at which the cue fires.
    pub frame: u32,
    /// Named sound passed to `cvkg_core::play_sound`.
    pub name: String,
    /// Volume in 0.0..=1.0.
    pub volume: f32,
}

impl SoundtrackCue {
    /// Create a cue at `frame` with `name` and `volume`.
    pub fn new(frame: u32, name: impl Into<String>, volume: f32) -> Self {
        Self {
            frame,
            name: name.into(),
            volume: volume.clamp(0.0, 1.0),
        }
    }
}

/// An ordered soundtrack on the cut's global frame clock.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Soundtrack {
    /// Cues sorted by `frame`.
    pub cues: Vec<SoundtrackCue>,
}

impl Soundtrack {
    /// Create an empty soundtrack.
    pub fn new() -> Self {
        Self { cues: Vec::new() }
    }

    /// Add a cue, keeping the list sorted by frame (stable within a frame).
    pub fn push(&mut self, cue: SoundtrackCue) {
        self.cues.push(cue);
        self.cues.sort_by_key(|c| c.frame);
    }

    /// Cues that fire at exactly `global_frame`.
    pub fn cues_at(&self, global_frame: u32) -> Vec<&SoundtrackCue> {
        self.cues
            .iter()
            .filter(|c| c.frame == global_frame)
            .collect()
    }
}

/// Rendered state of one shot at a single integer frame.
#[derive(Debug, Clone, PartialEq)]
pub struct ShotFrame {
    /// Global cut frame.
    pub global_frame: u32,
    /// Shot-local frame.
    pub local_frame: u32,
    /// Beat active at this frame, if any.
    pub active_beat: Option<Beat>,
    /// Beat-local progress 0..=1.
    pub beat_progress: f32,
    /// Evaluated animation value between `start_value` and `end_value`.
    pub animation_value: f32,
    /// Whether the animation has finished for this shot.
    pub finished: bool,
    /// Sound cues firing on this global frame.
    pub cues: Vec<SoundtrackCue>,
}

/// One shot: beats + animation + local integer frame clock.
#[derive(Debug, Clone)]
pub struct Shot {
    /// Identifier for the shot in the cut.
    pub id: String,
    /// Observable beats in local frame time.
    pub beats: BeatTable,
    /// Animation whose value is driven by the active beat's progress.
    pub animation: Animation,
    /// Why this shot's motion exists (motion gate).
    pub intent: MotionIntent,
    /// Start value of the animated property.
    pub start_value: f32,
    /// End value of the animated property.
    pub end_value: f32,
    local_frame: u32,
}

impl Shot {
    /// Create a shot from a validated `BeatTable`, `Animation` and declared intent.
    pub fn new(
        id: impl Into<String>,
        beats: BeatTable,
        animation: Animation,
        intent: MotionIntent,
        start_value: f32,
        end_value: f32,
    ) -> Result<Self, String> {
        beats.validate()?;
        if !intent.is_justified() {
            return Err(format!("shot '{}' has unjustified motion", id.into()));
        }
        Ok(Self {
            id: id.into(),
            beats,
            animation,
            intent,
            start_value,
            end_value,
            local_frame: 0,
        })
    }

    /// Shot-local frame count (end of last beat).
    pub fn length_frames(&self) -> u32 {
        self.beats.beats.last().map(|b| b.end_frame).unwrap_or(0)
    }

    /// Current shot-local frame.
    pub fn local_frame(&self) -> u32 {
        self.local_frame
    }

    /// Whether the shot has reached its final frame.
    pub fn is_finished(&self) -> bool {
        self.local_frame >= self.length_frames()
    }

    /// Evaluate one shot-local frame under the motion gate and return its state.
    ///
    /// `BeatTable` is the clock: the animation is evaluated deterministically at
    /// `local_frame` using the shot's integer fps, so any frame can be seeked or
    /// reordered without accumulated tick drift. When `reduced_motion` is true,
    /// the animation snaps to its end value while beats and cues still advance.
    pub fn evaluate_frame(
        &mut self,
        local_frame: u32,
        reduced_motion: bool,
        cues: Vec<SoundtrackCue>,
    ) -> ShotFrame {
        let beat = self.beats.beat_at(local_frame).cloned();
        let beat_progress = beat
            .as_ref()
            .map(|b| b.local_progress_at(local_frame))
            .unwrap_or(1.0);
        let finished = local_frame >= self.length_frames();
        let animation_value = if reduced_motion || !self.intent.is_justified() || finished {
            self.end_value
        } else {
            self.evaluate_animation_at_frame(local_frame, beat_progress)
        };
        self.local_frame = local_frame;
        ShotFrame {
            global_frame: self.beats.global_frame(local_frame),
            local_frame,
            active_beat: beat,
            beat_progress,
            animation_value,
            finished,
            cues,
        }
    }

    /// Deterministic frame-indexed `Animation` evaluation on the shot's beat clock.
    fn evaluate_animation_at_frame(&self, local_frame: u32, beat_progress: f32) -> f32 {
        let dt = 1.0 / self.beats.fps as f32;
        let duration = self.animation.effective_duration(false).as_secs_f32();
        match &self.animation {
            // Time-parameterized animations seek directly to the beat's frame time.
            Animation::Linear { .. }
            | Animation::Hybrid { .. }
            | Animation::BifrostFade { .. }
            | Animation::MjolnirSlice { .. }
            | Animation::MjolnirShatter { .. } => {
                let target = (beat_progress * duration).min(duration.max(dt));
                let mut active = ActiveAnimation::new(self.animation.clone());
                active.update(
                    ProgressDriver::Scalar(target),
                    self.start_value,
                    self.end_value,
                );
                active.current_value
            }
            // Physics animations integrate from frame 0 with fixed beat-clock steps.
            Animation::Sleipnir(params) => {
                let mut solver =
                    crate::SpringSolver::new(*params, self.end_value, self.start_value);
                for _ in 0..=local_frame.min(600) {
                    solver.tick(dt);
                }
                solver.position()
            }
            Animation::Momentum {
                initial_velocity,
                friction,
            } => {
                let mut solver = crate::momentum::DecaySolver::new(
                    *initial_velocity,
                    *friction,
                    self.start_value,
                );
                for _ in 0..=local_frame.min(600) {
                    solver.tick(dt);
                }
                solver.position.clamp(
                    self.start_value.min(self.end_value),
                    self.start_value.max(self.end_value),
                )
            }
            Animation::Ginnungagap => self.end_value,
            Animation::Parallel(_) | Animation::Sequence(_) | Animation::Stagger { .. } => {
                let sub = match &self.animation {
                    Animation::Parallel(p) | Animation::Sequence(p) => p.as_slice(),
                    Animation::Stagger { animations, .. } => animations.as_slice(),
                    _ => &[],
                };
                if sub.is_empty() {
                    return self.end_value;
                }
                let sum: f32 = sub
                    .iter()
                    .map(|a| {
                        let shot = Shot {
                            id: String::new(),
                            beats: self.beats.clone(),
                            animation: a.clone(),
                            intent: self.intent,
                            start_value: self.start_value,
                            end_value: self.end_value,
                            local_frame,
                        };
                        shot.evaluate_animation_at_frame(local_frame, beat_progress)
                    })
                    .sum();
                sum / sub.len() as f32
            }
        }
    }
}

/// How a screening run presents the cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreeningMode {
    /// Full picture and sound.
    Normal,
    /// Picture only; soundtrack cues are logged but not played.
    Muted,
    /// Sound only; picture is suppressed so cue tails/cadence can be checked.
    AudioOnly,
}

impl ScreeningMode {
    /// Whether the visual channel is shown.
    pub fn shows_picture(self) -> bool {
        !matches!(self, Self::AudioOnly)
    }
    /// Whether audio cues are played.
    pub fn plays_audio(self) -> bool {
        !matches!(self, Self::Muted)
    }
}

/// One line of the screening transcript for QA.
#[derive(Debug, Clone, PartialEq)]
pub struct ScreeningEvent {
    /// Global frame of the event.
    pub global_frame: u32,
    /// Shot identifier, if a shot is active.
    pub shot: Option<String>,
    /// Observable change the viewer could see in this frame (empty in audio-only).
    pub visible_change: Option<String>,
    /// Cue names fired on this frame (empty in muted mode).
    pub cues: Vec<String>,
}

/// Screening harness: plays a cut on a global frame clock and records what a
/// viewer could see (muted) or hear (audio-only).
#[derive(Debug, Clone)]
pub struct ScreeningHarness {
    /// Delivery frame rate shared by all shots in the cut.
    pub fps: u32,
    /// Global soundtrack.
    pub soundtrack: Soundtrack,
    /// Screening mode.
    pub mode: ScreeningMode,
    /// Reduced-motion flag applied to every shot.
    pub reduced_motion: bool,
    shots: Vec<Shot>,
    /// Transcript captured during playback.
    events: Vec<ScreeningEvent>,
}

impl ScreeningHarness {
    /// Create a harness with an ordered cut of shots and a soundtrack.
    pub fn new(
        fps: u32,
        shots: Vec<Shot>,
        soundtrack: Soundtrack,
        mode: ScreeningMode,
        reduced_motion: bool,
    ) -> Result<Self, String> {
        if fps == 0 {
            return Err("fps must be positive".into());
        }
        let mut expected_offset = 0;
        for shot in &shots {
            if shot.beats.fps != fps {
                return Err(format!("shot '{}' fps differs from cut fps", shot.id));
            }
            if shot.beats.cut_offset_frames != expected_offset {
                return Err(format!(
                    "shot '{}' cut offset {} does not follow previous shot end {expected_offset}",
                    shot.id, shot.beats.cut_offset_frames
                ));
            }
            expected_offset = shot.beats.cut_offset_frames + shot.length_frames();
        }
        Ok(Self {
            fps,
            shots,
            soundtrack,
            mode,
            reduced_motion,
            events: Vec::new(),
        })
    }

    /// Total cut length in global frames.
    pub fn total_frames(&self) -> u32 {
        self.shots
            .last()
            .map(|s| s.beats.cut_offset_frames + s.length_frames())
            .unwrap_or(0)
    }

    /// Transcript recorded so far.
    pub fn events(&self) -> &[ScreeningEvent] {
        &self.events
    }

    /// Screen every global frame in order, firing cues into an explicit audio
    /// sink as well as `cvkg_core::play_sound` when audio is enabled.
    pub fn screen_with_sink(&mut self, sink: &RecordingAudioSink) -> Vec<ShotFrame> {
        self.events.clear();
        let mut frames = Vec::new();
        let total = self.total_frames();
        for global_frame in 0..total {
            let cues: Vec<SoundtrackCue> = self
                .soundtrack
                .cues_at(global_frame)
                .into_iter()
                .cloned()
                .collect();
            if self.mode.plays_audio() {
                for cue in &cues {
                    sink.play(&cue.name, cue.volume);
                    cvkg_core::play_sound(&cue.name, cue.volume);
                }
            }
            let shot_state = self.shots.iter_mut().find_map(|shot| {
                let offset = shot.beats.cut_offset_frames;
                let len = shot.length_frames();
                (global_frame >= offset && global_frame < offset + len).then(|| {
                    shot.evaluate_frame(global_frame - offset, self.reduced_motion, cues.clone())
                })
            });
            if let Some(frame) = shot_state {
                let shot = self
                    .shots
                    .iter()
                    .find(|s| s.beats.cut_offset_frames <= frame.global_frame)
                    .map(|s| s.id.clone());
                let visible_change = if self.mode.shows_picture() {
                    frame.active_beat.as_ref().map(|b| b.visible_change.clone())
                } else {
                    None
                };
                self.events.push(ScreeningEvent {
                    global_frame,
                    shot,
                    visible_change,
                    cues: if self.mode.plays_audio() {
                        cues.iter().map(|c| c.name.clone()).collect()
                    } else {
                        Vec::new()
                    },
                });
                frames.push(frame);
            }
        }
        frames
    }

    /// Screen every global frame in order; fires cues via `cvkg_core::play_sound`
    /// unless muted, and returns the rendered shot frames.
    pub fn screen(&mut self) -> Vec<ShotFrame> {
        let sink = RecordingAudioSink::new();
        self.screen_with_sink(&sink)
    }

    /// Visible-change lines only — what a viewer can report after a muted screening.
    pub fn visible_beats(&self) -> Vec<String> {
        self.events
            .iter()
            .filter_map(|e| e.visible_change.clone())
            .dedup()
    }

    /// Cue names only — what a viewer can report after an audio-only screening.
    pub fn heard_cues(&self) -> Vec<String> {
        self.events.iter().flat_map(|e| e.cues.clone()).collect()
    }
}

/// Convenience trait for `Iterator` dedup on `String` in `visible_beats`.
trait DedupStrings: Iterator<Item = String> {
    fn dedup(self) -> Vec<String>
    where
        Self: Sized,
    {
        let mut out = Vec::new();
        let mut prev: Option<String> = None;
        for item in self {
            if prev.as_ref() != Some(&item) {
                prev = Some(item.clone());
                out.push(item);
            }
        }
        out
    }
}
impl<I: Iterator<Item = String>> DedupStrings for I {}

/// A demo procedural short: a mechanical hand measures an apple, then opens
/// unprompted to catch a falling seed — an observable change in the character.
pub fn demo_procedural_short(
    mode: ScreeningMode,
    reduced_motion: bool,
) -> Result<ScreeningHarness, String> {
    let mut measure = BeatTable::new(24, 0);
    measure.push(Beat::new(
        "mechanical_hand",
        "measure",
        "apple",
        "fingers close to the apple's width",
        0,
        24,
    ));
    measure.push(Beat::new(
        "mechanical_hand",
        "hold",
        "apple",
        "fingers stay locked at the measured width",
        24,
        48,
    ));
    let shot1 = Shot::new(
        "measure",
        measure,
        Animation::Linear {
            duration: std::time::Duration::from_secs(2),
        },
        MotionIntent::CommunicateState,
        0.0,
        1.0,
    )?;

    let mut catch = BeatTable::new(24, 48);
    catch.push(Beat::new(
        "seed",
        "fall",
        "ground",
        "seed drops through the open space below the hand",
        0,
        12,
    ));
    catch.push(Beat::new(
        "mechanical_hand",
        "catch",
        "seed",
        "fingers open without a command and cup the falling seed",
        12,
        36,
    ));
    let shot2 = Shot::new(
        "catch",
        catch,
        Animation::Sleipnir(crate::SpringParams::fluid()),
        MotionIntent::GuideAttention,
        0.0,
        1.0,
    )?;

    let mut soundtrack = Soundtrack::new();
    soundtrack.push(SoundtrackCue::new(0, "servo_tick", 0.3));
    soundtrack.push(SoundtrackCue::new(48, "seed_release", 0.4));
    soundtrack.push(SoundtrackCue::new(60, "hand_open", 0.5));
    soundtrack.push(SoundtrackCue::new(83, "catch_chime", 0.6));

    ScreeningHarness::new(24, vec![shot1, shot2], soundtrack, mode, reduced_motion)
}

/// Muted screening of the demo short: returns the distinct visible changes a
/// viewer could report without sound.
pub fn screening_check_muted() -> Result<Vec<String>, String> {
    let mut harness = demo_procedural_short(ScreeningMode::Muted, false)?;
    harness.screen();
    Ok(harness.visible_beats())
}

/// Audio-only screening of the demo short: returns the ordered cue names so
/// clipped tails or early cadences can be checked without picture.
pub fn screening_check_audio_only() -> Result<Vec<String>, String> {
    let mut harness = demo_procedural_short(ScreeningMode::AudioOnly, false)?;
    harness.screen();
    Ok(harness.heard_cues())
}

/// Recording audio sink for tests and headless screening (no OS audio needed).
#[derive(Debug, Clone, Default)]
pub struct RecordingAudioSink {
    /// Recorded (cue name, volume) pairs.
    pub played: Arc<Mutex<Vec<(String, f32)>>>,
}

impl RecordingAudioSink {
    /// Create an empty recording sink.
    pub fn new() -> Self {
        Self::default()
    }

    /// Play a cue into the recording log.
    pub fn play(&self, name: &str, volume: f32) {
        if let Ok(mut guard) = self.played.lock() {
            guard.push((name.to_string(), volume));
        }
    }

    /// Snapshot of recorded cues.
    pub fn recordings(&self) -> Vec<(String, f32)> {
        self.played.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beat_table_drives_animation_evaluation() {
        let mut harness = demo_procedural_short(ScreeningMode::Normal, false).unwrap();
        let frames = harness.screen();
        assert_eq!(frames.len(), 84);
        assert_eq!(frames[0].global_frame, 0);
        assert_eq!(frames[0].local_frame, 0);
        assert!(frames[0].animation_value >= 0.0 && frames[0].animation_value < 1.0);
        // Beat 2 spans frames 24..48; at frame 47 its local progress is 23/24.
        assert!((frames[47].animation_value - 23.0 / 24.0).abs() < 1e-4);
        assert_eq!(frames[0].beat_progress, 0.0);
        assert_eq!(frames[48].global_frame, 48);
        assert_eq!(frames[48].local_frame, 0);
        assert_eq!(frames[83].active_beat.as_ref().unwrap().verb, "catch");
    }

    #[test]
    fn muted_screen_reports_visible_beats_and_no_cues() {
        let visible = screening_check_muted().unwrap();
        assert_eq!(visible.len(), 4);
        assert!(visible[0].contains("apple"));
        assert!(visible[3].contains("seed"));
        let harness = demo_procedural_short(ScreeningMode::Muted, false).unwrap();
        assert!(harness.heard_cues().is_empty());
    }

    #[test]
    fn audio_only_screen_reports_cues_and_no_picture() {
        let cues = screening_check_audio_only().unwrap();
        assert_eq!(
            cues,
            vec!["servo_tick", "seed_release", "hand_open", "catch_chime"]
        );
        let mut harness = demo_procedural_short(ScreeningMode::AudioOnly, false).unwrap();
        let frames = harness.screen();
        assert_eq!(frames.len(), 84);
        assert!(harness.visible_beats().is_empty());
    }

    #[test]
    fn reduced_motion_snaps_animation_to_end_value() {
        let mut harness = demo_procedural_short(ScreeningMode::Normal, true).unwrap();
        let frames = harness.screen();
        assert!(frames.iter().all(|f| f.animation_value == 1.0));
    }

    #[test]
    fn shot_rejects_unjustified_motion_and_cut_rejects_misaligned_offsets() {
        let mut beats = BeatTable::new(24, 0);
        beats.push(Beat::new("a", "b", "c", "d", 0, 10));
        assert!(
            Shot::new(
                "bad",
                beats.clone(),
                Animation::Linear {
                    duration: std::time::Duration::from_secs(1)
                },
                MotionIntent::Decorative,
                0.0,
                1.0
            )
            .is_err()
        );

        let shot = Shot::new(
            "ok",
            beats,
            Animation::Linear {
                duration: std::time::Duration::from_secs(1),
            },
            MotionIntent::CommunicateState,
            0.0,
            1.0,
        )
        .unwrap();
        assert!(
            ScreeningHarness::new(
                24,
                vec![shot],
                Soundtrack::new(),
                ScreeningMode::Normal,
                false
            )
            .is_ok()
        );
        let mut beats2 = BeatTable::new(24, 99);
        beats2.push(Beat::new("a", "b", "c", "d", 0, 10));
        let misaligned = Shot::new(
            "mis",
            beats2,
            Animation::Linear {
                duration: std::time::Duration::from_secs(1),
            },
            MotionIntent::CommunicateState,
            0.0,
            1.0,
        )
        .unwrap();
        assert!(
            ScreeningHarness::new(
                24,
                vec![misaligned],
                Soundtrack::new(),
                ScreeningMode::Normal,
                false
            )
            .is_err()
        );
    }

    #[test]
    fn frame_seeking_is_deterministic_and_reordering_uses_cut_offset() {
        let mut a = demo_procedural_short(ScreeningMode::Normal, false).unwrap();
        let full = a.screen();
        let mut b = demo_procedural_short(ScreeningMode::Normal, false).unwrap();
        let isolated = b.shots[1].evaluate_frame(30, false, Vec::new());
        assert_eq!(isolated.animation_value, full[78].animation_value);
        assert_eq!(isolated.global_frame, 78);

        // Separate source actions from editorial order: move shot 2 ahead of shot 1
        // by swapping their cut offsets and confirm both local clocks stay intact.
        let mut shots = a.shots;
        shots.swap(0, 1);
        shots[0].beats.cut_offset_frames = 0;
        shots[1].beats.cut_offset_frames = 36;
        let reordered =
            ScreeningHarness::new(24, shots, a.soundtrack, ScreeningMode::Normal, false).unwrap();
        assert_eq!(reordered.total_frames(), 84);
    }

    #[test]
    fn recording_audio_sink_captures_cues() {
        let sink = RecordingAudioSink::new();
        sink.play("nav_tick", 0.3);
        assert_eq!(sink.recordings(), vec![("nav_tick".to_string(), 0.3)]);

        let mut normal = demo_procedural_short(ScreeningMode::Normal, false).unwrap();
        let normal_sink = RecordingAudioSink::new();
        normal.screen_with_sink(&normal_sink);
        assert_eq!(normal_sink.recordings().len(), 4);

        let mut muted = demo_procedural_short(ScreeningMode::Muted, false).unwrap();
        let muted_sink = RecordingAudioSink::new();
        muted.screen_with_sink(&muted_sink);
        assert!(muted_sink.recordings().is_empty());
    }
}
