//! Layer handlers for Tiles and IntGrid layers, responsible for canvas rendering and tool provision.

use egui::{pos2, Color32, CornerRadius, Rect, Stroke, StrokeKind};
use glam::IVec2;
use mv_canvas::theme::Tokens;
use mv_core::layer::{LayerData, LayerKind};
use mv_ui_api::canvas::{CanvasTool, LayerHandler, LayerRenderCtx};
use mv_ui_api::viewport::Viewport;

use crate::auto_render::{render_auto_tiles, AutoTileCache};
use crate::tile_draw::{draw_tile_collision_shapes, resolve_animated_tile_id};
use crate::tools::{
    EraseTool, EyedropperTool, FillTool, PaintTool, RectTool, SelectTool, TileCanvasTool,
};

/// Handler for `LayerKind::Tiles`, rendering placed tiles and providing tile editing tools.
#[derive(Debug, Default)]
pub struct TilesLayerHandler;

impl TilesLayerHandler {
    /// Creates a new `TilesLayerHandler`.
    pub fn new() -> Self {
        Self
    }
}

impl LayerHandler for TilesLayerHandler {
    fn kind(&self) -> LayerKind {
        LayerKind::Tiles
    }

    fn render(&self, ctx: &mut LayerRenderCtx) {
        if !ctx.layer.visible {
            return;
        }

        let grid = match &ctx.layer.data {
            LayerData::Tiles(grid) => grid,
            _ => return,
        };

        let layer_def = ctx
            .project
            .defs
            .layers
            .iter()
            .find(|l| l.id == ctx.layer.def_id);

        let grid_size = layer_def
            .map(|d| IVec2::new(d.grid_size.x as i32, d.grid_size.y as i32))
            .unwrap_or_else(|| IVec2::splat(16));

        // Viewport culling: only render cells within visible world bounds
        let (min_world, max_world) = ctx.viewport.visible_world_bounds();
        let min_grid = Viewport::world_to_grid(min_world, ctx.level.world_pos, grid_size);
        let max_grid = Viewport::world_to_grid(max_world, ctx.level.world_pos, grid_size);

        let min_x = min_grid.x.clamp(0, grid.width() as i32) as u32;
        let max_x = (max_grid.x + 1).clamp(0, grid.width() as i32) as u32;
        let min_y = min_grid.y.clamp(0, grid.height() as i32) as u32;
        let max_y = (max_grid.y + 1).clamp(0, grid.height() as i32) as u32;

        let t = Tokens::get(ctx.painter.ctx());
        let tile_fill_color = Color32::from_rgb(52, 94, 142).gamma_multiply(ctx.opacity);
        let tile_stroke = Stroke::new(1.0, t.line.gamma_multiply(ctx.opacity));

        for y in min_y..max_y {
            for x in min_x..max_x {
                if let Some(Some(tile_ref)) = grid.get(x, y) {
                    let screen_rect = ctx.viewport.grid_to_screen(
                        IVec2::new(x as i32, y as i32),
                        ctx.level.world_pos,
                        grid_size,
                    );

                    let mut drew_texture = false;
                    if let Some(ts) = ctx.project.defs.tileset(tile_ref.tileset_id) {
                        if let Ok(tex) = ctx.assets.load_texture(ctx.painter.ctx(), &ts.path) {
                            let tex_size = tex.size_vec2();
                            if tex_size.x > 0.0 && tex_size.y > 0.0 {
                                let tw = ts.tile_size.x.max(1);
                                let th = ts.tile_size.y.max(1);
                                let stride_x = tw + ts.spacing;
                                let stride_y = th + ts.spacing;
                                let eff_w = (tex_size.x as u32).saturating_sub(ts.padding * 2);
                                let cols = (eff_w + ts.spacing)
                                    .checked_div(stride_x)
                                    .unwrap_or(1)
                                    .max(1);
                                let cell_seed = ((y as u64) << 32) | (x as u64);
                                let resolved_tile_id = resolve_animated_tile_id(
                                    ctx.painter.ctx(),
                                    ts,
                                    tile_ref.tile_id,
                                    cell_seed,
                                );
                                let col = resolved_tile_id % cols;
                                let row = resolved_tile_id / cols;
                                let px = (ts.padding + col * stride_x) as f32;
                                let py = (ts.padding + row * stride_y) as f32;
                                let mut u0 = px / tex_size.x;
                                let mut u1 = (px + tw as f32) / tex_size.x;
                                let mut v0 = py / tex_size.y;
                                let mut v1 = (py + th as f32) / tex_size.y;
                                if tile_ref.flip_x {
                                    std::mem::swap(&mut u0, &mut u1);
                                }
                                if tile_ref.flip_y {
                                    std::mem::swap(&mut v0, &mut v1);
                                }
                                let uv = Rect::from_min_max(pos2(u0, v0), pos2(u1, v1));
                                let tint = Color32::WHITE.gamma_multiply(ctx.opacity);
                                ctx.painter.image(tex.id(), screen_rect, uv, tint);
                                if ctx.show_collisions {
                                    draw_tile_collision_shapes(
                                        ctx.painter,
                                        ts,
                                        resolved_tile_id,
                                        Some(tile_ref.tile_id),
                                        screen_rect,
                                        tile_ref.flip_x,
                                        tile_ref.flip_y,
                                        ctx.opacity,
                                    );
                                }
                                drew_texture = true;
                            }
                        }
                    }

                    if !drew_texture {
                        ctx.painter
                            .rect_filled(screen_rect, CornerRadius::ZERO, tile_fill_color);
                        ctx.painter.rect_stroke(
                            screen_rect,
                            CornerRadius::ZERO,
                            tile_stroke,
                            StrokeKind::Inside,
                        );
                    }
                }
            }
        }
    }

