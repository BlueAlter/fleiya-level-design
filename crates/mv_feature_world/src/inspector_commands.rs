//! Undoable commands for editing World settings, Level properties, Level resizing, and Level Custom Fields.

use glam::{IVec2, UVec2};
use mv_core::command::{Command, DocKind};
use mv_core::error::CoreError;
use mv_core::fields::{FieldDef, FieldValue, FieldValues};
use mv_core::id::{EnumDefId, LevelId, WorldId};
use mv_core::project::Project;
use mv_core::world::WorldLayout;

#[derive(Debug, Clone)]
struct WorldPropertiesSnapshot {
    name: String,
    layout: WorldLayout,
    default_grid: Option<UVec2>,
    default_new_level_size: UVec2,
    biome_enum_id: Option<EnumDefId>,
}

/// Updates a World's properties (`name`, `layout`, `default_grid`, `default_new_level_size`, `biome_enum_id`).
#[derive(Debug, Clone)]
pub struct UpdateWorldPropertiesCommand {
    pub world_id: WorldId,
    pub name: String,
    pub layout: WorldLayout,
    pub default_grid: Option<UVec2>,
    pub default_new_level_size: UVec2,
    pub biome_enum_id: Option<EnumDefId>,
    pub stroke_id: Option<u64>,
    old_state: Option<WorldPropertiesSnapshot>,
}

impl UpdateWorldPropertiesCommand {
    pub fn with_stroke(
        world_id: WorldId,
        name: String,
        layout: WorldLayout,
        default_grid: Option<UVec2>,
        default_new_level_size: UVec2,
        biome_enum_id: Option<EnumDefId>,
        stroke_id: u64,
    ) -> Self {
        Self {
            world_id,
            name,
            layout,
            default_grid,
            default_new_level_size,
            biome_enum_id,
            stroke_id: Some(stroke_id),
            old_state: None,
        }
    }
}

impl Command for UpdateWorldPropertiesCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let world = p
            .world_mut(self.world_id)
            .ok_or(CoreError::WorldNotFound(self.world_id))?;
        if self.old_state.is_none() {
            self.old_state = Some(WorldPropertiesSnapshot {
                name: world.name.clone(),
                layout: world.layout,
                default_grid: world.default_grid,
                default_new_level_size: world.default_new_level_size,
                biome_enum_id: world.biome_enum_id,
            });
        }
        world.name = self.name.clone();
        world.layout = self.layout;
        world.default_grid = self.default_grid;
        world.default_new_level_size = self.default_new_level_size;
        world.biome_enum_id = self.biome_enum_id;
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some(old) = &self.old_state {
            if let Some(world) = p.world_mut(self.world_id) {
                world.name = old.name.clone();
                world.layout = old.layout;
                world.default_grid = old.default_grid;
                world.default_new_level_size = old.default_new_level_size;
                world.biome_enum_id = old.biome_enum_id;
            }
        }
    }

    fn merge(&mut self, next: &dyn Command) -> bool {
        let Some(next) = next.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if self.world_id == next.world_id
            && self.stroke_id.is_some()
            && self.stroke_id == next.stroke_id
        {
            self.name = next.name.clone();
            self.layout = next.layout;
            self.default_grid = next.default_grid;
            self.default_new_level_size = next.default_new_level_size;
            self.biome_enum_id = next.biome_enum_id;
            true
        } else {
            false
        }
    }

    fn label(&self) -> String {
        "Update World Settings".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Snapshot of editable level properties.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelPropertiesSnapshot {
    pub name: String,
    pub use_auto_identifier: bool,
    pub world_depth: i32,
    pub world_pos: IVec2,
    pub size_px: UVec2,
    pub bg_color: Option<[u8; 4]>,
    pub bg_rel_path: Option<String>,
    pub biome: Option<String>,
}

/// Updates a Level's metadata, coordinates, size, and background properties.
#[derive(Debug, Clone)]
pub struct UpdateLevelPropertiesCommand {
    pub level_id: LevelId,
    pub next: LevelPropertiesSnapshot,
    pub stroke_id: Option<u64>,
    old: Option<LevelPropertiesSnapshot>,
}

impl UpdateLevelPropertiesCommand {
    pub fn with_stroke(level_id: LevelId, next: LevelPropertiesSnapshot, stroke_id: u64) -> Self {
        Self {
            level_id,
            next,
            stroke_id: Some(stroke_id),
            old: None,
        }
    }
}

impl Command for UpdateLevelPropertiesCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let level = p
            .level_mut(self.level_id)
            .ok_or(CoreError::LevelNotFound(self.level_id))?;
        if self.old.is_none() {
            self.old = Some(LevelPropertiesSnapshot {
                name: level.name.clone(),
                use_auto_identifier: level.use_auto_identifier,
                world_depth: level.world_depth,
                world_pos: level.world_pos,
                size_px: level.size_px,
                bg_color: level.bg_color,
                bg_rel_path: level.bg_rel_path.clone(),
                biome: level.biome.clone(),
            });
        }
        level.name = self.next.name.clone();
        level.use_auto_identifier = self.next.use_auto_identifier;
        level.world_depth = self.next.world_depth;
        level.world_pos = self.next.world_pos;
        level.size_px = self.next.size_px;
        level.bg_color = self.next.bg_color;
        level.bg_rel_path = self.next.bg_rel_path.clone();
        level.biome = self.next.biome.clone();
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some(old) = &self.old {
            if let Some(level) = p.level_mut(self.level_id) {
                level.name = old.name.clone();
                level.use_auto_identifier = old.use_auto_identifier;
                level.world_depth = old.world_depth;
                level.world_pos = old.world_pos;
                level.size_px = old.size_px;
                level.bg_color = old.bg_color;
                level.bg_rel_path = old.bg_rel_path.clone();
                level.biome = old.biome.clone();
            }
        }
    }

    fn merge(&mut self, next: &dyn Command) -> bool {
        let Some(next) = next.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if self.level_id == next.level_id
            && self.stroke_id.is_some()
            && self.stroke_id == next.stroke_id
        {
            self.next = next.next.clone();
            true
        } else {
            false
        }
    }

    fn label(&self) -> String {
        "Update Level Properties".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Resizes and repositions a level on the World canvas (supports drag-merging).
#[derive(Debug, Clone)]
pub struct ResizeLevelCommand {
    pub level_id: LevelId,
    pub new_pos: IVec2,
    pub new_size: UVec2,
    pub stroke_id: u64,
    old_bounds: Option<(IVec2, UVec2)>,
}

impl ResizeLevelCommand {
    pub fn with_stroke(level_id: LevelId, new_pos: IVec2, new_size: UVec2, stroke_id: u64) -> Self {
        Self {
            level_id,
            new_pos,
            new_size,
            stroke_id,
            old_bounds: None,
        }
    }
}

impl Command for ResizeLevelCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let level = p
            .level_mut(self.level_id)
            .ok_or(CoreError::LevelNotFound(self.level_id))?;
        if self.old_bounds.is_none() {
            self.old_bounds = Some((level.world_pos, level.size_px));
        }
        level.world_pos = self.new_pos;
        level.size_px = UVec2::new(self.new_size.x.max(16), self.new_size.y.max(16));
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some((pos, size)) = self.old_bounds {
            if let Some(level) = p.level_mut(self.level_id) {
                level.world_pos = pos;
                level.size_px = size;
            }
        }
    }

    fn merge(&mut self, next: &dyn Command) -> bool {
        let Some(next) = next.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if self.level_id == next.level_id && self.stroke_id == next.stroke_id {
            self.new_pos = next.new_pos;
            self.new_size = next.new_size;
            true
        } else {
            false
        }
    }

    fn label(&self) -> String {
        "Resize Level".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Updates custom field values on a `Level`.
#[derive(Debug, Clone)]
pub struct SetLevelFieldValuesCommand {
    pub level_id: LevelId,
    pub updates: Vec<(String, Option<FieldValue>)>,
    pub stroke_id: Option<u64>,
    old_fields: Option<FieldValues>,
}

impl SetLevelFieldValuesCommand {
    pub fn with_stroke(
        level_id: LevelId,
        updates: Vec<(String, Option<FieldValue>)>,
        stroke_id: u64,
    ) -> Self {
        Self {
            level_id,
            updates,
            stroke_id: Some(stroke_id),
            old_fields: None,
        }
    }
}

impl Command for SetLevelFieldValuesCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let level = p
            .level_mut(self.level_id)
            .ok_or(CoreError::LevelNotFound(self.level_id))?;
        if self.old_fields.is_none() {
            self.old_fields = Some(level.fields.clone());
        }
        for (name, val) in &self.updates {
            match val {
                Some(v) => {
                    level.fields.set(name.clone(), v.clone());
                }
                None => {
                    level.fields.remove(name);
                }
            }
        }
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some(old) = &self.old_fields {
            if let Some(level) = p.level_mut(self.level_id) {
                level.fields = old.clone();
            }
        }
    }

    fn merge(&mut self, next: &dyn Command) -> bool {
        let Some(next) = next.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if self.level_id == next.level_id
            && self.stroke_id.is_some()
            && self.stroke_id == next.stroke_id
        {
            self.updates = next.updates.clone();
            true
        } else {
            false
        }
    }

    fn label(&self) -> String {
        "Edit Level Custom Field".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Adds a new `FieldDef` to `Definitions::level_fields`.
#[derive(Debug, Clone)]
pub struct AddLevelFieldDefCommand {
    pub field: FieldDef,
    added: bool,
}

impl AddLevelFieldDefCommand {
    pub fn new(field: FieldDef) -> Self {
        Self {
            field,
            added: false,
        }
    }
}

impl Command for AddLevelFieldDefCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        p.defs.level_fields.push(self.field.clone());
        self.added = true;
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if self.added {
            p.defs.level_fields.retain(|f| f.id != self.field.id);
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        format!("Add Level Field '{}'", self.field.name)
    }

    fn focus(&self) -> Option<DocKind> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Updates an existing `FieldDef` in `Definitions::level_fields`.
#[derive(Debug, Clone)]
pub struct UpdateLevelFieldDefCommand {
    pub index: usize,
    pub updated: FieldDef,
    stroke_id: Option<u64>,
    old: Option<FieldDef>,
}

impl UpdateLevelFieldDefCommand {
    pub fn new(index: usize, updated: FieldDef) -> Self {
        Self {
            index,
            updated,
            stroke_id: None,
            old: None,
        }
    }

    pub fn with_stroke(index: usize, updated: FieldDef, stroke_id: u64) -> Self {
        Self {
            index,
            updated,
            stroke_id: Some(stroke_id),
            old: None,
        }
    }
}

impl Command for UpdateLevelFieldDefCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let len = p.defs.level_fields.len() as u32;
        let Some(slot) = p.defs.level_fields.get_mut(self.index) else {
            return Err(CoreError::OutOfBounds {
                x: self.index as u32,
                y: 0,
                width: len,
                height: 1,
            });
        };
        if self.old.is_none() {
            self.old = Some(slot.clone());
        }
        *slot = self.updated.clone();
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some(old) = &self.old {
            if let Some(slot) = p.defs.level_fields.get_mut(self.index) {
                *slot = old.clone();
            }
        }
    }

    fn merge(&mut self, next: &dyn Command) -> bool {
        let Some(s) = self.stroke_id else {
            return false;
        };
        let Some(other) = next.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if other.stroke_id == Some(s) && other.index == self.index {
            self.updated = other.updated.clone();
            true
        } else {
            false
        }
    }

    fn label(&self) -> String {
        format!("Update Level Field '{}'", self.updated.name)
    }

    fn focus(&self) -> Option<DocKind> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Reorders a `FieldDef` inside `Definitions::level_fields`.
