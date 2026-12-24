//! CLI / terminal harness UI replicas rendered through CVKG.

use cvkg::core::{Rect, Renderer, View};
use cvkg::prelude::*;

use crate::scenes::SceneSpec;
use crate::ui::*;

fn mbold(text: impl Into<String>, size: f32, color: [f32; 4]) -> Text {
    Text::new(text)
        .font_size(size)
        .color(color)
        .monospace()
        .bold()
        .wrap(false)
}

fn mpara(text: impl Into<String>, size: f32, color: [f32; 4]) -> Text {
    Text::new(text)
        .font_size(size)
        .color(color)
        .monospace()
        .wrap(true)
}

/// Multi-line literal text with tight line spacing (ASCII art / banners).
fn art(lines: &'static [&'static str], size: f32, color: [f32; 4]) -> VStack {
    let mut stack = vstack(0.0);
    for line in lines {
        stack = stack.child(
            Text::new(*line)
                .font_size(size)
                .color(color)
                .monospace()
                .line_height(1.0)
                .wrap(false),
        );
    }
    stack
}

fn terminal_dots() -> HStack {
    hstack(7.0)
        .child(Shape::dot(11.0, hex(0xff5f57)))
        .child(Shape::dot(11.0, hex(0xfebc2e)))
        .child(Shape::dot(11.0, hex(0x28c840)))
}

// ============================================================================
// OpenCode-style TUI — tabs, quote block, composer and status footer
// ============================================================================

fn cli_opencode() -> impl View + Clone {
    let bg = hex(0x121212);
    let panel = hex(0x1c1c1c);
    let border = hex(0x2a2a2a);
    let text = hex(0xe6e6e6);
    let muted = hex(0x8d8d8d);
    let blue = hex(0x5b9cff);

    let tab1 = Surface::new(t("Desktop app feasibility with...", 14.5, muted))
        .padding_xy(18.0, 10.0)
        .radius(0.0)
        .background(hex(0x1a1a1a));
    let tab2 = Surface::new(hstack(8.0).child(icon("more", 13.0, blue)).child(mbold(
        "Glyph alignment with images",
        14.5,
        hex(0xf2f2f2),
    )))
    .padding_xy(18.0, 10.0)
    .radius(0.0)
    .background(hex(0x242424));
    let plus_tab = Surface::new(t("+", 17.0, muted))
        .padding_xy(16.0, 8.0)
        .radius(0.0)
        .background(hex(0x1a1a1a));
    let tabs = hstack(0.0).child(tab1).child(tab2).child(plus_tab);

    let quote_bar = Shape::new(2.0, 78.0, 0.0, blue);
    let quote_text = Surface::new(mpara(
        "review glyph alignment code for accuracy in placement with images.",
        15.0,
        text,
    ))
    .padding_xy(18.0, 16.0)
    .radius(0.0)
    .background(panel)
    .flex(1.0);
    let quote = hstack(0.0)
        .child(quote_bar)
        .child(quote_text)
        .padding_sides(0.0, 24.0, 0.0, 24.0);

    let stats = hstack(8.0)
        .child(icon("sparkles", 14.0, muted))
        .child(t("15 commands, 7 thoughts, 2 tools", 14.0, muted))
        .padding_sides(0.0, 24.0, 0.0, 48.0);

    let composer = hstack(0.0)
        .child(Shape::new(2.0, 142.0, 0.0, blue))
        .child(
            Surface::new(
                vstack(0.0)
                    .child(Shape::new(10.0, 21.0, 0.0, hex(0xe8e8e8)))
                    .child(spacer().flex(1.0))
                    .child(
                        hstack(0.0)
                            .child(t("Build", 15.0, blue))
                            .child(t(" · ", 15.0, muted))
                            .child(t("Iceman Free", 15.0, hex(0xe8e8e8)))
                            .child(spacer().flex(1.0))
                            .child(t("OpenAI API", 15.0, muted)),
                    ),
            )
            .height(142.0)
            .padding_xy(18.0, 16.0)
            .radius(0.0)
            .background(panel)
            .flex(1.0),
        )
        .padding_sides(0.0, 24.0, 0.0, 24.0);

    let cubes = hstack(4.0)
        .child(Shape::new(8.0, 8.0, 1.0, hex(0x4b6bfb)))
        .child(Shape::new(8.0, 8.0, 1.0, hex(0x3f78f0)))
        .child(Shape::new(8.0, 8.0, 1.0, hex(0x4a97f0)))
        .child(Shape::new(8.0, 8.0, 1.0, hex(0x67aef5)))
        .child(Shape::new(8.0, 8.0, 1.0, hex(0x86c2f7)))
        .child(Shape::new(8.0, 8.0, 1.0, hex(0xaad8fb)));
    let footer = between(8.0)
        .child(
            hstack(10.0)
                .child(cubes)
                .child(t("esc interrupt", 13.0, muted)),
        )
        .child(
            hstack(18.0)
                .child(t("115.0k (44%) · 99% cache", 13.0, muted))
                .child(t("ctrl+p commands", 13.0, muted)),
        )
        .padding_sides(10.0, 24.0, 14.0, 24.0);

    Surface::new(
        vstack(0.0)
            .child(tabs)
            .child(Rule::h(border))
            .child(gap(22.0))
            .child(quote)
            .child(gap(18.0))
            .child(stats)
            .child(spacer().flex(1.0))
            .child(composer)
            .child(gap(10.0))
            .child(footer),
    )
    .padding(0.0)
    .radius(0.0)
    .background(bg)
}

