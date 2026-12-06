//! Left `RULES` column (`278px`) for `AUTO TILE` matching LDtk Screenshots 9, 10, & Assistant #1.

use egui::{
    vec2, Button, Color32, CornerRadius, CursorIcon, FontId, Frame, Margin, Popup, Rect, Response,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, Ui,
};
use lc_canvas::icons::Icon;
use lc_canvas::theme::Tokens;
use lc_core::auto_rules::{AutoLayerRuleDef, AutoLayerRuleGroup, IntGridValueGroupDef};
use lc_core::defs::{IntGridValueDef, LayerDef, TilesetDef};
use lc_core::id::{AutoRuleGroupId, AutoRuleId};
use lc_feature_layers::{
    AddAutoRuleCommand, AddAutoRuleGroupCommand, RemoveAutoRuleGroupCommand,
    ReorderAutoRuleGroupsCommand, ReorderAutoRulesCommand, UpdateAutoRuleGroupCommand,
};

use super::auto_tile_rule_card::render_compact_rule_card;
use super::rule_pattern_widget::{
    condition_color_and_label, draw_tile_in_rect, draw_tileset_rect_in_rect,
};
use super::state::{CenterAutoMode, LayerViewState, RulesAssistantState};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::drag_list::{
    draw_drag_handle, paint_placeholder, DragListState, DragOutcome, DragTheme,
};
use crate::shared::ui::reorder::{reorder_item, Slot as DragSlot};
use crate::shared::ui::workspace_metrics::CONTROL_HEIGHT_COMPACT;

