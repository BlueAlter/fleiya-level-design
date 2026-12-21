//! Interactive tools for Entities layers: place, select, move, resize, delete
//! and duplicate.
//!
//! A single composite tool dispatches on `cx.active_tool_name()`:
//! `Paint`/`Place #<id>` places, `Erase` deletes under the pointer, and any
//! other name (including `Select`) selects and edits. Delete and Ctrl+D work
//! on the current selection while the canvas is hovered.

use egui::{Key, PointerButton};
use glam::{IVec2, UVec2};
use mv_core::id::{EntityId, LayerDefId, LevelId};
use mv_core::layer::EntityInstance;
use mv_ui_api::canvas::{CanvasCtx, CanvasTool};
use mv_ui_api::context::EditorCtx;
use mv_ui_api::events::EditorEvent;
use mv_ui_api::selection::Selection;

use crate::field_defs::default_field_values;
use crate::geometry::{
    clamp_position_for_def, entity_layer_of, hit_resize_handle, pick_entity_at_with_defs,
    position_from_pointer_with_pivot, resize_cursor_icon, snap_move_with_pivot, ResizeHandle,
};
use crate::handler::render_entity_visual;
use crate::helpers::next_entity_id;
use crate::instance_commands::{
    AddEntityInstancesCommand, RemoveEntityInstancesCommand, SetEntityBoundsCommand,
    SetEntityPositionsCommand,
};
use crate::limits::{can_place_with_limits, PlaceEntityWithLimitsCommand};
use crate::stroke::next_stroke_id;
use crate::tool_helpers::{
    compute_resized_rect, handle_pick_click, hit_any_entity_point_at, hit_point_field_at,
    remove_point_field_at, snap_point_for_entity,
};

pub use crate::geometry::{
    clamp_position, grid_size, local_pos, pick_entity_at, selected_in_level, snap_to_grid,
};
pub use crate::tool_helpers::{active_entities_layer, placement_def_id};

/// Returns the 4 outer corner rotation handle positions in level pixel coordinates,
/// offset outward from each corner of the rotated entity quad.
pub(crate) fn rotate_handle_positions_px(
    entity: &EntityInstance,
    def: &mv_core::defs::EntityDef,
    zoom: f32,
) -> [glam::Vec2; 4] {
    let corners = crate::transform::entity_rotated_quad_px(entity, Some(def));
    let center = (corners[0] + corners[1] + corners[2] + corners[3]) * 0.25;
    let offset_px = 12.0 / zoom.max(0.1);
    let mut out = [glam::Vec2::ZERO; 4];
    for (i, c) in corners.iter().enumerate() {
        let dir = (*c - center).normalize_or_zero();
        out[i] = *c + dir * offset_px;
    }
    out
}

/// Returns `true` when `local_px` is within hit radius of any outer corner rotation handle.
pub(crate) fn hit_rotate_handle(
    entity: &EntityInstance,
    def: &mv_core::defs::EntityDef,
    local_px: IVec2,
    zoom: f32,
) -> bool {
    let hit_radius = 9.0 / zoom.max(0.1);
    let p = local_px.as_vec2();
    rotate_handle_positions_px(entity, def, zoom)
        .iter()
        .any(|h| h.distance(p) <= hit_radius)
}

/// Returns `true` when level-local pixel coordinate `local` is strictly inside `[0, size_px)`.
pub(crate) fn is_inside_level(local: IVec2, size_px: UVec2) -> bool {
    local.x >= 0 && local.y >= 0 && local.x < size_px.x as i32 && local.y < size_px.y as i32
}

#[cfg(test)]
mod level_bounds_tests {
    use super::*;

    #[test]
    fn point_inside_level_bounds_check() {
        let size = UVec2::new(256, 128);
        assert!(is_inside_level(IVec2::new(0, 0), size));
        assert!(is_inside_level(IVec2::new(255, 127), size));
        assert!(!is_inside_level(IVec2::new(-1, 10), size));
        assert!(!is_inside_level(IVec2::new(10, -1), size));
        assert!(!is_inside_level(IVec2::new(256, 10), size));
        assert!(!is_inside_level(IVec2::new(10, 128), size));
    }
}

#[derive(Debug)]
enum DragKind {
    Move {
        starts: Vec<(EntityId, IVec2)>,
        grid: IVec2,
    },
    Resize {
        id: EntityId,
        handle: ResizeHandle,
        start_pos: IVec2,
        start_size: UVec2,
        keep_aspect: bool,
        allow_out_of_bounds: bool,
        grid: IVec2,
    },
    Rotate {
        id: EntityId,
        pivot_px: glam::Vec2,
        start_angle_rad: f32,
        start_rotation_deg: f32,
        flip_x: bool,
        flip_y: bool,
    },
    MovePoint {
        entity_id: EntityId,
        field_name: String,
        array_index: Option<usize>,
        start_cell: IVec2,
    },
}

#[derive(Debug)]
struct DragState {
    kind: DragKind,
    origin: IVec2,
    stroke_id: u64,
}

/// Composite canvas tool for entity layers.
#[derive(Debug, Default)]
pub struct EntityCanvasTool {
    drag: Option<DragState>,
    just_finished_drag: bool,
}

impl EntityCanvasTool {
    /// Creates a new entity tool.
    pub fn new() -> Self {
        Self::default()
    }

