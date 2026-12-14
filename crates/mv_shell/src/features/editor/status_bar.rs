//! Status bar rendering for the bottom window strip.

use egui::{Align, Layout, Ui};
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::{hud, hud_elided, rule, status_dot};

use crate::features::editor::shell_app::ShellApp;

/// Renders the full-width status bar at the bottom of the editor.
pub fn render_status_bar(app: &mut ShellApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());

    ui.horizontal_centered(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.add_space(theme::PANEL_PAD as f32);

        // 1. Grid coordinates
        if app.preferences.appearance.show_status_bar_coords {
            if let Some(pos) = app.cursor_grid_pos {
                hud(ui, &format!("GRID {}:{}", pos.x, pos.y), t.muted);
            } else {
                hud(ui, "GRID -", t.muted);
            }
            rule(ui, 12.0);
        }

        // 2. Zoom percentage
        hud(ui, &format!("{:.0}%", app.zoom_level * 100.0), t.muted);
        rule(ui, 12.0);

        // 3. Contextual LDtk controls hint
        let hint = app
            .session
            .active_layer
            .and_then(|id| app.project.defs.layer(id))
            .map(|def| match def.kind {
                mv_core::layer::LayerKind::Entities => {
                    "LMB: Select/Move/Place · RMB: Delete · Shift+LMB: Box Select · Alt+LMB: Pick"
                }
                _ => {
                    "LMB: Draw · RMB: Erase · Shift+Drag: Rect · Ctrl+Shift: Select · Alt+LMB: Pick"
                }
            })
            .unwrap_or_else(|| tool_label(&app.session.active_tool_name));
        hud(ui, hint, t.accent_ink);
        rule(ui, 12.0);

        // 4. Dirty indicator
        if app.is_dirty() {
            status_dot(ui, t.warn);
            hud(ui, "UNSAVED", t.warn);
        } else {
            hud(ui, "SAVED", t.faint);
        }

        // 5. Status message, right aligned.
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(theme::PANEL_PAD as f32);
            hud_elided(ui, &app.status_message, t.muted, 520.0);
        });
    });
}

/// Human-readable label for an active tool name.
///
/// Placement uses `Place #<uid>` internally so the entity tool can resolve the
/// definition; the status bar shows the user-facing action instead.
fn tool_label(name: &str) -> &str {
    if name.starts_with("Place #") {
        "Place Entity"
    } else {
        name
    }
}
