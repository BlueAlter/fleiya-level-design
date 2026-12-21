//! World organization and multi-level layout modes.

use crate::defs::LayerDef;
use crate::id::{EnumDefId, LevelId, WorldId};
use crate::iid::Iid;
use crate::layer::LayerKind;
use crate::level::Level;
use crate::marking::tags_eq;
use glam::UVec2;
use serde::{Deserialize, Serialize};

/// Arrangement layout mode for levels within a world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WorldLayout {
    /// Arbitrary 2D positioning (freeform coordinates).
    Free,
    /// Grid-aligned positioning (Metroidvania / room-based grid snap).
    GridVania,
    /// Levels ordered along a horizontal line.
    LinearHorizontal,
    /// Levels ordered along a vertical line.
    LinearVertical,
}

fn default_new_level_size() -> UVec2 {
    UVec2::splat(256)
}

/// A world containing a collection of positioned levels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct World {
    /// Stable identifier for this world.
    pub id: WorldId,
    /// Stable string IID for this world (UUID-v1-shaped).
    #[serde(default)]
    pub iid: Iid,
    /// Display name (e.g. "Overworld", "Nether").
    pub name: String,
    /// Level arrangement layout style.
    pub layout: WorldLayout,
    /// Default grid sizing for GridVania or level snapping.
    pub default_grid: Option<UVec2>,
    /// Default size for newly created levels in this world.
    #[serde(default = "default_new_level_size")]
    pub default_new_level_size: UVec2,
    /// Levels belonging to this world.
    pub levels: Vec<Level>,
    /// Optional layer tag whitelist (empty = all layers permitted unless excluded).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub included_layer_tags: Vec<String>,
    /// Optional layer tag blacklist (always excludes matching layers, overriding `included_layer_tags`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excluded_layer_tags: Vec<String>,
    /// Optional project Enum used to pick each level's biome value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub biome_enum_id: Option<EnumDefId>,
}

impl Default for World {
    fn default() -> Self {
        Self {
            id: WorldId(0),
            iid: Iid::nil(),
            name: String::new(),
            layout: WorldLayout::Free,
            default_grid: None,
            default_new_level_size: default_new_level_size(),
            levels: Vec::new(),
            included_layer_tags: Vec::new(),
            excluded_layer_tags: Vec::new(),
            biome_enum_id: None,
        }
    }
}

impl World {
    /// Creates a new world with default Free layout.
    pub fn new(id: WorldId, name: impl Into<String>) -> Self {
        Self {
            id,
            iid: Iid::nil(),
            name: name.into(),
            ..Self::default()
        }
    }

    /// Returns the GridVania grid size, defaulting to `256x256` px if unset.
    pub fn gridvania_grid_size(&self) -> UVec2 {
        self.default_grid.unwrap_or(UVec2::splat(256))
    }

    /// Looks up a level by its ID.
    pub fn level(&self, id: LevelId) -> Option<&Level> {
        self.levels.iter().find(|l| l.id == id)
    }

    /// Looks up a mutable reference to a level by its ID.
    pub fn level_mut(&mut self, id: LevelId) -> Option<&mut Level> {
        self.levels.iter_mut().find(|l| l.id == id)
    }

    /// Returns the default name for a newly created level scoped to this world
    /// (`Level_1`, `Level_2`, ...), picking the lowest unused number >= 1.
    pub fn next_level_name(&self) -> String {
        let mut n: u64 = 1;
        loop {
            let candidate = format!("Level_{n}");
            if !self.levels.iter().any(|l| l.name == candidate) {
                return candidate;
            }
            n = n.saturating_add(1);
        }
    }

    /// Returns `true` if `def` passes this world's `included_layer_tags` and `excluded_layer_tags` filter.
    pub fn layer_matches(&self, def: &LayerDef) -> bool {
        if self
            .excluded_layer_tags
            .iter()
            .any(|ex| def.tags.iter().any(|t| tags_eq(t, ex)))
        {
            return false;
        }
        if self.included_layer_tags.is_empty() {
            return true;
        }
        self.included_layer_tags
            .iter()
            .any(|inc| def.tags.iter().any(|t| tags_eq(t, inc)))
    }

