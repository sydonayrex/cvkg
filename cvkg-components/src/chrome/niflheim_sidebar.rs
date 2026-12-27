//! NiflheimSidebar -- Glass chrome wrapper for sidebar panels.
//! Named after Niflheim, the realm of ice and mist.

use crate::theme;
use cvkg_core::{Event, Never, Rect, Renderer, View};
use std::sync::Arc;

/// A sidebar item in the source list.
#[derive(Clone)]
pub struct SidebarItem {
    pub id: String,
    pub label: String,
    pub icon: Option<String>,
    pub badge: Option<u32>,
    pub children: Vec<SidebarItem>,
    pub is_expanded: bool,
}

impl SidebarItem {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            badge: None,
            children: Vec::new(),
            is_expanded: false,
        }
    }

    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn badge(mut self, count: u32) -> Self {
        self.badge = Some(count);
        self
    }

    pub fn children(mut self, children: Vec<SidebarItem>) -> Self {
        self.children = children;
        self
    }

    pub fn expanded(mut self, expanded: bool) -> Self {
        self.is_expanded = expanded;
        self
    }
}

/// Glass chrome configuration for sidebar panels.
pub struct NiflheimSidebar {
    pub items: Vec<SidebarItem>,
    pub selected_id: Option<String>,
    pub vibrancy: SidebarVibrancy,
    pub source_list_style: bool,
    pub on_select: Option<Arc<dyn Fn(&str) + Send + Sync>>,
}

pub enum SidebarVibrancy {
    Translucent,
    Standard,
    Heavy,
}

impl NiflheimSidebar {
    pub fn new(items: Vec<SidebarItem>) -> Self {
        Self {
            items,
            selected_id: None,
            vibrancy: SidebarVibrancy::Standard,
            source_list_style: true,
            on_select: None,
        }
    }

    pub fn vibrancy(mut self, v: SidebarVibrancy) -> Self {
        self.vibrancy = v;
        self
    }

    pub fn on_select(mut self, f: impl Fn(&str) + Send + Sync + 'static) -> Self {
        self.on_select = Some(Arc::new(f));
        self
    }

    /// Render the glass background for a sidebar region.
    pub fn render_background(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let (blur, opacity) = match self.vibrancy {
            SidebarVibrancy::Translucent => (15.0, 0.4),
            SidebarVibrancy::Standard => (25.0, 0.65),
            SidebarVibrancy::Heavy => (35.0, 0.85),
        };

        // Glass background
        if crate::theme::glassmorphism_enabled() {
            renderer.bifrost(rect, blur, 1.2, opacity);
        }
        renderer.fill_rounded_rect(rect, 0.0, theme::surface());

        // Separator line on trailing edge
        let sep_x = rect.x + rect.width - 0.5;
        renderer.draw_line(
            sep_x,
            rect.y,
            sep_x,
            rect.y + rect.height,
            theme::border(),
            1.0,
        );
    }

    /// Render a source-list row with glass highlight.
    pub fn render_row(
        &self,
        renderer: &mut dyn Renderer,
        rect: Rect,
        item: &SidebarItem,
        is_selected: bool,
        is_hovered: bool,
        depth: usize,
    ) {
        let prev_material = renderer.current_material();
        renderer.set_material(cvkg_core::DrawMaterial::TopUI);

        let bg = if is_selected {
            theme::active_color()
        } else if is_hovered {
            theme::hover()
        } else {
            [0.0, 0.0, 0.0, 0.0]
        };

        if bg[3] > 0.0 {
            renderer.fill_rounded_rect(rect, 6.0, bg);
        }

        let indent = 12.0 + depth as f32 * 16.0;

        // Icon
        if let Some(ref icon) = item.icon {
            renderer.draw_text_raw(
                icon,
                rect.x + indent,
                rect.y + 6.0,
                14.0,
                theme::text_muted(),
            );
        }

        // Label
        let text_color = theme::text();
        renderer.draw_text_raw(
            &item.label,
            rect.x + indent + 20.0,
            rect.y + 5.0,
            12.0,
            text_color,
        );
        if self.source_list_style && depth == 0 {
            renderer.draw_line(
                rect.x + 8.0,
                rect.y + rect.height - 0.5,
                rect.x + rect.width - 8.0,
                rect.y + rect.height - 0.5,
                theme::border(),
                0.5,
            );
        }

        // Badge
        if let Some(count) = item.badge {
            let badge_rect = Rect {
                x: rect.x + rect.width - 24.0,
                y: rect.y + 4.0,
                width: 18.0,
                height: 18.0,
            };
            renderer.fill_ellipse(badge_rect, theme::accent());
            let text = if count > 99 {
                "99+".to_string()
            } else {
                count.to_string()
            };
            let tw = renderer.measure_text(&text, 9.0).0;
            renderer.draw_text_raw(
                &text,
                badge_rect.x + (18.0 - tw) / 2.0,
                badge_rect.y + 4.0,
                9.0,
                theme::text(),
            );
        }

        renderer.set_material(prev_material);
    }
}

