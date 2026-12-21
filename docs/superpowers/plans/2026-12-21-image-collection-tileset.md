# Image-Collection Tilesets Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add an entity-only tileset kind whose tiles are individual images, with add/remove image and entity size following the picked image.

**Architecture:** One optional `collection` payload on `TilesetDef` (ADR-0025). Tile ID = image index. A collection replaces the atlas viewport in the tileset workspace with an image list, is filtered out of every non-entity tileset selector, and is picked through a thumbnail modal that writes `EntityDef::tile` plus `size_px`.

**Tech Stack:** Rust, egui/eframe, serde, glam.

**Spec:** `docs/decisions/0025-image-collection-tileset.md`

## Global Constraints

- `mv_core` never depends on egui and never touches the filesystem.
- Every project mutation goes through a `Command` (apply/revert/merge); UI never mutates `Project`.
- References use stable IDs, never Vec indices (the one exception: a collection's tile ID *is* its image index, by design).
- Feature crates never depend on each other.
- No new dependency without an ADR.
- `examples/sample_project` output must stay byte-identical (`crates/mv_io/tests/golden_test.rs`).
- Do not silence a check or loosen a lint. `cargo xtask check` must be green.
- Do not touch tasks 1-13, 15, 17-21, 23-26 in the deferred backlog.

## Review Focus

- A collection tileset selected in a *layer* tileset combo must not appear: atlas-only selectors filter it out.
- Removing image `i` must not silently repoint entity `tile_id`s: refs to `i` clear, refs above `i` shift down by one.
- A collection with zero images must survive save/load as a collection, not become an atlas.
- An entity whose collection image was deleted must render nothing instead of panicking.
- Picking a collection image must resize existing instances, not only the definition default.

---

### Task 1: Core data model and helpers

**Files:**
- Modify: `crates/mv_core/src/defs.rs` (`TilesetDef` struct ~18-52, `impl Default` ~138, `impl TilesetDef` ~155, `impl Definitions` ~210)
- Test: `crates/mv_core/tests/image_collection_test.rs` (new)

**Interfaces:**
- Produces: `ImageCollectionDef { images: Vec<TilesetImage> }`, `TilesetImage { path: String, size: glam::UVec2 }`, `TilesetDef::collection: Option<ImageCollectionDef>`, `TilesetDef::is_collection() -> bool`, `TilesetDef::images() -> &[TilesetImage]`, `TilesetDef::image(tile_id: u32) -> Option<&TilesetImage>`, `TilesetDef::image_rect(tile_id: u32) -> Option<TilesetRect>`, `TilesetDef::image_source(tile_id: u32) -> Option<(&str, TilesetRect)>`, `TilesetDef::new_collection(id: TilesetDefId, name: impl Into<String>) -> Self`, `Definitions::atlas_tilesets(&self) -> impl Iterator<Item = &TilesetDef>`.

- [ ] **Step 1: Write the failing test**

```rust
// crates/mv_core/tests/image_collection_test.rs
use glam::UVec2;
use mv_core::defs::{ImageCollectionDef, TilesetDef, TilesetImage};
use mv_core::id::TilesetDefId;

#[test]
fn new_collection_has_kind_and_no_atlas_path() {
    let ts = TilesetDef::new_collection(TilesetDefId(7), "Props");
    assert!(ts.is_collection());
    assert!(ts.images().is_empty());
    assert!(ts.path.is_empty());
    assert_eq!(ts.id, TilesetDefId(7));
}

#[test]
fn image_helpers_index_by_tile_id() {
    let mut ts = TilesetDef::new_collection(TilesetDefId(7), "Props");
    ts.collection = Some(ImageCollectionDef {
        images: vec![
            TilesetImage { path: "assets/coin.png".into(), size: UVec2::new(8, 8) },
            TilesetImage { path: "assets/hero.png".into(), size: UVec2::new(48, 64) },
        ],
    });
    assert_eq!(ts.image(1).unwrap().size, UVec2::new(48, 64));
    assert!(ts.image(2).is_none());
    let rect = ts.image_rect(1).unwrap();
    assert_eq!((rect.tileset_id, rect.x, rect.y, rect.w, rect.h), (TilesetDefId(7), 0, 0, 48, 64));
    let (path, rect) = ts.image_source(1).unwrap();
    assert_eq!(path, "assets/hero.png");
    assert_eq!(rect, ts.image_rect(1).unwrap());
    assert!(ts.image_source(0).is_some());
    assert!(ts.image_source(9).is_none());
}

#[test]
fn atlas_tileset_has_no_image_source() {
    let ts = TilesetDef::new(TilesetDefId(1), "Atlas", "assets/atlas.png", UVec2::splat(16));
    assert!(!ts.is_collection());
    assert!(ts.image_source(0).is_none());
    assert!(ts.image_rect(0).is_none());
}

#[test]
fn atlas_tilesets_filter_excludes_collections() {
    let defs = mv_core::defs::Definitions {
        tilesets: vec![
            TilesetDef::new(TilesetDefId(1), "Atlas", "assets/atlas.png", UVec2::splat(16)),
            TilesetDef::new_collection(TilesetDefId(2), "Props"),
        ],
        ..Default::default()
    };
    let ids: Vec<TilesetDefId> = defs.atlas_tilesets().map(|ts| ts.id).collect();
    assert_eq!(ids, vec![TilesetDefId(1)]);
}

#[test]
fn collection_serde_skips_the_field_for_atlases() {
    let atlas = TilesetDef::new(TilesetDefId(1), "Atlas", "assets/atlas.png", UVec2::splat(16));
    let json = serde_json::to_string(&atlas).unwrap();
    assert!(!json.contains("collection"), "atlas JSON must not mention collection: {json}");

    let empty = TilesetDef::new_collection(TilesetDefId(2), "Props");
    let json = serde_json::to_string(&empty).unwrap();
    assert!(json.contains("\"collection\""), "empty collection must persist its kind: {json}");
    let back: TilesetDef = serde_json::from_str(&json).unwrap();
    assert!(back.is_collection());
    assert!(back.images().is_empty());
}
```

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test -p mv_core --test image_collection_test`
Expected: FAIL — `ImageCollectionDef` not found in `mv_core::defs`.

- [ ] **Step 3: Implement the model**

In `crates/mv_core/src/defs.rs`:

```rust
/// Payload marking a tileset as an image collection; `None` means atlas.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ImageCollectionDef {
    /// Images in tile-ID order (tile ID == index).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<TilesetImage>,
}