fn render_cli_opencode(renderer: &mut dyn Renderer, rect: Rect) {
    cli_opencode().render(renderer, rect);
}

// ============================================================================
// grok-build TUI — explore agents, prompt and command bar
// ============================================================================

fn cli_grok() -> impl View + Clone {
    let bg = hex(0x0f0f10);
    let text = hex(0xededed);
    let muted = hex(0x8e8e93);
    let blue = hex(0x6f8dff);
    let green = hex(0x7ee787);

    let chrome = hstack(0.0)
        .child(terminal_dots())
        .padding_sides(10.0, 0.0, 8.0, 18.0);

    let top = between(8.0)
        .child(t("~/Documents/GitHub/xai", 15.0, muted))
        .child(t("▮ 4.32%", 15.0, hex(0xcfcfcf)));

    let mut explore = vstack(12.0);
    for title in [
        "Explore checkout flow",
        "Explore infra and CI",
        "Explore shared Go libraries",
        "Explore order services",
        "Explore fulfillment jobs",
        "Explore pricing engine",
    ] {
        explore = explore.child(
            hstack(14.0)
                .child(t("⠋", 15.0, blue))
                .child(t("explore", 15.5, blue))
                .child(t(title, 15.5, text))
                .child(t("explore · grok-build", 14.5, muted))
                .padding_sides(4.0, 0.0, 4.0, 0.0),
        );
    }

    let prompt = Surface::new(hstack(14.0).child(t("›", 20.0, blue)).child(t(
        "find the source of the p99 latency regression",
        18.0,
        hex(0xf4f4f4),
    )))
    .height(84.0)
    .padding_xy(18.0, 20.0)
    .radius(10.0)
    .background(hex(0x1d1d1e));

    let task_line = |title: &'static str, source: &'static str| {
        between(8.0)
            .child(
                hstack(14.0)
                    .child(Shape::new(2.0, 18.0, 0.0, green))
                    .child(t(title, 15.5, hex(0xe9e9e9)))
                    .child(t(source, 14.5, muted)),
            )
            .child(t("[done]", 14.5, green))
    };
    let activity = vstack(30.0)
        .child(task_line("Diff recent deploys", "explore · grok-build"))
        .child(task_line("Rank slowest endpoints", "explore · grok-build"))
        .child(task_line("Pull slow query plans", "general · grok-build"));

    let turn = between(8.0)
        .child(t("[turn: 54s, ↓39.8k]", 13.5, muted))
        .child(t("[turn: 54s, ↓39.8k]", 13.5, muted));

    let command = Surface::new(
        vstack(0.0)
            .child(hstack(12.0).child(t("›", 18.0, blue)).child(t(
                "Type a command...",
                16.5,
                hex(0x89898e),
            )))
            .child(spacer().flex(1.0))
            .child(
                hstack(0.0)
                    .child(spacer().flex(1.0))
                    .child(t("grok-build", 12.5, muted)),
            ),
    )
    .height(60.0)
    .padding_xy(16.0, 10.0)
    .radius(8.0)
    .background(hex(0x19191a))
    .border(hex(0x2e2e30), 1.0);

    let footer = hstack(10.0)
        .child(t("Enter:launch", 14.5, hex(0xe6e6e6)).bold())
        .child(t("|", 14.5, muted))
        .child(t("Click:pin agent", 14.5, hex(0xe6e6e6)).bold())
        .child(t("|", 14.5, muted))
        .child(t("Type:change task", 14.5, hex(0xe6e6e6)).bold())
        .child(t("|", 14.5, muted))
        .child(t("Esc:clear input", 14.5, hex(0xe6e6e6)).bold());

    Surface::new(
        vstack(0.0).child(chrome).child(gap(20.0)).child(
            vstack(0.0)
                .child(top)
                .child(gap(34.0))
                .child(explore)
                .child(gap(32.0))
                .child(prompt)
                .child(gap(42.0))
                .child(activity)
                .child(gap(38.0))
                .child(turn)
                .child(gap(16.0))
                .child(command)
                .child(gap(30.0))
                .child(footer)
                .padding_sides(0.0, 62.0, 20.0, 62.0),
        ),
    )
    .padding(0.0)
    .radius(16.0)
    .background(bg)
    .border(hex(0x2d2d2f), 1.5)
}

