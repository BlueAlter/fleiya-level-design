//! Floating inspector section for entity instances.
//!
//! Shown inside the level canvas' floating properties window whenever one or
//! more entities are selected. A single selection exposes position, size and
//! every field of its definition; a multi-selection exposes only the fields
//! that all selected definitions share (same name and type).
//!
//! Every edit goes through a command. Field editors keep one stroke id for the
//! whole focus session, so typing a value is a single undo step.

use egui::{vec2, DragValue, Id, Order, RichText, Ui};
use glam::IVec2;
use mv_canvas::icons::Icon;
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::collapsible_group;
use mv_core::command::Command;
use mv_core::defs::{EntityDef, EnumDef};
use mv_core::fields::{FieldDef, FieldType, FieldValue};
use mv_core::id::{EntityId, LevelId};
use mv_core::layer::EntityInstance;
use mv_core::project::Project;
use mv_ui_api::context::EditorCtx;
use mv_ui_api::events::EditorEvent;
use mv_ui_api::inspector::InspectorSection;
use mv_ui_api::selection::Selection;
use mv_ui_api::session::CanvasPickMode;

use crate::field_defs::{coerce_for_field_def, default_field_value, default_value_for_field};
use crate::field_editors::{entity_choices, field_value_editor, FieldEditorContext};
use crate::field_instance_commands::{EntityFieldUpdate, SetEntityFieldValuesCommand};
use crate::geometry::clamp_position_for_def;
use crate::helpers::{filter_entity_choices, find_entity_location};
use crate::instance_commands::{SetEntityPositionsCommand, SetEntitySizesCommand};
use crate::stroke::FocusStrokeTracker;

/// Inspector section rendering the selected entity or entities.
#[derive(Debug, Default)]
pub struct EntityInspectorSection {
    strokes: FocusStrokeTracker<String>,
    last_selection: Option<Vec<EntityId>>,
}

impl EntityInspectorSection {
    /// Creates a new inspector section.
    pub fn new() -> Self {
        Self::default()
    }
}

