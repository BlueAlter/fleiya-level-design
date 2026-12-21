//! Modal thumbnail picker for selecting an image from an image-collection tileset.

use egui::{vec2, CornerRadius, Frame, Id, Margin, Order, RichText, ScrollArea, Sense, Stroke, Ui};
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::combo_item::ComboUiExt;
use mv_core::defs::EntityRenderMode;
use mv_core::id::{EntityDefId, TilesetDefId};
use mv_core::layer::TileRef;
use mv_feature_entities::UpdateEntityDefCommand;
use mv_ui_api::AssetService;

use super::state::EntityViewState;
use crate::features::editor::shell_app::ShellApp;

/// Transient state of the image-collection picker modal.
#[derive(Debug, Clone, Default)]
pub struct CollectionPickerState {
    /// Currently selected image-collection tileset inside the modal.
    pub tileset_id: Option<TilesetDefId>,
}

/// Applies a picked collection image to an entity definition and syncs instance sizes.
pub fn apply_collection_pick(
    app: &mut ShellApp,
    entity_id: EntityDefId,
    tileset_id: TilesetDefId,
    tile_id: u32,
) {
    let Some(image) = app
        .project
        .defs
        .tileset(tileset_id)
        .and_then(|ts| ts.image(tile_id))
        .cloned()
    else {
        return;
    };
    let Some(mut updated) = app.project.defs.entity(entity_id).cloned() else {
        return;
    };
    updated.tileset_id = Some(tileset_id);
    updated.tile = Some(TileRef::new(tileset_id, tile_id));
    updated.tile_rect = None;
    updated.render_mode = EntityRenderMode::Tile;
    updated.size_px = image.size;
    app.execute_command(Box::new(UpdateEntityDefCommand::with_instance_size_sync(
        updated,
    )));
}

/// Renders the `"Pick Image"` modal for choosing an image from a collection tileset.
pub fn render_collection_picker(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut EntityViewState,
) {
    let Some((entity_id, mut picker)) = state.collection_picker.take() else {
        return;
    };
    let collections: Vec<(TilesetDefId, String)> = app
        .project
        .defs
        .tilesets
        .iter()
        .filter(|ts| ts.is_collection())
        .map(|ts| (ts.id, ts.name.clone()))
        .collect();
    if collections.is_empty() {
        return;
    }

    if picker
        .tileset_id
        .is_none_or(|id| !collections.iter().any(|(cid, _)| *cid == id))
    {
        picker.tileset_id = collections.first().map(|(id, _)| *id);
    }

    let ctx = ui.ctx().clone();
    let esc_pressed = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    if esc_pressed {
        return;
    }

    let mut close = false;
    let mut picked: Option<(TilesetDefId, u32)> = None;

    egui::Area::new(Id::new("entity_collection_picker_backdrop"))
        .order(Order::Foreground)
        .fade_in(false)
        .fixed_pos(egui::Pos2::ZERO)
        .show(&ctx, |ui| {
            ui.painter().rect_filled(
                ctx.viewport_rect(),
                CornerRadius::ZERO,
                egui::Color32::from_black_alpha(140),
            );
        });

    egui::Window::new("Pick Image")
        .id(Id::new("entity_collection_picker_window"))
        .order(Order::Foreground)
        .collapsible(false)
        .resizable(true)
        .default_size(vec2(520.0, 380.0))
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .frame(
            Frame::new()
                .fill(t.panel)
                .stroke(Stroke::new(1.0, t.line_strong))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::same(12)),
        )
        .show(&ctx, |ui| {
            ui.horizontal(|ui| {
                let current_name = picker
                    .tileset_id
                    .and_then(|id| {
                        collections
                            .iter()
                            .find(|(cid, _)| *cid == id)
                            .map(|(_, n)| n.as_str())
                    })
                    .unwrap_or("Collection");
                egui::ComboBox::from_id_salt("entity_collection_picker_ts")
                    .selected_text(current_name)
                    .width(200.0)
                    .show_ui(ui, |ui| {
                        for (cid, name) in &collections {
                            if ui
                                .combo_item(picker.tileset_id == Some(*cid), name)
                                .clicked()
                            {
                                picker.tileset_id = Some(*cid);
                            }
                        }
                    });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Close").clicked() {
                        close = true;
                    }
                });
            });

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);

            let Some(active_id) = picker.tileset_id else {
                return;
            };
            let images = app
                .project
                .defs
                .tileset(active_id)
                .map(|ts| ts.images().to_vec())
                .unwrap_or_default();

            if images.is_empty() {
                ui.label(
                    RichText::new("No images in this collection yet.")
                        .size(11.0)
                        .color(t.muted),
                );
                return;
            }

            ScrollArea::vertical()
                .id_salt("entity_collection_picker_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                        for (idx, img) in images.iter().enumerate() {
                            let file_name = std::path::Path::new(&img.path)
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or(img.path.as_str());
                            let (card_rect, resp) =
                                ui.allocate_exact_size(vec2(80.0, 78.0), Sense::click());
                            if ui.is_rect_visible(card_rect) {
                                let p = ui.painter();
                                let border = if resp.hovered() {
                                    Stroke::new(1.5, t.accent)
                                } else {
                                    t.hairline()
                                };
                                p.rect_filled(card_rect, CornerRadius::same(2), t.sunken);
                                p.rect_stroke(
                                    card_rect,
                                    CornerRadius::same(2),
                                    border,
                                    egui::StrokeKind::Inside,
                                );
                                let thumb_rect = egui::Rect::from_center_size(
                                    egui::pos2(card_rect.center().x, card_rect.min.y + 30.0),
                                    vec2(48.0, 48.0),
                                );
                                if let Ok(tex) = app.assets.load_texture(&ctx, &img.path) {
                                    let uv = egui::Rect::from_min_max(
                                        egui::pos2(0.0, 0.0),
                                        egui::pos2(1.0, 1.0),
                                    );
                                    p.image(tex.id(), thumb_rect, uv, egui::Color32::WHITE);
                                }
                                p.text(
                                    egui::pos2(card_rect.center().x, card_rect.max.y - 10.0),
                                    egui::Align2::CENTER_CENTER,
                                    file_name,
                                    egui::FontId::proportional(9.5),
                                    t.ink,
                                );
                            }
                            if resp
                                .on_hover_text(format!(
                                    "{}\n{}x{} px",
                                    img.path, img.size.x, img.size.y
                                ))
                                .clicked()
                            {
                                picked = Some((active_id, idx as u32));
                            }
                        }
                    });
                });
        });

    if let Some((ts_id, tile_id)) = picked {
        apply_collection_pick(app, entity_id, ts_id, tile_id);
        return;
    }
    if !close {
        state.collection_picker = Some((entity_id, picker));
    }
}
