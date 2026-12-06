//! Project settings tab.

use egui::{ComboBox, DragValue, RichText, Slider, Ui};
use lc_canvas::theme::{ThemeFamily, ThemeMode, Tokens};
use lc_canvas::widgets::{button, hud, meta_row, ButtonKind};
use lc_core::{ProjectSettings, RenameProjectCommand, UpdateProjectSettingsCommand};
use lc_io::WorkspaceStartupMode;

use super::state::SettingsViewState;
use super::theme::{
    theme_family_from_pref, theme_family_pref, theme_mode_from_pref, theme_pref_from_mode,
};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::checkbox::styled_checkbox;
use crate::shared::ui::icon_button::{icon_button, IconButtonStyle};
use crate::shared::ui::section_container::SectionContainer;
use crate::shared::ui::text_field::{text_field, FieldStyle};
use crate::shared::ui::workspace_metrics::{card_label, CONTROL_HEIGHT_FORM};

pub fn render_project_section(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut SettingsViewState,
) {
    state.sync_project_name(&app.project.name);

    let mut collapsed = false;
    SectionContainer::new("PROJECT CONFIGURATION").show(
        ui,
        t,
        &mut collapsed,
        |_| {},
        |ui| {
            ui.horizontal(|ui| {
                card_label(ui, "Project Name", t);
                let res = text_field(
                    ui,
                    &mut state.project_name_draft,
                    FieldStyle::default()
                        .with_outline(true)
                        .with_hint("Project title"),
                );
                if res.cancelled {
                    state.project_name_draft = app.project.name.clone();
                } else if res.committed {
                    let trimmed = state.project_name_draft.trim().to_string();
                    if trimmed.is_empty() {
                        state.project_name_draft = app.project.name.clone();
                        state.notice = Some("Project name cannot be empty.".to_string());
                    } else if trimmed != app.project.name {
                        app.execute_command(Box::new(RenameProjectCommand::new(trimmed.clone())));
                        state.synced_project_name = Some(trimmed);
                        state.notice = Some("Updated project name (undoable).".to_string());
                    }
                }
            });
            ui.add_space(8.0);

            let mut grid = app.project.settings.default_grid_size;
            let mut grid_changed = false;
            ui.horizontal(|ui| {
                card_label(ui, "Default Grid", t);
                ui.label(RichText::new("W").color(t.muted));
                if ui
                    .add(DragValue::new(&mut grid.x).range(1..=512).suffix(" px"))
                    .changed()
                {
                    grid_changed = true;
                }
                ui.add_space(8.0);
                ui.label(RichText::new("H").color(t.muted));
                if ui
                    .add(DragValue::new(&mut grid.y).range(1..=512).suffix(" px"))
                    .changed()
                {
                    grid_changed = true;
                }
            });

            if grid_changed && grid != app.project.settings.default_grid_size {
                app.execute_command(Box::new(UpdateProjectSettingsCommand::new(
                    ProjectSettings {
                        default_grid_size: grid,
                    },
                )));
                state.notice = Some(format!(
                    "Updated default grid size to {} x {} px (undoable).",
                    grid.x, grid.y
                ));
            }

            ui.add_space(10.0);
            hud(ui, "PROJECT METADATA", t.faint);
            ui.add_space(6.0);
            let project_file = app
                .project_path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "Unsaved project".to_string());
            meta_row(ui, "FILE PATH", &project_file);
            meta_row(ui, "SCHEMA VERSION", &app.project.version.to_string());
            meta_row(ui, "WORLDS", &app.project.worlds.len().to_string());
            meta_row(ui, "ENTITIES", &app.project.defs.entities.len().to_string());
            meta_row(ui, "TILESETS", &app.project.defs.tilesets.len().to_string());
            meta_row(ui, "ENUMS", &app.project.defs.enums.len().to_string());
            meta_row(ui, "LAYERS", &app.project.defs.layers.len().to_string());
        },
    );
}
