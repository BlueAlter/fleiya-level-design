# ADR-0021 — Definition data lives in its own files

**Status:** PROPOSED (integrator approval pending; T-0213..T-0215 are `todo` and
must not start before this ADR is accepted).

## Context

`project.lcproj` currently carries every definition inline in one `defs` object:
tilesets, enums, entities and layers. On the golden sample that is ~1 700 of the
file's ~1 800 lines, so a one-line change to a single enemy or layer rewrites the
whole file and every branch that touches definitions conflicts hard.

Levels and worlds are already split per file (`worlds/<world>/...`). Definitions
are the only large block left in the single project file.

Constraints that shape the answer:

- Stable IDs stay the only cross-file reference (golden rule 3).
- `lc_core` must not gain filesystem knowledge, and the in-memory `Project` /
  `Definitions` shape should stay as it is so no feature crate changes.
- Existing projects with inline definitions must keep opening, and saving one
  must move it to the new layout without asking the user anything.
- Placed entity instances, level content and every existing ID are untouched.

## Decision

Four kinds, four file shapes, all JSON:

```
project.lcproj                  format + version, settings, ordered def refs,
                                world list, next_entity_id
entity.mve                      all EntityDefs, always a list
enum.mvn                        all EnumDefs, always a list
tilesets/<slug>.mvt             one TilesetDef + image_size
layers/<slug>.mvl               one LayerDef
assets/...                      images (unchanged, never written by the split)
worlds/<world>/world.json       unchanged
worlds/<world>/levels/<l>.json  unchanged
```

Every def file is an envelope with `format` and `version`:

```json
{ "format": "mapveil.entity",  "version": 1, "entities": [ ... ] }
{ "format": "mapveil.enum",    "version": 1, "enums":    [ ... ] }
{ "format": "mapveil.tileset", "version": 1, "tileset":  { ... }, "image_size": [512, 512] }
{ "format": "mapveil.layer",   "version": 1, "layer":    { ... } }
```

`format` catches a file renamed into the wrong slot or a hand-edited file that
lost its identity; the loader reports it by path. `version` is per file so a
future def-schema change does not have to bump the project file.

### project.lcproj

`defs` (the inline block) becomes `def_refs`, an ordered reference list:

```json
{
  "format": "mapveil.project",
  "version": 2,
  "name": "GoldenSample",
  "settings": { "default_grid_size": [16, 16] },
  "def_refs": {
    "entities": [ { "id": 1, "file": "entity.mve" } ],
    "enums":    [ { "id": 1, "file": "enum.mvn" } ],
    "tilesets": [ { "id": 1, "file": "tilesets/DungeonTiles.mvt" } ],
    "layers":   [ { "id": 1, "file": "layers/Collisions.mvl" } ]
  },
  "worlds": [ ... ],
  "next_entity_id": 42
}
```

Rules:

- List order is display order. Layer order in Levels and in the Layers panel
  comes from `def_refs.layers`, never from file names, directory order or mtimes.
- Each definition appears exactly once in its kind's list. The list is the
  authority for which definitions exist; a file in `tilesets/` that no reference
  points at is an orphan and is deleted on the next save.
