//! Six visual languages for game HUD meters, derived from [`GamePalette`].
//!
//! Every style draws chamfered, segmented, curved, or waveform-enriched HUD
//! geometry using primitives that work on both `SoftwareRenderer` and
//! `GpuRenderer` (`fill_rect`, `fill_rounded_rect`, `draw_line`,
//! `draw_linear_gradient`, `draw_text_raw`). `fill_polygon` is intentionally
//! avoided because `SoftwareRenderer` treats it as a no-op.
//!
//! All six styles anchor text to `hud_layout` helpers so labels, badges,
//! values and tracks share one 4px baseline grid and never collide.

use crate::{
    game::{GamePalette, hud_layout},
    theme,
};
use cvkg_core::{Rect, Renderer};

/// Shared contract passed to every style renderer.
pub(crate) struct MeterDraw<'a> {
    pub rect: Rect,
    pub ratio: f32,
    pub role_color: [f32; 4],
    pub role_glyph: &'a str,
    pub label: &'a str,
    pub value_text: &'a str,
    pub state_tag: &'a str,
    pub warn_glyph: &'a str,
    pub palette: &'a GamePalette,
}

/// Convert a desired glyph top edge into `draw_text_raw`'s y argument.
fn baseline(top: f32, size: f32) -> f32 {
    hud_layout::baseline(top, size)
}

/// Truncate `text` to fit `max_w` at `size`, appending an ellipsis when clipped.
fn truncate(renderer: &mut dyn Renderer, text: &str, size: f32, max_w: f32) -> String {
    let measured = renderer.measure_text(text, size).0;
    if measured <= f32::EPSILON || measured <= max_w {
        return text.to_string();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let next = format!("{out}…");
        if renderer.measure_text(&next, size).0 > max_w {
            break;
        }
        out.push(ch);
    }
    if out.is_empty() {
        "…".to_string()
    } else {
        let _ = renderer.measure_text(&out, size);
        out.push('…');
        out
    }
}

/// Draw the four chamfered corner brackets of a holographic panel.
fn chamfer_frame(renderer: &mut dyn Renderer, rect: Rect, color: [f32; 4], cut: f32, w: f32) {
    let x0 = rect.x;
    let y0 = rect.y;
    let x1 = rect.x + rect.width;
    let y1 = rect.y + rect.height;
    let c = cut.min(rect.width * 0.2).min(rect.height * 0.45);
    renderer.draw_line(x0 + c, y0, x1 - c, y0, color, w);
    renderer.draw_line(x0 + c, y1, x1 - c, y1, color, w);
    renderer.draw_line(x0, y0 + c, x0, y1 - c, color, w);
    renderer.draw_line(x1, y0 + c, x1, y1 - c, color, w);
    renderer.draw_line(x0, y0 + c, x0 + c, y0, color, w);
    renderer.draw_line(x1 - c, y0, x1, y0 + c, color, w);
    renderer.draw_line(x0, y1 - c, x0 + c, y1, color, w);
    renderer.draw_line(x1 - c, y1, x1, y1 - c, color, w);
}

/// Draw `segments` chevron/parallelogram cells along a track.
fn draw_segments(
    renderer: &mut dyn Renderer,
    track: Rect,
    ratio: f32,
    segments: usize,
    fill: [f32; 4],
    palette: &GamePalette,
    chevron: bool,
) {
    let n = segments.max(1);
    let gap = 2.0;
    let cell_w = ((track.width - gap * (n - 1) as f32) / n as f32).max(2.0);
    let filled = (ratio * n as f32).ceil() as usize;
    let h = track.height;
    for i in 0..n {
        let x = track.x + i as f32 * (cell_w + gap);
        let color = if i < filled {
            fill
        } else {
            theme::with_alpha(palette.track, 0.75)
        };
        if chevron {
            let slant = (h * 0.35).min(cell_w * 0.4);
            renderer.draw_line(
                x,
                track.y + 0.5,
                x + cell_w - slant,
                track.y + 0.5,
                color,
                4.0,
            );
            renderer.draw_line(
                x + slant,
                track.y + h - 0.5,
                x + cell_w,
                track.y + h - 0.5,
                color,
                4.0,
            );
            renderer.draw_line(x + 0.5, track.y, x + slant + 0.5, track.y + h, color, 2.5);
            renderer.draw_line(
                x + cell_w - slant - 0.5,
                track.y,
                x + cell_w - 0.5,
                track.y + h,
                color,
                2.5,
            );
        } else {
            renderer.fill_rounded_rect(
                Rect {
                    x,
                    y: track.y,
                    width: cell_w,
                    height: h,
                },
                1.0,
                color,
            );
        }
    }
}

