//! Agent components showcase scene for visual QA.

use cvkg::core::{Never, Rect, Renderer, View};
use cvkg_components::activity_center::{ActivityCenter, ActivityItem, ActivityKind, ActivityLevel};
use cvkg_components::agent_run::{ApprovalRequest, RiskLevel, ToolRun, ToolRunState};
use cvkg_components::approval_card::ApprovalCard;
use cvkg_components::diff::parse_unified_diff;
use cvkg_components::diff_view::DiffView;
use cvkg_components::session_list::{SessionEntry, SessionList, SessionStatus};
use cvkg_components::tool_call_card::ToolCallCard;

use crate::scenes::SceneSpec;
use crate::ui::hex;

pub fn scene_spec() -> SceneSpec {
    SceneSpec {
        name: "cvkg_agent_components",
        width: 1400,
        height: 900,
        render: render_agent_components,
    }
}

fn render_agent_components(renderer: &mut dyn Renderer, rect: Rect) {
    AgentComponentsScene.render(renderer, rect);
}

#[derive(Clone)]
struct AgentComponentsScene;

impl View for AgentComponentsScene {
    type Body = Never;

    fn body(self) -> Self::Body {
        unreachable!()
    }

    fn render(&self, renderer: &mut dyn Renderer, rect: Rect) {
        let bg = hex(0x0f1115);
        let panel = hex(0x171a21);
        let border = hex(0x2a2f3a);
        let title = hex(0xf3f4f6);
        let muted = hex(0x9aa3b2);

        renderer.fill_rect(rect, bg);

        // Header
        let header = Rect::new(rect.x + 24.0, rect.y + 20.0, rect.width - 48.0, 56.0);
        renderer.fill_rounded_rect(header, 10.0, panel);
        renderer.stroke_rounded_rect(header, 10.0, border, 1.0);
        renderer.draw_text_raw(
            "CVKG Agent Components",
            header.x + 18.0,
            header.y + 35.0,
            24.0,
            title,
        );
        renderer.draw_text_raw(
            "ApprovalCard / ToolCallCard / SessionList / ActivityCenter / DiffView",
            header.x + 320.0,
            header.y + 34.0,
            14.0,
            muted,
        );

        let left_x = rect.x + 24.0;
        let col_gap = 20.0;
        let left_w = 640.0;
        let right_x = left_x + left_w + col_gap;
        let right_w = rect.width - 48.0 - left_w - col_gap;
        let top_y = rect.y + 96.0;

        // ApprovalCard
        let approval = ApprovalCard::new(ApprovalRequest {
            id: "apr-1".to_string(),
            title: "Run cargo test -p cvkg-components".to_string(),
            command_preview: Some("cargo test -p cvkg-components --lib".to_string()),
            reason: "The agent wants to verify the new components before finishing.".to_string(),
            risk: RiskLevel::Low,
        });
        let approval_rect = Rect::new(left_x, top_y, left_w, 190.0);
        approval.render(renderer, approval_rect);
        label(
            renderer,
            "ApprovalCard (Low risk)",
            left_x,
            top_y - 8.0,
            muted,
        );

        // ToolCallCard
        let tool_run = ToolRun {
            id: "tool-1".to_string(),
            name: "shell".to_string(),
            args: serde_json::json!({"command": "cargo check -p ui-replicas"}),
            state: ToolRunState::Running,
            output: Some("Compiling ui-replicas v0.5.4...\nChecking components...".to_string()),
            exit_code: None,
            approval_id: None,
        };
        let tool_card = ToolCallCard::new(tool_run).collapsed(false);
        let tool_rect = Rect::new(left_x, top_y + 220.0, left_w, 180.0);
        tool_card.render(renderer, tool_rect);
        label(
            renderer,
            "ToolCallCard (Running, expanded)",
            left_x,
            top_y + 212.0,
            muted,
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
        let diff_view = DiffView::new(diff_doc);
        let diff_rect = Rect::new(left_x, top_y + 430.0, left_w, 330.0);
        diff_view.render(renderer, diff_rect);
        label(renderer, "DiffView", left_x, top_y + 422.0, muted);

        // SessionList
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
        ]);
        let session_rect = Rect::new(right_x, top_y, right_w, 210.0);
        sessions.render(renderer, session_rect);
        label(
            renderer,
            "SessionList (3 entries)",
            right_x,
            top_y - 8.0,
            muted,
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
        let activity_rect = Rect::new(right_x, top_y + 240.0, right_w, 260.0);
        activity.render(renderer, activity_rect);
        label(
            renderer,
            "ActivityCenter (3 items)",
            right_x,
            top_y + 232.0,
            muted,
        );

        // Footer note
        renderer.draw_text_raw(
            "Rendered by ui-replicas (software renderer) for visual QA.",
            rect.x + 24.0,
            rect.y + rect.height - 18.0,
            12.0,
            muted,
        );
    }
}

fn label(renderer: &mut dyn Renderer, text: &str, x: f32, y: f32, color: [f32; 4]) {
    renderer.draw_text_raw(text, x, y, 12.0, color);
}
