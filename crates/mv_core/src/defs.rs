//! Project-level definitions and templates.

pub use crate::auto_rules::{AutoLayerRuleGroup, IntGridValueGroupDef};
pub use crate::collision::{CollisionShape, CollisionShapeGeometry, TileCollisionDef};
pub use crate::entity::{
    EntityDef, EntityLimitBehavior, EntityLimitScope, EntityRenderMode, SmartTileSource,
    TileRenderMode, TilesetRect,
};
use crate::id::{AutoRuleGroupId, EntityDefId, EnumDefId, FieldDefId, LayerDefId, TilesetDefId};
use crate::layer::{LayerKind, TileRef};
pub use crate::marking::TileMarking;
use glam::{IVec2, UVec2, Vec2};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Definition of an external tileset asset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TilesetDef {
    /// Stable identifier of the tileset.
    pub id: TilesetDefId,
    /// Human-readable display name.
    pub name: String,
    /// Relative path to the image file from project root.
    pub path: String,
    /// Size of an individual tile in pixels.
    pub tile_size: UVec2,
    /// Spacing between adjacent tiles in pixels.
    pub spacing: u32,
    /// Padding around the tileset border in pixels.
    pub padding: u32,
    /// Tags assigned to this tileset definition.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Tile marking configuration (e.g. source enum).
    #[serde(default, skip_serializing_if = "TileMarking::is_empty")]
    pub marking: TileMarking,
    /// Custom string data associated per tile (e.g. JSON, XML, strings).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub custom_data: BTreeMap<u32, String>,
    /// Tile animation definitions keyed by anchor tile ID.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub animations: BTreeMap<u32, TileAnimationDef>,
    /// Tile collision definitions keyed by tile ID.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub collisions: BTreeMap<u32, TileCollisionDef>,
    /// `Some` marks an image-collection tileset; `None` is a classic atlas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection: Option<ImageCollectionDef>,
}

/// Payload marking a tileset as an image collection; `None` on [`TilesetDef`] means atlas.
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

fn default_frame_duration_ms() -> u32 {
    100
}

/// Playback mode for tile animations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AnimationPlayMode {
    #[default]
    Loop,
    PingPong,
    Once,
}

/// Definition of a tile animation tied to an anchor tile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileAnimationDef {
    /// ID of the anchor tile representing this animation in maps and the atlas.
    pub anchor_tile_id: u32,
    /// Ordered list of tile IDs representing consecutive animation frames.
    pub frames: Vec<u32>,
    /// Duration of each frame in milliseconds.
    #[serde(default = "default_frame_duration_ms")]
    pub frame_duration_ms: u32,
    /// Playback mode: Loop, PingPong, or Once.
    #[serde(default)]
    pub mode: AnimationPlayMode,
    /// Whether instances have randomized starting frame offsets.
    #[serde(default)]
    pub random_start: bool,
}

impl TileAnimationDef {
    /// Creates a new tile animation with the anchor tile as its initial frame.
    pub fn new(anchor_tile_id: u32) -> Self {
        Self {
            anchor_tile_id,
            frames: vec![anchor_tile_id],
            frame_duration_ms: 100,
            mode: AnimationPlayMode::Loop,
            random_start: false,
        }
    }

    /// Computes the active frame tile ID given elapsed milliseconds.
    pub fn active_frame(&self, elapsed_ms: u64) -> u32 {
        if self.frames.is_empty() {
            return self.anchor_tile_id;
        }
        if self.frames.len() == 1 {
            return self.frames.first().copied().unwrap_or(self.anchor_tile_id);
        }

        let dur = (self.frame_duration_ms.max(1)) as u64;
        let total_frames = self.frames.len();

        match self.mode {
            AnimationPlayMode::Loop => {
                let frame_idx = ((elapsed_ms / dur) % total_frames as u64) as usize;
                self.frames
                    .get(frame_idx)
                    .copied()
                    .unwrap_or(self.anchor_tile_id)
            }
            AnimationPlayMode::PingPong => {
                let cycle_len = (total_frames * 2).saturating_sub(2).max(1);
                let cycle_idx = ((elapsed_ms / dur) % cycle_len as u64) as usize;
                if cycle_idx < total_frames {
                    self.frames
                        .get(cycle_idx)
                        .copied()
                        .unwrap_or(self.anchor_tile_id)
                } else {
                    let back_idx = cycle_len - cycle_idx;
                    self.frames
                        .get(back_idx)
                        .copied()
                        .unwrap_or(self.anchor_tile_id)
                }
            }
            AnimationPlayMode::Once => {
                let frame_idx = ((elapsed_ms / dur) as usize).min(total_frames - 1);
                self.frames
                    .get(frame_idx)
                    .copied()
                    .unwrap_or(self.anchor_tile_id)
            }
        }
    }
}

