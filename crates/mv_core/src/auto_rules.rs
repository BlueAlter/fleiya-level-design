//! LDtk-compatible Auto-Layer Rule data structures and pattern helpers.

use crate::entity::TilesetRect;
use crate::id::{AutoRuleGroupId, AutoRuleId, TilesetDefId};
use serde::{Deserialize, Serialize};

/// Sentinel pattern value matching any non-zero IntGrid value (`-ANY_NON_ZERO_PATTERN` requires empty `0`).
pub const ANY_NON_ZERO_PATTERN: i32 = 1_000_000;

/// Base offset used to encode `IntGridValueGroupDef` references inside `AutoLayerRuleDef::pattern`.
///
/// Positive `GROUP_PATTERN_BASE + group_uid` requires any value belonging to `group_uid`.
/// Negative `-(GROUP_PATTERN_BASE + group_uid)` forbids any value belonging to `group_uid`.
pub const GROUP_PATTERN_BASE: i32 = 1_000_000;

fn default_true() -> bool {
    true
}

fn default_one_u32() -> u32 {
    1
}

fn default_one_f32() -> f32 {
    1.0
}

fn default_half_f32() -> f32 {
    0.5
}

fn default_rule_size() -> u8 {
    3
}

fn default_perlin_scale() -> f32 {
    0.2
}

fn default_perlin_octaves() -> u32 {
    2
}

fn is_false(v: &bool) -> bool {
    !*v
}

fn is_true(v: &bool) -> bool {
    *v
}

fn is_zero_i32(v: &i32) -> bool {
    *v == 0
}

fn is_one_u32(v: &u32) -> bool {
    *v == 1
}

fn is_one_f32(v: &f32) -> bool {
    (*v - 1.0).abs() <= f32::EPSILON
}

fn is_half_f32(v: &f32) -> bool {
    (*v - 0.5).abs() <= f32::EPSILON
}

/// Logical group of IntGrid values (`IntGridValueGroupDef` in LDtk).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntGridValueGroupDef {
    /// Positive unique group ID (`>= 1`).
    pub uid: u32,
    /// Human-readable group identifier (e.g. "Walls", "Terrain").
    pub name: String,
    /// Optional RGBA badge color for UI display.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 4]>,
}

impl IntGridValueGroupDef {
    /// Creates a new IntGrid value group definition.
    pub fn new(uid: u32, name: impl Into<String>) -> Self {
        Self {
            uid,
            name: name.into(),
            color: None,
        }
    }
}

/// How an auto-rule interprets its candidate output tile entries (`TileMode` in LDtk).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum AutoRuleTileMode {
    /// Each entry represents a single tile ID picked randomly.
    #[default]
    Single,
    /// Each entry represents a rectangular multi-tile stamp (`w x h`).
    Stamp,
}

/// Checkerboard matching constraint (`CheckerMode` in LDtk).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum AutoRuleCheckerMode {
    /// No checkerboard filtering.
    #[default]
    None,
    /// Alternating checkerboard along horizontal rows.
    Horizontal,
    /// Alternating checkerboard along vertical columns.
    Vertical,
}

/// How a rule group's `required_biome_values` are evaluated (`biomeRequirementMode` in LDtk).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum BiomeRequirementMode {
    /// Rule group runs only if the level matches at least one listed biome value (when non-empty).
    #[default]
    Require,
    /// Rule group is skipped if the level matches any listed biome value.
    Exclude,
}

/// One candidate output tile or rectangular stamp inside `AutoLayerRuleDef::tile_rects`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AutoTileRect {
    /// Row-major tile IDs (`w * h` elements; 1 element in `Single` mode).
    pub tiles: Vec<u32>,
    /// Stamp width in tiles (`1` in `Single` mode).
    #[serde(default = "default_one_u32", skip_serializing_if = "is_one_u32")]
    pub w: u32,
    /// Stamp height in tiles (`1` in `Single` mode).
    #[serde(default = "default_one_u32", skip_serializing_if = "is_one_u32")]
    pub h: u32,
    /// Optional source tileset for multi-tileset auto-layers (`None` = layer's primary tileset).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tileset_id: Option<crate::id::TilesetDefId>,
}

