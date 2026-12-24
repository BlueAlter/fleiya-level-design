//! Core types, state definitions, constants, and layout helpers for Enum workspace.

use std::collections::HashSet;
use std::time::Instant;

use egui::{vec2, Id, Pos2, Rect, Ui};

use mv_canvas::icons::Icon;
use mv_canvas::theme::Tokens;
use mv_core::id::EnumDefId;
use mv_feature_enums::{find_enum_def_references, EnumReferenceLocation};
use mv_io::enum_file::{EnumConflict, FleiyaEnumFile};

use crate::features::editor::shell_app::ShellApp;
use crate::shared::i18n::doc;
use crate::shared::ui::context_menu::{show_context_menu, MenuAnchor, MenuItem};
use crate::shared::ui::drag_list::DragListState;
use crate::shared::ui::markdown_document::render_document_page;
pub use crate::shared::ui::markdown_document::DocumentCache;
pub use crate::shared::ui::reorder::{drop_index, reorder_item};
use crate::shared::ui::tile_picker::TilePicker;
use crate::shared::ui::workspace_metrics::form_label;
use crate::shared::ui::workspace_dock::{WorkspaceDockLayout, WorkspacePanelSpec};
use crate::features::editor::dock_layout::{BottomDockState, DockSlotState};
use mv_ui_api::view::{PanelId, PanelWorkspaceScope};

/// Panel ID for the enum definitions list inside `PanelWorkspaceScope::Enums`.
pub const ENUM_PANEL_LIST: &str = "enum_list";

/// Default scoped dock layout for the Enums workspace (list panel in Left).
pub fn default_enum_dock_layout() -> WorkspaceDockLayout {
    let id = PanelId::new(ENUM_PANEL_LIST);
    WorkspaceDockLayout::new(
        PanelWorkspaceScope::Enums,
        vec![WorkspacePanelSpec::new(
            ENUM_PANEL_LIST,
            "Enum Definitions",
            PanelWorkspaceScope::Enums,
            true,
        )],
        DockSlotState::new(vec![id.clone()], Some(id)),
        DockSlotState::new(Vec::new(), None),
        DockSlotState::new(Vec::new(), None),
        BottomDockState::new(Vec::new(), None),
    )
}

/// State for the conflict resolution modal during import.
#[derive(Clone, Debug)]
pub struct ConflictModalState {
    pub file_data: FleiyaEnumFile,
    pub conflicts: Vec<EnumConflict>,
    pub understand_checked: bool,
}

/// Single uniform control height variable matching enum value rows.
pub const CONTROL_HEIGHT: f32 = 32.0;

/// Shared metrics for Enum Definition cards matching Figure 2.
pub const ENUM_CARD_HEIGHT: f32 = 36.0;
pub const ENUM_CARD_GAP: f32 = 5.0;
pub const ENUM_CARD_PADDING_X: f32 = 10.0;
pub const ENUM_CARD_PADDING_Y: f32 = 6.0;
pub const DRAG_HANDLE_WIDTH: f32 = 16.0;
pub const DRAG_HANDLE_GAP: f32 = 12.0;
pub const KEBAB_ICON_WIDTH: f32 = 20.0;
pub const KEBAB_ICON_GAP: f32 = 8.0;
pub const TRASH_ICON_WIDTH: f32 = KEBAB_ICON_WIDTH;
pub const TRASH_ICON_GAP: f32 = KEBAB_ICON_GAP;

/// Sub-tab index of the enum definition form.
pub const ENUM_DEF_SUB_TAB: usize = 0;
/// Sub-tab index of the generic Markdown document page.
pub const DOCUMENT_SUB_TAB: usize = 1;

/// Chrome the enum detail panel draws around its content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DetailSections {
    /// Draw the enum name/description title row above the content.
    pub title: bool,
    /// Draw the pinned footer with ID, usage counts, Save and Revert.
    pub footer: bool,
}

/// Which chrome sections `tab` shows.
pub const fn sections_for(tab: usize) -> DetailSections {
    match tab {
        DOCUMENT_SUB_TAB => DetailSections {
            title: false,
            footer: false,
        },
        _ => DetailSections {
            title: true,
            footer: false,
        },
    }
}

/// State for the card context menu popup (Duplicate / Delete).
#[derive(Clone, Debug)]
pub struct CardContextMenuState {
    pub target_enum_id: EnumDefId,
}

