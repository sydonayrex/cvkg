#![recursion_limit = "256"]
// Memory System Demo

use cvkg_components::MemoryView;
use cvkg_core::knowledge::{AppState, KnowledgeFragment};
use cvkg_core::{Rect, Renderer, State, View};
use cvkg_render_gpu::GpuRenderer;
use std::sync::Arc;
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    window::{Window, WindowId},
};

struct MemoryApp {
    window: Option<Arc<Window>>,
    renderer: Option<GpuRenderer>,
    memory_state: State<AppState>,
    query_index: usize,
}

impl ApplicationHandler for MemoryApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let window = Arc::new(
            event_loop
                .create_window(
                    Window::default_attributes()
                        .with_title("CVKG State-Native Memory Demo")
                        .with_inner_size(winit::dpi::LogicalSize::new(800u32, 600u32)),
                )
                .unwrap(),
        );

        let renderer = pollster::block_on(GpuRenderer::forge(window.clone()));
        self.window = Some(window);
        self.renderer = Some(renderer);

        // Seed some initial knowledge
        let mut initial_state = AppState::default();
        initial_state.remember(KnowledgeFragment {
            id: "1".to_string(),
            summary: "Project Bifrost Security Protocol".to_string(),
            source: "docs/security/bifrost.md".to_string(),
            created_at: 100,
            accessed_count: 5,
            content: None,
        });
        initial_state.remember(KnowledgeFragment {
            id: "2".to_string(),
            summary: "Niflheim Mist Rendering Engine v2.0".to_string(),
            source: "src/render/niflheim.rs".to_string(),
            created_at: 150,
            accessed_count: 12,
            content: None,
        });
        initial_state.remember(KnowledgeFragment {
            id: "3".to_string(),
            summary: "Muspelheim Thermal Regulation Analysis".to_string(),
            source: "telemetry/muspel_01.log".to_string(),
            created_at: 200,
            accessed_count: 3,
            content: None,
        });

        // Initial search to show everything
        initial_state.process_query("");

        self.memory_state.set(initial_state);
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let renderer = match self.renderer.as_mut() {
            Some(r) => r,
            None => return,
        };
        match event {
            WindowEvent::CloseRequested => {
                event_loop.exit();
            }
            WindowEvent::Resized(new_size) => {
                if new_size.width > 0 && new_size.height > 0 {
                    let window = self.window.as_ref().unwrap();
                    renderer.resize(
                        window.id(),
                        new_size.width,
                        new_size.height,
                        window.scale_factor() as f32,
                    );
                }
            }
            WindowEvent::KeyboardInput {
                event: kb_event, ..
            } if kb_event.state.is_pressed() => {
                // Cyclic search demonstration
                let queries = ["", "bifrost", "niflheim", "thermal", "security"];
                self.query_index = (self.query_index + 1) % queries.len();
                let mut state = self.memory_state.get();
                state.process_query(queries[self.query_index]);
                self.memory_state.set(state);
                println!("Searching for: '{}'", queries[self.query_index]);
                self.window.as_ref().unwrap().request_redraw();
            }
            WindowEvent::RedrawRequested => {
                let window = self.window.as_ref().unwrap();
                let size = window.inner_size();
                if size.width == 0 || size.height == 0 {
                    return;
                }
                let encoder = renderer.begin_frame(window.id());

                // ── Background ──
                renderer.fill_rect(
                    Rect {
                        x: 0.0,
                        y: 0.0,
                        width: size.width as f32,
                        height: size.height as f32,
                    },
                    [0.01, 0.01, 0.02, 1.0],
                );

                // ── Memory Inspection View ──
                let mem_rect = Rect {
                    x: 50.0,
                    y: 50.0,
                    width: 350.0,
                    height: 400.0,
                };
                let mem_view = MemoryView::new(self.memory_state.clone());
                mem_view.render(renderer, mem_rect);

                // ── AI Context Simulation ──
                renderer.draw_text_raw(
                    "AI_CONTEXT_INJECTION",
                    450.0,
                    65.0,
                    16.0,
                    [1.0, 0.0, 1.0, 1.0], // MuspelMagenta
                );

                let state = self.memory_state.get();
                let mut ctx_y = 90.0;
                for id in &state.last_query_results {
                    if let Some(frag) = state.fragments.get(id) {
                        renderer.draw_text_raw(
                            &format!("[RECALL:{}]", frag.id),
                            460.0,
                            ctx_y,
                            12.0,
                            [0.8, 0.8, 1.0, 0.9],
                        );
                        ctx_y += 20.0;
                    }
                }

                renderer.draw_text_raw(
                    "Press any key to rotate search queries",
                    250.0,
                    520.0,
                    14.0,
                    [0.6, 0.6, 0.7, 1.0],
                );

                renderer.end_frame(encoder);
            }
            _ => {}
        }
    }
}

fn main() {
    let event_loop = EventLoop::new().unwrap();
    let mut app = MemoryApp {
        window: None,
        renderer: None,
        memory_state: State::new(AppState::default()),
        query_index: 0,
    };
    event_loop.run_app(&mut app).unwrap();
}
