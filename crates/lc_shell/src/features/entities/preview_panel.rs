//! Resizable right-hand `LIVE PREVIEW` and `FIELD SAMPLES` panels for Entities.

use egui::{Align, CornerRadius, FontId, Frame, Margin, RichText, ScrollArea, Stroke, Ui};
use lc_canvas::theme::{self, Tokens};
use lc_core::defs::{EntityDef, EntityRenderMode};
use lc_core::fields::{FieldType, FieldValue};
use lc_feature_entities::{
    analyze_field_visual_effects, format_field_value, PREVIEW_SAMPLE_ENTITY_ID_BASE,
};

use super::field_type_grid::field_type_color;
use super::preview::{preview_samples_for_entity, render_entity_live_preview};
use super::state::EntityViewState;
use crate::features::editor::shell_app::ShellApp;

/// Renders the resizable right panel split into separate resizable `LIVE PREVIEW` and `FIELD SAMPLES` panels.
pub fn render_right_preview_panel(
    app: &ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut EntityViewState,
    def: &EntityDef,
) {
    let samples = preview_samples_for_entity(app, def);
    let smart_rgba = def.smart_color(&samples, &app.project.defs.enums);
    let smart_overridden = smart_rgba != def.color;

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

            // Bottom Resizable Panel: FIELD SAMPLES
            let avail_h = ui.available_height();
            let max_samples_h = (avail_h - 110.0).max(120.0);
            let default_samples_h = (avail_h * 0.52).clamp(120.0, max_samples_h);

            egui::Panel::bottom("entity_field_samples_panel")
                .default_size(default_samples_h)
                .min_size(120.0)
                .max_size(max_samples_h)
                .resizable(true)
                .frame(Frame::new().fill(t.panel))
                .show(ui, |ui| {
                    ui.painter().hline(
                        ui.max_rect().x_range(),
                        ui.max_rect().top(),
                        Stroke::new(1.0, t.line),
                    );
                    render_field_samples_panel(
                        app,
                        ui,
                        t,
                        def,
                        &samples,
                        smart_rgba,
                        smart_overridden,
                    );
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

#[allow(clippy::too_many_arguments)]
fn render_field_samples_panel(
    app: &ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    def: &EntityDef,
    samples: &lc_core::fields::FieldValues,
    smart_rgba: [u8; 4],
    smart_overridden: bool,
) {
    // Header
    Frame::new()
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("FIELD SAMPLES")
                        .size(11.5)
                        .strong()
                        .color(t.ink_strong),
                );
                ui.label(
                    RichText::new(format!("({})", def.fields.len()))
                        .size(10.5)
                        .color(t.muted),
                );
            });
        });
    ui.painter().hline(
        ui.available_rect_before_wrap().x_range(),
        ui.cursor().min.y,
        Stroke::new(1.0, t.line),
    );

    Frame::new()
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width());

            ScrollArea::vertical()
                .id_salt(("entity_preview_scroll", def.id))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let scroll_w = (ui.available_width() - 8.0).max(100.0);
                    ui.set_max_width(scroll_w);

                    ui.label(
                        RichText::new(format!("Size: {}x{} px", def.size_px.x, def.size_px.y))
                            .size(11.0)
                            .color(t.muted),
                    );
                    let vis_label = if def.render_mode == EntityRenderMode::Tile {
                        def.tileset_id
                            .or_else(|| def.tile_rect.map(|r| r.tileset_id))
                            .and_then(|id| app.project.defs.tileset(id))
                            .map(|ts| format!("Tile: {}", ts.name))
                            .unwrap_or_else(|| "Tile".to_string())
                    } else {
                        format!("{:?}", def.render_mode)
                    };
                    ui.label(
                        RichText::new(format!("Visual: {vis_label}"))
                            .size(11.0)
                            .color(t.muted),
                    );
                    ui.label(
                        RichText::new(format!("Pivot: ({:.2}, {:.2})", def.pivot.x, def.pivot.y))
                            .size(11.0)
                            .color(t.muted),
                    );
                    if smart_overridden {
                        ui.label(
                            RichText::new(format!(
                                "Smart Color: #{:02X}{:02X}{:02X}",
                                smart_rgba[0], smart_rgba[1], smart_rgba[2]
                            ))
                            .size(11.0)
                            .color(t.accent_ink),
                        );
                    }
                    ui.label(
                        RichText::new(format!("Fields: {}", def.fields.len()))
                            .size(11.0)
                            .color(t.muted),
                    );

                    if !def.fields.is_empty() {
                        ui.add_space(8.0);
                        ui.separator();
                        ui.add_space(4.0);

                        for field in &def.fields {
                            let Some(val) = samples.get(&field.name) else {
                                continue;
                            };
                            let impacts = analyze_field_visual_effects(
                                field,
                                val,
                                &app.project.defs.enums,
                                16,
                            );
                            let affects = impacts.iter().any(|imp| imp.affects_entity());
                            let type_col = field_type_color(field.base_type());
                            let type_tag = preview_type_tag(&field.field_type);
                            let val_txt = format_sample_summary(val);

                            Frame::new()
                                .fill(t.sunken)
                                .stroke(t.hairline())
                                .corner_radius(CornerRadius::ZERO)
                                .inner_margin(Margin::symmetric(6, 4))
                                .show(ui, |ui| {
                                    ui.set_width((scroll_w - 14.0).max(80.0));
                                    ui.horizontal(|ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&field.name)
                                                    .size(11.0)
                                                    .strong()
                                                    .color(t.ink_strong),
                                            )
                                            .truncate(),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(type_tag)
                                                        .size(10.0)
                                                        .strong()
                                                        .color(type_col),
                                                );
                                            },
                                        );
                                    });
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format!("Sample: {val_txt}"))
                                                .size(10.5)
                                                .color(t.muted),
                                        )
                                        .truncate(),
                                    );
                                    for imp in impacts {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(imp.label())
                                                    .size(10.5)
                                                    .color(if affects {
                                                        t.accent_ink
                                                    } else {
                                                        t.faint
                                                    }),
                                            )
                                            .truncate(),
                                        );
                                    }
                                });
                            ui.add_space(4.0);
                        }
                    }
                });
        });
}

fn preview_type_tag(ft: &FieldType) -> String {
    let base = match ft {
        FieldType::Array(inner) => inner.as_ref(),
        other => other,
    };
    let short = match base {
        FieldType::Int => "Int",
        FieldType::Float => "Float",
        FieldType::Bool => "Bool",
        FieldType::String => "Str",
        FieldType::Multilines => "Text",
        FieldType::Color => "Color",
        FieldType::Enum(_) => "Enum",
        FieldType::Point => "Point",
        FieldType::EntityRef => "Ref",
        FieldType::FilePath => "File",
        FieldType::Tile => "Tile",
        FieldType::Array(_) => "Arr",
    };
    if matches!(ft, FieldType::Array(_)) {
        format!("[{short}]")
    } else {
        short.to_string()
    }
}

fn format_sample_summary(v: &FieldValue) -> String {
    match v {
        FieldValue::EntityRef(Some(id)) if id.0 >= PREVIEW_SAMPLE_ENTITY_ID_BASE => {
            format!("Target#{}", id.0 - PREVIEW_SAMPLE_ENTITY_ID_BASE + 1)
        }
        FieldValue::Array(items) => {
            let joined = items
                .iter()
                .map(format_sample_summary)
                .collect::<Vec<_>>()
                .join(", ");
            format!("[{joined}]")
        }
        other => format_field_value(other),
    }
}
