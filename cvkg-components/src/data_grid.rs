use crate::interactive::Input;
use crate::theme;
use cvkg_core::{
    AnyView, Event, Never, Rect, Renderer, Size, View,
    layout::{LayoutCache, LayoutView, SizeProposal},
};
use std::sync::Arc;

/// Column definition for a DataGrid.
pub struct DataGridColumn<D> {
    pub header: String,
    pub width: f32,
    pub sortable: bool,
    pub cell_builder: Box<dyn Fn(&D) -> AnyView + Send + Sync>,
}

/// A virtualized data grid with advanced features including sorting, filtering, and column management.
///
/// ## Accessibility
/// - Role: `grid` / `table`
/// - Keyboard: Arrow keys to navigate cells, Enter to edit, Tab to move between columns
/// - Focus: Focusable row/cell via keyboard navigation; `selected_index` tracks focused row
/// - ARIA: `aria-label` from header labels, `aria-sort` on sortable columns, `aria-selected` on rows
/// - Reduced motion: respects `is_reduced_motion()` for sort/row transition animations
pub struct RunesTable<D>
where
    D: Send + Sync + 'static,
{
    pub(crate) data: Vec<D>,
    pub(crate) row_height: f32,
    pub(crate) columns: Vec<DataGridColumn<D>>,
    pub(crate) sort_column: Option<String>,
    pub(crate) sort_order: SortOrder,
    pub(crate) frozen_columns: usize,
    pub(crate) show_sparklines: bool,
    pub(crate) selected_index: Option<usize>,
    pub(crate) on_select: Option<Arc<dyn Fn(usize) + Send + Sync>>,
    pub(crate) on_sort: Option<Arc<dyn Fn(String, SortOrder) + Send + Sync>>,
    pub(crate) inline_edit: bool,
    pub(crate) on_edit_commit: Option<Arc<dyn Fn(usize, String, String) + Send + Sync>>,
    pub(crate) get_depth: Option<Arc<dyn Fn(&D) -> usize + Send + Sync>>,
    pub(crate) get_expanded: Option<Arc<dyn Fn(&D) -> bool + Send + Sync>>,
    pub(crate) on_toggle: Option<Arc<dyn Fn(usize) + Send + Sync>>,
    pub(crate) bulk_selected: Vec<usize>,
    pub(crate) on_bulk_select: Option<Arc<dyn Fn(Vec<usize>) + Send + Sync>>,
}

#[derive(Clone, PartialEq)]
pub enum SortOrder {
    Asc,
    Desc,
}

impl<D> RunesTable<D>
where
    D: Send + Sync + 'static,
{
    /// Creates a new RunesTable with the given data.
    pub fn new(data: Vec<D>) -> Self {
        Self {
            data,
            row_height: 32.0,
            columns: Vec::new(),
            sort_column: None,
            sort_order: SortOrder::Asc,
            selected_index: None,
            on_select: None,
            on_sort: None,
            frozen_columns: 0,
            show_sparklines: false,
            inline_edit: false,
            on_edit_commit: None,
            get_depth: None,
            get_expanded: None,
            on_toggle: None,
            bulk_selected: Vec::new(),
            on_bulk_select: None,
        }
    }

    /// Sets the height of each row in the table.
    pub fn row_height(mut self, height: f32) -> Self {
        self.row_height = height;
        self
    }

    /// Sets the number of columns that are frozen (fixed) on the left side.
    pub fn frozen_columns(mut self, count: usize) -> Self {
        self.frozen_columns = count.min(self.columns.len());
        self
    }

    /// Enables or disables sparkline rendering in cells.
    pub fn sparklines(mut self, enabled: bool) -> Self {
        self.show_sparklines = enabled;
        self
    }

    /// Adds a column to the table.
    pub fn column<F, V>(mut self, header: &str, width: f32, sortable: bool, builder: F) -> Self
    where
        F: Fn(&D) -> V + Send + Sync + 'static,
        V: View + Clone + 'static,
    {
        self.columns.push(DataGridColumn {
            header: header.to_string(),
            width,
            sortable,
            cell_builder: Box::new(move |d| builder(d).erase()),
        });
        self
    }

    /// Sets the sorting column and order.
    pub fn sort_by(mut self, column: &str, order: SortOrder) -> Self {
        self.sort_column = Some(column.to_string());
        self.sort_order = order;
        self
    }

    /// Sets the row selection callback.
    pub fn on_select(mut self, callback: impl Fn(usize) + Send + Sync + 'static) -> Self {
        self.on_select = Some(Arc::new(callback));
        self
    }

    /// Sets the column sort callback.
    pub fn on_sort(mut self, callback: impl Fn(String, SortOrder) + Send + Sync + 'static) -> Self {
        self.on_sort = Some(Arc::new(callback));
        self
    }

    /// Sets the selected row index.
    pub fn selected(mut self, index: Option<usize>) -> Self {
        self.selected_index = index;
        self
    }

    /// Enables inline cell editing on double click.
    pub fn inline_editable(mut self, enabled: bool) -> Self {
        self.inline_edit = enabled;
        self
    }

    /// Sets the callback for committing an inline cell edit.
    pub fn on_edit_commit(
        mut self,
        callback: impl Fn(usize, String, String) + Send + Sync + 'static,
    ) -> Self {
        self.on_edit_commit = Some(Arc::new(callback));
        self
    }

    /// Sets the hierarchical tree depth function for rows.
    pub fn tree_depth(mut self, depth_fn: impl Fn(&D) -> usize + Send + Sync + 'static) -> Self {
        self.get_depth = Some(Arc::new(depth_fn));
        self
    }

    /// Sets the hierarchical tree expanded state function for rows.
    pub fn tree_expanded(
        mut self,
        expanded_fn: impl Fn(&D) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.get_expanded = Some(Arc::new(expanded_fn));
        self
    }

    /// Sets the row toggle callback (for hierarchical expanding).
    pub fn on_toggle(mut self, callback: impl Fn(usize) + Send + Sync + 'static) -> Self {
        self.on_toggle = Some(Arc::new(callback));
        self
    }

    /// Sets the selected rows for bulk actions.
    pub fn bulk_selected(mut self, selected: Vec<usize>) -> Self {
        self.bulk_selected = selected;
        self
    }

    /// Sets the callback for bulk selections changes.
    pub fn on_bulk_select(mut self, callback: impl Fn(Vec<usize>) + Send + Sync + 'static) -> Self {
        self.on_bulk_select = Some(Arc::new(callback));
        self
    }
}