impl Default for TilesetDef {
    fn default() -> Self {
        Self {
            id: TilesetDefId(0),
            name: String::new(),
            path: String::new(),
            tile_size: UVec2::new(16, 16),
            spacing: 0,
            padding: 0,
            tags: Vec::new(),
            marking: TileMarking::new(),
            custom_data: BTreeMap::new(),
            animations: BTreeMap::new(),
            collisions: BTreeMap::new(),
            collection: None,
        }
    }
}

impl TilesetDef {
    /// Constructs a new tileset definition with default tags and marking.
    pub fn new(
        id: TilesetDefId,
        name: impl Into<String>,
        path: impl Into<String>,
        tile_size: UVec2,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            path: path.into(),
            tile_size,
            spacing: 0,
            padding: 0,
            tags: Vec::new(),
            marking: TileMarking::new(),
            custom_data: BTreeMap::new(),
            animations: BTreeMap::new(),
            collisions: BTreeMap::new(),
            collection: None,
        }
    }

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
        self.collection
            .as_ref()
            .map(|c| c.images.as_slice())
            .unwrap_or(&[])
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

    /// Returns the animation definition for an anchor tile, if one exists.
    pub fn animation(&self, anchor: u32) -> Option<&TileAnimationDef> {
        self.animations.get(&anchor)
    }

    /// Returns a mutable reference to the animation definition for an anchor tile.
    pub fn animation_mut(&mut self, anchor: u32) -> Option<&mut TileAnimationDef> {
        self.animations.get_mut(&anchor)
    }

    /// Returns true if the tile ID is configured as an animation anchor.
    pub fn is_anchor(&self, tile_id: u32) -> bool {
        self.animations.contains_key(&tile_id)
    }

    /// Finds which anchor an animation frame belongs to, if any.
    pub fn anchor_for_frame(&self, frame_tile_id: u32) -> Option<u32> {
        for (anchor, anim) in &self.animations {
            if anim.frames.contains(&frame_tile_id) {
                return Some(*anchor);
            }
        }
        None
    }

    /// Returns the collision definition for a tile ID, if configured.
    pub fn collision(&self, tile_id: u32) -> Option<&TileCollisionDef> {
        self.collisions.get(&tile_id)
    }

    /// Returns a mutable reference to the collision definition for a tile ID.
    pub fn collision_mut(&mut self, tile_id: u32) -> Option<&mut TileCollisionDef> {
        self.collisions.get_mut(&tile_id)
    }

    /// Returns true if the given tile ID has collision shapes defined.
    pub fn has_collision(&self, tile_id: u32) -> bool {
        self.collisions.get(&tile_id).is_some_and(|c| !c.is_empty())
    }
}

/// An individual value option within an `EnumDef`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnumValueDef {
    /// Unique identifier key for this value (e.g. "North", "Desert").
    pub id: String,
    /// Display name.
    pub name: String,
    /// Associated UI/badge color in RGBA.
    pub color: [u8; 4],
    /// Optional tile icon representation.
    pub tile: Option<TileRef>,
}

/// Definition of a custom enumerated type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnumDef {
    /// Stable identifier of the enum.
    pub id: EnumDefId,
    /// Name of the enumeration (e.g. "Biome", "Direction").
    pub name: String,
    /// Optional tileset bound for value tile icons.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tileset_id: Option<TilesetDefId>,
    /// Tags assigned to this enum definition.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// Ordered list of possible enum values.
    pub values: Vec<EnumValueDef>,
}

impl EnumDef {
    /// Constructs a new empty enum definition.
    pub fn new(id: EnumDefId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            tileset_id: None,
            tags: Vec::new(),
            values: Vec::new(),
        }
    }

    /// Finds a value definition by its string ID.
    pub fn value(&self, id: &str) -> Option<&EnumValueDef> {
        self.values.iter().find(|v| v.id == id)
    }

    /// Finds a mutable reference to a value definition by its string ID.
    pub fn value_mut(&mut self, id: &str) -> Option<&mut EnumValueDef> {
        self.values.iter_mut().find(|v| v.id == id)
    }
}

