//! Compact LDtk Rule Card (drag handle, active switch, output tiles used by rule, `#RuleId`, `⋮`).

use egui::{
    pos2, vec2, Align2, Button, Color32, CornerRadius, CursorIcon, FontId, Frame, Margin, Popup,
    Rect, Response, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui,
};
use lc_canvas::icons::Icon;
use lc_canvas::theme::Tokens;
use lc_core::auto_rules::{AutoLayerRuleDef, AutoLayerRuleGroup};
use lc_core::defs::{LayerDef, TilesetDef};
use lc_feature_layers::{RemoveAutoRuleCommand, UpdateAutoRuleCommand};
use lc_ui_api::AssetService;

use super::auto_tile_groups_col::render_switch_pill;
use super::rule_pattern_widget::draw_tile_in_rect;
use super::state::{AutoRuleModalKind, CenterAutoMode, LayerViewState};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::drag_list::draw_drag_handle;
use crate::shared::ui::tile_picker::TilePicker;

/// Renders one compact Rule Card inside an expanded rule group.
///
/// Returns `(card_rect, drag_handle_response)` so the parent group can drive inline
/// drag-and-drop reordering.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_compact_rule_card(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    grp: &AutoLayerRuleGroup,
    rule: &AutoLayerRuleDef,
    list_w: f32,
    group_locked: bool,
    tileset: Option<&TilesetDef>,
    tileset_tex: Option<&TextureHandle>,
    interactive: bool,
) -> (Rect, Option<Response>) {
    let is_sel = !group_locked
        && state.selected_group_id == Some(grp.id)
        && state.selected_rule_id == Some(rule.id);
    let card_bg = if is_sel { t.panel } else { t.sunken };
    let card_stroke = if is_sel {
        Stroke::new(1.5, Color32::from_rgb(245, 190, 60))
    } else {
        t.hairline()
    };

    let mut drag_handle_resp: Option<Response> = None;
    let card_resp = Frame::new()
        .fill(card_bg)
        .stroke(card_stroke)
        .corner_radius(CornerRadius::ZERO)
        .outer_margin(Margin::symmetric(1, 0))
        .inner_margin(Margin::symmetric(5, 4))
        .show(ui, |ui| {
            let inner_w = (list_w - 12.0).max(120.0);
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);

            ui.allocate_ui_with_layout(
                vec2(inner_w, 34.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;
                    let can_drag = interactive && !group_locked;
                    let (handle_rect, handle_resp) = ui.allocate_exact_size(
                        vec2(12.0, 34.0),
                        if can_drag { Sense::drag() } else { Sense::hover() },
                    );
                    let handle_color = if !can_drag {
                        t.faint.gamma_multiply(0.4)
                    } else if handle_resp.hovered() || handle_resp.dragged() {
                        t.ink_strong
                    } else {
                        t.faint
                    };
                    draw_drag_handle(ui.painter(), handle_rect, handle_color);
                    if can_drag && handle_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::Grab);
                    }
                    if can_drag {
                        drag_handle_resp = Some(handle_resp);
                    }

                    if render_switch_pill(ui, t, rule.active, interactive) {
                        let mut upd = rule.clone();
                        upd.active = !rule.active;
                        app.execute_command(Box::new(UpdateAutoRuleCommand::new(
                            def.id, grp.id, upd,
                        )));
                    }

                    // Output tiles strip used by this rule
                    let right_reserved = 54.0;
                    let tiles_w = (ui.available_width() - right_reserved).max(40.0);
                    let (tiles_rect, tiles_resp) = ui.allocate_exact_size(
                        vec2(tiles_w, 34.0),
                        if interactive && !group_locked {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    {
                        let p = ui.painter().with_clip_rect(tiles_rect);
                        let all_tiles: Vec<(Option<lc_core::id::TilesetDefId>, u32)> = rule
                            .tile_rects
                            .iter()
                            .flat_map(|tr| tr.tiles.iter().map(move |&tid| (tr.tileset_id, tid)))
                            .collect();
                        let fallback_ts_id = def.primary_tileset_id();
                        let tile_sz = 32.0;
                        let tint = if rule.active && !group_locked {
                            Color32::WHITE
                        } else {
                            Color32::from_white_alpha(120)
                        };

                        if all_tiles.is_empty() {
                            let empty_r = Rect::from_min_size(
                                pos2(tiles_rect.min.x, tiles_rect.min.y + 1.0),
                                vec2(tile_sz, tile_sz),
                            );
                            p.rect_filled(empty_r, CornerRadius::ZERO, t.canvas);
                            p.rect_stroke(
                                empty_r,
                                CornerRadius::ZERO,
                                t.hairline(),
                                StrokeKind::Inside,
                            );
                        } else {
                            let mut cur_x = tiles_rect.min.x;
                            let mut drawn = 0usize;
                            for (idx, &(tr_ts_id, tid)) in all_tiles.iter().enumerate() {
                                if cur_x + tile_sz > tiles_rect.max.x - 2.0 {
                                    let rem = all_tiles.len().saturating_sub(idx);
                                    if rem > 0 {
                                        p.text(
                                            pos2(tiles_rect.max.x - 2.0, tiles_rect.center().y),
                                            Align2::RIGHT_CENTER,
                                            format!("+{rem}"),
                                            FontId::proportional(10.0),
                                            t.muted,
                                        );
                                    }
                                    break;
                                }
                                let r = Rect::from_min_size(
                                    pos2(cur_x, tiles_rect.min.y + 1.0),
                                    vec2(tile_sz, tile_sz),
                                );
                                p.rect_filled(r, CornerRadius::ZERO, t.canvas);
                                let tr_ts = tr_ts_id
                                    .or(fallback_ts_id)
                                    .and_then(|id| app.project.defs.tileset(id));
                                let tr_tex = tr_ts.and_then(|ts| {
                                    app.assets.load_texture(ui.ctx(), &ts.path).ok()
                                });
                                draw_tile_in_rect(
                                    &p,
                                    r.shrink(1.0),
                                    tr_ts.or(tileset),
                                    tr_tex.as_ref().or(tileset_tex),
                                    tid,
                                    rule.flip_x,
                                    rule.flip_y,
                                    tint,
                                );
                                let tb = if is_sel && drawn == 0 {
                                    Stroke::new(1.5, Color32::from_rgb(245, 190, 60))
                                } else {
                                    t.hairline()
                                };
                                p.rect_stroke(r, CornerRadius::ZERO, tb, StrokeKind::Inside);
                                cur_x += tile_sz + 3.0;
                                drawn += 1;
                            }
                        }
                    }

                    if tiles_resp.double_clicked() && interactive && !group_locked {
                        if let Some(ts_id) =
                            state.active_auto_tileset_id.or_else(|| def.primary_tileset_id())
                        {
                            let mut picker = TilePicker::new();
                            picker.open(None, Some(ts_id), None);
                            state.auto_tile_picker = Some((def.id, grp.id, rule.id, picker));
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 3.0;
                        let m = ui.add_enabled(
                            interactive && !group_locked,
                            Button::new(Icon::DotsThreeVertical.rich(
                                ui.ctx(),
                                12.0,
                                if group_locked { t.faint } else { t.muted },
                            ))
                            .frame(false),
                        );
                        if interactive && !group_locked {
                            Popup::menu(&m).show(|ui| {
                                if ui.button("Edit Rule Pattern").clicked() {
                                    state.selected_group_id = Some(grp.id);
                                    state.selected_rule_id = Some(rule.id);
                                    state.center_auto_mode = CenterAutoMode::RuleEditor;
                                    ui.close();
                                }
                                if ui.button("Pick Output Tile").clicked() {
                                    if let Some(ts_id) = state
                                        .active_auto_tileset_id
                                        .or_else(|| def.primary_tileset_id())
                                    {
                                        let mut picker = TilePicker::new();
                                        picker.open(None, Some(ts_id), None);
                                        state.auto_tile_picker =
                                            Some((def.id, grp.id, rule.id, picker));
                                    }
                                    ui.close();
                                }
                                if ui.button("Modulo...").clicked() {
                                    state.selected_group_id = Some(grp.id);
                                    state.selected_rule_id = Some(rule.id);
                                    state.active_rule_modal =
                                        Some((grp.id, rule.id, AutoRuleModalKind::Modulo));
                                    ui.close();
                                }
                                if ui.button("Perlin Noise...").clicked() {
                                    state.selected_group_id = Some(grp.id);
                                    state.selected_rule_id = Some(rule.id);
                                    state.active_rule_modal =
                                        Some((grp.id, rule.id, AutoRuleModalKind::Perlin));
                                    ui.close();
                                }
                                if ui.button("Delete Rule").clicked() {
                                    app.execute_command(Box::new(RemoveAutoRuleCommand::new(
                                        def.id, grp.id, rule.id,
                                    )));
                                    ui.close();
                                }
                            });
                        }

                        if group_locked {
                            ui.label(Icon::Lock.rich(ui.ctx(), 11.0, t.faint));
                        } else {
                            ui.label(
                                RichText::new(format!("#{}", rule.id.0))
                                    .size(10.0)
                                    .monospace()
                                    .color(t.faint),
                            );
                        }
                    });
                },
            );
        })
        .response;

    if card_resp.hovered() && !group_locked {
        state.hovered_rule_id = Some(rule.id);
    }
    let card_clicked = card_resp.hovered() && ui.input(|i| i.pointer.primary_clicked());
    if card_clicked && interactive {
        state.selected_group_id = Some(grp.id);
        if group_locked {
            state.selected_rule_id = None;
        } else {
            state.selected_rule_id = Some(rule.id);
            state.center_auto_mode = CenterAutoMode::RuleEditor;
        }
    }
    (card_resp.rect, drag_handle_resp)
}