impl InspectorSection for EntityInspectorSection {
    fn applies(&self, sel: &Selection) -> bool {
        sel.entities().is_some_and(|ids| !ids.is_empty())
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut EditorCtx, sel: &Selection) {
        let Some(ids) = sel.entities().map(<[EntityId]>::to_vec) else {
            self.strokes.reset();
            self.last_selection = None;
            return;
        };
        if self.last_selection.as_ref() != Some(&ids) {
            self.strokes.reset();
            self.last_selection = Some(ids.clone());
        }

        self.strokes.begin_frame();

        // The selection is session-global, but this section is rendered by one
        // level tab: only ids that live in the active level may be shown or
        // edited here. The active level wins over the first selected id so a
        // stale cross-tab selection can never edit another level.
        let Some(level_id) = cx.active_level().or_else(|| {
            ids.iter()
                .find_map(|id| find_entity_location(cx.project(), *id).map(|loc| loc.level_id))
        }) else {
            self.strokes.end_frame();
            return;
        };
        let Some(level) = cx.project().level(level_id) else {
            self.strokes.end_frame();
            return;
        };

        let entities = entities_in_level(cx.project(), level_id, &ids);
        if entities.is_empty() {
            self.strokes.end_frame();
            return;
        }

        let defs: Vec<EntityDef> = entities
            .iter()
            .filter_map(|entity| cx.project().defs.entity(entity.def_id).cloned())
            .collect();
        let enum_defs = cx.project().defs.enums.clone();
        let choices = entity_choices(cx.project());

        let mut commands: Vec<Box<dyn Command>> = Vec::new();
        let mut events: Vec<EditorEvent> = Vec::new();

        ui.set_max_width(ui.available_width());
        let t = Tokens::get(ui.ctx());
        mv_canvas::theme::apply_form_style(ui, &t);
        let entity_title = if entities.len() == 1 {
            let name = defs.first().map(|d| d.name.as_str()).unwrap_or("Entity");
            format!("{name} #{}", entities[0].id.0)
        } else {
            format!("{} entities", entities.len())
        };
        collapsible_group(
            ui,
            &t,
            Id::new(("entity_inspector_main", level_id, entities[0].id)),
            "ENTITY",
            entities.len(),
            Some(t.accent),
            |ui| {
                const LABEL_W: f32 = 68.0;
                ui.horizontal(|ui| {
                    left_label(ui, LABEL_W, "ENTITY", t.faint);
                    ui.label(RichText::new(&entity_title).color(t.ink_strong).strong());
                });
                ui.horizontal(|ui| {
                    left_label(ui, LABEL_W, "LEVEL", t.faint);
                    ui.label(RichText::new(format!("Level #{}", level_id.0)).color(t.muted));
                });
                if entities.len() == 1 {
                    render_iid_row(ui, &t, LABEL_W, &entities[0].iid);
                }

                if entities.len() == 1 {
                    let allow_oob = defs.first().is_some_and(|d| d.allow_out_of_bounds);
                    let rx = defs.first().is_some_and(|d| d.resizable_x);
                    let ry = defs.first().is_some_and(|d| d.resizable_y);
                    let keep_aspect = defs.first().is_some_and(|d| d.keep_aspect_ratio);
                    let pivot = defs
                        .first()
                        .map(|d| d.pivot)
                        .unwrap_or(glam::Vec2::splat(0.5));
                    render_transform(
                        ui,
                        LevelTransform {
                            level_id,
                            entity: &entities[0],
                            level_size: level.size_px,
                            allow_out_of_bounds: allow_oob,
                            resizable_x: rx,
                            resizable_y: ry,
                            keep_aspect_ratio: keep_aspect,
                            pivot,
                        },
                        &mut self.strokes,
                        &mut commands,
                    );
                    if let Some(doc) = defs
                        .first()
                        .and_then(|d| d.doc.as_deref())
                        .filter(|s| !s.trim().is_empty())
                    {
                        ui.add_space(2.0);
                        ui.horizontal(|ui| {
                            left_label(ui, LABEL_W, "DOC", t.faint);
                            ui.label(RichText::new(doc).size(11.0).color(t.muted));
                        });
                    }
                }
            },
        );

        // TRANSFORM section (Flip X, Flip Y, Rotation) — hidden when neither flip nor rotation is allowed.
        let allow_flip = defs.iter().all(|d| d.allow_flip);
        let allow_rot = defs.iter().all(|d| d.allow_rotation);
        if allow_flip || allow_rot {
            ui.add_space(6.0);
            let t = Tokens::get(ui.ctx());
            mv_canvas::theme::apply_form_style(ui, &t);
            collapsible_group(
                ui,
                &t,
                Id::new(("entity_inspector_transform", level_id, entities[0].id)),
                "TRANSFORM",
                0,
                Some(t.accent),
                |ui| {
                    let first = &entities[0];
                    let flip_x_mixed = entities.iter().skip(1).any(|e| e.flip_x != first.flip_x);
                    let flip_y_mixed = entities.iter().skip(1).any(|e| e.flip_y != first.flip_y);
                    let rot_mixed = entities
                        .iter()
                        .skip(1)
                        .any(|e| (e.rotation - first.rotation).abs() > 0.01);

                    let mut emit_updates =
                        |f: &dyn Fn(&mv_core::layer::EntityInstance) -> (bool, bool, f32),
                         stroke: Option<u64>| {
                            let updates = entities
                                .iter()
                                .map(|e| {
                                    let (fx, fy, rot) = f(e);
                                    crate::transform::EntityTransformUpdate {
                                        entity_id: e.id,
                                        flip_x: fx,
                                        flip_y: fy,
                                        rotation: crate::transform::normalize_rotation(rot),
                                    }
                                })
                                .collect();
                            let cmd = match stroke {
                                Some(sid) => {
                                    crate::transform::SetEntityTransformCommand::with_stroke(
                                        level_id, updates, sid,
                                    )
                                }
                                None => crate::transform::SetEntityTransformCommand::new(
                                    level_id, updates,
                                ),
                            };
                            commands.push(Box::new(cmd));
                        };

                    const TRANSFORM_LABEL_W: f32 = 68.0;
                    if allow_flip {
                        ui.horizontal_wrapped(|ui| {
                            left_label(ui, TRANSFORM_LABEL_W, "FLIP", t.faint);
                            let mut fx = first.flip_x;
                            let mut fy = first.flip_y;
                            let fx_label = if flip_x_mixed {
                                "Flip X (\u{2014})"
                            } else {
                                "Flip X"
                            };
                            let fy_label = if flip_y_mixed {
                                "Flip Y (\u{2014})"
                            } else {
                                "Flip Y"
                            };
                            if ui
                                .checkbox(&mut fx, fx_label)
                                .on_hover_text("Flip horizontally (X)")
                                .changed()
                            {
                                emit_updates(&|e| (fx, e.flip_y, e.rotation), None);
                            }
                            if ui
                                .checkbox(&mut fy, fy_label)
                                .on_hover_text("Flip vertically (Y)")
                                .changed()
                            {
                                emit_updates(&|e| (e.flip_x, fy, e.rotation), None);
                            }
                        });
                    }
                    if allow_rot {
                        ui.horizontal_wrapped(|ui| {
                            left_label(ui, TRANSFORM_LABEL_W, "ROTATION", t.faint);
                            let mut rot = first.rotation;
                            let drag = egui::DragValue::new(&mut rot)
                                .range(0.0..=359.99)
                                .speed(1.0)
                                .suffix("\u{00b0}");
                            let resp = ui.add(drag);
                            if resp.changed() {
                                let sid = self.strokes.id(
                                    format!("entity_rotation:{}:{}", level_id.0, first.id.0),
                                    resp.dragged() || resp.has_focus(),
                                    resp.changed(),
                                );
                                emit_updates(&|e| (e.flip_x, e.flip_y, rot), sid);
                            }
                            if rot_mixed {
                                ui.label(RichText::new("(\u{2014})").color(t.muted).size(11.0));
                            }
                        });
                        ui.horizontal_wrapped(|ui| {
                            left_label(ui, TRANSFORM_LABEL_W, "", t.faint);
                            let ccw_btn = egui::Button::new(Icon::Undo.rich(ui.ctx(), 13.0, t.ink))
                                .min_size(vec2(26.0, 24.0));
                            if ui
                                .add(ccw_btn)
                                .on_hover_text("Rotate -90\u{00b0} CCW (Shift+Z)")
                                .clicked()
                            {
                                emit_updates(&|e| (e.flip_x, e.flip_y, e.rotation - 90.0), None);
                            }
                            let cw_btn = egui::Button::new(Icon::Redo.rich(ui.ctx(), 13.0, t.ink))
                                .min_size(vec2(26.0, 24.0));
                            if ui
                                .add(cw_btn)
                                .on_hover_text("Rotate +90\u{00b0} CW (Z)")
                                .clicked()
                            {
                                emit_updates(&|e| (e.flip_x, e.flip_y, e.rotation + 90.0), None);
                            }
                            let reset_btn =
                                egui::Button::new(Icon::Refresh.rich(ui.ctx(), 13.0, t.ink))
                                    .min_size(vec2(26.0, 24.0));
                            if ui
                                .add(reset_btn)
                                .on_hover_text("Reset flip & rotation")
                                .clicked()
                            {
                                emit_updates(&|_| (false, false, 0.0), None);
                            }
                        });
                    }
                },
            );
        }

        let common = common_fields(&defs);
        ui.add_space(6.0);
        if common.is_empty() {
            ui.label(RichText::new("No custom fields").color(Tokens::get(ui.ctx()).faint));
        } else {
            let t = Tokens::get(ui.ctx());
            mv_canvas::theme::apply_form_style(ui, &t);
            let all_same_def = defs.windows(2).all(|w| w[0].id == w[1].id);
            collapsible_group(
                ui,
                &t,
                Id::new(("entity_inspector_fields", level_id, entities[0].id)),
                "CUSTOM FIELDS",
                common.len(),
                Some(t.accent),
                |ui| {
                    for field in common {
                        let start = effective_value(&entities[0], &field, &enum_defs);
                        let mixed = entities
                            .iter()
                            .skip(1)
                            .any(|entity| effective_value(entity, &field, &enum_defs) != start);
                        let def_default = default_value_for_field(&field, &enum_defs);

                        let filtered_choices = if all_same_def && !defs.is_empty() {
                            filter_entity_choices(cx.project(), defs[0].id, &field)
                        } else {
                            choices.clone()
                        };
                        let field_ctx = FieldEditorContext::new(&enum_defs, &filtered_choices)
                            .with_field_def(&field)
                            .with_canvas_services(
                                entities.len() == 1,
                                &cx.project().defs.tilesets,
                                cx.assets(),
                            );

                        let mut scratch = start.clone();
                        let mut null_toggled = false;
                        let mut reset_clicked = false;
                        let mut editor_resp = crate::field_editors::FieldEditorResponse::default();

                        egui::Frame::new()
                            .fill(t.panel)
                            .stroke(egui::Stroke::new(1.0, t.line))
                            .corner_radius(egui::CornerRadius::same(4))
                            .inner_margin(egui::Margin::symmetric(8, 6))
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 4.0;
                                let show_reset = start != def_default;
                                let show_null = field.can_be_null
                                    && !field.is_array()
                                    && !matches!(field.field_type, FieldType::Point);
                                let controls_w = (if show_reset { 26.0 } else { 0.0 })
                                    + (if show_null { 54.0 } else { 0.0 });
                                // Too narrow for name + controls on one line: controls drop to their own row.
                                let narrow = controls_w > 0.0 && ui.available_width() < 190.0;

                                let mut draw_controls = |ui: &mut egui::Ui| {
                                    if show_reset
                                        && crate::field_editors::uniform_button(ui, "↺", 22.0, true)
                                            .on_hover_text("Reset to default")
                                            .clicked()
                                    {
                                        reset_clicked = true;
                                    }
                                    if show_null {
                                        let mut is_null = matches!(scratch, FieldValue::Null);
                                        if ui
                                            .checkbox(&mut is_null, "null")
                                            .on_hover_text("Toggle null value")
                                            .changed()
                                        {
                                            scratch = if is_null {
                                                FieldValue::Null
                                            } else {
                                                default_field_value(&field.field_type, &enum_defs)
                                            };
                                            null_toggled = true;
                                        }
                                    }
                                };

                                ui.horizontal(|ui| {
                                    let doc_text =
                                        field.doc.as_deref().filter(|s| !s.trim().is_empty());
                                    let doc_id = Id::new(("entity_field_doc_popup", &field.name));
                                    let mut doc_open = ui
                                        .ctx()
                                        .data_mut(|d| d.get_temp::<bool>(doc_id).unwrap_or(false));
                                    let q_col = if doc_text.is_some() {
                                        if doc_open {
                                            t.accent_ink
                                        } else {
                                            t.muted
                                        }
                                    } else {
                                        t.faint.gamma_multiply(0.5)
                                    };
                                    let q_btn = ui.add_enabled(
                                        doc_text.is_some(),
                                        egui::Button::new(Icon::Help.rich(ui.ctx(), 12.0, q_col))
                                            .frame(false)
                                            .min_size(vec2(20.0, 20.0)),
                                    );
                                    if q_btn.clicked() && doc_text.is_some() {
                                        doc_open = !doc_open;
                                        ui.ctx().data_mut(|d| d.insert_temp(doc_id, doc_open));
                                    }
                                    if doc_open {
                                        if let Some(doc_str) = doc_text {
                                            let popup_pos =
                                                q_btn.rect.left_bottom() + vec2(0.0, 4.0);
                                            let area_resp = egui::Area::new(doc_id.with("area"))
                                                .order(Order::Foreground)
                                                .fixed_pos(popup_pos)
                                                .show(ui.ctx(), |ui| {
                                                    egui::Frame::new()
                                                        .fill(t.panel)
                                                        .stroke(t.outline())
                                                        .corner_radius(egui::CornerRadius::same(4))
                                                        .inner_margin(egui::Margin::same(8))
                                                        .show(ui, |ui| {
                                                            ui.set_max_width(240.0);
                                                            ui.label(
                                                                RichText::new(&field.name)
                                                                    .strong()
                                                                    .size(11.5)
                                                                    .color(t.accent_ink),
                                                            );
                                                            ui.add_space(2.0);
                                                            ui.label(
                                                                RichText::new(doc_str)
                                                                    .size(11.5)
                                                                    .color(t.ink),
                                                            );
                                                        });
                                                });
                                            let pointer_pos =
                                                ui.ctx().input(|i| i.pointer.hover_pos());
                                            let inside = pointer_pos.is_some_and(|p| {
                                                q_btn.rect.expand(4.0).contains(p)
                                                    || area_resp
                                                        .response
                                                        .rect
                                                        .expand(4.0)
                                                        .contains(p)
                                            });
                                            let esc = ui
                                                .ctx()
                                                .input(|i| i.key_pressed(egui::Key::Escape));
                                            if !inside || esc {
                                                ui.ctx().data_mut(|d| d.insert_temp(doc_id, false));
                                            }
                                        }
                                    }

                                    let type_tag =
                                        crate::field_editors::field_type_label(&field.field_type);
                                    ui.label(
                                        RichText::new(type_tag)
                                            .size(10.0)
                                            .monospace()
                                            .color(t.accent_ink),
                                    );
                                    let reserve = (if narrow { 0.0 } else { controls_w })
                                        + (if mixed { 46.0 } else { 0.0 })
                                        + 8.0;
                                    let name_w = (ui.available_width() - reserve).max(40.0);
                                    ui.scope(|ui| {
                                        ui.set_max_width(name_w);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&field.name)
                                                    .strong()
                                                    .color(t.ink_strong),
                                            )
                                            .truncate()
                                            .show_tooltip_when_elided(false),
                                        )
                                        .on_hover_text(&field.name);
                                    });
                                    if mixed {
                                        ui.label(
                                            RichText::new("(mixed)").size(10.5).color(t.faint),
                                        );
                                    }

                                    if !narrow {
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| draw_controls(ui),
                                        );
                                    }
                                });

                                if narrow {
                                    ui.horizontal(|ui| {
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| draw_controls(ui),
                                        );
                                    });
                                }

