# ADR-0017 — Adopt `craft-ui` (`storytold/craft-libs`) for Workspace Panels and Enum UI

## Status
ACCEPTED (Spike verified on `feature/enum-craft-libs`)

## Context
Level Craft's Enum workspace (`crates/lc_shell/src/features/enums/`) previously used a fixed-width `egui::SidePanel` (`resizable(false)` with hardcoded inner width clamping), duplicated tab strip placement across `attributes.rs` and `view/mod.rs`, and hand-rolled section cards and rows. The user requested adopting real `storytold/craft-libs` panel, tab, split, section, and list components for resizable panels and cleaner workspace composition, starting with the Enum workspace and shared shell primitives.

Constraints:
- Golden Rule 8: no new dependency without an ADR in `docs/decisions/`.
- Architecture boundaries (`docs/02-architecture.md` & `xtask/src/arch_lint.rs`): `lc_core`, `lc_io`, and `lc_ui_api` must remain independent of `craft-*` UI crates; `craft-ui-*` crates belong only in `lc_shell` (and `lc_canvas` stays on `egui`).
- `storytold/craft-libs` targets Rust 1.95+ (workspace toolchain is pinned to 1.99.0 in ADR-0012) and pins `storytold/egui.git` (`0.37.0`) and `storytold/winit.git`.

## Decision
1. Pin `craft-ui-contract`, `craft-ui-widgets`, `craft-ui-panels`, `craft-behavior`, `craft-theme`, and `craft-i18n` in root `Cargo.toml` from `https://github.com/storytold/craft-libs` at revision `d84096ce140d5da629cb968ffd58dd46ce194a8d`, consumed **only** by `crates/lc_shell/Cargo.toml`.
2. Align the workspace `egui` ecosystem to `0.37.0`:
   - `egui = "0.37.0"`, `egui_extras = "0.37.0"`, `eframe = "0.37.0"`
   - `egui_dock = "0.22.0"`, `egui_commonmark = "0.26.0"` (completing ADR-0016's `0.37` upgrade rule)
   - `[patch.crates-io]` matching `craft-libs` (`storytold/egui.git` rev `b9770908e0f304896f9658d239a7b29cf8af1564`, `storytold/winit.git` rev `a517b3846ee8457d84ee4975110bfda6797c44dc`).
3. Update ADR-0014: remove `egui-phosphor` `0.14.0` (which pins `egui ^0.36`) and embed `assets/fonts/Phosphor.ttf` plus the 86 used Regular codepoints directly inside `crates/lc_canvas/src/phosphor.rs` under the existing MIT OR Apache-2.0 attribution in `ATTRIBUTION.md` and `assets/fonts/LICENSE-*.txt`. `lc_canvas::icons::Icon` public API stays unchanged.
4. Keep `lc_core`, `lc_io`, `lc_ui_api`, and all `lc_feature_*` crates untouched by `craft-*` crates. Shared workspace adapters (`SplitArea`, `Panel`, `TabStrip`, `Section`, `GroupBox`, `List`, `FieldGroup`) live in `crates/lc_shell/src/shared/ui/`.

## Consequences
- `SplitArea` / `Splitter`, `Panel`, `Section`, `GroupBox`, `TabStrip`, `List`, and `FieldGroup` from `craft-libs` compile cleanly alongside `egui_dock 0.22.0` and `egui_commonmark 0.26.0`.
- `lc_shell` installs the `craft_ui_contract` runtime (`InstallSpec`) once per `egui::Context` before rendering `craft-ui-*` components, including in headless tests.
- On Windows targets, `craft-win32` (`winsafe` with `comctl`) introduces `comctl32.dll` v6 imports (`TaskDialogIndirect`), so `crates/lc_shell/build.rs` (for integration tests) and `crates/lc_app/build.rs` (for the binary and its tests) embed `crates/lc_shell/windows/app.manifest` (`Microsoft.Windows.Common-Controls` `6.0.0.0`) using `windres` / `no-default-manifest.specs` on `gnu` or `/MANIFEST:EMBED` on `msvc`, preventing `STATUS_ENTRYPOINT_NOT_FOUND` (`0xc0000139`) with zero extra Cargo dependencies.
- All `egui` `0.37` deprecation warnings (`Id::new`, `ui.id()`, `WidgetType`, `vertical_align`) must be updated to keep `cargo clippy -- -D warnings` green.
