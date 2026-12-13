# Project Launcher Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a startup project launcher that lists recent projects and can open, create, or browse projects before entering the Editor workspace.

**Architecture:** The launcher is app chrome, not a workspace: `ShellApp` renders it full-window between the top bar and status bar, outside the workspace rail. Recent-project data lives in `lc_io` preferences (additive, serde-defaulted), while all UI and startup policy live in `lc_shell::features::project`. Project creation reuses the existing asynchronous Save dialog instead of adding a folder-picker dependency.

**Tech Stack:** Rust 2024, egui/eframe 0.36, serde/serde_json, existing `lc_io` project + preferences IO, existing `FileDialogService`.

**Spec:** None — this plan is the first written spec. Product decisions are captured in the Decision Log below and must be copied into `docs/decisions/0021-project-launcher.md` in Task 7.

## Global Constraints

- `lc_core` stays egui-free and filesystem-free (AGENTS.md rule 1).
- UI code never mutates `Project` directly; use `Command` where a project already exists. Creating a brand-new project may use `Project::new` in the shell, matching the existing File > New path.
- References use stable IDs, never `Vec` indices (AGENTS.md rule 3).
- No new dependency without an ADR (AGENTS.md rule 8).
- `lc_io` preference changes must be additive and `#[serde(default)]`-safe so older `preferences.json` files still load.
- Docs and comments in English; UI copy uses the existing `SCREAMING LABEL` / sentence-case mix.
- Never silence checks, skip tests, or loosen lints (CONSTRAINTS.md).
- One task per branch/PR; `cargo build -p lc_app`, targeted tests, and targeted `cargo clippy` must be green before review.
- Never push; commits stay local.

## Decision Log

1. **Launcher is an overlay, not an `AppMode`.** A new workspace would need a rail icon and would appear in `WORKSPACE_RAIL_ITEMS`; the launcher is startup chrome. `ShellApp` gets a `LauncherState` and an early-return branch after the menu and status bars.
2. **Recent projects live in `preferences.json`.** One versioned file already exists and survives project switches. Entries are `{ path, name, opened_at }`, newest first, capped at 10, deduplicated by path.
3. **Display name is derived, not parsed.** `project.lcproj` uses its parent directory name; any other file uses the file stem. This avoids parsing every recent project file on startup.
4. **Missing projects are hidden from the list, not deleted from preferences.** A temporarily unmounted drive must not erase history; Settings offers an explicit clear action.
5. **New project = empty project + Save dialog.** The user types a name, then picks the destination with the existing Save dialog (`project.lcproj` default). No template picker in v1; an empty project matches File > New.
6. **Startup policy.** CLI argument wins; then `auto_open_last_project` when the last path exists; then the launcher when `show_launcher_on_startup` is true; otherwise an empty Editor. The old implicit sample-project fallback moves into a launcher card shown only when `examples/sample_project/project.lcproj` exists.
7. **Opening from the launcher always lands in the Editor workspace.** Workspace choice applies to normal startup, not to an explicit project pick.
8. **Unsaved work needs explicit consent.** While `is_dirty`, project-switching controls are disabled until the user checks "Discard unsaved changes".
9. **Banner is full-bleed.** The supplied key art is embedded as `assets/branding/launcher_banner.png` and painted edge-to-edge at the top of the launcher with zero margin or padding. It is cover-cropped, never stretched, and carries no text overlay; the wordmark and actions sit below it.

## Review Focus

- A recent project was moved or deleted: the launcher must render, hide or disable that entry without panicking or blocking the window.
- A recent or CLI `.lcproj` is corrupt: opening must show an error, keep the current in-memory project, and keep the launcher usable.
- The user has unsaved changes and clicks another project: nothing is replaced until "Discard unsaved changes" is checked.
- An older or newer `preferences.json` is read: missing fields default, unknown fields do not crash, and the recent list round-trips.
- No native dialog is available (headless CI): actions report a status message promptly and never hang.
- The banner asset is missing or corrupt: a missing file fails the build loudly; a failed runtime texture falls back to the panel fill instead of panicking.
- The window is very narrow or very wide: the banner cover-crops and never stretches or leaves letterbox bars.

---

### Task 1: Recent-project persistence in `lc_io`

**Files:**
- Modify: `crates/lc_io/src/preferences.rs`
- Test: `crates/lc_io/src/preferences.rs` (`#[cfg(test)] mod tests`)

