# Mapveil (`mv`) Refactor Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Refactor all `lc_` / `levelcraft` / `Level Craft` (and remaining `Fleiya` app-identity) names, crates, binaries, scripts, env vars, internal IDs, and active docs to `mv_` / `mapveil` / `Mapveil Level Design`.

**Architecture:** Execute the rename in dependency-safe waves so `cargo xtask check` (especially `arch_lint.rs`, which hardcodes crate prefixes and folder names) stays valid after each wave: (1) freeze naming & compatibility decisions, (2) rename workspace crates `crates/lc_*` -> `crates/mv_*` + `Cargo.toml` + `xtask/src/arch_lint.rs` + all `use lc_*` imports, (3) rename binary, `LevelCraftApp`, env vars, config dir, egui persistence/texture IDs, and internal test/log strings, (4) update `scripts/`, `prompts/`, and active root/architecture docs while preserving historical records as decided.

**Tech Stack:** Rust workspace (12 crates + `xtask`), Cargo, `egui` / `eframe`, PowerShell & Bash scripts.

**Spec:** User request (2026-12-13) + `AGENTS.md` + `CONSTRAINTS.md` + `docs/02-architecture.md`.

---

## Global Constraints

- `mv_core` (formerly `lc_core`) never depends on `egui` and never touches `std::fs`.
- `mv_io` (formerly `lc_io`) is the ONLY crate allowed to use `std::fs` and `serde_json`.
- `mv_feature_*` crates never depend on each other, `mv_io`, or `mv_shell`.
- `cargo xtask check` (`fmt`, `clippy -D warnings`, `test --workspace`, `arch_lint`) must pass after every major wave.
- Never silence lints (`#[allow(...)]` without ADR/reason), never skip/delete tests.

## Open Decisions to Confirm Before Execution

1. **Binary name** (`crates/lc_app/Cargo.toml` `[[bin]] name`): `levelcraft` -> `mapveil` (recommended) or `mv`?
2. **User config folder** (`crates/lc_io/src/preferences.rs` `CONFIG_DIR_NAME`): `"FleiyaLevelDesign"` -> `"MapveilLevelDesign"` (recommended: fallback-read from `"FleiyaLevelDesign"` if new folder has no `preferences.json`, write to `"MapveilLevelDesign"`).
3. **Legacy file formats & historical docs**:
   - Keep `.lcproj` read support in `file_dialog.rs` and `golden_test.rs`?
   - Standalone enum export (`.fleiyaenum`, `"fleiya.enum"`, `FleiyaEnumFile` in `enum_file.rs`): keep or migrate to `MapveilEnumFile` / `.mvenum` (while still reading `.fleiyaenum`)?
   - Historical `docs/tasks/T-*`, `docs/reviews/T-*`, `docs/decisions/0001..0021`, `Level Craft Example UI.figcraft`, `craft.json`: leave as historical archive or also update?

---

## Tracked Inventory (Verified Against Repo)

### 1. Workspace Crates, Directories & Architecture Lint (12 crates + `xtask`)
- `Cargo.toml`:
  - `members`: `crates/lc_core` .. `crates/lc_app` -> `crates/mv_core` .. `crates/mv_app`
  - `[workspace.package] authors = ["Level Craft Team"]` -> `["Mapveil Team"]`
  - `[workspace.dependencies]`: `lc_*` -> `mv_*`
- Crate directories & `Cargo.toml` `[package] name` (12 crates):
  - `crates/lc_core` -> `crates/mv_core`
  - `crates/lc_io` -> `crates/mv_io`
  - `crates/lc_ui_api` -> `crates/mv_ui_api`
  - `crates/lc_canvas` -> `crates/mv_canvas`
  - `crates/lc_feature_level` -> `crates/mv_feature_level`
  - `crates/lc_feature_tileset` -> `crates/mv_feature_tileset`
  - `crates/lc_feature_layers` -> `crates/mv_feature_layers`
  - `crates/lc_feature_enums` -> `crates/mv_feature_enums`
  - `crates/lc_feature_entities` -> `crates/mv_feature_entities`
  - `crates/lc_feature_world` -> `crates/mv_feature_world`
  - `crates/lc_shell` -> `crates/mv_shell`
  - `crates/lc_app` -> `crates/mv_app`
- `xtask/src/arch_lint.rs`:
  - Crate name checks (`"lc_core"`, `"lc_io"`, `"lc_ui_api"`, `"lc_canvas"`, `starts_with("lc_feature_")`, `starts_with("lc_")`, `"lc_shell"`, `"lc_app"`), `std::fs` exemption (`== "lc_io"`), error strings, and unit tests (lines 28–367).
- All Rust imports & crate references across `crates/*/src/**` and `crates/*/tests/**`:
  - `use lc_*::...`, `lc_*::...`, `extern crate`/doc-links (`crates/lc_core/src/lib.rs`, `crates/lc_shell/src/lib.rs`, etc.).

