//! Reusable next-gen IDE harness components (Cyberpunk Netrunner family).
//!
//! These components extract the visual language of the Cyberpunk IDE showcase
//! into themeable `cvkg_components` views. Every color comes from the caller's
//! [`HarnessPalette`] (whose `Default` derives from [`crate::theme`] tokens);
//! every coordinate is deterministic in design space so components align when
//! composed into one screen.
//!
//! Components:
//! - [`LiquidGlassHeader`] — sculpted glass title bar with raymarched caustic
//!   ribbons, emblem, app title, search field, and window controls.
//! - [`HarnessTabStrip`] — integrated file tabs with active lit bevel, modified
//!   star, and right-aligned status readouts.
//! - [`HarnessActivityRail`] — centered vector activity icons with active tile.
//! - [`HarnessTreePanel`] — hierarchical file tree with selected row, folders,
//!   and an agents dock.
//! - [`HarnessCodeEditor`] — line-numbered, syntax-colored code with inline
//!   diff gutter and floating [`HarnessAgentPopover`].
//! - [`HarnessAgentPopover`] — floating glass agent patch card with 4 vector
//!   icon action chips.
//! - [`HarnessStatusBar`] — multi-segment colored footer status bar.

use cvkg_core::{Rect, Renderer, View};
use std::sync::Arc;

/// Material/chrome family used to render harness components.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HarnessStyle {
    /// Neon glass dark-tech chrome.
    #[default]
    Cyberpunk,
    /// Post-apocalyptic salvaged chrome: riveted metal, stitched leather, clay.
    Apocalyptic,
}

/// Semantic palette for the harness, derived from the active theme by default.
#[derive(Debug, Clone)]
pub struct HarnessPalette {
    pub style: HarnessStyle,
    pub canvas: [f32; 4],
    pub window: [f32; 4],
    pub header_top: [f32; 4],
    pub header_bottom: [f32; 4],
    pub tabrow: [f32; 4],
    pub tab_active_bg: [f32; 4],
    pub panel: [f32; 4],
    pub panel_deep: [f32; 4],
    pub head_strip: [f32; 4],
    pub border: [f32; 4],
    pub border_hi: [f32; 4],
    pub window_border: [f32; 4],
    pub cyan: [f32; 4],
    pub cyan_hot: [f32; 4],
    pub magenta: [f32; 4],
    pub magenta_hot: [f32; 4],
    pub green: [f32; 4],
    pub amber: [f32; 4],
    pub text: [f32; 4],
    pub text_dim: [f32; 4],
    pub muted: [f32; 4],
    pub rail_quiet: [f32; 4],
    pub folder: [f32; 4],
    pub selected_row: [f32; 4],
    pub selected_text: [f32; 4],
    pub dock_bg: [f32; 4],
    pub line_num: [f32; 4],
    pub search_bg: [f32; 4],
    pub search_border: [f32; 4],
    pub keycap_bg: [f32; 4],
    pub title_bar_muted: [f32; 4],
    pub emblem_die: [f32; 4],
    pub emblem_sheen: [f32; 4],
    pub emblem_pin: [f32; 4],
    pub emblem_outline: [f32; 4],
    pub popover_bg: [f32; 4],
    pub popover_border: [f32; 4],
    pub popover_glow: [f32; 4],
    pub chip_fill: [f32; 4],
    pub chip_fill_accept: [f32; 4],
    pub chip_fill_green: [f32; 4],
    pub diff_add_bg: [f32; 4],
    pub diff_del_bg: [f32; 4],
    pub diff_add_txt: [f32; 4],
    pub diff_del_txt: [f32; 4],
    pub diff_add_gutter: [f32; 4],
    pub diff_del_gutter: [f32; 4],
    pub footer: [f32; 4],
    pub footer_line: [f32; 4],
    pub scene_bg: [f32; 4],
    pub token_function: [f32; 4],
    pub token_number: [f32; 4],
    pub token_punct: [f32; 4],
    pub token_keyword: [f32; 4],
    pub token_type: [f32; 4],
    // ── Apocalyptic material tokens (metal / leather / clay / brass) ──
    pub leather: [f32; 4],
    pub leather_dark: [f32; 4],
    pub leather_light: [f32; 4],
    pub leather_deep: [f32; 4],
    pub stitch: [f32; 4],
    pub rust: [f32; 4],
    pub clay: [f32; 4],
    pub clay_dark: [f32; 4],
    pub clay_hi: [f32; 4],
    pub metal_hi: [f32; 4],
    pub metal_mid: [f32; 4],
    pub metal_lo: [f32; 4],
    pub metal_edge_dark: [f32; 4],
    pub metal_edge_hi: [f32; 4],
    pub brass: [f32; 4],
    pub brass_hi: [f32; 4],
    pub brass_lo: [f32; 4],
    pub panel_dark: [f32; 4],
    pub panel_card: [f32; 4],
    pub panel_inset: [f32; 4],
    pub header_ink: [f32; 4],
    pub warm_text: [f32; 4],
    pub warm_dim: [f32; 4],
    pub gold: [f32; 4],
    pub code_def: [f32; 4],
    pub code_string: [f32; 4],
    pub code_green: [f32; 4],
    pub code_red: [f32; 4],
    pub code_blue: [f32; 4],
    pub chat_dock_bg: [f32; 4],
    pub chat_dock_border: [f32; 4],
    pub chat_header_bg: [f32; 4],
    pub chat_user_bg: [f32; 4],
    pub chat_agent_bg: [f32; 4],
    pub chat_input_bg: [f32; 4],
}

impl Default for HarnessPalette {
    /// Derive every color from `crate::theme` tokens.
    fn default() -> Self {
        let c = crate::theme::color("primary");
        let a = crate::theme::color("accent");
        let s = crate::theme::color("surface");
        let bg = crate::theme::color("background");
        let t = crate::theme::color("text");
        let dim = crate::theme::color("text_dim");
        let ok = crate::theme::color("success");
        let warn = crate::theme::color("warning");
        let err = crate::theme::color("error");
        let scale = |v: [f32; 4], k: f32| [v[0] * k, v[1] * k, v[2] * k, 1.0];
        let mix = |a: [f32; 4], b: [f32; 4], t: f32| {
            [
                (a[0] * (1.0 - t) + b[0] * t).clamp(0.0, 1.0),
                (a[1] * (1.0 - t) + b[1] * t).clamp(0.0, 1.0),
                (a[2] * (1.0 - t) + b[2] * t).clamp(0.0, 1.0),
                1.0,
            ]
        };
        Self {
            style: HarnessStyle::Cyberpunk,
            leather: scale(a, 0.55),
            leather_dark: scale(a, 0.35),
            leather_light: scale(a, 0.72),
            leather_deep: scale(bg, 0.85),
            stitch: mix(warn, t, 0.25),
            rust: scale(a, 0.62),
            clay: scale(a, 0.42),
            clay_dark: scale(a, 0.25),
            clay_hi: scale(a, 0.56),
            metal_hi: mix(t, s, 0.55),
            metal_mid: mix(t, s, 0.75),
            metal_lo: mix(t, dim, 0.5),
            metal_edge_dark: scale(bg, 0.9),
            metal_edge_hi: t,
            brass: mix(warn, s, 0.4),
            brass_hi: mix(warn, t, 0.35),
            brass_lo: scale(warn, 0.5),
            panel_dark: scale(s, 0.6),
            panel_card: scale(s, 0.75),
            panel_inset: scale(bg, 1.05),
            header_ink: scale(bg, 0.8),
            warm_text: t,
            warm_dim: dim,
            gold: warn,
            code_def: c,
            code_string: warn,
            code_green: ok,
            code_red: err,
            code_blue: c,
            canvas: scale(bg, 0.75),
            window: scale(s, 0.85),
            header_top: scale(s, 1.35),
            header_bottom: scale(s, 0.95),
            tabrow: scale(s, 0.95),
            tab_active_bg: mix(s, c, 0.25),
            panel: scale(s, 0.75),
            panel_deep: scale(bg, 1.15),
            head_strip: scale(s, 1.05),
            border: scale(s, 1.6),
            border_hi: mix(c, t, 0.5),
            window_border: mix(c, t, 0.25),
            cyan: c,
            cyan_hot: mix(c, t, 0.45),
            magenta: a,
            magenta_hot: mix(a, t, 0.30),
            green: ok,
            amber: warn,
            text: t,
            text_dim: dim,
            muted: scale(dim, 0.72),
            rail_quiet: scale(dim, 0.70),
            folder: mix(c, dim, 0.35),
            selected_row: mix(s, c, 0.35),
            selected_text: mix(t, c, 0.25),
            dock_bg: scale(s, 0.80),
            line_num: scale(dim, 0.80),
            search_bg: scale(bg, 1.1),
            search_border: mix(c, dim, 0.35),
            keycap_bg: scale(s, 1.15),
            title_bar_muted: scale(dim, 0.8),
            emblem_die: c,
            emblem_sheen: mix(c, t, 0.7),
            emblem_pin: mix(a, t, 0.5),
            emblem_outline: mix(a, t, 0.55),
            popover_bg: scale(s, 0.9),
            popover_border: mix(c, t, 0.1),
            popover_glow: c,
            chip_fill: scale(s, 0.85),
            chip_fill_accept: scale(c, 0.4),
            chip_fill_green: scale(ok, 0.4),
            diff_add_bg: scale(ok, 0.35),
            diff_del_bg: scale(err, 0.35),
            diff_add_txt: ok,
            diff_del_txt: err,
            diff_add_gutter: ok,
            diff_del_gutter: err,
            footer: scale(s, 1.2),
            footer_line: mix(c, s, 0.4),
            scene_bg: scale(bg, 0.95),
            token_function: mix(c, t, 0.35),
            token_number: warn,
            token_punct: dim,
            token_keyword: c,
            token_type: mix(c, t, 0.3),
            chat_dock_bg: scale(s, 0.85),
            chat_dock_border: mix(c, s, 0.55),
            chat_header_bg: scale(s, 1.0),
            chat_user_bg: mix(s, c, 0.30),
            chat_agent_bg: scale(s, 0.92),
            chat_input_bg: scale(bg, 1.15),
        }
    }
}

impl HarnessPalette {
    /// Reference-calibrated Cyberpunk palette layered over the active theme.
    ///
    /// The theme accents remain accepted so callers can route them through, but
    /// the harness keeps the reference's carefully balanced cyan / magenta duo
    /// and dark navy panel hierarchy so the showcase stays visually faithful.
    #[allow(clippy::field_reassign_with_default)]
    pub fn cyberpunk_palette(_theme_accent: [f32; 4], _theme_success: [f32; 4]) -> HarnessPalette {
        let mut p = HarnessPalette::default();
        p.canvas = [0.043, 0.094, 0.137, 1.0];
        p.window = [0.090, 0.220, 0.247, 1.0];
        p.header_top = [0.098, 0.230, 0.262, 1.0];
        p.header_bottom = [0.070, 0.180, 0.208, 1.0];
        p.tabrow = [0.090, 0.216, 0.263, 1.0];
        p.tab_active_bg = [0.120, 0.320, 0.360, 1.0];
        p.panel = [0.067, 0.114, 0.153, 1.0];
        p.panel_deep = [0.063, 0.114, 0.157, 1.0];
        p.head_strip = [0.125, 0.198, 0.258, 1.0];
        p.border = [0.220, 0.320, 0.380, 1.0];
        p.border_hi = [0.29, 0.62, 0.70, 1.0];
        p.window_border = [0.28, 0.68, 0.78, 0.55];
        p.cyan = [0.34, 0.86, 0.92, 1.0];
        p.cyan_hot = [0.64, 0.97, 1.0, 1.0];
        p.magenta = [0.82, 0.38, 0.86, 1.0];
        p.magenta_hot = [0.97, 0.56, 1.0, 1.0];
        p.green = [0.46, 0.86, 0.58, 1.0];
        p.amber = [0.93, 0.80, 0.58, 1.0];
        p.text = [0.90, 0.94, 0.96, 1.0];
        p.text_dim = [0.58, 0.70, 0.74, 1.0];
        p.muted = [0.42, 0.54, 0.59, 1.0];
        p.rail_quiet = [0.38, 0.48, 0.53, 1.0];
        p.folder = [0.55, 0.72, 0.78, 1.0];
        p.selected_row = [0.188, 0.400, 0.451, 1.0];
        p.selected_text = [0.88, 0.98, 1.0, 1.0];
        p.dock_bg = [0.078, 0.133, 0.180, 1.0];
        p.line_num = [0.42, 0.56, 0.60, 1.0];
        p.search_bg = [0.070, 0.160, 0.190, 0.92];
        p.search_border = [0.26, 0.62, 0.70, 0.90];
        p.keycap_bg = [0.16, 0.34, 0.38, 1.0];
        p.title_bar_muted = [0.30, 0.52, 0.58, 1.0];
        p.emblem_die = [0.48, 0.88, 1.0, 1.0];
        p.emblem_sheen = [0.80, 0.98, 1.0, 0.95];
        p.emblem_pin = [0.68, 0.68, 0.96, 0.95];
        p.emblem_outline = [0.72, 0.72, 0.98, 1.0];
        p.popover_bg = [0.075, 0.176, 0.216, 1.0];
        p.popover_border = [0.30, 0.74, 0.82, 0.95];
        p.popover_glow = [0.20, 0.66, 0.74, 1.0];
        p.chip_fill = [0.10, 0.22, 0.27, 1.0];
        p.chip_fill_accept = [0.12, 0.30, 0.32, 1.0];
        p.chip_fill_green = [0.12, 0.34, 0.22, 1.0];
        p.diff_add_bg = [0.106, 0.227, 0.204, 1.0];
        p.diff_del_bg = [0.200, 0.137, 0.165, 1.0];
        p.diff_add_txt = [0.72, 0.94, 0.80, 1.0];
        p.diff_del_txt = [0.94, 0.72, 0.74, 1.0];
        p.diff_add_gutter = [0.24, 0.72, 0.46, 1.0];
        p.diff_del_gutter = [0.82, 0.36, 0.40, 1.0];
        p.footer = [0.116, 0.300, 0.342, 1.0];
        p.footer_line = [0.30, 0.62, 0.68, 0.55];
        p.scene_bg = [0.051, 0.094, 0.141, 1.0];
        p.token_function = [0.93, 0.82, 0.62, 1.0];
        p.token_number = [0.95, 0.82, 0.58, 1.0];
        p.token_punct = [0.72, 0.80, 0.84, 1.0];
        p.token_keyword = [0.42, 0.86, 0.92, 1.0];
        p.token_type = [0.55, 0.90, 0.96, 1.0];
        p.chat_dock_bg = [0.058, 0.110, 0.148, 0.98];
        p.chat_dock_border = [0.24, 0.52, 0.62, 0.85];
        p.chat_header_bg = [0.085, 0.160, 0.200, 1.0];
        p.chat_user_bg = [0.115, 0.255, 0.300, 1.0];
        p.chat_agent_bg = [0.075, 0.150, 0.195, 1.0];
        p.chat_input_bg = [0.068, 0.132, 0.170, 1.0];
        p
    }

