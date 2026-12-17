---
id: T-0024
title: LDtk-style instance identifiers (IIDs)
status: in_review
owner: -
role: integrator
scope: [crates/mv_core, crates/mv_io, crates/mv_feature_entities, crates/mv_feature_world, crates/mv_feature_layers, crates/mv_shell, examples/sample_project, docs]
depends_on: []
skills: [incremental-implementation, test-driven-development, source-driven-development, documentation-and-adrs]
---

# LDtk-style IIDs (Instance IDentifiers)

## 1. Goal

Give every duplicable/refable instance in Mapveil a stable string IID exactly like LDtk, store it in the project files, show it read-only in the inspector, and keep it correct through duplication.

LDtk source of truth (read from `../ldtk`):

- `iid` is a UUID **v1** string, 36 chars, lowercase hex, pattern `8-4-4-4-12` (`Project.hx:218` `generateUniqueId_UUID`, `uuid.Uuid.v1()` + `usedIids` collision retry).
- Objects with IID: Project, World, Level, LayerInstance, EntityInstance (`docs/JSON_DOC.md`, `JSON_SCHEMA.json`).
- Definitions (layer/entity/field/enum/tileset/rule) use integer `uid`, **no** IID.
- Tiles, IntGrid cells, grid points and field instances have **no** IID.
- Missing IIDs are generated on load (old files), and duplication regenerates IIDs for the copy and remaps internal references (`World.hx:138`, `Level.hx:287`, `LayerInstance.hx:360`, `EntityInstance.hx:117`).

Mapveil today has typed `u64` ids only (`crates/mv_core/src/id.rs`), and the inspector fakes IIDs as `world-{id}` / `level-{id}` (`crates/mv_shell/src/features/editor/inspector_panel.rs:168`, `:361`).

## 2. Non-goals

- Do not replace `u64` ids with UUIDs. `u64` ids stay the internal identity used by commands, lookups and `EntityRef`; IIDs are an additional stable string, used for display, file format and future LDtk interop.
- No LDtk import/export in this task (separate task; `docs/QUESTIONS.md` entry).
- No IID on definitions, tiles, cells, points or field instances.
- No new crate dependency.

## 3. Design decisions

**D1 — `Iid` newtype, not bare `String`.**
`pub struct Iid(String)` in `mv_core/src/iid.rs`, `Serialize`/`Deserialize` transparent to a JSON string, `Default` = empty string = "unset". Validation helper `Iid::is_valid()` (36 chars, hyphens at 8/13/18/23, hex elsewhere). `Iid::nil()` for explicit unset.

**D2 — Deterministic project-scoped generator, no clock inside `mv_core`.**
`CONSTRAINTS.md` forbids wall-clock in tests and `mv_core` must stay fs-free, so IID generation is a pure function of `(project.iid_seed, project.next_iid)`:

```
time_low   = ts & 0xFFFF_FFFF
time_mid   = (ts >> 32) & 0xFFFF
time_hi    = ((ts >> 48) & 0x0FFF) | 0x1000        // version 1
clock_seq  = splitmix64(seed ^ n) & 0x3FFF
cs_hi      = (clock_seq >> 8) | 0x80               // RFC 4122 variant
node       = splitmix64(seed) 48 bits, multicast bit set
ts         = 0x01E0_0000_0000_0000u64 + n          // fixed epoch base
```

Result: real UUID-v1 shape, unique per `n`, byte-identical for the same project seed, no `uuid` crate, no `SystemTime`, no indexing/unwrap (clippy denies those in `mv_core`).

`Project::new` uses `iid_seed = 0` (deterministic for tests). `Project::new_seeded(seed)` exists for the launcher; `mv_shell::create_project_at` seeds it from `SystemTime`-derived bits so two real projects do not share IID sequences. Seed is persisted (`iid_seed`), so IIDs survive save/load unchanged.

