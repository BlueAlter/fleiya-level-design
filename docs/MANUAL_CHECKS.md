# Level Craft — Manual Verification Checklist

Since agents cannot view graphical UI output directly, this document enumerates visual and interactive behaviors that a human tester should verify.

## Shell Layout and Docks (T-0008)
- [ ] **Window Launch**: Application launches with top menu bar, left dock, right dock, central document area, bottom dock, and bottom status bar.
- [ ] **Menu Bar**:
  - [ ] `File > New`: Prompts/resets to a new empty project.
  - [ ] `File > Open`: File dialog opens `.mvproj` file.
  - [ ] `File > Save`: Saves project to current path; status bar updates.
  - [ ] `Edit > Undo` (`Ctrl+Z`): Reverts last command when undo stack is not empty.
  - [ ] `Edit > Redo` (`Ctrl+Y` / `Ctrl+Shift+Z`): Re-applies undone command.
  - [ ] `View > Toggle Bottom Dock` (`Ctrl+``): Expands or collapses bottom dock.
  - [ ] `View > Reset Layout`: Restores docks and central tabs to default configuration.
- [ ] **Central Document Tabs**:
  - [ ] Tab title shows asterisk `*` when project has unsaved changes.
  - [ ] Double-clicking document in tree opens or focuses tab without duplicate tabs for the same `DocKind`.
  - [ ] Tabs can be dragged to split side-by-side or stacked in the central area.
  - [ ] Tab close button (`x`) closes the tab.
  - [ ] Deleting an underlying item (e.g. level or entity def) automatically closes the tab (`is_valid == false`).
- [ ] **Panel Docks (Left, Right, Bottom)**:
  - [ ] Panels cannot be dragged or dropped into the central document area.
  - [ ] Right-clicking panel tab header allows moving panel between Left, Right, and Bottom docks.
  - [ ] Active tab selection changes rendered panel content.
- [ ] **Collapsible Bottom Dock**:
  - [ ] Dragging the bottom dock handle resizes its height between the left and right docks without overlapping side docks.
  - [ ] Collapsing with `Ctrl+`` leaves a ~28px header bar in the center column only; editor area takes the freed height.
  - [ ] Moving the Console to the left or right dock and back via context menu works smoothly and updates the respective dock layout.
  - [ ] When expanded, clicking the active tab header collapses the dock to a thin header bar showing tab titles.
  - [ ] Clicking any tab title in the collapsed header expands the dock and activates that tab.
  - [ ] Resizing the bottom dock height is remembered when collapsed and re-expanded.
- [ ] **Status Bar**:
  - [ ] Displays grid coordinates under pointer (e.g. `[12, 8]`).
  - [ ] Displays active zoom percentage (e.g. `100%`).
  - [ ] Displays active tool name (e.g. `Select`).
  - [ ] Displays dirty status indicator (`* Unsaved changes` / `Saved`).

## Console Panel (T-0009)
- [ ] Log messages from `tracing` appear in Console panel with colored level indicators.
- [ ] Level filter buttons (Error, Warn, Info, Debug, Trace) toggle visibility of respective log levels.
- [ ] Search input filters messages in real time (case-insensitive on text and target module).
- [ ] Collapse checkbox groups consecutive identical log entries with a repeat badge `(xN)`.
- [ ] Auto-scroll checkbox keeps view pinned to the newest entries, pausing when unchecked.
- [ ] Clear button clears the log buffer.
- [ ] Copy button copies all filtered log entries to the system clipboard.
- [ ] Log lines with `DocKind` targets (e.g. `Level(42)`) show a navigation button that opens/focuses that tab.
- [ ] Worker thread logging streams into the console without blocking the UI thread.
- [ ] Rotating `logs/editor.log` file is maintained on disk and rolls over upon exceeding max file size.

## Project Panel (T-0010)
- [ ] Displays tree of Worlds, Levels, Entity Defs, Enum Defs, Tileset Defs, and Layer Defs.
- [ ] Double-clicking an item opens its document view in the central area.
- [ ] Context menus on World: Open World Tab, Add Level, Rename World, Delete World.
- [ ] Context menus on Level: Open Level, Rename Level, Duplicate Level, Move to Depth, Delete Level.
- [ ] Drag-and-drop a level onto a depth group moves level depth and issues an undoable `MoveLevelCommand`.
- [ ] Project save (`File > Save` or `Ctrl+S`) writes multi-file JSON hierarchy (`project.mvproj`, `entity.mve`, `enum.mvn`, `tilesets/*.mvt`, `layers/*.mvl`, `worlds/world_X/world.json`, `levels/level_Y.json`) via `lc_io`.

## Design System (T-0201)
Visual pass captured from a headless Xvfb run; the dark-theme screenshot was inspected at `/tmp/opencode/levelcraft7.png`.
- [x] Dark theme is the default: near-black surfaces, 1 px hairlines, zero corner radius.
- [x] Top bar uses the accent wordmark, mono uppercase menu labels and right-aligned theme/dirty/project HUD.
- [x] Left/right dock tabs use mono uppercase labels; the active tab is inverted with an accent underline.
- [x] Project panel uses a mono section header, tree rows and a ghost `ADD WORLD` action.
- [x] Bottom console uses filter chips, a search field, dedupe/follow toggles and mono log rows that truncate instead of overflowing.
- [x] Status bar uses mono HUD labels and a right-aligned status message.
- [ ] Light theme (`THEME` menu) has readable contrast on every surface.
- [ ] Open a level placeholder and verify the read-only canvas preview grid and checkerboard; real canvas selection/handles at 50%/100%/200% zoom belong to T-0101.
- [ ] Menus, context menus and dialogs have the intended shadow and no rounded corners.
- [ ] Dock tab drag/drop and panel move context menus still work after the restyle.
- [ ] All three bundled fonts render (no missing-glyph boxes) for Latin text and editor symbols.

## Design System: Workspace and Document Pages (T-0202)
Dark-theme screenshots inspected at `/tmp/opencode/levelcraft10.png` (empty
workspace), `/tmp/opencode/levelcraft13a.png` and `levelcraft13b.png` (Project
Settings, before/after scroll), `levelcraft21.png` (World page),
`levelcraft22.png` (Level page preview) and `levelcraft23.png` (empty state
restored after closing the last tab).
- [x] Empty workspace: centred card over a quiet 32 px grid; no red/green world axes; `OPEN PROJECT SETTINGS` opens a tab.
- [x] Empty workspace footer shows the project name and version without overflowing at the default window size.
- [x] Project Settings page: header, right-aligned metadata values, readable `0` values, and a scrollbar that does not cover values.
- [x] Project Settings empty state appears after scrolling and uses the same bordered block as the other pages.
- [x] World page: metadata and empty state fit without scrolling at the default window size.
- [x] Console toolbar stays on one row at the default bottom-dock width, including `DBG 4` and larger counts.
- [ ] Light theme: workspace card, hairline, muted text and accent tag remain legible.
- [ ] Resize to 960x600: the workspace card stays inside the central area, page text wraps, and the page scrolls when needed.
- [x] Level page: read-only canvas preview shows the checkerboard and 16 px grid; it does not pan, zoom or select.
- [x] Closing the last document returns to the workspace empty state.
- [ ] Long project names and long tileset paths truncate in `meta_row` instead of overflowing.

## Dock Interaction Polish (T-0203)
Headless Xvfb screenshots inspected at `/tmp/opencode/dock_reexpanded.png`,
`dock_drag_ghost2.png`, `dock_after_drop_right.png`,
`dock_reorder_indicator.png`, `dock_central_nodrop.png` and
`dock_max_height4.png`.
- [x] Expanding the Console after a collapse restores its remembered ~180 px height instead of filling the editor.
- [x] Drag the bottom-dock divider to the top: the expanded height stops at 55% of the central area and never covers the document area.
- [x] Dragging a panel tab shows a floating uppercase tab preview at the cursor.
- [x] Hovering a valid dock target highlights the slot with an accent hairline and shows a 2 px insertion line with end caps.
- [x] Dropping on a tab strip inserts at the indicated line; dropping on the slot content appends.
- [x] Same-slot reordering works (e.g. drag `PROJECT` before `CONSOLE` in the bottom dock).
- [x] Cross-slot moves work (e.g. `PROJECT` to the right or bottom dock) and update the status bar.
- [x] Dropping over the central document area shows a `NoDrop` cursor, no slot highlight, and cancels on release.
- [ ] Press `Esc` during a drag: the ghost and indicator disappear and the panel stays in its original dock.
- [ ] Drag a panel onto the collapsed bottom header: the dock expands and accepts the panel at the indicated index.
- [ ] Resize the window to 960x600 and repeat expand/collapse: the bottom dock stays within 55% and the Console toolbar still fits.

## Icon Set (T-0204)
- [ ] `Settings > APPLICATION > Appearance` shows an `ICON SET` gallery; every tile renders an icon and its semantic name without missing-glyph boxes.
- [ ] Dock collapse chevrons render the Phosphor caret at the same optical size as before the change.
- [ ] Close buttons in document tabs and panels render a crisp `x` glyph, not a painted line pair.
- [ ] Icons remain visible in HUD/mono labels (dock titles, status bar, console) and in proportional text.
- [ ] Light theme: icon ink uses the token colour and stays readable on panel/canvas surfaces.
- [ ] At 960x600 the icon gallery wraps and does not overflow the page width.
- [ ] Headless test mode (no installed fonts) does not panic and falls back to the proportional family.

## Level Tab: Canvas Host, Pan/Zoom & Inspector (T-0101)
- [ ] Opening a level from the Project panel opens a dedicated `LevelDocumentView` tab.
- [ ] Middle-mouse drag pans the canvas smoothly across world coordinates.
- [ ] Holding Space and dragging with primary mouse button pans the canvas.
- [ ] Mouse wheel zooms in and out focused on the current cursor position.
- [ ] Zoom buttons (+ / - / Fit) in the canvas overlay toolbar adjust zoom and center the level.
- [ ] The 16 px grid and level boundaries render crisp hairline strokes.
- [ ] Toggling grid snap and grid visibility via the overlay toolbar updates canvas drawing.
- [ ] Visible layers inside the level bounds are rendered; moving viewport completely away culls offscreen layers.
- [ ] The floating properties window is draggable by its header and clamps to canvas boundaries on resize.
- [ ] Clicking the collapse chevron on the floating window collapses the body to just the header bar.
- [ ] Clicking the pin button prevents dragging while pinned.

## Tileset Definition Tab & Tile Palette (T-0102)
- [ ] Opening a tileset opens a dedicated `TilesetDocumentView` document tab with name, asset path, tile size, spacing, and padding editors.
- [ ] Editing name, asset path, or dimensions dispatches an undoable `UpdateTilesetDefCommand`.
- [ ] Slicing preview renders the loaded texture with checkerboard background and overlay tile slice grid lines.
- [ ] Hovering over tiles in the preview highlights the hovered tile cell and displays its tile ID in the footer.
- [ ] Missing or invalid asset paths gracefully display an informative placeholder rather than panicking.
- [ ] The Tile Palette panel shows a tileset dropdown selector when multiple tilesets exist.
- [ ] Clicking a tile in the palette selects a single tile and emits `SetTileSelection(Some(TileSelection::single))`.
- [ ] Dragging across tiles in the palette selects a rectangular block and emits `SetTileSelection(Some(TileSelection::rect))`.
- [ ] Selected tiles render an accent outline and semi-transparent fill highlight in the palette.
- [ ] The "Clear" button in the palette toolbar deselects the current tile selection.
- [ ] Deleting a tileset cascades properly through referencing layer defs, enum values, and tile layers, and undo restores all references identically.

## Layer Definition Tab & Layers Panel (T-0104)
- [ ] Opening a layer definition opens a dedicated `LayerDefDocumentView` tab showing name, layer kind, grid size, tileset link, and IntGrid value editors.
- [ ] Editing layer definition name, kind, or grid dimensions dispatches an undoable `UpdateLayerDefCommand`.
- [ ] For IntGrid layers, adding/removing values or picking colors in the table updates definition and reverts cleanly.
- [ ] Layers panel displays an empty state ("No active level") when no level tab is active (`cx.active_level()` is None).
- [ ] When a level tab is active, the Layers panel lists its layer instances in top-to-bottom visual order (matching canvas render order).
- [ ] Clicking a layer row selects the layer, emits `SetActiveLayer(Some(id))`, and highlights the row with accent styling.
- [ ] Double-clicking a layer row opens the layer definition document view tab.
- [ ] Clicking the eye icon toggles layer visibility via `ToggleLayerVisibilityCommand` and updates the icon.
- [ ] Auto rule layers hide and show from the eye icon even on levels that never stored an instance for them (new levels start empty): the first click stores a hidden instance, the canvas stops painting the Auto tiles, and `Ctrl+Z` removes the instance again.
- [ ] Clicking "+ Add Layer" allows adding a new Tiles, IntGrid, or Entities layer, which instantiates layer instances across levels and selects the new layer.
- [ ] Moving layers up (▲) or down (▼) reorders project definitions and synchronizes level render order via `ReorderLayerDefsCommand`.
- [ ] Deleting a layer (🗑) cascades removal from the project definitions and all level layer instances with complete revert support.

## Tile and IntGrid Layer Painting (T-0103)
- [ ] In the Tile Palette panel, tool buttons (Paint, Erase, Rectangle, Fill, Eyedropper) switch the active tool and highlight the active button.
- [ ] With a Tiles layer active and a tile selected in the palette, clicking or dragging on the canvas stamps tiles with `PaintTilesCommand`.
- [ ] Dragging continuously across frame boundaries merges into a single undo entry; pressing `Ctrl+Z` reverts the entire stroke at once.
- [ ] Erase tool clears tiles to empty / sets IntGrid cells to 0, also merging continuous drags into a single undo entry.
- [ ] Rectangle tool drags from origin to destination and fills the rectangular region on release.
- [ ] Flood fill tool fills all contiguous matching cells iteratively without recursion overflow.
- [ ] Pressing `X` or `Y` key toggles horizontal / vertical flip of the placed tile.
- [ ] Eyedropper tool clicks any placed tile on the canvas and picks it into the tile palette selection.
- [ ] Viewport culling ensures only visible grid cells inside the canvas viewport are rendered.

## Entity Definition Tab & Field Editors (T-0106)
- [ ] Opening an entity definition in the Project panel opens an `EntityDefDocumentView` tab with name, colour, size, pivot, and tile controls.
- [ ] Editing metadata dispatches an undoable `UpdateEntityDefCommand`; one continuous drag is a single undo step.
- [ ] "Use Palette Tile" adopts the palette's primary tile; "Clear" removes it, both undoable.
- [ ] Adding a field with a valid unique name dispatches `AddEntityFieldCommand` and seeds the default on every existing instance.
- [ ] Duplicate or empty field names are rejected with an inline message and no command is emitted.
- [ ] Renaming a field or changing its type updates the definition and migrates instance values; undo restores both schema order and values.
- [ ] Changing a field type also rewrites its stored default to the new type (e.g. Int 10 -> String "10").
- [ ] Every field type renders a usable editor: Int, Float, Bool, String, Color, Enum, Point, EntityRef, and Array (add/remove items).
- [ ] Deleting a field removes it and its values; undo restores them.
- [ ] Deleting an entity definition is blocked while instances exist; "Force cascade" removes instances, clears dangling EntityRef values (instances, level fields, field defaults, arrays), and undo restores everything.

## Entity Layer, Tools & Floating Inspector (T-0107)
- [ ] With an Entities layer active, entity instances render as coloured rectangles at their level-local positions with pivot dots and name labels.
- [ ] The right/left dock shows an "Entities" panel listing every entity definition with its `#uid` and placed-instance count.
- [ ] Clicking "Place" in the Entities panel switches the tool to `Place #<uid>`; the status bar reads "Place Entity".
- [ ] Clicking the canvas while placing adds one instance snapped to the layer grid, selects it, and the Inspector shows its fields.
- [ ] Clicking an entity with the Select tool selects it; Shift-click toggles it in a multi-selection; clicking empty canvas clears the selection.
- [ ] Dragging a selected entity moves the whole selection snapped to the grid; one drag is a single undo step.
- [ ] Dragging the bottom-right corner of a single selected entity resizes it snapped to the grid; one drag is a single undo step.
- [ ] Delete/Backspace removes the selected entities; the selection clears and any `EntityRef` values (instances, level fields, field defaults, arrays) become `None`.
- [ ] Ctrl/Cmd+D duplicates the selection with new ids offset by one grid cell and selects the copies.
- [ ] The Inspector shows POSITION/SIZE for a single selection and edits them through move/resize commands.
- [ ] The Inspector lists all fields of a single selection; for multiple entities it shows only fields with the same name and type, marking differing values "(mixed)".
- [ ] Typing in a text field or dragging a numeric field commits one merged undo step per focus session; moving focus away starts a new step.
- [ ] EntityRef fields list all instances by `Def #id` and resolve the stored id after undo/redo.
- [ ] Undo after placing, moving, resizing, duplicating, deleting, or editing a field restores the exact previous project state.
- [ ] Switching between tile layers and entity layers keeps the matching tool active (tile painting vs entity editing).
- [ ] Focus an inspector text field, move the pointer over the canvas without clicking, press Backspace: only the text changes; the entity is not deleted.
- [ ] Drag a numeric inspector field, pause with the pointer held still, continue the drag: one undo reverts the whole drag.
- [ ] Open two levels; select an entity in A, switch to B: B's properties show level B (not A's entity), and Shift-click in B never keeps A's ids.
- [ ] Select an entity that lives on a non-active Entities layer and press Ctrl/Cmd+D: the copy stays on the same layer as its source.