    /// Apocalyptic salvage palette: stitched leather, riveted pale metal,
    /// terracotta clay plaques, brass hardware, and warm charcoal panels.
    pub fn apocalyptic_palette(
        _theme_accent: [f32; 4],
        _theme_success: [f32; 4],
    ) -> HarnessPalette {
        let mut p = HarnessPalette::default();
        p.style = HarnessStyle::Apocalyptic;
        p.leather = [0.54, 0.34, 0.22, 1.0];
        p.leather_dark = [0.33, 0.20, 0.13, 1.0];
        p.leather_light = [0.62, 0.42, 0.27, 1.0];
        p.leather_deep = [0.20, 0.115, 0.075, 1.0];
        p.stitch = [0.72, 0.57, 0.39, 1.0];
        p.rust = [0.62, 0.35, 0.19, 1.0];
        p.clay = [0.44, 0.28, 0.19, 1.0];
        p.clay_dark = [0.29, 0.18, 0.12, 1.0];
        p.clay_hi = [0.60, 0.38, 0.24, 1.0];
        p.metal_hi = [0.80, 0.77, 0.71, 1.0];
        p.metal_mid = [0.66, 0.62, 0.55, 1.0];
        p.metal_lo = [0.47, 0.43, 0.37, 1.0];
        p.metal_edge_dark = [0.21, 0.18, 0.15, 1.0];
        p.metal_edge_hi = [0.86, 0.83, 0.77, 1.0];
        p.brass = [0.69, 0.59, 0.41, 1.0];
        p.brass_hi = [0.88, 0.80, 0.58, 1.0];
        p.brass_lo = [0.39, 0.32, 0.20, 1.0];
        p.panel_dark = [0.165, 0.165, 0.157, 1.0];
        p.panel_card = [0.200, 0.200, 0.190, 1.0];
        p.panel_inset = [0.118, 0.119, 0.108, 1.0];
        p.header_ink = [0.115, 0.105, 0.095, 1.0];
        p.warm_text = [0.90, 0.88, 0.81, 1.0];
        p.warm_dim = [0.67, 0.64, 0.57, 1.0];
        p.gold = [0.89, 0.78, 0.55, 1.0];
        p.code_def = [0.45, 0.74, 0.88, 1.0];
        p.code_string = [0.87, 0.72, 0.45, 1.0];
        p.code_green = [0.63, 0.90, 0.54, 1.0];
        p.code_red = [0.91, 0.55, 0.38, 1.0];
        p.code_blue = [0.48, 0.72, 0.92, 1.0];

        // Legacy semantic slots so generic helpers stay coherent.
        p.canvas = p.leather;
        p.window = p.leather_dark;
        p.header_top = p.leather_light;
        p.header_bottom = p.leather_dark;
        p.tabrow = p.panel_dark;
        p.tab_active_bg = [0.58, 0.37, 0.23, 1.0];
        p.panel = p.panel_dark;
        p.panel_deep = p.panel_inset;
        p.head_strip = p.metal_mid;
        p.border = p.metal_edge_dark;
        p.border_hi = p.brass_hi;
        p.window_border = p.metal_edge_dark;
        p.cyan = p.code_def;
        p.cyan_hot = [0.91, 0.82, 0.62, 1.0];
        p.magenta = [0.68, 0.46, 0.27, 1.0];
        p.magenta_hot = [0.92, 0.78, 0.52, 1.0];
        p.green = [0.68, 0.90, 0.55, 1.0];
        p.amber = p.gold;
        p.text = p.warm_text;
        p.text_dim = p.warm_dim;
        p.muted = [0.53, 0.49, 0.43, 1.0];
        p.rail_quiet = p.warm_dim;
        p.folder = [0.72, 0.68, 0.60, 1.0];
        p.selected_row = [0.60, 0.36, 0.20, 1.0];
        p.selected_text = [0.98, 0.94, 0.84, 1.0];
        p.dock_bg = p.panel_card;
        p.line_num = [0.57, 0.54, 0.48, 1.0];
        p.search_bg = [0.145, 0.145, 0.135, 1.0];
        p.search_border = p.brass;
        p.keycap_bg = p.metal_lo;
        p.title_bar_muted = p.metal_lo;
        p.emblem_die = p.code_def;
        p.emblem_sheen = p.warm_text;
        p.emblem_pin = p.brass;
        p.emblem_outline = p.brass_hi;
        p.popover_bg = p.clay;
        p.popover_border = p.brass_hi;
        p.popover_glow = p.leather_dark;
        p.chip_fill = [0.38, 0.27, 0.18, 1.0];
        p.chip_fill_accept = [0.55, 0.36, 0.21, 1.0];
        p.chip_fill_green = [0.25, 0.43, 0.22, 1.0];
        p.diff_add_bg = [0.145, 0.22, 0.141, 1.0];
        p.diff_del_bg = [0.27, 0.135, 0.11, 1.0];
        p.diff_add_txt = p.warm_text;
        p.diff_del_txt = p.warm_text;
        p.diff_add_gutter = [0.58, 0.88, 0.50, 1.0];
        p.diff_del_gutter = [0.90, 0.53, 0.36, 1.0];
        p.footer = p.leather_deep;
        p.footer_line = p.stitch;
        p.scene_bg = p.panel_inset;
        p.token_function = [0.90, 0.87, 0.79, 1.0];
        p.token_number = p.code_string;
        p.token_punct = [0.84, 0.81, 0.74, 1.0];
        p.token_keyword = p.code_def;
        p.token_type = [0.60, 0.82, 0.90, 1.0];
        p.chat_dock_bg = p.panel_dark;
        p.chat_dock_border = p.metal_edge_dark;
        p.chat_header_bg = p.panel_card;
        p.chat_user_bg = p.clay;
        p.chat_agent_bg = p.panel_card;
        p.chat_input_bg = p.panel_inset;
        p
    }
}

/// One syntax token run (text + color index into [`HarnessPalette`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenColor {
    Text,
    Dim,
    Keyword,
    Type,
    Function,
    Number,
    Punct,
    Cyan,
    Magenta,
    Green,
    Amber,
}

impl TokenColor {
    pub fn resolve(&self, p: &HarnessPalette) -> [f32; 4] {
        match self {
            Self::Text => p.text,
            Self::Dim => p.text_dim,
            Self::Keyword => p.token_keyword,
            Self::Type => p.token_type,
            Self::Function => p.token_function,
            Self::Number => p.token_number,
            Self::Punct => p.token_punct,
            Self::Cyan => p.cyan_hot,
            Self::Magenta => p.magenta_hot,
            Self::Green => p.green,
            Self::Amber => p.amber,
        }
    }
}

/// A line of code with optional inline diff marker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeLine {
    pub number: u32,
    pub runs: Vec<(String, TokenColor)>,
    pub diff: Option<char>, // '+' or '-'
}

impl CodeLine {
    pub fn plain(number: u32, text: impl Into<String>) -> Self {
        Self {
            number,
            runs: vec![(text.into(), TokenColor::Text)],
            diff: None,
        }
    }
}

/// One status readout run (text + semantic color).
#[derive(Debug, Clone)]
pub struct StatusRun {
    pub text: String,
    pub color: TokenColor,
}

/// The liquid-glass header component.
#[derive(Clone)]
pub struct LiquidGlassHeader {
    pub rect: Rect,
    pub title: String,
    pub search_placeholder: String,
    pub palette: HarnessPalette,
    pub on_window_close: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl LiquidGlassHeader {
    pub fn new(rect: Rect, title: impl Into<String>) -> Self {
        Self {
            rect,
            title: title.into(),
            search_placeholder: "Search Netrunner modules...".into(),
            palette: HarnessPalette::default(),
            on_window_close: None,
        }
    }

    pub fn with_palette(mut self, p: HarnessPalette) -> Self {
        self.palette = p;
        self
    }

    pub fn with_search(mut self, placeholder: impl Into<String>) -> Self {
        self.search_placeholder = placeholder.into();
        self
    }

    pub fn with_on_close(mut self, callback: impl Fn() + Send + Sync + 'static) -> Self {
        self.on_window_close = Some(Arc::new(callback));
        self
    }
}

/// The integrated tab + status readout strip.
#[derive(Clone)]
pub struct HarnessTabStrip {
    pub rect: Rect,
    pub tabs: Vec<String>,
    pub selected: usize,
    pub status: Vec<StatusRun>,
    /// Optional explicit icon-start X offsets relative to the strip's left edge.
    /// When empty tabs flow automatically from measured label widths.
    pub tab_x: Vec<f32>,
    pub font_size: f32,
    pub status_font_size: f32,
    pub palette: HarnessPalette,
    pub on_select: Option<Arc<dyn Fn(usize) + Send + Sync>>,
}

impl HarnessTabStrip {
    pub fn new(rect: Rect, tabs: Vec<String>, selected: usize) -> Self {
        Self {
            rect,
            tabs,
            selected,
            status: Vec::new(),
            tab_x: Vec::new(),
            font_size: 13.8,
            status_font_size: 13.6,
            palette: HarnessPalette::default(),
            on_select: None,
        }
    }

    pub fn with_status(mut self, runs: Vec<StatusRun>) -> Self {
        self.status = runs;
        self
    }

    pub fn with_tab_positions(mut self, xs: Vec<f32>) -> Self {
        self.tab_x = xs;
        self
    }

    pub fn with_palette(mut self, p: HarnessPalette) -> Self {
        self.palette = p;
        self
    }
}

/// Centered vector activity rail.
#[derive(Debug, Clone)]
pub struct HarnessActivityRail {
    pub rect: Rect,
    pub active: usize,
    pub palette: HarnessPalette,
}

/// Hierarchical file tree row.
#[derive(Debug, Clone)]
pub struct HarnessTreeItem {
    pub name: String,
    pub depth: u8,
    pub is_folder: bool,
    pub expanded: bool,
    pub selected: bool,
}

impl HarnessTreeItem {
    pub fn file(name: impl Into<String>, depth: u8) -> Self {
        Self {
            name: name.into(),
            depth,
            is_folder: false,
            expanded: false,
            selected: false,
        }
    }
    pub fn folder(name: impl Into<String>, depth: u8) -> Self {
        Self {
            name: name.into(),
            depth,
            is_folder: true,
            expanded: true,
            selected: false,
        }
    }
    pub fn selected(mut self) -> Self {
        self.selected = true;
        self
    }
}

/// The file-tree panel component.
#[derive(Debug, Clone)]
pub struct HarnessTreePanel {
    pub rect: Rect,
    pub title: String,
    pub items: Vec<HarnessTreeItem>,
    pub agents: Vec<(String, String, TokenColor)>,
    pub palette: HarnessPalette,
}

/// Floating AI agent patch card.
#[derive(Debug, Clone)]
pub struct HarnessAgentPopover {
    pub rect: Rect,
    pub title: String,
    pub chips: Vec<String>,
    pub palette: HarnessPalette,
}

/// Syntax-colored code editor with inline diff and assigned popover.
#[derive(Debug, Clone)]
pub struct HarnessCodeEditor {
    pub rect: Rect,
    pub title: String,
    pub lines: Vec<CodeLine>,
    pub font_size: f32,
    pub line_height: f32,
    pub palette: HarnessPalette,
    pub popover: Option<HarnessAgentPopover>,
}

impl HarnessCodeEditor {
    pub fn new(rect: Rect, title: impl Into<String>, lines: Vec<CodeLine>) -> Self {
        Self {
            rect,
            title: title.into(),
            lines,
            font_size: 15.5,
            line_height: 13.9,
            palette: HarnessPalette::default(),
            popover: None,
        }
    }
}

/// Speaker for an AI chat message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatRole {
    User,
    Agent,
}

/// One chat message bubble shown in the AI chat dock.
#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub role: ChatRole,
    pub text: String,
}

impl ChatMessage {
    pub fn user(text: impl Into<String>) -> Self {
        Self {
            role: ChatRole::User,
            text: text.into(),
        }
    }
    pub fn agent(text: impl Into<String>) -> Self {
        Self {
            role: ChatRole::Agent,
            text: text.into(),
        }
    }
}

/// Floating AI chat dock: header with model status, conversation bubbles,
/// and a prompt input bar with send action.
#[derive(Debug, Clone)]
pub struct HarnessAiChatDock {
    pub rect: Rect,
    pub title: String,
    pub model: String,
    pub online: bool,
    pub messages: Vec<ChatMessage>,
    pub status_line: String,
    pub input_placeholder: String,
    pub palette: HarnessPalette,
}

/// Multi-run colored status footer.
#[derive(Debug, Clone)]
pub struct HarnessStatusBar {
    pub rect: Rect,
    pub left: Vec<StatusRun>,
    pub right: Vec<StatusRun>,
    pub palette: HarnessPalette,
}

// ── Shared text shaping & drawing helpers ────────────────────────────────

fn shape_colored(
    r: &mut dyn Renderer,
    runs: &[(&str, [f32; 4])],
    size: f32,
) -> Option<cvkg_runic_text::ShapedText> {
    shape_colored_ws(r, runs, size, 0.0)
}

fn shape_colored_ws(
    r: &mut dyn Renderer,
    runs: &[(&str, [f32; 4])],
    size: f32,
    word_spacing: f32,
) -> Option<cvkg_runic_text::ShapedText> {
    let family = cvkg_runic_text::effective_default_family();
    shape_colored_font(r, runs, size, &family, word_spacing)
}

/// Font-family aware run shaping (used by the Apocalyptic monospace chrome).
fn shape_colored_font(
    r: &mut dyn Renderer,
    runs: &[(&str, [f32; 4])],
    size: f32,
    family: &str,
    word_spacing: f32,
) -> Option<cvkg_runic_text::ShapedText> {
    let mut spans = Vec::with_capacity(runs.len());
    let mut offset = 0usize;
    for (text, col) in runs {
        if text.is_empty() {
            continue;
        }
        let mut st = cvkg_runic_text::TextStyle::new(family, size);
        st.word_spacing = word_spacing;
        st.color = [
            (col[0].clamp(0.0, 1.0) * 255.0) as u8,
            (col[1].clamp(0.0, 1.0) * 255.0) as u8,
            (col[2].clamp(0.0, 1.0) * 255.0) as u8,
            (col[3].clamp(0.0, 1.0) * 255.0) as u8,
        ];
        spans.push(cvkg_runic_text::TextSpan::at(text, st, offset));
        offset += text.len();
    }
    r.shape_rich_text(
        &spans,
        None,
        cvkg_runic_text::TextAlign::Start,
        cvkg_runic_text::TextOverflow::Visible,
    )
}

/// Draw shaped runs at (x, glyph top); returns exact shaped width.
pub fn draw_runs(
    r: &mut dyn Renderer,
    runs: &[(&str, [f32; 4])],
    x: f32,
    top: f32,
    size: f32,
) -> f32 {
    if let Some(shaped) = shape_colored(r, runs, size) {
        let w = shaped.width;
        r.draw_shaped_text(&shaped, x.round(), (top - size * 0.25).round());
        w
    } else {
        0.0
    }
}

/// Draw shaped runs with extra inter-word spacing (code/syntax rhythm).
pub fn draw_runs_spaced(
    r: &mut dyn Renderer,
    runs: &[(&str, [f32; 4])],
    x: f32,
    top: f32,
    size: f32,
    word_spacing: f32,
) -> f32 {
    if let Some(shaped) = shape_colored_ws(r, runs, size, word_spacing) {
        let w = shaped.width;
        r.draw_shaped_text(&shaped, x.round(), (top - size * 0.25).round());
        w
    } else {
        0.0
    }
}

pub const MONO_FAMILY: &str = "Noto Sans Mono";

/// Draw shaped runs in an explicit font family.
pub fn draw_runs_font(
    r: &mut dyn Renderer,
    runs: &[(&str, [f32; 4])],
    x: f32,
    top: f32,
    size: f32,
    family: &str,
    word_spacing: f32,
) -> f32 {
    if let Some(shaped) = shape_colored_font(r, runs, size, family, word_spacing) {
        let w = shaped.width;
        r.draw_shaped_text(&shaped, x.round(), (top - size * 0.25).round());
        w
    } else {
        0.0
    }
}

