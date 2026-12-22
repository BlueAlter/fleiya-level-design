//! Central shell application managing docking layout, menu, status bar, and document tabs.

use egui::{CentralPanel, Id, Panel, Ui};
use egui_dock::{DockArea, DockState};
use glam::IVec2;
use mv_core::command::{Command, DocKind, UndoStack};
use mv_core::defs::EnumDef;
use mv_core::project::Project;
use mv_ui_api::events::EditorEvent;
use mv_ui_api::registry::Registry;
use mv_ui_api::view::DocumentView;
use std::collections::HashMap;
use std::path::PathBuf;

use crate::features::editor::console::{BoundedRingBuffer, ConsolePanel, SharedRingBuffer};
use crate::features::editor::dock_layout::{DockSlotLocation, ShellDockLayout};
use crate::features::world::doc_tab_viewer::DocTabViewer;
use crate::shared::assets::ShellAssetService;
use crate::shared::file_dialog::{
    normalize_project_path, FileDialogHandle, FileDialogOutcome, FileDialogService,
    NativeFileDialogService,
};
use mv_canvas::theme::{self, ThemeSelection};
use mv_ui_api::session::SessionState;
use std::sync::Arc;

/// Which action a pending file dialog will perform when it completes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FileDialogAction {
    OpenProject,
    SaveProjectAs,
    NewProject,
}

/// Derives a non-zero IID seed for a real project created from the launcher.
///
/// `SystemTime` lives only in the shell; `mv_core` stays wall-clock-free. The
/// process-local counter and PID keep two projects created in the same
/// nanosecond from sharing an IID sequence.
fn fresh_iid_seed() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = u64::from(std::process::id());
    let seed = nanos ^ pid.rotate_left(17) ^ seq.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    if seed == 0 {
        1
    } else {
        seed
    }
}

/// A file dialog whose worker thread has not reported back yet.
struct PendingFileDialog {
    action: FileDialogAction,
    handle: FileDialogHandle,
}

/// Active draft copy of enum definition being edited, keyed per enum id.
#[derive(Clone, Debug, PartialEq)]
pub struct EnumDraft {
    pub def: EnumDef,
    pub tile_rects: HashMap<String, crate::shared::ui::tile_bounds::TileRect>,
    pub revision: u64,
    pub saved_revision: u64,
}

impl EnumDraft {
    pub fn new(def: EnumDef) -> Self {
        Self {
            def,
            tile_rects: HashMap::new(),
            revision: 0,
            saved_revision: 0,
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.revision != self.saved_revision
    }
}

/// Active TilePicker modal payload for an entity instance `Tile` / `Array<Tile>` field.
pub type EntityFieldTilePickerState = (
    mv_core::id::LevelId,
    Vec<mv_core::id::EntityId>,
    String,
    Option<usize>,
    crate::shared::ui::tile_picker::TilePicker,
);

/// Main application shell orchestrating panels, document tabs, commands, and layout.
pub struct ShellApp {
    /// Active project data model.
    pub project: Project,
    /// Path on disk where project was loaded/saved, if any.
    pub project_path: Option<PathBuf>,
    /// Global command undo/redo stack.
    pub undo_stack: UndoStack,
    /// Registry of feature providers, panels, and document factories.
    pub registry: Registry,
    /// Docking state for central document tabs.
    pub dock_state: DockState<DocKind>,
    /// Active open document views keyed by document kind.
    pub open_documents: HashMap<DocKind, Box<dyn DocumentView>>,
    /// Layout configuration for left, right, and bottom panel docks.
    pub dock_layout: ShellDockLayout,
    /// Queue of editor events emitted during frame rendering.
    pub events: Vec<EditorEvent>,
    /// Queue of commands submitted for execution during frame rendering.
    pub pending_commands: Vec<Box<dyn Command>>,
    /// Shared session state readable by panels, tools, and inspector sections.
    pub session: SessionState,
    /// Asset and texture service.
    pub assets: Arc<ShellAssetService>,
    /// Current status bar notification message.
    pub status_message: String,
    /// Active cursor grid position shown in status bar.
    pub cursor_grid_pos: Option<IVec2>,
    /// Current canvas zoom level (1.0 = 100%).
    pub zoom_level: f32,
    /// Tracks if there are unsaved modifications.
    pub is_dirty: bool,
    /// Selected appearance family and mode.
    pub theme_selection: ThemeSelection,
    /// Shared console log ring buffer.
    pub console_buffer: SharedRingBuffer,
    /// Last recorded bounding rect of the central document area.
    pub last_central_rect: Option<egui::Rect>,
    /// Backend used to request native file dialogs.
    file_dialogs: Arc<dyn FileDialogService>,
    /// File dialogs waiting for a user decision.
    pending_file_dialogs: Vec<PendingFileDialog>,
    /// Project name captured before opening the Save dialog for New Project.
    pending_new_project_name: Option<String>,
    /// Top-level active editor mode (Editor or Enums).
    pub active_mode: crate::features::editor::app_mode::AppMode,
    /// Startup project launcher overlay state.
    pub launcher: crate::features::project::launcher::LauncherState,
    /// Active draft copies of enum definitions keyed per EnumDefId.
    pub enum_drafts: HashMap<mv_core::id::EnumDefId, EnumDraft>,
    /// Last saved copies of enum definitions keyed per EnumDefId.
    pub enum_saved_defs: HashMap<mv_core::id::EnumDefId, EnumDef>,
    /// Last saved copy of enum definitions.
    pub enum_saved: Vec<EnumDef>,
    /// Active draft copy of enum definitions being edited.
    pub enum_draft: Vec<EnumDef>,
    /// Revision counter for saved enums.
    pub enum_saved_revision: u64,
    /// Revision counter for draft enums.
    pub enum_draft_revision: u64,
    /// Mapping of enum id to chosen icon tileset id.
    pub enum_tileset_map: HashMap<mv_core::id::EnumDefId, mv_core::id::TilesetDefId>,
    /// Whether there are unsaved enum modifications (legacy flag).
    pub enum_unsaved: bool,
    /// Whether to show the prompt on closing with unsaved enum changes.
    pub show_unsaved_close_dialog: bool,
    /// Whether the floating layer definitions window is open.
    pub show_layer_window: bool,
    /// Whether the floating entity definitions window is open.
    pub show_entities_window: bool,
    /// View state for the Layers workspace.
    pub layer_view_state: crate::features::layers::state::LayerViewState,
    /// View state for the Entities workspace.
    pub entity_view_state: crate::features::entities::state::EntityViewState,
    /// View state for the Tilesets workspace.
    pub tileset_view_state: crate::features::tileset::state::TilesetViewState,
    /// Whether the floating enum definitions window is open.
    pub show_enum_window: bool,
    /// Currently focused layer definition in the Layer window.
    pub selected_layer_def: Option<mv_core::id::LayerDefId>,
    /// Currently focused entity definition in the Entities window.
    pub selected_entity_def: Option<mv_core::id::EntityDefId>,
    /// Currently focused tileset definition in the Tileset window.
    pub selected_tileset_def: Option<mv_core::id::TilesetDefId>,
    /// Currently focused enum definition in the Enum window.
    pub selected_enum_def: Option<mv_core::id::EnumDefId>,
    /// Pending delete action for Enum definitions window.
    pub pending_enum_delete: Option<crate::features::enums::window::PendingDeleteModal>,
    /// Active TilePicker modal for an entity instance `Tile` / `Array<Tile>` field.
    pub entity_field_tile_picker: Option<EntityFieldTilePickerState>,
    /// Mapping of (EnumDefId, EnumValueId) to TileRect multi-tile selections (draft).
    pub enum_value_tile_rects:
        HashMap<(mv_core::id::EnumDefId, String), crate::shared::ui::tile_bounds::TileRect>,
    /// Saved copy of enum value tile rects for revert/save parity.
    pub enum_saved_tile_rects:
        HashMap<(mv_core::id::EnumDefId, String), crate::shared::ui::tile_bounds::TileRect>,
    /// Persisted application preferences (theme, shortcuts, canvas/system options).
    pub preferences: mv_io::AppPreferences,
    /// Optional disk path where user preferences are persisted.
    pub preferences_path: Option<PathBuf>,
    /// State for the `LEVEL CUSTOM FIELDS` modal editor.
    pub level_fields_modal: crate::features::editor::level_fields_modal::LevelFieldsModalState,
    /// View state for the Settings workspace.
    pub settings_view_state: crate::features::settings::state::SettingsViewState,
    /// Last egui frame timestamp (seconds) when auto-save ran.
    last_auto_save_time: f64,
}

impl Default for ShellApp {
    fn default() -> Self {
        Self::new(Project::new("Mapveil Level Design"))
    }
}

impl ShellApp {
    /// Creates a new shell instance for a given project with a default console buffer.
    pub fn new(project: Project) -> Self {
        let buffer = SharedRingBuffer::new(BoundedRingBuffer::DEFAULT_CAPACITY);
        Self::new_with_console(project, buffer)
    }

    /// Creates a shell instance with default project and specified console buffer.
    pub fn from_console(console_buffer: SharedRingBuffer) -> Self {
        Self::new_with_console(Project::new("Mapveil Level Design"), console_buffer)
    }

    /// Creates a new shell instance using an existing console ring buffer.
    pub fn new_with_console(project: Project, console_buffer: SharedRingBuffer) -> Self {
        let mut registry = Registry::new();
        registry.register_panel(Box::new(ConsolePanel::new(console_buffer.clone())));
        registry.register_panel(Box::new(crate::features::project::ProjectPanel::new()));

        mv_feature_level::register(&mut registry);
        mv_feature_tileset::register(&mut registry);
        mv_feature_layers::register(&mut registry);
        mv_feature_enums::register(&mut registry);
        mv_feature_entities::register(&mut registry);
        mv_feature_world::register(&mut registry);

        registry.register_panel(Box::new(
            crate::features::tileset::panel::CombinedTilesetPanel::new(),
        ));
        registry.register_panel(Box::new(
            crate::features::editor::inspector_panel::InspectorPanel::new(),
        ));

        let assets = Arc::new(ShellAssetService::new());

        let enum_saved = project.defs.enums.clone();
        let enum_draft = project.defs.enums.clone();

        let mut enum_drafts = HashMap::new();
        let mut enum_saved_defs = HashMap::new();
        for def in &project.defs.enums {
            enum_drafts.insert(def.id, EnumDraft::new(def.clone()));
            enum_saved_defs.insert(def.id, def.clone());
        }

        Self {
            project,
            project_path: None,
            undo_stack: UndoStack::new(),
            registry,
            dock_state: DockState::new(Vec::new()),
            open_documents: HashMap::new(),
            dock_layout: ShellDockLayout::default(),
            events: Vec::new(),
            pending_commands: Vec::new(),
            session: SessionState::default(),
            assets,
            status_message: "Ready".to_string(),
            cursor_grid_pos: None,
            zoom_level: 1.0,
            is_dirty: false,
            theme_selection: ThemeSelection::DEFAULT,
            console_buffer,
            last_central_rect: None,
            file_dialogs: Arc::new(NativeFileDialogService::new()),
            pending_file_dialogs: Vec::new(),
            pending_new_project_name: None,
            active_mode: crate::features::editor::app_mode::AppMode::Editor,
            launcher: crate::features::project::launcher::LauncherState::default(),
            enum_drafts,
            enum_saved_defs,
            enum_saved,
            enum_draft,
            enum_saved_revision: 0,
            enum_draft_revision: 0,
            enum_tileset_map: HashMap::new(),
            enum_unsaved: false,
            show_unsaved_close_dialog: false,
            show_layer_window: false,
            show_entities_window: false,
            layer_view_state: Default::default(),
            entity_view_state: Default::default(),
            tileset_view_state: Default::default(),
            show_enum_window: false,
            selected_layer_def: None,
            selected_entity_def: None,
            selected_tileset_def: None,
            selected_enum_def: None,
            pending_enum_delete: None,
            entity_field_tile_picker: None,
            enum_value_tile_rects: HashMap::new(),
            enum_saved_tile_rects: HashMap::new(),
            preferences: mv_io::AppPreferences::default(),
            preferences_path: None,
            level_fields_modal: Default::default(),
            settings_view_state: Default::default(),
            last_auto_save_time: 0.0,
        }
    }

