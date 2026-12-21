//! Pick-mode and resize-rect helpers for `EntityCanvasTool`.

use glam::{IVec2, UVec2};
use mv_core::defs::EntityDef;
use mv_core::fields::FieldValue;
use mv_core::id::{EntityDefId, LayerDefId};
use mv_core::layer::{LayerData, LayerKind};
use mv_core::level::Level;
use mv_ui_api::canvas::CanvasCtx;
use mv_ui_api::context::EditorCtx;
use mv_ui_api::events::EditorEvent;
use mv_ui_api::session::CanvasPickMode;

use crate::field_instance_commands::{EntityFieldUpdate, SetEntityFieldValuesCommand};
use crate::geometry::{
    clamp_position_for_def, entity_layer_of, grid_size, local_pos, pick_entity_at_with_defs,
    snap_size, snap_to_grid, ResizeHandle,
};
use crate::helpers::filter_entity_choices;

pub(crate) fn snap_point_for_entity(
    project: &mv_core::project::Project,
    level: &Level,
    entity_id: mv_core::id::EntityId,
    field_name: &str,
    local: IVec2,
    _grid_snap: bool,
) -> IVec2 {
    let grid = entity_layer_of(level, entity_id)
        .map(|lid| grid_size(project, level, lid))
        .unwrap_or_else(|| IVec2::splat(16));
    let mut cell = mv_core::fields::px_to_cell(local, grid);
    let allow_oob = level
        .entity(entity_id)
        .and_then(|ent| project.defs.entity(ent.def_id))
        .and_then(|d| d.field_def(field_name))
        .is_some_and(|f| f.allow_out_of_bounds);
    if !allow_oob {
        let max_cx = ((level.size_px.x as i32) / grid.x.max(1))
            .saturating_sub(1)
            .max(0);
        let max_cy = ((level.size_px.y as i32) / grid.y.max(1))
            .saturating_sub(1)
            .max(0);
        cell = IVec2::new(cell.x.clamp(0, max_cx), cell.y.clamp(0, max_cy));
    }
    cell
}

/// Returns `Some(None)` if `local` hits a single `Point` cell, or `Some(Some(idx))` if it hits an `Array<Point>` cell.
pub(crate) fn hit_point_field_at(
    project: &mv_core::project::Project,
    level: &Level,
    entity_id: mv_core::id::EntityId,
    field_name: &str,
    local: IVec2,
) -> Option<Option<usize>> {
    let grid = entity_layer_of(level, entity_id)
        .map(|lid| grid_size(project, level, lid))
        .unwrap_or_else(|| IVec2::splat(16));
    let clicked_cell = mv_core::fields::px_to_cell(local, grid);
    let ent = level.entity(entity_id)?;
    match ent.fields.get(field_name)? {
        FieldValue::Point(pt) if *pt == clicked_cell => Some(None),
        FieldValue::Array(items) => items
            .iter()
            .position(|item| matches!(item, FieldValue::Point(pt) if *pt == clicked_cell))
            .map(Some),
        _ => None,
    }
}

/// Finds the first point marker (single or array) of `entity_id` located at `local`'s grid cell.
pub(crate) fn hit_any_entity_point_at(
    project: &mv_core::project::Project,
    level: &Level,
    entity_id: mv_core::id::EntityId,
    local: IVec2,
) -> Option<(String, Option<usize>, IVec2)> {
    let ent = level.entity(entity_id)?;
    let def = project.defs.entity(ent.def_id)?;
    let grid = entity_layer_of(level, entity_id)
        .map(|lid| grid_size(project, level, lid))
        .unwrap_or_else(|| IVec2::splat(16));
    let clicked_cell = mv_core::fields::px_to_cell(local, grid);
    for field in &def.fields {
        if *field.base_type() != mv_core::fields::FieldType::Point {
            continue;
        }
        if let Some(hit_idx) = hit_point_field_at(project, level, entity_id, &field.name, local) {
            return Some((field.name.clone(), hit_idx, clicked_cell));
        }
    }
    None
}