    fn handle_shortcuts(&mut self, cv: &mut CanvasCtx, cx: &mut EditorCtx) {
        // Never steal Delete/Backspace/Ctrl+D while a widget owns the keyboard.
        // Canvas input only requires the pointer to hover, so an inspector text
        // field can still be focused while these keys reach the canvas.
        if cv.response.ctx.egui_wants_keyboard_input() {
            return;
        }
        let (delete, duplicate, flip_x, flip_y, rotate_cw, rotate_ccw) =
            cv.response.ctx.input(|i| {
                let no_ctrl_alt = !i.modifiers.command && !i.modifiers.alt;
                (
                    i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace),
                    i.modifiers.command && i.key_pressed(Key::D),
                    no_ctrl_alt && !i.modifiers.shift && i.key_pressed(Key::X),
                    no_ctrl_alt && !i.modifiers.shift && i.key_pressed(Key::Y),
                    no_ctrl_alt && !i.modifiers.shift && i.key_pressed(Key::Z),
                    no_ctrl_alt && i.modifiers.shift && i.key_pressed(Key::Z),
                )
            });
        if delete {
            self.delete_selected(cx, cv.active_level_id);
        }
        if duplicate {
            self.duplicate_selected(cv, cx);
        }
        if flip_x || flip_y || rotate_cw || rotate_ccw {
            self.transform_selected(
                cx,
                cv.active_level_id,
                flip_x,
                flip_y,
                rotate_cw,
                rotate_ccw,
            );
        }
    }

    fn transform_selected(
        &mut self,
        cx: &mut EditorCtx,
        level_id: LevelId,
        do_flip_x: bool,
        do_flip_y: bool,
        rotate_cw: bool,
        rotate_ccw: bool,
    ) {
        let Some(level) = cx.project().level(level_id) else {
            return;
        };
        let ids = selected_in_level(cx.selection(), level);
        if ids.is_empty() {
            return;
        }
        let mut updates = Vec::new();
        for id in ids {
            let Some(ent) = level.entity(id) else {
                continue;
            };
            let def = cx.project().defs.entity(ent.def_id);
            let allow_flip = def.is_none_or(|d| d.allow_flip);
            let allow_rot = def.is_none_or(|d| d.allow_rotation);
            let mut next = ent.clone();
            let mut changed = false;
            if do_flip_x && allow_flip {
                crate::transform::flip_horizontal(&mut next);
                changed = true;
            }
            if do_flip_y && allow_flip {
                crate::transform::flip_vertical(&mut next);
                changed = true;
            }
            if rotate_cw && allow_rot {
                crate::transform::rotate_by(&mut next, 90.0);
                changed = true;
            }
            if rotate_ccw && allow_rot {
                crate::transform::rotate_by(&mut next, -90.0);
                changed = true;
            }
            if changed {
                updates.push(crate::transform::EntityTransformUpdate {
                    entity_id: next.id,
                    flip_x: next.flip_x,
                    flip_y: next.flip_y,
                    rotation: next.rotation,
                });
            }
        }
        if !updates.is_empty() {
            cx.exec(crate::transform::SetEntityTransformCommand::new(
                level_id, updates,
            ));
        }
    }

    fn delete_selected(&mut self, cx: &mut EditorCtx, level_id: LevelId) {
        let Some(level) = cx.project().level(level_id) else {
            return;
        };
        let ids = selected_in_level(cx.selection(), level);
        if ids.is_empty() {
            return;
        }
        cx.exec(RemoveEntityInstancesCommand::new(level_id, ids));
        cx.emit(EditorEvent::SelectionChanged(Selection::None));
        cx.status("Deleted selected entities");
    }

    fn duplicate_selected(&mut self, cv: &mut CanvasCtx, cx: &mut EditorCtx) {
        let level_id = cv.active_level_id;
        let Some(level) = cx.project().level(level_id).cloned() else {
            return;
        };
        let source_ids = selected_in_level(cx.selection(), &level);
        if source_ids.is_empty() {
            return;
        }
        let mut next_id = next_entity_id(cx.project()).0;
        let mut copies_by_layer: Vec<(LayerDefId, Vec<EntityInstance>)> = Vec::new();
        let mut new_ids = Vec::new();

        for source_id in source_ids {
            let Some(layer_def_id) = entity_layer_of(&level, source_id) else {
                continue;
            };
            let Some(source) = level.entity(source_id) else {
                continue;
            };
            let grid = grid_size(cx.project(), &level, layer_def_id);
            let offset = IVec2::new(grid.x.max(1), grid.y.max(1));
            let mut copy = source.clone();
            copy.id = EntityId::new(next_id);
            copy.iid = mv_core::Iid::nil();
            next_id = next_id.saturating_add(1);
            copy.pos_px = clamp_position(source.pos_px + offset, copy.size_px, level.size_px);
            new_ids.push(copy.id);
            match copies_by_layer
                .iter_mut()
                .find(|(existing, _)| *existing == layer_def_id)
            {
                Some((_, copies)) => copies.push(copy),
                None => copies_by_layer.push((layer_def_id, vec![copy])),
            }
        }

        if new_ids.is_empty() {
            return;
        }
        // Copies stay on their source layer instead of being regrouped onto
        // whichever Entities layer happens to be active.
        for (layer_def_id, copies) in copies_by_layer {
            cx.exec(AddEntityInstancesCommand::new(
                level_id,
                layer_def_id,
                copies,
            ));
        }
        cx.emit(EditorEvent::SelectionChanged(Selection::Entities(
            new_ids.clone(),
        )));
        cx.status(format!("Duplicated {} entit(ies)", new_ids.len()));
    }

    fn place_at(&mut self, cv: &mut CanvasCtx, cx: &mut EditorCtx) {
        let level_id = cv.active_level_id;
        let Some(level) = cx.project().level(level_id) else {
            return;
        };
        let Some(layer_def_id) = active_entities_layer(cx, cv, level) else {
            cx.status("Select an Entities layer to place entities");
            return;
        };
        let Some(local) = local_pos(cv, level) else {
            return;
        };
        if !is_inside_level(local, level.size_px) {
            return;
        }
        let Some(def_id) = placement_def_id(cx, cx.active_tool_name()) else {
            cx.status("No entity definition available to place");
            return;
        };
        let Some(def) = cx.project().defs.entity(def_id).cloned() else {
            return;
        };

        let grid = grid_size(cx.project(), level, layer_def_id);
        let world_id = cx.project().level_and_world(level_id).map(|(w, _)| w.id);
        if let Some(wid) = world_id {
            if !can_place_with_limits(cx.project(), def_id, wid, level_id, layer_def_id) {
                cx.status(format!(
                    "Cannot place '{}': max count ({}) reached",
                    def.name, def.max_count
                ));
                return;
            }
        }
        let snap = cv.grid_snap && !cv.modifiers.alt;
        let raw_pos = position_from_pointer_with_pivot(local, def.size_px, def.pivot, grid, snap);
        let position =
            clamp_position_for_def(raw_pos, def.size_px, level.size_px, def.allow_out_of_bounds);
        let entity = EntityInstance {
            iid: Default::default(),
            id: next_entity_id(cx.project()),
            def_id,
            pos_px: position,
            size_px: def.size_px,
            fields: default_field_values(&def, &cx.project().defs.enums),
            flip_x: false,
            flip_y: false,
            rotation: 0.0,
            ..Default::default()
        };
        let new_id = entity.id;
        let def_name = def.name.clone();
        let cmd = PlaceEntityWithLimitsCommand::new(level_id, layer_def_id, entity);
        let target_id = if def.max_count > 0
            && def.limit_behavior == mv_core::defs::EntityLimitBehavior::MoveLastOne
        {
            world_id
                .map(|wid| {
                    crate::limits::instances_in_limit_scope(
                        cx.project(),
                        def_id,
                        def.limit_scope,
                        wid,
                        level_id,
                        layer_def_id,
                    )
                })
                .filter(|scoped| scoped.len() >= def.max_count as usize)
                .and_then(|scoped| scoped.last().map(|s| s.entity_id))
                .unwrap_or(new_id)
        } else {
            new_id
        };
        let prev_same_def_id = level.layer(layer_def_id).and_then(|l| match &l.data {
            mv_core::layer::LayerData::Entities(list) => {
                list.iter().rev().find(|e| e.def_id == def_id).map(|e| e.id)
            }
            _ => None,
        });
        let _ = cmd.moved_entity_id();
        cx.exec(cmd);
        // Auto-chain EntityRef fields if enabled on EntityDef
        if let Some(prev_id) = prev_same_def_id {
            if prev_id != target_id {
                let mut chain_updates = Vec::new();
                for field in &def.fields {
                    if field.auto_chain_ref
                        && matches!(field.field_type, mv_core::fields::FieldType::EntityRef)
                    {
                        chain_updates.push(crate::field_instance_commands::EntityFieldUpdate {
                            entity_id: prev_id,
                            field_name: field.name.clone(),
                            value: mv_core::fields::FieldValue::EntityRef(Some(target_id)),
                        });
                    }
                }
                if !chain_updates.is_empty() {
                    cx.exec(
                        crate::field_instance_commands::SetEntityFieldValuesCommand::new(
                            level_id,
                            chain_updates,
                        ),
                    );
                }
            }
        }
        cx.emit(EditorEvent::SelectionChanged(Selection::Entities(vec![
            target_id,
        ])));
        cx.status(format!("Placed entity '{def_name}'"));
    }

    fn select_at(&mut self, cv: &mut CanvasCtx, cx: &mut EditorCtx, additive: bool) {
        let level_id = cv.active_level_id;
        let Some(level) = cx.project().level(level_id) else {
            return;
        };
        let Some(local) = local_pos(cv, level) else {
            return;
        };
        let hit = pick_entity_at_with_defs(cx.project(), level, local, cv.viewport.zoom);

        let mut ids: Vec<EntityId> = if additive {
            // Never seed a cross-level selection: shift-click only extends
            // entities that belong to the level being edited.
            selected_in_level(cx.selection(), level)
        } else {
            Vec::new()
        };

        match hit {
            Some(id) => {
                if additive {
                    if let Some(pos) = ids.iter().position(|existing| *existing == id) {
                        ids.remove(pos);
                    } else {
                        ids.push(id);
                    }
                } else {
                    ids = vec![id];
                }
            }
            None if !additive => ids.clear(),
            None => {}
        }

        let selection = if ids.is_empty() {
            Selection::None
        } else {
            Selection::Entities(ids)
        };
        if &selection != cx.selection() {
            cx.emit(EditorEvent::SelectionChanged(selection));
        }
    }

    fn erase_at(&mut self, cv: &mut CanvasCtx, cx: &mut EditorCtx) {
        let level_id = cv.active_level_id;
        let Some(level) = cx.project().level(level_id) else {
            return;
        };
        let Some(local) = local_pos(cv, level) else {
            return;
        };
        let Some(id) = pick_entity_at_with_defs(cx.project(), level, local, cv.viewport.zoom)
        else {
            if cv.response.clicked_by(PointerButton::Secondary)
                && cx.selection().entities().is_some_and(|ids| !ids.is_empty())
            {
                cx.emit(EditorEvent::SelectionChanged(Selection::None));
                cx.status("Deselected entity");
            }
            return;
        };
        cx.exec(RemoveEntityInstancesCommand::new(level_id, vec![id]));
        cx.emit(EditorEvent::SelectionChanged(Selection::None));
        cx.status("Deleted entity");
    }

    fn begin_drag(&mut self, cv: &mut CanvasCtx, cx: &mut EditorCtx, allow_body_move: bool) {
        let level_id = cv.active_level_id;
        let Some(level) = cx.project().level(level_id).cloned() else {
            return;
        };
        let press_screen = cv
            .response
            .ctx
            .input(|i| i.pointer.press_origin())
            .or(cv.pointer_pos);
        let Some(local) = press_screen
            .map(|p| cv.viewport.screen_to_world(p) - level.world_pos)
            .or_else(|| local_pos(cv, &level))
        else {
            return;
        };

        // Check rotation handles (just outside the 4 corners) & resize handles on single selection
        let cur_selected = selected_in_level(cx.selection(), &level);
        if cur_selected.len() == 1 {
            if let Some(entity) = level.entity(cur_selected[0]) {
                if let Some(def) = cx.project().defs.entity(entity.def_id) {
                    if def.allow_rotation && hit_rotate_handle(entity, def, local, cv.viewport.zoom)
                    {
                        let pivot_px = crate::transform::entity_pivot_px(entity, def.pivot);
                        let start_angle_rad =
                            (local.y as f32 - pivot_px.y).atan2(local.x as f32 - pivot_px.x);
                        self.drag = Some(DragState {
                            kind: DragKind::Rotate {
                                id: entity.id,
                                pivot_px,
                                start_angle_rad,
                                start_rotation_deg: entity.rotation,
                                flip_x: entity.flip_x,
                                flip_y: entity.flip_y,
                            },
                            origin: local,
                            stroke_id: next_stroke_id(),
                        });
                        return;
                    }
                    if entity.rotation.abs() <= 0.01 {
                        if let Some(handle) = hit_resize_handle(
                            entity.pos_px,
                            entity.size_px,
                            local,
                            cv.viewport.zoom,
                            def.resizable_x,
                            def.resizable_y,
                        ) {
                            let grid = entity_layer_of(&level, entity.id)
                                .map(|id| grid_size(cx.project(), &level, id))
                                .unwrap_or_else(|| IVec2::splat(16));
                            self.drag = Some(DragState {
                                kind: DragKind::Resize {
                                    id: entity.id,
                                    handle,
                                    start_pos: entity.pos_px,
                                    start_size: entity.size_px,
                                    keep_aspect: def.keep_aspect_ratio,
                                    allow_out_of_bounds: def.allow_out_of_bounds,
                                    grid,
                                },
                                origin: local,
                                stroke_id: next_stroke_id(),
                            });
                            return;
                        }
                    }
                }
            }
        }

        if !allow_body_move {
            return;
        }

        let Some(hit) = pick_entity_at_with_defs(cx.project(), &level, local, cv.viewport.zoom)
        else {
            return;
        };

        let current: Vec<EntityId> = cx
            .selection()
            .entities()
            .map(<[EntityId]>::to_vec)
            .unwrap_or_default();
        let was_selected = current.contains(&hit);
        let selected: Vec<EntityId> = if was_selected {
            current
                .into_iter()
                .filter(|id| level.entity(*id).is_some())
                .collect()
        } else {
            vec![hit]
        };
        if !was_selected {
            cx.emit(EditorEvent::SelectionChanged(Selection::Entities(vec![
                hit,
            ])));
        }

        let layer_def_id = entity_layer_of(&level, hit);
        let grid = layer_def_id
            .map(|id| grid_size(cx.project(), &level, id))
            .unwrap_or_else(|| IVec2::splat(16));

        let starts: Vec<(EntityId, IVec2)> = selected
            .into_iter()
            .filter_map(|id| level.entity(id).map(|e| (id, e.pos_px)))
            .collect();
        if starts.is_empty() {
            return;
        }
        self.drag = Some(DragState {
            kind: DragKind::Move { starts, grid },
            origin: local,
            stroke_id: next_stroke_id(),
        });
    }

    fn update_drag(&mut self, cv: &mut CanvasCtx, cx: &mut EditorCtx) {
        let Some(drag) = &self.drag else {
            return;
        };
        let level_id = cv.active_level_id;
        let Some(level) = cx.project().level(level_id) else {
            return;
        };
        let Some(local) = local_pos(cv, level) else {
            return;
        };
        let delta = local - drag.origin;

        match &drag.kind {
            DragKind::Move { starts, grid } => {
                let snap = cv.grid_snap && !cv.modifiers.alt;
                let positions: Vec<(EntityId, IVec2)> = starts
                    .iter()
                    .map(|(id, start)| {
                        let (size, pivot, allow_oob) = level
                            .entity(*id)
                            .map(|e| {
                                let def = cx.project().defs.entity(e.def_id);
                                let oob = def.is_some_and(|d| d.allow_out_of_bounds);
                                let piv = def.map_or(glam::Vec2::splat(0.5), |d| d.pivot);
                                (e.size_px, piv, oob)
                            })
                            .unwrap_or((UVec2::splat(1), glam::Vec2::splat(0.5), false));
                        (
                            *id,
                            clamp_position_for_def(
                                snap_move_with_pivot(*start + delta, size, pivot, *grid, snap),
                                size,
                                level.size_px,
                                allow_oob,
                            ),
                        )
                    })
                    .collect();
                cx.exec(SetEntityPositionsCommand::with_stroke(
                    level_id,
                    positions,
                    drag.stroke_id,
                ));
            }
            DragKind::Rotate {
                id,
                pivot_px,
                start_angle_rad,
                start_rotation_deg,
                flip_x,
                flip_y,
            } => {
                let cur_angle = (local.y as f32 - pivot_px.y).atan2(local.x as f32 - pivot_px.x);
                let delta_deg = (cur_angle - *start_angle_rad).to_degrees();
                let mut next_deg = *start_rotation_deg + delta_deg;
                if cv.modifiers.shift {
                    next_deg = (next_deg / 15.0).round() * 15.0;
                }
                let next_deg = crate::transform::normalize_rotation(next_deg);
                cx.exec(crate::transform::SetEntityTransformCommand::with_stroke(
                    level_id,
                    vec![crate::transform::EntityTransformUpdate {
                        entity_id: *id,
                        flip_x: *flip_x,
                        flip_y: *flip_y,
                        rotation: next_deg,
                    }],
                    drag.stroke_id,
                ));
            }
            DragKind::MovePoint {
                entity_id,
                field_name,
                array_index,
                start_cell,
            } => {
                let next_cell =
                    snap_point_for_entity(cx.project(), level, *entity_id, field_name, local, true);
                if next_cell != *start_cell {
                    if let Some(ent) = level.entity(*entity_id) {
                        let next_val = match *array_index {
                            None => mv_core::fields::FieldValue::Point(next_cell),
                            Some(idx) => {
                                let mut items = match ent.fields.get(field_name) {
                                    Some(mv_core::fields::FieldValue::Array(v)) => v.clone(),
                                    _ => Vec::new(),
                                };
                                if idx < items.len() {
                                    items[idx] = mv_core::fields::FieldValue::Point(next_cell);
                                }
                                mv_core::fields::FieldValue::Array(items)
                            }
                        };
                        cx.exec(
                            crate::field_instance_commands::SetEntityFieldValuesCommand::with_stroke(
                                level_id,
                                vec![crate::field_instance_commands::EntityFieldUpdate {
                                    entity_id: *entity_id,
                                    field_name: field_name.clone(),
                                    value: next_val,
                                }],
                                drag.stroke_id,
                            ),
                        );
                    }
                }
            }
            DragKind::Resize {
                id,
                handle,
                start_pos,
                start_size,
                keep_aspect,
                allow_out_of_bounds,
                grid,
            } => {
                let snap = cv.grid_snap && !cv.modifiers.alt;
                let (new_pos, new_size) = compute_resized_rect(
                    *start_pos,
                    *start_size,
                    *handle,
                    delta,
                    *grid,
                    snap,
                    *keep_aspect && !cv.modifiers.shift,
                    *allow_out_of_bounds,
                    level.size_px,
                );
                cx.exec(SetEntityBoundsCommand::with_stroke(
                    level_id,
                    vec![(*id, new_pos, new_size)],
                    drag.stroke_id,
                ));
            }
        }
    }
}

