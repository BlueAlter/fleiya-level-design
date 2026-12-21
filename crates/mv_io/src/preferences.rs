//! Persistent user preferences stored outside project files.
//!
//! Preferences live in the OS user configuration directory (outside `.mvproj`)
//! so editor theme, shortcuts, canvas feel, and system options follow the user
//! across projects.

use crate::error::IoError;
use crate::io::{format_json, write_file_atomic};
use crate::shortcuts::ShortcutMap;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Current preferences schema version.
pub const PREFERENCES_VERSION: u32 = 1;

/// Maximum number of recently opened projects kept in preferences.
pub const RECENT_PROJECT_LIMIT: usize = 10;

/// A project the user opened or saved, shown by the launcher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentProject {
    /// Absolute path of the project file.
    pub path: String,
    /// Display name derived from the project folder or file stem.
    pub name: String,
    /// Unix timestamp (seconds) of the last time the project was opened.
    pub opened_at: u64,
}

/// Records `path` as the newest recent project.
///
/// Existing entries for the same path are replaced so the list never holds
/// duplicates, and the oldest entries are dropped beyond [`RECENT_PROJECT_LIMIT`].
pub fn record_recent_project(
    entries: &mut Vec<RecentProject>,
    path: &Path,
    name: &str,
    opened_at: u64,
) {
    let path_string = path.to_string_lossy().into_owned();
    entries.retain(|entry| entry.path != path_string);
    entries.insert(
        0,
        RecentProject {
            path: path_string,
            name: name.to_string(),
            opened_at,
        },
    );
    entries.truncate(RECENT_PROJECT_LIMIT);
}

/// Derives a display name for a project file without reading the project.
///
/// A canonical `project.mvproj` uses its parent folder so two projects with the
/// default file name stay distinguishable; otherwise the file stem wins.
pub fn recent_project_name(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned());
    let parent = path
        .parent()
        .and_then(|parent| parent.file_name())
        .map(|name| name.to_string_lossy().into_owned());

    match stem.as_deref() {
        Some("project") => parent.unwrap_or_else(|| "Untitled".to_string()),
        Some(stem) if !stem.is_empty() => stem.to_string(),
        _ => "Untitled".to_string(),
    }
}

/// Subdirectory inside the user config root for Mapveil settings.
const CONFIG_DIR_NAME: &str = "MapveilLevelDesign";
/// File name of the persisted preferences JSON.
const PREFERENCES_FILE_NAME: &str = "preferences.json";

/// One persisted central editor document tab for a project session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedProjectTab {
    /// Tab kind: `"level"`, `"isolated_level"`, or `"world"`.
    pub kind: String,
    /// Stable level or world ID.
    pub id: u64,
    /// For unified tabs, whether World mode was active instead of Level mode.
    #[serde(default)]
    pub in_world_mode: bool,
    /// For unified tabs, the last active level ID inside that world.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_level_id: Option<u64>,
}

/// Persisted open tabs and active tab for a single project path.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ProjectSessionTabs {
    /// Open document tabs in display order.
    #[serde(default)]
    pub tabs: Vec<SavedProjectTab>,
    /// Index into `tabs` for the currently active tab.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_index: Option<usize>,
}

/// Top-level application preferences persisted across sessions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppPreferences {
    /// Schema version for forward migration.
    pub version: u32,
    /// General startup, language, and workflow behavior.
    pub general: GeneralPreferences,
    /// Visual theme, scaling, and chrome visibility preferences.
    pub appearance: AppearancePreferences,
    /// Default viewport, grid, and interaction preferences.
    pub canvas: CanvasPreferences,
    /// Auto-save, console defaults, and undo history limits.
    pub system: SystemPreferences,
    /// User-customizable global keyboard shortcuts.
    pub shortcuts: ShortcutMap,
    /// Per-project open editor tabs and active tab selection, keyed by project path.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub project_sessions: std::collections::BTreeMap<String, ProjectSessionTabs>,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            version: PREFERENCES_VERSION,
            general: GeneralPreferences::default(),
            appearance: AppearancePreferences::default(),
            canvas: CanvasPreferences::default(),
            system: SystemPreferences::default(),
            shortcuts: ShortcutMap::default(),
            project_sessions: std::collections::BTreeMap::new(),
        }
    }
}

