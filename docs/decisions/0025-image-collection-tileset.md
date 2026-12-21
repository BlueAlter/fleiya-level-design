# ADR-0025 — Image-collection tilesets (entity-only)

## Status
ACCEPTED (implemented)

## Context
Every `TilesetDef` today is a single atlas image with a uniform `tile_size`
grid. Tiled also has "Collection of Images" tilesets, where each tile is its own
image with its own size. Mapveil needs that kind because entity visuals often
come from individual images of arbitrary size (a 48x64 character, a 32x32
prop), and forcing them into an atlas wastes space and loses the real size.

Requirements from the request:
- A second tileset kind, chosen when creating a tileset ("tileset" vs
  "collection of images").
- Add and remove images inside that tileset.
- The kind is used by entities only.
- When an entity picks an image, the entity size follows the image size.

## Decision

### 1. One optional payload on `TilesetDef`, not a second definition type
```rust
pub struct TilesetDef {
    // ... existing fields unchanged ...
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection: Option<ImageCollectionDef>,
}

pub struct ImageCollectionDef {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<TilesetImage>,
}

pub struct TilesetImage {
    /// Relative path to the image from the project root.
    pub path: String,
    /// Pixel size of the image; the source of truth for entity sizing.
    pub size: glam::UVec2,
}
```
- `None` = atlas (today's behaviour), `Some` = image collection. A collection
  may be empty, so the kind survives "create, then add images".
- Tile ID = index into `images`. No new ID type, no second tab kind, no second
  command family: `AddTilesetDefCommand` / `UpdateTilesetDefCommand` /
  `RemoveTilesetDefCommand` keep working.
- Existing project files and the golden `examples/sample_project` output are
  unchanged (`skip_serializing_if` keeps the field out).
- Size is stored, not decoded at render time, because `mv_core` must not touch
  the filesystem.

Helpers on `TilesetDef`: `is_collection()`, `images()`, `image(tile_id)`,
`image_rect(tile_id) -> Option<TilesetRect>` (rect `0,0,w,h` of that image).

### 2. Creation picks the kind first
`New Tileset` opens a small modal with two choices:
- **Tileset** — today's PNG picker flow, unchanged.
- **Collection of Images** — creates an empty collection (no image picker).

Inside the tileset workspace, a collection replaces the atlas viewport with an
image list: `Add Image` (PNG picker, copies into `assets/` like today, stores
path + decoded size) and per-row `Remove`. Atlas-only tabs (marking, collision,
custom data, animation) stay hidden for collections.

### 3. Entity-only
A shared filter (`atlas_tilesets(project)`) removes collections from every
tileset selector that is not the entity display-tile picker: layer tileset
combos, IntGrid value icon picker, enum value icon picker, auto-rule pickers,
world/doc tileset lists.

### 4. Picking an image sets the entity size
For `EntityTileSlot::MainTile` on a collection tileset, the atlas grid picker is
replaced by a thumbnail list of the collection's images. Picking one sets:
- `tile = Some(TileRef { tileset_id, tile_id: index })` (the image identity),
- `tile_rect = None` (no atlas rect to carry),
- `render_mode = Tile`,
- `size_px = image.size`.

Instance sizes follow: `UpdateEntityDefCommand` gains
`with_instance_size_sync(def)`; `apply` then rewrites `size_px` of every
instance of that definition, `revert` restores the recorded sizes. Existing
atlas behaviour (sync only when not resizable) is untouched.

### 5. Rendering
One resolver in `mv_core` (`TilesetDef::image_source(tile_id) -> Option<(&str,
TilesetRect)>`) returns the image path plus full-image rect for collections; the
four existing paint sites (canvas handler, entity preview, preview badges, field
tile editors) and the panel icon resolve through it, falling back to today's
atlas path when `collection` is `None`.

## Consequences
- `TilesetDef` struct literals across the workspace need one extra field; the
  compiler lists them and each gets `collection: None` unless it is a test
  fixture for a collection.
- Collections cannot be used by layers, auto-rules, IntGrid icons, enum icons or
  tile animations. That is the requested restriction, and it is enforced by the
  selector filter rather than by the data model.
- No new dependency.

## Alternatives rejected
- **Separate `ImageCollectionDef` list with its own ID type** — a second tab
  kind, second command family, second reference resolution path in entities.
  Much larger for the same result.
- **Deriving the kind from `images.is_empty()`** — cannot represent a freshly
  created, still empty collection.
- **Decoding image sizes at render time** — `mv_core` must stay free of
  filesystem access.

## Addendum (implementation)
- Image commands need a typed failure for 'not a collection' / index out of range.
  Added CoreError::InvalidOperation(String) to mv_core instead of reusing
  DefNotFound, which is for missing IDs only.