    /// Retrieves the `TileRect` for an enum value, with backward compatibility for old data (single tile read as 1x1).
    pub fn get_enum_value_tile_rect(
        &self,
        enum_id: mv_core::id::EnumDefId,
        val_id: &str,
        tile: Option<&mv_core::layer::TileRef>,
        cols: u32,
    ) -> Option<crate::shared::ui::tile_bounds::TileRect> {
        if let Some(rect) = self
            .enum_value_tile_rects
            .get(&(enum_id, val_id.to_string()))
            .copied()
        {
            return Some(rect);
        }
        tile.map(|tr| {
            let col = tr.tile_id.checked_rem(cols).unwrap_or(0);
            let row = tr.tile_id.checked_div(cols).unwrap_or(0);
            crate::shared::ui::tile_bounds::TileRect::single(col, row)
        })
    }

    /// Access to the console ring buffer.
    pub fn console_buffer(&self) -> &SharedRingBuffer {
        &self.console_buffer
    }

    /// Ensures an EnumDraft exists for the given ID and returns a mutable reference.
    pub fn ensure_enum_draft(&mut self, enum_id: mv_core::id::EnumDefId) -> &mut EnumDraft {
        if !self.enum_drafts.contains_key(&enum_id) {
            let def = self
                .enum_draft
                .iter()
                .find(|e| e.id == enum_id)
                .cloned()
                .or_else(|| {
                    self.project
                        .defs
                        .enums
                        .iter()
                        .find(|e| e.id == enum_id)
                        .cloned()
                })
                .unwrap_or_else(|| EnumDef::new(enum_id, format!("Enum_{}", enum_id.0)));
            let mut draft = EnumDraft::new(def);
            for ((eid, vid), rect) in &self.enum_value_tile_rects {
                if *eid == enum_id {
                    draft.tile_rects.insert(vid.clone(), *rect);
                }
            }
            self.enum_drafts.insert(enum_id, draft);
        }
        self.enum_drafts.get_mut(&enum_id).unwrap()
    }

    /// Gets an immutable reference to the EnumDraft for the given EnumDefId.
    pub fn get_enum_draft(&self, enum_id: mv_core::id::EnumDefId) -> Option<&EnumDraft> {
        self.enum_drafts.get(&enum_id)
    }

    /// Checks if the draft for a specific enum is dirty (modified since last save).
    pub fn is_enum_draft_dirty(&self, enum_id: mv_core::id::EnumDefId) -> bool {
        if let Some(draft) = self.enum_drafts.get(&enum_id) {
            if draft.is_dirty() {
                return true;
            }
            if let Some(saved) = self.enum_saved_defs.get(&enum_id) {
                if draft.def != *saved {
                    return true;
                }
            }
        }
        if let Some(draft_def) = self.enum_draft.iter().find(|e| e.id == enum_id) {
            if let Some(saved_def) = self.enum_saved.iter().find(|e| e.id == enum_id) {
                if draft_def != saved_def {
                    return true;
                }
            }
        }
        false
    }

    /// Whether there are unsaved enum modifications between draft and saved.
    pub fn enum_is_dirty(&self) -> bool {
        if let Some(sel_id) = self.selected_enum_def {
            self.is_enum_draft_dirty(sel_id)
        } else {
            self.enum_drafts.values().any(|d| d.is_dirty())
                || self.enum_draft_revision != self.enum_saved_revision
        }
    }

    /// Number of unsaved enum modifications.
    pub fn unsaved_changes_count(&self) -> u64 {
        self.enum_draft_revision
            .saturating_sub(self.enum_saved_revision)
    }

    /// Resolves the width and height of a tileset's image asset.
    pub fn resolve_tileset_image_size(&self, id: mv_core::id::TilesetDefId) -> Option<(u32, u32)> {
        let ts = self.project.defs.tileset(id)?;
        let full_path = self.assets.resolve_path(&ts.path);
        if full_path.exists() {
            if let Some(dims) = crate::features::enums::file::read_png_dimensions(&full_path) {
                return Some(dims);
            }
        }
        let candidate_paths = [
            std::path::PathBuf::from(&ts.path),
            std::path::PathBuf::from("examples/sample_project").join(&ts.path),
            std::path::PathBuf::from("examples").join(&ts.path),
        ];
        for p in &candidate_paths {
            if p.exists() {
                if let Some(dims) = crate::features::enums::file::read_png_dimensions(p) {
                    return Some(dims);
                }
            }
        }
        Some((256, 256))
    }

    /// Duplicates an enum definition and places it directly below the original.
    pub fn duplicate_enum(
        &mut self,
        original_id: mv_core::id::EnumDefId,
    ) -> Option<mv_core::id::EnumDefId> {
        let orig_idx = self.enum_draft.iter().position(|e| e.id == original_id)?;
        let orig = self.enum_draft[orig_idx].clone();

        let base_name = &orig.name;
        let mut candidate_name = format!("{base_name}_Copy");
        let mut counter = 2;
        while self.enum_draft.iter().any(|e| e.name == candidate_name) {
            candidate_name = format!("{base_name}_Copy{counter}");
            counter += 1;
        }

        let next_id =
            mv_core::id::EnumDefId(self.enum_draft.iter().map(|e| e.id.0).max().unwrap_or(0) + 1);

        let mut dup_def = orig;
        dup_def.id = next_id;
        dup_def.name = candidate_name;

        self.enum_draft.insert(orig_idx + 1, dup_def);

        // Copy tileset mapping
        if let Some(ts_id) = self.enum_tileset_map.get(&original_id).copied() {
            self.enum_tileset_map.insert(next_id, ts_id);
        }

        self.selected_enum_def = Some(next_id);
        self.enum_draft_revision += 1;
        Some(next_id)
    }

    /// Read-only access to registry.
    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// Mutable access to registry for feature registration.
    pub fn registry_mut(&mut self) -> &mut Registry {
        &mut self.registry
    }

    /// Read-only access to the loaded project model.
    pub fn project(&self) -> &Project {
        &self.project
    }

    /// Mutable access to the project model.
    pub fn project_mut(&mut self) -> &mut Project {
        &mut self.project
    }

    /// Read-only access to shared session state.
    pub fn session(&self) -> &SessionState {
        &self.session
    }

    /// Mutable access to shared session state.
    pub fn session_mut(&mut self) -> &mut SessionState {
        &mut self.session
    }

    /// Returns true if there are uncommitted or unsaved changes.
    pub fn is_dirty(&self) -> bool {
        self.is_dirty
    }

    /// Applies a new appearance selection immediately.
    pub fn set_theme(&mut self, ctx: &egui::Context, selection: impl Into<ThemeSelection>) {
        let selection = selection.into();
        self.theme_selection = selection;
        self.preferences.appearance.theme_family =
            crate::features::settings::theme::theme_family_pref(selection.family);
        self.preferences.appearance.theme =
            crate::features::settings::theme::theme_pref_from_mode(selection.mode);
        theme::apply(ctx, selection);
        self.save_preferences();
    }

    /// Loads user preferences from the OS config directory and applies them.
    pub fn init_preferences(&mut self, ctx: &egui::Context) {
        let path = mv_io::default_preferences_path();
        if let Some(ref p) = path {
            self.preferences = mv_io::load_preferences_or_default(p);
        }
        self.preferences_path = path;
        if let Some(loaded_layout) = Self::load_editor_layout(self.preferences_path.as_deref()) {
            self.dock_layout = loaded_layout;
        } else if let Some(mem_layout) = ShellDockLayout::load_from_memory(ctx) {
            self.dock_layout = mem_layout;
        }
        self.apply_preferences(ctx);
        self.active_mode = match self.preferences.general.default_workspace {
            mv_io::WorkspaceStartupMode::Editor => {
                if self.preferences.general.enable_editor_workspace {
                    crate::features::editor::app_mode::AppMode::Editor
                } else {
                    crate::features::editor::app_mode::AppMode::Enums
                }
            }
            mv_io::WorkspaceStartupMode::Enums => crate::features::editor::app_mode::AppMode::Enums,
            mv_io::WorkspaceStartupMode::Layers => {
                crate::features::editor::app_mode::AppMode::Layers
            }
            mv_io::WorkspaceStartupMode::Entities => {
                crate::features::editor::app_mode::AppMode::Entities
            }
            mv_io::WorkspaceStartupMode::Tilesets => {
                crate::features::editor::app_mode::AppMode::Tilesets
            }
            mv_io::WorkspaceStartupMode::Settings => {
                crate::features::editor::app_mode::AppMode::Settings
            }
        };
    }

    /// Applies current [`Self::preferences`] values to the active egui context and editor services.
    pub fn apply_preferences(&mut self, ctx: &egui::Context) {
        let selection = crate::features::settings::theme::theme_selection_from_prefs(
            self.preferences.appearance.theme_family,
            self.preferences.appearance.theme,
        );
        self.theme_selection = selection;
        theme::apply(ctx, selection);

        let scale = self.preferences.appearance.ui_scale.clamp(0.75, 2.0);
        if (ctx.zoom_factor() - scale).abs() > f32::EPSILON {
            ctx.set_zoom_factor(scale);
        }

        mv_ui_api::i18n::set_language(&self.preferences.general.language);
    }

