//! Center Area: Embedded LDtk 7x7 Rule Pattern Editor (without title or extra sidebars).

use egui::{
    pos2, vec2, Align2, Button, Color32, ComboBox, CornerRadius, FontId, Frame, Margin, Rect,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, Ui,
};
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::combo_item::ComboUiExt;
use mv_core::auto_rules::{AutoLayerRuleDef, AutoRuleTileMode, IntGridValueGroupDef};
use mv_core::defs::{IntGridValueDef, LayerDef, TilesetDef};
use mv_feature_layers::{UpdateAutoRuleCommand, UpdateAutoRuleGroupCommand};
use mv_ui_api::AssetService;

use super::auto_tile_rule_card::{open_rule_tile_picker, open_rule_tile_picker_at};
use super::rule_pattern_widget::{draw_auto_tile_rect_composite, render_pattern_matrix};
use super::state::LayerViewState;
use crate::features::editor::shell_app::ShellApp;

/// Height shared by the tile-mode combo and the output-tile slot so the
/// top strip stays vertically aligned.
const OUTPUT_SLOT_HEIGHT: f32 = 38.0;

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
            let panel_w = ui.available_width();
            ui.set_width(panel_w);
            ui.set_max_width(panel_w);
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

            if group.uses_wizard || group.terrain_locked {
                ui.vertical_centered(|ui| {
                    ui.add_space(28.0);
                    let heading = if group.terrain_locked {
                        format!("Group '{}' is a locked Terrain preset.", group.name)
                    } else {
                        format!(
                            "Group '{}' is managed by the Rules Assistant (locked).",
                            group.name
                        )
                    };
                    ui.label(
                        RichText::new(heading)
                            .size(12.5)
                            .strong()
                            .color(t.ink_strong),
                    );
                    ui.add_space(6.0);
                    if group.terrain_locked {
                        ui.label(
                            RichText::new(
                                "Terrain groups stay permanently locked and cannot be edited manually.",
                            )
                            .size(11.5)
                            .color(t.muted),
                        );
                    } else {
                        ui.label(
                            RichText::new(
                                "Unlock this group to select and edit individual rules manually.",
                            )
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
                        // Matches LDtk: switching tile mode clears the picked
                        // tile rects, because the two modes store incompatible
                        // data (`Single` = tile IDs, `Stamp` = rects).
                        let mut next_mode = draft.tile_mode;
                        // A plain `ComboBox` button is clamped to
                        // `interact_size.y`, so raise it inside a scope to match
                        // the output-tile slot next to it.
                        ui.scope(|ui| {
                            ui.spacing_mut().interact_size.y = OUTPUT_SLOT_HEIGHT;
                            ComboBox::from_id_salt(("auto_rule_tile_mode", rule.id))
                                .selected_text(mode_lbl)
                                .width(142.0)
                                .show_ui(ui, |ui| {
                                    if ui
                                        .combo_item(
                                            draft.tile_mode == AutoRuleTileMode::Single,
                                            "Individual tiles",
                                        )
                                        .clicked()
                                    {
                                        next_mode = AutoRuleTileMode::Single;
                                    }
                                    if ui
                                        .combo_item(
                                            draft.tile_mode == AutoRuleTileMode::Stamp,
                                            "Rectangles of tiles",
                                        )
                                        .clicked()
                                    {
                                        next_mode = AutoRuleTileMode::Stamp;
                                    }
                                });
                        });
                        if apply_tile_mode_change(&mut draft, next_mode) {
                            changed = true;
                        }

                        let bound_ts = def.effective_tileset_ids();
                        if bound_ts.len() > 1 {
                            let active_ts_id = state
                                .active_auto_tileset_id
                                .filter(|id| bound_ts.contains(id))
                                .or_else(|| bound_ts.first().copied());
                            let ts_label = active_ts_id
                                .and_then(|id| app.project.defs.tileset(id))
                                .map(|ts| ts.name.clone())
                                .unwrap_or_else(|| "Tileset".to_string());
                            ui.scope(|ui| {
                                ui.spacing_mut().interact_size.y = OUTPUT_SLOT_HEIGHT;
                                ComboBox::from_id_salt(("auto_pattern_tileset_combo", rule.id))
                                    .selected_text(ts_label)
                                    .width(128.0)
                                    .truncate()
                                    .show_ui(ui, |ui| {
                                        for ts_id in &bound_ts {
                                            if let Some(ts) = app.project.defs.tileset(*ts_id) {
                                                let lbl = if Some(ts.id) == def.primary_tileset_id()
                                                {
                                                    format!("{} (DEFAULT)", ts.name)
                                                } else {
                                                    ts.name.clone()
                                                };
                                                if ui
                                                    .combo_item(
                                                        active_ts_id == Some(ts.id),
                                                        lbl,
                                                    )
                                                    .clicked()
                                                    && interactive
                                                {
                                                    state.active_auto_tileset_id = Some(ts.id);
                                                }
                                            }
                                        }
                                    });
                            });
                        }

                        let pivot_reserved = if draft.tile_mode == AutoRuleTileMode::Stamp {
                            OUTPUT_SLOT_HEIGHT + 8.0
                        } else {
                            0.0
                        };
                        let slot_w = (ui.available_width() - pivot_reserved - 8.0).max(140.0);
                        let add_btn_w = 34.0;
                        let scroller_w = (slot_w - add_btn_w - 10.0).max(60.0);
                        let tile_rects_snapshot = draft.tile_rects.clone();
                        let fallback_ts_id = def.primary_tileset_id();
                        let mut override_req: Option<(usize, Option<mv_core::id::TilesetDefId>, Option<crate::shared::ui::tile_bounds::TileRect>)> = None;
                        let mut remove_idx: Option<usize> = None;
                        let mut add_clicked = false;

                        Frame::new()
                            .fill(t.canvas)
                            .stroke(t.hairline())
                            .corner_radius(CornerRadius::ZERO)
                            .inner_margin(Margin::symmetric(4, 3))
                            .show(ui, |ui| {
                                let inner_w = (slot_w - 8.0).max(120.0);
                                let inner_h = OUTPUT_SLOT_HEIGHT - 6.0;
                                crate::shared::ui::split_panel::lock_fixed_bounds(
                                    ui,
                                    vec2(inner_w, inner_h),
                                    |ui| {
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;

                                            // Horizontal scroller for selected output tiles
                                            crate::shared::ui::split_panel::lock_fixed_bounds(
                                                ui,
                                                vec2(scroller_w, inner_h),
                                                |ui| {
                                                    let mut scroll =
                                                        egui::style::ScrollStyle::thin();
                                                    scroll.floating_allocated_width = 0.0;
                                                    ui.style_mut().spacing.scroll = scroll;

                                                    ScrollArea::horizontal()
                                                        .id_salt((
                                                            "rule_output_tiles_scroll",
                                                            group.id,
                                                            rule.id,
                                                        ))
                                                        .max_width(scroller_w)
                                                        .max_height(inner_h)
                                                        .auto_shrink([false, false])
                                                        .show(ui, |ui| {
                                                            ui.horizontal(|ui| {
                                                                ui.spacing_mut().item_spacing.x = 4.0;
                                                                if tile_rects_snapshot.is_empty() {
                                                                    let (empty_r, empty_resp) = ui
                                                                        .allocate_exact_size(
                                                                            vec2(
                                                                                (scroller_w - 4.0)
                                                                                    .max(80.0),
                                                                                inner_h,
                                                                            ),
                                                                            Sense::click(),
                                                                        );
                                                                    ui.painter().text(
                                                                        empty_r.center(),
                                                                        Align2::CENTER_CENTER,
                                                                        "Click '+' to add output tile(s)...",
                                                                        FontId::proportional(11.0),
                                                                        t.muted,
                                                                    );
                                                                    if empty_resp.clicked()
                                                                        && interactive
                                                                    {
                                                                        add_clicked = true;
                                                                    }
                                                                } else {
                                                                    let tile_sz = 30.0;
                                                                    for (idx, tr) in
                                                                        tile_rects_snapshot
                                                                            .iter()
                                                                            .enumerate()
                                                                    {
                                                                        let tr_ts = tr
                                                                            .tileset_id
                                                                            .or(fallback_ts_id)
                                                                            .and_then(|id| {
                                                                                app.project
                                                                                    .defs
                                                                                    .tileset(id)
                                                                            });
                                                                        let tr_tex =
                                                                            tr_ts.and_then(|ts| {
                                                                                app.assets
                                                                                    .load_texture(
                                                                                        ui.ctx(),
                                                                                        &ts.path,
                                                                                    )
                                                                                    .ok()
                                                                            });
                                                                        let use_ts =
                                                                            tr_ts.or(tileset);
                                                                        let use_tex = tr_tex
                                                                            .as_ref()
                                                                            .or(tileset_tex);
                                                                        let (r, resp) = ui
                                                                            .allocate_exact_size(
                                                                                vec2(
                                                                                    tile_sz,
                                                                                    tile_sz,
                                                                                ),
                                                                                Sense::click(),
                                                                            );
                                                                        if ui.is_rect_visible(r) {
                                                                            let p = ui
                                                                                .painter()
                                                                                .with_clip_rect(r);
                                                                            draw_auto_tile_rect_composite(
                                                                                &p,
                                                                                r,
                                                                                use_ts,
                                                                                use_tex,
                                                                                tr,
                                                                                false,
                                                                                false,
                                                                                Color32::WHITE,
                                                                            );
                                                                            let stroke = if resp
                                                                                .hovered()
                                                                                && interactive
                                                                            {
                                                                                Stroke::new(
                                                                                    1.5,
                                                                                    t.accent,
                                                                                )
                                                                            } else {
                                                                                t.hairline()
                                                                            };
                                                                            p.rect_stroke(
                                                                                r,
                                                                                CornerRadius::ZERO,
                                                                                stroke,
                                                                                StrokeKind::Inside,
                                                                            );
                                                                        }
                                                                        if resp.clicked()
                                                                            && interactive
                                                                        {
                                                                            let sel_ts_id = tr
                                                                                .tileset_id
                                                                                .or(fallback_ts_id);
                                                                            let cur_rect = tr
                                                                                .tiles
                                                                                .first()
                                                                                .copied()
                                                                                .and_then(|tid| {
                                                                                    use_ts.and_then(|ts| {
                                                                                        let tex_sz = use_tex.map(|h| h.size_vec2())?;
                                                                                        let tw = ts.tile_size.x.max(1);
                                                                                        let eff_w = (tex_sz.x as u32).saturating_sub(ts.padding * 2);
                                                                                        let cols = (eff_w + ts.spacing).checked_div(tw + ts.spacing).unwrap_or(1).max(1);
                                                                                        Some(crate::shared::ui::tile_bounds::TileRect {
                                                                                            col: tid % cols,
                                                                                            row: tid / cols,
                                                                                            w: tr.w.max(1),
                                                                                            h: tr.h.max(1),
                                                                                        })
                                                                                    })
                                                                                });
                                                                            override_req = Some((
                                                                                idx,
                                                                                sel_ts_id,
                                                                                cur_rect,
                                                                            ));
                                                                        } else if resp
                                                                            .secondary_clicked()
                                                                            && interactive
                                                                        {
                                                                            remove_idx = Some(idx);
                                                                        }
                                                                        resp.on_hover_text(
                                                                            format!(
                                                                                "Tile #{}: Left-click to override | Right-click to delete",
                                                                                idx + 1
                                                                            ),
                                                                        );
                                                                    }
                                                                }
                                                            });
                                                        });
                                                },
                                            );

                                            // Explicit '+ Add' button at the right end of preview strip
                                            let add_btn = Button::new(
                                                RichText::new("+")
                                                    .size(15.0)
                                                    .strong()
                                                    .color(if interactive {
                                                        t.accent_ink
                                                    } else {
                                                        t.muted
                                                    }),
                                            )
                                            .fill(t.panel)
                                            .stroke(t.hairline())
                                            .corner_radius(CornerRadius::ZERO);
                                            if ui
                                                .add_enabled(
                                                    interactive,
                                                    add_btn.min_size(vec2(add_btn_w, inner_h)),
                                                )
                                                .on_hover_text(match draft.tile_mode {
                                                    AutoRuleTileMode::Single => "Add output tile",
                                                    AutoRuleTileMode::Stamp => {
                                                        "Add output stamp/rectangle"
                                                    }
                                                })
                                                .clicked()
                                                && interactive
                                            {
                                                add_clicked = true;
                                            }
                                        });
                                    },
                                );
                            });

                        if let Some((idx, ts_id, cur_rect)) = override_req {
                            open_rule_tile_picker_at(
                                app,
                                state,
                                def,
                                group.id,
                                rule.id,
                                Some(idx),
                                ts_id,
                                cur_rect,
                            );
                        } else if add_clicked {
                            open_rule_tile_picker(app, state, def, group.id, rule.id);
                        } else if let Some(idx) = remove_idx {
                            if idx < draft.tile_rects.len() {
                                draft.tile_rects.remove(idx);
                                changed = true;
                            }
                        }

                        // 3x3 Anchor/Pivot selector for Rectangles of tiles (Stamp) mode
                        if draft.tile_mode == AutoRuleTileMode::Stamp {
                            let (piv_rect, piv_resp) = ui.allocate_exact_size(
                                vec2(OUTPUT_SLOT_HEIGHT, OUTPUT_SLOT_HEIGHT),
                                Sense::click(),
                            );
                            let cell = OUTPUT_SLOT_HEIGHT / 3.0;
                            let p = ui.painter();
                            p.rect_filled(piv_rect, CornerRadius::ZERO, t.canvas);
                            let active_col = if (draft.pivot_x - 0.5).abs() < 0.25 {
                                1
                            } else if draft.pivot_x >= 0.75 {
                                2
                            } else {
                                0
                            };
                            let active_row = if (draft.pivot_y - 0.5).abs() < 0.25 {
                                1
                            } else if draft.pivot_y >= 0.75 {
                                2
                            } else {
                                0
                            };
                            for ry in 0..3 {
                                for rx in 0..3 {
                                    let cr = Rect::from_min_size(
                                        pos2(
                                            piv_rect.min.x + rx as f32 * cell,
                                            piv_rect.min.y + ry as f32 * cell,
                                        ),
                                        vec2(cell, cell),
                                    );
                                    if rx == active_col && ry == active_row {
                                        p.rect_filled(
                                            cr.shrink(1.0),
                                            CornerRadius::ZERO,
                                            Color32::from_rgb(245, 190, 60),
                                        );
                                    }
                                    p.rect_stroke(
                                        cr,
                                        CornerRadius::ZERO,
                                        t.hairline(),
                                        StrokeKind::Inside,
                                    );
                                }
                            }
                            if piv_resp.clicked() && interactive {
                                if let Some(pos) = piv_resp.interact_pointer_pos() {
                                    let col = ((pos.x - piv_rect.min.x) / cell).floor().clamp(0.0, 2.0)
                                        as u32;
                                    let row = ((pos.y - piv_rect.min.y) / cell).floor().clamp(0.0, 2.0)
                                        as u32;
                                    draft.pivot_x = col as f32 * 0.5;
                                    draft.pivot_y = row as f32 * 0.5;
                                    changed = true;
                                }
                            }
                            piv_resp.on_hover_text("Stamp alignment pivot (3x3 anchor)");
                        }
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
                    state.active_exclude_uid,
                    &def.exclude_tiles,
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

/// Applies a tile-mode change to `rule`, clearing picked tile rects when the
/// mode actually changes. Mirrors LDtk's `RuleEditor.updateTileSettings()`,
/// which resets `tileRectsIds` on every mode switch because `Single` entries
/// and `Stamp` rects are not interchangeable.
///
/// Returns `true` when the rule was modified.
fn apply_tile_mode_change(rule: &mut AutoLayerRuleDef, next: AutoRuleTileMode) -> bool {
    if rule.tile_mode == next {
        return false;
    }
    rule.tile_mode = next;
    rule.tile_rects.clear();
    true
}

#[cfg(test)]
mod tests {
    use super::{apply_tile_mode_change, OUTPUT_SLOT_HEIGHT};
    use mv_core::auto_rules::{AutoLayerRuleDef, AutoRuleTileMode, AutoTileRect};

    fn rule_with_picks() -> AutoLayerRuleDef {
        let mut rule = AutoLayerRuleDef::new(mv_core::id::AutoRuleId(1));
        rule.tile_rects.push(AutoTileRect::single(3));
        rule.tile_rects
            .push(AutoTileRect::stamp(vec![1, 2, 3, 4], 2, 2));
        rule
    }

    #[test]
    fn switching_tile_mode_clears_picked_rects() {
        let mut rule = rule_with_picks();
        assert_eq!(rule.tile_mode, AutoRuleTileMode::Single);

        assert!(apply_tile_mode_change(&mut rule, AutoRuleTileMode::Stamp));
        assert_eq!(rule.tile_mode, AutoRuleTileMode::Stamp);
        assert!(rule.tile_rects.is_empty());

        rule.tile_rects
            .push(AutoTileRect::stamp(vec![1, 2, 3, 4], 2, 2));
        assert!(apply_tile_mode_change(&mut rule, AutoRuleTileMode::Single));
        assert_eq!(rule.tile_mode, AutoRuleTileMode::Single);
        assert!(rule.tile_rects.is_empty());
    }

    #[test]
    fn re_selecting_same_tile_mode_keeps_picks() {
        let mut rule = rule_with_picks();
        let before = rule.tile_rects.clone();

        assert!(!apply_tile_mode_change(&mut rule, AutoRuleTileMode::Single));
        assert_eq!(rule.tile_mode, AutoRuleTileMode::Single);
        assert_eq!(rule.tile_rects, before);
    }

    #[test]
    fn tile_mode_combo_matches_output_slot_height() {
        use egui::{vec2, Context, Pos2, RawInput, Rect};
        use mv_canvas::theme::{self, ThemeChoice};

        let ctx = Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, ThemeChoice::Dark);
        let raw_input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
            ..Default::default()
        };

        let mut output = ctx.run_ui(raw_input, |ui| {
            let resp = ui
                .scope(|ui| {
                    ui.spacing_mut().interact_size.y = OUTPUT_SLOT_HEIGHT;
                    egui::ComboBox::from_id_salt("tile_mode_height_test")
                        .selected_text("Rectangles of tiles")
                        .width(142.0)
                        .show_ui(ui, |_| {})
                        .response
                })
                .inner;
            assert!(
                (resp.rect.height() - OUTPUT_SLOT_HEIGHT).abs() < 0.5,
                "combo height {} should match output slot {OUTPUT_SLOT_HEIGHT}",
                resp.rect.height()
            );
        });
        output.textures_delta.clear();
    }
}