/// Computed geometry of an enum value row.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowRects {
    pub row: Rect,
    pub handle: Rect,
    pub bound_tile: Rect,
    pub color: Rect,
    pub input: Rect,
    pub delete_btn: Rect,
}

/// Pure deterministic layout for an enum value row of any width.
pub fn row_layout(rect: Rect) -> RowRects {
    let y = rect.min.y;
    let h = 32.0;
    let handle_w = 20.0;
    let tile_w = 32.0;
    let color_w = 32.0;
    let del_w = 32.0;
    let gap = 8.0;

    let handle = Rect::from_min_size(rect.min, vec2(handle_w, h));
    let bound_tile = Rect::from_min_size(Pos2::new(handle.max.x + gap, y), vec2(tile_w, h));
    let color = Rect::from_min_size(Pos2::new(bound_tile.max.x + gap, y), vec2(color_w, h));
    let delete_btn = Rect::from_min_size(Pos2::new(rect.max.x - del_w, y), vec2(del_w, h));
    let input_min_x = color.max.x + gap;
    let input_max_x = delete_btn.min.x - gap;
    let input = Rect::from_min_max(Pos2::new(input_min_x, y), Pos2::new(input_max_x, y + h));

    RowRects {
        row: rect,
        handle,
        bound_tile,
        color,
        input,
        delete_btn,
    }
}

/// Renders a standardized six-dot drag handle indicator.
pub fn draw_six_dot_handle(painter: &egui::Painter, rect: Rect, hovered: bool, t: &Tokens) {
    let dot_radius = 1.5;
    let dot_color = if hovered {
        t.ink_strong
    } else {
        t.muted.linear_multiply(0.4)
    };
    let cx = rect.center().x;
    let cy = rect.center().y;
    let dx = 3.0;
    let dy = 5.0;

    for col in [-dx, dx] {
        for row in [-dy, 0.0, dy] {
            painter.circle_filled(Pos2::new(cx + col, cy + row), dot_radius, dot_color);
        }
    }
}

/// Target to delete pending confirmation.
#[derive(Clone, Debug)]
pub enum DeleteTarget {
    Enum {
        id: EnumDefId,
        name: String,
        entity_count: usize,
        field_count: usize,
    },
    EnumValue {
        enum_id: EnumDefId,
        val_id: String,
        name: String,
    },
}

/// Transient UI and interaction state for the enum mode view.
#[derive(Clone)]
pub struct EnumViewState {
    pub search_query: String,
    pub active_sub_tab: usize,
    pub collapse_attributes: bool,
    pub collapse_values: bool,
    pub tile_picker: TilePicker,
    pub enum_drag: DragListState,
    pub value_drag: DragListState,
    pub pending_delete: Option<DeleteTarget>,
    pub conflict_modal: Option<ConflictModalState>,
    pub error_modal: Option<Vec<String>>,
    pub revert_confirm_open: bool,
    pub pending_tileset_change: Option<Option<mv_core::id::TilesetDefId>>,
    pub color_picker_val_id: Option<String>,
    pub color_picker_dragging: bool,
    pub value_uids: std::collections::HashMap<EnumDefId, Vec<u64>>,
    pub next_uid: u64,
    pub toast: Option<(String, Instant)>,
    pub cached_usage: Option<(EnumDefId, usize, usize, usize)>,
    pub more_menu_open: bool,
    pub card_context_menu: Option<CardContextMenuState>,
    pub previous_selected_enum: Option<EnumDefId>,
    pub doc_cache: DocumentCache,
    pub doc_scroll: f32,
    pub card_rects: Vec<egui::Rect>,
    pub delete_btn_rects: Vec<egui::Rect>,
    /// Scoped dock layout for the enum list panel.
    pub enum_dock_layout: WorkspaceDockLayout,
}

impl EnumViewState {
    pub fn ensure_value_uids(&mut self, enum_id: EnumDefId, count: usize) -> &[u64] {
        let next_uid = &mut self.next_uid;
        let uids = self.value_uids.entry(enum_id).or_default();
        while uids.len() < count {
            *next_uid += 1;
            uids.push(*next_uid);
        }
        if uids.len() > count {
            uids.truncate(count);
        }
        uids
    }
}

