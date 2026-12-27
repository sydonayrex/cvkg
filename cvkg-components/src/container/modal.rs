use crate::integration::{CompanionBundle, WorldSpaceConfig};
use crate::theme;
use crate::{FONT_BASE, RADIUS_LG, RADIUS_MD, RADIUS_XL, draw_focus_ring};
use cvkg_core::{Event, Never, Rect, Renderer, View};
use std::sync::Arc;

// Focus trap counter for generating unique IDs
static FOCUS_TRAP_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn next_focus_trap_id() -> u64 {
    FOCUS_TRAP_COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
}

/// Position from which a sheet slides in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetPosition {
    Left,
    Right,
    Top,
    Bottom,
}

impl SheetPosition {
    /// Returns true if the position is horizontal (sliding from Left or Right).
    pub fn is_horizontal(self) -> bool {
        matches!(self, SheetPosition::Left | SheetPosition::Right)
    }
}

/// Modal bottom sheet or side drawer container
///
/// ## Accessibility
/// - Role: `dialog`
/// - Keyboard: Esc to dismiss, Tab to cycle through focusable children
/// - Focus: auto-focuses first child on open, traps focus within dialog
/// - ARIA: `aria-label` from content description, `aria-modal` for modal dialogs
/// - Reduced motion: respects `is_reduced_motion()` for slide animation
///
/// # Contract
/// Manages slide-in dialogs positioned along viewport edges with spring physics.
#[doc(alias = "Sheet")]
pub struct GraniSheet<V> {
    pub(crate) content: V,
    pub(crate) position: SheetPosition,
    pub(crate) is_open: bool,
    pub(crate) width: f32,
    pub(crate) height: f32,
    pub(crate) on_dismiss: Option<Arc<dyn Fn() + Send + Sync>>,
}

const SHEET_ANIM_HASH: u64 = 0xB00_0100;

impl<V: View> GraniSheet<V> {
    /// Creates a new GraniSheet with the given content and anchor position.
    pub fn new(content: V, position: SheetPosition) -> Self {
        Self {
            content,
            position,
            is_open: false,
            width: 320.0,
            height: 400.0,
            on_dismiss: None,
        }
    }

    /// Sets the sheet's starting position.
    pub fn position(mut self, position: SheetPosition) -> Self {
        self.position = position;
        self
    }

    /// Configures the sheet's width.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Configures the sheet's height.
    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }

    /// Configures a dismissal callback.
    pub fn on_dismiss<F>(mut self, callback: F) -> Self
    where
        F: Fn() + Send + Sync + 'static,
    {
        self.on_dismiss = Some(Arc::new(callback));
        self
    }
}

