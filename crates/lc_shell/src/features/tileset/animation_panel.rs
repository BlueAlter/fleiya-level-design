//! Right panel content for managing tile animations (anchors and frames).

use egui::{
    vec2, Align, Align2, CornerRadius, CursorIcon, FontId, Frame, Margin, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, Ui,
};
use lc_canvas::icons::Icon;
use lc_canvas::theme::{self, Tokens};
use lc_core::defs::{TileAnimationDef, TilesetDef};
use lc_core::layer::TileRef;
use lc_core::project::Project;
use lc_core::Command;
use lc_feature_tileset::{
    AddAnimationFrameCommand, RemoveAnimationFrameCommand, RemoveTileAnimationCommand,
    SetTileAnimationCommand,
};
use lc_ui_api::AssetService;

use super::right_panel::paint_tile_thumbnail;
use super::state::TilesetViewState;
use crate::shared::ui::drag_list::{draw_drag_handle, paint_placeholder, DragOutcome, DragTheme};
use crate::shared::ui::icon_button::{icon_button, IconButtonStyle};
use crate::shared::ui::reorder::{reorder_item, Slot as DragSlot};

/// Renders the resizable animation right panel with separate resizable Anchor and Frame panels.
pub fn render_animation_panel(
    ui: &mut Ui,
    t: &Tokens,
    tileset: &TilesetDef,
    project: &Project,
    assets: &dyn AssetService,
    state: &mut TilesetViewState,
    commands: &mut Vec<Box<dyn Command>>,
) {
    // Ensure an anchor is selected if animations exist
    if state.selected_animation_anchor.is_none() {
        state.selected_animation_anchor = tileset.animations.keys().next().copied();
    } else if let Some(sel) = state.selected_animation_anchor {
        if !tileset.animations.contains_key(&sel) {
            state.selected_animation_anchor = tileset.animations.keys().next().copied();
        }
    }

    egui::Panel::right("tileset_animation_panel")
        .default_size(300.0)
        .min_size(220.0)
        .max_size(520.0)
        .resizable(true)
        .frame(Frame::new().fill(t.panel))
        .show(ui, |ui| {
            let panel_w = ui.available_width();
            ui.set_max_width(panel_w);

            // Top Header: ANCHOR ANIMATION
            Frame::new()
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("ANCHOR ANIMATION")
                                .size(11.5)
                                .strong()
                                .color(t.ink_strong),
                        );
                        ui.label(
                            RichText::new(format!("({})", tileset.animations.len()))
                                .size(10.5)
                                .color(t.muted),
                        );

                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if icon_button(
                                ui,
                                Icon::Add,
                                20.0,
                                IconButtonStyle::bordered().square(),
                            )
                            .on_hover_text("Create new animation from selected tile")
                            .clicked()
                            {
                                let candidate_id = state
                                    .selected_tile
                                    .or_else(|| {
                                        (0..256).find(|id| !tileset.animations.contains_key(id))
                                    })
                                    .unwrap_or(0);

                                let anim = TileAnimationDef::new(candidate_id);
                                commands
                                    .push(Box::new(SetTileAnimationCommand::new(tileset.id, anim)));
                                state.selected_animation_anchor = Some(candidate_id);
                            }
                        });
                    });
                });
            ui.painter().hline(
                ui.available_rect_before_wrap().x_range(),
                ui.cursor().min.y,
                Stroke::new(1.0, t.line),
            );

            // Bottom Resizable Panel: FRAME ANIMATION
            let avail_h = ui.available_height();
            let max_frames_h = (avail_h - 100.0).max(120.0);
            let default_frames_h = (avail_h * 0.5).clamp(120.0, max_frames_h);

            egui::Panel::bottom("tileset_animation_frames_panel")
                .default_size(default_frames_h)
                .min_size(120.0)
                .max_size(max_frames_h)
                .resizable(true)
                .frame(Frame::new().fill(t.panel))
                .show(ui, |ui| {
                    ui.painter().hline(
                        ui.max_rect().x_range(),
                        ui.max_rect().top(),
                        Stroke::new(1.0, t.line),
                    );
                    render_frames_panel(ui, t, tileset, project, assets, state, commands);
                });

            // Remaining Top Area: Anchors List
            egui::CentralPanel::default()
                .frame(
                    Frame::new()
                        .fill(t.panel)
                        .inner_margin(Margin::symmetric(10, 8)),
                )
                .show(ui, |ui| {
                    ui.set_max_width(ui.available_width());
                    render_anchors_list(ui, t, tileset, project, assets, state, commands);
                });
        });
}

