use eframe::egui;
use mv_shell::{init_shell_logging, theme, ShellApp};

struct LauncherWindowApp {
    shell: ShellApp,
    fonts_ready: bool,
    centered: bool,
    launched: bool,
}

impl eframe::App for LauncherWindowApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if !self.fonts_ready {
            self.fonts_ready = true;
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Maximized(false));
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(900.0, 620.0)));
            ui.ctx().request_repaint();
            return;
        }
        if !self.centered {
            if let Some(mon) = ui.input(|i| i.viewport().monitor_size) {
                self.centered = true;
                let launcher_size = egui::vec2(900.0, 620.0);
                let pos = egui::pos2(
                    ((mon.x - launcher_size.x) * 0.5).max(0.0),
                    ((mon.y - launcher_size.y) * 0.5).max(0.0),
                );
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
            }
        }
        self.shell.ui_standalone_launcher(ui);

        if !self.launched
            && !self.shell.launcher.visible
            && !self.shell.launcher.opened_settings_from_launcher
        {
            self.launched = true;
            if let Ok(exe) = std::env::current_exe() {
                let mut cmd = std::process::Command::new(exe);
                if let Some(ref project_path) = self.shell.project_path {
                    cmd.arg(project_path);
                } else {
                    cmd.arg("--editor");
                }
                let _ = cmd.spawn();
            }
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }
}

struct MapveilApp {
    shell: ShellApp,
    /// `Context::set_fonts` only takes effect on the next frame.
    fonts_ready: bool,
    /// Whether the editor already spawned a launcher subprocess and is closing.
    returning_to_launcher: bool,
}

impl eframe::App for MapveilApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if !self.fonts_ready {
            self.fonts_ready = true;
            // Fonts installed at startup become active on the next frame.
            ui.ctx().request_repaint();
            return;
        }
        handle_edge_resize(ui.ctx());
        self.shell.ui(ui);

        if !self.returning_to_launcher && self.shell.launcher.visible {
            self.returning_to_launcher = true;
            if let Ok(exe) = std::env::current_exe() {
                let _ = std::process::Command::new(exe).arg("--launcher").spawn();
            }
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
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

    let args: Vec<String> = std::env::args().skip(1).collect();
    let force_launcher = args.iter().any(|a| a == "--launcher");
    let force_editor = args.iter().any(|a| a == "--editor" || a == "--enums")
        || std::env::var("MV_MODE").as_deref() == Ok("enums");
    let project_path_arg = args
        .iter()
        .find(|a| !a.starts_with('-'))
        .map(std::path::PathBuf::from);

    let startup_target = if force_launcher {
        mv_shell::features::project::startup::StartupTarget::Launcher
    } else if force_editor && project_path_arg.is_none() {
        mv_shell::features::project::startup::StartupTarget::Editor
    } else {
        mv_shell::features::project::startup::resolve_default_startup_target(
            project_path_arg.as_deref(),
        )
    };

    if matches!(
        startup_target,
        mv_shell::features::project::startup::StartupTarget::Launcher
    ) {
        let launcher_options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_app_id("mapveil_launcher")
                .with_decorations(false)
                .with_icon(mv_shell::app_icon())
                .with_maximized(false)
                .with_inner_size([900.0, 620.0])
                .with_resizable(false),
            persist_window: false,
            ..Default::default()
        };
        return eframe::run_native(
            "Mapveil Level Design",
            launcher_options,
            Box::new(move |cc| {
                theme::install_fonts(&cc.egui_ctx);
                theme::apply(&cc.egui_ctx, theme::ThemeChoice::Dark);

                let mut shell = ShellApp::from_console(console_buffer);
                shell.init_preferences(&cc.egui_ctx);
                shell.open_launcher();

                Ok(Box::new(LauncherWindowApp {
                    shell,
                    fonts_ready: false,
                    centered: false,
                    launched: false,
                }))
            }),
        );
    }

    let editor_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_decorations(false)
            .with_icon(mv_shell::app_icon())
            .with_maximized(true)
            .with_inner_size([1152.0, 720.0])
            .with_min_inner_size([1024.0, 620.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Mapveil Level Design",
        editor_options,
        Box::new(move |cc| {
            theme::install_fonts(&cc.egui_ctx);
            theme::apply(&cc.egui_ctx, theme::ThemeChoice::Dark);

            let mut shell = ShellApp::from_console(console_buffer);
            shell.init_preferences(&cc.egui_ctx);

            if let mv_shell::features::project::startup::StartupTarget::Project(path) =
                startup_target
            {
                if let Err(e) = shell.open_project_from_path(&path) {
                    tracing::warn!("Failed to auto-load project {}: {e}", path.display());
                    shell.open_launcher();
                } else {
                    shell.open_first_level();
                }
            }

            if std::env::var("MV_MODE").as_deref() == Ok("enums")
                || args.iter().any(|a| a == "--enums")
            {
                shell.active_mode = mv_shell::AppMode::Enums;
            }

            Ok(Box::new(MapveilApp {
                shell,
                fonts_ready: false,
                returning_to_launcher: false,
            }))
        }),
    )
}
