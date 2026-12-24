//! The six replicated desktop screens.

use cvkg::components::NavigationSplitView;
use cvkg::core::{Never, Rect, Renderer, Size, SizeProposal, View};
use cvkg::prelude::*;

use crate::ui::*;

fn pi() -> impl View + Clone {
    let sidebar_bg = hex(0x1d1d1c);
    let main_bg = hex(0x1b1b1a);
    let text_main = hex(0xd6d6d1);
    let text_muted = hex(0x8f8f89);
    let divider = hex(0x343432);
    let cyan = hex(0x4ec9f5);

    let nav_row = |label: &'static str, icon_name: &'static str| {
        hstack(14.0)
            .child(icon(icon_name, 20.0, text_main))
            .child(t(label, 17.0, text_main))
    };
    let side_inner = vstack(4.0)
        .child(
            Surface::new(nav_row("New", "add"))
                .padding_xy(16.0, 9.0)
                .radius(8.0)
                .background(hex(0x2a2a28))
                .border(hex(0x3a3a36), 1.0),
        )
        .child(
            Surface::new(nav_row("Search", "search"))
                .padding_xy(16.0, 8.0)
                .radius(8.0),
        )
        .child(
            Surface::new(
                between(8.0)
                    .child(
                        hstack(14.0)
                            .child(icon("inbox", 20.0, text_main))
                            .child(t("Archive", 17.0, text_main)),
                    )
                    .child(icon("chevron-right", 16.0, text_muted)),
            )
            .padding_xy(16.0, 8.0)
            .radius(8.0),
        )
        .child(spacer().flex(1.0))
        .child(Rule::h(divider))
        .child(gap(10.0))
        .child(
            between(6.0).child(pi_mark(28.0)).child(
                hstack(16.0)
                    .child(icon("panel-left", 20.0, text_main))
                    .child(icon("check-square", 20.0, text_main))
                    .child(icon("layers", 20.0, text_main))
                    .child(icon("settings", 20.0, text_main)),
            ),
        );
    let side = side_inner.padding(12.0);
    let sidebar = ScrollView::new(side).scroll_id(0x9001);

    let composer = Surface::new(
        vstack(0.0)
            .child(t("Message Pi...", 20.0, hex(0x8a8a85)))
            .child(spacer().flex(1.0))
            .child(
                between(8.0)
                    .child(icon("add", 18.0, hex(0xb8b8b2)))
                    .child(icon("send", 18.0, hex(0x70706c))),
            ),
    )
    .padding_xy(16.0, 16.0)
    .height(110.0)
    .radius(4.0)
    .background(hex(0x272725))
    .border(hex(0x464642), 1.0);

    let show_me = Surface::new(hstack(8.0).child(pi_mark(18.0)).child(t(
        "Show me around",
        17.0,
        hex(0xcfcfca),
    )))
    .padding_xy(18.0, 9.0)
    .radius(22.0)
    .border(hex(0xb46a4c), 1.5);

    let top = between(8.0)
        .child(spacer())
        .child(t("Nelson", 16.0, cyan))
        .padding(14.0);
    let detail = vstack(0.0)
        .child(top)
        .child(gap(71.0))
        .child(hcenter(0.0).child(pi_mark(66.0)))
        .child(gap(12.0))
        .child(hcenter(0.0).child(t("What do you want to do?", 30.0, hex(0xf0f0ec)).bold()))
        .child(gap(30.0))
        .child(
            hcenter(0.0).child(
                hstack(6.0)
                    .child(t("Work ", 17.0, hex(0xb9b9b3)))
                    .child(t("without a project", 17.0, hex(0xf0f0ec)).bold())
                    .child(icon("chevron-down", 10.0, hex(0xb9b9b3))),
            ),
        )
        .child(gap(21.0))
        .child(
            vstack(0.0)
                .child(composer)
                .child(gap(12.0))
                .child(hstack(16.0).child(t(
                    "Z.ai: GLM Latest (free) (OpenRouter)     medium",
                    16.0,
                    hex(0xc8c8c2),
                )))
                .child(gap(22.0))
                .child(hcenter(0.0).child(show_me))
                .padding_sides(0.0, 112.0, 0.0, 112.0),
        );

    NavigationSplitView::new(sidebar, detail)
        .sidebar_width(390.0)
        .divider_width(1.0)
        .chrome(false)
        .sidebar_background(sidebar_bg)
        .detail_background(main_bg)
        .divider_color(divider)
}

/// Small Pi block logo built from three colored squares.
#[derive(Clone)]
struct PiMark(f32);

impl View for PiMark {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let s = self.0;
        let u = s / 3.0;
        let bx = rect.x + rect.width / 2.0 - s / 2.0;
        let by = rect.y + rect.height / 2.0 - s / 2.0;
        renderer.fill_rect(Rect::new(bx, by, u * 1.6, u * 1.6), hex(0x5b8def));
        renderer.fill_rect(
            Rect::new(bx + u * 1.2, by - u * 0.2, u * 1.4, u * 1.4),
            hex(0xef6b62),
        );
        renderer.fill_rect(
            Rect::new(bx + u * 2.1, by + u * 1.1, u * 0.9, u * 1.5),
            hex(0xf0b44c),
        );
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: self.0,
            height: self.0,
        }
    }
    fn layout(&self) -> Option<&dyn cvkg::core::LayoutView> {
        Some(self)
    }
}

impl cvkg::core::LayoutView for PiMark {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg::core::LayoutView],
        _cache: &mut cvkg::core::LayoutCache,
    ) -> Size {
        Size {
            width: self.0,
            height: self.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg::core::LayoutView],
        _cache: &mut cvkg::core::LayoutCache,
    ) {
    }
}

fn pi_mark(size: f32) -> PiMark {
    PiMark(size)
}

pub struct SceneSpec {
    pub name: &'static str,
    pub width: u32,
    pub height: u32,
    pub render: fn(&mut dyn Renderer, Rect),
}

pub fn build_scenes() -> Vec<SceneSpec> {
    vec![
        SceneSpec {
            name: "pi_desktop",
            width: 1632,
            height: 752,
            render: render_pi,
        },
        SceneSpec {
            name: "claude_desktop",
            width: 1600,
            height: 1060,
            render: render_claude,
        },
        SceneSpec {
            name: "codex_desktop",
            width: 1712,
            height: 992,
            render: render_codex,
        },
        SceneSpec {
            name: "hermes_kanban",
            width: 1528,
            height: 1236,
            render: render_hermes_kanban,
        },
        SceneSpec {
            name: "t3_code",
            width: 1576,
            height: 1108,
            render: render_t3_code,
        },
        SceneSpec {
            name: "hermes_chat",
            width: 2240,
            height: 1236,
            render: render_hermes_chat,
        },
    ]
    .into_iter()
    .chain(crate::cli_scenes::scene_specs())
    .chain(std::iter::once(crate::cvkg_issues::scene_spec()))
    .chain(std::iter::once(crate::agent_components_scene::scene_spec()))
    .chain(std::iter::once(crate::agent_liquid_scene::scene_spec()))
    .collect()
}

fn render_pi(renderer: &mut dyn Renderer, rect: Rect) {
    let view = pi();
    view.render(renderer, rect);
}

// ============================================================================
// Claude desktop — home / pinned chats
// ============================================================================

const CLAUDE_STAR: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><path d="M12 2 L14.1 9.9 L22 12 L14.1 14.1 L12 22 L9.9 14.1 L2 12 L9.9 9.9 Z" fill="#d97757"/></svg>"##;