impl Default for EnumViewState {
    fn default() -> Self {
        Self {
            search_query: String::new(),
            active_sub_tab: ENUM_DEF_SUB_TAB,
            collapse_attributes: false,
            collapse_values: false,
            tile_picker: TilePicker::new(),
            enum_drag: DragListState::new(),
            value_drag: DragListState::new(),
            pending_delete: None,
            conflict_modal: None,
            error_modal: None,
            revert_confirm_open: false,
            pending_tileset_change: None,
            color_picker_val_id: None,
            color_picker_dragging: false,
            value_uids: std::collections::HashMap::new(),
            next_uid: 1000,
            toast: None,
            cached_usage: None,
            more_menu_open: false,
            card_context_menu: None,
            previous_selected_enum: None,
            doc_cache: DocumentCache::default(),
            doc_scroll: 0.0,
            card_rects: Vec::new(),
            delete_btn_rects: Vec::new(),
            enum_dock_layout: default_enum_dock_layout(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnumListAction {
    Duplicate(EnumDefId),
    Delete(EnumDefId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoreMenuAction {
    Import,
    ExportAll,
}

pub fn enum_card_menu_items(enum_id: EnumDefId) -> [MenuItem<EnumListAction>; 2] {
    [
        MenuItem::action(EnumListAction::Duplicate(enum_id), "Duplicate", Icon::Copy),
        MenuItem::destructive(EnumListAction::Delete(enum_id), "Delete", Icon::Delete),
    ]
}

pub fn draw_enum_menu(
    ui: &mut egui::Ui,
    enum_id: EnumDefId,
    action_out: &mut Option<EnumListAction>,
) {
    let items = enum_card_menu_items(enum_id);
    if let Some(act) = show_context_menu(ui, MenuAnchor::inside_ui(), &items) {
        *action_out = Some(act);
    }
}

/// Aligns shadow drafts so Save / Revert returns to clean.
pub fn sync_enum_draft_shadows(app: &mut ShellApp) {
    for draft_enum in &app.enum_draft {
        if let Some(shadow) = app.enum_drafts.get_mut(&draft_enum.id) {
            shadow.def = draft_enum.clone();
        }
    }
}

pub fn render_enum_document(ui: &mut Ui, t: &Tokens, cache: &DocumentCache, scroll: &mut f32) {
    render_document_page(
        ui,
        t,
        cache,
        scroll,
        "enum_document_scroll",
        doc("enum", "overview"),
    );
}

/// Renders the detail panel header whose tabs switch between the definition
/// form and the Markdown document.
pub fn enum_panel_header(ui: &mut Ui, t: &Tokens, active: &mut usize, labels: &[&str; 2]) -> bool {
    let tabs = [(0usize, labels[0]), (1usize, labels[1])];
    match crate::shared::ui::dock_tabs::dock_tab_header(
        ui,
        t,
        Id::new("enum_detail_panel_tabs"),
        *active,
        &tabs,
        t.bg,
    ) {
        Some(picked) => {
            *active = picked;
            true
        }
        None => false,
    }
}

pub fn card_label(ui: &mut Ui, text: &str, t: &Tokens) {
    form_label(ui, text, 100.0, t.ink);
}

/// Computes the number of entity defs and field instances using an enum.
pub fn compute_enum_usage(
    project: &mv_core::project::Project,
    enum_id: EnumDefId,
) -> (usize, usize) {
    let refs = find_enum_def_references(project, enum_id);
    let mut entity_defs = HashSet::new();
    let mut field_count = 0;

    for loc in refs {
        match loc {
            EnumReferenceLocation::EntityField { entity_id, .. } => {
                entity_defs.insert(entity_id);
                field_count += 1;
            }
            EnumReferenceLocation::EntityInstanceValue { .. } => {
                field_count += 1;
            }
        }
    }

    (entity_defs.len(), field_count)
}

#[cfg(test)]
mod sections_tests {
    use super::*;

    #[test]
    fn document_tab_draws_no_definition_chrome() {
        let sections = sections_for(DOCUMENT_SUB_TAB);
        assert!(!sections.title, "DOCUMENT must not draw the title row");
        assert!(!sections.footer, "DOCUMENT must not draw the footer");
    }

    #[test]
    fn definition_tab_draws_title_without_footer() {
        let sections = sections_for(ENUM_DEF_SUB_TAB);
        assert!(sections.title, "ENUM DEF draws the title row");
        assert!(
            !sections.footer,
            "ENUM DEF does not draw footer (auto-save enabled)"
        );
        assert_eq!(sections_for(7), sections);
    }
}
