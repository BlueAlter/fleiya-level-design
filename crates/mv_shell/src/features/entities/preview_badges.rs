//! Stacked badge/swatch/mini-tile overlays and tile/ellipse painters for Entity Live Preview.

use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, TextureHandle, Ui};
use mv_canvas::theme::Tokens;
use mv_core::defs::{EntityDef, SmartTileSource, TileRenderMode, TilesetDef, TilesetRect};
use mv_core::fields::{
    EditorDisplayMode, EditorDisplayPos, FieldDef, FieldType, FieldValue, FieldValues,
};
use mv_core::layer::TileRef;
use mv_feature_entities::{format_overlay_text, paint_entity_tile};
use mv_ui_api::AssetService;

use crate::features::editor::shell_app::ShellApp;

/// Resolves a [`TileRef`] into a pixel [`TilesetRect`] using loaded texture dimensions when available.
pub fn resolve_tile_ref_rect(
    tile_ref: TileRef,
    ts: &TilesetDef,
    tex: Option<&TextureHandle>,
) -> TilesetRect {
    let tw = ts.tile_size.x.max(1);
    let th = ts.tile_size.y.max(1);
    let cols = tex
        .map(|t| {
            let img_w = t.size()[0] as u32;
            let eff_w = img_w.saturating_sub(ts.padding * 2);
            (eff_w + ts.spacing)
                .checked_div(tw + ts.spacing)
                .unwrap_or(1)
                .max(1)
        })
        .unwrap_or(1);
    let col = tile_ref.tile_id % cols;
    let row = tile_ref.tile_id / cols;
    TilesetRect::new(
        ts.id,
        ts.padding + col * (tw + ts.spacing),
        ts.padding + row * (th + ts.spacing),
        tw,
        th,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_preview_field_badges(
    app: &ShellApp,
    ui: &Ui,
    painter: &Painter,
    t: &Tokens,
    ent_rect: Rect,
    mut above_y: f32,
    def: &EntityDef,
    sample_values: &FieldValues,
    base_color: Color32,
) {
    let mut beneath_y = ent_rect.max.y + 4.0;
    let mut center_offset_y = 0.0_f32;
    let text_color = base_color.lerp_to_gamma(t.ink_strong, 0.55);

    for field in &def.fields {
        let mode = field.editor_display_mode;
        if !matches!(
            mode,
            EditorDisplayMode::ValueOnly
                | EditorDisplayMode::NameAndValue
                | EditorDisplayMode::ArrayCountWithLabel
                | EditorDisplayMode::ArrayCountNoLabel
        ) {
            continue;
        }
        let Some(value) = sample_values.get(&field.name) else {
            continue;
        };

        let scale = field.editor_display_scale.clamp(0.5, 2.5);
        let font_sz = (10.0 * scale).clamp(8.0, 15.0);
        let text = format_overlay_text(field, value, mode);
        let swatch_colors = preview_swatch_colors(field, value);
        let tile_thumbs = preview_tile_rects(field, value, &app.project.defs.enums);

        let (pos, align) = match field.editor_display_pos {
            EditorDisplayPos::Above => {
                let p = pos2(ent_rect.center().x, above_y);
                above_y -= font_sz + 3.0;
                (p, Align2::CENTER_BOTTOM)
            }
            EditorDisplayPos::Center => {
                let p = pos2(ent_rect.center().x, ent_rect.center().y + center_offset_y);
                center_offset_y += font_sz + 2.0;
                (p, Align2::CENTER_CENTER)
            }
            EditorDisplayPos::Beneath => {
                let p = pos2(ent_rect.center().x, beneath_y);
                beneath_y += font_sz + 3.0;
                (p, Align2::CENTER_TOP)
            }
        };

        if !swatch_colors.is_empty() {
            let r = (4.5 * scale).clamp(3.0, 7.0);
            let cy = match align {
                Align2::CENTER_BOTTOM => pos.y - r,
                Align2::CENTER_TOP => pos.y + r,
                _ => pos.y,
            };
            let label_shift = if text.is_empty() { 0.0 } else { 18.0 };
            if !text.is_empty() {
                painter.text(
                    pos2(pos.x - swatch_colors.len() as f32 * (r + 1.0), pos.y),
                    Align2::RIGHT_CENTER,
                    &text,
                    FontId::proportional(font_sz),
                    text_color,
                );
            }
            let start_x = pos.x + label_shift * 0.5 - (swatch_colors.len() as f32 * r);
            for (i, c) in swatch_colors.iter().take(4).enumerate() {
                let center = pos2(start_x + i as f32 * (r * 2.2), cy);
                painter.circle_filled(center, r, *c);
                painter.circle_stroke(center, r, Stroke::new(1.0, Color32::BLACK));
            }
            continue;
        }

        if !tile_thumbs.is_empty()
            && matches!(
                mode,
                EditorDisplayMode::ValueOnly | EditorDisplayMode::NameAndValue
            )
        {
            let icon_sz = (14.0 * scale).clamp(10.0, 20.0);
            let cy = match align {
                Align2::CENTER_BOTTOM => pos.y - icon_sz * 0.5,
                Align2::CENTER_TOP => pos.y + icon_sz * 0.5,
                _ => pos.y,
            };
            let mut rendered_any = false;
            let count = tile_thumbs.len().min(3);
            let start_x = pos.x - (count as f32 * (icon_sz + 2.0)) * 0.5 + icon_sz * 0.5;
            for (i, src) in tile_thumbs.iter().take(3).enumerate() {
                let icon_rect = Rect::from_center_size(
                    pos2(start_x + i as f32 * (icon_sz + 2.0), cy),
                    vec2(icon_sz, icon_sz),
                );
                let ts_id = match src {
                    SmartTileSource::Rect(r) => r.tileset_id,
                    SmartTileSource::Ref(tr) => tr.tileset_id,
                };
                if let Some(ts) = app.project.defs.tileset(ts_id) {
                    let resolved = match src {
                        SmartTileSource::Rect(r) => (!ts.is_collection())
                            .then(|| {
                                app.assets
                                    .load_texture(ui.ctx(), &ts.path)
                                    .ok()
                                    .map(|t| (t, *r))
                            })
                            .flatten(),
                        SmartTileSource::Ref(tr) => {
                            if let Some((path, rect)) = ts.image_source(tr.tile_id) {
                                app.assets
                                    .load_texture(ui.ctx(), path)
                                    .ok()
                                    .map(|t| (t, rect))
                            } else if ts.is_collection() {
                                None
                            } else {
                                app.assets.load_texture(ui.ctx(), &ts.path).ok().map(|t| {
                                    let r = resolve_tile_ref_rect(*tr, ts, Some(&t));
                                    (t, r)
                                })
                            }
                        }
                    };
                    if let Some((tex, px_rect)) = resolved {
                        paint_entity_tile(
                            painter,
                            &tex,
                            px_rect,
                            icon_rect,
                            TileRenderMode::FitInside,
                            [0; 4],
                            1.0,
                            1.0,
                            glam::Vec2::splat(0.5),
                        );
                        rendered_any = true;
                    }
                }
            }
            if rendered_any {
                if mode == EditorDisplayMode::NameAndValue {
                    painter.text(
                        pos2(start_x - icon_sz * 0.5 - 4.0, cy),
                        Align2::RIGHT_CENTER,
                        format!("{} =", field.name),
                        FontId::proportional(font_sz),
                        text_color,
                    );
                }
                continue;
            }
        }

        if !text.is_empty() {
            painter.text(pos, align, text, FontId::proportional(font_sz), text_color);
        }
    }
}

fn preview_swatch_colors(field: &FieldDef, value: &FieldValue) -> Vec<Color32> {
    if !matches!(field.base_type(), FieldType::Color) {
        return Vec::new();
    }
    match value {
        FieldValue::Color(c) => vec![Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])],
        FieldValue::Array(items) => items
            .iter()
            .filter_map(|v| match v {
                FieldValue::Color(c) => {
                    Some(Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]))
                }
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn preview_tile_rects(
    field: &FieldDef,
    value: &FieldValue,
    enums: &[mv_core::defs::EnumDef],
) -> Vec<SmartTileSource> {
    match (field.base_type(), value) {
        (FieldType::Tile, FieldValue::Tile(Some(r))) => vec![SmartTileSource::Rect(*r)],
        (FieldType::Tile, FieldValue::Array(items)) => items
            .iter()
            .filter_map(|v| match v {
                FieldValue::Tile(Some(r)) => Some(SmartTileSource::Rect(*r)),
                _ => None,
            })
            .collect(),
        (FieldType::Enum(eid), FieldValue::Enum(id)) => enums
            .iter()
            .find(|e| e.id == *eid)
            .and_then(|e| e.value(id))
            .and_then(|v| v.tile)
            .into_iter()
            .map(SmartTileSource::Ref)
            .collect(),
        (FieldType::Enum(eid), FieldValue::Array(items)) => items
            .iter()
            .filter_map(|v| match v {
                FieldValue::Enum(id) => enums
                    .iter()
                    .find(|e| e.id == *eid)
                    .and_then(|e| e.value(id))
                    .and_then(|vd| vd.tile)
                    .map(SmartTileSource::Ref),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

pub(crate) fn paint_ellipse(painter: &Painter, rect: Rect, fill: Color32, stroke: Stroke) {
    let center = rect.center();
    let rx = rect.width() * 0.5;
    let ry = rect.height() * 0.5;
    const SEGMENTS: usize = 32;
    let pts: Vec<Pos2> = (0..SEGMENTS)
        .map(|i| {
            let theta = (i as f32 / SEGMENTS as f32) * std::f32::consts::TAU;
            pos2(center.x + rx * theta.cos(), center.y + ry * theta.sin())
        })
        .collect();
    painter.add(egui::Shape::convex_polygon(pts.clone(), fill, Stroke::NONE));
    painter.add(egui::Shape::closed_line(pts, stroke));
}