fn claude() -> impl View + Clone {
    let side_bg = hex(0x1f1e1d);
    let main_bg = hex(0x1b1a19);
    let border = hex(0x2f2d2b);
    let text = hex(0xe9e6e1);
    let muted = hex(0xa29e97);
    let dim = hex(0x77736d);

    let nav_item = |label: &'static str, icon_name: &'static str| {
        hstack(12.0)
            .child(icon(icon_name, 20.0, text))
            .child(t(label, 17.0, text))
            .padding_xy(10.0, 8.0)
    };

    let chat_row = |label: &'static str| {
        hstack(10.0)
            .child(Shape::dot(5.0, dim))
            .child(t(label, 15.5, hex(0xcfccc6)))
            .padding_sides(7.0, 4.0, 7.0, 24.0)
    };

    let search_btn = Surface::new(icon("search", 17.0, muted))
        .padding_xy(9.0, 8.0)
        .radius(8.0)
        .background(hex(0x2c2b29))
        .border(hex(0x403e3b), 1.0);
    let code_btn = Surface::new(icon("code", 17.0, muted))
        .padding_xy(9.0, 8.0)
        .radius(8.0)
        .background(hex(0x2c2b29))
        .border(hex(0x403e3b), 1.0);

    let top_bar = between(8.0)
        .child(
            hstack(10.0)
                .child(icon("panel-left", 19.0, muted))
                .child(icon("sidebar", 17.0, muted))
                .child(icon("chevron-left", 17.0, dim))
                .child(icon("chevron-right", 17.0, dim)),
        )
        .child(hstack(6.0).child(search_btn).child(code_btn));

    let explore = hstack(12.0)
        .child(icon("compass", 20.0, text))
        .child(t("Explore", 17.0, text))
        .child(
            Surface::new(t("Beta", 12.0, muted))
                .padding_xy(7.0, 2.0)
                .radius(6.0)
                .background(hex(0x2e2d2a)),
        )
        .padding_xy(10.0, 8.0);

    let pinned_header = hstack(6.0)
        .child(t("Pinned", 15.0, muted))
        .child(icon("chevron-down", 11.0, muted))
        .padding_sides(18.0, 0.0, 8.0, 10.0);

    let project_row = hstack(10.0)
        .child(icon("folder", 18.0, hex(0xd0cdc7)))
        .child(t("grim", 17.0, hex(0xf0ede8)))
        .padding_sides(10.0, 0.0, 8.0, 10.0);

    let footer = between(8.0)
        .child(
            hstack(10.0)
                .child(
                    Surface::new(hcenter(0.0).child(strong("R", 13.0, hex(0xffffff))))
                        .width(28.0)
                        .height(28.0)
                        .padding(0.0)
                        .radius(14.0)
                        .background(hex(0xc9643f)),
                )
                .child(t("Rex", 16.0, hex(0xdcd9d4)))
                .child(t("· Free", 16.0, muted))
                .child(icon("chevron-down", 11.0, muted)),
        )
        .child(icon("panel-right", 17.0, muted))
        .padding_xy(10.0, 14.0);

    let mut side_inner = vstack(2.0)
        .child(top_bar)
        .child(gap(14.0))
        .child(
            Surface::new(
                hstack(12.0)
                    .child(icon("add", 20.0, text))
                    .child(t("New", 18.0, text)),
            )
            .padding_xy(14.0, 12.0)
            .radius(10.0)
            .background(hex(0x393734))
            .border(hex(0x4a4743), 1.0),
        )
        .child(gap(14.0))
        .child(nav_item("Search", "search"))
        .child(nav_item("Projects", "folder"))
        .child(nav_item("Your library", "book"))
        .child(explore)
        .child(nav_item("Plugins", "puzzle"))
        .child(gap(16.0))
        .child(pinned_header)
        .child(project_row);
    for title in [
        "Transferring Sepia concepts i...",
        "Inkling 2 mini MoE routing slo...",
        "Grim file format update plan",
        "Grim project plan review",
        "Mtp and decode performance",
        "Feasibility question",
        "Regression test before recovery",
        "Improving WhiteCrow model...",
        "Qwen 27B GGUF setup and Occ...",
    ] {
        side_inner = side_inner.child(chat_row(title));
    }
    side_inner = side_inner
        .child(
            between(8.0)
                .child(
                    hstack(8.0)
                        .child(icon("chevron-right", 13.0, muted))
                        .child(strong("Chats", 16.0, text)),
                )
                .child(icon("filter", 17.0, muted))
                .padding_xy(10.0, 10.0),
        )
        .child(spacer().flex(1.0))
        .child(Rule::h(hex(0x353330)))
        .child(footer);
    let sidebar = ScrollView::new(side_inner.padding_sides(6.0, 8.0, 6.0, 8.0)).scroll_id(0x9101);

    let promo = Surface::new(
        hstack(6.0)
            .child(t("10% off your first month of Pro", 15.5, muted))
            .child(t("·", 15.5, dim))
            .child(t("See offer", 15.5, hex(0x7aa7ff))),
    )
    .padding_xy(16.0, 8.0)
    .radius(10.0)
    .background(hex(0x242321));

    let hero = hcenter(10.0)
        .child(SvgMark::new(48.0, 48.0, CLAUDE_STAR))
        .child(
            Text::new("It's a late-night jam session.")
                .family("Noto Serif")
                .font_size(42.0)
                .color(hex(0xf4f2ee))
                .wrap(false),
        );

    let composer = Surface::new(
        vstack(26.0)
            .child(t("How can I help you today?", 20.0, hex(0xa9a59e)))
            .child(
                between(8.0).child(icon("add", 20.0, hex(0xd0cdc7))).child(
                    hstack(12.0)
                        .child(t("Sonnet 5.6", 16.0, hex(0xdedbd5)))
                        .child(t("Medium", 16.0, hex(0x9a968f)))
                        .child(icon("mic", 18.0, hex(0xdedbd5)))
                        .child(icon("zap", 18.0, hex(0xdedbd5))),
                ),
            ),
    )
    .padding_xy(22.0, 18.0)
    .radius(18.0)
    .background(hex(0x2d2c2a))
    .border(hex(0x474541), 1.0);

    let chip = |label: &'static str, icon_name: &'static str| {
        Surface::new(
            hstack(7.0)
                .child(icon(icon_name, 16.0, hex(0xd8d4ef)))
                .child(t(label, 15.5, hex(0xe6e3de))),
        )
        .padding_xy(12.0, 8.0)
        .radius(10.0)
        .background(hex(0x2b2a28))
        .border(hex(0x3d3b38), 1.0)
    };

    let chips = hcenter(7.0)
        .child(chip("Write", "edit"))
        .child(chip("Learn", "graduation"))
        .child(chip("Code", "code"))
        .child(chip("Life stuff", "coffee"))
        .child(chip("Claude's choice", "sparkles"));

    let detail = vstack(0.0)
        .child(gap(96.0))
        .child(hcenter(0.0).child(promo))
        .child(gap(238.0))
        .child(hero)
        .child(gap(34.0))
        .child(composer)
        .child(gap(58.0))
        .child(chips)
        .padding_sides(0.0, 222.0, 0.0, 222.0);

    NavigationSplitView::new(sidebar, detail)
        .sidebar_width(352.0)
        .divider_width(1.0)
        .chrome(false)
        .sidebar_background(side_bg)
        .detail_background(main_bg)
        .divider_color(border)
}

fn render_claude(renderer: &mut dyn Renderer, rect: Rect) {
    claude().render(renderer, rect);
}

// ============================================================================
// Codex desktop — launcher with project conversation list
// ============================================================================

const CODEX_MARK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><path d="M6.5 21 C7.2 13.5 8.6 5.5 12 5.5 C15.4 5.5 16.8 13.5 17.5 21" fill="none" stroke="#3b3b3b" stroke-width="3.2" stroke-linecap="round"/><path d="M9.5 21 C9.8 16.5 10.6 12.5 12 12.5 C13.4 12.5 14.2 16.5 14.5 21" fill="none" stroke="#2a2a2a" stroke-width="2.2" stroke-linecap="round"/></svg>"##;