## World Tab (T-0108)
- [ ] Opening a world from the project panel shows a world tab with level rectangles at their world positions.
- [ ] The active depth is full colour; levels on other depths are dimmed and painted underneath overlapping active levels.
- [ ] Clicking the active-depth level selects it (status/inspector reflect the level); clicking empty canvas clears the selection.
- [ ] Clicking or dragging a dimmed level on another depth does nothing until the depth selector switches to that depth.
- [ ] Double-clicking an active-depth level opens or focuses its level tab.
- [ ] In Free layout, dragging a level snaps to the grid (magnet state) and one undo reverts the whole drag.
- [ ] With grid snap off in Free layout, a dragged level keeps arbitrary world coordinates.
- [ ] GridVania snaps dragged levels to the world grid (project grid fallback when the world has no default grid).
- [ ] Linear H/V drags reorder the line and re-space all levels; one undo restores every position.
- [ ] Switching the layout selector to Linear H/V auto-arranges levels; the toolbar "Tidy" button re-runs arrangement/snapping for the current layout.
- [ ] "Add" creates a level at the view centre on the active depth and keeps the world tab focused.
- [ ] "Duplicate" copies the selected level with a new id offset by one grid cell and selects the copy.
- [ ] "Move" moves the selected level to the active depth and keeps the world tab focused.
- [ ] Each world opens in its own tab with independent camera/depth state; closing and reopening fits the view again.
- [ ] Middle-drag or Space+drag pans, the wheel zooms at the pointer, and "Fit" frames every level including an empty world.