/// Renders the left `RULES` stack (`+ GROUP` Assistant/Empty menu, `RANDOMIZE`, `Render`, colored groups).
#[allow(clippy::too_many_arguments)]
pub fn render_groups_and_rules_col(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    source_values: &[IntGridValueDef],
    source_groups: &[IntGridValueGroupDef],
    tileset: Option<&TilesetDef>,
    tileset_tex: Option<&TextureHandle>,
    interactive: bool,
) {
    state.hovered_rule_id = None;
    let full_w = ui.available_width().max(140.0);
    let icon_w = CONTROL_HEIGHT_COMPACT;
    let half_w = ((full_w - icon_w - 12.0) * 0.5).max(56.0);

    ui.allocate_ui_with_layout(
        vec2(full_w, CONTROL_HEIGHT_COMPACT),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let grp_btn = Button::new(
                RichText::new(format!("{} GROUP", Icon::Add.glyph()))
                    .font(FontId::new(11.5, lc_canvas::icons::family(ui.ctx())))
                    .strong()
                    .color(t.invert_fg),
            )
            .fill(t.accent)
            .corner_radius(CornerRadius::ZERO)
            .min_size(vec2(half_w, CONTROL_HEIGHT_COMPACT));
            let grp_resp = ui.add_sized([half_w, CONTROL_HEIGHT_COMPACT], grp_btn);
            if interactive {
                Popup::menu(&grp_resp).show(|ui| {
                    if ui
                        .button(format!(
                            "{} USE ASSISTANT (RECOMMENDED)",
                            Icon::AutoLayer.glyph()
                        ))
                        .clicked()
                    {
                        let def_val = source_values.first().map(|v| v.value).unwrap_or(1);
                        let def_name = source_values
                            .first()
                            .map(|v| v.name.clone())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| "AutoTerrain".to_string());
                        state.assistant =
                            RulesAssistantState::for_layer(def.id, def_val, &def_name);
                        state.center_auto_mode = CenterAutoMode::RulesAssistant;
                        ui.close();
                    }
                    if ui
                        .button(format!("{} CREATE AN EMPTY GROUP", Icon::Folder.glyph()))
                        .clicked()
                    {
                        let gid = next_group_id(def);
                        let grp = AutoLayerRuleGroup::new(gid, format!("Group_{}", gid.0));
                        app.execute_command(Box::new(AddAutoRuleGroupCommand::new(def.id, grp)));
                        state.selected_group_id = Some(gid);
                        state.selected_rule_id = None;
                        state.center_auto_mode = CenterAutoMode::RuleEditor;
                        ui.close();
                    }
                });
            }

            let rand_btn = Button::new(
                RichText::new(format!("{} RANDOMIZE", Icon::Shuffle.glyph()))
                    .font(FontId::new(11.0, lc_canvas::icons::family(ui.ctx())))
                    .color(t.ink_strong),
            )
            .fill(t.accent.gamma_multiply(0.75))
            .corner_radius(CornerRadius::ZERO)
            .min_size(vec2(half_w, CONTROL_HEIGHT_COMPACT));
            if ui
                .add_sized([half_w, CONTROL_HEIGHT_COMPACT], rand_btn)
                .on_hover_text("Reroll auto-layer randomization seed")
                .clicked()
                && interactive
            {
                state.sandbox_seed = state.sandbox_seed.wrapping_add(1).max(1);
            }

            let render_icon = Icon::Eye;
            let render_style = if state.show_render_preview {
                crate::shared::ui::icon_button::IconButtonStyle::bordered()
                    .selected(true)
                    .square()
            } else {
                crate::shared::ui::icon_button::IconButtonStyle::bordered().square()
            };
            if crate::shared::ui::icon_button::icon_button(
                ui,
                render_icon,
                CONTROL_HEIGHT_COMPACT,
                render_style,
            )
            .on_hover_text("Toggle live auto-rule render preview")
            .clicked()
                && interactive
            {
                state.show_render_preview = !state.show_render_preview;
            }
        },
    );

    ui.add_space(4.0);
    let bound_ts = def.effective_tileset_ids();
    if bound_ts.len() > 1 {
        let active_ts_id = state
            .active_auto_tileset_id
            .filter(|id| bound_ts.contains(id))
            .or_else(|| bound_ts.first().copied());
        let active_label = active_ts_id
            .and_then(|id| app.project.defs.tileset(id))
            .map(|ts| {
                if Some(ts.id) == def.primary_tileset_id() {
                    format!("{} (DEFAULT)", ts.name)
                } else {
                    ts.name.clone()
                }
            })
            .unwrap_or_else(|| "Select tileset...".to_string());
        ui.spacing_mut().interact_size.y = 22.0;
        egui::ComboBox::from_id_salt(("auto_rules_tileset_switcher", def.id))
            .selected_text(active_label)
            .width(full_w)
            .truncate()
            .show_ui(ui, |ui| {
                for ts_id in &bound_ts {
                    if let Some(ts) = app.project.defs.tileset(*ts_id) {
                        let lbl = if Some(ts.id) == def.primary_tileset_id() {
                            format!("{} (DEFAULT)", ts.name)
                        } else {
                            ts.name.clone()
                        };
                        if ui
                            .selectable_label(active_ts_id == Some(ts.id), lbl)
                            .clicked()
                            && interactive
                        {
                            state.active_auto_tileset_id = Some(ts.id);
                        }
                    }
                }
            });
    } else {
        let ts_label = tileset
            .map(|ts| format!("{} (DEFAULT)", ts.name))
            .unwrap_or_else(|| "No tileset bound".to_string());
        Frame::new()
            .fill(t.sunken)
            .stroke(t.hairline())
            .corner_radius(CornerRadius::ZERO)
            .outer_margin(Margin::symmetric(1, 0))
            .inner_margin(Margin::symmetric(8, 4))
            .show(ui, |ui| {
                let ts_inner_w = (full_w - 18.0).max(120.0);
                ui.set_width(ts_inner_w);
                ui.set_max_width(ts_inner_w);
                ui.label(RichText::new(ts_label).size(11.0).color(t.muted));
            });
    }
    ui.add_space(6.0);

    if def.auto_rule_groups.is_empty() {
        Frame::new()
            .fill(t.panel)
            .stroke(t.hairline())
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(
                        "No rule groups yet. Click '+ GROUP' -> 'USE ASSISTANT' or 'CREATE AN EMPTY GROUP'.",
                    )
                    .size(11.5)
                    .color(t.muted),
                );
            });
        return;
    }

    let mut scroll = egui::style::ScrollStyle::thin();
    scroll.floating_allocated_width = 0.0;
    ui.style_mut().spacing.scroll = scroll;

    let max_h = ui.available_height().max(120.0);
    ScrollArea::vertical()
        .id_salt(("auto_rules_stack_scroll", def.id))
        .max_height(max_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let list_w = full_w;
            ui.set_width(list_w);
            ui.set_max_width(list_w);
            let group_drag_id = ui.make_persistent_id(("auto_rule_groups_drag", def.id));
            let mut group_drag: DragListState = ui
                .ctx()
                .data_mut(|d| d.get_temp(group_drag_id).unwrap_or_default());
            let group_count = def.auto_rule_groups.len();
            let group_slots = group_drag.layout(group_count);
            let mut group_slot_rects = Vec::with_capacity(group_slots.len());
            let mut group_drag_start: Option<(usize, Rect)> = None;
            let drag_theme = DragTheme::from_accent(t.accent);

            for slot in &group_slots {
                match *slot {
                    DragSlot::Placeholder => {
                        let h = group_drag.row_size().map(|s| s.y).unwrap_or(28.0);
                        let (rect, _) = ui.allocate_exact_size(vec2(list_w, h), Sense::hover());
                        paint_placeholder(ui.painter(), rect, &drag_theme);
                        group_slot_rects.push(rect);
                    }
                    DragSlot::Item(g_idx) => {
                        let Some(grp) = def.auto_rule_groups.get(g_idx) else {
                            continue;
                        };
                        let (blk_rect, handle_resp) = render_colored_group_block(
                            app,
                            ui,
                            t,
                            state,
                            def,
                            grp,
                            list_w,
                            source_values,
                            source_groups,
                            tileset,
                            tileset_tex,
                            interactive,
                        );
                        group_slot_rects.push(blk_rect);
                        if let Some(hr) = handle_resp {
                            if hr.drag_started() {
                                group_drag_start = Some((g_idx, blk_rect));
                            }
                        }
                    }
                }
                ui.add_space(6.0);
            }

            if interactive {
                if let Some((from, rect)) = group_drag_start {
                    group_drag.begin(ui.ctx(), from, rect);
                }
                group_drag.update(ui, &group_slot_rects, &drag_theme);
                if let DragOutcome::Dropped { from, to } = group_drag.finish(ui) {
                    let mut order: Vec<AutoRuleGroupId> =
                        def.auto_rule_groups.iter().map(|g| g.id).collect();
                    reorder_item(&mut order, from, to);
                    app.execute_command(Box::new(ReorderAutoRuleGroupsCommand::new(def.id, order)));
                }
            }
            ui.ctx()
                .data_mut(|d| d.insert_temp(group_drag_id, group_drag));
        });
}

