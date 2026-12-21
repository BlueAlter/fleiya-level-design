//! File schema format definitions for multi-file JSON storage.

use glam::{IVec2, UVec2};
use mv_core::id::{EntityDefId, EnumDefId, LayerDefId, TilesetDefId};
use mv_core::{
    Definitions, FieldValues, Iid, LayerInstance, LevelId, ProjectSettings, WorldId, WorldLayout,
};
use serde::{Deserialize, Serialize};

/// Value written to `format` in the project file.
pub const PROJECT_FORMAT: &str = "mapveil.project";

/// Value written to `format` in world files (`world.mvw`).
pub const WORLD_FORMAT: &str = "mapveil.world";

/// Value written to `format` in level files (`levels/level_<id>.mvlevel`).
pub const LEVEL_FORMAT: &str = "mapveil.level";

/// Default filename for a world file inside `worlds/<world>/`.
pub const WORLD_FILE: &str = "world.mvw";

/// File extension for level files inside `worlds/<world>/levels/`.
pub const LEVEL_EXT: &str = "mvlevel";

/// Root file representation: `project.mvproj`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectFile {
    /// File identity. Absent in version 1 files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// Schema format version.
    pub version: u32,
    /// Project title.
    pub name: String,
    /// Project-wide global settings.
    pub settings: ProjectSettings,
    /// Inline definitions (version 1 only; version 2 stores them in def files).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defs: Option<Definitions>,
    /// Ordered references to the per-kind definition files (version 2+).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub def_refs: Option<DefRefs>,
    /// Project-wide level custom field definitions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub level_fields: Vec<mv_core::fields::FieldDef>,
    /// Manifest of worlds contained in this project.
    pub worlds: Vec<WorldManifestEntry>,
    /// Monotonic high-water mark for allocating non-reusable `EntityId` values.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_entity_id: Option<u64>,
    /// Stable string IID for this project (UUID-v1-shaped).
    #[serde(default)]
    pub iid: Iid,
    /// Seed for deterministic project-scoped IID generation.
    #[serde(default)]
    pub iid_seed: u64,
    /// Monotonic counter for allocating non-reusable IIDs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_iid: Option<u64>,
}

/// One definition stored in an external file. `file` is relative to the
/// project root and always uses `/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefRef<T> {
    /// Stable identifier of the definition inside the file.
    pub id: T,
    /// Path to the file holding it.
    pub file: String,
}

/// Ordered definition references. List order is display order.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefRefs {
    /// Entity definitions, all stored in `entity.mve`.
    #[serde(default)]
    pub entities: Vec<DefRef<EntityDefId>>,
    /// Enum definitions, all stored in `enum.mvn`.
    #[serde(default)]
    pub enums: Vec<DefRef<EnumDefId>>,
    /// Tileset definitions, one file per tileset.
    #[serde(default)]
    pub tilesets: Vec<DefRef<TilesetDefId>>,
    /// Layer definitions, one file per layer.
    #[serde(default)]
    pub layers: Vec<DefRef<LayerDefId>>,
}

/// World reference entry stored inside `project.mvproj`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldManifestEntry {
    /// World ID.
    pub id: WorldId,
    /// World name.
    pub name: String,
    /// Relative path to `world.mvw` (or legacy `world.json`) from project root directory.
    pub file: String,
}

/// World file representation: `worlds/<world>/world.mvw`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldFile {
    /// File identity. Absent in legacy `world.json` files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// Schema format version.
    pub version: u32,
    /// World identifier.
    pub id: WorldId,
    /// Stable string IID for this world (UUID-v1-shaped).
    #[serde(default)]
    pub iid: Iid,
    /// World title.
    pub name: String,
    /// World layout arrangement style.
    pub layout: WorldLayout,
    /// Default room grid size in pixels, if configured.
    pub default_grid: Option<UVec2>,
    /// Optional layer tag whitelist for this world.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub included_layer_tags: Vec<String>,
    /// Optional layer tag blacklist for this world.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excluded_layer_tags: Vec<String>,
    /// Optional project Enum used to pick each level's biome value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub biome_enum_id: Option<EnumDefId>,
    /// Manifest of levels belonging to this world.
    pub levels: Vec<LevelManifestEntry>,
}

/// Level reference entry stored inside `world.mvw`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelManifestEntry {
    /// Level identifier.
    pub id: LevelId,
    /// Level title.
    pub name: String,
    /// Position within the world coordinate plane.
    pub world_pos: IVec2,
    /// Z-depth ordering in the world.
    pub world_depth: i32,
    /// Relative path to level file from the containing `world.mvw` directory.
    pub file: String,
}

/// Level file representation: `worlds/<world>/levels/<lvl>.mvlevel`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LevelFile {
    /// File identity. Absent in legacy `level_*.json` files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    /// Schema format version.
    pub version: u32,
    /// Level identifier.
    pub id: LevelId,
    /// Stable string IID for this level (UUID-v1-shaped).
    #[serde(default)]
    pub iid: Iid,
    /// Level title.
    pub name: String,
    /// Position within world.
    pub world_pos: IVec2,
    /// Z-depth ordering.
    pub world_depth: i32,
    /// Level dimensions in pixels.
    pub size_px: UVec2,
    /// Ordered layer instances.
    pub layers: Vec<LayerInstance>,
    /// Custom level field values.
    pub fields: FieldValues,
    /// Optional biome value ID chosen from the world's project Enum.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub biome: Option<String>,
}
