//! Dockable Inspector panel on the right hosting World Settings, Level Properties,
//! Level Custom Fields, per-level Layer Properties, and Entity Inspector.

<<<<<<< Updated upstream
use egui::{vec2, Color32, ComboBox, DragValue, Id, RichText, ScrollArea, TextEdit, Ui};
use mv_canvas::theme::Tokens;
=======
use crate::features::layers::visuals_card::apply_tag_event;
use crate::shared::ui::tag_row::tag_row;
use crate::shared::ui::workspace_metrics::CONTROL_HEIGHT_FORM;
use egui::{vec2, ComboBox, DragValue, Id, RichText, ScrollArea, Ui};
use mv_canvas::theme::{self, Tokens};
>>>>>>> Stashed changes
use mv_canvas::widgets::collapsible_group;
use mv_core::fields::{FieldDef, FieldType, FieldValue};
use mv_core::level::Level;
use mv_core::world::{World, WorldLayout};
use mv_feature_entities::EntityInspectorSection;
use mv_feature_layers::UpdateLayerInstanceCommand;
use mv_feature_world::layer_tag_commands::{
    PruneUnusedWorldLayersCommand, SetWorldLayerTagsCommand,
};
use mv_feature_world::{
    LevelPropertiesSnapshot, SetLevelFieldValuesCommand, UpdateLevelPropertiesCommand,
    UpdateWorldPropertiesCommand,
};
use mv_ui_api::context::EditorCtx;
use mv_ui_api::events::EditorEvent;
use mv_ui_api::inspector::InspectorSection;
use mv_ui_api::view::{PanelId, PanelView};

/// Fixed width of the label column so every row is a table cell.
const LABEL_W: f32 = 92.0;
/// Height shared by every field, button and drag value in the panel.
const ROW_H: f32 = 22.0;
/// Vertical gap between rows.
const ROW_GAP: f32 = 3.0;

/// Dockable panel view for inspecting active worlds, levels, layers, and entity instances.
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
<<<<<<< Updated upstream
                let content_w = ui.available_width().max(80.0);
=======
                theme::apply_form_style(ui, &t);
                let content_w = (ui.available_width() - 4.0).max(80.0);
>>>>>>> Stashed changes
                ui.set_min_width(content_w);
                ui.set_max_width(content_w);
                ui.add_space(4.0);

                // World mode owns the world and the level selected on the world canvas.
                if let Some(world_id) = cx.active_world_mode() {
                    if let Some(world) = cx.project().world(world_id).cloned() {
                        render_world_settings_group(ui, cx, &t, &world);
                        ui.add_space(6.0);
                    }
                    if let Some(level) = cx
                        .active_level()
                        .and_then(|id| cx.project().level(id))
                        .cloned()
                    {
                        render_level_properties_group(ui, cx, &t, &level);
                        ui.add_space(6.0);
                        render_level_custom_fields_group(ui, cx, &t, &level);
                    }
                    return;
                }

                // Level mode follows the current selection: entity, then layer, then level.
                // A session-wide selection can outlive the tab it was made in, so an entity
                // is only trusted here when it actually lives in the level on screen;
                // otherwise the section renders nothing and the panel would look empty.
                let sel = cx.selection().clone();
                let entities_here = match (sel.entities(), cx.active_level()) {
                    (Some(ids), Some(level_id)) if !ids.is_empty() => {
                        !mv_feature_entities::inspector::entities_in_level(
                            cx.project(),
                            level_id,
                            ids,
                        )
                        .is_empty()
                    }
                    _ => false,
                };
                if entities_here {
                    for section in self.sections.iter_mut() {
                        if section.applies(&sel) {
                            section.ui(ui, cx, &sel);
                            return;
                        }
                    }
                }

                let Some(level) = cx
                    .active_level()
                    .and_then(|id| cx.project().level(id))
                    .cloned()
                else {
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
                    return;
                };

                // The selected layer leads, because that is what the user last picked.
                // Level properties stay below it: the inspector is the only place that
                // edits a level's name, size and background. Level custom fields stay in
                // World Mode so one level never needs two property blocks here.
                if let Some(lay_id) = cx.active_layer() {
                    render_layer_instance_group(ui, cx, &t, &level, lay_id);
                    ui.add_space(6.0);
                }
                render_level_properties_group(ui, cx, &t, &level);
            });
    }
}

