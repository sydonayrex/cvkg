use crate::theme;
use cvkg_core::{Event, Never, Rect, Renderer, View};
use std::sync::Arc;

/// EmptyState - A placeholder component for empty content areas.
///
/// # Examples
/// ```
/// use cvkg_components::EmptyState;
/// let empty = EmptyState::new("No items found", "Try adding your first item to get started.")
///     .icon("📦")
///     .action("Add Item", || {});
/// ```
#[derive(Clone)]
pub struct EmptyState {
    pub title: String,
    pub description: String,
    pub icon: String,
    pub action_label: Option<String>,
    /// Callback fired when the action button is activated.
    pub on_action: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl EmptyState {
    pub fn new(title: &str, description: &str) -> Self {
        Self {
            title: title.to_string(),
            description: description.to_string(),
            icon: String::new(),
            action_label: None,
            on_action: None,
        }
    }

    pub fn icon(mut self, icon: &str) -> Self {
        self.icon = icon.to_string();
        self
    }

    pub fn action(mut self, label: &str, callback: impl Fn() + Send + Sync + 'static) -> Self {
        self.action_label = Some(label.to_string());
        self.on_action = Some(Arc::new(callback));
        self
    }

    /// Computes the action button rect for `rect` so rendering and hit-testing
    /// share one geometry source.
    pub fn action_rect(&self, renderer: &mut dyn Renderer, rect: Rect) -> Option<Rect> {
        let label = self.action_label.as_ref()?;
        let cx = rect.x + rect.width / 2.0;
        let mut cy = rect.y + rect.height / 2.0 - 20.0;
        if !self.icon.is_empty() {
            cy += 24.0;
        }
        let (_, th) = renderer.measure_text(&self.title, 16.0);
        cy += th + 8.0;
        let (_, dh) = renderer.measure_text(&self.description, 12.0);
        cy += dh + 16.0;
        let (aw, ah) = renderer.measure_text(label, 14.0);
        Some(Rect {
            x: cx - aw / 2.0 - 12.0,
            y: cy - ah / 2.0 - 6.0,
            width: aw + 24.0,
            height: ah + 12.0,
        })
    }
}

impl View for EmptyState {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!("Primitive view has no body")
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "EmptyState");
        let world_origin = renderer.current_translation();
        let cx = rect.x + rect.width / 2.0;
        let mut cy = rect.y + rect.height / 2.0 - 20.0;

        if !self.icon.is_empty() {
            let (tw, th) = renderer.measure_text(&self.icon, 32.0);
            renderer.draw_text_raw(
                &self.icon,
                cx - tw / 2.0,
                cy - th / 2.0,
                32.0,
                theme::text_dim(),
            );
            cy += 24.0;
        }

        let (tw, th) = renderer.measure_text(&self.title, 16.0);
        renderer.draw_text_raw(&self.title, cx - tw / 2.0, cy, 16.0, theme::text());
        cy += th + 8.0;

        let (dw, _) = renderer.measure_text(&self.description, 12.0);
        renderer.draw_text_raw(
            &self.description,
            cx - dw / 2.0,
            cy,
            12.0,
            theme::text_dim(),
        );
        if let Some(ref action) = self.action_label
            && let Some(btn_rect) = self.action_rect(renderer, rect)
        {
            let btn_hit = btn_rect.offset(world_origin.x, world_origin.y);
            renderer.register_a11y("button", action);
            if let Some(cb) = &self.on_action {
                let pointer_cb = cb.clone();
                renderer.register_handler(
                    "pointerclick",
                    Arc::new(move |event: Event| {
                        if let Event::PointerClick { x, y, .. } = event
                            && x >= btn_hit.x
                            && x <= btn_hit.x + btn_hit.width
                            && y >= btn_hit.y
                            && y <= btn_hit.y + btn_hit.height
                        {
                            (pointer_cb)();
                        }
                    }),
                );
                let key_cb = cb.clone();
                renderer.register_handler(
                    "keydown",
                    Arc::new(move |event: Event| {
                        if matches!(event, Event::KeyDown { ref key, .. } if key == "Enter" || key == " ") {
                            (key_cb)();
                        }
                    }),
                );
            }
            renderer.fill_rounded_rect(btn_rect, 6.0, theme::accent());
            renderer.draw_text_raw(
                action,
                btn_rect.x + 12.0,
                btn_rect.y + 6.0,
                14.0,
                theme::bg(),
            );
        }

        renderer.pop_vnode();
    }
}
