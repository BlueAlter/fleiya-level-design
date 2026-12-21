//! Editor events emitted by UI panels and views to trigger shell actions.

use crate::selection::Selection;
use crate::session::{CanvasPickMode, TileSelection};
use glam::IVec2;
use mv_core::command::DocKind;
use mv_core::defs::TilesetRect;
use mv_core::id::{
    AutoRuleGroupId, AutoRuleId, EntityId, LayerDefId, LevelId, TilesetDefId, WorldId,
};

/// High-level events emitted by document views or panels to the shell loop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorEvent {
    /// Request to open a document in the central tab bar.
    OpenDocument(DocKind),
    /// Request to focus an existing open document.
    FocusDocument(DocKind),
    /// Request to close an open document tab.
    CloseDocument(DocKind),
    /// Notification that the active selection changed.
    SelectionChanged(Selection),
    /// Updates the currently active level ID.
    SetActiveLevel(Option<LevelId>),
    /// Updates the currently active layer definition ID.
    SetActiveLayer(Option<LayerDefId>),
    /// Updates the selected Auto-Layer rule group and rule (synced between Layers workspace and Inspector).
    SetSelectedAutoRule {
        group_id: Option<AutoRuleGroupId>,
        rule_id: Option<AutoRuleId>,
    },
    /// Updates the currently active tool name.
    SetActiveTool(String),
    /// Updates the tile palette selection.
    SetTileSelection(Option<TileSelection>),
    /// Updates the active IntGrid value from the IntGrid palette.
    SetActiveIntGridValue(Option<i32>),
    /// Starts or cancels an interactive canvas pick mode (e.g. Point or EntityRef).
    SetCanvasPickMode(Option<CanvasPickMode>),
    /// Commits a cross-level `EntityRef` pick from the level canvas regardless of active tool.
    PickEntityRef {
        source_level_id: LevelId,
        source_entity_id: EntityId,
        field_name: String,
        array_index: Option<usize>,
        target_level_id: LevelId,
        target_entity_id: EntityId,
    },
    /// Requests opening the shared TilePicker for an entity instance field.
    OpenEntityFieldTilePicker {
        level_id: LevelId,
        entity_ids: Vec<EntityId>,
        field_name: String,
        array_index: Option<usize>,
        tileset_id: Option<TilesetDefId>,
        current_rect: Option<TilesetRect>,
    },
    /// Requests opening an OS file dialog for a `FilePath` entity field.
    BrowseEntityFieldFile {
        level_id: LevelId,
        entity_ids: Vec<EntityId>,
        field_name: String,
        array_index: Option<usize>,
        accept_extensions: Vec<String>,
    },
    /// Requests opening the `LEVEL CUSTOM FIELDS` schema editor modal.
    OpenLevelCustomFieldsModal,
    /// Requests importing a `.mvlevel` file into `world_id` at an optional position.
    ImportLevel {
        world_id: WorldId,
        world_pos: Option<IVec2>,
    },
    /// Status bar notification message.
    Status(String),
    /// Request to trigger project save.
    SaveProject,
}
