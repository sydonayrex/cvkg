//! Six visual archetypes for game journals and quest overviews, derived from
//! [`GamePalette`] and [`JournalLayout`].
//!
//! Uses `SoftwareRenderer`-safe primitives to draw branching mission trees,
//! open chronicle tomes, cyberpunk dossiers, taped field journals, detective
//! evidence boards, and phased military briefings.

use crate::{
    game::{GamePalette, JournalLayout, hud_text_size},
    theme,
};
use cvkg_core::{Never, Rect, Renderer, View};

/// One quest objective shown in a journal overview.
#[derive(Debug, Clone, PartialEq)]
pub struct JournalObjective {
    /// Objective title.
    pub title: String,
    /// True when the objective is completed.
    pub done: bool,
    /// True when the objective is a locked/optional branch.
    pub locked: bool,
}

/// Themeable journal / quest overview in one of six layout archetypes.
#[derive(Clone)]
pub struct JournalOverview {
    /// Layout archetype.
    pub layout: JournalLayout,
    /// Mission or chapter title.
    pub title: String,
    /// Optional subtitle (e.g. `"ACT I"`, `"CASE #07"`).
    pub subtitle: String,
    /// Objectives in display order.
    pub objectives: Vec<JournalObjective>,
    /// Optional reward line (e.g. `"MYTHIC SWORD · 1,200 GOLD"`).
    pub reward: String,
    /// Optional threat/classification line (e.g. `"THREAT LEVEL: EXTREME"`).
    pub threat: String,
    /// Palette resolved from `crate::theme`.
    pub palette: GamePalette,
}

impl JournalOverview {
    /// Create a journal overview with `layout` and `title`.
    pub fn new(layout: JournalLayout, title: impl Into<String>) -> Self {
        Self {
            layout,
            title: title.into(),
            subtitle: String::new(),
            objectives: Vec::new(),
            reward: String::new(),
            threat: String::new(),
            palette: GamePalette::default(),
        }
    }

    /// Set the subtitle.
    pub fn subtitle(mut self, text: impl Into<String>) -> Self {
        self.subtitle = text.into();
        self
    }

    /// Set the objectives.
    pub fn objectives(mut self, objectives: Vec<JournalObjective>) -> Self {
        self.objectives = objectives;
        self
    }

    /// Set the reward line.
    pub fn reward(mut self, text: impl Into<String>) -> Self {
        self.reward = text.into();
        self
    }

    /// Set the threat/classification line.
    pub fn threat(mut self, text: impl Into<String>) -> Self {
        self.threat = text.into();
        self
    }

    /// Override the theme-derived palette.
    pub fn palette(mut self, palette: GamePalette) -> Self {
        self.palette = palette;
        self
    }

    /// Completed objective count.
    pub fn completed(&self) -> usize {
        self.objectives.iter().filter(|o| o.done).count()
    }
}

fn baseline(top: f32, size: f32) -> f32 {
    top - size * 0.25
}

/// Draw checkboxes + objective rows inside `rect`.
fn draw_objectives(journal: &JournalOverview, renderer: &mut dyn Renderer, rect: Rect) {
    let n = journal.objectives.len().max(1);
    let row_h = (rect.height / n as f32).min(26.0);
    for (i, obj) in journal.objectives.iter().enumerate() {
        let y = rect.y + i as f32 * row_h;
        if y + row_h > rect.y + rect.height {
            break;
        }
        let mark = if obj.done {
            "[x]"
        } else if obj.locked {
            "[L]"
        } else {
            "[ ]"
        };
        let color = if obj.done {
            journal.palette.text_muted
        } else if obj.locked {
            journal.palette.border
        } else {
            journal.palette.text
        };
        renderer.draw_text_raw(
            mark,
            rect.x + 4.0,
            baseline(y + 4.0, hud_text_size()),
            hud_text_size(),
            color,
        );
        let label: String = obj.title.chars().take(30).collect();
        renderer.draw_text_raw(
            &label,
            rect.x + 30.0,
            baseline(y + 4.0, hud_text_size()),
            hud_text_size(),
            color,
        );
    }
}

impl View for JournalOverview {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.register_a11y("region", &self.title);
        let frame = match self.layout {
            JournalLayout::ChronicleTome | JournalLayout::FieldJournal => self.palette.xp,
            JournalLayout::Dossier => self.palette.prompt,
            JournalLayout::EvidenceBoard | JournalLayout::DeploymentBriefing => self.palette.border,
            JournalLayout::MissionTree => self.palette.shield,
        };
        renderer.fill_rounded_rect(rect, 6.0, self.palette.surface);
        renderer.stroke_rounded_rect(rect, 6.0, frame, 2.0);