**Interfaces:**
- Consumes: nothing new.
- Produces:
  - `pub const RECENT_PROJECT_LIMIT: usize = 10;`
  - `pub struct RecentProject { pub path: String, pub name: String, pub opened_at: u64 }`
  - `pub fn record_recent_project(entries: &mut Vec<RecentProject>, path: &Path, name: &str, opened_at: u64)`
  - `pub fn recent_project_name(path: &Path) -> String`
  - `GeneralPreferences { pub show_launcher_on_startup: bool, pub recent_projects: Vec<RecentProject>, .. }`

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn record_recent_project_moves_existing_entry_to_the_front_and_caps_the_list() {
    let mut entries = Vec::new();
    for i in 0..12 {
        record_recent_project(&mut entries, Path::new(&format!("/tmp/p{i}.lcproj")), "P", i as u64);
    }
    assert_eq!(entries.len(), RECENT_PROJECT_LIMIT);
    assert_eq!(entries[0].path, "/tmp/p11.lcproj");

    record_recent_project(&mut entries, Path::new("/tmp/p5.lcproj"), "Renamed", 99);
    assert_eq!(entries.len(), RECENT_PROJECT_LIMIT);
    assert_eq!(entries[0].path, "/tmp/p5.lcproj");
    assert_eq!(entries[0].name, "Renamed");
    assert_eq!(entries.iter().filter(|e| e.path == "/tmp/p5.lcproj").count(), 1);
}

#[test]
fn recent_project_name_prefers_the_folder_for_project_files() {
    assert_eq!(recent_project_name(Path::new("/games/MyGame/project.lcproj")), "MyGame");
    assert_eq!(recent_project_name(Path::new("/games/MyGame/MyGame.lcproj")), "MyGame");
    assert_eq!(recent_project_name(Path::new("/games/MyGame/other.lcproj")), "other");
}