impl<V: View> View for GraniSheet<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        if !self.is_open {
            return;
        }
        renderer.push_vnode(rect, "GraniSheet");
        let world_origin = renderer.current_translation();

        renderer.fill_rect(rect, theme::with_alpha(theme::bg(), 0.65));

        let mut anim = 0.0f32;
        let solver_hash = SHEET_ANIM_HASH;
        {
            let sys = cvkg_core::load_system_state();
            if sys
                .get_component_state::<cvkg_core::SpringSolver>(solver_hash)
                .is_none()
            {
                cvkg_core::update_system_state(move |s| {
                    let mut ns = s.clone();
                    ns.set_component_state(
                        solver_hash,
                        cvkg_core::SpringSolver::new(cvkg_core::SpringParams::fluid(), 1.0, 0.0),
                    );
                    ns
                });
            }
        }
        {
            let sys = cvkg_core::load_system_state();
            if let Some(solver_arc) =
                sys.get_component_state::<cvkg_core::SpringSolver>(solver_hash)
            {
                let mut solver = solver_arc.write().unwrap_or_else(|e| e.into_inner());
                solver.set_target(1.0);
                anim = solver.tick(renderer.delta_time());
                if !solver.is_settled() {
                    renderer.request_redraw();
                }
            }
        }

        let sheet_rect = match self.position {
            SheetPosition::Left => {
                let w = self.width * anim;
                Rect {
                    x: rect.x,
                    y: rect.y,
                    width: w,
                    height: rect.height,
                }
            }
            SheetPosition::Right => {
                let w = self.width * anim;
                Rect {
                    x: rect.x + rect.width - w,
                    y: rect.y,
                    width: w,
                    height: rect.height,
                }
            }
            SheetPosition::Top => {
                let h = self.height * anim;
                Rect {
                    x: rect.x,
                    y: rect.y,
                    width: rect.width,
                    height: h,
                }
            }
            SheetPosition::Bottom => {
                let h = self.height * anim;
                Rect {
                    x: rect.x,
                    y: rect.y + rect.height - h,
                    width: rect.width,
                    height: h,
                }
            }
        };

        if crate::theme::glassmorphism_enabled() {
            renderer.bifrost(sheet_rect, 16.0, 1.2, 0.9);
        }
        renderer.fill_rounded_rect(sheet_rect, RADIUS_XL, theme::surface_elevated());
        renderer.stroke_rounded_rect(
            sheet_rect,
            RADIUS_XL,
            theme::with_alpha(theme::accent(), 0.3),
            1.5,
        );

        // Push focus trap when sheet is open
        if self.is_open {
            let trap_id = next_focus_trap_id();
            renderer.push_focus_trap(&format!("sheet-{}", trap_id));
        }

        let padding = 16.0;
        let sheet_content_rect = Rect {
            x: sheet_rect.x + padding,
            y: sheet_rect.y + padding + 44.0,
            width: (sheet_rect.width - padding * 2.0).max(0.0),
            height: (sheet_rect.height - padding * 2.0 - 44.0).max(0.0),
        };
        self.content.render(renderer, sheet_content_rect);

        let btn_size: f32 = 44.0;
        let close_rect = Rect {
            x: sheet_rect.x + sheet_rect.width - btn_size - 8.0,
            y: sheet_rect.y + 8.0,
            width: btn_size,
            height: btn_size,
        };
        renderer.fill_rounded_rect(close_rect, RADIUS_XL, theme::surface_elevated());
        renderer.draw_text_raw(
            "×",
            close_rect.x + 15.0,
            close_rect.y + 13.0,
            FONT_BASE + 2.0,
            theme::text_muted(),
        );

        let close_hit = close_rect.offset(world_origin.x, world_origin.y);
        let close_cb = self.on_dismiss.clone();
        renderer.register_handler(
            "pointerdown",
            Arc::new(move |event| {
                if let Event::PointerDown { x, y, .. } = event
                    && close_hit.contains(x, y)
                {
                    if let Some(ref cb) = close_cb {
                        (cb)();
                    }
                    cvkg_core::update_system_state(move |s| {
                        let mut s = s.clone();
                        s.component_states.remove(&solver_hash);
                        s
                    });
                }
            }),
        );

        let sheet_rect_capture = sheet_rect.offset(world_origin.x, world_origin.y);
        let dismiss_cb = self.on_dismiss.clone();
        renderer.register_handler(
            "pointerdown",
            Arc::new(move |event| {
                if let Event::PointerDown { x, y, .. } = event
                    && !sheet_rect_capture.contains(x, y)
                {
                    if let Some(ref cb) = dismiss_cb {
                        (cb)();
                    }
                    cvkg_core::update_system_state(move |s| {
                        let mut s = s.clone();
                        s.component_states.remove(&solver_hash);
                        s
                    });
                }
            }),
        );

        renderer.pop_vnode();
    }
}

/// A modifier that presents a modal sheet over a view.
#[derive(Clone)]
pub struct SheetModifier<V2> {
    pub is_presented: bool,
    pub content: V2,
}

impl<V2: View + Clone> cvkg_core::ViewModifier for SheetModifier<V2> {
    fn modify<V: View>(self, content: V) -> impl View {
        cvkg_core::ModifiedView::new(content, self)
    }

