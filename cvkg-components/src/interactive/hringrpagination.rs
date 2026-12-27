use crate::theme;
use cvkg_core::{Event, Never, Rect, Renderer, View};
use std::sync::Arc;

/// Pagination component for navigating between pages.
/// Also available as `Pagination` via `cvkg::prelude::*` or directly via `use HringrPagination as Pagination`.
#[doc(alias = "Pagination")]
#[derive(Clone)]
pub struct HringrPagination {
    pub current_page: usize,
    pub total_pages: usize,
    pub on_change: Arc<dyn Fn(usize) + Send + Sync>,
}

/// Standard English alias for HringrPagination.
pub use HringrPagination as Pagination;

/// A visible pagination slot: either a concrete page number or an ellipsis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageSlot {
    /// A selectable page (1-based).
    Page(usize),
    /// An ellipsis indicating skipped pages.
    Ellipsis,
}

impl HringrPagination {
    /// Creates a new HringrPagination.
    pub fn new(total_pages: usize, on_change: impl Fn(usize) + Send + Sync + 'static) -> Self {
        Self {
            current_page: 1,
            total_pages: total_pages.max(1),
            on_change: Arc::new(on_change),
        }
    }

    /// Sets the current page, clamped to `1..=total_pages`.
    pub fn current_page(mut self, page: usize) -> Self {
        self.current_page = page.clamp(1, self.total_pages.max(1));
        self
    }

    /// Returns the visible page slots with ellipses for large page counts.
    ///
    /// Up to five page numbers fit in the bar; larger ranges always show the
    /// first and last page, a window around `current_page`, and an ellipsis
    /// wherever pages are skipped.
    pub fn page_slots(&self) -> Vec<PageSlot> {
        const MAX_SLOTS: usize = 5;
        let total = self.total_pages.max(1);
        let current = self.current_page.clamp(1, total);
        if total <= MAX_SLOTS {
            return (1..=total).map(PageSlot::Page).collect();
        }

        let mut pages: Vec<usize> = Vec::with_capacity(MAX_SLOTS + 2);
        pages.push(1);
        let start = current.saturating_sub(1).max(2);
        let end = (current + 1).min(total - 1);
        for p in start..=end {
            if !pages.contains(&p) {
                pages.push(p);
            }
        }
        while pages.len() > MAX_SLOTS - 1 {
            pages.remove(if pages[1] == current { 2 } else { 1 });
        }
        pages.push(total);
        pages.sort_unstable();

        let mut slots = Vec::with_capacity(pages.len() + 2);
        let mut prev = 0;
        for page in pages {
            if prev != 0 && page > prev + 1 {
                slots.push(PageSlot::Ellipsis);
            }
            slots.push(PageSlot::Page(page));
            prev = page;
        }
        slots
    }

    /// Geometry for each clickable target in `rect`: (page target, bounding rect).
    fn targets(&self, rect: Rect) -> Vec<(Option<usize>, Rect)> {
        let btn_w = 32.0;
        let spacing = 4.0;
        let mut x = rect.x;
        let mut out = Vec::new();
        out.push((
            Some(self.current_page.saturating_sub(1).max(1)),
            Rect {
                x,
                y: rect.y,
                width: btn_w,
                height: rect.height,
            },
        ));
        x += btn_w + spacing;
        for slot in self.page_slots() {
            match slot {
                PageSlot::Page(page) => {
                    out.push((
                        Some(page),
                        Rect {
                            x,
                            y: rect.y,
                            width: btn_w,
                            height: rect.height,
                        },
                    ));
                    x += btn_w + spacing;
                }
                PageSlot::Ellipsis => {
                    out.push((
                        None,
                        Rect {
                            x,
                            y: rect.y,
                            width: btn_w,
                            height: rect.height,
                        },
                    ));
                    x += btn_w + spacing;
                }
            }
        }
        out.push((
            Some((self.current_page + 1).min(self.total_pages.max(1))),
            Rect {
                x,
                y: rect.y,
                width: btn_w,
                height: rect.height,
            },
        ));
        out
    }
}