/// One image inside an image-collection tileset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TilesetImage {
    /// Relative path to the image file from project root.
    pub path: String,
    /// Pixel size of the image; the source of truth for entity sizing.
    pub size: UVec2,
}
```

Add to `TilesetDef` as the last field:
```rust
    /// `Some` marks an image-collection tileset; `None` is a classic atlas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection: Option<ImageCollectionDef>,
```
Add `collection: None` to `impl Default for TilesetDef` and to `TilesetDef::new`. Every other struct literal in the workspace gets `collection: None` (the compiler lists them).

Methods on `impl TilesetDef`:
```rust
    /// Creates an empty image-collection tileset (atlas fields stay at defaults).
    pub fn new_collection(id: TilesetDefId, name: impl Into<String>) -> Self {
        let mut def = Self::new(id, name, String::new(), UVec2::splat(16));
        def.collection = Some(ImageCollectionDef::default());
        def
    }

    /// Returns true when this tileset stores individual images instead of an atlas.
    pub fn is_collection(&self) -> bool {
        self.collection.is_some()
    }

    /// Images in tile-ID order; empty for atlases.
    pub fn images(&self) -> &[TilesetImage] {
        self.collection.as_ref().map(|c| c.images.as_slice()).unwrap_or(&[])
    }

    /// Returns the image addressed by `tile_id` (index into `images`).
    pub fn image(&self, tile_id: u32) -> Option<&TilesetImage> {
        self.collection.as_ref()?.images.get(tile_id as usize)
    }

    /// Full-image pixel rect for a collection tile; `None` for atlases.
    pub fn image_rect(&self, tile_id: u32) -> Option<TilesetRect> {
        let image = self.image(tile_id)?;
        Some(TilesetRect::new(self.id, 0, 0, image.size.x, image.size.y))
    }

    /// Drawable source for a collection tile: image path plus full-image rect.
    pub fn image_source(&self, tile_id: u32) -> Option<(&str, TilesetRect)> {
        let image = self.image(tile_id)?;
        Some((image.path.as_str(), self.image_rect(tile_id)?))
    }
```
On `impl Definitions`:
```rust
    /// Tilesets usable by layers, rules and icon pickers (collections excluded).
    pub fn atlas_tilesets(&self) -> impl Iterator<Item = &TilesetDef> {
        self.tilesets.iter().filter(|ts| !ts.is_collection())
    }
```

- [ ] **Step 4: Fix the struct literals the compiler reports**

Run: `cargo build --workspace --all-targets`
Expected: `error[E0063]: missing field collection in initializer of TilesetDef` for each site. Add `collection: None,` to every one except collection fixtures. Do not add `#[allow]` or `..Default::default()`.

- [ ] **Step 5: Run the tests**

Run: `cargo test -p mv_core --test image_collection_test && cargo test -p mv_core`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add crates/mv_core docs/decisions/0025-image-collection-tileset.md
git commit -m "feat(core): add image-collection tileset kind"
```

---

### Task 2: Persistence for collections

**Files:**
- Modify: `crates/mv_io/src/def_files.rs` (`write_def_files` tileset loop ~110-135, `read_def_files` tileset loop ~200-220, `warn_on_image_size_mismatch` ~444)
- Test: `crates/mv_io/tests/image_collection_io_test.rs` (new)

**Interfaces:**
- Consumes: Task 1's `TilesetDef::is_collection`, `TilesetImage`.
- Produces: `.mvt` files whose collection image paths are stored relative to `tilesets/` and resolved back on load; empty collections round-trip as collections.

- [ ] **Step 1: Write the failing test**

```rust
// crates/mv_io/tests/image_collection_io_test.rs
use glam::UVec2;
use mv_core::defs::{ImageCollectionDef, TilesetImage};
use mv_core::id::TilesetDefId;