fn render_world_settings_group(ui: &mut Ui, cx: &mut EditorCtx, t: &Tokens, world: &World) {
    collapsible_group(
        ui,
        t,
        Id::new(("inspector_world_settings", world.id)),
        &format!("WORLD SETTINGS: \"{}\"", world.name),
        world.levels.len(),
        Some(t.accent),
        |ui| {
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            let mut name = world.name.clone();
            let mut layout = world.layout;
            let mut gv_grid = world.gridvania_grid_size();
            let mut new_lvl_size = world.default_new_level_size;
            let mut changed = false;

            table_row(ui, t, "IID", |ui| {
                render_iid_row(ui, t, &world.iid);
            });

            table_row(ui, t, "World identifier", |ui| {
                let w = ui.available_width();
                if ui
                    .add_sized(
                        [w, ROW_H],
                        theme::form_text_edit(&mut name).desired_width(w),
                    )
                    .changed()
                {
                    changed = true;
                }
            });

            table_row(ui, t, "World layout", |ui| {
                let label = match layout {
                    WorldLayout::Free => "Free",
                    WorldLayout::GridVania => "GridVania",
                    WorldLayout::LinearHorizontal => "LinearHorizontal",
                    WorldLayout::LinearVertical => "LinearVertical",
                };
                ComboBox::from_id_salt(("world_layout_combo", world.id))
                    .selected_text(label)
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        for (opt, text) in [
                            (WorldLayout::Free, "Free"),
                            (WorldLayout::GridVania, "GridVania"),
                            (WorldLayout::LinearHorizontal, "LinearHorizontal"),
                            (WorldLayout::LinearVertical, "LinearVertical"),
                        ] {
                            if ui.selectable_value(&mut layout, opt, text).changed() {
                                changed = true;
                            }
                        }
                    });
            });

            table_row(ui, t, "Gridvania grid", |ui| {
                let w = ui.available_width();
                let mut gx = gv_grid.x.max(16);
                let mut gy = gv_grid.y.max(16);
                ui.spacing_mut().interact_size = vec2(w, ROW_H);
                let rx = ui.add_sized(
                    [w, ROW_H],
                    DragValue::new(&mut gx).range(16..=4096).prefix("W: "),
                );
                let ry = ui.add_sized(
                    [w, ROW_H],
                    DragValue::new(&mut gy).range(16..=4096).prefix("H: "),
                );
                if rx.changed() || ry.changed() {
                    gv_grid = glam::UVec2::new(gx, gy);
                    changed = true;
                }
            });

            table_row(ui, t, "Default level size", |ui| {
                let w = ui.available_width();
                let mut lw = new_lvl_size.x.max(16);
                let mut lh = new_lvl_size.y.max(16);
                ui.spacing_mut().interact_size = vec2(w, ROW_H);
                let rx = ui.add_sized(
                    [w, ROW_H],
                    DragValue::new(&mut lw).range(16..=8192).prefix("W: "),
                );
                let ry = ui.add_sized(
                    [w, ROW_H],
                    DragValue::new(&mut lh).range(16..=8192).prefix("H: "),
                );
                if rx.changed() || ry.changed() {
                    new_lvl_size = glam::UVec2::new(lw, lh);
                    changed = true;
                }
            });

            if changed {
                cx.exec(UpdateWorldPropertiesCommand::with_stroke(
                    world.id,
                    name,
                    layout,
                    Some(gv_grid),
                    new_lvl_size,
                    world.id.0 ^ 0x574F_524C,
                ));
            }

            // Layer Tags moved from floating toolbar into World Settings Inspector
            let mut inc_buf = world.included_layer_tags.join(", ");
            let mut exc_buf = world.excluded_layer_tags.join(", ");
            let mut tags_changed = false;
            table_row(ui, t, "Include tags", |ui| {
                let w = ui.available_width();
                if ui
                    .add_sized(
                        [w, ROW_H],
                        row_text_edit(&mut inc_buf)
                            .desired_width(w)
                            .hint_text("all (e.g. tundra, core)"),
                    )
                    .changed()
                {
                    tags_changed = true;
                }
            });
            table_row(ui, t, "Exclude tags", |ui| {
                let w = ui.available_width();
                if ui
                    .add_sized(
                        [w, ROW_H],
                        row_text_edit(&mut exc_buf)
                            .desired_width(w)
                            .hint_text("e.g. lava, debug"),
                    )
                    .changed()
                {
                    tags_changed = true;
                }
            });
            if tags_changed {
                let parse_csv = |s: &str| -> Vec<String> {
                    s.split(',')
                        .map(str::trim)
                        .filter(|p| !p.is_empty())
                        .map(ToOwned::to_owned)
                        .collect()
                };
                cx.exec(SetWorldLayerTagsCommand::with_stroke(
                    world.id,
                    parse_csv(&inc_buf),
                    parse_csv(&exc_buf),
                    world.id.0.wrapping_add(0x5754_4701),
                ));
            }
            let unused = PruneUnusedWorldLayersCommand::count_unused(cx.project(), world.id);
            if unused > 0
                && ui
                    .add_sized(
                        [ui.available_width(), ROW_H],
                        egui::Button::new(format!("Prune {unused} unused layers")),
                    )
                    .clicked()
            {
                cx.exec(PruneUnusedWorldLayersCommand::new(world.id));
            }
        },
    );
}

