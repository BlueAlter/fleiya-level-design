//! Helpers for filtering and presenting recent projects in the launcher.

use std::path::Path;

use lc_io::RecentProject;

/// Returns recent-project entries whose `.lcproj` file still exists on disk.
///
/// Missing entries are hidden from the UI rather than deleted from preferences,
/// so a temporarily unmounted drive does not erase user history.
pub fn visible_recent_projects<'a>(entries: &'a [RecentProject]) -> Vec<&'a RecentProject> {
    entries
        .iter()
        .filter(|entry| Path::new(&entry.path).is_file())
        .collect()
}