#[allow(clippy::too_many_arguments)]
fn render_colored_group_block(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    grp: &AutoLayerRuleGroup,
    list_w: f32,
    source_values: &[IntGridValueDef],
    source_groups: &[IntGridValueGroupDef],
    tileset: Option<&TilesetDef>,
    tileset_tex: Option<&TextureHandle>,
    interactive: bool,
) -> (Rect, Option<Response>) {
    let is_grp_sel = state.selected_group_id == Some(grp.id);
    let is_collapsed = state.collapsed_rule_groups.contains(&grp.id);
    let grp_col = resolve_group_header_color(t, grp, source_values, source_groups);

    let hdr_fill = if is_grp_sel {
        grp_col.gamma_multiply(0.45)
    } else {
        grp_col.gamma_multiply(0.28)
    };
    let mut handle_resp_out: Option<Response> = None;
    let blk_resp = ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.set_width(list_w);
        ui.set_max_width(list_w);
        Frame::new()
            .fill(hdr_fill)
            .stroke(Stroke::new(
                1.0,
                if is_grp_sel {
                    grp_col
                } else {
                    grp_col.gamma_multiply(0.55)
                },
            ))
            .corner_radius(CornerRadius::ZERO)
            .outer_margin(Margin::symmetric(1, 0))
            .inner_margin(Margin::symmetric(6, 4))
            .show(ui, |ui| {
                let inner_w = (list_w - 14.0).max(120.0);
                ui.set_width(inner_w);
                ui.set_max_width(inner_w);
                ui.allocate_ui_with_layout(
                    vec2(inner_w, 24.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let (handle_rect, handle_resp) =
                            ui.allocate_exact_size(vec2(12.0, 24.0), Sense::drag());
                        let handle_color = if handle_resp.hovered() || handle_resp.dragged() {
                            t.ink_strong
                        } else {
                            t.faint
                        };
                        draw_drag_handle(ui.painter(), handle_rect, handle_color);
                        if interactive && handle_resp.hovered() {
                            ui.ctx().set_cursor_icon(CursorIcon::Grab);
                        }
                        handle_resp_out = Some(handle_resp);

                        let collapse_icon = if is_collapsed {
                            Icon::ChevronRight
                        } else {
                            Icon::ChevronDown
                        };
                        if ui
                            .add_sized(
                                [16.0, 18.0],
                                Button::new(collapse_icon.rich(ui.ctx(), 11.0, t.ink_strong))
                                    .frame(false),
                            )
                            .on_hover_text(if is_collapsed {
                                "Expand group"
                            } else {
                                "Collapse group"
                            })
                            .clicked()
                            && interactive
                        {
                            if is_collapsed {
                                state.collapsed_rule_groups.remove(&grp.id);
                            } else {
                                state.collapsed_rule_groups.insert(grp.id);
                            }
                        }

                        if render_switch_pill(ui, t, grp.active, interactive) {
                            let mut upd = grp.clone();
                            upd.active = !grp.active;
                            app.execute_command(Box::new(UpdateAutoRuleGroupCommand::new(
                                def.id, upd,
                            )));
                        }

                        let (thumb_r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
                        if let Some(icon_rect) = grp.icon {
                            draw_tileset_rect_in_rect(
                                app,
                                ui.ctx(),
                                ui.painter(),
                                thumb_r,
                                Some(icon_rect),
                                grp_col,
                            );
                        } else if let Some(tid) = grp
                            .rules
                            .first()
                            .and_then(|r| r.tile_rects.first())
                            .and_then(|tr| tr.tiles.first().copied())
                        {
                            draw_tile_in_rect(
                                ui.painter(),
                                thumb_r,
                                tileset,
                                tileset_tex,
                                tid,
                                false,
                                false,
                                Color32::WHITE,
                            );
                        } else {
                            draw_tileset_rect_in_rect(
                                app,
                                ui.ctx(),
                                ui.painter(),
                                thumb_r,
                                None,
                                grp_col,
                            );
                        }

                        let name_w = (ui.available_width() - 44.0).max(32.0);
                        if state.renaming_group_id == Some(grp.id) && interactive {
                            let edit_resp = ui
                                .allocate_ui(vec2(name_w, 20.0), |ui| {
                                    let te = egui::TextEdit::singleline(&mut state.group_rename_buf)
                                        .desired_width(name_w);
                                    ui.add(te)
                                })
                                .inner;
                            if !edit_resp.has_focus() {
                                edit_resp.request_focus();
                            }
                            let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                            let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
                            if esc {
                                state.renaming_group_id = None;
                            } else if enter || edit_resp.lost_focus() {
                                let trimmed = state.group_rename_buf.trim();
                                if !trimmed.is_empty() && trimmed != grp.name {
                                    let mut upd = grp.clone();
                                    upd.name = trimmed.to_string();
                                    app.execute_command(Box::new(
                                        UpdateAutoRuleGroupCommand::new(def.id, upd),
                                    ));
                                }
                                state.renaming_group_id = None;
                            }
                        } else {
                            let name_resp = ui
                                .allocate_ui(vec2(name_w, 20.0), |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(&grp.name)
                                                .size(12.0)
                                                .strong()
                                                .color(if grp.active {
                                                    t.ink_strong
                                                } else {
                                                    t.muted
                                                }),
                                        )
                                        .truncate()
                                        .sense(Sense::click()),
                                    )
                                })
                                .inner;
                            if name_resp.double_clicked() && interactive {
                                state.selected_group_id = Some(grp.id);
                                state.renaming_group_id = Some(grp.id);
                                state.group_rename_buf = grp.name.clone();
                            } else if name_resp.clicked() && interactive {
                                state.selected_group_id = Some(grp.id);
                                if is_collapsed {
                                    state.collapsed_rule_groups.remove(&grp.id);
                                } else {
                                    state.collapsed_rule_groups.insert(grp.id);
                                }
                            }
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 3.0;
                            let menu_btn = ui.add(
                                Button::new(
                                    Icon::DotsThreeVertical.rich(ui.ctx(), 13.0, t.ink_strong),
                                )
                                .frame(false),
                            );
                            if interactive {
                                Popup::menu(&menu_btn).show(|ui| {
                                    ui.set_min_width(250.0);
                                    // Top icon action bar: Copy, Cut, Paste, Duplicate (x2), Delete
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        let bar_btn_w = 44.0;
                                        if ui
                                            .add_sized(
                                                [bar_btn_w, 26.0],
                                                Button::new(Icon::Copy.rich(ui.ctx(), 13.0, t.ink_strong))
                                                    .fill(t.sunken)
                                                    .corner_radius(CornerRadius::ZERO),
                                            )
                                            .on_hover_text("Copy group")
                                            .clicked()
                                        {
                                            state.copied_rule_group = Some(grp.clone());
                                            ui.close();
                                        }
                                        if ui
                                            .add_sized(
                                                [bar_btn_w, 26.0],
                                                Button::new(Icon::Clear.rich(ui.ctx(), 13.0, t.ink_strong))
                                                    .fill(t.sunken)
                                                    .corner_radius(CornerRadius::ZERO),
                                            )
                                            .on_hover_text("Cut group")
                                            .clicked()
                                        {
                                            state.copied_rule_group = Some(grp.clone());
                                            app.execute_command(Box::new(
                                                RemoveAutoRuleGroupCommand::new(def.id, grp.id),
                                            ));
                                            ui.close();
                                        }
                                        let has_clip = state.copied_rule_group.is_some();
                                        if ui
                                            .add_enabled(
                                                has_clip,
                                                Button::new(Icon::Paste.rich(
                                                    ui.ctx(),
                                                    13.0,
                                                    if has_clip { t.ink_strong } else { t.faint },
                                                ))
                                                .fill(t.sunken)
                                                .corner_radius(CornerRadius::ZERO)
                                                .min_size(vec2(bar_btn_w, 26.0)),
                                            )
                                            .on_hover_text("Paste group")
                                            .clicked()
                                        {
                                            if let Some(clip) = state.copied_rule_group.clone() {
                                                let cloned = clone_group_with_new_ids(def, &clip, false);
                                                let new_gid = cloned.id;
                                                app.execute_command(Box::new(
                                                    AddAutoRuleGroupCommand::new(def.id, cloned),
                                                ));
                                                state.selected_group_id = Some(new_gid);
                                            }
                                            ui.close();
                                        }
                                        if ui
                                            .add_sized(
                                                [bar_btn_w, 26.0],
                                                Button::new(
                                                    RichText::new("x2")
                                                        .size(12.0)
                                                        .strong()
                                                        .color(t.ink_strong),
                                                )
                                                .fill(t.sunken)
                                                .corner_radius(CornerRadius::ZERO),
                                            )
                                            .on_hover_text("Duplicate group")
                                            .clicked()
                                        {
                                            let cloned = clone_group_with_new_ids(def, grp, true);
                                            let new_gid = cloned.id;
                                            app.execute_command(Box::new(
                                                AddAutoRuleGroupCommand::new(def.id, cloned),
                                            ));
                                            state.selected_group_id = Some(new_gid);
                                            ui.close();
                                        }
                                        if ui
                                            .add_sized(
                                                [bar_btn_w, 26.0],
                                                Button::new(
                                                    Icon::Delete.rich(ui.ctx(), 13.0, t.bad),
                                                )
                                                .fill(t.sunken)
                                                .corner_radius(CornerRadius::ZERO),
                                            )
                                            .on_hover_text("Delete group")
                                            .clicked()
                                        {
                                            app.execute_command(Box::new(
                                                RemoveAutoRuleGroupCommand::new(def.id, grp.id),
                                            ));
                                            ui.close();
                                        }
                                    });
                                    ui.separator();

                                    if grp.uses_wizard
                                        && ui.button("UNLOCK RULES (EDIT MANUALLY)").clicked()
                                    {
                                        let mut upd = grp.clone();
                                        upd.uses_wizard = false;
                                        app.execute_command(Box::new(
                                            UpdateAutoRuleGroupCommand::new(def.id, upd),
                                        ));
                                        state.selected_group_id = Some(grp.id);
                                        state.selected_rule_id = grp.rules.first().map(|r| r.id);
                                        ui.close();
                                    }
                                    if ui.button("RENAME").clicked() {
                                        state.selected_group_id = Some(grp.id);
                                        state.renaming_group_id = Some(grp.id);
                                        state.group_rename_buf = grp.name.clone();
                                        ui.close();
                                    }
                                    if ui.button("DUPLICATE AND REMAP").clicked() {
                                        let def_val =
                                            source_values.first().map(|v| v.value).unwrap_or(1);
                                        state.group_remap_modal =
                                            Some((grp.id, def_val, def_val));
                                        ui.close();
                                    }
                                    ui.separator();
                                    if ui
                                        .button(format!("{} ASSIGN GROUP COLOR", Icon::Palette.glyph()))
                                        .clicked()
                                    {
                                        state.group_color_modal = Some(grp.id);
                                        ui.close();
                                    }
                                    if ui
                                        .button(format!("{} ASSIGN GROUP ICON", Icon::Tileset.glyph()))
                                        .clicked()
                                    {
                                        if let Some(ts_id) = state
                                            .active_auto_tileset_id
                                            .or_else(|| def.primary_tileset_id())
                                        {
                                            let mut picker =
                                                crate::shared::ui::tile_picker::TilePicker::new();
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
                                            state.group_icon_picker = Some((grp.id, picker));
                                        }
                                        ui.close();
                                    }
                                    if grp.icon.is_some()
                                        && ui
                                            .button(format!("{} REMOVE GROUP ICON", Icon::Close.glyph()))
                                            .clicked()
                                    {
                                        let mut upd = grp.clone();
                                        upd.icon = None;
                                        app.execute_command(Box::new(
                                            UpdateAutoRuleGroupCommand::new(def.id, upd),
                                        ));
                                        ui.close();
                                    }
                                    ui.separator();
                                    if ui
                                        .button("EDIT \"OUT-OF-BOUNDS\" POLICY FOR ALL RULES")
                                        .clicked()
                                    {
                                        state.group_oob_modal = Some(grp.id);
                                        ui.close();
                                    }
                                    if ui.button("ASSIGN BIOME ENUM").clicked() {
                                        state.group_biome_modal = Some(grp.id);
                                        ui.close();
                                    }
                                    let opt_lbl = if grp.is_optional {
                                        "DISABLE OPTIONAL STATE"
                                    } else {
                                        "ENABLE OPTIONAL STATE"
                                    };
                                    if ui.button(opt_lbl).clicked() {
                                        let mut upd = grp.clone();
                                        upd.is_optional = !grp.is_optional;
                                        app.execute_command(Box::new(
                                            UpdateAutoRuleGroupCommand::new(def.id, upd),
                                        ));
                                        ui.close();
                                    }
                                });
                            }

                            if grp.uses_wizard {
                                ui.label(Icon::Lock.rich(ui.ctx(), 12.0, t.faint))
                                    .on_hover_text("Managed by Rules Assistant (unlock in ⋮ menu to edit manually)");
                            } else {
                                let add_rule_btn =
                                    Button::new(Icon::Add.rich(ui.ctx(), 12.0, t.invert_fg))
                                        .fill(t.accent)
                                        .corner_radius(CornerRadius::ZERO);
                                if ui
                                    .add_sized([20.0, 20.0], add_rule_btn)
                                    .on_hover_text("Add rule to this group")
                                    .clicked()
                                    && interactive
                                {
                                    add_rule_to_group(app, state, def, grp.id, source_values);
                                }
                            }
                        });
                    },
                );
            });

        if !is_collapsed {
            let rule_drag_id = ui.make_persistent_id(("auto_rules_drag", def.id, grp.id));
            let mut rule_drag: DragListState =
                ui.ctx().data_mut(|d| d.get_temp(rule_drag_id).unwrap_or_default());
            let rule_slots = rule_drag.layout(grp.rules.len());
            let mut rule_slot_rects = Vec::with_capacity(rule_slots.len());
            let mut rule_drag_start: Option<(usize, Rect)> = None;
            let drag_theme = DragTheme::from_accent(t.accent);

            for slot in &rule_slots {
                match *slot {
                    DragSlot::Placeholder => {
                        let h = rule_drag.row_size().map(|s| s.y).unwrap_or(44.0);
                        let (rect, _) = ui.allocate_exact_size(vec2(list_w, h), Sense::hover());
                        paint_placeholder(ui.painter(), rect, &drag_theme);
                        rule_slot_rects.push(rect);
                    }
                    DragSlot::Item(r_idx) => {
                        let Some(rule) = grp.rules.get(r_idx) else {
                            continue;
                        };
                        let (card_rect, handle_resp) = render_compact_rule_card(
                            app,
                            ui,
                            t,
                            state,
                            def,
                            grp,
                            rule,
                            list_w,
                            grp.uses_wizard,
                            tileset,
                            tileset_tex,
                            interactive,
                        );
                        rule_slot_rects.push(card_rect);
                        if let Some(hr) = handle_resp {
                            if hr.drag_started() {
                                rule_drag_start = Some((r_idx, card_rect));
                            }
                        }
                    }
                }
            }

            if interactive {
                if let Some((from, rect)) = rule_drag_start {
                    rule_drag.begin(ui.ctx(), from, rect);
                }
                rule_drag.update(ui, &rule_slot_rects, &drag_theme);
                if let DragOutcome::Dropped { from, to } = rule_drag.finish(ui) {
                    let mut order: Vec<AutoRuleId> = grp.rules.iter().map(|r| r.id).collect();
                    reorder_item(&mut order, from, to);
                    app.execute_command(Box::new(ReorderAutoRulesCommand::new(
                        def.id, grp.id, order,
                    )));
                }
            }
            ui.ctx().data_mut(|d| d.insert_temp(rule_drag_id, rule_drag));
        }
    });

    (
        blk_resp.response.rect,
        interactive.then_some(handle_resp_out).flatten(),
    )
}