fn codex() -> impl View + Clone {
    let side_bg = hex(0x111111);
    let main_bg = hex(0x0d0d0d);
    let panel_bg = hex(0x181818);
    let border = hex(0x2e2e2e);
    let muted = hex(0x8b8b88);
    let dim = hex(0x646461);

    let conv_row = |title: &'static str, age: &'static str| {
        hstack(8.0)
            .child(ellipsize(title, 15.5, hex(0xd6d6d3)).flex(1.0))
            .child(t(age, 13.0, dim))
            .padding_sides(6.0, 10.0, 6.0, 34.0)
    };
    let folder_row = |label: &'static str| {
        hstack(10.0)
            .child(icon("folder", 16.0, muted))
            .child(t(label, 15.5, hex(0xc9c9c5)))
            .padding_sides(7.0, 10.0, 7.0, 14.0)
    };
    let nav_item = |label: &'static str, icon_name: &'static str| {
        hstack(10.0)
            .child(icon(icon_name, 17.0, muted))
            .child(t(label, 15.0, hex(0xdededb)))
            .padding_sides(6.0, 10.0, 6.0, 12.0)
    };

    let top_icons = hstack(12.0)
        .child(SvgMark::new(20.0, 20.0, CODEX_MARK))
        .child(icon("chevron-down", 11.0, dim))
        .child(icon("panel-left", 17.0, muted))
        .child(icon("chevron-left", 15.0, muted))
        .child(icon("chevron-right", 15.0, dim))
        .child(icon("search", 16.0, muted))
        .padding_sides(6.0, 10.0, 6.0, 12.0);

    let mut side_inner = vstack(0.0)
        .child(gap(4.0))
        .child(top_icons)
        .child(gap(6.0))
        .child(
            Surface::new(hstack(8.0).child(icon("add", 16.0, hex(0xdcdcd8))).child(t(
                "New Conversation",
                15.0,
                hex(0xe4e4e1),
            )))
            .padding_xy(14.0, 9.0)
            .radius(8.0)
            .background(hex(0x1a1a1a))
            .border(hex(0x303030), 1.0)
            .on_click(|| {}),
        )
        .child(gap(8.0))
        .child(nav_item("Automations", "clock"))
        .child(nav_item("Plugins", "puzzle"))
        .child(gap(22.0))
        .child(
            between(6.0)
                .child(t("Projects", 13.0, muted))
                .child(icon("filter", 14.0, muted))
                .padding_xy(14.0, 6.0),
        )
        .child(folder_row("grim · This computer"));
    for (title, age) in [
        ("Git Pull Command Help", "5d"),
        ("Transformer Model Archi...", "4mo"),
        ("Grim-NN CUDA Backend...", "4mo"),
        ("Modernize Grim-CLI Cha...", "4mo"),
        ("Improving Grim-CLI TUI ...", "4mo"),
        ("Grim Versus vLLM And S...", "4mo"),
    ] {
        side_inner = side_inner.child(conv_row(title, age));
    }
    side_inner = side_inner
        .child(t("Show 60 More", 14.0, muted).padding_sides(5.0, 10.0, 6.0, 34.0))
        .child(folder_row("cvkg · This computer"))
        .child(folder_row("pillage · This computer"))
        .child(folder_row("mimirswell · This computer"))
        .child(folder_row("ulf · This computer"))
        .child(
            hstack(10.0)
                .child(icon("stop", 15.0, muted))
                .child(t("syd-beasty-zero-zone · Offline", 15.5, muted))
                .padding_sides(7.0, 10.0, 2.0, 14.0),
        )
        .child(
            t("Its projects appear when it recon...", 13.5, dim)
                .padding_sides(0.0, 10.0, 8.0, 34.0),
        )
        .child(spacer().flex(1.0))
        .child(
            hstack(10.0)
                .child(icon("settings", 16.0, muted))
                .child(t("Settings", 15.0, hex(0xdededb)))
                .padding_sides(8.0, 10.0, 10.0, 14.0),
        );
    let sidebar = ScrollView::new(side_inner.padding_xy(8.0, 0.0)).scroll_id(0x9201);

    let win_controls = hstack(14.0)
        .child(icon("more", 15.0, muted))
        .child(icon("panel-right", 16.0, muted))
        .child(icon("remove", 16.0, muted))
        .child(icon("stop", 14.0, muted))
        .child(icon("close", 16.0, muted))
        .padding_sides(10.0, 18.0, 0.0, 0.0);

    let logo = hcenter(0.0).child(SvgMark::new(108.0, 108.0, CODEX_MARK));
    let heading = hcenter(0.0).child(t(
        "Welcome back, Nelson. Where should we pick up?",
        27.0,
        hex(0xeeeeec),
    ));

    let model_row = hstack(10.0)
        .child(
            hstack(6.0)
                .child(icon("panel-left", 15.0, muted))
                .child(t("This computer", 14.5, hex(0xd2d2ce)))
                .child(icon("chevron-down", 10.0, dim)),
        )
        .child(
            hstack(6.0)
                .child(icon("folder", 15.0, muted))
                .child(t("grim", 14.5, hex(0xd2d2ce)))
                .child(icon("chevron-down", 10.0, dim)),
        )
        .child(
            hstack(6.0)
                .child(icon("layers", 15.0, muted))
                .child(t("main", 14.5, hex(0xd2d2ce)))
                .child(icon("chevron-down", 10.0, dim)),
        );

    let composer = Surface::new(
        vstack(18.0)
            .child(model_row)
            .child(t(
                "Ask anything, @ to mention, / for actions",
                17.0,
                hex(0x8e8e8a),
            ))
            .child(
                between(8.0)
                    .child(
                        hstack(10.0)
                            .child(icon("add", 17.0, hex(0xd8d8d4)))
                            .child(icon("sparkles", 17.0, hex(0xe07a56))),
                    )
                    .child(
                        hstack(14.0)
                            .child(
                                hstack(6.0)
                                    .child(icon("shield", 14.0, muted))
                                    .child(t("Request Review", 14.0, hex(0xcfcfcb)))
                                    .child(icon("chevron-down", 9.0, dim)),
                            )
                            .child(icon("mic", 16.0, hex(0xd8d8d4)))
                            .child(
                                Surface::new(icon("send", 15.0, hex(0x111111)))
                                    .padding_xy(9.0, 8.0)
                                    .radius(16.0)
                                    .background(hex(0xf2f2ef)),
                            ),
                    ),
            ),
    )
    .width(940.0)
    .padding_xy(20.0, 16.0)
    .radius(20.0)
    .background(panel_bg)
    .border(hex(0x363636), 1.0);

    let detail = vstack(0.0)
        .child(win_controls)
        .child(gap(92.0))
        .child(logo)
        .child(gap(44.0))
        .child(heading)
        .child(spacer().flex(1.0))
        .child(hcenter(0.0).child(composer))
        .child(gap(26.0));

    NavigationSplitView::new(sidebar, detail)
        .sidebar_width(332.0)
        .divider_width(1.0)
        .chrome(false)
        .sidebar_background(side_bg)
        .detail_background(main_bg)
        .divider_color(border)
}

fn render_codex(renderer: &mut dyn Renderer, rect: Rect) {
    codex().render(renderer, rect);
}

// ============================================================================
// Hermes Agent — Kanban empty state
// ============================================================================

const HERMES_GLYPH: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><path d="M6 18 C7 13 10 8.5 15 6.5 C13.5 10 11 13 7.5 15 M12 18 C13.5 14.5 16 12 20 11 C18 14.5 15 17 12 18" fill="#ffffff"/></svg>"##;

#[derive(Clone)]
struct HermesLogo(f32);

impl View for HermesLogo {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let r = Rect {
            x: rect.x,
            y: rect.y,
            width: self.0,
            height: self.0,
        };
        renderer.fill_rounded_rect(r, self.0 * 0.22, hex(0x4f5bd5));
        renderer.fill_rounded_rect(
            Rect {
                x: r.x + self.0 * 0.35,
                y: r.y + self.0 * 0.55,
                width: self.0 * 0.45,
                height: self.0 * 0.45,
            },
            self.0 * 0.2,
            hex(0x6d5cf0),
        );
        renderer.draw_svg_with_offset(HERMES_GLYPH, r, 0.0);
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: self.0,
            height: self.0,
        }
    }
    fn layout(&self) -> Option<&dyn cvkg::core::LayoutView> {
        Some(self)
    }
}

impl cvkg::core::LayoutView for HermesLogo {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg::core::LayoutView],
        _cache: &mut cvkg::core::LayoutCache,
    ) -> Size {
        Size {
            width: self.0,
            height: self.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg::core::LayoutView],
        _cache: &mut cvkg::core::LayoutCache,
    ) {
    }
}

