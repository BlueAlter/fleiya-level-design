//! Transient UI state for the Layers Workspace.

use std::collections::{BTreeMap, HashSet};

use egui::{Pos2, TextureHandle};
use mv_core::auto_rules::{AutoLayerRuleDef, AutoLayerRuleGroup, ANY_NON_ZERO_PATTERN};
use mv_core::grid::Grid;
use mv_core::id::{AutoRuleGroupId, AutoRuleId, LayerDefId, TilesetDefId};
use mv_core::layer::LayerKind;
use mv_feature_layers::AutoRuleWizardPreset;

use crate::features::editor::dock_layout::{BottomDockState, DockSlotState};
use crate::shared::ui::atlas_canvas::AtlasCanvasState;
use crate::shared::ui::drag_list::DragListState;
use crate::shared::ui::markdown_document::{new_document_cache, DocumentCache};
use crate::shared::ui::tile_picker::TilePicker;
use crate::shared::ui::workspace_dock::{WorkspaceDockLayout, WorkspacePanelSpec};
use mv_ui_api::view::{PanelId, PanelWorkspaceScope};

/// Panel ID for the layer definitions list inside `PanelWorkspaceScope::LayerDefs`.
pub const LAYER_DEFS_PANEL_LIST: &str = "layer_defs_list";
/// Panel ID for the right `LAYER PREVIEW` panel inside `PanelWorkspaceScope::LayerDefs`.
pub const LAYER_DEFS_PANEL_PREVIEW: &str = "layer_preview";

/// Panel IDs isolated inside `PanelWorkspaceScope::AutoTile`.
pub const AUTO_PANEL_RULES: &str = "auto_rules";
pub const AUTO_PANEL_LAYER: &str = "auto_layer";
pub const AUTO_PANEL_GROUP_PROPS: &str = "auto_group_props";
pub const AUTO_PANEL_PREVIEW: &str = "auto_preview";
pub const AUTO_PANEL_RULE_PROPS: &str = "auto_rule_props";

/// Active tile picker session for an Auto-Rule's output tile list.
#[derive(Clone)]
pub struct AutoRuleTilePickerState {
    pub layer_id: LayerDefId,
    pub group_id: AutoRuleGroupId,
    pub rule_id: AutoRuleId,
    /// When `Some(idx)`, replaces tile slot `idx`; when `None`, appends new tile(s).
    pub replace_index: Option<usize>,
    pub picker: TilePicker,
}

/// Active workbench view inside the Center Area of the `AUTO TILE` tab.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CenterAutoMode {
    /// Edit the selected rule's pattern matrix & output tiles (LDtk Rule Editor).
    #[default]
    RuleEditor,
    /// Open the full `AUTO-LAYER RULES ASSISTANT` (mapping IntGrid & autotile slots to Tileset).
    RulesAssistant,
}

/// Active tab inside the top-left Auto-Tile panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LeftAutoTopTab {
    /// Ordered rule groups and rules.
    #[default]
    AutoRules,
}

/// Active tab inside the bottom-left Auto-Tile panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum LeftAutoBottomTab {
    /// Per-layer Exclude Tiles list referenced by rule `exclude_pattern` matrices.
    #[default]
    ExcludeTiles,
}

/// Active tab inside the top-right Auto-Tile panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RightAutoTopTab {
    /// Target Layer ComboBox + 1:1 IntGrid Value palette.
    #[default]
    AutoLayer,
    /// Group Properties (Name, Active, Optional, Color, Biome Enum, Assistant Lock).
    GroupProperties,
}

/// Active tab inside the bottom-right Auto-Tile panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RightAutoBottomTab {
    /// Live 7x7 Sandbox Preview for the selected rule only.
    #[default]
    Preview,
    /// Rule Properties for the selected rule.
    Properties,
}

