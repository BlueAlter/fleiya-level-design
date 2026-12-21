//! Floating bottom-left animation preview card inside the TILE ATLAS viewport.

use egui::{
    vec2, Align2, CornerRadius, CursorIcon, FontId, Id, Order, Pos2, Rect, Sense, Stroke,
    StrokeKind, Ui,
};
use mv_canvas::theme::Tokens;
use mv_core::defs::TilesetDef;
use mv_core::layer::TileRef;
use mv_core::project::Project;
use mv_ui_api::AssetService;

use super::right_panel::paint_tile_thumbnail;
use super::state::TilesetViewState;

const DEFAULT_PREVIEW_THUMB_SIZE: f32 = 44.0;
const MIN_PREVIEW_THUMB_SIZE: f32 = 32.0;
const MAX_PREVIEW_THUMB_SIZE: f32 = 256.0;

/// Renders the floating, resizable animation preview card at the bottom-left corner of the atlas viewport.
pub fn render_animation_preview_card(
    ui: &mut Ui,
    t: &Tokens,
    viewport_rect: Rect,
    tileset: &TilesetDef,
    project: &Project,
    assets: &dyn AssetService,
    state: &TilesetViewState,
) {
    if !state.show_animation_preview {
        return;
    }

    // Determine target anchor to preview: selected anchor, or first available animation
    let active_anchor_id = state
        .selected_animation_anchor
        .or_else(|| tileset.animations.keys().next().copied());

    let Some(anchor_id) = active_anchor_id else {
        return;
    };

    let Some(anim) = tileset.animations.get(&anchor_id) else {
        return;
    };

    if anim.frames.is_empty() {
        return;
    }

    // Request continuous repaint while animation is playing for smooth playback
    if state.is_animation_playing {
        ui.ctx().request_repaint();
    }

    let active_frame_tile = state.active_animation_frame(tileset, anchor_id);
    let frame_index = anim
        .frames
        .iter()
        .position(|&f| f == active_frame_tile)
        .unwrap_or(0);

    let size_id = Id::new("tileset_anim_preview_thumb_size");
    let max_thumb_by_viewport = (viewport_rect.width().min(viewport_rect.height()) - 68.0)
        .clamp(MIN_PREVIEW_THUMB_SIZE, MAX_PREVIEW_THUMB_SIZE);
    let mut thumb_size = ui
        .ctx()
        .data_mut(|d| d.get_persisted::<f32>(size_id))
        .unwrap_or(DEFAULT_PREVIEW_THUMB_SIZE)
        .clamp(MIN_PREVIEW_THUMB_SIZE, max_thumb_by_viewport);

    let card_w = (thumb_size + 28.0).max(96.0);
    let card_h = thumb_size + 44.0;
    let card_pos = Pos2::new(
        viewport_rect.left() + 12.0,
        viewport_rect.bottom() - card_h - 12.0,
    );

    egui::Area::new(Id::new("tileset_anim_preview_area"))
        .fixed_pos(card_pos)
        .order(Order::Middle)
        .show(ui.ctx(), |ui| {
            let (card_rect, _) = ui.allocate_exact_size(vec2(card_w, card_h), Sense::click());
            let p = ui.painter();

            // Background & outline matching #badge and zoom %
            p.rect_filled(
                card_rect,
                CornerRadius::same(3),
                mv_canvas::theme::tint(t.bg, 0.90),
            );
            p.rect_stroke(
                card_rect,
                CornerRadius::same(3),
                t.outline(),
                StrokeKind::Inside,
            );

            // Top-right resize handle
            let handle_size = 14.0;
            let handle_rect = Rect::from_min_size(
                Pos2::new(card_rect.max.x - handle_size, card_rect.min.y),
                vec2(handle_size, handle_size),
            );
            let handle_resp = ui
                .interact(
                    handle_rect,
                    Id::new("tileset_anim_preview_resize"),
                    Sense::drag(),
                )
                .on_hover_cursor(CursorIcon::ResizeNeSw)
                .on_hover_text("Drag to resize preview (double-click to reset)");

            if handle_resp.double_clicked() {
                thumb_size = DEFAULT_PREVIEW_THUMB_SIZE;
                ui.ctx()
                    .data_mut(|d| d.insert_persisted(size_id, thumb_size));
            } else if handle_resp.dragged_by(egui::PointerButton::Primary) {
                let delta = handle_resp.drag_delta();
                let delta_size = if delta.x.abs() >= delta.y.abs() {
                    delta.x
                } else {
                    -delta.y
                };
                thumb_size =
                    (thumb_size + delta_size).clamp(MIN_PREVIEW_THUMB_SIZE, max_thumb_by_viewport);
                ui.ctx()
                    .data_mut(|d| d.insert_persisted(size_id, thumb_size));
            }

            let grip_color = if handle_resp.hovered() || handle_resp.dragged() {
                t.accent
            } else {
                t.muted
            };
            p.line_segment(
                [
                    Pos2::new(card_rect.max.x - 10.0, card_rect.min.y + 3.0),
                    Pos2::new(card_rect.max.x - 3.0, card_rect.min.y + 10.0),
                ],
                Stroke::new(1.2, grip_color),
            );
            p.line_segment(
                [
                    Pos2::new(card_rect.max.x - 6.0, card_rect.min.y + 3.0),
                    Pos2::new(card_rect.max.x - 3.0, card_rect.min.y + 6.0),
                ],
                Stroke::new(1.2, grip_color),
            );

            // Title label: PREVIEW #<anchor_id>
            let title_text = format!("PREVIEW #{anchor_id}");
            p.text(
                Pos2::new(card_rect.center().x, card_rect.min.y + 11.0),
                Align2::CENTER_CENTER,
                title_text,
                FontId::new(9.5, mv_canvas::theme::mono_for(ui.ctx())),
                t.accent_ink,
            );

            // Center tile preview box
            let thumb_rect = Rect::from_min_size(
                Pos2::new(
                    card_rect.center().x - thumb_size / 2.0,
                    card_rect.min.y + 22.0,
                ),
                vec2(thumb_size, thumb_size),
            );
            p.rect_filled(thumb_rect, CornerRadius::same(2), t.sunken);
            p.rect_stroke(
                thumb_rect,
                CornerRadius::same(2),
                t.hairline(),
                StrokeKind::Inside,
            );

            let tile_ref = TileRef {
                tileset_id: tileset.id,
                tile_id: active_frame_tile,
                flip_x: false,
                flip_y: false,
            };
            paint_tile_thumbnail(p, ui.ctx(), thumb_rect, project, assets, &tile_ref);

            // Frame counter & speed: F{i+1}/{total} (dur ms)
            let frame_info = format!(
                "F{}/{} ({}ms)",
                frame_index + 1,
                anim.frames.len(),
                anim.frame_duration_ms
            );
            p.text(
                Pos2::new(card_rect.center().x, card_rect.max.y - 10.0),
                Align2::CENTER_CENTER,
                frame_info,
                FontId::proportional(10.0),
                t.muted,
            );
        });
}