fn hermes_sidebar(active: &'static str) -> impl View + Clone {
    let text = hex(0xd5d3e2);
    let muted = hex(0x9b98ad);
    let bg_active = hex(0x2a2935);
    let nav_item = move |label: &'static str, icon_name: &'static str, is_active: bool| {
        let fg = if is_active { hex(0xffffff) } else { text };
        Surface::new(
            hstack(12.0)
                .child(icon(icon_name, 18.0, fg))
                .child(t(label, 15.0, fg)),
        )
        .padding_xy(10.0, 9.0)
        .radius(8.0)
        .let_bg(is_active.then_some(bg_active))
    };

    let stack = vstack(2.0)
        .child(
            between(8.0)
                .child(hstack(10.0).child(HermesLogo(42.0)).child(strong(
                    "Hermes Agent",
                    17.0,
                    hex(0xffffff),
                )))
                .child(icon("search", 17.0, muted))
                .padding_sides(8.0, 8.0, 22.0, 10.0),
        )
        .child(nav_item("Chats", "chat", active == "Chats"))
        .child(nav_item("Agents", "bot", active == "Agents"))
        .child(nav_item("Connections", "globe", active == "Connections"))
        .child(nav_item("Hermes Market", "plug", active == "Hermes Market"))
        .child(nav_item("Library", "book", active == "Library"))
        .child(nav_item("Routines", "clock", active == "Routines"))
        .child(nav_item("Inbox", "inbox", active == "Inbox"))
        .child(gap(12.0))
        .child(Rule::h(hex(0x2a2935)).padding_sides(10.0, 0.0, 4.0, 0.0))
        .child(gap(6.0))
        .child(nav_item("Memory", "chip", active == "Memory"))
        .child(nav_item("Security", "shield", active == "Security"))
        .child(nav_item("Proofs", "file", active == "Proofs"))
        .child(nav_item("Kanban", "kanban", active == "Kanban"))
        .child(spacer().flex(1.0))
        .child(
            hstack(10.0)
                .child(icon("bell", 17.0, text))
                .child(t("Notifications", 15.0, text))
                .child(spacer().flex(1.0))
                .child(
                    Surface::new(t("2", 13.0, hex(0xdfe3ff)))
                        .padding_xy(7.0, 2.0)
                        .radius(10.0)
                        .background(hex(0x2a2935)),
                )
                .padding_xy(10.0, 9.0),
        )
        .child(
            hstack(10.0)
                .child(icon("settings", 17.0, text))
                .child(t("Settings", 15.0, text))
                .padding_xy(10.0, 9.0),
        );
    ScrollView::new(stack.padding_xy(10.0, 14.0)).scroll_id(0x9301)
}

trait PanelBgExt {
    fn let_bg(self, bg: Option<[f32; 4]>) -> Self;
}

impl<V: View + Clone + 'static> PanelBgExt for Surface<V> {
    fn let_bg(mut self, bg: Option<[f32; 4]>) -> Self {
        if let Some(c) = bg {
            self = self.background(c);
        }
        self
    }
}

fn hermes_kanban() -> impl View + Clone {
    let sidebar_bg = hex(0x0f0e13);
    let main_bg = hex(0x17161c);
    let border = hex(0x2c2b38);

    NavigationSplitView::new(hermes_sidebar("Kanban"), hermes_kanban_detail())
        .sidebar_width(232.0)
        .divider_width(1.0)
        .chrome(false)
        .sidebar_background(sidebar_bg)
        .detail_background(main_bg)
        .divider_color(border)
}

fn hermes_kanban_detail() -> impl View + Clone {
    let border = hex(0x2c2b38);
    let muted = hex(0x9c9ab0);
    let dim = hex(0x6e6c82);

    let topbar = between(8.0)
        .child(
            hstack(10.0)
                .child(icon("grid", 16.0, muted))
                .child(t("Board Default", 15.0, hex(0xd7d5e2)))
                .child(
                    Surface::new(t("0", 12.0, muted))
                        .padding_xy(6.0, 1.0)
                        .radius(8.0)
                        .background(hex(0x22212c)),
                )
                .child(icon("chevron-down", 10.0, dim)),
        )
        .child(
            hstack(14.0)
                .child(icon("remove", 15.0, muted))
                .child(icon("stop", 12.0, muted))
                .child(icon("close", 15.0, muted)),
        )
        .padding_sides(12.0, 18.0, 10.0, 18.0);

    let header = between(10.0)
        .child(
            hstack(12.0)
                .child(strong("Kanban", 24.0, hex(0xf0eef8)))
                .child(
                    Surface::new(t("0", 12.5, muted))
                        .padding_xy(7.0, 2.0)
                        .radius(10.0)
                        .background(hex(0x252432)),
                )
                .child(icon("filter", 17.0, muted))
                .child(
                    Surface::new(hstack(8.0).child(icon("search", 15.0, dim)).child(t(
                        "Filter cards...",
                        14.5,
                        dim,
                    )))
                    .width(250.0)
                    .padding_xy(10.0, 7.0)
                    .radius(8.0)
                    .background(hex(0x1d1c25))
                    .border(hex(0x2a2935), 1.0),
                ),
        )
        .child(
            hstack(12.0).child(icon("user", 18.0, muted)).child(
                Surface::new(hstack(7.0).child(icon("add", 15.0, hex(0xffffff))).child(t(
                    "New task",
                    14.5,
                    hex(0xffffff),
                )))
                .padding_xy(14.0, 9.0)
                .radius(8.0)
                .background(hex(0x5b5bd6))
                .on_click(|| {}),
            ),
        )
        .padding_sides(2.0, 22.0, 14.0, 22.0);

    let callout = Surface::new(
        vstack(10.0)
            .child(para(
                "You don't run the cards — agents do. Put a card in Ready with an assignee and an agent picks it up within a minute. No assignee, no run. Triage: an agent rewrites the idea into a proper task first. Todo: waiting on other cards. Scheduled: waiting on a timer. Running and Review: the agents' lanes, hands off. Blocked: it's waiting on you. Results come back on the card.",
                14.5,
                hex(0xd4d2e0),
            ))
            .child(t("Got it", 13.5, hex(0xa6a3bd))),
    )
    .padding_xy(18.0, 14.0)
    .radius(8.0)
    .background(hex(0x1c1b25))
    .border(hex(0x302f40), 1.0);

    let empty = hcenter(0.0).child(
        vcenter(14.0)
            .child(icon("list", 30.0, hex(0x7d7b92)))
            .child(t("No tasks on this board", 16.0, muted))
            .child(
                Surface::new(hstack(8.0).child(icon("add", 14.0, hex(0xe6e4f0))).child(t(
                    "New task",
                    14.5,
                    hex(0xe6e4f0),
                )))
                .padding_xy(14.0, 8.0)
                .radius(8.0)
                .background(hex(0x201f29))
                .border(hex(0x3a384d), 1.0),
            ),
    );

    let status = between(8.0)
        .child(spacer())
        .child(
            hstack(16.0)
                .child(hstack(6.0).child(icon("folder", 14.0, muted)).child(t(
                    "nelson",
                    13.5,
                    hex(0xcfcddb),
                )))
                .child(
                    hstack(6.0)
                        .child(icon("snowflake", 14.0, hex(0x8fb4e8)))
                        .child(t("Cache cold", 13.5, hex(0xcfcddb))),
                )
                .child(hstack(6.0).child(icon("shield", 14.0, muted)).child(t(
                    "Smart",
                    13.5,
                    hex(0xcfcddb),
                )))
                .child(t("# v0.23.5", 13.5, hex(0xbfbdd0)))
                .child(icon("panel-right", 15.0, muted)),
        )
        .padding_sides(8.0, 18.0, 8.0, 18.0);

    vstack(0.0)
        .child(topbar)
        .child(Rule::h(border))
        .child(header)
        .child(callout.padding_sides(0.0, 24.0, 0.0, 24.0))
        .child(spacer().flex(1.0))
        .child(empty)
        .child(spacer().flex(1.0))
        .child(Rule::h(border))
        .child(status)
}

fn render_hermes_kanban(renderer: &mut dyn Renderer, rect: Rect) {
    hermes_kanban().render(renderer, rect);
}

// ============================================================================
// T3 Code — thread with status snapshot card and activity log
// ============================================================================

fn code_pill(text: impl Into<String>) -> Surface<Text> {
    Surface::new(mono(text, 13.0, hex(0xd6d6d6)))
        .padding_xy(7.0, 3.0)
        .radius(6.0)
        .background(hex(0x2b2b2b))
}

fn t3_dot(label: &'static str, bg: [f32; 4], fg: [f32; 4]) -> Surface<HStack> {
    // Colored project avatar: a true circle with the label centered on both
    // axes (horizontal distribution Center, vertical alignment Center).
    Surface::new(hcenter(0.0).child(strong(label, 10.0, fg)))
        .width(18.0)
        .height(18.0)
        .padding(0.0)
        .radius(9.0)
        .background(bg)
}