**D3 — Allocation happens inside commands, never in the UI.**
Golden rule 2 forbids UI-side `Project` mutation, and apply→revert must restore a byte-identical `Project`. So `Project::allocate_iid(&mut self) -> Iid` is called from `Command::apply`, and each command stores `prev_next_iid` (same pattern as `prev_next_entity_id` in `crates/mv_feature_entities/src/limits.rs:125`) and restores it on `revert`.

**D4 — Apply is idempotent for redo.**
A command assigns an IID only when the field is still unset. `revert` keeps the object (it already stores it) so a second `apply` reuses the same IID and redo is deterministic.

**D5 — `ensure_iids` on load, not a file rewrite.**
`Project::ensure_iids()` walks worlds → levels → layer instances → entity instances in stable order, assigns missing IIDs from the same generator, and is idempotent. Called once at the end of `mv_io::load_project`. Old files keep loading; they are written with IIDs on the next save. No migration step rewrites files on open.

**D6 — Duplication remaps ids *and* IIDs.**
`DuplicateLevelCommand` currently clones a level with the same `EntityId`s, which already breaks `find_entity_location` uniqueness. Fix it in the same task: allocate fresh `EntityId`s and IIDs for the copy, remap `EntityRef` values that point inside the copy, drop refs that point outside (LDtk behaviour), and give the level and every layer instance a fresh IID.

**D7 — JSON shape mirrors LDtk.**
`iid` is always written (no `skip_serializing_if`), as a plain string, on Project/World/Level/LayerInstance/EntityInstance. Unknown/absent `iid` deserializes to unset via `#[serde(default)]`.

**D8 — Internal `EntityRef` stays `EntityId`.**
No format change for refs. Remapping is an in-memory `HashMap<EntityId, EntityId>` applied through a new `mv_core` helper, so `mv_feature_world` does not need to depend on `mv_feature_entities` (golden rule 5).

## 4. Data model changes

| Struct | File | Change |
|---|---|---|
| `Project` | `crates/mv_core/src/project.rs` | `#[serde(default)] pub iid: Iid`, `#[serde(default)] pub iid_seed: u64`, `#[serde(default, skip_serializing_if = "Option::is_none")] pub next_iid: Option<u64>`; `CURRENT_VERSION = 3`; `allocate_iid`, `ensure_iids`, `new_seeded` |
| `World` | `crates/mv_core/src/world.rs` | `#[serde(default)] pub iid: Iid` |
| `Level` | `crates/mv_core/src/level.rs` | `#[serde(default)] pub iid: Iid` |
| `LayerInstance` | `crates/mv_core/src/layer.rs` | `#[serde(default)] pub iid: Iid` (in `new`) |
| `EntityInstance` | `crates/mv_core/src/layer.rs` | `#[serde(default)] pub iid: Iid` (in `Default`, `new` if added) |
| `FieldValues` | `crates/mv_core/src/fields.rs` | new `remap_entity_refs(&mut self, map: &HashMap<EntityId, EntityId>)`, recursing into `FieldValue::Array` |

Literal churn (mechanical, mostly tests): 26 `Project {`, 14 `Level {`, 7 `World {`, 4 `LayerInstance {`, 37 `EntityInstance {`. Only 3 `EntityInstance` literals use `..Default::default()`, so each needs an `iid:` line (or `..Default::default()` added).

## 5. IO changes

`crates/mv_io/src/format.rs`:

- `ProjectFile.iid: Iid`, `ProjectFile.iid_seed: u64`, `ProjectFile.next_iid: Option<u64>` (all `#[serde(default)]`).
- `WorldFile.iid: Iid`.
- `LevelFile.iid: Iid` (layers/entities carry theirs through `mv_core` serde).

`crates/mv_io/src/io.rs`:

- `SUPPORTED_VERSION = 3`; `WORLD_LEVEL_VERSION = 2`.
- Load: map `iid` fields into structs, then `project.ensure_iids()`, then set `project.version = SUPPORTED_VERSION` (LDtk does the same: `p.jsonVersion = Const.getJsonVersion()`), so a loaded v2 file is not re-saved as v2.
- Save: write `iid`, `iid_seed`, `next_iid`; level files write `iid`.
- Old v1/v2 files still load (serde defaults + `ensure_iids`).

Golden fixture: `examples/sample_project` gains IIDs. Regenerate by deleting the JSON files (keep `assets/`), running `cargo test -p mv_io --test golden_test`, and committing the result. Determinism (`iid_seed = 0` in `create_sample_project`) makes the fixture stable and keeps the byte-identical round-trip meaningful.

## 6. Allocation & undo rules

| Command | File | IIDs assigned on apply | Revert |
|---|---|---|---|
| `AddWorldCommand` | `mv_core/src/commands.rs` | world | restore `next_iid`; stored world keeps its IID |
| `AddLevelCommand` | `mv_core/src/commands.rs` | level + layer instances without one | restore `next_iid` |
| `AddEntityInstancesCommand` | `mv_feature_entities/src/instance_commands.rs` | each entity | restore `next_iid` |
| `AddLayerInstanceCommand` / auto-layer materialisation | `mv_feature_layers/src/commands.rs` | layer instance | restore `next_iid` |
| `DuplicateLevelCommand` | `mv_feature_world/src/commands.rs` | level, layers, entities, new `EntityId`s | restore `next_iid` + `next_entity_id`; revert already restores the cloned source |
| entity duplicate tool | `mv_feature_entities/src/tools.rs` | delegated to `AddEntityInstancesCommand` (no change) | — |

Rule: `apply` assigns only when unset, so redo after undo produces the same IIDs and the same `Project` diff.

## 7. Duplication / remap

`DuplicateLevelCommand::apply` (first apply only):

1. `new_level.iid = p.allocate_iid()`.
2. Build `HashMap<EntityId, EntityId>` over all entities in the copy, allocating with `p.allocate_entity_id()`.
3. Rewrite every `EntityInstance.id` through the map.
4. `level.iid`, every `layer.iid = p.allocate_iid()`.
5. Walk all entity `FieldValues` and `level.fields` with `remap_entity_refs`:
   - target inside the map → new id,
   - target outside the copy → `None` (LDtk drops external refs).
6. Store the resulting `Level` so revert/redo reuse it.

Entity duplicate tool keeps existing ref targets (targets still exist); only ids/IIDs change.

## 8. UI

`crates/mv_shell/src/features/editor/inspector_panel.rs`:

- World settings group: show `world.iid` instead of `world-{id}`.
- Level properties group: show `level.iid` instead of `level-{id}`.
- Add an IID row to the layer instance group and to the entity instance group (LDtk shows entity IID; layer IID is useful for debugging and parity).
- Keep the `Copy` button (`ui.ctx().copy_text`), keep monospace + `truncate()`, full value on hover (`on_hover_text`).

## 9. Tests

`mv_core`:

- `Iid` format: 36 chars, hyphens at 8/13/18/23, lowercase hex, version nibble `1`, variant nibble in `8..=b`.
- Same `(seed, n)` → same IID; different `n` → different IID; 10k allocations unique.
- `allocate_iid` advances `next_iid`; `ensure_iids` fills only missing values, is idempotent, and leaves existing values untouched.
- serde: JSON without `iid`/`iid_seed` deserializes; round-trip keeps values.
- `remap_entity_refs`: nested arrays, outside-map targets become `None`.

`mv_io`:

- Load a v2 project (no IIDs) → every world/level/layer/entity has a valid IID; saving writes version 3 and all IIDs.
- Golden sample byte-identical round-trip with the regenerated fixture.
- Project `iid` / `iid_seed` / `next_iid` survive save → load.

Commands:

- `AddLevel` / `AddWorld` / `AddEntityInstances`: apply assigns valid unique IIDs; apply → revert restores the byte-identical `Project` (including `next_iid`).
- `DuplicateLevel`: copy has new level/layer/entity IIDs and new `EntityId`s, internal refs point at the copy, external refs are cleared, source untouched; revert restores.
- Regression: after duplicating a level, `find_entity_location` returns a unique location for every entity id.

`mv_shell`: kittest for the IID row (text equals `world.iid`/`level.iid`, Copy button present) where practical; otherwise add to `docs/MANUAL_CHECKS.md`.

## 10. Docs

- `docs/decisions/0024-instance-identifiers.md`: why IIDs, why string-next-to-u64, why deterministic v1-shaped generator instead of the `uuid` crate, version bump 2→3, duplication remap rules, cross-project uniqueness limitation.
- `docs/01-data-model.md`: IID section (which objects, which do not, lifecycle).
- `docs/MANUAL_CHECKS.md`: inspector IID rows, copy button, truncation/hover, IID stability after save/reload and after rename.
- `docs/QUESTIONS.md`: LDtk import/export of IIDs; cross-project IID uniqueness policy; whether layer-instance IIDs should be shown in the UI long-term.

## 11. Slices (each its own branch/PR, `cargo xtask check` green)

1. **S1 — core type + generator** (`mv_core/src/iid.rs`, `project.rs`): `Iid`, splitmix64, `allocate_iid`, `ensure_iids` skeleton, unit tests. No struct fields yet.
2. **S2 — structs + IO + fixture** (`mv_core/src/{project,world,level,layer}.rs`, `mv_io/src/{format,io}.rs`, `examples/sample_project/`, literal churn): fields, serde defaults, version 3, load/save, regenerate golden fixture.
3. **S3 — command allocation** (`mv_core/src/commands.rs`, `mv_feature_layers/src/commands.rs`, `mv_feature_entities/src/instance_commands.rs`): assign on apply, restore counters on revert, tests.
4. **S4 — duplication remap** (`mv_core/src/fields.rs`, `mv_feature_world/src/commands.rs`): new ids/IIDs, ref remap/drop, `find_entity_location` regression test.
5. **S5 — inspector** (`mv_shell/src/features/editor/inspector_panel.rs`): real IID rows + Copy + kittest/manual checks.
6. **S6 — docs/ADR/manual checks/QUESTIONS**.

S2 and S3 are the only large ones; if S2 exceeds ~300 changed lines, split the literal churn into its own slice (tests-only diff).

## 12. Risks / open questions

- **Literal churn** (37 `EntityInstance`, 26 `Project`, …) is mechanical but touches many test files; reviewers must not see behaviour changes hidden in it. Keep churn in its own commit.
- **`PartialEq` on `Project`** now includes `iid_seed`/`next_iid`; every command test that asserts `project == before` after revert will fail unless counters are restored. This is the main source of surprise.
- **Golden fixture regeneration** must be deterministic; if it is not, the byte-identical test is worthless. `iid_seed = 0` for the sample project is the guard.
- **Cross-project uniqueness**: deterministic seeds mean two projects created with the same seed share IID sequences. Only matters for future LDtk interop; logged in `docs/QUESTIONS.md`.
- **Layer instances for Auto layers**: after the visibility-toggle fix they may be materialised on demand; they get an IID at that point, not earlier.
- **`Iid` in `mv_core` without `uuid`**: the format is UUID-v1-shaped, not guaranteed RFC-compliant timestamp semantics. Documented in the ADR; external tools only need the string shape.

## 13. Definition of done

- Every world/level/layer instance/entity instance in a loaded project has a valid, unique IID.
- IIDs survive save → load unchanged, and renaming anything does not change them.
- Inspector shows the real IID with Copy.
- Level duplication produces new ids and IIDs, remaps internal refs, drops external ones.
- `cargo xtask check` green; ADR + data-model docs + manual checks updated; status `in_review`.
