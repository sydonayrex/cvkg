use cvkg::headless::software::SoftwareSession;
use cvkg::prelude::*;
use cvkg_core::Renderer;

const ANIMATED_SVG: &str = r#"<svg width="64" height="64" xmlns="http://www.w3.org/2000/svg">
    <rect x="4" y="4" width="56" height="56" fill="none" stroke="rgb(90,90,110)" stroke-width="2" />
    <circle id="light" cx="0" cy="0" r="4" fill="rgb(255,220,80)">
        <animateMotion dur="2s" repeatCount="indefinite" path="M4,4 L60,4 L60,60 L4,60 Z" />
    </circle>
</svg>"#;

#[derive(Clone)]
struct SvgAnimationDemo;

impl View for SvgAnimationDemo {
    type Body = cvkg_core::Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.fill_rect(rect, [0.08, 0.08, 0.12, 1.0]);
        let svg_rect = Rect::new(32.0, 32.0, 192.0, 192.0);
        renderer.draw_svg_with_offset("animated_light", svg_rect, 0.0);
    }
}

fn main() {
    let mut session = SoftwareSession::new(SvgAnimationDemo, 256, 256);
    session.load_svg("animated_light", ANIMATED_SVG.as_bytes().to_vec());

    let out_dir = std::env::temp_dir().join("cvkg_svg_animation_demo");
    if let Err(e) = std::fs::create_dir_all(&out_dir) {
        eprintln!("failed to create output directory {}: {}", out_dir.display(), e);
        return;
    }

    for (i, t) in [0.0f32, 0.25, 0.5, 0.75, 1.0].iter().enumerate() {
        session.set_animation_time(*t);
        session.render();
        let path = out_dir.join(format!("svg_light_demo_{}.png", i));
        match session.save_png(&path) {
            Ok(()) => println!("wrote {}", path.display()),
            Err(e) => eprintln!("failed to write {}: {}", path.display(), e),
        }
    }
}