/// Draw a stylized ECG/biometric waveform inside a diagnostic frame.
fn draw_waveform(renderer: &mut dyn Renderer, rect: Rect, color: [f32; 4]) {
    let mid = rect.y + rect.height * 0.5;
    let amp = rect.height * 0.36;
    let steps = 24;
    let dx = rect.width / steps as f32;
    for i in 0..steps {
        let t = i as f32 / steps as f32;
        let y0 = if (0.45..0.52).contains(&t) {
            mid - amp
        } else if (0.52..0.58).contains(&t) {
            mid + amp
        } else if (0.76..0.82).contains(&t) {
            mid - amp * 0.55
        } else {
            mid + ((t * 26.0).sin() * amp * 0.14)
        };
        let t1 = (i + 1) as f32 / steps as f32;
        let y1 = if (0.45..0.52).contains(&t1) {
            mid - amp
        } else if (0.52..0.58).contains(&t1) {
            mid + amp
        } else if (0.76..0.82).contains(&t1) {
            mid - amp * 0.55
        } else {
            mid + ((t1 * 26.0).sin() * amp * 0.14)
        };
        renderer.draw_line(
            rect.x + i as f32 * dx,
            y0,
            rect.x + (i + 1) as f32 * dx,
            y1,
            color,
            1.5,
        );
    }
}

/// Shared left-edge role-glyph medallion; returns the x where content begins.
fn draw_role_badge(
    renderer: &mut dyn Renderer,
    r: Rect,
    role_glyph: &str,
    role_color: [f32; 4],
    palette: &GamePalette,
) -> f32 {
    let badge = Rect {
        x: r.x + hud_layout::PAD,
        y: r.y + hud_layout::PAD,
        width: 28.0,
        height: (r.height - hud_layout::PAD * 2.0).clamp(18.0, 32.0),
    };
    renderer.fill_rounded_rect(badge, 4.0, theme::with_alpha(role_color, 0.20));
    renderer.stroke_rounded_rect(badge, 4.0, role_color, 1.5);
    let size = if role_glyph.chars().count() > 1 {
        10.0
    } else {
        12.0
    };
    let gx = hud_layout::center_x(renderer, badge, role_glyph, size);
    renderer.draw_text_raw(
        role_glyph,
        gx,
        hud_layout::center_y(badge, size),
        size,
        palette.text,
    );
    badge.x + badge.width + hud_layout::GAP + 2.0
}

/// Compute the non-overlapping horizontal slots of a meter's header row.
struct HeaderLayout {
    label_x: f32,
    label_max_w: f32,
    value_x: f32,
    tag_x: f32,
    warn_x: f32,
    top: f32,
    size: f32,
}

fn header_layout(renderer: &mut dyn Renderer, m: &MeterDraw<'_>, content_x: f32) -> HeaderLayout {
    let size = if m.rect.height >= 40.0 { 12.0 } else { 11.0 };
    let tag_size = hud_layout::MIN_GLYPH;
    let right = m.rect.x + m.rect.width - hud_layout::PAD;
    let value_w = renderer.measure_text(m.value_text, size).0;
    let tag_w = if m.state_tag.is_empty() {
        0.0
    } else {
        renderer.measure_text(m.state_tag, tag_size).0 + hud_layout::GAP
    };
    let warn_w = if m.warn_glyph.is_empty() {
        0.0
    } else {
        renderer.measure_text(m.warn_glyph, 12.0).0 + hud_layout::GAP
    };
    let top = m.rect.y + (m.rect.height - 40.0).clamp(3.0, 6.0);
    HeaderLayout {
        label_x: content_x,
        label_max_w: (right - value_w - tag_w - warn_w - content_x - hud_layout::GAP).max(16.0),
        value_x: right - value_w - tag_w - warn_w,
        tag_x: right - warn_w - tag_w,
        warn_x: right - warn_w + 2.0,
        top,
        size,
    }
}

/// Render header label, numeric value, state tag and low/critical glyph.
fn draw_header(renderer: &mut dyn Renderer, m: &MeterDraw<'_>, h: &HeaderLayout) {
    let label = truncate(renderer, m.label, h.size, h.label_max_w);
    renderer.draw_text_raw(
        &label,
        h.label_x,
        baseline(h.top, h.size),
        h.size,
        m.palette.text,
    );
    renderer.draw_text_raw(
        m.value_text,
        h.value_x,
        baseline(h.top, h.size),
        h.size,
        m.palette.text,
    );
    if !m.state_tag.is_empty() {
        renderer.draw_text_raw(
            m.state_tag,
            h.tag_x,
            baseline(h.top + 1.0, hud_layout::MIN_GLYPH),
            hud_layout::MIN_GLYPH,
            m.palette.xp,
        );
    }
    if !m.warn_glyph.is_empty() {
        renderer.draw_text_raw(
            m.warn_glyph,
            h.warn_x,
            baseline(h.top - 1.0, 12.0),
            12.0,
            m.palette.critical,
        );
    }
}