pub fn draw_text_font(
    r: &mut dyn Renderer,
    s: &str,
    x: f32,
    top: f32,
    size: f32,
    color: [f32; 4],
    family: &str,
) -> f32 {
    draw_runs_font(r, &[(s, color)], x, top, size, family, 0.0)
}

pub fn draw_text_right_font(
    r: &mut dyn Renderer,
    s: &str,
    right: f32,
    top: f32,
    size: f32,
    color: [f32; 4],
    family: &str,
) {
    if let Some(sh) = shape_colored_font(r, &[(s, color)], size, family, 0.0) {
        r.draw_shaped_text(&sh, (right - sh.width).round(), (top - size * 0.25).round());
    }
}

pub fn draw_text_centered_font(
    r: &mut dyn Renderer,
    s: &str,
    cx: f32,
    cy: f32,
    size: f32,
    color: [f32; 4],
    family: &str,
) {
    if let Some(sh) = shape_colored_font(r, &[(s, color)], size, family, 0.0) {
        let top = cy - size * 0.5;
        r.draw_shaped_text(
            &sh,
            (cx - sh.width * 0.5).round(),
            (top - size * 0.25).round(),
        );
    }
}

pub fn draw_text(
    r: &mut dyn Renderer,
    s: &str,
    x: f32,
    top: f32,
    size: f32,
    color: [f32; 4],
) -> f32 {
    draw_runs(r, &[(s, color)], x, top, size)
}

pub fn draw_text_spaced(
    r: &mut dyn Renderer,
    s: &str,
    x: f32,
    top: f32,
    size: f32,
    color: [f32; 4],
    word_spacing: f32,
) -> f32 {
    draw_runs_spaced(r, &[(s, color)], x, top, size, word_spacing)
}

pub fn draw_text_right(
    r: &mut dyn Renderer,
    s: &str,
    right: f32,
    top: f32,
    size: f32,
    color: [f32; 4],
) {
    if let Some(sh) = shape_colored(r, &[(s, color)], size) {
        r.draw_shaped_text(&sh, (right - sh.width).round(), (top - size * 0.25).round());
    }
}

pub fn draw_text_centered(
    r: &mut dyn Renderer,
    s: &str,
    cx: f32,
    cy: f32,
    size: f32,
    color: [f32; 4],
) {
    if let Some(sh) = shape_colored(r, &[(s, color)], size) {
        let top = cy - size * 0.5;
        r.draw_shaped_text(
            &sh,
            (cx - sh.width * 0.5).round(),
            (top - size * 0.25).round(),
        );
    }
}

/// Greedy word-wrap measured with the active shaped font.
pub fn wrap_text(r: &mut dyn Renderer, text: &str, max_width: f32, size: f32) -> Vec<String> {
    wrap_text_spaced(r, text, max_width, size, 0.0)
}

