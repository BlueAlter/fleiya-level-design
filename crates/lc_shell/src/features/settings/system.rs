//! System settings tab.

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

pub fn render_system_section(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut SettingsViewState,
) {
    let mut changed = false;
    let mut collapsed = false;

    SectionContainer::new("AUTO-SAVE & HISTORY").show(
        ui,
        t,
        &mut collapsed,
        |_| {},
        |ui| {
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.system.auto_save_enabled,
                "Enable automatic project saving when dirty",
            )
            .changed()
            {
                changed = true;
            }
            ui.add_space(6.0);

            ui.add_enabled_ui(app.preferences.system.auto_save_enabled, |ui| {
                ui.horizontal(|ui| {
                    card_label(ui, "Interval", t);
                    if ui
                        .add(
                            DragValue::new(&mut app.preferences.system.auto_save_interval_secs)
                                .range(30..=1800)
                                .suffix(" sec"),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                });
            });
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                card_label(ui, "Undo Limit", t);
                if ui
                    .add(
                        DragValue::new(&mut app.preferences.system.max_undo_history)
                            .range(20..=1000)
                            .suffix(" steps"),
                    )
                    .changed()
                {
                    changed = true;
                }
            });
        },
    );

    ui.add_space(12.0);
    let mut console_collapsed = false;
    SectionContainer::new("CONSOLE & LOGGING").show(
        ui,
        t,
        &mut console_collapsed,
        |_| {},
        |ui| {
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.system.console_default_debug,
                "Include DEBUG logs in console by default",
            )
            .changed()
            {
                changed = true;
            }
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.system.console_collapse_duplicates,
                "Collapse consecutive duplicate log lines",
            )
            .changed()
            {
                changed = true;
            }
        },
    );

    ui.add_space(12.0);
    let mut storage_collapsed = false;
    SectionContainer::new("CONFIGURATION STORAGE").show(
        ui,
        t,
        &mut storage_collapsed,
        |_| {},
        |ui| {
            let path_text = app
                .preferences_path
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "In-memory session (headless / tests)".to_string());
            meta_row(ui, "CONFIG FILE", &path_text);
            ui.add_space(10.0);

            ui.horizontal(|ui| {
                if button(ui, "RESET DOCK LAYOUT", ButtonKind::Secondary, true).clicked() {
                    app.reset_layout();
                    state.notice = Some("Dock layout restored to defaults.".to_string());
                }
                ui.add_space(8.0);
                if button(ui, "RESET ALL PREFERENCES", ButtonKind::Danger, true).clicked() {
                    app.preferences = lc_io::AppPreferences::default();
                    app.apply_preferences(ui.ctx());
                    app.save_preferences();
                    state.notice =
                        Some("All application preferences reset to defaults.".to_string());
                }
            });
        },
    );

    if changed {
        app.save_preferences();
    }
}