impl View for NiflheimSidebar {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        renderer.push_vnode(rect, "NiflheimSidebar");
        let world_origin = renderer.current_translation();
        renderer.register_a11y("tree", "Sidebar");
        // Glass background
        self.render_background(renderer, rect);

        let pointer = renderer.get_pointer_position();
        let item_height = 28.0;
        let mut y = rect.y + 4.0;
        let mut rows: Vec<(Rect, String, usize)> = Vec::new();
        for item in &self.items {
            self.layout_rows(renderer, rect, item, &mut y, item_height, 0, &mut rows);
        }

        let rows_world: Vec<(Rect, String, usize)> = rows
            .iter()
            .map(|(r, id, depth)| (r.offset(world_origin.x, world_origin.y), id.clone(), *depth))
            .collect();
        let hovered = rows_world.iter().find(|(r, _, _)| {
            pointer[0] >= r.x
                && pointer[0] <= r.x + r.width
                && pointer[1] >= r.y
                && pointer[1] <= r.y + r.height
        });

        for (row_rect, id, depth) in &rows {
            let item = find_item(&self.items, id);
            let Some(item) = item else { continue };
            let is_selected = self.selected_id.as_ref() == Some(id);
            let is_hovered = hovered.is_some_and(|(_, hid, _)| hid == id);
            self.render_row(renderer, *row_rect, item, is_selected, is_hovered, *depth);
        }

        // A single hit-tested click handler replaces per-row handlers that all
        // fired regardless of the pointer position.
        if let Some(cb) = &self.on_select {
            let cb = cb.clone();
            let hit_rows: Vec<(Rect, String)> = rows_world
                .iter()
                .map(|(r, id, _)| (*r, id.clone()))
                .collect();
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |event: Event| {
                    if let Event::PointerClick { x, y, .. } = event {
                        for (r, id) in &hit_rows {
                            if x >= r.x && x <= r.x + r.width && y >= r.y && y <= r.y + r.height {
                                (cb)(id);
                                break;
                            }
                        }
                    }
                }),
            );
        }
        renderer.pop_vnode();
    }
}

impl NiflheimSidebar {
    fn layout_rows(
        &self,
        _renderer: &mut dyn Renderer,
        rect: Rect,
        item: &SidebarItem,
        y: &mut f32,
        item_height: f32,
        depth: usize,
        rows: &mut Vec<(Rect, String, usize)>,
    ) {
        if *y + item_height > rect.y + rect.height {
            return;
        }
        rows.push((
            Rect {
                x: rect.x,
                y: *y,
                width: rect.width,
                height: item_height,
            },
            item.id.clone(),
            depth,
        ));
        *y += item_height;
        if item.is_expanded {
            for child in &item.children {
                self.layout_rows(_renderer, rect, child, y, item_height, depth + 1, rows);
            }
        }
    }
}

fn find_item<'a>(items: &'a [SidebarItem], id: &str) -> Option<&'a SidebarItem> {
    for item in items {
        if item.id == id {
            return Some(item);
        }
        if let Some(found) = find_item(&item.children, id) {
            return Some(found);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sidebar_item_new() {
        let item = SidebarItem::new("inbox", "Inbox");
        assert_eq!(item.id, "inbox");
        assert_eq!(item.label, "Inbox");
        assert_eq!(item.icon, None);
        assert_eq!(item.badge, None);
        assert!(!item.is_expanded);
    }

    #[test]
    fn test_sidebar_item_with_badge() {
        let item = SidebarItem::new("inbox", "Inbox").badge(5);
        assert_eq!(item.badge, Some(5));
    }

    #[test]
    fn test_sidebar_item_with_children() {
        let item =
            SidebarItem::new("folder", "Folder").children(vec![SidebarItem::new("sub", "Sub")]);
        assert_eq!(item.children.len(), 1);
    }

    #[test]
    fn test_sidebar_new() {
        let sidebar = NiflheimSidebar::new(vec![
            SidebarItem::new("inbox", "Inbox"),
            SidebarItem::new("sent", "Sent"),
        ]);
        assert_eq!(sidebar.items.len(), 2);
        assert!(sidebar.selected_id.is_none());
        assert!(matches!(sidebar.vibrancy, SidebarVibrancy::Standard));
    }

    #[test]
    fn test_sidebar_vibrancy() {
        let sidebar = NiflheimSidebar::new(vec![]).vibrancy(SidebarVibrancy::Heavy);
        assert!(matches!(sidebar.vibrancy, SidebarVibrancy::Heavy));
    }

    #[test]
    fn test_sidebar_on_select() {
        let sidebar = NiflheimSidebar::new(vec![]).on_select(|id: &str| {
            let _ = id;
        });
        assert!(sidebar.on_select.is_some());
    }
}
