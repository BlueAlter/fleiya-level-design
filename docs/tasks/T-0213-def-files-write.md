---
id: T-0213
title: Write definition files on project save
status: done
owner: -
role: integrator
scope: [crates/lc_io/src, crates/lc_io/tests, crates/lc_io/examples, examples/sample_project]
depends_on: []
skills: [incremental-implementation, test-driven-development, source-driven-development]
---

# Write definition files on project save (ADR-0021, stage 1/3)

> **Delivered 2026-12-13.** Implemented together with T-0214 and T-0215 in one
> change (`crates/lc_io/src/def_files.rs`): the writer already emits version 2,
> so the planned dual-write step was not needed. `project.mvproj` and the
> `.lcproj` → `.mvproj` rename are included.

## Goal

`save_project` writes `entity.mve`, `enum.mvn`, `tilesets/<slug>.mvt` and
`layers/<slug>.mvl`, records them as ordered references in `project.mvproj`,
and still writes the inline `defs` block so a build without T-0214 keeps
opening the project. Orphaned def files are pruned; images never are.

Read `docs/decisions/0021-definition-files.md` first. This task is the writer
only; the loader keeps reading inline `defs` until T-0214.

## Interfaces

Produces (T-0214 and T-0215 depend on these exact names):

```rust
// format.rs
pub const DEF_FILE_VERSION: u32 = 1;
pub const FORMAT_ENTITY: &str = "mapveil.entity";
pub const FORMAT_ENUM: &str = "mapveil.enum";
pub const FORMAT_TILESET: &str = "mapveil.tileset";
pub const FORMAT_LAYER: &str = "mapveil.layer";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefFileRef<Id> {
    pub id: Id,
    pub file: String, // relative to project root, '/'-separated
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DefRefs {
    pub entities: Vec<DefFileRef<EntityDefId>>,
    pub enums: Vec<DefFileRef<EnumDefId>>,
    pub tilesets: Vec<DefFileRef<TilesetDefId>>,
    pub layers: Vec<DefFileRef<LayerDefId>>,
}

pub struct EntityFile { pub format: String, pub version: u32, pub entities: Vec<EntityDef> }
pub struct EnumFile   { pub format: String, pub version: u32, pub enums: Vec<EnumDef> }
pub struct TilesetFile { pub format: String, pub version: u32, pub tileset: TilesetDef,
                         pub image_size: Option<UVec2> }
pub struct LayerFile  { pub format: String, pub version: u32, pub layer: LayerDef }

// def_files.rs (pub(crate))
pub(crate) fn assign_stems<'a>(items: impl Iterator<Item = (u64, &'a str)>) -> Vec<String>;
pub(crate) fn asset_path_relative_to(from_dir: &Path, project_relative: &str) -> String;
pub(crate) fn write_defs(project: &Project, project_dir: &Path) -> Result<DefRefs, IoError>;
pub(crate) fn prune_orphans(project_dir: &Path, refs: &DefRefs) -> Result<(), IoError>;
```

`ProjectFile` gains `#[serde(default, skip_serializing_if = "Option::is_none")]
pub def_refs: Option<DefRefs>`.

## Steps

### 1. File-name rule (pure, no disk)

New test file `crates/lc_io/tests/def_files_test.rs`. `assign_stems` takes
`(id.raw(), &name)` pairs in list order and returns one stem each:

| input (id, name) | expected |
|---|---|
| `(1, "Dungeon Tiles")` | `Dungeon_Tiles` |
| `(2, "a/b:c?")` | `a_b_c` |
| `(3, "Grüber")` | `Gr_ber` |
| `(4, "  __x__  ")` | `x` |
| `(5, "")` | `def_5` |
| `(6, "con")` | `_con` |
| `(7, "  ")` | `def_7` |
| `(1, "Dungeon"), (2, "dungeon")` | `Dungeon`, `dungeon_2` |
| `(9, &"x".repeat(80))` | length 60 |

Read the rule from the ADR; do not add cases the ADR does not name.

### 2. Asset path conversion (pure)

`asset_path_relative_to(Path::new("tilesets"), "assets/tilesets/a.png")` →
`"../assets/tilesets/a.png"`; `asset_path_relative_to(Path::new(""), "assets/a.png")`
→ `"assets/a.png"`; separators are always `/`. Add both assertions.