fn render_level_properties_group(ui: &mut Ui, cx: &mut EditorCtx, t: &Tokens, level: &Level) {
    collapsible_group(
        ui,
        t,
        Id::new(("inspector_level_grp", level.id)),
        &format!("LEVEL PROPERTIES: \"{}\"", level.name),
        level.layers.len(),
        Some(t.accent),
        |ui| {
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            let mut snap = LevelPropertiesSnapshot {
                name: level.name.clone(),
                use_auto_identifier: level.use_auto_identifier,
                world_depth: level.world_depth,
                world_pos: level.world_pos,
                size_px: level.size_px,
                bg_color: level.bg_color,
                bg_rel_path: level.bg_rel_path.clone(),
            };
            let mut changed = false;

            table_row(ui, t, "IID", |ui| {
                render_iid_row(ui, t, &level.iid);
            });

            table_row(ui, t, "Level identifier", |ui| {
                let w = ui.available_width();
<<<<<<< Updated upstream
                let check_w = 54.0;
                let text_w = (w - check_w - 4.0).floor().max(24.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_sized(
                            [text_w, ROW_H],
                            row_text_edit(&mut snap.name).desired_width(text_w),
=======
                let check_w = 64.0;
                if w >= 165.0 {
                    let text_w = (w - check_w - 4.0).floor().max(24.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if ui
                            .add_sized(
                                [text_w, ROW_H],
                                theme::form_text_edit(&mut snap.name).desired_width(text_w),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        if ui.checkbox(&mut snap.use_auto_identifier, "auto").changed() {
                            changed = true;
                        }
                    });
                } else {
                    if ui
                        .add_sized(
                            [w, ROW_H],
                            theme::form_text_edit(&mut snap.name).desired_width(w),
>>>>>>> Stashed changes
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui.checkbox(&mut snap.use_auto_identifier, "auto").changed() {
                        changed = true;
                    }
                });
            });

            table_row(ui, t, "World depth", |ui| {
                let w = ui.available_width();
                let btn_w = ROW_H;
                let dv_w = (w - 2.0 * btn_w - 12.0).floor().max(24.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    ui.spacing_mut().button_padding = vec2(2.0, 2.0);
                    ui.spacing_mut().interact_size = vec2(dv_w, ROW_H);
                    if ui
                        .add_sized(
                            [dv_w, ROW_H],
                            DragValue::new(&mut snap.world_depth).range(-64..=64),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    ui.spacing_mut().interact_size = vec2(btn_w, ROW_H);
                    if ui
                        .add_sized([btn_w, ROW_H], egui::Button::new("↑"))
                        .clicked()
                    {
                        snap.world_depth += 1;
                        changed = true;
                    }
                    if ui
                        .add_sized([btn_w, ROW_H], egui::Button::new("↓"))
                        .clicked()
                    {
                        snap.world_depth -= 1;
                        changed = true;
                    }
                });
            });

            table_row(ui, t, "World coords", |ui| {
                let w = ui.available_width();
                ui.spacing_mut().interact_size = vec2(w, ROW_H);
                let rx = ui.add_sized(
                    [w, ROW_H],
                    DragValue::new(&mut snap.world_pos.x)
                        .speed(4.0)
                        .prefix("X: ")
                        .suffix(" px"),
                );
                let ry = ui.add_sized(
                    [w, ROW_H],
                    DragValue::new(&mut snap.world_pos.y)
                        .speed(4.0)
                        .prefix("Y: ")
                        .suffix(" px"),
                );
                if rx.changed() || ry.changed() {
                    changed = true;
                }
            });

            table_row(ui, t, "Size", |ui| {
                let w = ui.available_width();
                let mut lw = snap.size_px.x.max(16);
                let mut lh = snap.size_px.y.max(16);
                ui.spacing_mut().interact_size = vec2(w, ROW_H);
                let rw = ui.add_sized(
                    [w, ROW_H],
                    DragValue::new(&mut lw)
                        .range(16..=8192)
                        .speed(8.0)
                        .prefix("W: ")
                        .suffix(" px"),
                );
                let rh = ui.add_sized(
                    [w, ROW_H],
                    DragValue::new(&mut lh)
                        .range(16..=8192)
                        .speed(8.0)
                        .prefix("H: ")
                        .suffix(" px"),
                );
                if rw.changed() || rh.changed() {
                    snap.size_px = glam::UVec2::new(lw, lh);
                    changed = true;
                }
            });

            table_row(ui, t, "Bg color", |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().interact_size.x = ROW_H;
                    let c = snap.bg_color.unwrap_or([40, 44, 52, 255]);
                    let mut c32 = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], 255);
                    if ui.color_edit_button_srgba(&mut c32).changed() {
                        snap.bg_color = Some([c32.r(), c32.g(), c32.b(), 255]);
                        changed = true;
                    }
                    if snap.bg_color.is_some() {
                        if ui.button("Reset").clicked() {
                            snap.bg_color = None;
                            changed = true;
                        }
                    } else {
                        ui.label(RichText::new("(default)").small().color(t.muted));
                    }
                });
            });

            table_row(ui, t, "Bg image", |ui| {
                let w = ui.available_width();
                let clear_w = if snap.bg_rel_path.is_some() {
                    ROW_H + 4.0
                } else {
                    0.0
                };
                let text_w = (w - clear_w).floor().max(24.0);
                let mut path_buf = snap.bg_rel_path.clone().unwrap_or_default();
                ui.horizontal(|ui| {
                    if ui
                        .add_sized(
                            [text_w, ROW_H],
                            row_text_edit(&mut path_buf)
                                .desired_width(text_w)
                                .hint_text("[ No image ]"),
                        )
                        .changed()
                    {
                        snap.bg_rel_path = if path_buf.trim().is_empty() {
                            None
                        } else {
                            Some(path_buf)
                        };
                        changed = true;
                    }
                    if snap.bg_rel_path.is_some()
                        && ui
                            .add_sized([ROW_H, ROW_H], egui::Button::new("×"))
                            .clicked()
                    {
                        snap.bg_rel_path = None;
                        changed = true;
                    }
                });
            });

            if changed {
                cx.exec(UpdateLevelPropertiesCommand::with_stroke(
                    level.id,
                    snap,
                    level.id.0 ^ 0x4C45_564C,
                ));
            }
        },
    );
}

