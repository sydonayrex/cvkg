use crate::theme;
use cvkg_core::{AssetManager, AssetState, Never, Rect, Renderer, View};
use std::sync::Arc;

/// Display-only [`View`] with no event handlers; state is driven by its constructor or fields.
/// Static image view
pub struct Image {
    name: String,
}

impl Image {
    /// Create a new Image view from an asset name or path.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

impl View for Image {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.register_a11y("img", &self.name);
        renderer.draw_image(&self.name, rect);
    }
}

/// Observable state of an [`AsyncImage`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AsyncImageState {
    /// Asset is still loading; the placeholder is displayed.
    Loading,
    /// Asset bytes are ready and decoded by the renderer.
    Ready,
    /// Asset failed with a human-readable reason.
    Error(String),
}

/// Asynchronous image view that loads from a URL or slow source, rendering a
/// placeholder while loading and a themed error panel on failure.
pub struct AsyncImage<P: View> {
    url: String,
    placeholder: P,
    alt: String,
}

impl<P: View> AsyncImage<P> {
    /// Create a new AsyncImage view from a URL and a placeholder.
    pub fn new(url: impl Into<String>, placeholder: P) -> Self {
        let url = url.into();
        Self {
            alt: url.clone(),
            url,
            placeholder,
        }
    }

    /// Set accessible alternative text shown alongside error feedback.
    pub fn alt(mut self, alt: impl Into<String>) -> Self {
        self.alt = alt.into();
        self
    }

    /// Queries the environment's asset manager for the current load state.
    pub fn state(&self) -> AsyncImageState {
        let manager = cvkg_core::Environment::<cvkg_core::AssetKey>::new().get();
        match manager.load_image(&self.url) {
            AssetState::Loading => AsyncImageState::Loading,
            AssetState::Ready(_) => AsyncImageState::Ready,
            AssetState::Error(msg) => AsyncImageState::Error(msg),
        }
    }
}

fn asset_manager() -> Arc<dyn AssetManager> {
    cvkg_core::Environment::<cvkg_core::AssetKey>::new().get()
}

impl<P: View> View for AsyncImage<P> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        match asset_manager().load_image(&self.url) {
            AssetState::Loading => {
                renderer.register_a11y("progressbar", &format!("Loading image: {}", self.alt));
                self.placeholder.render(renderer, rect);
            }
            AssetState::Ready(data) => {
                renderer.register_a11y("img", &self.alt);
                renderer.load_image(&self.url, data.as_ref().as_slice());
                renderer.draw_image(&self.url, rect);
            }
            AssetState::Error(msg) => {
                renderer.register_a11y("img", &format!("{} (error: {})", self.alt, msg));
                renderer.fill_rounded_rect(rect, 6.0, theme::surface_elevated());
                renderer.stroke_rect(rect, theme::error_color(), 2.0);
                let label = if self.alt.is_empty() {
                    "! Image error".to_string()
                } else {
                    format!("! {}: {}", self.alt, msg)
                };
                let max_chars = ((rect.width - 8.0) / 6.5).max(1.0) as usize;
                let short: String = label.chars().take(max_chars).collect();
                let (_, th) = renderer.measure_text(&short, 11.0);
                renderer.draw_text_raw(
                    &short,
                    rect.x + 4.0,
                    rect.y + (rect.height - th).max(4.0) * 0.5,
                    11.0,
                    theme::error_color(),
                );
            }
        }
    }
}