/// Persistent transient state for the Center `AUTO-LAYER RULES ASSISTANT`.
#[derive(Clone)]
pub struct RulesAssistantState {
    /// Target layer definition receiving the generated group.
    pub layer_id: LayerDefId,
    /// When editing an existing wizard-generated group, holds its ID so the footer executes `ReplaceWizardGroupCommand`.
    pub editing_group_id: Option<AutoRuleGroupId>,
    /// Group name (`2. GROUP OF RULES NAME`).
    pub group_name: String,
    /// Main IntGrid value (`1. INTGRID VALUES -> Main IntGrid value`).
    pub int_grid_value: i32,
    /// Optional outer IntGrid value (`None` = Any other / Empty).
    pub outer_int_grid_value: Option<i32>,
    /// Selected preset / slot mode.
    pub preset: AutoRuleWizardPreset,
    /// Currently selected slot index inside `AUTOTILE_ASSISTANT_SLOTS` (`3. AUTO-RENDERED TILES`).
    pub selected_slot_idx: Option<usize>,
    /// Mapped tile IDs per `AUTOTILE_ASSISTANT_SLOTS` index.
    pub slot_tiles: BTreeMap<usize, u32>,
    /// Fallback sample tile IDs for quick non-slot presets.
    pub sample_tiles: Vec<u32>,
    /// `4. OPTIONS -> Allow rules to stack` (`!break_on_match`).
    pub allow_stack: bool,
    /// When true, the created group is a locked Terrain preset that cannot be unlocked/edited manually.
    pub terrain_locked: bool,
    /// Optional custom RGBA tint for the 47-tile SVG slot template preview.
    pub template_color: Option<[u8; 4]>,
    /// Optional exclude tile UID stamped into the center cell of every generated rule.
    pub exclude_uid: Option<u32>,
    /// Interactive pan/zoom canvas state for the Rules Assistant tileset atlas.
    pub atlas_canvas: AtlasCanvasState,
    /// Last tileset ID displayed in the assistant atlas (triggers auto-fit on switch).
    pub atlas_tileset_id: Option<TilesetDefId>,
    /// Cached neutral repeating background shared by the slot cards and the atlas.
    pub page_bg: Option<TextureHandle>,
}

impl RulesAssistantState {
    /// Creates a fresh assistant state seeded for `layer_id` and `default_val`.
    pub fn for_layer(layer_id: LayerDefId, default_val: i32, default_name: &str) -> Self {
        Self {
            layer_id,
            editing_group_id: None,
            group_name: default_name.to_string(),
            int_grid_value: default_val,
            outer_int_grid_value: None,
            preset: AutoRuleWizardPreset::AssistantSlots,
            selected_slot_idx: Some(5), // Center Fill selected by default
            slot_tiles: BTreeMap::new(),
            sample_tiles: vec![0, 1, 2, 3],
            allow_stack: false,
            terrain_locked: false,
            template_color: None,
            exclude_uid: None,
            atlas_canvas: AtlasCanvasState::new(),
            atlas_tileset_id: None,
            page_bg: None,
        }
    }
}

/// Transient view state for the Layers Workspace (never persisted to `Project`).
#[derive(Clone)]
pub struct LayerViewState {
    /// Currently selected layer definition in the left list.
    pub selected_layer_id: Option<LayerDefId>,
    /// Left panel search filter (matches layer name, kind, or `#tag`).
    pub search_query: String,
    /// Active detail sub-tab (`0 = LAYERS DEF`, `1 = AUTO TILE`, `2 = DOCUMENT`).
    pub active_sub_tab: usize,
    /// Open context menu `(layer_id, popup_pos)`.
    pub context_menu: Option<(LayerDefId, Pos2)>,
    /// Pending new-layer kind picker modal open flag.
    pub show_new_layer_modal: bool,
    /// Pending delete confirmation target `(id, name, non_empty_levels, placed_items)`.
    pub pending_delete: Option<(LayerDefId, String, usize, usize)>,
    /// Pending kind conversion confirmation `(layer_id, target_kind, non_empty_levels, placed_items)`.
    pub pending_kind_change: Option<(LayerDefId, LayerKind, usize, usize)>,
    /// Pending `MOVE EXISTING ENTITIES TO ANOTHER LAYER` modal `(from_layer_id, target_layer_id)`.
    pub pending_move_entities: Option<(LayerDefId, Option<LayerDefId>)>,
    /// Pending `BAKE AUTO-LAYER` modal target layer ID.
    pub pending_bake_auto: Option<LayerDefId>,
    /// Error banner message, if any.
    pub error_message: Option<String>,
    /// Cached markdown state for the `DOCUMENT` sub-tab.
    pub doc_cache: DocumentCache,
    /// Vertical scroll offset for the `DOCUMENT` sub-tab.
    pub doc_scroll: f32,
    /// Collapse state of `GENERAL LAYER SETTINGS`.
    pub collapse_settings: bool,
    /// Collapse state of `DISPLAY OPTIONS`.
    pub collapse_visual: bool,
    /// Collapse state of `<TYPE> SETTINGS`.
    pub collapse_kind_config: bool,
    /// Drag reorder state for IntGrid value rows.
    pub intgrid_drag: DragListState,
    /// Active tile picker for an IntGrid value icon `(layer_id, value_index, TilePicker)`.
    pub intgrid_tile_picker: Option<(LayerDefId, usize, TilePicker)>,