fn default_true() -> bool {
    true
}

fn default_one_f32() -> f32 {
    1.0
}

fn is_false(v: &bool) -> bool {
    !*v
}

fn is_true(v: &bool) -> bool {
    *v
}

fn is_one_f32(v: &f32) -> bool {
    (*v - 1.0).abs() <= f32::EPSILON
}

fn is_zero_ivec2(v: &IVec2) -> bool {
    *v == IVec2::ZERO
}

fn is_zero_uvec2(v: &UVec2) -> bool {
    *v == UVec2::ZERO
}

fn is_zero_vec2(v: &Vec2) -> bool {
    *v == Vec2::ZERO
}

/// Definition of a value within an IntGrid layer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntGridValueDef {
    /// Integer value stored in the grid cells.
    pub value: i32,
    /// Human-readable label (e.g. "Solid", "Ladder").
    pub name: String,
    /// Color representation in the editor.
    pub color: [u8; 4],
    /// Optional parent `IntGridValueGroupDef::uid`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_uid: Option<u32>,
    /// Optional tileset icon representation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tile: Option<TilesetRect>,
}

impl Default for IntGridValueDef {
    fn default() -> Self {
        Self {
            value: 1,
            name: String::new(),
            color: [96, 165, 250, 255],
            group_uid: None,
            tile: None,
        }
    }
}

/// Definition of a layer template in the project (LDtk parity).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayerDef {
    /// Stable identifier of the layer definition.
    pub id: LayerDefId,
    /// Human-readable name (e.g. "Collisions", "Background").
    pub name: String,
    /// Type of layer.
    pub kind: LayerKind,
    /// Grid cell dimensions in pixels.
    pub grid_size: UVec2,
    /// Optional primary tileset reference (for Tiles, Auto, or IntGrid with auto-rules).
    pub tileset_id: Option<TilesetDefId>,
    /// Additional tileset references for multi-tileset layers (Tiles, Auto, or IntGrid).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tileset_ids: Vec<TilesetDefId>,
    /// Optional separate tileset used to render `Values interface icons` in IntGrid settings & rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub int_grid_icons_tileset_id: Option<TilesetDefId>,
    /// Additional tilesets available when picking IntGrid `Values interface icons` (multi-tileset).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub int_grid_icons_tileset_ids: Vec<TilesetDefId>,
    /// Configured integer values if this is an IntGrid layer.
    pub int_grid_values: Vec<IntGridValueDef>,
    /// Category tags for per-World layer filtering (`World::layer_matches`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// UI grouping tags for wrapping layers into collapsible groups in the Layers panel.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ui_tags: Vec<String>,
    /// Optional designer documentation note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    /// Optional custom UI accent color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_color: Option<[u8; 4]>,
    /// Active layer display opacity (`0.0..=1.0`).
    #[serde(default = "default_one_f32", skip_serializing_if = "is_one_f32")]
    pub display_opacity: f32,
    /// Opacity when layer is inactive (`0.0..=1.0`).
    #[serde(default = "default_one_f32", skip_serializing_if = "is_one_f32")]
    pub inactive_opacity: f32,
    /// Global pixel offset applied when rendering this layer.
    #[serde(default, skip_serializing_if = "is_zero_ivec2")]
    pub px_offset: IVec2,
    /// Parallax scroll factors (`-1.0..=1.0`).
    #[serde(default, skip_serializing_if = "is_zero_vec2")]
    pub parallax_factor: Vec2,
    /// Whether layer scales proportionally with parallax factor.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub parallax_scaling: bool,
    /// Secondary visual guide grid dimensions (`0,0` disables).
    #[serde(default, skip_serializing_if = "is_zero_uvec2")]
    pub guide_grid_size: UVec2,
    /// Hides layer in level editor layer list.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hide_in_list: bool,
    /// Allows selecting elements when this layer is not the active layer.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub can_select_when_inactive: bool,
    /// Hides entity field overlays when this layer is inactive.
    #[serde(default, skip_serializing_if = "is_false")]
    pub hide_fields_when_inactive: bool,
    /// Renders this layer in the World overview map.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub render_in_world_view: bool,
    /// Marks layer for asynchronous rendering in exported editors/runtimes.
    #[serde(default, skip_serializing_if = "is_false")]
    pub async_render: bool,
    /// Normalized tile pivot point for `LayerKind::Tiles` (`0.0..=1.0` per axis).
    #[serde(default, skip_serializing_if = "is_zero_vec2")]
    pub tile_pivot: Vec2,
    /// IntGrid value groups for categorizing values and rule matching.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub int_grid_value_groups: Vec<IntGridValueGroupDef>,
    /// Source IntGrid layer ID for pure `LayerKind::Auto` layers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_source_layer_def_id: Option<LayerDefId>,
    /// Optional layer ID whose non-empty cells cull generated auto-tiles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_tiles_killed_by_other_layer_id: Option<LayerDefId>,
    /// Optional level Enum field ID used for biome-conditional rule groups (LDtk compat).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub biome_field_id: Option<FieldDefId>,
    /// Direct project Enum definition ID used for biome-conditional rule groups.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub biome_enum_id: Option<EnumDefId>,
    /// Ordered Auto-Layer rule groups (used when `uses_auto_rules()` is true).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub auto_rule_groups: Vec<AutoLayerRuleGroup>,
    /// Per-layer exclude tile definitions referenced by rule `exclude_pattern` matrices.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude_tiles: Vec<crate::auto_rules::ExcludeTileDef>,
    /// Required entity tags whitelist (for `LayerKind::Entities`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_tags: Vec<String>,
    /// Excluded entity tags blacklist (for `LayerKind::Entities`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excluded_tags: Vec<String>,
}