- `file` is relative to the project root and uses `/` on every platform.
- Entities and enums are written to the fixed `entity.mve` / `enum.mvn`, so
  their refs repeat the same path once per definition. That is deliberate: one
  rule for all four kinds ("every def appears once in `def_refs.<kind>` with its
  file"), and it leaves room to split a kind later without touching the reader.
- The key stays `def_refs`, never `defs`: the loader can then tell inline legacy
  data from references without consulting the project version, and the
  transition needs no key rename.
- `format` is added to project.lcproj in v2 (open question 3).

### Tileset image paths

`TilesetDef.path` stays **relative to the project root** in memory; every
existing consumer (asset service, UI, export) keeps working. `lc_io` converts at
the boundary: a `.mvt` stores the path relative to its own folder
(`../assets/tilesets/dungeon.png`), and the loader resolves it back. Moving a
`.mvt` into a subfolder therefore keeps working without touching the PNG.

`image_size` is written from the PNG header when the image can be read, `null`
otherwise. It exists to detect a swapped or resized PNG (the loader logs a
warning on a mismatch) and is **not** a new `lc_core` field (open question 2).

### File names

File names are derived from the definition name and are cosmetic: identity is
the id, and the ref list holds the path. `assign_stems` is a pure function so it
can be tested without disk:

1. trim; replace every character outside `[A-Za-z0-9 _-]` with `_`; collapse
   repeats; trim `_`/space; turn spaces into `_`;
2. empty result → `def_<id>`;
3. Windows-reserved stem (`con`, `prn`, `aux`, `nul`, `com1..9`, `lpt1..9`,
   case-insensitive) → prefix `_`;
4. truncate to 60 characters;
5. collisions are resolved case-insensitively across the whole folder in id
   order: the first keeps the base name, later ones get `_<id>`. So `Dungeon`
   and `dungeon` become `Dungeon.mvt` and `dungeon_2.mvt`.

Renaming a definition renames its file on the next save (old file pruned). The
cost is a rename in git history; the gain is a directory a human can read.

### Migration

- **Read:** `def_refs` is used when present; otherwise the inline `defs` object is
  used. No user action, no error, no data loss.
- **Write:** always the new layout. Opening a v1 project and saving it once
  converts it. The old inline block is dropped in the same save (T-0215).
- The work is staged so `main` never sits between a writer and a reader that
  disagree:
  - **T-0213** writes the def files and adds `def_refs`, and still writes the
    inline `defs` block (version stays 1). Old builds keep opening the project.
  - **T-0214** reads `def_refs` when present, falls back to inline `defs`.
  - **T-0215** writes `version: 2` with `def_refs` only, drops inline `defs`,
    and converts `examples/sample_project`.
- Old binaries opening a v2 project get the existing `UnsupportedVersion`
  error instead of a confusing "missing field" JSON error, because the version
  bump lands with the shape change.

### Save order and pruning

`save_project` writes: levels and worlds (unchanged) → def files →
`project.lcproj` → prune orphaned `.mvt`/`.mvl`. A crash between steps leaves
the old `project.lcproj` pointing at files that still exist, and extra files
that the next save prunes. Pruning only ever removes `*.mvt` inside
`tilesets/` and `*.mvl` inside `layers/` that no ref points at; a `.png`, a
`.bak` or any other file in those folders is never touched. A failed delete is
logged as a warning; it does not fail the save the user just made.

### Errors

A missing, unreadable, wrong-format or id-mismatched def file returns
`IoError` carrying that file's path (`Fs`, `Json`, or `Corrupt` with a detail
such as `expected format mapveil.tileset, found mapveil.enum`). The shell already
prints `IoError`'s `Display` into the status bar and the console, so the user
sees which file is broken. A project with neither refs nor inline defs is an
error, never an empty project.

## Alternatives considered

1. **One `defs.json` for everything.** Fewer files, but still one file for every
   edit: the conflict problem moves instead of going away.
2. **One file per definition for all four kinds** (`entities/1.mve`,
   `enums/3.mvn`). Best diff granularity, but enums and entities are small and
   edited as a set, and the flat directory makes ordering explicit only through
   the ref list. The chosen split keeps `entity.mve`/`enum.mvn` as single lists,
   matching what was asked for.
3. **TOML or binary.** JSON is already the project format, stays diffable, and
   needs no new dependency.
4. **Keep inline defs and add an export.** Fixes nothing about conflicts, and
   creates two copies that can drift.

## Consequences

- `project.lcproj` on the golden sample drops from ~1 800 lines to well under
  100. Definition edits touch one small file.
- `lc_core` is unchanged: `Definitions` keeps four `Vec`s in memory, so no
  feature crate changes. The split is entirely `lc_io`'s business.
- `lc_io` gains one module (`def_files.rs`) with the slug rule, the writer, the
  reader and the pruner, plus format structs per kind.
- Two invariants need tests forever: ref order equals list order, and the set of
  files on disk equals the set of refs.
- Deleting a definition now deletes a file on save. Undo is unaffected: save
  reconciles from `Project`, not from the previous file tree.
- `.fleiyaenum` remains an import/export interchange file (LDtk-shaped, one file,
  `enums` list) and is **not** the project's enum storage. It keeps importing
  and exporting exactly as today; the next save lands the enums in `enum.mvn`.
- `docs/01-data-model.md`'s file-layout block is updated by T-0215.

## Open questions

1. Rename the def file when the definition is renamed (readable directory, git
   rename churn) or keep the first assigned name (stable path, a file called
   `OldName.mvt` holding `NewName`)? **Proposed:** rename on save.
2. `image_size` as file-only metadata (proposed) or a new
   `TilesetDef.image_size` in `lc_core` that the UI could use without opening
   the PNG? **Proposed:** file-only for now; promote it if a consumer appears.
3. Add `"format": "mapveil.project"` to `project.lcproj` v2 (proposed) or leave
   that file with only `version`?
4. Create empty `entity.mve` / `enum.mvn` / `tilesets/` / `layers/` when a new
   project is created, or only on the first save? **Proposed:** only on save.
