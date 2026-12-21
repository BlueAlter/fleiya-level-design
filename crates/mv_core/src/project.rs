//! Top-level project model, settings, and root lookup facilities.

use crate::defs::{Definitions, EntityDef, EnumDef, LayerDef, TilesetDef};
use crate::id::{EntityDefId, EntityId, EnumDefId, LayerDefId, LevelId, TilesetDefId, WorldId};
use crate::iid::{allocate_from_seed, Iid};
use crate::layer::LayerData;
use crate::level::Level;
use crate::world::World;
use glam::UVec2;
use serde::{Deserialize, Serialize};

/// Global configuration settings for a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectSettings {
    /// Default grid sizing for newly created levels or layers.
    pub default_grid_size: UVec2,
}

impl Default for ProjectSettings {
    fn default() -> Self {
        Self {
            default_grid_size: UVec2::splat(16),
        }
    }
}

/// The single source of truth for all Mapveil workspace data.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    /// Schema format version number.
    pub version: u32,
    /// Project title.
    pub name: String,
    /// Shared templates and definitions (tilesets, enums, entities, layers).
    pub defs: Definitions,
    /// Worlds contained in this project.
    pub worlds: Vec<World>,
    /// Global project settings.
    pub settings: ProjectSettings,
    /// Monotonic high-water mark for allocating non-reusable `EntityId` values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_entity_id: Option<u64>,
    /// Stable string IID for this project (UUID-v1-shaped).
    #[serde(default)]
    pub iid: Iid,
    /// Seed for deterministic project-scoped IID generation.
    #[serde(default)]
    pub iid_seed: u64,
    /// Monotonic counter for allocating non-reusable IIDs (`None` = none yet).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_iid: Option<u64>,
}

impl Project {
    /// Current format version for new projects.
    pub const CURRENT_VERSION: u32 = 3;

    /// Creates a new empty project with the specified name and the default
    /// deterministic IID seed (`0`).
    pub fn new(name: impl Into<String>) -> Self {
        Self::new_seeded(name, 0)
    }

    /// Creates a new empty project whose IID sequence is derived from `seed`.
    ///
    /// The project IID is allocated immediately so a new project already has a
    /// valid identifier; [`Project::new`] passes `0` so tests and fixtures are
    /// byte-identical across runs.
    pub fn new_seeded(name: impl Into<String>, seed: u64) -> Self {
        let mut project = Self {
            version: Self::CURRENT_VERSION,
            name: name.into(),
            defs: Definitions::new(),
            worlds: Vec::new(),
            settings: ProjectSettings::default(),
            next_entity_id: None,
            iid: Iid::nil(),
            iid_seed: seed,
            next_iid: None,
        };
        let mut next_iid = project.next_iid;
        let iid = allocate_from_seed(seed, &mut next_iid, &[]);
        project.next_iid = next_iid;
        project.iid = iid;
        project
    }

    /// Allocates the next deterministic IID for this project, skipping any value
    /// already present in the project.
    pub fn allocate_iid(&mut self) -> Iid {
        let used = self.all_iids();
        let mut next_iid = self.next_iid;
        let iid = allocate_from_seed(self.iid_seed, &mut next_iid, &used);
        self.next_iid = next_iid;
        iid
    }

    /// Collects every IID currently assigned in the project (excluding empty).
    pub fn all_iids(&self) -> Vec<Iid> {
        let mut out = Vec::new();
        if !self.iid.is_empty() {
            out.push(self.iid.clone());
        }
        for world in &self.worlds {
            if !world.iid.is_empty() {
                out.push(world.iid.clone());
            }
            for level in &world.levels {
                if !level.iid.is_empty() {
                    out.push(level.iid.clone());
                }
                for layer in &level.layers {
                    if !layer.iid.is_empty() {
                        out.push(layer.iid.clone());
                    }
                    if let LayerData::Entities(entities) = &layer.data {
                        for entity in entities {
                            if !entity.iid.is_empty() {
                                out.push(entity.iid.clone());
                            }
                        }
                    }
                }
            }
        }
        out
    }

