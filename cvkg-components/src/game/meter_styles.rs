//! Six visual languages for game HUD meters, derived from [`GamePalette`].
//!
//! Every style draws chamfered, segmented, curved, or waveform-enriched HUD
//! geometry using primitives that work on both `SoftwareRenderer` and
//! `GpuRenderer` (`fill_rect`, `fill_rounded_rect`, `draw_line`,
//! `draw_linear_gradient`, `draw_text_raw`). `fill_polygon` is intentionally
//! avoided because `SoftwareRenderer` treats it as a no-op.

use crate::{game::MeterStyle, theme};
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
    pub palette: &'a crate::game::GamePalette,
}

/// Convert a desired glyph top edge into `draw_text_raw`'s y argument.
fn baseline(top: f32, size: f32) -> f32 {
    top - size * 0.25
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
    palette: &crate::game::GamePalette,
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
            renderer.draw_line(x, y_top(track, h), x + cell_w - slant, y_top(track, h), color, 3.0);
            renderer.draw_line(
                x + slant,
                y_top(track, h) + h,
                x + cell_w,
                y_top(track, h) + h,
                color,
                3.0,
            );
            renderer.draw_line(x, y_top(track, h), x + slant, y_top(track, h) + h, color, 2.0);
            renderer.draw_line(
                x + cell_w - slant,
                y_top(track, h),
                x + cell_w,
                y_top(track, h) + h,
                color,
                2.0,
            );
        } else {
            renderer.fill_rounded_rect(Rect { x, y: track.y, width: cell_w, height: h }, 1.0, color);
        }
    }
}

/// Helper returning the top y of a track (keeps chevron math readable).
fn y_top(track: Rect, _h: f32) -> f32 {
    track.y
}

/// Draw a stylized ECG/biometric waveform inside a diagnostic frame.
fn draw_waveform(renderer: &mut dyn Renderer, rect: Rect, color: [f32; 4]) {
    let mid = rect.y + rect.height * 0.5;
    let amp = rect.height * 0.36;
    let steps = 24;
    let dx = rect.width / steps as f32;
    for i in 0..steps {
        let t = i as f32 / steps as f32;
        let y0 = if t > 0.45 && t < 0.52 {
            mid - amp
        } else if t >= 0.52 && t < 0.58 {
            mid + amp
        } else if t >= 0.76 && t < 0.82 {
            mid - amp * 0.55
        } else {
            mid + ((t * 26.0).sin() * amp * 0.14)
        };
        let t1 = (i + 1) as f32 / steps as f32;
        let y1 = if t1 > 0.45 && t1 < 0.52 {
            mid - amp
        } else if t1 >= 0.52 && t1 < 0.58 {
            mid + amp
        } else if t1 >= 0.76 && t1 < 0.82 {
            mid - amp * 0.55
        } else {
            mid + ((t1 * 26.0).sin() * amp * 0.14)
        };
        renderer.draw_line(rect.x + i as f32 * dx, y0, rect.x + (i + 1) as f32 * dx, y1, color, 1.5);
    }
}

/// Draw the 01 Sci-Fi Tactical holographic style.
fn draw_holographic(renderer: &mut dyn Renderer, m: &MeterDraw<'_>) {
    let r = m.rect;
    chamfer_frame(renderer, r, m.palette.prompt, 12.0, 2.0);
    let header_h = 20.0;
    renderer.draw_text_raw(
        m.label,
        r.x + 14.0,
        baseline(r.y + 6.0, 11.0),
        11.0,
        m.palette.text,
    );
    let value_w = renderer.measure_text(m.value_text, 11.0).0;
    renderer.draw_text_raw(
        m.value_text,
        r.x + r.width - 14.0 - value_w,
        baseline(r.y + 6.0, 11.0),
        11.0,
        m.palette.text,
    );
    let track = Rect {
        x: r.x + 12.0,
        y: r.y + header_h,
        width: r.width - 24.0,
        height: (r.height - header_h - 14.0).max(8.0),
    };
    draw_segments(renderer, track, m.ratio, 14, m.role_color, m.palette, true);
    // Auxiliary energy strip along the bottom, with warning glyphs.
    let aux = Rect { x: track.x, y: track.y + track.height + 5.0, width: track.width, height: 4.0 };
    renderer.fill_rect(aux, theme::with_alpha(m.palette.prompt, 0.22));
    renderer.fill_rect(Rect { x: aux.x, y: aux.y, width: aux.width * m.ratio, height: aux.height }, m.palette.xp);
    if !m.warn_glyph.is_empty() {
        renderer.draw_text_raw(m.warn_glyph, r.x + r.width - 26.0, baseline(r.y + header_h - 2.0, 13.0), 13.0, m.palette.critical);
    }
}

