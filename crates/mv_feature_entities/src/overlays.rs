//! Canvas field display overlays for entity instances (labels, radii, point paths, ref links).

use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Stroke};
use glam::IVec2;
use mv_canvas::field_overlays::{collect_field_badges, paint_text_with_badges};
use mv_canvas::theme::Tokens;
use mv_core::defs::EntityDef;
use mv_core::fields::{EditorDisplayMode, EditorDisplayPos, EditorLinkStyle, FieldValue};
use mv_core::layer::EntityInstance;
use mv_ui_api::canvas::LayerRenderCtx;

use crate::field_defs::default_value_for_field;
use crate::visual_effects::format_overlay_text;

pub(crate) fn render_field_overlays(
    ctx: &LayerRenderCtx,
    t: &Tokens,
    def: &EntityDef,
    entity: &EntityInstance,
    screen_rect: Rect,
    base_color: Color32,
    is_selected: bool,
) {
    let grid_px = ctx
        .project
        .defs
        .layer(ctx.layer.def_id)
        .map(|l| l.grid_size.x.max(1) as f32)
        .unwrap_or(16.0);
    let mut above_y = if def.show_name && ctx.viewport.zoom >= 0.5 && screen_rect.width() >= 14.0 {
        screen_rect.min.y - 17.0
    } else {
        screen_rect.min.y - 4.0
    };
    let mut beneath_y = screen_rect.max.y + 4.0;
    let mut center_offset_y = 0.0_f32;

    for field in &def.fields {
        let mode = field.editor_display_mode;
        if mode == EditorDisplayMode::Hidden {
            continue;
        }
        let fallback_val;
        let value = if let Some(v) = entity
            .fields
            .get(&field.name)
            .or(field.default_value.as_ref())
        {
            v
        } else if !field.can_be_null {
            fallback_val = default_value_for_field(field, &ctx.project.defs.enums);
            &fallback_val
        } else {
            continue;
        };
        let scale = field.editor_display_scale.clamp(0.3, 4.0);
        if matches!(value, FieldValue::Null) {
            if !field.can_be_null {
                let font =
                    FontId::proportional((10.5 * scale * ctx.viewport.zoom).clamp(8.5, 16.0));
                let pos = pos2(screen_rect.center().x, above_y);
                above_y -= font.size + 4.0;
                ctx.painter.text(
                    pos,
                    Align2::CENTER_BOTTOM,
                    "<Value required>",
                    font,
                    t.bad.gamma_multiply(ctx.opacity),
                );
                continue;
            }
            if !field.editor_always_show {
                continue;
            }
        }

        let overlay_color = field
            .editor_display_color
            .map(|[r, g, b, a]| Color32::from_rgba_unmultiplied(r, g, b, a))
            .unwrap_or(base_color)
            .gamma_multiply(ctx.opacity);
        let metrics = LinkMetrics::for_zoom(ctx.viewport.zoom);

        match mode {
            EditorDisplayMode::Hidden
            | EditorDisplayMode::EntityTile
            | EditorDisplayMode::LevelTile => {}
            EditorDisplayMode::ValueOnly
            | EditorDisplayMode::NameAndValue
            | EditorDisplayMode::ArrayCountWithLabel
            | EditorDisplayMode::ArrayCountNoLabel => {
                if !is_selected && !field.editor_always_show && ctx.viewport.zoom < 0.75 {
                    continue;
                }
                let text = format_overlay_text(field, value, mode);
                let badges =
                    collect_field_badges(field.base_type(), value, mode, &ctx.project.defs.enums);
                if text.is_empty() && badges.is_empty() {
                    continue;
                }
                let font =
                    FontId::proportional((10.5 * scale * ctx.viewport.zoom).clamp(8.0, 18.0));
                let (pos, align) = match field.editor_display_pos {
                    EditorDisplayPos::Above => {
                        let p = pos2(screen_rect.center().x, above_y);
                        above_y -= font.size + 4.0;
                        (p, Align2::CENTER_BOTTOM)
                    }
                    EditorDisplayPos::Center => {
                        let p = pos2(
                            screen_rect.center().x,
                            screen_rect.center().y + center_offset_y,
                        );
                        center_offset_y += font.size + 4.0;
                        (p, Align2::CENTER_CENTER)
                    }
                    EditorDisplayPos::Beneath => {
                        let p = pos2(screen_rect.center().x, beneath_y);
                        beneath_y += font.size + 4.0;
                        (p, Align2::CENTER_TOP)
                    }
                };
                paint_text_with_badges(
                    ctx.painter,
                    ctx.project,
                    ctx.assets,
                    pos,
                    align,
                    &text,
                    &font,
                    t.ink_strong.gamma_multiply(ctx.opacity),
                    &badges,
                    ctx.opacity,
                );
            }
            EditorDisplayMode::RadiusPx | EditorDisplayMode::RadiusGrid => {
                let raw_val = match value {
                    FieldValue::Int(v) => *v as f32,
                    FieldValue::Float(v) => *v as f32,
                    _ => 0.0,
                };
                let px_radius = if mode == EditorDisplayMode::RadiusGrid {
                    raw_val * grid_px
                } else {
                    raw_val
                };
                let screen_r = px_radius * ctx.viewport.zoom;
                if screen_r > 1.0 {
                    let origin = entity_pivot_screen(ctx, def, entity);
                    ctx.painter
                        .circle_stroke(origin, screen_r, Stroke::new(1.2, overlay_color));
                }
            }
            EditorDisplayMode::Points
            | EditorDisplayMode::PointStar
            | EditorDisplayMode::PointPath
            | EditorDisplayMode::PointPathLoop => {
                let pts = collect_point_screens(ctx, value);
                if pts.is_empty() {
                    continue;
                }
                let origin = entity_pivot_screen(ctx, def, entity);
                let line_stroke = Stroke::new(metrics.line_width, overlay_color);

                if mode == EditorDisplayMode::PointStar {
                    for &pt in &pts {
                        paint_link_line_scaled(
                            ctx.painter,
                            origin,
                            pt,
                            field.editor_link_style,
                            line_stroke,
                            metrics.head_len,
                        );
                    }
                } else if mode == EditorDisplayMode::PointPath
                    || mode == EditorDisplayMode::PointPathLoop
                {
                    let mut prev = origin;
                    for &pt in &pts {
                        paint_link_line_scaled(
                            ctx.painter,
                            prev,
                            pt,
                            field.editor_link_style,
                            line_stroke,
                            metrics.head_len,
                        );
                        prev = pt;
                    }
                    if mode == EditorDisplayMode::PointPathLoop && pts.len() >= 2 {
                        paint_link_line_scaled(
                            ctx.painter,
                            prev,
                            origin,
                            field.editor_link_style,
                            line_stroke,
                            metrics.head_len,
                        );
                    }
                }

                for pt in pts {
                    paint_diamond_marker(ctx.painter, pt, metrics.diamond_size, overlay_color);
                }
            }
            EditorDisplayMode::RefLinkBetweenPivots | EditorDisplayMode::RefLinkBetweenCenters => {
                let targets = collect_entity_refs(value);
                let from = if mode == EditorDisplayMode::RefLinkBetweenPivots {
                    entity_pivot_screen(ctx, def, entity)
                } else {
                    screen_rect.center()
                };

                for target_id in targets {
                    let Some((target_level_id, target_level_name, target_level_world, target)) =
                        find_target_entity(ctx.project, ctx.level, target_id)
                    else {
                        continue;
                    };
                    if target_id == entity.id {
                        let r = (10.0 * ctx.viewport.zoom).clamp(6.0, 18.0);
                        ctx.painter.circle_stroke(
                            from + vec2(r, -r),
                            r,
                            Stroke::new(1.5, overlay_color),
                        );
                        continue;
                    }
                    if target_level_id != ctx.level.id {
                        // Cross-level ref: draw a short stub with a target badge instead of
                        // a line into another level's coordinate space.
                        let stub_to = from + vec2(22.0, -10.0);
                        paint_link_line_scaled(
                            ctx.painter,
                            from,
                            stub_to,
                            field.editor_link_style,
                            Stroke::new(metrics.line_width, overlay_color),
                            metrics.head_len * 0.75,
                        );
                        ctx.painter.text(
                            stub_to + vec2(4.0, 0.0),
                            egui::Align2::LEFT_CENTER,
                            format!("\u{2192} {target_level_name} #{}", target_id.0),
                            egui::FontId::proportional(10.0),
                            overlay_color,
                        );
                        continue;
                    }
                    let to = if mode == EditorDisplayMode::RefLinkBetweenPivots {
                        let t_def = ctx.project.defs.entity(target.def_id);
                        let tp = t_def.map(|d| d.pivot).unwrap_or(glam::Vec2::splat(0.5));
                        let world = target_level_world
                            + target.pos_px
                            + IVec2::new(
                                (target.size_px.x as f32 * tp.x) as i32,
                                (target.size_px.y as f32 * tp.y) as i32,
                            );
                        ctx.viewport.world_to_screen(world)
                    } else {
                        let min = ctx
                            .viewport
                            .world_to_screen(target_level_world + target.pos_px);
                        let max = ctx.viewport.world_to_screen(
                            target_level_world + target.pos_px + target.size_px.as_ivec2(),
                        );
                        Rect::from_two_pos(min, max).center()
                    };

                    paint_link_line_scaled(
                        ctx.painter,
                        from,
                        to,
                        field.editor_link_style,
                        Stroke::new(metrics.line_width, overlay_color),
                        metrics.head_len,
                    );
                }
            }
        }
    }
}

