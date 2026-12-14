# ADR-0023 — Project launcher and startup policy

**Status:** ACCEPTED (2026-12-14)

## Context

Mapveil used to start straight into a workspace. With no CLI argument it silently
opened `examples/sample_project/project.mvproj` when that folder existed, and otherwise
showed an empty Editor. There was no way to see what the user had open recently, no
obvious way to create a fresh project, and switching projects meant leaving whatever
was on screen.

The goal is a Tiled-style start screen: recent projects, continue last, open, create,
sample, and settings, shown before the editor. Requirements that shaped the design:

- The editor and the launcher must share one window; a second window or a separate
  binary would add platform-specific window handling.
- The supplied key art must render edge-to-edge at the top of the launcher with no
  margin, without stretching or covering it with text.
- Preferences must stay compatible with existing `preferences.json` files.
- `mv_core` must stay egui-free and filesystem-free; only `mv_io` touches disk.
- No new dependency without an ADR.

## Decision

1. **The launcher is app chrome, not an `AppMode`.** A workspace would need a rail icon
   and would appear in `WORKSPACE_RAIL_ITEMS`; the launcher is a startup overlay.
   `ShellApp` holds `LauncherState`, and `ShellApp::ui` returns early after the top bar
   and status bar while it is visible. The rail, docks and document area are untouched
   behind it.
2. **Recent projects live in `preferences.json`.** `GeneralPreferences` gains
   `recent_projects: Vec<RecentProject>` and `show_launcher_on_startup: bool`, both
   `serde(default)`-safe. Entries are `{ path, name, opened_at }`, newest first, capped
   at `RECENT_PROJECT_LIMIT = 10`, deduplicated by path.
3. **Display names are derived from the path, not parsed from the project.**
   `recent_project_name` uses the parent folder for a canonical `project.mvproj` and
   the file stem otherwise, so listing history never opens project files.
4. **Missing projects are hidden, not deleted.** `visible_recent_projects` filters by
   `Path::is_file`. An unplugged drive must not erase history; Settings offers an
   explicit `CLEAR RECENT PROJECTS` action.
5. **New project = empty project + existing Save dialog.** The launcher collects a name
   and reuses `FileDialogService::save_project_as`; the picked path is normalized to
   `.mvproj`, an empty `Project::new(name)` is saved, and the launcher closes into the
   Editor. No template picker or thumbnails in v1.
6. **Startup order.** CLI argument wins; then `auto_open_last_project` when the last
   path exists; then the launcher when `show_launcher_on_startup` is true; otherwise an
   empty Editor. The old implicit sample-project fallback moves into a launcher card
   shown only when the sample exists on disk.
7. **Opening from the launcher always lands in the Editor workspace.** The startup
   workspace preference applies to normal startup, not to an explicit project pick.
8. **Unsaved work needs explicit consent.** While `is_dirty`, project-switching
   controls are disabled until the user checks `Discard unsaved changes`. Opening a
   project failure keeps the current in-memory project and shows the error in the
   launcher instead of closing it.
9. **The banner is full-bleed.** `assets/branding/launcher_banner.png` is embedded with
   `include_bytes!`, decoded with the existing `image` PNG feature, and painted
   edge-to-edge above the content column with zero margin. `cover_uv` cover-crops it to
   the banner rect so the art keeps its aspect ratio at any window size; a decode
   failure falls back to the panel fill.
10. **Launcher settings are reachable from the launcher.** The Settings button closes
    the launcher and opens the Settings workspace with the rail hidden; `Back to
    Launcher` returns to the start screen. Any other navigation clears that flag.

Rejected alternatives:

- A new `AppMode::Launcher` with a rail icon: the launcher is not a workspace and
  should not compete with Editor/Layers/Entities/Tilesets/Enums.
- A separate `recent-projects.json`: another file to migrate for no benefit, since
  preferences already survive project switches.
- A folder picker or template dialog for new projects: adds a dependency or a large
  modal for a v1 that only needs "name + destination".

## Consequences

- `preferences.json` gains two fields. Older files still load because the general
  preferences struct is `#[serde(default)]`; unknown future fields keep being ignored.
- Recent entries can point at moved or deleted files. They stay in preferences, are
  hidden from the list, and are only removed by the explicit clear action.
- The launcher's recent list does not verify that a hidden project is still a valid
  Mapveil file; opening a corrupt file reports the usual `IoError` and keeps the
  launcher usable.
- The embedded 1920x640 PNG adds about 2.3 MB to the binary. Reducing it further would
  require re-exporting the art, not a dependency change.
- Thumbnails, templates, drag-and-drop project import, and cloud sync remain out of
  scope for this iteration.