impl AutoTileRect {
    /// Creates a single-tile candidate.
    pub fn single(tile_id: u32) -> Self {
        Self {
            tiles: vec![tile_id],
            w: 1,
            h: 1,
            tileset_id: None,
        }
    }

    /// Creates a single-tile candidate from a specific tileset.
    pub fn single_in_tileset(tile_id: u32, tileset_id: crate::id::TilesetDefId) -> Self {
        Self {
            tiles: vec![tile_id],
            w: 1,
            h: 1,
            tileset_id: Some(tileset_id),
        }
    }

    /// Creates a rectangular stamp candidate.
    pub fn stamp(tiles: Vec<u32>, w: u32, h: u32) -> Self {
        Self {
            tiles,
            w: w.max(1),
            h: h.max(1),
            tileset_id: None,
        }
    }

    /// Creates a rectangular stamp candidate from a specific tileset.
    pub fn stamp_in_tileset(
        tiles: Vec<u32>,
        w: u32,
        h: u32,
        tileset_id: crate::id::TilesetDefId,
    ) -> Self {
        Self {
            tiles,
            w: w.max(1),
            h: h.max(1),
            tileset_id: Some(tileset_id),
        }
    }

    /// Returns the tile ID at `(lx, ly)` inside the stamp.
    pub fn tile_at(&self, lx: u32, ly: u32) -> Option<u32> {
        if lx >= self.w || ly >= self.h {
            return None;
        }
        let idx = (ly as usize)
            .checked_mul(self.w as usize)?
            .checked_add(lx as usize)?;
        self.tiles.get(idx).copied()
    }
}

/// Per-layer definition of an excluded tile set for Auto-Layer rule patterns.
///
/// A cell carrying `uid` in [`AutoLayerRuleDef::exclude_pattern`] fails to match
/// when an **earlier** rule (higher group or rule order) already placed any tile
/// matching one of `tiles` at that cell. Flip flags are ignored when matching.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExcludeTileDef {
    /// Unique identifier within the owning [`crate::defs::LayerDef`] (`>= 1`).
    pub uid: u32,
    /// Display name (default `"Exclude {uid}"`).
    pub name: String,
    /// Optional marker color (`⊘`) in the pattern editor; falls back to theme accent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 4]>,
    /// Tiles that block matching when already placed at the pattern cell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tiles: Vec<crate::layer::TileRef>,
}

impl ExcludeTileDef {
    /// Creates a new empty exclude definition with a default name.
    pub fn new(uid: u32, name: impl Into<String>) -> Self {
        Self {
            uid,
            name: name.into(),
            color: None,
            tiles: Vec::new(),
        }
    }
}

