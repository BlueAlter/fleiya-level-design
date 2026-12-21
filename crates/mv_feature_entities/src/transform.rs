//! Entity transform helpers (flip X, flip Y, clockwise rotation around pivot)
//! and the undoable [`SetEntityTransformCommand`] (Tiled Map Editor parity).

use glam::Vec2;
use mv_core::command::{Command, DocKind};
use mv_core::entity::EntityDef;
use mv_core::error::CoreError;
use mv_core::id::{EntityId, LevelId};
use mv_core::layer::EntityInstance;
use mv_core::project::Project;

/// Normalizes an angle in degrees to `[0.0, 360.0)`.
pub fn normalize_rotation(deg: f32) -> f32 {
    if !deg.is_finite() {
        return 0.0;
    }
    let wrapped = deg.rem_euclid(360.0);
    if (wrapped - 360.0).abs() <= f32::EPSILON || wrapped.abs() <= f32::EPSILON {
        0.0
    } else {
        wrapped
    }
}

/// Toggles horizontal flip on `entity`.
pub fn flip_horizontal(entity: &mut EntityInstance) {
    entity.flip_x = !entity.flip_x;
}

/// Toggles vertical flip on `entity`.
pub fn flip_vertical(entity: &mut EntityInstance) {
    entity.flip_y = !entity.flip_y;
}

/// Rotates `entity` clockwise by `delta_deg` degrees, normalized to `[0, 360)`.
pub fn rotate_by(entity: &mut EntityInstance, delta_deg: f32) {
    entity.rotation = normalize_rotation(entity.rotation + delta_deg);
}

/// Returns the entity's pivot point in level pixel coordinates.
pub fn entity_pivot_px(entity: &EntityInstance, pivot: Vec2) -> Vec2 {
    let p = pivot.clamp(Vec2::ZERO, Vec2::ONE);
    Vec2::new(
        entity.pos_px.x as f32 + entity.size_px.x as f32 * p.x,
        entity.pos_px.y as f32 + entity.size_px.y as f32 * p.y,
    )
}

/// Rotates `offset` clockwise in Y-down screen/level space by `angle_rad`.
pub fn rotate_vec2_cw(offset: Vec2, angle_rad: f32) -> Vec2 {
    let (s, c) = angle_rad.sin_cos();
    Vec2::new(offset.x * c - offset.y * s, offset.x * s + offset.y * c)
}

/// Returns the 4 corners `[TL, TR, BR, BL]` of `entity` in level pixel coordinates
/// after applying `flip_x`, `flip_y`, and clockwise `rotation` around `def.pivot`
/// (defaults to `(0.5, 0.5)` when `def` is `None`).
pub fn entity_corners_px(entity: &EntityInstance, def: Option<&EntityDef>) -> [Vec2; 4] {
    let pivot = def.map(|d| d.pivot).unwrap_or(Vec2::splat(0.5));
    let pivot_px = entity_pivot_px(entity, pivot);
    let min = entity.pos_px.as_vec2();
    let max = min + entity.size_px.as_vec2();
    let raw = [
        Vec2::new(min.x, min.y),
        Vec2::new(max.x, min.y),
        Vec2::new(max.x, max.y),
        Vec2::new(min.x, max.y),
    ];
    let rad = entity.rotation.to_radians();
    let sx = if entity.flip_x { -1.0 } else { 1.0 };
    let sy = if entity.flip_y { -1.0 } else { 1.0 };
    let mut out = [Vec2::ZERO; 4];
    for (i, corner) in raw.iter().enumerate() {
        let rel = (*corner - pivot_px) * Vec2::new(sx, sy);
        out[i] = pivot_px + rotate_vec2_cw(rel, rad);
    }
    out
}

/// Returns the un-rotated, un-flipped bounds `[TL, TR, BR, BL]` (for UV/outline order
/// without mirroring vertex winding when flipping a sprite quad).
pub fn entity_rotated_quad_px(entity: &EntityInstance, def: Option<&EntityDef>) -> [Vec2; 4] {
    let pivot = def.map(|d| d.pivot).unwrap_or(Vec2::splat(0.5));
    let pivot_px = entity_pivot_px(entity, pivot);
    let min = entity.pos_px.as_vec2();
    let max = min + entity.size_px.as_vec2();
    let raw = [
        Vec2::new(min.x, min.y),
        Vec2::new(max.x, min.y),
        Vec2::new(max.x, max.y),
        Vec2::new(min.x, max.y),
    ];
    let rad = entity.rotation.to_radians();
    let mut out = [Vec2::ZERO; 4];
    for (i, corner) in raw.iter().enumerate() {
        out[i] = pivot_px + rotate_vec2_cw(*corner - pivot_px, rad);
    }
    out
}

