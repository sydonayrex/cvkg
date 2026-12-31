//! Scroll-driven scene/chapter conductor.
//!
//! Maps scroll offset to deterministic chapter progress for 3D/scene storytelling.

/// A named chapter range in scroll-space.
#[derive(Clone, Debug)]
pub struct ScrollChapter {
    /// Stable chapter name/id.
    pub name: String,
    /// Start offset (pixels or logical units).
    pub start: f32,
    /// End offset (pixels or logical units).
    pub end: f32,
}

impl ScrollChapter {
    /// Create a chapter range.
    pub fn new(name: impl Into<String>, start: f32, end: f32) -> Self {
        Self {
            name: name.into(),
            start,
            end: end.max(start),
        }
    }
}

/// Computes active chapter and local progress from a scroll offset.
#[derive(Clone, Debug, Default)]
pub struct ScrollConductor {
    /// Ordered chapters.
    pub chapters: Vec<ScrollChapter>,
}

impl ScrollConductor {
    /// Create an empty conductor.
    pub fn new() -> Self {
        Self {
            chapters: Vec::new(),
        }
    }

    /// Add a chapter.
    pub fn push(mut self, chapter: ScrollChapter) -> Self {
        self.chapters.push(chapter);
        self
    }

    /// Resolve scroll offset to (chapter_index, local_progress_0_1, global_progress_0_1).
    pub fn sample(&self, offset: f32) -> (usize, f32, f32) {
        if self.chapters.is_empty() {
            return (0, 0.0, 0.0);
        }
        let total_start = self.chapters.first().map(|c| c.start).unwrap_or(0.0);
        let total_end = self
            .chapters
            .last()
            .map(|c| c.end)
            .unwrap_or(total_start + 1.0);
        let global =
            ((offset - total_start) / (total_end - total_start).max(0.0001)).clamp(0.0, 1.0);
        for (i, ch) in self.chapters.iter().enumerate() {
            if offset <= ch.end || i == self.chapters.len() - 1 {
                let local = ((offset - ch.start) / (ch.end - ch.start).max(0.0001)).clamp(0.0, 1.0);
                return (i, local, global);
            }
        }
        (self.chapters.len() - 1, 1.0, 1.0)
    }

    /// Map scroll offset to a camera look-at/position blend (scene wiring helper).
    pub fn camera_blend(
        &self,
        offset: f32,
        positions: &[[f32; 3]],
        targets: &[[f32; 3]],
    ) -> ([f32; 3], [f32; 3]) {
        let (idx, t, _) = self.sample(offset);
        let a = idx.min(positions.len().saturating_sub(1));
        let b = (idx + 1).min(positions.len().saturating_sub(1));
        let lerp = |p: [f32; 3], q: [f32; 3]| {
            [
                p[0] + (q[0] - p[0]) * t,
                p[1] + (q[1] - p[1]) * t,
                p[2] + (q[2] - p[2]) * t,
            ]
        };
        let pos = if positions.is_empty() {
            [0.0, 0.0, 5.0]
        } else {
            lerp(positions[a], positions[b])
        };
        let tgt = if targets.is_empty() {
            [0.0, 0.0, 0.0]
        } else {
            lerp(
                targets[a.min(targets.len() - 1)],
                targets[b.min(targets.len() - 1)],
            )
        };
        (pos, tgt)
    }

    /// Blend `Camera3D` pose from scroll offset using authored position/target keys.
    pub fn camera_3d(
        &self,
        offset: f32,
        positions: &[cvkg_core::Camera3D],
        base: cvkg_core::Camera3D,
    ) -> cvkg_core::Camera3D {
        if positions.is_empty() {
            return base;
        }
        let (idx, t, _) = self.sample(offset);
        let a = idx.min(positions.len() - 1);
        let b = (idx + 1).min(positions.len() - 1);
        let lerp = |p: cvkg_core::Vec3, q: cvkg_core::Vec3| p + (q - p) * t;
        cvkg_core::Camera3D {
            position: lerp(positions[a].position, positions[b].position),
            target: lerp(positions[a].target, positions[b].target),
            ..base
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cvkg_core::{Camera3D, Vec3};

    #[test]
    fn scroll_conductor_blends_camera_3d() {
        let conductor = ScrollConductor::new()
            .push(ScrollChapter::new("a", 0.0, 1.0))
            .push(ScrollChapter::new("b", 1.0, 2.0));
        let base = Camera3D {
            position: Vec3::new(0.0, 0.0, 5.0),
            target: Vec3::ZERO,
            up: Vec3::Y,
            fov_y: 1.0,
            near: 0.1,
            far: 100.0,
            perspective: true,
            aspect: 1.0,
        };
        let keys = vec![
            base,
            Camera3D {
                position: Vec3::new(10.0, 0.0, 5.0),
                ..base
            },
        ];
        let cam = conductor.camera_3d(0.5, &keys, base);
        assert!((cam.position.x - 5.0).abs() < 0.001);
    }
}