/// Definition of a single LDtk-compatible Auto-Layer rule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutoLayerRuleDef {
    /// Stable rule identifier.
    pub id: AutoRuleId,
    /// Whether this rule is evaluated.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub active: bool,
    /// Odd pattern matrix dimension (`1`, `3`, `5`, or `7`).
    #[serde(default = "default_rule_size")]
    pub size: u8,
    /// Row-major `size * size` pattern conditions (`0` = ignore, `>0` = require, `<0` = forbid).
    #[serde(default)]
    pub pattern: Vec<i32>,
    /// Row-major `size * size` exclude tile UIDs (`0` = none, otherwise [`ExcludeTileDef::uid`]).
    /// Empty means no exclude condition on any cell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exclude_pattern: Vec<u32>,
    /// Candidate output tiles or stamps chosen randomly on match.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tile_rects: Vec<AutoTileRect>,
    /// Single tile vs multi-tile stamp mode.
    #[serde(default)]
    pub tile_mode: AutoRuleTileMode,
    /// Stamp horizontal pivot (`0.0..=1.0`).
    #[serde(default = "default_half_f32", skip_serializing_if = "is_half_f32")]
    pub pivot_x: f32,
    /// Stamp vertical pivot (`0.0..=1.0`).
    #[serde(default = "default_half_f32", skip_serializing_if = "is_half_f32")]
    pub pivot_y: f32,
    /// Output tile opacity (`0.0..=1.0`).
    #[serde(default = "default_one_f32", skip_serializing_if = "is_one_f32")]
    pub alpha: f32,
    /// Deterministic probability (`0.0..=1.0`) for applying the rule when matched.
    #[serde(default = "default_one_f32", skip_serializing_if = "is_one_f32")]
    pub chance: f32,
    /// When `true`, stops evaluating subsequent rules for the matched cell.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub break_on_match: bool,
    /// When `true`, prevents lower rules (rendered behind this rule) from placing
    /// tiles at every cell covered by this rule's output (including `Stamp` footprints).
    #[serde(default, skip_serializing_if = "is_false")]
    pub erase_rules_below: bool,
    /// Allow matching horizontally mirrored pattern variants.
    #[serde(default, skip_serializing_if = "is_false")]
    pub flip_x: bool,
    /// Allow matching vertically mirrored pattern variants.
    #[serde(default, skip_serializing_if = "is_false")]
    pub flip_y: bool,
    /// Horizontal cell evaluation stride (`>= 1`).
    #[serde(default = "default_one_u32", skip_serializing_if = "is_one_u32")]
    pub x_modulo: u32,
    /// Vertical cell evaluation stride (`>= 1`).
    #[serde(default = "default_one_u32", skip_serializing_if = "is_one_u32")]
    pub y_modulo: u32,
    /// Horizontal modulo phase offset.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub x_offset: i32,
    /// Vertical modulo phase offset.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub y_offset: i32,
    /// Checkerboard filtering mode.
    #[serde(default)]
    pub checker: AutoRuleCheckerMode,
    /// Assumed IntGrid value when pattern cells sample outside level boundaries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub out_of_bounds_value: Option<i32>,
    /// Enable Perlin noise spatial filtering.
    #[serde(default, skip_serializing_if = "is_false")]
    pub perlin_active: bool,
    /// Perlin noise seed.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub perlin_seed: i32,
    /// Perlin noise spatial frequency scale.
    #[serde(default = "default_perlin_scale")]
    pub perlin_scale: f32,
    /// Perlin noise octave count (`>= 1`).
    #[serde(default = "default_perlin_octaves")]
    pub perlin_octaves: u32,
    /// Fixed horizontal pixel offset applied to output tiles.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub tile_x_offset: i32,
    /// Fixed vertical pixel offset applied to output tiles.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub tile_y_offset: i32,
    /// Minimum random horizontal pixel offset.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub tile_random_x_min: i32,
    /// Maximum random horizontal pixel offset.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub tile_random_x_max: i32,
    /// Minimum random vertical pixel offset.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub tile_random_y_min: i32,
    /// Maximum random vertical pixel offset.
    #[serde(default, skip_serializing_if = "is_zero_i32")]
    pub tile_random_y_max: i32,
}

impl Default for AutoLayerRuleDef {
    fn default() -> Self {
        Self {
            id: AutoRuleId(0),
            active: true,
            size: 3,
            pattern: vec![0; 9],
            exclude_pattern: Vec::new(),
            tile_rects: Vec::new(),
            tile_mode: AutoRuleTileMode::Single,
            pivot_x: 0.5,
            pivot_y: 0.5,
            alpha: 1.0,
            chance: 1.0,
            break_on_match: true,
            erase_rules_below: false,
            flip_x: false,
            flip_y: false,
            x_modulo: 1,
            y_modulo: 1,
            x_offset: 0,
            y_offset: 0,
            checker: AutoRuleCheckerMode::None,
            out_of_bounds_value: None,
            perlin_active: false,
            perlin_seed: 0,
            perlin_scale: 0.2,
            perlin_octaves: 2,
            tile_x_offset: 0,
            tile_y_offset: 0,
            tile_random_x_min: 0,
            tile_random_x_max: 0,
            tile_random_y_min: 0,
            tile_random_y_max: 0,
        }
    }
}