/// Removes a single point (setting it to `FieldValue::Null`) or removes an array point by index.
pub(crate) fn remove_point_field_at(
    cx: &mut EditorCtx,
    level_id: mv_core::id::LevelId,
    entity_id: mv_core::id::EntityId,
    field_name: &str,
    array_index: Option<usize>,
) -> bool {
    let Some(level) = cx.project().level(level_id) else {
        return false;
    };
    let Some(ent) = level.entity(entity_id) else {
        return false;
    };
    let next_val = match array_index {
        None => FieldValue::Null,
        Some(idx) => {
            let mut items = match ent.fields.get(field_name) {
                Some(FieldValue::Array(v)) => v.clone(),
                _ => return false,
            };
            if idx >= items.len() {
                return false;
            }
            items.remove(idx);
            FieldValue::Array(items)
        }
    };
    cx.exec(SetEntityFieldValuesCommand::new(
        level_id,
        vec![EntityFieldUpdate {
            entity_id,
            field_name: field_name.to_string(),
            value: next_val,
        }],
    ));
    true
}

pub(crate) fn handle_pick_click(
    cv: &mut CanvasCtx,
    cx: &mut EditorCtx,
    pick: &CanvasPickMode,
) -> bool {
    let level_id = cv.active_level_id;
    let Some(level) = cx.project().level(level_id) else {
        return false;
    };
    let Some(local) = local_pos(cv, level) else {
        return false;
    };

    match pick {
        CanvasPickMode::Point {
            level_id: target_lvl,
            entity_id,
            field_name,
            array_index,
            append,
        } if *target_lvl == level_id => {
            let snap = cv.grid_snap && !cv.modifiers.shift && !cv.modifiers.alt;
            let cell =
                snap_point_for_entity(cx.project(), level, *entity_id, field_name, local, snap);
            if let Some(ent) = level.entity(*entity_id) {
                let next_val = if *append {
                    let mut items = match ent.fields.get(field_name) {
                        Some(FieldValue::Array(v)) => v.clone(),
                        _ => Vec::new(),
                    };
                    items.push(FieldValue::Point(cell));
                    FieldValue::Array(items)
                } else {
                    match array_index {
                        None => FieldValue::Point(cell),
                        Some(idx) => {
                            let mut items = match ent.fields.get(field_name) {
                                Some(FieldValue::Array(v)) => v.clone(),
                                _ => Vec::new(),
                            };
                            if *idx < items.len() {
                                items[*idx] = FieldValue::Point(cell);
                            } else {
                                items.push(FieldValue::Point(cell));
                            }
                            FieldValue::Array(items)
                        }
                    }
                };
                cx.exec(SetEntityFieldValuesCommand::new(
                    level_id,
                    vec![EntityFieldUpdate {
                        entity_id: *entity_id,
                        field_name: field_name.clone(),
                        value: next_val,
                    }],
                ));
                if !*append {
                    cx.emit(EditorEvent::SetCanvasPickMode(None));
                    cx.status(format!("Picked point {},{}", cell.x, cell.y));
                } else {
                    cx.status(format!(
                        "Added point {},{} (RMB on point removes, RMB elsewhere or Esc exits)",
                        cell.x, cell.y
                    ));
                }
                return true;
            }
        }
        CanvasPickMode::EntityRef {
            level_id: source_lvl,
            entity_id,
            field_name,
            array_index,
        } => {
            let Some(source_level) = cx.project().level(*source_lvl) else {
                cx.emit(EditorEvent::SetCanvasPickMode(None));
                cx.status("Source entity no longer exists");
                return true;
            };
            let Some(ent) = source_level.entity(*entity_id) else {
                cx.emit(EditorEvent::SetCanvasPickMode(None));
                cx.status("Source entity no longer exists");
                return true;
            };
            if let Some(hit_id) =
                pick_entity_at_with_defs(cx.project(), level, local, cv.viewport.zoom)
            {
                let allowed = cx
                    .project()
                    .defs
                    .entity(ent.def_id)
                    .and_then(|d| d.field_def(field_name))
                    .is_none_or(|f| {
                        filter_entity_choices(cx.project(), ent.def_id, f)
                            .iter()
                            .any(|c| c.id == hit_id)
                    });
                if !allowed {
                    cx.status("Entity is not allowed by AllowedRefs filter");
                    return true;
                }
                let next_val = match array_index {
                    None => FieldValue::EntityRef(Some(hit_id)),
                    Some(idx) => {
                        let mut items = match ent.fields.get(field_name) {
                            Some(FieldValue::Array(v)) => v.clone(),
                            _ => Vec::new(),
                        };
                        if *idx < items.len() {
                            items[*idx] = FieldValue::EntityRef(Some(hit_id));
                        } else {
                            items.push(FieldValue::EntityRef(Some(hit_id)));
                        }
                        FieldValue::Array(items)
                    }
                };
                let target_level_name = level.name.clone();
                cx.exec(SetEntityFieldValuesCommand::new(
                    *source_lvl,
                    vec![EntityFieldUpdate {
                        entity_id: *entity_id,
                        field_name: field_name.clone(),
                        value: next_val,
                    }],
                ));
                cx.emit(EditorEvent::SetCanvasPickMode(None));
                cx.status(format!("Linked Entity #{} ({target_level_name})", hit_id.0));
                return true;
            }
        }
        _ => {}
    }
    false
}