        // Header band.
        let header = Rect {
            x: rect.x + 2.0,
            y: rect.y + 2.0,
            width: rect.width - 4.0,
            height: 26.0,
        };
        renderer.fill_rect(header, theme::with_alpha(frame, 0.16));
        renderer.draw_text_raw(
            &self.title,
            header.x + 10.0,
            baseline(header.y + 7.0, 12.0),
            12.0,
            self.palette.text,
        );
        if !self.subtitle.is_empty() {
            let sw = renderer.measure_text(&self.subtitle, 10.0).0;
            renderer.draw_text_raw(
                &self.subtitle,
                header.x + header.width - sw - 10.0,
                baseline(header.y + 8.0, 10.0),
                10.0,
                self.palette.text_muted,
            );
        }

        let body = Rect {
            x: rect.x + 10.0,
            y: header.y + header.height + 8.0,
            width: rect.width - 20.0,
            height: rect.height - header.height - 24.0,
        };

        match self.layout {
            JournalLayout::MissionTree => {
                // Left primary node, center branching nodes, right briefing card.
                let col = body.width * 0.32;
                let left = Rect {
                    x: body.x,
                    y: body.y,
                    width: col - 6.0,
                    height: body.height,
                };
                let mid = Rect {
                    x: body.x + col,
                    y: body.y,
                    width: col - 6.0,
                    height: body.height,
                };
                let right = Rect {
                    x: body.x + col * 2.0,
                    y: body.y,
                    width: body.width - col * 2.0,
                    height: body.height,
                };
                for (r, color) in [(left, self.palette.shield), (mid, self.palette.xp)] {
                    renderer.fill_rounded_rect(r, 4.0, self.palette.surface_elevated);
                    renderer.stroke_rounded_rect(r, 4.0, color, 1.5);
                }
                renderer.draw_line(
                    left.x + left.width,
                    body.y + body.height * 0.5,
                    mid.x,
                    body.y + body.height * 0.5,
                    self.palette.prompt,
                    2.0,
                );
                draw_objectives(
                    self,
                    renderer,
                    Rect {
                        x: left.x + 8.0,
                        y: left.y + 8.0,
                        width: left.width - 16.0,
                        height: left.height - 16.0,
                    },
                );
                draw_objectives(
                    self,
                    renderer,
                    Rect {
                        x: mid.x + 8.0,
                        y: mid.y + 8.0,
                        width: mid.width - 16.0,
                        height: mid.height - 16.0,
                    },
                );
                renderer.fill_rounded_rect(
                    right,
                    4.0,
                    theme::with_alpha(self.palette.shield, 0.08),
                );
                renderer.draw_text_raw(
                    "BRIEFING",
                    right.x + 8.0,
                    baseline(right.y + 6.0, 10.0),
                    10.0,
                    self.palette.text_muted,
                );
                draw_objectives(
                    self,
                    renderer,
                    Rect {
                        x: right.x + 8.0,
                        y: right.y + 22.0,
                        width: right.width - 16.0,
                        height: right.height - 28.0,
                    },
                );
            }
            JournalLayout::ChronicleTome => {
                let spine = body.x + body.width * 0.5;
                renderer.draw_line(
                    spine,
                    body.y,
                    spine,
                    body.y + body.height,
                    self.palette.xp,
                    2.0,
                );
                renderer.draw_text_raw(
                    "CHAPTER IV",
                    body.x + 10.0,
                    baseline(body.y + 6.0, 11.0),
                    11.0,
                    self.palette.text_muted,
                );
                let left = Rect {
                    x: body.x + 8.0,
                    y: body.y + 24.0,
                    width: spine - body.x - 18.0,
                    height: body.height - 30.0,
                };
                renderer.stroke_rounded_rect(left, 4.0, self.palette.border, 1.0);
                renderer.draw_text_raw(
                    &self.title,
                    left.x + 6.0,
                    baseline(left.y + 8.0, 12.0),
                    12.0,
                    self.palette.text,
                );
                draw_objectives(
                    self,
                    renderer,
                    Rect {
                        x: spine + 10.0,
                        y: body.y + 8.0,
                        width: spine - body.x - 18.0,
                        height: body.height - 34.0,
                    },
                );
            }
            JournalLayout::Dossier => {
                let portrait = Rect {
                    x: body.x,
                    y: body.y,
                    width: body.width * 0.28,
                    height: body.height * 0.7,
                };
                renderer.fill_rounded_rect(
                    portrait,
                    4.0,
                    theme::with_alpha(self.palette.mana, 0.2),
                );
                renderer.stroke_rounded_rect(portrait, 4.0, self.palette.prompt, 1.5);
                renderer.stroke_rounded_rect(
                    Rect {
                        x: portrait.x + portrait.width * 0.35,
                        y: portrait.y + 12.0,
                        width: portrait.width * 0.3,
                        height: 22.0,
                    },
                    8.0,
                    self.palette.prompt,
                    1.5,
                );
                renderer.draw_text_raw(
                    "TARGET",
                    portrait.x + 8.0,
                    baseline(portrait.y + portrait.height - 14.0, 10.0),
                    10.0,
                    self.palette.text_muted,
                );
                let right = Rect {
                    x: portrait.x + portrait.width + 10.0,
                    y: body.y,
                    width: body.width - portrait.width - 10.0,
                    height: body.height,
                };
                draw_objectives(self, renderer, right);
            }
            JournalLayout::FieldJournal => {
                let photo = Rect {
                    x: body.x,
                    y: body.y,
                    width: body.width * 0.34,
                    height: body.height * 0.6,
                };
                renderer.fill_rect(photo, self.palette.surface_elevated);
                renderer.stroke_rect(photo, self.palette.xp, 1.5);
                // Tape strips at corners.
                renderer.fill_rect(
                    Rect {
                        x: photo.x + 4.0,
                        y: photo.y - 3.0,
                        width: 18.0,
                        height: 6.0,
                    },
                    theme::with_alpha(self.palette.xp, 0.5),
                );
                renderer.draw_text_raw(
                    "DIARY LOG",
                    photo.x + 6.0,
                    baseline(photo.y + photo.height + 8.0, 10.0),
                    10.0,
                    self.palette.text_muted,
                );
                draw_objectives(
                    self,
                    renderer,
                    Rect {
                        x: photo.x + photo.width + 10.0,
                        y: body.y,
                        width: body.width - photo.width - 10.0,
                        height: body.height,
                    },
                );
            }
            JournalLayout::EvidenceBoard => {
                let pin = Rect {
                    x: body.x,
                    y: body.y,
                    width: body.width * 0.38,
                    height: body.height,
                };
                renderer.stroke_rounded_rect(pin, 4.0, self.palette.border, 1.0);
                // Red thread connections between evidence photos.
                for i in 0..3 {
                    let x0 = pin.x + 18.0 + i as f32 * (pin.width * 0.28);
                    let y0 = pin.y + 24.0 + (i % 2) as f32 * (pin.height * 0.4);
                    renderer.draw_line(x0, y0, x0 + 30.0, y0 + 24.0, self.palette.danger, 1.5);
                    renderer.fill_rounded_rect(
                        Rect {
                            x: x0 - 8.0,
                            y: y0 - 8.0,
                            width: 20.0,
                            height: 24.0,
                        },
                        2.0,
                        self.palette.surface_elevated,
                    );
                }
                draw_objectives(
                    self,
                    renderer,
                    Rect {
                        x: pin.x + pin.width + 10.0,
                        y: body.y,
                        width: body.width - pin.width - 10.0,
                        height: body.height,
                    },
                );
            }
            JournalLayout::DeploymentBriefing => {
                // Phased timeline across the top.
                let phase = Rect {
                    x: body.x,
                    y: body.y,
                    width: body.width,
                    height: 24.0,
                };
                renderer.draw_line(
                    phase.x + 20.0,
                    phase.y + 12.0,
                    phase.x + phase.width - 20.0,
                    phase.y + 12.0,
                    self.palette.border,
                    1.5,
                );
                for (i, name) in ["PHASE 01", "PHASE 02", "PHASE 03"].iter().enumerate() {
                    let x = phase.x + 20.0 + i as f32 * (phase.width - 40.0) * 0.5;
                    renderer.fill_rounded_rect(
                        Rect {
                            x: x - 4.0,
                            y: phase.y + 8.0,
                            width: 8.0,
                            height: 8.0,
                        },
                        4.0,
                        self.palette.xp,
                    );
                    renderer.draw_text_raw(
                        name,
                        x - 18.0,
                        baseline(phase.y + 1.0, 10.0),
                        10.0,
                        self.palette.text_muted,
                    );
                }
                draw_objectives(
                    self,
                    renderer,
                    Rect {
                        x: body.x,
                        y: phase.y + phase.height + 6.0,
                        width: body.width * 0.6,
                        height: body.height - phase.height - 6.0,
                    },
                );
            }
        }

        // Footer reward / threat readouts.
        if !self.reward.is_empty() {
            renderer.draw_text_raw(
                &self.reward,
                body.x + 6.0,
                baseline(rect.y + rect.height - 12.0, 10.0),
                10.0,
                self.palette.xp,
            );
        }
        if !self.threat.is_empty() {
            let tw = renderer.measure_text(&self.threat, 10.0).0;
            renderer.draw_text_raw(
                &self.threat,
                rect.x + rect.width - tw - 10.0,
                baseline(rect.y + rect.height - 12.0, 10.0),
                10.0,
                self.palette.critical,
            );
        }
    }
}