impl Default for LayerDef {
    fn default() -> Self {
        Self {
            id: LayerDefId(0),
            name: String::new(),
            kind: LayerKind::Tiles,
            grid_size: UVec2::new(16, 16),
            tileset_id: None,
            tileset_ids: Vec::new(),
            int_grid_icons_tileset_id: None,
            int_grid_icons_tileset_ids: Vec::new(),
            int_grid_values: Vec::new(),
            tags: Vec::new(),
            ui_tags: Vec::new(),
            doc: None,
            ui_color: None,
            display_opacity: 1.0,
            inactive_opacity: 1.0,
            px_offset: IVec2::ZERO,
            parallax_factor: Vec2::ZERO,
            parallax_scaling: true,
            guide_grid_size: UVec2::ZERO,
            hide_in_list: false,
            can_select_when_inactive: true,
            hide_fields_when_inactive: false,
            render_in_world_view: true,
            async_render: false,
            tile_pivot: Vec2::ZERO,
            int_grid_value_groups: Vec::new(),
            auto_source_layer_def_id: None,
            auto_tiles_killed_by_other_layer_id: None,
            biome_field_id: None,
            biome_enum_id: None,
            auto_rule_groups: Vec::new(),
            exclude_tiles: Vec::new(),
            required_tags: Vec::new(),
            excluded_tags: Vec::new(),
        }
    }
}