#[test]
fn old_preferences_json_loads_with_launcher_defaults() {
    let json = r#"{"version":1,"general":{"language":"en-US"}}"#;
    let prefs: AppPreferences = serde_json::from_str(json).expect("old preferences must load");
    assert!(prefs.general.show_launcher_on_startup);
    assert!(prefs.general.recent_projects.is_empty());
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p lc_io preferences`
Expected: FAIL with `cannot find function record_recent_project` and missing fields.

- [ ] **Step 3: Implement the model**

Add the struct, constant, and two functions to `crates/lc_io/src/preferences.rs`. `record_recent_project` removes any entry whose `path` equals `path.to_string_lossy()`, inserts a new entry at index 0, and truncates to `RECENT_PROJECT_LIMIT`. `recent_project_name` uses the parent folder when the stem is `"project"`, otherwise the stem, falling back to `"Untitled"`. Extend `GeneralPreferences` and its `Default` with `show_launcher_on_startup: true` and `recent_projects: Vec::new()`.

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p lc_io preferences`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/lc_io/src/preferences.rs
git commit -m "feat(io): persist recent projects and launcher preference"
```

---

### Task 2: Record recent projects when a project is opened or saved

**Files:**
- Modify: `crates/lc_shell/src/features/editor/shell_app.rs`
- Test: `crates/lc_shell/tests/launcher_test.rs` (new)

**Interfaces:**
- Consumes: `lc_io::{RecentProject, record_recent_project, recent_project_name}` from Task 1.
- Produces: `ShellApp::record_recent_project(&mut self, path: &Path)` (private); recent entries updated by `open_project_from_path` and `save_project_to_path`.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn opening_a_project_records_it_once_as_the_most_recent() {
    let mut app = ShellApp::default();
    let sample = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/sample_project/project.lcproj");
    let sample = sample.as_path();

    app.open_project_from_path(sample).expect("sample loads");
    app.open_project_from_path(sample).expect("sample reloads");

    let entries = &app.preferences.general.recent_projects;
    assert_eq!(entries.len(), 1, "the same path must not be duplicated");
    assert_eq!(
        entries[0].path,
        sample
            .canonicalize()
            .unwrap_or_else(|_| sample.to_path_buf())
            .to_string_lossy()
    );
    assert!(!entries[0].name.is_empty());
    assert_eq!(
        app.preferences.general.last_project_path.as_deref(),
        Some(entries[0].path.as_str())
    );
}
```

Cargo runs integration tests with `CARGO_MANIFEST_DIR` at `crates/lc_shell`, so the sample resolves through `../../examples/`.

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test -p lc_shell --test launcher_test opening_a_project`
Expected: FAIL with an empty `recent_projects`.

- [ ] **Step 3: Implement recording**

Add a private helper that reads `SystemTime::now()`, calls `record_recent_project` with `&self.project.name`, and is invoked from both `open_project_from_path` and `save_project_to_path` right after `last_project_path` is set. Store the normalized path string exactly once; do not call `save_preferences` twice.

- [ ] **Step 4: Run the test to verify it passes**

Run: `cargo test -p lc_shell --test launcher_test opening_a_project`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/lc_shell/src/features/editor/shell_app.rs crates/lc_shell/tests/launcher_test.rs
git commit -m "feat(shell): record recently opened projects"
```

---

### Task 3: Launcher state, startup policy, and screen shell

**Files:**
- Create: `assets/branding/launcher_banner.png` (the supplied key art)
- Create: `crates/lc_shell/src/features/project/startup.rs`
- Create: `crates/lc_shell/src/features/project/launcher.rs`
- Create: `crates/lc_shell/src/features/project/recent.rs`
- Modify: `crates/lc_shell/src/features/project/mod.rs`
- Modify: `crates/lc_shell/src/features/editor/shell_app.rs`
- Modify: `crates/lc_shell/src/shared/branding.rs`
- Test: `crates/lc_shell/tests/launcher_test.rs`

**Interfaces:**
- Consumes: `lc_io::AppPreferences`, `RecentProject`.
- Produces:
  - `pub enum StartupTarget { Project(PathBuf), Launcher, Editor }`
  - `pub fn resolve_startup_target(cli: Option<&Path>, prefs: &AppPreferences) -> StartupTarget`
  - `pub fn visible_recent_projects<'a>(entries: &'a [RecentProject]) -> Vec<&'a RecentProject>`
  - `pub struct LauncherState { pub visible: bool, pub new_project_name: String, pub discard_unsaved: bool, pub error: Option<String> }` with `open`, `close`, `can_switch_project(is_dirty: bool) -> bool`
  - `pub fn render_launcher(app: &mut ShellApp, ui: &mut Ui)`
  - `pub fn cover_uv(image_size: egui::Vec2, target: egui::Rect) -> egui::Rect`
  - `lc_shell::shared::branding::launcher_banner_texture(ctx: &egui::Context) -> Option<egui::TextureHandle>`
  - `ShellApp::launcher: LauncherState`, `ShellApp::open_launcher()`

- [ ] **Step 0: Save the supplied banner art**

Place the provided key art at `assets/branding/launcher_banner.png` and verify it is a wide PNG (`file assets/branding/launcher_banner.png` must report a width greater than its height). Do not substitute a generated placeholder; `include_bytes!` in Step 3 embeds this exact file.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn startup_prefers_cli_then_last_project_then_launcher() {
    fn scratch_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lc-launcher-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        dir
    }

    let mut prefs = lc_io::AppPreferences::default();
    let cli = PathBuf::from("/tmp/cli.lcproj");
    assert_eq!(resolve_startup_target(Some(&cli), &prefs), StartupTarget::Project(cli.clone()));

    prefs.general.auto_open_last_project = true;
    prefs.general.last_project_path = Some("/definitely/missing.lcproj".into());
    assert_eq!(resolve_startup_target(None, &prefs), StartupTarget::Launcher);

    let dir = scratch_dir("startup");
    let project = dir.join("project.lcproj");
    std::fs::write(&project, "{}").expect("write");
    prefs.general.last_project_path = Some(project.display().to_string());
    assert_eq!(resolve_startup_target(None, &prefs), StartupTarget::Project(project));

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
        RecentProject { path: present.display().to_string(), name: "Present".into(), opened_at: 1 },
        RecentProject { path: dir.join("gone.lcproj").display().to_string(), name: "Gone".into(), opened_at: 0 },
    ];
    let visible = visible_recent_projects(&entries);
    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].name, "Present");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn launcher_renders_headless_without_panicking() {
    let ctx = egui::Context::default();
    lc_canvas::theme::install_fonts(&ctx);
    lc_canvas::theme::apply(&ctx, lc_canvas::theme::ThemeChoice::Dark);
    let mut app = ShellApp::default();
    app.launcher.open();
    let mut output = ctx.run_ui(Default::default(), |ui| render_launcher(&mut app, ui));
    output.textures_delta.clear();
    assert!(app.launcher.visible);
    assert!(!output.shapes.is_empty(), "the launcher must paint its chrome");
}