/// Renders the top anchors list inside the body.
fn render_anchors_list(
    ui: &mut Ui,
    t: &Tokens,
    tileset: &TilesetDef,
    project: &Project,
    assets: &dyn AssetService,
    state: &mut TilesetViewState,
    commands: &mut Vec<Box<dyn Command>>,
) {
    let section_h = ui.available_height();
    if tileset.animations.is_empty() {
        let empty_h = section_h.max(60.0);
        ui.allocate_ui(vec2(ui.available_width(), empty_h), |ui| {
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("No animation anchors yet.")
                            .size(11.0)
                            .color(t.muted),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("Ctrl+Click a tile on the atlas or click '+' above.")
                            .size(10.5)
                            .color(t.faint),
                    );
                });
            });
        });
        return;
    }

    ScrollArea::vertical()
        .id_salt("tileset_anim_anchors_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            for (&anchor_id, anim) in &tileset.animations {
                let is_selected = state.selected_animation_anchor == Some(anchor_id);
                let row_h = 30.0;
                let (row_rect, row_resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click());

                if row_resp.clicked() {
                    if state.selected_animation_anchor != Some(anchor_id) {
                        state.animation_frame_drag = Default::default();
                    }
                    state.selected_animation_anchor = Some(anchor_id);
                }

                // Row fill & border
                let fill = if is_selected {
                    lc_canvas::theme::tint(t.accent, 0.16)
                } else if row_resp.hovered() {
                    t.sunken
                } else {
                    t.bg
                };
                ui.painter().rect_filled(row_rect, CornerRadius::ZERO, fill);

                let stroke = if is_selected {
                    Stroke::new(1.5, t.accent)
                } else {
                    t.hairline()
                };
                ui.painter()
                    .rect_stroke(row_rect, CornerRadius::ZERO, stroke, StrokeKind::Inside);

                // Thumbnail box
                let thumb_size = 22.0;
                let thumb_rect = Rect::from_min_size(
                    Pos2::new(row_rect.min.x + 4.0, row_rect.center().y - thumb_size / 2.0),
                    vec2(thumb_size, thumb_size),
                );
                draw_thumb(
                    ui.painter(),
                    ui.ctx(),
                    t,
                    thumb_rect,
                    project,
                    assets,
                    tileset.id,
                    anchor_id,
                );

                // Anchor ID & frame count
                let text_pos = Pos2::new(thumb_rect.max.x + 6.0, row_rect.center().y);
                ui.painter().text(
                    text_pos,
                    Align2::LEFT_CENTER,
                    format!("#{anchor_id}"),
                    FontId::new(11.0, lc_canvas::theme::mono_for(ui.ctx())),
                    t.ink_strong,
                );

                // Delete button
                let del_size = 20.0;
                let del_rect = Rect::from_min_size(
                    Pos2::new(
                        row_rect.max.x - del_size - 6.0,
                        row_rect.center().y - del_size / 2.0,
                    ),
                    vec2(del_size, del_size),
                );
                let mut del_child = ui.new_child(egui::UiBuilder::new().max_rect(del_rect));
                if icon_button(
                    &mut del_child,
                    Icon::Delete,
                    del_size,
                    IconButtonStyle::ghost_danger(),
                )
                .on_hover_text("Delete animation")
                .clicked()
                {
                    commands.push(Box::new(RemoveTileAnimationCommand::new(
                        tileset.id, anchor_id,
                    )));
                    if state.selected_animation_anchor == Some(anchor_id) {
                        state.selected_animation_anchor = None;
                    }
                }

                let frames_info = format!("{} frames", anim.frames.len());
                let frames_pos = Pos2::new(del_rect.min.x - 8.0, row_rect.center().y);
                ui.painter().text(
                    frames_pos,
                    Align2::RIGHT_CENTER,
                    frames_info,
                    FontId::proportional(10.5),
                    t.muted,
                );

                ui.add_space(2.0);
            }
        });
}