#[test]
fn empty_collection_round_trips_as_collection() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = mv_io::test_support::minimal_project();
    project.defs.tilesets.push(mv_core::defs::TilesetDef::new_collection(
        TilesetDefId(9),
        "Props",
    ));
    mv_io::save_project(&project, &dir.path().join("project.mvproj")).unwrap();
    let loaded = mv_io::load_project(&dir.path().join("project.mvproj")).unwrap();
    let ts = loaded.defs.tileset(TilesetDefId(9)).unwrap();
    assert!(ts.is_collection());
    assert!(ts.images().is_empty());
}

#[test]
fn collection_image_paths_are_relative_in_the_def_file_and_resolved_on_load() {
    let dir = tempfile::tempdir().unwrap();
    let mut project = mv_io::test_support::minimal_project();
    let mut ts = mv_core::defs::TilesetDef::new_collection(TilesetDefId(9), "Props");
    ts.collection = Some(ImageCollectionDef {
        images: vec![TilesetImage {
            path: "assets/props/coin.png".into(),
            size: UVec2::new(8, 8),
        }],
    });
    project.defs.tilesets.push(ts);
    mv_io::save_project(&project, &dir.path().join("project.mvproj")).unwrap();

    let def_file = std::fs::read_to_string(dir.path().join("tilesets/props.mvt")).unwrap();
    assert!(
        def_file.contains("../assets/props/coin.png"),
        "image path must be stored relative to tilesets/: {def_file}"
    );

    let loaded = mv_io::load_project(&dir.path().join("project.mvproj")).unwrap();
    let ts = loaded.defs.tileset(TilesetDefId(9)).unwrap();
    assert_eq!(ts.images()[0].path, "assets/props/coin.png");
}
```

If `mv_io::test_support::minimal_project` does not exist, build the project inline the way `crates/mv_io/tests/def_files_test.rs` does and drop the helper.

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test -p mv_io --test image_collection_io_test`
Expected: FAIL — the `.mvt` stores an absolute/odd image path, or load returns an atlas.

- [ ] **Step 3: Implement**

In `write_def_files`, replace the unconditional path rewrite:
```rust
        let mut file_def = def.clone();
        if file_def.is_collection() {
            if let Some(collection) = file_def.collection.as_mut() {
                for image in &mut collection.images {
                    image.path = relative_path(TILESETS_DIR, &image.path);
                }
            }
            file_def.path = String::new();
        } else {
            file_def.path = relative_path(TILESETS_DIR, &def.path);
        }
```
and compute `image_size` only for atlases:
```rust
        let image_size = if def.is_collection() {
            None
        } else {
            read_png_dimensions(&project_dir.join(&def.path)).map(|(w, h)| [w, h])
        };
```
In `read_def_files`:
```rust
        let mut def = parsed.tileset;
        if let Some(collection) = def.collection.as_mut() {
            for image in &mut collection.images {
                image.path = resolve_path(TILESETS_DIR, &image.path);
            }
            def.path = String::new();
        } else {
            def.path = resolve_path(TILESETS_DIR, &def.path);
            warn_on_image_size_mismatch(project_dir, &def, parsed.image_size);
        }
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p mv_io`
Expected: PASS, including the unchanged `golden_test`.

- [ ] **Step 5: Commit**

```bash
git add crates/mv_io
git commit -m "feat(io): persist image-collection tilesets"
```

---

### Task 3: Add/remove image commands

**Files:**
- Create: `crates/mv_feature_tileset/src/image_commands.rs`
- Modify: `crates/mv_feature_tileset/src/commands.rs` (re-export), `crates/mv_feature_tileset/src/lib.rs` (re-export)
- Test: `crates/mv_feature_tileset/tests/image_commands_test.rs` (new)

**Interfaces:**
- Consumes: `TilesetDef::collection`, `TilesetImage`, `EntityDef::tile: Option<TileRef>`.
- Produces: `AddTilesetImageCommand::new(tileset_id: TilesetDefId, image: TilesetImage)`, `RemoveTilesetImageCommand::new(tileset_id: TilesetDefId, index: usize)`.

- [ ] **Step 1: Write the failing test**

