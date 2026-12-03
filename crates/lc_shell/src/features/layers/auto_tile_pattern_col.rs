//! Center Area: Embedded LDtk 7x7 Rule Pattern Editor (without title or extra sidebars).

use egui::{
    pos2, vec2, Align2, Color32, ComboBox, CornerRadius, FontId, Frame, Margin, Rect, RichText,
    Sense, Stroke, StrokeKind, TextureHandle, Ui,
};
use lc_canvas::theme::Tokens;
use lc_core::auto_rules::{AutoRuleTileMode, IntGridValueGroupDef};
use lc_core::defs::{IntGridValueDef, LayerDef, TilesetDef};
use lc_feature_layers::{UpdateAutoRuleCommand, UpdateAutoRuleGroupCommand};
use lc_ui_api::AssetService;

use super::rule_pattern_widget::{draw_tile_in_rect, render_pattern_matrix};
use super::state::LayerViewState;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::tile_picker::TilePicker;

/// Renders the embedded 7x7 Rule Pattern Editor in the Center Area (`RuleEditor` mode).
#[allow(clippy::too_many_arguments)]
pub fn render_pattern_and_output_col(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    source_values: &[IntGridValueDef],
    source_groups: &[IntGridValueGroupDef],
    tileset: Option<&TilesetDef>,
    tileset_tex: Option<&TextureHandle>,
    icon_tileset: Option<&TilesetDef>,
    icon_tex: Option<&TextureHandle>,
    interactive: bool,
) {
    Frame::new()
        .fill(t.panel)
        .stroke(t.hairline())
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let Some(group) = state
                .selected_group_id
                .and_then(|gid| def.rule_group(gid))
                .cloned()
            else {
                ui.label(
                    RichText::new(
                        "Select a rule on the left or click '+ GROUP' -> 'USE ASSISTANT'.",
                    )
                    .size(12.0)
                    .color(t.muted),
                );
                return;
            };

            if group.uses_wizard {
                ui.vertical_centered(|ui| {
                    ui.add_space(28.0);
                    ui.label(
                        RichText::new(format!(
                            "Group '{}' is managed by the Rules Assistant (locked).",
                            group.name
                        ))
                        .size(12.5)
                        .strong()
                        .color(t.ink_strong),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Unlock this group to select and edit individual rules manually.")
                            .size(11.5)
                            .color(t.muted),
                    );
                    ui.add_space(12.0);
                    let unlock_btn = egui::Button::new(
                        RichText::new("Unlock Rules (Edit Manually)")
                            .size(11.5)
                            .strong()
                            .color(t.invert_fg),
                    )
                    .fill(t.accent)
                    .corner_radius(CornerRadius::ZERO);
                    if ui.add_sized([210.0, 28.0], unlock_btn).clicked() && interactive {
                        let mut upd = group.clone();
                        upd.uses_wizard = false;
                        app.execute_command(Box::new(UpdateAutoRuleGroupCommand::new(def.id, upd)));
                        state.selected_rule_id = group.rules.first().map(|r| r.id);
                    }
                });
                return;
            }

            let Some(rule) = state
                .selected_rule_id
                .and_then(|rid| group.rule(rid))
                .cloned()
            else {
                ui.label(
                    RichText::new("Select a rule or click '+' on a group to edit its pattern.")
                        .size(12.0)
                        .color(t.muted),
                );
                return;
            };

            let mut draft = rule.clone();
            let mut changed = false;
            if draft.size != 7 {
                draft.resize_pattern(7);
                if interactive {
                    changed = true;
                }
            }

            // 1. Top Strip: Individual tiles / Rectangles of tiles + Output Tile Picker Slot
            Frame::new()
                .fill(t.sunken)
                .stroke(t.hairline())
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::same(6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let mode_lbl = match draft.tile_mode {
                            AutoRuleTileMode::Single => "Individual tiles",
                            AutoRuleTileMode::Stamp => "Rectangles of tiles",
                        };
                        ComboBox::from_id_salt(("auto_rule_tile_mode", rule.id))
                            .selected_text(mode_lbl)
                            .width(142.0)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(
                                        draft.tile_mode == AutoRuleTileMode::Single,
                                        "Individual tiles",
                                    )
                                    .clicked()
                                {
                                    draft.tile_mode = AutoRuleTileMode::Single;
                                    changed = true;
                                }
                                if ui
                                    .selectable_label(
                                        draft.tile_mode == AutoRuleTileMode::Stamp,
                                        "Rectangles of tiles",
                                    )
                                    .clicked()
                                {
                                    draft.tile_mode = AutoRuleTileMode::Stamp;
                                    changed = true;
                                }
                            });

                        let slot_w = (ui.available_width() - 8.0).max(120.0);
                        let (slot_rect, slot_resp) =
                            ui.allocate_exact_size(vec2(slot_w, 38.0), Sense::click());
                        {
                            let p = ui.painter().with_clip_rect(slot_rect);
                            p.rect_filled(slot_rect, CornerRadius::ZERO, t.canvas);
                            if draft.tile_rects.is_empty() {
                                p.text(
                                    slot_rect.center(),
                                    Align2::CENTER_CENTER,
                                    "Click to pick output tile(s)...",
                                    FontId::proportional(11.0),
                                    t.muted,
                                );
                            } else {
                                let mut cur_x = slot_rect.min.x + 4.0;
                                let tile_sz = 30.0;
                                let fallback_ts_id = def.primary_tileset_id();
                                for tr in &draft.tile_rects {
                                    let tr_ts = tr
                                        .tileset_id
                                        .or(fallback_ts_id)
                                        .and_then(|id| app.project.defs.tileset(id));
                                    let tr_tex = tr_ts.and_then(|ts| {
                                        app.assets.load_texture(ui.ctx(), &ts.path).ok()
                                    });
                                    let use_ts = tr_ts.or(tileset);
                                    let use_tex = tr_tex.as_ref().or(tileset_tex);
                                    for &tid in &tr.tiles {
                                        if cur_x + tile_sz > slot_rect.max.x - 4.0 {
                                            break;
                                        }
                                        let r = Rect::from_min_size(
                                            pos2(cur_x, slot_rect.min.y + 4.0),
                                            vec2(tile_sz, tile_sz),
                                        );
                                        draw_tile_in_rect(
                                            &p,
                                            r,
                                            use_ts,
                                            use_tex,
                                            tid,
                                            false,
                                            false,
                                            Color32::WHITE,
                                        );
                                        cur_x += tile_sz + 3.0;
                                    }
                                }
                            }
                            let border = if slot_resp.hovered() && interactive {
                                Stroke::new(1.5, Color32::from_rgb(245, 190, 60))
                            } else {
                                t.hairline()
                            };
                            p.rect_stroke(
                                slot_rect,
                                CornerRadius::ZERO,
                                border,
                                StrokeKind::Inside,
                            );
                        }
                        if slot_resp.clicked() && interactive {
                            if let Some(ts_id) =
                                state.active_auto_tileset_id.or_else(|| def.primary_tileset_id())
                            {
                                let mut picker = TilePicker::new();
                                picker.open(None, Some(ts_id), None);
                                state.auto_tile_picker = Some((def.id, group.id, rule.id, picker));
                            }
                        } else if slot_resp.secondary_clicked()
                            && interactive
                            && !draft.tile_rects.is_empty()
                        {
                            draft.tile_rects.pop();
                            changed = true;
                        }
                        slot_resp.on_hover_text(
                            "Left-click: open Tileset Picker | Right-click: remove last tile",
                        );
                    });
                });

            ui.add_space(10.0);

            // 2. Direct 7x7 Rule Pattern Matrix
            ui.vertical_centered(|ui| {
                if render_pattern_matrix(
                    ui,
                    t,
                    &mut draft,
                    state.pattern_brush_value,
                    source_values,
                    source_groups,
                    icon_tileset,
                    icon_tex,
                    interactive,
                ) {
                    changed = true;
                }
            });

            if changed && draft != rule {
                let stroke = rule.id.0.wrapping_add(0x4155_5403);
                app.execute_command(Box::new(UpdateAutoRuleCommand::with_stroke(
                    def.id, group.id, draft, stroke,
                )));
            }
        });
}
