//! Shared entity tile painter supporting all 7 LDtk `TileRenderMode` variants
//! (including `NineSlice`) and pivot-anchored `FullSize*` alignment.

use egui::{pos2, vec2, Color32, Painter, Rect, TextureHandle};
use glam::Vec2;
use mv_core::defs::{TileRenderMode, TilesetRect};

/// Paints an entity's tile texture inside `dest_rect` with optional horizontal/vertical
/// flip (UV swap) and clockwise rotation around `pivot` (Tiled parity).
#[allow(clippy::too_many_arguments)]
pub fn paint_entity_tile_transformed(
    painter: &Painter,
    tex: &TextureHandle,
    src_px: TilesetRect,
    dest_rect: Rect,
    mode: TileRenderMode,
    nine_slice: [u32; 4],
    opacity: f32,
    zoom: f32,
    pivot: Vec2,
    flip_x: bool,
    flip_y: bool,
    rotation_deg: f32,
) {
    if !flip_x && !flip_y && rotation_deg.abs() <= 0.01 {
        paint_entity_tile(
            painter, tex, src_px, dest_rect, mode, nine_slice, opacity, zoom, pivot,
        );
        return;
    }
    let tex_sz = tex.size_vec2();
    if tex_sz.x <= 0.0 || tex_sz.y <= 0.0 || src_px.w == 0 || src_px.h == 0 {
        return;
    }
    let mut u0 = src_px.x as f32 / tex_sz.x;
    let mut v0 = src_px.y as f32 / tex_sz.y;
    let mut u1 = (src_px.x + src_px.w) as f32 / tex_sz.x;
    let mut v1 = (src_px.y + src_px.h) as f32 / tex_sz.y;
    let tint = Color32::from_white_alpha((opacity.clamp(0.0, 1.0) * 255.0).round() as u8);
    let p = pivot.clamp(Vec2::ZERO, Vec2::ONE);
    let pivot_s = pos2(
        dest_rect.min.x + dest_rect.width() * p.x,
        dest_rect.min.y + dest_rect.height() * p.y,
    );
    let rad = rotation_deg.to_radians();
    let (s, c) = rad.sin_cos();
    let rot = |pt: egui::Pos2| -> egui::Pos2 {
        let dx = pt.x - pivot_s.x;
        let dy = pt.y - pivot_s.y;
        pos2(pivot_s.x + dx * c - dy * s, pivot_s.y + dx * s + dy * c)
    };
    let push_quad = |mesh: &mut egui::Mesh, r: Rect, qu0: f32, qv0: f32, qu1: f32, qv1: f32| {
        let base = mesh.vertices.len() as u32;
        mesh.vertices.push(egui::epaint::Vertex {
            pos: rot(r.left_top()),
            uv: pos2(qu0, qv0),
            color: tint,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: rot(r.right_top()),
            uv: pos2(qu1, qv0),
            color: tint,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: rot(r.right_bottom()),
            uv: pos2(qu1, qv1),
            color: tint,
        });
        mesh.vertices.push(egui::epaint::Vertex {
            pos: rot(r.left_bottom()),
            uv: pos2(qu0, qv1),
            color: tint,
        });
        mesh.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    };

    let mut mesh = egui::Mesh::with_texture(tex.id());
    if mode == TileRenderMode::NineSlice {
        let [top_px, right_px, bottom_px, left_px] = nine_slice;
        let sw = src_px.w as f32;
        let sh = src_px.h as f32;
        let (sl, sr) = if flip_x {
            (right_px as f32, left_px as f32)
        } else {
            (left_px as f32, right_px as f32)
        };
        let (st, sb) = if flip_y {
            (bottom_px as f32, top_px as f32)
        } else {
            (top_px as f32, bottom_px as f32)
        };
        let l = sl.min(sw * 0.49);
        let r = sr.min(sw * 0.49);
        let t_px = st.min(sh * 0.49);
        let b = sb.min(sh * 0.49);
        let dl = (l * zoom).min(dest_rect.width() * 0.49);
        let dr = (r * zoom).min(dest_rect.width() * 0.49);
        let dt = (t_px * zoom).min(dest_rect.height() * 0.49);
        let db = (b * zoom).min(dest_rect.height() * 0.49);
        let xs = [
            dest_rect.min.x,
            dest_rect.min.x + dl,
            dest_rect.max.x - dr,
            dest_rect.max.x,
        ];
        let ys = [
            dest_rect.min.y,
            dest_rect.min.y + dt,
            dest_rect.max.y - db,
            dest_rect.max.y,
        ];
        let us = if flip_x {
            [u1, u1 - l / tex_sz.x, u0 + r / tex_sz.x, u0]
        } else {
            [u0, u0 + l / tex_sz.x, u1 - r / tex_sz.x, u1]
        };
        let vs = if flip_y {
            [v1, v1 - t_px / tex_sz.y, v0 + b / tex_sz.y, v0]
        } else {
            [v0, v0 + t_px / tex_sz.y, v1 - b / tex_sz.y, v1]
        };
        for row in 0..3 {
            for col in 0..3 {
                let sub_dest =
                    Rect::from_min_max(pos2(xs[col], ys[row]), pos2(xs[col + 1], ys[row + 1]));
                if sub_dest.width() <= 0.0 || sub_dest.height() <= 0.0 {
                    continue;
                }
                push_quad(
                    &mut mesh,
                    sub_dest,
                    us[col],
                    vs[row],
                    us[col + 1],
                    vs[row + 1],
                );
            }
        }
    } else {
        if flip_x {
            std::mem::swap(&mut u0, &mut u1);
        }
        if flip_y {
            std::mem::swap(&mut v0, &mut v1);
        }
        push_quad(&mut mesh, dest_rect, u0, v0, u1, v1);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// Paints an entity's tile texture inside `dest_rect` according to [`TileRenderMode`].
#[allow(clippy::too_many_arguments)]
pub fn paint_entity_tile(
    painter: &Painter,
    tex: &TextureHandle,
    src_px: TilesetRect,
    dest_rect: Rect,
    mode: TileRenderMode,
    nine_slice: [u32; 4],
    opacity: f32,
    zoom: f32,
    pivot: Vec2,
) {
    let tex_sz = tex.size_vec2();
    if tex_sz.x <= 0.0 || tex_sz.y <= 0.0 || src_px.w == 0 || src_px.h == 0 {
        return;
    }

    let u0 = src_px.x as f32 / tex_sz.x;
    let v0 = src_px.y as f32 / tex_sz.y;
    let u1 = (src_px.x + src_px.w) as f32 / tex_sz.x;
    let v1 = (src_px.y + src_px.h) as f32 / tex_sz.y;
    let full_uv = Rect::from_min_max(pos2(u0, v0), pos2(u1, v1));
    let tint = Color32::from_white_alpha((opacity.clamp(0.0, 1.0) * 255.0).round() as u8);
    let px = pivot.x.clamp(0.0, 1.0);
    let py = pivot.y.clamp(0.0, 1.0);

    match mode {
        TileRenderMode::Stretch => {
            painter.image(tex.id(), dest_rect, full_uv, tint);
        }
        TileRenderMode::FitInside => {
            let aspect = src_px.w as f32 / src_px.h as f32;
            let dest_aspect = dest_rect.width() / dest_rect.height().max(1.0);
            let fitted = if dest_aspect > aspect {
                let w = dest_rect.height() * aspect;
                Rect::from_center_size(dest_rect.center(), vec2(w, dest_rect.height()))
            } else {
                let h = dest_rect.width() / aspect.max(0.001);
                Rect::from_center_size(dest_rect.center(), vec2(dest_rect.width(), h))
            };
            painter.image(tex.id(), fitted, full_uv, tint);
        }
        TileRenderMode::Cover => {
            let clipped = painter.with_clip_rect(dest_rect);
            let aspect = src_px.w as f32 / src_px.h as f32;
            let dest_aspect = dest_rect.width() / dest_rect.height().max(1.0);
            let covered = if dest_aspect > aspect {
                let h = dest_rect.width() / aspect.max(0.001);
                Rect::from_center_size(dest_rect.center(), vec2(dest_rect.width(), h))
            } else {
                let w = dest_rect.height() * aspect;
                Rect::from_center_size(dest_rect.center(), vec2(w, dest_rect.height()))
            };
            clipped.image(tex.id(), covered, full_uv, tint);
        }
        TileRenderMode::FullSizeUncropped => {
            let native_size = vec2(src_px.w as f32 * zoom, src_px.h as f32 * zoom);
            let min = pos2(
                dest_rect.min.x + dest_rect.width() * px - native_size.x * px,
                dest_rect.min.y + dest_rect.height() * py - native_size.y * py,
            );
            let native = Rect::from_min_size(min, native_size);
            painter.image(tex.id(), native, full_uv, tint);
        }
        TileRenderMode::FullSizeCropped => {
            let clipped = painter.with_clip_rect(dest_rect);
            let native_size = vec2(src_px.w as f32 * zoom, src_px.h as f32 * zoom);
            let min = pos2(
                dest_rect.min.x + dest_rect.width() * px - native_size.x * px,
                dest_rect.min.y + dest_rect.height() * py - native_size.y * py,
            );
            let native = Rect::from_min_size(min, native_size);
            clipped.image(tex.id(), native, full_uv, tint);
        }
        TileRenderMode::Repeat => {
            let clipped = painter.with_clip_rect(dest_rect);
            let step_x = (src_px.w as f32 * zoom).max(4.0);
            let step_y = (src_px.h as f32 * zoom).max(4.0);
            let cols = (dest_rect.width() / step_x).ceil() as usize;
            let rows = (dest_rect.height() / step_y).ceil() as usize;
            for r in 0..rows.min(64) {
                for c in 0..cols.min(64) {
                    let tile_dest = Rect::from_min_size(
                        pos2(
                            dest_rect.min.x + c as f32 * step_x,
                            dest_rect.min.y + r as f32 * step_y,
                        ),
                        vec2(step_x, step_y),
                    );
                    clipped.image(tex.id(), tile_dest, full_uv, tint);
                }
            }
        }
        TileRenderMode::NineSlice => {
            let [top_px, right_px, bottom_px, left_px] = nine_slice;
            let sw = src_px.w as f32;
            let sh = src_px.h as f32;
            let l = (left_px as f32).min(sw * 0.49);
            let r = (right_px as f32).min(sw * 0.49);
            let t_px = (top_px as f32).min(sh * 0.49);
            let b = (bottom_px as f32).min(sh * 0.49);
            let dl = (l * zoom).min(dest_rect.width() * 0.49);
            let dr = (r * zoom).min(dest_rect.width() * 0.49);
            let dt = (t_px * zoom).min(dest_rect.height() * 0.49);
            let db = (b * zoom).min(dest_rect.height() * 0.49);
            let xs = [
                dest_rect.min.x,
                dest_rect.min.x + dl,
                dest_rect.max.x - dr,
                dest_rect.max.x,
            ];
            let ys = [
                dest_rect.min.y,
                dest_rect.min.y + dt,
                dest_rect.max.y - db,
                dest_rect.max.y,
            ];
            let us = [u0, u0 + l / tex_sz.x, u1 - r / tex_sz.x, u1];
            let vs = [v0, v0 + t_px / tex_sz.y, v1 - b / tex_sz.y, v1];
            for row in 0..3 {
                for col in 0..3 {
                    let sub_dest =
                        Rect::from_min_max(pos2(xs[col], ys[row]), pos2(xs[col + 1], ys[row + 1]));
                    if sub_dest.width() <= 0.0 || sub_dest.height() <= 0.0 {
                        continue;
                    }
                    let sub_uv =
                        Rect::from_min_max(pos2(us[col], vs[row]), pos2(us[col + 1], vs[row + 1]));
                    painter.image(tex.id(), sub_dest, sub_uv, tint);
                }
            }
        }
    }
}
