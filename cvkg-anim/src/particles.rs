use cvkg_core::{Rect, Renderer};
use rand::RngExt;
use std::time::Duration;

/// A single glowing rune particle.
#[derive(Clone, Debug)]
pub struct RunicParticle {
    pub position: [f32; 2],
    pub velocity: [f32; 2],
    pub rune: char,
    pub life: f32, // 1.0 down to 0.0
    pub color: [f32; 4],
    pub rotation: f32,
    pub rotation_speed: f32,
}

/// High-performance emitter for Runic particles.
/// Section 3.4: "Animated particles for magical/digital artifacts."
pub struct RunicEmitter {
    pub particles: Vec<RunicParticle>,
    pub spawn_rate: f32, // Particles per second
    pub spawn_timer: f32,
    pub bounds: Rect,
    pub active: bool,
}

impl RunicEmitter {
    pub fn new(bounds: Rect) -> Self {
        Self {
            particles: Vec::with_capacity(100),
            spawn_rate: 10.0,
            spawn_timer: 0.0,
            bounds,
            active: true,
        }
    }

    /// Update particle state.
    pub fn update(&mut self, dt: Duration) {
        let dt_secs = dt.as_secs_f32();

        // Update existing particles
        for p in &mut self.particles {
            p.position[0] += p.velocity[0] * dt_secs;
            p.position[1] += p.velocity[1] * dt_secs;
            p.life -= dt_secs * 0.5; // Fade out over 2 seconds
            p.rotation += p.rotation_speed * dt_secs;
        }

        // Remove dead particles
        self.particles.retain(|p| p.life > 0.0);

        // Spawn new particles. Guard against non-positive/non-finite rates
        // and cap spawns per update so a huge hitch cannot hang the loop.
        if self.active && self.spawn_rate.is_finite() && self.spawn_rate > 0.0 {
            self.spawn_timer += dt_secs.max(0.0);
            let interval = 1.0 / self.spawn_rate;
            const MAX_SPAWNS_PER_UPDATE: usize = 256;
            let mut spawned = 0usize;
            while self.spawn_timer >= interval && spawned < MAX_SPAWNS_PER_UPDATE {
                self.spawn_timer -= interval;
                self.spawn_one();
                spawned += 1;
            }
            if spawned == MAX_SPAWNS_PER_UPDATE {
                // Drop the backlog instead of carrying it into the next frame.
                self.spawn_timer = self.spawn_timer.min(interval);
            }
        }
    }

    fn spawn_one(&mut self) {
        let mut rng = rand::rng();

        // Elder Futhark runes range: 0x16A0 - 0x16F0
        let runes = [
            'ᚠ', 'ᚢ', 'ᚦ', 'ᚨ', 'ᚱ', 'ᚲ', 'ᚷ', 'ᚹ', 'ᚺ', 'ᚻ', 'ᚼ', 'ᛁ', 'ᛃ', 'ᛇ', 'ᛈ', 'ᛉ', 'ᛊ',
            'ᛏ', 'ᛒ', 'ᛖ', 'ᛗ', 'ᛚ', 'ᛜ', 'ᛟ', 'ᛞ',
        ];
        let rune = runes[rng.random_range(0..runes.len())];

        let x = rng.random_range(self.bounds.x..(self.bounds.x + self.bounds.width));
        let y = self.bounds.y + self.bounds.height; // Spawn at bottom

        self.particles.push(RunicParticle {
            position: [x, y],
            velocity: [
                rng.random_range(-20.0..20.0),
                rng.random_range(-60.0..-30.0),
            ],
            rune,
            life: 1.0,
            color: [0.0, 0.8, 1.0, 1.0], // Cyan glow
            rotation: rng.random_range(0.0..std::f32::consts::TAU),
            rotation_speed: rng.random_range(-2.0..2.0),
        });
    }

    /// Render particles using the provided renderer.
    pub fn render(&self, renderer: &mut dyn Renderer) {
        for p in &self.particles {
            let mut color = p.color;
            color[3] *= p.life; // Apply fade

            // Draw glowing rune
            renderer.draw_text_raw(
                &p.rune.to_string(),
                p.position[0],
                p.position[1],
                12.0 + (1.0 - p.life) * 8.0, // Grow slightly as it fades
                color,
            );
        }
    }
}