fn render_layer_instance_group(
    ui: &mut Ui,
    cx: &mut EditorCtx,
    t: &Tokens,
    level: &Level,
    lay_id: mv_core::id::LayerDefId,
) {
    let (Some(layer_def), Some(layer_inst)) = (
        cx.project().defs.layer(lay_id).cloned(),
        level.layer(lay_id).cloned(),
    ) else {
        return;
    };
    collapsible_group(
        ui,
        t,
        Id::new(("inspector_layer_inst_grp", level.id, lay_id)),
        "LAYER (LEVEL)",
        1,
        Some(t.accent),
        |ui| {
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            table_row(ui, t, "IID", |ui| {
                render_iid_row(ui, t, &layer_inst.iid);
            });
            table_row(ui, t, "NAME", |ui| {
                ui.spacing_mut().interact_size.x = ROW_H;
                ui.label(RichText::new(&layer_def.name).strong().color(t.ink_strong));
            });
            table_row(ui, t, "KIND", |ui| {
                ui.spacing_mut().interact_size.x = ROW_H;
                ui.label(format!("{:?}", layer_def.kind));
            });
            table_row(ui, t, "GRID SIZE", |ui| {
                ui.spacing_mut().interact_size.x = ROW_H;
                ui.label(format!(
                    "{} × {} px",
                    layer_def.grid_size.x, layer_def.grid_size.y
                ));
            });

            let mut visible = layer_inst.visible;
            let mut opacity_pct = (layer_inst.opacity * 100.0).round() as u32;
            let mut offset = layer_inst.px_offset;
            let mut doc_buf = layer_inst.doc.clone().unwrap_or_default();
            let doc_hint = layer_def
                .doc
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("Per-level layer note...");
            let mut changed = false;

            table_row(ui, t, "VISIBLE", |ui| {
                ui.spacing_mut().interact_size.x = ROW_H;
                if ui.checkbox(&mut visible, "").changed() {
                    changed = true;
                }
            });
            table_row(ui, t, "OPACITY", |ui| {
                let w = ui.available_width();
                ui.spacing_mut().interact_size = vec2(w, ROW_H);
                if ui
                    .add_sized(
                        [w, ROW_H],
                        DragValue::new(&mut opacity_pct).range(0..=100).suffix(" %"),
                    )
                    .changed()
                {
                    changed = true;
                }
            });
            table_row(ui, t, "OFFSET", |ui| {
                ui.horizontal(|ui| {
                    let half = split_row_width(ui);
                    let ox = ui.add_sized(
                        [half, ROW_H],
                        DragValue::new(&mut offset.x).speed(1.0).prefix("X: "),
                    );
                    let oy = ui.add_sized(
                        [half, ROW_H],
                        DragValue::new(&mut offset.y).speed(1.0).prefix("Y: "),
                    );
                    if ox.changed() || oy.changed() {
                        changed = true;
                    }
                });
            });
            table_row(ui, t, "DOC", |ui| {
                let w = ui.available_width();
                if ui
                    .add_sized(
                        [w, ROW_H],
                        theme::form_text_edit(&mut doc_buf)
                            .desired_width(w)
                            .hint_text(doc_hint),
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

fn render_level_custom_fields_group(ui: &mut Ui, cx: &mut EditorCtx, t: &Tokens, level: &Level) {
    let field_defs = cx.project().defs.level_fields.clone();
    collapsible_group(
        ui,
        t,
        Id::new(("inspector_level_custom_fields", level.id)),
        "CUSTOM FIELDS",
        field_defs.len(),
        Some(t.accent),
        |ui| {
            ui.spacing_mut().item_spacing.y = ROW_GAP;
            if field_defs.is_empty() {
                ui.label(
                    RichText::new("No level custom fields defined.")
                        .small()
                        .color(t.muted),
                );
            } else {
                for fdef in &field_defs {
                    render_single_level_field_row(ui, cx, t, level, fdef);
                }
            }
            ui.add_space(6.0);
            if ui
                .add_sized(
                    [ui.available_width(), ROW_H],
                    egui::Button::new("EDIT CUSTOM FIELDS"),
                )
                .clicked()
            {
                cx.emit(EditorEvent::OpenLevelCustomFieldsModal);
            }
        },
    );
}

fn render_single_level_field_row(
    ui: &mut Ui,
    cx: &mut EditorCtx,
    t: &Tokens,
    level: &Level,
    fdef: &FieldDef,
) {
    let current = level.fields.get(&fdef.name).cloned();
    table_row(ui, t, &fdef.name, |ui| {
        ui.horizontal(|ui| {
            let w = ui.available_width();
            let reset_w = if current.is_some() { 26.0 } else { 0.0 };
            let field_w = (w - reset_w).floor().max(24.0);
            ui.spacing_mut().interact_size.x = field_w;
            ui.spacing_mut().text_edit_width = field_w;
            match &fdef.field_type {
                FieldType::Int => {
                    let mut v = match current {
                        Some(FieldValue::Int(n)) => n,
                        _ => 0,
                    };
                    if ui
                        .add_sized([field_w, ROW_H], DragValue::new(&mut v))
                        .changed()
                    {
                        cx.exec(SetLevelFieldValuesCommand::with_stroke(
                            level.id,
                            vec![(fdef.name.clone(), Some(FieldValue::Int(v)))],
                            level.id.0 ^ fdef.id.0,
                        ));
                    }
                }
                FieldType::Float => {
                    let mut v = match current {
                        Some(FieldValue::Float(n)) => n,
                        _ => 0.0,
                    };
                    if ui
                        .add_sized([field_w, ROW_H], DragValue::new(&mut v).speed(0.1))
                        .changed()
                    {
                        cx.exec(SetLevelFieldValuesCommand::with_stroke(
                            level.id,
                            vec![(fdef.name.clone(), Some(FieldValue::Float(v)))],
                            level.id.0 ^ fdef.id.0,
                        ));
                    }
                }
                FieldType::Bool => {
                    ui.spacing_mut().interact_size.x = ROW_H;
                    let mut v = matches!(current, Some(FieldValue::Bool(true)));
                    if ui.checkbox(&mut v, "").changed() {
                        cx.exec(SetLevelFieldValuesCommand::with_stroke(
                            level.id,
                            vec![(fdef.name.clone(), Some(FieldValue::Bool(v)))],
                            level.id.0 ^ fdef.id.0,
                        ));
                    }
                }
                FieldType::String | FieldType::Multilines | FieldType::FilePath => {
                    let mut s = match current {
                        Some(FieldValue::String(ref s)) | Some(FieldValue::FilePath(ref s)) => {
                            s.clone()
                        }
                        _ => String::new(),
                    };
                    if ui
                        .add_sized(
                            [field_w, ROW_H],
                            row_text_edit(&mut s).desired_width(field_w),
                        )
                        .changed()
                    {
                        let val = if matches!(fdef.field_type, FieldType::FilePath) {
                            FieldValue::FilePath(s)
                        } else {
                            FieldValue::String(s)
                        };
                        cx.exec(SetLevelFieldValuesCommand::with_stroke(
                            level.id,
                            vec![(fdef.name.clone(), Some(val))],
                            level.id.0 ^ fdef.id.0,
                        ));
                    }
                }
                FieldType::Color => {
                    ui.spacing_mut().interact_size.x = ROW_H;
                    let c = match current {
                        Some(FieldValue::Color(c)) => c,
                        _ => [255, 255, 255, 255],
                    };
                    let mut c32 = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]);
                    if ui.color_edit_button_srgba(&mut c32).changed() {
                        cx.exec(SetLevelFieldValuesCommand::with_stroke(
                            level.id,
                            vec![(
                                fdef.name.clone(),
                                Some(FieldValue::Color([c32.r(), c32.g(), c32.b(), c32.a()])),
                            )],
                            level.id.0 ^ fdef.id.0,
                        ));
                    }
                }
                FieldType::Enum(eid) => {
                    let selected_id = match current {
                        Some(FieldValue::Enum(ref s)) => Some(s.clone()),
                        _ => None,
                    };
                    let enum_def = cx.project().defs.enum_def(*eid).cloned();
                    let selected_text = selected_id
                        .as_deref()
                        .and_then(|id| enum_def.as_ref()?.value(id).map(|v| v.name.clone()))
                        .unwrap_or_else(|| "-- null --".to_string());
                    ComboBox::from_id_salt(("lvl_cf_enum", level.id, fdef.id))
                        .selected_text(selected_text)
                        .width(field_w)
                        .show_ui(ui, |ui| {
                            if let Some(ed) = enum_def {
                                for val in &ed.values {
                                    let is_sel = selected_id.as_deref() == Some(val.id.as_str());
                                    if ui.selectable_label(is_sel, &val.name).clicked() {
                                        cx.exec(SetLevelFieldValuesCommand::with_stroke(
                                            level.id,
                                            vec![(
                                                fdef.name.clone(),
                                                Some(FieldValue::Enum(val.id.clone())),
                                            )],
                                            level.id.0 ^ fdef.id.0,
                                        ));
                                    }
                                }
                            }
                        });
                }
                _ => {
                    ui.label(RichText::new("(complex)").small().color(t.muted));
                }
            }
            if current.is_some() {
                ui.spacing_mut().interact_size = vec2(ROW_H, ROW_H);
                if ui
                    .add_sized([ROW_H, ROW_H], egui::Button::new("↺"))
                    .on_hover_text("Reset to default")
                    .clicked()
                {
                    cx.exec(SetLevelFieldValuesCommand::with_stroke(
                        level.id,
                        vec![(fdef.name.clone(), None)],
                        level.id.0 ^ fdef.id.0,
                    ));
                }
            }
        });
    });
}

<<<<<<< Updated upstream
/// Single-line text edit locked to the Inspector row height, with text clipped
/// so long values never push the parent group wider than its panel.
fn row_text_edit(buf: &mut String) -> TextEdit<'_> {
    TextEdit::singleline(buf)
        .min_size(vec2(0.0, ROW_H))
        .clip_text(true)
}

=======
>>>>>>> Stashed changes
/// Read-only IID row: monospace muted text truncated to fit with the full value
/// on hover, plus a `Copy` button that copies the untouched IID string.
fn render_iid_row(ui: &mut Ui, t: &Tokens, iid: &mv_core::Iid) {
    let iid_str = iid.as_str();
    let w = ui.available_width();
    let btn_w = 44.0;
    let text_w = (w - btn_w - 4.0).max(24.0);
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            vec2(text_w, ROW_H),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.add(
                    egui::Label::new(RichText::new(iid_str).monospace().color(t.muted))
                        .truncate()
                        .selectable(false),
                )
                .on_hover_text(iid_str);
            },
        );
        if ui
            .add_sized([btn_w, ROW_H], egui::Button::new("Copy"))
            .clicked()
        {
            ui.ctx().copy_text(iid_str.to_string());
        }
    });
}

