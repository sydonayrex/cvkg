# demos/ui-replicas

Desktop and CLI/TUI screens rebuilt with CVKG views and rendered
headlessly through the software renderer. They are the visual quality bar for
the framework: when a screen is awkward or ugly to express here, the fix belongs
in CVKG (`Text` measurement/wrapping, layout stretch, `Surface`, fonts, icons,
software clipping/transforms/SVG), not in app-specific hacks.

## Screens

| Scene | Recreates | File |
|---|---|---|
| `claude_desktop` | Claude desktop home with pinned chats, centered prompt composer and chips | `screenshots/claude_desktop.png` |
| `codex_desktop` | Codex desktop launcher with project conversation list and large composer | `screenshots/codex_desktop.png` |
| `pi_desktop` | Pi minimal desktop home with sidebar and composer | `screenshots/pi_desktop.png` |
| `hermes_kanban` | Hermes Agent Kanban empty state with callout, status bar and nav rail | `screenshots/hermes_kanban.png` |
| `t3_code` | T3 Code thread with status-snapshot card, activity log and composer | `screenshots/t3_code.png` |
| `hermes_chat` | Hermes Agent chat workspace with Chats list, thread and Overview rail | `screenshots/hermes_chat.png` |
| `cvkg_issues` | CVKG Issues board (light) with status columns, cards and open assign menu | `screenshots/cvkg_issues.png` |
| `cvkg_agent_components` | Agent workflow components showcase (approval, tool-call, session list, activity, diff, code block) | `screenshots/cvkg_agent_components.png` |
| `cvkg_agent_liquid` | Liquid-glass agent workspace (inbox + utility dock, composer with focused input box, inline attachments/send, model/service, policy dropdown, context hover, kanban board, diff and code review) | `screenshots/cvkg_agent_liquid.png` |
| `cli_opencode` | OpenCode terminal TUI session with sidebar, prompt card and status bar | `screenshots/cli_opencode.png` |
| `cli_grok` | Grok CLI agent screen with explore list, task timeline and command prompt | `screenshots/cli_grok.png` |
| `cli_crush` | Crush terminal editor with title bar, code pane and chat message | `screenshots/cli_crush.png` |
| `cli_kilo` | Kilo Code terminal welcome screen with ASCII mark and tips | `screenshots/cli_kilo.png` |
| `cli_gemini` | Gemini CLI dashboard with header stats and recent activity columns | `screenshots/cli_gemini.png` |
| `cli_incident` | Incident REPL status screen with changelog panel and prompt | `screenshots/cli_incident.png` |

## Run

```bash
cargo run -p ui-replicas -- demos/ui-replicas/screenshots
```

Each scene is a plain CVKG `View` in `src/scenes.rs`; shared app-shell helpers
(stacks, panels, rules, shapes, icons, palette) live in `src/ui.rs`. The crate
only depends on CVKG workspace crates plus `anyhow`.