#[test]
fn banner_cover_uv_crops_instead_of_stretching() {
    let uv = cover_uv(
        egui::vec2(2000.0, 686.0),
        egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 200.0)),
    );
    assert!((uv.width() - 1.0).abs() < 1e-4, "a wide target shows the full width");
    assert!((uv.height() - 500.0 / 686.0).abs() < 1e-4, "the crop trims top and bottom");
    assert!((uv.min.y - (1.0 - uv.height()) / 2.0).abs() < 1e-4, "the crop stays centred");
}
```

Use `std::env::temp_dir()` with a process-unique suffix; do not add `tempfile` (it is not a dev-dependency in `lc_shell` or `lc_io`).

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p lc_shell --test launcher_test startup_ visible_recent launcher_renders`
Expected: FAIL with unresolved imports.

- [ ] **Step 3: Implement state, policy, and the static screen**

Create the three modules and register them in `features/project/mod.rs`. `resolve_startup_target` implements the Decision Log order and uses `Path::exists()`. `visible_recent_projects` filters by `Path::new(&entry.path).is_file()`. Add `LauncherState` and the `ShellApp` field (default hidden). In `ShellApp::ui`, after the status bar and before the workspace rail, render the launcher when visible:

```rust
if self.launcher.visible {
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(tokens.bg).inner_margin(egui::Margin::same(0)))
        .show(ui, |ui| crate::features::project::launcher::render_launcher(self, ui));
    return;
}
```

Render the full-bleed banner first, before any padded column. Add `launcher_banner_texture` to `shared/branding.rs` using the same `include_bytes!` + `image` + `ctx.load_texture` pattern as `icon_texture`, caching by `Id`. Reserve the banner with zero margin:

```rust
let banner_h = (ui.available_height() * 0.32).clamp(150.0, 300.0);
let (banner_rect, _) = ui.allocate_exact_size(
    egui::vec2(ui.available_width(), banner_h),
    egui::Sense::hover(),
);
match crate::shared::branding::launcher_banner_texture(ui.ctx()) {
    Some(texture) => ui.painter().image(
        texture.id(),
        banner_rect,
        cover_uv(texture.size_vec2(), banner_rect),
        egui::Color32::WHITE,
    ),
    None => ui.painter().rect_filled(banner_rect, egui::CornerRadius::ZERO, t.panel),
}
```

Then render a centered, padded column (max width 860 px) below the banner with the wordmark, a `RECENT PROJECTS` list placeholder, and action buttons wired in Task 4. The banner itself must not sit inside a `Frame` with an inner margin or inside the padded column.

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p lc_shell --test launcher_test`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/lc_shell/src/features/project crates/lc_shell/src/features/editor/shell_app.rs crates/lc_shell/tests/launcher_test.rs
git commit -m "feat(shell): add project launcher state and startup policy"
```

---

### Task 4: Launcher actions (open recent, continue, sample, settings)

**Files:**
- Modify: `crates/lc_shell/src/features/project/launcher.rs`
- Modify: `crates/lc_shell/src/features/editor/shell_app.rs`
- Test: `crates/lc_shell/tests/launcher_test.rs`

**Interfaces:**
- Consumes: `resolve_startup_target` inputs, `visible_recent_projects`, `ShellApp::open_project_from_path`, `open_first_level`.
- Produces:
  - `ShellApp::open_recent_project(&mut self, path: &Path) -> Result<(), lc_io::IoError>` — opens, opens the first level, sets `active_mode = Editor`, closes the launcher.
  - `ShellApp::open_launcher(&mut self)` — shows the launcher and clears `error`.

- [ ] **Step 1: Write the failing test**

