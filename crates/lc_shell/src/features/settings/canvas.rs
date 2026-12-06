//! Canvas settings tab.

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

pub fn render_canvas_section(app: &mut ShellApp, ui: &mut Ui, t: &Tokens) {
    let mut changed = false;
    let mut collapsed = false;

    SectionContainer::new("VIEWPORT & INTERACTION").show(
        ui,
        t,
        &mut collapsed,
        |_| {},
        |ui| {
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.canvas.show_grid_by_default,
                "Show level grid by default",
            )
            .changed()
            {
                changed = true;
            }
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.canvas.snap_to_grid_by_default,
                "Snap entities and shapes to grid by default",
            )
            .changed()
            {
                changed = true;
            }
            ui.add_space(8.0);

            ui.horizontal(|ui| {
                card_label(ui, "Zoom Speed", t);
                if ui
                    .add(
                        Slider::new(&mut app.preferences.canvas.zoom_sensitivity, 0.25..=3.0)
                            .step_by(0.05)
                            .suffix("x"),
                    )
                    .changed()
                {
                    changed = true;
                }
            });
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                card_label(ui, "Pan Speed", t);
                if ui
                    .add(
                        Slider::new(&mut app.preferences.canvas.pan_speed, 0.25..=3.0)
                            .step_by(0.05)
                            .suffix("x"),
                    )
                    .changed()
                {
                    changed = true;
                }
            });
            ui.add_space(6.0);

            ui.horizontal(|ui| {
                card_label(ui, "Checkerboard", t);
                if ui
                    .add(
                        DragValue::new(&mut app.preferences.canvas.checkerboard_tile_px)
                            .range(4..=64)
                            .suffix(" px"),
                    )
                    .changed()
                {
                    changed = true;
                }
            });
        },
    );

    if changed {
        app.save_preferences();
    }
}