pub(crate) fn render_switch_pill(ui: &mut Ui, t: &Tokens, active: bool, interactive: bool) -> bool {
    let icon = if active { Icon::Eye } else { Icon::EyeOff };
    let color = if active { t.ink_strong } else { t.muted };
    let resp = ui
        .add_enabled(
            interactive,
            Button::new(icon.rich(ui.ctx(), 13.0, color))
                .frame(false)
                .min_size(vec2(20.0, 20.0)),
        )
        .on_hover_text(if active {
            "Visible / Active (click to disable)"
        } else {
            "Hidden / Disabled (click to enable)"
        });
    interactive && resp.clicked()
}

fn add_rule_to_group(
    app: &mut ShellApp,
    state: &mut LayerViewState,
    def: &LayerDef,
    gid: AutoRuleGroupId,
    source_values: &[IntGridValueDef],
) {
    let rid = AutoRuleId(
        def.auto_rule_groups
            .iter()
            .flat_map(|g| g.rules.iter().map(|r| r.id.0))
            .max()
            .unwrap_or(0)
            .saturating_add(1),
    );
    let mut rule = AutoLayerRuleDef::new(rid);
    rule.resize_pattern(7);
    let dv = source_values.first().map(|v| v.value).unwrap_or(1);
    rule.set_pattern_at(3, 3, dv);
    app.execute_command(Box::new(AddAutoRuleCommand::new(def.id, gid, rule)));
    state.selected_group_id = Some(gid);
    state.selected_rule_id = Some(rid);
    state.center_auto_mode = CenterAutoMode::RuleEditor;
}