impl View for HringrPagination {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "HringrPagination");
        renderer.register_a11y("navigation", "Pagination");
        renderer.set_aria_label(&format!(
            "Pagination, page {} of {}",
            self.current_page, self.total_pages
        ));

        let targets = self.targets(rect);
        let world_targets = self.targets(crate::to_world(renderer, rect));
        let text_color = theme::text();
        let bg = theme::surface();
        let selected_bg = theme::with_alpha(theme::accent(), 0.4);

        for (idx, (target, slot_rect)) in targets.iter().enumerate() {
            let is_prev = idx == 0;
            let is_next = idx == targets.len() - 1;
            let is_selected = !is_prev && !is_next && *target == Some(self.current_page);
            let label = if is_prev {
                "<".to_string()
            } else if is_next {
                ">".to_string()
            } else {
                match target {
                    Some(p) => p.to_string(),
                    None => "...".to_string(),
                }
            };

            renderer.fill_rounded_rect(*slot_rect, 4.0, if is_selected { selected_bg } else { bg });
            if is_selected {
                renderer.stroke_rect(*slot_rect, theme::accent(), 1.0);
            } else {
                renderer.stroke_rect(*slot_rect, theme::border(), 1.0);
            }
            let (tw, th) = renderer.measure_text(&label, 13.0);
            renderer.draw_text_raw(
                &label,
                slot_rect.x + (slot_rect.width - tw) * 0.5,
                slot_rect.y + (slot_rect.height - th) * 0.5,
                13.0,
                text_color,
            );
        }

        // Pointer interaction: locate the hit target and emit the clamped page.
        let on_change = self.on_change.clone();
        let click_targets = world_targets;
        renderer.register_handler(
            "pointerclick",
            Arc::new(move |event: Event| {
                let (x, y) = match event {
                    Event::PointerClick { x, y, .. } => (x, y),
                    _ => return,
                };
                if let Some((Some(page), _)) = click_targets.iter().find(|(_, r)| {
                    x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height
                }) {
                    (on_change)(*page);
                }
            }),
        );

        // Keyboard navigation: ArrowLeft / ArrowRight / Home / End.
        let on_change_key = self.on_change.clone();
        let current = self.current_page;
        let total = self.total_pages.max(1);
        renderer.register_handler(
            "keydown",
            Arc::new(move |event: Event| {
                if let Event::KeyDown { key, .. } = event {
                    let next = match key.as_str() {
                        "ArrowLeft" => Some(current.saturating_sub(1).max(1)),
                        "ArrowRight" => Some((current + 1).min(total)),
                        "Home" => Some(1),
                        "End" => Some(total),
                        _ => None,
                    };
                    if let Some(page) = next
                        && page != current
                    {
                        (on_change_key)(page);
                    }
                }
            }),
        );

        renderer.pop_vnode();
    }
}

/// ValhallaRating - A tactical rating component for assessing quality.
/// Named after Valhalla, where the chosen are assessed for their worth.
#[doc(alias = "Rating")]
#[derive(Clone)]
pub struct ValhallaRating {
    pub value: f32,
    pub max: usize,
}

impl ValhallaRating {
    /// Creates a new ValhallaRating.
    pub fn new(value: f32) -> Self {
        Self { value, max: 5 }
    }

    /// Sets the maximum rating value.
    pub fn max(mut self, max: usize) -> Self {
        self.max = max;
        self
    }
}

impl View for ValhallaRating {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "ValhallaRating");
        renderer.set_aria_role("slider");
        renderer.set_aria_label("Rating");

        let t = renderer.elapsed_time();
        let star_w = rect.width / self.max as f32;
        let star_h = rect.height;

        for i in 0..self.max {
            let star_rect = Rect {
                x: rect.x + i as f32 * star_w,
                y: rect.y,
                width: star_w * 0.8,
                height: star_h,
            };

            let is_filled = (i as f32) < self.value;

            // 1. Bifrost Resonance (Glowing Star Spirits)
            let resonance = if is_filled {
                (t * 2.0 + i as f32).sin() * 0.2 + 0.8
            } else {
                1.0
            };
            let color = if is_filled {
                [1.0, 0.84, 0.0, 0.9 * resonance] // Viking Gold with resonance
            } else {
                [0.2, 0.2, 0.25, 0.3] // Dimmed stone
            };

            renderer.fill_ellipse(star_rect, color);
            if is_filled {
                // Einherjar Spirit Glow
                renderer.stroke_ellipse(star_rect, [1.0, 1.0, 0.5, 0.4 * resonance], 1.5);
            }
        }

        renderer.pop_vnode();
    }
}

