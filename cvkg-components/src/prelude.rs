//! CVKG prelude: Standard English names for all common components.
//!
//! This module re-exports the most common components under standard English names,
//! enabling AI agents and developers to discover components without knowledge of
//! the Norse naming convention.
//!
//! Both names work: `cvkg::prelude::Tabs` and `cvkg_components::bifrost_tabs::BifrostTabs`
//! resolve to the same type.

// === Layout primitives ===
pub use crate::container::flex::FlexBox;
pub use crate::container::modal::GeriDialog as Dialog;
pub use crate::container::scroll::ScrollView;
pub use crate::container::stacks::HStack;
pub use crate::container::stacks::LazyVStack;
pub use crate::container::stacks::VStack;
pub use crate::grid::Grid;
pub use crate::panel::Surface;
pub use crate::responsive::{Breakpoint, Responsive};

// === Interactive components ===
pub use crate::interactive::button::Button;
pub use crate::interactive::button::Slider;
pub use crate::interactive::checkbox::Checkbox;
pub use crate::interactive::input::Input;
pub use crate::interactive::select::Select;
pub use crate::interactive::textarea::Textarea;
pub use crate::primitive::Text;

// === Layout primitives (additional) ===
pub use crate::layout_primitives::{
    AspectRatio, Group, GroupBox, LazyHGrid, LazyHStack, LazyVGrid, Resizable, Separator, ZStack,
};

// === Norse-named component aliases (English names) ===
pub use crate::Card;
pub use crate::advanced_forms::Calendar;
pub use crate::bifrost_tabs::BifrostTabs as Tabs;
pub use crate::data_grid::RunesTable as DataGrid;
pub use crate::datepicker::DatePicker;
pub use crate::docking_workspace::DockingWorkspace;
pub use crate::hover_card::HoverCard;
pub use crate::interactive::hringrpagination::HringrPagination as Pagination;
pub use crate::interactive::hrungnirsegmented::HrungnirSegmented as SegmentedControl;
pub use crate::mjolnir_frame::MjolnirFrame as Frame;
pub use crate::popover::Popover;
pub use crate::radial_menu::RadialMenu;
pub use crate::toast::ToastManager as Toast;
pub use crate::tree_view::RichTreeView as TreeView;

// === English aliases from lib.rs ===
pub use crate::{
    AccessibilityTree, Accordion, Alert, Analytics, Avatar, CodeEditor, ColorPicker,
    CommandPalette, CreativeTools, Decoder, DevToolsInspector, HUD, HolographicDisplay, Indicator,
    Inspector, Markdown, Messenger, Orb, Persistence, Progress, PromptBuilder, Rating,
    ScribingNote, Scripting, SecurityGate, Sheet, Spinner, Splitter, StepIndicator, Telemetry,
    ThemeConfig, Timeline, Tooltip, Well, Window,
};

// === Naming-map closure (see docs/naming-map.md) ===
pub use crate::{
    AINode, AccordionItem, BreadcrumbTrail, CodeBlock, Editor, MediaCarousel, MediaTimeline,
    OrnamentalStyle, Pulse, Rate, SkeletonPlaceholder, Stream, Table, ToastHost, ToastMessage,
    ToastPosition, ToastStyle, Toolbar,
};

// === Landing page components ===
pub use crate::{
    FeatureGrid, FeatureItem, Hero, PricingCard, PricingTable, TestimonialCard, TestimonialItem,
};

// === P4.2 Motion preset library ===
pub use crate::{Motion, MotionPreset};

// === P4.3 Skeleton loading component ===
pub use crate::Skeleton;

// === P5.1 Game UI primitives ===
pub use crate::{DPadControl, DPadDirection, HealthBar, MapMarker, MiniMap};

// === P1.2 Integrated form validation ===
pub use crate::{Form, FormBinder, FormBinding, FormField, ValidationRule};

// === Overlay primitives ===
pub use crate::overlay::{OverlayAnchor, OverlayPlacement, resolve_overlay_rect};

// === Menu primitives ===
pub use crate::menu_list::{MenuAction, MenuItem, MenuKey, MenuList, MenuSection, MenuState};

// === Agent run state ===
pub use crate::agent_run::{
    AgentRunState, ApprovalRequest, ContextUsage, RiskLevel, RunController, RunEventReducer,
    ToolRun, ToolRunState, TranscriptBlock,
};

// === Approval card ===
pub use crate::approval_card::{ApprovalCard, ApprovalDecision};

// === Activity center ===
pub use crate::activity_center::{ActivityCenter, ActivityItem, ActivityKind, ActivityLevel};

// === Tool call card ===
pub use crate::tool_call_card::ToolCallCard;

// === Markdown parser ===
pub use crate::markdown::{
    Inline, ListBlock, ListItem, MarkdownBlock, MarkdownDocument, TableBlock, parse_markdown,
};

// === Diff parser ===
pub use crate::diff::{
    DiffDocument, DiffFile, DiffHunk, DiffLine, DiffLineKind, FileStatus, parse_unified_diff,
};

// === Code block view ===
pub use crate::code_block_view::CodeBlockView;

// === Diff view ===
pub use crate::diff_view::DiffView;

// === Session list ===
pub use crate::session_list::{SessionEntry, SessionList, SessionStatus};
