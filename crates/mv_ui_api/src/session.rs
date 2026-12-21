//! Shared editor session state holding transient UI focus, active tools, and selections.

use crate::selection::Selection;
use mv_core::command::DocKind;
use mv_core::id::{AutoRuleGroupId, AutoRuleId, EntityId, LayerDefId, LevelId, TilesetDefId};
use mv_core::layer::TileRef;

/// Interactive canvas picking request initiated from the inspector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanvasPickMode {
    /// Pick a grid cell coordinate on the level canvas for a `Point` field.
    Point {
        level_id: LevelId,
        entity_id: EntityId,
        field_name: String,
        array_index: Option<usize>,
        /// When `true` (array Point `+` mode), stays active across clicks and appends each point.
        append: bool,
    },
    /// Pick an entity instance on the level canvas for an `EntityRef` field.
    EntityRef {
        level_id: LevelId,
        entity_id: EntityId,
        field_name: String,
        array_index: Option<usize>,
    },
}

/// Selected tile pattern from the tile palette.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TileSelection {
    /// ID of the tileset containing the selected tiles.
    pub tileset_id: TilesetDefId,
    /// Linear tile indices selected.
    pub tiles: Vec<u32>,
    /// Width of the selected rectangular block in tiles (default 1).
    pub width: u32,
}

impl TileSelection {
    /// Creates a selection of a single tile.
    pub fn single(tileset_id: TilesetDefId, tile_id: u32) -> Self {
        Self {
            tileset_id,
            tiles: vec![tile_id],
            width: 1,
        }
    }

    /// Creates a rectangular selection of tiles.
    pub fn rect(tileset_id: TilesetDefId, tiles: Vec<u32>, width: u32) -> Self {
        Self {
            tileset_id,
            tiles,
            width: width.max(1),
        }
    }

    /// Returns the primary/first selected tile reference, if any.
    pub fn primary_tile(&self) -> Option<TileRef> {
        self.tiles
            .first()
            .map(|&id| TileRef::new(self.tileset_id, id))
    }
}

/// Shared editor session state holding transient UI focus, active tools, and selections.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionState {
    /// Active document currently focused in the central dock area.
    pub active_document: Option<DocKind>,
    /// Active level ID being edited (either directly focused or selected).
    pub active_level: Option<LevelId>,
    /// Active layer definition ID currently selected for editing/inspection.
    pub active_layer: Option<LayerDefId>,
    /// Current selection in the active document canvas.
    pub selection: Selection,
    /// Currently selected canvas tool name (e.g., "Select", "Paint", "Erase").
    pub active_tool_name: String,
    /// Current tile palette selection (tileset + selected tile IDs).
    pub tile_selection: Option<TileSelection>,
    /// Currently selected IntGrid value for painting/filling.
    pub active_intgrid_value: Option<i32>,
    /// Currently selected Entity definition for placement/preview.
    pub active_entity_def: Option<mv_core::id::EntityDefId>,
    /// Active canvas picking mode initiated by the inspector, if any.
    pub pick_mode: Option<CanvasPickMode>,
    /// Active World ID when the central canvas is currently in World Mode.
    pub active_world_mode: Option<mv_core::id::WorldId>,
    /// Zoom percentage (10..=80) at or below which scrolling out in Level Mode enters World Mode.
    pub world_zoom_out_threshold_pct: u8,
    /// Currently selected Auto-Layer rule group (synced between Layers workspace and Inspector).
    pub selected_auto_rule_group: Option<AutoRuleGroupId>,
    /// Currently selected Auto-Layer rule (synced between Layers workspace and Inspector).
    pub selected_auto_rule: Option<AutoRuleId>,
}

impl Default for SessionState {
    fn default() -> Self {
        Self {
            active_document: None,
            active_level: None,
            active_layer: None,
            selection: Selection::None,
            active_tool_name: "Select".to_string(),
            tile_selection: None,
            active_intgrid_value: None,
            active_entity_def: None,
            pick_mode: None,
            active_world_mode: None,
            world_zoom_out_threshold_pct: 35,
            selected_auto_rule_group: None,
            selected_auto_rule: None,
        }
    }
}