    /// Applies saved toolbar canvas toggles (`preferences.canvas`) to a newly opened document view.
    pub fn apply_canvas_prefs_to_doc<D: mv_ui_api::view::DocumentView>(
        prefs: &mv_io::CanvasPreferences,
        project: &mv_core::project::Project,
        doc: &mut D,
    ) {
        use mv_ui_api::view::CanvasViewCommand;
        let Some(info) = doc.canvas_view() else {
            return;
        };
        if info.grid_visible != prefs.show_grid_by_default {
            doc.handle_canvas_command(CanvasViewCommand::ToggleGrid, project);
        }
        if info.grid_snap != prefs.snap_to_grid_by_default {
            doc.handle_canvas_command(CanvasViewCommand::ToggleSnap, project);
        }
        if info.intgrid_overlay != prefs.show_intgrid_overlay {
            doc.handle_canvas_command(CanvasViewCommand::ToggleIntGridOverlay, project);
        }
        if info.collisions_visible != prefs.show_collisions {
            doc.handle_canvas_command(CanvasViewCommand::ToggleCollisions, project);
        }
        if info.auto_rules_visible != prefs.show_auto_rules {
            doc.handle_canvas_command(CanvasViewCommand::ToggleAutoRules, project);
        }
    }

    /// Persists [`Self::preferences`] to [`Self::preferences_path`] when configured.
    pub fn save_preferences(&mut self) {
        if let Some(ref path) = self.preferences_path {
            if let Err(err) = mv_io::save_preferences(&self.preferences, path) {
                tracing::error!(path = %path.display(), error = %err, "Failed to save preferences");
                self.status_message = format!("Failed to save preferences: {err}");
            }
        }
    }

    /// Saves `dock_layout` to disk alongside `preferences.json` and records open tabs.
    pub fn save_editor_layout(&mut self) {
        if let Some(path) = self
            .preferences_path
            .as_deref()
            .and_then(|p| p.parent())
            .map(|dir| dir.join("editor_layout.json"))
        {
            if let Err(err) = mv_io::save_editor_layout_file(&self.dock_layout, &path) {
                tracing::warn!("Failed to save editor layout: {err}");
            }
        }
        self.save_project_session_tabs();
    }

    /// Snapshots open editor tabs and the active tab for the current project into preferences.
    pub fn save_project_session_tabs(&mut self) {
        let Some(key) = self.project_path.as_ref().map(|p| p.display().to_string()) else {
            return;
        };
        let active_doc = self.resolve_active_document();
        let mut tabs = Vec::new();
        let mut active_index = None;
        for (_, doc_kind) in self.dock_state.iter_all_tabs() {
            let (kind_str, id) = match doc_kind {
                DocKind::Level(lid) => ("level", lid.0),
                DocKind::IsolatedLevel(lid) => ("isolated_level", lid.0),
                DocKind::World(wid) => ("world", wid.0),
                _ => continue,
            };
            let (in_world_mode, active_level_id) = self
                .open_documents
                .get(doc_kind)
                .and_then(|v| {
                    v.as_any().and_then(|a| {
                        a.downcast_ref::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>()
                    })
                })
                .map(|u| (u.in_world_mode, Some(u.active_level_id.0)))
                .unwrap_or((matches!(doc_kind, DocKind::World(_)), None));
            if active_doc == Some(*doc_kind) {
                active_index = Some(tabs.len());
            }
            tabs.push(mv_io::SavedProjectTab {
                kind: kind_str.to_string(),
                id,
                in_world_mode,
                active_level_id,
            });
        }
        if tabs.is_empty() {
            self.preferences.project_sessions.remove(&key);
        } else {
            self.preferences
                .project_sessions
                .insert(key, mv_io::ProjectSessionTabs { tabs, active_index });
        }
        self.save_preferences();
    }

    /// Restores previously open editor tabs and active tab for the current project.
    /// Returns `true` if at least one tab was restored.
    pub fn restore_project_session_tabs(&mut self) -> bool {
        let Some(key) = self.project_path.as_ref().map(|p| p.display().to_string()) else {
            return false;
        };
        let Some(saved) = self.preferences.project_sessions.get(&key).cloned() else {
            return false;
        };
        let mut restored_kinds: Vec<DocKind> = Vec::new();
        for entry in &saved.tabs {
            let doc_kind = match entry.kind.as_str() {
                "level" => {
                    let lid = mv_core::id::LevelId::new(entry.id);
                    if self.project.level(lid).is_some() {
                        Some(DocKind::Level(lid))
                    } else {
                        None
                    }
                }
                "isolated_level" => {
                    let lid = mv_core::id::LevelId::new(entry.id);
                    if self.project.level(lid).is_some() {
                        Some(DocKind::IsolatedLevel(lid))
                    } else {
                        None
                    }
                }
                "world" => {
                    let wid = mv_core::id::WorldId::new(entry.id);
                    if self.project.world(wid).is_some() {
                        Some(DocKind::World(wid))
                    } else {
                        None
                    }
                }
                _ => None,
            };
            let Some(kind) = doc_kind else {
                continue;
            };
            self.open_document(kind);
            if let Some(doc) = self.open_documents.get_mut(&kind) {
                if let Some(unified) = doc
                    .as_any_mut()
                    .and_then(|a| a.downcast_mut::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>())
                {
                    if entry.in_world_mode {
                        if let Some(lvl_id) = entry
                            .active_level_id
                            .map(mv_core::id::LevelId::new)
                            .filter(|lid| self.project.level(*lid).is_some())
                        {
                            unified.active_level_id = lvl_id;
                        }
                        if !unified.in_world_mode {
                            unified.enter_world(&self.project);
                        }
                    } else if let Some(lvl_id) = entry
                        .active_level_id
                        .map(mv_core::id::LevelId::new)
                        .filter(|lid| self.project.level(*lid).is_some())
                    {
                        if unified.in_world_mode || unified.active_level_id != lvl_id {
                            let mut cx = mv_ui_api::context::EditorCtx::new(
                                &self.project,
                                &self.undo_stack,
                                &self.session,
                                &mut self.events,
                                &mut self.pending_commands,
                                &*self.assets,
                            );
                            unified.enter_level(lvl_id, &mut cx);
                        }
                    }
                }
            }
            restored_kinds.push(kind);
        }
        if restored_kinds.is_empty() {
            return false;
        }
        let target = saved
            .active_index
            .and_then(|i| restored_kinds.get(i).copied())
            .or_else(|| restored_kinds.last().copied());
        if let Some(kind) = target {
            self.focus_document(kind);
            self.session.active_document = Some(kind);
            self.session.active_level = if let DocKind::Level(lid) = kind {
                Some(lid)
            } else {
                None
            };
        }
        true
    }

    fn load_editor_layout(prefs_path: Option<&std::path::Path>) -> Option<ShellDockLayout> {
        let path = prefs_path?.parent()?.join("editor_layout.json");
        mv_io::load_editor_layout_file(&path)
    }

    /// Records `path` as the most recent project in preferences.
    ///
    /// The display name is derived from the path so two projects sharing the
    /// default `project.mvproj` file name stay distinguishable.
    fn record_recent_project(&mut self, path: &std::path::Path) {
        let name = mv_io::recent_project_name(path);
        let opened_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or(0);
        mv_io::record_recent_project(
            &mut self.preferences.general.recent_projects,
            path,
            &name,
            opened_at,
        );
    }

    /// Saves the active project to the given directory path using `mv_io`.
    pub fn save_project_to_path(&mut self, path: &std::path::Path) -> Result<(), mv_io::IoError> {
        mv_io::save_project(&self.project, path)?;
        self.project_path = Some(path.to_path_buf());
        self.assets
            .set_project_dir(path.parent().map(|p| p.to_path_buf()));
        self.is_dirty = false;
        self.launcher.opened_settings_from_launcher = false;
        self.preferences.general.last_project_path = Some(path.display().to_string());
        self.record_recent_project(path);
        self.save_preferences();
        self.status_message = format!("Project saved to {}", path.display());
        tracing::info!(path = %path.display(), "Saved project");
        Ok(())
    }

    /// Loads a project from the given directory path using `mv_io`.
    /// Shows the startup project launcher and clears any prior launcher error.
    pub fn open_launcher(&mut self) {
        self.launcher.open();
    }

    /// Clears the persisted recent-projects list and saves preferences.
    pub fn clear_recent_projects(&mut self) {
        self.preferences.general.recent_projects.clear();
        self.save_preferences();
    }

    /// Opens a project from the launcher, focuses its first level, enters the
    /// Editor workspace, and closes the launcher.
    pub fn open_recent_project(&mut self, path: &std::path::Path) -> Result<(), mv_io::IoError> {
        self.open_project_from_path(path)?;
        if !self.restore_project_session_tabs() {
            self.open_first_level();
        }
        self.active_mode = crate::features::editor::app_mode::AppMode::Editor;
        self.launcher.opened_settings_from_launcher = false;
        self.launcher.close();
        Ok(())
    }

