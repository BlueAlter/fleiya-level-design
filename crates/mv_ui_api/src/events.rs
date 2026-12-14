//! Editor events emitted by UI panels and views to trigger shell actions.

use crate::selection::Selection;
use crate::session::{CanvasPickMode, TileSelection};
use mv_core::command::DocKind;
use mv_core::defs::TilesetRect;
use mv_core::id::{EntityId, LayerDefId, LevelId, TilesetDefId};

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
    /// Updates the currently active tool name.
    SetActiveTool(String),
    /// Updates the tile palette selection.
    SetTileSelection(Option<TileSelection>),
    /// Updates the active IntGrid value from the IntGrid palette.
    SetActiveIntGridValue(Option<i32>),
    /// Starts or cancels an interactive canvas pick mode (e.g. Point or EntityRef).
    SetCanvasPickMode(Option<CanvasPickMode>),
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
    /// Status bar notification message.
    Status(String),
    /// Request to trigger project save.
    SaveProject,
}