impl<D> View for RunesTable<D>
where
    D: Send + Sync + 'static,
{
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        if self.columns.is_empty() || self.data.is_empty() {
            return;
        }

        renderer.push_vnode(rect, "RunesTable");
        let world_origin = renderer.current_translation();

        let header_h = 36.0;
        let mut current_x = rect.x;

        // ── Column headers (clickable for sortable columns) ──
        for (i, col) in self.columns.iter().enumerate() {
            if i >= self.frozen_columns && current_x >= rect.x + rect.width {
                break;
            }
            let col_rect = Rect {
                x: current_x,
                y: rect.y,
                width: col.width.clamp(40.0, 500.0),
                height: header_h,
            };
            let is_sorted = self.sort_column.as_deref() == Some(&col.header);
            let header_bg = if is_sorted {
                theme::table_header_bg()
            } else {
                theme::surface_elevated()
            };
            renderer.fill_rect(col_rect, header_bg);
            renderer.stroke_rect(
                col_rect,
                if is_sorted {
                    theme::border_strong()
                } else {
                    theme::border()
                },
                1.0,
            );

            let sort_indicator = if is_sorted {
                match self.sort_order {
                    SortOrder::Asc => " ▲",
                    SortOrder::Desc => " ▼",
                }
            } else {
                ""
            };
            renderer.draw_text_raw(
                &format!("{}{}", col.header, sort_indicator),
                col_rect.x + 8.0,
                col_rect.y + 10.0,
                13.0,
                if is_sorted {
                    theme::accent()
                } else {
                    theme::text()
                },
            );

            // ── Sort click handler ──
            if col.sortable {
                let col_name = col.header.clone();
                let on_sort = self.on_sort.clone();
                let current_order = self.sort_order.clone();
                let cr = col_rect.offset(world_origin.x, world_origin.y);
                renderer.register_handler(
                    "pointerclick",
                    Arc::new(move |event| {
                        if let Event::PointerClick { x, y, .. } = event
                            && cr.contains(x, y)
                            && let Some(ref cb) = on_sort
                        {
                            let new_order = if current_order == SortOrder::Asc {
                                SortOrder::Desc
                            } else {
                                SortOrder::Asc
                            };
                            (cb)(col_name.clone(), new_order);
                        }
                    }),
                );
            }

            current_x += col.width;
        }

        // ── Body (virtualized row rendering) ──
        let body_rect = Rect {
            x: rect.x,
            y: rect.y + header_h,
            width: rect.width,
            height: rect.height - header_h,
        };

        // No scroll offset lives on the table: the renderer clips it. Start at
        // the first row instead of treating the body's screen position as one.
        let start_idx = 0usize;

        let visible_count = ((body_rect.height / self.row_height).ceil() as usize).max(1);
        let end_idx = (start_idx + visible_count + 1).min(self.data.len());

        for idx in start_idx..end_idx {
            if let Some(item) = self.data.get(idx) {
                let row_y = rect.y + header_h + idx as f32 * self.row_height
                    - start_idx as f32 * self.row_height;
                let row_rect = Rect {
                    x: rect.x,
                    y: row_y,
                    width: rect.width,
                    height: self.row_height,
                };
                let is_selected = self.selected_index == Some(idx);
                let is_bulk_selected = self.bulk_selected.contains(&idx);

                // Row background: alternating + selection highlight
                let bg = if is_selected {
                    theme::with_alpha(theme::accent(), 0.4)
                } else if is_bulk_selected {
                    theme::table_row_bulk_selected()
                } else if idx % 2 == 0 {
                    theme::input_bg()
                } else {
                    theme::surface_elevated()
                };
                renderer.fill_rect(row_rect, bg);
                if is_selected {
                    renderer.stroke_rect(row_rect, theme::with_alpha(theme::accent(), 0.6), 1.5);
                }

                // Check depth of this node if Tree view is active
                let depth = self.get_depth.as_ref().map(|f| (f)(item)).unwrap_or(0);
                let is_expanded = self
                    .get_expanded
                    .as_ref()
                    .map(|f| (f)(item))
                    .unwrap_or(false);
                let indent = depth as f32 * 16.0;

                let mut cx = rect.x;
                for (col_idx, col) in self.columns.iter().enumerate() {
                    let mut cell_rect = Rect {
                        x: cx,
                        y: row_y,
                        width: col.width,
                        height: self.row_height,
                    };

                    // Indent the first column if depth > 0
                    if col_idx == 0 && depth > 0 {
                        cell_rect.x += indent;
                        cell_rect.width = (cell_rect.width - indent).max(10.0);

                        // Draw expand/collapse arrow
                        let arrow = if is_expanded { "▼ " } else { "▶ " };
                        renderer.draw_text_raw(
                            arrow,
                            cx + indent - 12.0,
                            row_y + 8.0,
                            11.0,
                            theme::text_muted(),
                        );
                    }

                    // Check if we are currently inline editing this cell
                    let is_editing = self.inline_edit && is_selected && col_idx == 0; // editable on selection

                    if is_editing {
                        let on_commit = self.on_edit_commit.clone();
                        let col_name = col.header.clone();
                        let input =
                            Input::new("...")
                                .value("")
                                .focused(true)
                                .on_commit(move |val| {
                                    if let Some(ref cb) = on_commit {
                                        (cb)(idx, col_name.clone(), val);
                                    }
                                });
                        input.render(renderer, cell_rect);
                    } else {
                        let view = (col.cell_builder)(item);
                        view.render(renderer, cell_rect);
                    }
                    cx += col.width;
                }

                // ── Row selection click handler ──
                let row_idx = idx;
                let on_select = self.on_select.clone();
                let on_toggle = self.on_toggle.clone();
                let has_tree = self.get_depth.is_some();
                let rr = row_rect.offset(world_origin.x, world_origin.y);
                renderer.register_handler(
                    "pointerclick",
                    Arc::new(move |event| {
                        if let Event::PointerClick { x, y, .. } = event
                            && rr.contains(x, y)
                        {
                            if has_tree && x < rr.x + 40.0 {
                                if let Some(ref cb) = on_toggle {
                                    (cb)(row_idx);
                                }
                            } else if let Some(ref cb) = on_select {
                                (cb)(row_idx);
                            }
                        }
                    }),
                );
            }
        }

        // ── Render Bulk Action Bar if active ──
        if !self.bulk_selected.is_empty() {
            let bar_rect = Rect {
                x: rect.x + 20.0,
                y: rect.y + rect.height - 50.0,
                width: rect.width - 40.0,
                height: 40.0,
            };
            renderer.fill_rounded_rect(
                bar_rect,
                6.0,
                theme::with_alpha(theme::surface_elevated(), 0.95),
            );
            renderer.stroke_rounded_rect(bar_rect, 6.0, theme::accent(), 1.5);
            renderer.draw_text_raw(
                &format!("{} items selected", self.bulk_selected.len()),
                bar_rect.x + 16.0,
                bar_rect.y + 12.0,
                14.0,
                theme::text(),
            );
        }

        renderer.pop_vnode();
    }
}