/// Transforms a level-local `point_px` into the entity's un-rotated, un-flipped
/// local coordinate space relative to `entity.pos_px`. Returns `Some(local)` if inside.
pub fn hit_test_entity_local(
    entity: &EntityInstance,
    def: Option<&EntityDef>,
    point_px: Vec2,
) -> Option<Vec2> {
    let pivot = def.map(|d| d.pivot).unwrap_or(Vec2::splat(0.5));
    let pivot_px = entity_pivot_px(entity, pivot);
    let unrot = pivot_px + rotate_vec2_cw(point_px - pivot_px, -entity.rotation.to_radians());
    let sx = if entity.flip_x { -1.0 } else { 1.0 };
    let sy = if entity.flip_y { -1.0 } else { 1.0 };
    let unflip = pivot_px + (unrot - pivot_px) * Vec2::new(sx, sy);
    let min = entity.pos_px.as_vec2();
    let size = entity.size_px.as_vec2();
    let local = unflip - min;
    if local.x >= 0.0 && local.y >= 0.0 && local.x < size.x && local.y < size.y {
        Some(local)
    } else {
        None
    }
}

/// Transform state assignment for one entity instance.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntityTransformUpdate {
    pub entity_id: EntityId,
    pub flip_x: bool,
    pub flip_y: bool,
    pub rotation: f32,
}

#[derive(Debug, Clone, Copy)]
struct RecordedTransform {
    entity_id: EntityId,
    flip_x: bool,
    flip_y: bool,
    rotation: f32,
}

/// Undoable command updating `flip_x`, `flip_y`, and `rotation` for one or more
/// entities in a level.
#[derive(Debug, Clone)]
pub struct SetEntityTransformCommand {
    level_id: LevelId,
    updates: Vec<EntityTransformUpdate>,
    previous: Vec<RecordedTransform>,
    stroke_id: Option<u64>,
}

impl SetEntityTransformCommand {
    /// Creates a command assigning transform updates without merging.
    pub fn new(level_id: LevelId, updates: Vec<EntityTransformUpdate>) -> Self {
        Self {
            level_id,
            updates,
            previous: Vec::new(),
            stroke_id: None,
        }
    }

    /// Creates a command that merges consecutive edits sharing `stroke_id` (e.g. slider drags).
    pub fn with_stroke(
        level_id: LevelId,
        updates: Vec<EntityTransformUpdate>,
        stroke_id: u64,
    ) -> Self {
        Self {
            stroke_id: Some(stroke_id),
            ..Self::new(level_id, updates)
        }
    }
}