/// Startup workspace choice applied when launching the desktop app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WorkspaceStartupMode {
    /// Open directly into the level and world Editor workspace.
    #[default]
    Editor,
    /// Open directly into the Layer Definitions workspace.
    Layers,
    /// Open directly into the Entity Definitions workspace.
    Entities,
    /// Open directly into the Tilesets workspace.
    Tilesets,
    /// Open directly into the Enum Definitions workspace.
    Enums,
    /// Open directly into the Settings workspace.
    Settings,
}

impl WorkspaceStartupMode {
    /// All selectable startup workspace modes, in workspace rail order.
    pub const ALL: [Self; 6] = [
        Self::Editor,
        Self::Layers,
        Self::Entities,
        Self::Tilesets,
        Self::Enums,
        Self::Settings,
    ];

    /// Display label for UI dropdowns.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Editor => "Editor Workspace",
            Self::Layers => "Layers Workspace",
            Self::Entities => "Entities Workspace",
            Self::Tilesets => "Tilesets Workspace",
            Self::Enums => "Enums Workspace",
            Self::Settings => "Settings Workspace",
        }
    }
}

/// General application behavior preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GeneralPreferences {
    /// Active UI language code (e.g. `"en-US"`).
    pub language: String,
    /// Re-open the last opened project on startup when available.
    pub auto_open_last_project: bool,
    /// Absolute path of the most recently opened or saved project.
    pub last_project_path: Option<String>,
    /// Prompt before closing or replacing unsaved changes.
    pub confirm_before_exit_unsaved: bool,
    /// Show the Editor (level/world) workspace in the rail and allow entering it.
    pub enable_editor_workspace: bool,
    /// Workspace mode selected when launching the editor.
    pub default_workspace: WorkspaceStartupMode,
    /// Show the project launcher at startup when no project is opened explicitly.
    pub show_launcher_on_startup: bool,
    /// Recently opened or saved projects, newest first.
    pub recent_projects: Vec<RecentProject>,
    /// Zoom percentage (10..=80) at which scrolling out in Level Mode enters World Mode.
    pub world_zoom_out_threshold_pct: u8,
}

impl Default for GeneralPreferences {
    fn default() -> Self {
        Self {
            language: "en-US".to_string(),
            auto_open_last_project: true,
            last_project_path: None,
            confirm_before_exit_unsaved: true,
            enable_editor_workspace: true,
            default_workspace: WorkspaceStartupMode::Editor,
            show_launcher_on_startup: true,
            recent_projects: Vec::new(),
            world_zoom_out_threshold_pct: 35,
        }
    }
}

/// Serializable theme preference mirroring `mv_canvas::theme::ThemeChoice`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemePreference {
    /// Follow the operating system dark/light preference.
    System,
    /// Studio Dark (default).
    #[default]
    Dark,
    /// Studio Light.
    Light,
    /// Pro Dark.
    ProDark,
    /// Pro Medium Gray.
    ProMedium,
    /// Pro Light.
    ProLight,
    /// Soft Dark.
    SoftDark,
    /// Soft Light.
    SoftLight,
    /// Solarized Dark.
    SolarizedDark,
}

/// Serializable theme family mirroring `mv_canvas::theme::ThemeFamily`.
///
/// The family picks the palette; [`ThemePreference`] still records the legacy
/// palette value and now acts as the dark/light/system mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ThemeFamilyPreference {
    /// Mapveil Studio palette (default).
    #[default]
    Studio,
    /// Catppuccin (Mocha / Latte).
    Catppuccin,
    /// Nord.
    Nord,
    /// Gruvbox.
    Gruvbox,
    /// Dracula (Dracula / Alucard).
    Dracula,
    /// Tokyo Night (Night / Day).
    TokyoNight,
    /// One Dark / One Light.
    OneDark,
    /// Solarized (Dark / Light).
    Solarized,
    /// Rosé Pine (Main / Dawn).
    RosePine,
    /// Kanagawa (Wave / Lotus).
    Kanagawa,
    /// Everforest.
    Everforest,
}