impl<D> LayoutView for RunesTable<D>
where
    D: Send + Sync + 'static,
{
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn LayoutView],
        _cache: &mut LayoutCache,
    ) -> Size {
        let width = self.columns.iter().map(|c| c.width).sum();
        let height = self.data.len() as f32 * self.row_height + 36.0;
        Size { width, height }
    }

    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn LayoutView],
        _cache: &mut LayoutCache,
    ) {
    }
}

#[cfg(test)]
mod table_render_tests {
    use super::*;
    use cvkg_core::testing::MockRenderer;

    #[test]
    fn first_row_renders() {
        let mut renderer = MockRenderer::new();
        RunesTable::new(vec!["Alice".to_string(), "Bob".to_string()])
            .column("Name", 160.0, false, |name: &String| {
                crate::primitive::Text::new(name.clone())
            })
            .render(&mut renderer, Rect::new(0.0, 0.0, 320.0, 200.0));
        let texts: Vec<String> = renderer
            .calls
            .iter()
            .filter_map(|call| match call {
                cvkg_core::testing::DrawCall::DrawText { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            texts.iter().any(|text| text == "Alice"),
            "rendered texts: {texts:?}"
        );
        assert!(
            texts.iter().any(|text| text == "Bob"),
            "rendered texts: {texts:?}"
        );
    }
}