#[allow(clippy::too_many_arguments)]
pub fn compute_resized_rect(
    start_pos: IVec2,
    start_size: UVec2,
    handle: ResizeHandle,
    delta: IVec2,
    grid: IVec2,
    grid_snap: bool,
    keep_aspect: bool,
    allow_oob: bool,
    level_size: UVec2,
) -> (IVec2, UVec2) {
    let eff_grid = if grid_snap {
        grid.max(IVec2::ONE)
    } else {
        IVec2::ONE
    };
    let min_x = eff_grid.x;
    let min_y = eff_grid.y;
    let mut left = start_pos.x;
    let mut top = start_pos.y;
    let mut right = start_pos.x + start_size.x as i32;
    let mut bottom = start_pos.y + start_size.y as i32;

    match handle {
        ResizeHandle::East | ResizeHandle::NorthEast | ResizeHandle::SouthEast => {
            let raw_w = start_size.x as i32 + delta.x;
            let snapped_w = if grid_snap {
                snap_size(IVec2::new(raw_w, 1), eff_grid).x
            } else {
                raw_w.max(min_x)
            };
            right = left + snapped_w;
            if !allow_oob {
                right = right.min(level_size.x as i32).max(left + min_x);
            }
        }
        ResizeHandle::West | ResizeHandle::NorthWest | ResizeHandle::SouthWest => {
            let max_left = right - min_x;
            let raw_left = start_pos.x + delta.x;
            left = if grid_snap {
                snap_to_grid(IVec2::new(raw_left, 0), eff_grid).x
            } else {
                raw_left
            }
            .min(max_left);
            if !allow_oob {
                left = left.max(0).min(max_left);
            }
        }
        _ => {}
    }
    match handle {
        ResizeHandle::South | ResizeHandle::SouthEast | ResizeHandle::SouthWest => {
            let raw_h = start_size.y as i32 + delta.y;
            let snapped_h = if grid_snap {
                snap_size(IVec2::new(1, raw_h), eff_grid).y
            } else {
                raw_h.max(min_y)
            };
            bottom = top + snapped_h;
            if !allow_oob {
                bottom = bottom.min(level_size.y as i32).max(top + min_y);
            }
        }
        ResizeHandle::North | ResizeHandle::NorthEast | ResizeHandle::NorthWest => {
            let max_top = bottom - min_y;
            let raw_top = start_pos.y + delta.y;
            top = if grid_snap {
                snap_to_grid(IVec2::new(0, raw_top), eff_grid).y
            } else {
                raw_top
            }
            .min(max_top);
            if !allow_oob {
                top = top.max(0).min(max_top);
            }
        }
        _ => {}
    }

    let mut w = (right - left).max(min_x) as u32;
    let mut h = (bottom - top).max(min_y) as u32;
    if keep_aspect && start_size.y > 0 && start_size.x > 0 {
        let ratio = start_size.x as f32 / start_size.y as f32;
        match handle {
            ResizeHandle::North | ResizeHandle::South => {
                w = ((h as f32 * ratio).round() as u32).max(min_x as u32);
                if !allow_oob {
                    let max_w = (level_size.x as i32 - left).max(min_x) as u32;
                    w = w.min(max_w);
                    h = ((w as f32 / ratio).round() as u32).max(min_y as u32);
                }
                if handle == ResizeHandle::North {
                    top = bottom - h as i32;
                }
            }
            _ => {
                h = ((w as f32 / ratio).round() as u32).max(min_y as u32);
                if !allow_oob {
                    let max_h =
                        if matches!(handle, ResizeHandle::NorthEast | ResizeHandle::NorthWest) {
                            bottom.max(min_y) as u32
                        } else {
                            (level_size.y as i32 - top).max(min_y) as u32
                        };
                    if h > max_h {
                        h = max_h;
                        w = ((h as f32 * ratio).round() as u32).max(min_x as u32);
                    }
                }
                if matches!(handle, ResizeHandle::NorthEast | ResizeHandle::NorthWest) {
                    top = bottom - h as i32;
                }
                if matches!(
                    handle,
                    ResizeHandle::West | ResizeHandle::NorthWest | ResizeHandle::SouthWest
                ) {
                    left = right - w as i32;
                }
            }
        }
    }
    let pos = clamp_position_for_def(
        IVec2::new(left, top),
        UVec2::new(w, h),
        level_size,
        allow_oob,
    );
    (pos, UVec2::new(w, h))
}

