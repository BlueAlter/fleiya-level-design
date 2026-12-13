---
id: T-0212
title: Photoshop-style startup splash with staged loading
status: todo
owner: -
role: shell
scope: [crates/lc_app/src, assets/branding, docs/MANUAL_CHECKS.md]
depends_on: []
skills: [incremental-implementation, test-driven-development]
---

# Splash screen (Photoshop-style startup)

## Goal

Opening the app shows a splash with the Mapveil illustration, the Marcellus
wordmark and a live loading status while startup work runs, so the user always
knows the app is alive and what it is doing. The splash then hands over to the
editor.

Today all startup work happens inside the `eframe::run_native` creation closure
(`crates/lc_app/src/main.rs:110-161`) before the first frame: install fonts, load
preferences, resolve the project path, parse the project, open the first level.
Nothing is painted until that is done, so the window shows a blank flash and the
user cannot tell a slow disk from a hang.

## What "Photoshop-like" means here

- Splash is the first thing drawn in the main window; no white flash, no cursor-only window.
- A short, honest list of stages with a status line each ("Membaca project…").
- A determinate progress bar driven by completed stages, never a fake percentage.
- Splash disappears when the work is done, not on a fixed timer; a minimum on-screen
  time (~900 ms) keeps it readable when startup is fast.

## Artwork

`assets/branding/splash-illustration.jpg` — 576×1728 (1:3), 412 KB, an
art-nouveau "scholar of the map" panel with an owl. It is downscaled from a
1152×3456 source; the source stays out of the repo, so treat 576 px as the
maximum display width and never upscale past 1728 px of height.

- Loaded once with `include_bytes!` and painted through `egui::Image`; egui caches
  the texture, so it is decoded on the first frame and never again.
- Drawn as a framed postcard on the left of the splash, aspect preserved
  (`fit_to_exact_size`), `corner_radius(4)`, plus a 1 px `tokens.border` hairline
  so the cream card does not float on a dark panel.
- 24 px margin from the window edges; the illustration's height is the window
  height minus those margins, so its width is that height / 3.
- No animation: no ken-burns, no parallax, no glow or drop shadow. Only the whole
  splash fades (150 ms in, 200 ms out).
- Hidden below 700 px of window width: the layout falls back to a centered
  wordmark-only splash (the minimum window is 640×420).
- On light themes the illustration stays as it is; do not tint or dim it.

At 820×500 the panel is ~452 tall and ~151 wide, leaving ~600 px for the
wordmark and progress column. At 1920×1080 it is ~1032 tall and ~344 wide, still
under the 576 px source width, so it never looks soft.

## Plan

### 1. Baseline the real startup cost (30 min, no code)

Instrument nothing yet. Time `levelcraft.exe` from process start to the first frame
(with an existing project), and note the cost of each part of the closure:

- fonts + theme
- `ShellApp::from_console` + `init_preferences`
- `open_project_from_path` (JSON parse, image decoding)
- `open_first_level`

Record the numbers in the task file. If the total is well under 150 ms, the splash
exists for perceived quality, not to hide waiting, and the 900 ms floor carries it.

### 2. Extract startup into a steppable state machine

New file `crates/lc_app/src/startup.rs`, no egui rendering in it:

```rust
pub struct StartupState { /* stage index, started_at, min_duration, done */ }
pub enum StartupStage { Preferences, Fonts, Project, Workspace, Refresh, Done }
impl StartupState {
    pub fn new(min_duration: std::time::Duration) -> Self;
    pub fn current(&self) -> StartupStage;
    pub fn advance(&mut self);
    pub fn progress(&self) -> f32;          // completed / total
    pub fn finished(&self) -> bool;         // all stages done AND min elapsed
    pub fn elapsed(&self) -> std::time::Duration;
    pub fn can_skip(&self) -> bool;         // finished || elapsed > 5 s
}
```

Unit tests in the same file: progress is 0 at stage 0 and 1 at `Done`; `finished()`
stays false until the minimum duration passes; `can_skip()` is false at 100 ms and
true after 5 s.

### 3. Run one stage per frame in `LevelCraftApp::ui`

`LevelCraftApp` gains `startup: StartupState`. While `!startup.finished()`:

- execute the *one* action for `startup.current()`, then `advance()`
- `ctx.request_repaint()` so the bar moves without input
- draw the splash and `return` (do not draw the editor yet)
- if `can_skip()` and (`Esc` pressed or primary click), force `advance` to `Done`

