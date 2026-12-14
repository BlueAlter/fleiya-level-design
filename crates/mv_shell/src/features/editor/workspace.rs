//! Central workspace empty state shown when no document tabs are open.

use egui::{CornerRadius, Ui};
use mv_canvas::grid::draw_grid;
use mv_canvas::theme::Tokens;
use mv_ui_api::viewport::Viewport;

use crate::features::editor::shell_app::ShellApp;

/// Draws the workspace surface that replaces an empty central dock area.
///
/// The faint grid is a visual signature, not a canvas: it has no input handling
/// and no document state. The card offers the one safe action available without
/// a project tree selection: opening project settings.
pub fn render_workspace_empty(app: &mut ShellApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, CornerRadius::ZERO, t.bg);

    let mut viewport = Viewport::new(rect);
    viewport.set_zoom(1.0);
    // The workspace grid is decorative: suppress the red/green world axes so it
    // reads as a quiet background instead of an active canvas.
    let grid_tokens = Tokens {
        axis_x: t.grid_major,
        axis_y: t.grid_major,
        ..t
    };
    draw_grid(ui.painter(), rect, &viewport, 32, &grid_tokens);
    let _ = app;
}

#[cfg(test)]
mod tests {
    use super::*;
    use mv_core::project::Project;

    #[test]
    fn workspace_empty_state_renders_without_panicking() {
        let mut app = ShellApp::new(Project::new("Test"));
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            render_workspace_empty(&mut app, ui);
        });
        output.textures_delta.clear();
    }
}