pub fn wrap_text_spaced(
    r: &mut dyn Renderer,
    text: &str,
    max_width: f32,
    size: f32,
    word_spacing: f32,
) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let candidate = if cur.is_empty() {
            word.to_string()
        } else {
            format!("{cur} {word}")
        };
        let w = shape_colored_ws(r, &[(candidate.as_str(), [1.0; 4])], size, word_spacing)
            .map(|s| s.width)
            .unwrap_or(0.0);
        if w <= max_width || cur.is_empty() {
            cur = candidate;
        } else {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

fn draw_sparkle(r: &mut dyn Renderer, cx: f32, cy: f32, rad: f32, color: [f32; 4]) {
    for (dx, dy) in [
        (rad, 0.0),
        (0.0, rad),
        (rad * 0.62, rad * 0.62),
        (rad * 0.62, -rad * 0.62),
    ] {
        r.draw_line(cx - dx, cy - dy, cx + dx, cy + dy, color, 1.1);
    }
}

/// Greedy word-wrap measured in an explicit font family.
pub fn wrap_text_font(
    r: &mut dyn Renderer,
    text: &str,
    max_width: f32,
    size: f32,
    family: &str,
) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let candidate = if cur.is_empty() {
            word.to_string()
        } else {
            format!("{cur} {word}")
        };
        let w = shape_colored_font(r, &[(candidate.as_str(), [1.0; 4])], size, family, 0.0)
            .map(|s| s.width)
            .unwrap_or(0.0);
        if w <= max_width || cur.is_empty() {
            cur = candidate;
        } else {
            lines.push(std::mem::take(&mut cur));
            cur = word.to_string();
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// Panel body with hairline border and optional header strip.
pub fn draw_panel(
    r: &mut dyn Renderer,
    rect: Rect,
    header_h: f32,
    body: [f32; 4],
    head: [f32; 4],
    border: [f32; 4],
) {
    r.fill_rounded_rect(rect, 6.0, body);
    if header_h > 0.0 {
        r.fill_rounded_rect(Rect::new(rect.x, rect.y, rect.width, header_h), 6.0, head);
        r.fill_rect(
            Rect::new(rect.x, rect.y + header_h - 6.0, rect.width, 6.0),
            head,
        );
        r.fill_rect(
            Rect::new(rect.x + 1.0, rect.y + header_h, rect.width - 2.0, 1.0),
            border,
        );
    }
    r.stroke_rounded_rect(rect, 6.0, border, 1.0);
}

/// Small document glyph for tabs and tree rows.
pub fn draw_doc_icon(r: &mut dyn Renderer, x: f32, cy: f32, color: [f32; 4]) {
    r.stroke_rect(Rect::new(x, cy - 6.0, 9.0, 12.0), color, 1.0);
    r.fill_rect(Rect::new(x + 2.3, cy - 2.8, 4.6, 1.0), color);
    r.fill_rect(Rect::new(x + 2.3, cy + 0.8, 4.6, 1.0), color);
}

/// Folder glyph (tab on top-left, body with a recessed hairline).
pub fn draw_folder_icon(r: &mut dyn Renderer, x: f32, cy: f32, color: [f32; 4], bg: [f32; 4]) {
    r.fill_rect(Rect::new(x, cy - 5.0, 5.5, 2.0), color);
    r.fill_rect(Rect::new(x, cy - 4.0, 12.0, 9.0), color);
    r.fill_rect(Rect::new(x + 1.5, cy - 1.4, 9.0, 1.2), bg);
}

pub fn draw_chevron_down(r: &mut dyn Renderer, cx: f32, cy: f32, color: [f32; 4]) {
    r.draw_line(cx - 3.5, cy - 1.8, cx, cy + 1.8, color, 1.2);
    r.draw_line(cx, cy + 1.8, cx + 3.5, cy - 1.8, color, 1.2);
}

/// CPU chip emblem glyph (4 pins per side, square body, luminous die).
pub fn draw_chip_emblem(r: &mut dyn Renderer, cx: f32, cy: f32, p: &HarnessPalette) {
    let pin = p.emblem_pin;
    let body_half = 8.0_f32;
    for k in 0..4 {
        let off = -6.0 + k as f32 * 4.0;
        r.draw_line(
            cx - body_half - 3.5,
            cy + off,
            cx - body_half,
            cy + off,
            pin,
            1.3,
        );
        r.draw_line(
            cx + body_half,
            cy + off,
            cx + body_half + 3.5,
            cy + off,
            pin,
            1.3,
        );
        r.draw_line(
            cx + off,
            cy - body_half - 3.5,
            cx + off,
            cy - body_half,
            pin,
            1.3,
        );
        r.draw_line(
            cx + off,
            cy + body_half,
            cx + off,
            cy + body_half + 3.5,
            pin,
            1.3,
        );
    }
    r.stroke_rounded_rect(
        Rect::new(
            cx - body_half,
            cy - body_half,
            body_half * 2.0,
            body_half * 2.0,
        ),
        1.5,
        p.emblem_outline,
        1.5,
    );
    r.fill_rounded_rect(Rect::new(cx - 5.2, cy - 5.2, 10.4, 10.4), 1.2, p.emblem_die);
    r.fill_rect(Rect::new(cx - 4.2, cy - 4.2, 8.4, 3.2), p.emblem_sheen);
}

/// Window controls (min / max / close) in compact reference spacing.
pub fn draw_window_controls(r: &mut dyn Renderer, right: f32, cy: f32, _p: &HarnessPalette) {
    let centers = [right - 34.0, right - 17.0, right];
    let ink = [0.90, 0.95, 0.97, 1.0];
    for (i, cx) in centers.iter().enumerate() {
        match i {
            0 => r.draw_line(cx - 4.5, cy, cx + 4.5, cy, ink, 1.5),
            1 => r.stroke_rect(Rect::new(cx - 4.0, cy - 4.0, 8.0, 8.0), ink, 1.4),
            _ => {
                r.draw_line(cx - 4.0, cy - 4.0, cx + 4.0, cy + 4.0, ink, 1.5);
                r.draw_line(cx + 4.0, cy - 4.0, cx - 4.0, cy + 4.0, ink, 1.5);
            }
        }
    }
}

// ── Apocalyptic material helpers (clay / leather / metal) ──────────────

fn hash01(mut n: u32) -> f32 {
    n ^= n >> 16;
    n = n.wrapping_mul(0x7feb_352d);
    n ^= n >> 15;
    n = n.wrapping_mul(0x846c_a68b);
    n ^= n >> 16;
    (n & 0xffff) as f32 / 65535.0
}

/// Full-desktop clay background: warm terracotta gradient with mottled
/// patches, hairline cracks, and dusty highlights.
pub fn draw_clay_background(r: &mut dyn Renderer, rect: Rect, p: &HarnessPalette) {
    r.draw_linear_gradient(
        rect,
        [
            p.clay_hi[0] * 0.98,
            p.clay_hi[1] * 0.98,
            p.clay_hi[2] * 0.98,
            1.0,
        ],
        [p.clay[0] * 0.80, p.clay[1] * 0.80, p.clay[2] * 0.80, 1.0],
        std::f32::consts::FRAC_PI_2,
    );
    // Mottled clay patches.
    for i in 0..90u32 {
        let hx = hash01(i * 3 + 1);
        let hy = hash01(i * 3 + 2);
        let hs = hash01(i * 3 + 3);
        let cx = rect.x + hx * rect.width;
        let cy = rect.y + hy * rect.height;
        let rx = 26.0 + hs * 90.0;
        let ry = 12.0 + hash01(i * 7 + 5) * 36.0;
        let light = (i % 3) == 0;
        let col = if light {
            [
                p.clay_hi[0] * 1.12,
                p.clay_hi[1] * 1.08,
                p.clay_hi[2] * 1.02,
                0.065 + hs * 0.055,
            ]
        } else {
            [
                p.clay_dark[0],
                p.clay_dark[1],
                p.clay_dark[2],
                0.075 + hs * 0.08,
            ]
        };
        r.fill_ellipse(Rect::new(cx - rx, cy - ry, rx * 2.0, ry * 2.0), col);
    }
    // Hairline clay cracks.
    for i in 0..16u32 {
        let sx = rect.x + hash01(i * 11 + 1) * rect.width;
        let sy = rect.y + hash01(i * 11 + 2) * rect.height;
        let len = 40.0 + hash01(i * 11 + 3) * 130.0;
        let ang = (hash01(i * 11 + 4) - 0.5) * 0.9;
        let mut x = sx;
        let mut y = sy;
        for k in 0..6 {
            let step = len / 6.0;
            let a = ang + (hash01(i * 31 + k) - 0.5) * 0.7;
            let nx = x + a.cos() * step;
            let ny = y + a.sin() * step;
            r.draw_line(
                x,
                y,
                nx,
                ny,
                [
                    p.clay_dark[0] * 0.68,
                    p.clay_dark[1] * 0.68,
                    p.clay_dark[2] * 0.68,
                    0.34,
                ],
                1.0,
            );
            x = nx;
            y = ny;
        }
    }
    // Dusty edge vignette.
    r.stroke_rounded_rect(
        rect,
        4.0,
        [p.clay_dark[0], p.clay_dark[1], p.clay_dark[2], 0.55],
        4.0,
    );
}

fn draw_apoc_stitches(r: &mut dyn Renderer, rect: Rect, color: [f32; 4]) {
    let dash = 7.0_f32;
    let gap = 5.0_f32;
    let mut x = rect.x + 9.0;
    while x < rect.x + rect.width - 9.0 {
        let x2 = (x + dash).min(rect.x + rect.width - 9.0);
        r.draw_line(x, rect.y + 5.0, x2, rect.y + 5.0, color, 1.3);
        r.draw_line(
            x,
            rect.y + rect.height - 5.0,
            x2,
            rect.y + rect.height - 5.0,
            color,
            1.3,
        );
        x += dash + gap;
    }
    let mut y = rect.y + 9.0;
    while y < rect.y + rect.height - 9.0 {
        let y2 = (y + dash).min(rect.y + rect.height - 9.0);
        r.draw_line(rect.x + 5.0, y, rect.x + 5.0, y2, color, 1.3);
        r.draw_line(
            rect.x + rect.width - 5.0,
            y,
            rect.x + rect.width - 5.0,
            y2,
            color,
            1.3,
        );
        y += dash + gap;
    }
}

/// Stitched leather card with soft shadow, worn grain, and corner wear.
pub fn draw_leather_card(r: &mut dyn Renderer, rect: Rect, p: &HarnessPalette, radius: f32) {
    let r_rad = radius;
    // Drop shadow.
    r.fill_rounded_rect(
        Rect::new(rect.x + 2.0, rect.y + 3.0, rect.width, rect.height),
        r_rad,
        [0.05, 0.03, 0.02, 0.42],
    );
    // Dark leather edge.
    r.fill_rounded_rect(rect, r_rad, p.leather_deep);
    // Stitched leather face.
    r.fill_rounded_rect(
        Rect::new(
            rect.x + 2.0,
            rect.y + 2.0,
            rect.width - 4.0,
            rect.height - 4.0,
        ),
        (r_rad - 1.0).max(1.0),
        p.leather_dark,
    );
    // Warm leather grain patches.
    for i in 0..26u32 {
        let hx = hash01(i * 5 + rect.x as u32 * 13 + 7);
        let hy = hash01(i * 5 + rect.y as u32 * 11 + 3);
        let hs = hash01(i * 5 + 9);
        let cx = rect.x + 8.0 + hx * (rect.width - 16.0);
        let cy = rect.y + 8.0 + hy * (rect.height - 16.0);
        let rx = 14.0 + hs * 42.0;
        let ry = 6.0 + hs * 15.0;
        let light = i % 2 == 0;
        let col = if light {
            [
                p.leather[0] * 1.10,
                p.leather[1] * 1.06,
                p.leather[2] * 1.02,
                0.10 + hs * 0.05,
            ]
        } else {
            [
                p.leather_deep[0] * 0.9,
                p.leather_deep[1] * 0.9,
                p.leather_deep[2] * 0.9,
                0.12 + hs * 0.06,
            ]
        };
        r.fill_ellipse(Rect::new(cx - rx, cy - ry, rx * 2.0, ry * 2.0), col);
    }
    // Face highlight band.
    r.fill_rounded_rect(
        Rect::new(
            rect.x + 3.0,
            rect.y + 3.0,
            rect.width - 6.0,
            (rect.height * 0.28).min(24.0),
        ),
        (r_rad - 2.0).max(1.0),
        [
            p.leather_light[0],
            p.leather_light[1],
            p.leather_light[2],
            0.14,
        ],
    );
    // Edge strokes.
    r.stroke_rounded_rect(
        rect,
        r_rad,
        [
            p.leather_deep[0],
            p.leather_deep[1],
            p.leather_deep[2],
            0.95,
        ],
        2.0,
    );
    r.stroke_rounded_rect(
        Rect::new(
            rect.x + 2.0,
            rect.y + 2.0,
            rect.width - 4.0,
            rect.height - 4.0,
        ),
        (r_rad - 1.0).max(1.0),
        [
            p.leather_light[0],
            p.leather_light[1],
            p.leather_light[2],
            0.50,
        ],
        1.0,
    );
    draw_apoc_stitches(r, rect, p.stitch);
}

fn draw_apoc_rivet(r: &mut dyn Renderer, x: f32, y: f32, p: &HarnessPalette) {
    r.fill_ellipse(
        Rect::new(x - 3.2, y - 3.2, 6.4, 6.4),
        [
            p.metal_edge_dark[0],
            p.metal_edge_dark[1],
            p.metal_edge_dark[2],
            0.85,
        ],
    );
    r.fill_ellipse(Rect::new(x - 2.4, y - 2.4, 4.8, 4.8), p.brass);
    r.fill_ellipse(Rect::new(x - 1.5, y - 1.7, 2.6, 2.6), p.brass_hi);
}

fn draw_apoc_toggle(r: &mut dyn Renderer, right_x: f32, cy: f32, p: &HarnessPalette) {
    let pill = Rect::new(right_x - 42.0, cy - 8.0, 42.0, 16.0);
    r.fill_rounded_rect(pill, 8.0, p.metal_edge_dark);
    r.fill_rounded_rect(
        Rect::new(
            pill.x + 1.0,
            pill.y + 1.0,
            pill.width - 2.0,
            pill.height - 2.0,
        ),
        7.0,
        p.brass,
    );
    r.fill_rounded_rect(
        Rect::new(pill.x + 2.0, pill.y + 2.0, pill.width - 4.0, 5.0),
        3.0,
        [p.brass_hi[0], p.brass_hi[1], p.brass_hi[2], 0.55],
    );
    for dx in [pill.x + 12.0, pill.x + 29.0] {
        r.fill_ellipse(Rect::new(dx - 4.2, cy - 4.2, 8.4, 8.4), p.brass_lo);
        r.fill_ellipse(Rect::new(dx - 3.2, cy - 3.5, 6.4, 6.4), p.brass_hi);
        r.fill_ellipse(
            Rect::new(dx - 1.6, cy - 2.0, 3.0, 3.0),
            [1.0, 0.96, 0.82, 0.75],
        );
    }
}

/// Lay down a riveted metal card header, returning the inner dark well rect.
pub fn draw_metal_panel(
    r: &mut dyn Renderer,
    rect: Rect,
    p: &HarnessPalette,
    title: &str,
    header_h: f32,
    title_size: f32,
) -> Rect {
    // Shadow.
    r.fill_rounded_rect(
        Rect::new(rect.x + 2.0, rect.y + 3.0, rect.width, rect.height),
        8.0,
        [0.04, 0.03, 0.02, 0.40],
    );
    // Brushed metal body.
    r.fill_rounded_rect(rect, 8.0, p.metal_mid);
    r.fill_rounded_rect(
        Rect::new(
            rect.x + 2.0,
            rect.y + 2.0,
            rect.width - 4.0,
            rect.height * 0.5,
        ),
        6.0,
        [p.metal_hi[0], p.metal_hi[1], p.metal_hi[2], 0.55],
    );
    r.fill_rounded_rect(
        Rect::new(
            rect.x + 2.0,
            rect.y + rect.height * 0.55,
            rect.width - 4.0,
            rect.height * 0.45 - 2.0,
        ),
        6.0,
        [p.metal_lo[0], p.metal_lo[1], p.metal_lo[2], 0.55],
    );
    // Patina / rust flecks.
    for i in 0..14u32 {
        let hx = hash01(i * 9 + rect.x as u32 * 7 + 1);
        let hy = hash01(i * 9 + rect.y as u32 * 5 + 2);
        let hs = hash01(i * 9 + 3);
        let cx = rect.x + 8.0 + hx * (rect.width - 16.0);
        let cy = rect.y + 6.0 + hy * (header_h - 4.0);
        let rr = 3.0 + hs * 10.0;
        r.fill_ellipse(
            Rect::new(cx - rr, cy - rr * 0.45, rr * 2.0, rr * 0.9),
            [p.rust[0], p.rust[1], p.rust[2], 0.10 + hs * 0.08],
        );
    }
    // Header divider shadow.
    r.fill_rect(
        Rect::new(rect.x + 2.0, rect.y + header_h, rect.width - 4.0, 2.0),
        [
            p.metal_edge_dark[0],
            p.metal_edge_dark[1],
            p.metal_edge_dark[2],
            0.75,
        ],
    );
    r.fill_rect(
        Rect::new(rect.x + 2.0, rect.y + header_h - 1.0, rect.width - 4.0, 1.0),
        [
            p.metal_edge_hi[0],
            p.metal_edge_hi[1],
            p.metal_edge_hi[2],
            0.65,
        ],
    );
    // Border bevel + corner rivets.
    r.stroke_rounded_rect(rect, 8.0, p.metal_edge_dark, 2.0);
    r.stroke_rounded_rect(
        Rect::new(
            rect.x + 1.5,
            rect.y + 1.5,
            rect.width - 3.0,
            rect.height - 3.0,
        ),
        7.0,
        [
            p.metal_edge_hi[0],
            p.metal_edge_hi[1],
            p.metal_edge_hi[2],
            0.65,
        ],
        1.0,
    );
    for (dx, dy) in [
        (10.0, 10.0),
        (rect.width - 10.0, 10.0),
        (10.0, rect.height - 10.0),
        (rect.width - 10.0, rect.height - 10.0),
    ] {
        draw_apoc_rivet(r, rect.x + dx, rect.y + dy, p);
    }
    // Title + brass toggle.
    draw_text_font(
        r,
        title,
        rect.x + 14.0,
        rect.y + (header_h - title_size) * 0.5 - 0.5,
        title_size,
        p.header_ink,
        MONO_FAMILY,
    );
    draw_apoc_toggle(r, rect.x + rect.width - 16.0, rect.y + header_h * 0.5, p);

    // Recessed dark well.
    let well = Rect::new(
        rect.x + 11.0,
        rect.y + header_h + 1.0,
        rect.width - 22.0,
        rect.height - header_h - 12.0,
    );
    r.fill_rounded_rect(well, 4.0, p.panel_dark);
    r.fill_rect(
        Rect::new(well.x + 2.0, well.y, well.width - 4.0, 2.0),
        [0.05, 0.05, 0.045, 0.55],
    );
    r.stroke_rounded_rect(
        well,
        4.0,
        [
            p.metal_edge_dark[0],
            p.metal_edge_dark[1],
            p.metal_edge_dark[2],
            0.95,
        ],
        1.3,
    );
    r.stroke_rounded_rect(
        Rect::new(
            well.x + 1.5,
            well.y + 1.5,
            well.width - 3.0,
            well.height - 3.0,
        ),
        3.0,
        [p.metal_hi[0], p.metal_hi[1], p.metal_hi[2], 0.18],
        1.0,
    );
    well
}

fn draw_apoc_button(r: &mut dyn Renderer, rect: Rect, p: &HarnessPalette, label: &str, icon: u8) {
    r.fill_rounded_rect(
        Rect::new(rect.x, rect.y + 1.0, rect.width, rect.height),
        4.0,
        [0.05, 0.04, 0.03, 0.45],
    );
    r.fill_rounded_rect(rect, 4.0, p.metal_mid);
    r.fill_rounded_rect(
        Rect::new(
            rect.x + 1.0,
            rect.y + 1.0,
            rect.width - 2.0,
            rect.height * 0.5,
        ),
        3.0,
        [p.metal_hi[0], p.metal_hi[1], p.metal_hi[2], 0.65],
    );
    r.stroke_rounded_rect(rect, 4.0, p.metal_edge_dark, 1.3);
    r.stroke_rounded_rect(
        Rect::new(
            rect.x + 1.2,
            rect.y + 1.2,
            rect.width - 2.4,
            rect.height - 2.4,
        ),
        3.0,
        [1.0, 0.95, 0.82, 0.35],
        0.8,
    );
    let ix = rect.x + 9.5;
    let iy = rect.y + rect.height * 0.5;
    let ink = p.header_ink;
    match icon {
        0 => {
            // gear
            r.stroke_ellipse(Rect::new(ix - 4.0, iy - 4.0, 8.0, 8.0), ink, 1.4);
            r.fill_ellipse(Rect::new(ix - 1.6, iy - 1.6, 3.2, 3.2), ink);
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::TAU / 8.0;
                r.draw_line(
                    ix + a.cos() * 4.0,
                    iy + a.sin() * 4.0,
                    ix + a.cos() * 6.0,
                    iy + a.sin() * 6.0,
                    ink,
                    1.3,
                );
            }
        }
        1 => {
            // git branch
            r.draw_line(ix - 3.0, iy - 5.0, ix - 3.0, iy + 5.0, ink, 1.4);
            r.draw_line(ix - 3.0, iy, ix + 4.0, iy - 4.0, ink, 1.4);
            for (dx, dy) in [(-3.0, -5.0), (-3.0, 5.0), (4.0, -5.0)] {
                r.fill_ellipse(Rect::new(ix + dx - 2.0, iy + dy - 2.0, 4.0, 4.0), ink);
            }
        }
        _ => {
            // folder
            r.fill_rect(Rect::new(ix - 5.0, iy - 4.5, 4.0, 2.0), ink);
            r.fill_rect(Rect::new(ix - 5.0, iy - 3.5, 10.0, 7.0), ink);
            r.fill_rect(Rect::new(ix - 4.0, iy - 1.5, 8.0, 1.0), p.metal_hi);
        }
    }
    draw_text_font(
        r,
        label,
        rect.x + 19.0,
        rect.y + (rect.height - 9.4) * 0.5,
        9.2,
        ink,
        MONO_FAMILY,
    );
}

fn frame_for(rect: Rect, fallback: Rect) -> Rect {
    if rect.width > 0.0 && rect.height > 0.0 {
        rect
    } else {
        fallback
    }
}

// ── View implementations ─────────────────────────────────────────────────

impl View for LiquidGlassHeader {
    type Body = Self;
    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, r: &mut dyn Renderer, rect: Rect) {
        r.push_vnode(rect, "LiquidGlassHeader");
        let world_origin = r.current_translation();
        let p = &self.palette;
        let win = frame_for(rect, self.rect);
        let h = win.height;
        // Glass gradient.
        r.draw_linear_gradient(
            Rect::new(win.x + 1.0, win.y + 1.0, win.width - 2.0, h - 2.0),
            p.header_top,
            p.header_bottom,
            std::f32::consts::FRAC_PI_2,
        );
        // Volumetric liquid ribbons clipped to the header, fading before controls.
        let hx = win.x + 12.0;
        let ht = win.y + 1.5;
        let hh = 38.0;
        let hw = win.width - 24.0 - 84.0;
        for (rx, rw, amp, freq, phase, core, glow, intensity) in [
            (
                hx,
                hw,
                10.0_f32,
                7.0_f32,
                0.5_f32,
                [0.78, 1.0, 1.0],
                [0.16, 0.56, 0.66],
                0.62_f32,
            ),
            (
                hx,
                hw,
                7.0,
                4.6,
                5.2,
                [0.52, 0.92, 1.0],
                [0.08, 0.32, 0.44],
                0.44,
            ),
            (
                hx + hw * 0.42,
                hw * 0.58,
                6.0,
                6.2,
                2.2,
                [0.95, 0.60, 1.0],
                [0.36, 0.12, 0.44],
                0.42,
            ),
            (
                hx,
                hw * 0.40,
                5.0,
                4.4,
                3.3,
                [0.56, 0.74, 1.0],
                [0.08, 0.14, 0.30],
                0.30,
            ),
        ] {
            r.draw_volumetric_ribbon([rx, ht, rw, hh], amp, freq, phase, core, glow, intensity);
        }
        // Emblem + title.
        let cy = win.y + 26.5;
        draw_chip_emblem(r, win.x + 36.0, cy, p);
        let title_x = win.x + 58.0;
        let title_top = win.y + (h - 16.0) * 0.5;
        draw_text(r, &self.title, title_x, title_top, 16.0, p.text);
        // Accent bars under title.
        let bar_y = win.y + 35.5;
        r.fill_rounded_rect(Rect::new(title_x, bar_y, 64.0, 4.0), 2.0, p.cyan);
        r.fill_rounded_rect(Rect::new(title_x + 72.0, bar_y, 60.0, 4.0), 2.0, p.magenta);
        r.fill_rounded_rect(
            Rect::new(title_x + 140.0, bar_y, 38.0, 4.0),
            2.0,
            p.title_bar_muted,
        );

        // Search field with keycap + vector command symbol.
        let search = Rect::new(win.x + 440.0, win.y + 13.0, 438.0, 32.0);
        r.fill_rounded_rect(search, 8.0, p.search_bg);
        r.stroke_rounded_rect(search, 8.0, p.search_border, 1.1);
        r.fill_rounded_rect(
            Rect::new(search.x + 10.0, search.y + 7.0, 36.0, 18.0),
            4.0,
            p.keycap_bg,
        );
        let gx = search.x + 17.0;
        let gy = search.y + 11.0;
        r.stroke_rect(Rect::new(gx, gy, 6.0, 6.0), p.text_dim, 0.9);
        for (ox, oy) in [(0.0, 0.0), (6.0, 0.0), (0.0, 6.0), (6.0, 6.0)] {
            r.stroke_ellipse(
                Rect::new(gx + ox - 1.5, gy + oy - 1.5, 3.0, 3.0),
                p.text_dim,
                0.9,
            );
        }
        draw_text_centered(r, "K", search.x + 34.0, search.y + 16.0, 11.5, p.text_dim);
        draw_text(
            r,
            &self.search_placeholder,
            search.x + 50.0,
            search.y + 12.5,
            12.5,
            p.text_dim,
        );

        // Window controls on calm dark glass.
        draw_window_controls(r, win.x + win.width - 29.0, win.y + 32.0, p);
        if self.on_window_close.is_some() {
            let cb = self.on_window_close.clone();
            let close = Rect::new(win.x + win.width - 44.0, win.y + 20.0, 30.0, 24.0)
                .offset(world_origin.x, world_origin.y);
            r.register_handler(
                "pointerclick",
                Arc::new(move |event| {
                    if let cvkg_core::Event::PointerClick { x, y, .. } = event
                        && close.contains(x, y)
                        && let Some(cb) = &cb
                    {
                        cb();
                    }
                }),
            );
        }
        r.pop_vnode();
    }
}

