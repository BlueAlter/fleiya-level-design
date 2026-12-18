//! CURRENT PROJECT settings pages inside the Settings workspace.

use egui::{DragValue, RichText, Ui};
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::meta_row;
use mv_core::{ProjectSettings, RenameProjectCommand, UpdateProjectSettingsCommand};

use super::state::SettingsViewState;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::section_container::SectionContainer;
use crate::shared::ui::text_field::{text_field, FieldStyle};
use crate::shared::ui::workspace_metrics::card_label;

/// Project identity, workspace path, and schema version.
pub fn render_project_general(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut SettingsViewState,
) {
    state.sync_project_name(&app.project.name);

    let mut identity_collapsed = false;
    SectionContainer::new("PROJECT IDENTITY").show(
        ui,
        t,
        &mut identity_collapsed,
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
        },
    );

    ui.add_space(12.0);
    let mut file_collapsed = false;
    SectionContainer::new("WORKSPACE FILE").show(
        ui,
        t,
        &mut file_collapsed,
        |_| {},
        |ui| {
            let project_file = app
                .project_path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "Unsaved project".to_string());
            meta_row(ui, "FILE PATH", &project_file);
            meta_row(ui, "SCHEMA VERSION", &app.project.version.to_string());
        },
    );
}

/// Default grid dimensions for newly created levels and layers.
pub fn render_project_defaults(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut SettingsViewState,
) {
    let mut collapsed = false;
    SectionContainer::new("GRID DEFAULTS").show(
        ui,
        t,
        &mut collapsed,
        |_| {},
        |ui| {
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

            ui.add_space(8.0);
            ui.label(
                RichText::new(
                    "Applies to newly created levels and layers. Changes are undoable and saved with project.mvproj.",
                )
                .size(11.5)
                .color(t.muted),
            );
        },
    );
}

/// Read-only project content summary.
pub fn render_project_content(app: &ShellApp, ui: &mut Ui, t: &Tokens) {
    let level_count: usize = app.project.worlds.iter().map(|w| w.levels.len()).sum();

    let mut summary_collapsed = false;
    SectionContainer::new("PROJECT CONTENT").show(
        ui,
        t,
        &mut summary_collapsed,
        |_| {},
        |ui| {
            meta_row(ui, "WORLDS", &app.project.worlds.len().to_string());
            meta_row(ui, "LEVELS", &level_count.to_string());
            meta_row(ui, "ENTITIES", &app.project.defs.entities.len().to_string());
            meta_row(ui, "TILESETS", &app.project.defs.tilesets.len().to_string());
            meta_row(ui, "ENUMS", &app.project.defs.enums.len().to_string());
            meta_row(ui, "LAYERS", &app.project.defs.layers.len().to_string());
        },
    );
}

/// Project identifiers, allocation counters, and command/save behavior.
pub fn render_project_advanced(app: &ShellApp, ui: &mut Ui, t: &Tokens) {
    let mut collapsed = false;
    SectionContainer::new("IDENTIFIERS & COUNTERS").show(
        ui,
        t,
        &mut collapsed,
        |_| {},
        |ui| {
            let iid = if app.project.iid.is_empty() {
                "Unassigned".to_string()
            } else {
                app.project.iid.to_string()
            };
            meta_row(ui, "PROJECT IID", &iid);
            meta_row(ui, "IID SEED", &app.project.iid_seed.to_string());
            let next_iid = app
                .project
                .next_iid
                .map_or_else(|| "None".to_string(), |value| value.to_string());
            meta_row(ui, "NEXT IID", &next_iid);
            let next_entity = app
                .project
                .next_entity_id
                .map_or_else(|| "None".to_string(), |value| value.to_string());
            meta_row(ui, "NEXT ENTITY ID", &next_entity);

            ui.add_space(8.0);
            ui.label(
                RichText::new(
                    "Project settings are applied through undoable commands and saved with project.mvproj.",
                )
                .size(11.5)
                .color(t.muted),
            );
        },
    );
}