    /// Assigns valid IIDs to every instance that does not have one yet.
    ///
    /// Walks project → worlds → levels → layer instances → entity instances in
    /// stable order. Existing IIDs are never modified and calling this twice is
    /// a no-op, so it is safe to run on old files at load time.
    pub fn ensure_iids(&mut self) {
        let seed = self.iid_seed;
        let mut next_iid = self.next_iid;
        let mut used = self.all_iids();

        if self.iid.is_empty() {
            self.iid = allocate_from_seed(seed, &mut next_iid, &used);
        }
        for world in &mut self.worlds {
            if world.iid.is_empty() {
                world.iid = allocate_from_seed(seed, &mut next_iid, &used);
                used.push(world.iid.clone());
            }
            for level in &mut world.levels {
                if level.iid.is_empty() {
                    level.iid = allocate_from_seed(seed, &mut next_iid, &used);
                    used.push(level.iid.clone());
                }
                for layer in &mut level.layers {
                    if layer.iid.is_empty() {
                        layer.iid = allocate_from_seed(seed, &mut next_iid, &used);
                        used.push(layer.iid.clone());
                    }
                    if let LayerData::Entities(entities) = &mut layer.data {
                        for entity in entities {
                            if entity.iid.is_empty() {
                                entity.iid = allocate_from_seed(seed, &mut next_iid, &used);
                                used.push(entity.iid.clone());
                            }
                        }
                    }
                }
            }
        }
        self.next_iid = next_iid;
    }

    /// Assigns a non-zero `auto_seed` to any layer instance whose definition has auto rules
    /// and currently stores `auto_seed == 0` (one-time migration for older projects).
    pub fn ensure_auto_seeds(&mut self) {
        let defs = &self.defs;
        for world in &mut self.worlds {
            for level in &mut world.levels {
                for layer in &mut level.layers {
                    if layer.auto_seed == 0
                        && defs
                            .layer(layer.def_id)
                            .is_some_and(|def| def.layer_has_auto_rules())
                    {
                        layer.auto_seed = crate::layer::random_auto_seed();
                    }
                }
            }
        }
    }

    /// Migrates legacy pixel-space `FieldValue::Point` coordinates to grid cell coordinates
    /// using the owning entity layer's `grid_size`. `(0, 0)` stays `(0, 0)`.
    pub fn migrate_point_fields_px_to_cell(&mut self) {
        let defs = &self.defs;
        for world in &mut self.worlds {
            for level in &mut world.levels {
                for layer in &mut level.layers {
                    let grid_size = defs
                        .layer(layer.def_id)
                        .map(|d| d.grid_size.as_ivec2())
                        .unwrap_or(glam::IVec2::splat(16));
                    if let LayerData::Entities(entities) = &mut layer.data {
                        for entity in entities {
                            for val in entity.fields.values_mut() {
                                Self::convert_point_value_px_to_cell(val, grid_size);
                            }
                        }
                    }
                }
            }
        }
    }

    fn convert_point_value_px_to_cell(val: &mut crate::fields::FieldValue, grid_size: glam::IVec2) {
        match val {
            crate::fields::FieldValue::Point(px) => {
                *px = crate::fields::px_to_cell(*px, grid_size);
            }
            crate::fields::FieldValue::Array(items) => {
                for item in items {
                    Self::convert_point_value_px_to_cell(item, grid_size);
                }
            }
            _ => {}
        }
    }

    /// Returns the highest live `EntityId` raw value across all worlds and levels.
    pub fn max_live_entity_id(&self) -> u64 {
        let mut max_id = 0_u64;
        for world in &self.worlds {
            for level in &world.levels {
                for layer in &level.layers {
                    if let LayerData::Entities(entities) = &layer.data {
                        for entity in entities {
                            max_id = max_id.max(entity.id.0);
                        }
                    }
                }
            }
        }
        max_id
    }

    /// Allocates a monotonically increasing `EntityId` that is never reused after deletion.
    pub fn allocate_entity_id(&mut self) -> EntityId {
        let floor = self.max_live_entity_id().saturating_add(1);
        let id = self.next_entity_id.unwrap_or(floor).max(floor);
        self.next_entity_id = Some(id.saturating_add(1));
        EntityId(id)
    }

    /// Looks up a world by ID.
    pub fn world(&self, id: WorldId) -> Option<&World> {
        self.worlds.iter().find(|w| w.id == id)
    }

    /// Looks up a mutable reference to a world by ID.
    pub fn world_mut(&mut self, id: WorldId) -> Option<&mut World> {
        self.worlds.iter_mut().find(|w| w.id == id)
    }

