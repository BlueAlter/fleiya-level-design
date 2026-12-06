//! Compact LDtk Rule Card (drag handle, active switch, mini pattern + stacked output tiles, 2x5 modifiers, `⋮`).

use egui::{
    pos2, vec2, Align2, Button, Color32, CornerRadius, CursorIcon, DragValue, FontId, Frame,
    Margin, Popup, Rect, Response, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui,
};
use lc_canvas::icons::Icon;
use lc_canvas::theme::Tokens;
use lc_core::auto_rules::{AutoLayerRuleDef, AutoLayerRuleGroup, AutoRuleCheckerMode};
use lc_core::defs::{LayerDef, TilesetDef};
use lc_core::id::AutoRuleId;
use lc_feature_layers::{AddAutoRuleCommand, RemoveAutoRuleCommand, UpdateAutoRuleCommand};
use lc_ui_api::AssetService;

use super::auto_tile_groups_col::render_switch_pill;
use super::rule_pattern_widget::draw_auto_tile_rect_composite;
use super::state::{AutoRuleModalKind, CenterAutoMode, LayerViewState};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::drag_list::draw_drag_handle;
use crate::shared::ui::tile_picker::TilePicker;

/// Renders one compact LDtk-style Rule Card inside an expanded rule group.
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
    let mut draft = rule.clone();
    let mut changed = false;
    let can_edit = interactive && !group_locked;

    let card_resp = Frame::new()
        .fill(card_bg)
        .stroke(card_stroke)
        .corner_radius(CornerRadius::ZERO)
        .outer_margin(Margin::symmetric(1, 0))
        .inner_margin(Margin::same(3))
        .show(ui, |ui| {
            let inner_w = (list_w - 8.0).max(200.0);
            let row_h = 44.0;
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);

            ui.allocate_ui_with_layout(
                vec2(inner_w, row_h),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let can_drag = can_edit;

                    // 1. LEFT CARD: Drag holder & Eye visible toggle (vertically centered)
                    Frame::new()
                        .fill(t.canvas)
                        .stroke(t.hairline())
                        .corner_radius(CornerRadius::ZERO)
                        .inner_margin(Margin::symmetric(3, 0))
                        .show(ui, |ui| {
                            ui.allocate_ui_with_layout(
                                vec2(34.0, row_h),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    let (handle_rect, handle_resp) = ui.allocate_exact_size(
                                        vec2(10.0, row_h),
                                        if can_drag {
                                            Sense::drag()
                                        } else {
                                            Sense::hover()
                                        },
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
                                        draft.active = !draft.active;
                                        changed = true;
                                    }
                                },
                            );
                        });

                    // 2. MID CARD: 1:1 full-height Wizard/Pattern + Stacked Output Tile Preview
                    let (preview_r, preview_resp) = ui.allocate_exact_size(
                        vec2(row_h, row_h),
                        if interactive {
                            Sense::click()
                        } else {
                            Sense::hover()
                        },
                    );
                    paint_rule_pattern_and_stacked_tiles(
                        app,
                        ui,
                        t,
                        def,
                        rule,
                        preview_r,
                        tileset,
                        tileset_tex,
                        group_locked,
                    );
                    if preview_resp.double_clicked() && can_edit {
                        open_rule_tile_picker(app, state, def, grp.id, rule.id);
                    } else if preview_resp.clicked() && interactive {
                        state.selected_group_id = Some(grp.id);
                        if group_locked {
                            state.center_auto_mode = CenterAutoMode::RulesAssistant;
                        } else {
                            state.selected_rule_id = Some(rule.id);
                            state.center_auto_mode = CenterAutoMode::RuleEditor;
                        }
                    }

                    // 3. RIGHT CARD: 2x5 Component Properties + Menu (vertically centered)
                    let right_w = ui.available_width().max(110.0);
                    Frame::new()
                        .fill(t.canvas)
                        .stroke(t.hairline())
                        .corner_radius(CornerRadius::ZERO)
                        .inner_margin(Margin::symmetric(5, 2))
                        .show(ui, |ui| {
                            ui.allocate_ui_with_layout(
                                vec2((right_w - 10.0).max(100.0), row_h - 4.0),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 3.0;
                                    let props_w = (ui.available_width() - 18.0).max(80.0);
                                    ui.allocate_ui_with_layout(
                                        vec2(props_w, row_h - 4.0),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                                            // Row 1: Prefixed Chance, Prefixed Alpha, Break on match
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 3.0;
                                                // 1. Chance with icon inside field
                                                let mut pct = (draft.chance * 100.0).round() as i32;
                                                Frame::new()
                                                    .fill(t.sunken)
                                                    .stroke(t.hairline())
                                                    .corner_radius(CornerRadius::ZERO)
                                                    .inner_margin(Margin::symmetric(3, 1))
                                                    .show(ui, |ui| {
                                                        ui.horizontal(|ui| {
                                                            ui.spacing_mut().item_spacing.x = 2.0;
                                                            ui.label(Icon::Dice.rich(
                                                                ui.ctx(),
                                                                10.5,
                                                                t.muted,
                                                            ));
                                                            if ui
                                                                .add_enabled(
                                                                    can_edit,
                                                                    DragValue::new(&mut pct)
                                                                        .range(0..=100)
                                                                        .speed(1.0)
                                                                        .suffix("%"),
                                                                )
                                                                .on_hover_text("Chance (%)")
                                                                .changed()
                                                            {
                                                                draft.chance =
                                                                    (pct.clamp(0, 100) as f32)
                                                                        / 100.0;
                                                                changed = true;
                                                            }
                                                        });
                                                    });

                                                // 2. Alpha with icon inside field
                                                Frame::new()
                                                    .fill(t.sunken)
                                                    .stroke(t.hairline())
                                                    .corner_radius(CornerRadius::ZERO)
                                                    .inner_margin(Margin::symmetric(3, 1))
                                                    .show(ui, |ui| {
                                                        ui.horizontal(|ui| {
                                                            ui.spacing_mut().item_spacing.x = 2.0;
                                                            ui.label(Icon::Drop.rich(
                                                                ui.ctx(),
                                                                10.5,
                                                                t.muted,
                                                            ));
                                                            if ui
                                                                .add_enabled(
                                                                    can_edit,
                                                                    DragValue::new(
                                                                        &mut draft.alpha,
                                                                    )
                                                                    .range(0.0..=1.0)
                                                                    .speed(0.02),
                                                                )
                                                                .on_hover_text("Opacity / Alpha")
                                                                .changed()
                                                            {
                                                                draft.alpha =
                                                                    draft.alpha.clamp(0.0, 1.0);
                                                                changed = true;
                                                            }
                                                        });
                                                    });

                                                // 3. Break on match (Hand icon)
                                                let brk_bg = if draft.break_on_match {
                                                    Color32::from_rgb(33, 120, 200)
                                                } else {
                                                    t.sunken
                                                };
                                                let brk_fg = if draft.break_on_match {
                                                    Color32::WHITE
                                                } else {
                                                    t.muted
                                                };
                                                if ui
                                                    .add_enabled(
                                                        can_edit,
                                                        Button::new(Icon::HandPalm.rich(
                                                            ui.ctx(),
                                                            11.0,
                                                            brk_fg,
                                                        ))
                                                        .fill(brk_bg)
                                                        .stroke(t.hairline())
                                                        .corner_radius(CornerRadius::ZERO)
                                                        .min_size(vec2(20.0, 18.0)),
                                                    )
                                                    .on_hover_text(
                                                        "Break on match (stop rule cascade)",
                                                    )
                                                    .clicked()
                                                {
                                                    draft.break_on_match = !draft.break_on_match;
                                                    changed = true;
                                                }
                                            });

                                            // Row 2: X (text), Y (text), Random Position (icon), Modulo (text), Perlin (text)
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 2.0;
                                                let btn_h = 18.0;

                                                if mod_text_toggle(
                                                    ui,
                                                    t,
                                                    "X",
                                                    draft.flip_x,
                                                    false,
                                                    18.0,
                                                    btn_h,
                                                    can_edit,
                                                )
                                                .on_hover_text("Mirror horizontally (Flip X)")
                                                .clicked()
                                                {
                                                    draft.flip_x = !draft.flip_x;
                                                    changed = true;
                                                }

                                                if mod_text_toggle(
                                                    ui,
                                                    t,
                                                    "Y",
                                                    draft.flip_y,
                                                    false,
                                                    18.0,
                                                    btn_h,
                                                    can_edit,
                                                )
                                                .on_hover_text("Mirror vertically (Flip Y)")
                                                .clicked()
                                                {
                                                    draft.flip_y = !draft.flip_y;
                                                    changed = true;
                                                }

                                                let has_offsets = draft.tile_x_offset != 0
                                                    || draft.tile_y_offset != 0
                                                    || draft.tile_random_x_min != 0
                                                    || draft.tile_random_x_max != 0
                                                    || draft.tile_random_y_min != 0
                                                    || draft.tile_random_y_max != 0;
                                                let off_bg = if has_offsets {
                                                    Color32::from_rgb(165, 140, 35)
                                                } else {
                                                    t.sunken
                                                };
                                                let off_fg = if has_offsets {
                                                    Color32::BLACK
                                                } else {
                                                    t.muted
                                                };
                                                if ui
                                                    .add_enabled(
                                                        can_edit,
                                                        Button::new(Icon::Move.rich(
                                                            ui.ctx(),
                                                            11.0,
                                                            off_fg,
                                                        ))
                                                        .fill(off_bg)
                                                        .stroke(t.hairline())
                                                        .corner_radius(CornerRadius::ZERO)
                                                        .min_size(vec2(22.0, btn_h)),
                                                    )
                                                    .on_hover_text(
                                                        "Tile offsets / Randomize position (click to edit)",
                                                    )
                                                    .clicked()
                                                {
                                                    state.selected_group_id = Some(grp.id);
                                                    state.selected_rule_id = Some(rule.id);
                                                    state.active_rule_modal = Some((
                                                        grp.id,
                                                        rule.id,
                                                        AutoRuleModalKind::Offsets,
                                                    ));
                                                }

                                                let mod_on = draft.x_modulo > 1
                                                    || draft.y_modulo > 1
                                                    || draft.x_offset != 0
                                                    || draft.y_offset != 0
                                                    || draft.checker != AutoRuleCheckerMode::None;
                                                let mod_lbl =
                                                    format!("{}-{}", draft.x_modulo, draft.y_modulo);
                                                if mod_text_toggle(
                                                    ui,
                                                    t,
                                                    &mod_lbl,
                                                    mod_on,
                                                    true,
                                                    28.0,
                                                    btn_h,
                                                    can_edit,
                                                )
                                                .on_hover_text(
                                                    "Modulo & checkerboard filter (click to edit)",
                                                )
                                                .clicked()
                                                {
                                                    state.selected_group_id = Some(grp.id);
                                                    state.selected_rule_id = Some(rule.id);
                                                    state.active_rule_modal = Some((
                                                        grp.id,
                                                        rule.id,
                                                        AutoRuleModalKind::Modulo,
                                                    ));
                                                }

                                                let p_resp = mod_text_toggle(
                                                    ui,
                                                    t,
                                                    "P",
                                                    draft.perlin_active,
                                                    true,
                                                    18.0,
                                                    btn_h,
                                                    can_edit,
                                                )
                                                .on_hover_text(
                                                    "Perlin noise (Left-click: toggle | Right-click: settings)",
                                                );
                                                if p_resp.clicked() && can_edit {
                                                    draft.perlin_active = !draft.perlin_active;
                                                    changed = true;
                                                } else if p_resp.secondary_clicked() && can_edit {
                                                    state.selected_group_id = Some(grp.id);
                                                    state.selected_rule_id = Some(rule.id);
                                                    state.active_rule_modal = Some((
                                                        grp.id,
                                                        rule.id,
                                                        AutoRuleModalKind::Perlin,
                                                    ));
                                                }
                                            });
                                        },
                                    );

                                    // Far right: `⋮` rule context menu (vertically centered)
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            let m = ui.add_enabled(
                                                can_edit,
                                                Button::new(Icon::DotsThreeVertical.rich(
                                                    ui.ctx(),
                                                    12.0,
                                                    if group_locked { t.faint } else { t.muted },
                                                ))
                                                .frame(false),
                                            );
                                            if can_edit {
                                                Popup::menu(&m).show(|ui| {
                                                    ui.horizontal(|ui| {
                                                        ui.spacing_mut().item_spacing.x = 4.0;
                                                        if ui
                                                            .add_sized(
                                                                [34.0, 24.0],
                                                                Button::new(Icon::Copy.rich(
                                                                    ui.ctx(),
                                                                    12.0,
                                                                    t.ink_strong,
                                                                ))
                                                                .fill(t.sunken)
                                                                .corner_radius(CornerRadius::ZERO),
                                                            )
                                                            .on_hover_text("Copy rule")
                                                            .clicked()
                                                        {
                                                            state.copied_rule = Some(rule.clone());
                                                            ui.close();
                                                        }
                                                        if ui
                                                            .add_sized(
                                                                [34.0, 24.0],
                                                                Button::new(Icon::Clear.rich(
                                                                    ui.ctx(),
                                                                    12.0,
                                                                    t.ink_strong,
                                                                ))
                                                                .fill(t.sunken)
                                                                .corner_radius(CornerRadius::ZERO),
                                                            )
                                                            .on_hover_text("Cut rule")
                                                            .clicked()
                                                        {
                                                            state.copied_rule = Some(rule.clone());
                                                            app.execute_command(Box::new(
                                                                RemoveAutoRuleCommand::new(
                                                                    def.id, grp.id, rule.id,
                                                                ),
                                                            ));
                                                            ui.close();
                                                        }
                                                        let has_clip = state.copied_rule.is_some();
                                                        if ui
                                                            .add_enabled(
                                                                has_clip,
                                                                Button::new(Icon::Paste.rich(
                                                                    ui.ctx(),
                                                                    12.0,
                                                                    if has_clip {
                                                                        t.ink_strong
                                                                    } else {
                                                                        t.faint
                                                                    },
                                                                ))
                                                                .fill(t.sunken)
                                                                .corner_radius(CornerRadius::ZERO)
                                                                .min_size(vec2(34.0, 24.0)),
                                                            )
                                                            .on_hover_text("Paste rule")
                                                            .clicked()
                                                        {
                                                            if let Some(mut pasted) =
                                                                state.copied_rule.clone()
                                                            {
                                                                pasted.id = next_rule_id(def);
                                                                app.execute_command(Box::new(
                                                                    AddAutoRuleCommand::new(
                                                                        def.id, grp.id, pasted,
                                                                    ),
                                                                ));
                                                            }
                                                            ui.close();
                                                        }
                                                        if ui
                                                            .add_sized(
                                                                [34.0, 24.0],
                                                                Button::new(
                                                                    RichText::new("x2")
                                                                        .size(11.0)
                                                                        .strong()
                                                                        .color(t.ink_strong),
                                                                )
                                                                .fill(t.sunken)
                                                                .corner_radius(CornerRadius::ZERO),
                                                            )
                                                            .on_hover_text("Duplicate rule")
                                                            .clicked()
                                                        {
                                                            let mut dup = rule.clone();
                                                            dup.id = next_rule_id(def);
                                                            app.execute_command(Box::new(
                                                                AddAutoRuleCommand::new(
                                                                    def.id, grp.id, dup,
                                                                ),
                                                            ));
                                                            ui.close();
                                                        }
                                                        if ui
                                                            .add_sized(
                                                                [34.0, 24.0],
                                                                Button::new(Icon::Delete.rich(
                                                                    ui.ctx(),
                                                                    12.0,
                                                                    t.bad,
                                                                ))
                                                                .fill(t.sunken)
                                                                .corner_radius(CornerRadius::ZERO),
                                                            )
                                                            .on_hover_text("Delete rule")
                                                            .clicked()
                                                        {
                                                            app.execute_command(Box::new(
                                                                RemoveAutoRuleCommand::new(
                                                                    def.id, grp.id, rule.id,
                                                                ),
                                                            ));
                                                            ui.close();
                                                        }
                                                    });
                                                    ui.separator();
                                                    if ui.button("Edit Rule Pattern").clicked() {
                                                        state.selected_group_id = Some(grp.id);
                                                        state.selected_rule_id = Some(rule.id);
                                                        state.center_auto_mode =
                                                            CenterAutoMode::RuleEditor;
                                                        ui.close();
                                                    }
                                                    if ui.button("Pick Output Tile...").clicked() {
                                                        open_rule_tile_picker(
                                                            app, state, def, grp.id, rule.id,
                                                        );
                                                        ui.close();
                                                    }
                                                    if ui.button("Tile Offsets...").clicked() {
                                                        state.selected_group_id = Some(grp.id);
                                                        state.selected_rule_id = Some(rule.id);
                                                        state.active_rule_modal = Some((
                                                            grp.id,
                                                            rule.id,
                                                            AutoRuleModalKind::Offsets,
                                                        ));
                                                        ui.close();
                                                    }
                                                    if ui.button("Modulo...").clicked() {
                                                        state.selected_group_id = Some(grp.id);
                                                        state.selected_rule_id = Some(rule.id);
                                                        state.active_rule_modal = Some((
                                                            grp.id,
                                                            rule.id,
                                                            AutoRuleModalKind::Modulo,
                                                        ));
                                                        ui.close();
                                                    }
                                                    if ui.button("Perlin Noise...").clicked() {
                                                        state.selected_group_id = Some(grp.id);
                                                        state.selected_rule_id = Some(rule.id);
                                                        state.active_rule_modal = Some((
                                                            grp.id,
                                                            rule.id,
                                                            AutoRuleModalKind::Perlin,
                                                        ));
                                                        ui.close();
                                                    }
                                                });
                                            }
                                        },
                                    );
                                },
                            );
                        });
                },
            );
        })
        .response;

    if changed && draft != *rule {
        let stroke = rule.id.0.wrapping_add(0x4155_5409);
        app.execute_command(Box::new(UpdateAutoRuleCommand::with_stroke(
            def.id, grp.id, draft, stroke,
        )));
    }

    if card_resp.hovered() && !group_locked {
        state.hovered_rule_id = Some(rule.id);
    }
    let card_clicked = card_resp.hovered() && ui.input(|i| i.pointer.primary_clicked());
    if card_clicked && interactive {
        state.selected_group_id = Some(grp.id);
        if group_locked {
            state.selected_rule_id = None;
            state.center_auto_mode = CenterAutoMode::RulesAssistant;
        } else {
            state.selected_rule_id = Some(rule.id);
            state.center_auto_mode = CenterAutoMode::RuleEditor;
        }
    }
    (card_resp.rect, drag_handle_resp)
}