fn t3_mission(
    badge: Surface<HStack>,
    name: &'static str,
    title: &'static str,
    meta_right: &'static str,
    pin: bool,
) -> impl View + Clone {
    let text = hex(0xe4e4e4);
    let muted = hex(0x8c8c8c);
    vstack(3.0)
        .child(
            between(8.0)
                .child(hstack(8.0).child(badge).child(t(name, 14.0, hex(0xd0d0d0))))
                .child(t(meta_right, 13.0, muted)),
        )
        .child(t(title, 15.5, text))
        .child(
            between(6.0)
                .child(hstack(6.0).child(icon("monitor", 13.0, muted)).child(t(
                    "syd-beast2",
                    13.0,
                    muted,
                )))
                .child(if pin {
                    icon("book", 14.0, hex(0x7a7a7a))
                } else {
                    icon("book", 14.0, hex(0x303030))
                }),
        )
        .padding_sides(6.0, 10.0, 8.0, 10.0)
}

fn t3_code() -> impl View + Clone {
    let side_bg = hex(0x151515);
    let main_bg = hex(0x111111);
    let border = hex(0x292929);
    let text = hex(0xe6e6e6);
    let muted = hex(0x909090);
    let dim = hex(0x646464);

    let top = hstack(10.0)
        .child(icon("panel-left", 17.0, muted))
        .child(gi_strong("T3 Code", 15.0, text))
        .child(spacer())
        .child(icon("chevron-left", 14.0, muted))
        .child(icon("chevron-right", 14.0, dim))
        .padding_sides(10.0, 10.0, 6.0, 14.0);

    let search_row = between(8.0)
        .child(
            hstack(10.0)
                .child(icon("search", 16.0, muted))
                .child(gi("Search", 15.0, muted)),
        )
        .child(
            hstack(12.0)
                .child(icon("filter", 15.0, muted))
                .child(icon("edit", 15.0, muted)),
        )
        .padding_sides(8.0, 10.0, 8.0, 14.0);

    let side_inner = vstack(0.0)
        .child(top)
        .child(search_row)
        .child(gap(8.0))
        .child(t3_mission(
            t3_dot("cg", hex(0x1e6b3c), hex(0xffffff)),
            "cvkg",
            "Remaining work P0 — scaffold...",
            "Done",
            true,
        ))
        .child(t3_mission(
            t3_dot("R", hex(0xc9971b), hex(0x1b1503)),
            "Ruck",
            "framing, the current project is f...",
            "8m",
            true,
        ))
        .child(spacer().flex(1.0))
        .child(
            between(8.0)
                .child(gi_strong("Working", 14.0, hex(0xd8d8d8)))
                .child(hstack(6.0).child(gi("1", 13.0, muted)).child(icon(
                    "chevron-down",
                    11.0,
                    muted,
                )))
                .padding_sides(6.0, 10.0, 6.0, 10.0),
        )
        .child(
            Surface::new(
                vstack(4.0)
                    .child(
                        hstack(8.0)
                            .child(t3_dot("R", hex(0xc9971b), hex(0x1b1503)))
                            .child(gi("Ruck", 13.0, muted))
                            .child(spacer())
                            .child(
                                hstack(5.0)
                                    .child(icon("circle", 11.0, hex(0x5b8def)))
                                    .child(gi("Working 7m", 12.0, hex(0x5b8def))),
                            ),
                    )
                    .child(gi_strong("Implementation status and gaps", 15.0, text))
                    .child(
                        between(6.0)
                            .child(gi("syd-beast2", 12.5, muted))
                            .child(icon("book", 13.0, hex(0x707070))),
                    ),
            )
            .padding_xy(12.0, 10.0)
            .radius(10.0)
            .background(hex(0x242428))
            .border(hex(0x3a3a40), 1.0),
        )
        .child(gap(8.0))
        .child(
            between(8.0)
                .child(gi_strong("Settled", 14.0, hex(0xd8d8d8)))
                .child(hstack(6.0).child(gi("3", 13.0, muted)).child(icon(
                    "chevron-right",
                    11.0,
                    muted,
                )))
                .padding_sides(6.0, 10.0, 8.0, 10.0),
        )
        .child(Rule::h(hex(0x262626)))
        .child(
            between(10.0)
                .child(
                    hstack(17.0)
                        .child(icon("settings", 16.0, muted))
                        .child(icon("edit", 16.0, muted))
                        .child(icon("circle", 16.0, muted))
                        .child(icon("layers", 16.0, muted)),
                )
                .child(icon("send", 16.0, text))
                .padding_xy(14.0, 10.0),
        );
    let sidebar = ScrollView::new(side_inner.padding_xy(6.0, 0.0)).scroll_id(0x9401);

    let header = between(8.0)
        .child(
            hstack(8.0)
                .child(t3_dot("R", hex(0xc9971b), hex(0x1b1503)))
                .child(t("Ruck", 15.0, text))
                .child(t("/", 15.0, dim))
                .child(strong("Implementation status and gaps", 15.0, text)),
        )
        .child(
            hstack(14.0)
                .child(icon("sidebar", 17.0, muted))
                .child(icon("panel-right", 17.0, muted))
                .child(icon("grid", 17.0, muted))
                .child(icon("chevron-down", 14.0, muted))
                .child(icon("circle", 17.0, muted))
                .child(icon("close", 17.0, muted)),
        )
        .padding_sides(10.0, 18.0, 10.0, 18.0);

    let bullet = |content: HStack| -> HStack {
        hstack(8.0)
            .child(Shape::dot(4.0, hex(0xb0b0b0)))
            .child(content)
    };

    let snapshot = Surface::new(
        vstack(14.0)
            .child(strong("Status snapshot", 25.0, hex(0xf2f2f2)))
            .child(bullet(
                hstack(5.0)
                    .child(t("Repo:", 15.5, hex(0xd8d8d8)))
                    .child(code_pill("/D/project/Ruck")),
            ))
            .child(bullet(
                hstack(5.0)
                    .child(t("Branch:", 15.5, hex(0xd8d8d8)))
                    .child(code_pill("main"))
                    .child(t(", synced with", 15.5, hex(0xbdbdbd)))
                    .child(code_pill("origin/main")),
            ))
            .child(bullet(
                hstack(5.0)
                    .child(t("Latest commit:", 15.5, hex(0xd8d8d8)))
                    .child(code_pill("86055b3"))
                    .child(t("—", 15.5, hex(0xbdbdbd)))
                    .child(code_pill("feat: render confined text excerpts in preview")),
            ))
            .child(bullet(
                hstack(5.0)
                    .child(t("Working tree:", 15.5, hex(0xd8d8d8)))
                    .child(code_pill("clean")),
            ))
            .child(bullet(
                hstack(5.0)
                    .child(t("Workspace version:", 15.5, hex(0xd8d8d8)))
                    .child(code_pill("0.0.3"))
                    .child(t("(no further version bumps)", 15.5, hex(0xbdbdbd))),
            ))
            .child(gap(2.0))
            .child(
                between(0.0)
                    .child(spacer())
                    .child(t("Show full message", 14.5, muted)),
            ),
    )
    .padding_xy(24.0, 20.0)
    .radius(16.0)
    .background(hex(0x1e1e1e))
    .border(hex(0x303030), 1.0);

    let cmd_row = |cmd: &'static str| {
        hstack(8.0)
            .child(icon("terminal", 13.0, muted))
            .child(ellipsize(cmd, 13.5, hex(0x9e9e9e)).monospace().flex(1.0))
            .padding_sides(4.0, 8.0, 4.0, 42.0)
    };
    let thought_row = |thought: &'static str| {
        hstack(8.0)
            .child(icon("sparkles", 13.0, muted))
            .child(ellipsize(thought, 14.5, hex(0xa9a9a9)).flex(1.0))
            .padding_sides(4.0, 8.0, 4.0, 42.0)
    };

    let activity = vstack(6.0)
        .child(
            hstack(8.0)
                .child(icon("terminal", 14.0, muted))
                .child(t("Running grep", 15.0, hex(0xc6c6c6)))
                .padding_sides(4.0, 8.0, 6.0, 22.0),
        )
        .child(cmd_row(
            "grep -n '^name = \"png\"\\|^name = \"image\"' Cargo.lock | head; grep -n \"png = \\|i...",
        ))
        .child(thought_row(
            "Could add image = { version = \"0.25\", default-features = false, features = [\"png\"] } as dependenc...",
        ))
        .child(cmd_row(
            "sed -n '2290,2310p' Cargo.lock; sed -n '3704,3730p' Cargo.lock",
        ))
        .child(thought_row(
            "Actually using png crate 0.18 directly maybe lighter. But we can also avoid decoding by comparin...",
        ))
        .child(cmd_row(
            "grep -n \"fn \" /D/rex/projects/cvkg/cvkg-core/src/renderer/mod.rs | head -120; sed -n '1,80p' /D/r...",
        ))
        .child(thought_row(
            "Could add a tiny wrapper delegating all methods via a macro, but there are many required metho...",
        ))
        .child(cmd_row(
            "grep -rn \"fn elapsed_time\" /D/rex/projects/cvkg | head -30; grep -rn \"impl Renderer for\" /D/rex/pr...",
        ))
        .child(thought_row(
            "The grep recursively over huge target directory maybe slow. We'll continue with tolerance approa...",
        ))
        .child(cmd_row(
            "grep -rn \"pub trait Renderer\" /D/rex/projects/cvkg/cvkg-core/src | head; grep -rn \"fn \" /D/rex/proj...",
        ))
        .child(thought_row("Open main Renderer trait location."));

    let composer = Surface::new(
        vstack(30.0)
            .child(t(
                "Ask anything. @ files, $ skills, / commands",
                16.0,
                hex(0x8f8f8f),
            ))
            .child(
                between(8.0).child(icon("paperclip", 16.0, muted)).child(
                    hstack(10.0)
                        .child(icon("monitor", 14.0, muted))
                        .child(strong("DeepSeek V4.1 Flash 1214", 14.5, hex(0xe4e4e4)))
                        .child(t("Low", 13.0, muted))
                        .child(icon("mic", 16.0, hex(0xd8d8d8)))
                        .child(
                            Surface::new(Shape::new(9.0, 9.0, 1.5, hex(0xffffff)))
                                .padding_xy(8.0, 8.0)
                                .radius(16.0)
                                .background(hex(0xe5484d)),
                        ),
                ),
            ),
    )
    .padding_xy(18.0, 16.0)
    .radius(16.0)
    .background(hex(0x1d1d1d))
    .border(hex(0x343434), 1.0);

    let content = vstack(0.0)
        .child(gap(32.0))
        .child(snapshot)
        .child(gap(24.0))
        .child(t("Working for 7m 47s", 14.5, muted))
        .child(gap(10.0))
        .child(Rule::h(hex(0x252525)))
        .child(gap(4.0))
        .child(activity)
        .child(spacer().flex(1.0))
        .child(composer)
        .child(gap(20.0))
        .padding_sides(0.0, 174.0, 0.0, 174.0)
        .flex(1.0);

    let detail = vstack(0.0)
        .child(header)
        .child(Rule::h(hex(0x242424)))
        .child(content);

    NavigationSplitView::new(sidebar, detail)
        .sidebar_width(328.0)
        .divider_width(1.0)
        .chrome(false)
        .sidebar_background(side_bg)
        .detail_background(main_bg)
        .divider_color(border)
}

