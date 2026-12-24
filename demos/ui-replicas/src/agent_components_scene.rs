//! Agent components showcase scene for visual QA.

use cvkg::core::{Never, Rect, Renderer, View, clear_current_theme};
use cvkg_components::activity_center::{ActivityCenter, ActivityItem, ActivityKind, ActivityLevel};
use cvkg_components::agent_run::{ApprovalRequest, RiskLevel, ToolRun, ToolRunState};
use cvkg_components::approval_card::ApprovalCard;
use cvkg_components::code_block_view::CodeBlockView;
use cvkg_components::diff::parse_unified_diff;
use cvkg_components::diff_view::DiffView;
use cvkg_components::session_list::{SessionEntry, SessionList, SessionStatus};
use cvkg_components::tool_call_card::ToolCallCard;

use crate::agent_liquid_scene::install_liquid_theme;
use crate::scenes::SceneSpec;
use crate::ui::{alpha, gi_strong, hex, t, view_at};

pub fn scene_spec() -> SceneSpec {
    SceneSpec {
        name: "cvkg_agent_components",
        width: 1400,
        height: 940,
        render: render_agent_components,
    }
}

fn render_agent_components(renderer: &mut dyn Renderer, rect: Rect) {
    install_liquid_theme();
    AgentComponentsScene.render(renderer, rect);
    clear_current_theme();
}

#[derive(Clone)]
struct AgentComponentsScene;

impl View for AgentComponentsScene {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let bg = hex(0x06080b);
        let panel = hex(0x141a21);
        let border = hex(0x3b4957);
        let title = hex(0xf1f6fb);
        let muted = hex(0xa7b6c5);

        renderer.fill_rect(rect, bg);
        renderer.fill_ellipse(
            Rect::new(rect.x + 80.0, rect.y - 80.0, 720.0, 320.0),
            alpha(hex(0x6f93b3), 0.14),
        );
        renderer.fill_ellipse(
            Rect::new(rect.x + 980.0, rect.y + 30.0, 520.0, 300.0),
            alpha(hex(0xc9a56c), 0.08),
        );

        // Header
        let header = Rect::new(rect.x + 24.0, rect.y + 20.0, rect.width - 48.0, 72.0);
        renderer.fill_rounded_rect(header, 16.0, panel);
        renderer.fill_rounded_rect(
            Rect::new(header.x + 1.0, header.y + 1.0, header.width - 2.0, 30.0),
            15.0,
            alpha(hex(0x6c7e91), 0.36),
        );
        renderer.stroke_rounded_rect(header, 16.0, border, 1.2);
        view_at(
            renderer,
            gi_strong("CVKG Agent Components", 22.0, title),
            Rect::new(header.x + 20.0, header.y + 12.0, 400.0, 28.0),
        );
        view_at(
            renderer,
            t(
                "ApprovalCard · ToolCallCard · SessionList · ActivityCenter · DiffView · CodeBlockView",
                13.0,
                muted,
            ),
            Rect::new(header.x + 20.0, header.y + 42.0, 700.0, 17.0),
        );

        let left_x = rect.x + 24.0;
        let col_gap = 20.0;
        let left_w = 660.0;
        let right_x = left_x + left_w + col_gap;
        let right_w = rect.width - 48.0 - left_w - col_gap;
        let top_y = rect.y + 112.0;

        let caption = |r: &mut dyn Renderer, text: &str, x: f32, y: f32| {
            view_at(r, t(text, 12.0, muted), Rect::new(x, y, 420.0, 16.0));
        };

        // ApprovalCard (with command preview).
        let approval = ApprovalCard::new(ApprovalRequest {
            id: "apr-1".to_string(),
            title: "Run cargo test -p cvkg-components".to_string(),
            command_preview: Some("cargo test -p cvkg-components --lib".to_string()),
            reason: "The agent wants to verify the new components before finishing.".to_string(),
            risk: RiskLevel::Low,
        });
        caption(
            renderer,
            "ApprovalCard · Low risk · Allow once / Always allow / Deny",
            left_x,
            top_y,
        );
        view_at(
            renderer,
            approval,
            Rect::new(left_x, top_y + 22.0, left_w, 218.0),
        );

