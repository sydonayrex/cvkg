//! Deterministic timing utilities.
//!
//! Provides a fixed-step accumulator for physics/animation loops so simulation
//! is stable across frame-rate spikes and can be interpolated for rendering.

/// Fixed-step clock with dt clamping.
#[derive(Clone, Debug)]
pub struct FixedStepClock {
    /// Fixed simulation step in seconds (e.g. 1/60).
    pub step: f32,
    /// Accumulated un-simulated time.
    pub accumulator: f32,
    /// Max frame delta to consume (prevents spiral-of-death).
    pub max_frame_dt: f32,
}

impl FixedStepClock {
    /// Create a clock with the given fixed step (seconds).
    pub fn new(step: f32) -> Self {
        Self {
            step: step.max(0.0001),
            accumulator: 0.0,
            max_frame_dt: 0.1,
        }
    }

    /// Advance by `dt` seconds, calling `tick` once per fixed step.
    /// Returns interpolation alpha in `[0,1]` for rendering.
    pub fn advance<F: FnMut(f32)>(&mut self, dt: f32, mut tick: F) -> f32 {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, self.max_frame_dt)
        } else {
            0.0
        };
        self.accumulator += dt;
        let mut steps = 0u32;
        while self.accumulator + f32::EPSILON >= self.step && steps < 8 {
            tick(self.step);
            self.accumulator -= self.step;
            steps += 1;
        }
        (self.accumulator / self.step).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_step_deterministic() {
        let mut c = FixedStepClock::new(1.0 / 60.0);
        let mut n = 0;
        let alpha = c.advance(1.0 / 30.0, |_| n += 1);
        assert_eq!(n, 2);
        assert!((0.0..=1.0).contains(&alpha));
    }

    #[test]
    fn dt_clamp_prevents_spiral() {
        let mut c = FixedStepClock::new(1.0 / 60.0);
        let mut n = 0;
        let _ = c.advance(10.0, |_| n += 1);
        assert!(n <= 8);
    }

    #[test]
    fn advance_sanitizes_nan_and_inf() {
        let mut c = FixedStepClock::new(1.0 / 60.0);
        let mut n = 0;
        let a1 = c.advance(f32::NAN, |_| n += 1);
        let a2 = c.advance(f32::INFINITY, |_| n += 1);
        let a3 = c.advance(f32::NEG_INFINITY, |_| n += 1);
        assert_eq!(n, 0);
        assert!(a1.is_finite() && a2.is_finite() && a3.is_finite());
        assert!(c.accumulator.is_finite());
    }
}
