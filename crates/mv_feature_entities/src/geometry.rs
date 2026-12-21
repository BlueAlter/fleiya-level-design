//! Pure geometry and selection helpers shared by the entity tools.
//!
//! These functions do not contain egui widgets; they only translate between
//! world/level coordinates, snap to the layer grid and query entity instances.

use glam::{IVec2, UVec2};
use mv_core::defs::LayerDef;
use mv_core::id::{EntityId, LayerDefId};
use mv_core::layer::LayerData;
use mv_core::level::Level;
use mv_core::project::Project;
use mv_ui_api::canvas::CanvasCtx;
use mv_ui_api::selection::Selection;

/// Grid size in pixels for a layer definition.
pub fn grid_size(project: &Project, _level: &Level, layer_def_id: LayerDefId) -> IVec2 {
    project
        .defs
        .layer(layer_def_id)
        .map(|def: &LayerDef| IVec2::new(def.grid_size.x as i32, def.grid_size.y as i32))
        .unwrap_or_else(|| IVec2::splat(16))
}

/// Level-local pointer position, if the pointer is over the canvas.
pub fn local_pos(cv: &CanvasCtx, level: &Level) -> Option<IVec2> {
    cv.world_pos.map(|world| world - level.world_pos)
}

/// Snaps a level-local point to the grid.
pub fn snap_to_grid(point: IVec2, grid: IVec2) -> IVec2 {
    let grid = grid.max(IVec2::ONE);
    IVec2::new(
        (point.x as f32 / grid.x as f32).round() as i32 * grid.x,
        (point.y as f32 / grid.y as f32).round() as i32 * grid.y,
    )
}

pub(crate) fn snap_size(size: IVec2, grid: IVec2) -> IVec2 {
    let grid = grid.max(IVec2::ONE);
    IVec2::new(
        (size.x as f32 / grid.x as f32).round().max(1.0) as i32 * grid.x,
        (size.y as f32 / grid.y as f32).round().max(1.0) as i32 * grid.y,
    )
}

/// Clamps a top-left position so the entity stays inside the level unless `allow_out_of_bounds`.
pub fn clamp_position(position: IVec2, size: UVec2, level_size: UVec2) -> IVec2 {
    let max_x = level_size.x.saturating_sub(size.x) as i32;
    let max_y = level_size.y.saturating_sub(size.y) as i32;
    IVec2::new(position.x.clamp(0, max_x), position.y.clamp(0, max_y))
}

/// Clamps `position` only when `allow_out_of_bounds` is `false`.
pub fn clamp_position_for_def(
    position: IVec2,
    size: UVec2,
    level_size: UVec2,
    allow_out_of_bounds: bool,
) -> IVec2 {
    if allow_out_of_bounds {
        position
    } else {
        clamp_position(position, size, level_size)
    }
}

/// Topmost visible entity under a level-local point.
pub fn pick_entity_at(level: &Level, point: IVec2) -> Option<EntityId> {
    for layer in level.layers.iter().rev() {
        if !layer.visible {
            continue;
        }
        if let LayerData::Entities(entities) = &layer.data {
            for entity in entities.iter().rev() {
                let min = entity.pos_px;
                let max = min + entity.size_px.as_ivec2();
                if point.x >= min.x && point.y >= min.y && point.x < max.x && point.y < max.y {
                    return Some(entity.id);
                }
            }
        }
    }
    None
}

/// Topmost visible entity under `point`, respecting LDtk `hollow` click-through.
pub fn pick_entity_at_with_defs(
    project: &Project,
    level: &Level,
    point: IVec2,
    zoom: f32,
) -> Option<EntityId> {
    let border_band = ((8.0 / zoom.max(0.1)).round() as i32).clamp(3, 16);
    for layer in level.layers.iter().rev() {
        if !layer.visible {
            continue;
        }
        if let LayerData::Entities(entities) = &layer.data {
            for entity in entities.iter().rev() {
                let def = project.defs.entity(entity.def_id);
                let Some(local) =
                    crate::transform::hit_test_entity_local(entity, def, point.as_vec2())
                else {
                    continue;
                };
                let is_hollow = def.is_some_and(|d| d.hollow);
                if is_hollow {
                    let near_left = local.x <= border_band as f32;
                    let near_right = entity.size_px.x as f32 - 1.0 - local.x <= border_band as f32;
                    let near_top = local.y <= border_band as f32;
                    let near_bottom = entity.size_px.y as f32 - 1.0 - local.y <= border_band as f32;
                    if !(near_left || near_right || near_top || near_bottom) {
                        continue;
                    }
                }
                return Some(entity.id);
            }
        }
    }
    None
}

/// 8-way resize handle identifiers on an entity bounding box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeHandle {
    NorthWest,
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
}

