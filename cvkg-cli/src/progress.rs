//! Small terminal progress bars for CLI commands.
//!
//! Provides a pure formatter for deterministic tests and a lightweight
//! in-place animator for TTY terminals. Non-TTY output falls back to plain
//! line prints to keep logs readable.

use std::io::{self, IsTerminal, Write};
use std::thread;
use std::time::Duration;

const RIFLE_LTR: &str = "︻デ═一";
const TANK_TOP: &str = " ◢▀█▀╕═══";
const TANK_BOT: &str = "◥◉⠿◉⠿◉◤";

/// Render a single left-to-right rifle progress bar frame.
///
/// `progress` is clamped to `0.0..=1.0`. `width` is the lane width in chars.
pub fn rifle_progress_bar(progress: f32, width: usize) -> String {
    let width = width.max(1);
    let p = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let filled = ((p * width as f32).round() as usize).min(width);

    let mut lane = vec!['·'; width];
    if p >= 1.0 {
        for slot in &mut lane {
            *slot = '═';
        }
    } else if filled > 0 {
        for slot in lane.iter_mut().take(filled.saturating_sub(1)) {
            *slot = '─';
        }
        lane[filled - 1] = '▸';
    }

    let lane_str: String = lane.into_iter().collect();
    let target = if p >= 1.0 { "✦HIT✦" } else { "[TGT]" };
    format!("{RIFLE_LTR}  {lane_str}  {target} {:>3.0}%", p * 100.0)
}

/// Print/animate a progress bar.
///
/// When `stdout` is a TTY and `animate` is true, renders in place with CR/clear.
/// Otherwise prints a single snapshot line.
pub fn render_progress(label: &str, progress: f32, width: usize, animate: bool) -> io::Result<()> {
    let line = rifle_progress_bar(progress, width);
    let mut out = io::stdout();
    if animate && out.is_terminal() {
        write!(out, "\r\x1b[2K{label} {line}")?;
        out.flush()?;
    } else {
        writeln!(out, "{label} {line}")?;
    }
    Ok(())
}

/// Render a 2-line matched-weight tank progress bar frame.
///
/// Returns `(top, bottom)`. `progress` is clamped to `0.0..=1.0`.
/// When `recoil` is true, the top line shifts right by one space to depict a shot kickback.
pub fn tank_progress_bar(progress: f32, width: usize, recoil: bool) -> (String, String) {
    let width = width.max(1);
    let p = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let filled = ((p * width as f32).round() as usize).min(width);

    let mut lane = vec!['·'; width];
    if p >= 1.0 {
        for slot in &mut lane {
            *slot = '═';
        }
    } else if filled > 0 {
        for slot in lane.iter_mut().take(filled.saturating_sub(1)) {
            *slot = '─';
        }
        lane[filled - 1] = '▸';
    }

    let lane_str: String = lane.into_iter().collect();
    let status = if p >= 1.0 { "✦HIT✦" } else { "[TGT]" };
    let top_prefix = if recoil {
        "  ◢▀█▀╕═══"
    } else {
        TANK_TOP
    };
    let top = format!("{top_prefix} {lane_str}  {status} {:>3.0}%", p * 100.0);
    let bot = TANK_BOT.to_string();
    (top, bot)
}

/// Animate a short rifle progress sequence for a CLI step.
///
/// Intended for command-level UX; non-TTY output emits only the final snapshot.
pub fn animate_step(label: &str, width: usize, steps: usize, frame_ms: u64) -> io::Result<()> {
    let mut out = io::stdout();
    let tty = out.is_terminal();
    let steps = steps.max(1);
    if !tty {
        let line = rifle_progress_bar(1.0, width);
        writeln!(out, "{label} {line}")?;
        return Ok(());
    }
    for i in 0..=steps {
        let p = i as f32 / steps as f32;
        let line = rifle_progress_bar(p, width);
        write!(out, "\r\x1b[2K{label} {line}")?;
        out.flush()?;
        thread::sleep(Duration::from_millis(frame_ms));
    }
    writeln!(out)?;
    Ok(())
}

/// Animate a 2-line tank progress sequence for a CLI step.
///
/// Uses ANSI cursor movement to repaint both lines on TTYs; non-TTY output
/// emits only the final snapshot. The top line briefly recoils at 1%.
pub fn animate_tank_step(label: &str, width: usize, steps: usize, frame_ms: u64) -> io::Result<()> {
    let mut out = io::stdout();
    let tty = out.is_terminal();
    let steps = steps.max(1);
    if !tty {
        let (top, bot) = tank_progress_bar(1.0, width, false);
        writeln!(out, "{label} {top}")?;
        writeln!(out, "{label} {bot}")?;
        return Ok(());
    }

    let (top, bot) = tank_progress_bar(0.0, width, false);
    writeln!(out, "{label} {top}")?;
    write!(out, "{label} {bot}")?;
    out.flush()?;

    for i in 1..=steps {
        let p = i as f32 / steps as f32;
        let pct = (p * 100.0).round() as i32;
        let recoil = pct == 1;
        let (top, bot) = tank_progress_bar(p, width, recoil);
        write!(out, "\x1b[1A\r\x1b[2K{label} {top}\n\x1b[2K{label} {bot}")?;
        out.flush()?;
        thread::sleep(Duration::from_millis(frame_ms));
    }
    writeln!(out)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{rifle_progress_bar, tank_progress_bar};

    #[test]
    fn renders_start_middle_end_frames() {
        assert!(rifle_progress_bar(0.0, 10).contains("[TGT]   0%"));
        assert!(rifle_progress_bar(0.4, 10).contains("▸"));
        let done = rifle_progress_bar(1.0, 10);
        assert!(done.contains("✦HIT✦"));
        assert!(done.contains("100%"));
    }

    #[test]
    fn clamps_non_finite_and_out_of_range() {
        assert!(rifle_progress_bar(f32::NAN, 8).contains("  0%"));
        assert!(rifle_progress_bar(2.0, 8).contains("100%"));
        assert!(rifle_progress_bar(-1.0, 8).contains("  0%"));
    }

    #[test]
    fn tank_bar_renders_two_lines() {
        let (top, bot) = tank_progress_bar(0.0, 10, false);
        assert!(top.contains("◢▀█▀╕═══"));
        assert!(top.contains("[TGT]"));
        assert_eq!(bot, "◥◉⠿◉⠿◉◤");
        let (done_top, _) = tank_progress_bar(1.0, 10, false);
        assert!(done_top.contains("✦HIT✦"));
        assert!(done_top.contains("100%"));
    }

    #[test]
    fn tank_bar_recoil_shifts_top_line() {
        let (normal, bot_n) = tank_progress_bar(0.01, 10, false);
        let (recoil, bot_r) = tank_progress_bar(0.01, 10, true);
        assert!(normal.starts_with(" ◢▀█▀╕═══"));
        assert!(recoil.starts_with("  ◢▀█▀╕═══"));
        assert_eq!(bot_n, bot_r);
        assert!(recoil.contains("  1%"));
    }
}