impl AutoLayerRuleDef {
    /// Creates a new `3x3` active rule with the given ID.
    pub fn new(id: AutoRuleId) -> Self {
        Self {
            id,
            ..Self::default()
        }
    }

    /// Normalizes `size` to supported odd values (`1`, `3`, `5`, `7`).
    pub const fn normalized_size(size: u8) -> u8 {
        match size {
            0..=1 => 1,
            2..=3 => 3,
            4..=5 => 5,
            _ => 7,
        }
    }

    /// Reads the pattern condition at `(px, py)` in `0..self.size`.
    pub fn pattern_at(&self, px: u8, py: u8) -> i32 {
        let sz = Self::normalized_size(self.size) as usize;
        if (px as usize) >= sz || (py as usize) >= sz {
            return 0;
        }
        let idx = (py as usize) * sz + (px as usize);
        self.pattern.get(idx).copied().unwrap_or(0)
    }

    /// Sets the pattern condition at `(px, py)` in `0..self.size`, ensuring buffer length matches.
    pub fn set_pattern_at(&mut self, px: u8, py: u8, value: i32) {
        let sz = Self::normalized_size(self.size);
        self.size = sz;
        let expected = (sz as usize) * (sz as usize);
        if self.pattern.len() != expected {
            self.pattern.resize(expected, 0);
        }
        if px < sz && py < sz {
            let idx = (py as usize) * (sz as usize) + (px as usize);
            if let Some(cell) = self.pattern.get_mut(idx) {
                *cell = value;
            }
        }
    }

    /// Reads the exclude tile UID at `(px, py)` in `0..self.size` (`0` = none).
    pub fn exclude_at(&self, px: u8, py: u8) -> u32 {
        if self.exclude_pattern.is_empty() {
            return 0;
        }
        let sz = Self::normalized_size(self.size) as usize;
        if (px as usize) >= sz || (py as usize) >= sz {
            return 0;
        }
        let idx = (py as usize) * sz + (px as usize);
        self.exclude_pattern.get(idx).copied().unwrap_or(0)
    }

    /// Sets the exclude tile UID at `(px, py)` in `0..self.size` (`0` clears it).
    /// Lazily allocates `exclude_pattern` when setting a non-zero UID and collapses
    /// it back to empty when every cell is `0`.
    pub fn set_exclude_at(&mut self, px: u8, py: u8, uid: u32) {
        let sz = Self::normalized_size(self.size);
        self.size = sz;
        if uid == 0 && self.exclude_pattern.is_empty() {
            return;
        }
        let expected = (sz as usize) * (sz as usize);
        if self.exclude_pattern.len() != expected {
            self.exclude_pattern.resize(expected, 0);
        }
        if px < sz && py < sz {
            let idx = (py as usize) * (sz as usize) + (px as usize);
            if let Some(cell) = self.exclude_pattern.get_mut(idx) {
                *cell = uid;
            }
        }
        if self.exclude_pattern.iter().all(|&v| v == 0) {
            self.exclude_pattern.clear();
        }
    }