    // --- Auto-Tile Tab State ---
    /// Active center area mode (`RuleEditor` vs `RulesAssistant`).
    pub center_auto_mode: CenterAutoMode,
    /// Assistant configuration when `center_auto_mode == CenterAutoMode::RulesAssistant`.
    pub assistant: RulesAssistantState,
    /// Currently selected rule group in the `AUTO TILE` tab.
    pub selected_group_id: Option<AutoRuleGroupId>,
    /// Currently selected rule in the `AUTO TILE` tab.
    pub selected_rule_id: Option<AutoRuleId>,
    /// Rule currently hovered or selected for purple sandbox highlight.
    pub hovered_rule_id: Option<AutoRuleId>,
    /// Collapsed auto-rule group IDs.
    pub collapsed_rule_groups: HashSet<AutoRuleGroupId>,
    /// Active IntGrid condition painted into the pattern matrix (`1..` or `ANY_NON_ZERO_PATTERN` or `GROUP_PATTERN_BASE + uid`).
    pub pattern_brush_value: i32,
    /// Drag reorder state for rule groups.
    pub rule_group_drag: DragListState,
    /// Drag reorder state for rules inside the selected group.
    pub rule_drag: DragListState,
    /// Active tile picker modal for picking/overriding rule output tiles.
    pub auto_tile_picker: Option<AutoRuleTilePickerState>,
    /// Scoped dock layout governing draggable panels inside the `AUTO TILE` workspace.
    pub auto_dock_layout: WorkspaceDockLayout,
    /// Scoped dock layout governing draggable left/right panels in the `LAYERS DEF` workspace.
    pub layer_defs_dock_layout: WorkspaceDockLayout,
    /// Whether the `[x] Render` toggle renders auto-tiled output in Live Sandbox.
    pub show_render_preview: bool,
    /// Whether the green `Enable help` strip is expanded in the Rule Pattern Editor.
    pub show_rule_help: bool,
    /// Live 7x7 mini sandbox IntGrid used to preview Auto-Tile evaluation in real time.
    pub sandbox_grid: Grid<i32>,
    /// Seed used for live sandbox Auto-Tile evaluation.
    pub sandbox_seed: u64,
    /// Active biome filter tags simulated in the live sandbox preview.
    pub sandbox_biomes_text: String,
    /// IntGrid value painted on left-click in the live sandbox preview.
    pub sandbox_paint_value: i32,
    /// Active tab in the top-left Auto-Tile panel.
    pub left_auto_top_tab: LeftAutoTopTab,
    /// Active tab in the bottom-left Auto-Tile panel.
    pub left_auto_bottom_tab: LeftAutoBottomTab,
    /// Active tab in the top-right Auto-Tile panel.
    pub right_auto_top_tab: RightAutoTopTab,
    /// Active tab in the bottom-right Auto-Tile panel.
    pub right_auto_bottom_tab: RightAutoBottomTab,
    /// Active exclude tile UID painted onto rule pattern cells (`Some` = exclude paint mode).
    pub active_exclude_uid: Option<u32>,
    /// Selected exclude tile card UID in the `EXCLUDE TILES` panel.
    pub selected_exclude_uid: Option<u32>,
    /// Drag reorder state for exclude tile items.
    pub exclude_drag: DragListState,
    /// Exclude tile UID whose color picker modal is currently open.
    pub exclude_color_modal: Option<u32>,
    /// Active multi-select `TilePicker` session for an exclude tile item `(layer_id, uid, picker)`.
    pub exclude_tile_picker: Option<(LayerDefId, u32, TilePicker)>,
    /// Currently active tileset ID in the `AUTO TILE` tab (for multi-tileset layers).
    pub active_auto_tileset_id: Option<mv_core::id::TilesetDefId>,
    /// Layer ID whose `Select Tilesets` modal dialog is currently open.
    pub multi_tileset_modal: Option<LayerDefId>,
    /// Search query inside the `Select Tilesets` modal left panel.
    pub multi_tileset_search: String,
    /// Pending confirmation to remove a tileset that still has tiles used in the layer `(layer_id, tileset_id, usage_count)`.
    pub pending_remove_tileset: Option<(LayerDefId, mv_core::id::TilesetDefId, usize)>,
    /// Layer ID whose IntGrid `Values interface icons` multi-tileset dialog is open.
    pub intgrid_icons_tileset_modal: Option<LayerDefId>,
    /// Search query inside the IntGrid interface-icons tileset dialog.
    pub intgrid_icons_tileset_search: String,
    /// Group currently being renamed inline in the left `AUTO RULES` panel.
    pub renaming_group_id: Option<AutoRuleGroupId>,
    /// Transient text buffer for inline group renaming.
    pub group_rename_buf: String,
    /// Clipboard buffer for rule group copy/cut/paste.
    pub copied_rule_group: Option<AutoLayerRuleGroup>,
    pub copied_exclude_tile: Option<mv_core::auto_rules::ExcludeTileDef>,
    /// Clipboard buffer for individual rule copy/cut/paste.
    pub copied_rule: Option<AutoLayerRuleDef>,
    /// Group ID whose color picker modal is open.
    pub group_color_modal: Option<AutoRuleGroupId>,
    /// Group ID whose batch out-of-bounds modal is open.
    pub group_oob_modal: Option<AutoRuleGroupId>,
    /// Group ID whose "Duplicate and Remap" modal is open.
    pub group_remap_modal: Option<(AutoRuleGroupId, i32, i32)>,
    /// TilePicker state for assigning a group icon `(group_id, picker)`.
    pub group_icon_picker: Option<(AutoRuleGroupId, TilePicker)>,
    /// Symmetrical min/max link toggle for random X offset.
    pub offset_link_x: bool,
    /// Symmetrical min/max link toggle for random Y offset.
    pub offset_link_y: bool,
}