fn render_t3_code(renderer: &mut dyn Renderer, rect: Rect) {
    t3_code().render(renderer, rect);
}

// ============================================================================
// Hermes Agent — chat workspace with Chats list, thread and Overview rail
// ============================================================================

#[derive(Clone)]
struct HermesCircle(f32);

impl View for HermesCircle {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let s = self.0;
        let r = Rect {
            x: rect.x,
            y: rect.y,
            width: s,
            height: s,
        };
        renderer.fill_ellipse(r, hex(0x4650d8));
        renderer.fill_ellipse(
            Rect {
                x: rect.x + s * 0.16,
                y: rect.y + s * 0.08,
                width: s * 0.68,
                height: s * 0.68,
            },
            hex(0x6d62ee),
        );
        renderer.draw_svg_with_offset(HERMES_GLYPH, r, 0.0);
    }
    fn intrinsic_size(&self, _renderer: &mut dyn Renderer, _proposal: SizeProposal) -> Size {
        Size {
            width: self.0,
            height: self.0,
        }
    }
    fn layout(&self) -> Option<&dyn cvkg::core::LayoutView> {
        Some(self)
    }
}

impl cvkg::core::LayoutView for HermesCircle {
    fn size_that_fits(
        &self,
        _proposal: SizeProposal,
        _subviews: &[&dyn cvkg::core::LayoutView],
        _cache: &mut cvkg::core::LayoutCache,
    ) -> Size {
        Size {
            width: self.0,
            height: self.0,
        }
    }
    fn place_subviews(
        &self,
        _bounds: Rect,
        _subviews: &mut [&mut dyn cvkg::core::LayoutView],
        _cache: &mut cvkg::core::LayoutCache,
    ) {
    }
}

const CHAT_NAV_W: f32 = 212.0;
const CHAT_LIST_W: f32 = 500.0;
const CHAT_RAIL_W: f32 = 540.0;

fn hermes_chat_nav() -> impl View + Clone {
    let text = hex(0xd5d3e2);
    let muted = hex(0x9b98ad);
    let nav_item = |label: &'static str, icon_name: &'static str, active: bool| {
        let fg = if active { hex(0xffffff) } else { text };
        let mut p = Surface::new(
            hstack(12.0)
                .child(icon(icon_name, 17.0, fg))
                .child(t(label, 14.5, fg)),
        )
        .padding_xy(9.0, 8.0)
        .radius(8.0);
        if active {
            p = p.background(hex(0x2a2935));
        }
        p
    };
    vstack(2.0)
        .child(
            between(4.0)
                .child(hstack(8.0).child(HermesLogo(34.0)).child(strong(
                    "Hermes Agent",
                    15.0,
                    hex(0xffffff),
                )))
                .child(icon("search", 15.0, muted))
                .padding_sides(6.0, 10.0, 18.0, 8.0),
        )
        .child(nav_item("Chats", "chat", true))
        .child(nav_item("Agents", "bot", false))
        .child(nav_item("Connections", "globe", false))
        .child(nav_item("Hermes Market", "plug", false))
        .child(nav_item("Library", "book", false))
        .child(nav_item("Routines", "clock", false))
        .child(nav_item("Inbox", "inbox", false))
        .child(gap(10.0))
        .child(Rule::h(hex(0x2a2935)).padding_sides(8.0, 4.0, 4.0, 4.0))
        .child(gap(4.0))
        .child(nav_item("Memory", "chip", false))
        .child(nav_item("Security", "shield", false))
        .child(nav_item("Proofs", "file", false))
        .child(nav_item("Kanban", "kanban", false))
        .child(spacer().flex(1.0))
        .child(
            hstack(8.0)
                .child(icon("bell", 16.0, text))
                .child(t("Notifications", 14.5, text))
                .child(spacer().flex(1.0))
                .child(
                    Surface::new(t("2", 12.0, hex(0xdfe3ff)))
                        .padding_xy(6.0, 1.0)
                        .radius(9.0)
                        .background(hex(0x2a2935)),
                )
                .padding_xy(9.0, 8.0),
        )
        .child(
            hstack(8.0)
                .child(icon("settings", 16.0, text))
                .child(t("Settings", 14.5, text))
                .padding_xy(9.0, 8.0),
        )
        .padding_sides(10.0, 8.0, 8.0, 8.0)
}