    fn render_view<V: View>(&self, view: &V, renderer: &mut dyn Renderer, rect: Rect) {
        view.render(renderer, rect);

        if self.is_presented {
            renderer.fill_rect(rect, theme::shadow());

            let modal_width = (rect.width * 0.8).min(500.0);
            let modal_height = (rect.height * 0.6).min(400.0);
            let modal_rect = Rect {
                x: rect.x + (rect.width - modal_width) / 2.0,
                y: rect.y + (rect.height - modal_height) / 2.0,
                width: modal_width,
                height: modal_height,
            };

            if crate::theme::glassmorphism_enabled() {
                renderer.bifrost(modal_rect, 25.0, 1.5, 0.85);
            }
            renderer.fill_rounded_rect(modal_rect, RADIUS_XL, theme::with_alpha(theme::bg(), 0.3));
            renderer.stroke_rounded_rect(modal_rect, RADIUS_XL, theme::border(), 2.0);

            self.content.render(renderer, modal_rect);
        }
    }
}

/// System-state hash key for the dialog open/close state.
const DIALOG_OPEN_HASH: u64 = 0xB00_0001;

/// A modal dialog with title, content, and actions.
///
/// # Contract
/// Fully blocks interaction with the background, offering title/action controls and keyboard accessibility (ESC/Enter/Tab focus trap).
#[doc(alias = "Dialog")]
#[derive(Clone)]
pub struct GeriDialog<V> {
    pub(crate) is_presented: bool,
    pub(crate) title: Option<String>,
    pub(crate) content: V,
    pub(crate) actions: Vec<DialogAction>,
    /// VDOM companion bundle — modal focus/ARIA semantics.
    pub companions: CompanionBundle,
    /// Optional 3D world-space placement.
    pub world: WorldSpaceConfig,
}

impl<V: View> GeriDialog<V> {
    /// Creates a new modal dialog wrapper.
    pub fn new(content: V) -> Self {
        let title_label = String::new();
        Self {
            is_presented: false,
            title: None,
            content,
            actions: Vec::new(),
            companions: CompanionBundle::focusable()
                .with_role("dialog")
                .with_label(title_label),
            world: WorldSpaceConfig::default(),
        }
    }

    /// Sets the presentation status.
    pub fn presented(mut self, is_presented: bool) -> Self {
        self.is_presented = is_presented;
        self
    }

    /// Sets the dialog's header title.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Appends an action button with action callback.
    pub fn action(
        mut self,
        label: impl Into<String>,
        on_click: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        self.actions.push(DialogAction {
            label: label.into(),
            style: DialogActionStyle::Default,
            on_click: std::sync::Arc::new(on_click),
        });
        self
    }

    /// Opt this dialog into 3D world-space rendering.
    pub fn world(mut self, config: WorldSpaceConfig) -> Self {
        self.world = config;
        self
    }
}

impl<V: View> View for GeriDialog<V> {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn companion_states(&self) -> Vec<Box<dyn cvkg_core::Companion>> {
        let mut bundle = self.companions.clone();
        if let Some(title) = &self.title
            && !title.is_empty()
        {
            bundle = bundle.with_label(title.clone());
        }
        bundle.to_vec()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        if !self.is_presented {
            return;
        }

        let panel_id = {
            use std::hash::{Hash, Hasher};
            let mut s = std::collections::hash_map::DefaultHasher::new();
            "geri_dialog".hash(&mut s);
            self.title.hash(&mut s);
            s.finish()
        };

        renderer.push_vnode_with_companions(rect, "Dialog", self.companions.to_vec());

        // 3D world-space: redirect draw calls to offscreen texture when enabled.
        self.world.begin(renderer, panel_id);

        // Pop the modal above all sibling content (carousel, page chrome, etc.)
        // so it is never overdrawn or buried when nested inside a layout stack.
        renderer.set_z_index(2000.0);

        // Capture the Dialog's world offset before child push_vnode calls,
        // so the backdrop handler can compare in window coordinates.
        let dialog_world = renderer.current_translation();