/// Draw the 02 Action RPG / Fantasy runic style.
fn draw_runic(renderer: &mut dyn Renderer, m: &MeterDraw<'_>) {
    let r = m.rect;
    renderer.fill_rounded_rect(r, 8.0, m.palette.surface_elevated);
    renderer.stroke_rounded_rect(r, 8.0, m.palette.xp, 2.0);
    renderer.stroke_rounded_rect(Rect { x: r.x + 4.0, y: r.y + 4.0, width: r.width - 8.0, height: r.height - 8.0 }, 6.0, m.palette.border, 1.0);
    // Center crest medallion with role glyph.
    let crest = 22.0;
    let cx = r.x + (r.width - crest) * 0.5;
    renderer.fill_rounded_rect(Rect { x: cx, y: r.y - 6.0, width: crest, height: crest }, 4.0, m.palette.xp);
    renderer.draw_text_raw(m.role_glyph, cx + 6.0, baseline(r.y - 2.0, 12.0), 12.0, m.palette.surface);
    let row_h = (r.height - 12.0) * 0.5;
    let track = Rect { x: r.x + 12.0, y: r.y + 8.0, width: r.width - 24.0, height: row_h - 4.0 };
    renderer.draw_linear_gradient(track, theme::with_alpha(m.role_color, 0.35), m.role_color, 0.0);
    renderer.fill_rect(Rect { x: track.x, y: track.y, width: track.width * m.ratio, height: track.height }, theme::with_alpha(m.role_color, 0.35));
    renderer.draw_text_raw(
        &format!("{} {}", m.label, m.value_text),
        track.x + 8.0,
        baseline(track.y + (track.height - 12.0) * 0.5, 12.0),
        12.0,
        m.palette.text,
    );
    let sub = Rect { x: track.x, y: track.y + track.height + 4.0, width: track.width, height: row_h - 8.0 };
    renderer.fill_rounded_rect(sub, 3.0, m.palette.track);
    renderer.fill_rounded_rect(Rect { x: sub.x, y: sub.y, width: sub.width * m.ratio, height: sub.height }, 3.0, m.palette.xp);
    renderer.draw_text_raw(m.state_tag, sub.x + 8.0, baseline(sub.y + (sub.height - 10.0) * 0.5, 10.0), 10.0, m.palette.text);
}

/// Draw the 03 Cyberpunk modular neon style.
fn draw_modular_neon(renderer: &mut dyn Renderer, m: &MeterDraw<'_>) {
    let r = m.rect;
    chamfer_frame(renderer, r, m.palette.prompt, 10.0, 2.0);
    renderer.draw_text_raw(m.label, r.x + 12.0, baseline(r.y + 5.0, 11.0), 11.0, m.palette.text);
    let track = Rect { x: r.x + 12.0, y: r.y + 22.0, width: r.width - 70.0, height: (r.height - 30.0).max(8.0) };
    draw_segments(renderer, track, m.ratio, 16, m.role_color, m.palette, false);
    // Right-side vent grid.
    let vent = Rect { x: r.x + r.width - 48.0, y: track.y, width: 36.0, height: track.height };
    for i in 0..4 {
        let y = vent.y + i as f32 * (vent.height / 4.0);
        renderer.draw_line(vent.x, y, vent.x + vent.width, y, theme::with_alpha(m.palette.prompt, 0.45), 1.0);
    }
    if !m.warn_glyph.is_empty() {
        renderer.draw_text_raw(m.warn_glyph, r.x + r.width - 24.0, baseline(r.y + 5.0, 13.0), 13.0, m.palette.critical);
    }
}