### 2. Binary, App Struct, Environment Variables, Config & Runtime IDs
- `crates/lc_app/Cargo.toml`: `[[bin]] name = "levelcraft"` -> `"mapveil"` (pending confirmation).
- `crates/lc_app/src/main.rs`:
  - `struct LevelCraftApp` -> `struct MapveilApp` (lines 4, 14, 156).
  - `std::env::var("FLEIYA_MODE")` -> `MV_MODE` (or `MAPVEIL_MODE`, optionally keep `FLEIYA_MODE` fallback).
- `crates/lc_shell/src/shared/file_dialog.rs`:
  - `LC_DISABLE_FILE_DIALOGS` -> `MV_DISABLE_FILE_DIALOGS` (lines 8, 167, 181; update any tests/docs referencing it).
- `crates/lc_io/src/preferences.rs`:
  - `CONFIG_DIR_NAME = "FleiyaLevelDesign"` -> `"MapveilLevelDesign"` (line 18) + doc comments (lines 17, 156).
- `crates/lc_canvas/src/theme.rs`:
  - `ACTIVE_THEME_SELECTION = "lc_active_theme_selection"` -> `"mv_active_theme_selection"` (line 394).
  - `FONTS_INSTALLED = "lc_canvas_fonts_installed"` -> `"mv_canvas_fonts_installed"` (line 1254).
  - Doc comments (`Level Craft` -> `Mapveil`) and test string `"LEVEL CRAFT"` (lines 1, 155, 1533).
- `crates/lc_shell/src/shared/branding.rs`:
  - `ICON_TEXTURE_NAME = "lc_brand_app_icon"` -> `"mv_brand_app_icon"` (line 8).
  - `ICON_TEXTURE_ID = "lc_brand_app_icon_handle"` -> `"mv_brand_app_icon_handle"` (line 9).
- `crates/lc_io/src/log.rs` & `crates/lc_shell/src/features/editor/console/ring_buffer.rs`:
  - Test temp dir `"lc_log_test_{}"` -> `"mv_log_test_{}"` (`log.rs:190`).
  - Test target `"lc_test"` -> `"mv_test"` (`ring_buffer.rs:330`).
- `crates/lc_core/tests/round_trip.rs`:
  - `"LevelCraft_Demo"` -> `"Mapveil_Demo"` (lines 196, 294).

### 3. Legacy `Fleiya` / `lcproj` Symbols & Comments
- `crates/lc_io/src/enum_file.rs` + `crates/lc_io/tests/enum_file_test.rs` + `crates/lc_shell/src/features/enums/{file.rs, view/file_ops.rs, view/types.rs, view/attributes.rs}` + `crates/lc_shell/tests/enum_characterization_test.rs` + `examples/sample_project/GoldenSample.fleiyaenum`:
  - `FleiyaEnumFile`, `FleiyaEnumDef`, `FleiyaEnumValueDef`, `FleiyaTileRect`, `ENUM_FILE_FORMAT = "fleiya.enum"`, `ENUM_FILE_EXTENSION = "fleiyaenum"`.
- `crates/lc_shell/tests/fleiya_features_test.rs`:
  - Rename file to `mapveil_features_test.rs` and `"Fleiya Level Design Project"` -> `"Mapveil Level Design Project"` (also in `enum_mode_test.rs`, `enum_window_features_test.rs`).
- `crates/lc_shell/src/features/layers/{auto_tile_groups_col.rs, auto_tile_modifiers.rs, auto_tile_rule_card.rs, auto_tile_rule_props.rs, group_context_menu.rs}`, `crates/lc_shell/src/features/editor/{dock_layout.rs, dock_panels.rs}`, `crates/lc_shell/src/shared/ui/{context_menu.rs, custom_data_dialog.rs}`:
  - Comments/docstrings mentioning `Level Craft` / `Fleiya` -> `Mapveil`.
- `crates/lc_io/tests/golden_test.rs:211` & `crates/lc_shell/src/shared/file_dialog.rs:135,193`:
  - `.lcproj` references (decide whether to retain for legacy read compatibility).

### 4. Scripts, Prompts, Localization & Active Docs
- `scripts/autopilot.sh`: header comment `# Level Craft autopilot` -> `# Mapveil autopilot`.
- `prompts/implementer.md`, `prompts/phase-a.md`, `prompts/reviewer.md`: `Level Craft` -> `Mapveil`, `lc_core` / `lc_ui_api` -> `mv_core` / `mv_ui_api`.
- `assets/localization/README.md`: `lc_ui_api::i18n` -> `mv_ui_api::i18n`.
- Root & active docs:
  - `AGENTS.md` (rename title, binary `mapveil`, `mv_core`/`mv_io`/`mv_ui_api`, repo folder `mapveil/`).
  - `CONSTRAINTS.md` (`mv_core`, `mv_io`, `mv_app`).
  - `ATTRIBUTION.md` (`Mapveil`, `mv_canvas::icons`).
  - `docs/PRD.md`, `docs/01-data-model.md`, `docs/02-architecture.md`, `docs/03-ui-layout.md`, `docs/04-multi-agent-workflow.md`, `docs/OWNERSHIP.md`, `docs/WORKSPACE_STANDARDS.md`, `docs/branches.md`, `examples/sample_project/README.md`.
