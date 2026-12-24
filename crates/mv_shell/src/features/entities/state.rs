//! Transient UI state for the Entities Workspace.

use egui::Pos2;
use mv_core::id::EntityDefId;

use super::collection_picker::CollectionPickerState;
use crate::features::editor::dock_layout::{BottomDockState, DockSlotState};
use crate::shared::ui::markdown_document::{new_document_cache, DocumentCache};
use crate::shared::ui::workspace_dock::{WorkspaceDockLayout, WorkspacePanelSpec};
use mv_ui_api::view::{PanelId, PanelWorkspaceScope};
use crate::shared::ui::tile_picker::TilePicker;

/// Panel ID for the entity definitions list inside `PanelWorkspaceScope::Entities`.
pub const ENTITY_PANEL_LIST: &str = "entity_list";
/// Panel ID for the live preview inside `PanelWorkspaceScope::Entities`.
pub const ENTITY_PANEL_PREVIEW: &str = "entity_preview";
/// Panel ID for the entity values list inside `PanelWorkspaceScope::Entities`.
pub const ENTITY_PANEL_VALUES: &str = "entity_values";

/// Default scoped dock layout for the Entities workspace.
pub fn default_entity_dock_layout() -> WorkspaceDockLayout {
    let specs = vec![
        WorkspacePanelSpec::new(
            ENTITY_PANEL_LIST,
            "ENTITY DEFINITIONS",
            PanelWorkspaceScope::Entities,
            true,
        ),
        WorkspacePanelSpec::new(
            ENTITY_PANEL_PREVIEW,
            "LIVE PREVIEW",
            PanelWorkspaceScope::Entities,
            true,
        ),
    ];
    WorkspaceDockLayout::new(
        PanelWorkspaceScope::Entities,
        specs,
        DockSlotState::new(
            vec![PanelId::new(ENTITY_PANEL_LIST)],
            Some(PanelId::new(ENTITY_PANEL_LIST)),
        ),
        DockSlotState::new(
            vec![PanelId::new(ENTITY_PANEL_PREVIEW)],
            Some(PanelId::new(ENTITY_PANEL_PREVIEW)),
        ),
        DockSlotState::new(Vec::new(), None),
        BottomDockState::new(Vec::new(), None),
    )
}

/// Which tile slot on an [`EntityDef`] the `TilePicker` popup is targeting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityTileSlot {
    /// Primary display `tile_rect`.
    MainTile,
    /// Optional UI icon `ui_tile_rect`.
    UiTile,
    /// `default_value` of a `FieldType::Tile` field at `field_index`.
    FieldDefaultTile(usize),
}

/// Transient view state for the Entities Workspace (never persisted to `Project`).
#[derive(Clone)]
pub struct EntityViewState {
    /// Currently selected entity definition in the left list.
    pub selected_entity_id: Option<EntityDefId>,
    /// Left panel search filter (matches name or `#tag`).
    pub search_query: String,
    /// Active detail sub-tab (`0 = ENTITY DEF`, `1 = DOCUMENT`).
    pub active_sub_tab: usize,
    /// Index of the selected field in `EntityDef::fields`.
    pub selected_field_idx: Option<usize>,
    /// Open context menu `(entity_id, popup_pos)`.
    pub context_menu: Option<(EntityDefId, Pos2)>,
    /// Open right-click context menu on a field value row `(entity_id, field_idx, popup_pos)`.
    pub field_context_menu: Option<(EntityDefId, usize, Pos2)>,
    /// Whether the field context menu is currently showing the type/enum converter view.
    pub field_context_convert: bool,
    /// Pending delete confirmation target `(id, name, instance_count)`.
    pub pending_delete: Option<(EntityDefId, String, usize)>,
    /// Active tile picker popup, if open.
    pub tile_picker: Option<(EntityDefId, EntityTileSlot, TilePicker)>,
    /// Active image-collection picker modal, if open.
    pub collection_picker: Option<(EntityDefId, CollectionPickerState)>,
    /// Error banner message, if any.
    pub error_message: Option<String>,
    /// Cached markdown state for the `DOCUMENT` sub-tab.
    pub doc_cache: DocumentCache,
    /// Vertical scroll offset for `DOCUMENT` sub-tab.
    pub doc_scroll: f32,
    /// Collapse state of the unified Entity Settings section.
    pub collapse_settings: bool,
    /// Collapse state of the Entity Values / Fields section.
    pub collapse_fields: bool,
    /// Selection highlight state of the right-hand Live Preview card.
    pub focused_preview: bool,
    /// Scoped dock layout for the entity list, live preview, and values panels.
    pub entity_dock_layout: WorkspaceDockLayout,
}

impl Default for EntityViewState {
    fn default() -> Self {
        Self {
            selected_entity_id: None,
            search_query: String::new(),
            active_sub_tab: 0,
            selected_field_idx: None,
            context_menu: None,
            field_context_menu: None,
            field_context_convert: false,
            pending_delete: None,
            tile_picker: None,
            collection_picker: None,
            error_message: None,
            doc_cache: new_document_cache(),
            doc_scroll: 0.0,
            collapse_settings: false,
            collapse_fields: false,
            focused_preview: false,
            entity_dock_layout: default_entity_dock_layout(),
        }
    }
}

impl EntityViewState {
    /// Selects an entity definition and resets field selection if it changed.
    pub fn select_entity(&mut self, id: EntityDefId) {
        if self.selected_entity_id != Some(id) {
            self.selected_entity_id = Some(id);
            self.selected_field_idx = None;
            self.field_context_menu = None;
            self.field_context_convert = false;
        }
    }
}