impl CanvasTool for EntityCanvasTool {
    fn name(&self) -> &str {
        "Entities"
    }

    fn on_input(&mut self, cv: &mut CanvasCtx, cx: &mut EditorCtx) {
        self.handle_shortcuts(cv, cx);

        if let Some(pick) = cx.pick_mode().cloned() {
            // Auto-clear pick mode if the source entity no longer exists.
            // `EntityRef` stays alive across level/depth switches; `Point` stays scoped to its level.
            let (pick_lvl, pick_ent, is_entity_ref) = match &pick {
                mv_ui_api::session::CanvasPickMode::Point {
                    level_id,
                    entity_id,
                    ..
                } => (*level_id, *entity_id, false),
                mv_ui_api::session::CanvasPickMode::EntityRef {
                    level_id,
                    entity_id,
                    ..
                } => (*level_id, *entity_id, true),
            };
            let entity_exists = cx
                .project()
                .level(pick_lvl)
                .and_then(|l| l.entity(pick_ent))
                .is_some();
            if !entity_exists {
                cx.emit(EditorEvent::SetCanvasPickMode(None));
                cx.status("Source entity no longer exists");
                return;
            }
            if !is_entity_ref && pick_lvl != cv.active_level_id {
                cx.emit(EditorEvent::SetCanvasPickMode(None));
                return;
            }

            if cv.response.ctx.input(|i| i.key_pressed(Key::Escape)) {
                cx.emit(EditorEvent::SetCanvasPickMode(None));
                cx.status("Cancelled pick mode");
                return;
            }

            let is_add_mode = matches!(
                pick,
                mv_ui_api::session::CanvasPickMode::Point { append: true, .. }
            );
            if is_add_mode {
                if let mv_ui_api::session::CanvasPickMode::Point {
                    level_id,
                    entity_id,
                    ref field_name,
                    ..
                } = pick
                {
                    if cv.response.clicked_by(PointerButton::Secondary) {
                        let hit = cx
                            .project()
                            .level(level_id)
                            .and_then(|lvl| local_pos(cv, lvl))
                            .and_then(|local| {
                                hit_point_field_at(
                                    cx.project(),
                                    cx.project().level(level_id)?,
                                    entity_id,
                                    field_name,
                                    local,
                                )
                            });
                        if let Some(arr_idx) = hit {
                            remove_point_field_at(cx, level_id, entity_id, field_name, arr_idx);
                            cx.status("Removed point (still in add mode)");
                        } else {
                            cx.emit(EditorEvent::SetCanvasPickMode(None));
                            cx.status("Exited point add mode");
                        }
                        return;
                    }
                    if cv.response.clicked_by(PointerButton::Primary) {
                        handle_pick_click(cv, cx, &pick);
                    }
                }
                // GUARD: suppress all entity interaction while in Point add mode.
                return;
            }

            if cv.response.clicked_by(PointerButton::Primary) && handle_pick_click(cv, cx, &pick) {
                return;
            }
        }

        // Alt+Click: Eyedropper / pick entity definition under pointer
        if cv.modifiers.alt && !cv.modifiers.command && !cv.modifiers.shift {
            cv.response.ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
            if cv.response.clicked_by(PointerButton::Primary) {
                if let Some(level) = cx.project().level(cv.active_level_id) {
                    if let Some(local) = local_pos(cv, level) {
                        if let Some(id) =
                            pick_entity_at_with_defs(cx.project(), level, local, cv.viewport.zoom)
                        {
                            if let Some(entity) = level.entity(id) {
                                let def_id = entity.def_id;
                                let name = cx
                                    .project()
                                    .defs
                                    .entity(def_id)
                                    .map(|d| d.name.clone())
                                    .unwrap_or_default();
                                cx.emit(EditorEvent::SetActiveTool(format!("Place #{}", def_id.0)));
                                cx.status(format!("Picked entity '{name}'"));
                            }
                        }
                    }
                }
            }
            return;
        }

        // Right click on a point marker of the selected entity removes that point (outside add mode).
        if cv.response.clicked_by(PointerButton::Secondary) {
            if let Some(level) = cx.project().level(cv.active_level_id) {
                if let Some(local) = local_pos(cv, level) {
                    let cur_selected = selected_in_level(cx.selection(), level);
                    if cur_selected.len() == 1 {
                        if let Some((field_name, arr_idx, _)) =
                            hit_any_entity_point_at(cx.project(), level, cur_selected[0], local)
                        {
                            remove_point_field_at(
                                cx,
                                cv.active_level_id,
                                cur_selected[0],
                                &field_name,
                                arr_idx,
                            );
                            cx.status(format!("Removed point from '{field_name}'"));
                            return;
                        }
                    }
                }
            }
        }

        // Right click / right drag: erase entity under pointer
        if cv.response.clicked_by(PointerButton::Secondary)
            || cv.response.dragged_by(PointerButton::Secondary)
        {
            self.erase_at(cv, cx);
            return;
        }

        // Hover cursor feedback for resize handles / entity body
        if self.drag.is_none() {
            if let Some(level) = cx.project().level(cv.active_level_id) {
                if let Some(local) = local_pos(cv, level) {
                    let cur_selected = selected_in_level(cx.selection(), level);
                    let mut set_cursor = false;
                    if cur_selected.len() == 1 {
                        if let Some(entity) = level.entity(cur_selected[0]) {
                            if let Some(def) = cx.project().defs.entity(entity.def_id) {
                                if let Some(handle) = hit_resize_handle(
                                    entity.pos_px,
                                    entity.size_px,
                                    local,
                                    cv.viewport.zoom,
                                    def.resizable_x,
                                    def.resizable_y,
                                ) {
                                    cv.response.ctx.set_cursor_icon(resize_cursor_icon(handle));
                                    set_cursor = true;
                                }
                            }
                        }
                    }
                    if !set_cursor
                        && pick_entity_at_with_defs(cx.project(), level, local, cv.viewport.zoom)
                            .is_some()
                    {
                        cv.response.ctx.set_cursor_icon(egui::CursorIcon::Grab);
                    }
                }
            }
        }

        if cv.response.drag_started_by(PointerButton::Primary) {
            let mut started_point_drag = false;
            if let Some(level) = cx.project().level(cv.active_level_id) {
                if let Some(local) = local_pos(cv, level) {
                    let cur_selected = selected_in_level(cx.selection(), level);
                    if cur_selected.len() == 1 {
                        if let Some((field_name, array_index, start_cell)) =
                            hit_any_entity_point_at(cx.project(), level, cur_selected[0], local)
                        {
                            self.drag = Some(DragState {
                                stroke_id: next_stroke_id(),
                                origin: local,
                                kind: DragKind::MovePoint {
                                    entity_id: cur_selected[0],
                                    field_name,
                                    array_index,
                                    start_cell,
                                },
                            });
                            started_point_drag = true;
                        }
                    }
                }
            }
            if !started_point_drag {
                self.begin_drag(cv, cx, true);
            }
        }

        if cv.response.dragged_by(PointerButton::Primary) && self.drag.is_some() {
            self.update_drag(cv, cx);
        }

        if cv.response.drag_stopped_by(PointerButton::Primary) {
            if self.drag.is_some() {
                self.just_finished_drag = true;
            }
            self.drag = None;
        }

        if cv.response.clicked_by(PointerButton::Primary) {
            if self.just_finished_drag {
                self.just_finished_drag = false;
                return;
            }
            let hit_point_owner = cx.project().level(cv.active_level_id).and_then(|level| {
                let local = local_pos(cv, level)?;
                let cur_selected = selected_in_level(cx.selection(), level);
                if cur_selected.len() == 1
                    && hit_any_entity_point_at(cx.project(), level, cur_selected[0], local)
                        .is_some()
                {
                    return Some(cur_selected[0]);
                }
                for layer in &level.layers {
                    if let mv_core::layer::LayerData::Entities(list) = &layer.data {
                        for ent in list.iter().rev() {
                            if hit_any_entity_point_at(cx.project(), level, ent.id, local).is_some()
                            {
                                return Some(ent.id);
                            }
                        }
                    }
                }
                None
            });
            if let Some(owner_id) = hit_point_owner {
                cx.emit(EditorEvent::SelectionChanged(Selection::Entities(vec![
                    owner_id,
                ])));
                return;
            }
            let hit_entity = cx
                .project()
                .level(cv.active_level_id)
                .and_then(|level| {
                    local_pos(cv, level).and_then(|local| {
                        pick_entity_at_with_defs(cx.project(), level, local, cv.viewport.zoom)
                    })
                })
                .is_some();

            if hit_entity || cv.modifiers.shift {
                self.select_at(cv, cx, cv.modifiers.shift);
            } else {
                self.place_at(cv, cx);
            }
        } else {
            self.just_finished_drag = false;
        }
    }