/// Track rect used by the default holographic layout; shared by overlays.
pub(crate) fn holographic_track_rect(r: Rect, content_x: f32, track_y: f32) -> Rect {
    Rect {
        x: content_x,
        y: track_y,
        width: (r.x + r.width - hud_layout::PAD - content_x).max(24.0),
        height: (r.y + r.height - 8.0 - track_y - 3.0).clamp(7.0, 14.0),
    }
}

/// Draw the 01 Sci-Fi Tactical holographic style.
fn draw_holographic(renderer: &mut dyn Renderer, m: &MeterDraw<'_>) {
    let r = m.rect;
    let frame = if !m.warn_glyph.is_empty() {
        m.palette.critical
    } else {
        m.palette.prompt
    };
    renderer.fill_rounded_rect(r, 5.0, m.palette.surface_elevated);
    renderer.draw_linear_gradient(
        Rect {
            x: r.x + 2.0,
            y: r.y + 2.0,
            width: (r.width - 4.0).max(1.0),
            height: 14.0,
        },
        theme::with_alpha(frame, 0.14),
        theme::with_alpha(frame, 0.02),
        0.0,
    );
    chamfer_frame(renderer, r, frame, 10.0, 1.5);
    for (rx, ry) in [
        (r.x + 6.0, r.y + 5.0),
        (r.x + r.width - 6.0, r.y + 5.0),
        (r.x + 6.0, r.y + r.height - 5.0),
        (r.x + r.width - 6.0, r.y + r.height - 5.0),
    ] {
        renderer.fill_ellipse(
            Rect {
                x: rx - 1.5,
                y: ry - 1.5,
                width: 3.0,
                height: 3.0,
            },
            theme::with_alpha(frame, 0.8),
        );
    }
    let content_x = draw_role_badge(renderer, r, m.role_glyph, m.role_color, m.palette);
    let h = header_layout(renderer, m, content_x);
    draw_header(renderer, m, &h);

    let track = holographic_track_rect(r, content_x, h.top + h.size + 4.0);
    renderer.fill_rect(track, theme::with_alpha(m.palette.track, 0.9));
    renderer.stroke_rect(track, theme::with_alpha(frame, 0.45), 1.0);
    let inner = Rect {
        x: track.x + 2.0,
        y: track.y + 2.0,
        width: (track.width - 4.0).max(8.0),
        height: (track.height - 4.0).max(4.0),
    };
    draw_segments(renderer, inner, m.ratio, 14, m.role_color, m.palette, true);
    let aux = Rect {
        x: track.x,
        y: track.y + track.height + 2.0,
        width: track.width,
        height: 3.0,
    };
    renderer.fill_rect(aux, theme::with_alpha(m.palette.prompt, 0.22));
    renderer.fill_rect(
        Rect {
            x: aux.x,
            y: aux.y,
            width: aux.width * m.ratio,
            height: aux.height,
        },
        m.palette.xp,
    );
}