```rust
// crates/mv_feature_tileset/tests/image_commands_test.rs
use glam::UVec2;
use mv_core::command::Command;
use mv_core::defs::{TilesetDef, TilesetImage};
use mv_core::entity::EntityDef;
use mv_core::id::{EntityDefId, TilesetDefId};
use mv_core::layer::TileRef;
use mv_core::project::Project;
use mv_feature_tileset::{AddTilesetImageCommand, RemoveTilesetImageCommand};

fn project_with_collection() -> Project {
    let mut project = Project::default();
    project.defs.tilesets.push(TilesetDef::new_collection(TilesetDefId(1), "Props"));
    project
}

fn image(path: &str, w: u32, h: u32) -> TilesetImage {
    TilesetImage { path: path.into(), size: UVec2::new(w, h) }
}

#[test]
fn add_appends_and_revert_drops_the_tail() {
    let mut project = project_with_collection();
    let mut cmd = AddTilesetImageCommand::new(TilesetDefId(1), image("assets/a.png", 8, 8));
    cmd.apply(&mut project).unwrap();
    assert_eq!(project.defs.tileset(TilesetDefId(1)).unwrap().images().len(), 1);
    cmd.revert(&mut project);
    assert!(project.defs.tileset(TilesetDefId(1)).unwrap().images().is_empty());
}

#[test]
fn add_rejects_an_atlas_tileset() {
    let mut project = Project::default();
    project.defs.tilesets.push(TilesetDef::new(
        TilesetDefId(2), "Atlas", "assets/atlas.png", UVec2::splat(16),
    ));
    let mut cmd = AddTilesetImageCommand::new(TilesetDefId(2), image("assets/a.png", 8, 8));
    assert!(cmd.apply(&mut project).is_err());
}

#[test]
fn remove_shifts_entity_refs_and_clears_the_removed_one() {
    let mut project = project_with_collection();
    for (i, name) in ["a", "b", "c"].iter().enumerate() {
        let mut add = AddTilesetImageCommand::new(
            TilesetDefId(1),
            image(&format!("assets/{name}.png"), 8 + i as u32, 8),
        );
        add.apply(&mut project).unwrap();
    }
    let mut def = EntityDef::default();
    def.id = EntityDefId(5);
    def.tile = Some(TileRef::new(TilesetDefId(1), 2));
    project.defs.entities.push(def);

    let mut remove = RemoveTilesetImageCommand::new(TilesetDefId(1), 1);
    remove.apply(&mut project).unwrap();
    let ts = project.defs.tileset(TilesetDefId(1)).unwrap();
    assert_eq!(ts.images().len(), 2);
    assert_eq!(ts.images()[0].path, "assets/a.png");
    assert_eq!(ts.images()[1].path, "assets/c.png");
    assert_eq!(
        project.defs.entity(EntityDefId(5)).unwrap().tile.unwrap().tile_id,
        1,
        "a ref above the removed image shifts down by one"
    );

    remove.revert(&mut project);
    assert_eq!(project.defs.tileset(TilesetDefId(1)).unwrap().images().len(), 3);
    assert_eq!(
        project.defs.entity(EntityDefId(5)).unwrap().tile.unwrap().tile_id,
        2
    );
}

#[test]
fn remove_of_a_referenced_image_clears_the_ref() {
    let mut project = project_with_collection();
    let mut add = AddTilesetImageCommand::new(TilesetDefId(1), image("assets/a.png", 8, 8));
    add.apply(&mut project).unwrap();
    let mut def = EntityDef::default();
    def.id = EntityDefId(6);
    def.tile = Some(TileRef::new(TilesetDefId(1), 0));
    project.defs.entities.push(def);

    let mut remove = RemoveTilesetImageCommand::new(TilesetDefId(1), 0);
    remove.apply(&mut project).unwrap();
    assert!(project.defs.entity(EntityDefId(6)).unwrap().tile.is_none());
    remove.revert(&mut project);
    assert_eq!(
        project.defs.entity(EntityDefId(6)).unwrap().tile.unwrap().tile_id,
        0
    );
}
```

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test -p mv_feature_tileset --test image_commands_test`
Expected: FAIL — `AddTilesetImageCommand` not found.

- [ ] **Step 3: Implement `crates/mv_feature_tileset/src/image_commands.rs`**

```rust
//! Commands that add and remove images inside an image-collection tileset.
pub struct AddTilesetImageCommand { tileset_id: TilesetDefId, image: TilesetImage }
pub struct RemoveTilesetImageCommand {
    tileset_id: TilesetDefId,
    index: usize,
    removed: Option<TilesetImage>,
    shifted_refs: Vec<(EntityDefId, Option<TileRef>)>,
}
```
- `AddTilesetImageCommand::apply`: get `defs.tileset_mut(id)` (else `CoreError::TilesetDefNotFound`), take `collection.as_mut()` (else return an error — reuse `CoreError::InvalidOperation` if it exists, otherwise add a `CoreError` variant with an ADR note), push the image. `revert`: pop if the last element equals the added image.
- `RemoveTilesetImageCommand::apply`: take the image at `index` into `removed` (error if out of range), `Vec::remove` it, then for every `EntityDef` with `tile.tileset_id == tileset_id`: record the old `tile`, clear when `tile_id as usize == index`, decrement when `tile_id as usize > index`. `revert`: re-insert the image at `index`, restore every recorded ref.
- `merge` returns `false`; `label` returns `"Add Tileset Image"` / `"Remove Tileset Image"`; `focus` returns `Some(DocKind::TilesetDef(self.tileset_id))`.

- [ ] **Step 4: Re-export**

`crates/mv_feature_tileset/src/commands.rs`: add `mod image_commands; pub use crate::image_commands::*;` matching how `collision_commands` is re-exported. Add the same `pub use` in `lib.rs` if commands are re-exported there.

- [ ] **Step 5: Run the tests**

Run: `cargo test -p mv_feature_tileset`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add crates/mv_feature_tileset
git commit -m "feat(tileset): add and remove collection images as commands"
```

---

### Task 4: Creation kind choice and collection workspace view

**Files:**
- Modify: `crates/mv_shell/src/features/tileset/file_dialog.rs` (message enum + manager), `crates/mv_shell/src/features/tileset/creation.rs` (collection helpers), `crates/mv_shell/src/features/tileset/left_panel.rs` (`NewClicked`), `crates/mv_shell/src/features/tileset/view.rs` (branch to the collection view), `crates/mv_shell/src/features/tileset/state.rs` (pending flags)
- Create: `crates/mv_shell/src/features/tileset/collection_view.rs`
- Test: `crates/mv_shell/tests/tileset_collection_view_test.rs` (new)