The actions move out of the `run_native` closure into methods that keep their
current order: `init_preferences`, `open_project_from_path`, `open_first_level`.
Fonts keep their existing two-frame dance: `install_fonts` + `apply` stay in the
closure, the first `ui` call still returns once so the font atlas rebuilds.

Failure handling stays as today: a failed project load logs a warning, the splash
shows the message in the status line for the remaining stages, and the editor opens
with the empty project. The splash must never trap the user.

### 4. Draw the splash

Same module tree, `render_splash(ui, &startup, &tokens)`:

- full-window fill with `visuals.panel_fill` (no transparent areas, no resize handles)
- left: the illustration, postcard style as described under **Artwork**
- right, left-aligned, vertically centered as one block:
  - wordmark "MAPVEIL" in the `brand` family at 34 px
  - "LEVEL DESIGN" at 10 px, letter-spaced 2.5, muted (`tokens.text_muted`)
  - gap, then the current stage label at 12 px (`tokens.text`)
  - progress bar 320×4 with accent fill, directly under the label
  - a 10 px muted line under the bar: `v{CARGO_PKG_VERSION}` on the left,
    `{done}/{total}` stages on the right
- the stage label carries a project-load error verbatim when startup failed
- everything centered; 150 ms fade-in, 200 ms fade-out after the last stage

Keep the column at a fixed 320 px width so the bar and the labels share one
edge; do not stretch the bar across the window at 4K.

Window size: keep the configured 820×500 and center the splash content. A smaller
splash window that grows into the editor (one window, `ViewportCommand::InnerSize`)
is a follow-up, not part of this task.

### 5. Verification

- `cargo test -p lc_app` (new unit tests) and `cargo test -p lc_shell --lib` still green.
- Manual, because a headless run cannot see it: add checkboxes to `docs/MANUAL_CHECKS.md`:
  - splash appears before any editor chrome, no white frame
  - illustration visible on the left, sharp, with the hairline frame
  - shrink the window to 640×420: illustration is dropped, content stays centered
  - status label changes at least twice
  - progress bar fills monotonically
  - splash leaves on its own, editor usable, project loaded
  - failed project path still reaches the editor with a warning
  - Esc skips after the minimum time
  - splash content is centered at 640×420 (minimum window) and at 1920×1080
- Log one `tracing::info!` per stage so the timings in step 1 can be re-checked later.

## Acceptance criteria

- [ ] Splash is the first frame; no blank/white frame before it
- [ ] Illustration is drawn on the left, never stretched or cropped, and is
      dropped (centered wordmark layout) below 700 px of window width
- [ ] Wordmark, stage label and progress bar share one 320 px column on the right
- [ ] Stages: preferences, project, workspace, refresh, with real status text
- [ ] Progress is stage-based and monotonic; total startup time not measurably worse
- [ ] Splash leaves by itself once startup finishes and the minimum time passed
- [ ] A project that fails to load still lands in the editor, message shown on splash
- [ ] Esc or click skips after the minimum time (or after 5 s if a stage stalls)
- [ ] `cargo xtask check` green; MANUAL_CHECKS entries added

## Out of scope

- Launcher / recent-projects start screen (separate task; needs new preference fields + ADR)
- Native pre-window splash or a second viewport
- Shrinking the window for the splash and growing it afterwards
- Splash when opening another project while the editor is already running

## Notes

- `assets/branding/splash-illustration.jpg` is AI-generated (Gemini). Say so in
  the PR body, so a later store listing can disclose it.
- Keep the asset at 576 px wide and under 500 KB. A bigger source belongs
  outside the repo; `include_bytes!` embeds it in the binary, which avoids a
  runtime path lookup before the project path is known.
- `lc_app` is a binary crate; tests live in `#[cfg(test)] mod tests` or in
  `crates/lc_app/src/startup.rs` and run with `cargo test -p lc_app`.
- Keep the existing `handle_edge_resize` and window-maximize persistence untouched;
  they only run once the editor is visible.
- Splash is drawn inside the borderless window, so the OS window controls stay
  hidden during it — that matches Photoshop, and nothing needs to be disabled.
- If the first frame still flashes, set `clear_color` to `panel_fill` (already done in
  `LevelCraftApp::clear_color`) and paint the splash fill edge-to-edge before anything else.
