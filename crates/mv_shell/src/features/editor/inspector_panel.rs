//! Dockable Inspector panel on the right hosting World Settings, Level Properties,
//! Level Custom Fields, per-level Layer Properties, and Entity Inspector.

use crate::features::layers::auto_tile_rule_props::render_rule_offset_modulo_perlin_groups;
use crate::features::layers::rule_pattern_widget::draw_tile_in_rect;
use crate::features::layers::visuals_card::apply_tag_event;
use crate::shared::ui::tag_row::tag_row;
use crate::shared::ui::workspace_metrics::CONTROL_HEIGHT_FORM;
use egui::{
    vec2, Color32, ComboBox, CornerRadius, DragValue, Id, RichText, ScrollArea, Sense, Stroke, Ui,
};
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::collapsible_group;
use mv_core::defs::{EnumDef, EnumValueDef};
use mv_core::fields::{FieldDef, FieldValue};
use mv_core::level::Level;
use mv_core::marking::known_tags;
use mv_core::world::{World, WorldLayout};
use mv_feature_entities::field_defs::{
    coerce_for_field_def, default_field_value, default_value_for_field,
};
use mv_feature_entities::field_editors::{entity_choices, field_value_editor, FieldEditorContext};
use mv_feature_entities::EntityInspectorSection;
use mv_feature_layers::{RerollAutoSeedCommand, UpdateAutoRuleCommand, UpdateLayerInstanceCommand};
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
/// Height shared by every field, button and drag value in the panel (matches workspace `tag_row` and `text_field`).
const ROW_H: f32 = CONTROL_HEIGHT_FORM;
/// Vertical gap between rows.
const ROW_GAP: f32 = 4.0;
/// Minimum value-column width before two-part numeric rows stack vertically.
const TWO_COL_MIN_W: f32 = 168.0;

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
                theme::apply_form_style(ui, &t);
                let content_w = (ui.available_width() - 4.0).max(80.0);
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

