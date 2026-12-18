//! Shared canvas field overlay rendering (text + enum/color badges + level smart color)
//! usable by Entity, Level, and World canvases without cross-feature dependencies.

use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Stroke};
use mv_core::defs::TilesetDef;
use mv_core::entity::extract_smart_color_from_value;
use mv_core::fields::{EditorDisplayMode, EditorDisplayPos, FieldDef, FieldType, FieldValue};
use mv_core::layer::TileRef;
use mv_core::level::Level;
use mv_core::project::Project;
use mv_ui_api::assets::AssetService;

use crate::theme::Tokens;

/// Visual badge rendered next to an overlay label (`Enum` bound tile or `Color` swatch).
#[derive(Clone, Copy)]
pub enum OverlayBadge {
    Tile(TileRef),
    Color(Color32),
}

/// Collects bound-tile or color badges for `value` under `mode`.
pub fn collect_field_badges(
    base: &FieldType,
    value: &FieldValue,
    mode: EditorDisplayMode,
    enums: &[mv_core::defs::EnumDef],
) -> Vec<OverlayBadge> {
    if !matches!(
        mode,
        EditorDisplayMode::ValueOnly | EditorDisplayMode::NameAndValue
    ) {
        return Vec::new();
    }
    match base {
        FieldType::Color => match value {
            FieldValue::Color(c) => {
                vec![OverlayBadge::Color(Color32::from_rgba_unmultiplied(
                    c[0], c[1], c[2], c[3],
                ))]
            }
            FieldValue::Array(items) => items
                .iter()
                .filter_map(|v| match v {
                    FieldValue::Color(c) => Some(OverlayBadge::Color(
                        Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]),
                    )),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        },
        FieldType::Enum(eid) => {
            let lookup = |id: &str| {
                enums
                    .iter()
                    .find(|e| e.id == *eid)
                    .and_then(|e| e.value(id))
                    .map(|v| {
                        if let Some(tile) = v.tile {
                            OverlayBadge::Tile(tile)
                        } else {
                            OverlayBadge::Color(Color32::from_rgba_unmultiplied(
                                v.color[0], v.color[1], v.color[2], v.color[3],
                            ))
                        }
                    })
            };
            match value {
                FieldValue::Enum(id) => lookup(id).into_iter().collect(),
                FieldValue::Array(items) => items
                    .iter()
                    .filter_map(|v| match v {
                        FieldValue::Enum(id) => lookup(id),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            }
        }
        _ => Vec::new(),
    }
}

/// Paints `text` with optional left-aligned `badges` centered around `pos` (never overlapping).
#[allow(clippy::too_many_arguments)]
pub fn paint_text_with_badges(
    painter: &Painter,
    project: &Project,
    assets: &dyn AssetService,
    pos: Pos2,
    align: Align2,
    text: &str,
    font: &FontId,
    ink: Color32,
    badges: &[OverlayBadge],
    opacity: f32,
) {
    let galley =
        (!text.is_empty()).then(|| painter.layout_no_wrap(text.to_string(), font.clone(), ink));
    let text_w = galley.as_ref().map_or(0.0, |g| g.size().x);
    let text_h = galley.as_ref().map_or(font.size, |g| g.size().y);
    let badge_sz = (font.size + 2.0).clamp(10.0, 18.0);
    let badge_gap = 3.0;
    let badges_w = if badges.is_empty() {
        0.0
    } else {
        badges.len() as f32 * badge_sz + (badges.len() - 1) as f32 * badge_gap
    };
    let text_gap = if !badges.is_empty() && !text.is_empty() {
        4.0
    } else {
        0.0
    };
    let total_w = badges_w + text_gap + text_w;
    let row_h = text_h.max(badge_sz);
    let start_x = pos.x - total_w * 0.5;
    let top_y = match align {
        Align2::CENTER_BOTTOM => pos.y - row_h,
        Align2::CENTER_TOP => pos.y,
        _ => pos.y - row_h * 0.5,
    };
    let center_y = top_y + row_h * 0.5;

    let mut cur_x = start_x;
    for badge in badges {
        let rect = Rect::from_center_size(
            pos2(cur_x + badge_sz * 0.5, center_y),
            vec2(badge_sz, badge_sz),
        );
        match badge {
            OverlayBadge::Tile(tile_ref) => {
                let mut painted = false;
                if let Some(ts) = project.defs.tileset(tile_ref.tileset_id) {
                    if let Ok(tex) = assets.load_texture(painter.ctx(), &ts.path) {
                        let tex_sz = tex.size_vec2();
                        if let Some(uv) = tile_ref_uv(ts, tile_ref.tile_id, tex_sz) {
                            let tint = Color32::from_white_alpha(
                                (opacity.clamp(0.0, 1.0) * 255.0).round() as u8,
                            );
                            painter.image(tex.id(), rect, uv, tint);
                            painted = true;
                        }
                    }
                }
                if !painted {
                    painter.circle_filled(rect.center(), badge_sz * 0.35, Color32::GRAY);
                }
            }
            OverlayBadge::Color(c) => {
                let r = (badge_sz * 0.38).clamp(3.0, 7.0);
                painter.circle_filled(rect.center(), r, c.gamma_multiply(opacity));
                painter.circle_stroke(
                    rect.center(),
                    r,
                    Stroke::new(1.0, Color32::BLACK.gamma_multiply(opacity)),
                );
            }
        }
        cur_x += badge_sz + badge_gap;
    }

    if let Some(galley) = galley {
        let tx = cur_x
            + if badges.is_empty() {
                0.0
            } else {
                text_gap - badge_gap
            };
        let ty = center_y - galley.size().y * 0.5;
        painter.galley(pos2(tx, ty), galley, ink);
    }
}

/// Computes a Level's smart override color from `Definitions::level_fields` marked
/// `use_for_smart_color`, if any yields a valid color.
pub fn level_smart_color(project: &Project, level: &Level) -> Option<Color32> {
    for field in &project.defs.level_fields {
        if !field.use_for_smart_color {
            continue;
        }
        let fallback_val;
        let value = if let Some(v) = level
            .fields
            .get(&field.name)
            .or(field.default_value.as_ref())
        {
            v
        } else if !field.can_be_null {
            fallback_val = default_fallback_value(field, &project.defs.enums);
            &fallback_val
        } else {
            continue;
        };
        if let Some(rgba) =
            extract_smart_color_from_value(value, field.base_type(), &project.defs.enums)
        {
            return Some(Color32::from_rgba_unmultiplied(
                rgba[0], rgba[1], rgba[2], rgba[3],
            ));
        }
    }
    None
}

/// Renders custom field overlays on a Level (used by both Level Canvas and World Canvas).
#[allow(clippy::too_many_arguments)]
pub fn render_level_field_overlays(
    painter: &Painter,
    project: &Project,
    assets: &dyn AssetService,
    level: &Level,
    screen_rect: Rect,
    zoom: f32,
    opacity: f32,
    world_view: bool,
) {
    if project.defs.level_fields.is_empty() {
        return;
    }
    let t = Tokens::get(painter.ctx());
    let mut above_y = screen_rect.min.y - 4.0;
    let mut beneath_y = screen_rect.max.y + 4.0;
    let mut center_offset_y = 0.0_f32;

    for field in &project.defs.level_fields {
        let mode = field.editor_display_mode;
        if mode == EditorDisplayMode::Hidden {
            continue;
        }
        if world_view && !field.editor_show_in_world {
            continue;
        }
        if !world_view && !field.editor_always_show && zoom < 0.35 {
            continue;
        }
        let fallback_val;
        let value = if let Some(v) = level
            .fields
            .get(&field.name)
            .or(field.default_value.as_ref())
        {
            v
        } else if !field.can_be_null {
            fallback_val = default_fallback_value(field, &project.defs.enums);
            &fallback_val
        } else {
            continue;
        };
        if matches!(value, FieldValue::Null) && !field.editor_always_show {
            continue;
        }

        let scale = field.editor_display_scale.clamp(0.3, 4.0);
        match mode {
            EditorDisplayMode::ValueOnly
            | EditorDisplayMode::NameAndValue
            | EditorDisplayMode::ArrayCountWithLabel
            | EditorDisplayMode::ArrayCountNoLabel => {
                let text = format_level_overlay_text(field, value, mode);
                let badges =
                    collect_field_badges(field.base_type(), value, mode, &project.defs.enums);
                if text.is_empty() && badges.is_empty() {
                    continue;
                }
                let font =
                    FontId::proportional((11.5 * scale * zoom.clamp(0.6, 1.5)).clamp(9.0, 18.0));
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
                    painter,
                    project,
                    assets,
                    pos,
                    align,
                    &text,
                    &font,
                    t.ink_strong.gamma_multiply(opacity),
                    &badges,
                    opacity,
                );
            }
            _ => {}
        }
    }
}

fn tile_ref_uv(ts: &TilesetDef, tile_id: u32, tex_sz: egui::Vec2) -> Option<Rect> {
    if tex_sz.x <= 0.0 || tex_sz.y <= 0.0 {
        return None;
    }
    let tw = ts.tile_size.x.max(1);
    let th = ts.tile_size.y.max(1);
    let stride_x = tw + ts.spacing;
    let stride_y = th + ts.spacing;
    let eff_w = (tex_sz.x as u32).saturating_sub(ts.padding * 2);
    let cols = (eff_w + ts.spacing)
        .checked_div(stride_x)
        .unwrap_or(1)
        .max(1);
    let col = tile_id % cols;
    let row = tile_id / cols;
    let px = (ts.padding + col * stride_x) as f32;
    let py = (ts.padding + row * stride_y) as f32;
    Some(Rect::from_min_max(
        pos2(px / tex_sz.x, py / tex_sz.y),
        pos2((px + tw as f32) / tex_sz.x, (py + th as f32) / tex_sz.y),
    ))
}

fn default_fallback_value(field: &FieldDef, enums: &[mv_core::defs::EnumDef]) -> FieldValue {
    if field.is_array() {
        return FieldValue::Array(Vec::new());
    }
    match &field.field_type {
        FieldType::Int => FieldValue::Int(0),
        FieldType::Float => FieldValue::Float(0.0),
        FieldType::Bool => FieldValue::Bool(false),
        FieldType::String => FieldValue::String(String::new()),
        FieldType::Multilines => FieldValue::Multilines(String::new()),
        FieldType::Color => FieldValue::Color([255, 255, 255, 255]),
        FieldType::Enum(id) => {
            let first = enums
                .iter()
                .find(|e| e.id == *id)
                .and_then(|e| e.values.first())
                .map(|v| v.id.clone())
                .unwrap_or_default();
            FieldValue::Enum(first)
        }
        FieldType::Point => FieldValue::Point(Default::default()),
        FieldType::EntityRef => FieldValue::EntityRef(None),
        FieldType::FilePath => FieldValue::FilePath(String::new()),
        FieldType::Tile => FieldValue::Tile(None),
        FieldType::Array(_) => FieldValue::Array(Vec::new()),
    }
}

fn format_level_overlay_text(
    field: &FieldDef,
    value: &FieldValue,
    mode: EditorDisplayMode,
) -> String {
    match mode {
        EditorDisplayMode::ArrayCountWithLabel => {
            let n = match value {
                FieldValue::Array(v) => v.len(),
                _ => 0,
            };
            format!("{}: {n} value(s)", field.name)
        }
        EditorDisplayMode::ArrayCountNoLabel => {
            let n = match value {
                FieldValue::Array(v) => v.len(),
                _ => 0,
            };
            format!("{n} value(s)")
        }
        EditorDisplayMode::ValueOnly | EditorDisplayMode::NameAndValue => {
            if matches!(field.base_type(), FieldType::Bool)
                && mode == EditorDisplayMode::ValueOnly
                && !field.is_array()
            {
                if let FieldValue::Bool(b) = value {
                    return format!("{}{}", if *b { "+" } else { "-" }, field.name);
                }
            }
            if matches!(field.base_type(), FieldType::Color) {
                return if mode == EditorDisplayMode::NameAndValue {
                    format!("{} =", field.name)
                } else {
                    String::new()
                };
            }
            let mut raw = format_value_compact(value);
            if field.editor_cut_long_values {
                if let Some(nl) = raw.find('\n') {
                    raw.truncate(nl);
                    raw.push_str("...");
                } else if raw.chars().count() > 28 {
                    let s: String = raw.chars().take(25).collect();
                    raw = format!("{s}...");
                }
            }
            if matches!(field.base_type(), FieldType::Int | FieldType::Float) {
                if let Some(ref p) = field.editor_text_prefix {
                    raw = format!("{p}{raw}");
                }
                if let Some(ref s) = field.editor_text_suffix {
                    raw.push_str(s);
                }
            }
            if mode == EditorDisplayMode::NameAndValue {
                format!("{} = {raw}", field.name)
            } else {
                raw
            }
        }
        _ => String::new(),
    }
}

fn format_value_compact(value: &FieldValue) -> String {
    match value {
        FieldValue::Null => "null".to_string(),
        FieldValue::Int(n) => n.to_string(),
        FieldValue::Float(f) => format!("{f:.2}"),
        FieldValue::Bool(b) => b.to_string(),
        FieldValue::String(s) | FieldValue::Multilines(s) | FieldValue::FilePath(s) => s.clone(),
        FieldValue::Enum(id) => id.clone(),
        FieldValue::Color(c) => format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]),
        FieldValue::Point(p) => format!("({},{})", p.x, p.y),
        FieldValue::EntityRef(Some(id)) => format!("#{}", id.0),
        FieldValue::EntityRef(None) => "none".to_string(),
        FieldValue::Tile(Some(r)) => format!("{}x{}", r.w, r.h),
        FieldValue::Tile(None) => "none".to_string(),
        FieldValue::Array(items) => items
            .iter()
            .map(format_value_compact)
            .collect::<Vec<_>>()
            .join(", "),
    }
}
