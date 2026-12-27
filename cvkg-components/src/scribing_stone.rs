use crate::theme;
use cvkg_core::{Event, Never, Rect, Renderer, View};
use std::sync::{Arc, Mutex};

/// An interactive drawing canvas.
/// Strokes are rendered as glowing runic fissures.
/// Section 4.6: "Direct runic inscription via stylus or pointer."
/// Also available as `ScribingNote` or `Markdown` via `cvkg::prelude::*`
/// or directly via `use ScribingStone as ScribingNote`.
pub use ScribingStone as ScribingNote;
pub use ScribingStone as Markdown;

#[doc(alias = "ScribingNote")]
pub struct ScribingStone {
    pub strokes: Arc<Mutex<Vec<Vec<[f32; 2]>>>>,
}

impl Default for ScribingStone {
    fn default() -> Self {
        Self::new()
    }
}

impl ScribingStone {
    pub fn new() -> Self {
        Self {
            strokes: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl View for ScribingStone {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "ScribingStone");
        let world_origin = renderer.current_translation();
        // 1. Basalt Surface
        renderer.fill_rect(rect, theme::surface_elevated());

        // 2. Render existing strokes
        let strokes = self.strokes.lock().unwrap_or_else(|e| e.into_inner());
        for stroke in strokes.iter() {
            for window in stroke.windows(2) {
                let p1 = window[0];
                let p2 = window[1];
                renderer.draw_line(p1[0], p1[1], p2[0], p2[1], theme::accent(), 2.0);
            }
        }

        // 3. Interaction Handler
        let strokes_clone = self.strokes.clone();
        renderer.register_handler(
            "pointerdown",
            Arc::new(move |ev| {
                if let Event::PointerDown { x, y, .. } = ev {
                    let mut s = strokes_clone.lock().unwrap_or_else(|e| e.into_inner());
                    s.push(vec![[x - world_origin.x, y - world_origin.y]]);
                }
            }),
        );

        let strokes_clone2 = self.strokes.clone();
        renderer.register_handler(
            "pointermove",
            Arc::new(move |ev| {
                if let Event::PointerMove { x, y, .. } = ev {
                    let mut s = strokes_clone2.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(last_stroke) = s.last_mut() {
                        last_stroke.push([x - world_origin.x, y - world_origin.y]);
                    }
                }
            }),
        );

        renderer.pop_vnode();
    }
    fn aria_properties(&self) -> Option<cvkg_core::AriaProperties> {
        Some(cvkg_core::AriaProperties::new(
            cvkg_core::AriaRole::Region,
            "Drawing canvas",
        ))
    }

    fn on_key_event(&self, key: &str, _modifiers: cvkg_core::KeyModifiers) -> bool {
        if !matches!(key, "Delete" | "Backspace") {
            return false;
        }
        match self.strokes.lock() {
            Ok(mut strokes) if !strokes.is_empty() => {
                strokes.clear();
                true
            }
            _ => false,
        }
    }
}