fn render_cli_grok(renderer: &mut dyn Renderer, rect: Rect) {
    cli_grok().render(renderer, rect);
}

// ============================================================================
// Crush — terminal coding agent with transcript + session rail
// ============================================================================

fn cli_crush() -> impl View + Clone {
    let bg = hex(0x0d0d13);
    let text = hex(0xd8d8e6);
    let muted = hex(0x7f7f90);
    let purple = hex(0xb07cff);
    let yellow = hex(0xe6c84c);

    // Top window chrome
    let titlebar = Surface::new(
        between(8.0)
            .child(
                hstack(8.0)
                    .child(icon("monitor", 11.0, hex(0xd0d0d0)))
                    .child(t("Vidscreen Workstation", 9.5, hex(0xdcdcdc))),
            )
            .child(
                hstack(12.0)
                    .child(t("—", 9.0, muted))
                    .child(t("□", 9.0, muted))
                    .child(t("x", 9.0, muted)),
            ),
    )
    .padding_xy(8.0, 5.0)
    .radius(0.0)
    .background(hex(0x2b2b2f));

    let code_line = |num: &'static str, code: &'static str, color: [f32; 4]| {
        hstack(10.0)
            .child(t(num, 8.0, hex(0x6f6f85)))
            .child(t(code, 8.2, color))
    };
    let code = vstack(0.0)
        .child(code_line(
            "1",
            "import { useState } from 'react';",
            hex(0xef8a8a),
        ))
        .child(code_line("2", "import './App.css';", hex(0xd9b36a)))
        .child(code_line("3", "", text))
        .child(code_line("4", "function App() {", hex(0x8ab4f8)))
        .child(code_line(
            "5",
            "  const [count, setCount] = useState(0)",
            text,
        ))
        .child(code_line("6", "  return (", hex(0x8ab4f8)))
        .child(code_line("7", "    <>", hex(0x9fd67a)))
        .child(code_line("8", "      <TodoList />", hex(0x9fd67a)))
        .child(code_line("9", "    </>", hex(0x9fd67a)))
        .child(code_line("10", "  )", hex(0x8ab4f8)))
        .child(code_line("11", "}", hex(0x8ab4f8)))
        .child(t("(29 lines)", 8.0, muted));

    let main_transcript = vstack(7.0)
        .child(mpara(
            "In this React project, please modify the application to create a Todo application. Follow the guidelines: Create a new component file named TodoList.tsx. Implement all Todo functionality: add, display, toggle completion, and delete items. Use Tailwind CSS utility classes for styling. Use TypeScript interfaces for the todo item structure and apply them correctly to state management. Update src/App.tsx to remove its existing content and render only the <TodoList /> component.",
            8.5,
            text,
        ))
        .child(mpara(
            "Okay, I'll create a Todo application with add, display, toggle completion, and delete functionality, using Tailwind CSS for styling and TypeScript interfaces for the todo item structure. I will also update src/App.tsx to render the TodoList component.",
            8.5,
            text,
        ))
        .child(
            hstack(6.0)
                .child(icon("sparkles", 9.0, purple))
                .child(t("Multi-Edit /src/App.tsx (edit#1)", 8.8, purple)),
        )
        .child(
            hstack(7.0)
                .child(
                    Surface::new(t("REMIND", 7.2, hex(0xffffff)).bold())
                        .padding_xy(4.0, 1.0)
                        .radius(1.0)
                        .background(hex(0xd946ef)),
                )
                .child(t(
                    "you must read the file before editing it. Use the View tool first",
                    8.2,
                    text,
                )),
        )
        .child(t("My apologies, I need to read the file before editing.", 8.2, text))
        .child(
            hstack(6.0)
                .child(icon("sparkles", 9.0, yellow))
                .child(t("View /src/App.tsx", 8.8, purple)),
        )
        .child(
            Surface::new(code)
                .padding_xy(6.0, 4.0)
                .radius(2.0)
                .background(hex(0x151520)),
        )
        .child(
            hstack(6.0)
                .child(icon("sparkles", 9.0, yellow))
                .child(t("Multi-Edit /src/App.tsx (edit#1)", 8.8, purple)),
        )
        .child(
            Surface::new(
                vstack(0.0)
                    .child(
                        hstack(8.0)
                            .child(t("1", 8.0, hex(0x6f6f85)))
                            .child(t("-", 8.0, hex(0xff6b6b)))
                            .child(t("-", 8.0, hex(0xff6b6b)))
                            .child(t("import { useState } from 'react';", 8.0, hex(0xff6b6b))),
                    )
                    .child(
                        hstack(8.0)
                            .child(t("1", 8.0, hex(0x6f6f85)))
                            .child(t("+", 8.0, hex(0x7ee787)))
                            .child(t("+", 8.0, hex(0x7ee787)))
                            .child(t("import { useState } from 'react';", 8.0, hex(0x7ee787))),
                    ),
            )
            .padding_xy(6.0, 4.0)
            .radius(2.0)
            .background(hex(0x191922)),
        )
        .child(gap(4.0))
        .child(t("> Ready?", 8.8, purple))
        .child(t("::", 8.8, muted))
        .child(spacer().flex(1.0))
        .child(
            hstack(14.0)
                .child(t("ctrl+p commands", 7.8, muted))
                .child(t("ctrl+j newline", 7.8, muted))
                .child(t("ctrl+q quit", 7.8, muted))
                .child(t("ctrl+g more", 7.8, muted)),
        )
        .padding(12.0)
        .flex(1.0);

    let sidebar = vstack(3.0)
        .child(mbold("CRUSH", 27.0, hex(0xa877ff)))
        .child(gap(3.0))
        .child(strong("First Contact", 9.0, purple))
        .child(t("/Downloads/cli-test/crush-cli/todo", 7.6, muted))
        .child(mpara(
            "Google Gemini 2.0 Flash Experimental (128k)",
            7.8,
            hex(0xdedede),
        ))
        .child(t("$0.00", 8.5, hex(0xdedede)))
        .child(gap(5.0))
        .child(Rule::h(hex(0x2c2c3a)))
        .child(strong("Modified Files", 8.8, purple))
        .child(
            between(0.0)
                .child(t("src/TodoList.tsx", 7.8, muted))
                .child(t("+70", 7.8, hex(0x7ee787))),
        )
        .child(
            between(0.0).child(t("src/App.tsx", 7.8, muted)).child(
                hstack(5.0)
                    .child(t("+10", 7.8, hex(0x7ee787)))
                    .child(t("-33", 7.8, hex(0xff6b6b))),
            ),
        )
        .child(gap(5.0))
        .child(Rule::h(hex(0x2c2c3a)))
        .child(strong("LSPs", 8.8, purple))
        .child(t("None", 7.8, muted))
        .child(gap(2.0))
        .child(strong("MCPs", 8.8, purple))
        .child(t("None", 7.8, muted))
        .padding(12.0);

    Surface::new(
        vstack(0.0).child(titlebar).child(
            hstack(0.0)
                .child(main_transcript)
                .child(Shape::new(1.0, 389.0, 0.0, hex(0x252534)))
                .child(
                    Surface::new(sidebar)
                        .width(205.0)
                        .height(389.0)
                        .padding(0.0)
                        .radius(0.0)
                        .background(hex(0x14141c)),
                ),
        ),
    )
    .padding(0.0)
    .radius(2.0)
    .background(bg)
    .border(hex(0x2a2a2c), 1.0)
}

