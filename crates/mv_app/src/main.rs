use eframe::egui;
use mv_shell::{init_shell_logging, theme, ShellApp};

struct MapveilApp {
    shell: ShellApp,
    /// `Context::set_fonts` only takes effect on the next frame.
    fonts_ready: bool,
    /// Whether persisted window maximize state has been applied on startup.
    window_state_restored: bool,
    /// Last observed maximized state to avoid redundant persistence writes.
    last_maximized: Option<bool>,
}

impl eframe::App for MapveilApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let max_id = egui::Id::new("app_window_maximized");
        if !self.window_state_restored {
            self.window_state_restored = true;
            if let Some(was_max) = ui.ctx().data_mut(|d| d.get_persisted::<bool>(max_id)) {
                self.last_maximized = Some(was_max);
                if was_max {
                    ui.ctx()
                        .send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                }
            }
        } else {
            let is_max = ui.input(|i| i.viewport().maximized.unwrap_or(false));
            if self.last_maximized != Some(is_max) {
                self.last_maximized = Some(is_max);
                ui.ctx().data_mut(|d| d.insert_persisted(max_id, is_max));
            }
        }

        if !self.fonts_ready {
            self.fonts_ready = true;
            // Fonts installed at startup become active on the next frame.
            ui.ctx().request_repaint();
            return;
        }
        handle_edge_resize(ui.ctx());
        self.shell.ui(ui);
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }

    fn on_exit(&mut self) {
        self.shell.save_editor_layout();
    }
}

fn handle_edge_resize(ctx: &egui::Context) {
    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if is_maximized {
        return;
    }
    let rect = ctx.content_rect();
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let margin = 4.0;
    let left = pos.x - rect.left() <= margin;
    let right = rect.right() - pos.x <= margin;
    let top = pos.y - rect.top() <= margin;
    let bottom = rect.bottom() - pos.y <= margin;

    let (dir, cursor) = match (left, right, top, bottom) {
        (true, _, true, _) => (
            egui::ResizeDirection::NorthWest,
            egui::CursorIcon::ResizeNwSe,
        ),
        (_, true, true, _) => (
            egui::ResizeDirection::NorthEast,
            egui::CursorIcon::ResizeNeSw,
        ),
        (true, _, _, true) => (
            egui::ResizeDirection::SouthWest,
            egui::CursorIcon::ResizeNeSw,
        ),
        (_, true, _, true) => (
            egui::ResizeDirection::SouthEast,
            egui::CursorIcon::ResizeNwSe,
        ),
        (true, _, _, _) => (egui::ResizeDirection::West, egui::CursorIcon::ResizeWest),
        (_, true, _, _) => (egui::ResizeDirection::East, egui::CursorIcon::ResizeEast),
        (_, _, true, _) => (egui::ResizeDirection::North, egui::CursorIcon::ResizeNorth),
        (_, _, _, true) => (egui::ResizeDirection::South, egui::CursorIcon::ResizeSouth),
        _ => return,
    };

    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
    }
}

fn main() -> eframe::Result {
    let (console_buffer, _writer) = init_shell_logging();
    tracing::info!("Starting Mapveil Level Design editor...");

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_decorations(false)
            .with_icon(mv_shell::app_icon())
            .with_inner_size([820.0, 500.0])
            .with_min_inner_size([640.0, 420.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Mapveil Level Design",
        native_options,
        Box::new(move |cc| {
            theme::install_fonts(&cc.egui_ctx);
            theme::apply(&cc.egui_ctx, theme::ThemeChoice::Dark);

            let mut shell = ShellApp::from_console(console_buffer);
            shell.init_preferences(&cc.egui_ctx);

            let project_path_arg = std::env::args().nth(1).map(std::path::PathBuf::from);
            match mv_shell::features::project::startup::resolve_startup_target(
                project_path_arg.as_deref(),
                &shell.preferences,
            ) {
                mv_shell::features::project::startup::StartupTarget::Project(path) => {
                    if let Err(e) = shell.open_project_from_path(&path) {
                        tracing::warn!("Failed to auto-load project {}: {e}", path.display());
                        shell.open_launcher();
                    } else {
                        shell.open_first_level();
                    }
                }
                mv_shell::features::project::startup::StartupTarget::Launcher => {
                    shell.open_launcher();
                }
                mv_shell::features::project::startup::StartupTarget::Editor => {}
            }

            if std::env::var("MV_MODE").as_deref() == Ok("enums")
                || std::env::args().any(|a| a == "--enums")
            {
                shell.active_mode = mv_shell::AppMode::Enums;
            }

            Ok(Box::new(MapveilApp {
                shell,
                fonts_ready: false,
                window_state_restored: false,
                last_maximized: None,
            }))
        }),
    )
}
