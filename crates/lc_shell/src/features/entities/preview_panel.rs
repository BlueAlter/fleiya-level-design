//! Resizable right-hand `LIVE PREVIEW` and `ENTITY VALUES` panels for Entities.

use egui::{Align, Frame, Margin, RichText, Stroke, Ui};
use lc_canvas::theme::Tokens;
use lc_core::defs::EntityDef;

use super::fields_editor::render_entity_values_list_panel;
use super::preview::{preview_samples_for_entity, render_entity_live_preview};
use super::state::EntityViewState;
use crate::features::editor::shell_app::ShellApp;

/// Renders the resizable right panel split into separate resizable `LIVE PREVIEW` and `ENTITY VALUES` panels.
pub fn render_right_preview_panel(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut EntityViewState,
    def: &EntityDef,
) {
    let samples = preview_samples_for_entity(app, def);

    egui::Panel::right("entity_preview_right_panel")
        .default_size(300.0)
        .min_size(220.0)
        .max_size(520.0)
        .resizable(true)
        .frame(Frame::new().fill(t.panel))
        .show(ui, |ui| {
            let panel_w = ui.available_width();
            ui.set_max_width(panel_w);

            // Top Header: LIVE PREVIEW
            Frame::new()
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("LIVE PREVIEW")
                                .size(11.5)
                                .strong()
                                .color(t.ink_strong),
                        );
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{}x{}", def.size_px.x, def.size_px.y))
                                    .size(11.0)
                                    .color(t.muted),
                            );
                        });
                    });
                });
            ui.painter().hline(
                ui.available_rect_before_wrap().x_range(),
                ui.cursor().min.y,
                Stroke::new(1.0, t.line),
            );

            // Bottom Resizable Panel: ENTITY VALUES (single & array field list + add buttons)
            let avail_h = ui.available_height();
            let max_values_h = (avail_h - 110.0).max(140.0);
            let default_values_h = (avail_h * 0.55).clamp(140.0, max_values_h);

            egui::Panel::bottom("entity_values_panel")
                .default_size(default_values_h)
                .min_size(140.0)
                .max_size(max_values_h)
                .resizable(true)
                .frame(Frame::new().fill(t.panel))
                .show(ui, |ui| {
                    ui.painter().hline(
                        ui.max_rect().x_range(),
                        ui.max_rect().top(),
                        Stroke::new(1.0, t.line),
                    );
                    render_entity_values_list_panel(app, ui, t, state, def);
                });

            // Remaining Top Area: Live Preview Canvas
            egui::CentralPanel::default()
                .frame(
                    Frame::new()
                        .fill(t.panel)
                        .inner_margin(Margin::symmetric(10, 8)),
                )
                .show(ui, |ui| {
                    let preview_h = ui.available_height().max(80.0);
                    render_entity_live_preview(app, ui, t, def, &samples, preview_h);
                });

            if ui.rect_contains_pointer(ui.max_rect()) && ui.input(|i| i.pointer.any_pressed()) {
                state.focused_preview = true;
            }
        });
}
