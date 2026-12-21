//! Canvas settings tab.

use egui::{ComboBox, DragValue, Slider, Ui};
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::ComboUiExt;

use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::checkbox::styled_checkbox;
use crate::shared::ui::section_container::SectionContainer;
use crate::shared::ui::workspace_metrics::card_label;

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
                if crate::shared::ui::slider::themed_slider(
                    ui,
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
                if crate::shared::ui::slider::themed_slider(
                    ui,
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
                card_label(ui, "World Render", t);
                let mode = &mut app.preferences.canvas.world_render_mode;
                ComboBox::from_id_salt("settings_world_render_mode")
                    .selected_text(mode.label())
                    .width(140.0)
                    .show_ui(ui, |ui| {
                        for val in mv_io::WorldRenderMode::ALL {
                            if ui.combo_value(mode, val, val.label()).changed() {
                                changed = true;
                            }
                        }
                    });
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
