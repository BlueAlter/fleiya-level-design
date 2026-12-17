# ADR-0024 — LDtk-style instance identifiers (IIDs)

**Status:** ACCEPTED (2026-12-17)

## Context

Mapveil identifies worlds, levels, layer definitions, entities and rules with
stable numeric IDs (`u64` newtypes in `mv_core::id`). Those IDs are compact and
fast for in-memory lookups, but they are not portable across projects and they
do not match LDtk's instance identifiers. LDtk writes a UUID-v1 string `iid` on
every duplicable/refable instance (project, world, level, layer instance,
entity instance), leaves definitions and cells on integer `uid`s, and generates
new IIDs for copies while remapping internal references.

The parity task also exposed an existing duplication bug: `DuplicateLevelCommand`
cloned a level with the same `EntityId`s, so two live entities could share one
ID and `find_entity_location` became ambiguous.

## Decision

1. **Add `Iid(String)` next to the existing `u64` IDs.** `Iid` lives in
   `mv_core::iid`, serializes transparently as a JSON string, and treats the
   empty string as "unset". `Iid::is_valid` checks the 36-character lowercase
   UUID shape (`8-4-4-4-12`), with version nibble `1` and RFC 4122 variant
   nibble `8..=b`. `EntityId`/`EntityRef` stay numeric; IIDs are an additional
   stable string for the file format, display and future LDtk interop.
2. **Only instances carry IIDs.** `Project`, `World`, `Level`,
   `LayerInstance` and `EntityInstance` have `#[serde(default)] iid: Iid`.
   Definitions, tiles, IntGrid cells, grid points, fields and field instances do
   not.
3. **Generate UUID-v1-shaped values deterministically, without the `uuid`
   crate.** Generation is a pure function of `(project.iid_seed,
   project.next_iid)` using splitmix64 for the clock-sequence/node bits and a
   synthetic timestamp base plus the counter for the v1 timestamp fields. This
   keeps `mv_core` wall-clock-free and filesystem-free, keeps the golden fixture
   byte-reproducible, and avoids a new dependency. The values have the UUID-v1
   string shape, not real RFC timestamp semantics.
4. **Project-scoped seed.** `Project` persists `iid_seed: u64` and
   `next_iid: Option<u64>`. `Project::new` uses seed `0` so tests and the sample
   project are deterministic; `Project::new_seeded(seed)` is used by the
   launcher, which derives a non-zero seed from `SystemTime`, PID and a
   process-local counter in `mv_shell`. Allocation skips any IID already present
   in the project.
5. **Fill missing IIDs on load.** `mv_io::load_project` maps the IID fields and
   calls the idempotent `Project::ensure_iids()` before reporting the current
   schema version. Existing IIDs are never rewritten, so renaming anything or
   moving a project preserves them. Old files load and are written with IIDs on
   the next save; there is no file rewrite on open.
6. **Bump the schema version to 3.** Project, world and level files write
   `iid`; project.mvproj also writes `iid_seed` and `next_iid` (when non-null).
   Version 1/2 files keep loading through serde defaults and `ensure_iids`.
   Level files are version 2 after the IID addition.
7. **Commands own allocation and undo.** Creation commands allocate IIDs during
   `Command::apply`, assign only when the field is unset, and remember the
   previous counter so `revert` restores a byte-identical `Project`; redo reuses
   the same IDs/IIDs and post-apply counters. This follows golden rule 2 (no
   UI-side project mutation) and the existing `next_entity_id` pattern.
   Duplication commands also allocate fresh `EntityId`s.
8. **Duplication remaps refs.** `DuplicateLevelCommand` assigns a new level IID,
   new layer IIDs and new entity IIDs/IDs for the copy, rewrites `EntityRef`
   values that point inside the copy through a `HashMap<EntityId, EntityId>`,
   and clears refs to targets outside the copy (LDtk behaviour). The source level
   is left untouched.
9. **Inspector shows real IIDs.** World settings, level properties, the selected
   layer instance and the single selected entity show their real IID in
   monospace with a `Copy` button, truncation and a hover tooltip carrying the
   full value. The fake `world-{id}` / `level-{id}` strings are gone.

Rejected alternatives:

- **Replace `u64` IDs with UUID strings everywhere.** Would ripple through every
  command, lookup and `EntityRef`, slow dense maps, and break the existing
  numeric contract for no immediate benefit.
- **Use the `uuid` crate.** Adds a dependency without an existing ADR and brings
  wall-clock/OS-entropy generation into a model that must stay deterministic in
  tests. The required string shape is small enough to generate directly.
- **Use a real wall-clock UUID-v1 in `mv_core`.** Violates the deterministic
  test/fixture constraints and would make the golden sample churn on every run.
- **Keep fake IDs in the inspector or omit layer/entity IIDs.** The fake strings
  are not stable across projects and cannot be used for LDtk-style references;
  the layer IID row is also useful when debugging duplication/save issues.

## Consequences

- Every loaded project has a valid, unique IID on its project, worlds, levels,
  layer instances and entity instances. Save → load preserves them; renaming a
  project/world/level/layer/entity does not change them.
- The golden sample fixture changes shape once (version 3 with deterministic
  seed `0`) and stays byte-identical on subsequent test runs.
- `PartialEq` on `Project` now includes `iid`, `iid_seed` and `next_iid`; every
  command must restore counters on revert as part of its contract.
- IIDs are unique within a project, not globally. Two projects created with the
  same seed (tests, fixture copies or copy-pasted project files) share their
  sequence; launcher-created projects get a fresh seed. Cross-project uniqueness
  policy is recorded in `docs/QUESTIONS.md` for future import/export work.
- Lazy layer creation in `mv_feature_tileset` and `mv_feature_level` is outside
  this task's scope; layers created there start with an empty IID until the next
  load fills it. This is logged in `docs/QUESTIONS.md` as a follow-up, while the
  in-scope entity/layer commands assign IIDs immediately.
