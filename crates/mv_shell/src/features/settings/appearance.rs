//! Appearance settings tab.

use egui::{ComboBox, Ui};
use mv_canvas::theme::{ThemeFamily, ThemeMode, Tokens};
use mv_canvas::widgets::{button, ButtonKind};

use super::theme::{
    theme_family_from_pref, theme_family_pref, theme_mode_from_pref, theme_pref_from_mode,
};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::checkbox::styled_checkbox;
use crate::shared::ui::icon_button::{icon_button, IconButtonStyle};
use crate::shared::ui::section_container::SectionContainer;
use crate::shared::ui::workspace_metrics::{card_label, CONTROL_HEIGHT_FORM};

pub fn render_appearance_section(app: &mut ShellApp, ui: &mut Ui, t: &Tokens) {
    let mut changed = false;
    let mut collapsed = false;

    SectionContainer::new("COLOR PALETTE").show(
        ui,
        t,
        &mut collapsed,
        |_| {},
        |ui| {
            // Theme family: the palette itself. The mode below picks which of
            // the family's two variants (dark/light) is used.
            ui.horizontal(|ui| {
                card_label(ui, "Editor Theme", t);
                let active_family = theme_family_from_pref(app.preferences.appearance.theme_family);
                ComboBox::from_id_salt("settings_theme_family")
                    .selected_text(active_family.label())
                    .width(200.0)
                    .show_ui(ui, |ui| {
                        for family in ThemeFamily::ALL {
                            if ui
                                .selectable_label(active_family == family, family.label())
                                .clicked()
                            {
                                app.preferences.appearance.theme_family = theme_family_pref(family);
                                changed = true;
                            }
                        }
                    });
            });

            ui.add_space(8.0);

            // 1x1 icon buttons: system, dark, light.
            ui.horizontal(|ui| {
                card_label(ui, "Theme Mode", t);
                let gap = 6.0;
                ui.spacing_mut().item_spacing.x = gap;
                let active_mode = theme_mode_from_pref(app.preferences.appearance.theme);
                for mode in ThemeMode::ALL {
                    let style = IconButtonStyle::bordered()
                        .selected(active_mode == mode)
                        .square();
                    let resp = icon_button(ui, mode.icon(), CONTROL_HEIGHT_FORM, style)
                        .on_hover_text(mode.label());
                    if resp.clicked() {
                        app.preferences.appearance.theme = theme_pref_from_mode(mode);
                        changed = true;
                    }
                }
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                card_label(ui, "UI Scale", t);
                const UI_SCALE_PRESETS: &[f32] = &[0.75, 0.85, 1.0, 1.15, 1.25, 1.5, 1.75, 2.0];
                let current_scale = app.preferences.appearance.ui_scale;
                let selected_label = format!("{current_scale:.2}x");
                egui::ComboBox::from_id_salt("settings_ui_scale_combo")
                    .selected_text(selected_label)
                    .width(88.0)
                    .show_ui(ui, |ui| {
                        for &preset in UI_SCALE_PRESETS {
                            let label = format!("{preset:.2}x");
                            let is_selected = (current_scale - preset).abs() < 0.005;
                            if ui.selectable_label(is_selected, label).clicked() {
                                app.preferences.appearance.ui_scale = preset;
                                changed = true;
                            }
                        }
                    });
                if ui
                    .add(
                        egui::DragValue::new(&mut app.preferences.appearance.ui_scale)
                            .range(0.75..=2.0)
                            .speed(0.05)
                            .max_decimals(2)
                            .suffix("x"),
                    )
                    .changed()
                {
                    changed = true;
                }
                if button(ui, "1.0X", ButtonKind::Ghost, true).clicked() {
                    app.preferences.appearance.ui_scale = 1.0;
                    changed = true;
                }
            });
        },
    );

    ui.add_space(12.0);
    let mut chrome_collapsed = false;
    SectionContainer::new("WORKSPACE CHROME").show(
        ui,
        t,
        &mut chrome_collapsed,
        |_| {},
        |ui| {
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.appearance.show_workspace_titles,
                "Show centered workspace title in top menu bar",
            )
            .changed()
            {
                changed = true;
            }
            if styled_checkbox(
                ui,
                t,
                &mut app.preferences.appearance.show_status_bar_coords,
                "Show cursor grid coordinates in status bar",
            )
            .changed()
            {
                changed = true;
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                card_label(ui, "Documentation", t);
                let mode = &mut app.preferences.appearance.documentation_mode;
                let selected_text = match mode {
                    mv_io::DocumentationDisplayMode::TabBar => "Tab in Workspace",
                    mv_io::DocumentationDisplayMode::Dialog => "Dialog",
                    mv_io::DocumentationDisplayMode::Disabled => "Disabled",
                };
                ComboBox::from_id_salt("settings_documentation_mode")
                    .selected_text(selected_text)
                    .show_ui(ui, |ui| {
                        for (val, label) in [
                            (mv_io::DocumentationDisplayMode::TabBar, "Tab in Workspace"),
                            (mv_io::DocumentationDisplayMode::Dialog, "Dialog"),
                            (mv_io::DocumentationDisplayMode::Disabled, "Disabled"),
                        ] {
                            if ui.selectable_value(mode, val, label).changed() {
                                changed = true;
                            }
                        }
                    });
            });
        },
    );

    ui.add_space(12.0);
    let mut icons_collapsed = false;
    SectionContainer::new("ICON SET").show(
        ui,
        t,
        &mut icons_collapsed,
        |_| {},
        |ui| {
            ui.label(
                egui::RichText::new(
                    "Every semantic icon available to the editor, with its stable name.",
                )
                .size(11.5)
                .color(t.muted),
            );
            ui.add_space(8.0);
            mv_canvas::icons::gallery(ui);
        },
    );

    if changed {
        app.apply_preferences(ui.ctx());
        app.save_preferences();
    }
}
