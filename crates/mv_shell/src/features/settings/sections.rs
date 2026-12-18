//! Category content dispatcher for the Settings workspace.

use egui::Ui;
use mv_canvas::theme::Tokens;

use super::appearance::render_appearance_section;
use super::canvas::render_canvas_section;
use super::general::render_general_section;
use super::keybindings::render_keybindings_section;
use super::project::{
    render_project_advanced, render_project_content, render_project_defaults,
    render_project_general,
};
use super::state::{SettingsCategory, SettingsViewState};
use super::system::render_system_section;
use crate::features::editor::shell_app::ShellApp;

/// Renders the right-hand section cards for a given [`SettingsCategory`].
pub fn render_category_sections(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut SettingsViewState,
    category: SettingsCategory,
    query_lower: &str,
) {
    match category {
        SettingsCategory::General => render_general_section(app, ui, t, state),
        SettingsCategory::Appearance => render_appearance_section(app, ui, t),
        SettingsCategory::Canvas => render_canvas_section(app, ui, t),
        SettingsCategory::Keybindings => {
            render_keybindings_section(app, ui, t, state, query_lower);
        }
        SettingsCategory::System => render_system_section(app, ui, t, state),
        SettingsCategory::ProjectGeneral => render_project_general(app, ui, t, state),
        SettingsCategory::ProjectDefaults => render_project_defaults(app, ui, t, state),
        SettingsCategory::ProjectContent => render_project_content(app, ui, t),
        SettingsCategory::ProjectAdvanced => render_project_advanced(app, ui, t),
    }
}
