---
id: T-0214
title: Load definitions from their files
status: done
owner: -
role: integrator
scope: [crates/lc_io/src, crates/lc_io/tests]
depends_on: [T-0213]
skills: [incremental-implementation, test-driven-development]
---

# Load definitions from their files (ADR-0021, stage 2/3)

> **Delivered 2026-12-13** together with T-0213/T-0215; see `def_files.rs` and
> `tests/def_files_test.rs`. Version 1 inline `defs` still loads and converts
> on the next save.

## Goal

`load_project` reads `def_refs` when present and rebuilds `Definitions` from
`entity.mve`, `enum.mvn`, `tilesets/*.mvt` and `layers/*.mvl`, in ref order.
A project without refs still loads from the inline `defs` block. A missing or
inconsistent def file fails the load with an error naming that file; it never
yields a partial project.

Read `docs/decisions/0021-definition-files.md`. T-0213 must be merged: the
sample project already carries `def_refs`.

## Interfaces

Produces (T-0215 depends on it):

```rust
// def_files.rs
pub(crate) fn read_defs(project_dir: &Path, file: &ProjectFile)
    -> Result<Definitions, IoError>;
```

`read_defs` does not write anything and does not touch `ProjectFile`; it returns
the in-memory `Definitions` for the loader to install.

## Steps

### 1. Reader

In `def_files.rs`, `read_defs`:

1. If `file.def_refs` is `None`, return `file.defs.clone()`. Remove the inline
   requirement only in T-0215.
2. Otherwise, for `entities` and `enums`: read each distinct `file` once
   (`entity.mve`, `enum.mvn`), check `format`, collect the defs into a map by id,
   then emit them in `def_refs` order.
3. For `tilesets` and `layers`: read each ref's file, check `format`, verify the
   embedded def id equals the ref id, and collect in ref order.
4. Convert `.mvt` `tileset.path` from file-relative back to project-root
   relative with the inverse of `asset_path_relative_to`.
5. Compare `image_size` with `enum_file::read_png_dimensions` when the PNG can
   be read; on mismatch log `tracing::warn!` (name both sizes) and continue.
6. Reject: duplicate ids inside a kind's ref list, a ref id missing from its
   list file, a wrong `format`, a version newer than `DEF_FILE_VERSION`, and a
   project with neither `def_refs` nor `defs` — each as
   `IoError::Corrupt { path, details }` where `details` names both sides
   (e.g. `expected format mapveil.tileset, found mapveil.enum`).

`load_project` calls `def_files::read_defs(project_dir, &project_file_data)`
instead of moving `defs` directly, keeping the existing version check before it.

### 2. Tests (`crates/lc_io/tests/def_files_test.rs`)

Build every fixture in a temp dir; never edit `examples/` from a test.

- **Refs round-trip:** save a project, load it, assert the whole `Project` is
  equal to the original and that `defs.layers`/`defs.tilesets` order equals the
  in-memory order (swap two tilesets before saving to make order observable).
- **Legacy inline:** copy the sample to a temp dir, remove `def_refs` from
  `project.mvproj`, delete the def files, load → succeeds, defs equal to the
  sample's.
- **Missing file:** delete one `.mvt`, load → `IoError::Fs`, and
  `err.to_string()` contains `tilesets/DungeonTiles.mvt`.
- **Wrong format:** set `format: "mapveil.entity"` in `enum.mvn`, load →
  `IoError::Corrupt` whose message names `enum.mvn` and `mapveil.enum`.
- **Id mismatch:** change a tileset ref id in `project.mvproj`, load →
  `Corrupt` naming the file and both ids.
- **Duplicate ref:** repeat one layer ref, load → `Corrupt`.
- **Neither source:** project with `def_refs` removed and `defs` removed →
  `Corrupt` mentioning `defs`.
- **Path resolution:** after loading, `TilesetDef.path` equals the original
  project-relative path (`assets/tilesets/dungeon.png`).
- **Image size drift:** write a wrong `image_size`, load → succeeds (warning
  only), defs equal.

### 3. Keep the sample readable

`examples/sample_project` must load through the refs path and through the
inline fallback (the second is what the legacy test covers). The byte-identical
golden test must stay green.

### 4. Gate and commit

`cargo fmt --all -- --check`, `cargo clippy -p lc_io --all-targets -- -D warnings`,
`cargo test -p lc_io`.

## Acceptance criteria

- [ ] `def_refs` is read in list order; definitions load bit-for-bit equal to
      what was saved
- [ ] A project without `def_refs` still loads from inline `defs`
- [ ] Missing, wrong-format, id-mismatched, duplicate and empty projects fail
      with an error that names the file (or the missing section)
- [ ] Def file path resolution keeps `TilesetDef.path` project-root relative
- [ ] No silent partial project: a load either returns all definitions or errors
- [ ] `cargo test -p lc_io` green, golden test included

## Out of scope

- Writing side (T-0213, merged) and version 2 / dropping inline `defs` (T-0215)
- New `IoError` variants: the existing `Fs` / `Json` / `Corrupt` carry the path
- Shell changes: `open_project_from_path` and the status bar already print
  `IoError`'s `Display`, which now contains the def file path
- Relaxing the version check

## Notes

- Error messages are user-facing: `details` should read like
  `expected format mapveil.tileset, found mapveil.enum`, not a serde dump.
- Keep the existing `tracing::error!` per failed file; the console is the only
  place a startup load failure is visible before T-0212 lands.
- `read_defs` runs inside `load_project`, which is also used by tests and the
  file dialog; there is no second code path to keep in sync.