fn resolve_group_header_color(
    t: &Tokens,
    grp: &AutoLayerRuleGroup,
    source_values: &[IntGridValueDef],
    source_groups: &[IntGridValueGroupDef],
) -> Color32 {
    for r in &grp.rules {
        let half = r.size / 2;
        let cond = r.pattern_at(half, half);
        if cond != 0 {
            let (col, _) = condition_color_and_label(cond, source_values, source_groups);
            if col != Color32::TRANSPARENT {
                return col;
            }
        }
    }
    t.accent
}

fn next_group_id(def: &LayerDef) -> AutoRuleGroupId {
    AutoRuleGroupId(
        def.auto_rule_groups
            .iter()
            .map(|g| g.id.0)
            .max()
            .unwrap_or(0)
            .saturating_add(1),
    )
}

pub(crate) fn clone_group_with_new_ids(
    def: &LayerDef,
    src: &AutoLayerRuleGroup,
    add_copy_suffix: bool,
) -> AutoLayerRuleGroup {
    let new_gid = next_group_id(def);
    let mut next_rid = def
        .auto_rule_groups
        .iter()
        .flat_map(|g| g.rules.iter())
        .map(|r| r.id.0)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let mut cloned = src.clone();
    cloned.id = new_gid;
    if add_copy_suffix {
        cloned.name = format!("{} (Copy)", src.name);
    }
    for r in &mut cloned.rules {
        r.id = AutoRuleId(next_rid);
        next_rid = next_rid.saturating_add(1);
    }
    cloned
}