/// Appearance and chrome visibility preferences.
/// How workspace documentation is displayed in definition workspaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DocumentationDisplayMode {
    /// Show the `DOCUMENT` tab in the main workspace panel.
    #[default]
    TabBar,
    /// Hide the `DOCUMENT` tab and open documentation in a modal dialog.
    Dialog,
    /// Hide documentation completely.
    Disabled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppearancePreferences {
    /// Active editor color theme (legacy palette value; also the mode).
    pub theme: ThemePreference,
    /// Active theme family whose dark/light palette `theme` selects.
    pub theme_family: ThemeFamilyPreference,
    /// UI zoom multiplier (`0.75` to `2.0`).
    pub ui_scale: f32,
    /// Show the centered workspace title in the top menu bar.
    pub show_workspace_titles: bool,
    /// Show cursor grid coordinates in the status bar.
    pub show_status_bar_coords: bool,
    /// How workspace documentation is displayed.
    pub documentation_mode: DocumentationDisplayMode,
}

impl Default for AppearancePreferences {
    fn default() -> Self {
        Self {
            theme: ThemePreference::Dark,
            theme_family: ThemeFamilyPreference::Studio,
            ui_scale: 1.0,
            show_workspace_titles: true,
            show_status_bar_coords: true,
            documentation_mode: DocumentationDisplayMode::TabBar,
        }
    }
}

/// How levels are rendered inside the World overview canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WorldRenderMode {
    /// Solid blocks tinted with each tile's average color (LDtk style, fast on low-end GPUs).
    #[default]
    TileColor,
    /// Solid blocks using raw IntGrid value colors.
    IntGrid,
    /// Full textured tiles (heavier when zoomed out).
    Tiles,
}

impl WorldRenderMode {
    /// Human-readable label shown in the toolbar ComboBox.
    pub const fn label(self) -> &'static str {
        match self {
            Self::TileColor => "Tile Color",
            Self::IntGrid => "IntGrid",
            Self::Tiles => "Tiles",
        }
    }

    /// All selectable modes in ComboBox display order.
    pub const ALL: [Self; 3] = [Self::TileColor, Self::IntGrid, Self::Tiles];
}

/// Canvas and editing interaction defaults.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CanvasPreferences {
    /// Show grid overlay by default in new level views.
    pub show_grid_by_default: bool,
    /// Snap entity and tile operations to grid by default.
    pub snap_to_grid_by_default: bool,
    /// Show translucent IntGrid overlay over auto-tiled cells.
    pub show_intgrid_overlay: bool,
    /// Show tile collision shapes overlay.
    pub show_collisions: bool,
    /// Evaluate and render auto-layer rules on the canvas.
    pub show_auto_rules: bool,
    /// Rendering mode used for levels in World view.
    pub world_render_mode: WorldRenderMode,
    /// Scroll-wheel zoom multiplier (`0.25` to `3.0`).
    pub zoom_sensitivity: f32,
    /// Pan speed multiplier (`0.25` to `3.0`).
    pub pan_speed: f32,
    /// Pixel size of background transparency checkerboard tiles (`4` to `64`).
    pub checkerboard_tile_px: u32,
}

impl Default for CanvasPreferences {
    fn default() -> Self {
        Self {
            show_grid_by_default: true,
            snap_to_grid_by_default: true,
            show_intgrid_overlay: true,
            show_collisions: false,
            show_auto_rules: true,
            world_render_mode: WorldRenderMode::TileColor,
            zoom_sensitivity: 1.0,
            pan_speed: 1.0,
            checkerboard_tile_px: 16,
        }
    }
}

/// System-level runtime, logging, and safety preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SystemPreferences {
    /// Periodically save the active project when dirty and already pathed.
    pub auto_save_enabled: bool,
    /// Interval in seconds between automatic saves (`30` to `1800`).
    pub auto_save_interval_secs: u64,
    /// Enable debug-level messages in the console panel by default.
    pub console_default_debug: bool,
    /// Collapse consecutive identical log entries in the console panel.
    pub console_collapse_duplicates: bool,
    /// Maximum number of undo steps retained in memory (`20` to `1000`).
    pub max_undo_history: usize,
}

impl Default for SystemPreferences {
    fn default() -> Self {
        Self {
            auto_save_enabled: false,
            auto_save_interval_secs: 120,
            console_default_debug: false,
            console_collapse_duplicates: true,
            max_undo_history: 100,
        }
    }
}

