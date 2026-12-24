//! State and category navigation model for the Settings workspace.

use mv_canvas::icons::Icon;
use mv_io::ShortcutAction;
use mv_ui_api::view::{PanelId, PanelWorkspaceScope};

use crate::features::editor::dock_layout::{BottomDockState, DockSlotState};
use crate::shared::ui::workspace_dock::{WorkspaceDockLayout, WorkspacePanelSpec};

/// Top-level category pages inside the Settings workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SettingsCategory {
    /// Startup, language, and workflow defaults.
    #[default]
    General,
    /// Theme palette, UI scale, and top/status bar chrome.
    Appearance,
    /// Viewport grid, snapping, zoom, and pan interaction.
    Canvas,
    /// Customizable global keyboard shortcuts with collision checks.
    Keybindings,
    /// Auto-save, console defaults, undo limits, and config storage.
    System,
    /// Active project name, file path, and schema version.
    ProjectGeneral,
    /// Default grid dimensions for newly created levels and layers.
    ProjectDefaults,
    /// Read-only worlds, levels, and definitions summary.
    ProjectContent,
    /// Project identifiers, allocation counters, and undoable-command details.
    ProjectAdvanced,
}

impl SettingsCategory {
    /// All categories in sidebar display order.
    pub const ALL: [Self; 9] = [
        Self::General,
        Self::Appearance,
        Self::Canvas,
        Self::Keybindings,
        Self::System,
        Self::ProjectGeneral,
        Self::ProjectDefaults,
        Self::ProjectContent,
        Self::ProjectAdvanced,
    ];

    /// Application-scoped categories.
    pub const APPLICATION: [Self; 5] = [
        Self::General,
        Self::Appearance,
        Self::Canvas,
        Self::Keybindings,
        Self::System,
    ];

    /// Project-scoped categories.
    pub const PROJECT: [Self; 4] = [
        Self::ProjectGeneral,
        Self::ProjectDefaults,
        Self::ProjectContent,
        Self::ProjectAdvanced,
    ];

    /// Returns `true` for categories scoped to the active project.
    pub const fn is_project(self) -> bool {
        matches!(
            self,
            Self::ProjectGeneral
                | Self::ProjectDefaults
                | Self::ProjectContent
                | Self::ProjectAdvanced
        )
    }

    /// Returns `true` when the category has values the footer can reset.
    pub const fn is_resettable(self) -> bool {
        !matches!(
            self,
            Self::ProjectGeneral | Self::ProjectContent | Self::ProjectAdvanced
        )
    }

    /// Display label in the sidebar and page header.
    pub const fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Appearance => "Appearance",
            Self::Canvas => "Canvas & Controls",
            Self::Keybindings => "Keybindings",
            Self::System => "System & Storage",
            Self::ProjectGeneral => "General",
            Self::ProjectDefaults => "Defaults",
            Self::ProjectContent => "Content",
            Self::ProjectAdvanced => "Advanced",
        }
    }

    /// Short description shown beneath the category heading.
    pub const fn description(self) -> &'static str {
        match self {
            Self::General => "Configure startup workspace, language, and project loading behavior.",
            Self::Appearance => {
                "Choose editor color palette, UI scale, and workspace chrome visibility."
            }
            Self::Canvas => {
                "Adjust default grid overlay, snapping, zoom sensitivity, and pan speed."
            }
            Self::Keybindings => {
                "Inspect and rebind global keyboard shortcuts with collision detection."
            }
            Self::System => {
                "Manage auto-save intervals, console defaults, undo history, and reset actions."
            }
            Self::ProjectGeneral => {
                "Name the active project and review its workspace file and schema version."
            }
            Self::ProjectDefaults => {
                "Set the default grid dimensions used when new levels and layers are created."
            }
            Self::ProjectContent => {
                "Review every world, level, and definition stored in this project."
            }
            Self::ProjectAdvanced => {
                "Inspect project identifiers, allocation seeds, and file details."
            }
        }
    }

    /// Semantic icon representing this category in the sidebar.
    pub const fn icon(self) -> Icon {
        match self {
            Self::General => Icon::Settings,
            Self::Appearance => Icon::Palette,
            Self::Canvas => Icon::Grid,
            Self::Keybindings => Icon::Play,
            Self::System => Icon::Debug,
            Self::ProjectGeneral => Icon::Project,
            Self::ProjectDefaults => Icon::Grid,
            Self::ProjectContent => Icon::Tree,
            Self::ProjectAdvanced => Icon::Sliders,
        }
    }

    /// Search keywords matched when filtering settings in the workspace.
    pub const fn keywords(self) -> &'static str {
        match self {
            Self::General => {
                "general startup language workspace editor auto open last project confirm exit"
            }
            Self::Appearance => {
                "appearance theme dark light color palette ui scale zoom title status bar icon set gallery"
            }
            Self::Canvas => "canvas grid snap zoom sensitivity pan speed checkerboard",
            Self::Keybindings => {
                "keybindings shortcuts hotkeys ctrl undo redo save workspace rebind"
            }
            Self::System => {
                "system storage auto save interval console debug collapse undo limit reset layout"
            }
            Self::ProjectGeneral => {
                "project general name title rename active current file path schema version"
            }
            Self::ProjectDefaults => {
                "project defaults default grid size dimensions width height new levels layers"
            }
            Self::ProjectContent => {
                "project content worlds levels entities tilesets enums layers counts summary"
            }
            Self::ProjectAdvanced => {
                "project advanced iid identifier seed next entity storage metadata file"
            }
        }
    }

    /// Returns `true` when this category matches a lowercase search query.
    pub fn matches_query(self, query_lower: &str) -> bool {
        if query_lower.is_empty() {
            return true;
        }
        self.label().to_lowercase().contains(query_lower)
            || self.description().to_lowercase().contains(query_lower)
            || self.keywords().contains(query_lower)
    }
}