/// Draw the 02 Action RPG / Fantasy runic style.
fn draw_runic(renderer: &mut dyn Renderer, m: &MeterDraw<'_>) {
    let r = m.rect;
    renderer.fill_rounded_rect(r, 8.0, m.palette.surface_elevated);
    renderer.stroke_rounded_rect(r, 8.0, m.palette.xp, 2.0);
    renderer.stroke_rounded_rect(
        Rect {
            x: r.x + 4.0,
            y: r.y + 4.0,
            width: r.width - 8.0,
            height: r.height - 8.0,
        },
        6.0,
        m.palette.border,
        1.0,
    );
    let crest = 22.0;
    let cx = r.x + (r.width - crest) * 0.5;
    renderer.fill_rounded_rect(
        Rect {
            x: cx,
            y: r.y - 6.0,
            width: crest,
            height: crest,
        },
        4.0,
        m.palette.xp,
    );
    let crest_rect = Rect {
        x: cx,
        y: r.y - 6.0,
        width: crest,
        height: crest,
    };
    let cx_text = hud_layout::center_x(renderer, crest_rect, m.role_glyph, 12.0);
    renderer.draw_text_raw(
        m.role_glyph,
        cx_text,
        hud_layout::center_y(crest_rect, 12.0),
        12.0,
        m.palette.surface,
    );
    let row_h = (r.height - 12.0) * 0.5;
    let track = Rect {
        x: r.x + 12.0,
        y: r.y + 8.0,
        width: r.width - 24.0,
        height: row_h - 4.0,
    };
    renderer.draw_linear_gradient(
        track,
        theme::with_alpha(m.role_color, 0.35),
        m.role_color,
        0.0,
    );
    renderer.fill_rect(
        Rect {
            x: track.x,
            y: track.y,
            width: track.width * m.ratio,
            height: track.height,
        },
        theme::with_alpha(m.role_color, 0.35),
    );
    let line = format!("{} {}", m.label, m.value_text);
    let line_x = hud_layout::center_x(renderer, track, &line, 12.0);
    renderer.draw_text_raw(
        &line,
        line_x,
        hud_layout::center_y(track, 12.0),
        12.0,
        m.palette.text,
    );
    let sub = Rect {
        x: track.x,
        y: track.y + track.height + 4.0,
        width: track.width,
        height: row_h - 8.0,
    };
    renderer.fill_rounded_rect(sub, 3.0, m.palette.track);
    renderer.fill_rounded_rect(
        Rect {
            x: sub.x,
            y: sub.y,
            width: sub.width * m.ratio,
            height: sub.height,
        },
        3.0,
        m.palette.xp,
    );
    if !m.state_tag.is_empty() {
        renderer.draw_text_raw(
            m.state_tag,
            sub.x + 8.0,
            hud_layout::center_y(sub, hud_layout::MIN_GLYPH),
            hud_layout::MIN_GLYPH,
            m.palette.text,
        );
    }
}

/// Draw the 03 Cyberpunk modular neon style.
fn draw_modular_neon(renderer: &mut dyn Renderer, m: &MeterDraw<'_>) {
    let r = m.rect;
    chamfer_frame(renderer, r, m.palette.prompt, 10.0, 2.0);
    let content_x = draw_role_badge(renderer, r, m.role_glyph, m.role_color, m.palette);
    let h = header_layout(renderer, m, content_x);
    draw_header(renderer, m, &h);
    let vent_w = 36.0;
    let mut track = holographic_track_rect(r, content_x, h.top + h.size + 4.0);
    track.width = (track.width - vent_w - hud_layout::GAP).max(24.0);
    draw_segments(renderer, track, m.ratio, 16, m.role_color, m.palette, false);
    let vent = Rect {
        x: track.x + track.width + hud_layout::GAP,
        y: track.y,
        width: vent_w,
        height: track.height,
    };
    for i in 0..4 {
        let y = vent.y + i as f32 * (vent.height / 4.0);
        renderer.draw_line(
            vent.x,
            y,
            vent.x + vent.width,
            y,
            theme::with_alpha(m.palette.prompt, 0.45),
            1.0,
        );
    }
}

/// Draw the 04 Hardcore survival diagnostic / biometric style.
fn draw_biometric(renderer: &mut dyn Renderer, m: &MeterDraw<'_>) {
    let r = m.rect;
    renderer.fill_rounded_rect(r, 6.0, m.palette.surface_elevated);
    renderer.stroke_rounded_rect(r, 6.0, m.palette.border, 2.0);
    for (rx, ry) in [
        (r.x + 8.0, r.y + 8.0),
        (r.x + r.width - 8.0, r.y + 8.0),
        (r.x + 8.0, r.y + r.height - 8.0),
        (r.x + r.width - 8.0, r.y + r.height - 8.0),
    ] {
        renderer.fill_rounded_rect(
            Rect {
                x: rx - 3.0,
                y: ry - 3.0,
                width: 6.0,
                height: 6.0,
            },
            3.0,
            m.palette.border,
        );
    }
    let wave = Rect {
        x: r.x + 18.0,
        y: r.y + 16.0,
        width: r.width * 0.44,
        height: (r.height - 32.0).max(16.0),
    };
    renderer.stroke_rect(wave, theme::with_alpha(m.palette.border, 0.5), 1.0);
    draw_waveform(renderer, wave, m.palette.health);
    let rows = ["HYDRATION", "STAMINA", "OXYGEN", "ARMOR"];
    for (i, name) in rows.iter().enumerate() {
        let y = r.y + 16.0 + i as f32 * ((r.height - 32.0) / 4.0);
        let pct = if i == 1 {
            m.ratio
        } else {
            0.86 - i as f32 * 0.08
        };
        renderer.draw_text_raw(
            name,
            wave.x + wave.width + 12.0,
            baseline(y, hud_layout::MIN_GLYPH),
            hud_layout::MIN_GLYPH,
            m.palette.text_muted,
        );
        let bar = Rect {
            x: wave.x + wave.width + 86.0,
            y: y + 2.0,
            width: (r.width - wave.width - 116.0).max(12.0),
            height: 5.0,
        };
        renderer.fill_rect(bar, m.palette.track);
        renderer.fill_rect(
            Rect {
                x: bar.x,
                y: bar.y,
                width: bar.width * pct,
                height: bar.height,
            },
            m.role_color,
        );
    }
}