/// BifrostColorPicker - A color selection component.
/// Named after the Bifrost, the rainbow bridge connecting the realms.
#[doc(alias = "ColorPicker")]
#[derive(Clone)]
pub struct BifrostColorPicker {
    pub color: [f32; 4],
}

impl BifrostColorPicker {
    /// Creates a new BifrostColorPicker.
    pub fn new(color: [f32; 4]) -> Self {
        Self { color }
    }
}

impl View for BifrostColorPicker {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "BifrostColorPicker");
        renderer.set_aria_role("slider");
        renderer.set_aria_label("Color picker");

        // 1. Rainbow Track (Bifrost Bridge)
        let track_h = rect.height * 0.2;
        let track_rect = Rect {
            x: rect.x,
            y: rect.y + (rect.height - track_h) / 2.0,
            width: rect.width,
            height: track_h,
        };

        // Mocking a rainbow gradient with segments
        let segments = 6;
        let seg_w = rect.width / segments as f32;
        let colors = [
            theme::error_color(),
            theme::warning(),
            theme::warning(),
            theme::success(),
            theme::info(),
            theme::secondary(),
        ];

        for i in 0..segments {
            renderer.fill_rect(
                Rect {
                    x: rect.x + i as f32 * seg_w,
                    y: track_rect.y,
                    width: seg_w,
                    height: track_h,
                },
                colors[i],
            );
        }

        // 2. Mimir's Refraction (Refractive Color Indicator)
        // Heimdall's Watch: A magnifying glass effect over the selection
        let indicator_size = rect.height * 0.9;
        let indicator_rect = Rect {
            x: rect.x + (rect.width - indicator_size) / 2.0,
            y: rect.y + (rect.height - indicator_size) / 2.0,
            width: indicator_size,
            height: indicator_size,
        };

        // Advanced refractive lensing
        if crate::theme::glassmorphism_enabled() {
            renderer.bifrost(indicator_rect, indicator_size / 2.0, 2.0, 0.98);
        }
        renderer.fill_ellipse(indicator_rect, self.color);

        // Surtur's Reactive Materials (Glow Ring)
        let t = renderer.elapsed_time();
        let pulse = (t * 3.0).sin() * 0.1 + 0.9;
        renderer.stroke_ellipse(indicator_rect, [1.0, 1.0, 1.0, 0.7 * pulse], 2.0);

        renderer.pop_vnode();
    }
}

// --- GeriTransfer ---
use cvkg_core::Size;
use cvkg_core::layout::SizeProposal;
#[derive(Clone)]
pub struct GeriTransfer<T> {
    left_items: Vec<T>,
    right_items: Vec<T>,
}

impl<T: Clone> GeriTransfer<T> {
    pub fn new(left: &[T], right: &[T]) -> Self {
        Self {
            left_items: left.to_vec(),
            right_items: right.to_vec(),
        }
    }
}

impl<T: Clone + View> View for GeriTransfer<T> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "GeriTransfer");
        renderer.set_aria_role("list");
        renderer.set_aria_label("Transfer list");

        renderer.fill_rounded_rect(rect, 4.0, theme::surface_elevated());

        let half_w = rect.width / 2.0;
        let left_rect = Rect {
            x: rect.x,
            y: rect.y,
            width: half_w,
            height: rect.height,
        };
        let right_rect = Rect {
            x: rect.x + half_w,
            y: rect.y,
            width: half_w,
            height: rect.height,
        };

        // Draw separator
        renderer.draw_line(
            rect.x + half_w,
            rect.y,
            rect.x + half_w,
            rect.y + rect.height,
            [0.3, 0.3, 0.3, 1.0],
            1.0,
        );

        let item_h = 30.0;
        let mut y_offset = 10.0;
        for item in &self.left_items {
            let item_rect = Rect {
                x: left_rect.x + 10.0,
                y: left_rect.y + y_offset,
                width: left_rect.width - 20.0,
                height: item_h,
            };
            item.render(renderer, item_rect);
            y_offset += item_h + 5.0;
        }

        let mut y_offset = 10.0;
        for item in &self.right_items {
            let item_rect = Rect {
                x: right_rect.x + 10.0,
                y: right_rect.y + y_offset,
                width: right_rect.width - 20.0,
                height: item_h,
            };
            item.render(renderer, item_rect);
            y_offset += item_h + 5.0;
        }

        renderer.pop_vnode();
    }

    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: 400.0,
            height: 300.0,
        }
    }
}