    /// Opens a project or any Mapveil sub-file (`.mvproj`, `.mvw`, `.mvlevel`,
    /// `.mve`, `.mvn`, `.mvt`, `.mvl`), locates the owning project file, loads
    /// it, and routes directly to the matching workspace or document.
    pub fn open_target_from_path(&mut self, path: &std::path::Path) -> Result<(), mv_io::IoError> {
        let Some((project_path, kind)) = mv_io::resolve_project_for_file(path) else {
            self.open_project_from_path(path)?;
            self.active_mode = crate::features::editor::app_mode::AppMode::Editor;
            if !self.restore_project_session_tabs() {
                self.open_first_level();
            }
            return Ok(());
        };
        self.open_project_from_path(&project_path)?;
        match kind {
            mv_io::OpenedFileKind::Project => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Editor;
                if !self.restore_project_session_tabs() {
                    self.open_first_level();
                }
            }
            mv_io::OpenedFileKind::Enum => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Enums;
                self.status_message = "Opened Enums workspace".to_string();
            }
            mv_io::OpenedFileKind::Entity => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Entities;
                self.status_message = "Opened Entities workspace".to_string();
            }
            mv_io::OpenedFileKind::Tileset(tileset_id) => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Tilesets;
                if let Some(ts_id) = tileset_id {
                    self.selected_tileset_def = Some(ts_id);
                    self.tileset_view_state.select_tileset(ts_id);
                }
                self.status_message = "Opened Tilesets workspace".to_string();
            }
            mv_io::OpenedFileKind::Layer(layer_id) => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Layers;
                if let Some(lay_id) = layer_id {
                    self.selected_layer_def = Some(lay_id);
                    self.layer_view_state.select_layer(lay_id);
                }
                self.status_message = "Opened Layers workspace".to_string();
            }
            mv_io::OpenedFileKind::World(world_id) => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Editor;
                let target_world = world_id
                    .filter(|wid| self.project.worlds.iter().any(|w| w.id == *wid))
                    .or_else(|| self.project.worlds.first().map(|w| w.id));
                if let Some(wid) = target_world {
                    self.session.active_world_mode = Some(wid);
                    self.open_document(DocKind::World(wid));
                    self.session.active_document = Some(DocKind::World(wid));
                    self.session.active_level = None;
                } else {
                    self.open_first_level();
                }
            }
            mv_io::OpenedFileKind::Level(level_id) => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Editor;
                let target_level = level_id.filter(|lid| self.project.level(*lid).is_some());
                if let Some(lid) = target_level {
                    self.open_document(DocKind::Level(lid));
                    self.session.active_level = Some(lid);
                    self.session.active_document = Some(DocKind::Level(lid));
                    self.session.active_world_mode = None;
                    if let Some(first_layer) =
                        self.project.level(lid).and_then(|l| l.layers.first())
                    {
                        self.session.active_layer = Some(first_layer.def_id);
                    }
                } else {
                    self.open_first_level();
                }
            }
        }
        Ok(())
    }

    pub fn open_project_from_path(&mut self, path: &std::path::Path) -> Result<(), mv_io::IoError> {
        self.save_project_session_tabs();
        let loaded = mv_io::load_project(path)?;
        self.project = loaded;
        self.enum_saved = self.project.defs.enums.clone();
        self.enum_draft = self.project.defs.enums.clone();
        self.enum_saved_revision = 0;
        self.enum_draft_revision = 0;
        self.enum_tileset_map.clear();
        self.enum_drafts.clear();
        self.enum_saved_defs.clear();
        let has_ts1 = self
            .project
            .defs
            .tileset(mv_core::id::TilesetDefId(1))
            .is_some();
        let has_ts2 = self
            .project
            .defs
            .tileset(mv_core::id::TilesetDefId(2))
            .is_some();
        for enum_def in &mut self.project.defs.enums {
            if enum_def.tileset_id.is_none() {
                enum_def.tileset_id = enum_def
                    .values
                    .iter()
                    .find_map(|v| v.tile.map(|t| t.tileset_id));
            }
            if enum_def.name == "BiomeType" && enum_def.tileset_id.is_none() && has_ts1 {
                enum_def.tileset_id = Some(mv_core::id::TilesetDefId(1));
            }
            if enum_def.name == "WeaponType" && enum_def.tileset_id.is_none() && has_ts2 {
                enum_def.tileset_id = Some(mv_core::id::TilesetDefId(2));
            }
            if let Some(ts_id) = enum_def.tileset_id {
                self.enum_tileset_map.insert(enum_def.id, ts_id);
            }
            self.enum_drafts
                .insert(enum_def.id, EnumDraft::new(enum_def.clone()));
            self.enum_saved_defs.insert(enum_def.id, enum_def.clone());
        }
        self.enum_saved = self.project.defs.enums.clone();
        self.enum_draft = self.project.defs.enums.clone();
        self.project_path = Some(path.to_path_buf());
        self.assets
            .set_project_dir(path.parent().map(|p| p.to_path_buf()));
        self.undo_stack.clear();
        self.open_documents.clear();
        self.session.pick_mode = None;
        self.dock_state = DockState::new(Vec::new());
        self.is_dirty = false;
        self.launcher.opened_settings_from_launcher = false;
        self.preferences.general.last_project_path = Some(path.display().to_string());
        self.record_recent_project(path);
        self.save_preferences();
        self.status_message = format!("Opened project from {}", path.display());
        tracing::info!(path = %path.display(), "Opened project");
        Ok(())
    }

    /// Reloads the currently open project from disk while keeping open tabs,
    /// active workspace, and current selections when they still exist.
    pub fn reload_project(&mut self) {
        let Some(path) = self.project_path.clone() else {
            self.status_message = "No project loaded to refresh".to_string();
            return;
        };
        let prev_mode = self.active_mode;
        let prev_layer = self.selected_layer_def;
        let prev_entity = self.selected_entity_def;
        let prev_tileset = self.selected_tileset_def;

        if let Err(err) = self.open_project_from_path(&path) {
            tracing::error!(path = %path.display(), error = %err, "Failed to refresh project");
            self.status_message = format!("Failed to refresh project: {err}");
            return;
        }

        self.active_mode = prev_mode;
        if let Some(id) = prev_layer.filter(|id| self.project.defs.layer(*id).is_some()) {
            self.selected_layer_def = Some(id);
            self.layer_view_state.select_layer(id);
        }
        if let Some(id) = prev_entity.filter(|id| self.project.defs.entity(*id).is_some()) {
            self.selected_entity_def = Some(id);
            self.entity_view_state.select_entity(id);
        }
        if let Some(id) = prev_tileset.filter(|id| self.project.defs.tileset(*id).is_some()) {
            self.selected_tileset_def = Some(id);
            self.tileset_view_state.select_tileset(id);
        }
        if !self.restore_project_session_tabs() {
            self.open_first_level();
        }
        self.status_message = format!("Refreshed project from {}", path.display());
    }

    /// Replaces the backend used for native file dialogs.
    ///
    /// Tests and headless harnesses use this to inject a mock service.
    pub fn set_file_dialog_service(&mut self, service: Arc<dyn FileDialogService>) {
        self.file_dialogs = service;
    }

    /// Starts an asynchronous "Open project" dialog.
    pub fn request_open_project_dialog(&mut self) {
        if self.has_pending_dialog(FileDialogAction::OpenProject) {
            self.status_message = "Open dialog is already active".to_string();
            return;
        }

        tracing::info!("Requested open project dialog");
        self.pending_file_dialogs.push(PendingFileDialog {
            action: FileDialogAction::OpenProject,
            handle: self.file_dialogs.open_project(),
        });
        self.status_message = "Select a project file...".to_string();
    }

    /// Starts an asynchronous "Save project as" dialog.
    /// Starts the New Project flow by validating the name and opening the Save dialog.
    pub fn request_new_project(&mut self, name: &str) {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            self.launcher.error = Some("Project name is required".to_string());
            return;
        }
        if self.has_pending_dialog(FileDialogAction::NewProject) {
            return;
        }
        self.launcher.error = None;
        self.pending_new_project_name = Some(trimmed.to_string());
        let handle = self.file_dialogs.save_project_as();
        self.pending_file_dialogs.push(PendingFileDialog {
            action: FileDialogAction::NewProject,
            handle,
        });
    }

    /// Creates a brand-new empty project with `name`, saves it to `path`,
    /// switches to the Editor workspace, and closes the launcher.
    pub fn create_project_at(
        &mut self,
        name: &str,
        path: &std::path::Path,
    ) -> Result<(), mv_io::IoError> {
        let project = Project::new_seeded(name, fresh_iid_seed());
        self.project = project;
        self.enum_saved = self.project.defs.enums.clone();
        self.enum_draft = self.project.defs.enums.clone();
        self.enum_saved_revision = 0;
        self.enum_draft_revision = 0;
        self.enum_tileset_map.clear();
        self.enum_drafts.clear();
        self.enum_saved_defs.clear();
        self.enum_unsaved = false;
        self.session = Default::default();
        self.undo_stack.clear();
        self.open_documents.clear();
        self.save_project_to_path(path)?;
        self.active_mode = crate::features::editor::app_mode::AppMode::Editor;
        self.launcher.opened_settings_from_launcher = false;
        self.launcher.close();
        Ok(())
    }

    pub fn request_save_project_as_dialog(&mut self) {
        if self.has_pending_dialog(FileDialogAction::SaveProjectAs) {
            self.status_message = "Save As dialog is already active".to_string();
            return;
        }

        tracing::info!("Requested save project dialog");
        self.pending_file_dialogs.push(PendingFileDialog {
            action: FileDialogAction::SaveProjectAs,
            handle: self.file_dialogs.save_project_as(),
        });
        self.status_message = "Choose a destination for the project...".to_string();
    }

    /// Polls pending file dialogs and applies any completed results.
    ///
    /// Returns `true` when at least one dialog finished during this call.
    pub fn poll_file_dialogs(&mut self) -> bool {
        if self.pending_file_dialogs.is_empty() {
            return false;
        }

        let pending = std::mem::take(&mut self.pending_file_dialogs);
        let mut completed = Vec::new();
        let mut still_pending = Vec::with_capacity(pending.len());
        for dialog in pending {
            match dialog.handle.try_take() {
                Some(outcome) => completed.push((dialog.action, outcome)),
                None => still_pending.push(dialog),
            }
        }
        self.pending_file_dialogs = still_pending;

        let any_completed = !completed.is_empty();
        for (action, outcome) in completed {
            self.apply_file_dialog_outcome(action, outcome);
        }
        any_completed
    }

    fn has_pending_dialog(&self, action: FileDialogAction) -> bool {
        self.pending_file_dialogs
            .iter()
            .any(|dialog| dialog.action == action)
    }

    fn apply_file_dialog_outcome(&mut self, action: FileDialogAction, outcome: FileDialogOutcome) {
        match outcome {
            FileDialogOutcome::Selected(path) => match action {
                FileDialogAction::OpenProject => {
                    if let Err(error) = self.open_target_from_path(&path) {
                        tracing::error!(
                            %error,
                            path = %path.display(),
                            "Failed to open project from dialog"
                        );
                        self.status_message = format!("Failed to open project: {error}");
                    } else {
                        self.launcher.close();
                    }
                }
                FileDialogAction::SaveProjectAs => {
                    let path = normalize_project_path(path);
                    if let Err(error) = self.save_project_to_path(&path) {
                        tracing::error!(
                            %error,
                            path = %path.display(),
                            "Failed to save project from dialog"
                        );
                        self.status_message = format!("Failed to save project: {error}");
                    }
                }
                FileDialogAction::NewProject => {
                    let name = self
                        .pending_new_project_name
                        .take()
                        .unwrap_or_else(|| "Untitled".to_string());
                    let path = normalize_project_path(path);
                    if let Err(error) = self.create_project_at(&name, &path) {
                        tracing::error!(
                            %error,
                            path = %path.display(),
                            "Failed to create project from dialog"
                        );
                        self.launcher.error = Some(format!("Failed to create project: {error}"));
                        self.status_message = format!("Failed to create project: {error}");
                    }
                }
            },
            FileDialogOutcome::Cancelled => {
                if matches!(action, FileDialogAction::NewProject) {
                    self.pending_new_project_name = None;
                }
                tracing::info!("File dialog cancelled");
                self.status_message = "File dialog cancelled".to_string();
            }
            FileDialogOutcome::Unavailable => {
                if matches!(action, FileDialogAction::NewProject) {
                    self.pending_new_project_name = None;
                }
                tracing::warn!("File dialog unavailable in this environment");
                self.status_message =
                    "File dialog unavailable in this environment (headless mode)".to_string();
            }
        }
    }

    /// Enqueues a command for deferred execution.
    pub fn execute_command(&mut self, cmd: Box<dyn Command>) {
        self.pending_commands.push(cmd);
    }

    /// Opens or focuses a document tab, or opens the corresponding floating window for definition kinds.
    pub fn open_document(&mut self, kind: DocKind) {
        match kind {
            DocKind::Level(level_id) => {
                if self.open_documents.contains_key(&kind) {
                    if let Some(doc) = self.open_documents.get_mut(&kind) {
                        if let Some(unified) = doc
                            .as_any_mut()
                            .and_then(|a| a.downcast_mut::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>())
                        {
                            if unified.in_world_mode || unified.active_level_id != level_id {
                                let mut cx = mv_ui_api::context::EditorCtx::new(
                                    &self.project,
                                    &self.undo_stack,
                                    &self.session,
                                    &mut self.events,
                                    &mut self.pending_commands,
                                    &*self.assets,
                                );
                                unified.enter_level(level_id, &mut cx);
                            }
                        }
                    }
                    self.focus_document(kind);
                    return;
                }
                let world_id = self
                    .project
                    .level_and_world(level_id)
                    .map(|(w, _)| w.id)
                    .unwrap_or_else(|| mv_core::id::WorldId::new(1));
                // Reuse existing unified tab for the same world if already open
                let existing_key = self
                    .open_documents
                    .iter()
                    .find_map(|(k, v)| {
                        v.as_any()
                            .and_then(|a| a.downcast_ref::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>())
                            .filter(|u| u.world_id == world_id)
                            .map(|_| *k)
                    });
                if let Some(ek) = existing_key {
                    if let Some(doc) = self.open_documents.get_mut(&ek) {
                        if let Some(unified) = doc
                            .as_any_mut()
                            .and_then(|a| a.downcast_mut::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>())
                        {
                            // A paint command focuses its own level on every stroke. Re-entering
                            // the level already on screen rebuilds nothing, but emits events and
                            // used to reset the camera, so skip that no-op transition.
                            if unified.in_world_mode || unified.active_level_id != level_id {
                                let mut cx = mv_ui_api::context::EditorCtx::new(
                                    &self.project,
                                    &self.undo_stack,
                                    &self.session,
                                    &mut self.events,
                                    &mut self.pending_commands,
                                    &*self.assets,
                                );
                                unified.enter_level(level_id, &mut cx);
                            }
                        }
                    }
                    self.focus_document(ek);
                    return;
                }
                let mut view =
                    crate::features::editor::unified_canvas::UnifiedLevelWorldView::new_level(
                        world_id, level_id,
                    );
                Self::apply_canvas_prefs_to_doc(&self.preferences.canvas, &self.project, &mut view);
                self.open_documents.insert(kind, Box::new(view));
                self.dock_state.push_to_first_leaf(kind);
                self.status_message = format!("Opened Level {:?}", level_id.0);
            }
            DocKind::IsolatedLevel(level_id) => {
                if self.open_documents.contains_key(&kind) {
                    self.focus_document(kind);
                    return;
                }
                let mut view =
                    crate::features::editor::unified_canvas::build_level_document_view(level_id);
                Self::apply_canvas_prefs_to_doc(&self.preferences.canvas, &self.project, &mut view);
                self.open_documents.insert(kind, Box::new(view));
                self.dock_state.push_to_first_leaf(kind);
                self.status_message = format!("Opened Isolated Level {:?}", level_id.0);
            }
            DocKind::World(world_id) => {
                if self.open_documents.contains_key(&kind) {
                    if let Some(doc) = self.open_documents.get_mut(&kind) {
                        if let Some(unified) = doc
                            .as_any_mut()
                            .and_then(|a| a.downcast_mut::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>())
                        {
                            if !unified.in_world_mode {
                                unified.enter_world(&self.project);
                            }
                        }
                    }
                    self.focus_document(kind);
                    return;
                }
                let existing_key = self
                    .open_documents
                    .iter()
                    .find_map(|(k, v)| {
                        v.as_any()
                            .and_then(|a| a.downcast_ref::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>())
                            .filter(|u| u.world_id == world_id)
                            .map(|_| *k)
                    });
                if let Some(ek) = existing_key {
                    if let Some(doc) = self.open_documents.get_mut(&ek) {
                        if let Some(unified) = doc
                            .as_any_mut()
                            .and_then(|a| a.downcast_mut::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>())
                        {
                            if !unified.in_world_mode {
                                unified.enter_world(&self.project);
                            }
                        }
                    }
                    self.focus_document(ek);
                    return;
                }
                let fallback_level_id = self
                    .project
                    .world(world_id)
                    .and_then(|w| w.levels.first().map(|l| l.id))
                    .unwrap_or_else(|| mv_core::id::LevelId::new(1));
                let view =
                    crate::features::editor::unified_canvas::UnifiedLevelWorldView::new_world(
                        world_id,
                        fallback_level_id,
                    );
                self.open_documents.insert(kind, Box::new(view));
                self.dock_state.push_to_first_leaf(kind);
                self.status_message = format!("Opened World {:?}", world_id.0);
            }
            DocKind::LayerDef(layer_id) => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Layers;
                self.selected_layer_def = Some(layer_id);
                self.layer_view_state.select_layer(layer_id);
                self.status_message = format!("Opened Layer {:?}", layer_id);
            }
            DocKind::EntityDef(entity_id) => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Entities;
                self.selected_entity_def = Some(entity_id);
                self.entity_view_state.select_entity(entity_id);
                self.status_message = format!("Opened Entity {:?}", entity_id);
            }
            DocKind::TilesetDef(tileset_id) => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Tilesets;
                self.selected_tileset_def = Some(tileset_id);
                self.tileset_view_state.select_tileset(tileset_id);
                self.status_message = format!("Opened Tileset {:?}", tileset_id);
            }
            DocKind::EnumDef(enum_id) => {
                if self.open_documents.contains_key(&kind) {
                    self.focus_document(kind);
                    return;
                }
                let doc = self.registry.create_document(kind).unwrap_or_else(|| {
                    Box::new(
                        crate::features::world::doc_tab_viewer::PlaceholderDocumentView { kind },
                    )
                });
                self.open_documents.insert(kind, doc);
                self.dock_state.push_to_first_leaf(kind);
                self.status_message = format!("Opened Enum {:?}", enum_id.0);
            }
            DocKind::ProjectSettings => {
                self.active_mode = crate::features::editor::app_mode::AppMode::Settings;
                self.settings_view_state.focus_project();
                self.status_message = "Opened Project Settings".to_string();
            }
        }
    }

    /// Automatically opens the first level of the project into a document tab and focuses it.
    pub fn open_first_level(&mut self) {
        if let Some(level_id) = self
            .project
            .worlds
            .first()
            .and_then(|w| w.levels.first())
            .map(|l| l.id)
        {
            self.open_document(DocKind::Level(level_id));
            self.session.active_level = Some(level_id);
            self.session.active_document = Some(DocKind::Level(level_id));

            if let Some(first_layer) = self.project.level(level_id).and_then(|l| l.layers.first()) {
                self.session.active_layer = Some(first_layer.def_id);
            }
        }
    }

    /// Focuses an existing open document tab in the dock state.
    pub fn focus_document(&mut self, kind: DocKind) {
        if let Some(pos) = self.dock_state.find_tab(&kind) {
            let _ = self.dock_state.set_active_tab(pos);
        }
    }

    /// Closes an open document tab.
    pub fn close_document(&mut self, kind: &DocKind) {
        self.open_documents.remove(kind);
        self.dock_state.retain_tabs(|t| t != kind);
        if self.session.active_document == Some(*kind) {
            self.session.active_document = None;
            if let DocKind::Level(_) = kind {
                self.session.active_level = None;
            }
        }
    }

    fn focus_command_target(&mut self, doc: Option<DocKind>) {
        let Some(doc) = doc else {
            return;
        };
        if matches!(
            doc,
            DocKind::World(wid) if self.session.active_world_mode == Some(wid)
        ) {
            return;
        }
        self.open_document(doc);
        if doc == DocKind::ProjectSettings {
            return;
        }
        self.session.active_document = Some(doc);
        if let DocKind::Level(lid) = doc {
            self.session.active_level = Some(lid);
        }
    }

    /// Triggers an undo step.
    pub fn undo(&mut self) {
        if let Some((label, focus)) = self.undo_stack.undo(&mut self.project) {
            self.status_message = format!("Undo: {label}");
            self.focus_command_target(focus);
        }
    }

    /// Triggers a redo step.
    pub fn redo(&mut self) {
        match self.undo_stack.redo(&mut self.project) {
            Ok(Some((label, focus))) => {
                self.status_message = format!("Redo: {label}");
                self.focus_command_target(focus);
            }
            Ok(None) => {}
            Err(e) => {
                self.status_message = format!("Redo failed: {e}");
            }
        }
    }

    /// Restores default docking layout.
    pub fn reset_layout(&mut self) {
        self.dock_layout = ShellDockLayout::default();
        self.dock_state = DockState::new(self.open_documents.keys().copied().collect());
        self.status_message = "Layout reset to defaults".to_string();
    }

    /// Renders the standalone Launcher window UI (top bar without status bar, full-bleed
    /// launcher or launcher-opened Settings).
    pub fn ui_standalone_launcher(&mut self, ui: &mut Ui) {
        self.poll_file_dialogs();
        if !self.pending_file_dialogs.is_empty() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }

        let tokens = theme::Tokens::get(ui.ctx());
        Panel::top("menu_bar")
            .frame(
                egui::Frame::new()
                    .fill(tokens.bg)
                    .inner_margin(egui::Margin::ZERO),
            )
            .show(ui, |ui| {
                crate::features::editor::menu::render_menu_bar(self, ui);
            });

        if self.active_mode == crate::features::editor::app_mode::AppMode::Settings
            && self.launcher.opened_settings_from_launcher
        {
            crate::features::settings::view::render_settings_view(self, ui);
        } else {
            CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(tokens.bg)
                        .inner_margin(egui::Margin::ZERO),
                )
                .show(ui, |ui| {
                    crate::features::project::launcher::render_launcher(self, ui);
                });
        }
    }

    /// Renders the complete shell UI inside a top-level egui `Ui`.
    pub fn ui(&mut self, ui: &mut Ui) {
        self.session.world_zoom_out_threshold_pct = self
            .preferences
            .general
            .world_zoom_out_threshold_pct
            .clamp(10, 80);
        // Apply results from asynchronous file dialogs without blocking this frame.
        self.poll_file_dialogs();
        if !self.pending_file_dialogs.is_empty() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }

        // Ensure registered panels are tracked in dock layout
        for panel in self.registry.panels() {
            self.dock_layout
                .ensure_panel(panel.id(), DockSlotLocation::Left);
        }

        crate::features::editor::menu::handle_global_shortcuts(self, ui.ctx());

        let tokens = theme::Tokens::get(ui.ctx());

        // 1. Top menu bar
        Panel::top("menu_bar")
            .frame(
                egui::Frame::new()
                    .fill(tokens.bg)
                    .inner_margin(egui::Margin::ZERO),
            )
            .show(ui, |ui| {
                crate::features::editor::menu::render_menu_bar(self, ui);
            });

        // 2. Bottom status bar: app-wide chrome, shown in every workspace.
        Panel::bottom("status_bar")
            .exact_size(theme::STATUS_H)
            .frame(
                egui::Frame::new()
                    .fill(tokens.bg)
                    .inner_margin(egui::Margin::ZERO),
            )
            .show(ui, |ui| {
                crate::features::editor::status_bar::render_status_bar(self, ui);
            });

        let min_applied_id = egui::Id::new("mv_main_min_inner_size_80_applied");
        if self.launcher.visible {
            CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(tokens.bg)
                        .inner_margin(egui::Margin::ZERO),
                )
                .show(ui, |ui| {
                    crate::features::project::launcher::render_launcher(self, ui);
                });
            return;
        }

        // 2b. Vertical left workspace rail (Editor, Layers, Entities, Tilesets, Enums)
        let hide_rail_for_launcher_settings = self.active_mode
            == crate::features::editor::app_mode::AppMode::Settings
            && self.launcher.opened_settings_from_launcher;
        if !hide_rail_for_launcher_settings {
            Panel::left("workspace_rail")
                .exact_size(crate::features::editor::app_mode::WORKSPACE_RAIL_WIDTH)
                .resizable(false)
                .frame(
                    egui::Frame::new()
                        .fill(tokens.panel)
                        .inner_margin(egui::Margin::ZERO),
                )
                .show(ui, |ui| {
                    crate::features::editor::app_mode::render_workspace_rail(
                        ui,
                        &mut self.active_mode,
                        self.enum_unsaved,
                        self.preferences.general.enable_editor_workspace,
                        &tokens,
                    );
                });
        }
        if let Some(mon) = ui.input(|i| i.viewport().monitor_size) {
            let min_size = mon * 0.8;
            if !ui
                .ctx()
                .data(|d| d.get_temp::<bool>(min_applied_id).unwrap_or(false))
            {
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::MinInnerSize(min_size));
                ui.ctx()
                    .send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                ui.ctx().data_mut(|d| d.insert_temp(min_applied_id, true));
            }
            let is_maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
            if !is_maximized {
                if let Some(inner) = ui.input(|i| i.viewport().inner_rect) {
                    if inner.width() + 1.0 < min_size.x || inner.height() + 1.0 < min_size.y {
                        ui.ctx()
                            .send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(
                                inner.width().max(min_size.x),
                                inner.height().max(min_size.y),
                            )));
                    }
                }
            }
        }
        match self.active_mode {
            crate::features::editor::app_mode::AppMode::Editor => {
                let mut dock_geometry =
                    crate::features::editor::dock_panels::DockGeometry::default();
                const DOCK_MIN_WIDTH: f32 = 240.0;
                // Panels are user-resizable but never auto-wide: content is clipped to the
                // width the user chose, so the layout cannot shift as rows change.
                const DOCK_MAX_WIDTH: f32 = 560.0;

                // 3. Left dock panel
                if !self.dock_layout.left.panels.is_empty() {
                    let left_panel = if self.dock_layout.left.iconic {
                        Panel::left("left_dock")
                            .resizable(false)
                            .exact_size(crate::features::editor::dock_layout::ICONIC_RAIL_WIDTH)
                    } else {
                        Panel::left("left_dock")
                            .resizable(true)
                            .default_size(
                                self.dock_layout
                                    .left
                                    .width
                                    .clamp(DOCK_MIN_WIDTH, DOCK_MAX_WIDTH),
                            )
                            .min_size(DOCK_MIN_WIDTH)
                            .max_size(DOCK_MAX_WIDTH)
                    };
                    left_panel
                        .frame(
                            egui::Frame::new()
                                .fill(tokens.panel)
                                .inner_margin(egui::Margin::ZERO),
                        )
                        .show(ui, |ui| {
                            if !self.dock_layout.left.iconic {
                                ui.set_min_width(DOCK_MIN_WIDTH);
                                self.dock_layout.left.width =
                                    ui.max_rect().width().clamp(DOCK_MIN_WIDTH, DOCK_MAX_WIDTH);
                                crate::shared::ui::split_panel::lock_panel_content_width(
                                    ui,
                                    |ui| {
                                        dock_geometry.left = Some(
                                            crate::features::editor::dock_panels::render_dock_slot(
                                                self,
                                                ui,
                                                DockSlotLocation::Left,
                                            ),
                                        );
                                    },
                                );
                                return;
                            }
                            dock_geometry.left =
                                Some(crate::features::editor::dock_panels::render_dock_slot(
                                    self,
                                    ui,
                                    DockSlotLocation::Left,
                                ));
                        });
                }
                // 4. Right dock panel
                if !self.dock_layout.right.panels.is_empty() {
                    let right_panel = if self.dock_layout.right.iconic {
                        Panel::right("right_dock")
                            .resizable(false)
                            .exact_size(crate::features::editor::dock_layout::ICONIC_RAIL_WIDTH)
                    } else {
                        Panel::right("right_dock")
                            .resizable(true)
                            .default_size(
                                self.dock_layout
                                    .right
                                    .width
                                    .clamp(DOCK_MIN_WIDTH, DOCK_MAX_WIDTH),
                            )
                            .min_size(DOCK_MIN_WIDTH)
                            .max_size(DOCK_MAX_WIDTH)
                    };
                    right_panel
                        .frame(
                            egui::Frame::new()
                                .fill(tokens.panel)
                                .inner_margin(egui::Margin::ZERO),
                        )
                        .show(ui, |ui| {
                            if !self.dock_layout.right.iconic {
                                ui.set_min_width(DOCK_MIN_WIDTH);
                                self.dock_layout.right.width =
                                    ui.max_rect().width().clamp(DOCK_MIN_WIDTH, DOCK_MAX_WIDTH);
                                crate::shared::ui::split_panel::lock_panel_content_width(
                                    ui,
                                    |ui| {
                                        dock_geometry.right = Some(
                                            crate::features::editor::dock_panels::render_dock_slot(
                                                self,
                                                ui,
                                                DockSlotLocation::Right,
                                            ),
                                        );
                                    },
                                );
                                return;
                            }
                            dock_geometry.right =
                                Some(crate::features::editor::dock_panels::render_dock_slot(
                                    self,
                                    ui,
                                    DockSlotLocation::Right,
                                ));
                        });
                }
                // 5. Bottom dock (collapsible)
                dock_geometry.bottom =
                    crate::features::editor::dock_panels::render_bottom_dock(self, ui);
                // 6. Central document area (egui_dock)
                CentralPanel::default()
                    .frame(
                        egui::Frame::new()
                            .fill(tokens.bg)
                            .inner_margin(egui::Margin::ZERO),
                    )
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        crate::features::editor::toolbar::render_editor_toolbar(self, ui);
                        self.render_central_documents(ui);
                    });

                // 7. Side Iconic Flyouts & Floating Panels (`craft-libs` style)
                if let Some(left_geo) = dock_geometry.left.as_ref() {
                    crate::features::editor::dock_panels::render_side_flyout(
                        self,
                        ui.ctx(),
                        DockSlotLocation::Left,
                        left_geo.slot_rect,
                    );
                }
                if let Some(right_geo) = dock_geometry.right.as_ref() {
                    crate::features::editor::dock_panels::render_side_flyout(
                        self,
                        ui.ctx(),
                        DockSlotLocation::Right,
                        right_geo.slot_rect,
                    );
                }
                crate::features::editor::dock_panels::render_floating_panels(self, ui.ctx());

                // 8. Drag preview, drop indicator and drop completion.
                crate::features::editor::dock_panels::handle_drag_and_drop(
                    self,
                    ui,
                    &dock_geometry,
                );

                // 7b. Floating definition windows
                crate::features::layers::window::render_layer_window(self, ui.ctx());
                crate::features::entities::window::render_entities_window(self, ui.ctx());
                crate::features::editor::level_fields_modal::render_level_fields_modal(
                    self,
                    ui.ctx(),
                );
                self.render_entity_field_tile_picker(ui.ctx());
            }
            crate::features::editor::app_mode::AppMode::Layers => {
                crate::features::layers::view::render_layer_view(self, ui);
            }
            crate::features::editor::app_mode::AppMode::Entities => {
                crate::features::entities::view::render_entity_view(self, ui);
            }
            crate::features::editor::app_mode::AppMode::Enums => {
                crate::features::enums::view::render_enum_view(self, ui);
            }
            crate::features::editor::app_mode::AppMode::Tilesets => {
                crate::features::tileset::view::render_tileset_view(self, ui);
            }
            crate::features::editor::app_mode::AppMode::Settings => {
                crate::features::settings::view::render_settings_view(self, ui);
            }
        }

        if self.preferences.system.auto_save_enabled && self.is_dirty && self.project_path.is_some()
        {
            let now = ui.input(|i| i.time);
            if self.last_auto_save_time <= 0.0 {
                self.last_auto_save_time = now;
            } else {
                let interval = self.preferences.system.auto_save_interval_secs.max(30) as f64;
                if now - self.last_auto_save_time >= interval {
                    self.last_auto_save_time = now;
                    self.events.push(EditorEvent::SaveProject);
                }
            }
        }

        // Sync `active_world_mode` from the active central document
        let prev_world_mode = self.session.active_world_mode;
        let active_doc = self.resolve_active_document();
        let unified = active_doc
            .and_then(|kind| self.open_documents.get(&kind))
            .and_then(|doc| doc.as_any())
            .and_then(|any| {
                any.downcast_ref::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>()
            });
        let next_world_mode = match unified {
            Some(view) if view.in_world_mode => Some(view.world_id),
            Some(_) => None,
            None => active_doc.and_then(|kind| match kind {
                DocKind::World(wid) => Some(wid),
                _ => None,
            }),
        };
        self.session.active_world_mode = next_world_mode;

        // The tab key never changes once open, so derive the visible level (and a valid
        // layer) from the unified view itself; otherwise the Inspector describes the
        // level the tab was created for instead of the one on screen.
        if let Some(view) = unified {
            if view.in_world_mode {
                // World Mode has no active level of its own: the Inspector and Layers
                // follow whatever the world canvas has selected, including nothing.
                self.session.active_level = view.world_view.state().selected_level;
            } else {
                self.session.active_level = Some(view.level_view.level_id());
            }
        }
        // A layer kept from another world may not match this world's tag filter; keep any
        // matching project layer definition active even when the current level has not yet
        // created a per-level `LayerInstance` (layers instantiate lazily on first edit).
        if next_world_mode.is_none() {
            let layer_valid = self
                .session
                .active_level
                .and_then(|id| self.project.level_and_world(id))
                .zip(self.session.active_layer)
                .is_some_and(|((world, _level), layer_id)| {
                    self.project
                        .defs
                        .layer(layer_id)
                        .is_some_and(|def| world.layer_matches(def))
                });
            if !layer_valid {
                self.session.active_layer = None;
            }
        }

        if prev_world_mode.is_none() && next_world_mode.is_some() {
            self.dock_layout
                .right
                .set_active(mv_ui_api::view::PanelId::new("inspector"));
        }

        // 8. Process deferred commands and events
        let had_pending = !self.pending_commands.is_empty() || !self.events.is_empty();
        self.process_commands_and_events();
        if had_pending {
            ui.ctx().request_repaint();
        }
    }

    /// Resolves the document tab that owns the central editing surface.
    ///
    /// Focused tabs win; when focus sits on a side dock the main surface's
    /// active tab is used so the top toolbar and layer panels still target the
    /// visibly open level.
    pub fn resolve_active_document(&mut self) -> Option<DocKind> {
        match self
            .dock_state
            .get_surface_mut(egui_dock::SurfaceIndex::main())
        {
            Some(egui_dock::Surface::Main(tree)) => tree.find_active().map(|(_, tab)| *tab),
            _ => None,
        }
    }

    fn render_central_documents(&mut self, ui: &mut Ui) {
        self.last_central_rect = Some(ui.max_rect());

        if self.open_documents.is_empty() && self.dock_state.iter_all_tabs().next().is_none() {
            self.session.active_document = None;
            self.session.active_level = None;
            crate::features::editor::workspace::render_workspace_empty(self, ui);
            return;
        }

        let is_dirty = self.is_dirty();
        let active_tab = self.resolve_active_document();

        if let Some(active_tab) = active_tab {
            self.session.active_document = Some(active_tab);
            self.session.active_level = if let DocKind::Level(lid) = active_tab {
                Some(lid)
            } else {
                None
            };
        } else {
            self.session.active_document = None;
            self.session.active_level = None;
        }

        let mut tab_viewer = DocTabViewer {
            project: &self.project,
            open_documents: &mut self.open_documents,
            undo_stack: &self.undo_stack,
            session: &self.session,
            events: &mut self.events,
            pending_commands: &mut self.pending_commands,
            assets: &*self.assets,
            is_dirty,
        };

        let dock_style = crate::features::editor::dock_style::style(&theme::Tokens::get(ui.ctx()));
        DockArea::new(&mut self.dock_state)
            .id(Id::new("central_document_dock_area"))
            .style(dock_style)
            .show_leaf_collapse_buttons(false)
            .show_inside(ui, &mut tab_viewer);

        // Prune any documents that were closed or became invalid, or that should not be tabs
        let active_tabs: Vec<DocKind> = self
            .dock_state
            .iter_all_tabs()
            .map(|(_, t)| *t)
            .filter(|t| {
                matches!(
                    t,
                    DocKind::Level(_)
                        | DocKind::IsolatedLevel(_)
                        | DocKind::World(_)
                        | DocKind::TilesetDef(_)
                        | DocKind::EnumDef(_)
                )
            })
            .collect();
        self.open_documents
            .retain(|k, v| active_tabs.contains(k) && v.is_valid(&self.project));
        let valid_docs = self.open_documents.keys().copied().collect::<Vec<_>>();
        self.dock_state.retain_tabs(|t| valid_docs.contains(t));
    }

    /// Processes queued commands and events.
    pub fn process_commands_and_events(&mut self) {
        // 1. Apply queued commands
        let commands = std::mem::take(&mut self.pending_commands);
        for cmd in commands {
            let label = cmd.label();
            let focus = cmd.focus();
            if let Err(e) = self.undo_stack.execute(cmd, &mut self.project) {
                tracing::error!("Error executing {label}: {e}");
                self.status_message = format!("Error executing {label}: {e}");
            } else {
                tracing::debug!("Applied command: {label}");
                self.is_dirty = true;
                self.status_message = label;
                self.focus_command_target(focus);
            }
        }

        // 2. Handle emitted events
        let events = std::mem::take(&mut self.events);
        for event in events {
            match event {
                EditorEvent::OpenDocument(kind) => {
                    self.open_document(kind);
                    if kind != DocKind::ProjectSettings {
                        self.session.active_document = Some(kind);
                        if let DocKind::Level(lid) = kind {
                            self.session.active_level = Some(lid);
                        }
                    }
                }
                EditorEvent::FocusDocument(kind) => {
                    if kind == DocKind::ProjectSettings {
                        self.open_document(kind);
                    } else {
                        self.focus_document(kind);
                        self.session.active_document = Some(kind);
                        if let DocKind::Level(lid) = kind {
                            self.session.active_level = Some(lid);
                        }
                    }
                }
                EditorEvent::CloseDocument(kind) => {
                    self.close_document(&kind);
                }
                EditorEvent::Status(msg) => self.status_message = msg,
                EditorEvent::SelectionChanged(sel) => {
                    tracing::debug!("Selection changed: {sel:?}");
                    self.session.selection = sel;
                }
                EditorEvent::SetActiveLevel(id) => {
                    self.session.active_level = id;
                }
                EditorEvent::SetActiveLayer(id) => {
                    if self.session.active_layer != id {
                        self.session.selection = mv_ui_api::selection::Selection::None;
                    }
                    self.session.active_layer = id;
                }
                EditorEvent::SetSelectedAutoRule { group_id, rule_id } => {
                    self.session.selected_auto_rule_group = group_id;
                    self.session.selected_auto_rule = rule_id;
                    self.layer_view_state.selected_group_id = group_id;
                    self.layer_view_state.selected_rule_id = rule_id;
                }
                EditorEvent::SetActiveTool(name) => {
                    if let Some(raw) = name.strip_prefix("Place #") {
                        if let Ok(uid) = raw.trim().parse::<u64>() {
                            let id = mv_core::id::EntityDefId::new(uid);
                            if self.project.defs.entity(id).is_some() {
                                self.selected_entity_def = Some(id);
                            }
                        }
                    }
                    self.session.active_tool_name = name;
                }
                EditorEvent::SetTileSelection(ts) => {
                    self.session.tile_selection = ts;
                }
                EditorEvent::SetActiveIntGridValue(val) => {
                    self.session.active_intgrid_value = val;
                }
                EditorEvent::SetCanvasPickMode(mode) => {
                    self.session.pick_mode = mode;
                }
                EditorEvent::PickEntityRef {
                    source_level_id,
                    source_entity_id,
                    field_name,
                    array_index,
                    target_level_id,
                    target_entity_id,
                } => {
                    let source_ent = self
                        .project
                        .level(source_level_id)
                        .and_then(|l| l.entity(source_entity_id))
                        .cloned();
                    let Some(ent) = source_ent else {
                        self.session.pick_mode = None;
                        self.status_message = "Source entity no longer exists".to_string();
                        continue;
                    };
                    let next_val = match array_index {
                        None => mv_core::fields::FieldValue::EntityRef(Some(target_entity_id)),
                        Some(idx) => {
                            let mut items = match ent.fields.get(&field_name) {
                                Some(mv_core::fields::FieldValue::Array(v)) => v.clone(),
                                _ => Vec::new(),
                            };
                            if idx < items.len() {
                                items[idx] =
                                    mv_core::fields::FieldValue::EntityRef(Some(target_entity_id));
                            } else {
                                items.push(mv_core::fields::FieldValue::EntityRef(Some(
                                    target_entity_id,
                                )));
                            }
                            mv_core::fields::FieldValue::Array(items)
                        }
                    };
                    let cmd = mv_feature_entities::SetEntityFieldValuesCommand::new(
                        source_level_id,
                        vec![mv_feature_entities::EntityFieldUpdate {
                            entity_id: source_entity_id,
                            field_name,
                            value: next_val,
                        }],
                    );
                    self.execute_command(Box::new(cmd));
                    let target_lvl_name = self
                        .project
                        .level(target_level_id)
                        .map(|l| l.name.clone())
                        .unwrap_or_else(|| format!("Level {}", target_level_id.0));
                    self.session.pick_mode = None;
                    self.status_message =
                        format!("Linked Entity #{} ({target_lvl_name})", target_entity_id.0);
                }
                EditorEvent::OpenEntityFieldTilePicker {
                    level_id,
                    entity_ids,
                    field_name,
                    array_index,
                    tileset_id,
                    current_rect,
                } => {
                    let target_ts = tileset_id
                        .or_else(|| current_rect.map(|r| r.tileset_id))
                        .or_else(|| self.project.defs.atlas_tilesets().next().map(|t| t.id));
                    if let Some(ts_id) = target_ts {
                        let mut picker = crate::shared::ui::tile_picker::TilePicker::new();
                        picker.set_project_root(
                            self.project_path.as_deref().and_then(|p| p.parent()),
                        );
                        picker.project_tilesets = self
                            .project
                            .defs
                            .atlas_tilesets()
                            .map(|ts| (ts.id, ts.name.clone()))
                            .collect();
                        let selected_rect = current_rect.and_then(|r| {
                            let ts = self.project.defs.tileset(ts_id)?;
                            Some(tileset_rect_to_tile_rect(r, ts))
                        });
                        picker.open(None, Some(ts_id), selected_rect);
                        self.entity_field_tile_picker =
                            Some((level_id, entity_ids, field_name, array_index, picker));
                    } else {
                        self.status_message = "No tileset available in project".to_string();
                    }
                }
                EditorEvent::BrowseEntityFieldFile {
                    level_id,
                    entity_ids,
                    field_name,
                    array_index,
                    accept_extensions,
                } => {
                    if let Some(rel) = crate::shared::file_dialog::pick_file_relative_to(
                        self.project_path.as_deref().and_then(|p| p.parent()),
                        &accept_extensions,
                    ) {
                        let updates: Vec<mv_feature_entities::EntityFieldUpdate> = entity_ids
                            .iter()
                            .filter_map(|&eid| {
                                let ent = self.project.level(level_id)?.entity(eid)?;
                                let next_val = match array_index {
                                    None => mv_core::fields::FieldValue::FilePath(rel.clone()),
                                    Some(idx) => {
                                        let mut arr = match ent.fields.get(&field_name) {
                                            Some(mv_core::fields::FieldValue::Array(v)) => {
                                                v.clone()
                                            }
                                            _ => Vec::new(),
                                        };
                                        if idx < arr.len() {
                                            arr[idx] =
                                                mv_core::fields::FieldValue::FilePath(rel.clone());
                                        }
                                        mv_core::fields::FieldValue::Array(arr)
                                    }
                                };
                                Some(mv_feature_entities::EntityFieldUpdate {
                                    entity_id: eid,
                                    field_name: field_name.clone(),
                                    value: next_val,
                                })
                            })
                            .collect();
                        if !updates.is_empty() {
                            self.execute_command(Box::new(
                                mv_feature_entities::SetEntityFieldValuesCommand::new(
                                    level_id, updates,
                                ),
                            ));
                        }
                    }
                }
                EditorEvent::OpenLevelCustomFieldsModal => {
                    self.level_fields_modal.open = true;
                }
                EditorEvent::ImportLevel {
                    world_id,
                    world_pos,
                } => {
                    let worlds_dir = self
                        .project_path
                        .as_deref()
                        .and_then(|p| p.parent())
                        .map(|d| d.join("worlds"));
                    let initial_dir = worlds_dir
                        .as_deref()
                        .filter(|d| d.exists())
                        .or_else(|| self.project_path.as_deref().and_then(|p| p.parent()));
                    let paths = crate::shared::file_dialog::pick_level_files(initial_dir);
                    let mut cursor = world_pos;
                    let mut imported_count = 0usize;
                    for path in &paths {
                        if let Some(size) = self.import_level_from_path(world_id, path, cursor) {
                            imported_count += 1;
                            // Next level goes to the right of this one with a 64 px gap.
                            cursor = cursor
                                .map(|p| glam::IVec2::new(p.x + size.x as i32 + 64, p.y));
                        }
                    }
                    if paths.len() > 1 {
                        self.status_message =
                            format!("Imported {imported_count} of {} levels", paths.len());
                    }
                }
                EditorEvent::SaveProject => {
                    if let Some(ref path) = self.project_path {
                        if let Err(e) = mv_io::save_project(&self.project, path) {
                            tracing::error!("Failed to save project: {e}");
                            self.status_message = format!("Failed to save project: {e}");
                        } else {
                            self.is_dirty = false;
                            self.launcher.opened_settings_from_launcher = false;
                            self.status_message = format!("Saved project to {}", path.display());
                        }
                    } else {
                        tracing::warn!("Cannot save project: no project path configured");
                        self.status_message =
                            "Save failed: no project path configured (specify path or open project first)".to_string();
                    }
                }
            }
        }
        self.session.active_entity_def = self.selected_entity_def;
    }

    /// Imports a `.mvlevel` file into `world_id`.
    ///
    /// Only a file that already lives inside the target world's own `levels`
    /// folder is rejected. Any id / iid clash is resolved by allocating fresh
    /// values, so levels can be imported into a world that already has levels.
    pub(crate) fn import_level_from_path(
        &mut self,
        world_id: mv_core::id::WorldId,
        path: &std::path::Path,
        world_pos: Option<glam::IVec2>,
    ) -> Option<glam::UVec2> {
        use mv_core::layer::LayerData;
        use std::collections::HashMap;

        let mut imported = match mv_io::load_level(path) {
            Ok(level) => level,
            Err(e) => {
                tracing::error!(path = %path.display(), error = %e, "Failed to import level");
                self.status_message = format!("Failed to import level: {e}");
                return None;
            }
        };

        let Some(world) = self.project.world(world_id) else {
            self.status_message = "Target world not found".to_string();
            return None;
        };
        let world_name = world.name.clone();

        let owned_by_path = self
            .project_path
            .as_deref()
            .and_then(|p| p.parent())
            .is_some_and(|project_dir| {
                let world_levels_dir = project_dir
                    .join("worlds")
                    .join(format!("world_{}", world_id.raw()))
                    .join("levels");
                let picked_canon =
                    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
                let dir_canon =
                    std::fs::canonicalize(&world_levels_dir).unwrap_or(world_levels_dir);
                picked_canon.starts_with(&dir_canon)
            });
        if owned_by_path {
            self.status_message = format!(
                "Cannot import '{}': file already belongs to world '{}'",
                imported.name, world_name
            );
            return None;
        }

        // LevelId must be unique across the whole project.
        let id_used = self
            .project
            .worlds
            .iter()
            .any(|w| w.levels.iter().any(|l| l.id == imported.id));
        if id_used {
            let next_id = self
                .project
                .worlds
                .iter()
                .flat_map(|w| &w.levels)
                .map(|l| l.id.0)
                .max()
                .unwrap_or(0)
                .saturating_add(1);
            imported.id = mv_core::id::LevelId(next_id);
        }

        // Clear every iid so AddLevelCommand allocates fresh unique ones.
        imported.iid = mv_core::iid::Iid::nil();
        for layer in &mut imported.layers {
            layer.iid = mv_core::iid::Iid::nil();
            if let LayerData::Entities(entities) = &mut layer.data {
                for entity in entities {
                    entity.iid = mv_core::iid::Iid::nil();
                }
            }
        }

        // Entity ids must not collide with entities already in the project.
        let used_entity_ids: std::collections::HashSet<_> = self
            .project
            .worlds
            .iter()
            .flat_map(|w| &w.levels)
            .flat_map(|l| &l.layers)
            .filter_map(|layer| match &layer.data {
                LayerData::Entities(es) => Some(es.iter().map(|e| e.id)),
                _ => None,
            })
            .flatten()
            .collect();
        let mut entity_map: HashMap<mv_core::id::EntityId, mv_core::id::EntityId> =
            HashMap::new();
        for layer in &mut imported.layers {
            if let LayerData::Entities(entities) = &mut layer.data {
                for entity in entities {
                    if used_entity_ids.contains(&entity.id) {
                        let new_id = self.project.allocate_entity_id();
                        entity_map.insert(entity.id, new_id);
                        entity.id = new_id;
                    }
                }
            }
        }
        if !entity_map.is_empty() {
            imported.fields.remap_entity_refs(&entity_map);
            for layer in &mut imported.layers {
                if let LayerData::Entities(entities) = &mut layer.data {
                    for entity in entities {
                        entity.fields.remap_entity_refs(&entity_map);
                    }
                }
            }
        }

        if let Some(pos) = world_pos {
            imported.world_pos = pos;
        }

        let level_name = imported.name.clone();
        let size_px = imported.size_px;
        self.execute_command(Box::new(mv_core::commands::AddLevelCommand::new(
            world_id, imported,
        )));
        self.status_message = format!("Imported level '{level_name}' into '{world_name}'");
        Some(size_px)
    }

    /// Renders the shared `TilePicker` modal for entity instance `Tile` / `Array<Tile>` fields.
    pub fn render_entity_field_tile_picker(&mut self, ctx: &egui::Context) {
        use crate::shared::ui::tile_picker::{TilePickerEvent, TilesetData};
        use mv_core::fields::FieldValue;
        use mv_feature_entities::field_instance_commands::{
            EntityFieldUpdate, SetEntityFieldValuesCommand,
        };

        let Some((level_id, entity_ids, field_name, array_index, mut picker)) =
            self.entity_field_tile_picker.take()
        else {
            return;
        };
        let Some(ts_id) = picker.tileset_id else {
            return;
        };
        let Some(ts) = self.project.defs.tileset(ts_id).cloned() else {
            return;
        };
        let ts_data = TilesetData::from(&ts);
        let current_sel = picker.selected_tile_rect;
        picker.set_project_root(self.project_path.as_deref().and_then(|p| p.parent()));

        let mut close = false;
        match picker.show(ctx, &ts_data, current_sel) {
            TilePickerEvent::Selected(tile_rect) => {
                let rect = tile_rect_to_tileset_rect(tile_rect, &ts);
                let mut updates = Vec::new();
                if let Some(level) = self.project.level(level_id) {
                    for ent_id in &entity_ids {
                        let next_val = match array_index {
                            None => FieldValue::Tile(Some(rect)),
                            Some(idx) => {
                                let mut items = level
                                    .entity(*ent_id)
                                    .and_then(|e| match e.fields.get(&field_name) {
                                        Some(FieldValue::Array(v)) => Some(v.clone()),
                                        _ => None,
                                    })
                                    .unwrap_or_default();
                                if idx < items.len() {
                                    items[idx] = FieldValue::Tile(Some(rect));
                                } else {
                                    items.push(FieldValue::Tile(Some(rect)));
                                }
                                FieldValue::Array(items)
                            }
                        };
                        updates.push(EntityFieldUpdate {
                            entity_id: *ent_id,
                            field_name: field_name.clone(),
                            value: next_val,
                        });
                    }
                }
                if !updates.is_empty() {
                    self.execute_command(Box::new(SetEntityFieldValuesCommand::new(
                        level_id, updates,
                    )));
                }
                close = true;
            }
            TilePickerEvent::Closed => {
                close = true;
            }
            TilePickerEvent::None | TilePickerEvent::SecondaryClicked(_) => {}
        }

        if !close {
            self.entity_field_tile_picker =
                Some((level_id, entity_ids, field_name, array_index, picker));
        }
    }
}

