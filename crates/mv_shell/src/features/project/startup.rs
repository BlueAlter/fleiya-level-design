//! Startup target resolution for CLI arguments, last project, and launcher.

use std::path::{Path, PathBuf};

use mv_io::AppPreferences;

/// Where the application should land immediately after startup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartupTarget {
    /// Open a specific `.lcproj` file from CLI or `auto_open_last_project`.
    Project(PathBuf),
    /// Show the full-window project launcher.
    Launcher,
    /// Land directly in an empty Editor workspace.
    Editor,
}

/// Resolves the initial screen or project according to the startup policy:
/// CLI argument -> `auto_open_last_project` (if path exists) -> launcher -> empty Editor.
pub fn resolve_startup_target(cli: Option<&Path>, prefs: &AppPreferences) -> StartupTarget {
    if let Some(path) = cli {
        return StartupTarget::Project(path.to_path_buf());
    }
    if prefs.general.auto_open_last_project {
        if let Some(last) = prefs.general.last_project_path.as_deref() {
            let p = Path::new(last);
            if p.exists() {
                return StartupTarget::Project(p.to_path_buf());
            }
        }
    }
    if prefs.general.show_launcher_on_startup {
        StartupTarget::Launcher
    } else {
        StartupTarget::Editor
    }
}