impl View for HarnessTabStrip {
    type Body = Self;
    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, r: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let strip = frame_for(rect, self.rect);
        if p.style == HarnessStyle::Apocalyptic {
            render_apocalyptic_tabs(self, r, strip);
            return;
        }
        // Tab-row background and bottom hairline.
        r.fill_rect(strip, p.tabrow);
        r.fill_rect(
            Rect::new(strip.x, strip.y + strip.height - 1.0, strip.width, 1.0),
            p.border,
        );
        let ty = strip.y + 17.5;
        let size = self.font_size;
        let text_top = ty - 7.0;
        let mut cursor = strip.x + 58.0;
        for (i, tab) in self.tabs.iter().enumerate() {
            let icon_x = if i < self.tab_x.len() {
                strip.x + self.tab_x[i]
            } else {
                cursor
            };
            let active = i == self.selected;
            let tw = shape_colored(r, &[(tab.as_str(), p.text)], size)
                .map(|s| s.width)
                .unwrap_or(60.0);
            if active {
                let pill = Rect::new(icon_x - 13.0, strip.y + 4.0, tw + 64.0, 24.0);
                r.fill_rounded_rect(pill, 5.0, p.tab_active_bg);
                r.fill_rounded_rect(
                    Rect::new(
                        pill.x + 3.0,
                        pill.y + pill.height - 3.0,
                        pill.width - 6.0,
                        2.0,
                    ),
                    1.0,
                    p.cyan,
                );
            }
            draw_doc_icon(
                r,
                icon_x,
                ty - 0.5,
                if active { p.cyan } else { p.text_dim },
            );
            let text_x = icon_x + 19.0;
            let label_col = if active {
                p.text
            } else {
                [0.74, 0.82, 0.86, 1.0]
            };
            draw_text(r, tab, text_x, text_top, size, label_col);
            if active {
                let sx = text_x + tw + 10.0;
                let sy = ty - 0.5;
                r.draw_line(sx - 4.0, sy, sx + 4.0, sy, p.cyan, 1.2);
                r.draw_line(sx, sy - 4.0, sx, sy + 4.0, p.cyan, 1.2);
                r.draw_line(sx - 2.0, sy - 2.0, sx + 2.0, sy + 2.0, p.cyan, 0.9);
                r.draw_line(sx + 2.0, sy - 2.0, sx - 2.0, sy + 2.0, p.cyan, 0.9);
            }
            cursor = icon_x + tw + 62.0;
        }
        // Right-aligned status runs.
        let runs: Vec<(&str, [f32; 4])> = self
            .status
            .iter()
            .map(|s| (s.text.as_str(), s.color.resolve(p)))
            .collect();
        let right = strip.x + strip.width - 22.0;
        if let Some(sh) = shape_colored(r, &runs, self.status_font_size) {
            let sx = right - sh.width;
            let top = strip.y + 12.0;
            r.draw_shaped_text(
                &sh,
                sx.round(),
                (top - self.status_font_size * 0.25).round(),
            );
        }
    }
}

impl View for HarnessActivityRail {
    type Body = Self;
    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, r: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let rail = frame_for(rect, self.rect);
        let rcx = rail.x + rail.width * 0.5;
        // Active tile: raised glass band with a cyan edge rule.
        let active_y = rail.y + 17.0;
        let tile = Rect::new(rail.x - 1.0, active_y - 19.0, rail.width + 4.0, 38.0);
        r.fill_rounded_rect(tile, 4.0, p.tab_active_bg);
        r.fill_rect(
            Rect::new(rail.x - 1.0, tile.y + 1.0, 2.0, tile.height - 2.0),
            p.cyan,
        );
        for i in 0..5 {
            let iy = rail.y + 17.0 + i as f32 * 36.0;
            let active = i == self.active;
            let col = if active { p.text } else { p.text_dim };
            match i {
                0 => {
                    // Two overlapping file sheets.
                    r.stroke_rounded_rect(
                        Rect::new(rcx - 10.0, iy - 10.0, 12.0, 14.0),
                        2.0,
                        col,
                        1.5,
                    );
                    r.stroke_rounded_rect(
                        Rect::new(rcx - 2.0, iy - 6.0, 12.0, 14.0),
                        2.0,
                        col,
                        1.5,
                    );
                    r.draw_line(rcx + 1.0, iy - 1.0, rcx + 6.0, iy - 1.0, col, 1.2);
                    r.draw_line(rcx + 1.0, iy + 2.0, rcx + 6.0, iy + 2.0, col, 1.2);
                }
                1 => {
                    r.stroke_ellipse(Rect::new(rcx - 9.0, iy - 10.0, 14.0, 14.0), col, 1.6);
                    r.draw_line(rcx + 3.5, iy + 3.5, rcx + 10.0, iy + 10.0, col, 1.6);
                }
                2 => {
                    r.draw_line(rcx - 3.0, iy - 8.0, rcx - 3.0, iy + 8.0, col, 1.4);
                    r.draw_line(rcx - 3.0, iy, rcx + 7.0, iy - 6.0, col, 1.4);
                    for (dx, dy) in [(-3.0, -9.0), (-3.0, 9.0), (7.0, -7.0)] {
                        r.stroke_ellipse(
                            Rect::new(rcx + dx - 3.0, iy + dy - 3.0, 6.0, 6.0),
                            col,
                            1.3,
                        );
                    }
                }
                3 => {
                    // Run triangle over a bug marker.
                    r.draw_line(rcx - 6.0, iy - 9.0, rcx + 8.0, iy - 2.0, col, 1.5);
                    r.draw_line(rcx + 8.0, iy - 2.0, rcx - 6.0, iy + 5.0, col, 1.5);
                    r.draw_line(rcx - 6.0, iy + 5.0, rcx - 6.0, iy - 9.0, col, 1.5);
                    r.stroke_rounded_rect(
                        Rect::new(rcx - 12.0, iy + 3.0, 10.0, 8.0),
                        3.0,
                        col,
                        1.2,
                    );
                    for k in 0..4 {
                        let a = k as f32 * std::f32::consts::TAU / 4.0 + 0.6;
                        r.draw_line(
                            rcx - 7.0 + a.cos() * 5.5,
                            iy + 7.0 + a.sin() * 5.5,
                            rcx - 7.0 + a.cos() * 8.0,
                            iy + 7.0 + a.sin() * 8.0,
                            col,
                            1.1,
                        );
                    }
                }
                _ => {
                    for (dx, dy, s) in [
                        (-10.0, -8.0, 8.0),
                        (0.0, -8.0, 7.0),
                        (-10.0, 2.0, 8.0),
                        (-1.0, 2.0, 9.0),
                    ] {
                        r.stroke_rounded_rect(Rect::new(rcx + dx, iy + dy, s, s), 2.0, col, 1.5);
                    }
                }
            }
        }
        // Quiet bottom-rail account + settings icons.
        let quiet = p.rail_quiet;
        let acc_y = rail.y + rail.height - 46.0;
        r.stroke_ellipse(Rect::new(rcx - 8.0, acc_y - 8.0, 16.0, 16.0), quiet, 1.3);
        r.fill_ellipse(Rect::new(rcx - 3.0, acc_y - 5.0, 6.0, 6.0), quiet);
        let gear_y = rail.y + rail.height - 18.0;
        r.stroke_ellipse(Rect::new(rcx - 6.0, gear_y - 6.0, 12.0, 12.0), quiet, 1.3);
        r.fill_ellipse(Rect::new(rcx - 2.0, gear_y - 2.0, 4.0, 4.0), quiet);
        for k in 0..8 {
            let a = k as f32 * std::f32::consts::TAU / 8.0;
            r.draw_line(
                rcx + a.cos() * 6.5,
                gear_y + a.sin() * 6.5,
                rcx + a.cos() * 9.5,
                gear_y + a.sin() * 9.5,
                quiet,
                1.2,
            );
        }
    }
}

impl View for HarnessTreePanel {
    type Body = Self;
    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, r: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let web = frame_for(rect, self.rect);
        if p.style == HarnessStyle::Apocalyptic {
            render_apocalyptic_tree(self, r, web);
            return;
        }
        draw_panel(r, web, 24.0, p.panel, p.head_strip, p.border);
        draw_text(r, &self.title, web.x + 10.0, web.y + 7.0, 13.2, p.text);
        let row_h = 20.2;
        let row0_cy = web.y + 36.5;
        for (i, item) in self.items.iter().enumerate() {
            let cy = row0_cy + i as f32 * row_h;
            let indent = item.depth as f32 * 20.0;
            let row = Rect::new(web.x + 4.0, cy - row_h * 0.5, web.width - 8.0, row_h);
            if item.selected {
                r.fill_rounded_rect(row, 3.0, p.selected_row);
                r.fill_rect(Rect::new(row.x, row.y + 1.0, 2.0, row.height - 2.0), p.cyan);
            }
            let ix = row.x + 10.0 + indent;
            if item.is_folder {
                if item.expanded {
                    draw_chevron_down(r, ix, cy, p.text_dim);
                }
                draw_folder_icon(
                    r,
                    ix + 8.0,
                    cy,
                    if item.selected { p.cyan } else { p.folder },
                    p.panel,
                );
            } else {
                draw_doc_icon(
                    r,
                    ix + 8.0,
                    cy,
                    if item.selected { p.cyan } else { p.text_dim },
                );
            }
            let col = if item.selected {
                p.selected_text
            } else {
                p.text
            };
            draw_text(r, &item.name, ix + 27.0, cy - 5.5, 13.8, col);
        }
        // Agents dock.
        if !self.agents.is_empty() {
            let dock = Rect::new(
                web.x + 4.0,
                web.y + web.height - 101.0,
                web.width - 8.0,
                97.0,
            );
            r.fill_rounded_rect(dock, 5.0, p.dock_bg);
            r.stroke_rounded_rect(dock, 5.0, p.border, 1.0);
            draw_text(
                r,
                "ACTIVE AGENTS",
                dock.x + 10.0,
                dock.y + 8.0,
                13.2,
                p.text,
            );
            r.fill_rect(
                Rect::new(dock.x + 8.0, dock.y + 27.0, dock.width - 16.0, 1.0),
                p.border,
            );
            for (i, (name, state, col)) in self.agents.iter().enumerate() {
                let top = dock.y + 33.0 + i as f32 * 20.4;
                let c = col.resolve(p);
                r.fill_ellipse(Rect::new(dock.x + 10.0, top + 3.0, 6.0, 6.0), c);
                draw_text(r, name, dock.x + 23.0, top, 13.2, p.text);
                draw_text_right(r, state, dock.x + dock.width - 9.0, top, 13.0, c);
            }
        }
    }
}

impl View for HarnessAgentPopover {
    type Body = Self;
    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, r: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let pop = frame_for(rect, self.rect);
        if p.style == HarnessStyle::Apocalyptic {
            render_apocalyptic_popover(self, r, pop);
            return;
        }
        for k in 0..4 {
            r.fill_rounded_rect(
                Rect::new(
                    pop.x - k as f32,
                    pop.y - k as f32,
                    pop.width + k as f32 * 2.0,
                    pop.height + k as f32 * 2.0,
                ),
                10.0 + k as f32,
                [
                    p.popover_glow[0],
                    p.popover_glow[1],
                    p.popover_glow[2],
                    0.035,
                ],
            );
        }
        r.fill_rounded_rect(pop, 8.0, p.popover_bg);
        r.stroke_rounded_rect(pop, 8.0, p.popover_border, 1.2);
        // Title with 4-point star centered on title optical ink center.
        let sx = pop.x + 18.0;
        let sy = pop.y + 15.0;
        for (dx, dy) in [(5.0, 0.0), (0.0, 5.0), (3.2, 3.2), (3.2, -3.2)] {
            r.draw_line(sx - dx, sy - dy, sx + dx, sy + dy, p.cyan_hot, 1.1);
        }
        r.draw_line(sx - 2.0, sy - 2.0, sx + 2.0, sy + 2.0, p.cyan_hot, 0.9);
        r.draw_line(sx + 2.0, sy - 2.0, sx - 2.0, sy + 2.0, p.cyan_hot, 0.9);
        draw_text(r, &self.title, pop.x + 31.0, pop.y + 10.0, 14.2, p.cyan_hot);
        // Vector-icon chips.
        let chip_y = pop.y + 28.0;
        let chip_h = 22.0;
        let mut chip_x = pop.x + 6.0;
        for (i, label) in self.chips.iter().enumerate() {
            let green = i == 3;
            let ink = if green { p.green } else { p.text };
            let border = if green { p.green } else { p.cyan };
            let fill = if green {
                p.chip_fill_green
            } else if i == 0 {
                p.chip_fill_accept
            } else {
                p.chip_fill
            };
            let tw = shape_colored(r, &[(label.as_str(), ink)], 12.0)
                .map(|s| s.width)
                .unwrap_or(56.0);
            let cw = tw + 36.0;
            let chip = Rect::new(chip_x, chip_y, cw, chip_h);
            r.fill_rounded_rect(chip, 5.0, fill);
            r.stroke_rounded_rect(chip, 5.0, [border[0], border[1], border[2], 0.9], 1.0);
            let ix = chip.x + 12.0;
            let iy = chip_y + chip_h * 0.5;
            match i {
                0 | 3 => {
                    r.draw_line(ix - 3.0, iy, ix - 0.5, iy + 3.0, ink, 1.4);
                    r.draw_line(ix - 0.5, iy + 3.0, ix + 4.0, iy - 3.0, ink, 1.4);
                }
                1 => {
                    r.stroke_ellipse(Rect::new(ix - 4.0, iy - 4.0, 8.0, 8.0), ink, 1.2);
                    r.draw_line(ix + 1.0, iy - 5.0, ix + 4.6, iy - 3.4, ink, 1.2);
                    r.draw_line(ix + 4.6, iy - 3.4, ix + 1.4, iy - 1.2, ink, 1.2);
                }
                _ => {
                    r.draw_line(ix, iy - 4.0, ix + 4.0, iy, ink, 1.3);
                    r.draw_line(ix + 4.0, iy, ix, iy + 4.0, ink, 1.3);
                    r.draw_line(ix, iy + 4.0, ix - 4.0, iy, ink, 1.3);
                    r.draw_line(ix - 4.0, iy, ix, iy - 4.0, ink, 1.3);
                }
            }
            if let Some(sh) = shape_colored(r, &[(label.as_str(), ink)], 12.0) {
                let top = chip_y + chip_h * 0.5 - 6.0;
                r.draw_shaped_text(&sh, (chip.x + 23.0).floor(), (top - 12.0 * 0.25).floor());
            }
            chip_x += cw + 8.0;
        }
    }
}

impl View for HarnessCodeEditor {
    type Body = Self;
    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, r: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let ed = frame_for(rect, self.rect);
        if p.style == HarnessStyle::Apocalyptic {
            render_apocalyptic_editor(self, r, ed);
            return;
        }
        draw_panel(r, ed, 24.0, p.panel, p.head_strip, p.border);
        draw_text(r, &self.title, ed.x + 12.0, ed.y + 7.0, 12.8, p.text_dim);
        // Expand glyph top-right.
        {
            let ex = ed.x + ed.width - 25.0;
            let ey = ed.y + 15.0;
            r.draw_line(ex, ey, ex + 8.0, ey - 6.0, p.text_dim, 1.1);
            r.draw_line(ex + 4.0, ey - 6.0, ex + 8.0, ey - 6.0, p.text_dim, 1.1);
            r.draw_line(ex + 8.0, ey - 2.0, ex + 8.0, ey - 6.0, p.text_dim, 1.1);
        }
        let code_x = ed.x + 54.0;
        let num_right = ed.x + 28.0;
        let diff_x = code_x - 11.0;
        let size = self.font_size;
        let code_top0 = ed.y + 34.5;
        for (i, line) in self.lines.iter().enumerate() {
            let top = code_top0 + i as f32 * self.line_height;
            let row = Rect::new(ed.x + 2.0, top - 2.4, ed.width - 4.0, self.line_height);
            match line.diff {
                Some('+') => {
                    r.fill_rect(row, p.diff_add_bg);
                    r.fill_rect(Rect::new(row.x, row.y, 2.0, row.height), p.diff_add_gutter);
                }
                Some('-') => {
                    r.fill_rect(row, p.diff_del_bg);
                    r.fill_rect(Rect::new(row.x, row.y, 2.0, row.height), p.diff_del_gutter);
                }
                _ => {}
            }
            draw_text_right(
                r,
                &line.number.to_string(),
                num_right,
                top,
                13.4,
                p.line_num,
            );
            match line.diff {
                Some('+') => draw_text(r, "+", diff_x, top, 15.0, p.diff_add_gutter),
                Some('-') => draw_text(r, "-", diff_x, top, 15.0, p.diff_del_gutter),
                _ => 0.0,
            };
            let runs: Vec<(&str, [f32; 4])> = line
                .runs
                .iter()
                .map(|(s, c)| {
                    let col = if line.diff == Some('+') {
                        p.diff_add_txt
                    } else if line.diff == Some('-') {
                        p.diff_del_txt
                    } else {
                        c.resolve(p)
                    };
                    (s.as_str(), col)
                })
                .collect();
            draw_runs_spaced(r, &runs, code_x, top, size, size * 0.06);
        }
        if let Some(pop) = &self.popover {
            pop.render(r, pop.rect);
        }
    }
}

