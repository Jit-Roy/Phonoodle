#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(unsafe_code)]

mod window_frame;

use phonoodle::core::{default_cache_path, load_workspace_cache};
use phonoodle::ui::PhonoodleApp;

struct DesktopStudioApp {
    inner: PhonoodleApp,
}

impl eframe::App for DesktopStudioApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        window_frame::ensure_borderless_snap_frame(frame);
        let ctx = ui.ctx().clone();
        let (maxed, inner_rect, outer_rect) = ctx.input(|i| {
            let vp = i.viewport();
            (vp.maximized.unwrap_or(false), vp.inner_rect, vp.outer_rect)
        });
        if maxed != self.inner.ui_state.window_maximized {
            self.inner.ui_state.window_maximized = maxed;
        }
        if !maxed {
            if let Some(ir) = inner_rect {
                self.inner.ui_state.window_width = ir.width();
                self.inner.ui_state.window_height = ir.height();
            }
            if let Some(or) = outer_rect {
                self.inner.ui_state.window_x = or.min.x;
                self.inner.ui_state.window_y = or.min.y;
            }
        }
        self.inner.render_ui(ui);
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.inner.on_exit(gl);
    }
}

fn load_app_icon() -> Option<egui::IconData> {
    let png = include_bytes!("../assets/icons/app_icon.png");
    eframe::icon_data::from_png_bytes(png).ok()
}

fn run_with_renderer(
    renderer: eframe::Renderer,
    cache_ui: &phonoodle::core::UiStateCache,
) -> eframe::Result<()> {
    let init_w = if cache_ui.window_maximized {
        cache_ui.window_width.max(1380.0)
    } else {
        cache_ui.window_width
    };
    let init_h = if cache_ui.window_maximized {
        cache_ui.window_height.max(820.0)
    } else {
        cache_ui.window_height
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Phonoodle Studio")
        .with_decorations(false)
        .with_inner_size([init_w.clamp(880.0, 3840.0), init_h.clamp(560.0, 2160.0)])
        .with_min_inner_size([880.0, 560.0])
        .with_maximized(cache_ui.window_maximized);

    if cache_ui.window_x >= -2000.0 && cache_ui.window_y >= -2000.0 {
        viewport = viewport.with_position([cache_ui.window_x, cache_ui.window_y]);
    }
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    let options = eframe::NativeOptions {
        viewport,
        renderer,
        ..Default::default()
    };

    eframe::run_native(
        "Phonoodle Studio",
        options,
        Box::new(|cc| {
            window_frame::ensure_borderless_snap_frame(cc);
            let startup_path = std::env::args_os()
                .nth(1)
                .map(std::path::PathBuf::from)
                .filter(|p| p.is_file());
            Ok(Box::new(DesktopStudioApp {
                inner: PhonoodleApp::new_with_startup(cc, startup_path),
            }))
        }),
    )
}

fn main() -> eframe::Result<()> {
    env_logger::init();
    let cache = load_workspace_cache(&default_cache_path()).unwrap_or_default();

    match run_with_renderer(eframe::Renderer::Wgpu, &cache.ui) {
        Err(eframe::Error::Wgpu(err)) => {
            log::warn!("wgpu unavailable ({err}), falling back to OpenGL (glow)");
            run_with_renderer(eframe::Renderer::Glow, &cache.ui)
        }
        other => other,
    }
}