fn hermes_chat_list() -> impl View + Clone {
    let text = hex(0xe2e0ee);
    let muted = hex(0x9895ab);
    let dim = hex(0x6f6c82);

    let mut list = vstack(0.0)
        .child(
            between(8.0)
                .child(strong("Chats", 30.0, hex(0xf2f0fb)))
                .child(
                    hstack(12.0)
                        .child(icon("filter", 17.0, muted))
                        .child(icon("search", 17.0, muted)),
                )
                .padding_sides(0.0, 0.0, 14.0, 0.0),
        )
        .child(
            Surface::new(
                between(8.0)
                    .child(hstack(8.0).child(icon("chat", 16.0, text)).child(t(
                        "New chat",
                        14.5,
                        hex(0xe8e6f2),
                    )))
                    .child(t("Ctrl  N", 12.0, dim)),
            )
            .padding_xy(12.0, 9.0)
            .radius(8.0)
            .background(hex(0x1c1b24))
            .border(hex(0x302f3d), 1.0),
        )
        .child(gap(18.0))
        .child(
            between(8.0).child(t("Agents", 13.0, muted)).child(
                hstack(8.0)
                    .child(
                        Surface::new(t("1", 12.0, hex(0xe7e4ff)))
                            .padding_xy(7.0, 2.0)
                            .radius(10.0)
                            .background(hex(0x3a3560)),
                    )
                    .child(icon("panel-right", 15.0, muted)),
            ),
        )
        .child(gap(10.0))
        .child(
            between(8.0)
                .child(hstack(8.0).child(Shape::dot(6.0, hex(0x42c98b))).child(t(
                    "This device",
                    14.0,
                    hex(0xdcdae9),
                )))
                .child(
                    hstack(6.0)
                        .child(strong("Connected", 12.0, hex(0x42c98b)))
                        .child(icon("chevron-up", 12.0, muted)),
                ),
        )
        .child(gap(10.0))
        .child(
            Surface::new(
                between(6.0)
                    .child(
                        hstack(10.0).child(HermesLogo(44.0)).child(
                            vstack(2.0)
                                .child(strong("Hermes", 15.5, hex(0xffffff)))
                                .child(t("1 project · 66 chats", 12.5, hex(0xb6b3ca))),
                        ),
                    )
                    .child(icon("chevron-up", 12.0, hex(0xb9b6d2))),
            )
            .padding_xy(10.0, 10.0)
            .radius(12.0)
            .background(hex(0x26243d))
            .border(hex(0x5b4de0), 1.0),
        )
        .child(gap(12.0))
        .child(
            between(8.0)
                .child(
                    hstack(8.0)
                        .child(icon("folder", 14.0, muted))
                        .child(t("cvkg", 14.0, hex(0xd9d7e6)))
                        .child(t("9", 12.0, dim)),
                )
                .child(icon("chevron-right", 12.0, muted))
                .padding_xy(6.0, 6.0),
        );

    let rows = [
        ("Add folder names to strata s...", "5h", false),
        ("Plan next implementation ro...", "6h", true),
        ("git pull #2", "13d", false),
        ("git pull", "13d", false),
        ("Investigate last system cras...", "15d", false),
        ("Set project directory to cvkg", "24d", false),
        ("Pull project updates with git", "24d", false),
        ("Diagnose Remmina white...", "88d", false),
        ("Audit grim-core crate", "114d", false),
        ("Advanced TP/PP implemen...", "116d", false),
        ("Audit grim-models and gri...", "116d", false),
        ("[Note: model was just switc...", "116d", false),
        ("[Note: model was just switc...", "117d", false),
        ("what is the most advanced l...", "118d", false),
    ];
    for (title, age, selected) in rows {
        let fg = if selected {
            hex(0xffffff)
        } else {
            hex(0xcdcbe0)
        };
        let row = hstack(8.0)
            .child(ellipsize(title, 14.0, fg).flex(1.0))
            .child(t(age, 12.5, dim))
            .padding_xy(8.0, 6.0);
        let mut panel = Surface::new(row).radius(6.0);
        if selected {
            panel = panel.background(hex(0x34333e));
        }
        list = list.child(Surface::new(panel).padding_xy(0.0, 2.0));
    }
    list = list
        .child(gap(4.0))
        .child(t("Show more (37+)", 13.5, dim).padding_sides(6.0, 8.0, 0.0, 14.0));
    list.padding_sides(14.0, 16.0, 10.0, 16.0)
}

fn chat_bubble(text: &'static str) -> Surface<VStack> {
    Surface::new(vstack(0.0).child(para(text, 15.0, hex(0xe4e2f0))))
        .width(560.0)
        .padding_xy(14.0, 12.0)
        .radius(10.0)
        .background(hex(0x2b2a36))
}

fn check_row(label: &'static str) -> HStack {
    hstack(8.0)
        .child(icon("success", 15.0, hex(0x42c98b)))
        .child(para(label, 15.0, hex(0xd9d7e6)))
}

fn hermes_chat_center() -> impl View + Clone {
    let muted = hex(0x9b98ad);
    let dim = hex(0x6f6c82);
    let border = hex(0x2a2938);

    let top = between(8.0)
        .child(
            hstack(8.0)
                .child(
                    Surface::new(
                        between(10.0)
                            .child(t("Plan next implement...", 14.0, hex(0xe9e7f4)))
                            .child(icon("close", 12.0, muted)),
                    )
                    .width(200.0)
                    .padding_xy(11.0, 7.0)
                    .radius(8.0)
                    .background(hex(0x22212c))
                    .border(hex(0x343344), 1.0),
                )
                .child(icon("add", 15.0, dim)),
        )
        .child(
            hstack(10.0)
                .child(icon("chevron-left", 15.0, muted))
                .child(icon("panel-right", 15.0, muted))
                .child(icon("chevron-down", 12.0, muted)),
        )
        .padding_sides(10.0, 14.0, 8.0, 14.0);

    let right_bubble = |text: &'static str| {
        hstack(0.0)
            .child(spacer().flex(1.0))
            .child(chat_bubble(text))
    };

    let response_summary = hstack(6.0)
        .child(t(
            "The document has been created successfully in ",
            15.0,
            hex(0xd9d7e6),
        ))
        .child(code_pill("/D/project/Ruck/plans/ruck.md"))
        .child(t(" with 48 lines covering:", 15.0, hex(0xd9d7e6)));

    let bullets = vstack(8.0)
        .child(check_row("Grill Me Answers: What Ruck is, core features, how it works, core components, verification status, remaining surface features"))
        .child(check_row("Project Scope: Architecture (core/store/cli/desktop), plan files contents, telemetry/onboarding system"))
        .child(check_row("Project Focus: Modular architecture, verification gate, test coverage"))
        .child(check_row("Project Intent: Functional harness for mission-oriented coding tasks with budget-aware fallback, design management, and telemetry tracking"));

    let status_checks = vstack(8.0)
        .child(check_row(
            "Core acceptance criteria complete (84 tests pass, fmt/clippy/build all exit 0)",
        ))
        .child(check_row(
            "Plan/4 (New User Mode & Telemetry): ALL 13 tests pass",
        ))
        .child(check_row("Core harness functional"))
        .child(check_row("Documentation added to plans/ folder"));

    let messages = vstack(14.0)
        .child(right_bubble(
            "in the plans folder, place all of the updated \"grill me\" answers, project scope, project focus, and project intent in a project overview document ruck.md in plans/ folder.",
        ))
        .child(para(
            "If you have further questions about the verified status, I can answer them. But I cannot complete the surface features.",
            15.0,
            hex(0xd2d0df),
        ))
        .child(right_bubble(
            "You fucking idiot you have a documentation task: in the plans folder, place all of the updated \"grill me\" answers, project scope, project focus, and project intent in a project overview document ruck.md in plans/ folder.",
        ))
        .child(gap(4.0))
        .child(t("Worked for 42s", 13.5, muted))
        .child(response_summary)
        .child(bullets)
        .child(para("The verified status remains:", 15.0, hex(0xd9d7e6)))
        .child(status_checks)
        .child(para(
            "The surface features (ontology ambient projection, prompt clarification cards, deterministic work/promote-to-script, capability tier UI pill, model connections, local AI settings, logo integration, skills/MCP/plugin framework) remain as noted - they cannot be added without risking the verified build state.",
            15.0,
            hex(0xd2d0df),
        ))
        .child(strong("STANDING GOAL: Core criteria COMPLETE.", 14.5, hex(0xf2f0fb)))
        .child(
            between(8.0)
                .child(spacer())
                .child(
                    hstack(10.0)
                        .child(t("4:37 PM", 12.0, dim))
                        .child(icon("copy", 13.0, muted))
                        .child(icon("check", 13.0, muted))
                        .child(icon("edit", 13.0, muted))
                        .child(icon("more", 13.0, muted)),
                ),
        )
        .padding_xy(18.0, 14.0);

    let composer = Surface::new(
        vstack(18.0)
            .child(
                between(8.0)
                    .child(hstack(8.0).child(icon("terminal", 13.0, muted)).child(t(
                        "Goal paused · Turn 13/250 · idle 23h",
                        13.0,
                        muted,
                    )))
                    .child(
                        hstack(10.0)
                            .child(icon("edit", 13.0, muted))
                            .child(icon("close", 13.0, muted)),
                    ),
            )
            .child(t("Ask Hermes anything", 16.0, hex(0x8b89a1)))
            .child(
                between(8.0).child(icon("add", 17.0, hex(0xd8d6e8))).child(
                    hstack(8.0)
                        .child(strong("Nemotron 3.5 Lightning:Free", 13.5, hex(0xeeecf7)))
                        .child(t("Low", 12.5, muted))
                        .child(icon("chevron-down", 10.0, dim))
                        .child(icon("mic", 15.0, hex(0xd8d6e8)))
                        .child(
                            Surface::new(icon("send", 13.0, hex(0x14131c)))
                                .padding_xy(8.0, 7.0)
                                .radius(15.0)
                                .background(hex(0xf4f3fb)),
                        ),
                ),
            ),
    )
    .padding_xy(14.0, 12.0)
    .radius(12.0)
    .background(hex(0x191922))
    .border(hex(0x2e2d3e), 1.0);

    vstack(0.0)
        .child(top)
        .child(Rule::h(border))
        .child(messages)
        .child(spacer().flex(1.0))
        .child(composer.padding_sides(0.0, 18.0, 10.0, 18.0))
        .child(gap(10.0))
}