impl View for HarnessStatusBar {
    type Body = Self;
    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, r: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let foot = frame_for(rect, self.rect);
        if p.style == HarnessStyle::Apocalyptic {
            render_apocalyptic_footer(self, r, foot);
            return;
        }
        r.fill_rect(foot, p.footer);
        r.fill_rect(Rect::new(foot.x, foot.y, foot.width, 1.0), p.footer_line);
        let top = foot.y + 8.5;
        let left: Vec<(&str, [f32; 4])> = self
            .left
            .iter()
            .map(|s| (s.text.as_str(), s.color.resolve(p)))
            .collect();
        draw_runs(r, &left, foot.x + 19.0, top, 13.2);
        let right: Vec<(&str, [f32; 4])> = self
            .right
            .iter()
            .map(|s| (s.text.as_str(), s.color.resolve(p)))
            .collect();
        if let Some(sh) = shape_colored(r, &right, 13.2) {
            r.draw_shaped_text(
                &sh,
                (foot.x + foot.width - 19.0 - sh.width).round(),
                (top - 13.2 * 0.25).round(),
            );
        }
    }
}

impl View for HarnessAiChatDock {
    type Body = Self;
    fn body(self) -> Self::Body {
        self
    }

    fn render(&self, r: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let dock = frame_for(rect, self.rect);
        // Floating shadow / glow halo.
        for k in 0..4 {
            let g = k as f32;
            r.stroke_rounded_rect(
                Rect::new(
                    dock.x - g * 1.5,
                    dock.y - g * 1.2 + 3.0,
                    dock.width + g * 3.0,
                    dock.height + g * 2.4,
                ),
                10.0 + g,
                [0.20, 0.62, 0.72, 0.055 - g * 0.011],
                2.0,
            );
        }
        r.fill_rounded_rect(dock, 10.0, p.chat_dock_bg);
        r.stroke_rounded_rect(dock, 10.0, p.chat_dock_border, 1.2);

        // Header band.
        let header_h = 27.0;
        let header = Rect::new(dock.x + 1.0, dock.y + 1.0, dock.width - 2.0, header_h);
        r.fill_rounded_rect(header, 9.0, p.chat_header_bg);
        r.fill_rect(
            Rect::new(header.x, header.y + header_h - 8.0, header.width, 8.0),
            p.chat_header_bg,
        );
        r.fill_rect(
            Rect::new(dock.x + 1.0, dock.y + header_h + 1.0, dock.width - 2.0, 1.0),
            p.border,
        );

        draw_sparkle(r, dock.x + 18.0, dock.y + 14.5, 5.5, p.cyan_hot);
        draw_text_spaced(
            r,
            &self.title,
            dock.x + 31.0,
            dock.y + 8.0,
            12.8,
            p.text,
            12.8 * 0.05,
        );
        // Right-aligned model + online indicator.
        draw_text_right(
            r,
            &self.model,
            dock.x + dock.width - 14.0,
            dock.y + 8.5,
            12.0,
            p.text_dim,
        );
        let dot_x = dock.x + dock.width
            - 27.0
            - shape_colored(r, &[(self.model.as_str(), p.text_dim)], 12.0)
                .map(|s| s.width)
                .unwrap_or(90.0);
        let dot_col = if self.online { p.green } else { p.text_dim };
        r.fill_ellipse(
            Rect::new(dot_x - 2.0, dock.y + 11.5, 6.0, 6.0),
            [dot_col[0], dot_col[1], dot_col[2], 0.22],
        );
        r.fill_ellipse(Rect::new(dot_x, dock.y + 13.5, 3.5, 3.5), dot_col);

        // Conversation area between header and input bar.
        let input_h = 30.0;
        let conv_top = dock.y + header_h + 9.0;
        let conv_bottom = dock.y + dock.height - input_h - 11.0;
        let mut y = conv_top;
        let body_size = 12.2;
        let line_h = 14.0;
        for msg in &self.messages {
            let max_text_w = dock.width * 0.68;
            let ws = body_size * 0.055;
            let lines = wrap_text_spaced(r, &msg.text, max_text_w, body_size, ws);
            let text_w = lines
                .iter()
                .map(|l| {
                    shape_colored(r, &[(l.as_str(), p.text)], body_size)
                        .map(|s| s.width)
                        .unwrap_or(0.0)
                })
                .fold(0.0_f32, f32::max);
            match msg.role {
                ChatRole::User => {
                    let bw = text_w + 22.0;
                    let bh = lines.len() as f32 * line_h + 10.0;
                    if y + bh > conv_bottom {
                        break;
                    }
                    let bubble = Rect::new(dock.x + dock.width - 14.0 - bw, y, bw, bh);
                    r.fill_rounded_rect(bubble, 7.0, p.chat_user_bg);
                    r.fill_rounded_rect(
                        Rect::new(
                            bubble.x + bubble.width - 4.0,
                            bubble.y + 4.0,
                            3.0,
                            bubble.height - 8.0,
                        ),
                        1.5,
                        p.cyan,
                    );
                    for (li, line) in lines.iter().enumerate() {
                        draw_text_spaced(
                            r,
                            line,
                            bubble.x + 11.0,
                            bubble.y + 5.0 + li as f32 * line_h,
                            body_size,
                            p.text,
                            ws,
                        );
                    }
                    y += bh + 7.0;
                }
                ChatRole::Agent => {
                    // Avatar chip.
                    let ax = dock.x + 15.0;
                    let ay = y + 2.0;
                    r.fill_rounded_rect(Rect::new(ax, ay, 18.0, 18.0), 5.0, p.chat_agent_bg);
                    r.stroke_rounded_rect(
                        Rect::new(ax, ay, 18.0, 18.0),
                        5.0,
                        [p.cyan[0], p.cyan[1], p.cyan[2], 0.6],
                        0.9,
                    );
                    draw_sparkle(r, ax + 9.0, ay + 9.0, 4.0, p.cyan_hot);
                    let bw = text_w + 22.0;
                    let bh = lines.len() as f32 * line_h + 10.0;
                    if y + bh > conv_bottom {
                        break;
                    }
                    let bubble = Rect::new(dock.x + 40.0, y, bw, bh);
                    r.fill_rounded_rect(bubble, 7.0, p.chat_agent_bg);
                    r.fill_rounded_rect(
                        Rect::new(bubble.x, bubble.y + 4.0, 3.0, bubble.height - 8.0),
                        1.5,
                        p.magenta,
                    );
                    for (li, line) in lines.iter().enumerate() {
                        let col = if line.starts_with('`') {
                            p.cyan_hot
                        } else {
                            p.text
                        };
                        draw_text_spaced(
                            r,
                            line,
                            bubble.x + 11.0,
                            bubble.y + 5.0 + li as f32 * line_h,
                            body_size,
                            col,
                            ws,
                        );
                    }
                    y += bh + 5.0;
                    if !self.status_line.is_empty() && y + 12.0 <= conv_bottom {
                        draw_sparkle(r, dock.x + 47.0, y + 5.0, 3.2, p.green);
                        draw_text_spaced(
                            r,
                            &self.status_line,
                            dock.x + 55.0,
                            y,
                            11.4,
                            p.green,
                            11.4 * 0.055,
                        );
                        y += 15.0;
                    }
                }
            }
        }

        // Prompt input bar.
        let input = Rect::new(
            dock.x + 12.0,
            dock.y + dock.height - input_h - 9.0,
            dock.width - 24.0,
            input_h,
        );
        r.fill_rounded_rect(input, 7.0, p.chat_input_bg);
        r.stroke_rounded_rect(input, 7.0, [p.cyan[0], p.cyan[1], p.cyan[2], 0.45], 1.0);
        draw_text(r, ">", input.x + 11.0, input.y + 9.0, 12.6, p.cyan);
        draw_text_spaced(
            r,
            &self.input_placeholder,
            input.x + 25.0,
            input.y + 9.0,
            12.0,
            p.text_dim,
            12.0 * 0.05,
        );
        // Send button.
        let send = Rect::new(
            input.x + input.width - 32.0,
            input.y + 4.0,
            27.0,
            input.height - 8.0,
        );
        r.fill_rounded_rect(
            send,
            5.0,
            [p.cyan[0] * 0.30, p.cyan[1] * 0.30, p.cyan[2] * 0.30, 1.0],
        );
        r.stroke_rounded_rect(send, 5.0, [p.cyan[0], p.cyan[1], p.cyan[2], 0.85], 1.0);
        let scx = send.x + send.width * 0.5;
        let scy = send.y + send.height * 0.5;
        r.draw_line(scx - 4.0, scy + 3.5, scx + 4.0, scy - 4.0, p.cyan_hot, 1.5);
        r.draw_line(scx + 0.5, scy - 4.0, scx + 4.0, scy - 4.0, p.cyan_hot, 1.5);
        r.draw_line(scx + 4.0, scy - 0.5, scx + 4.0, scy - 4.0, p.cyan_hot, 1.5);
    }
}

// ── Apocalyptic component renderers ─────────────────────────────────────

fn render_apocalyptic_tree(panel: &HarnessTreePanel, r: &mut dyn Renderer, web: Rect) {
    let p = &panel.palette;
    let well = draw_metal_panel(r, web, p, &panel.title, 30.0, 13.2);
    let row_h = 23.8_f32;
    let row0_cy = well.y + 22.5;
    for (i, item) in panel.items.iter().enumerate() {
        let cy = row0_cy + i as f32 * row_h;
        let indent = item.depth as f32 * 19.0;
        let row = Rect::new(
            well.x + 6.0,
            cy - row_h * 0.5 + 1.0,
            well.width - 12.0,
            row_h - 2.0,
        );
        if item.selected {
            r.fill_rounded_rect(row, 4.0, p.selected_row);
            r.fill_rounded_rect(
                Rect::new(row.x + 2.0, row.y + 1.5, row.width - 4.0, row.height * 0.42),
                3.0,
                [p.clay_hi[0], p.clay_hi[1], p.clay_hi[2], 0.35],
            );
            r.stroke_rounded_rect(
                row,
                4.0,
                [p.brass_hi[0], p.brass_hi[1], p.brass_hi[2], 0.45],
                1.0,
            );
        }
        let ix = row.x + 10.0 + indent;
        if item.is_folder {
            if item.expanded {
                draw_chevron_down(r, ix, cy, p.text_dim);
            }
            draw_folder_icon(
                r,
                ix + 9.0,
                cy,
                if item.selected {
                    p.gold
                } else {
                    [0.74, 0.69, 0.60, 1.0]
                },
                p.panel_dark,
            );
        } else {
            draw_doc_icon(
                r,
                ix + 9.0,
                cy,
                if item.selected {
                    p.gold
                } else {
                    [0.82, 0.78, 0.69, 1.0]
                },
            );
        }
        let col = if item.selected {
            p.selected_text
        } else {
            p.warm_text
        };
        draw_text_font(r, &item.name, ix + 30.0, cy - 5.5, 12.8, col, MONO_FAMILY);
    }
}

fn render_apocalyptic_tabs(strip: &HarnessTabStrip, r: &mut dyn Renderer, rect: Rect) {
    let p = &strip.palette;
    let size = 11.8_f32;
    let mut cursor = rect.x + 14.0;
    for (i, tab) in strip.tabs.iter().enumerate() {
        let left = if i < strip.tab_x.len() {
            rect.x + strip.tab_x[i]
        } else {
            cursor
        };
        let active = i == strip.selected;
        let tw = shape_colored_font(r, &[(tab.as_str(), p.warm_text)], size, MONO_FAMILY, 0.0)
            .map(|s| s.width)
            .unwrap_or(100.0);
        let w = tw + 54.0;
        let (ty, th) = if active {
            (rect.y + 1.0, 31.0)
        } else {
            (rect.y + 4.0, 28.0)
        };
        let tab_rect = Rect::new(left, ty, w, th);
        if active {
            r.fill_rounded_rect(tab_rect, 5.0, p.clay);
            r.fill_rounded_rect(
                Rect::new(
                    tab_rect.x + 2.0,
                    tab_rect.y + 1.0,
                    tab_rect.width - 4.0,
                    tab_rect.height * 0.48,
                ),
                4.0,
                [p.clay_hi[0], p.clay_hi[1], p.clay_hi[2], 0.80],
            );
            r.fill_rect(
                Rect::new(
                    tab_rect.x + 2.0,
                    tab_rect.y + tab_rect.height - 3.0,
                    tab_rect.width - 4.0,
                    3.0,
                ),
                [p.clay[0], p.clay[1], p.clay[2], 1.0],
            );
            r.stroke_rounded_rect(tab_rect, 5.0, p.brass_hi, 1.2);
        } else {
            r.fill_rounded_rect(tab_rect, 5.0, [0.215, 0.215, 0.205, 1.0]);
            r.fill_rounded_rect(
                Rect::new(
                    tab_rect.x + 2.0,
                    tab_rect.y + 1.0,
                    tab_rect.width - 4.0,
                    tab_rect.height * 0.45,
                ),
                4.0,
                [0.30, 0.30, 0.28, 0.55],
            );
            r.stroke_rounded_rect(tab_rect, 5.0, [0.10, 0.10, 0.09, 0.9], 1.2);
        }
        let icon_x = left + 10.0;
        let cy = ty + th * 0.5 - 0.5;
        draw_doc_icon(r, icon_x, cy, if active { p.gold } else { p.warm_dim });
        let label_x = icon_x + 15.0;
        draw_text_font(
            r,
            tab,
            label_x,
            cy - 6.0,
            size,
            if active { p.selected_text } else { p.warm_dim },
            MONO_FAMILY,
        );
        if active {
            // Sparkle star before the close glyph.
            let sx = label_x + tw + 8.0;
            for (dx, dy) in [(4.0, 0.0), (0.0, 4.0), (2.4, 2.4), (2.4, -2.4)] {
                r.draw_line(sx - dx, cy - dy, sx + dx, cy + dy, p.selected_text, 1.1);
            }
        }
        // Close glyph at the tab's right edge.
        let cx = left + w - 13.0;
        let ccy = cy;
        r.draw_line(
            cx - 3.5,
            ccy - 3.5,
            cx + 3.5,
            ccy + 3.5,
            if active { p.selected_text } else { p.warm_dim },
            1.4,
        );
        r.draw_line(
            cx + 3.5,
            ccy - 3.5,
            cx - 3.5,
            ccy + 3.5,
            if active { p.selected_text } else { p.warm_dim },
            1.4,
        );
        cursor = left + w + 4.0;
    }
}

