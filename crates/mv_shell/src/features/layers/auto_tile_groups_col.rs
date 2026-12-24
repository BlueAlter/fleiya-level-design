//! Left `RULES` column (`278px`) for `AUTO TILE` matching LDtk Screenshots 9, 10, & Assistant #1.

use egui::{
    pos2, vec2, Align2, Button, Color32, CornerRadius, CursorIcon, FontId, Frame, Margin, Rect,
    Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle, Ui,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::combo_item::ComboUiExt;
use mv_core::auto_rules::{AutoLayerRuleDef, AutoLayerRuleGroup, IntGridValueGroupDef};
use mv_core::defs::{IntGridValueDef, LayerDef, TilesetDef};
use mv_core::id::{AutoRuleGroupId, AutoRuleId};
use mv_feature_layers::{
    AddAutoRuleCommand, AddAutoRuleGroupCommand, ReorderAutoRuleGroupsCommand,
    ReorderAutoRulesCommand, RerollAutoSeedCommand, UpdateAutoRuleGroupCommand,
};

use super::auto_tile_rule_card::render_compact_rule_card;
use super::group_context_menu::show_group_context_menu;
use super::rule_pattern_widget::{
    condition_color_and_label, draw_tile_in_rect, draw_tile_ref_in_rect, draw_tileset_rect_in_rect,
};
use super::state::{CenterAutoMode, LayerViewState, RulesAssistantState};
use super::type_settings_card::active_level_auto_seed;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::context_menu::{show_context_menu, MenuAnchor, MenuItem};
use crate::shared::ui::drag_list::{
    draw_drag_handle, paint_placeholder, DragListState, DragOutcome, DragTheme,
};
use crate::shared::ui::reorder::{reorder_item, Slot as DragSlot};
use crate::shared::ui::workspace_metrics::CONTROL_HEIGHT_COMPACT;

#[derive(Clone, Copy, PartialEq, Eq)]
enum AddGroupAction {
    Assistant,
    Terrain,
    SolidBorders,
    Empty,
}

/// Renders the left `RULES` stack (`+ GROUP` Assistant/Terrain/Preset/Empty menu, `RANDOMIZE`, `Render`, colored groups).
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
    let show_randomize = def.layer_has_auto_rules();
    let group_w = if show_randomize {
        ((full_w - icon_w - 12.0) * 0.5).max(56.0)
    } else {
        (full_w - icon_w - 6.0).max(56.0)
    };
    let half_w = ((full_w - icon_w - 12.0) * 0.5).max(56.0);

    ui.allocate_ui_with_layout(
        vec2(full_w, CONTROL_HEIGHT_COMPACT),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let grp_btn = Button::new(
                RichText::new(format!("{} GROUP", Icon::Add.glyph()))
                    .font(FontId::new(11.5, mv_canvas::icons::family(ui.ctx())))
                    .strong()
                    .color(t.invert_fg),
            )
            .fill(t.accent)
            .stroke(Stroke::new(1.0, t.accent))
            .corner_radius(CornerRadius::ZERO)
            .min_size(vec2(group_w, CONTROL_HEIGHT_COMPACT));
            let grp_resp = ui.add_sized([group_w, CONTROL_HEIGHT_COMPACT], grp_btn);
            if interactive {
                let add_items = [
                    MenuItem::action(
                        AddGroupAction::Assistant,
                        "Use Assistant (Recommended)",
                        Icon::AutoLayer,
                    ),
                    MenuItem::action(
                        AddGroupAction::Terrain,
                        "Terrain (Always Locked)",
                        Icon::Lock,
                    ),
                    MenuItem::action(
                        AddGroupAction::SolidBorders,
                        "Solid 3x3 Borders",
                        Icon::Grid,
                    ),
                    MenuItem::separator(),
                    MenuItem::action(AddGroupAction::Empty, "Create Empty Group", Icon::Folder),
                ];
                if let Some(action) =
                    show_context_menu(ui, MenuAnchor::button(&grp_resp), &add_items)
                {
                    let def_val = source_values.first().map(|v| v.value).unwrap_or(1);
                    let def_name = source_values
                        .first()
                        .map(|v| v.name.clone())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "AutoTerrain".to_string());
                    match action {
                        AddGroupAction::Assistant => {
                            state.assistant =
                                RulesAssistantState::for_layer(def.id, def_val, &def_name);
                            state.center_auto_mode = CenterAutoMode::RulesAssistant;
                        }
                        AddGroupAction::Terrain => {
                            let mut asst = RulesAssistantState::for_layer(
                                def.id,
                                def_val,
                                &format!("{def_name} Terrain"),
                            );
                            asst.terrain_locked = true;
                            asst.preset = mv_feature_layers::AutoRuleWizardPreset::AssistantSlots;
                            state.assistant = asst;
                            state.center_auto_mode = CenterAutoMode::RulesAssistant;
                        }
                        AddGroupAction::SolidBorders => {
                            let mut asst = RulesAssistantState::for_layer(
                                def.id,
                                def_val,
                                &format!("{def_name} Borders"),
                            );
                            asst.preset = mv_feature_layers::AutoRuleWizardPreset::SolidBorders3x3;
                            state.assistant = asst;
                            state.center_auto_mode = CenterAutoMode::RulesAssistant;
                        }
                        AddGroupAction::Empty => {
                            let gid = next_group_id(def);
                            let grp = AutoLayerRuleGroup::new(gid, format!("Group_{}", gid.0));
                            app.execute_command(Box::new(AddAutoRuleGroupCommand::new(
                                def.id, grp,
                            )));
                            state.selected_group_id = Some(gid);
                            state.selected_rule_id = None;
                            state.center_auto_mode = CenterAutoMode::RuleEditor;
                        }
                    }
                }
            }

            if show_randomize {
                let active_seed_target = active_level_auto_seed(app, def.id);
                let can_randomize = active_seed_target.is_some();
                let rand_btn = Button::new(
                    RichText::new(format!("{} RANDOMIZE", Icon::Shuffle.glyph()))
                        .font(FontId::new(11.0, mv_canvas::icons::family(ui.ctx())))
                        .color(if can_randomize { t.ink_strong } else { t.muted }),
                )
                .fill(if can_randomize {
                    t.accent.gamma_multiply(0.75)
                } else {
                    t.sunken
                })
                .stroke(Stroke::new(
                    1.0,
                    if can_randomize { t.accent } else { t.line },
                ))
                .corner_radius(CornerRadius::ZERO)
                .min_size(vec2(half_w, CONTROL_HEIGHT_COMPACT));
                let rand_resp = ui
                    .add_enabled(can_randomize, rand_btn)
                    .on_hover_text("Reroll auto-layer randomization seed for active level")
                    .on_disabled_hover_text("Open a level that uses this layer");
                if rand_resp.clicked() && interactive {
                    if let Some((level_id, _)) = active_seed_target {
                        let next_seed = mv_core::layer::random_auto_seed();
                        app.execute_command(Box::new(RerollAutoSeedCommand::new(
                            level_id, def.id, next_seed,
                        )));
                    }
                }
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
                        if ui.combo_item(active_ts_id == Some(ts.id), lbl).clicked() && interactive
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
        let empty_resp = Frame::new()
            .fill(t.panel)
            .stroke(t.hairline())
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(Margin::same(12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(
                        "No rule groups yet. Right-click here to paste a group, or click '+ GROUP'.",
                    )
                    .size(11.5)
                    .color(t.muted),
                );
            })
            .response;
        if interactive {
            // Sense::click so the empty panel itself can receive a right-click.
            let panel_resp = ui.interact(
                empty_resp.rect,
                ui.make_persistent_id(("auto_rules_empty_panel", def.id)),
                Sense::click(),
            );
            match show_context_menu(
                ui,
                MenuAnchor::context_menu(&panel_resp),
                &[
                    MenuItem::action_enabled(
                        state.copied_rule_group.is_some(),
                        "paste_group",
                        "Paste Group",
                        Icon::Paste,
                    ),
                    MenuItem::action("empty_group", "Create Empty Group", Icon::Folder),
                ],
            ) {
                Some("paste_group") => {
                    if let Some(clip) = state.copied_rule_group.clone() {
                        let cloned = clone_group_with_new_ids(def, &clip, false);
                        let new_gid = cloned.id;
                        app.execute_command(Box::new(AddAutoRuleGroupCommand::new(
                            def.id, cloned,
                        )));
                        state.selected_group_id = Some(new_gid);
                    }
                }
                Some("empty_group") => {
                    let gid = next_group_id(def);
                    let grp = AutoLayerRuleGroup::new(gid, format!("Group_{}", gid.0));
                    app.execute_command(Box::new(AddAutoRuleGroupCommand::new(def.id, grp)));
                    state.selected_group_id = Some(gid);
                    state.selected_rule_id = None;
                    state.center_auto_mode = CenterAutoMode::RuleEditor;
                }
                _ => {}
            }
        }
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
                            if hr.drag_started_by(egui::PointerButton::Primary) {
                                group_drag_start = Some((g_idx, blk_rect));
                            }
                        }
                    }
                }
                ui.add_space(6.0);
            }

            if interactive {
                // Empty strip below the groups: right-click target for Paste Group
                // (e.g. pasting into another layer) when no group row is under the cursor.
                let (_strip_rect, strip_resp) =
                    ui.allocate_exact_size(vec2(list_w, 36.0), Sense::click());
                if let Some("paste_group") = show_context_menu(
                    ui,
                    MenuAnchor::context_menu(&strip_resp),
                    &[MenuItem::action_enabled(
                        state.copied_rule_group.is_some(),
                        "paste_group",
                        "Paste Group",
                        Icon::Paste,
                    )],
                ) {
                    if let Some(clip) = state.copied_rule_group.clone() {
                        let cloned = clone_group_with_new_ids(def, &clip, false);
                        let new_gid = cloned.id;
                        app.execute_command(Box::new(AddAutoRuleGroupCommand::new(
                            def.id, cloned,
                        )));
                        state.selected_group_id = Some(new_gid);
                    }
                }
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

    if app.session.selected_auto_rule_group != state.selected_group_id
        || app.session.selected_auto_rule != state.selected_rule_id
    {
        app.session.selected_auto_rule_group = state.selected_group_id;
        app.session.selected_auto_rule = state.selected_rule_id;
    }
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

    let card_stroke = if is_grp_sel {
        Stroke::new(1.5, t.accent)
    } else {
        Stroke::new(1.0, t.line)
    };
    let mut header_ctx_resp: Option<Response> = None;
    let blk_resp = Frame::new()
        .fill(t.panel)
        .corner_radius(CornerRadius::same(4))
        // Reserve a 22px left gutter inside the card so the drag handle sits left-center on the full card height
        .inner_margin(Margin {
            left: 22,
            right: 8,
            top: 6,
            bottom: 6,
        })
        .show(ui, |ui| {
            let inner_w = (list_w - 32.0).max(120.0);
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);
            ui.spacing_mut().item_spacing.y = 6.0;

            // Row 1: Collapse + color/icon swatch + group name + menu + eye (drag handle is rendered left-center on rail)
            ui.allocate_ui_with_layout(
                vec2(inner_w, 24.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;

                    let collapse_icon = if is_collapsed {
                        Icon::ChevronRight
                    } else {
                        Icon::ChevronDown
                    };
                    if ui
                        .add_sized(
                            [18.0, 20.0],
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

                    let biome_enum = super::auto_tile_modifiers::resolve_layer_biome_enum(app, def);
                    let biome_val = biome_enum.as_ref().and_then(|ed| {
                        grp.required_biome_values.iter().find_map(|req| {
                            ed.values.iter().find(|v| v.id.eq_ignore_ascii_case(req))
                        })
                    });

                    let (thumb_r, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
                    if let Some(icon_rect) = grp.icon {
                        draw_tileset_rect_in_rect(
                            app,
                            ui.ctx(),
                            ui.painter(),
                            thumb_r,
                            Some(icon_rect),
                            grp_col,
                        );
                    } else if let Some(bv) = biome_val {
                        let bcol = Color32::from_rgba_unmultiplied(
                            bv.color[0],
                            bv.color[1],
                            bv.color[2],
                            255,
                        );
                        if !draw_tile_ref_in_rect(
                            app,
                            ui.ctx(),
                            ui.painter(),
                            thumb_r,
                            bv.tile,
                            bcol,
                        ) {
                            ui.painter().text(
                                thumb_r.center(),
                                Align2::CENTER_CENTER,
                                bv.id.chars().next().unwrap_or('B').to_string(),
                                FontId::proportional(11.0),
                                Color32::WHITE,
                            );
                        }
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

                    let name_w = (ui.available_width() - 52.0).max(32.0);
                    if state.renaming_group_id == Some(grp.id) && interactive {
                        let edit_resp = ui
                            .allocate_ui(vec2(name_w, 22.0), |ui| {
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
                        let clicked_outside = ui.input(|i| {
                            i.pointer.any_pressed()
                                && i.pointer
                                    .interact_pos()
                                    .is_some_and(|pos| !edit_resp.rect.contains(pos))
                        });
                        if esc {
                            state.renaming_group_id = None;
                        } else if enter || edit_resp.lost_focus() || clicked_outside {
                            let trimmed = state.group_rename_buf.trim();
                            if !trimmed.is_empty() && trimmed != grp.name {
                                let mut upd = grp.clone();
                                upd.name = trimmed.to_string();
                                app.execute_command(Box::new(UpdateAutoRuleGroupCommand::new(
                                    def.id, upd,
                                )));
                            }
                            state.renaming_group_id = None;
                        }
                    } else {
                        let name_resp = ui
                            .allocate_ui(vec2(name_w, 22.0), |ui| {
                                ui.with_layout(
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&grp.name).size(12.0).strong().color(
                                                    if grp.active { t.ink_strong } else { t.muted },
                                                ),
                                            )
                                            .truncate()
                                            .sense(Sense::click()),
                                        )
                                    },
                                )
                                .inner
                            })
                            .inner;
                        if name_resp.double_clicked() && interactive {
                            state.selected_group_id = Some(grp.id);
                            state.renaming_group_id = Some(grp.id);
                            state.group_rename_buf = grp.name.clone();
                        } else if name_resp.clicked() && interactive {
                            // Select only: collapsing is the chevron's job. Toggling here
                            // would collapse the group on the first click of a rename
                            // double-click, hiding the field the user is about to edit.
                            state.selected_group_id = Some(grp.id);
                        }
                        header_ctx_resp = Some(name_resp);
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let menu_btn = ui.add(
                            Button::new(Icon::DotsThreeVertical.rich(ui.ctx(), 13.0, t.ink_strong))
                                .frame(false),
                        );
                        if interactive {
                            show_group_context_menu(
                                app,
                                ui,
                                MenuAnchor::button(&menu_btn),
                                state,
                                def,
                                grp,
                                source_values,
                            );
                        }

                        if render_switch_pill(ui, t, grp.active, interactive) {
                            let mut upd = grp.clone();
                            upd.active = !grp.active;
                            app.execute_command(Box::new(UpdateAutoRuleGroupCommand::new(
                                def.id, upd,
                            )));
                        }
                    });
                },
            );

            // Row 2: Nested Fleiya Array section (matching custom_data_item.rs)
            if !is_collapsed {
                ui.horizontal(|ui| {
                    let meta = if grp.terrain_locked {
                        format!("Terrain (Locked) • {} item(s)", grp.rules.len())
                    } else if grp.uses_wizard {
                        format!("Rules (Locked) • {} item(s)", grp.rules.len())
                    } else if grp.is_optional {
                        format!("Rules (Optional) • {} item(s)", grp.rules.len())
                    } else {
                        format!("Rules • {} item(s)", grp.rules.len())
                    };
                    ui.label(RichText::new(meta).size(11.0).color(t.muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if grp.uses_wizard || grp.terrain_locked {
                            let lock_tip = if grp.terrain_locked {
                                "Terrain group is always locked"
                            } else {
                                "Managed by Rules Assistant. Use ⋮ > Edit in Assistant, or unlock to edit manually."
                            };
                            ui.label(Icon::Lock.rich(ui.ctx(), 12.0, t.faint))
                                .on_hover_text(lock_tip);
                        } else if ui
                            .add_enabled(interactive, egui::Button::new("+ Add"))
                            .clicked()
                            && interactive
                        {
                            add_rule_to_group(app, state, def, grp.id, source_values);
                        }
                    });
                });

                if !grp.rules.is_empty() {
                    let rule_drag_id = ui.make_persistent_id(("auto_rules_drag", def.id, grp.id));
                    let mut rule_drag: DragListState = ui
                        .ctx()
                        .data_mut(|d| d.get_temp(rule_drag_id).unwrap_or_default());
                    let rule_slots = rule_drag.layout(grp.rules.len());
                    let mut rule_slot_rects = Vec::with_capacity(rule_slots.len());
                    let mut rule_drag_start: Option<(usize, Rect)> = None;
                    let drag_theme = DragTheme::from_accent(t.accent);

                    ui.vertical(|ui| {
                        ui.set_max_width(inner_w);
                        ui.spacing_mut().item_spacing.y = 4.0;
                        for slot in &rule_slots {
                            match *slot {
                                DragSlot::Placeholder => {
                                    let h = rule_drag.row_size().map(|s| s.y).unwrap_or(38.0);
                                    let (rect, _) =
                                        ui.allocate_exact_size(vec2(inner_w, h), Sense::hover());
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
                                        inner_w,
                                        grp.uses_wizard,
                                        tileset,
                                        tileset_tex,
                                        interactive,
                                    );
                                    rule_slot_rects.push(card_rect);
                                    if let Some(hr) = handle_resp {
                                        if hr.drag_started_by(egui::PointerButton::Primary) {
                                            rule_drag_start = Some((r_idx, card_rect));
                                        }
                                    }
                                }
                            }
                        }
                    });

                    if interactive {
                        if let Some((from, rect)) = rule_drag_start {
                            rule_drag.begin(ui.ctx(), from, rect);
                        }
                        rule_drag.update(ui, &rule_slot_rects, &drag_theme);
                        if let DragOutcome::Dropped { from, to } = rule_drag.finish(ui) {
                            let mut order: Vec<AutoRuleId> =
                                grp.rules.iter().map(|r| r.id).collect();
                            reorder_item(&mut order, from, to);
                            app.execute_command(Box::new(ReorderAutoRulesCommand::new(
                                def.id, grp.id, order,
                            )));
                        }
                    }
                    ui.ctx()
                        .data_mut(|d| d.insert_temp(rule_drag_id, rule_drag));
                }
            }
        });

    let blk_rect = blk_resp.response.rect;
    // Inside the card rect so the selected outline never changes the card's
    // layout size (a `Frame::stroke` would widen the card by its width and make
    // the whole rules column jump when a group is selected).
    ui.painter().rect_stroke(
        blk_rect,
        CornerRadius::same(4),
        card_stroke,
        StrokeKind::Inside,
    );
    if interactive {
        if let Some(ref hdr_resp) = header_ctx_resp {
            show_group_context_menu(
                app,
                ui,
                MenuAnchor::context_menu(hdr_resp),
                state,
                def,
                grp,
                source_values,
            );
        }
        // Right-click anywhere else on the card (meta row / empty rules area) opens the
        // group menu too, so Paste Rule works without aiming at a rule row. Skipped over
        // the name (its own menu above) and over a rule row (the rule's own menu).
        let over_name = header_ctx_resp.as_ref().is_some_and(|r| {
            ui.input(|i| i.pointer.hover_pos().is_some_and(|p| r.rect.contains(p)))
        });
        let menu_id = ui.make_persistent_id(("group_block_ctx", def.id, grp.id));
        if !over_name
            && state.hovered_rule_id.is_none()
            && state.renaming_group_id != Some(grp.id)
            && blk_resp.response.hovered()
            && ui.input(|i| i.pointer.secondary_clicked())
        {
            egui::Popup::open_id(ui.ctx(), menu_id);
        }
        show_group_context_menu(
            app,
            ui,
            MenuAnchor::context_menu_with_id(&blk_resp.response, menu_id),
            state,
            def,
            grp,
            source_values,
        );
    }

    // Left-center drag handle centered vertically across the full group card rail
    let rail_rect = Rect::from_min_max(
        pos2(blk_rect.min.x + 3.0, blk_rect.min.y + 4.0),
        pos2(blk_rect.min.x + 19.0, blk_rect.max.y - 4.0),
    );
    let handle_resp = ui.interact(
        rail_rect,
        ui.make_persistent_id(("grp_left_center_drag", def.id, grp.id)),
        if interactive {
            Sense::drag()
        } else {
            Sense::hover()
        },
    );
    let handle_rect = Rect::from_center_size(rail_rect.center(), vec2(12.0, 20.0));
    let handle_color = if !interactive {
        t.faint.gamma_multiply(0.4)
    } else if handle_resp.hovered() || handle_resp.dragged() {
        t.ink_strong
    } else {
        t.muted
    };
    draw_drag_handle(ui.painter(), handle_rect, handle_color);
    if interactive && handle_resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }

    (blk_rect, interactive.then_some(handle_resp))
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

pub(crate) fn add_rule_to_group(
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
    let Some(first_val) = source_values.first() else {
        state.error_message = Some("Add an IntGrid value first".to_string());
        return;
    };
    let mut rule = AutoLayerRuleDef::new(rid);
    rule.resize_pattern(7);
    rule.set_pattern_at(3, 3, first_val.value);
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