## Inspector Panel: Layout & Focus
- [ ] World Settings, Level Properties and Layer rows line up as a two-column table: every label starts at the same x, every control starts at the same x, fills the remaining width, and uses the same row height (paired X/Y fields split the value column evenly).
- [ ] With a layer selected, the Inspector leads with LAYER (LEVEL) and keeps LEVEL PROPERTIES below it; the CUSTOM FIELDS block is gone from level mode (level fields stay in World Mode).
- [ ] Entering a level keeps the previous selection: a selected entity shows its fields, otherwise the previously active layer shows its layer properties immediately (no jump back to level or world properties).
- [ ] Opening a level whose previously active layer does not exist there shows that level's properties instead of an empty Inspector.
- [ ] Selecting a level in World Mode shows that level's properties in the Inspector, not the level the tab was originally opened with; clicking empty world canvas clears the level block, leaving WORLD SETTINGS alone.
- [ ] Painting tiles/IntGrid on a level opened from the world canvas (including a freshly added level) never changes the level camera: no unexpected fit or zoom-out after the first stroke.

## Native File Dialogs (T-0109)
- [ ] `File > Open...` opens the OS file picker filtered to `.mvproj`; choosing a project loads it and refreshes the project panel.
- [ ] Cancelling the open picker leaves the current project unchanged and shows `File dialog cancelled`.
- [ ] `File > Save As...` opens the OS save picker prefilled with `project.mvproj`; choosing a path writes the workspace and shows the saved path.
- [ ] Omitting the extension in `Save As` writes `<name>.mvproj` and remembers the normalized path.
- [ ] Launching with `LC_DISABLE_FILE_DIALOGS=1` and choosing Open/Save As shows the headless fallback status instead of a dialog, and the editor stays responsive.
- [ ] While a native dialog is open, the editor window keeps repainting and cancelling returns control immediately.

