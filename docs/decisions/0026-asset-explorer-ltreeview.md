# ADR-0026 — Asset Explorer using `egui_ltreeview`

## Status
ACCEPTED (2026-12-25)

## Context
The Project panel was a flat list of worlds. The Asset Explorer replaces that
flat list with a project file tree that exposes every project asset as an
individual file node: the project root (`.mvproj`), categories (`Worlds` with
nested levels, `Entities`, `Enums`, `Tilesets`, `Layers`, `Level Fields`), and
each definition using its Mapveil file-format icon. It also needs persisted
File Tree / Split File Tree views, a Unity-style folder content area in Split
mode, and fixed Mapveil styling for folders, chevrons, rows and selection.

The tree must work with the workspace's `egui 0.36` (`0.36.2` in `Cargo.lock`).
`egui_ltreeview`'s current releases (0.10/0.11) target newer egui versions, so
the compatible release is `0.9.0`.

## Decision

### 1. Dependency
Add `egui_ltreeview = "0.9.0"` to the workspace and `mv_shell`. It is the only
new dependency. We deliberately do **not** enable its `persistence` feature:
that feature adds `serde` to `egui_ltreeview` and forwards `egui/persistence`,
which is already supplied by the workspace `egui`; more importantly it would
pull an extra `serde` dependency edge into `egui_ltreeview` for state we prefer
to own. The panel owns a `TreeViewState<AssetNode>` and persists only the
closed/open directory set itself.

### 2. Hierarchy and icons
`AssetNode` is a stable-ID enum:
`Root`, `Category(AssetCategory)`, `World(WorldId)`,
`Level { world_id, level_id }`, `EntityDef(EntityDefId)`, `EnumDef(EnumDefId)`,
`TilesetDef(TilesetDefId)`, `LayerDef(LayerDefId)`, `LevelField(FieldDefId)`.
Definitions are shown individually under their category, never grouped by
physical file (`entity.mve` / `enum.mvn`).

| Node | Icon |
|---|---|
| Project root | `.mvproj` SVG |
| World | `.mvw` SVG |
| Level | `.mvlevel` SVG |
| Entity | `.mve` SVG |
| Enum | `.mvn` SVG |
| Tileset | `.mvt` SVG |
| Layer | `.mvl` SVG |
| Level Field | `.mvproj` SVG (fallback) |

`file_icons.rs` has no `.mvf`/field icon. Level Fields are project-level schema
stored in `project.mvproj` and edited through the level custom fields modal, so
the `.mvproj` file icon is the closest existing format icon; the mapping is
kept in one function and can switch to a dedicated icon when one exists.

Root and categories are directory nodes with `ltreeview`'s custom closer drawn
as Mapveil `Icon::ChevronDown` / `Icon::ChevronRight` glyphs and category icons
drawn as `Icon::Folder`; root uses the `.mvproj` file icon. Row height is
`theme::ROW_H`, labels use Mapveil font families/colors, and the tree is
rendered inside a scoped `Visuals` override that maps `selection.bg_fill` to
`Tokens::selection_fill`, `selection.stroke` to `Tokens::selection_stroke`, and
indent lines / corner radii to Mapveil theme tokens instead of egui defaults.

### 3. Interaction and activation
Single click selects; `Action::Activate` (double-click / Enter) emits
`EditorEvent::OpenDocument(DocKind)` for worlds, levels, entities, enums,
tilesets and layers. Level Field activation emits
`EditorEvent::OpenLevelCustomFieldsModal`. World nodes remain directories with
a custom kebab row action and the existing themed context menu (`Open World
Tab`, `Add Level`, `Rename World`, `Delete World`). World drag/drop uses
`Action::Move` to reorder worlds via `ReorderWorldsCommand`; only drops onto the
`Worlds` category / world rows are accepted.

### 4. File Tree / Split view and persistence
`ExplorerPreferences { view: FileTree | Split, content_mode: Grid | List }` is
persisted through egui persisted data (`app.ron` under eframe), defaulting to
`FileTree` + `Grid`. **Split File Tree** uses the existing
`ResizableSplitPanel` (draggable divider) with the tree on the left and a
folder content area on the right. The content area shows the selected
folder/container's direct children (or the parent container with the selected
file highlighted) and offers Grid/List modes.

Per-project expand/collapse state is persisted as a closed-directory set keyed
by project identity (`iid` + project name) in egui persisted data too, and is
applied to the panel-owned `TreeViewState` when the project changes. This keeps
the state per project/session without touching the project file format.

## Consequences
- Replacing the flat world list changes row rendering to `egui_ltreeview`;
  world rename/kebab/context-menu tests adapt to the new tree rows.
- `ResizableSplitPanel` minimum widths are reduced in the Project panel so
  Split view remains usable in the default side-dock width.
- No `mv_core` or file-format changes are required.

## Alternatives rejected
- **`egui_ltreeview` 0.11** — requires egui 0.38, incompatible with workspace
  egui 0.36.
- **Built-in `persistence` feature** — pulls extra dependency edges for a state
  we need to scope per project; owning `TreeViewState` and persisting a closed
  set is smaller and explicit.
- **Grouping by physical definition file** — hides individual definitions and
  contradicts the requested asset-per-file hierarchy.