/// Renders the bottom resizable frames panel (header + frames list).
fn render_frames_panel(
    ui: &mut Ui,
    t: &Tokens,
    tileset: &TilesetDef,
    project: &Project,
    assets: &dyn AssetService,
    state: &mut TilesetViewState,
    commands: &mut Vec<Box<dyn Command>>,
) {
    let header_title = match state.selected_animation_anchor {
        Some(anchor_id) => format!("FRAME ANIMATION (#{})", anchor_id),
        None => "FRAME ANIMATION".to_string(),
    };

    Frame::new()
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(header_title)
                        .size(11.5)
                        .strong()
                        .color(t.ink_strong),
                );
                if let Some(anchor_id) = state.selected_animation_anchor {
                    if tileset.animations.contains_key(&anchor_id) {
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            if icon_button(
                                ui,
                                Icon::Add,
                                20.0,
                                IconButtonStyle::bordered().square(),
                            )
                            .on_hover_text("Add selected tile as frame")
                            .clicked()
                            {
                                let frame_tile = state.selected_tile.unwrap_or(anchor_id);
                                commands.push(Box::new(AddAnimationFrameCommand::new(
                                    tileset.id, anchor_id, frame_tile,
                                )));
                            }
                        });
                    }
                }
            });
        });
    ui.painter().hline(
        ui.available_rect_before_wrap().x_range(),
        ui.cursor().min.y,
        Stroke::new(1.0, t.line),
    );

    Frame::new()
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width());
            render_frames_list(ui, t, tileset, project, assets, state, commands);
        });
}

