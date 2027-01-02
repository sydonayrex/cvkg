//! Shared SMIL/SVG animation timeline used by both GPU and software renderers.
//!
//! # Contract
//! - Parsing is tolerant: invalid or unsupported fields are ignored rather than panicking.
//! - `evaluate_at` is deterministic for a given time; callers can seek exact frames.
//! - Reduced motion is handled by callers (freeze at 0 or final state) so this module
//!   stays a pure timeline calculator.

use std::ops::Range;

/// Interpolation mode for keyframe evaluation.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum CalcMode {
    /// Linear interpolation between keyframes (default).
    #[default]
    Linear,
    /// Jump to keyframe value (no interpolation).
    Discrete,
    /// Cubic-bezier interpolation using `key_splines`.
    Spline,
}

/// A parsed SVG animation primitive (`animate`, `animateTransform`, `set`, `animateMotion`).
#[derive(Clone, Debug)]
pub struct SvgAnimation {
    /// Target element id (without '#').
    pub target_id: String,
    /// Animated attribute name (`transform`, `opacity`, `stroke-dashoffset`, `d`, ...).
    pub attribute_name: String,
    /// Keyframe values. Numeric attributes store scalar values; non-numeric keep raw strings.
    pub keyframe_values: Vec<f32>,
    /// Raw keyframe values for non-numeric attributes (e.g. `d` path morphing).
    pub keyframe_strings: Vec<String>,
    /// Optional normalized key times (`0..1`). Empty => uniform spacing.
    pub key_times: Vec<f32>,
    /// Cubic-bezier control points per segment `[x1, y1, x2, y2]` for `calcMode="spline"`.
    pub key_splines: Vec<[f32; 4]>,
    /// Interpolation mode.
    pub calc_mode: CalcMode,
    /// Begin time in seconds.
    pub begin: f32,
    /// Duration in seconds (`INFINITY` for indefinite).
    pub duration: f32,
    /// Repeat count (`None` = indefinite when duration is finite).
    pub repeat_count: Option<u32>,
    /// Whether to freeze at the final value after the active interval ends.
    pub fill_freeze: bool,
    /// Transform type for `animateTransform` (`rotate`, `translate`, `scale`, `skewX`, `skewY`).
    pub transform_type: String,
    /// Vertex range in the owning `SvgModel` (filled during tessellation).
    pub vertex_range: Range<usize>,
    /// Path length in SVG user units, used to normalize stroke-dashoffset/arrays.
    pub path_length: f32,
    /// Motion path points for animateMotion (sampled polyline in SVG user units).
    pub motion_path: Vec<(f32, f32)>,
    /// animateMotion rotate mode: "auto", "auto-reverse", or fixed degrees string.
    pub motion_rotate: String,
    /// animateMotion keyPoints (normalized distance along path) overriding default pacing.
    pub motion_key_points: Vec<f32>,
    /// animateMotion origin attribute (SVG `origin`; path-relative offset basis).
    pub motion_origin: String,
    /// animateMotion keyTimes for distance/keyPoints pacing.
    pub motion_key_times: Vec<f32>,
}

impl Default for SvgAnimation {
    fn default() -> Self {
        Self {
            target_id: String::new(),
            attribute_name: String::new(),
            keyframe_values: Vec::new(),
            keyframe_strings: Vec::new(),
            key_times: Vec::new(),
            key_splines: Vec::new(),
            calc_mode: CalcMode::Linear,
            begin: 0.0,
            duration: 1.0,
            repeat_count: None,
            fill_freeze: false,
            transform_type: String::new(),
            vertex_range: 0..0,
            path_length: 0.0,
            motion_path: Vec::new(),
            motion_rotate: String::new(),
            motion_key_points: Vec::new(),
            motion_origin: String::new(),
            motion_key_times: Vec::new(),
        }
    }
}

impl SvgAnimation {
    /// Evaluate the animation at absolute time `time_secs`.
    ///
    /// Returns `None` before `begin` or after a finite, non-frozen animation ends.
    pub fn evaluate_at(&self, time_secs: f32) -> Option<f32> {
        let t = time_secs - self.begin;
        if t < 0.0 {
            return if self.fill_freeze && self.begin <= 0.0 {
                self.value_at_normalized(0.0)
            } else {
                None
            };
        }

        if self.duration.is_infinite() || self.duration <= 0.0 {
            // Indefinite or instant: return first/only value.
            return self
                .value_at_normalized(0.0)
                .or_else(|| self.keyframe_values.last().copied());
        }

        let total = self.duration * self.repeat_count.unwrap_or(u32::MAX) as f32;
        let active = if self.repeat_count.is_none() {
            true
        } else {
            t <= total + f32::EPSILON
        };

        if !active {
            return if self.fill_freeze {
                self.value_at_normalized(1.0)
            } else {
                None
            };
        }

        let local = if self.repeat_count.is_none() {
            t % self.duration
        } else {
            t.min(total)
        };
        let norm = (local / self.duration).clamp(0.0, 1.0);
        self.value_at_normalized(norm)
    }