/// Tags a world filter can reference: layer, entity and tileset tags plus the world's own.
/// Empty means there is nothing to pick, so the include/exclude rows stay disabled.
fn world_tag_pool(
    project: &mv_core::Project,
    included: &[String],
    excluded: &[String],
) -> Vec<String> {
    let extra: Vec<String> = project
        .defs
        .layers
        .iter()
        .flat_map(|l| l.tags.iter().cloned())
        .chain(
            project
                .defs
                .entities
                .iter()
                .flat_map(|e| e.tags.iter().cloned()),
        )
        .chain(included.iter().cloned())
        .chain(excluded.iter().cloned())
        .collect();
    known_tags(&project.defs.tilesets, &extra)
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
            let mut biome_enum_id = world.biome_enum_id;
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
                use mv_canvas::widgets::combo_item::ComboUiExt;
                let label = match layout {
                    WorldLayout::Free => "Free",
                    WorldLayout::GridVania => "GridVania",
                    WorldLayout::LinearHorizontal => "LinearHorizontal",
                    WorldLayout::LinearVertical => "LinearVertical",
                };
                ComboBox::from_id_salt(("world_layout_combo", world.id))
                    .selected_text(label)
                    .width(ui.available_width())
                    .truncate()
                    .show_ui(ui, |ui| {
                        for (opt, text) in [
                            (WorldLayout::Free, "Free"),
                            (WorldLayout::GridVania, "GridVania"),
                            (WorldLayout::LinearHorizontal, "LinearHorizontal"),
                            (WorldLayout::LinearVertical, "LinearVertical"),
                        ] {
                            if ui.combo_value(&mut layout, opt, text).changed() {
                                changed = true;
                            }
                        }
                    });
            });

            if layout == WorldLayout::GridVania {
                table_row(ui, t, "Gridvania grid", |ui| {
                    let mut gx = gv_grid.x.max(16);
                    let mut gy = gv_grid.y.max(16);
                    let (rx, ry) = two_col_or_stack(
                        ui,
                        TWO_COL_MIN_W,
                        |ui, w| {
                            ui.spacing_mut().interact_size = vec2(w, ROW_H);
                            ui.add_sized(
                                [w, ROW_H],
                                DragValue::new(&mut gx).range(16..=4096).prefix("W: "),
                            )
                        },
                        |ui, w| {
                            ui.spacing_mut().interact_size = vec2(w, ROW_H);
                            ui.add_sized(
                                [w, ROW_H],
                                DragValue::new(&mut gy).range(16..=4096).prefix("H: "),
                            )
                        },
                    );
                    if rx.changed() || ry.changed() {
                        gv_grid = glam::UVec2::new(gx, gy);
                        changed = true;
                    }
                });
            }

            table_row(ui, t, "Default level size", |ui| {
                let mut lw = new_lvl_size.x.max(16);
                let mut lh = new_lvl_size.y.max(16);
                let (rx, ry) = two_col_or_stack(
                    ui,
                    TWO_COL_MIN_W,
                    |ui, w| {
                        ui.spacing_mut().interact_size = vec2(w, ROW_H);
                        ui.add_sized(
                            [w, ROW_H],
                            DragValue::new(&mut lw).range(16..=8192).prefix("W: "),
                        )
                    },
                    |ui, w| {
                        ui.spacing_mut().interact_size = vec2(w, ROW_H);
                        ui.add_sized(
                            [w, ROW_H],
                            DragValue::new(&mut lh).range(16..=8192).prefix("H: "),
                        )
                    },
                );
                if rx.changed() || ry.changed() {
                    new_lvl_size = glam::UVec2::new(lw, lh);
                    changed = true;
                }
            });

            let project_enums: Vec<(mv_core::id::EnumDefId, String)> = cx
                .project()
                .defs
                .enums
                .iter()
                .map(|e| (e.id, e.name.clone()))
                .collect();
            table_row(ui, t, "Biome", |ui| {
                let label = match biome_enum_id {
                    Some(eid) => project_enums
                        .iter()
                        .find(|(id, _)| *id == eid)
                        .map(|(_, name)| name.clone())
                        .unwrap_or_else(|| format!("Missing Enum #{}", eid.0)),
                    None => "No biome enum".to_string(),
                };
                ComboBox::from_id_salt(("world_biome_enum_combo", world.id))
                    .selected_text(label)
                    .width(ui.available_width())
                    .truncate()
                    .show_ui(ui, |ui| {
                        use mv_canvas::widgets::combo_item::ComboUiExt;
                        if ui
                            .combo_item(biome_enum_id.is_none(), "No biome enum")
                            .clicked()
                        {
                            biome_enum_id = None;
                            changed = true;
                        }
                        if project_enums.is_empty() {
                            ui.separator();
                            ui.label(
                                RichText::new("No project enums yet")
                                    .size(11.0)
                                    .color(t.muted),
                            );
                        } else {
                            ui.separator();
                            for (eid, ename) in &project_enums {
                                if ui
                                    .combo_item(biome_enum_id == Some(*eid), ename)
                                    .clicked()
                                {
                                    biome_enum_id = Some(*eid);
                                    changed = true;
                                }
                            }
                        }
                    });
            });

            if changed {
                cx.exec(UpdateWorldPropertiesCommand::with_stroke(
                    world.id,
                    name,
                    layout,
                    Some(gv_grid),
                    new_lvl_size,
                    biome_enum_id,
                    world.id.0 ^ 0x574F_524C,
                ));
            }

            // Layer Tags moved from floating toolbar into World Settings Inspector
            let mut inc_tags = world.included_layer_tags.clone();
            let mut exc_tags = world.excluded_layer_tags.clone();
            let mut tags_changed = false;
            let all_tags = world_tag_pool(cx.project(), &inc_tags, &exc_tags);
            let tags_available = !all_tags.is_empty();
            table_row(ui, t, "Include tags", |ui| {
                let row = ui.add_enabled_ui(tags_available, |ui| {
                    ui.spacing_mut().interact_size.y = CONTROL_HEIGHT_FORM;
                    for ev in tag_row(ui, &inc_tags, &all_tags) {
                        apply_tag_event(&mut inc_tags, ev, &mut tags_changed);
                    }
                });
                if !tags_available {
                    row.response
                        .on_hover_text("No tags in this project yet - tag a layer first");
                }
            });
            table_row(ui, t, "Exclude tags", |ui| {
                let row = ui.add_enabled_ui(tags_available, |ui| {
                    ui.spacing_mut().interact_size.y = CONTROL_HEIGHT_FORM;
                    for ev in tag_row(ui, &exc_tags, &all_tags) {
                        apply_tag_event(&mut exc_tags, ev, &mut tags_changed);
                    }
                });
                if !tags_available {
                    row.response
                        .on_hover_text("No tags in this project yet - tag a layer first");
                }
            });
            if tags_changed {
                cx.exec(SetWorldLayerTagsCommand::with_stroke(
                    world.id,
                    inc_tags,
                    exc_tags,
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

/// Bound tile (or color fallback) for a biome Enum value in the Level Properties combo.
fn paint_biome_value_badge(
    ui: &mut Ui,
    cx: &EditorCtx<'_>,
    enum_def: &EnumDef,
    val: &EnumValueDef,
    size_px: f32,
) {
    let (rect, _) = ui.allocate_exact_size(vec2(size_px, size_px), Sense::hover());
    if let Some(tile_ref) = val.tile {
        let tileset_id = enum_def.tileset_id.unwrap_or(tile_ref.tileset_id);
        if let Some(tileset) = cx.project().defs.tileset(tileset_id) {
            if let Ok(texture) = cx.assets().load_texture(ui.ctx(), &tileset.path) {
                draw_tile_in_rect(
                    ui.painter(),
                    rect,
                    Some(tileset),
                    Some(&texture),
                    tile_ref.tile_id,
                    tile_ref.flip_x,
                    tile_ref.flip_y,
                    Color32::WHITE,
                );
                return;
            }
        }
    }
    let col = Color32::from_rgba_unmultiplied(val.color[0], val.color[1], val.color[2], 255);
    ui.painter()
        .circle_filled(rect.center(), (size_px * 0.25).clamp(3.5, 5.0), col);
}

fn render_level_properties_group(ui: &mut Ui, cx: &mut EditorCtx, t: &Tokens, level: &Level) {
    let biome_enum = cx
        .project()
        .worlds
        .iter()
        .find(|w| w.levels.iter().any(|l| l.id == level.id))
        .and_then(|w| w.biome_enum_id)
        .and_then(|eid| {
            cx.project()
                .defs
                .enums
                .iter()
                .find(|e| e.id == eid)
                .cloned()
        });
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
                biome: level.biome.clone(),
            };
            let mut changed = false;

            table_row(ui, t, "IID", |ui| {
                render_iid_row(ui, t, &level.iid);
            });

            table_row(ui, t, "Level identifier", |ui| {
                let w = ui.available_width();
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
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    if ui.checkbox(&mut snap.use_auto_identifier, "auto").changed() {
                        changed = true;
                    }
                }
            });

            table_row(ui, t, "World depth", |ui| {
                let w = ui.available_width();
                let btn_w = ROW_H;
                if w >= 136.0 {
                    let dv_w = (w - 2.0 * btn_w - 8.0).floor().max(24.0);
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
                } else {
                    ui.spacing_mut().interact_size = vec2(w, ROW_H);
                    if ui
                        .add_sized(
                            [w, ROW_H],
                            DragValue::new(&mut snap.world_depth).range(-64..=64),
                        )
                        .changed()
                    {
                        changed = true;
                    }
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        ui.spacing_mut().button_padding = vec2(2.0, 2.0);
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
                }
            });

            table_row(ui, t, "World coords", |ui| {
                let (rx, ry) = two_col_or_stack(
                    ui,
                    TWO_COL_MIN_W,
                    |ui, w| {
                        ui.spacing_mut().interact_size = vec2(w, ROW_H);
                        ui.add_sized(
                            [w, ROW_H],
                            DragValue::new(&mut snap.world_pos.x)
                                .speed(4.0)
                                .prefix("X: ")
                                .suffix(" px"),
                        )
                    },
                    |ui, w| {
                        ui.spacing_mut().interact_size = vec2(w, ROW_H);
                        ui.add_sized(
                            [w, ROW_H],
                            DragValue::new(&mut snap.world_pos.y)
                                .speed(4.0)
                                .prefix("Y: ")
                                .suffix(" px"),
                        )
                    },
                );
                if rx.changed() || ry.changed() {
                    changed = true;
                }
            });

            table_row(ui, t, "Size", |ui| {
                let mut lw = snap.size_px.x.max(16);
                let mut lh = snap.size_px.y.max(16);
                let (rw, rh) = two_col_or_stack(
                    ui,
                    TWO_COL_MIN_W,
                    |ui, w| {
                        ui.spacing_mut().interact_size = vec2(w, ROW_H);
                        ui.add_sized(
                            [w, ROW_H],
                            DragValue::new(&mut lw)
                                .range(16..=8192)
                                .speed(8.0)
                                .prefix("W: ")
                                .suffix(" px"),
                        )
                    },
                    |ui, w| {
                        ui.spacing_mut().interact_size = vec2(w, ROW_H);
                        ui.add_sized(
                            [w, ROW_H],
                            DragValue::new(&mut lh)
                                .range(16..=8192)
                                .speed(8.0)
                                .prefix("H: ")
                                .suffix(" px"),
                        )
                    },
                );
                if rw.changed() || rh.changed() {
                    snap.size_px = glam::UVec2::new(lw, lh);
                    changed = true;
                }
            });

            if let Some(enum_def) = biome_enum.as_ref() {
                table_row(ui, t, "Biome", |ui| {
                    let selected_val = snap.biome.as_deref().and_then(|id| enum_def.value(id));
                    let label = match snap.biome.as_deref() {
                        Some(id) => selected_val
                            .map(|v| v.name.clone())
                            .unwrap_or_else(|| format!("Missing value '{id}'")),
                        None => "No biome".to_string(),
                    };
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if let Some(val) = selected_val {
                            paint_biome_value_badge(ui, cx, enum_def, val, 18.0);
                        }
                        ComboBox::from_id_salt(("level_biome_combo", level.id))
                            .selected_text(label)
                            .width(ui.available_width())
                            .truncate()
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_value(&mut snap.biome, None, "No biome")
                                    .changed()
                                {
                                    changed = true;
                                }
                                ui.separator();
                                for val in &enum_def.values {
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        paint_biome_value_badge(ui, cx, enum_def, val, 16.0);
                                        if ui
                                            .selectable_value(
                                                &mut snap.biome,
                                                Some(val.id.clone()),
                                                &val.name,
                                            )
                                            .changed()
                                        {
                                            changed = true;
                                        }
                                    });
                                }
                            });
                    });
                });
            }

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