    /// Looks up a level by ID across all worlds in the project.
    pub fn level(&self, id: LevelId) -> Option<&Level> {
        for world in &self.worlds {
            if let Some(level) = world.level(id) {
                return Some(level);
            }
        }
        None
    }

    /// Looks up a mutable reference to a level by ID across all worlds.
    pub fn level_mut(&mut self, id: LevelId) -> Option<&mut Level> {
        for world in &mut self.worlds {
            if let Some(level) = world.level_mut(id) {
                return Some(level);
            }
        }
        None
    }

    /// Looks up both the containing world and the level by level ID.
    pub fn level_and_world(&self, id: LevelId) -> Option<(&World, &Level)> {
        for world in &self.worlds {
            if let Some(level) = world.level(id) {
                return Some((world, level));
            }
        }
        None
    }

    /// Looks up a tileset definition by ID.
    pub fn tileset_def(&self, id: TilesetDefId) -> Option<&TilesetDef> {
        self.defs.tileset(id)
    }

    /// Looks up an enum definition by ID.
    pub fn enum_def(&self, id: EnumDefId) -> Option<&EnumDef> {
        self.defs.enum_def(id)
    }

    /// Looks up an entity definition by ID.
    pub fn entity_def(&self, id: EntityDefId) -> Option<&EntityDef> {
        self.defs.entity(id)
    }

    /// Looks up a layer definition by ID.
    pub fn layer_def(&self, id: LayerDefId) -> Option<&LayerDef> {
        self.defs.layer(id)
    }
}

#[cfg(test)]
mod point_migration_tests {
    use super::*;
    use crate::defs::{EntityDef, LayerDef};
    use crate::fields::{FieldDef, FieldType, FieldValue};
    use crate::id::{EntityDefId, EntityId, LayerDefId, LevelId, WorldId};
    use crate::layer::{EntityInstance, LayerData, LayerInstance, LayerKind};
    use crate::level::Level;
    use crate::world::World;
    use glam::{IVec2, UVec2};

    #[test]
    fn migrate_point_fields_converts_px_to_cell_and_preserves_zero() {
        let mut project = Project::new("PointMigration");
        let layer_id = LayerDefId(1);
        let mut layer_def = LayerDef::new(layer_id, "Entities", LayerKind::Entities);
        layer_def.grid_size = UVec2::new(24, 12);
        project.defs.layers.push(layer_def);

        let ent_def_id = EntityDefId(2);
        let mut ent_def = EntityDef::new(ent_def_id, "Patrol");
        ent_def
            .fields
            .push(FieldDef::new("origin", FieldType::Point));
        ent_def.fields.push(FieldDef::new(
            "waypoints",
            FieldType::Array(Box::new(FieldType::Point)),
        ));
        project.defs.entities.push(ent_def);

        let mut ent = EntityInstance {
            id: EntityId(1),
            def_id: ent_def_id,
            pos_px: IVec2::ZERO,
            size_px: UVec2::splat(16),
            ..Default::default()
        };
        ent.fields.set("origin", FieldValue::Point(IVec2::ZERO));
        ent.fields.set(
            "waypoints",
            FieldValue::Array(vec![
                FieldValue::Point(IVec2::new(48, 30)),
                FieldValue::Point(IVec2::new(-1, -13)),
            ]),
        );

        let layer = LayerInstance::new(layer_id, LayerData::Entities(vec![ent]));
        let mut level = Level::new(LevelId(1), "Level_0", UVec2::new(256, 256));
        level.layers.push(layer);
        let mut world = World::new(WorldId(1), "Main");
        world.levels.push(level);
        project.worlds.push(world);

        project.migrate_point_fields_px_to_cell();

        let Ok(encoded) = ron::to_string(&project) else {
            panic!("serialize failed");
        };
        let Ok(round_trip) = ron::from_str::<Project>(&encoded) else {
            panic!("deserialize failed");
        };
        let Some(ent) = round_trip
            .level(LevelId(1))
            .and_then(|l| l.entity(EntityId(1)))
        else {
            panic!("entity missing after round trip");
        };

        assert_eq!(
            ent.fields.get("origin"),
            Some(&FieldValue::Point(IVec2::ZERO))
        );
        assert_eq!(
            ent.fields.get("waypoints"),
            Some(&FieldValue::Array(vec![
                FieldValue::Point(IVec2::new(2, 2)),
                FieldValue::Point(IVec2::new(-1, -2)),
            ]))
        );
    }
}
