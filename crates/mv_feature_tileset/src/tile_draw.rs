//! Shared helpers for rendering animated tiles and tile collision shapes on the level canvas.

use std::time::Duration;

use egui::{pos2, Color32, CornerRadius, Pos2, Rect, Stroke, StrokeKind};
use mv_core::collision::{CollisionShape, CollisionShapeGeometry};
use mv_core::defs::TilesetDef;

/// Resolves the active frame tile ID for `tile_id` if it is an animation anchor on `ts`.
/// Schedules a repaint when the animation has multiple frames.
pub fn resolve_animated_tile_id(
    ctx: &egui::Context,
    ts: &TilesetDef,
    tile_id: u32,
    cell_seed: u64,
) -> u32 {
    let Some(anim) = ts.animations.get(&tile_id) else {
        return tile_id;
    };
    if anim.frames.len() <= 1 {
        return anim.frames.first().copied().unwrap_or(tile_id);
    }
    let time_ms = ctx.input(|i| (i.time * 1000.0) as u64);
    let offset_ms = if anim.random_start {
        let dur = (anim.frame_duration_ms.max(1)) as u64;
        (cell_seed % anim.frames.len() as u64) * dur
    } else {
        0
    };
    let active = anim.active_frame(time_ms.saturating_add(offset_ms));
    let repaint_ms = (anim.frame_duration_ms / 2).clamp(16, 100) as u64;
    ctx.request_repaint_after(Duration::from_millis(repaint_ms));
    active
}

/// Draws all collision shapes attached to `tile_id` (or its `fallback_anchor_id` if animated)
/// projected into `screen_rect`.
#[allow(clippy::too_many_arguments)]
pub fn draw_tile_collision_shapes(
    painter: &egui::Painter,
    ts: &TilesetDef,
    tile_id: u32,
    fallback_anchor_id: Option<u32>,
    screen_rect: Rect,
    flip_x: bool,
    flip_y: bool,
    opacity: f32,
) {
    let col_def = ts.collision(tile_id).filter(|c| !c.is_empty()).or_else(|| {
        fallback_anchor_id
            .and_then(|aid| ts.collision(aid))
            .filter(|c| !c.is_empty())
    });
    let Some(col_def) = col_def else {
        return;
    };

    let tw = ts.tile_size.x.max(1) as f32;
    let th = ts.tile_size.y.max(1) as f32;
    let fill = Color32::from_rgba_unmultiplied(64, 210, 255, 65).gamma_multiply(opacity);
    let stroke = Stroke::new(
        1.25,
        Color32::from_rgba_unmultiplied(80, 225, 255, 220).gamma_multiply(opacity),
    );

    let map_pt = |lx: f32, ly: f32| -> Pos2 {
        let nx = (lx / tw).clamp(0.0, 1.0);
        let ny = (ly / th).clamp(0.0, 1.0);
        let fx = if flip_x { 1.0 - nx } else { nx };
        let fy = if flip_y { 1.0 - ny } else { ny };
        pos2(
            screen_rect.min.x + fx * screen_rect.width(),
            screen_rect.min.y + fy * screen_rect.height(),
        )
    };

    for shape in &col_def.shapes {
        draw_shape(painter, shape, &map_pt, screen_rect, tw, th, fill, stroke);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_shape(
    painter: &egui::Painter,
    shape: &CollisionShape,
    map_pt: &impl Fn(f32, f32) -> Pos2,
    screen_rect: Rect,
    tw: f32,
    th: f32,
    fill: Color32,
    stroke: Stroke,
) {
    match &shape.geometry {
        CollisionShapeGeometry::Rectangle { x, y, w, h } => {
            let p0 = map_pt(*x, *y);
            let p1 = map_pt(*x + *w, *y + *h);
            let r = Rect::from_two_pos(p0, p1);
            painter.rect_filled(r, CornerRadius::ZERO, fill);
            painter.rect_stroke(r, CornerRadius::ZERO, stroke, StrokeKind::Inside);
        }
        CollisionShapeGeometry::Polygon { points } if points.len() >= 3 => {
            let pts: Vec<Pos2> = points.iter().map(|p| map_pt(p[0], p[1])).collect();
            painter.add(egui::Shape::convex_polygon(pts, fill, stroke));
        }
        CollisionShapeGeometry::Circle { cx, cy, radius } => {
            let center = map_pt(*cx, *cy);
            let scale = (screen_rect.width() / tw).min(screen_rect.height() / th);
            let r = (*radius * scale).max(1.0);
            painter.circle(center, r, fill, stroke);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mv_core::collision::TileCollisionDef;
    use mv_core::defs::{AnimationPlayMode, TileAnimationDef};
    use mv_core::id::TilesetDefId;

    #[test]
    fn resolve_animated_tile_id_returns_anchor_when_not_animated() {
        let ctx = egui::Context::default();
        let ts = TilesetDef::new(TilesetDefId::new(1), "T", "t.png", glam::UVec2::splat(16));
        assert_eq!(resolve_animated_tile_id(&ctx, &ts, 5, 0), 5);
    }

    #[test]
    fn resolve_animated_tile_id_uses_animation_frames() {
        let ctx = egui::Context::default();
        let mut ts = TilesetDef::new(TilesetDefId::new(1), "T", "t.png", glam::UVec2::splat(16));
        let mut anim = TileAnimationDef::new(1);
        anim.frames = vec![1, 2, 3];
        anim.mode = AnimationPlayMode::Loop;
        anim.random_start = true;
        ts.animations.insert(1, anim);

        let f0 = resolve_animated_tile_id(&ctx, &ts, 1, 0);
        let f1 = resolve_animated_tile_id(&ctx, &ts, 1, 1);
        assert!([1, 2, 3].contains(&f0));
        assert!([1, 2, 3].contains(&f1));
    }

    #[test]
    fn draw_tile_collision_shapes_handles_box_polygon_circle_without_panic() {
        let ctx = egui::Context::default();
        let mut ts = TilesetDef::new(TilesetDefId::new(1), "T", "t.png", glam::UVec2::splat(16));
        let mut col = TileCollisionDef::full_tile(glam::UVec2::splat(16));
        col.shapes.push(CollisionShape::new_polygon(
            1,
            vec![
                glam::Vec2::new(0.0, 0.0),
                glam::Vec2::new(16.0, 0.0),
                glam::Vec2::new(16.0, 16.0),
            ],
        ));
        let mut circle = CollisionShape::new_rect(2, 0.0, 0.0, 8.0, 8.0);
        circle.geometry = CollisionShapeGeometry::Circle {
            cx: 8.0,
            cy: 8.0,
            radius: 4.0,
        };
        col.shapes.push(circle);
        ts.collisions.insert(4, col);

        let mut out = ctx.run_ui(Default::default(), |ui| {
            let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(32.0, 32.0));
            draw_tile_collision_shapes(ui.painter(), &ts, 4, None, rect, false, false, 1.0);
            draw_tile_collision_shapes(ui.painter(), &ts, 4, None, rect, true, true, 0.5);
        });
        out.textures_delta.clear();
    }
}
