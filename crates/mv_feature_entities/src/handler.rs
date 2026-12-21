//! Layer handler for Entities layers: draws LDtk entity shapes, selection gizmos,
//! resize handles, and field editor display overlays.

use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Painter, Pos2, Rect, Stroke, StrokeKind,
};
use glam::IVec2;
use mv_canvas::theme::Tokens;
use mv_core::defs::{EntityDef, EntityRenderMode, TileRenderMode, TilesetRect};
use mv_core::fields::FieldValues;
use mv_core::layer::{LayerData, LayerKind};
use mv_core::project::Project;
use mv_ui_api::assets::AssetService;
use mv_ui_api::canvas::{CanvasTool, LayerHandler, LayerRenderCtx};

use crate::overlays::render_field_overlays;
use crate::tile_paint::paint_entity_tile;
use crate::tools::EntityCanvasTool;

/// Handler for `LayerKind::Entities`.
#[derive(Debug, Default)]
pub struct EntitiesLayerHandler;

impl EntitiesLayerHandler {
    /// Creates a new `EntitiesLayerHandler`.
    pub fn new() -> Self {
        Self
    }
}

impl LayerHandler for EntitiesLayerHandler {
    fn kind(&self) -> LayerKind {
        LayerKind::Entities
    }

    fn render(&self, ctx: &mut LayerRenderCtx) {
        if !ctx.layer.visible {
            return;
        }

        let LayerData::Entities(entities) = &ctx.layer.data else {
            return;
        };

        let t = Tokens::get(ctx.painter.ctx());
        let (visible_min, visible_max) = ctx.viewport.visible_world_bounds();
        let level_offset = ctx.level.world_pos;
        let selected_ids = ctx.selection.entities().unwrap_or_default();

        for entity in entities {
            let entity_world_min = level_offset + entity.pos_px;
            let entity_world_max =
                entity_world_min + IVec2::new(entity.size_px.x as i32, entity.size_px.y as i32);

            let def = ctx.project.defs.entity(entity.def_id);
            let is_selected = selected_ids.contains(&entity.id);

            let offscreen = entity_world_max.x < visible_min.x
                || entity_world_min.x > visible_max.x
                || entity_world_max.y < visible_min.y
                || entity_world_min.y > visible_max.y;

            let screen_rect = Rect::from_two_pos(
                ctx.viewport.world_to_screen(entity_world_min),
                ctx.viewport.world_to_screen(entity_world_max),
            );

            let rgba = def
                .map(|d| d.smart_color(&entity.fields, &ctx.project.defs.enums))
                .unwrap_or([200, 80, 200, 255]);
            let base_color = Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3]);

            if !offscreen {
                let is_transformed = entity.flip_x || entity.flip_y || entity.rotation.abs() > 0.01;
                if is_transformed {
                    render_transformed_entity(
                        ctx.painter,
                        &t,
                        ctx.project,
                        ctx.assets,
                        def,
                        entity,
                        screen_rect,
                        base_color,
                        ctx.viewport.zoom,
                        ctx.opacity,
                        ctx.is_active,
                        is_selected,
                    );
                } else {
                    render_entity_visual(
                        ctx.painter,
                        &t,
                        ctx.project,
                        ctx.assets,
                        def,
                        &entity.fields,
                        screen_rect,
                        base_color,
                        ctx.viewport.zoom,
                        ctx.opacity,
                        ctx.is_active,
                        is_selected,
                        None,
                    );
                }
                // Resize handles are hidden while rotation != 0 (resize operates in axis-aligned space).
                if is_selected && entity.rotation.abs() <= 0.01 {
                    render_selection_gizmos(ctx, &t, def, screen_rect);
                }
            }

            if let Some(def) = def {
                render_field_overlays(ctx, &t, def, entity, screen_rect, base_color, is_selected);
            }
        }
    }

    fn tools(&self) -> Vec<Box<dyn CanvasTool>> {
        vec![Box::new(EntityCanvasTool::new())]
    }
}