fn render_apocalyptic_editor(ed: &HarnessCodeEditor, r: &mut dyn Renderer, rect: Rect) {
    let p = &ed.palette;
    // Dark editor well.
    r.fill_rounded_rect(rect, 3.0, p.panel_inset);
    let bc_h = 21.0;
    r.fill_rect(Rect::new(rect.x, rect.y, rect.width, bc_h), p.panel_dark);
    r.fill_rect(
        Rect::new(rect.x, rect.y + bc_h - 1.0, rect.width, 1.0),
        [p.leather_dark[0], p.leather_dark[1], p.leather_dark[2], 0.9],
    );
    // Breadcrumb parts, final file token highlighted in gold.
    let parts: Vec<&str> = ed.title.split('›').map(|s| s.trim()).collect();
    let mut bx = rect.x + 12.0;
    for (i, part) in parts.iter().enumerate() {
        let last = i + 1 == parts.len();
        let color = if last { p.gold } else { p.warm_dim };
        if last {
            draw_doc_icon(r, bx, rect.y + bc_h * 0.5, p.gold);
            bx += 14.0;
        }
        bx += draw_text_font(r, part, bx, rect.y + 4.5, 11.4, color, MONO_FAMILY);
        if !last {
            bx += 5.0;
            bx += draw_text_font(r, "›", bx, rect.y + 4.5, 11.4, p.warm_dim, MONO_FAMILY);
            bx += 5.0;
        }
    }
    // Code body.
    let code_x = rect.x + 68.0;
    let num_right = rect.x + 34.0;
    let diff_x = rect.x + 45.0;
    let size = ed.font_size;
    let top0 = rect.y + bc_h + 12.0;
    for (i, line) in ed.lines.iter().enumerate() {
        let top = top0 + i as f32 * ed.line_height;
        let row = Rect::new(rect.x + 1.0, top - 2.4, rect.width - 18.0, ed.line_height);
        match line.diff {
            Some('+') => {
                r.fill_rect(row, p.diff_add_bg);
                r.fill_rect(
                    Rect::new(row.x, row.y, 3.0, row.height),
                    [
                        p.diff_add_gutter[0],
                        p.diff_add_gutter[1],
                        p.diff_add_gutter[2],
                        0.85,
                    ],
                );
            }
            Some('-') => {
                r.fill_rect(row, p.diff_del_bg);
                r.fill_rect(
                    Rect::new(row.x, row.y, 3.0, row.height),
                    [
                        p.diff_del_gutter[0],
                        p.diff_del_gutter[1],
                        p.diff_del_gutter[2],
                        0.85,
                    ],
                );
            }
            _ => {}
        }
        draw_text_right_font(
            r,
            &line.number.to_string(),
            num_right,
            top,
            10.2,
            p.line_num,
            MONO_FAMILY,
        );
        match line.diff {
            Some('+') => draw_text_font(r, "+", diff_x, top, 12.2, p.diff_add_gutter, MONO_FAMILY),
            Some('-') => draw_text_font(r, "-", diff_x, top, 12.2, p.diff_del_gutter, MONO_FAMILY),
            _ => 0.0,
        };
        let runs: Vec<(&str, [f32; 4])> = line
            .runs
            .iter()
            .map(|(s, c)| (s.as_str(), c.resolve(p)))
            .collect();
        draw_runs_font(r, &runs, code_x, top, size, MONO_FAMILY, 0.0);
    }
    // Right scrollbar.
    let track = Rect::new(
        rect.x + rect.width - 13.0,
        rect.y + bc_h + 6.0,
        8.0,
        rect.height - bc_h - 14.0,
    );
    r.fill_rounded_rect(track, 4.0, [0.10, 0.10, 0.095, 1.0]);
    r.fill_rounded_rect(
        Rect::new(
            track.x + 1.0,
            track.y + track.height * 0.28,
            track.width - 2.0,
            track.height * 0.36,
        ),
        3.0,
        [0.34, 0.34, 0.32, 1.0],
    );
    // Popover.
    if let Some(pop) = &ed.popover {
        pop.render(r, pop.rect);
    }
}

fn render_apocalyptic_popover(pop: &HarnessAgentPopover, r: &mut dyn Renderer, rect: Rect) {
    let p = &pop.palette;
    // Drop shadow and soft leather halo.
    r.fill_rounded_rect(
        Rect::new(rect.x + 2.0, rect.y + 5.0, rect.width, rect.height),
        8.0,
        [0.03, 0.02, 0.01, 0.50],
    );
    r.fill_rounded_rect(
        Rect::new(
            rect.x - 2.0,
            rect.y - 2.0,
            rect.width + 4.0,
            rect.height + 4.0,
        ),
        9.0,
        [
            p.leather_deep[0],
            p.leather_deep[1],
            p.leather_deep[2],
            0.65,
        ],
    );
    // Brass-edged clay plaque.
    r.fill_rounded_rect(rect, 7.0, p.brass);
    let inner = Rect::new(
        rect.x + 2.5,
        rect.y + 2.5,
        rect.width - 5.0,
        rect.height - 5.0,
    );
    r.fill_rounded_rect(inner, 5.5, p.clay_dark);
    r.fill_rounded_rect(
        Rect::new(
            inner.x + 1.0,
            inner.y + 1.0,
            inner.width - 2.0,
            inner.height - 2.0,
        ),
        5.0,
        p.clay,
    );
    r.fill_rounded_rect(
        Rect::new(
            inner.x + 2.0,
            inner.y + 2.0,
            inner.width - 4.0,
            inner.height * 0.42,
        ),
        4.5,
        [p.clay_hi[0], p.clay_hi[1], p.clay_hi[2], 0.45],
    );
    r.stroke_rounded_rect(
        inner,
        5.5,
        [p.brass_hi[0], p.brass_hi[1], p.brass_hi[2], 0.65],
        1.0,
    );
    // Corner rivets.
    for (dx, dy) in [
        (10.0, 10.0),
        (rect.width - 10.0, 10.0),
        (10.0, rect.height - 10.0),
        (rect.width - 10.0, rect.height - 10.0),
    ] {
        draw_apoc_rivet(r, rect.x + dx, rect.y + dy, p);
    }
    // Gold star + title.
    let sx = rect.x + 22.0;
    let sy = rect.y + 13.5;
    for (dx, dy) in [(5.0, 0.0), (0.0, 5.0), (3.2, 3.2), (3.2, -3.2)] {
        r.draw_line(sx - dx, sy - dy, sx + dx, sy + dy, p.gold, 1.3);
    }
    draw_text_font(
        r,
        &pop.title,
        rect.x + 34.0,
        rect.y + 8.0,
        10.4,
        p.gold,
        MONO_FAMILY,
    );

    // Chips.
    let chip_y = rect.y + 29.0;
    let chip_h = 24.0;
    let label_size = 11.0;
    let mut widths = Vec::new();
    for label in &pop.chips {
        let tw = shape_colored_font(
            r,
            &[(label.as_str(), p.warm_text)],
            label_size,
            MONO_FAMILY,
            0.0,
        )
        .map(|s| s.width)
        .unwrap_or(60.0);
        widths.push(tw + 34.0);
    }
    let total_w: f32 = widths.iter().sum();
    let avail = rect.width - 24.0;
    let gap = if pop.chips.len() > 1 {
        ((avail - total_w) / (pop.chips.len() - 1) as f32).clamp(5.0, 12.0)
    } else {
        0.0
    };
    let mut chip_x = rect.x + 12.0;
    for (i, label) in pop.chips.iter().enumerate() {
        let green = i == 3;
        let cw = widths[i];
        let chip = Rect::new(chip_x, chip_y, cw, chip_h);
        let fill = if green {
            p.chip_fill_green
        } else if i == 0 {
            p.chip_fill_accept
        } else {
            p.chip_fill
        };
        let border = if green { p.code_green } else { p.brass };
        let ink = if green { p.code_green } else { p.selected_text };
        r.fill_rounded_rect(
            Rect::new(chip.x, chip.y + 1.0, chip.width, chip.height),
            4.0,
            [0.04, 0.03, 0.02, 0.45],
        );
        r.fill_rounded_rect(chip, 4.0, fill);
        r.fill_rounded_rect(
            Rect::new(
                chip.x + 2.0,
                chip.y + 1.5,
                chip.width - 4.0,
                chip.height * 0.42,
            ),
            3.0,
            [1.0, 0.9, 0.75, 0.10],
        );
        r.stroke_rounded_rect(chip, 4.0, border, 1.2);
        let ix = chip.x + 12.0;
        let iy = chip_y + chip_h * 0.5;
        match i {
            0 | 3 => {
                r.draw_line(ix - 3.5, iy, ix - 0.8, iy + 3.2, ink, 1.5);
                r.draw_line(ix - 0.8, iy + 3.2, ix + 4.2, iy - 3.2, ink, 1.5);
            }
            1 => {
                // Pencil.
                r.draw_line(ix - 4.0, iy + 4.0, ix + 3.0, iy - 3.0, ink, 1.5);
                r.draw_line(ix + 3.0, iy - 3.0, ix + 4.5, iy - 1.5, ink, 1.5);
                r.draw_line(ix - 4.0, iy + 4.0, ix - 4.6, iy + 4.8, ink, 1.4);
            }
            _ => {
                // Speech bubble.
                r.stroke_ellipse(Rect::new(ix - 5.0, iy - 4.0, 10.0, 7.0), ink, 1.3);
                r.draw_line(ix - 2.5, iy + 3.0, ix - 4.5, iy + 5.5, ink, 1.3);
                r.draw_line(ix - 4.5, iy + 5.5, ix - 0.5, iy + 3.0, ink, 1.3);
            }
        }
        draw_text_font(
            r,
            label,
            chip.x + 22.0,
            chip_y + (chip_h - label_size * 0.85) * 0.5,
            label_size,
            ink,
            MONO_FAMILY,
        );
        chip_x += cw + gap;
    }
}

fn render_apocalyptic_footer(bar: &HarnessStatusBar, r: &mut dyn Renderer, foot: Rect) {
    let p = &bar.palette;
    r.fill_rect(foot, p.leather_deep);
    // Stitched top rule.
    let mut x = foot.x + 8.0;
    while x < foot.x + foot.width - 8.0 {
        let x2 = (x + 8.0).min(foot.x + foot.width - 8.0);
        r.draw_line(
            x,
            foot.y + 1.0,
            x2,
            foot.y + 1.0,
            [p.stitch[0], p.stitch[1], p.stitch[2], 0.65],
            1.2,
        );
        x += 13.0;
    }
    draw_apoc_rivet(r, foot.x + 14.0, foot.y + foot.height * 0.55, p);
    draw_apoc_rivet(
        r,
        foot.x + foot.width - 14.0,
        foot.y + foot.height * 0.55,
        p,
    );
    let mut runs: Vec<(&str, [f32; 4])> = Vec::new();
    for s in &bar.left {
        runs.push((s.text.as_str(), s.color.resolve(p)));
    }
    for s in &bar.right {
        runs.push((s.text.as_str(), s.color.resolve(p)));
    }
    if let Some(sh) = shape_colored_font(r, &runs, 11.2, MONO_FAMILY, 0.0) {
        let cx = foot.x + foot.width - 28.0 - sh.width;
        r.draw_shaped_text(&sh, cx.round(), (foot.y + 4.2 - 11.2 * 0.25).round());
    }
}

// ── New Apocalyptic reusable components ─────────────────────────────────

/// Top leather title bar with a metal file-menu card, framed search field,
/// and brass window controls.
#[derive(Debug, Clone)]
pub struct HarnessMenuBar {
    pub rect: Rect,
    pub menus: Vec<String>,
    pub search_placeholder: String,
    pub palette: HarnessPalette,
}

impl View for HarnessMenuBar {
    type Body = Self;
    fn body(self) -> Self::Body {
        self
    }
    fn render(&self, r: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let bar = frame_for(rect, self.rect);
        // Leather title-bar card.
        draw_leather_card(r, bar, p, 9.0);
        // Metal file-menu plate.
        let menu_plate = Rect::new(bar.x + 16.0, bar.y + 12.0, 360.0, 46.0);
        r.fill_rounded_rect(
            Rect::new(
                menu_plate.x,
                menu_plate.y + 2.0,
                menu_plate.width,
                menu_plate.height,
            ),
            5.0,
            [0.04, 0.03, 0.02, 0.45],
        );
        r.fill_rounded_rect(menu_plate, 5.0, p.metal_mid);
        r.fill_rounded_rect(
            Rect::new(
                menu_plate.x + 2.0,
                menu_plate.y + 2.0,
                menu_plate.width - 4.0,
                menu_plate.height * 0.48,
            ),
            4.0,
            [p.metal_hi[0], p.metal_hi[1], p.metal_hi[2], 0.75],
        );
        r.stroke_rounded_rect(menu_plate, 5.0, p.metal_edge_dark, 1.8);
        r.stroke_rounded_rect(
            Rect::new(
                menu_plate.x + 1.5,
                menu_plate.y + 1.5,
                menu_plate.width - 3.0,
                menu_plate.height - 3.0,
            ),
            4.0,
            [1.0, 0.96, 0.86, 0.55],
            1.0,
        );
        for (dx, dy) in [
            (10.0, 9.0),
            (menu_plate.width - 10.0, 9.0),
            (10.0, menu_plate.height - 9.0),
            (menu_plate.width - 10.0, menu_plate.height - 9.0),
        ] {
            draw_apoc_rivet(r, menu_plate.x + dx, menu_plate.y + dy, p);
        }
        let mut mx = menu_plate.x + 14.0;
        for (i, item) in self.menus.iter().enumerate() {
            let col = p.header_ink;
            let w = draw_text_font(r, item, mx, menu_plate.y + 16.0, 11.8, col, MONO_FAMILY);
            mx += w + if i + 1 == self.menus.len() { 0.0 } else { 12.0 };
        }
        // Search field: brass rim + dark inset.
        let search = Rect::new(bar.x + 458.0, bar.y + 12.0, 408.0, 44.0);
        r.fill_rounded_rect(
            Rect::new(search.x, search.y + 2.0, search.width, search.height),
            6.0,
            [0.04, 0.03, 0.02, 0.45],
        );
        r.fill_rounded_rect(search, 6.0, p.brass);
        r.fill_rounded_rect(
            Rect::new(
                search.x + 1.5,
                search.y + 1.5,
                search.width - 3.0,
                search.height - 3.0,
            ),
            5.0,
            p.brass_lo,
        );
        r.fill_rounded_rect(
            Rect::new(
                search.x + 4.0,
                search.y + 4.0,
                search.width - 8.0,
                search.height - 8.0,
            ),
            4.0,
            p.search_bg,
        );
        r.stroke_rounded_rect(
            Rect::new(
                search.x + 4.0,
                search.y + 4.0,
                search.width - 8.0,
                search.height - 8.0,
            ),
            4.0,
            [0.06, 0.06, 0.05, 0.9],
            1.2,
        );
        // Magnifier vector.
        let gx = search.x + 20.0;
        let gy = search.y + 18.0;
        r.stroke_ellipse(Rect::new(gx, gy, 10.0, 10.0), p.gold, 1.4);
        r.draw_line(gx + 8.0, gy + 8.0, gx + 12.0, gy + 12.0, p.gold, 1.4);
        draw_text_font(
            r,
            &self.search_placeholder,
            search.x + 39.0,
            search.y + 15.0,
            11.8,
            p.warm_dim,
            MONO_FAMILY,
        );
        // Brass window controls.
        let ctrl_right = bar.x + bar.width - 18.0;
        let cy = bar.y + 34.0;
        for (i, cx) in [ctrl_right - 78.0, ctrl_right - 41.0, ctrl_right - 4.0]
            .iter()
            .enumerate()
        {
            let btn = Rect::new(cx - 15.0, cy - 14.0, 30.0, 28.0);
            r.fill_rounded_rect(
                Rect::new(btn.x, btn.y + 2.0, btn.width, btn.height),
                4.0,
                [0.04, 0.03, 0.02, 0.5],
            );
            r.fill_rounded_rect(btn, 4.0, p.brass);
            r.fill_rounded_rect(
                Rect::new(btn.x + 1.5, btn.y + 1.5, btn.width - 3.0, btn.height * 0.45),
                3.0,
                [p.brass_hi[0], p.brass_hi[1], p.brass_hi[2], 0.72],
            );
            r.stroke_rounded_rect(btn, 4.0, p.metal_edge_dark, 1.5);
            let ix = cx;
            let iy = cy;
            match i {
                0 => r.draw_line(ix - 5.0, iy + 2.0, ix + 5.0, iy + 2.0, p.header_ink, 1.7),
                1 => r.stroke_rect(Rect::new(ix - 4.5, iy - 4.5, 9.0, 9.0), p.header_ink, 1.5),
                _ => {
                    r.draw_line(ix - 5.0, iy - 5.0, ix + 5.0, iy + 5.0, p.header_ink, 1.7);
                    r.draw_line(ix + 5.0, iy - 5.0, ix - 5.0, iy + 5.0, p.header_ink, 1.7);
                }
            }
        }
    }
}