    /// Returns all project `LayerDef`s active in this world, preserving global render order.
    pub fn matching_layer_defs<'a>(&self, defs: &'a [LayerDef]) -> Vec<&'a LayerDef> {
        defs.iter().filter(|d| self.layer_matches(d)).collect()
    }

    /// Returns `true` if `def` should render in this world: `def` itself must match
    /// the world's layer tag filter, and for pure `Auto` layers, its source IntGrid
    /// layer (if configured) must also match.
    pub fn layer_renders_in_world(&self, def: &LayerDef, defs: &[LayerDef]) -> bool {
        if !self.layer_matches(def) {
            return false;
        }
        if def.kind == LayerKind::Auto {
            if let Some(src_id) = def.auto_source_layer_def_id {
                if let Some(src_def) = defs.iter().find(|d| d.id == src_id) {
                    return self.layer_matches(src_def);
                }
            }
        }
        true
    }

    /// Returns pairs `(auto_layer, missing_source_layer)` for active Auto layers whose source IntGrid is excluded.
    pub fn missing_auto_sources<'a>(
        &self,
        defs: &'a [LayerDef],
    ) -> Vec<(&'a LayerDef, &'a LayerDef)> {
        let mut missing = Vec::new();
        for def in defs {
            if def.kind != LayerKind::Auto || !self.layer_matches(def) {
                continue;
            }
            if let Some(src_id) = def.auto_source_layer_def_id {
                if let Some(src_def) = defs.iter().find(|d| d.id == src_id) {
                    if !self.layer_matches(src_def) {
                        missing.push((def, src_def));
                    }
                }
            }
        }
        missing
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::LayerDefId;

    #[test]
    fn world_layer_tag_filtering_include_exclude_and_empty() {
        let mut tundra = LayerDef::new(LayerDefId(1), "TundraGround", LayerKind::Tiles);
        tundra.tags = vec!["tundra".to_string()];

        let mut shared = LayerDef::new(LayerDefId(2), "Collisions", LayerKind::IntGrid);
        shared.tags = vec!["shared".to_string(), "tundra".to_string()];

        let mut desert = LayerDef::new(LayerDefId(3), "DesertSand", LayerKind::Tiles);
        desert.tags = vec!["desert".to_string()];

        let untagged = LayerDef::new(LayerDefId(4), "Legacy", LayerKind::Entities);

        // Empty include/exclude -> all match
        let world_all = World::new(WorldId(1), "Default");
        assert!(world_all.layer_matches(&tundra));
        assert!(world_all.layer_matches(&shared));
        assert!(world_all.layer_matches(&desert));
        assert!(world_all.layer_matches(&untagged));

        // Include ["Tundra"] + Exclude ["Shared"] -> tundra passes, shared excluded, desert/untagged skipped
        let mut world_tundra = World::new(WorldId(2), "TundraWorld");
        world_tundra.included_layer_tags = vec!["Tundra".to_string()];
        world_tundra.excluded_layer_tags = vec!["SHARED".to_string()];

        assert!(world_tundra.layer_matches(&tundra));
        assert!(!world_tundra.layer_matches(&shared));
        assert!(!world_tundra.layer_matches(&desert));
        assert!(!world_tundra.layer_matches(&untagged));
    }

    #[test]
    fn world_detects_missing_auto_source_layer() {
        let mut src = LayerDef::new(LayerDefId(1), "Collisions", LayerKind::IntGrid);
        src.tags = vec!["desert".to_string()];

        let mut auto = LayerDef::new(LayerDefId(2), "SnowAuto", LayerKind::Auto);
        auto.tags = vec!["tundra".to_string()];
        auto.auto_source_layer_def_id = Some(LayerDefId(1));

        let mut world = World::new(WorldId(1), "TundraWorld");
        world.included_layer_tags = vec!["tundra".to_string()];

        let defs = vec![src, auto];
        let missing = world.missing_auto_sources(&defs);
        assert_eq!(missing.len(), 1);
        assert_eq!(
            missing.first().map(|(a, s)| (a.id, s.id)),
            Some((LayerDefId(2), LayerDefId(1)))
        );
        assert!(!world.layer_renders_in_world(&defs[0], &defs));
        assert!(!world.layer_renders_in_world(&defs[1], &defs));
    }

    #[test]
    fn next_level_name_is_scoped_per_world() {
        let mut world1 = World::new(WorldId(1), "World 1");
        assert_eq!(world1.next_level_name(), "Level_1");
        world1
            .levels
            .push(Level::new(LevelId(1), "Level_1", UVec2::new(16, 16)));
        assert_eq!(world1.next_level_name(), "Level_2");

        let mut world2 = World::new(WorldId(2), "World 2");
        assert_eq!(world2.next_level_name(), "Level_1");
        world2
            .levels
            .push(Level::new(LevelId(2), "Level_1", UVec2::new(16, 16)));
        assert_eq!(world2.next_level_name(), "Level_2");
        world2
            .levels
            .push(Level::new(LevelId(3), "Level_3", UVec2::new(16, 16)));
        assert_eq!(world2.next_level_name(), "Level_2");
    }
}