fn render_cli_crush(renderer: &mut dyn Renderer, rect: Rect) {
    cli_crush().render(renderer, rect);
}

// ============================================================================
// Kilo Code — yellow pixel banner + reasoning box
// ============================================================================

const KILO_ART: &[&str] = &[
    "█▀▀▀█ █  █ █   █  ███  █▀▀▀█ █▀▀▀█ █▀▀▄ █▀▀▀█",
    "█   █ █  █ █   █ █   █ █   █ █   █ █  █ █    ",
    "█▀▀▀█ █  █ █   █ █   █ █   █ █   █ █  █ █▀▀  ",
    "█   █ █  █ █   █ █   █ █   █ █   █ █  █ █    ",
    "█▀▀▀█ █▀▀█ █▀▀▀█ █▀▀▀█ █▀▀▀█ █▀▀▀█ █▀▀▀ █▀▀▀█",
];

fn cli_kilo() -> impl View + Clone {
    let bg = hex(0x050505);
    let yellow = hex(0xf2e04b);
    let text = hex(0xdcdcdc);
    let muted = hex(0x8d8d8d);

    let titlebar = Surface::new(
        between(8.0)
            .child(
                Surface::new(t("Kilo Code - todo", 9.5, hex(0xd8d8d8)))
                    .padding_xy(10.0, 5.0)
                    .radius(0.0)
                    .background(hex(0x262626)),
            )
            .child(
                hstack(12.0)
                    .child(t("+", 11.0, muted))
                    .child(t("x", 10.0, muted)),
            ),
    )
    .padding_xy(8.0, 0.0)
    .radius(0.0)
    .background(hex(0x1e1e1e));

    let banner = hstack(18.0)
        .child(art(KILO_ART, 5.2, hex(0xe8d63a)).padding_sides(0.0, 0.0, 0.0, 0.0))
        .child(mbold("Kilo Code", 70.0, yellow));

    let reasoning = Surface::new(
        vstack(5.0)
            .child(
                hstack(8.0)
                    .child(icon("circle", 8.0, hex(0xffffff)))
                    .child(mbold("Reasoning", 9.8, yellow)),
            )
            .child(mpara(
                "First, the task is to modify a React project into a Todo application. Key requirements:",
                9.2,
                text,
            ))
            .child(t("## Setting up Todo application", 9.2, hex(0x91b96f)))
            .child(t(
                "  * The task is to transform a React project into a Todo application with specific features.",
                9.2,
                text,
            ))
            .child(t(
                "  * Key requirements include creating a TodoList.",
                9.2,
                text,
            )),
    )
    .padding_xy(8.0, 6.0)
    .radius(2.0)
    .background(hex(0x090909))
    .border(hex(0x707020), 1.0);

    Surface::new(
        vstack(0.0)
            .child(titlebar)
            .child(
                vstack(9.0)
                    .child(banner)
                    .child(t(
                        "Type a message to start chatting, or use /help to see available commands.",
                        9.2,
                        hex(0xc4c4c4),
                    ))
                    .child(t(
                        "Commands start with / (e.g., /help, /mode, /model)",
                        9.0,
                        muted,
                    ))
                    .child(mpara(
                        "In this React project, please modify the application to create a Todo application. Follow the guidelines: Create a new component file named TodoList.tsx. Implement all Todo functionality: add, display, toggle completion, and delete items. Use Tailwind CSS utility classes for styling. Use TypeScript interfaces for the todo item structure and apply them correctly to state management. Update src/App.tsx to remove its existing content and render only the <TodoList /> component.",
                        9.0,
                        hex(0xe8e8e8),
                    ))
                    .child(
                        hstack(6.0)
                            .child(icon("check", 9.0, hex(0x55d38a)))
                            .child(t(
                                "API Request - Cost: $0.0000",
                                9.4,
                                hex(0x55d38a),
                            )),
                    )
                    .child(reasoning)
                    .child(
                        hstack(6.0)
                            .child(icon("success", 9.0, hex(0x5b9cff)))
                            .child(t(
                                "Checkpoint Saved (09f370b16936c6d6ead9acd5d1abd80257c8181)",
                                8.6,
                                muted,
                            )),
                    )
                    .padding_sides(4.0, 8.0, 8.0, 8.0),
            ),
    )
    .padding(0.0)
    .radius(2.0)
    .background(bg)
}