/// Draw the 04 Hardcore survival diagnostic / biometric style.
fn draw_biometric(renderer: &mut dyn Renderer, m: &MeterDraw<'_>) {
    let r = m.rect;
    renderer.fill_rounded_rect(r, 6.0, m.palette.surface_elevated);
    renderer.stroke_rounded_rect(r, 6.0, m.palette.border, 2.0);
    // Four corner rivets.
    for (rx, ry) in [(r.x + 8.0, r.y + 8.0), (r.x + r.width - 8.0, r.y + 8.0), (r.x + 8.0, r.y + r.height - 8.0), (r.x + r.width - 8.0, r.y + r.height - 8.0)] {
        renderer.fill_rounded_rect(Rect { x: rx - 3.0, y: ry - 3.0, width: 6.0, height: 6.0 }, 3.0, m.palette.border);
    }
    let wave = Rect { x: r.x + 18.0, y: r.y + 16.0, width: r.width * 0.44, height: (r.height - 32.0).max(16.0) };
    renderer.stroke_rect(wave, theme::with_alpha(m.palette.border, 0.5), 1.0);
    draw_waveform(renderer, wave, m.palette.health);
    let rows = ["HYDRATION", "STAMINA", "OXYGEN", "ARMOR"];
    for (i, name) in rows.iter().enumerate() {
        let y = r.y + 16.0 + i as f32 * ((r.height - 32.0) / 4.0);
        let pct = if i == 1 { m.ratio } else { 0.86 - i as f32 * 0.08 };
        renderer.draw_text_raw(name, wave.x + wave.width + 12.0, baseline(y, 10.0), 10.0, m.palette.text_muted);
        let bar = Rect { x: wave.x + wave.width + 86.0, y: y + 2.0, width: (r.width - wave.width - 116.0).max(12.0), height: 5.0 };
        renderer.fill_rect(bar, m.palette.track);
        renderer.fill_rect(Rect { x: bar.x, y: bar.y, width: bar.width * pct, height: bar.height }, m.role_color);
    }
}

/// Draw the 05 Mech / Exosuit curved diegetic style.
fn draw_diegetic(renderer: &mut dyn Renderer, m: &MeterDraw<'_>) {
    let r = m.rect;
    chamfer_frame(renderer, r, m.palette.border, 18.0, 2.0);
    let label_w = renderer.measure_text(m.label, 11.0).0;
    renderer.draw_text_raw(m.label, r.x + (r.width - label_w) * 0.5, baseline(r.y + 5.0, 11.0), 11.0, m.palette.text);
    // Three stacked arc-like segmented bands with slight horizontal inset progression.
    for band in 0..3 {
        let inset = 14.0 + band as f32 * 8.0;
        let y = r.y + 22.0 + band as f32 * ((r.height - 34.0) / 3.0);
        let h = 10.0;
        let track = Rect { x: r.x + inset, y, width: (r.width - inset * 2.0).max(20.0), height: h };
        let ratio = if band == 0 { m.ratio } else { (m.ratio * (1.0 - band as f32 * 0.15)).max(0.1) };
        let color = if band == 1 { m.palette.warning } else { m.role_color };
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
        let track = Rect { x: r.x + slant, y: y + 4.0, width: (r.width - slant * 2.0).max(20.0), height: (row_h - 10.0).max(6.0) };
        let ratio = if i == 0 { m.ratio } else if i == 1 { (m.ratio * 0.8).max(0.1) } else { 1.0 };
        let color = if i == 0 { m.role_color } else if i == 1 { m.palette.xp } else { m.palette.prompt };
        // Slanted frame edges drawn with lines; fill cells drawn with segments.
        renderer.draw_line(r.x + slant, track.y, r.x, track.y + track.height, theme::with_alpha(m.palette.border, 0.7), 1.5);
        renderer.draw_line(r.x + r.width - slant, track.y, r.x + r.width, track.y + track.height, theme::with_alpha(m.palette.border, 0.7), 1.5);
        draw_segments(renderer, track, ratio, 12, color, m.palette, false);
        if i == 0 {
            renderer.draw_text_raw(m.label, track.x + 4.0, baseline(track.y - 10.0, 10.0), 10.0, m.palette.text_muted);
        }
    }
    renderer.draw_text_raw(m.value_text, r.x + r.width - 70.0, baseline(r.y + r.height - 12.0, 12.0), 12.0, m.palette.xp);
}

/// Dispatch a meter to its style renderer.
pub(crate) fn draw_styled_meter(renderer: &mut dyn Renderer, style: MeterStyle, m: &MeterDraw<'_>) {
    match style {
        MeterStyle::Holographic => draw_holographic(renderer, m),
        MeterStyle::Runic => draw_runic(renderer, m),
        MeterStyle::ModularNeon => draw_modular_neon(renderer, m),
        MeterStyle::Biometric => draw_biometric(renderer, m),
        MeterStyle::Diegetic => draw_diegetic(renderer, m),
        MeterStyle::Competitive => draw_competitive(renderer, m),
    }
}