impl LayerDef {
    /// Creates a new layer definition with LDtk-compatible defaults.
    pub fn new(id: LayerDefId, name: impl Into<String>, kind: LayerKind) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            ..Self::default()
        }
    }

    /// Returns `true` if this layer uses Auto-Layer rules (`LayerKind::Auto` or `IntGrid` with a bound tileset).
    pub fn uses_auto_rules(&self) -> bool {
        matches!(self.kind, LayerKind::Auto)
            || (matches!(self.kind, LayerKind::IntGrid) && self.has_any_tileset())
    }

    /// Returns `true` if this layer has at least one auto-rule group and at least one bound tileset.
    pub fn layer_has_auto_rules(&self) -> bool {
        !self.auto_rule_groups.is_empty() && self.has_any_tileset()
    }

    /// Returns all unique tileset IDs bound to this layer (`tileset_id` first, then `tileset_ids`).
    pub fn effective_tileset_ids(&self) -> Vec<TilesetDefId> {
        let mut out = Vec::new();
        if let Some(id) = self.tileset_id {
            out.push(id);
        }
        for &id in &self.tileset_ids {
            if !out.contains(&id) {
                out.push(id);
            }
        }
        out
    }

    /// Returns `true` if at least one tileset is bound to this layer.
    pub fn has_any_tileset(&self) -> bool {
        self.tileset_id.is_some() || !self.tileset_ids.is_empty()
    }

    /// Returns the primary tileset ID (`tileset_id` or first entry in `tileset_ids`).
    pub fn primary_tileset_id(&self) -> Option<TilesetDefId> {
        self.tileset_id
            .or_else(|| self.tileset_ids.first().copied())
    }

    /// Adds a tileset to this layer if not already bound.
    pub fn add_tileset(&mut self, id: TilesetDefId) {
        if self.tileset_id.is_none() {
            self.tileset_id = Some(id);
        } else if self.tileset_id != Some(id) && !self.tileset_ids.contains(&id) {
            self.tileset_ids.push(id);
        }
    }

    /// Removes a tileset from this layer, promoting the next tileset to primary if needed.
    pub fn remove_tileset(&mut self, id: TilesetDefId) {
        if self.tileset_id == Some(id) {
            self.tileset_id = if self.tileset_ids.is_empty() {
                None
            } else {
                Some(self.tileset_ids.remove(0))
            };
        } else {
            self.tileset_ids.retain(|&x| x != id);
        }
    }

    /// Returns all unique tileset IDs available for IntGrid `Values interface icons`.
    ///
    /// Explicit icon tilesets come first (`int_grid_icons_tileset_id` then
    /// `int_grid_icons_tileset_ids`). When none are configured, the layer's own
    /// bound tilesets are used so existing projects keep working.
    pub fn effective_int_grid_icons_tileset_ids(&self) -> Vec<TilesetDefId> {
        let mut out = Vec::new();
        if let Some(id) = self.int_grid_icons_tileset_id {
            out.push(id);
        }
        for &id in &self.int_grid_icons_tileset_ids {
            if !out.contains(&id) {
                out.push(id);
            }
        }
        if out.is_empty() {
            out = self.effective_tileset_ids();
        }
        out
    }

    /// Returns `true` if at least one tileset is available for IntGrid interface icons.
    pub fn has_int_grid_icons_tileset(&self) -> bool {
        !self.effective_int_grid_icons_tileset_ids().is_empty()
    }

    /// Adds a tileset to the IntGrid interface icons set if not already present.
    pub fn add_int_grid_icons_tileset(&mut self, id: TilesetDefId) {
        if self.int_grid_icons_tileset_id.is_none() {
            self.int_grid_icons_tileset_id = Some(id);
        } else if self.int_grid_icons_tileset_id != Some(id)
            && !self.int_grid_icons_tileset_ids.contains(&id)
        {
            self.int_grid_icons_tileset_ids.push(id);
        }
    }

    /// Removes a tileset from the IntGrid interface icons set, promoting the next one if needed.
    pub fn remove_int_grid_icons_tileset(&mut self, id: TilesetDefId) {
        if self.int_grid_icons_tileset_id == Some(id) {
            self.int_grid_icons_tileset_id = if self.int_grid_icons_tileset_ids.is_empty() {
                None
            } else {
                Some(self.int_grid_icons_tileset_ids.remove(0))
            };
        } else {
            self.int_grid_icons_tileset_ids.retain(|&x| x != id);
        }
    }

    /// Returns the effective tileset ID for IntGrid value interface icons (`int_grid_icons_tileset_id` or fallback primary `tileset_id`).
    pub fn effective_int_grid_icons_tileset(&self) -> Option<TilesetDefId> {
        self.effective_int_grid_icons_tileset_ids().first().copied()
    }

    /// Finds an auto-rule group by ID.
    pub fn rule_group(&self, id: AutoRuleGroupId) -> Option<&AutoLayerRuleGroup> {
        self.auto_rule_groups.iter().find(|g| g.id == id)
    }

    /// Finds a mutable auto-rule group by ID.
    pub fn rule_group_mut(&mut self, id: AutoRuleGroupId) -> Option<&mut AutoLayerRuleGroup> {
        self.auto_rule_groups.iter_mut().find(|g| g.id == id)
    }
}

/// Aggregation of all project definitions and templates.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Definitions {
    /// Tileset definitions.
    pub tilesets: Vec<TilesetDef>,
    /// Enum definitions.
    pub enums: Vec<EnumDef>,
    /// Entity definitions.
    pub entities: Vec<EntityDef>,
    /// Layer definitions.
    pub layers: Vec<LayerDef>,
    /// Level-level custom field definitions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub level_fields: Vec<crate::fields::FieldDef>,
}

impl Definitions {
    /// Creates an empty collection of definitions.
    pub const fn new() -> Self {
        Self {
            tilesets: Vec::new(),
            enums: Vec::new(),
            entities: Vec::new(),
            layers: Vec::new(),
            level_fields: Vec::new(),
        }
    }