impl Default for LayerViewState {
    fn default() -> Self {
        let mut sandbox_grid = Grid::new(7, 7, 0);
        for y in 2..=4 {
            for x in 2..=4 {
                let _ = sandbox_grid.set(x, y, 1);
            }
        }
        Self {
            selected_layer_id: None,
            search_query: String::new(),
            active_sub_tab: 0,
            context_menu: None,
            show_new_layer_modal: false,
            pending_delete: None,
            pending_kind_change: None,
            pending_move_entities: None,
            pending_bake_auto: None,
            error_message: None,
            doc_cache: new_document_cache(),
            doc_scroll: 0.0,
            collapse_settings: false,
            collapse_visual: true,
            collapse_kind_config: false,
            intgrid_drag: DragListState::new(),
            intgrid_tile_picker: None,
            center_auto_mode: CenterAutoMode::RuleEditor,
            assistant: RulesAssistantState::for_layer(LayerDefId(0), 1, "AutoTerrain"),
            selected_group_id: None,
            selected_rule_id: None,
            hovered_rule_id: None,
            collapsed_rule_groups: HashSet::new(),
            pattern_brush_value: ANY_NON_ZERO_PATTERN,
            rule_group_drag: DragListState::new(),
            rule_drag: DragListState::new(),
            auto_tile_picker: None,
            auto_dock_layout: default_auto_dock_layout(),
            layer_defs_dock_layout: default_layer_defs_dock_layout(),
            show_render_preview: true,
            show_rule_help: false,
            sandbox_grid,
            sandbox_seed: 1,
            sandbox_biomes_text: String::new(),
            sandbox_paint_value: 1,
            left_auto_top_tab: LeftAutoTopTab::AutoRules,
            left_auto_bottom_tab: LeftAutoBottomTab::ExcludeTiles,
            right_auto_top_tab: RightAutoTopTab::AutoLayer,
            right_auto_bottom_tab: RightAutoBottomTab::Preview,
            active_exclude_uid: None,
            selected_exclude_uid: None,
            exclude_drag: DragListState::new(),
            exclude_color_modal: None,
            exclude_tile_picker: None,
            active_auto_tileset_id: None,
            multi_tileset_modal: None,
            multi_tileset_search: String::new(),
            pending_remove_tileset: None,
            intgrid_icons_tileset_modal: None,
            intgrid_icons_tileset_search: String::new(),
            renaming_group_id: None,
            group_rename_buf: String::new(),
            copied_rule_group: None,
            copied_exclude_tile: None,
            copied_rule: None,
            group_color_modal: None,
            group_oob_modal: None,
            group_remap_modal: None,
            group_icon_picker: None,
            offset_link_x: true,
            offset_link_y: true,
        }
    }
}