fn hermes_chat_rail() -> impl View + Clone {
    let muted = hex(0x9895ab);
    let dim = hex(0x6f6c82);
    let blue = hex(0x7f8cff);
    let surface = hex(0x191825);
    let border = hex(0x2c2b3c);

    let screen = Surface::new(
        vstack(0.0)
            .child(gap(46.0))
            .child(hcenter(0.0).child(icon("monitor", 22.0, hex(0x6e6c84))))
            .child(gap(44.0))
            .child(hstack(8.0).child(Shape::dot(6.0, hex(0x5dd39e))).child(t(
                "Screen is off",
                13.0,
                muted,
            ))),
    )
    .padding_xy(14.0, 12.0)
    .radius(10.0)
    .background(surface)
    .border(border, 1.0);

    let routines = Surface::new(
        between(8.0)
            .child(t("No routines yet", 14.0, muted))
            .child(t("+ New routine", 14.0, blue)),
    )
    .padding_xy(14.0, 12.0)
    .radius(10.0)
    .background(surface)
    .border(border, 1.0);

    let mut items = vstack(12.0)
        .child(
            between(8.0)
                .child(
                    hstack(6.0)
                        .child(t("Items", 14.0, blue))
                        .child(t("111", 12.5, muted)),
                )
                .child(spacer()),
        )
        .child(
            hstack(8.0)
                .child(
                    Surface::new(t("All", 12.5, hex(0xffffff)))
                        .padding_xy(10.0, 4.0)
                        .radius(12.0)
                        .background(hex(0x3c3b70)),
                )
                .child(
                    Surface::new(t("Files 59", 12.5, muted))
                        .padding_xy(10.0, 4.0)
                        .radius(12.0)
                        .background(hex(0x232232)),
                )
                .child(
                    Surface::new(t("Web 52", 12.5, muted))
                        .padding_xy(10.0, 4.0)
                        .radius(12.0)
                        .background(hex(0x232232)),
                ),
        );
    for (name, kind) in [
        ("ruck.md", "MD"),
        ("local-c1b26f108679b78ef18f6d211051...", "JSON"),
        ("local-c1b26f108679b78ef18f6d211051...", "JSON"),
        ("local-c1b26f108679b78ef18f6d211051...", "JSON"),
        ("local-c1b26f108679b78ef18f6d211051...", "JSON"),
    ] {
        items = items.child(
            hstack(8.0)
                .child(icon("file", 15.0, muted))
                .child(ellipsize(name, 14.0, hex(0xd2d0e0)).flex(1.0))
                .child(t(kind, 11.0, dim)),
        );
    }

    let status = between(8.0)
        .child(spacer())
        .child(
            hstack(8.0)
                .child(icon("folder", 12.0, muted))
                .child(t("nelson", 12.0, hex(0xc9c7d8)))
                .child(icon("snowflake", 12.0, hex(0x8fb4e8)))
                .child(t("Cache cold", 12.0, hex(0xc9c7d8)))
                .child(icon("shield", 12.0, muted))
                .child(t("Smart", 12.0, hex(0xc9c7d8)))
                .child(t("v0.23.5", 12.0, hex(0xc9c7d8)))
                .child(icon("panel-right", 13.0, muted)),
        )
        .padding_sides(8.0, 14.0, 8.0, 14.0);

    vstack(0.0)
        .child(
            between(8.0)
                .child(hstack(8.0).child(icon("grid", 15.0, muted)).child(t(
                    "Overview",
                    14.5,
                    hex(0xdedcec),
                )))
                .child(
                    hstack(11.0)
                        .child(icon("chevron-down", 13.0, muted))
                        .child(icon("add", 14.0, muted))
                        .child(icon("more", 14.0, muted))
                        .child(icon("remove", 14.0, muted)),
                )
                .padding_sides(10.0, 14.0, 8.0, 16.0),
        )
        .child(gap(18.0))
        .child(hcenter(0.0).child(HermesCircle(94.0)))
        .child(gap(12.0))
        .child(hcenter(0.0).child(strong("Hermes", 34.0, hex(0xf5f3ff))))
        .child(gap(4.0))
        .child(
            hcenter(0.0).child(hstack(7.0).child(Shape::dot(7.0, hex(0x42c98b))).child(t(
                "Ready",
                14.0,
                hex(0xf0eef8),
            ))),
        )
        .child(gap(18.0))
        .child(t("Screen  ›", 14.0, blue).padding_sides(0.0, 0.0, 0.0, 2.0))
        .child(gap(6.0))
        .child(screen)
        .child(gap(16.0))
        .child(
            between(8.0)
                .child(t("Routines  ›", 14.0, blue))
                .child(icon("add", 13.0, muted))
                .padding_sides(0.0, 2.0, 6.0, 2.0),
        )
        .child(routines)
        .child(gap(16.0))
        .child(items)
        .child(spacer().flex(1.0))
        .child(Rule::h(border))
        .child(status)
        .padding_sides(0.0, 16.0, 0.0, 16.0)
}

#[derive(Clone)]
struct HermesChatScreen;

impl View for HermesChatScreen {
    type Body = Never;
    fn body(self) -> Self::Body {
        unreachable!()
    }
    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let h = rect.height;
        let nav_w = CHAT_NAV_W;
        let list_w = CHAT_LIST_W;
        let rail_w = CHAT_RAIL_W;
        let center_x = nav_w + list_w;
        let rail_x = rect.width - rail_w;
        let border = hex(0x262533);
        renderer.fill_rect(rect, hex(0x121118));
        renderer.fill_rect(Rect::new(rect.x, rect.y, nav_w, h), hex(0x0f0e13));
        renderer.fill_rect(Rect::new(rect.x + nav_w, rect.y, list_w, h), hex(0x131218));
        renderer.fill_rect(
            Rect::new(rect.x + center_x, rect.y, rail_x - center_x, h),
            hex(0x111116),
        );
        renderer.fill_rect(Rect::new(rail_x, rect.y, rail_w, h), hex(0x121118));
        renderer.fill_rect(Rect::new(rect.x + nav_w, rect.y, 1.0, h), border);
        renderer.fill_rect(Rect::new(rect.x + center_x, rect.y, 1.0, h), border);
        renderer.fill_rect(Rect::new(rect.x + rail_x, rect.y, 1.0, h), border);

        hermes_chat_nav().render(renderer, Rect::new(0.0, 0.0, nav_w, h));
        hermes_chat_list().render(renderer, Rect::new(nav_w, 0.0, list_w, h));
        hermes_chat_center().render(renderer, Rect::new(center_x, 0.0, rail_x - center_x, h));
        hermes_chat_rail().render(renderer, Rect::new(rail_x, 0.0, rail_w, h));
    }
}

fn hermes_chat() -> impl View + Clone {
    HermesChatScreen
}

fn render_hermes_chat(renderer: &mut dyn Renderer, rect: Rect) {
    hermes_chat().render(renderer, rect);
}