    /// Looks up a tileset definition by ID.
    pub fn tileset(&self, id: TilesetDefId) -> Option<&TilesetDef> {
        self.tilesets.iter().find(|t| t.id == id)
    }

    /// Tilesets usable by layers, rules and icon pickers (collections excluded).
    pub fn atlas_tilesets(&self) -> impl Iterator<Item = &TilesetDef> {
        self.tilesets.iter().filter(|ts| !ts.is_collection())
    }

    /// Looks up a mutable tileset definition by ID.
    pub fn tileset_mut(&mut self, id: TilesetDefId) -> Option<&mut TilesetDef> {
        self.tilesets.iter_mut().find(|t| t.id == id)
    }

    /// Snapshots tile markings for all tilesets using the specified enum as their source.
    pub fn marking_snapshots(&self, enum_id: EnumDefId) -> Vec<(TilesetDefId, TileMarking)> {
        self.tilesets
            .iter()
            .filter(|t| t.marking.source_enum == Some(enum_id))
            .map(|t| (t.id, t.marking.clone()))
            .collect()
    }

    /// Restores tile markings on tilesets matching the snapshots.
    pub fn restore_markings(&mut self, snapshots: &[(TilesetDefId, TileMarking)]) {
        for (id, marking) in snapshots {
            if let Some(t) = self.tileset_mut(*id) {
                t.marking = marking.clone();
            }
        }
    }

    /// Looks up an enum definition by ID.
    pub fn enum_def(&self, id: EnumDefId) -> Option<&EnumDef> {
        self.enums.iter().find(|e| e.id == id)
    }

    /// Looks up a mutable enum definition by ID.
    pub fn enum_def_mut(&mut self, id: EnumDefId) -> Option<&mut EnumDef> {
        self.enums.iter_mut().find(|e| e.id == id)
    }

    /// Looks up an entity definition by ID.
    pub fn entity(&self, id: EntityDefId) -> Option<&EntityDef> {
        self.entities.iter().find(|e| e.id == id)
    }

    /// Looks up a mutable entity definition by ID.
    pub fn entity_mut(&mut self, id: EntityDefId) -> Option<&mut EntityDef> {
        self.entities.iter_mut().find(|e| e.id == id)
    }

    /// Looks up a layer definition by ID.
    pub fn layer(&self, id: LayerDefId) -> Option<&LayerDef> {
        self.layers.iter().find(|l| l.id == id)
    }