fn render_layer_auto_controls(
    ui: &mut Ui,
    cx: &mut EditorCtx,
    t: &Tokens,
    level_id: mv_core::id::LevelId,
    layer_def: &mv_core::defs::LayerDef,
    layer_inst: Option<&mv_core::layer::LayerInstance>,
) {
    let lay_id = layer_def.id;
    let current_seed = layer_inst.map(|inst| inst.auto_seed);

    table_row(ui, t, "RANDOMIZE", |ui| {
        let w = ui.available_width();
        let rand_btn = egui::Button::new(RichText::new("Randomize").size(11.0).color(t.ink_strong))
            .fill(t.accent.gamma_multiply(0.75))
            .stroke(Stroke::new(1.0, t.accent))
            .corner_radius(CornerRadius::ZERO)
            .min_size(vec2(w, ROW_H));
        if ui.add_sized([w, ROW_H], rand_btn).clicked() {
            let next = mv_core::layer::random_auto_seed();
            cx.exec(RerollAutoSeedCommand::new(level_id, lay_id, next));
        }
    });

    table_row(ui, t, "AUTO SEED", |ui| {
        let w = ui.available_width();
        let seed_buf_id = Id::new(("inspector_auto_seed_buf", level_id, lay_id));
        let mut seed_buf = ui
            .ctx()
            .data_mut(|d| d.get_temp::<String>(seed_buf_id))
            .unwrap_or_else(|| current_seed.map(|s| s.to_string()).unwrap_or_default());

        let resp = ui.add_sized(
            [w, ROW_H],
            theme::form_text_edit(&mut seed_buf)
                .desired_width(w)
                .hint_text("-"),
        );

        let enter_pressed = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if resp.has_focus() {
            ui.ctx()
                .data_mut(|d| d.insert_temp(seed_buf_id, seed_buf.clone()));
        } else if enter_pressed || resp.lost_focus() {
            if let Ok(parsed) = seed_buf.trim().parse::<u64>() {
                if parsed != 0 && current_seed != Some(parsed) {
                    cx.exec(RerollAutoSeedCommand::new(level_id, lay_id, parsed));
                }
            }
            ui.ctx().data_mut(|d| d.remove::<String>(seed_buf_id));
        } else {
            ui.ctx().data_mut(|d| d.remove::<String>(seed_buf_id));
        }
    });

    // Two-way synced Group & Rule selectors (defaults to first group / first rule).
    let groups = &layer_def.auto_rule_groups;
    let selected_group_idx = cx
        .session()
        .selected_auto_rule_group
        .and_then(|gid| groups.iter().position(|g| g.id == gid))
        .unwrap_or(0);
    let Some(selected_group) = groups.get(selected_group_idx) else {
        return;
    };
    let selected_rule_idx = cx
        .session()
        .selected_auto_rule
        .and_then(|rid| selected_group.rules.iter().position(|r| r.id == rid))
        .unwrap_or(0);
    let mut next_group_id = selected_group.id;
    let mut next_rule_id = selected_group.rules.get(selected_rule_idx).map(|r| r.id);
    let mut selection_changed = false;

    table_row(ui, t, "GROUP", |ui| {
        let w = ui.available_width();
        ComboBox::from_id_salt(("inspector_auto_rule_group", level_id, lay_id))
            .selected_text(&selected_group.name)
            .width(w)
            .truncate()
            .show_ui(ui, |ui| {
                for grp in groups {
                    if ui
                        .selectable_label(grp.id == next_group_id, &grp.name)
                        .clicked()
                        && grp.id != next_group_id
                    {
                        next_group_id = grp.id;
                        next_rule_id = grp.rules.first().map(|r| r.id);
                        selection_changed = true;
                    }
                }
            });
    });

    let active_group = groups
        .iter()
        .find(|g| g.id == next_group_id)
        .unwrap_or(selected_group);

    table_row(ui, t, "RULE", |ui| {
        let w = ui.available_width();
        let rule_label = active_group
            .rules
            .iter()
            .find(|r| Some(r.id) == next_rule_id)
            .map(|r| format!("Rule #{}", r.id.0))
            .unwrap_or_else(|| "No rules".to_string());
        ComboBox::from_id_salt(("inspector_auto_rule", level_id, lay_id))
            .selected_text(rule_label)
            .width(w)
            .truncate()
            .show_ui(ui, |ui| {
                for rule in &active_group.rules {
                    let lbl = format!("Rule #{}", rule.id.0);
                    if ui
                        .selectable_label(Some(rule.id) == next_rule_id, lbl)
                        .clicked()
                        && Some(rule.id) != next_rule_id
                    {
                        next_rule_id = Some(rule.id);
                        selection_changed = true;
                    }
                }
            });
    });

    if selection_changed {
        cx.emit(EditorEvent::SetSelectedAutoRule {
            group_id: Some(next_group_id),
            rule_id: next_rule_id,
        });
    }

    if let Some(rule) = active_group
        .rules
        .iter()
        .find(|r| Some(r.id) == next_rule_id)
    {
        let mut draft = rule.clone();
        let mut rule_changed = false;
        let link_x_id = Id::new(("inspector_rule_link_x", rule.id));
        let link_y_id = Id::new(("inspector_rule_link_y", rule.id));
        let mut link_x = ui
            .ctx()
            .data_mut(|d| d.get_temp::<bool>(link_x_id))
            .unwrap_or(false);
        let mut link_y = ui
            .ctx()
            .data_mut(|d| d.get_temp::<bool>(link_y_id))
            .unwrap_or(false);

        ui.add_space(6.0);
        render_rule_offset_modulo_perlin_groups(
            ui,
            t,
            &mut draft,
            &mut rule_changed,
            &mut link_x,
            &mut link_y,
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new("Berlaku di semua level")
                .size(10.5)
                .color(t.muted),
        );

        ui.ctx().data_mut(|d| {
            d.insert_temp(link_x_id, link_x);
            d.insert_temp(link_y_id, link_y);
        });

        if rule_changed && draft != *rule {
            let stroke = rule.id.0.wrapping_add(0x4155_5401);
            cx.exec(UpdateAutoRuleCommand::with_stroke(
                layer_def.id,
                active_group.id,
                draft,
                stroke,
            ));
        }
    }
}