/// Renders the frames list inside the bottom frames panel.
fn render_frames_list(
    ui: &mut Ui,
    t: &Tokens,
    tileset: &TilesetDef,
    project: &Project,
    assets: &dyn AssetService,
    state: &mut TilesetViewState,
    commands: &mut Vec<Box<dyn Command>>,
) {
    let section_h = ui.available_height();
    let Some(anchor_id) = state.selected_animation_anchor else {
        let empty_h = section_h.max(60.0);
        ui.allocate_ui(vec2(ui.available_width(), empty_h), |ui| {
            ui.centered_and_justified(|ui| {
                ui.label(
                    RichText::new("Select an anchor above.")
                        .size(11.0)
                        .color(t.muted),
                );
            });
        });
        return;
    };

    let Some(anim) = tileset.animations.get(&anchor_id) else {
        return;
    };

    if anim.frames.is_empty() {
        let empty_h = section_h.max(60.0);
        ui.allocate_ui(vec2(ui.available_width(), empty_h), |ui| {
            ui.centered_and_justified(|ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("No frames in animation.")
                            .size(11.0)
                            .color(t.muted),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new("Click tiles on atlas to add frames.")
                            .size(10.5)
                            .color(t.faint),
                    );
                });
            });
        });
        return;
    }

    let drag_theme = DragTheme::from_accent(t.accent);
    let mut dropped: Option<(usize, usize)> = None;

    ScrollArea::vertical()
        .id_salt("tileset_anim_frames_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let list_w = ui.available_width();
            let row_h = 28.0;
            let slots = state.animation_frame_drag.layout(anim.frames.len());
            let mut slot_rects = Vec::with_capacity(slots.len());

            for slot in slots {
                match slot {
                    DragSlot::Placeholder => {
                        let (ph_rect, _) =
                            ui.allocate_exact_size(vec2(list_w, row_h), Sense::hover());
                        paint_placeholder(ui.painter(), ph_rect, &drag_theme);
                        if let Some(from) = state.animation_frame_drag.dragging_index() {
                            if let Some(&tile_id) = anim.frames.get(from) {
                                let ghost_fg = t.ink_strong.gamma_multiply(0.45);
                                let label_pos = Pos2::new(ph_rect.min.x + 22.0, ph_rect.center().y);
                                ui.painter().text(
                                    label_pos,
                                    Align2::LEFT_CENTER,
                                    format!("F{}", from + 1),
                                    FontId::new(11.0, theme::mono_for(ui.ctx())),
                                    t.warn.gamma_multiply(0.6),
                                );
                                let thumb_size = 20.0;
                                let thumb_rect = Rect::from_min_size(
                                    Pos2::new(
                                        ph_rect.min.x + 48.0,
                                        ph_rect.center().y - thumb_size / 2.0,
                                    ),
                                    vec2(thumb_size, thumb_size),
                                );
                                draw_thumb(
                                    ui.painter(),
                                    ui.ctx(),
                                    t,
                                    thumb_rect,
                                    project,
                                    assets,
                                    tileset.id,
                                    tile_id,
                                );
                                let id_pos = Pos2::new(thumb_rect.max.x + 6.0, ph_rect.center().y);
                                ui.painter().text(
                                    id_pos,
                                    Align2::LEFT_CENTER,
                                    format!("#{tile_id}"),
                                    FontId::new(10.5, theme::mono_for(ui.ctx())),
                                    ghost_fg,
                                );
                            }
                        }
                        slot_rects.push(ph_rect);
                    }
                    DragSlot::Item(idx) => {
                        let Some(&frame_tile_id) = anim.frames.get(idx) else {
                            continue;
                        };
                        let (row_rect, _) =
                            ui.allocate_exact_size(vec2(list_w, row_h), Sense::hover());
                        slot_rects.push(row_rect);

                        let bg_fill = if idx % 2 == 0 { t.bg } else { t.sunken };
                        ui.painter()
                            .rect_filled(row_rect, CornerRadius::ZERO, bg_fill);
                        ui.painter().rect_stroke(
                            row_rect,
                            CornerRadius::ZERO,
                            t.hairline(),
                            StrokeKind::Inside,
                        );

                        // Drag handle on left
                        let handle_rect = Rect::from_min_size(
                            Pos2::new(row_rect.min.x + 2.0, row_rect.min.y + 2.0),
                            vec2(16.0, row_h - 4.0),
                        );
                        let handle_resp = ui
                            .interact(
                                handle_rect,
                                ui.id().with(("anim_frame_drag", anchor_id, idx)),
                                Sense::drag(),
                            )
                            .on_hover_cursor(CursorIcon::Grab);
                        let handle_color = if handle_resp.hovered() {
                            t.ink_strong
                        } else {
                            t.muted
                        };
                        draw_drag_handle(ui.painter(), handle_rect, handle_color);
                        if handle_resp.drag_started() {
                            state.animation_frame_drag.begin(ui.ctx(), idx, row_rect);
                        }

                        // Frame badge label: F1, F2...
                        let label_pos = Pos2::new(handle_rect.max.x + 4.0, row_rect.center().y);
                        ui.painter().text(
                            label_pos,
                            Align2::LEFT_CENTER,
                            format!("F{}", idx + 1),
                            FontId::new(11.0, theme::mono_for(ui.ctx())),
                            t.warn,
                        );

                        // Thumbnail box
                        let thumb_size = 20.0;
                        let thumb_rect = Rect::from_min_size(
                            Pos2::new(
                                row_rect.min.x + 48.0,
                                row_rect.center().y - thumb_size / 2.0,
                            ),
                            vec2(thumb_size, thumb_size),
                        );
                        draw_thumb(
                            ui.painter(),
                            ui.ctx(),
                            t,
                            thumb_rect,
                            project,
                            assets,
                            tileset.id,
                            frame_tile_id,
                        );

                        // Tile ID text
                        let id_pos = Pos2::new(thumb_rect.max.x + 6.0, row_rect.center().y);
                        ui.painter().text(
                            id_pos,
                            Align2::LEFT_CENTER,
                            format!("#{frame_tile_id}"),
                            FontId::new(10.5, theme::mono_for(ui.ctx())),
                            t.ink_strong,
                        );

                        // Delete frame button
                        let btn_size = 18.0;
                        let del_rect = Rect::from_min_size(
                            Pos2::new(
                                row_rect.max.x - btn_size - 6.0,
                                row_rect.center().y - btn_size / 2.0,
                            ),
                            vec2(btn_size, btn_size),
                        );
                        let mut del_child = ui.new_child(egui::UiBuilder::new().max_rect(del_rect));
                        if icon_button(
                            &mut del_child,
                            Icon::Delete,
                            btn_size,
                            IconButtonStyle::ghost_danger(),
                        )
                        .on_hover_text("Remove frame")
                        .clicked()
                        {
                            commands.push(Box::new(RemoveAnimationFrameCommand::new(
                                tileset.id, anchor_id, idx,
                            )));
                        }
                    }
                }
            }

            state
                .animation_frame_drag
                .update(ui, &slot_rects, &drag_theme);
            if let DragOutcome::Dropped { from, to } = state.animation_frame_drag.finish(ui) {
                dropped = Some((from, to));
            }
        });

    if let Some((from, to)) = dropped {
        let mut new_anim = anim.clone();
        if reorder_item(&mut new_anim.frames, from, to) {
            commands.push(Box::new(SetTileAnimationCommand::new(tileset.id, new_anim)));
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_thumb(
    painter: &egui::Painter,
    ctx: &egui::Context,
    t: &Tokens,
    rect: Rect,
    project: &Project,
    assets: &dyn AssetService,
    tileset_id: lc_core::id::TilesetDefId,
    tile_id: u32,
) {
    painter.rect_filled(rect, CornerRadius::ZERO, t.sunken);
    painter.rect_stroke(rect, CornerRadius::ZERO, t.hairline(), StrokeKind::Inside);
    let tr = TileRef {
        tileset_id,
        tile_id,
        flip_x: false,
        flip_y: false,
    };
    paint_tile_thumbnail(painter, ctx, rect, project, assets, &tr);
}