#[derive(Debug, Clone)]
pub struct ReorderLevelFieldDefCommand {
    pub from: usize,
    pub to: usize,
}

impl ReorderLevelFieldDefCommand {
    pub fn new(from: usize, to: usize) -> Self {
        Self { from, to }
    }
}

impl Command for ReorderLevelFieldDefCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let len = p.defs.level_fields.len();
        if self.from >= len || self.to >= len {
            return Err(CoreError::OutOfBounds {
                x: self.from.max(self.to) as u32,
                y: 0,
                width: len as u32,
                height: 1,
            });
        }
        if self.from != self.to {
            let item = p.defs.level_fields.remove(self.from);
            p.defs.level_fields.insert(self.to, item);
        }
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        let len = p.defs.level_fields.len();
        if self.from < len && self.to < len && self.from != self.to {
            let item = p.defs.level_fields.remove(self.to);
            p.defs.level_fields.insert(self.from, item);
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        "Reorder Level Fields".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Removes a `FieldDef` from `Definitions::level_fields`.
#[derive(Debug, Clone)]
pub struct RemoveLevelFieldDefCommand {
    pub index: usize,
    removed: Option<FieldDef>,
}

impl RemoveLevelFieldDefCommand {
    pub fn new(index: usize) -> Self {
        Self {
            index,
            removed: None,
        }
    }
}

impl Command for RemoveLevelFieldDefCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        if self.index >= p.defs.level_fields.len() {
            return Err(CoreError::OutOfBounds {
                x: self.index as u32,
                y: 0,
                width: p.defs.level_fields.len() as u32,
                height: 1,
            });
        }
        self.removed = Some(p.defs.level_fields.remove(self.index));
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some(field) = &self.removed {
            let idx = self.index.min(p.defs.level_fields.len());
            p.defs.level_fields.insert(idx, field.clone());
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        "Remove Level Field".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mv_core::id::LevelId;
    use mv_core::level::Level;
    use mv_core::world::World;

    fn project_with_world() -> Project {
        let mut project = Project::new("BiomeTest");
        let mut world = World::new(WorldId(1), "Overworld");
        world
            .levels
            .push(Level::new(LevelId(1), "Level_1", UVec2::splat(128)));
        project.worlds.push(world);
        project
    }

    #[test]
    fn update_world_properties_sets_and_reverts_biome_enum() {
        let mut project = project_with_world();
        let mut cmd = UpdateWorldPropertiesCommand::with_stroke(
            WorldId(1),
            "Overworld".to_string(),
            WorldLayout::Free,
            None,
            UVec2::splat(256),
            Some(EnumDefId(77)),
            1,
        );
        cmd.apply(&mut project).expect("apply");
        assert_eq!(
            project.world(WorldId(1)).and_then(|w| w.biome_enum_id),
            Some(EnumDefId(77))
        );
        cmd.revert(&mut project);
        assert_eq!(
            project.world(WorldId(1)).and_then(|w| w.biome_enum_id),
            None
        );

        let mut first = UpdateWorldPropertiesCommand::with_stroke(
            WorldId(1),
            "Overworld".to_string(),
            WorldLayout::Free,
            None,
            UVec2::splat(256),
            Some(EnumDefId(1)),
            9,
        );
        let next = UpdateWorldPropertiesCommand::with_stroke(
            WorldId(1),
            "Overworld".to_string(),
            WorldLayout::Free,
            None,
            UVec2::splat(256),
            Some(EnumDefId(2)),
            9,
        );
        assert!(first.merge(&next));
        first.apply(&mut project).expect("apply merged");
        assert_eq!(
            project.world(WorldId(1)).and_then(|w| w.biome_enum_id),
            Some(EnumDefId(2))
        );
    }

    #[test]
    fn update_level_properties_sets_and_reverts_biome_value() {
        let mut project = project_with_world();
        let mut cmd = UpdateLevelPropertiesCommand::with_stroke(
            LevelId(1),
            LevelPropertiesSnapshot {
                name: "Level_1".to_string(),
                use_auto_identifier: false,
                world_depth: 0,
                world_pos: IVec2::ZERO,
                size_px: UVec2::splat(128),
                bg_color: None,
                bg_rel_path: None,
                biome: Some("Tundra".to_string()),
            },
            1,
        );
        cmd.apply(&mut project).expect("apply");
        assert_eq!(
            project.level(LevelId(1)).and_then(|l| l.biome.as_deref()),
            Some("Tundra")
        );
        cmd.revert(&mut project);
        assert_eq!(
            project.level(LevelId(1)).and_then(|l| l.biome.as_deref()),
            None
        );
    }
}