```rust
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
    assert!(app.session.active_level.is_some(), "the first level must be focused");
}
```

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test -p lc_shell --test launcher_test opening_a_recent_project`
Expected: FAIL with `no method named open_recent_project`.

- [ ] **Step 3: Implement the actions**

Wire the recent cards and the Continue button to `open_recent_project`; on `Err`, set `launcher.error` and keep the launcher visible. Add "Open project…" calling `request_open_project_dialog`, "Sample project" shown only when `examples/sample_project/project.lcproj` exists, and a "Settings" ghost button that closes the launcher and sets `active_mode = AppMode::Settings`. Disable every project-switching control when `!launcher.can_switch_project(app.is_dirty)`.

- [ ] **Step 4: Run the test to verify it passes**

Run: `cargo test -p lc_shell --test launcher_test opening_a_recent_project`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/lc_shell/src/features/project/launcher.rs crates/lc_shell/src/features/editor/shell_app.rs crates/lc_shell/tests/launcher_test.rs
git commit -m "feat(shell): open projects from the launcher"
```

---

### Task 5: New-project flow through the Save dialog

**Files:**
- Modify: `crates/lc_shell/src/features/editor/shell_app.rs`
- Modify: `crates/lc_shell/src/features/project/launcher.rs`
- Test: `crates/lc_shell/tests/launcher_test.rs`
- Test: `crates/lc_shell/tests/file_dialog_test.rs`

