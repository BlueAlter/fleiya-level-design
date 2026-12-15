//! General settings tab.

use egui::{ComboBox, Ui};
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::{button, meta_row, ButtonKind};
use mv_io::WorkspaceStartupMode;

use super::state::SettingsViewState;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::checkbox::styled_checkbox;
use crate::shared::ui::section_container::SectionContainer;
use crate::shared::ui::workspace_metrics::card_label;

pub fn render_general_section(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut SettingsViewState,
) {
    let mut changed = false;
    let mut collapsed = false;
    SectionContainer::new("STARTUP & WORKFLOW").show(
        ui,
        t,
        &mut collapsed,
        |_| {},
        |ui| {
            ui.horizontal(|ui| {
                card_label(ui, "Startup Mode", t);
                let current = app.preferences.general.default_workspace;
                ComboBox::from_id_salt("settings_startup_workspace")
                    .selected_text(current.label())
                    .show_ui(ui, |ui| {
                        for mode in WorkspaceStartupMode::ALL {
                            if ui.selectable_label(current == mode, mode.label()).clicked() {
                                app.preferences.general.default_workspace = mode;
                                changed = true;
                            }
                        }
                    });
            });
            ui.add_space(6.0);

            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.general.show_launcher_on_startup,
                "Show project launcher on startup",
            )
            .changed()
            {
                changed = true;
            }
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.general.enable_editor_workspace,
                "Enable Editor Workspace",
            )
            .changed()
            {
                changed = true;
                if !app.preferences.general.enable_editor_workspace
                    && app.active_mode == crate::features::editor::app_mode::AppMode::Editor
                {
                    app.active_mode = crate::features::editor::app_mode::AppMode::Enums;
                }
            }
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                card_label(ui, "Language", t);
                let current_lang = app.preferences.general.language.clone();
                ComboBox::from_id_salt("settings_language")
                    .selected_text(current_lang.as_str())
                    .show_ui(ui, |ui| {
                        if ui
                            .selectable_label(current_lang == "en-US", "English (en-US)")
                            .clicked()
                        {
                            app.preferences.general.language = "en-US".to_string();
                            changed = true;
                        }
                    });
            });
            ui.add_space(6.0);

            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.general.auto_open_last_project,
                "Auto-open last project on startup",
            )
            .changed()
            {
                changed = true;
            }
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.general.confirm_before_exit_unsaved,
                "Confirm before discarding unsaved changes",
            )
            .changed()
            {
                changed = true;
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new("World zoom-out threshold").color(t.ink));
                ui.add_space(8.0);
                let mut pct = app
                    .preferences
                    .general
                    .world_zoom_out_threshold_pct
                    .clamp(10, 80);
                ui.spacing_mut().slider_width = 140.0;
                if crate::shared::ui::slider::themed_slider(
                    ui,
                    egui::Slider::new(&mut pct, 10..=80).show_value(false),
                )
                .changed()
                {
                    app.preferences.general.world_zoom_out_threshold_pct = pct;
                    changed = true;
                }
                if ui
                    .add_sized(
                        [52.0, 22.0],
                        egui::DragValue::new(&mut pct).range(10..=80).suffix("%"),
                    )
                    .changed()
                {
                    app.preferences.general.world_zoom_out_threshold_pct = pct;
                    changed = true;
                }
            });

            if let Some(last) = app.preferences.general.last_project_path.clone() {
                ui.add_space(8.0);
                meta_row(ui, "LAST PROJECT", &last);
                ui.add_space(4.0);
                if button(ui, "CLEAR RECENT PATH", ButtonKind::Ghost, true).clicked() {
                    app.preferences.general.last_project_path = None;
                    state.notice = Some("Cleared recent project path.".to_string());
                    changed = true;
                }
            }
            ui.add_space(4.0);
            let has_recent = !app.preferences.general.recent_projects.is_empty();
            if button(ui, "CLEAR RECENT PROJECTS", ButtonKind::Ghost, has_recent).clicked() {
                app.clear_recent_projects();
            }
        },
    );

    if changed {
        app.apply_preferences(ui.ctx());
        app.save_preferences();
    }
}