    fn tools(&self) -> Vec<Box<dyn CanvasTool>> {
        vec![
            Box::new(TileCanvasTool::new(LayerKind::Tiles)),
            Box::new(PaintTool::new(LayerKind::Tiles)),
            Box::new(EraseTool::new(LayerKind::Tiles)),
            Box::new(RectTool::new(LayerKind::Tiles)),
            Box::new(FillTool::new(LayerKind::Tiles)),
            Box::new(EyedropperTool::new(LayerKind::Tiles)),
            Box::new(SelectTool::new(LayerKind::Tiles)),
        ]
    }
}

/// Handler for `LayerKind::IntGrid`, rendering integer color cells (and auto-rules when configured)
/// and providing intgrid editing tools.
#[derive(Debug, Default)]
pub struct IntGridLayerHandler {
    cache: AutoTileCache,
}

impl IntGridLayerHandler {
    /// Creates a new `IntGridLayerHandler`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl LayerHandler for IntGridLayerHandler {
    fn kind(&self) -> LayerKind {
        LayerKind::IntGrid
    }

    fn render(&self, ctx: &mut LayerRenderCtx) {
        if !ctx.layer.visible {
            return;
        }

        let grid = match &ctx.layer.data {
            LayerData::IntGrid(grid) => grid,
            _ => return,
        };

        let layer_def = ctx
            .project
            .defs
            .layers
            .iter()
            .find(|l| l.id == ctx.layer.def_id);

        let grid_size = layer_def
            .map(|d| IVec2::new(d.grid_size.x as i32, d.grid_size.y as i32))
            .unwrap_or_else(|| IVec2::splat(16));

        // Viewport culling
        let (min_world, max_world) = ctx.viewport.visible_world_bounds();
        let min_grid = Viewport::world_to_grid(min_world, ctx.level.world_pos, grid_size);
        let max_grid = Viewport::world_to_grid(max_world, ctx.level.world_pos, grid_size);

        let min_x = min_grid.x.clamp(0, grid.width() as i32) as u32;
        let max_x = (max_grid.x + 1).clamp(0, grid.width() as i32) as u32;
        let min_y = min_grid.y.clamp(0, grid.height() as i32) as u32;
        let max_y = (max_grid.y + 1).clamp(0, grid.height() as i32) as u32;

        let covered = render_auto_tiles(ctx, &self.cache, false);

        let t = Tokens::get(ctx.painter.ctx());
        let cell_px = ctx.viewport.zoom * grid_size.x.min(grid_size.y).max(1) as f32;
        let draw_strokes = cell_px >= 6.0;
        let cell_stroke = Stroke::new(1.0, t.line.gamma_multiply(ctx.opacity));

        // Precompute IntGrid value -> RGBA color once per frame instead of linear scanning per cell.
        let mut color_lut = std::collections::HashMap::<i32, Color32>::new();
        if let Some(d) = layer_def {
            for v in &d.int_grid_values {
                color_lut.insert(
                    v.value,
                    Color32::from_rgba_unmultiplied(v.color[0], v.color[1], v.color[2], v.color[3]),
                );
            }
        }

        // Batch all filled IntGrid cells into a single untextured Mesh (huge win on low-end GPUs/CPUs).
        let mut fill_mesh = egui::Mesh::default();
        let show_overlay = ctx.is_active && ctx.show_intgrid_overlay;

        for y in min_y..max_y {
            for x in min_x..max_x {
                if let Some(&val) = grid.get(x, y) {
                    if val == 0 {
                        continue;
                    }

                    let is_covered_by_auto = covered
                        .as_ref()
                        .is_some_and(|cells| cells.contains(&(x as i32, y as i32)));
                    if is_covered_by_auto && !show_overlay {
                        continue;
                    }
                    let overlay_alpha = if is_covered_by_auto { 0.28 } else { 1.0 };

                    let base_color = *color_lut.entry(val).or_insert_with(|| {
                        let r = ((val * 53) % 200 + 55) as u8;
                        let g = ((val * 97) % 200 + 55) as u8;
                        let b = ((val * 149) % 200 + 55) as u8;
                        Color32::from_rgb(r, g, b)
                    });
                    let cell_color = base_color.gamma_multiply(ctx.opacity * overlay_alpha);

                    let screen_rect = ctx.viewport.grid_to_screen(
                        IVec2::new(x as i32, y as i32),
                        ctx.level.world_pos,
                        grid_size,
                    );

                    let base = fill_mesh.vertices.len() as u32;
                    let uv = egui::Pos2::ZERO;
                    fill_mesh.vertices.push(egui::epaint::Vertex {
                        pos: screen_rect.left_top(),
                        uv,
                        color: cell_color,
                    });
                    fill_mesh.vertices.push(egui::epaint::Vertex {
                        pos: screen_rect.right_top(),
                        uv,
                        color: cell_color,
                    });
                    fill_mesh.vertices.push(egui::epaint::Vertex {
                        pos: screen_rect.right_bottom(),
                        uv,
                        color: cell_color,
                    });
                    fill_mesh.vertices.push(egui::epaint::Vertex {
                        pos: screen_rect.left_bottom(),
                        uv,
                        color: cell_color,
                    });
                    fill_mesh.indices.extend_from_slice(&[
                        base,
                        base + 1,
                        base + 2,
                        base,
                        base + 2,
                        base + 3,
                    ]);
                    if draw_strokes && !is_covered_by_auto {
                        ctx.painter.rect_stroke(
                            screen_rect,
                            CornerRadius::ZERO,
                            cell_stroke,
                            StrokeKind::Inside,
                        );
                    }
                }
            }
        }
        if !fill_mesh.is_empty() {
            ctx.painter.add(egui::Shape::mesh(fill_mesh));
        }
    }

