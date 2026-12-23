//! Base text direction and horizontal geometry mirroring for RTL layouts.

use crate::Rect;

/// Base direction for a block of text.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum BidiDirection {
    /// Left-to-right (default).
    #[default]
    Ltr,
    /// Right-to-left.
    Rtl,
    /// Infer direction from the first strong character.
    Auto,
}

impl BidiDirection {
    /// Resolve `Auto` against the text, leaving explicit directions unchanged.
    pub fn resolve(self, text: &str) -> Self {
        if self != Self::Auto {
            return self;
        }
        for ch in text.chars() {
            if is_strong_rtl(ch) {
                return Self::Rtl;
            }
            if ch.is_alphabetic() {
                return Self::Ltr;
            }
        }
        Self::Ltr
    }

    /// Whether the resolved direction is right-to-left.
    pub fn is_rtl(self, text: &str) -> bool {
        self.resolve(text) == Self::Rtl
    }
}

fn is_strong_rtl(ch: char) -> bool {
    ('\u{0590}'..='\u{05FF}').contains(&ch)
        || ('\u{0600}'..='\u{06FF}').contains(&ch)
        || ('\u{0700}'..='\u{074F}').contains(&ch)
        || ('\u{0800}'..='\u{087F}').contains(&ch)
}

/// Mirror a horizontal rectangle within a container of `container_width`.
pub fn mirror_rect(rect: Rect, container_width: f32) -> Rect {
    Rect::new(
        container_width - rect.x - rect.width,
        rect.y,
        rect.width,
        rect.height,
    )
}

/// A contiguous run of text sharing one resolved direction.
///
/// `start`/`end` are byte offsets into the source string (`end` is exclusive).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TextRun {
    /// First byte offset of the run (inclusive).
    pub start: usize,
    /// One past the last byte offset of the run (exclusive).
    pub end: usize,
    /// Resolved direction of the run; never `Auto`.
    pub direction: BidiDirection,
}

/// Split `text` into directional runs for visual layout.
///
/// This is a bounded approximation of UAX#9, not a full implementation:
/// it covers the common cases (Hebrew/Arabic strong blocks, Latin letters,
/// digits, and neutral punctuation/whitespace) and is intended for
/// selection-rect and caret placement, not for shaping.
///
/// Rules:
/// - Strong characters (Latin letters/digits = LTR, Hebrew/Arabic/etc = RTL)
///   form maximal runs of equal direction.
/// - Neutral characters (spaces, punctuation) attach to the preceding run;
///   leading neutrals form their own LTR run.
/// - Full embedding levels and mirrored-pair handling are out of scope.
///
/// ```
/// use cvkg_core::{BidiDirection, split_runs};
/// let runs = split_runs("abcمرحبا");
/// assert_eq!(runs.len(), 2);
/// assert_eq!(runs[0].direction, BidiDirection::Ltr);
/// assert_eq!(runs[1].direction, BidiDirection::Rtl);
/// ```
pub fn split_runs(text: &str) -> Vec<TextRun> {
    let mut runs: Vec<TextRun> = Vec::new();
    let mut pending_neutral_start: Option<usize> = None;

    for (i, ch) in text.char_indices() {
        match char_class(ch) {
            Some(dir) => {
                // Neutral characters immediately before this strong character
                // attach to the run we are about to (re)open.
                let lead = pending_neutral_start.take();
                match runs.last_mut() {
                    Some(last) if last.direction == dir => {
                        // Extend; trailing neutrals of the previous run are
                        // swallowed because `end` moves to `i`.
                        last.end = i;
                    }
                    Some(last) => {
                        // Direction change: close previous run at `i`
                        // (absorbing intervening neutrals) and start a new one.
                        last.end = i;
                        runs.push(TextRun {
                            start: i,
                            end: text.len(),
                            direction: dir,
                        });
                    }
                    None => {
                        // No run yet: leading neutrals (if any) form their
                        // own LTR run, then the strong run begins at `i`.
                        if let Some(lead) = lead {
                            runs.push(TextRun {
                                start: lead,
                                end: i,
                                direction: BidiDirection::Ltr,
                            });
                        }
                        runs.push(TextRun {
                            start: i,
                            end: text.len(),
                            direction: dir,
                        });
                    }
                }
            }
            None => {
                // Neutral: remember where a neutral stretch began if no run
                // exists yet; otherwise it will be absorbed by the next
                // run's `end` update.
                if pending_neutral_start.is_none() {
                    pending_neutral_start = Some(i);
                }
            }
        }
    }

    // Finalize: extend the last run over trailing neutrals, or emit an
    // all-neutral LTR run when the text is only neutrals.
    if let Some(last) = runs.last_mut() {
        last.end = text.len();
    } else if let Some(start) = pending_neutral_start {
        runs.push(TextRun {
            start,
            end: text.len(),
            direction: BidiDirection::Ltr,
        });
    }

    // Merge adjacent runs that share a direction (e.g. a leading-neutral
    // LTR run followed by a strong LTR run).
    for i in (1..runs.len()).rev() {
        if runs[i].direction == runs[i - 1].direction && runs[i].start == runs[i - 1].end {
            runs[i - 1].end = runs[i].end;
            runs.remove(i);
        }
    }

    runs
}

/// Directional class of a character, or `None` for neutrals.
fn char_class(ch: char) -> Option<BidiDirection> {
    if is_strong_rtl(ch) {
        Some(BidiDirection::Rtl)
    } else if ch.is_alphabetic() || ch.is_numeric() {
        Some(BidiDirection::Ltr)
    } else {
        None
    }
}