#[allow(clippy::too_many_arguments)]
fn render_transformed_entity(
    painter: &Painter,
    t: &Tokens,
    project: &Project,
    assets: &dyn AssetService,
    def: Option<&EntityDef>,
    entity: &mv_core::layer::EntityInstance,
    screen_rect: Rect,
    base_color: Color32,
    zoom: f32,
    opacity: f32,
    is_active: bool,
    is_selected: bool,
) {
    let hollow = def.is_some_and(|d| d.hollow);
    let fill_opacity = def.map_or(0.55, |d| {
        if hollow {
            0.0
        } else {
            d.fill_opacity.clamp(0.0, 1.0)
        }
    });
    let line_opacity = def.map_or(1.0, |d| d.line_opacity.clamp(0.0, 1.0));
    let fill = base_color.gamma_multiply(opacity * fill_opacity);
    let border = if is_selected {
        t.accent_ink
    } else if is_active {
        base_color.gamma_multiply(opacity * line_opacity)
    } else {
        t.line.gamma_multiply(opacity * line_opacity)
    };
    let stroke_w = if is_selected {
        2.0
    } else if is_active {
        1.5
    } else {
        1.0
    };
    let pivot = def.map(|d| d.pivot).unwrap_or(glam::Vec2::splat(0.5));
    let px = pivot.x.clamp(0.0, 1.0);
    let py = pivot.y.clamp(0.0, 1.0);
    let piv_s = pos2(
        screen_rect.min.x + screen_rect.width() * px,
        screen_rect.min.y + screen_rect.height() * py,
    );
    let (s, c) = entity.rotation.to_radians().sin_cos();
    let rot = |pt: Pos2| -> Pos2 {
        let dx = pt.x - piv_s.x;
        let dy = pt.y - piv_s.y;
        pos2(piv_s.x + dx * c - dy * s, piv_s.y + dx * s + dy * c)
    };
    let quad = vec![
        rot(screen_rect.left_top()),
        rot(screen_rect.right_top()),
        rot(screen_rect.right_bottom()),
        rot(screen_rect.left_bottom()),
    ];
    if fill_opacity > 0.0 {
        painter.add(egui::Shape::convex_polygon(
            quad.clone(),
            fill,
            Stroke::NONE,
        ));
    }
    if let Some(d) = def {
        if let Some(src) = d.smart_tile(&entity.fields, &project.defs.enums) {
            let ts_id = match src {
                mv_core::entity::SmartTileSource::Rect(r) => r.tileset_id,
                mv_core::entity::SmartTileSource::Ref(tr) => tr.tileset_id,
            };
            if let Some(ts) = project.defs.tileset(ts_id) {
                let resolved = match src {
                    mv_core::entity::SmartTileSource::Rect(r) => {
                        if ts.is_collection() {
                            None
                        } else {
                            assets
                                .load_texture(painter.ctx(), &ts.path)
                                .ok()
                                .map(|tex| (tex, r))
                        }
                    }
                    mv_core::entity::SmartTileSource::Ref(tr) => {
                        if let Some((path, rect)) = ts.image_source(tr.tile_id) {
                            assets
                                .load_texture(painter.ctx(), path)
                                .ok()
                                .map(|tex| (tex, rect))
                        } else if ts.is_collection() {
                            None // image was removed; draw nothing
                        } else {
                            assets
                                .load_texture(painter.ctx(), &ts.path)
                                .ok()
                                .map(|tex| {
                                    let tw = ts.tile_size.x.max(1);
                                    let th = ts.tile_size.y.max(1);
                                    let tex_w = tex.size()[0] as u32;
                                    let eff_w = tex_w.saturating_sub(ts.padding.saturating_mul(2));
                                    let cols = ((eff_w + ts.spacing) / (tw + ts.spacing)).max(1);
                                    let col = tr.tile_id % cols;
                                    let row = tr.tile_id / cols;
                                    let r = TilesetRect::new(
                                        tr.tileset_id,
                                        ts.padding + col * (tw + ts.spacing),
                                        ts.padding + row * (th + ts.spacing),
                                        tw,
                                        th,
                                    );
                                    (tex, r)
                                })
                        }
                    }
                };
                if let Some((tex, sr)) = resolved {
                    crate::tile_paint::paint_entity_tile_transformed(
                        painter,
                        &tex,
                        sr,
                        screen_rect,
                        d.tile_render_mode,
                        d.nine_slice_borders,
                        opacity * d.tile_opacity,
                        zoom,
                        d.pivot,
                        entity.flip_x,
                        entity.flip_y,
                        entity.rotation,
                    );
                }
            }
        }
    }
    if line_opacity > 0.0 || is_selected {
        painter.add(egui::Shape::closed_line(
            quad,
            Stroke::new(stroke_w, border),
        ));
    }
    render_pivot_and_label(painter, t, def, screen_rect, zoom, opacity);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render_entity_visual(
    painter: &Painter,
    t: &Tokens,
    project: &Project,
    assets: &dyn AssetService,
    def: Option<&EntityDef>,
    fields: &FieldValues,
    screen_rect: Rect,
    base_color: Color32,
    zoom: f32,
    opacity: f32,
    is_active: bool,
    is_selected: bool,
    border_override: Option<Color32>,
) {
    let hollow = def.is_some_and(|d| d.hollow);
    let fill_opacity = def.map_or(0.55, |d| {
        if hollow {
            0.0
        } else {
            d.fill_opacity.clamp(0.0, 1.0)
        }
    });
    let line_opacity = def.map_or(1.0, |d| d.line_opacity.clamp(0.0, 1.0));
    let fill = base_color.gamma_multiply(opacity * fill_opacity);
    let border = if let Some(col) = border_override {
        col
    } else if is_selected {
        t.accent_ink
    } else if is_active {
        base_color.gamma_multiply(opacity * line_opacity)
    } else {
        t.line.gamma_multiply(opacity * line_opacity)
    };
    let stroke_w = if border_override.is_some() || is_selected {
        2.0
    } else if is_active {
        1.5
    } else {
        1.0
    };
    let stroke = Stroke::new(stroke_w, border);

    let mode = def.map_or(EntityRenderMode::Rectangle, |d| d.render_mode);
    let has_smart_tile = def.is_some_and(|d| d.smart_tile(fields, &project.defs.enums).is_some());

    match mode {
        EntityRenderMode::Rectangle | EntityRenderMode::Tile => {
            if fill_opacity > 0.0 {
                painter.rect_filled(screen_rect, CornerRadius::ZERO, fill);
            }
            if let Some(def) = def {
                render_entity_tile_icon(
                    painter,
                    project,
                    assets,
                    def,
                    fields,
                    screen_rect,
                    zoom,
                    opacity,
                );
            }
            if line_opacity > 0.0 || is_selected || border_override.is_some() {
                painter.rect_stroke(screen_rect, CornerRadius::ZERO, stroke, StrokeKind::Inside);
            }
        }
        EntityRenderMode::Ellipse => {
            let center = screen_rect.center();
            let rx = screen_rect.width() * 0.5;
            let ry = screen_rect.height() * 0.5;
            const SEGS: usize = 28;
            let pts: Vec<Pos2> = (0..SEGS)
                .map(|i| {
                    let th = (i as f32 / SEGS as f32) * std::f32::consts::TAU;
                    pos2(center.x + rx * th.cos(), center.y + ry * th.sin())
                })
                .collect();
            if fill_opacity > 0.0 {
                painter.add(egui::Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
            }
            if has_smart_tile {
                if let Some(def) = def {
                    render_entity_tile_icon(
                        painter,
                        project,
                        assets,
                        def,
                        fields,
                        screen_rect,
                        zoom,
                        opacity,
                    );
                }
            }
            if line_opacity > 0.0 || is_selected || border_override.is_some() {
                painter.add(egui::Shape::closed_line(pts, stroke));
            }
        }
        EntityRenderMode::Cross => {
            if fill_opacity > 0.0 {
                painter.rect_filled(screen_rect, CornerRadius::ZERO, fill.gamma_multiply(0.35));
            }
            if has_smart_tile {
                if let Some(def) = def {
                    render_entity_tile_icon(
                        painter,
                        project,
                        assets,
                        def,
                        fields,
                        screen_rect,
                        zoom,
                        opacity,
                    );
                }
            }
            if line_opacity > 0.0 || is_selected || border_override.is_some() {
                painter.rect_stroke(
                    screen_rect,
                    CornerRadius::ZERO,
                    Stroke::new(1.0, border.gamma_multiply(0.5)),
                    StrokeKind::Inside,
                );
                painter.line_segment([screen_rect.left_top(), screen_rect.right_bottom()], stroke);
                painter.line_segment([screen_rect.right_top(), screen_rect.left_bottom()], stroke);
            }
        }
    }

    if is_selected {
        if let Some(def) = def {
            if def.render_mode == EntityRenderMode::Tile
                && def.tile_render_mode == TileRenderMode::NineSlice
            {
                let [top, right, bottom, left] = def.nine_slice_borders;
                let guide = Stroke::new(1.0, t.accent.gamma_multiply(0.65));
                if top > 0 {
                    painter.hline(
                        screen_rect.x_range(),
                        screen_rect.min.y + top as f32 * zoom,
                        guide,
                    );
                }
                if bottom > 0 {
                    painter.hline(
                        screen_rect.x_range(),
                        screen_rect.max.y - bottom as f32 * zoom,
                        guide,
                    );
                }
                if left > 0 {
                    painter.vline(
                        screen_rect.min.x + left as f32 * zoom,
                        screen_rect.y_range(),
                        guide,
                    );
                }
                if right > 0 {
                    painter.vline(
                        screen_rect.max.x - right as f32 * zoom,
                        screen_rect.y_range(),
                        guide,
                    );
                }
            }
        }
    }

    render_pivot_and_label(painter, t, def, screen_rect, zoom, opacity);
}

#[allow(clippy::too_many_arguments)]
fn render_entity_tile_icon(
    painter: &Painter,
    project: &Project,
    assets: &dyn AssetService,
    def: &EntityDef,
    fields: &FieldValues,
    screen_rect: Rect,
    zoom: f32,
    opacity: f32,
) {
    let Some(tile_src) = def.smart_tile(fields, &project.defs.enums) else {
        return;
    };
    let (tileset_id, pixel_rect_opt, tile_id_opt) = match tile_src {
        mv_core::entity::SmartTileSource::Rect(r) => (r.tileset_id, Some(r), None),
        mv_core::entity::SmartTileSource::Ref(tr) => (tr.tileset_id, None, Some(tr)),
    };
    let Some(ts) = project.defs.tileset(tileset_id) else {
        return;
    };
    let (tex, src_rect) = if let Some(r) = pixel_rect_opt {
        if ts.is_collection() {
            return;
        }
        let Ok(tex) = assets.load_texture(painter.ctx(), &ts.path) else {
            return;
        };
        let tex_size = tex.size_vec2();
        if tex_size.x <= 0.0 || tex_size.y <= 0.0 {
            return;
        }
        (tex, r)
    } else if let Some(tr) = tile_id_opt {
        if let Some((path, rect)) = ts.image_source(tr.tile_id) {
            let Ok(tex) = assets.load_texture(painter.ctx(), path) else {
                return;
            };
            let tex_size = tex.size_vec2();
            if tex_size.x <= 0.0 || tex_size.y <= 0.0 {
                return;
            }
            (tex, rect)
        } else if ts.is_collection() {
            return; // image was removed; draw nothing
        } else {
            let Ok(tex) = assets.load_texture(painter.ctx(), &ts.path) else {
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
            let col = tr.tile_id % cols;
            let row = tr.tile_id / cols;
            let r = TilesetRect::new(
                tileset_id,
                ts.padding + col * stride_x,
                ts.padding + row * stride_y,
                tw,
                th,
            );
            (tex, r)
        }
    } else {
        return;
    };

    let alpha = (opacity * def.tile_opacity).clamp(0.0, 1.0);
    paint_entity_tile(
        painter,
        &tex,
        src_rect,
        screen_rect,
        def.tile_render_mode,
        def.nine_slice_borders,
        alpha,
        zoom,
        def.pivot,
    );
}

fn render_pivot_and_label(
    painter: &Painter,
    t: &Tokens,
    def: Option<&EntityDef>,
    screen_rect: Rect,
    zoom: f32,
    opacity: f32,
) {
    let pivot = def
        .map(|d| d.pivot)
        .unwrap_or_else(|| glam::Vec2::splat(0.5));
    let pivot_screen = pos2(
        screen_rect.min.x + screen_rect.width() * pivot.x.clamp(0.0, 1.0),
        screen_rect.min.y + screen_rect.height() * pivot.y.clamp(0.0, 1.0),
    );
    painter.circle_filled(pivot_screen, 2.5, Color32::WHITE.gamma_multiply(opacity));

    let show_name = def.is_none_or(|d| d.show_name);
    if show_name && zoom >= 0.5 && screen_rect.width() >= 14.0 {
        let label = def.map(|d| d.name.as_str()).unwrap_or("Entity");
        let font = FontId::proportional((11.0 * zoom).clamp(8.0, 13.0));
        painter.text(
            screen_rect.center_top() - vec2(0.0, 3.0),
            Align2::CENTER_BOTTOM,
            label,
            font,
            t.ink_strong.gamma_multiply(opacity),
        );
    }
}

fn render_selection_gizmos(
    ctx: &LayerRenderCtx,
    t: &Tokens,
    def: Option<&EntityDef>,
    screen_rect: Rect,
) {
    ctx.painter.rect_stroke(
        screen_rect.expand(1.5),
        CornerRadius::ZERO,
        Stroke::new(1.5, t.accent),
        StrokeKind::Outside,
    );

    let rx = def.is_some_and(|d| d.resizable_x);
    let ry = def.is_some_and(|d| d.resizable_y);
    if !rx && !ry {
        return;
    }

    let handles: [(Pos2, bool); 8] = [
        (screen_rect.left_top(), rx && ry),
        (pos2(screen_rect.center().x, screen_rect.min.y), ry),
        (screen_rect.right_top(), rx && ry),
        (pos2(screen_rect.max.x, screen_rect.center().y), rx),
        (screen_rect.right_bottom(), rx && ry),
        (pos2(screen_rect.center().x, screen_rect.max.y), ry),
        (screen_rect.left_bottom(), rx && ry),
        (pos2(screen_rect.min.x, screen_rect.center().y), rx),
    ];

    for (pos, enabled) in handles {
        if enabled {
            let hr = Rect::from_center_size(pos, vec2(6.0, 6.0));
            ctx.painter.rect_filled(hr, CornerRadius::ZERO, t.accent);
            ctx.painter.rect_stroke(
                hr,
                CornerRadius::ZERO,
                Stroke::new(1.0, Color32::WHITE),
                StrokeKind::Outside,
            );
        }
    }
}