/// Computes top-left `pos_px` from a level-local pointer `local` using `pivot`.
///
/// When `grid_snap` is `true`, the entity's pivot is anchored to the cursor cell's
/// corresponding pivot `(cell + pivot) * grid` (so a `size == grid` entity lands cleanly
/// inside `cell`, while larger/smaller entities align by their pivot). When `grid_snap`
/// is `false`, the cursor sits directly on the pivot (`local - size * pivot`).
pub fn position_from_pointer_with_pivot(
    local: IVec2,
    size: UVec2,
    pivot: glam::Vec2,
    grid: IVec2,
    grid_snap: bool,
) -> IVec2 {
    let px = pivot.x.clamp(0.0, 1.0);
    let py = pivot.y.clamp(0.0, 1.0);
    if !grid_snap {
        return IVec2::new(
            (local.x as f32 - size.x as f32 * px).round() as i32,
            (local.y as f32 - size.y as f32 * py).round() as i32,
        );
    }
    let grid = grid.max(IVec2::ONE);
    let cell_x = (local.x as f32 / grid.x as f32).floor();
    let cell_y = (local.y as f32 / grid.y as f32).floor();
    let anchor_x = (cell_x + px) * grid.x as f32;
    let anchor_y = (cell_y + py) * grid.y as f32;
    IVec2::new(
        (anchor_x - size.x as f32 * px).round() as i32,
        (anchor_y - size.y as f32 * py).round() as i32,
    )
}

/// Snaps a moved entity's position using its `pivot` when `grid_snap` is enabled.
pub fn snap_move_with_pivot(
    candidate_pos: IVec2,
    size: UVec2,
    pivot: glam::Vec2,
    grid: IVec2,
    grid_snap: bool,
) -> IVec2 {
    if !grid_snap {
        return candidate_pos;
    }
    let px = pivot.x.clamp(0.0, 1.0);
    let py = pivot.y.clamp(0.0, 1.0);
    let pivot_local = IVec2::new(
        (candidate_pos.x as f32 + size.x as f32 * px).round() as i32,
        (candidate_pos.y as f32 + size.y as f32 * py).round() as i32,
    );
    let grid = grid.max(IVec2::ONE);
    let cell_x = ((pivot_local.x as f32 - px * grid.x as f32) / grid.x as f32).round();
    let cell_y = ((pivot_local.y as f32 - py * grid.y as f32) / grid.y as f32).round();
    let anchor_x = (cell_x + px) * grid.x as f32;
    let anchor_y = (cell_y + py) * grid.y as f32;
    IVec2::new(
        (anchor_x - size.x as f32 * px).round() as i32,
        (anchor_y - size.y as f32 * py).round() as i32,
    )
}

/// Returns the appropriate egui cursor icon for hovering a [`ResizeHandle`].
pub fn resize_cursor_icon(handle: ResizeHandle) -> egui::CursorIcon {
    match handle {
        ResizeHandle::NorthWest | ResizeHandle::SouthEast => egui::CursorIcon::ResizeNwSe,
        ResizeHandle::NorthEast | ResizeHandle::SouthWest => egui::CursorIcon::ResizeNeSw,
        ResizeHandle::East | ResizeHandle::West => egui::CursorIcon::ResizeHorizontal,
        ResizeHandle::North | ResizeHandle::South => egui::CursorIcon::ResizeVertical,
    }
}

/// Returns the active resize handle under `point` (in level-local px) if any,
/// filtered by `resizable_x` and `resizable_y`.
pub fn hit_resize_handle(
    pos: IVec2,
    size: UVec2,
    point: IVec2,
    zoom: f32,
    resizable_x: bool,
    resizable_y: bool,
) -> Option<ResizeHandle> {
    if !resizable_x && !resizable_y {
        return None;
    }
    let threshold = ((10.0 / zoom.max(0.1)).round() as i32).clamp(4, 20);
    let min = pos;
    let max = pos + size.as_ivec2();
    let mid = IVec2::new((min.x + max.x) / 2, (min.y + max.y) / 2);

    let candidates: [(ResizeHandle, IVec2, bool); 8] = [
        (ResizeHandle::SouthEast, max, resizable_x && resizable_y),
        (ResizeHandle::NorthWest, min, resizable_x && resizable_y),
        (
            ResizeHandle::NorthEast,
            IVec2::new(max.x, min.y),
            resizable_x && resizable_y,
        ),
        (
            ResizeHandle::SouthWest,
            IVec2::new(min.x, max.y),
            resizable_x && resizable_y,
        ),
        (ResizeHandle::East, IVec2::new(max.x, mid.y), resizable_x),
        (ResizeHandle::West, IVec2::new(min.x, mid.y), resizable_x),
        (ResizeHandle::South, IVec2::new(mid.x, max.y), resizable_y),
        (ResizeHandle::North, IVec2::new(mid.x, min.y), resizable_y),
    ];

    for (handle, anchor, enabled) in candidates {
        if enabled && (point - anchor).abs().max_element() <= threshold {
            return Some(handle);
        }
    }
    None
}

/// Entities layer containing `id`, if any.
pub(crate) fn entity_layer_of(level: &Level, id: EntityId) -> Option<LayerDefId> {
    level
        .layers
        .iter()
        .find(|layer| {
            matches!(&layer.data, LayerData::Entities(entities) if entities.iter().any(|e| e.id == id))
        })
        .map(|layer| layer.def_id)
}

/// Selected ids that actually exist in `level`.
pub fn selected_in_level(selection: &Selection, level: &Level) -> Vec<EntityId> {
    selection
        .entities()
        .map(|ids| {
            ids.iter()
                .copied()
                .filter(|id| level.entity(*id).is_some())
                .collect()
        })
        .unwrap_or_default()
}