/// One inspector row: fixed label cell followed by a value column strictly
/// constrained to the remaining group width (`panel > margin > group > fields`).
/// Supports single-line or multi-line stacked controls inside the value column.
fn table_row(ui: &mut Ui, t: &Tokens, label: &str, add: impl FnOnce(&mut Ui)) {
    let row_w = ui.available_width().max(80.0);
    let label_w = (row_w * 0.34).clamp(56.0, LABEL_W);
    let val_w = (row_w - label_w - 6.0).max(32.0);
    ui.allocate_ui_with_layout(
        vec2(row_w, ROW_H),
        egui::Layout::left_to_right(egui::Align::Min),
        |ui| {
            ui.set_min_width(row_w);
            ui.set_max_width(row_w);
            ui.spacing_mut().item_spacing.x = 6.0;
            left_label(ui, label_w, label, t.faint);
            ui.allocate_ui_with_layout(
                vec2(val_w, ROW_H),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    ui.set_min_width(val_w);
                    ui.set_max_width(val_w);
                    ui.spacing_mut().interact_size = vec2(24.0, ROW_H);
                    ui.spacing_mut().text_edit_width = val_w;
                    ui.spacing_mut().item_spacing = vec2(4.0, ROW_GAP);
                    add(ui);
                },
            );
        },
    );
}