**Interfaces:**
- Consumes: Task 1 helpers, Task 3 commands, existing `copy_image_to_assets`.
- Produces: `CreateTilesetError` unchanged; new `create_collection_image(project_root: &Path, picked: &Path) -> Result<TilesetImage, CreateTilesetError>`; `TilesetDialogMessage::NewCollectionImage(TilesetDefId, PathBuf)`; `TilesetViewState::pending_new_kind_choice: bool`; `render_collection_view(app, ui, t, tileset)`.

- [ ] **Step 1: Write the failing test**

```rust
// crates/mv_shell/tests/tileset_collection_view_test.rs
use glam::UVec2;
use mv_core::defs::TilesetDef;
use mv_core::id::TilesetDefId;

#[test]
fn collection_view_lists_images_and_reports_add_and_remove() {
    let mut app = mv_shell::ShellApp::new_headless_for_test(); // use the existing headless constructor in the tests
    let mut ts = TilesetDef::new_collection(TilesetDefId(1), "Props");
    ts.collection.as_mut().unwrap().images.push(mv_core::defs::TilesetImage {
        path: "assets/props/coin.png".into(),
        size: UVec2::new(8, 8),
    });
    app.project.defs.tilesets.push(ts);

    let frame = mv_shell::test_harness::run_frame(&mut app, 800.0, 600.0);
    assert!(frame.texts.iter().any(|t| t == "ADD IMAGE"));
    assert!(frame.texts.iter().any(|t| t == "coin.png"));
}

#[test]
fn atlas_tileset_still_uses_the_atlas_view() {
    let mut app = mv_shell::ShellApp::new_headless_for_test();
    app.project.defs.tilesets.push(TilesetDef::new(
        TilesetDefId(1), "Atlas", "assets/atlas.png", UVec2::splat(16),
    ));
    app.selected_tileset_def = Some(TilesetDefId(1));
    let frame = mv_shell::test_harness::run_frame(&mut app, 800.0, 600.0);
    assert!(!frame.texts.iter().any(|t| t == "ADD IMAGE"));
}
```

Use the exact headless helpers already used by `crates/mv_shell/tests/tileset_workspace_test.rs` (replace `new_headless_for_test` / `run_frame` with those names).

- [ ] **Step 2: Run the test to verify it fails**

Run: `cargo test -p mv_shell --test tileset_collection_view_test`
Expected: FAIL — no `ADD IMAGE` label.

- [ ] **Step 3: Implement creation**

- `creation.rs`: add
```rust
/// Validates a picked PNG for an image collection and returns its path plus size.
pub fn create_collection_image(
    project_root: &Path,
    picked_path: &Path,
) -> Result<TilesetImage, CreateTilesetError>
```
Same checks as `create_tileset_from_png` (PNG, readable, >= 1x1, inside project root) but returns `TilesetImage { path: rel_str, size: UVec2::new(w, h) }`.
- `file_dialog.rs`: add `NewCollectionImage(TilesetDefId, PathBuf)` and `request_new_collection_image(&self, tileset_id: TilesetDefId)`.
- `left_panel.rs`: `DefLeftPanelAction::NewClicked` sets `app.tileset_view_state.pending_new_kind_choice = true` instead of `dialogs.request_new_tileset()`.
- New modal (in `left_panel.rs`, using `shared::ui::modal`): title `"New Tileset"`, body text `"Choose the tileset kind."`, buttons `"Tileset"` (creates via the existing PNG flow: call `dialogs.request_new_tileset()`) and `"Collection of Images"` (build `TilesetDef::new_collection(next_id, generate_unique_tileset_name(&existing, "collection"))`, execute `AddTilesetDefCommand`, select it).

- [ ] **Step 4: Implement `collection_view.rs`**

`pub fn render_collection_view(app: &mut ShellApp, ui: &mut Ui, t: &Tokens, tileset: &TilesetDef)`:
- Header row with the tileset name and an `ADD IMAGE` primary button that calls `dialogs.request_new_collection_image(tileset.id)` (pass the dialog manager in from `view.rs`).
- A vertical list: for each image, a 48x48 thumbnail via `app.assets.load_texture(ui.ctx(), &image.path)`, the file name (`Path::new(&image.path).file_name()`), `"{w}x{h}"`, and a remove `Icon::Close` button that executes `RemoveTilesetImageCommand::new(tileset.id, index)`.
- Empty state text: `"No images yet. Use ADD IMAGE to add one."`
- Poll `TilesetDialogMessage::NewCollectionImage(ts_id, path)` in `view.rs` next to the existing `NewTileset` handling: copy into assets when outside the project (reuse the existing outside-copy modal pattern, keyed by tileset id), then `create_collection_image` and `AddTilesetImageCommand`.

- [ ] **Step 5: Branch in `view.rs`**

Where the central area currently renders the atlas view, insert before it:
```rust
    if let Some(ts) = tileset.as_ref().filter(|ts| ts.is_collection()) {
        render_collection_view(app, ui, &t, ts);
        // collections have no marking/collision/custom-data/animation tabs
    } else if app.tileset_view_state.active_sub_tab == CUSTOM_DATA_SUB_TAB {
```
Keep the existing `else if` chain intact after it, and hide the sub-tab buttons for collections in the tab strip.

