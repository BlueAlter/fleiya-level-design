//! Shared Auto-Layer rule evaluation, caching, and canvas rendering for `IntGrid` and `Auto` layers.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::sync::Mutex;

use egui::{pos2, vec2, Color32, Rect};
use glam::IVec2;
use mv_core::auto_rules::{AutoLayerRuleGroup, EvaluatedAutoTile, ExcludeTileDef};
use mv_core::auto_rules_eval::{evaluate_auto_rules_with_seed_occupancy, TileOccupancyMap};
use mv_core::defs::{Definitions, IntGridValueDef, LayerDef};
use mv_core::fields::FieldValue;
use mv_core::grid::Grid;
use mv_core::id::{LayerDefId, LevelId, TilesetDefId};
use mv_core::layer::LayerData;
use mv_core::level::Level;
use mv_ui_api::canvas::LayerRenderCtx;
use mv_ui_api::viewport::Viewport;

/// Cached evaluation output for a `(LevelId, LayerDefId)` pair.
#[derive(Debug, Clone)]
struct CachedAutoTiles {
    fingerprint: u64,
    tiles: Vec<EvaluatedAutoTile>,
}

/// Thread-safe cache for evaluated auto-layer tiles keyed by `(LevelId, LayerDefId)`.
#[derive(Debug, Default)]
pub struct AutoTileCache {
    entries: Mutex<HashMap<(LevelId, LayerDefId), CachedAutoTiles>>,
}

impl AutoTileCache {
    /// Creates an empty `AutoTileCache`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Evaluates auto-rules for `(level, layer_def)` or returns the cached result if unchanged.
    #[allow(clippy::too_many_arguments)]
    pub fn get_or_evaluate(
        &self,
        level_id: LevelId,
        layer_def_id: LayerDefId,
        source_grid: &Grid<i32>,
        int_grid_values: &[IntGridValueDef],
        groups: &[AutoLayerRuleGroup],
        level_biomes: &[String],
        killed_by_grid: Option<&Grid<i32>>,
        seed: u64,
    ) -> Vec<EvaluatedAutoTile> {
        self.get_or_evaluate_with_excludes(
            level_id,
            layer_def_id,
            source_grid,
            int_grid_values,
            groups,
            &[],
            level_biomes,
            killed_by_grid,
            seed,
        )
    }

    /// Evaluates auto-rules including `exclude_defs` and returns the cached result if unchanged.
    #[allow(clippy::too_many_arguments)]
    pub fn get_or_evaluate_with_excludes(
        &self,
        level_id: LevelId,
        layer_def_id: LayerDefId,
        source_grid: &Grid<i32>,
        int_grid_values: &[IntGridValueDef],
        groups: &[AutoLayerRuleGroup],
        exclude_defs: &[ExcludeTileDef],
        level_biomes: &[String],
        killed_by_grid: Option<&Grid<i32>>,
        seed: u64,
    ) -> Vec<EvaluatedAutoTile> {
        self.get_or_evaluate_with_occupancy(
            level_id,
            layer_def_id,
            source_grid,
            int_grid_values,
            groups,
            exclude_defs,
            None,
            level_biomes,
            killed_by_grid,
            seed,
        )
    }

    /// Evaluates auto-rules including `exclude_defs` and optional cross-layer `seed_occupancy`.
    #[allow(clippy::too_many_arguments)]
    pub fn get_or_evaluate_with_occupancy(
        &self,
        level_id: LevelId,
        layer_def_id: LayerDefId,
        source_grid: &Grid<i32>,
        int_grid_values: &[IntGridValueDef],
        groups: &[AutoLayerRuleGroup],
        exclude_defs: &[ExcludeTileDef],
        seed_occupancy: Option<&TileOccupancyMap>,
        level_biomes: &[String],
        killed_by_grid: Option<&Grid<i32>>,
        seed: u64,
    ) -> Vec<EvaluatedAutoTile> {
        let fingerprint = compute_fingerprint(
            source_grid,
            int_grid_values,
            groups,
            exclude_defs,
            seed_occupancy,
            level_biomes,
            killed_by_grid,
            seed,
        );

        if let Ok(guard) = self.entries.lock() {
            if let Some(cached) = guard.get(&(level_id, layer_def_id)) {
                if cached.fingerprint == fingerprint {
                    return cached.tiles.clone();
                }
            }
        }

        let tiles = evaluate_auto_rules_with_seed_occupancy(
            source_grid,
            int_grid_values,
            groups,
            exclude_defs,
            seed_occupancy,
            level_biomes,
            killed_by_grid,
            seed,
        );

        if let Ok(mut guard) = self.entries.lock() {
            guard.insert(
                (level_id, layer_def_id),
                CachedAutoTiles {
                    fingerprint,
                    tiles: tiles.clone(),
                },
            );
        }

        tiles
    }
}