fn render_cli_kilo(renderer: &mut dyn Renderer, rect: Rect) {
    cli_kilo().render(renderer, rect);
}

// ============================================================================
// Gemini CLI — gradient wordmark, tips, prompt, search tool, status bar
// ============================================================================

const GEMINI_SPARK: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><path d="M12 1 L14.7 9.3 L23 12 L14.7 14.7 L12 23 L9.3 14.7 L1 12 L9.3 9.3 Z" fill="#6e8bf5"/><rect x="17" y="2" width="4" height="4" fill="#a678e8"/><rect x="2" y="18" width="4" height="4" fill="#6e8bf5"/></svg>"##;

fn gemini_letter(ch: &'static str, color: [f32; 4]) -> Text {
    Text::new(ch)
        .font_size(235.0)
        .color(color)
        .bold()
        .line_height(1.0)
        .wrap(false)
}

fn cli_gemini() -> impl View + Clone {
    let bg = hex(0x1e1e1e);
    let text = hex(0xededed);
    let muted = hex(0x8f8f8f);
    let purple = hex(0xc7a8ff);

    let logo = hstack(14.0)
        .child(SvgMark::new(200.0, 200.0, GEMINI_SPARK))
        .child(gemini_letter("G", hex(0x6e8bf5)))
        .child(gemini_letter("E", hex(0x7e8df2)))
        .child(gemini_letter("M", hex(0x9580ec)))
        .child(gemini_letter("I", hex(0xac77e4)))
        .child(gemini_letter("N", hex(0xc26fda)))
        .child(gemini_letter("I", hex(0xdb6290)));

    let tips = vstack(8.0)
        .child(t("Tips for getting started:", 29.0, hex(0xdcdcdc)))
        .child(t(
            "1. Ask questions, edit files, or run commands.",
            29.0,
            text,
        ))
        .child(t("2. Be specific for the best results.", 29.0, text))
        .child(t("3. /help for more information.", 29.0, text));

    let response = vstack(6.0)
        .child(
            hstack(14.0)
                .child(icon("sparkles", 24.0, purple))
                .child(t(
                    "I will start by searching the web for \"Gemini CLI\" to understand its main features and purpose. Following",
                    28.0,
                    text,
                )),
        )
        .child(t(
            "that, I'll examine the README.md file for a project-specific overview. I will then consult docs/index.md",
            28.0,
            text,
        ))
        .child(t(
            "and docs/cli/commands.md to gain a deeper understanding of its capabilities. Finally, I will write a short",
            28.0,
            text,
        ))
        .child(t(
            "paragraph summarizing why Gemini CLI is awesome.",
            28.0,
            text,
        ));

    let tool_box = Surface::new(
        hstack(18.0)
            .child(t("~", 28.0, hex(0x6e8bf5)))
            .child(mbold("GoogleSearch", 27.0, hex(0xf0f0f0)))
            .child(t(
                "Searching the web for: \"Gemini CLI features and purpose\"",
                27.0,
                hex(0xa8a8a8),
            )),
    )
    .padding_xy(28.0, 18.0)
    .radius(8.0)
    .border(hex(0x9a9a9a), 1.5);

    let footer = between(8.0)
        .child(t("~/code/gemini-cli (release*)", 28.0, hex(0x6f9cff)))
        .child(t("no sandbox (see /docs)", 28.0, hex(0xd95f6a)))
        .child(t("gemini-2.5-pro (99% context left)", 28.0, hex(0x9db2d6)));

    Surface::new(
        vstack(0.0)
            .child(gap(26.0))
            .child(logo)
            .child(gap(56.0))
            .child(tips)
            .child(gap(70.0))
            .child(t(
                "> write a short paragraph about why Gemini CLI is awesome",
                28.0,
                hex(0x949494),
            ))
            .child(gap(26.0))
            .child(response)
            .child(gap(28.0))
            .child(tool_box)
            .child(gap(42.0))
            .child(
                hstack(12.0)
                    .child(icon("sparkles", 24.0, purple))
                    .child(t("Uncovering Gemini's Awesome", 28.0, hex(0xd8b4fe)))
                    .child(t("(esc to cancel, 21s)", 28.0, hex(0xd0d0d0))),
            )
            .child(gap(24.0))
            .child(t("Using 3 GEMINI.md files", 28.0, muted))
            .child(spacer().flex(1.0))
            .child(gap(24.0))
            .child(footer)
            .padding_sides(0.0, 38.0, 34.0, 38.0),
    )
    .padding(0.0)
    .radius(0.0)
    .background(bg)
}