- Historical / design artifacts (confirm scope):
  - `docs/tasks/T-*.md`, `docs/reviews/T-*.md`, `docs/decisions/*.md`
  - `craft.json`, `Level Craft Example UI.figcraft`

---

## Execution Phases (Bite-Sized Tasks)

### Task 1: Rename Workspace Crates (`crates/lc_*` -> `crates/mv_*`) & `arch_lint`
**Files:**
- Rename directories: `crates/lc_*` -> `crates/mv_*` (12 crates via `git mv`)
- Modify: `Cargo.toml`, `crates/mv_*/Cargo.toml`, `xtask/src/arch_lint.rs`, all `crates/mv_*/{src,tests,examples}/**/*.rs`
- [ ] **Step 1:** `git mv` all 12 crate directories from `crates/lc_*` to `crates/mv_*`.
- [ ] **Step 2:** Update `Cargo.toml` (`members`, `[workspace.dependencies]`, `authors`) and each crate's `Cargo.toml` (`name` + `mv_*` dependencies).
- [ ] **Step 3:** Update `xtask/src/arch_lint.rs` rules, `std::fs` path check, error messages, and unit tests from `lc_` to `mv_`.
- [ ] **Step 4:** Replace `lc_core`, `lc_io`, `lc_ui_api`, `lc_canvas`, `lc_feature_*`, `lc_shell`, `lc_app` imports and paths across `crates/mv_*/`.
- [ ] **Step 5:** Run `cargo xtask check` (expect Gate 1–4 green).
- [ ] **Step 6:** Commit (`refactor: rename workspace crates from lc_* to mv_*`).

### Task 2: Rename Binary, App Struct, Env Vars, Config Dir & Runtime IDs
**Files:**
- Modify: `crates/mv_app/Cargo.toml`, `crates/mv_app/src/main.rs`, `crates/mv_shell/src/shared/file_dialog.rs`, `crates/mv_io/src/preferences.rs`, `crates/mv_canvas/src/theme.rs`, `crates/mv_shell/src/shared/branding.rs`, `crates/mv_io/src/log.rs`, `crates/mv_shell/src/features/editor/console/ring_buffer.rs`
- [ ] **Step 1:** Update `[[bin]] name` in `crates/mv_app/Cargo.toml` and `LevelCraftApp` -> `MapveilApp` in `main.rs`.
- [ ] **Step 2:** Update `LC_DISABLE_FILE_DIALOGS` -> `MV_DISABLE_FILE_DIALOGS` and `FLEIYA_MODE` -> `MV_MODE` (update tests + docs).
- [ ] **Step 3:** Update `CONFIG_DIR_NAME` in `preferences.rs` (with fallback migration test if approved).
- [ ] **Step 4:** Update internal egui/texture IDs (`lc_active_theme_selection` -> `mv_active_theme_selection`, `lc_canvas_fonts_installed` -> `mv_canvas_fonts_installed`, `lc_brand_app_icon*` -> `mv_brand_app_icon*`).
- [ ] **Step 5:** Run `cargo xtask check` and commit.

### Task 3: Clean Up Remaining `Level Craft` / `Fleiya` Identifiers, Comments & Tests
**Files:**
- Modify/Rename: `crates/mv_shell/tests/fleiya_features_test.rs` -> `mapveil_features_test.rs`, `crates/mv_core/tests/round_trip.rs`, `crates/mv_io/src/enum_file.rs` (per legacy decision), UI docstrings/comments across `crates/mv_*/`.
- [ ] **Step 1:** Rename test file & test strings (`Fleiya Level Design Project` / `LevelCraft_Demo` -> `Mapveil`).
- [ ] **Step 2:** Apply decision on `.fleiyaenum` / `FleiyaEnumFile` and `.lcproj` compatibility.
- [ ] **Step 3:** Update comments/docstrings mentioning `Level Craft` or `Fleiya` in `crates/mv_*`.
- [ ] **Step 4:** Run `cargo xtask check` and commit.

### Task 4: Update Scripts, Prompts & Active Documentation
**Files:**
- Modify: `AGENTS.md`, `CONSTRAINTS.md`, `ATTRIBUTION.md`, `scripts/autopilot.sh`, `prompts/*.md`, `assets/localization/README.md`, `docs/PRD.md`, `docs/01-data-model.md`, `docs/02-architecture.md`, `docs/03-ui-layout.md`, `docs/04-multi-agent-workflow.md`, `docs/OWNERSHIP.md`, `docs/WORKSPACE_STANDARDS.md`, `docs/branches.md`, `examples/sample_project/README.md`
- [ ] **Step 1:** Update `AGENTS.md`, `CONSTRAINTS.md`, `ATTRIBUTION.md`, `scripts/autopilot.sh`, `prompts/*.md`, `assets/localization/README.md`.
- [ ] **Step 2:** Update active `docs/*.md` and `examples/sample_project/README.md` (keeping historical `docs/tasks/`, `docs/reviews/`, `docs/decisions/` intact unless requested).
- [ ] **Step 3:** Run final verification: `git grep -i -E "lc_|levelcraft|level-craft|level craft"` across active code/docs + `cargo xtask check`.
- [ ] **Step 4:** Commit.