fn render_layer_instance_group(
    ui: &mut Ui,
    cx: &mut EditorCtx,
    t: &Tokens,
    level: &Level,
    lay_id: mv_core::id::LayerDefId,
) {
    let Some(layer_def) = cx.project().defs.layer(lay_id).cloned() else {
        return;
    };
    let Some(layer_inst) = level.layer(lay_id).cloned() else {
        collapsible_group(
            ui,
            t,
            Id::new(("inspector_layer_inst_grp", level.id, lay_id)),
            "LAYER (LEVEL)",
            1,
            Some(t.accent),
            |ui| {
                ui.spacing_mut().item_spacing.y = ROW_GAP;
                table_row(ui, t, "NAME", |ui| {
                    ui.spacing_mut().interact_size.x = ROW_H;
                    ui.add(
                        egui::Label::new(
                            RichText::new(&layer_def.name).strong().color(t.ink_strong),
                        )
                        .truncate(),
                    );
                });
                table_row(ui, t, "KIND", |ui| {
                    ui.spacing_mut().interact_size.x = ROW_H;
                    ui.add(egui::Label::new(format!("{:?}", layer_def.kind)).truncate());
                });
                ui.label(
                    RichText::new("Layer instance not present in this level.")
                        .size(11.0)
                        .color(t.muted),
                );
                if layer_def.layer_has_auto_rules() {
                    ui.add_space(4.0);
                    render_layer_auto_controls(ui, cx, t, level.id, &layer_def, None);
                }
            },
        );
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
                ui.add(
                    egui::Label::new(RichText::new(&layer_def.name).strong().color(t.ink_strong))
                        .truncate(),
                );
            });
            table_row(ui, t, "KIND", |ui| {
                ui.spacing_mut().interact_size.x = ROW_H;
                ui.add(egui::Label::new(format!("{:?}", layer_def.kind)).truncate());
            });
            table_row(ui, t, "GRID SIZE", |ui| {
                ui.spacing_mut().interact_size.x = ROW_H;
                ui.add(
                    egui::Label::new(format!(
                        "{} × {} px",
                        layer_def.grid_size.x, layer_def.grid_size.y
                    ))
                    .truncate(),
                );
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
                let (ox, oy) = two_col_or_stack(
                    ui,
                    150.0,
                    |ui, w| {
                        ui.spacing_mut().interact_size = vec2(w, ROW_H);
                        ui.add_sized(
                            [w, ROW_H],
                            DragValue::new(&mut offset.x).speed(1.0).prefix("X: "),
                        )
                    },
                    |ui, w| {
                        ui.spacing_mut().interact_size = vec2(w, ROW_H);
                        ui.add_sized(
                            [w, ROW_H],
                            DragValue::new(&mut offset.y).speed(1.0).prefix("Y: "),
                        )
                    },
                );
                if ox.changed() || oy.changed() {
                    changed = true;
                }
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

            if layer_def.layer_has_auto_rules() {
                render_layer_auto_controls(ui, cx, t, level.id, &layer_def, Some(&layer_inst));
            }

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
    let enum_defs = cx.project().defs.enums.clone();
    let choices = entity_choices(cx.project());
    let project_root = cx.assets().project_dir();
    let current = level.fields.get(&fdef.name).cloned();
    let mut val = current
        .clone()
        .unwrap_or_else(|| default_value_for_field(fdef, &enum_defs));

    table_row(ui, t, &fdef.name, |ui| {
        let w = ui.available_width();
        let can_inline_reset = current.is_some() && w >= 160.0;
        let reset_w = if can_inline_reset { ROW_H + 4.0 } else { 0.0 };
        let field_w = (w - reset_w).floor().max(48.0);

        if fdef.can_be_null && !fdef.is_array() {
            let mut is_null = matches!(val, FieldValue::Null);
            if ui
                .checkbox(&mut is_null, "null")
                .on_hover_text("Toggle null value")
                .changed()
            {
                let next = if is_null {
                    FieldValue::Null
                } else {
                    default_field_value(&fdef.field_type, &enum_defs)
                };
                cx.exec(SetLevelFieldValuesCommand::with_stroke(
                    level.id,
                    vec![(fdef.name.clone(), Some(next))],
                    level.id.0 ^ fdef.id.0,
                ));
                return;
            }
        }

        if !matches!(val, FieldValue::Null) {
            let mut pending_cmd: Option<SetLevelFieldValuesCommand> = None;
            {
                let mut editor_ctx = FieldEditorContext::new(&enum_defs, &choices)
                    .with_field_def(fdef)
                    .with_canvas_services(false, &cx.project().defs.tilesets, cx.assets());
                editor_ctx.width = field_w;

                if can_inline_reset {
                    ui.horizontal_top(|ui| {
                        ui.vertical(|ui| {
                            ui.set_min_width(field_w);
                            ui.set_max_width(field_w);
                            let resp =
                                field_value_editor(ui, &mut val, &fdef.field_type, &editor_ctx);
                            let browsed = crate::shared::file_dialog::browse_file_value(
                                resp.browse_file,
                                &fdef.accept_file_types,
                                project_root.as_deref(),
                                &mut val,
                            );
                            if resp.changed || browsed {
                                let coerced = coerce_for_field_def(&val, fdef, &enum_defs);
                                pending_cmd = Some(SetLevelFieldValuesCommand::with_stroke(
                                    level.id,
                                    vec![(fdef.name.clone(), Some(coerced))],
                                    level.id.0 ^ fdef.id.0,
                                ));
                            }
                        });
                        ui.spacing_mut().interact_size = vec2(ROW_H, ROW_H);
                        if ui
                            .add_sized([ROW_H, ROW_H], egui::Button::new("↺"))
                            .on_hover_text("Reset to default")
                            .clicked()
                        {
                            pending_cmd = Some(SetLevelFieldValuesCommand::with_stroke(
                                level.id,
                                vec![(fdef.name.clone(), None)],
                                level.id.0 ^ fdef.id.0,
                            ));
                        }
                    });
                } else {
                    let resp = field_value_editor(ui, &mut val, &fdef.field_type, &editor_ctx);
                    let browsed = crate::shared::file_dialog::browse_file_value(
                        resp.browse_file,
                        &fdef.accept_file_types,
                        project_root.as_deref(),
                        &mut val,
                    );
                    if resp.changed || browsed {
                        let coerced = coerce_for_field_def(&val, fdef, &enum_defs);
                        pending_cmd = Some(SetLevelFieldValuesCommand::with_stroke(
                            level.id,
                            vec![(fdef.name.clone(), Some(coerced))],
                            level.id.0 ^ fdef.id.0,
                        ));
                    }
                    if current.is_some() {
                        ui.spacing_mut().interact_size = vec2(ROW_H, ROW_H);
                        if ui
                            .add_sized([ROW_H, ROW_H], egui::Button::new("↺"))
                            .on_hover_text("Reset to default")
                            .clicked()
                        {
                            pending_cmd = Some(SetLevelFieldValuesCommand::with_stroke(
                                level.id,
                                vec![(fdef.name.clone(), None)],
                                level.id.0 ^ fdef.id.0,
                            ));
                        }
                    }
                }
            }
            if let Some(cmd) = pending_cmd {
                cx.exec(cmd);
            }
        } else if current.is_some() {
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
}

/// Read-only IID row: monospace muted text truncated to fit with the full value
/// on hover, plus a `Copy` button that wraps below when the column is narrow.
fn render_iid_row(ui: &mut Ui, t: &Tokens, iid: &mv_core::Iid) {
    let iid_str = iid.as_str();
    let w = ui.available_width();
    let btn_w = 52.0;
    if w >= 115.0 {
        let text_w = (w - btn_w - 6.0).max(24.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.spacing_mut().button_padding = vec2(4.0, 2.0);
            ui.allocate_ui_with_layout(
                vec2(text_w, ROW_H),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_min_width(text_w);
                    ui.set_max_width(text_w);
                    ui.add(
                        egui::Label::new(RichText::new(iid_str).monospace().color(t.muted))
                            .truncate()
                            .selectable(false),
                    )
                    .on_hover_text(iid_str);
                },
            );
            ui.spacing_mut().interact_size = vec2(btn_w, ROW_H);
            if ui
                .add_sized([btn_w, ROW_H], egui::Button::new("Copy"))
                .clicked()
            {
                ui.ctx().copy_text(iid_str.to_string());
            }
        });
    } else {
        ui.allocate_ui_with_layout(
            vec2(w, ROW_H),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(w);
                ui.set_max_width(w);
                ui.add(
                    egui::Label::new(RichText::new(iid_str).monospace().color(t.muted))
                        .truncate()
                        .selectable(false),
                )
                .on_hover_text(iid_str);
            },
        );
        ui.spacing_mut().interact_size = vec2(w, ROW_H);
        if ui
            .add_sized([w, ROW_H], egui::Button::new("Copy"))
            .clicked()
        {
            ui.ctx().copy_text(iid_str.to_string());
        }
    }
}

/// One inspector row: fixed label cell followed by a value column strictly
/// constrained to the remaining group width (`panel > margin > group > fields`).
/// Grows vertically when controls wrap or stack onto multiple lines.
fn table_row(ui: &mut Ui, t: &Tokens, label: &str, add: impl FnOnce(&mut Ui)) {
    let row_w = ui.available_width().max(80.0);
    let label_w = (row_w * 0.34).clamp(56.0, LABEL_W);
    let val_w = (row_w - label_w - 6.0).max(32.0);
    ui.horizontal_top(|ui| {
        ui.set_min_width(row_w);
        ui.set_max_width(row_w);
        ui.spacing_mut().item_spacing.x = 6.0;
        left_label(ui, label_w, label, t.faint);
        ui.vertical(|ui| {
            ui.set_min_width(val_w);
            ui.set_max_width(val_w);
            ui.spacing_mut().interact_size = vec2(24.0, ROW_H);
            ui.spacing_mut().text_edit_width = val_w;
            ui.spacing_mut().item_spacing = vec2(4.0, ROW_GAP);
            ui.push_id(label, |ui| add(ui));
        });
    });
}

/// Renders two widgets side-by-side when `available_width >= min_inline_w`,
/// or stacked vertically when the column is narrower.
fn two_col_or_stack<R>(
    ui: &mut Ui,
    min_inline_w: f32,
    first: impl FnOnce(&mut Ui, f32) -> R,
    second: impl FnOnce(&mut Ui, f32) -> R,
) -> (R, R) {
    let w = ui.available_width();
    if w >= min_inline_w {
        let half = ((w - 4.0) / 2.0).floor().max(24.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let r1 = first(ui, half);
            let r2 = second(ui, half);
            (r1, r2)
        })
        .inner
    } else {
        let r1 = first(ui, w);
        let r2 = second(ui, w);
        (r1, r2)
    }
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
    use egui::{Context, Event, PointerButton, Pos2, RawInput, Rect, Shape};
    use glam::UVec2;
    use mv_core::command::{Command, UndoStack};
    use mv_core::defs::{EnumDef, EnumValueDef, LayerDef};
    use mv_core::id::{EntityId, EnumDefId, LayerDefId, LevelId, WorldId};
    use mv_core::layer::{EntityInstance, LayerData, LayerInstance};
    use mv_core::project::Project;
    use mv_core::world::World;
    use mv_ui_api::assets::NoopAssetService;
    use mv_ui_api::selection::Selection;
    use mv_ui_api::session::SessionState;

    const LEVEL: LevelId = LevelId(1);
    const LAYER: LayerDefId = LayerDefId(1);
    const WORLD: WorldId = WorldId(1);

    type FrameTexts = Vec<(String, Rect)>;
    type PendingCommands = Vec<Box<dyn Command>>;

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
    fn world_tag_pool_uses_project_tags_and_keeps_own_tags() {
        let mut project = fixture();
        project.defs.layers[0].tags.push("Tundra".to_string());
        // The world's own value must survive so a chip can still be removed.
        let pool = world_tag_pool(&project, &["tundra".to_string()], &[]);
        assert_eq!(pool, vec!["Tundra".to_string()]);
        // Nothing to pick from: the inspector disables both tag rows.
        assert!(world_tag_pool(&Project::new("Empty"), &[], &[]).is_empty());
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

    #[test]
    fn world_biome_enum_and_level_biome_are_selected_in_inspector() {
        let mut project = fixture();
        let mut biomes = EnumDef::new(EnumDefId(77), "WorldBiomes");
        biomes.values.push(EnumValueDef {
            id: "Tundra".to_string(),
            name: "Tundra".to_string(),
            color: [120, 180, 240, 255],
            tile: None,
        });
        project.defs.enums.push(biomes);

        let session = SessionState {
            active_world_mode: Some(WORLD),
            active_level: Some(LEVEL),
            ..Default::default()
        };
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(420.0, 2400.0));

        fn frame(
            ctx: &Context,
            screen: Rect,
            project: &Project,
            session: &SessionState,
            events: Vec<Event>,
        ) -> (FrameTexts, PendingCommands) {
            let undo = UndoStack::new();
            let assets = NoopAssetService;
            let mut editor_events = Vec::new();
            let mut pending: PendingCommands = Vec::new();
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let mut cx = EditorCtx::new(
                        project,
                        &undo,
                        session,
                        &mut editor_events,
                        &mut pending,
                        &assets,
                    );
                    let mut panel = InspectorPanel::new();
                    panel.ui(ui, &mut cx);
                },
            );
            output.textures_delta.clear();
            fn walk(shape: &Shape, out: &mut Vec<(String, Rect)>) {
                match shape {
                    Shape::Text(t) => out.push((
                        t.galley.text().to_string(),
                        t.galley.rect.translate(t.pos.to_vec2()),
                    )),
                    Shape::Vec(items) => {
                        for item in items {
                            walk(item, out);
                        }
                    }
                    _ => {}
                }
            }
            let mut texts = Vec::new();
            for clipped in &output.shapes {
                walk(&clipped.shape, &mut texts);
            }
            (texts, pending)
        }

        fn click(
            ctx: &Context,
            screen: Rect,
            project: &Project,
            session: &SessionState,
            needle: &str,
            prior_frames: usize,
        ) -> PendingCommands {
            let mut pending = Vec::new();
            let mut texts = Vec::new();
            for _ in 0..prior_frames {
                (texts, pending) = frame(ctx, screen, project, session, Vec::new());
            }
            if prior_frames == 0 {
                (texts, pending) = frame(ctx, screen, project, session, Vec::new());
            }
            let pos = texts
                .iter()
                .find(|(text, _)| text == needle)
                .map(|(_, rect)| rect.center())
                .unwrap_or_else(|| {
                    panic!(
                        "missing '{}' in inspector texts: {:?}",
                        needle,
                        texts.iter().map(|(t, _)| t).collect::<Vec<_>>()
                    )
                });
            for pressed in [true, false] {
                let events = vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ];
                (_, pending) = frame(ctx, screen, project, session, events);
            }
            pending
        }

        let ctx = Context::default();
        let (texts, _) = frame(&ctx, screen, &project, &session, Vec::new());
        assert!(
            texts.iter().any(|(t, _)| t == "No biome enum"),
            "World Settings must show a Biome enum combo: {texts:?}"
        );

        let _pending = click(&ctx, screen, &project, &session, "No biome enum", 0);
        let (opened, _) = frame(&ctx, screen, &project, &session, Vec::new());
        assert!(
            opened.iter().any(|(t, _)| t == "WorldBiomes"),
            "World Settings Biome combo must list project Enums: {opened:?}"
        );

        let mut pending = click(&ctx, screen, &project, &session, "WorldBiomes", 1);
        let mut cmd = pending
            .pop()
            .expect("world biome selection must queue a command");
        assert_eq!(
            cmd.as_any()
                .downcast_ref::<UpdateWorldPropertiesCommand>()
                .expect("world settings command")
                .biome_enum_id,
            Some(EnumDefId(77))
        );
        cmd.apply(&mut project).expect("apply world biome enum");

        let ctx = Context::default();
        let (texts, _) = frame(&ctx, screen, &project, &session, Vec::new());
        assert!(
            texts.iter().any(|(t, _)| t == "WorldBiomes"),
            "World Settings must display the selected enum: {texts:?}"
        );
        assert!(
            texts.iter().any(|(t, _)| t == "No biome"),
            "Level Properties must show the biome value combo: {texts:?}"
        );

        let _pending = click(&ctx, screen, &project, &session, "No biome", 0);
        let (opened, _) = frame(&ctx, screen, &project, &session, Vec::new());
        assert!(
            opened.iter().any(|(t, _)| t == "Tundra"),
            "Level Properties Biome combo must list enum values: {opened:?}"
        );

        let mut pending = click(&ctx, screen, &project, &session, "Tundra", 1);
        let mut cmd = pending
            .pop()
            .expect("level biome selection must queue a command");
        assert_eq!(
            cmd.as_any()
                .downcast_ref::<UpdateLevelPropertiesCommand>()
                .expect("level properties command")
                .next
                .biome
                .as_deref(),
            Some("Tundra")
        );
        cmd.apply(&mut project).expect("apply level biome");
        assert_eq!(
            project.level(LEVEL).and_then(|l| l.biome.as_deref()),
            Some("Tundra")
        );
    }

    #[test]
    fn level_properties_shows_biome_combo_only_when_world_biome_enum_is_set() {
        let mut project = fixture();
        let session = SessionState {
            active_level: Some(LEVEL),
            ..Default::default()
        };
        let before = render(&project, &session);
        assert!(
            !before.contains("Biome"),
            "no biome combo without a world biome enum:\n{before}"
        );

        let mut biomes = EnumDef::new(EnumDefId(77), "WorldBiomes");
        biomes.values.push(EnumValueDef {
            id: "Tundra".to_string(),
            name: "Tundra".to_string(),
            color: [120, 180, 240, 255],
            tile: None,
        });
        project.defs.enums.push(biomes);
        project.worlds[0].biome_enum_id = Some(EnumDefId(77));
        project.worlds[0].levels[0].biome = Some("Tundra".to_string());

        let after = render(&project, &session);
        assert!(
            after.contains("Biome"),
            "level properties must show a biome combo:\n{after}"
        );
        assert!(
            after.contains("Tundra"),
            "level properties must show the selected biome value:\n{after}"
        );
    }

    struct MockTextureService;

    impl mv_ui_api::assets::AssetService for MockTextureService {
        fn load_texture(
            &self,
            ctx: &Context,
            relative_path: &str,
        ) -> Result<egui::TextureHandle, mv_ui_api::assets::AssetError> {
            let image = egui::ColorImage::new([16, 16], vec![egui::Color32::WHITE; 16 * 16]);
            Ok(ctx.load_texture(relative_path, image, egui::TextureOptions::NEAREST))
        }

        fn invalidate(&self, _relative_path: &str) {}
    }

    #[test]
    fn biome_value_badge_uses_bound_tile_texture() {
        let mut project = Project::new("BiomeIcon");
        project.defs.tilesets.push(mv_core::defs::TilesetDef {
            id: mv_core::id::TilesetDefId(9),
            name: "BiomeTiles".to_string(),
            path: "tiles/biome.png".to_string(),
            tile_size: UVec2::new(16, 16),
            ..Default::default()
        });
        let mut biomes = EnumDef::new(EnumDefId(77), "WorldBiomes");
        biomes.tileset_id = Some(mv_core::id::TilesetDefId(9));
        biomes.values.push(EnumValueDef {
            id: "Tundra".to_string(),
            name: "Tundra".to_string(),
            color: [10, 20, 30, 255],
            tile: Some(mv_core::layer::TileRef {
                tileset_id: mv_core::id::TilesetDefId(9),
                tile_id: 3,
                flip_x: false,
                flip_y: false,
            }),
        });

        let undo = UndoStack::new();
        let session = SessionState::default();
        let assets = MockTextureService;
        let ctx = Context::default();
        let mut editor_events = Vec::new();
        let mut pending: PendingCommands = Vec::new();
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(100.0, 100.0))),
                ..Default::default()
            },
            |ui| {
                let cx = EditorCtx::new(
                    &project,
                    &undo,
                    &session,
                    &mut editor_events,
                    &mut pending,
                    &assets,
                );
                paint_biome_value_badge(ui, &cx, &biomes, &biomes.values[0], 18.0);
            },
        );
        output.textures_delta.clear();

        fn has_textured_mesh(shape: &Shape) -> bool {
            match shape {
                Shape::Mesh(mesh) => mesh.texture_id != egui::TextureId::default(),
                Shape::Vec(items) => items.iter().any(has_textured_mesh),
                _ => false,
            }
        }

        assert!(
            output
                .shapes
                .iter()
                .any(|clipped| has_textured_mesh(&clipped.shape)),
            "bound biome tile must render the tileset texture"
        );
    }
}