/// One salvage agent row inside the Active Agents card.
#[derive(Debug, Clone)]
pub struct SalvageAgent {
    pub name: String,
    pub state: String,
    pub detail: String,
}

/// Left-column Active Agents card: metal frame on leather backing, agent
/// rows with status indicators, and bottom metal action buttons.
#[derive(Debug, Clone)]
pub struct HarnessAgentsPanel {
    pub rect: Rect,
    pub title: String,
    pub agents: Vec<SalvageAgent>,
    pub buttons: Vec<String>,
    pub palette: HarnessPalette,
}

impl View for HarnessAgentsPanel {
    type Body = Self;
    fn body(self) -> Self::Body {
        self
    }
    fn render(&self, r: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let area = frame_for(rect, self.rect);
        let well = draw_metal_panel(r, area, p, &self.title, 30.0, 13.2);
        let n = self.agents.len().max(1) as f32;
        let btn_h = 26.0;
        let gap = 6.0;
        let list_h = well.height - btn_h - 10.0;
        let card_h = ((list_h - gap * (n - 1.0)) / n).min(52.0);
        for (i, agent) in self.agents.iter().enumerate() {
            let card = Rect::new(
                well.x + 8.0,
                well.y + 7.0 + i as f32 * (card_h + gap),
                well.width - 16.0,
                card_h,
            );
            r.fill_rounded_rect(
                Rect::new(card.x + 1.0, card.y + 2.0, card.width, card.height),
                5.0,
                [0.04, 0.04, 0.035, 0.55],
            );
            r.fill_rounded_rect(card, 5.0, p.panel_card);
            r.fill_rounded_rect(
                Rect::new(card.x + 2.0, card.y + 1.5, card.width - 4.0, 6.0),
                3.0,
                [1.0, 0.96, 0.85, 0.05],
            );
            r.stroke_rounded_rect(
                card,
                5.0,
                [
                    p.metal_edge_dark[0],
                    p.metal_edge_dark[1],
                    p.metal_edge_dark[2],
                    0.9,
                ],
                1.2,
            );
            let dot_c = p.code_green;
            r.fill_ellipse(
                Rect::new(card.x + 10.0, card.y + 11.0, 10.0, 10.0),
                [dot_c[0], dot_c[1], dot_c[2], 0.25],
            );
            r.fill_ellipse(Rect::new(card.x + 12.0, card.y + 13.0, 6.0, 6.0), dot_c);
            draw_text_font(
                r,
                &agent.name,
                card.x + 27.0,
                card.y + 8.0,
                11.8,
                p.warm_text,
                MONO_FAMILY,
            );
            draw_text_right_font(
                r,
                &agent.state,
                card.x + card.width - 12.0,
                card.y + 8.5,
                11.4,
                p.warm_dim,
                MONO_FAMILY,
            );
            draw_text_font(
                r,
                &agent.detail,
                card.x + 27.0,
                card.y + 25.0,
                9.4,
                p.warm_dim,
                MONO_FAMILY,
            );
        }
        // Bottom metal buttons: widths driven by measured mono labels.
        let btn_y = area.y + area.height - btn_h - 8.0;
        let btn_gap = 5.0;
        let n_btn = self.buttons.len();
        let widths: Vec<f32> = self
            .buttons
            .iter()
            .map(|label| {
                shape_colored_font(r, &[(label.as_str(), p.header_ink)], 9.2, MONO_FAMILY, 0.0)
                    .map(|s| s.width)
                    .unwrap_or(50.0)
                    + 24.0
            })
            .collect();
        let total_w: f32 = widths.iter().sum::<f32>() + btn_gap * (n_btn.saturating_sub(1)) as f32;
        let avail = area.width - 24.0;
        let extra = if n_btn > 0 {
            ((avail - total_w) / n_btn as f32).clamp(0.0, 14.0)
        } else {
            0.0
        };
        let mut bx = area.x + 12.0;
        for (i, label) in self.buttons.iter().enumerate() {
            let w = widths[i] + extra;
            draw_apoc_button(r, Rect::new(bx, btn_y, w, btn_h), p, label, i.min(2) as u8);
            bx += w + btn_gap;
        }
    }
}

/// Right-column AI Agent Copilot card: metal frame on leather backing with a
/// monospace activity log, prompt field, send button, and context chip.
#[derive(Debug, Clone)]
pub struct HarnessCopilotPanel {
    pub rect: Rect,
    pub title: String,
    pub lines: Vec<(String, [f32; 4])>,
    pub input_text: String,
    pub send_label: String,
    pub context_label: String,
    pub palette: HarnessPalette,
}

impl View for HarnessCopilotPanel {
    type Body = Self;
    fn body(self) -> Self::Body {
        self
    }
    fn render(&self, r: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let area = frame_for(rect, self.rect);
        let well = draw_metal_panel(r, area, p, &self.title, 30.0, 13.2);
        // Log box.
        let log_box = Rect::new(
            well.x + 1.0,
            well.y + 2.0,
            well.width - 2.0,
            well.height - 62.0,
        );
        r.fill_rounded_rect(log_box, 5.0, p.panel_card);
        r.stroke_rounded_rect(
            log_box,
            5.0,
            [p.metal_lo[0], p.metal_lo[1], p.metal_lo[2], 0.8],
            1.2,
        );
        let line_h = 13.0_f32;
        for (i, (line, col)) in self.lines.iter().enumerate() {
            if !line.is_empty() {
                draw_text_font(
                    r,
                    line,
                    log_box.x + 10.0,
                    log_box.y + 8.0 + i as f32 * line_h,
                    9.8,
                    *col,
                    MONO_FAMILY,
                );
            }
        }
        // Prompt input field.
        let input = Rect::new(
            well.x + 1.0,
            log_box.y + log_box.height + 7.0,
            well.width - 2.0,
            26.0,
        );
        r.fill_rounded_rect(input, 4.0, p.panel_card);
        r.stroke_rounded_rect(
            input,
            4.0,
            [p.metal_lo[0], p.metal_lo[1], p.metal_lo[2], 0.8],
            1.2,
        );
        r.fill_rounded_rect(
            Rect::new(input.x + 1.5, input.y + 1.5, input.width - 3.0, 5.0),
            3.0,
            [0.04, 0.04, 0.03, 0.45],
        );
        draw_text_font(
            r,
            &self.input_text,
            input.x + 8.0,
            input.y + 7.0,
            10.4,
            p.warm_text,
            MONO_FAMILY,
        );
        // Send + context row.
        let row_y = input.y + input.height + 7.0;
        let send = Rect::new(well.x + 1.0, row_y, 68.0, 23.0);
        r.fill_rounded_rect(send, 4.0, p.panel_card);
        r.fill_rounded_rect(
            Rect::new(
                send.x + 1.0,
                send.y + 1.0,
                send.width - 2.0,
                send.height * 0.45,
            ),
            3.0,
            [p.metal_hi[0], p.metal_hi[1], p.metal_hi[2], 0.22],
        );
        r.stroke_rounded_rect(send, 4.0, p.metal_lo, 1.2);
        draw_text_font(
            r,
            &self.send_label,
            send.x + 9.0,
            send.y + 6.0,
            10.8,
            p.warm_text,
            MONO_FAMILY,
        );
        let arrow_x = send.x + 48.0;
        let arrow_y = send.y + 11.5;
        r.draw_line(arrow_x - 4.0, arrow_y, arrow_x + 4.0, arrow_y, p.gold, 1.5);
        r.draw_line(
            arrow_x + 1.0,
            arrow_y - 3.0,
            arrow_x + 4.0,
            arrow_y,
            p.gold,
            1.5,
        );
        r.draw_line(
            arrow_x + 1.0,
            arrow_y + 3.0,
            arrow_x + 4.0,
            arrow_y,
            p.gold,
            1.5,
        );
        let ctx_w = shape_colored_font(
            r,
            &[(self.context_label.as_str(), p.warm_text)],
            10.0,
            MONO_FAMILY,
            0.0,
        )
        .map(|s| s.width)
        .unwrap_or(120.0)
            + 18.0;
        let ctx = Rect::new(well.x + well.width - ctx_w - 1.0, row_y, ctx_w, 23.0);
        r.fill_rounded_rect(ctx, 4.0, p.panel_card);
        r.fill_rounded_rect(
            Rect::new(ctx.x + 1.0, ctx.y + 1.0, ctx.width - 2.0, ctx.height * 0.45),
            3.0,
            [p.metal_hi[0], p.metal_hi[1], p.metal_hi[2], 0.20],
        );
        r.stroke_rounded_rect(ctx, 4.0, p.metal_lo, 1.2);
        draw_text_font(
            r,
            &self.context_label,
            ctx.x + 9.0,
            ctx.y + 6.5,
            10.0,
            p.warm_text,
            MONO_FAMILY,
        );
    }
}

/// One problem row (warning / info / error) for the diagnostics card.
#[derive(Debug, Clone)]
pub struct DiagnosticRow {
    pub kind: u8, // 0 = error, 1 = warning, 2 = info
    pub text: String,
}

/// Right-column Problems & Diagnostics card with summary header, problem
/// rows, and a colored status strip.
#[derive(Debug, Clone)]
pub struct HarnessProblemsPanel {
    pub rect: Rect,
    pub title: String,
    pub errors: u32,
    pub warnings: u32,
    pub infos: u32,
    pub rows: Vec<DiagnosticRow>,
    pub status_parts: Vec<(String, [f32; 4])>,
    pub palette: HarnessPalette,
}

fn draw_warning_triangle(r: &mut dyn Renderer, cx: f32, cy: f32, col: [f32; 4]) {
    r.draw_line(cx, cy - 6.0, cx + 6.0, cy + 5.0, col, 1.5);
    r.draw_line(cx + 6.0, cy + 5.0, cx - 6.0, cy + 5.0, col, 1.5);
    r.draw_line(cx - 6.0, cy + 5.0, cx, cy - 6.0, col, 1.5);
    r.draw_line(cx, cy - 1.5, cx, cy + 2.0, col, 1.4);
    r.fill_ellipse(Rect::new(cx - 1.0, cy + 3.0, 2.0, 2.0), col);
}

fn draw_info_circle(r: &mut dyn Renderer, cx: f32, cy: f32, col: [f32; 4]) {
    r.fill_ellipse(Rect::new(cx - 6.0, cy - 6.0, 12.0, 12.0), col);
    r.fill_rect(
        Rect::new(cx - 0.9, cy - 1.0, 1.8, 5.0),
        [0.08, 0.08, 0.07, 1.0],
    );
    r.fill_ellipse(
        Rect::new(cx - 1.0, cy - 4.0, 2.0, 2.0),
        [0.08, 0.08, 0.07, 1.0],
    );
}

impl View for HarnessProblemsPanel {
    type Body = Self;
    fn body(self) -> Self::Body {
        self
    }
    fn render(&self, r: &mut dyn Renderer, rect: Rect) {
        let p = &self.palette;
        let area = frame_for(rect, self.rect);
        let well = draw_metal_panel(r, area, p, &self.title, 30.0, 13.2);
        // Summary row.
        let sy = well.y + 7.0;
        let mut x = well.x + 10.0;
        r.draw_line(x, sy + 7.0, x + 4.0, sy + 11.0, p.code_green, 1.5);
        r.draw_line(x + 4.0, sy + 11.0, x + 11.0, sy + 2.0, p.code_green, 1.6);
        x += 16.0;
        x += draw_text_font(
            r,
            &format!("{} Errors", self.errors),
            x,
            sy,
            10.8,
            p.warm_text,
            MONO_FAMILY,
        );
        x += draw_text_font(r, "  ·  ", x, sy, 10.8, p.warm_dim, MONO_FAMILY);
        draw_warning_triangle(r, x + 6.0, sy + 6.0, p.gold);
        x += 16.0;
        x += draw_text_font(
            r,
            &format!("{} Warnings", self.warnings),
            x,
            sy,
            10.8,
            p.warm_text,
            MONO_FAMILY,
        );
        x += draw_text_font(r, "  ·  ", x, sy, 10.8, p.warm_dim, MONO_FAMILY);
        draw_info_circle(r, x + 6.0, sy + 6.0, p.code_blue);
        x += 15.0;
        draw_text_font(
            r,
            &format!("{} Info", self.infos),
            x,
            sy,
            10.8,
            p.warm_text,
            MONO_FAMILY,
        );
        r.fill_rect(
            Rect::new(well.x + 6.0, well.y + 24.0, well.width - 12.0, 1.0),
            [p.metal_lo[0], p.metal_lo[1], p.metal_lo[2], 0.55],
        );
        // Rows.
        let mut ry = well.y + 30.0;
        for row in &self.rows {
            let col = match row.kind {
                0 => p.code_red,
                1 => p.gold,
                _ => p.code_blue,
            };
            match row.kind {
                1 => draw_warning_triangle(r, well.x + 15.0, ry + 6.0, col),
                _ => draw_info_circle(r, well.x + 15.0, ry + 6.0, col),
            }
            let max_w = well.width - 38.0;
            let wrapped = wrap_text_font(r, &row.text, max_w, 10.0, MONO_FAMILY);
            for (li, line) in wrapped.iter().enumerate() {
                draw_text_font(
                    r,
                    line,
                    well.x + 27.0,
                    ry + li as f32 * 12.2,
                    10.0,
                    p.warm_text,
                    MONO_FAMILY,
                );
            }
            ry += wrapped.len().max(1) as f32 * 12.2 + 4.0;
        }
        // Bottom status strip.
        let strip = Rect::new(
            well.x + 4.0,
            well.y + well.height - 21.0,
            well.width - 8.0,
            18.0,
        );
        r.fill_rect(
            strip,
            [p.panel_dark[0], p.panel_dark[1], p.panel_dark[2], 0.9],
        );
        r.fill_rect(
            Rect::new(strip.x, strip.y, strip.width, 1.0),
            [p.metal_lo[0], p.metal_lo[1], p.metal_lo[2], 0.6],
        );
        let mut sx = strip.x + 4.0;
        for (i, (text, col)) in self.status_parts.iter().enumerate() {
            if i > 0 {
                sx += 5.0;
            }
            sx += draw_text_spaced(r, text.trim_start(), sx, strip.y + 4.8, 9.2, *col, 0.15);
        }
    }
}