        renderer.push_vnode(rect, "DialogBackdrop");
        renderer.fill_rect(rect, theme::shadow());

        let modal_w = (rect.width * 0.8).min(450.0);
        let modal_h = (rect.height * 0.5).min(350.0);
        let modal_rect = Rect {
            x: rect.x + (rect.width - modal_w) / 2.0,
            y: rect.y + (rect.height - modal_h) / 2.0,
            width: modal_w,
            height: modal_h,
        };

        let anim_hash = DIALOG_OPEN_HASH + 100;
        let mut opacity: f32 = cvkg_core::load_system_state()
            .get_component_state::<f32>(anim_hash)
            .and_then(|g| g.read().ok().map(|v| *v))
            .unwrap_or(0.0);
        opacity = (opacity + 0.15).min(1.0);
        cvkg_core::update_system_state(move |s| {
            let mut s = s.clone();
            s.set_component_state(anim_hash, opacity);
            s
        });

        let backdrop_alpha = 0.7 * opacity;
        renderer.fill_rect(rect, theme::with_alpha(theme::bg(), backdrop_alpha));

        if crate::theme::glassmorphism_enabled() {
            renderer.bifrost(modal_rect, 20.0, 1.2, 0.9);
        }

        // Push focus trap when dialog is presented
        let dialog_trap_id = next_focus_trap_id();
        let trap_ret = renderer.push_focus_trap(&format!("dialog-{}", dialog_trap_id));

        let modal_bg = theme::with_alpha(theme::surface_elevated(), 0.8 * opacity);
        renderer.fill_rounded_rect(modal_rect, RADIUS_LG, modal_bg);
        renderer.stroke_rounded_rect(
            modal_rect,
            RADIUS_LG,
            theme::with_alpha(theme::accent(), 0.5 * opacity),
            1.5,
        );

        if opacity > 0.5 {
            draw_focus_ring(renderer, modal_rect);
        }

        let padding = 20.0;
        let mut current_y = modal_rect.y + padding;

        if let Some(title) = &self.title {
            renderer.draw_text_raw(
                title,
                modal_rect.x + padding,
                current_y,
                FONT_BASE + 6.0,
                theme::with_alpha(theme::text(), opacity),
            );
            current_y += 30.0;
        }

        let content_h = modal_h - (current_y - modal_rect.y) - 60.0;
        let content_rect = Rect {
            x: modal_rect.x + padding,
            y: current_y,
            width: modal_w - 2.0 * padding,
            height: content_h,
        };
        self.content.render(renderer, content_rect);

        let action_y = modal_rect.y + modal_h - 45.0;
        let action_w = 80.0;
        let focused_action = cvkg_core::load_system_state()
            .get_component_state::<usize>(DIALOG_OPEN_HASH + 200)
            .and_then(|v| v.read().ok().map(|v| *v));
        for (i, action) in self.actions.iter().enumerate() {
            let action_rect = Rect {
                x: modal_rect.x + modal_w - padding - (i as f32 + 1.0) * (action_w + 10.0),
                y: action_y,
                width: action_w,
                height: 30.0,
            };
            let is_focused = focused_action == Some(i);
            let bg = theme::with_alpha(theme::surface_elevated(), opacity);

            renderer.push_vnode(action_rect, "DialogAction");

            renderer.fill_rounded_rect(action_rect, RADIUS_MD, bg);
            renderer.stroke_rounded_rect(
                action_rect,
                RADIUS_MD,
                theme::with_alpha(theme::accent(), 0.8 * opacity),
                if is_focused { 2.0 } else { 1.0 },
            );
            if is_focused && opacity > 0.5 {
                draw_focus_ring(renderer, action_rect);
            }
            renderer.draw_text_raw(
                &action.label,
                action_rect.x + 8.0,
                action_rect.y + 8.0,
                FONT_BASE,
                theme::with_alpha(theme::text(), opacity),
            );

            let on_click = action.on_click.clone();
            renderer.register_handler(
                "pointerclick",
                Arc::new(move |_event| {
                    (on_click)();
                }),
            );

            renderer.pop_vnode();
        }