    fn tools(&self) -> Vec<Box<dyn CanvasTool>> {
        vec![
            Box::new(TileCanvasTool::new(LayerKind::IntGrid)),
            Box::new(PaintTool::new(LayerKind::IntGrid)),
            Box::new(EraseTool::new(LayerKind::IntGrid)),
            Box::new(RectTool::new(LayerKind::IntGrid)),
            Box::new(FillTool::new(LayerKind::IntGrid)),
            Box::new(EyedropperTool::new(LayerKind::IntGrid)),
            Box::new(SelectTool::new(LayerKind::IntGrid)),
        ]
    }
}

/// Handler for `LayerKind::Auto`, evaluating auto-layer rules against a linked source `IntGrid` layer.
#[derive(Debug, Default)]
pub struct AutoLayerHandler {
    cache: AutoTileCache,
}

impl AutoLayerHandler {
    /// Creates a new `AutoLayerHandler`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl LayerHandler for AutoLayerHandler {
    fn kind(&self) -> LayerKind {
        LayerKind::Auto
    }

    fn render(&self, ctx: &mut LayerRenderCtx) {
        if !ctx.layer.visible {
            return;
        }
        render_auto_tiles(ctx, &self.cache, true);
    }

    fn tools(&self) -> Vec<Box<dyn CanvasTool>> {
        vec![
            Box::new(TileCanvasTool::new(LayerKind::Auto)),
            Box::new(PaintTool::new(LayerKind::Auto)),
            Box::new(EraseTool::new(LayerKind::Auto)),
            Box::new(RectTool::new(LayerKind::Auto)),
            Box::new(FillTool::new(LayerKind::Auto)),
            Box::new(EyedropperTool::new(LayerKind::Auto)),
            Box::new(SelectTool::new(LayerKind::Auto)),
        ]
    }
}