- [ ] **Step 6: Run the tests**

Run: `cargo test -p mv_shell --test tileset_collection_view_test`
Expected: PASS.

- [ ] **Step 7: Commit**

```bash
git add crates/mv_shell
git commit -m "feat(tileset): create image-collection tilesets and manage their images"
```

---

### Task 5: Entity-only filtering

**Files:**
- Modify: `crates/mv_shell/src/features/layers/attributes_card.rs:460`, `crates/mv_shell/src/features/layers/int_grid_editor.rs:192`, `crates/mv_shell/src/features/layers/left_panel.rs:38,82`, `crates/mv_shell/src/features/layers/auto_tile_rule_card.rs:515`, `crates/mv_shell/src/features/layers/exclude_tiles_col.rs:501`, `crates/mv_shell/src/features/tileset/dialog.rs:225,296`, `crates/mv_shell/src/features/editor/shell_app.rs:1865`, `crates/mv_shell/src/features/editor/menu.rs:278`
- Test: `crates/mv_shell/tests/image_collection_scope_test.rs` (new)

**Interfaces:**
- Consumes: `Definitions::atlas_tilesets()` from Task 1.
- Produces: every non-entity tileset list uses `atlas_tilesets()`; entity lists keep `tilesets`.

- [ ] **Step 1: Write the failing test**

```rust
// crates/mv_shell/tests/image_collection_scope_test.rs
use glam::UVec2;
use mv_core::defs::TilesetDef;
use mv_core::id::TilesetDefId;

#[test]
fn layer_tileset_choices_exclude_collections() {
    let mut project = mv_core::project::Project::default();
    project.defs.tilesets.push(TilesetDef::new(
        TilesetDefId(1), "Atlas", "assets/atlas.png", UVec2::splat(16),
    ));
    project.defs.tilesets.push(TilesetDef::new_collection(TilesetDefId(2), "Props"));
    let ids: Vec<TilesetDefId> = project.defs.atlas_tilesets().map(|ts| ts.id).collect();
    assert_eq!(ids, vec![TilesetDefId(1)]);
}

#[test]
fn entity_tileset_choices_keep_collections() {
    let mut project = mv_core::project::Project::default();
    project.defs.tilesets.push(TilesetDef::new_collection(TilesetDefId(2), "Props"));
    assert_eq!(project.defs.tilesets.len(), 1);
}
```

- [ ] **Step 2: Run the test to verify it fails or passes vacuously**

Run: `cargo test -p mv_shell --test image_collection_scope_test`
Expected: PASS only after Task 1; the real check is Step 3's code change.

- [ ] **Step 3: Replace the non-entity lists**

For each site listed above, replace `&app.project.defs.tilesets` / `defs.tilesets.iter()` with the `atlas_tilesets()` equivalent:
- iterating: `for ts in app.project.defs.atlas_tilesets()`
- `.first()`: `app.project.defs.atlas_tilesets().next()`
- `.is_empty()`: `app.project.defs.atlas_tilesets().next().is_none()`
Leave `crates/mv_shell/src/features/entities/visuals_card.rs:79-86` and `crates/mv_shell/src/features/entities/attributes_card.rs:541` on the full `tilesets` list.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p mv_shell`
Expected: PASS except the three known pre-existing failures listed in the task notes (`test_reorder_list_drag_and_ghost_preview_headless`, `typing_in_right_card_persists_without_wiping_and_supports_array_defaults`, `test_tileset_workspace_headless_rect_target_layout_1366x768`).

- [ ] **Step 5: Commit**

```bash
git add crates/mv_shell
git commit -m "feat(tileset): restrict image collections to entities"
```

---

### Task 6: Entity collection picker and size sync

**Files:**
- Modify: `crates/mv_feature_entities/src/commands.rs` (`UpdateEntityDefCommand` ~90-170)
- Modify: `crates/mv_shell/src/features/entities/state.rs` (new field), `crates/mv_shell/src/features/entities/view.rs` (render call), `crates/mv_shell/src/features/entities/visuals_card.rs` (open the collection picker for collections), `crates/mv_shell/src/features/entities/attributes_card.rs` (`resolve_tile_icon` collection branch)
- Create: `crates/mv_shell/src/features/entities/collection_picker.rs`
- Test: `crates/mv_feature_entities/tests/entity_size_sync_test.rs` (new), `crates/mv_shell/tests/entity_collection_pick_test.rs` (new)

**Interfaces:**
- Consumes: Task 1 helpers, Task 3 commands.
- Produces: `UpdateEntityDefCommand::with_instance_size_sync(def: EntityDef) -> Self`; `EntityViewState::collection_picker: Option<(EntityDefId, CollectionPickerState)>`; `CollectionPickerState { tileset_id: TilesetDefId }`; `apply_collection_pick(app, entity_id, tileset_id, tile_id)`.

- [ ] **Step 1: Write the failing test for size sync**

```rust
// crates/mv_feature_entities/tests/entity_size_sync_test.rs
use glam::{UVec2, Vec2};
use mv_core::command::Command;
use mv_core::entity::EntityDef;
use mv_core::id::EntityDefId;
use mv_feature_entities::UpdateEntityDefCommand;