    /// Evaluate a string animation (e.g. `d` path morph, `stop-color`) at time.
    /// Uses discrete steps for now (safe for unequal path command lists).
    pub fn evaluate_string_at(&self, time_secs: f32) -> Option<String> {
        if self.keyframe_strings.is_empty() {
            return None;
        }
        let t = time_secs - self.begin;
        if t < 0.0 {
            return self
                .fill_freeze
                .then(|| self.keyframe_strings.first().cloned())
                .flatten();
        }
        if self.duration.is_infinite() || self.duration <= 0.0 {
            return self.keyframe_strings.first().cloned();
        }
        let total = self.duration * self.repeat_count.unwrap_or(u32::MAX) as f32;
        let active = self.repeat_count.is_none() || t <= total + f32::EPSILON;
        if !active {
            return if self.fill_freeze {
                self.keyframe_strings.last().cloned()
            } else {
                None
            };
        }
        let local = if self.repeat_count.is_none() {
            t % self.duration
        } else {
            t.min(total)
        };
        let norm = (local / self.duration).clamp(0.0, 1.0);
        let n = self.keyframe_strings.len();
        if n == 1 {
            return Some(self.keyframe_strings[0].clone());
        }
        // Discrete selection by key_times or uniform spacing.
        let idx = if !self.key_times.is_empty() && self.key_times.len() == n {
            let mut k = 0usize;
            for (i, kt) in self.key_times.iter().enumerate() {
                if norm + 1e-6 >= *kt {
                    k = i;
                }
            }
            k
        } else {
            ((norm * (n as f32 - 1.0)).round() as usize).min(n - 1)
        };
        Some(self.keyframe_strings[idx].clone())
    }
    /// Compute SMIL-paced normalized progress (0..1) at `time_secs`, accounting
    /// for begin, duration, repeatCount, freeze, and calcMode/spline/keyTimes.
    pub fn normalized_progress_at(&self, time_secs: f32) -> f32 {
        let t = time_secs - self.begin;
        if t < 0.0 {
            return 0.0;
        }
        if self.duration.is_infinite() || self.duration <= 0.0 {
            return 0.0;
        }
        let total = self.duration * self.repeat_count.unwrap_or(u32::MAX) as f32;
        if let Some(_n) = self.repeat_count
            && t >= total - f32::EPSILON
        {
            return if self.fill_freeze { 1.0 } else { 0.0 };
        }
        let local = if self.repeat_count.is_none() && t >= self.duration - f32::EPSILON {
            self.duration
        } else {
            t % self.duration
        };
        let norm = (local / self.duration).clamp(0.0, 1.0);
        if self.calc_mode == CalcMode::Spline && !self.key_splines.is_empty() {
            let n = self.key_splines.len();
            let scaled = (norm * n as f32).min(n as f32 - f32::EPSILON);
            let idx = (scaled.floor() as usize).min(n - 1);
            let seg = scaled - idx as f32;
            let [x1, y1, x2, y2] = self.key_splines[idx];
            let lo = self
                .key_times
                .get(idx)
                .copied()
                .unwrap_or(idx as f32 / n as f32);
            let hi = self
                .key_times
                .get(idx + 1)
                .copied()
                .unwrap_or((idx + 1) as f32 / n as f32);
            return (lo + (hi - lo) * cubic_bezier_y_for_x(x1, y1, x2, y2, seg)).clamp(0.0, 1.0);
        }
        if !self.key_times.is_empty()
            && self.key_times.len() > 1
            && self.calc_mode == CalcMode::Linear
        {
            let n = self.key_times.len() - 1;
            let scaled = (norm * n as f32).min(n as f32 - f32::EPSILON);
            let idx = scaled.floor() as usize;
            let seg = scaled - idx as f32;
            return (self.key_times[idx] + (self.key_times[idx + 1] - self.key_times[idx]) * seg)
                .clamp(0.0, 1.0);
        }
        norm
    }

