//! Headless tests for the project launcher, startup policy, and recent projects.

use lc_shell::ShellApp;
use std::path::Path;

/// Path to the sample project, resolved from the `lc_shell` crate directory.
fn sample_project_path() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/sample_project/project.lcproj")
}

#[test]
fn opening_a_project_records_it_once_as_the_most_recent() {
    let mut app = ShellApp::default();
    let sample = sample_project_path();
    let sample = sample.as_path();

    app.open_project_from_path(sample).expect("sample loads");
    app.open_project_from_path(sample).expect("sample reloads");

    let entries = &app.preferences.general.recent_projects;
    assert_eq!(entries.len(), 1, "the same path must not be duplicated");
    assert_eq!(entries[0].path, sample.display().to_string());
    assert!(!entries[0].name.is_empty());
    assert_eq!(
        app.preferences.general.last_project_path.as_deref(),
        Some(entries[0].path.as_str())
    );
}
