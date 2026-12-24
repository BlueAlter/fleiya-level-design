//! Right-hand `LIVE PREVIEW` and `ENTITY VALUES` bodies for Entities.

use egui::Ui;
use mv_canvas::theme::Tokens;
use mv_core::defs::EntityDef;

use super::fields_editor::render_entity_values_list_panel;
use super::preview::{preview_samples_for_entity, render_entity_live_preview};
use super::state::EntityViewState;
use crate::features::editor::shell_app::ShellApp;

/// Renders the `LIVE PREVIEW` dock panel body.
pub fn render_entity_preview_body(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut EntityViewState,
    def: &EntityDef,
) {
    let samples = preview_samples_for_entity(app, def);
    let preview_h = ui.available_height().max(80.0);
    render_entity_live_preview(app, ui, t, def, &samples, preview_h);
    if ui.rect_contains_pointer(ui.max_rect()) && ui.input(|i| i.pointer.any_pressed()) {
        state.focused_preview = true;
    }
}

/// Renders the `ENTITY VALUES` dock panel body.
pub fn render_entity_values_body(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut EntityViewState,
    def: &EntityDef,
) {
    render_entity_values_list_panel(app, ui, t, state, def);
}