        // ToolCallCard (expanded with output).
        let tool_run = ToolRun {
            id: "tool-1".to_string(),
            name: "shell".to_string(),
            args: serde_json::json!({"command": "cargo check -p ui-replicas"}),
            state: ToolRunState::Running,
            output: Some("Compiling ui-replicas v0.5.4... Checking components...".to_string()),
            exit_code: None,
            approval_id: None,
        };
        let tool_top = top_y + 262.0;
        caption(
            renderer,
            "ToolCallCard · Running · expanded output",
            left_x,
            tool_top,
        );
        view_at(
            renderer,
            ToolCallCard::new(tool_run).collapsed(false),
            Rect::new(left_x, tool_top + 22.0, left_w, 170.0),
        );

        // DiffView
        let diff_src = r#"diff --git a/src/lib.rs b/src/lib.rs
index 1111111..2222222 100644
--- a/src/lib.rs
+++ b/src/lib.rs
@@ -1,5 +1,6 @@
 pub mod agent_run;
 pub mod approval_card;
+pub mod activity_center;
 pub mod diff;
-pub mod old_view;
 pub mod session_list;
"#;
        let diff_doc = parse_unified_diff(diff_src);
        let diff_top = tool_top + 214.0;
        caption(renderer, "DiffView · parsed unified diff", left_x, diff_top);
        view_at(
            renderer,
            DiffView::new(diff_doc),
            Rect::new(left_x, diff_top + 22.0, left_w, 190.0),
        );

        // SessionList (selected row included).
        let sessions = SessionList::new(vec![
            SessionEntry {
                id: "ses-1".to_string(),
                title: "Fix diff view renderer".to_string(),
                status: SessionStatus::Running,
                updated_label: "2m".to_string(),
                unread: true,
            },
            SessionEntry {
                id: "ses-2".to_string(),
                title: "Workspace UI polish".to_string(),
                status: SessionStatus::WaitingApproval,
                updated_label: "12m".to_string(),
                unread: true,
            },
            SessionEntry {
                id: "ses-3".to_string(),
                title: "Release notes draft".to_string(),
                status: SessionStatus::Done,
                updated_label: "1h".to_string(),
                unread: false,
            },
        ])
        .selected("ses-1");
        caption(
            renderer,
            "SessionList · selected, unread, waiting approval",
            right_x,
            top_y,
        );
        view_at(
            renderer,
            sessions,
            Rect::new(right_x, top_y + 22.0, right_w, 196.0),
        );

        // ActivityCenter
        let activity = ActivityCenter::new(vec![
            ActivityItem {
                id: "act-1".to_string(),
                kind: ActivityKind::AgentRun,
                level: ActivityLevel::Info,
                title: "Agent run started".to_string(),
                detail: "cvkg_agent_components scene build".to_string(),
                unread: true,
            },
            ActivityItem {
                id: "act-2".to_string(),
                kind: ActivityKind::Approval,
                level: ActivityLevel::Warning,
                title: "Approval requested".to_string(),
                detail: "Shell command needs confirmation".to_string(),
                unread: true,
            },
            ActivityItem {
                id: "act-3".to_string(),
                kind: ActivityKind::Error,
                level: ActivityLevel::Error,
                title: "Test failed".to_string(),
                detail: "ui-replicas snapshot mismatch in old scene".to_string(),
                unread: false,
            },
        ]);
        let activity_top = top_y + 242.0;
        caption(
            renderer,
            "ActivityCenter · unread, warning, error",
            right_x,
            activity_top,
        );
        view_at(
            renderer,
            activity,
            Rect::new(right_x, activity_top + 22.0, right_w, 172.0),
        );

        // CodeBlockView
        let code = "pub fn decision_fill(&self, d: Decision) -> [f32; 4] {\n    match d {\n        AllowOnce => theme::accent(),\n        AllowAlways => theme::success(),\n        Deny => theme::error_color(),\n    }\n}";
        let code_top = top_y + 446.0;
        caption(
            renderer,
            "CodeBlockView · rust snippet with line numbers",
            right_x,
            code_top,
        );
        view_at(
            renderer,
            CodeBlockView::new(code, Some("rust")),
            Rect::new(right_x, code_top + 22.0, right_w, 180.0),
        );

        // Footer note
        view_at(
            renderer,
            t(
                "Rendered by ui-replicas (software renderer) for visual QA.",
                12.0,
                alpha(muted, 0.85),
            ),
            Rect::new(rect.x + 24.0, rect.y + rect.height - 34.0, 520.0, 16.0),
        );
    }
}