/// Returns the width for each side-by-side drag value in a two-column value cell.
fn split_row_width(ui: &mut Ui) -> f32 {
    let w = ui.available_width();
    let half = ((w - 4.0) / 2.0).floor().max(24.0);
    ui.spacing_mut().interact_size.x = half;
    half
}

fn left_label(ui: &mut Ui, width: f32, text: &str, color: egui::Color32) {
    ui.allocate_ui_with_layout(
        vec2(width, ROW_H),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(width);
            ui.set_max_width(width);
            // Truncate instead of wrapping: a wrapped label would make its row taller
            // than every other row and break the two-column alignment.
            ui.add(
                egui::Label::new(RichText::new(text).size(10.5).color(color))
                    .truncate()
                    .selectable(false),
            )
            .on_hover_text(text);
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Shape};
    use glam::UVec2;
    use mv_core::command::UndoStack;
    use mv_core::defs::LayerDef;
    use mv_core::id::{EntityId, LayerDefId, LevelId, WorldId};
    use mv_core::layer::{EntityInstance, LayerData, LayerInstance};
    use mv_core::project::Project;
    use mv_core::world::World;
    use mv_ui_api::assets::NoopAssetService;
    use mv_ui_api::selection::Selection;
    use mv_ui_api::session::SessionState;

    const LEVEL: LevelId = LevelId(1);
    const LAYER: LayerDefId = LayerDefId(1);
    const WORLD: WorldId = WorldId(1);

    fn fixture() -> Project {
        let mut project = Project::new("Inspector");
        project.defs.layers.push(LayerDef::new(
            LAYER,
            "Entities",
            mv_core::layer::LayerKind::Entities,
        ));
        let mut level = Level::new(LEVEL, "Level_1", UVec2::new(256, 256));
        level
            .layers
            .push(LayerInstance::new(LAYER, LayerData::Entities(Vec::new())));
        let mut world = World::new(WORLD, "World_1");
        world.levels.push(level);
        project.worlds.push(world);
        project.ensure_iids();
        project
    }

    fn render(project: &Project, session: &SessionState) -> String {
        let undo = UndoStack::new();
        let assets = NoopAssetService;
        let mut events = Vec::new();
        let mut pending = Vec::new();
        let mut panel = InspectorPanel::new();
        let ctx = Context::default();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let mut cx =
                EditorCtx::new(project, &undo, session, &mut events, &mut pending, &assets);
            panel.ui(ui, &mut cx);
        });
        output.textures_delta.clear();

        let mut text = String::new();
        fn walk(shape: &Shape, out: &mut String) {
            match shape {
                Shape::Text(t) => {
                    out.push_str(t.galley.text());
                    out.push('\n');
                }
                Shape::Vec(items) => {
                    for item in items {
                        walk(item, out);
                    }
                }
                _ => {}
            }
        }
        for clipped in &output.shapes {
            walk(&clipped.shape, &mut text);
        }
        text
    }

    #[test]
    fn level_mode_shows_the_selected_layer_above_level_properties() {
        let project = fixture();
        let session = SessionState {
            active_level: Some(LEVEL),
            active_layer: Some(LAYER),
            ..Default::default()
        };

        let text = render(&project, &session);
        let layer_at = text
            .find("LAYER (LEVEL)")
            .unwrap_or_else(|| panic!("layer group missing:\n{text}"));
        let level_at = text
            .find("LEVEL PROPERTIES")
            .unwrap_or_else(|| panic!("level group missing:\n{text}"));
        assert!(layer_at < level_at, "selected layer must lead the panel");
        assert!(
            !text.contains("CUSTOM FIELDS"),
            "level fields must be hidden"
        );
    }

    #[test]
    fn level_mode_falls_back_to_level_properties_without_a_layer() {
        let project = fixture();
        let session = SessionState {
            active_level: Some(LEVEL),
            ..Default::default()
        };

        let text = render(&project, &session);
        assert!(
            text.contains("LEVEL PROPERTIES"),
            "level group missing:\n{text}"
        );
        assert!(
            !text.contains("LAYER (LEVEL)"),
            "no layer selected, so no layer group:\n{text}"
        );
        assert!(
            !text.contains("CUSTOM FIELDS"),
            "level fields must be hidden"
        );
    }

    /// A selection made in another level tab must not blank the panel: the entity
    /// section would match the ids, render nothing, and leave no fallback.
    #[test]
    fn stale_entity_selection_falls_through_to_layer_properties() {
        let mut project = fixture();
        let level = &mut project.worlds[0].levels[0];
        for layer in level.layers.iter_mut() {
            if layer.def_id == LAYER {
                layer.data = LayerData::Entities(vec![EntityInstance {
                    id: EntityId(7),
                    ..Default::default()
                }]);
            }
        }
        let session = SessionState {
            active_level: Some(LEVEL),
            active_layer: Some(LAYER),
            selection: Selection::Entities(vec![EntityId(99)]),
            ..Default::default()
        };

        let text = render(&project, &session);
        assert!(
            text.contains("LAYER (LEVEL)"),
            "layer group must still render:\n{text}"
        );
        assert!(
            text.contains("LEVEL PROPERTIES"),
            "level group must still render:\n{text}"
        );
    }

    #[test]
    fn world_mode_shows_world_and_selected_level() {
        let project = fixture();
        let session = SessionState {
            active_world_mode: Some(WORLD),
            active_level: Some(LEVEL),
            ..Default::default()
        };

        let text = render(&project, &session);
        assert!(
            text.contains("WORLD SETTINGS"),
            "world group missing:\n{text}"
        );
        assert!(
            text.contains("LEVEL PROPERTIES"),
            "level group missing:\n{text}"
        );
        assert!(
            text.contains("CUSTOM FIELDS"),
            "level fields should stay reachable"
        );
    }

    #[test]
    fn inspector_shows_real_world_and_level_iids_with_copy() {
        let project = fixture();
        let world_iid = project.world(WORLD).expect("world").iid.to_string();
        let level_iid = project.level(LEVEL).expect("level").iid.to_string();
        assert!(project.world(WORLD).expect("world").iid.is_valid());
        assert!(project.level(LEVEL).expect("level").iid.is_valid());

        let session = SessionState {
            active_world_mode: Some(WORLD),
            active_level: Some(LEVEL),
            ..Default::default()
        };
        let text = render(&project, &session);
        assert!(
            text.contains(&world_iid),
            "world IID missing from inspector:\n{text}"
        );
        assert!(
            text.contains(&level_iid),
            "level IID missing from inspector:\n{text}"
        );
        assert!(!text.contains("world-1"), "fake world id must be gone");
        assert!(!text.contains("level-1"), "fake level id must be gone");
        assert!(
            text.matches("Copy").count() >= 2,
            "world and level IID rows need Copy buttons:\n{text}"
        );
    }

    #[test]
    fn inspector_shows_real_layer_iid_with_copy() {
        let project = fixture();
        let layer_iid = project
            .level(LEVEL)
            .and_then(|level| level.layer(LAYER))
            .expect("layer instance")
            .iid
            .to_string();
        assert!(project.level(LEVEL).expect("level").iid.is_valid());
        assert!(
            project
                .level(LEVEL)
                .and_then(|level| level.layer(LAYER))
                .is_some_and(|layer| layer.iid.is_valid()),
            "fixture layer must have a valid IID"
        );
        let session = SessionState {
            active_level: Some(LEVEL),
            active_layer: Some(LAYER),
            ..Default::default()
        };
        let text = render(&project, &session);
        assert!(
            text.contains(&layer_iid),
            "layer IID missing from inspector:\n{text}"
        );
        assert!(
            text.matches("Copy").count() >= 2,
            "layer and level IID rows need Copy buttons:\n{text}"
        );
    }
}