/// Returns the active Entities layer, falling back to the first Entities layer
/// in the level so tools also work from headless tests and direct calls.
pub fn active_entities_layer(cx: &EditorCtx, cv: &CanvasCtx, level: &Level) -> Option<LayerDefId> {
    if let Some(id) = cv.active_layer_id {
        if cx
            .project()
            .defs
            .layer(id)
            .is_some_and(|def| def.kind == LayerKind::Entities)
        {
            return Some(id);
        }
    }
    level
        .layers
        .iter()
        .find(|layer| matches!(layer.data, LayerData::Entities(_)))
        .map(|layer| layer.def_id)
}

/// Entity definition used for placement.
///
/// `Place #<uid>` (emitted by the Entities panel) wins, then `cx.active_entity_def()`,
/// then the definition of the selected instance, then the first project entity
/// definition allowed by the active layer's tag filters.
pub fn placement_def_id(cx: &EditorCtx, tool_name: &str) -> Option<EntityDefId> {
    if let Some(raw) = tool_name.strip_prefix("Place #") {
        if let Ok(uid) = raw.trim().parse::<u64>() {
            let id = EntityDefId::new(uid);
            if cx.project().defs.entity(id).is_some() {
                return Some(id);
            }
        }
    }
    if let Some(id) = cx.active_entity_def() {
        if cx.project().defs.entity(id).is_some() {
            return Some(id);
        }
    }
    if let Some(level) = cx.active_level().and_then(|id| cx.project().level(id)) {
        for entity_id in cx.selection().entities().unwrap_or_default() {
            if let Some(entity) = level.entity(*entity_id) {
                return Some(entity.def_id);
            }
        }
    }
    let active_layer_def = cx.active_layer().and_then(|id| cx.project().defs.layer(id));
    cx.project()
        .defs
        .entities
        .iter()
        .find(|def: &&EntityDef| {
            let Some(layer) = active_layer_def else {
                return true;
            };
            let req_ok = layer.required_tags.is_empty()
                || def.tags.iter().any(|t| layer.required_tags.contains(t));
            let exc_ok = !def.tags.iter().any(|t| layer.excluded_tags.contains(t));
            req_ok && exc_ok
        })
        .or_else(|| cx.project().defs.entities.first())
        .map(|def: &EntityDef| def.id)
}