        // Click outside the modal rect (on the backdrop) closes the dialog.
        // Convert modal_rect to world space using the Dialog's root offset.
        let modal_world = Rect {
            x: dialog_world.x + modal_rect.x,
            y: dialog_world.y + modal_rect.y,
            width: modal_rect.width,
            height: modal_rect.height,
        };
        renderer.register_handler(
            "pointerclick",
            Arc::new(move |event| {
                if let Event::PointerClick { x, y, .. } = event
                    && !modal_world.contains(x, y)
                {
                    cvkg_core::update_system_state(move |s| {
                        let mut s = s.clone();
                        s.set_component_state(DIALOG_OPEN_HASH, false);
                        s.set_component_state(anim_hash, 0.0);
                        s
                    });
                }
            }),
        );

        let action_count = self.actions.len();
        let action_callbacks: Vec<_> = self.actions.iter().map(|a| a.on_click.clone()).collect();
        renderer.register_handler(
            "keydown",
            Arc::new(move |event| {
                if let Event::KeyDown { key, .. } = event {
                    if key == "Escape" {
                        cvkg_core::update_system_state(move |s| {
                            let mut s = s.clone();
                            s.set_component_state(DIALOG_OPEN_HASH, false);
                            s.set_component_state(anim_hash, 0.0);
                            s
                        });
                    } else if key == "Tab" && action_count > 0 {
                        cvkg_core::update_system_state(move |s| {
                            let mut s = s.clone();
                            let current = s
                                .get_component_state::<usize>(DIALOG_OPEN_HASH + 200)
                                .and_then(|v| v.read().ok().map(|v| *v))
                                .unwrap_or(0);
                            let next = (current + 1) % action_count;
                            s.set_component_state(DIALOG_OPEN_HASH + 200, next);
                            s
                        });
                    } else if key == "Enter" {
                        let focused = cvkg_core::load_system_state()
                            .get_component_state::<usize>(DIALOG_OPEN_HASH + 200)
                            .and_then(|v| v.read().ok().map(|v| *v));
                        if let Some(idx) = focused
                            && let Some(cb) = action_callbacks.get(idx)
                        {
                            (cb)();
                        }
                    }
                }
            }),
        );

        renderer.pop_focus_trap(trap_ret);
        renderer.pop_vnode(); // pop DialogBackdrop
        // End 3D world-space redirection if it was begun above.
        if self.world.is_enabled() {
            renderer.end_world_space_panel(panel_id);
        }
        renderer.pop_vnode(); // pop Dialog
        renderer.set_z_index(0.0);
    }
}

/// LayoutView implementation for GeriDialog
impl<V: View> cvkg_core::LayoutView for GeriDialog<V> {
    fn size_that_fits(
        &self,
        proposal: cvkg_core::SizeProposal,
        _subviews: &[&dyn cvkg_core::LayoutView],
        _cache: &mut cvkg_core::LayoutCache,
    ) -> cvkg_core::Size {
        if !self.is_presented {
            return cvkg_core::Size::ZERO;
        }
        let width = proposal.width.unwrap_or(400.0).min(500.0);
        cvkg_core::Size {
            width,
            height: 300.0,
        }
    }

    fn place_subviews(
        &self,
        _bounds: cvkg_core::Rect,
        _subviews: &mut [&mut dyn cvkg_core::LayoutView],
        _cache: &mut cvkg_core::LayoutCache,
    ) {
    }
}

/// Encapsulates a single action callback button for modal dialogs.
#[derive(Clone)]
pub struct DialogAction {
    pub label: String,
    pub style: DialogActionStyle,
    pub on_click: std::sync::Arc<dyn Fn() + Send + Sync>,
}

/// Visual styles of dialog actions.
#[derive(Clone)]
pub enum DialogActionStyle {
    Default,
    Destructive,
    Cancel,
}
