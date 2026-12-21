#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

//! `mv_io`: Multi-file JSON serialization, migrations, and project I/O.
//! The ONLY crate using `std::fs`.

pub mod def_files;
pub mod enum_file;
pub mod error;
pub mod format;
pub mod io;
pub mod log;
pub mod migrate;
pub mod open_target;
pub mod preferences;
pub mod shortcuts;

pub use def_files::{assign_stems, read_def_files, write_def_files};
pub use enum_file::*;

pub use error::IoError;
pub use format::{
    DefRef, DefRefs, LevelFile, LevelManifestEntry, ProjectFile, WorldFile, WorldManifestEntry,
    LEVEL_EXT, LEVEL_FORMAT, PROJECT_FORMAT, WORLD_FILE, WORLD_FORMAT,
};
pub use io::{load_level, load_project, read_bytes, save_project, SUPPORTED_VERSION};
pub use log::{RotatingLogConfig, RotatingLogWriter};
pub use open_target::{
    classify_opened_file, find_parent_project_file, resolve_project_for_file, OpenedFileKind,
};
pub use preferences::{
    default_preferences_path, load_editor_layout_file, load_preferences,
    load_preferences_or_default, recent_project_name, record_recent_project,
    save_editor_layout_file, save_preferences, AppPreferences, AppearancePreferences,
    CanvasPreferences, DocumentationDisplayMode, GeneralPreferences, ProjectSessionTabs,
    RecentProject, SavedProjectTab, SystemPreferences, ThemeFamilyPreference, ThemePreference,
    WorkspaceStartupMode, WorldRenderMode, PREFERENCES_VERSION, RECENT_PROJECT_LIMIT,
};
pub use shortcuts::{ShortcutAction, ShortcutBinding, ShortcutKey, ShortcutMap};