/// Resolves the default OS-specific user preferences file path.
pub fn default_preferences_path() -> Option<PathBuf> {
    config_root_dir().map(|dir| dir.join(CONFIG_DIR_NAME).join(PREFERENCES_FILE_NAME))
}

fn config_root_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("LOCALAPPDATA"))
            .map(PathBuf::from)
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Library/Application Support"))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
    }
}

/// Loads user preferences from disk.
pub fn load_preferences(path: &Path) -> Result<AppPreferences, IoError> {
    let raw = fs::read_to_string(path).map_err(|e| {
        tracing::error!(path = %path.display(), error = %e, "Failed to read preferences file");
        IoError::Fs {
            path: path.to_path_buf(),
            source: e,
        }
    })?;

    serde_json::from_str(&raw).map_err(|e| {
        tracing::error!(path = %path.display(), error = %e, "Failed to parse preferences JSON");
        IoError::Json {
            path: path.to_path_buf(),
            source: e,
        }
    })
}

/// Loads user preferences from disk, returning defaults if the file is missing or unreadable.
pub fn load_preferences_or_default(path: &Path) -> AppPreferences {
    if !path.exists() {
        return AppPreferences::default();
    }
    match load_preferences(path) {
        Ok(prefs) => prefs,
        Err(err) => {
            tracing::warn!(
                path = %path.display(),
                error = %err,
                "Falling back to default preferences"
            );
            AppPreferences::default()
        }
    }
}

/// Atomically persists user preferences to disk, creating parent directories if needed.
pub fn save_preferences(prefs: &AppPreferences, path: &Path) -> Result<(), IoError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| {
                tracing::error!(
                    path = %parent.display(),
                    error = %e,
                    "Failed to create preferences directory"
                );
                IoError::Fs {
                    path: parent.to_path_buf(),
                    source: e,
                }
            })?;
        }
    }

    let json = format_json(prefs, path)?;
    write_file_atomic(path, json)?;
    tracing::info!(path = %path.display(), "Saved user preferences");
    Ok(())
}

/// Saves an arbitrary serializable editor layout struct as pretty JSON.
pub fn save_editor_layout_file<T: Serialize>(value: &T, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())?;
    Ok(())
}

/// Loads an arbitrary deserializable editor layout struct from JSON.
pub fn load_editor_layout_file<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn record_recent_project_moves_existing_entry_to_the_front_and_caps_the_list() {
        let mut entries = Vec::new();
        for i in 0..12 {
            record_recent_project(
                &mut entries,
                Path::new(&format!("/tmp/p{i}.mvproj")),
                "P",
                i as u64,
            );
        }
        assert_eq!(entries.len(), RECENT_PROJECT_LIMIT);
        assert_eq!(
            entries.first().map(|entry| entry.path.as_str()),
            Some("/tmp/p11.mvproj")
        );

        record_recent_project(&mut entries, Path::new("/tmp/p5.mvproj"), "Renamed", 99);
        assert_eq!(entries.len(), RECENT_PROJECT_LIMIT);
        assert_eq!(
            entries.first().map(|entry| entry.path.as_str()),
            Some("/tmp/p5.mvproj")
        );
        assert_eq!(
            entries.first().map(|entry| entry.name.as_str()),
            Some("Renamed")
        );
        assert_eq!(
            entries
                .iter()
                .filter(|entry| entry.path == "/tmp/p5.mvproj")
                .count(),
            1
        );
    }

    #[test]
    fn recent_project_name_prefers_the_folder_for_project_files() {
        assert_eq!(
            recent_project_name(Path::new("/games/MyGame/project.mvproj")),
            "MyGame"
        );
        assert_eq!(
            recent_project_name(Path::new("/games/MyGame/MyGame.mvproj")),
            "MyGame"
        );
        assert_eq!(
            recent_project_name(Path::new("/games/MyGame/other.mvproj")),
            "other"
        );
    }

    #[test]
    fn old_preferences_json_loads_with_launcher_defaults() {
        let json = r#"{"version":1,"general":{"language":"en-US"}}"#;
        let parsed: Result<AppPreferences, _> = serde_json::from_str(json);
        assert!(parsed.is_ok(), "old preferences must load");
        if let Ok(prefs) = parsed {
            assert!(prefs.general.show_launcher_on_startup);
            assert!(prefs.general.recent_projects.is_empty());
        }
    }
}