**Interfaces:**
- Consumes: `FileDialogService::save_project_as`, `normalize_project_path`, `save_project_to_path`.
- Produces:
  - `pub fn request_new_project(&mut self, name: &str)`
  - `pub fn create_project_at(&mut self, name: &str, path: &Path) -> Result<(), lc_io::IoError>`
  - `FileDialogAction::NewProject` plus a private `pending_new_project_name: Option<String>`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn creating_a_project_saves_it_and_records_it_as_recent() {
    let dir = std::env::temp_dir().join(format!("lc-new-project-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("project.lcproj");

    let mut app = ShellApp::default();
    app.create_project_at("My Game", &path).expect("project saves");

    assert!(path.is_file(), "the project file must exist");
    assert!(dir.join("worlds").is_dir() || app.project.worlds.is_empty());
    assert_eq!(app.project.name, "My Game");
    assert_eq!(app.project_path.as_deref(), Some(path.as_path()));
    assert!(!app.is_dirty);
    assert!(!app.launcher.visible);
    assert_eq!(app.preferences.general.recent_projects[0].path, path.display().to_string());

    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn new_project_dialog_creates_the_project_after_the_path_is_picked() {
    // Extend the existing MockFileDialogService in file_dialog_test.rs with a
    // `save_project_as` outcome pointing at a temp `project.lcproj`.
    let dialogs = Arc::new(MockFileDialogService::default());
    let dir = std::env::temp_dir().join(format!("lc-launcher-new-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("project.lcproj");
    dialogs.set_save_path(path.clone());

    let mut app = ShellApp::default();
    app.set_file_dialog_service(dialogs.clone());
    app.launcher.open();
    app.request_new_project("My Game");
    while app.poll_file_dialogs() {}

    assert!(path.is_file());
    assert_eq!(app.project.name, "My Game");
    assert!(!app.launcher.visible);
}
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p lc_shell --test launcher_test creating_a_project --test file_dialog_test new_project`
Expected: FAIL with missing methods and variant.

- [ ] **Step 3: Implement the flow**

`request_new_project` trims the name, rejects empty names with `launcher.error = Some("Project name is required")`, stores the name in `pending_new_project_name`, and pushes a pending `FileDialogAction::NewProject` using `self.file_dialogs.save_project_as()`. In `apply_file_dialog_outcome`, on `Selected(path)` for `NewProject`, call `create_project_at(name, &normalize_project_path(path))`. `create_project_at` replaces the in-memory project with `Project::new(name)`, clears documents/undo, calls `save_project_to_path`, sets `active_mode = Editor`, and closes the launcher. Clear the pending name on cancel and unavailable.

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p lc_shell --test launcher_test --test file_dialog_test`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/lc_shell/src/features/editor/shell_app.rs crates/lc_shell/src/features/project/launcher.rs crates/lc_shell/tests
git commit -m "feat(shell): create new projects from the launcher"
```

---

### Task 6: Startup wiring, File menu, and Settings controls

**Files:**
- Modify: `crates/lc_app/src/main.rs`
- Modify: `crates/lc_shell/src/features/editor/menu.rs`
- Modify: `crates/lc_shell/src/features/settings/general.rs`
- Test: `crates/lc_shell/tests/settings_workspace_test.rs` (or a new `launcher_settings_test.rs`)

**Interfaces:**
- Consumes: `resolve_startup_target`, `StartupTarget`, `ShellApp::open_launcher`, `GeneralPreferences::{show_launcher_on_startup, recent_projects}`.
- Produces: startup behavior, `FILE > PROJECT LAUNCHER…`, `ShellApp::clear_recent_projects()`, and two Settings controls.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn disabling_the_launcher_persists_and_clearing_recent_empties_the_list() {
    let mut app = ShellApp::default();
    app.preferences.general.show_launcher_on_startup = false;
    app.preferences.general.recent_projects = vec![lc_io::RecentProject {
        path: "/tmp/example.lcproj".to_string(),
        name: "Example".to_string(),
        opened_at: 1,
    }];
    app.save_preferences(); // no-op without a preferences path; assert the in-memory flags
    assert!(!app.preferences.general.show_launcher_on_startup);

    app.clear_recent_projects();
    assert!(app.preferences.general.recent_projects.is_empty());
}
```

Add a headless render test for the Settings section if the existing file does not already render with a `ShellApp` fixture.

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test -p lc_shell --test settings_workspace_test launcher`
Expected: FAIL with `no method named clear_recent_projects`.

- [ ] **Step 3: Implement wiring**

In `main.rs`, replace the inline `candidate_path` chain with `resolve_startup_target(project_path_arg.as_deref(), &shell.preferences)`; on `Project(path)` attempt the open and fall back to `shell.open_launcher()` on error; on `Launcher` call `shell.open_launcher()`; on `Editor` do nothing. Remove the sample fallback from `main.rs`.

In `menu.rs`, add `PROJECT LAUNCHER…` to the File menu above "Open…". In `settings/general.rs`, add the "Show project launcher on startup" checkbox and a `CLEAR RECENT PROJECTS` ghost button (disabled when empty) that calls `ShellApp::clear_recent_projects()`; both persist via `save_preferences`.

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p lc_shell --test settings_workspace_test` and `cargo build -p lc_app`
Expected: PASS and a clean build.

- [ ] **Step 5: Commit**

```bash
git add crates/lc_app/src/main.rs crates/lc_shell/src/features/editor/menu.rs crates/lc_shell/src/features/settings/general.rs crates/lc_shell/tests
git commit -m "feat(app): launch the project launcher on startup"
```

---

### Task 7: ADR, manual checks, and final verification

**Files:**
- Create: `docs/decisions/0021-project-launcher.md`
- Modify: `docs/MANUAL_CHECKS.md`
- Possibly modify: `docs/QUESTIONS.md` (only if an open contract question remains)

- [ ] **Step 1: Write the ADR**

Record the Decision Log above, the rejected alternatives (new `AppMode`, separate recent-projects file, template picker in v1), and the consequence that `preferences.json` gains two fields.

- [ ] **Step 2: Add manual checks**

Append one checkbox per behavior: launcher on clean start, continue last project, recent entry opens, missing entry hidden, new project saved to disk, dirty-project guard, File > Project Launcher, settings toggle, headless dialog failure message, banner touches all three edges with no margin, banner keeps its aspect ratio when the window is resized.

- [ ] **Step 3: Run the full gate**

Run: `cargo build -p lc_app`, `cargo test -p lc_io`, `cargo test -p lc_shell --test launcher_test --test file_dialog_test --test settings_workspace_test`, `cargo clippy -p lc_io -p lc_shell --all-targets`.
Expected: build clean, tests PASS, no new clippy errors. Note the pre-existing `shared::ui::reorder_list` abort in the full `lc_shell` suite; it is not a regression.

- [ ] **Step 4: Commit**

```bash
git add docs/decisions/0021-project-launcher.md docs/MANUAL_CHECKS.md docs/QUESTIONS.md
git commit -m "docs: record project launcher decisions and manual checks"
```

---

## Self-Review

**Spec coverage:** Preferences (Task 1–2), startup policy (Task 3), launcher UI and actions (Task 3–4), new project (Task 5), startup/menu/settings (Task 6), documentation and verification (Task 7). The Review Focus items map to: missing paths (`visible_recent_projects`), corrupt project (Task 4 error path), unsaved guard (Task 4 `can_switch_project`), preferences compatibility (Task 1 serde test), headless dialogs (Task 5/6 status path).

**Deliberately out of scope:** project templates, thumbnails, drag-and-drop project import, cloud sync, and a separate launcher window. A template picker and thumbnails are the natural next iteration once the basic launcher ships.