#[allow(clippy::too_many_arguments)]
fn mod_text_toggle(
    ui: &mut Ui,
    t: &Tokens,
    text: &str,
    active: bool,
    gold_highlight: bool,
    min_w: f32,
    h: f32,
    enabled: bool,
) -> Response {
    let (bg, fg, stroke) = if active {
        if gold_highlight {
            (
                Color32::from_rgb(175, 160, 40),
                Color32::BLACK,
                Stroke::new(1.0, Color32::from_rgb(220, 200, 60)),
            )
        } else {
            (
                Color32::from_rgb(180, 95, 50),
                Color32::WHITE,
                Stroke::new(1.0, Color32::from_rgb(220, 125, 70)),
            )
        }
    } else {
        (t.canvas, t.muted, t.hairline())
    };
    ui.add_enabled(
        enabled,
        Button::new(RichText::new(text).size(10.0).strong().color(fg))
            .fill(bg)
            .stroke(stroke)
            .corner_radius(CornerRadius::ZERO)
            .min_size(vec2(min_w, h)),
    )
}

#[allow(clippy::too_many_arguments)]
fn paint_rule_pattern_and_stacked_tiles(
    app: &ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    def: &LayerDef,
    rule: &AutoLayerRuleDef,
    rect: Rect,
    tileset: Option<&TilesetDef>,
    tileset_tex: Option<&TextureHandle>,
    group_locked: bool,
) {
    let p = ui.painter().with_clip_rect(rect);
    p.rect_filled(rect, CornerRadius::ZERO, t.canvas);

    // 1. Miniature pattern grid behind the tile preview
    let sz = AutoLayerRuleDef::normalized_size(rule.size) as usize;
    let cell_w = rect.width() / sz as f32;
    let cell_h = rect.height() / sz as f32;
    for py in 0..sz {
        for px in 0..sz {
            let cond = rule.pattern_at(px as u8, py as u8);
            if cond == 0 {
                continue;
            }
            let cr = Rect::from_min_size(
                pos2(
                    rect.min.x + px as f32 * cell_w,
                    rect.min.y + py as f32 * cell_h,
                ),
                vec2(cell_w, cell_h),
            );
            let col = if cond > 0 {
                Color32::from_rgba_unmultiplied(76, 175, 80, 130)
            } else {
                Color32::from_rgba_unmultiplied(210, 70, 70, 130)
            };
            p.rect_filled(cr, CornerRadius::ZERO, col);
        }
    }
    p.rect_stroke(rect, CornerRadius::ZERO, t.hairline(), StrokeKind::Inside);

    // 2. Stacked tile preview in the center
    let tile_rect = Rect::from_center_size(rect.center(), vec2(24.0, 24.0));
    let tint = if rule.active && !group_locked {
        Color32::WHITE
    } else {
        Color32::from_white_alpha(120)
    };

    if rule.tile_rects.len() > 1 {
        let back_r = tile_rect.translate(vec2(2.0, -2.0));
        p.rect_filled(back_r, CornerRadius::ZERO, t.sunken);
        p.rect_stroke(
            back_r,
            CornerRadius::ZERO,
            Stroke::new(1.0, t.ink),
            StrokeKind::Inside,
        );
    }

    if let Some(first_tr) = rule.tile_rects.first() {
        let fallback_ts_id = def.primary_tileset_id();
        let tr_ts = first_tr
            .tileset_id
            .or(fallback_ts_id)
            .and_then(|id| app.project.defs.tileset(id));
        let tr_tex = tr_ts.and_then(|ts| app.assets.load_texture(ui.ctx(), &ts.path).ok());
        p.rect_filled(tile_rect, CornerRadius::ZERO, t.panel);
        draw_auto_tile_rect_composite(
            &p,
            tile_rect.shrink(1.0),
            tr_ts.or(tileset),
            tr_tex.as_ref().or(tileset_tex),
            first_tr,
            rule.flip_x,
            rule.flip_y,
            tint,
        );
        p.rect_stroke(
            tile_rect,
            CornerRadius::ZERO,
            Stroke::new(1.0, t.ink_strong),
            StrokeKind::Inside,
        );
    } else {
        p.rect_filled(tile_rect, CornerRadius::ZERO, t.panel);
        p.rect_stroke(
            tile_rect,
            CornerRadius::ZERO,
            t.hairline(),
            StrokeKind::Inside,
        );
    }
}

fn open_rule_tile_picker(
    app: &ShellApp,
    state: &mut LayerViewState,
    def: &LayerDef,
    group_id: lc_core::id::AutoRuleGroupId,
    rule_id: AutoRuleId,
) {
    if let Some(ts_id) = state
        .active_auto_tileset_id
        .or_else(|| def.primary_tileset_id())
    {
        let mut picker = TilePicker::new();
        picker.available_tilesets = def
            .effective_tileset_ids()
            .into_iter()
            .filter_map(|id| {
                app.project
                    .defs
                    .tileset(id)
                    .map(|ts| (id, ts.name.clone()))
            })
            .collect();
        picker.open(None, Some(ts_id), None);
        state.auto_tile_picker = Some((def.id, group_id, rule_id, picker));
    }
}

fn next_rule_id(def: &LayerDef) -> AutoRuleId {
    AutoRuleId(
        def.auto_rule_groups
            .iter()
            .flat_map(|g| g.rules.iter())
            .map(|r| r.id.0)
            .max()
            .unwrap_or(0)
            .saturating_add(1),
    )
}