impl LayerViewState {
    /// Selects a layer definition and clears per-layer transient selections/popups.
    pub fn select_layer(&mut self, id: LayerDefId) {
        if self.selected_layer_id != Some(id) {
            self.selected_layer_id = Some(id);
            self.context_menu = None;
            self.pending_delete = None;
            self.pending_kind_change = None;
            self.pending_move_entities = None;
            self.pending_bake_auto = None;
            self.intgrid_tile_picker = None;
            self.intgrid_icons_tileset_modal = None;
            self.intgrid_icons_tileset_search.clear();
            self.selected_group_id = None;
            self.selected_rule_id = None;
            self.hovered_rule_id = None;
            self.auto_tile_picker = None;
            self.active_exclude_uid = None;
            self.selected_exclude_uid = None;
            self.exclude_color_modal = None;
            self.exclude_tile_picker = None;
            self.center_auto_mode = CenterAutoMode::RuleEditor;
        }
    }
}

/// Builds the default [`WorkspaceDockLayout`] strictly scoped to [`PanelWorkspaceScope::AutoTile`].
pub fn default_auto_dock_layout() -> WorkspaceDockLayout {
    let specs = vec![
        WorkspacePanelSpec::new(
            AUTO_PANEL_RULES,
            "AUTO RULES",
            PanelWorkspaceScope::AutoTile,
            true,
        ),
        WorkspacePanelSpec::new(
            AUTO_PANEL_LAYER,
            "Auto Layer",
            PanelWorkspaceScope::AutoTile,
            true,
        ),
        WorkspacePanelSpec::new(
            AUTO_PANEL_GROUP_PROPS,
            "Group Properties",
            PanelWorkspaceScope::AutoTile,
            true,
        ),
        WorkspacePanelSpec::new(
            AUTO_PANEL_PREVIEW,
            "Preview",
            PanelWorkspaceScope::AutoTile,
            true,
        ),
        WorkspacePanelSpec::new(
            AUTO_PANEL_RULE_PROPS,
            "Properties",
            PanelWorkspaceScope::AutoTile,
            true,
        ),
    ];
    WorkspaceDockLayout::new(
        PanelWorkspaceScope::AutoTile,
        specs,
        DockSlotState::new(
            vec![PanelId::new(AUTO_PANEL_RULES)],
            Some(PanelId::new(AUTO_PANEL_RULES)),
        ),
        DockSlotState::new(
            vec![
                PanelId::new(AUTO_PANEL_LAYER),
                PanelId::new(AUTO_PANEL_GROUP_PROPS),
            ],
            Some(PanelId::new(AUTO_PANEL_LAYER)),
        ),
        DockSlotState::new(
            vec![
                PanelId::new(AUTO_PANEL_PREVIEW),
                PanelId::new(AUTO_PANEL_RULE_PROPS),
            ],
            Some(PanelId::new(AUTO_PANEL_PREVIEW)),
        ),
        BottomDockState::new(Vec::new(), None),
    )
}

/// Builds the default [`WorkspaceDockLayout`] strictly scoped to [`PanelWorkspaceScope::LayerDefs`].
pub fn default_layer_defs_dock_layout() -> WorkspaceDockLayout {
    let specs = vec![
        WorkspacePanelSpec::new(
            LAYER_DEFS_PANEL_LIST,
            "LAYER DEFINITIONS",
            PanelWorkspaceScope::LayerDefs,
            true,
        ),
        WorkspacePanelSpec::new(
            LAYER_DEFS_PANEL_PREVIEW,
            "LAYER PREVIEW",
            PanelWorkspaceScope::LayerDefs,
            true,
        ),
    ];
    WorkspaceDockLayout::new(
        PanelWorkspaceScope::LayerDefs,
        specs,
        DockSlotState::new(
            vec![PanelId::new(LAYER_DEFS_PANEL_LIST)],
            Some(PanelId::new(LAYER_DEFS_PANEL_LIST)),
        ),
        DockSlotState::new(
            vec![PanelId::new(LAYER_DEFS_PANEL_PREVIEW)],
            Some(PanelId::new(LAYER_DEFS_PANEL_PREVIEW)),
        ),
        DockSlotState::new(Vec::new(), None),
        BottomDockState::new(Vec::new(), None),
    )
}