    /// Resizes the pattern matrix (`1`, `3`, `5`, or `7`) while preserving center alignment.
    pub fn resize_pattern(&mut self, target_size: u8) {
        let old_sz = Self::normalized_size(self.size) as i32;
        let new_sz = Self::normalized_size(target_size) as i32;
        let expected = (new_sz as usize) * (new_sz as usize);
        let exclude_ok = self.exclude_pattern.is_empty() || self.exclude_pattern.len() == expected;
        if old_sz == new_sz && self.pattern.len() == expected && exclude_ok {
            self.size = new_sz as u8;
            return;
        }

        let old_half = old_sz / 2;
        let new_half = new_sz / 2;
        let mut next = vec![0i32; expected];
        let mut next_excl = if self.exclude_pattern.is_empty() {
            Vec::new()
        } else {
            vec![0u32; expected]
        };

        for ny in 0..new_sz {
            for nx in 0..new_sz {
                let ox = nx - new_half + old_half;
                let oy = ny - new_half + old_half;
                if ox >= 0 && oy >= 0 && ox < old_sz && oy < old_sz {
                    let val = self.pattern_at(ox as u8, oy as u8);
                    let n_idx = (ny as usize) * (new_sz as usize) + (nx as usize);
                    if let Some(slot) = next.get_mut(n_idx) {
                        *slot = val;
                    }
                    if !next_excl.is_empty() {
                        let ex = self.exclude_at(ox as u8, oy as u8);
                        if let Some(eslot) = next_excl.get_mut(n_idx) {
                            *eslot = ex;
                        }
                    }
                }
            }
        }

        if next_excl.iter().all(|&v| v == 0) {
            next_excl.clear();
        }
        self.size = new_sz as u8;
        self.pattern = next;
        self.exclude_pattern = next_excl;
    }
}

/// Persisted specification used by the Rules Assistant so wizard-generated groups can be reopened and edited.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutoRuleWizardSettings {
    /// Main IntGrid value targeted by the generated rules.
    pub int_grid_value: i32,
    /// Optional outer IntGrid value (`None` = any other / empty).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outer_int_grid_value: Option<i32>,
    /// Preset key (`"assistant_slots"`, `"simple_fill"`, `"platform_horizontal"`, `"solid_borders_3x3"`).
    pub preset: String,
    /// Mapped tile IDs per assistant slot index.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub slot_tiles: std::collections::BTreeMap<usize, u32>,
    /// Sample tile IDs for non-slot presets.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sample_tiles: Vec<u32>,
    /// Whether generated rules allow stacking (`!break_on_match`).
    #[serde(default)]
    pub allow_stack: bool,
    /// Optional tileset bound when the rules were generated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tileset_id: Option<TilesetDefId>,
    /// Optional exclude tile UID applied to the center cell of each generated rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exclude_uid: Option<u32>,
}

/// Logical collapsible folder/group of auto-layer rules (`AutoLayerRuleGroup` in LDtk).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutoLayerRuleGroup {
    /// Stable group identifier.
    pub id: AutoRuleGroupId,
    /// Display name of the group.
    pub name: String,
    /// Optional RGBA group accent color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<[u8; 4]>,
    /// Optional tileset icon rect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<TilesetRect>,
    /// Whether this rule group is active.
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub active: bool,
    /// Marks this group as optional (can be toggled per level).
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_optional: bool,
    /// Marks whether this group was generated/managed by the 3x3 Rule Wizard.
    #[serde(default, skip_serializing_if = "is_false")]
    pub uses_wizard: bool,
    /// Permanently locks this group (e.g. Terrain preset) so its rules cannot be unlocked/edited manually.
    #[serde(default, skip_serializing_if = "is_false")]
    pub terrain_locked: bool,
    /// Saved Rules Assistant specification allowing this group to be reopened in the Assistant.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wizard_settings: Option<AutoRuleWizardSettings>,
    /// Biome enum value names controlling when this group executes.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_biome_values: Vec<String>,
    /// Whether `required_biome_values` acts as a whitelist (`Require`) or blacklist (`Exclude`).
    #[serde(default)]
    pub biome_requirement_mode: BiomeRequirementMode,
    /// Ordered list of rules inside this group.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<AutoLayerRuleDef>,
}

impl Default for AutoLayerRuleGroup {
    fn default() -> Self {
        Self {
            id: AutoRuleGroupId(0),
            name: "New Group".to_string(),
            color: None,
            icon: None,
            active: true,
            is_optional: false,
            uses_wizard: false,
            terrain_locked: false,
            wizard_settings: None,
            required_biome_values: Vec::new(),
            biome_requirement_mode: BiomeRequirementMode::Require,
            rules: Vec::new(),
        }
    }
}

