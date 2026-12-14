# ADR-0022 - Inspector subject and row layout

Status: accepted (2026-12-14)

## Context

The dockable Inspector stacked WORLD SETTINGS, LEVEL PROPERTIES, LAYER (LEVEL) and CUSTOM
FIELDS, whatever the user had selected. Every block was visible at once, controls had
different widths and heights, and a layer selection did not change what the panel showed.
Entering a level also appeared to reset the panel to level/world properties.

## Decision

1. The Inspector renders one primary subject per mode:
   - World Mode: WORLD SETTINGS, then the level selected on the world canvas
     (LEVEL PROPERTIES + CUSTOM FIELDS).
   - Level Mode: the selected entity when that entity lives in the level on screen,
     otherwise the active layer, then LEVEL PROPERTIES.
2. Level Mode keeps LEVEL PROPERTIES below the layer group, because the Inspector is the
   only place that edits a level's name, size, background and depth. Level CUSTOM FIELDS
   are World Mode only.
3. The active layer survives entering a level: it is only cleared when the new level does
   not instance that layer definition, so the panel falls back to level properties instead
   of an empty group.
4. Rows are a two-column table (`table_row`): fixed `LABEL_W` label cell, value cell filling
   the remaining width, all at `ROW_H`. Paired X/Y fields split the value column evenly.
   Text edits, drag values, combo boxes and buttons all request `ROW_H` so a row never
   grows taller than its neighbours.
5. A selection that points at an entity from another level is ignored by the Inspector
   (it would render nothing and blank the panel), which also covers undo/redo focus.

## Consequences

- The panel reads top-down as "what I picked, then the level it lives in".
- Layer toggles such as visibility/opacity sit one click away after opening a level.
- Level custom fields require World Mode; that is intentional to keep Level Mode short.
- The unified world/level tab no longer re-syncs the level camera on every command focus,
  so painting a tile does not re-frame the level.