impl Command for SetEntityTransformCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let Some(level) = p.level_mut(self.level_id) else {
            return Err(CoreError::LevelNotFound(self.level_id));
        };
        if self.previous.is_empty() {
            for upd in &self.updates {
                if let Some(ent) = level.entity(upd.entity_id) {
                    self.previous.push(RecordedTransform {
                        entity_id: ent.id,
                        flip_x: ent.flip_x,
                        flip_y: ent.flip_y,
                        rotation: ent.rotation,
                    });
                }
            }
        }
        for upd in &self.updates {
            if let Some(ent) = level.entity_mut(upd.entity_id) {
                ent.flip_x = upd.flip_x;
                ent.flip_y = upd.flip_y;
                ent.rotation = normalize_rotation(upd.rotation);
            }
        }
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        let Some(level) = p.level_mut(self.level_id) else {
            return;
        };
        for prev in &self.previous {
            if let Some(ent) = level.entity_mut(prev.entity_id) {
                ent.flip_x = prev.flip_x;
                ent.flip_y = prev.flip_y;
                ent.rotation = prev.rotation;
            }
        }
    }

    fn merge(&mut self, next: &dyn Command) -> bool {
        let Some(other) = next.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if self.level_id != other.level_id
            || self.stroke_id.is_none()
            || self.stroke_id != other.stroke_id
        {
            return false;
        }
        if self.updates.len() != other.updates.len()
            || !self
                .updates
                .iter()
                .zip(&other.updates)
                .all(|(a, b)| a.entity_id == b.entity_id)
        {
            return false;
        }
        self.updates = other.updates.clone();
        true
    }

    fn label(&self) -> String {
        format!("Transform {} Entity(s)", self.updates.len())
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::Level(self.level_id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mv_core::id::{EntityDefId, LayerDefId, WorldId};
    use mv_core::layer::{LayerData, LayerInstance};
    use mv_core::level::Level;
    use mv_core::world::World;

    fn sample_project() -> (Project, LevelId, EntityId) {
        let mut project = Project::new("Transform");
        let def = EntityDef::new(EntityDefId(1), "Crate");
        project.defs.entities.push(def);
        let mut world = World::new(WorldId(1), "W");
        let mut level = Level::new(LevelId(1), "L1", glam::UVec2::new(256, 256));
        let ent = EntityInstance {
            id: EntityId(10),
            def_id: EntityDefId(1),
            pos_px: glam::IVec2::new(100, 100),
            size_px: glam::UVec2::new(20, 10),
            ..Default::default()
        };
        level.layers.push(LayerInstance::new(
            LayerDefId(1),
            LayerData::Entities(vec![ent]),
        ));
        world.levels.push(level);
        project.worlds.push(world);
        (project, LevelId(1), EntityId(10))
    }

    #[test]
    fn normalize_and_helpers_wrap_correctly() {
        assert_eq!(normalize_rotation(270.0 + 180.0), 90.0);
        assert_eq!(normalize_rotation(-90.0), 270.0);
        assert_eq!(normalize_rotation(360.0), 0.0);
        assert_eq!(normalize_rotation(0.0), 0.0);

        let mut e = EntityInstance::default();
        flip_horizontal(&mut e);
        assert!(e.flip_x && !e.flip_y);
        flip_vertical(&mut e);
        assert!(e.flip_x && e.flip_y);
        rotate_by(&mut e, -90.0);
        assert_eq!(e.rotation, 270.0);
    }

    #[test]
    fn corners_and_hit_test_respect_rotation_and_pivot() {
        let mut def = EntityDef::new(EntityDefId(1), "Box");
        def.pivot = Vec2::new(0.5, 0.5);
        let ent = EntityInstance {
            pos_px: glam::IVec2::new(10, 20),
            size_px: glam::UVec2::new(20, 10),
            rotation: 90.0,
            ..Default::default()
        };
        // Pivot is at (20, 25). Original TL (10, 20) has rel (-10, -5).
        // CW 90°: (x, y) -> (-y, x) => (5, -10) => (25, 15).
        let corners = entity_corners_px(&ent, Some(&def));
        assert!((corners[0] - Vec2::new(25.0, 15.0)).length() < 0.01);
        // Point inside rotated 90° vertical box (20, 32) should hit, whereas (12, 25) should miss.
        assert!(hit_test_entity_local(&ent, Some(&def), Vec2::new(20.0, 32.0)).is_some());
        assert!(hit_test_entity_local(&ent, Some(&def), Vec2::new(12.0, 25.0)).is_none());

        // Pivot (0, 0) rotated 180° keeps TL at (10, 20)
        def.pivot = Vec2::ZERO;
        let ent180 = EntityInstance {
            pos_px: glam::IVec2::new(10, 20),
            size_px: glam::UVec2::new(20, 10),
            rotation: 180.0,
            ..Default::default()
        };
        let c180 = entity_corners_px(&ent180, Some(&def));
        assert!((c180[0] - Vec2::new(10.0, 20.0)).length() < 0.01);
        assert!((c180[2] - Vec2::new(-10.0, 10.0)).length() < 0.01);
    }

    #[test]
    fn command_apply_revert_and_merge() {
        let (mut project, lvl, eid) = sample_project();
        let mut cmd1 = SetEntityTransformCommand::with_stroke(
            lvl,
            vec![EntityTransformUpdate {
                entity_id: eid,
                flip_x: true,
                flip_y: false,
                rotation: 90.0,
            }],
            42,
        );
        assert!(cmd1.apply(&mut project).is_ok());
        let e = project.level(lvl).and_then(|l| l.entity(eid));
        assert!(e.is_some_and(|e| e.flip_x && !e.flip_y && e.rotation == 90.0));

        let cmd2 = SetEntityTransformCommand::with_stroke(
            lvl,
            vec![EntityTransformUpdate {
                entity_id: eid,
                flip_x: true,
                flip_y: true,
                rotation: 180.0,
            }],
            42,
        );
        assert!(cmd1.merge(&cmd2));
        assert!(cmd1.apply(&mut project).is_ok());
        let e2 = project.level(lvl).and_then(|l| l.entity(eid));
        assert!(e2.is_some_and(|e| e.flip_x && e.flip_y && e.rotation == 180.0));

        cmd1.revert(&mut project);
        let e3 = project.level(lvl).and_then(|l| l.entity(eid));
        assert!(e3.is_some_and(|e| !e.flip_x && !e.flip_y && e.rotation == 0.0));
    }
}
