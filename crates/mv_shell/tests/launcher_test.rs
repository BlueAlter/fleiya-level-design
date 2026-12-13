use std::path::PathBuf;

use mv_io::RecentProject;
use mv_shell::features::editor::app_mode::AppMode;
use mv_shell::features::editor::shell_app::ShellApp;
use mv_shell::features::project::launcher::{cover_uv, render_launcher};
use mv_shell::features::project::recent::visible_recent_projects;
use mv_shell::features::project::startup::{resolve_startup_target, StartupTarget};

#[test]
fn startup_prefers_cli_then_last_project_then_launcher() {
    fn scratch_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lc-launcher-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    let mut prefs = mv_io::AppPreferences::default();
    let cli = PathBuf::from("/tmp/cli.lcproj");
    assert_eq!(
        resolve_startup_target(Some(&cli), &prefs),
        StartupTarget::Project(cli.clone())
    );

    prefs.general.auto_open_last_project = true;
    prefs.general.last_project_path = Some("/definitely/missing.lcproj".into());
    assert_eq!(
        resolve_startup_target(None, &prefs),
        StartupTarget::Launcher
    );

    let dir = scratch_dir("startup");
    let project = dir.join("project.lcproj");
    std::fs::write(&project, "{}").expect("write");
    prefs.general.last_project_path = Some(project.display().to_string());
    assert_eq!(
        resolve_startup_target(None, &prefs),
        StartupTarget::Project(project)
    );

    prefs.general.show_launcher_on_startup = false;
    prefs.general.last_project_path = None;
    assert_eq!(resolve_startup_target(None, &prefs), StartupTarget::Editor);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn visible_recent_projects_skips_paths_that_no_longer_exist() {
    let dir = std::env::temp_dir().join(format!("lc-launcher-recent-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let present = dir.join("present.lcproj");
    std::fs::write(&present, "{}").expect("write");
    let entries = vec![
        RecentProject {
            path: present.display().to_string(),
            name: "Present".into(),
            opened_at: 1,
        },
        RecentProject {
            path: dir.join("gone.lcproj").display().to_string(),
            name: "Gone".into(),
            opened_at: 0,
        },
    ];
    let visible = visible_recent_projects(&entries);
    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].name, "Present");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn launcher_renders_headless_without_panicking() {
    let ctx = egui::Context::default();
    mv_canvas::theme::install_fonts(&ctx);
    mv_canvas::theme::apply(&ctx, mv_canvas::theme::ThemeChoice::Dark);
    let mut app = ShellApp::default();
    app.launcher.open();
    let mut output = ctx.run_ui(Default::default(), |ui| render_launcher(&mut app, ui));
    output.textures_delta.clear();
    assert!(app.launcher.visible);
    assert!(
        !output.shapes.is_empty(),
        "the launcher must paint its chrome"
    );
}

#[test]
fn banner_cover_uv_crops_instead_of_stretching() {
    let uv = cover_uv(
        egui::vec2(2000.0, 686.0),
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 200.0)),
    );
    assert!(
        (uv.width() - 1.0).abs() < 1e-4,
        "a wide target shows the full width"
    );
    assert!(
        (uv.height() - 500.0 / 686.0).abs() < 1e-4,
        "the crop trims top and bottom"
    );
    assert!(
        (uv.min.y - (1.0 - uv.height()) / 2.0).abs() < 1e-4,
        "the crop stays centred"
    );
}

#[test]
fn opening_a_recent_project_closes_the_launcher_and_enters_the_editor() {
    let mut app = ShellApp::default();
    let sample = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/sample_project/project.lcproj");
    let sample = sample.as_path();
    app.launcher.open();

    app.open_recent_project(sample).expect("sample opens");

    assert!(!app.launcher.visible);
    assert_eq!(app.active_mode, AppMode::Editor);
    assert_eq!(app.project_path.as_deref(), Some(sample));
    assert!(
        app.session.active_level.is_some(),
        "the first level must be focused"
    );
}

#[test]
fn creating_a_project_saves_it_and_records_it_as_recent() {
    let dir = std::env::temp_dir().join(format!("lc-new-project-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("project.lcproj");

    let mut app = ShellApp::default();
    app.create_project_at("My Game", &path)
        .expect("project saves");

    assert!(path.is_file(), "the project file must exist");
    assert!(dir.join("worlds").is_dir() || app.project.worlds.is_empty());
    assert_eq!(app.project.name, "My Game");
    assert_eq!(app.project_path.as_deref(), Some(path.as_path()));
    assert!(!app.is_dirty);
    assert!(!app.launcher.visible);
    assert_eq!(
        app.preferences.general.recent_projects[0].path,
        path.display().to_string()
    );

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn disabling_the_launcher_persists_and_clearing_recent_empties_the_list() {
    let mut app = ShellApp::default();
    app.preferences.general.show_launcher_on_startup = false;
    app.preferences.general.recent_projects = vec![mv_io::RecentProject {
        path: "/tmp/example.lcproj".to_string(),
        name: "Example".to_string(),
        opened_at: 1,
    }];
    app.save_preferences();
    assert!(!app.preferences.general.show_launcher_on_startup);

    app.clear_recent_projects();
    assert!(app.preferences.general.recent_projects.is_empty());
}