/// Panel ID for the settings category list inside `PanelWorkspaceScope::Settings`.
pub const SETTINGS_PANEL_CATEGORIES: &str = "settings_categories";

/// Default scoped dock layout for the Settings workspace (category list in Left).
pub fn default_settings_dock_layout() -> WorkspaceDockLayout {
    let id = PanelId::new(SETTINGS_PANEL_CATEGORIES);
    WorkspaceDockLayout::new(
        PanelWorkspaceScope::Settings,
        vec![WorkspacePanelSpec::new(
            SETTINGS_PANEL_CATEGORIES,
            "Categories",
            PanelWorkspaceScope::Settings,
            true,
        )],
        DockSlotState::new(vec![id.clone()], Some(id)),
        DockSlotState::new(Vec::new(), None),
        DockSlotState::new(Vec::new(), None),
        BottomDockState::new(Vec::new(), None),
    )
}

/// Ephemeral UI state for the Settings workspace.
#[derive(Debug, Clone)]
pub struct SettingsViewState {
    /// Currently selected category in the left sidebar.
    pub selected_category: SettingsCategory,
    /// Search query filtering categories and settings rows.
    pub search_query: String,
    /// Action currently waiting for a key press to rebind, if any.
    pub capturing_shortcut: Option<ShortcutAction>,
    /// Transient inline notice shown in the settings header when non-empty.
    pub notice: Option<String>,
    /// Editable draft buffer for `Project.name` before committing a command.
    pub project_name_draft: String,
    /// Snapshot of `Project.name` that `project_name_draft` was synced from.
    pub synced_project_name: Option<String>,
    /// Scoped dock layout for the settings category sidebar.
    pub settings_dock_layout: WorkspaceDockLayout,
}

impl Default for SettingsViewState {
    fn default() -> Self {
        Self {
            selected_category: SettingsCategory::default(),
            search_query: String::new(),
            capturing_shortcut: None,
            notice: None,
            project_name_draft: String::new(),
            synced_project_name: None,
            settings_dock_layout: default_settings_dock_layout(),
        }
    }
}

impl SettingsViewState {
    /// Syncs `project_name_draft` when the active project name changes externally.
    pub fn sync_project_name(&mut self, current_name: &str) {
        if self.synced_project_name.as_deref() != Some(current_name) {
            self.project_name_draft = current_name.to_string();
            self.synced_project_name = Some(current_name.to_string());
        }
    }

    /// Focuses the CURRENT PROJECT group, keeping any project category already selected.
    pub fn focus_project(&mut self) {
        if !self.selected_category.is_project() {
            self.selected_category = SettingsCategory::ProjectGeneral;
        }
        self.capturing_shortcut = None;
    }
}
