//! Dockable Inspector panel on the right hosting entity inspector and level/layer properties.
//!
//! Replaces the old floating canvas Properties window with a dedicated docked inspector.

use egui::{vec2, DragValue, Id, RichText, ScrollArea, TextEdit, Ui};
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::collapsible_group;
use mv_feature_entities::EntityInspectorSection;
use mv_feature_layers::UpdateLayerInstanceCommand;
use mv_ui_api::context::EditorCtx;
use mv_ui_api::inspector::InspectorSection;
use mv_ui_api::view::{PanelId, PanelView};

/// Dockable panel view for inspecting active levels, layers, and entity instances.
pub struct InspectorPanel {
    sections: Vec<Box<dyn InspectorSection>>,
}

impl Default for InspectorPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl InspectorPanel {
    /// Panel ID constant for the inspector panel.
    pub const PANEL_ID: &'static str = "inspector";

    /// Constructs a new `InspectorPanel` seeded with entity inspection capabilities.
    pub fn new() -> Self {
        Self {
            sections: vec![Box::new(EntityInspectorSection::new())],
        }
    }
}

impl PanelView for InspectorPanel {
    fn id(&self) -> PanelId {
        PanelId::new(Self::PANEL_ID)
    }

    fn title(&self) -> &str {
        "Inspector"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut EditorCtx) {
        let t = Tokens::get(ui.ctx());
        let mut scroll_style = egui::style::ScrollStyle::thin();
        scroll_style.floating_allocated_width = 0.0;
        ui.spacing_mut().scroll = scroll_style;

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                ui.add_space(4.0);

                // 1. Check if any specialized inspector section applies (e.g. Entity selected)
                let sel = cx.selection().clone();
                let mut any_rendered = false;

                for section in self.sections.iter_mut() {
                    if section.applies(&sel) {
                        section.ui(ui, cx, &sel);
                        any_rendered = true;
                    }
                }

                // 2. If no specialized section applies, display active Level and per-level Layer properties
                if !any_rendered {
                    let active_lvl_opt = cx.active_level().and_then(|id| cx.project().level(id)).cloned();
                    const LABEL_W: f32 = 76.0;

                    if let Some(level) = active_lvl_opt {
                        collapsible_group(
                            ui,
                            &t,
                            Id::new(("inspector_level_grp", level.id)),
                            "LEVEL",
                            level.layers.len(),
                            Some(t.accent),
                            |ui| {
                                ui.horizontal(|ui| {
                                    left_label(ui, LABEL_W, "NAME", t.faint);
                                    ui.label(
                                        RichText::new(&level.name).strong().color(t.ink_strong),
                                    );
                                });
                                ui.horizontal(|ui| {
                                    left_label(ui, LABEL_W, "POSITION", t.faint);
                                    ui.label(format!(
                                        "{}, {}",
                                        level.world_pos.x, level.world_pos.y
                                    ));
                                });
                                ui.horizontal(|ui| {
                                    left_label(ui, LABEL_W, "SIZE", t.faint);
                                    ui.label(format!(
                                        "{} × {} px",
                                        level.size_px.x, level.size_px.y
                                    ));
                                });
                                ui.horizontal(|ui| {
                                    left_label(ui, LABEL_W, "DEPTH", t.faint);
                                    ui.label(format!("{}", level.world_depth));
                                });
                            },
                        );

                        if let Some(lay_id) = cx.active_layer() {
                            if let (Some(layer_def), Some(layer_inst)) = (
                                cx.project().defs.layer(lay_id).cloned(),
                                level.layer(lay_id).cloned(),
                            ) {
                                ui.add_space(6.0);
                                collapsible_group(
                                    ui,
                                    &t,
                                    Id::new(("inspector_layer_inst_grp", level.id, lay_id)),
                                    "LAYER (LEVEL)",
                                    1,
                                    Some(t.accent),
                                    |ui| {
                                        ui.horizontal(|ui| {
                                            left_label(ui, LABEL_W, "NAME", t.faint);
                                            ui.label(
                                                RichText::new(&layer_def.name)
                                                    .strong()
                                                    .color(t.ink_strong),
                                            );
                                        });
                                        ui.horizontal(|ui| {
                                            left_label(ui, LABEL_W, "KIND", t.faint);
                                            ui.label(format!("{:?}", layer_def.kind));
                                        });
                                        ui.horizontal(|ui| {
                                            left_label(ui, LABEL_W, "GRID SIZE", t.faint);
                                            ui.label(format!(
                                                "{} × {} px",
                                                layer_def.grid_size.x, layer_def.grid_size.y
                                            ));
                                        });

                                        ui.add_space(4.0);
                                        let mut visible = layer_inst.visible;
                                        let mut opacity_pct =
                                            (layer_inst.opacity * 100.0).round() as u32;
                                        let mut offset = layer_inst.px_offset;
                                        let mut doc_buf =
                                            layer_inst.doc.clone().unwrap_or_default();
                                        let doc_hint = layer_def
                                            .doc
                                            .as_deref()
                                            .filter(|s| !s.trim().is_empty())
                                            .unwrap_or("Per-level layer note...");
                                        let mut changed = false;

                                        ui.horizontal(|ui| {
                                            left_label(ui, LABEL_W, "VISIBLE", t.faint);
                                            if ui.checkbox(&mut visible, "").changed() {
                                                changed = true;
                                            }
                                        });
                                        ui.horizontal(|ui| {
                                            left_label(ui, LABEL_W, "OPACITY", t.faint);
                                            if ui
                                                .add(
                                                    DragValue::new(&mut opacity_pct)
                                                        .range(0..=100)
                                                        .suffix("%"),
                                                )
                                                .changed()
                                            {
                                                changed = true;
                                            }
                                        });
                                        ui.horizontal(|ui| {
                                            left_label(ui, LABEL_W, "OFFSET", t.faint);
                                            let ox = ui.add(
                                                DragValue::new(&mut offset.x)
                                                    .speed(1.0)
                                                    .prefix("X:"),
                                            );
                                            let oy = ui.add(
                                                DragValue::new(&mut offset.y)
                                                    .speed(1.0)
                                                    .prefix("Y:"),
                                            );
                                            if ox.changed() || oy.changed() {
                                                changed = true;
                                            }
                                        });
                                        ui.horizontal(|ui| {
                                            left_label(ui, LABEL_W, "DOC", t.faint);
                                            let w = ui.available_width().max(80.0);
                                            if ui
                                                .add(
                                                    TextEdit::singleline(&mut doc_buf)
                                                        .hint_text(doc_hint)
                                                        .desired_width(w),
                                                )
                                                .changed()
                                            {
                                                changed = true;
                                            }
                                        });

                                        if changed {
                                            let next_doc = if doc_buf.trim().is_empty() {
                                                None
                                            } else {
                                                Some(doc_buf)
                                            };
                                            cx.exec(UpdateLayerInstanceCommand::with_stroke(
                                                level.id,
                                                lay_id,
                                                visible,
                                                (opacity_pct.min(100) as f32) / 100.0,
                                                offset,
                                                next_doc,
                                                (level.id.0 << 16) ^ lay_id.0 ^ 0x4C41_5952,
                                            ));
                                        }
                                    },
                                );
                            }
                        }
                    } else {
                        ui.vertical_centered(|ui| {
                            ui.add_space(16.0);
                            ui.label(RichText::new("No active level selected.").color(t.muted));
                            ui.label(
                                RichText::new(
                                    "Double-click a level in the Project panel to inspect properties.",
                                )
                                .size(11.0)
                                .color(t.faint),
                            );
                        });
                    }
                }
            });
    }
}

fn left_label(ui: &mut Ui, width: f32, text: &str, color: egui::Color32) {
    ui.allocate_ui_with_layout(
        vec2(width, 20.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(width);
            ui.set_max_width(width);
            ui.label(RichText::new(text).size(10.5).color(color));
        },
    );
}