/// Zoom-scaled stroke width and arrowhead/diamond sizes shared across canvas, pick preview, and entity preview.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkMetrics {
    pub line_width: f32,
    pub head_len: f32,
    pub head_half_width: f32,
    pub diamond_size: f32,
}

impl LinkMetrics {
    /// Computes clamped zoom-scaled metrics for link lines, arrowheads, and diamond point markers.
    pub fn for_zoom(zoom: f32) -> Self {
        let line_width = (2.0 * zoom.sqrt()).clamp(2.0, 4.5);
        let head_len = (16.0 * zoom).clamp(12.0, 28.0);
        let head_half_width = head_len * 0.5;
        let diamond_size = (6.0 * zoom).clamp(5.0, 12.0);
        Self {
            line_width,
            head_len,
            head_half_width,
            diamond_size,
        }
    }
}

/// Draws an LDtk-style diamond point marker centered at `pt`.
pub fn paint_diamond_marker(painter: &Painter, pt: Pos2, size: f32, color: Color32) {
    let pts = vec![
        pos2(pt.x, pt.y - size),
        pos2(pt.x + size, pt.y),
        pos2(pt.x, pt.y + size),
        pos2(pt.x - size, pt.y),
    ];
    painter.add(egui::Shape::convex_polygon(
        pts,
        color,
        Stroke::new(1.0, Color32::BLACK),
    ));
}