/// Draw the 05 Mech / Exosuit curved diegetic style.
fn draw_diegetic(renderer: &mut dyn Renderer, m: &MeterDraw<'_>) {
    let r = m.rect;
    chamfer_frame(renderer, r, m.palette.border, 18.0, 2.0);
    let label = truncate(renderer, m.label, 11.0, r.width - 24.0);
    let label_x = hud_layout::center_x(renderer, r, &label, 11.0);
    renderer.draw_text_raw(
        &label,
        label_x,
        baseline(r.y + 5.0, 11.0),
        11.0,
        m.palette.text,
    );
    for band in 0..3 {
        let inset = 14.0 + band as f32 * 8.0;
        let y = r.y + 22.0 + band as f32 * ((r.height - 34.0) / 3.0);
        let h = 10.0;
        let track = Rect {
            x: r.x + inset,
            y,
            width: (r.width - inset * 2.0).max(20.0),
            height: h,
        };
        let ratio = if band == 0 {
            m.ratio
        } else {
            (m.ratio * (1.0 - band as f32 * 0.15)).max(0.1)
        };
        let color = if band == 1 {
            m.palette.warning
        } else {
            m.role_color
        };
        draw_segments(renderer, track, ratio, 16, color, m.palette, false);
    }
}

/// Draw the 06 Competitive minimalist / dynamic style.
fn draw_competitive(renderer: &mut dyn Renderer, m: &MeterDraw<'_>) {
    let r = m.rect;
    let rows = 3;
    let row_h = (r.height - 8.0) / rows as f32;
    for i in 0..rows {
        let y = r.y + i as f32 * row_h;
        let slant = 14.0;
        let track = Rect {
            x: r.x + slant,
            y: y + 4.0,
            width: (r.width - slant * 2.0).max(20.0),
            height: (row_h - 10.0).max(6.0),
        };
        let ratio = if i == 0 {
            m.ratio
        } else if i == 1 {
            (m.ratio * 0.8).max(0.1)
        } else {
            1.0
        };
        let color = if i == 0 {
            m.role_color
        } else if i == 1 {
            m.palette.xp
        } else {
            m.palette.prompt
        };
        renderer.draw_line(
            r.x + slant,
            track.y,
            r.x,
            track.y + track.height,
            theme::with_alpha(m.palette.border, 0.7),
            1.5,
        );
        renderer.draw_line(
            r.x + r.width - slant,
            track.y,
            r.x + r.width,
            track.y + track.height,
            theme::with_alpha(m.palette.border, 0.7),
            1.5,
        );
        draw_segments(renderer, track, ratio, 12, color, m.palette, false);
        if i == 0 {
            renderer.draw_text_raw(
                m.label,
                track.x + 4.0,
                baseline(track.y - 10.0, hud_layout::MIN_GLYPH),
                hud_layout::MIN_GLYPH,
                m.palette.text_muted,
            );
        }
    }
    let value_x = hud_layout::right_x(renderer, r, m.value_text, 12.0, hud_layout::PAD);
    renderer.draw_text_raw(
        m.value_text,
        value_x,
        baseline(r.y + r.height - 12.0, 12.0),
        12.0,
        m.palette.xp,
    );
}

/// Dispatch a meter to its style renderer.
pub(crate) fn draw_styled_meter(
    renderer: &mut dyn Renderer,
    style: crate::game::MeterStyle,
    m: &MeterDraw<'_>,
) {
    match style {
        crate::game::MeterStyle::Holographic => draw_holographic(renderer, m),
        crate::game::MeterStyle::Runic => draw_runic(renderer, m),
        crate::game::MeterStyle::ModularNeon => draw_modular_neon(renderer, m),
        crate::game::MeterStyle::Biometric => draw_biometric(renderer, m),
        crate::game::MeterStyle::Diegetic => draw_diegetic(renderer, m),
        crate::game::MeterStyle::Competitive => draw_competitive(renderer, m),
    }
}