### 3. Write path

Add to `save_project`, after the world loop and before the project file is
written:

```rust
let def_refs = def_files::write_defs(project, project_dir)?;
```

and set `def_refs: Some(def_refs)` on `ProjectFile`, keeping
`defs: project.defs.clone()`.

`write_defs` writes, in this order: `entity.mve`, `enum.mvn`, one
`tilesets/<stem>.mvt` per tileset, one `layers/<stem>.mvl` per layer. Each file
goes through `format_json` + `write_file_atomic`. Clone the `TilesetDef` and
rewrite only the clone's `path` for the file; saving must never mutate the
`Project` it is given. `image_size` comes from
`enum_file::read_png_dimensions(project_dir.join(&tileset.path))`; `None` when
the PNG is missing or unreadable.

Test (temp dir, project built with two tilesets named `Dungeon` and `dungeon`,
two layers, one entity, one enum):

- the four kinds of file exist at the expected paths and each parses as
  `serde_json::Value` with the right `format` and `version: 1`;
- `.mvt` `tileset.path` starts with `../assets/`;
- `.mvt` `image_size` equals the real PNG size for an existing test PNG and is
  `null` for a missing one;
- `project.mvproj` contains both the inline `defs` block and `def_refs`, and
  `def_refs` order equals `project.defs` order;
- `load_project` still returns a `Project` equal to the one saved (inline path,
  unchanged reader).

### 4. Prune

After `project.mvproj` is written:

```rust
def_files::prune_orphans(project_dir, &def_refs)?;
```

It lists `tilesets/` and `layers/`, and removes files with extension `mvt`
resp. `mvl` whose project-relative path is not in `def_refs`. Anything else in
those folders is kept. A failed removal logs `tracing::warn!` and does not fail
the save.

Tests: save with tileset `Old`, rename it to `New`, save again → `New.mvt`
exists, `Old.mvt` gone, a stray `tilesets/keep.png` and `tilesets/notes.txt`
still exist. Delete a layer, save → its `.mvl` is gone. Run the same save twice
→ identical file set and bytes.

### 5. Convert the sample project

New `crates/lc_io/examples/rewrite_project.rs`: `rewrite_project <path to
project.mvproj>` loads and saves in place, prints the path it rewrote. Run it on
`examples/sample_project/project.mvproj`. The result must keep every current
value (the sample has uncommitted user edits — preserve them, do not regenerate
from `create_sample_project()`), plus the new def files and `def_refs`.

`crates/lc_io/tests/golden_test.rs` must stay green. Its `collect_files` only
counts `json`/`lcproj`, so the new extensions are not compared yet; T-0215 adds
them.

### 6. Gate

`cargo fmt --all -- --check`, `cargo clippy -p lc_io --all-targets -- -D warnings`,
`cargo test -p lc_io`. Commit in one commit; the sample project conversion goes
in the same commit with a one-line explanation.

## Acceptance criteria

- [ ] `entity.mve`, `enum.mvn`, `tilesets/*.mvt`, `layers/*.mvl` written on every
      save, each with `format` + `version`
- [ ] `project.mvproj` keeps inline `defs` and gains ordered `def_refs`
- [ ] `.mvt` stores the PNG path relative to the `.mvt`, plus `image_size`
- [ ] Rename/delete leaves no stale `.mvt`/`.mvl`; no `.png` ever deleted
- [ ] Invalid names, reserved stems and case-only collisions produce distinct,
      stable file names
- [ ] `examples/sample_project` re-saved in place with no value lost
- [ ] `cargo test -p lc_io` green, including the golden byte-comparison test

## Out of scope

- Reading `def_refs` on load (T-0214)
- Version 2 / dropping the inline `defs` block (T-0215)
- Any `lc_core` change: `Definitions` stays as it is
- UI changes: nothing in the shell knows about def files

## Notes

- `lc_io` is integrator-owned; this task does not touch a feature crate.
- The writer is the single place that decides file names, so a rename is just
  "write the new name, prune the old path".
- Keep `format_json` + `write_file_atomic`; no new dependency.