/// Converts a grid-based [`crate::shared::ui::tile_bounds::TileRect`] to pixel [`mv_core::defs::TilesetRect`].
pub(crate) fn tile_rect_to_tileset_rect(
    tile_rect: crate::shared::ui::tile_bounds::TileRect,
    ts: &mv_core::defs::TilesetDef,
) -> mv_core::defs::TilesetRect {
    let tw = ts.tile_size.x.max(1);
    let th = ts.tile_size.y.max(1);
    let px_x = ts.padding + tile_rect.col * (tw + ts.spacing);
    let px_y = ts.padding + tile_rect.row * (th + ts.spacing);
    let px_w = tile_rect.w * tw + tile_rect.w.saturating_sub(1) * ts.spacing;
    let px_h = tile_rect.h * th + tile_rect.h.saturating_sub(1) * ts.spacing;
    mv_core::defs::TilesetRect::new(ts.id, px_x, px_y, px_w, px_h)
}

/// Converts a pixel [`mv_core::defs::TilesetRect`] back to a grid-based [`crate::shared::ui::tile_bounds::TileRect`].
pub(crate) fn tileset_rect_to_tile_rect(
    rect: mv_core::defs::TilesetRect,
    ts: &mv_core::defs::TilesetDef,
) -> crate::shared::ui::tile_bounds::TileRect {
    let tw = ts.tile_size.x.max(1);
    let th = ts.tile_size.y.max(1);
    let stride_x = tw + ts.spacing;
    let stride_y = th + ts.spacing;
    let col = rect.x.saturating_sub(ts.padding) / stride_x;
    let row = rect.y.saturating_sub(ts.padding) / stride_y;
    let w = ((rect.w + ts.spacing) / stride_x).max(1);
    let h = ((rect.h + ts.spacing) / stride_y).max(1);
    crate::shared::ui::tile_bounds::TileRect { col, row, w, h }
}

#[cfg(test)]
mod tile_rect_tests {
    use super::*;

    #[test]
    fn tile_rect_and_tileset_rect_round_trip() {
        let ts = mv_core::defs::TilesetDef {
            id: mv_core::id::TilesetDefId(7),
            tile_size: glam::UVec2::new(16, 20),
            padding: 2,
            spacing: 1,
            ..Default::default()
        };
        let orig = crate::shared::ui::tile_bounds::TileRect {
            col: 3,
            row: 2,
            w: 2,
            h: 3,
        };
        let px = tile_rect_to_tileset_rect(orig, &ts);
        assert_eq!(px.tileset_id, ts.id);
        assert_eq!(px.x, 2 + 3 * 17);
        assert_eq!(px.y, 2 + 2 * 21);
        assert_eq!(px.w, 2 * 16 + 1);
        assert_eq!(px.h, 3 * 20 + 2);
        assert_eq!(tileset_rect_to_tile_rect(px, &ts), orig);
    }
}