    fn render_overlay(
        &self,
        painter: &egui::Painter,
        cv: &CanvasCtx,
        cx: &EditorCtx,
        _clipped_level_rect: egui::Rect,
    ) {
        let Some(level) = cx.project().level(cv.active_level_id) else {
            return;
        };
        let t = mv_canvas::theme::Tokens::get(painter.ctx());

        // Interactive Pick-Mode preview (Point / EntityRef)
        if let Some(pick) = cx.pick_mode() {
            let (src_id, field_name, is_point, is_append) = match pick {
                mv_ui_api::session::CanvasPickMode::Point {
                    level_id,
                    entity_id,
                    field_name,
                    append,
                    ..
                } if *level_id == cv.active_level_id => {
                    (*entity_id, field_name.as_str(), true, *append)
                }
                mv_ui_api::session::CanvasPickMode::EntityRef {
                    level_id,
                    entity_id,
                    field_name,
                    ..
                } if *level_id == cv.active_level_id => {
                    (*entity_id, field_name.as_str(), false, false)
                }
                _ => (EntityId::new(0), "", false, false),
            };
            if let (Some(src), Some(cursor_screen)) = (level.entity(src_id), cv.pointer_pos) {
                let def = cx.project().defs.entity(src.def_id);
                let field_def = def.and_then(|d| d.field_def(field_name));
                let last_array_point = if is_append {
                    match src.fields.get(field_name) {
                        Some(mv_core::fields::FieldValue::Array(items)) => {
                            items.iter().rev().find_map(|item| match item {
                                mv_core::fields::FieldValue::Point(cell) => Some(*cell),
                                _ => None,
                            })
                        }
                        _ => None,
                    }
                } else {
                    None
                };
                let src_screen = if let Some(last_cell) = last_array_point {
                    let grid = entity_layer_of(level, src_id)
                        .map(|lid| grid_size(cx.project(), level, lid))
                        .unwrap_or_else(|| IVec2::splat(16));
                    let center_px = mv_core::fields::cell_to_px_center(last_cell, grid);
                    let world_px = level.world_pos.as_vec2() + center_px;
                    let origin_s = cv.viewport.world_to_screen(IVec2::ZERO);
                    egui::pos2(
                        origin_s.x + world_px.x * cv.viewport.zoom,
                        origin_s.y + world_px.y * cv.viewport.zoom,
                    )
                } else {
                    let use_pivot = is_point
                        || field_def.is_some_and(|f| {
                            f.editor_display_mode
                                == mv_core::fields::EditorDisplayMode::RefLinkBetweenPivots
                        });
                    let piv = if use_pivot {
                        def.map(|d| d.pivot).unwrap_or(glam::Vec2::splat(0.5))
                    } else {
                        glam::Vec2::splat(0.5)
                    };
                    let src_world = level.world_pos
                        + src.pos_px
                        + IVec2::new(
                            (src.size_px.x as f32 * piv.x) as i32,
                            (src.size_px.y as f32 * piv.y) as i32,
                        );
                    cv.viewport.world_to_screen(src_world)
                };
                let link_style = if is_point {
                    mv_core::fields::EditorLinkStyle::DashedLine
                } else {
                    field_def.map_or(mv_core::fields::EditorLinkStyle::StraightArrow, |f| {
                        f.editor_link_style
                    })
                };
                let metrics = crate::overlays::LinkMetrics::for_zoom(cv.viewport.zoom);
                let link_color = field_def
                    .and_then(|f| f.editor_display_color)
                    .map(|[r, g, b, a]| egui::Color32::from_rgba_unmultiplied(r, g, b, a))
                    .unwrap_or(t.accent_ink);
                let target_screen = if is_point {
                    if let Some(local) = local_pos(cv, level) {
                        let cell = snap_point_for_entity(
                            cx.project(),
                            level,
                            src_id,
                            field_name,
                            local,
                            true,
                        );
                        let grid = entity_layer_of(level, src_id)
                            .map(|lid| grid_size(cx.project(), level, lid))
                            .unwrap_or_else(|| IVec2::splat(16));
                        let center_px = mv_core::fields::cell_to_px_center(cell, grid);
                        let world_px = level.world_pos.as_vec2() + center_px;
                        let origin_s = cv.viewport.world_to_screen(IVec2::ZERO);
                        egui::pos2(
                            origin_s.x + world_px.x * cv.viewport.zoom,
                            origin_s.y + world_px.y * cv.viewport.zoom,
                        )
                    } else {
                        cursor_screen
                    }
                } else {
                    cursor_screen
                };
                crate::overlays::paint_link_line_scaled(
                    painter,
                    src_screen,
                    target_screen,
                    link_style,
                    egui::Stroke::new(metrics.line_width, link_color),
                    metrics.head_len,
                );
                if is_point {
                    crate::overlays::paint_diamond_marker(
                        painter,
                        target_screen,
                        metrics.diamond_size,
                        link_color,
                    );
                }
            } else if let (
                mv_ui_api::session::CanvasPickMode::EntityRef {
                    level_id: src_lvl_id,
                    entity_id: src_ent_id,
                    field_name,
                    ..
                },
                Some(cursor_screen),
            ) = (pick, cv.pointer_pos)
            {
                if *src_lvl_id != cv.active_level_id {
                    if let Some(src_lvl) = cx.project().level(*src_lvl_id) {
                        let metrics = crate::overlays::LinkMetrics::for_zoom(cv.viewport.zoom);
                        let link_color = src_lvl
                            .entity(*src_ent_id)
                            .and_then(|e| cx.project().defs.entity(e.def_id))
                            .and_then(|d| d.field_def(field_name))
                            .and_then(|f| f.editor_display_color)
                            .map(|[r, g, b, a]| egui::Color32::from_rgba_unmultiplied(r, g, b, a))
                            .unwrap_or(t.accent_ink);
                        let from = cursor_screen + egui::vec2(-32.0, -24.0);
                        crate::overlays::paint_link_line_scaled(
                            painter,
                            from,
                            cursor_screen,
                            mv_core::fields::EditorLinkStyle::DashedLine,
                            egui::Stroke::new(metrics.line_width, link_color),
                            metrics.head_len * 0.7,
                        );
                        painter.text(
                            from + egui::vec2(0.0, -4.0),
                            egui::Align2::LEFT_BOTTOM,
                            format!("from {} #{}", src_lvl.name, src_ent_id.0),
                            egui::FontId::proportional(10.5),
                            link_color,
                        );
                    }
                }
            }
            return;
        }

        // Show live rotation badge while dragging a corner rotation handle
        if let Some(DragState {
            kind: DragKind::Rotate { id, .. },
            ..
        }) = &self.drag
        {
            if let Some(entity) = level.entity(*id) {
                let min_world = level.world_pos + entity.pos_px;
                let max_world = min_world + entity.size_px.as_ivec2();
                let rect = egui::Rect::from_two_pos(
                    cv.viewport.world_to_screen(min_world),
                    cv.viewport.world_to_screen(max_world),
                );
                let label = format!("{:.0}\u{00b0}", entity.rotation);
                painter.text(
                    rect.center_bottom() + egui::vec2(0.0, 10.0),
                    egui::Align2::CENTER_TOP,
                    label,
                    egui::FontId::monospace(11.0),
                    t.accent_ink,
                );
            }
            return;
        }

        // Draw corner rotation handles when hovering near a corner of a single selected entity
        if self.drag.is_none() {
            let cur_selected = selected_in_level(cx.selection(), level);
            if cur_selected.len() == 1 {
                if let Some(entity) = level.entity(cur_selected[0]) {
                    if let Some(def) = cx.project().defs.entity(entity.def_id) {
                        if def.allow_rotation {
                            let handles = rotate_handle_positions_px(entity, def, cv.viewport.zoom);
                            let hovered = local_pos(cv, level).is_some_and(|local| {
                                hit_rotate_handle(entity, def, local, cv.viewport.zoom)
                            });
                            if hovered {
                                cv.response.ctx.set_cursor_icon(egui::CursorIcon::Grab);
                            }
                            let origin_s = cv.viewport.world_to_screen(level.world_pos);
                            for h in handles {
                                let p = egui::pos2(
                                    origin_s.x + h.x * cv.viewport.zoom,
                                    origin_s.y + h.y * cv.viewport.zoom,
                                );
                                painter.circle_filled(p, 4.0, t.panel);
                                painter.circle_stroke(
                                    p,
                                    4.0,
                                    egui::Stroke::new(
                                        1.5,
                                        if hovered { t.accent } else { t.accent_ink },
                                    ),
                                );
                            }
                        }
                    }
                }
            }
        }

        // Show live dimensions badge while dragging a resize handle
        if let Some(DragState {
            kind: DragKind::Resize { id, .. },
            ..
        }) = &self.drag
        {
            if let Some(entity) = level.entity(*id) {
                let min_world = level.world_pos + entity.pos_px;
                let max_world = min_world + entity.size_px.as_ivec2();
                let rect = egui::Rect::from_two_pos(
                    cv.viewport.world_to_screen(min_world),
                    cv.viewport.world_to_screen(max_world),
                );
                let label = format!("{} x {} px", entity.size_px.x, entity.size_px.y);
                painter.text(
                    rect.center_bottom() + egui::vec2(0.0, 6.0),
                    egui::Align2::CENTER_TOP,
                    label,
                    egui::FontId::monospace(11.0),
                    t.accent_ink,
                );
            }
            return;
        }

        if self.drag.is_some()
            || cv.modifiers.alt
            || cv.modifiers.shift
            || cv.response.ctx.input(|i| i.pointer.secondary_down())
        {
            return;
        }

        let tool_name = cx.active_tool_name();
        let Some(local) = local_pos(cv, level) else {
            return;
        };
        if pick_entity_at_with_defs(cx.project(), level, local, cv.viewport.zoom).is_some() {
            return;
        }
        // Hide placement preview when hovering rotation dots, resize handles, or point markers.
        let cur_selected = selected_in_level(cx.selection(), level);
        if cur_selected.len() == 1 {
            if let Some(entity) = level.entity(cur_selected[0]) {
                if let Some(def) = cx.project().defs.entity(entity.def_id) {
                    if def.allow_rotation
                        && hit_rotate_handle(entity, def, local, cv.viewport.zoom)
                    {
                        return;
                    }
                    if entity.rotation.abs() <= 0.01
                        && hit_resize_handle(
                            entity.pos_px,
                            entity.size_px,
                            local,
                            cv.viewport.zoom,
                            def.resizable_x,
                            def.resizable_y,
                        )
                        .is_some()
                    {
                        return;
                    }
                }
                if hit_any_entity_point_at(cx.project(), level, entity.id, local).is_some() {
                    return;
                }
            }
        }
        for layer in &level.layers {
            if let mv_core::layer::LayerData::Entities(list) = &layer.data {
                if list
                    .iter()
                    .any(|ent| hit_any_entity_point_at(cx.project(), level, ent.id, local).is_some())
                {
                    return;
                }
            }
        }
        let Some(layer_def_id) = active_entities_layer(cx, cv, level) else {
            return;
        };
        let Some(def_id) = placement_def_id(cx, tool_name) else {
            return;
        };
        let Some(def) = cx.project().defs.entity(def_id) else {
            return;
        };

        let grid = grid_size(cx.project(), level, layer_def_id);
        let snap = cv.grid_snap && !cv.modifiers.alt;
        let raw_pos = position_from_pointer_with_pivot(local, def.size_px, def.pivot, grid, snap);
        let pos =
            clamp_position_for_def(raw_pos, def.size_px, level.size_px, def.allow_out_of_bounds);

        let world_min = level.world_pos + pos;
        let world_max = world_min + def.size_px.as_ivec2();
        let screen_rect = egui::Rect::from_two_pos(
            cv.viewport.world_to_screen(world_min),
            cv.viewport.world_to_screen(world_max),
        );

        let can_place = cx
            .project()
            .level_and_world(cv.active_level_id)
            .is_none_or(|(w, _)| {
                can_place_with_limits(cx.project(), def_id, w.id, cv.active_level_id, layer_def_id)
            });

        let preview_fields = crate::field_defs::default_field_values(def, &cx.project().defs.enums);
        let rgba = def.smart_color(&preview_fields, &cx.project().defs.enums);
        let base_color = egui::Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3]);
        let border_override = if !can_place {
            Some(t.bad)
        } else {
            Some(t.accent_ink.gamma_multiply(0.85))
        };

        render_entity_visual(
            painter,
            &t,
            cx.project(),
            cx.assets(),
            Some(def),
            &preview_fields,
            screen_rect,
            base_color,
            cv.viewport.zoom,
            0.6,
            true,
            false,
            border_override,
        );
    }
}