fn find_target_entity<'a>(
    project: &'a mv_core::project::Project,
    current_level: &'a mv_core::level::Level,
    target_id: mv_core::id::EntityId,
) -> Option<(mv_core::id::LevelId, &'a str, IVec2, &'a EntityInstance)> {
    if let Some(ent) = current_level.entity(target_id) {
        return Some((
            current_level.id,
            current_level.name.as_str(),
            current_level.world_pos,
            ent,
        ));
    }
    for world in &project.worlds {
        for lvl in &world.levels {
            if let Some(ent) = lvl.entity(target_id) {
                return Some((lvl.id, lvl.name.as_str(), lvl.world_pos, ent));
            }
        }
    }
    None
}

fn entity_pivot_screen(ctx: &LayerRenderCtx, def: &EntityDef, entity: &EntityInstance) -> Pos2 {
    let world = ctx.level.world_pos
        + entity.pos_px
        + IVec2::new(
            (entity.size_px.x as f32 * def.pivot.x) as i32,
            (entity.size_px.y as f32 * def.pivot.y) as i32,
        );
    ctx.viewport.world_to_screen(world)
}

fn collect_point_screens(ctx: &LayerRenderCtx, value: &FieldValue) -> Vec<Pos2> {
    let grid = ctx
        .project
        .defs
        .layer(ctx.layer.def_id)
        .map(|l| l.grid_size.as_ivec2())
        .unwrap_or(IVec2::splat(16));
    let cell_to_screen = |cell: IVec2| -> Pos2 {
        let center_px = mv_core::fields::cell_to_px_center(cell, grid);
        let world_px = ctx.level.world_pos.as_vec2() + center_px;
        let screen = ctx.viewport.world_to_screen(IVec2::ZERO);
        pos2(
            screen.x + world_px.x * ctx.viewport.zoom,
            screen.y + world_px.y * ctx.viewport.zoom,
        )
    };
    match value {
        FieldValue::Point(cell) => vec![cell_to_screen(*cell)],
        FieldValue::Array(items) => items
            .iter()
            .filter_map(|item| match item {
                FieldValue::Point(cell) => Some(cell_to_screen(*cell)),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn collect_entity_refs(value: &FieldValue) -> Vec<mv_core::id::EntityId> {
    match value {
        FieldValue::EntityRef(Some(id)) => vec![*id],
        FieldValue::Array(items) => items
            .iter()
            .filter_map(|item| match item {
                FieldValue::EntityRef(Some(id)) => Some(*id),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// Paints a directional link line matching LDtk's `FieldLinkStyle` presets at 1× scale.
pub fn paint_link_line(
    painter: &Painter,
    from: Pos2,
    to: Pos2,
    style: EditorLinkStyle,
    stroke: Stroke,
) {
    let metrics = LinkMetrics::for_zoom(1.0);
    paint_link_line_scaled(painter, from, to, style, stroke, metrics.head_len);
}

/// Paints a directional link line matching LDtk's `FieldLinkStyle` presets with an explicit arrowhead length.
pub fn paint_link_line_scaled(
    painter: &Painter,
    from: Pos2,
    to: Pos2,
    style: EditorLinkStyle,
    stroke: Stroke,
    head_len: f32,
) {
    let diff = to - from;
    let len = diff.length();
    if len < 2.0 {
        return;
    }
    let dir = diff / len;
    let perp = vec2(-dir.y, dir.x);

    match style {
        EditorLinkStyle::StraightArrow => {
            painter.line_segment([from, to], stroke);
            paint_arrowhead(painter, to, dir, stroke, head_len);
        }
        EditorLinkStyle::CurvedArrow => {
            let ctrl = from + diff * 0.5 + perp * (len * 0.18).min(48.0);
            let mut prev = from;
            for i in 1..=16 {
                let u = i as f32 / 16.0;
                let inv = 1.0 - u;
                let p = pos2(
                    inv * inv * from.x + 2.0 * inv * u * ctrl.x + u * u * to.x,
                    inv * inv * from.y + 2.0 * inv * u * ctrl.y + u * u * to.y,
                );
                painter.line_segment([prev, p], stroke);
                prev = p;
            }
            let end_dir = (to - ctrl).normalized();
            paint_arrowhead(painter, to, end_dir, stroke, head_len);
        }
        EditorLinkStyle::ArrowsLine => {
            painter.line_segment([from, to], stroke);
            let mid = from + diff * 0.5;
            paint_arrowhead(painter, mid, dir, stroke, head_len);
            paint_arrowhead(painter, to, dir, stroke, head_len);
        }
        EditorLinkStyle::DashedLine => {
            let dash = 8.0;
            let gap = 5.0;
            let mut d = 0.0;
            while d < len {
                let a = from + dir * d;
                let b = from + dir * (d + dash).min(len);
                painter.line_segment([a, b], stroke);
                d += dash + gap;
            }
        }
        EditorLinkStyle::ZigZag => {
            let mid = from + diff * 0.5;
            let p1 = pos2(mid.x, from.y);
            let p2 = pos2(mid.x, to.y);
            painter.line_segment([from, p1], stroke);
            painter.line_segment([p1, p2], stroke);
            painter.line_segment([p2, to], stroke);
            paint_arrowhead(painter, to, (to - p2).normalized(), stroke, head_len);
        }
    }
}

fn paint_arrowhead(painter: &Painter, tip: Pos2, dir: egui::Vec2, stroke: Stroke, head_len: f32) {
    let perp = vec2(-dir.y, dir.x);
    let half_w = head_len * 0.5;
    let base = tip - dir * head_len;
    painter.line_segment([tip, base + perp * half_w], stroke);
    painter.line_segment([tip, base - perp * half_w], stroke);
}