                                if !matches!(scratch, FieldValue::Null)
                                    || matches!(field.field_type, FieldType::Point)
                                {
                                    let (is_pick_active, is_add_mode_active) = match cx.pick_mode()
                                    {
                                        Some(CanvasPickMode::Point {
                                            level_id: pl,
                                            entity_id: pe,
                                            field_name: pf,
                                            append,
                                            ..
                                        }) if *pl == level_id
                                            && *pe == entities[0].id
                                            && pf == &field.name =>
                                        {
                                            (!*append, *append)
                                        }
                                        _ => (false, false),
                                    };
                                    let mut field_ctx = field_ctx;
                                    field_ctx.is_pick_active = is_pick_active;
                                    field_ctx.is_add_mode_active = is_add_mode_active;
                                    editor_resp = ui
                                        .push_id(&field.name, |ui| {
                                            field_value_editor(
                                                ui,
                                                &mut scratch,
                                                &field.field_type,
                                                &field_ctx,
                                            )
                                        })
                                        .inner;
                                    let held = editor_resp.keeps_stroke();
                                    if let Some(stroke) = self.strokes.id(
                                        field.name.clone(),
                                        held,
                                        editor_resp.changed,
                                    ) {
                                        if editor_resp.changed {
                                            let clamped =
                                                coerce_for_field_def(&scratch, &field, &enum_defs);
                                            let updates = entities
                                                .iter()
                                                .map(|entity| EntityFieldUpdate {
                                                    entity_id: entity.id,
                                                    field_name: field.name.clone(),
                                                    value: clamped.clone(),
                                                })
                                                .collect();
                                            commands.push(Box::new(
                                                SetEntityFieldValuesCommand::with_stroke(
                                                    level_id, updates, stroke,
                                                ),
                                            ));
                                        }
                                    }
                                }
                            });
                        ui.add_space(4.0);

                        if let Some(arr_idx) = editor_resp.pick_point {
                            events.push(EditorEvent::SetCanvasPickMode(Some(
                                CanvasPickMode::Point {
                                    level_id,
                                    entity_id: entities[0].id,
                                    field_name: field.name.clone(),
                                    array_index: arr_idx,
                                    append: false,
                                },
                            )));
                            events.push(EditorEvent::Status(format!(
                                "Click on canvas to pick '{}' (Esc to cancel)",
                                field.name
                            )));
                        }
                        if editor_resp.toggle_add_point {
                            let already_adding = matches!(
                                cx.pick_mode(),
                                Some(CanvasPickMode::Point {
                                    level_id: pl,
                                    entity_id: pe,
                                    field_name: pf,
                                    append: true,
                                    ..
                                }) if *pl == level_id && *pe == entities[0].id && pf == &field.name
                            );
                            if already_adding {
                                events.push(EditorEvent::SetCanvasPickMode(None));
                                events
                                    .push(EditorEvent::Status("Exited point add mode".to_string()));
                            } else {
                                events.push(EditorEvent::SetCanvasPickMode(Some(
                                    CanvasPickMode::Point {
                                        level_id,
                                        entity_id: entities[0].id,
                                        field_name: field.name.clone(),
                                        array_index: None,
                                        append: true,
                                    },
                                )));
                                events.push(EditorEvent::Status(format!(
                                    "Click canvas to add '{}' points (RMB on point removes, RMB elsewhere or Esc exits)",
                                    field.name
                                )));
                            }
                        }
                        if let Some(arr_idx) = editor_resp.pick_entity_ref {
                            events.push(EditorEvent::SetCanvasPickMode(Some(
                                CanvasPickMode::EntityRef {
                                    level_id,
                                    entity_id: entities[0].id,
                                    field_name: field.name.clone(),
                                    array_index: arr_idx,
                                },
                            )));
                            events.push(EditorEvent::Status(format!(
                                "Click on canvas to pick '{}' (Esc to cancel)",
                                field.name
                            )));
                        }
                        if let Some(arr_idx) = editor_resp.pick_tile {
                            let current_rect = match (&scratch, arr_idx) {
                                (FieldValue::Tile(r), None) => *r,
                                (FieldValue::Array(items), Some(idx)) => match items.get(idx) {
                                    Some(FieldValue::Tile(r)) => *r,
                                    _ => None,
                                },
                                _ => None,
                            };
                            events.push(EditorEvent::OpenEntityFieldTilePicker {
                                level_id,
                                entity_ids: entities.iter().map(|e| e.id).collect(),
                                field_name: field.name.clone(),
                                array_index: arr_idx,
                                tileset_id: field.tileset_id,
                                current_rect,
                            });
                        }
                        if let Some(arr_idx) = editor_resp.browse_file {
                            events.push(EditorEvent::BrowseEntityFieldFile {
                                level_id,
                                entity_ids: entities.iter().map(|e| e.id).collect(),
                                field_name: field.name.clone(),
                                array_index: arr_idx,
                                accept_extensions: field.accept_file_types.clone(),
                            });
                        }
                        if let Some(target_id) = editor_resp.jump_to_entity {
                            events.push(EditorEvent::SelectionChanged(Selection::Entities(vec![
                                target_id,
                            ])));
                        }

                        if null_toggled || reset_clicked {
                            let next_val = if reset_clicked { def_default } else { scratch };
                            let updates = entities
                                .iter()
                                .map(|entity| EntityFieldUpdate {
                                    entity_id: entity.id,
                                    field_name: field.name.clone(),
                                    value: next_val.clone(),
                                })
                                .collect();
                            commands.push(Box::new(SetEntityFieldValuesCommand::new(
                                level_id, updates,
                            )));
                        }
                    }
                },
            );
        }

        self.strokes.end_frame();

        for command in commands {
            cx.exec_boxed(command);
        }
        for event in events {
            cx.emit(event);
        }
    }
}

