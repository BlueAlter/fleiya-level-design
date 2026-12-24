//! Document and Panel views hosted in the shell docking layout.

use crate::context::EditorCtx;
use crate::selection::Selection;
use crate::viewport::Viewport;
use mv_core::command::DocKind;
use mv_core::project::Project;

use serde::{Deserialize, Serialize};

/// Unique identifier for dockable panels (e.g. Project, Layers, Console, Palette).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct PanelId(pub String);

impl PanelId {
    /// Creates a new panel identifier.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Returns a string slice of the panel identifier.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for PanelId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl From<&str> for PanelId {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}

impl From<String> for PanelId {
    fn from(s: String) -> Self {
        Self(s)
    }
}

/// Snapshot of a document's canvas view controls, shown by the editor top toolbar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasViewInfo {
    /// Current zoom factor (`1.0` = 100%).
    pub zoom: f32,
    /// Whether the visual grid is displayed.
    pub grid_visible: bool,
    /// Whether canvas tools snap to the grid.
    pub grid_snap: bool,
    /// Whether the translucent IntGrid overlay is shown over auto-tiled cells.
    pub intgrid_overlay: bool,
    /// Whether tile collision shapes are rendered on the canvas.
    pub collisions_visible: bool,
    /// Whether auto-layer rules are evaluated and rendered on the canvas.
    pub auto_rules_visible: bool,
}

/// Command emitted by the editor top toolbar and applied to a document canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasViewCommand {
    /// Zoom in around the canvas centre.
    ZoomIn,
    /// Zoom out around the canvas centre.
    ZoomOut,
    /// Fit the active level inside the canvas.
    Fit,
    /// Toggle the visual grid.
    ToggleGrid,
    /// Toggle grid snapping.
    ToggleSnap,
    /// Toggle translucent IntGrid overlay on auto-tiled cells.
    ToggleIntGridOverlay,
    /// Toggle tile collision shapes overlay.
    ToggleCollisions,
    /// Toggle evaluation/rendering of all auto-layer rules.
    ToggleAutoRules,
}

/// A document tab hosted in the central editor dock area.
pub trait DocumentView: Send {
    /// Formatted tab title shown in the document header.
    fn title(&self, p: &Project) -> String;

    /// Renders the document view contents.
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut EditorCtx);

    /// Checks if the underlying document still exists in the project.
    ///
    /// If this returns `false`, the shell automatically closes the tab.
    fn is_valid(&self, p: &Project) -> bool;

    /// Returns the corresponding target document kind.
    fn doc_kind(&self) -> DocKind;

    /// Returns the canvas view controls when this document owns a level canvas.
    fn canvas_view(&self) -> Option<CanvasViewInfo> {
        None
    }

    /// Applies a top-toolbar canvas command. Returns `true` when handled.
    fn handle_canvas_command(&mut self, _command: CanvasViewCommand, _p: &Project) -> bool {
        false
    }

    /// Downcast hook for shell-owned composite document views.
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        None
    }

    /// Mutable downcast hook for shell-owned composite document views.
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        None
    }
}

/// Workspace scope restricting where a dockable panel may be dragged and docked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum PanelWorkspaceScope {
    /// Main Level Editor workspace (`AppMode::Editor`).
    #[default]
    LevelEditor,
    /// Layers -> Auto-Tile workspace (`AUTO TILE` sub-tab).
    AutoTile,
    /// Layers -> Layer Definitions sub-tab.
    LayerDefs,
    /// Entity Definitions workspace (`AppMode::Entities`).
    Entities,
    /// Enum Definitions workspace (`AppMode::Enums`).
    Enums,
    /// Tileset Workspace (`AppMode::Tilesets`).
    Tilesets,
    /// Settings Workspace (`AppMode::Settings`).
    Settings,
    /// Shared across all workspaces.
    Global,
}

/// A dockable side or bottom panel view.
pub trait PanelView: Send {
    /// Unique identifier of the panel.
    fn id(&self) -> PanelId;

    /// User-visible title of the panel tab.
    fn title(&self) -> &str;

    /// Whether this panel tab can be dragged and re-docked across dock slots.
    fn can_dragable(&self) -> bool {
        true
    }

    /// Workspace scope within which this panel is allowed to be docked/moved.
    fn workspace_scope(&self) -> PanelWorkspaceScope {
        PanelWorkspaceScope::LevelEditor
    }

    /// Renders the panel contents.
    fn ui(&mut self, ui: &mut egui::Ui, cx: &mut EditorCtx);
}

/// Transient per-document view state that is not persisted in the project file.
#[derive(Debug, Clone)]
pub struct ViewState {
    /// Canvas viewport containing pan and zoom.
    pub viewport: Viewport,
    /// Currently active tool name, if any.
    pub active_tool: Option<String>,
    /// Active selection in this view.
    pub selection: Selection,
    /// Position of the floating inspector window, if open.
    pub floating_window_pos: Option<egui::Pos2>,
    /// Whether the floating inspector window is open.
    pub floating_window_open: bool,
    /// Whether the floating inspector window is pinned.
    pub floating_window_pinned: bool,
}

impl Default for ViewState {
    fn default() -> Self {
        Self {
            viewport: Viewport::default(),
            active_tool: None,
            selection: Selection::default(),
            floating_window_pos: None,
            floating_window_open: true,
            floating_window_pinned: false,
        }
    }
}