    /// Looks up a mutable layer definition by ID.
    pub fn layer_mut(&mut self, id: LayerDefId) -> Option<&mut LayerDef> {
        self.layers.iter_mut().find(|l| l.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tile_animation_loop() {
        let mut anim = TileAnimationDef::new(10);
        anim.frames = vec![10, 11, 12];
        anim.frame_duration_ms = 100;
        anim.mode = AnimationPlayMode::Loop;

        assert_eq!(anim.active_frame(0), 10);
        assert_eq!(anim.active_frame(50), 10);
        assert_eq!(anim.active_frame(100), 11);
        assert_eq!(anim.active_frame(199), 11);
        assert_eq!(anim.active_frame(200), 12);
        assert_eq!(anim.active_frame(300), 10);
        assert_eq!(anim.active_frame(450), 11);
    }

    #[test]
    fn test_tile_animation_ping_pong() {
        let mut anim = TileAnimationDef::new(10);
        anim.frames = vec![10, 11, 12];
        anim.frame_duration_ms = 100;
        anim.mode = AnimationPlayMode::PingPong;

        // Cycle order: 10 -> 11 -> 12 -> 11 -> 10 -> ...
        assert_eq!(anim.active_frame(0), 10);
        assert_eq!(anim.active_frame(100), 11);
        assert_eq!(anim.active_frame(200), 12);
        assert_eq!(anim.active_frame(300), 11);
        assert_eq!(anim.active_frame(400), 10);
        assert_eq!(anim.active_frame(500), 11);
    }

    #[test]
    fn test_tile_animation_once() {
        let mut anim = TileAnimationDef::new(10);
        anim.frames = vec![10, 11, 12];
        anim.frame_duration_ms = 100;
        anim.mode = AnimationPlayMode::Once;

        assert_eq!(anim.active_frame(0), 10);
        assert_eq!(anim.active_frame(100), 11);
        assert_eq!(anim.active_frame(200), 12);
        assert_eq!(anim.active_frame(9999), 12);
    }

    #[test]
    fn test_tileset_animation_lookup() {
        let mut ts = TilesetDef::default();
        let mut anim = TileAnimationDef::new(5);
        anim.frames = vec![5, 6, 7];
        ts.animations.insert(5, anim);

        assert!(ts.is_anchor(5));
        assert!(!ts.is_anchor(6));
        assert_eq!(ts.anchor_for_frame(5), Some(5));
        assert_eq!(ts.anchor_for_frame(6), Some(5));
        assert_eq!(ts.anchor_for_frame(7), Some(5));
        assert_eq!(ts.anchor_for_frame(8), None);
    }

    #[test]
    fn test_layer_def_biome_enum_id_default_and_assign() {
        let mut layer = LayerDef::new(LayerDefId(1), "Walls", LayerKind::IntGrid);
        assert_eq!(layer.biome_enum_id, None);
        layer.biome_enum_id = Some(EnumDefId(42));
        assert_eq!(layer.biome_enum_id, Some(EnumDefId(42)));
    }

    #[test]
    fn test_layer_has_auto_rules() {
        let mut layer = LayerDef::new(LayerDefId(1), "Props", LayerKind::Auto);
        assert!(!layer.layer_has_auto_rules());

        layer
            .auto_rule_groups
            .push(AutoLayerRuleGroup::new(AutoRuleGroupId(1), "Default"));
        assert!(!layer.layer_has_auto_rules());

        layer.tileset_id = Some(TilesetDefId(7));
        assert!(layer.layer_has_auto_rules());

        layer.auto_rule_groups.clear();
        assert!(!layer.layer_has_auto_rules());
    }

    #[test]
    fn test_int_grid_icons_tilesets_follow_layer_when_unset() {
        let mut layer = LayerDef::new(LayerDefId(1), "Collisions", LayerKind::IntGrid);
        layer.tileset_id = Some(TilesetDefId(3));
        layer.tileset_ids = vec![TilesetDefId(4)];

        assert_eq!(
            layer.effective_int_grid_icons_tileset_ids(),
            vec![TilesetDefId(3), TilesetDefId(4)]
        );
        assert!(layer.has_int_grid_icons_tileset());
        assert_eq!(
            layer.effective_int_grid_icons_tileset(),
            Some(TilesetDefId(3))
        );
    }

    #[test]
    fn test_int_grid_icons_tilesets_add_remove_and_promote() {
        let mut layer = LayerDef::new(LayerDefId(1), "Collisions", LayerKind::IntGrid);
        layer.tileset_id = Some(TilesetDefId(9));

        layer.add_int_grid_icons_tileset(TilesetDefId(1));
        layer.add_int_grid_icons_tileset(TilesetDefId(2));
        layer.add_int_grid_icons_tileset(TilesetDefId(1));
        assert_eq!(
            layer.effective_int_grid_icons_tileset_ids(),
            vec![TilesetDefId(1), TilesetDefId(2)]
        );
        assert_eq!(layer.int_grid_icons_tileset_id, Some(TilesetDefId(1)));

        layer.remove_int_grid_icons_tileset(TilesetDefId(1));
        assert_eq!(layer.int_grid_icons_tileset_id, Some(TilesetDefId(2)));
        assert!(layer.int_grid_icons_tileset_ids.is_empty());

        layer.remove_int_grid_icons_tileset(TilesetDefId(2));
        assert_eq!(layer.int_grid_icons_tileset_id, None);
        // With no explicit icons, the layer fallback takes over again.
        assert_eq!(
            layer.effective_int_grid_icons_tileset_ids(),
            vec![TilesetDefId(9)]
        );
    }

    #[test]
    fn test_int_grid_icons_tilesets_serialize_backwards_compatible() -> Result<(), ron::Error> {
        let mut layer = LayerDef::new(LayerDefId(1), "Collisions", LayerKind::IntGrid);
        layer.tileset_id = Some(TilesetDefId(9));
        let text = ron::ser::to_string(&layer)?;
        assert!(!text.contains("int_grid_icons_tileset_ids"));

        let parsed: LayerDef = ron::from_str(&text)?;
        assert!(parsed.int_grid_icons_tileset_ids.is_empty());
        Ok(())
    }
}