#[test]
fn instance_size_sync_resizes_every_instance_and_reverts() {
    let mut project = mv_core::project::Project::default();
    let mut def = EntityDef::default();
    def.id = EntityDefId(1);
    def.size_px = UVec2::new(16, 16);
    def.resizable_x = true;
    def.resizable_y = true;
    project.defs.entities.push(def.clone());

    let mut updated = def.clone();
    updated.size_px = UVec2::new(48, 64);
    let mut cmd = UpdateEntityDefCommand::with_instance_size_sync(updated);
    cmd.apply(&mut project).unwrap();
    assert_eq!(
        project.defs.entity(EntityDefId(1)).unwrap().size_px,
        UVec2::new(48, 64)
    );
    cmd.revert(&mut project);
    assert_eq!(
        project.defs.entity(EntityDefId(1)).unwrap().size_px,
        UVec2::new(16, 16)
    );
    let _ = Vec2::ZERO;
}
```

Add an instance to the fixture with the project's own entity-instance helper and assert its `size_px` becomes `48x64` after apply and returns to `16x16` after revert.

- [ ] **Step 2: Run it to verify it fails**

Run: `cargo test -p mv_feature_entities --test entity_size_sync_test`
Expected: FAIL — `with_instance_size_sync` not found.

- [ ] **Step 3: Implement the sync flag**

Add `sync_instance_sizes: bool` to `UpdateEntityDefCommand` (default `false` in `new`/`with_stroke`, `true` in `with_instance_size_sync`). In `apply`, after the existing non-resizable block:
```rust
        if self.sync_instance_sizes {
            let record_old = self.old_instance_sizes.is_empty();
            for world in &mut p.worlds { /* same loops as above */
                for inst in entities.iter_mut() {
                    if inst.def_id == self.def.id {
                        if record_old { self.old_instance_sizes.push((inst.id, inst.size_px)); }
                        inst.size_px = self.def.size_px;
                    }
                }
            }
        }
```
`revert` already restores `old_instance_sizes`.

- [ ] **Step 4: Write the failing shell test**

```rust
// crates/mv_shell/tests/entity_collection_pick_test.rs
use glam::UVec2;
use mv_core::defs::{ImageCollectionDef, TilesetDef, TilesetImage};
use mv_core::entity::{EntityDef, EntityRenderMode};
use mv_core::id::{EntityDefId, TilesetDefId};
use mv_core::layer::TileRef;

#[test]
fn picking_a_collection_image_sets_tile_size_and_render_mode() {
    let mut app = /* existing headless ShellApp fixture */;
    let mut ts = TilesetDef::new_collection(TilesetDefId(1), "Props");
    ts.collection = Some(ImageCollectionDef {
        images: vec![TilesetImage { path: "assets/hero.png".into(), size: UVec2::new(48, 64) }],
    });
    app.project.defs.tilesets.push(ts);
    let mut def = EntityDef::default();
    def.id = EntityDefId(1);
    app.project.defs.entities.push(def);

    mv_shell::features::entities::collection_picker::apply_collection_pick(
        &mut app, EntityDefId(1), TilesetDefId(1), 0,
    );

    let def = app.project.defs.entity(EntityDefId(1)).unwrap();
    assert_eq!(def.size_px, UVec2::new(48, 64));
    assert_eq!(def.render_mode, EntityRenderMode::Tile);
    assert_eq!(def.tile, Some(TileRef::new(TilesetDefId(1), 0)));
    assert!(def.tile_rect.is_none());
    assert_eq!(def.tileset_id, Some(TilesetDefId(1)));
}
```

- [ ] **Step 5: Run it to verify it fails**

Run: `cargo test -p mv_shell --test entity_collection_pick_test`
Expected: FAIL — module not found.

- [ ] **Step 6: Implement the picker**

- `collection_picker.rs`:
```rust
/// State of the collection image picker modal.
#[derive(Debug, Clone, Default)]
pub struct CollectionPickerState { pub tileset_id: Option<TilesetDefId> }

/// Applies a picked collection image to an entity definition.
pub fn apply_collection_pick(app: &mut ShellApp, entity_id: EntityDefId, tileset_id: TilesetDefId, tile_id: u32)
```
`apply_collection_pick` reads the image size from `project.defs.tileset(tileset_id).and_then(|ts| ts.image(tile_id))`, returns early when missing, then executes `UpdateEntityDefCommand::with_instance_size_sync` with `tile = Some(TileRef::new(tileset_id, tile_id))`, `tile_rect = None`, `render_mode = EntityRenderMode::Tile`, `tileset_id = Some(tileset_id)`, `size_px = image.size`.
- `render_collection_picker(app, ui, t, state)`: modal titled `"Pick Image"`; a tileset combo listing `app.project.defs.tilesets.iter().filter(|ts| ts.is_collection())`; a wrapping grid of thumbnails (48x48, `app.assets.load_texture`), each with the file name below; clicking one calls `apply_collection_pick` and closes.
- `state.rs`: add `pub collection_picker: Option<(EntityDefId, CollectionPickerState)>` initialized `None`.
- `view.rs`: call `render_collection_picker` next to `render_entity_tile_picker`.
- `visuals_card.rs`: at the tile button, branch:
```rust
                let active_is_collection = active_ts_id
                    .and_then(|id| app.project.defs.tileset(id))
                    .is_some_and(|ts| ts.is_collection());
                if active_is_collection {
                    state.collection_picker = Some((draft.id, CollectionPickerState { tileset_id: active_ts_id }));
                } else {
                    open_tile_picker(app, state, draft.id, EntityTileSlot::MainTile, seed_rect);
                }