fn left_label(ui: &mut Ui, width: f32, text: &str, color: egui::Color32) {
    ui.allocate_ui_with_layout(
        vec2(width, 32.0),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(width);
            ui.set_max_width(width);
            ui.label(RichText::new(text).size(10.5).color(color));
        },
    );
}

/// Read-only entity IID row with truncation, full-value hover and Copy.
fn render_iid_row(ui: &mut Ui, t: &Tokens, label_w: f32, iid: &mv_core::Iid) {
    let iid_str = iid.as_str();
    ui.horizontal(|ui| {
        left_label(ui, label_w, "IID", t.faint);
        let w = ui.available_width();
        let btn_w = 52.0;
        let text_w = (w - btn_w - 6.0).max(24.0);
        ui.allocate_ui_with_layout(
            vec2(text_w, 32.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.add(
                    egui::Label::new(RichText::new(iid_str).size(10.5).monospace().color(t.muted))
                        .truncate()
                        .selectable(false),
                )
                .on_hover_text(iid_str);
            },
        );
        if ui
            .add_sized([btn_w, 32.0], egui::Button::new("Copy"))
            .clicked()
        {
            ui.ctx().copy_text(iid_str.to_string());
        }
    });
}

struct LevelTransform<'a> {
    level_id: LevelId,
    entity: &'a EntityInstance,
    level_size: glam::UVec2,
    allow_out_of_bounds: bool,
    resizable_x: bool,
    resizable_y: bool,
    keep_aspect_ratio: bool,
    pivot: glam::Vec2,
}