    /// Motion-path distance fraction (0..1) at `time_secs`, honoring keyPoints
    /// (SMIL distance fractions) and calcMode="paced" (arc-length pacing).
    pub fn motion_distance_at(&self, time_secs: f32) -> f32 {
        let norm = self.normalized_progress_at(time_secs);
        let frac = if !self.motion_key_points.is_empty() {
            let n = self.motion_key_points.len();
            if n == 1 {
                self.motion_key_points[0]
            } else {
                // When keyTimes matches keyPoints, pace each keyPoints segment temporally.
                if self.motion_key_times.len() == n {
                    let mut idx = 0usize;
                    for (i, kt) in self.motion_key_times.iter().enumerate() {
                        if norm + 1e-6 >= *kt {
                            idx = i;
                        }
                    }
                    let lo = self.motion_key_times[idx];
                    let hi = self.motion_key_times.get(idx + 1).copied().unwrap_or(1.0);
                    let seg = if (hi - lo).abs() > f32::EPSILON {
                        ((norm - lo) / (hi - lo)).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let next = (idx + 1).min(n - 1);
                    self.motion_key_points[idx]
                        + (self.motion_key_points[next] - self.motion_key_points[idx]) * seg
                } else {
                    let scaled = (norm * (n - 1) as f32).min((n - 1) as f32 - f32::EPSILON);
                    let idx = scaled.floor() as usize;
                    let next = (idx + 1).min(n - 1);
                    let seg = scaled - idx as f32;
                    self.motion_key_points[idx]
                        + (self.motion_key_points[next] - self.motion_key_points[idx]) * seg
                }
            }
        } else {
            norm
        };
        frac.clamp(0.0, 1.0)
    }

    /// Evaluate a numeric keyframe list at normalized time `t` in `0..1`.
    pub fn value_at_normalized(&self, t: f32) -> Option<f32> {
        let vals = &self.keyframe_values;
        if vals.is_empty() {
            return None;
        }
        if vals.len() == 1 || t <= 0.0 {
            return Some(vals[0]);
        }
        if t >= 1.0 {
            return vals.last().copied();
        }

        let times = if self.key_times.len() == vals.len() {
            self.key_times.clone()
        } else {
            uniform_times(vals.len())
        };

        let mut seg = 0usize;
        while seg + 1 < times.len() && t > times[seg + 1] {
            seg += 1;
        }
        let seg_end = (seg + 1).min(vals.len() - 1);
        let t0 = times.get(seg).copied().unwrap_or(0.0);
        let t1 = times.get(seg_end).copied().unwrap_or(1.0);
        let local = if (t1 - t0).abs() <= f32::EPSILON {
            1.0
        } else {
            ((t - t0) / (t1 - t0)).clamp(0.0, 1.0)
        };

        let eased = match self.calc_mode {
            CalcMode::Discrete => 0.0,
            CalcMode::Linear => local,
            CalcMode::Spline => {
                let sp = self
                    .key_splines
                    .get(seg)
                    .copied()
                    .unwrap_or([0.0, 0.0, 1.0, 1.0]);
                cubic_bezier_y_for_x(sp[0], sp[1], sp[2], sp[3], local)
            }
        };

        if matches!(self.calc_mode, CalcMode::Discrete) {
            Some(vals[seg])
        } else {
            Some(vals[seg] + (vals[seg_end] - vals[seg]) * eased)
        }
    }
}

fn uniform_times(n: usize) -> Vec<f32> {
    if n <= 1 {
        return vec![0.0];
    }
    (0..n).map(|i| i as f32 / (n - 1) as f32).collect()
}

/// Evaluate cubic-bezier y for a given x using a small fixed-iteration Newton solve.
pub fn cubic_bezier_y_for_x(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let mut t = x;
    for _ in 0..5 {
        let x_est = cubic_bezier(t, 0.0, x1, x2, 1.0);
        let dx = cubic_bezier_derivative(t, 0.0, x1, x2, 1.0);
        if dx.abs() <= 1e-5 {
            break;
        }
        t = (t - (x_est - x) / dx).clamp(0.0, 1.0);
    }
    cubic_bezier(t, 0.0, y1, y2, 1.0).clamp(0.0, 1.0)
}

fn cubic_bezier(t: f32, p0: f32, p1: f32, p2: f32, p3: f32) -> f32 {
    let u = 1.0 - t;
    u * u * u * p0 + 3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t * p3
}

fn cubic_bezier_derivative(t: f32, p0: f32, p1: f32, p2: f32, p3: f32) -> f32 {
    let u = 1.0 - t;
    3.0 * u * u * (p1 - p0) + 6.0 * u * t * (p2 - p1) + 3.0 * t * t * (p3 - p2)
}

/// Flatten a minimal SVG path into a dense polyline, supporting cubic/quadratic
/// Beziers (C/c/S/s/Q/q/T/t) in addition to M/L/H/V/Z commands.
pub fn parse_motion_path_points(d: &str) -> Vec<(f32, f32)> {
    let mut pts: Vec<(f32, f32)> = Vec::new();
    let mut cmd = 'M';
    let mut num = String::new();
    let mut vals: Vec<f32> = Vec::new();
    let mut cx = 0.0f32;
    let mut cy = 0.0f32;
    let mut prev_ctrl: Option<(f32, f32)> = None;
    let flush = |cmd: char,
                 vals: &mut Vec<f32>,
                 pts: &mut Vec<(f32, f32)>,
                 cx: &mut f32,
                 cy: &mut f32,
                 prev_ctrl: &mut Option<(f32, f32)>| {
        let mut i = 0usize;
        match cmd {
            'M' | 'L' => {
                while i + 1 < vals.len() {
                    *cx = vals[i];
                    *cy = vals[i + 1];
                    pts.push((*cx, *cy));
                    i += 2;
                }
            }
            'm' | 'l' => {
                while i + 1 < vals.len() {
                    *cx += vals[i];
                    *cy += vals[i + 1];
                    pts.push((*cx, *cy));
                    i += 2;
                }
            }
            'H' => {
                while i < vals.len() {
                    *cx = vals[i];
                    pts.push((*cx, *cy));
                    i += 1;
                }
            }
            'h' => {
                while i < vals.len() {
                    *cx += vals[i];
                    pts.push((*cx, *cy));
                    i += 1;
                }
            }
            'V' => {
                while i < vals.len() {
                    *cy = vals[i];
                    pts.push((*cx, *cy));
                    i += 1;
                }
            }
            'v' => {
                while i < vals.len() {
                    *cy += vals[i];
                    pts.push((*cx, *cy));
                    i += 1;
                }
            }
            'C' | 'c' | 'S' | 's' => {
                let rel = cmd.is_ascii_lowercase();
                let smooth = cmd == 'S' || cmd == 's';
                while i + 5 < vals.len() {
                    let (x1, y1) = if smooth {
                        prev_ctrl
                            .map(|(px, py)| (2.0 * (*cx) - px, 2.0 * (*cy) - py))
                            .unwrap_or((*cx, *cy))
                    } else if rel {
                        (*cx + vals[i], *cy + vals[i + 1])
                    } else {
                        (vals[i], vals[i + 1])
                    };
                    let o = if smooth { 0 } else { 2 };
                    let (x2, y2) = if rel {
                        (*cx + vals[i + o], *cy + vals[i + o + 1])
                    } else {
                        (vals[i + o], vals[i + o + 1])
                    };
                    let (x, y) = if rel {
                        (*cx + vals[i + o + 2], *cy + vals[i + o + 3])
                    } else {
                        (vals[i + o + 2], vals[i + o + 3])
                    };
                    let steps = 12usize;
                    for k in 1..=steps {
                        let t = k as f32 / steps as f32;
                        let u = 1.0 - t;
                        let px = u * u * u * (*cx)
                            + 3.0 * u * u * t * x1
                            + 3.0 * u * t * t * x2
                            + t * t * t * x;
                        let py = u * u * u * (*cy)
                            + 3.0 * u * u * t * y1
                            + 3.0 * u * t * t * y2
                            + t * t * t * y;
                        pts.push((px, py));
                    }
                    *cx = x;
                    *cy = y;
                    *prev_ctrl = Some((x2, y2));
                    i += if smooth { 4 } else { 6 };
                }
            }
            'Q' | 'q' | 'T' | 't' => {
                let rel = cmd.is_ascii_lowercase();
                let smooth = cmd == 'T' || cmd == 't';
                while i + 3 < vals.len() {
                    let (qx, qy) = if smooth {
                        prev_ctrl
                            .map(|(px, py)| (2.0 * (*cx) - px, 2.0 * (*cy) - py))
                            .unwrap_or((*cx, *cy))
                    } else if rel {
                        (*cx + vals[i], *cy + vals[i + 1])
                    } else {
                        (vals[i], vals[i + 1])
                    };
                    let o = if smooth { 0 } else { 2 };
                    let (x, y) = if rel {
                        (*cx + vals[i + o], *cy + vals[i + o + 1])
                    } else {
                        (vals[i + o], vals[i + o + 1])
                    };
                    let c1 = (*cx + 2.0 / 3.0 * (qx - *cx), *cy + 2.0 / 3.0 * (qy - *cy));
                    let c2 = (x + 2.0 / 3.0 * (qx - x), y + 2.0 / 3.0 * (qy - y));
                    let steps = 10usize;
                    for k in 1..=steps {
                        let t = k as f32 / steps as f32;
                        let u = 1.0 - t;
                        let px = u * u * u * (*cx)
                            + 3.0 * u * u * t * c1.0
                            + 3.0 * u * t * t * c2.0
                            + t * t * t * x;
                        let py = u * u * u * (*cy)
                            + 3.0 * u * u * t * c1.1
                            + 3.0 * u * t * t * c2.1
                            + t * t * t * y;
                        pts.push((px, py));
                    }
                    *cx = x;
                    *cy = y;
                    *prev_ctrl = Some((qx, qy));
                    i += if smooth { 2 } else { 4 };
                }
            }
            'A' | 'a' => {
                let rel = cmd.is_ascii_lowercase();
                while i + 6 < vals.len() {
                    let rx = vals[i].abs();
                    let ry = vals[i + 1].abs();
                    let phi = vals[i + 2].to_radians();
                    let large = vals[i + 3] != 0.0;
                    let sweep = vals[i + 4] != 0.0;
                    let (x, y) = if rel {
                        (*cx + vals[i + 5], *cy + vals[i + 6])
                    } else {
                        (vals[i + 5], vals[i + 6])
                    };
                    let st = (*cx, *cy);
                    if rx <= 0.0001
                        || ry <= 0.0001
                        || ((st.0 - x).abs() <= 0.0001 && (st.1 - y).abs() <= 0.0001)
                    {
                        pts.push((x, y));
                        *cx = x;
                        *cy = y;
                        i += 7;
                        continue;
                    }
                    let (cp, _phi2) = (phi.cos(), phi.sin());
                    let dx2 = (st.0 - x) * 0.5;
                    let dy2 = (st.1 - y) * 0.5;
                    let x1p = cp * dx2 + phi.sin() * dy2;
                    let y1p = -phi.sin() * dx2 + cp * dy2;
                    let lam = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
                    let (rx, ry) = if lam > 1.0 {
                        let s = lam.sqrt();
                        (rx * s, ry * s)
                    } else {
                        (rx, ry)
                    };
                    let num =
                        (rx * rx) * (ry * ry) - (rx * rx) * (y1p * y1p) - (ry * ry) * (x1p * x1p);
                    let den = (rx * rx) * (y1p * y1p) + (ry * ry) * (x1p * x1p);
                    let coef = (if large == sweep { -1.0 } else { 1.0 }
                        * (num.max(0.0) / den.max(0.00001)).sqrt());
                    let cxp = coef * (rx * y1p / ry);
                    let cyp = coef * (-ry * x1p / rx);
                    let ccx = cp * cxp - phi.sin() * cyp + (st.0 + x) * 0.5;
                    let ccy = phi.sin() * cxp + cp * cyp + (st.1 + y) * 0.5;
                    let ang = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
                        let dot = ux * vx + uy * vy;
                        let len = ((ux * ux + uy * uy) * (vx * vx + vy * vy))
                            .sqrt()
                            .max(0.00001);
                        let mut a = (dot / len).clamp(-1.0, 1.0).acos();
                        if ux * vy - uy * vx < 0.0 {
                            a = -a;
                        }
                        a
                    };
                    let t1 = ang(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
                    let mut dt = ang(
                        (x1p - cxp) / rx,
                        (y1p - cyp) / ry,
                        (-x1p - cxp) / rx,
                        (-y1p - cyp) / ry,
                    );
                    if !sweep && dt > 0.0 {
                        dt -= std::f32::consts::TAU;
                    }
                    if sweep && dt < 0.0 {
                        dt += std::f32::consts::TAU;
                    }
                    let steps = 16usize;
                    for k in 1..=steps {
                        let t = t1 + dt * (k as f32 / steps as f32);
                        let px = ccx + cp * rx * t.cos() - phi.sin() * ry * t.sin();
                        let py = ccy + phi.sin() * rx * t.cos() + cp * ry * t.sin();
                        pts.push((px, py));
                    }
                    *cx = x;
                    *cy = y;
                    i += 7;
                }
            }
            'Z' | 'z' => {
                if let Some(first) = pts.first().copied() {
                    *cx = first.0;
                    *cy = first.1;
                    pts.push(first);
                }
            }
            _ => {}
        }
        vals.clear();
    };
    for ch in d.chars() {
        if ch.is_ascii_alphabetic() {
            if !num.is_empty() {
                if let Ok(v) = num.parse::<f32>() {
                    vals.push(v);
                }
                num.clear();
            }
            flush(cmd, &mut vals, &mut pts, &mut cx, &mut cy, &mut prev_ctrl);
            cmd = ch;
        } else if ch == ',' || ch.is_whitespace() {
            if !num.is_empty() {
                if let Ok(v) = num.parse::<f32>() {
                    vals.push(v);
                }
                num.clear();
            }
        } else if ch == '-' && !num.is_empty() && !num.ends_with('e') && !num.ends_with('E') {
            if let Ok(v) = num.parse::<f32>() {
                vals.push(v);
            }
            num.clear();
            num.push(ch);
        } else {
            num.push(ch);
        }
    }
    if !num.is_empty()
        && let Ok(v) = num.parse::<f32>()
    {
        vals.push(v);
    }
    flush(cmd, &mut vals, &mut pts, &mut cx, &mut cy, &mut prev_ctrl);
    if pts.is_empty() {
        pts.push((0.0, 0.0));
    }
    pts
}

/// Sample a polyline at normalized t (0..1), returning (x,y,angle_deg).
/// Sample a motion path by normalized *distance* fraction `s` (0..1),
/// returning `(x, y, tangent_angle_deg)`. `s` is arc-length parameterized so
/// `calcMode="paced"` and keyPoints distance fractions map uniformly.
pub fn sample_motion_path_by_distance(points: &[(f32, f32)], s: f32) -> (f32, f32, f32) {
    sample_motion_path(points, s)
}

pub fn sample_motion_path(points: &[(f32, f32)], t: f32) -> (f32, f32, f32) {
    if points.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    if points.len() == 1 {
        return (points[0].0, points[0].1, 0.0);
    }
    let mut seg_lens: Vec<f32> = Vec::new();
    let mut total = 0.0f32;
    for w in points.windows(2) {
        let dx = w[1].0 - w[0].0;
        let dy = w[1].1 - w[0].1;
        let l = (dx * dx + dy * dy).sqrt();
        seg_lens.push(l);
        total += l;
    }
    if total <= 0.0001 {
        return (points[0].0, points[0].1, 0.0);
    }
    let mut d = t.clamp(0.0, 1.0) * total;
    for (i, w) in points.windows(2).enumerate() {
        let l = seg_lens[i];
        if d <= l || i == seg_lens.len() - 1 {
            let u = if l <= 0.0001 {
                0.0
            } else {
                (d / l).clamp(0.0, 1.0)
            };
            let x = w[0].0 + (w[1].0 - w[0].0) * u;
            let y = w[0].1 + (w[1].1 - w[0].1) * u;
            let ang = (w[1].1 - w[0].1).atan2(w[1].0 - w[0].0).to_degrees();
            return (x, y, ang);
        }
        d -= l;
    }
    let last = *points.last().unwrap_or(&(0.0, 0.0));
    (last.0, last.1, 0.0)
}

/// Inject deterministic synthetic `id`s onto the parent elements of
/// id-less SMIL animation elements (`<animate>`, `<animateTransform>`,
/// `<set>`, `<animateMotion>`) so the id-keyed animation pipeline can
/// apply them.
///
/// SMIL animations commonly live as children of the element they animate
/// with no `href` and no parent `id` (e.g. `<circle><animate .../></circle>`).
/// Both animation parsers and [`apply_svg_animations_to_xml`] key on element
/// ids, so such animations were silently dropped. This pass walks the XML
/// with an open-element stack, finds each animation's structural parent, and
/// inserts `id="__cvkg_anim_N"` (in document order) when the parent has no
/// `id` attribute. Parents that already carry an `id` are untouched, and
/// re-running the pass is a no-op (idempotent).
pub fn synthesize_animation_ids(xml: &str) -> String {
    const ANIM_TAGS: [&str; 4] = ["<animate", "<animateTransform", "<animateMotion", "<set"];
    let mut edits: Vec<(usize, usize)> = Vec::new(); // (parent tag '<', parent tag '>')
    let mut stack: Vec<(String, usize, usize)> = Vec::new();
    let mut i = 0usize;
    while let Some(rel) = xml[i..].find('<') {
        let start = i + rel;
        let Some(end_rel) = xml[start..].find('>') else {
            break;
        };
        let end = start + end_rel;
        let tag = &xml[start..=end];
        i = end + 1;
        if tag.starts_with("<!--") {
            if let Some(cend) = xml[start + 4..].find("-->") {
                i = start + 4 + cend + 3;
            }
            continue;
        }
        if tag.starts_with("?<") || tag.starts_with("<!") {
            continue;
        }
        if let Some(name) = tag.strip_prefix("</") {
            let name = name.trim_end_matches('/').trim();
            if let Some(pos) = stack.iter().rposition(|(n, _, _)| n == name) {
                stack.truncate(pos);
            }
            continue;
        }
        let self_closing = tag.trim_end().ends_with("/>");
        let name_end = tag[1..]
            .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
            .map(|p| p + 1)
            .unwrap_or(tag.len() - 1);
        let name = &tag[1..name_end];
        let is_animation = ANIM_TAGS.iter().any(|a| {
            tag.starts_with(a)
                && tag[a.len()..].starts_with(|c: char| c.is_whitespace() || c == '/' || c == '>')
        });
        if is_animation
            && let Some((_, pstart, pend)) = stack.last()
            && !xml[*pstart..*pend].contains(" id=\"")
            && !edits.iter().any(|(s, _)| *s == *pstart)
        {
            edits.push((*pstart, *pend));
        }
        if !self_closing {
            stack.push((name.to_string(), start, end));
        }
    }
    if edits.is_empty() {
        return xml.to_string();
    }
    let mut out = String::with_capacity(xml.len() + edits.len() * 24);
    let mut cursor = 0usize;
    for (idx, (tag_start, tag_end)) in edits.iter().enumerate() {
        out.push_str(&xml[cursor..*tag_start]);
        let name_len = xml[*tag_start + 1..*tag_end]
            .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
            .map(|p| p + 1)
            .unwrap_or(*tag_end - *tag_start);
        out.push_str(&xml[*tag_start..*tag_start + name_len]);
        out.push_str(&format!(" id=\"__cvkg_anim_{idx}\""));
        out.push_str(&xml[*tag_start + name_len..*tag_end]);
        cursor = *tag_end;
    }
    out.push_str(&xml[cursor..]);
    out
}

/// Apply animations to an SVG XML string at `time_secs` (deterministic snapshot).
/// Supports per-element/id attribute mutation for numeric attributes and discrete
/// string attributes (`d`, `stop-color`) by rewriting the source XML.
pub fn apply_svg_animations_to_xml(
    xml: &str,
    animations: &[SvgAnimation],
    time_secs: f32,
) -> String {
    if animations.is_empty() {
        return xml.to_string();
    }
    let mut out = xml.to_string();
    for anim in animations {
        if anim.target_id.is_empty() {
            continue;
        }
        let value = if anim.attribute_name == "motion" && !anim.motion_path.is_empty() {
            let progress = anim.motion_distance_at(time_secs);
            let frozen_end =
                anim.fill_freeze && time_secs - anim.begin >= anim.duration - f32::EPSILON;
            // At the exact end of a non-repeating animation, normalized_progress_at returns 1.0
            // only when frozen; allow the end frame even without explicit fill="freeze".
            let at_end = (time_secs - anim.begin - anim.duration).abs() <= f32::EPSILON;
            if progress <= 0.0 && !frozen_end && !at_end {
                continue;
            }
            let sample_t = if frozen_end || at_end { 1.0 } else { progress };
            let (mut x, mut y, ang) = sample_motion_path(&anim.motion_path, sample_t);
            // SVG origin: default path-relative (0,0); "default" center subtracts
            // half the path bounding box so the element starts centered on the path.
            if anim.motion_origin.eq_ignore_ascii_case("default") {
                let min_x = anim
                    .motion_path
                    .iter()
                    .map(|p| p.0)
                    .fold(f32::MAX, f32::min);
                let max_x = anim
                    .motion_path
                    .iter()
                    .map(|p| p.0)
                    .fold(f32::MIN, f32::max);
                let min_y = anim
                    .motion_path
                    .iter()
                    .map(|p| p.1)
                    .fold(f32::MAX, f32::min);
                let max_y = anim
                    .motion_path
                    .iter()
                    .map(|p| p.1)
                    .fold(f32::MIN, f32::max);
                x -= (min_x + max_x) * 0.5;
                y -= (min_y + max_y) * 0.5;
            }
            let rotate = match anim.motion_rotate.as_str() {
                "auto" => format!(" rotate({})", ang),
                "auto-reverse" => format!(" rotate({})", ang + 180.0),
                s if !s.is_empty() => s
                    .parse::<f32>()
                    .map(|a| format!(" rotate({})", a))
                    .unwrap_or_default(),
                _ => String::new(),
            };
            Some(format!("translate({} {}){}", x, y, rotate))
        } else if anim.attribute_name == "motion" {
            None
        } else if !anim.keyframe_strings.is_empty() {
            anim.evaluate_string_at(time_secs)
        } else {
            anim.evaluate_at(time_secs).map(|v| {
                if anim.attribute_name == "stroke-dashoffset" && anim.path_length > 0.0 {
                    let n = if v.abs() <= 1.5 {
                        v
                    } else {
                        v / anim.path_length.max(0.001)
                    };
                    format!("{:.4}", n.clamp(0.0, 1.0) * anim.path_length)
                } else {
                    format!("{:.4}", v)
                }
            })
        };
        let Some(val) = value else {
            continue;
        };
        if anim.attribute_name == "motion" && anim.motion_path.is_empty() {
            continue;
        }

        let attr_name = if anim.attribute_name == "transform" && !anim.transform_type.is_empty() {
            "transform".to_string()
        } else {
            anim.attribute_name.clone()
        };
        if attr_name.is_empty() {
            continue;
        }
        // Find element with id="target_id"
        let id_pat = format!("id=\"{}\"", anim.target_id);
        let Some(id_pos) = out.find(&id_pat) else {
            continue;
        };
        // find tag start '<' before id
        let Some(tag_start) = out[..id_pos].rfind('<') else {
            continue;
        };
        let Some(tag_end_rel) = out[tag_start..].find('>') else {
            continue;
        };
        let tag_end = tag_start + tag_end_rel;
        let tag_slice = &out[tag_start..=tag_end];
        let is_self_closing = tag_slice.ends_with("/>");
        // Strip the closing '>' (or '/>') so attributes can be inserted/appended
        // without splitting a self-closing tag.
        let mut tag = if is_self_closing {
            tag_slice[..tag_slice.len() - 2].to_string()
        } else {
            tag_slice[..tag_slice.len() - 1].to_string()
        };
        let replacement = if (attr_name == "transform" && !anim.transform_type.is_empty())
            || attr_name == "motion"
        {
            let tf = if attr_name == "motion" {
                val.clone()
            } else {
                match anim.transform_type.as_str() {
                    "scale" => format!("scale({})", val),
                    "translate" => format!("translate({} 0)", val),
                    "rotate" => format!("rotate({})", val),
                    _ => format!("rotate({})", val),
                }
            };
            // replace or insert transform
            if let Some(p) = tag.find("transform=\"") {
                let vstart = p + "transform=\"".len();
                if let Some(vend_rel) = tag[vstart..].find('"') {
                    let vend = vstart + vend_rel;
                    tag.replace_range(vstart..vend, &tf);
                    tag
                } else {
                    tag
                }
            } else {
                let insert = format!(" transform=\"{}\"", tf);
                tag.push_str(&insert);
                tag
            }
        } else {
            let pat = format!("{}=\"", attr_name);
            if let Some(p) = tag.find(&pat) {
                let vstart = p + pat.len();
                if let Some(vend_rel) = tag[vstart..].find('"') {
                    let vend = vstart + vend_rel;
                    tag.replace_range(vstart..vend, &val);
                    tag
                } else {
                    tag
                }
            } else {
                let insert = format!(" {}=\"{}\"", attr_name, val);
                tag.push_str(&insert);
                tag
            }
        };
        let final_tag = if is_self_closing {
            format!("{} />", replacement)
        } else {
            format!("{}>", replacement)
        };
        out.replace_range(tag_start..=tag_end, &final_tag);
    }
    out
}

/// Resolve `<mpath href="#id">` path data from an SVG XML document.
pub fn parse_mpath_data(xml: &str, mpath_id: &str) -> Option<String> {
    let needle = format!("id=\"{mpath_id}\"");
    let id_pos = xml.find(&needle)?;
    let tag_start = xml[..id_pos].rfind('<')?;
    let tag_end_rel = xml[tag_start..].find('>')?;
    let tag = &xml[tag_start..tag_start + tag_end_rel];
    // Skip past the id attribute so we don't match a substring ending in `d="`.
    let after_id = tag.find(&needle)? + needle.len();
    let pat = "d=\"";
    let dpos = tag[after_id..].find(pat)? + after_id + pat.len();
    let q = tag[dpos..].find('"')? + dpos;
    let d = tag[dpos..q].to_string();
    if d.trim().is_empty() { None } else { Some(d) }
}

pub fn parse_svg_metadata(svg_data: &[u8]) -> (Option<String>, Option<String>) {
    let xml = std::str::from_utf8(svg_data).unwrap_or_default();
    fn extract(xml: &str, tag: &str) -> Option<String> {
        let open = format!("<{tag}");
        let start = xml.find(&open)?;
        let gt = xml[start..].find('>')? + start;
        let close = format!("</{tag}>");
        let end = xml[gt + 1..].find(&close)? + gt + 1;
        let t = xml[gt + 1..end].trim().to_string();
        if t.is_empty() { None } else { Some(t) }
    }
    (extract(xml, "title"), extract(xml, "desc"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthesize_ids_makes_idless_animation_apply() {
        let xml = "<svg><circle cx=\"1\" cy=\"1\" r=\"4\"><animate attributeName=\"r\" values=\"4;6\" dur=\"1s\"/></circle></svg>";
        let rewritten = synthesize_animation_ids(xml);
        assert!(rewritten.contains("id=\"__cvkg_anim_0\""), "{rewritten}");
        let anim = SvgAnimation {
            target_id: "__cvkg_anim_0".into(),
            attribute_name: "r".into(),
            keyframe_values: vec![4.0, 6.0],
            duration: 1.0,
            ..Default::default()
        };
        let out = apply_svg_animations_to_xml(&rewritten, &[anim], 0.5);
        assert!(out.contains("r=\"5.0000\""), "{out}");
    }

    #[test]
    fn synthesize_ids_skips_existing_ids_and_is_idempotent() {
        let xml = "<svg><circle id=\"keep\" r=\"4\"><animate attributeName=\"r\" values=\"4;6\" dur=\"1s\"/></circle><rect><animate attributeName=\"opacity\" values=\"0;1\" dur=\"1s\"/></rect></svg>";
        let once = synthesize_animation_ids(xml);
        assert!(once.contains("id=\"keep\""), "{once}");
        assert!(once.contains("id=\"__cvkg_anim_0\""), "{once}");
        assert_eq!(once, synthesize_animation_ids(&once));
    }

    #[test]
    fn motion_path_sampling_and_rotation() {
        let pts = parse_motion_path_points("M0 0 L10 0 L10 10");
        let (x, y, ang) = sample_motion_path(&pts, 0.5);
        assert!((x - 10.0).abs() < 0.001);
        assert!(y.abs() < 0.001);
        assert!(ang.abs() < 0.001);
        let (x2, y2, ang2) = sample_motion_path(&pts, 1.0);
        assert!((x2 - 10.0).abs() < 0.001);
        assert!((y2 - 10.0).abs() < 0.001);
        assert!((ang2 - 90.0).abs() < 0.001);
    }

    #[test]
    fn motion_path_snapshot_transform_auto_rotate() {
        let xml = "<svg><rect id=\"r\"/><animateMotion href=\"#r\" dur=\"2s\" rotate=\"auto\" path=\"M0 0 L10 0 L10 10\"/></svg>";
        let anim = SvgAnimation {
            target_id: "r".into(),
            attribute_name: "motion".into(),
            duration: 2.0,
            motion_path: parse_motion_path_points("M0 0 L10 0 L10 10"),
            motion_rotate: "auto".into(),
            ..Default::default()
        };
        let out = apply_svg_animations_to_xml(xml, &[anim], 2.0);
        assert!(out.contains("translate(10 10) rotate(90)"), "{out}");
    }

    #[test]
    fn cubic_bezier_ease_in_out_midpoint() {
        let y = cubic_bezier_y_for_x(0.42, 0.0, 0.58, 1.0, 0.5);
        assert!((y - 0.5).abs() < 0.05, "y={y}");
    }

    #[test]
    fn arc_and_keypoints_motion_parity() {
        let pts = parse_motion_path_points("M0 0 A5 5 0 0 1 10 0");
        assert!(pts.len() > 10);
        let (x, y, ang) = sample_motion_path(&pts, 0.5);
        assert!((x - 5.0).abs() < 0.6, "x={x}");
        assert!((y + 5.0).abs() < 0.6, "y={y}");
        assert!(ang.abs() < 20.0, "ang={ang}");
        let anim = SvgAnimation {
            duration: 2.0,
            motion_key_points: vec![0.0, 0.25, 1.0],
            ..Default::default()
        };
        assert!((anim.motion_distance_at(1.0) - 0.25).abs() < 0.001);
    }

    #[test]
    fn cubic_motion_path_flattens_and_rotates() {
        let pts = parse_motion_path_points("M0 0 C0 10 10 10 10 0");
        assert!(pts.len() > 10);
        let (x, y, ang) = sample_motion_path(&pts, 0.5);
        assert!((x - 5.0).abs() < 0.5, "x={x}");
        assert!(y > 5.0, "y={y}");
        assert!(ang.abs() < 15.0, "ang={ang}");
    }

    #[test]
    fn mpath_resolution_and_pacing() {
        let xml = "<svg><path id=\"p\" d=\"M0 0 L10 0\"/></svg>";
        assert_eq!(parse_mpath_data(xml, "p").as_deref(), Some("M0 0 L10 0"));
        let anim = SvgAnimation {
            calc_mode: CalcMode::Spline,
            key_splines: vec![[0.42, 0.0, 0.58, 1.0]],
            duration: 1.0,
            ..Default::default()
        };
        let p = anim.normalized_progress_at(0.5);
        assert!((p - 0.5).abs() < 0.05, "p={p}");
    }

    #[test]
    fn evaluate_freeze_holds_end() {
        let anim = SvgAnimation {
            keyframe_values: vec![0.0, 10.0],
            duration: 1.0,
            repeat_count: Some(1),
            fill_freeze: true,
            ..Default::default()
        };
        assert_eq!(anim.evaluate_at(2.0), Some(10.0));
    }
    #[test]
    fn motion_keypoints_with_keytimes_and_origin() {
        let anim = SvgAnimation {
            duration: 2.0,
            motion_key_points: vec![0.0, 0.25, 1.0],
            motion_key_times: vec![0.0, 0.75, 1.0],
            motion_origin: "default".into(),
            ..Default::default()
        };
        assert!((anim.motion_distance_at(1.5) - 0.25).abs() < 0.001);
        let xml = "<svg><rect id=\"r\"/><animateMotion href=\"#r\" dur=\"2s\" origin=\"default\" path=\"M0 0 L10 0\"/></svg>";
        let anim2 = SvgAnimation {
            target_id: "r".into(),
            attribute_name: "motion".into(),
            duration: 2.0,
            motion_path: parse_motion_path_points("M0 0 L10 0"),
            motion_origin: "default".into(),
            ..Default::default()
        };
        let out = apply_svg_animations_to_xml(xml, &[anim2], 2.0);
        assert!(out.contains("translate(5 0)"), "{out}");
    }

    #[test]
    fn motion_distance_at_end_keytime_no_oob() {
        let anim = SvgAnimation {
            duration: 2.0,
            motion_key_points: vec![0.0, 0.5, 1.0],
            motion_key_times: vec![0.0, 0.5, 1.0],
            fill_freeze: true,
            ..Default::default()
        };
        assert!((anim.motion_distance_at(2.0) - 1.0).abs() < 1e-4);
    }
}