fn render_cli_gemini(renderer: &mut dyn Renderer, rect: Rect) {
    cli_gemini().render(renderer, rect);
}

// ============================================================================
// INCIDENT-CLI — green terminal dashboard
// ============================================================================

const TRUCK_ART: &[&str] = &[
    "       .-\"\"\"\"-.       ",
    "      /  .--.  \\      ",
    "     |  |    |  |     ",
    ".____|  | +  |  |____.",
    "|    |  '--'  |  |    |",
    "|    |________|  |____|",
    "|____|        |__|    |",
    "     (o)      (o)     ",
];

fn cli_incident() -> impl View + Clone {
    let bg = hex(0x000000);
    let green = hex(0x3fe04f);
    let green_dim = hex(0x2ecc40);
    let text = hex(0xd8d8d8);

    let left_panel = vstack(8.0)
        .child(t("$ incident-cli v1.0.0", 16.0, green).bold())
        .child(
            hstack_top(22.0).child(art(TRUCK_ART, 15.0, green)).child(
                vstack(8.0)
                    .child(mbold("INCIDENT-CLI", 44.0, green))
                    .child(t(
                        "Your AI-powered incident command line assistant.",
                        14.0,
                        text,
                    ))
                    .child(t("~/.incident-cli/bin/incident --help", 14.0, green))
                    .child(
                        hstack(6.0)
                            .child(t("Built with", 14.0, text))
                            .child(icon("heart", 13.0, hex(0xff5a5a)))
                            .child(t("and too much coffee", 14.0, text)),
                    ),
            ),
        )
        .flex(1.0);

    let right_panel = Surface::new(
        vstack(8.0)
            .child(t("Recent activity", 15.0, green).bold())
            .child(t("No recent activity", 14.0, text))
            .child(Rule::h(hex(0x2a7a33)))
            .child(t("What's new", 15.0, green).bold())
            .child(t("+ Added interactive incident REPL mode", 13.5, text))
            .child(t("+ Added support for custom AI providers", 13.5, text))
            .child(t("+ Improved streaming responses", 13.5, text))
            .child(t("+ Slash commands & config profiles", 13.5, text))
            .child(t("/changelog for more", 14.0, green)),
    )
    .width(430.0)
    .padding(0.0);

    let dashboard = Surface::new(
        hstack_top(28.0)
            .child(left_panel)
            .child(Shape::new(1.0, 168.0, 0.0, hex(0x1e6b2a)))
            .child(right_panel),
    )
    .padding_xy(22.0, 16.0)
    .radius(12.0)
    .border(green_dim, 1.5);

    let feature = |icon_name: &'static str, title: &'static str, desc: &'static str| {
        hstack(12.0)
            .child(icon(icon_name, 14.0, green))
            .child(t(title, 14.0, green).bold())
            .child(t(desc, 14.0, text))
    };

    Surface::new(
        vstack(0.0)
            .child(dashboard)
            .child(gap(20.0))
            .child(
                hstack(10.0)
                    .child(t("Welcome to INCIDENT-CLI", 16.0, green).bold())
                    .child(t(
                        "Your terminal, supercharged for incident response.",
                        14.0,
                        text,
                    )),
            )
            .child(gap(16.0))
            .child(
                hstack(8.0)
                    .child(Shape::dot(7.0, green))
                    .child(t("What is INCIDENT-CLI?", 15.0, green).bold()),
            )
            .child(gap(4.0))
            .child(t(
                "INCIDENT-CLI is a fast, lightweight CLI tool that brings the power of AI to your incident workflow.",
                13.5,
                text,
            ))
            .child(gap(16.0))
            .child(t("Features", 15.0, green).bold())
            .child(gap(4.0))
            .child(feature(
                "zap",
                "Blazing fast",
                "- Get AI answers in your workflow, not after it.",
            ))
            .child(feature(
                "terminal",
                "Built for responders",
                "- Investigate, triage, document, escalate, and more.",
            ))
            .child(feature(
                "plug",
                "Extensible",
                "- Add your own commands, prompts, and tools.",
            ))
            .child(feature(
                "lock",
                "Privacy-first",
                "- Your data stays in your control.",
            ))
            .child(feature(
                "layers",
                "Open & hackable",
                "- MIT licensed. Make it yours.",
            ))
            .child(gap(12.0))
            .child(t("Quick start", 14.0, green).bold())
            .padding_sides(4.0, 18.0, 8.0, 18.0),
    )
    .padding(0.0)
    .radius(0.0)
    .background(bg)
}

fn render_cli_incident(renderer: &mut dyn Renderer, rect: Rect) {
    cli_incident().render(renderer, rect);
}

pub fn scene_specs() -> Vec<SceneSpec> {
    vec![
        SceneSpec {
            name: "cli_opencode",
            width: 1237,
            height: 896,
            render: render_cli_opencode,
        },
        SceneSpec {
            name: "cli_grok",
            width: 1588,
            height: 950,
            render: render_cli_grok,
        },
        SceneSpec {
            name: "cli_crush",
            width: 739,
            height: 415,
            render: render_cli_crush,
        },
        SceneSpec {
            name: "cli_kilo",
            width: 739,
            height: 415,
            render: render_cli_kilo,
        },
        SceneSpec {
            name: "cli_gemini",
            width: 2000,
            height: 1400,
            render: render_cli_gemini,
        },
        SceneSpec {
            name: "cli_incident",
            width: 1200,
            height: 632,
            render: render_cli_incident,
        },
    ]
}