## Multi-tile Selection, Stamping & Canvas Copy/Paste (T-0205)
- [ ] Dragging a rectangle in the Tile Palette highlights every cell in the block and the status line reports `SELECTED: <w>x<h> BLOCK`.
- [ ] With a multi-tile palette block selected, the Paint tool stamps the whole block at the cursor, preserving its row-major layout and `X`/`Y` flip flags.
- [ ] Dragging with the Rectangle tool repeats the selected block across the dragged rectangle (pattern anchored at the rectangle's top-left) instead of filling it with the first tile only.
- [ ] Choosing the new "Select" tool and dragging on a Tiles or IntGrid canvas draws a rectangular region selection (`Selection::Tiles`), and clicking selects a single cell.
- [ ] With a canvas region selected, `Ctrl+C` reports `Copied <w>x<h> tile/IntGrid region` and `Ctrl+V` at the cursor stamps the same layout into the active layer of the matching kind.
- [ ] `Ctrl+Z` after a multi-tile stamp or a paste removes the whole operation in one step.
- [ ] `Ctrl+V` with an empty clipboard, no active layer, or a layer of the wrong kind reports a clear status message and does not mutate the project.

## Shared Searchable Picker / Tag Recall Popup (shared/ui-kit)
- [ ] Opening the enum window tag popup places the caret in the search field (it is focused and accepts typing immediately).
- [ ] Typing filters the tag list case-insensitively; clearing the field restores every tag; a query matching nothing shows "No results" and the popup stays open.
- [ ] Rows are 32 px tall with a flat hover fill, and hovering a row moves the keyboard highlight to it.
- [ ] Arrow Down/Up move the highlight, skip group headers and disabled (greyed) rows, and stop at both ends of the list.
- [ ] Enter assigns the highlighted tag and closes the popup; Escape closes it without assigning; clicking a row assigns that tag.
- [ ] With more than five tags the list scrolls inside the popup while the search field stays fixed; group headers do not count toward the five-row cap.
- [ ] Long tag names are truncated with an ellipsis and the full text appears in the hover tooltip.
- [ ] The enum window tag popup still renders as a flat list: same width (200 px), no group header above the tags, same row height as before.
- [ ] Grouped lists (multi-tag items, used by later tasks) list "Untagged" first, then tag names A-Z case-insensitively; an item with several tags appears under each of its groups.
- [ ] The "-- None --" row, when enabled by a caller, is the first row, is keyboard-selectable and reports "none" rather than an item.
- [ ] The tileset window has not changed in this task (its enum pickers are still plain combo boxes).

## Sub-Tab Strip (shared/ui-kit)
- [ ] Clicking ENUM DEF / DOCUMENT (in the enum mode and the floating enum window) never moves or resizes either tab; the strip stays put while the active border and fill swap.
- [ ] Both tabs render with the same font size and weight; only the active one uses the accent border/fill and accent text colour.
- [ ] Hovering a tab shows the pointing-hand cursor and clicking switches the active tab.

## Entity Workspace & LDtk Entity Parity (`AppMode::Entities`, `Ctrl+3`)
- [ ] Pressing `Ctrl+3`, clicking the Entities rail icon, or double-clicking an EntityDef in Project opens the full Entity Workspace (`ENTITY WORKSPACE`) with left entity list (`0..260px`, tinted collapsible tag-group headers and 1x1 `22x22` bound tile/color icons) and always-visible right `LIVE PREVIEW` column (`240px`, no footer bar).
- [ ] Creating (`+ New Entity`), duplicating, drag-reordering, toggling tag groups, filtering by name or `#tag`, and cascade-deleting Entity Definitions work cleanly and undo/redo in a single command step.
- [ ] Right-side `LIVE PREVIEW` stays pinned open without a collapse toggle and reflects live changes to color, fill/line opacity, `hollow`, `render_mode` (Shapes + Tilesets dropdown), `show_name`, 3x3 pivot anchor marker, and `TileRenderMode` (including `NineSlice` 9-slice border handles), while `Alt UI icon` uses searchable `tileset_select` + tile picker.
- [ ] `ENTITY SETTINGS` toggles all entity attribute rows (Misc options, Documentation, Tags, Size/Resizing, Editor visual, Opacities/Hollow, Alt UI icon, 3x3 Pivot point, Max count) while keeping `Entity identifier` + `Show identifier` visible above.
- [ ] `ENTITY VALUES` toggles open/collapsed as a unified section with fixed-height 2-column LDtk layout: outline-only left card (clicking `+ SINGLE VALUE` / `+ ARRAY` opens the 11-type colored grid popup; field type badges match popup colors), and scrollable default-fill right card filtering `GENERAL SETTINGS`, `VALUE SPECIFICATIONS`, and `DISPLAY` per active `FieldType`.
- [ ] On a Level Canvas, entity placement honors `max_count`/`limit_scope`/`limit_behavior` (`DiscardOldOnes`, `PreventAdding`, `MoveLastOne`), `allow_out_of_bounds`, 8-handle resize with `resizable_x`/`resizable_y`/`keep_aspect_ratio`, `hollow` click-through selection, field overlays (`RadiusPx`, `RadiusGrid`, `PointPath`, `RefLink*`), `Pick` mode for `Point`/`EntityRef`, and bidirectional `symmetrical_ref`.

## Layers Workspace, Auto-Tile Rules & World Layer Tags (`AppMode::Layers`, `Ctrl+2`)
- [ ] Pressing `Ctrl+2`, clicking the Layers rail icon, or double-clicking a LayerDef opens the Layers Workspace with 3 top sub-tabs (`LAYERS DEF`, `AUTO TILE`, `DOCUMENT`), collapsible tag groups in the left panel (`Untagged` + `#tag` A-Z), `+ New` kind-picker modal (`IntGrid`, `Tiles`, `Auto-Layer`, `Entities`), `#tag` search filtering, and pinned `LAYER PREVIEW` (`240px`).
- [ ] `LAYERS DEF`: displays 3 LDtk-aligned collapsible sections (`GENERAL LAYER SETTINGS`, `DISPLAY OPTIONS`, and `<TYPE> SETTINGS` — `ENTITIES SETTINGS`, `AUTOLAYER SETTINGS`, `INTGRID SETTINGS`, or `TILES SETTINGS`). `INTGRID SETTINGS` includes `Values interface icons`, framed `Grid values` with tile icon picker + color swatch + drag reorder, `Auto-layer tileset + EDIT RULES` jump button, and `BAKE AUTO-LAYER`; `ENTITIES SETTINGS` provides `MOVE EXISTING ENTITIES TO ANOTHER LAYER`; `TILES SETTINGS` provides the 3x3 `Tile pivot point` grid.
- [ ] `AUTO TILE` uninteractable mode: selecting `Tiles`, `Entities`, or an `IntGrid` layer without a bound tileset renders the entire `AUTO TILE` workspace dimmed (`0.55` alpha), locked with an info banner, and absorbs all clicks/drags while leaving tab switching (`LAYERS DEF` / `AUTO TILE` / `DOCUMENT`), left layer selection, and the mode rail interactive.
- [ ] `AUTO TILE` interactive mode (`RULES` + Center `RULE EDITOR` / `RULES ASSISTANT` + `LIVE SANDBOX PREVIEW`): `+ GROUP` opens `USE ASSISTANT (RECOMMENDED)` / `CREATE AN EMPTY GROUP`; Rules Assistant fills the wide Center Area (`1. INTGRID VALUES`, `2. GROUP OF RULES NAME`, `3. AUTO-RENDERED TILES` interactive slot grids + wide Tileset Atlas viewer, `4. OPTIONS -> Allow rules to stack`); Rule Cards use Phosphor icons (`Dice`, `Drop`, `HandPalm`, `FlipX`, `FlipY`, `Checker`, Modulo, `Perlin`); Rule Editor renders `Individual tiles`/`Rectangles of tiles`, hatched pattern grid with IntGrid tiles & `Prohibit` icon, `Enable help`, and `"Out-of-bounds" policy`; Live Sandbox renders purple match highlights on hovered/selected rules.
- [ ] World `Layer Tags` drawer: opening a World document tab and expanding `Layer Tags (N/M)` lets the user set `included_layer_tags` and `excluded_layer_tags` (`Tundra`, etc.), shows missing Auto-layer source warnings, and provides undoable `PRUNE INACTIVE LAYERS` cleanup without touching matching levels.

## Appearance Theme Families & Settings Panel
- [ ] `Settings > Appearance` shows a theme combo box listing `Studio`, `Catppuccin`, `Nord`, `Gruvbox`, `Dracula`, `Tokyo Night`, `One Dark`, `Solarized`, `Rosé Pine`, `Kanagawa`, and `Everforest`.
- [ ] Selecting a family repaints the whole editor immediately; switching between `Follow System`, `Dark`, and `Light` swaps that family's dark/light palette without resetting the family.
- [ ] The three mode buttons are 1:1 squares (32 px) with monitor/moon/sun icons and do not stretch across the card; the active one is accent-filled.
- [ ] Selecting `Follow System` follows an OS theme switch while the chosen family stays selected.
- [ ] The Settings detail page is a bordered panel flush to the workspace edges: the active category name sits at the left of the 28 px panel header and its description sits at the right, and the title is not repeated as a large title in the body.
- [ ] Search results use the same header layout (`Search Results` on the left + the query on the right) and the previous in-body search title is gone.
- [ ] The `SETTINGS` label is horizontally centred inside the left category panel.
- [ ] The Settings category list is a resizable left panel like the Enums, Entities, Layers, and Tilesets workspaces; dragging its right edge changes the width and the width persists.
- [ ] The Settings footer has a full outline on every side, so it no longer merges into the left category panel.
- [ ] The Settings search field is the shared text field: its text is left-aligned and vertically centred (left-centre, not left-top), at the compact 28 px height.
- [ ] The Enums left panel uses the same 12 px padding on every side as the Settings left panel; `+ New Enum` and the search field keep an even margin from the panel edges.

## Project Settings in the Settings Workspace
- [ ] The Settings sidebar groups `APPLICATION` (General, Appearance, Canvas & Controls, Keybindings, System & Storage) above `CURRENT PROJECT` (General, Defaults, Content, Advanced).
- [ ] Each `CURRENT PROJECT` category uses the shared 28 px detail header (`panel_header`): category title on the left and description on the right; a search query shows `Search Results` on the left and the query on the right.
- [ ] For `CURRENT PROJECT` categories the footer reads `Project changes are undoable and saved with the project`; `RESET SECTION` is disabled for General, Content, and Advanced, and enabled only for Defaults.
- [ ] `CURRENT PROJECT > General` edits the project name through an undoable command and shows the workspace file path and schema version; `Defaults` edits the default grid size and resets it through an undoable command; `Content` shows read-only world/level/definition counts plus the `ICON SET` gallery; `Advanced` shows the project IID, seed, and allocation counters with the undoable-save note.
- [ ] Command focus (`RenameProjectCommand`, `UpdateProjectSettingsCommand`) or `DocKind::ProjectSettings` from the console returns to the Settings workspace and focuses a `CURRENT PROJECT` category without creating or activating a standalone Project Settings tab.
- [ ] Any legacy `ProjectSettings` placeholder shows a moved-to-Settings notice pointing to `Ctrl+6` and `CURRENT PROJECT`, with no icon gallery.

## Biome Conditions Submenu & Two-Card Dialog Chrome
- [ ] Right-clicking an Auto-Tile rule group shows `Biome Conditions` with a right chevron; hovering or clicking it opens a submenu to the right instead of a modal dialog.
- [ ] The submenu starts with `REQUIREMENT` and two check rows (`Require any of`, `Exclude none of`); the active mode shows a checked box.
- [ ] Below a separator, the layer's biome enum name appears as an uppercase heading followed by one check row per enum value, using the enum value names.
- [ ] Clicking a check row toggles it and keeps the menu open, so several biome values can be selected in a row; each click is applied to the project immediately (visible after closing the menu).
- [ ] With no Biome Enum assigned to the layer, the submenu shows `No Biome Enum assigned` / `Assign one in LAYERS DEF` and no value rows; the two mode rows remain.
- [ ] Clicking outside the menu or pressing Escape closes both the submenu and the parent menu.
- [ ] In AUTO TILE -> RULE EDITOR -> group properties, the `Biomes:` button opens the same submenu and edits the unsaved group draft; the summary updates and the change is committed with the group.
- [ ] Every backdrop dialog (group color, out-of-bounds policy, duplicate & remap, sandbox biomes, rules assistant, multi-tileset selection, custom data, tile picker, confirm dialogs) now renders as two full-width cards with no gap: a header card and a content card.
- [ ] The header card is a full-width strip (40 px) with an uppercase title, `sunken` fill and a 1 px bottom border; dialogs with a close affordance show an X at the header's right edge.
- [ ] The content card has an inner margin of 16 px on every side, and its controls fill the content width instead of leaving an asymmetric strip.
- [ ] Dialog action rows split evenly across the content width with an 8 px gap: one button is full width, two buttons are 50/50, and three buttons share the row equally.
- [ ] The tile picker header reads `SELECT TILE` with its close X in the header, while its floating tileset dropdown stays inside the content card's top-left corner.

## Project Launcher, Startup Policy & Banner
- [ ] With no CLI argument and `show_launcher_on_startup` enabled, Mapveil starts on the launcher instead of an empty workspace; the top bar and status bar stay visible.
- [ ] While the launcher is open, the top bar shows only the app icon, the `Mapveil Level Design` wordmark and the window controls — the `FILE` dropdown and the centred workspace title (`EDITOR WORKSPACE`, etc.) are hidden, and both come back after leaving the launcher.
- [ ] The launcher heading `Mapveil Level Design` uses the same Marcellus SC brand face as the top-left wordmark, not the bold sans heading font.
- [ ] The banner touches the left, right and top edges of the launcher area with no margin, padding, rounded corner or letterbox bar, and no text is painted over the art.
- [ ] Resizing the window very wide, very tall or narrow keeps the banner cover-cropped with its aspect ratio intact (no stretch); the launcher content stays centred at up to 860 px wide.
- [ ] A clean profile with no history shows `No recent projects yet.` and the actions remain usable.
- [ ] `Continue` opens the newest existing recent project, focuses its first level, and enters the Editor workspace.
- [ ] Clicking a recent row opens that project; a row whose file was moved or deleted is not listed, and the rest of the list still works.
- [ ] `Open project…` uses the native Open dialog; cancelling leaves the launcher as it was, and `Unavailable` (headless) reports a status message without hanging.
- [ ] `Create project…` with a name asks for a destination through the Save dialog, writes `<name>/project.mvproj` (extension added automatically), opens the Editor, and adds the project to the recent list.
- [ ] `Create project…` with an empty or whitespace-only name shows `Project name is required` and does not open a dialog.
- [ ] A corrupt `.mvproj` chosen from the launcher shows the error inside the launcher, keeps the current in-memory project, and leaves the window responsive.
- [ ] With unsaved changes, every project-switching control except `Settings` is disabled until `Discard unsaved changes` is checked; checking it enables them without discarding anything by itself.
- [ ] `Sample project` appears only when `examples/sample_project/project.mvproj` exists and opens that project in the Editor.
- [ ] `Settings` closes the launcher, opens the Settings workspace without the workspace rail, and `Back to Launcher` returns to the start screen.
- [ ] `FILE > PROJECT LAUNCHER…` opens the launcher from any workspace; `FILE > New` and `Open…` still behave as before.
- [ ] With `auto_open_last_project` enabled and an existing last path, startup opens that project directly; with it disabled, startup uses the launcher (or the empty Editor when the launcher is disabled).
- [ ] A CLI path such as `mapveil path/to/project.mvproj` still wins over preferences; an unreadable path falls back to the launcher instead of blocking startup.
- [ ] `Settings > STARTUP & WORKFLOW` shows `Show project launcher on startup` and `CLEAR RECENT PROJECTS` (disabled when the list is empty); both changes persist across restarts.
- [ ] An older `preferences.json` without the launcher fields loads with the launcher enabled, an empty recent list, and no parse error.

## Inline Rename and Text-Input Commit
- [ ] In AUTO TILE, double-clicking a rule-group name starts rename mode without expanding or collapsing the group; the chevron alone still toggles expand/collapse.
- [ ] While renaming a rule group, pressing Enter, clicking outside the field, or clicking another group commits the new name; Escape reverts it.
- [ ] Clicking outside any shared text field (project name in Settings, launcher project name, identifier fields) commits the value without requiring Enter; Escape still cancels.
- [ ] Typing a project name in the launcher and pressing Enter starts the Create-project Save flow without clicking `Create project…`; clicking empty launcher space does the same, while clicking another launcher action performs that action instead.

## Form Label Wrapping and Elision
- [ ] Long form labels such as `Values interface icons`, `Advanced operations`, `Optional "guide" grid`, `Override Entity color`, `Allowed references`, `Only show excerpt`, `Auto-Layer source`, and `Auto-layer tilesets` wrap onto at most two lines inside the fixed label column without overlapping the control or changing the 32 px row height.
- [ ] A deliberately overlong label (more than two wrapped lines) is shortened with `…`; hovering it shows the full label in a tooltip.
- [ ] Controls in wrapped-label rows still start at the same horizontal x as controls in single-line-label rows.

## Item Component Right-Click Context Menu
- [ ] Right-clicking anywhere on a definition item, world item, or entity field item opens its context menu at the pointer, even when the click lands on the item's label or badge, without using the kebab button.
- [ ] Clicking the kebab button still opens the same menu.
- [ ] An item whose `use_context_menu` guard is `false` does not open a menu on right-click.

## IntGrid Interface Icons and Multi-Tileset Picking
- [ ] In `LAYERS DEF` > `INTGRID SETTINGS`, `Values interface icons` shows an always-enabled `Select Tilesets` button with a `(N)` count — it is never disabled, even when the layer has no tileset.
- [ ] The `Select Tilesets` dialog lists every project tileset with checkboxes and a search field; checking several keeps all of them, and the first checked one is marked `DEFAULT`.
- [ ] Unchecking the default promotes the next checked tileset; unchecking everything falls back to the layer's own tilesets (the dialog note explains this).
- [ ] Clicking a value's tile icon in `Grid values` opens the tile picker; its floating top-left combo lists the checked icon tilesets under `LAYER TILESETS` and the rest under `PROJECT TILESETS`.
- [ ] Picking a tile after switching the combo stores the tile with the newly selected tileset, and the value row renders the icon from that tileset.
- [ ] Right-clicking a value's tile icon still clears the bound tile.

## Themed Sliders
- [ ] In Settings > GENERAL, `World zoom-out threshold` shows a visible rail (not blending into the card), a purple filled portion up to the handle, and an outlined handle.
- [ ] In Settings > CANVAS, `Zoom Speed` and `Pan Speed` use the same rail/fill/handle treatment in both Dark and Light themes.
- [ ] Hovering and dragging a slider still moves the handle, updates the value, and keeps the numeric field in sync.

## Instance Identifiers (IIDs)
- [ ] World Settings, Level Properties, the selected Layer (Level) group and the single-entity inspector each show a real UUID-v1-shaped IID instead of `world-{id}` / `level-{id}` placeholder strings.
- [ ] Every IID row has a `Copy` button that copies the exact untruncated IID string to the system clipboard.
- [ ] Narrowing the inspector truncates a long IID without widening the panel, and hovering the value shows the full IID in a tooltip.
- [ ] Renaming a project, world, level, layer or entity leaves its displayed IID unchanged.
- [ ] Saving a project and reopening it keeps the same IIDs for project, worlds, levels, layers and entities.
- [ ] Creating a new project from the launcher gives it a valid project IID, and creating two projects does not reuse the same IID sequence.
- [ ] Opening an older project file (without IIDs) loads successfully and populates valid unique IIDs for all instances; saving writes them as format version 3.
- [ ] Duplicating a level gives the copy fresh level, layer and entity IIDs, keeps references between entities in the copy pointing at the copied entities, and leaves the source level unchanged.
- [ ] Multi-selecting several entities does not show an IID row (single entity only), and the inspector still renders without changes to the custom-field editors.

## Workspace Tab Headers Match Editor Document Tabs
- [ ] In Layers (`LAYERS DEF` / `AUTO TILE` / `DOCUMENT`), Entities (`ENTITY DEF` / `DOCUMENT`), Enums (`ENUM DEF` / `DOCUMENT`), and Tilesets, workspace tabs are content-sized and left-aligned instead of stretching equally across the panel.
- [ ] Each workspace tab is at least 84 px wide, uses an 11 px monospace label, sits on a `panel`-filled 28 px tab bar, and has a 1 px inset outline (`line` inactive, `line_strong` hover, `accent` active).
- [ ] The active workspace tab fills with the panel body colour and merges into the body below (no bottom outline), while inactive tabs stay on the panel bar and the rest of the bar keeps a bottom hairline.
- [ ] Hovering a workspace tab paints the `sunken` fill and shows the pointing-hand cursor; clicking switches tabs without any drag, drop, reorder, or context menu.

## Project Biome Enum and Per-Level Biome Value
- [ ] In `LAYERS DEF` for an Auto-Layer, the `Biome enum` combo lists only project Enums under `PROJECT ENUMS`; legacy entity enum fields and the `ENTITY ENUM FIELDS` heading do not appear.
- [ ] A layer that already has a legacy `biome_field_id` still shows `Legacy Field #N` and can be cleared to `No biome enum`.
- [ ] In `WORLD SETTINGS`, the `Biome` combo lists project Enums; selecting one persists on the world and shows the enum name as the selected label.
- [ ] With a world Biome enum selected, `LEVEL PROPERTIES` shows a `Biome` combo listing that enum's values; selecting a value persists on the level and displays its name.
- [ ] The selected biome value in `LEVEL PROPERTIES` shows its bound tile icon (or a color dot when the value has no tile), and each option in the open biome combo shows the same icon.
- [ ] Without a world Biome enum, `LEVEL PROPERTIES` has no `Biome` row.
- [ ] Saving and reopening the project keeps both the world Biome enum choice and each level's Biome value.
- [ ] Auto-tile rule biome conditions use the selected level biome, while legacy `biome_field_id` layers continue to read their legacy level field.

## Image-collection tilesets
- [ ] New Tileset shows a kind choice; "Tileset" still opens the PNG picker.
- [ ] "Collection of Images" creates an empty collection and opens the image list.
- [ ] ADD IMAGE appends a thumbnail; the outside-project copy modal still appears for external files.
- [ ] Remove clears entity refs to that image and shifts the rest.
- [ ] A collection does not appear in any layer, IntGrid icon, enum icon or auto-rule tileset combo.
- [ ] Entity visual tile button on a collection opens the image grid, not the atlas grid.
- [ ] Picking a 48x64 image sets the entity to 48x64 in the editor and in existing placed instances.
- [ ] Save, reload: the collection and its images survive, including an empty collection.