/// Computes a deterministic per-level, per-layer seed so random/chance rules do not flicker across frames.
pub fn deterministic_seed(level_id: LevelId, layer_def_id: LayerDefId) -> u64 {
    let mut hasher = DefaultHasher::new();
    level_id.hash(&mut hasher);
    layer_def_id.hash(&mut hasher);
    hasher.finish()
}

/// Resolves active biome enum names for `level`: uses the level's world-biome
/// selection for project-enum layers, falling back to legacy `biome_field_id` data.
pub fn resolve_level_biomes(level: &Level, layer_def: &LayerDef) -> Vec<String> {
    let Some(biome_field_id) = layer_def.biome_field_id else {
        return level.biome.iter().cloned().collect();
    };
    let key = biome_field_id.0.to_string();
    let Some(value) = level.fields.get(&key) else {
        return Vec::new();
    };
    match value {
        FieldValue::Enum(v) => vec![v.clone()],
        FieldValue::Array(items) => items
            .iter()
            .filter_map(|item| match item {
                FieldValue::Enum(v) => Some(v.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Source IntGrid, its value definitions, and an optional killed-by IntGrid.
pub type SourceAndKilled<'a> = (&'a Grid<i32>, &'a [IntGridValueDef], Option<&'a Grid<i32>>);

/// Resolves the source IntGrid, its value definitions, and the optional killed-by IntGrid for rendering.
pub fn resolve_source_and_killed<'a>(
    level: &'a Level,
    defs: &'a Definitions,
    layer_def: &'a LayerDef,
    is_auto_layer: bool,
) -> Option<SourceAndKilled<'a>> {
    let (source_grid, source_values) = if is_auto_layer {
        let source_id = layer_def.auto_source_layer_def_id?;
        let source_def = defs.layers.iter().find(|l| l.id == source_id)?;
        let source_layer = level.layer(source_id)?;
        let LayerData::IntGrid(grid) = &source_layer.data else {
            return None;
        };
        (grid, source_def.int_grid_values.as_slice())
    } else {
        let layer = level.layer(layer_def.id)?;
        let LayerData::IntGrid(grid) = &layer.data else {
            return None;
        };
        (grid, layer_def.int_grid_values.as_slice())
    };

    let killed_by_grid = layer_def
        .auto_tiles_killed_by_other_layer_id
        .and_then(|kid| level.layer(kid))
        .and_then(|l| match &l.data {
            LayerData::IntGrid(g) => Some(g),
            _ => None,
        });

    Some((source_grid, source_values, killed_by_grid.as_ref().copied()))
}

/// Evaluates and draws auto-tiles for `ctx` using `cache`, returning the set of `(x, y)` cells that
/// received at least one tile (used by `IntGridLayerHandler` to dim/skip solid IntGrid squares).
pub fn render_auto_tiles(
    ctx: &mut LayerRenderCtx,
    cache: &AutoTileCache,
    is_auto_layer: bool,
) -> Option<HashSet<(i32, i32)>> {
    let layer_def = ctx
        .project
        .defs
        .layers
        .iter()
        .find(|l| l.id == ctx.layer.def_id)?;

    if !ctx.show_auto_rules || !layer_def.layer_has_auto_rules() {
        return None;
    }

    let (source_grid, int_grid_values, killed_by_grid) =
        resolve_source_and_killed(ctx.level, &ctx.project.defs, layer_def, is_auto_layer)?;

    let level_biomes = resolve_level_biomes(ctx.level, layer_def);
    let seed = deterministic_seed(ctx.level.id, layer_def.id)
        .wrapping_add(ctx.layer.auto_seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));

    // When an Auto-Layer has active exclude patterns, seed its occupancy map with
    // tiles emitted by its source IntGrid layer's auto rules (so e.g. Props can
    // exclude floor/wall tiles generated by Collision's own auto rules).
    let needs_cross_layer_occupancy = is_auto_layer
        && !layer_def.exclude_tiles.is_empty()
        && layer_def
            .auto_rule_groups
            .iter()
            .flat_map(|g| &g.rules)
            .any(|r| !r.exclude_pattern.is_empty());

    let seed_occupancy: Option<TileOccupancyMap> = if needs_cross_layer_occupancy {
        let mut occ = TileOccupancyMap::new();
        if let Some(src_id) = layer_def.auto_source_layer_def_id {
            if let (Some(src_def), Some(src_inst)) = (
                ctx.project.defs.layers.iter().find(|l| l.id == src_id),
                ctx.level.layer(src_id),
            ) {
                if src_def.layer_has_auto_rules() {
                    let src_biomes = resolve_level_biomes(ctx.level, src_def);
                    let src_seed = deterministic_seed(ctx.level.id, src_def.id)
                        .wrapping_add(src_inst.auto_seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                    let src_killed = src_def
                        .auto_tiles_killed_by_other_layer_id
                        .and_then(|kid| ctx.level.layer(kid))
                        .and_then(|l| match &l.data {
                            LayerData::IntGrid(g) => Some(g),
                            _ => None,
                        });
                    let src_fallback_ts = src_def.primary_tileset_id();
                    let src_tiles = cache.get_or_evaluate_with_excludes(
                        ctx.level.id,
                        src_def.id,
                        source_grid,
                        int_grid_values,
                        &src_def.auto_rule_groups,
                        &src_def.exclude_tiles,
                        &src_biomes,
                        src_killed,
                        src_seed,
                    );
                    for tile in src_tiles {
                        occ.entry((tile.x, tile.y))
                            .or_default()
                            .push((tile.tileset_id.or(src_fallback_ts), tile.tile_id));
                    }
                }
            }
        }
        Some(occ)
    } else {
        None
    };

    let evaluated = cache.get_or_evaluate_with_occupancy(
        ctx.level.id,
        layer_def.id,
        source_grid,
        int_grid_values,
        &layer_def.auto_rule_groups,
        &layer_def.exclude_tiles,
        seed_occupancy.as_ref(),
        &level_biomes,
        killed_by_grid,
        seed,
    );

    let grid_size = IVec2::new(
        layer_def.grid_size.x.max(1) as i32,
        layer_def.grid_size.y.max(1) as i32,
    );
    let (min_world, max_world) = ctx.viewport.visible_world_bounds();
    let min_grid = Viewport::world_to_grid(min_world, ctx.level.world_pos, grid_size);
    let max_grid = Viewport::world_to_grid(max_world, ctx.level.world_pos, grid_size);

    let fallback_tileset_id = layer_def.primary_tileset_id();
    let mut covered_cells = HashSet::with_capacity(evaluated.len());

    // Reverse iteration so top-of-list (higher priority) rules render on top of lower rules.
    for tile in evaluated.iter().rev() {
        if ctx
            .erased_cells
            .is_some_and(|set| set.contains(&(tile.x, tile.y)))
        {
            continue;
        }
        covered_cells.insert((tile.x, tile.y));

        let gx = tile.x;
        let gy = tile.y;
        if gx < min_grid.x - 1 || gx > max_grid.x + 1 || gy < min_grid.y - 1 || gy > max_grid.y + 1
        {
            continue;
        }

        let Some(ts_id) = tile.tileset_id.or(fallback_tileset_id) else {
            continue;
        };
        draw_auto_tile(ctx, tile, ts_id, grid_size);
    }

    Some(covered_cells)
}

fn draw_auto_tile(
    ctx: &mut LayerRenderCtx,
    tile: &EvaluatedAutoTile,
    tileset_id: TilesetDefId,
    grid_size: IVec2,
) {
    let Some(ts) = ctx.project.defs.tileset(tileset_id) else {
        return;
    };
    let Ok(tex) = ctx.assets.load_texture(ctx.painter.ctx(), &ts.path) else {
        return;
    };
    let tex_size = tex.size_vec2();
    if tex_size.x <= 0.0 || tex_size.y <= 0.0 {
        return;
    }

    let tw = ts.tile_size.x.max(1);
    let th = ts.tile_size.y.max(1);
    let stride_x = tw + ts.spacing;
    let stride_y = th + ts.spacing;
    let eff_w = (tex_size.x as u32).saturating_sub(ts.padding * 2);
    let cols = (eff_w + ts.spacing)
        .checked_div(stride_x)
        .unwrap_or(1)
        .max(1);

    let cell_seed = ((tile.y as u64) << 32) | (tile.x as u64);
    let resolved_tile_id =
        crate::tile_draw::resolve_animated_tile_id(ctx.painter.ctx(), ts, tile.tile_id, cell_seed);
    let col = resolved_tile_id % cols;
    let row = resolved_tile_id / cols;
    let px = (ts.padding + col * stride_x) as f32;
    let py = (ts.padding + row * stride_y) as f32;
    let mut u0 = px / tex_size.x;
    let mut u1 = (px + tw as f32) / tex_size.x;
    let mut v0 = py / tex_size.y;
    let mut v1 = (py + th as f32) / tex_size.y;
    if tile.flip_x {
        std::mem::swap(&mut u0, &mut u1);
    }
    if tile.flip_y {
        std::mem::swap(&mut v0, &mut v1);
    }
    let uv = Rect::from_min_max(pos2(u0, v0), pos2(u1, v1));

    let base_rect =
        ctx.viewport
            .grid_to_screen(IVec2::new(tile.x, tile.y), ctx.level.world_pos, grid_size);
    let scale_x = base_rect.width() / grid_size.x.max(1) as f32;
    let scale_y = base_rect.height() / grid_size.y.max(1) as f32;
    let screen_rect = base_rect.translate(vec2(
        tile.offset_x as f32 * scale_x,
        tile.offset_y as f32 * scale_y,
    ));

    let alpha = (tile.alpha * ctx.opacity).clamp(0.0, 1.0);
    let tint = Color32::WHITE.gamma_multiply(alpha);
    ctx.painter.image(tex.id(), screen_rect, uv, tint);
    if ctx.show_collisions {
        crate::tile_draw::draw_tile_collision_shapes(
            ctx.painter,
            ts,
            resolved_tile_id,
            Some(tile.tile_id),
            screen_rect,
            tile.flip_x,
            tile.flip_y,
            alpha,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_fingerprint(
    source_grid: &Grid<i32>,
    int_grid_values: &[IntGridValueDef],
    groups: &[AutoLayerRuleGroup],
    exclude_defs: &[ExcludeTileDef],
    seed_occupancy: Option<&TileOccupancyMap>,
    level_biomes: &[String],
    killed_by_grid: Option<&Grid<i32>>,
    seed: u64,
) -> u64 {
    let mut hasher = DefaultHasher::new();
    seed.hash(&mut hasher);
    source_grid.width().hash(&mut hasher);
    source_grid.height().hash(&mut hasher);
    for y in 0..source_grid.height() {
        for x in 0..source_grid.width() {
            source_grid.get(x, y).hash(&mut hasher);
        }
    }

    int_grid_values.len().hash(&mut hasher);
    for v in int_grid_values {
        v.value.hash(&mut hasher);
        v.group_uid.hash(&mut hasher);
    }

    level_biomes.hash(&mut hasher);

    if let Some(kg) = killed_by_grid {
        true.hash(&mut hasher);
        kg.width().hash(&mut hasher);
        kg.height().hash(&mut hasher);
        for y in 0..kg.height() {
            for x in 0..kg.width() {
                kg.get(x, y).hash(&mut hasher);
            }
        }
    } else {
        false.hash(&mut hasher);
    }

    groups.len().hash(&mut hasher);
    for g in groups {
        g.id.hash(&mut hasher);
        g.active.hash(&mut hasher);
        g.is_optional.hash(&mut hasher);
        g.uses_wizard.hash(&mut hasher);
        g.biome_requirement_mode.hash(&mut hasher);
        g.required_biome_values.hash(&mut hasher);
        g.rules.len().hash(&mut hasher);
        for r in &g.rules {
            r.id.hash(&mut hasher);
            r.active.hash(&mut hasher);
            r.size.hash(&mut hasher);
            r.pattern.hash(&mut hasher);
            r.exclude_pattern.hash(&mut hasher);
            r.tile_rects.hash(&mut hasher);
            r.tile_mode.hash(&mut hasher);
            r.pivot_x.to_bits().hash(&mut hasher);
            r.pivot_y.to_bits().hash(&mut hasher);
            r.chance.to_bits().hash(&mut hasher);
            r.break_on_match.hash(&mut hasher);
            r.erase_rules_below.hash(&mut hasher);
            r.flip_x.hash(&mut hasher);
            r.flip_y.hash(&mut hasher);
            r.x_modulo.hash(&mut hasher);
            r.y_modulo.hash(&mut hasher);
            r.x_offset.hash(&mut hasher);
            r.y_offset.hash(&mut hasher);
            r.tile_x_offset.hash(&mut hasher);
            r.tile_y_offset.hash(&mut hasher);
            r.tile_random_x_min.hash(&mut hasher);
            r.tile_random_x_max.hash(&mut hasher);
            r.tile_random_y_min.hash(&mut hasher);
            r.tile_random_y_max.hash(&mut hasher);
            r.checker.hash(&mut hasher);
            r.out_of_bounds_value.hash(&mut hasher);
            r.alpha.to_bits().hash(&mut hasher);
            r.perlin_active.hash(&mut hasher);
            r.perlin_seed.hash(&mut hasher);
            r.perlin_scale.to_bits().hash(&mut hasher);
            r.perlin_octaves.hash(&mut hasher);
        }
    }

    exclude_defs.len().hash(&mut hasher);
    for ex in exclude_defs {
        ex.uid.hash(&mut hasher);
        ex.tiles.hash(&mut hasher);
    }

    if let Some(occ) = seed_occupancy {
        true.hash(&mut hasher);
        let mut keys: Vec<&(i32, i32)> = occ.keys().collect();
        keys.sort_unstable();
        keys.len().hash(&mut hasher);
        for k in keys {
            k.hash(&mut hasher);
            if let Some(list) = occ.get(k) {
                list.hash(&mut hasher);
            }
        }
    } else {
        false.hash(&mut hasher);
    }

    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mv_core::auto_rules::{AutoLayerRuleDef, AutoRuleTileMode, AutoTileRect};
    use mv_core::defs::LayerDef;
    use mv_core::id::{AutoRuleGroupId, AutoRuleId, FieldDefId};
    use mv_core::layer::{LayerInstance, LayerKind};

    #[test]
    fn deterministic_seed_is_stable() {
        let l1 = LevelId::new(1);
        let d1 = LayerDefId::new(2);
        assert_eq!(deterministic_seed(l1, d1), deterministic_seed(l1, d1));
    }

    #[test]
    fn resolve_level_biomes_reads_enum_and_array() {
        let mut level = Level::new(LevelId::new(1), "L", glam::UVec2::splat(64));
        let field_id = FieldDefId::new(10);
        let mut layer_def = LayerDef::new(LayerDefId::new(1), "Auto", LayerKind::Auto);
        layer_def.biome_field_id = Some(field_id);

        level.fields.set(
            field_id.0.to_string(),
            FieldValue::Enum("Forest".to_string()),
        );
        assert_eq!(resolve_level_biomes(&level, &layer_def), vec!["Forest"]);

        level.fields.set(
            field_id.0.to_string(),
            FieldValue::Array(vec![
                FieldValue::Enum("Snow".to_string()),
                FieldValue::Enum("Cave".to_string()),
            ]),
        );
        assert_eq!(
            resolve_level_biomes(&level, &layer_def),
            vec!["Snow", "Cave"]
        );

        layer_def.biome_field_id = None;
        layer_def.biome_enum_id = Some(mv_core::id::EnumDefId::new(3));
        level.biome = Some("Tundra".to_string());
        assert_eq!(resolve_level_biomes(&level, &layer_def), vec!["Tundra"]);
    }

    #[test]
    fn auto_tile_cache_hits_and_invalidates_on_grid_change() {
        let cache = AutoTileCache::new();
        let level_id = LevelId::new(1);
        let layer_id = LayerDefId::new(2);
        let mut grid = Grid::new(3, 3, 0i32);
        grid.set(1, 1, 1).expect("set");

        let mut rule = AutoLayerRuleDef::new(AutoRuleId::new(3));
        rule.pattern[4] = 1;
        rule.tile_rects = vec![AutoTileRect::single(7)];
        rule.tile_mode = AutoRuleTileMode::Single;

        let mut group = AutoLayerRuleGroup::new(AutoRuleGroupId::new(1), "Base");
        group.rules.push(rule);
        let groups = vec![group];

        let first = cache.get_or_evaluate(level_id, layer_id, &grid, &[], &groups, &[], None, 42);
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].tile_id, 7);

        // Second call with identical inputs hits cache
        let second = cache.get_or_evaluate(level_id, layer_id, &grid, &[], &groups, &[], None, 42);
        assert_eq!(second.len(), 1);

        // Mutating source grid invalidates cache
        grid.set(0, 0, 1).expect("set");
        let third = cache.get_or_evaluate(level_id, layer_id, &grid, &[], &groups, &[], None, 42);
        assert_eq!(third.len(), 2);
    }

    #[test]
    fn resolve_source_and_killed_links_auto_layer_to_intgrid() {
        let mut defs = Definitions::default();
        let int_id = LayerDefId::new(1);
        let int_def = LayerDef::new(int_id, "Collisions", LayerKind::IntGrid);
        let auto_id = LayerDefId::new(2);
        let mut auto_def = LayerDef::new(auto_id, "Walls", LayerKind::Auto);
        auto_def.auto_source_layer_def_id = Some(int_id);
        defs.layers.push(int_def);
        defs.layers.push(auto_def);

        let mut level = Level::new(LevelId::new(1), "L", glam::UVec2::splat(32));
        let mut int_grid = Grid::new(2, 2, 0);
        int_grid.set(0, 0, 1).expect("set");
        level
            .layers
            .push(LayerInstance::new(int_id, LayerData::IntGrid(int_grid)));
        level
            .layers
            .push(LayerInstance::new(auto_id, LayerData::Auto));

        let auto_def_ref = defs.layer(auto_id).expect("auto def");
        let (src, _, killed) =
            resolve_source_and_killed(&level, &defs, auto_def_ref, true).expect("resolved");
        assert_eq!(src.get(0, 0).copied(), Some(1));
        assert!(killed.is_none());
    }

    #[test]
    fn compute_fingerprint_changes_on_exclude_defs_and_pattern() {
        let grid = Grid::new(3, 3, 0i32);
        let mut rule = AutoLayerRuleDef::new(AutoRuleId::new(1));
        rule.pattern[4] = 1;
        let mut group = AutoLayerRuleGroup::new(AutoRuleGroupId::new(1), "G");
        group.rules.push(rule);
        let groups = vec![group];

        let base = compute_fingerprint(&grid, &[], &groups, &[], None, &[], None, 7);

        let mut groups_with_pat = groups.clone();
        groups_with_pat[0].rules[0].set_exclude_at(1, 1, 1);
        let with_pat = compute_fingerprint(&grid, &[], &groups_with_pat, &[], None, &[], None, 7);
        assert_ne!(base, with_pat);

        let mut ex_def = ExcludeTileDef::new(1, "NoWall");
        ex_def
            .tiles
            .push(mv_core::layer::TileRef::new(TilesetDefId::new(1), 11));
        let with_def = compute_fingerprint(
            &grid,
            &[],
            &groups_with_pat,
            &[ex_def.clone()],
            None,
            &[],
            None,
            7,
        );
        assert_ne!(with_pat, with_def);

        let mut ex_def2 = ex_def;
        ex_def2
            .tiles
            .push(mv_core::layer::TileRef::new(TilesetDefId::new(1), 12));
        let with_def2 = compute_fingerprint(
            &grid,
            &[],
            &groups_with_pat,
            &[ex_def2.clone()],
            None,
            &[],
            None,
            7,
        );
        assert_ne!(with_def, with_def2);

        let mut occ = TileOccupancyMap::new();
        occ.insert((1, 1), vec![(Some(TilesetDefId::new(1)), 11)]);
        let with_occ = compute_fingerprint(
            &grid,
            &[],
            &groups_with_pat,
            &[ex_def2],
            Some(&occ),
            &[],
            None,
            7,
        );
        assert_ne!(with_def2, with_occ);
    }
}