impl AutoLayerRuleGroup {
    /// Creates a new active rule group with the given ID and name.
    pub fn new(id: AutoRuleGroupId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            ..Self::default()
        }
    }

    /// Finds a rule by ID.
    pub fn rule(&self, id: AutoRuleId) -> Option<&AutoLayerRuleDef> {
        self.rules.iter().find(|r| r.id == id)
    }

    /// Finds a mutable rule by ID.
    pub fn rule_mut(&mut self, id: AutoRuleId) -> Option<&mut AutoLayerRuleDef> {
        self.rules.iter_mut().find(|r| r.id == id)
    }
}

/// Output tile produced by evaluating `AutoLayerRuleGroup`s against an IntGrid.
#[derive(Debug, Clone, PartialEq)]
pub struct EvaluatedAutoTile {
    /// Destination grid X coordinate.
    pub x: i32,
    /// Destination grid Y coordinate.
    pub y: i32,
    /// Resolved tile ID in the layer's tileset.
    pub tile_id: u32,
    /// Optional source tileset ID (`None` = layer's primary tileset).
    pub tileset_id: Option<crate::id::TilesetDefId>,
    /// Horizontal flip flag.
    pub flip_x: bool,
    /// Vertical flip flag.
    pub flip_y: bool,
    /// Opacity (`0.0..=1.0`).
    pub alpha: f32,
    /// Rule ID that generated this tile.
    pub rule_id: AutoRuleId,
    /// Pixel X offset (fixed + deterministic random offset).
    pub offset_x: i32,
    /// Pixel Y offset (fixed + deterministic random offset).
    pub offset_y: i32,
}

#[cfg(test)]
mod wizard_settings_serde_tests {
    use super::*;

    #[test]
    fn old_rule_group_without_wizard_settings_deserializes() {
        let raw = r#"(id:(1),name:"Legacy",uses_wizard:true)"#;
        let parsed: Result<AutoLayerRuleGroup, _> = ron::from_str(raw);
        assert!(matches!(
            parsed,
            Ok(g) if g.uses_wizard && g.wizard_settings.is_none()
        ));
    }

    #[test]
    fn exclude_tile_def_and_pattern_round_trip_ron() {
        let mut ex = ExcludeTileDef::new(2, "NoGrass");
        ex.color = Some([255, 80, 60, 255]);
        ex.tiles
            .push(crate::layer::TileRef::new(TilesetDefId::new(1), 11));
        ex.tiles
            .push(crate::layer::TileRef::new(TilesetDefId::new(1), 12));

        let ex_ron = ron::to_string(&ex).expect("serialize ExcludeTileDef");
        let ex_back: ExcludeTileDef = ron::from_str(&ex_ron).expect("deserialize ExcludeTileDef");
        assert_eq!(ex, ex_back);

        let mut rule = AutoLayerRuleDef::new(AutoRuleId::new(9));
        rule.set_exclude_at(1, 1, 2);
        let rule_ron = ron::to_string(&rule).expect("serialize AutoLayerRuleDef");
        assert!(rule_ron.contains("exclude_pattern"));
        let rule_back: AutoLayerRuleDef =
            ron::from_str(&rule_ron).expect("deserialize AutoLayerRuleDef");
        assert_eq!(rule_back.exclude_at(1, 1), 2);
        assert_eq!(rule_back.exclude_pattern, rule.exclude_pattern);
    }

    #[test]
    fn rule_without_exclude_pattern_deserializes_empty_and_skips_serializing() {
        let rule = AutoLayerRuleDef::new(AutoRuleId::new(3));
        let raw = ron::to_string(&rule).expect("serialize");
        assert!(!raw.contains("exclude_pattern"));

        let legacy = r#"(id:(3),size:3,pattern:[0,0,0,0,1,0,0,0,0])"#;
        let parsed: AutoLayerRuleDef = ron::from_str(legacy).expect("deserialize legacy");
        assert!(parsed.exclude_pattern.is_empty());
        assert_eq!(parsed.exclude_at(1, 1), 0);
    }
}