```
- `attributes_card.rs::resolve_tile_icon`: when `rect_opt` is `None`, fall back to the definition's `tile` ref and resolve it through `ts.image_source(tile_id)` (collection) so the button shows the chosen image.

- [ ] **Step 7: Run the tests**

Run: `cargo test -p mv_feature_entities && cargo test -p mv_shell --test entity_collection_pick_test`
Expected: PASS.

- [ ] **Step 8: Commit**

```bash
git add crates/mv_feature_entities crates/mv_shell
git commit -m "feat(entities): pick collection images and follow their size"
```

---

### Task 7: Render collection images everywhere

**Files:**
- Modify: `crates/mv_feature_entities/src/handler.rs:216,470`, `crates/mv_feature_entities/src/panel.rs:250-330`, `crates/mv_shell/src/features/entities/preview.rs:190-215`, `crates/mv_shell/src/features/entities/preview_badges.rs:150-170`
- Test: `crates/mv_core/tests/image_collection_test.rs` (extend with the resolver cases already covered in Task 1)

**Interfaces:**
- Consumes: `TilesetDef::image_source(tile_id)`.
- Produces: every paint site resolves `Ref(TileRef)` through `image_source` first and falls back to atlas grid math; `Rect` sources stay atlas-only.

- [ ] **Step 1: Implement the shared resolution at each site**

Pattern (replace the existing "load texture from `ts.path`, then compute rect" order):
```rust
let (texture_path, src_rect) = match ts.image_source(tr.tile_id) {
    Some((path, rect)) => (path.to_string(), rect),
    None => {
        let tex = assets.load_texture(painter.ctx(), &ts.path)?;
        let rect = /* existing atlas grid math */;
        (ts.path.clone(), rect)
    }
};
let tex = assets.load_texture(painter.ctx(), &texture_path)?;
```
Apply to `handler.rs` (both `Ref` arms), `preview.rs`, `preview_badges.rs`, and `panel.rs::entity_icon_texture` (there, use the image's own texture size for the UV rect).

- [ ] **Step 2: Verify a dangling ref is harmless**

In each site, `image_source` returning `None` for an out-of-range tile ID must fall through to the atlas branch only when the tileset is an atlas. Add an explicit early return for collections:
```rust
    if ts.is_collection() && ts.image_source(tr.tile_id).is_none() {
        return; // image was removed; draw nothing
    }
```

- [ ] **Step 3: Run the tests**

Run: `cargo test -p mv_feature_entities && cargo test -p mv_shell`
Expected: PASS apart from the three known pre-existing failures.

- [ ] **Step 4: Commit**

```bash
git add crates/mv_feature_entities crates/mv_shell
git commit -m "feat(entities): render image-collection tiles from their own textures"
```

---

### Task 8: Gate and manual checks

**Files:**
- Modify: `docs/MANUAL_CHECKS.md` (append a section)
- Test: full workspace

- [ ] **Step 1: Run the gate**

Run: `cargo xtask check`
Expected: green, except the known pre-existing clippy `needless_borrow` at `crates/mv_feature_world/src/canvas.rs:515` if it is still unfixed; report it, do not silence it.

- [ ] **Step 2: Prove the golden output is unchanged**

Run: `cargo test -p mv_io --test golden_test`
Expected: PASS with no fixture edits. If it fails, revert the change that altered atlas serialization instead of updating the fixture.

- [ ] **Step 3: Append manual checks**

Add to `docs/MANUAL_CHECKS.md`:
```markdown
## Image-collection tilesets
- [ ] New Tileset shows a kind choice; "Tileset" still opens the PNG picker.
- [ ] "Collection of Images" creates an empty collection and opens the image list.
- [ ] ADD IMAGE appends a thumbnail; the outside-project copy modal still appears for external files.
- [ ] Remove clears entity refs to that image and shifts the rest.
- [ ] A collection does not appear in any layer, IntGrid icon, enum icon or auto-rule tileset combo.
- [ ] Entity visual tile button on a collection opens the image grid, not the atlas grid.
- [ ] Picking a 48x64 image sets the entity to 48x64 in the editor and in existing placed instances.
- [ ] Save, reload: the collection and its images survive, including an empty collection.
```

- [ ] **Step 4: Commit**

```bash
git add docs/MANUAL_CHECKS.md
git commit -m "docs: manual checks for image-collection tilesets"
```

---

## Self-Review Notes

- Spec coverage: kind choice (Task 4), add/remove image (Tasks 3, 4), entity-only (Task 5), size follows image (Task 6), persistence (Task 2), rendering (Task 7).
- Out of scope, and stated in the ADR: collection images as *field default* tiles, enum icons, IntGrid icons, tile animations, layer painting. Those keep using atlases.
- Type names used across tasks: `ImageCollectionDef`, `TilesetImage`, `TilesetDef::collection`, `image_source`, `atlas_tilesets`, `AddTilesetImageCommand`, `RemoveTilesetImageCommand`, `with_instance_size_sync`, `CollectionPickerState`, `apply_collection_pick`.