fn render_transform(
    ui: &mut Ui,
    transform: LevelTransform<'_>,
    strokes: &mut FocusStrokeTracker<String>,
    commands: &mut Vec<Box<dyn Command>>,
) {
    let t = Tokens::get(ui.ctx());
    let entity = transform.entity;
    let mut position = entity.pos_px;

    const LABEL_W: f32 = 68.0;
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        left_label(ui, LABEL_W, "POSITION", t.faint);
        let x = ui.add(DragValue::new(&mut position.x).speed(1.0));
        let y = ui.add(DragValue::new(&mut position.y).speed(1.0));
        let changed = x.changed() || y.changed();
        let held = x.has_focus()
            || y.has_focus()
            || x.gained_focus()
            || y.gained_focus()
            || x.dragged()
            || y.dragged();
        if let Some(stroke) = strokes.id("position".to_string(), held, changed) {
            if changed {
                let clamped = clamp_position_for_def(
                    position,
                    entity.size_px,
                    transform.level_size,
                    transform.allow_out_of_bounds,
                );
                commands.push(Box::new(SetEntityPositionsCommand::with_stroke(
                    transform.level_id,
                    vec![(entity.id, clamped)],
                    stroke,
                )));
            }
        }
    });

    if transform.resizable_x || transform.resizable_y {
        let mut size = IVec2::new(entity.size_px.x as i32, entity.size_px.y as i32);
        ui.horizontal(|ui| {
            left_label(ui, LABEL_W, "SIZE", t.faint);
            let w = ui.add_enabled(
                transform.resizable_x,
                DragValue::new(&mut size.x).speed(1.0),
            );
            let h = ui.add_enabled(
                transform.resizable_y,
                DragValue::new(&mut size.y).speed(1.0),
            );
            let changed = w.changed() || h.changed();
            let held = w.has_focus()
                || h.has_focus()
                || w.gained_focus()
                || h.gained_focus()
                || w.dragged()
                || h.dragged();
            if let Some(stroke) = strokes.id("size".to_string(), held, changed) {
                if changed {
                    let max_w = if transform.allow_out_of_bounds {
                        4096
                    } else {
                        transform.level_size.x.max(1) as i32
                    };
                    let max_h = if transform.allow_out_of_bounds {
                        4096
                    } else {
                        transform.level_size.y.max(1) as i32
                    };
                    if transform.keep_aspect_ratio && entity.size_px.x > 0 && entity.size_px.y > 0 {
                        let ratio = entity.size_px.x as f32 / entity.size_px.y as f32;
                        if w.changed() {
                            size.y = ((size.x.max(1) as f32 / ratio).round() as i32).max(1);
                        } else if h.changed() {
                            size.x = ((size.y.max(1) as f32 * ratio).round() as i32).max(1);
                        }
                    }
                    let clamped = IVec2::new(size.x.clamp(1, max_w), size.y.clamp(1, max_h));
                    commands.push(Box::new(SetEntitySizesCommand::with_stroke(
                        transform.level_id,
                        vec![(
                            entity.id,
                            glam::UVec2::new(clamped.x as u32, clamped.y as u32),
                        )],
                        stroke,
                    )));
                }
            }
        });
    }

    ui.horizontal(|ui| {
        left_label(ui, LABEL_W, "PIVOT", t.faint);
        ui.label(
            RichText::new(format!(
                "{:.2}, {:.2}",
                transform.pivot.x, transform.pivot.y
            ))
            .color(t.muted),
        );
    });
}

fn effective_value(entity: &EntityInstance, field: &FieldDef, enum_defs: &[EnumDef]) -> FieldValue {
    entity
        .fields
        .get(&field.name)
        .map(|value| coerce_for_field_def(value, field, enum_defs))
        .unwrap_or_else(|| default_value_for_field(field, enum_defs))
}

pub fn entities_in_level(
    project: &Project,
    level_id: LevelId,
    ids: &[EntityId],
) -> Vec<EntityInstance> {
    project
        .level(level_id)
        .map(|level| {
            ids.iter()
                .filter_map(|id| level.entity(*id).cloned())
                .collect()
        })
        .unwrap_or_default()
}

pub fn common_fields(defs: &[EntityDef]) -> Vec<FieldDef> {
    let Some(first) = defs.first() else {
        return Vec::new();
    };
    first
        .fields
        .iter()
        .filter(|field| {
            defs.iter().all(|def| {
                def.field_def(&field.name)
                    .is_some_and(|other| other.field_type == field.field_type)
            })
        })
        .cloned()
        .collect()
}
