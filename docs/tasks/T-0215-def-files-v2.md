---
id: T-0215
title: Project file version 2 without inline definitions
status: done
owner: -
role: integrator
scope: [crates/lc_io/src, crates/lc_io/tests, examples/sample_project, docs/01-data-model.md, docs/MANUAL_CHECKS.md]
depends_on: [T-0214]
skills: [incremental-implementation, test-driven-development, documentation-and-adrs]
---

# Project file version 2 without inline definitions (ADR-0021, stage 3/3)

> **Delivered 2026-12-13** together with T-0213/T-0214. `SUPPORTED_VERSION = 2`,
> inline `defs` is gone from new saves, `examples/sample_project` was converted
> in place (`project.mvproj` plus one `entity.mve`, `enum.mvn`, two `tilesets/`
> and twenty `layers/` files), and `docs/01-data-model.md` / `docs/PRD.md` /
> `docs/MANUAL_CHECKS.md` describe the new layout.

## Goal

`project.mvproj` stops carrying definitions: version 2 holds `def_refs` only.
A version 1 project (inline `defs`) still opens and is written as version 2 on
the next save. `examples/sample_project` is converted, the golden test starts
comparing the definition files, and the docs describe the layout that now
exists.

Read `docs/decisions/0021-definition-files.md`. T-0214 must be merged: the
loader already prefers refs.

## Interfaces

```rust
pub const SUPPORTED_VERSION: u32 = 2;

pub struct ProjectFile {
    pub version: u32,
    pub name: String,
    pub settings: ProjectSettings,
    /// Version 1 only. Deserialize-only; never written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defs: Option<Definitions>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub def_refs: Option<DefRefs>,
    pub worlds: Vec<WorldManifestEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_entity_id: Option<u64>,
}
```

`read_defs` changes in one place: the inline fallback is only allowed when
`file.version == 1`; version 2 without `def_refs` is `Corrupt` with detail
`no definition references in a version 2 project`.

## Steps

### 1. Writer emits version 2

`save_project` sets `version: SUPPORTED_VERSION` (now 2), `defs: None`,
`def_refs: Some(...)`. Nothing else in the save path changes.

Test: save → `project.mvproj` has `version: 2`, no `defs` key, has `def_refs`;
`load_project` returns an equal `Project`; saving the loaded project again
produces byte-identical files (idempotent, including def files).

### 2. Version 1 still opens

Test: take the golden sample, `serde_json`-set `version` back to 1 and inject
the inline `defs` (built from the same project), write it to a temp dir with its
def files removed → loads; then `save_project` → version 2 with `def_refs` and
no inline block; reload equals the original.

Existing `test_future_version_rejected` keeps working: a version 3 file is still
`UnsupportedVersion`. Add one assertion that the error message for a version 2
file read with `max_supported = 1` names the path (guards the "old build opens a
new project" case).

### 3. Project format string (open question 3)

If the ADR answer is yes, write `"format": "mapveil.project"` and validate it on
load when present (`Corrupt` on a mismatch). If the answer is no, skip this step
and note it in the PR. Do not guess: read `docs/decisions/0021-definition-files.md`
for the recorded answer.

### 4. `.fleiyaenum` import still lands in the project

Test in `crates/lc_io/tests/def_files_test.rs`:

1. `enum_file::read_enum_file("examples/sample_project/GoldenSample.fleiyaenum")`
   then `convert_file_enum_to_def` for each enum;
2. insert those enums into a project, save it to a temp dir;
3. load it back;
4. assert the imported enums survive with the same ids, names, values and
   colors.

The interchange file itself is unchanged; only the storage target moves.

### 5. Golden test covers the definition files

In `crates/lc_io/tests/golden_test.rs`, `collect_files` also accepts `mve`,
`mvn`, `mvt` and `mvl`, so the byte comparison covers them. Then convert
`examples/sample_project` in place with
`cargo run -p lc_io --example rewrite_project -- examples/sample_project/project.mvproj`
(the example lands in T-0213) and commit the result: `project.mvproj` under 100
lines with `version: 2` and `def_refs`, plus `entity.mve`, `enum.mvn`,
`tilesets/*.mvt`, `layers/*.mvl`. Keep everything currently in the sample,
including the uncommitted local edits; do not regenerate from
`create_sample_project()`.

After conversion, `cargo test -p lc_io` must keep the sample byte-identical on a
save-to-temp round trip, with the def files included in the comparison.

### 6. Docs

`docs/01-data-model.md`, replace the file-layout block with:

```
project.mvproj                      format + version, settings, ordered def refs, world list
entity.mve                          all entity definitions
enum.mvn                            all enum definitions
tilesets/<slug>.mvt                 one tileset definition + image_size
layers/<slug>.mvl                   one layer definition
assets/...                          images
worlds/<world>/world.json           layout + level placement/depth
worlds/<world>/levels/<lvl>.json    level content
```

and add one line: every file has `version`, every definition file also has
`format`; references between files are stable ids, ordering comes from
`project.mvproj`, and a `.mvt` stores its image path relative to itself.

`docs/MANUAL_CHECKS.md`, new section "Definition files (ADR-0021)":

- [ ] open `examples/sample_project`: every tileset, layer, entity and enum is
      in its panel, in the same order as before the conversion
- [ ] tileset atlas images still render (paths resolve through `../assets/`)
- [ ] rename a tileset in the UI, save → new `.mvt`, no old `.mvt`, `.png` intact
- [ ] delete a layer, save → its `.mvl` is gone and no other layer loses data
- [ ] save twice without edits → `git status` clean
- [ ] open a pre-conversion copy of the project → it opens, saving converts it

### 7. Gate and commit

`cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace`, architecture lint. Two commits are fine: code, then the
converted sample plus docs.

## Acceptance criteria

- [ ] New saves are `version: 2` with `def_refs` and no inline `defs`
- [ ] Version 1 projects open unchanged and convert on save
- [ ] An old build reading a version 2 file gets `UnsupportedVersion`, not a
      serde "missing field" error
- [ ] `.fleiyaenum` import → save → load keeps the enums intact
- [ ] `examples/sample_project` converted with no data loss; golden test compares
      `mve`/`mvn`/`mvt`/`mvl` byte-for-byte
- [ ] `docs/01-data-model.md` and `docs/MANUAL_CHECKS.md` describe the shipped
      layout
- [ ] `cargo xtask check` green

## Out of scope

- Editor UI for choosing file names, splitting a kind over several files, or
  showing which file a definition lives in
- Moving worlds or levels; their layout is already per file
- Export pipelines (`T-0208`): export reads the in-memory project, not the files
- Any migration of `.fleiyaenum` interchange files

## Notes

- `defs` stays in `ProjectFile` as a deserialize-only field. Do not delete it in
  this task: it is the only way a version 1 project can be read.
- Books the transition: `main` after T-0213/T-0214 wrote v1 + refs; this task is
  the first to write v2. That is why the version bump lands here and not with
  the writer.
- Deleting the inline block makes `project.mvproj` small enough to review in a
  PR; that is the point of the whole change.
