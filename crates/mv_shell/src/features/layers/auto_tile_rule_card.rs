//! Fleiya-style Auto-Tile Rule array row (drag handle, rule badge, mini pattern + output tile,
//! concise mode/tile summary, eye toggle, and `⋮` menu). Rule properties live in the `Properties` panel.

use egui::{
    pos2, vec2, Button, Color32, CornerRadius, CursorIcon, Frame, Margin, Rect, Response, RichText,
    Sense, Stroke, StrokeKind, TextureHandle, Ui,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::Tokens;
use mv_core::auto_rules::{AutoLayerRuleDef, AutoLayerRuleGroup, AutoRuleTileMode};
use mv_core::defs::{LayerDef, TilesetDef};
use mv_core::id::AutoRuleId;
use mv_feature_layers::{AddAutoRuleCommand, RemoveAutoRuleCommand, UpdateAutoRuleCommand};
use mv_ui_api::AssetService;

use super::auto_tile_groups_col::render_switch_pill;
use super::rule_pattern_widget::draw_auto_tile_rect_composite;
use super::state::{CenterAutoMode, LayerViewState};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::context_menu::{show_context_menu, MenuAnchor, MenuItem};
use crate::shared::ui::drag_list::draw_drag_handle;
use crate::shared::ui::tile_picker::TilePicker;

/// Renders one Fleiya-style Rule array row inside an expanded rule group card.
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
    let row_bg = if is_sel { t.panel } else { t.sunken };
    let row_stroke = if is_sel {
        Stroke::new(1.5, t.accent)
    } else {
        t.hairline()
    };

    let mut drag_handle_resp: Option<Response> = None;
    let mut draft = rule.clone();
    let mut changed = false;
    let can_edit = interactive && !group_locked;

    let card_resp = Frame::new()
        .fill(row_bg)
        .corner_radius(CornerRadius::same(3))
        .inner_margin(Margin::symmetric(6, 4))
        .show(ui, |ui| {
            let inner_w = (list_w - 14.0).max(160.0);
            let row_h = 30.0;
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);

            ui.allocate_ui_with_layout(
                vec2(inner_w, row_h),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.spacing_mut().item_spacing.x = 5.0;

                    // 1. Drag handle
                    let (handle_rect, handle_resp) = ui.allocate_exact_size(
                        vec2(12.0, row_h),
                        if can_edit {
                            Sense::drag()
                        } else {
                            Sense::hover()
                        },
                    );
                    let handle_color = if !can_edit {
                        t.faint.gamma_multiply(0.4)
                    } else if handle_resp.hovered() || handle_resp.dragged() {
                        t.ink_strong
                    } else {
                        t.muted
                    };
                    draw_drag_handle(ui.painter(), handle_rect, handle_color);
                    if can_edit && handle_resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::Grab);
                    }
                    if can_edit {
                        drag_handle_resp = Some(handle_resp);
                    }

                    // 2. Monospace rule ID badge
                    ui.label(
                        RichText::new(format!("#{}", rule.id.0))
                            .size(10.5)
                            .monospace()
                            .color(if is_sel { t.accent_ink } else { t.muted }),
                    );

                    // 3. Mini pattern + stacked output tile preview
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
                        select_rule(state, grp.id, rule.id, group_locked);
                    }

                    // 4. Concise summary label (all detailed properties live in Properties panel)
                    let summary = format_rule_summary(rule);
                    let label_w = (ui.available_width() - 44.0).max(40.0);
                    let summary_resp = ui
                        .allocate_ui(vec2(label_w, row_h), |ui| {
                            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.add(
                                    egui::Label::new(RichText::new(summary).size(11.5).color(
                                        if rule.active && !group_locked {
                                            t.ink_strong
                                        } else {
                                            t.muted
                                        },
                                    ))
                                    .truncate()
                                    .sense(Sense::click()),
                                )
                            })
                            .inner
                        })
                        .inner;
                    if summary_resp.double_clicked() && can_edit {
                        open_rule_tile_picker(app, state, def, grp.id, rule.id);
                    } else if summary_resp.clicked() && interactive {
                        select_rule(state, grp.id, rule.id, group_locked);
                    }

                    // 5. Right controls: Eye toggle + `⋮` context menu
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        render_rule_context_menu(
                            app,
                            ui,
                            t,
                            state,
                            def,
                            grp,
                            rule,
                            group_locked,
                            can_edit,
                        );
                        if render_switch_pill(ui, t, rule.active, interactive) {
                            draft.active = !draft.active;
                            changed = true;
                        }
                    });
                },
            );
        })
        .response;

    // Draw the outline inside the fixed card rect. `Frame::stroke` reserves
    // layout space, so a thicker selected border would resize the whole list
    // and make the rules panel jump when the selection moves.
    ui.painter().rect_stroke(
        card_resp.rect,
        CornerRadius::same(3),
        row_stroke,
        StrokeKind::Inside,
    );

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
        select_rule(state, grp.id, rule.id, group_locked);
    }
    (card_resp.rect, drag_handle_resp)
}

fn select_rule(
    state: &mut LayerViewState,
    gid: mv_core::id::AutoRuleGroupId,
    rid: AutoRuleId,
    group_locked: bool,
) {
    state.selected_group_id = Some(gid);
    if group_locked {
        // Locked groups have no editable rules. Select only the group and keep
        // the Rules Assistant closed unless the user explicitly opens it from
        // the group's context menu; auto-opening it puts a modal backdrop over
        // the whole workspace and blocks the other panels.
        state.selected_rule_id = None;
    } else {
        state.selected_rule_id = Some(rid);
    }
    state.center_auto_mode = CenterAutoMode::RuleEditor;
}

fn format_rule_summary(rule: &AutoLayerRuleDef) -> String {
    let mode = match rule.tile_mode {
        AutoRuleTileMode::Single => "Single",
        AutoRuleTileMode::Stamp => "Stamp",
    };
    let count = rule.tile_rects.len();
    if count == 0 {
        format!("{mode} • empty")
    } else {
        let unit = if rule.tile_mode == AutoRuleTileMode::Stamp {
            if count == 1 {
                "rect"
            } else {
                "rects"
            }
        } else if count == 1 {
            "tile"
        } else {
            "tiles"
        };
        format!("{mode} • {count} {unit}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RuleMenuAction {
    EditPattern,
    PickTile,
    Copy,
    Cut,
    Paste,
    Duplicate,
    Delete,
}

pub(super) fn rule_menu_items(state: &LayerViewState) -> Vec<MenuItem<RuleMenuAction>> {
    let mut items = vec![
        MenuItem::action(
            RuleMenuAction::EditPattern,
            "Edit Rule Pattern",
            Icon::Pencil,
        ),
        MenuItem::action(
            RuleMenuAction::PickTile,
            "Pick Output Tile...",
            Icon::Tileset,
        ),
        MenuItem::separator(),
        MenuItem::action(RuleMenuAction::Copy, "Copy Rule", Icon::Copy),
        MenuItem::action(RuleMenuAction::Cut, "Cut Rule", Icon::Clear),
    ];
    items.push(MenuItem::action_enabled(
        state.copied_rule.is_some(),
        RuleMenuAction::Paste,
        "Paste Rule",
        Icon::Paste,
    ));
    items.push(MenuItem::action(
        RuleMenuAction::Duplicate,
        "Duplicate Rule",
        Icon::Duplicate,
    ));
    items.push(MenuItem::separator());
    items.push(MenuItem::destructive(
        RuleMenuAction::Delete,
        "Delete Rule",
        Icon::Delete,
    ));
    items
}

#[allow(clippy::too_many_arguments)]
fn render_rule_context_menu(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    grp: &AutoLayerRuleGroup,
    rule: &AutoLayerRuleDef,
    group_locked: bool,
    can_edit: bool,
) {
    let m = ui.add_enabled(
        can_edit,
        Button::new(Icon::DotsThreeVertical.rich(
            ui.ctx(),
            12.0,
            if group_locked { t.faint } else { t.muted },
        ))
        .frame(false),
    );
    if !can_edit {
        return;
    }
    show_rule_context_menu(app, ui, MenuAnchor::button(&m), state, def, grp, rule);
}

fn show_rule_context_menu(
    app: &mut ShellApp,
    ui: &mut Ui,
    anchor: MenuAnchor<'_>,
    state: &mut LayerViewState,
    def: &LayerDef,
    grp: &AutoLayerRuleGroup,
    rule: &AutoLayerRuleDef,
) {
    let items = rule_menu_items(state);
    let Some(action) = show_context_menu(ui, anchor, &items) else {
        return;
    };
    execute_rule_menu_action(app, state, def, grp, rule, action);
}

pub(super) fn execute_rule_menu_action(
    app: &mut ShellApp,
    state: &mut LayerViewState,
    def: &LayerDef,
    grp: &AutoLayerRuleGroup,
    rule: &AutoLayerRuleDef,
    action: RuleMenuAction,
) {
    match action {
        RuleMenuAction::EditPattern => {
            state.selected_group_id = Some(grp.id);
            state.selected_rule_id = Some(rule.id);
            state.center_auto_mode = CenterAutoMode::RuleEditor;
        }
        RuleMenuAction::PickTile => {
            open_rule_tile_picker(app, state, def, grp.id, rule.id);
        }
        RuleMenuAction::Copy => {
            state.copied_rule = Some(rule.clone());
        }
        RuleMenuAction::Cut => {
            state.copied_rule = Some(rule.clone());
            app.execute_command(Box::new(RemoveAutoRuleCommand::new(
                def.id, grp.id, rule.id,
            )));
        }
        RuleMenuAction::Paste => {
            if let Some(mut pasted) = state.copied_rule.clone() {
                let rid = next_rule_id(def);
                pasted.id = rid;
                app.execute_command(Box::new(AddAutoRuleCommand::new(def.id, grp.id, pasted)));
                state.selected_group_id = Some(grp.id);
                state.selected_rule_id = Some(rid);
                state.center_auto_mode = CenterAutoMode::RuleEditor;
            }
        }
        RuleMenuAction::Duplicate => {
            let mut dup = rule.clone();
            let rid = next_rule_id(def);
            dup.id = rid;
            app.execute_command(Box::new(AddAutoRuleCommand::new(def.id, grp.id, dup)));
            state.selected_group_id = Some(grp.id);
            state.selected_rule_id = Some(rid);
            state.center_auto_mode = CenterAutoMode::RuleEditor;
        }
        RuleMenuAction::Delete => {
            app.execute_command(Box::new(RemoveAutoRuleCommand::new(
                def.id, grp.id, rule.id,
            )));
        }
    }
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
    let tile_rect = Rect::from_center_size(rect.center(), vec2(18.0, 18.0));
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

pub(crate) fn configure_layer_tile_picker(
    app: &ShellApp,
    state: &LayerViewState,
    def: &LayerDef,
    initial_ts_id: Option<mv_core::id::TilesetDefId>,
    initial_sel: Option<crate::shared::ui::tile_bounds::TileRect>,
) -> Option<TilePicker> {
    let bound_ids = def.effective_tileset_ids();
    configure_tile_picker(
        app,
        &bound_ids,
        def.primary_tileset_id(),
        initial_ts_id.or(state.active_auto_tileset_id),
        initial_sel,
    )
}

/// Builds a [`TilePicker`] scoped to an explicit tileset list.
///
/// The first entry (or `primary_id`) is labelled `DEFAULT`, and every other
/// project tileset is offered under `PROJECT TILESETS` so the floating combo
/// can switch freely.
pub(crate) fn configure_tile_picker(
    app: &ShellApp,
    tileset_ids: &[mv_core::id::TilesetDefId],
    primary_id: Option<mv_core::id::TilesetDefId>,
    initial_ts_id: Option<mv_core::id::TilesetDefId>,
    initial_sel: Option<crate::shared::ui::tile_bounds::TileRect>,
) -> Option<TilePicker> {
    let ts_id = initial_ts_id
        .or(primary_id)
        .or_else(|| tileset_ids.first().copied())
        .or_else(|| app.project.defs.atlas_tilesets().next().map(|ts| ts.id))?;
    let primary_id = primary_id.or_else(|| tileset_ids.first().copied());
    let mut picker = TilePicker::new();
    picker.available_tilesets = tileset_ids
        .iter()
        .filter_map(|id| {
            app.project.defs.tileset(*id).map(|ts| {
                let label = if Some(ts.id) == primary_id {
                    format!("{} (DEFAULT)", ts.name)
                } else {
                    ts.name.clone()
                };
                (*id, label)
            })
        })
        .collect();
    picker.project_tilesets = app
        .project
        .defs
        .tilesets
        .iter()
        .filter(|ts| !tileset_ids.contains(&ts.id))
        .map(|ts| (ts.id, ts.name.clone()))
        .collect();
    picker.open(None, Some(ts_id), initial_sel);
    Some(picker)
}

pub(crate) fn open_rule_tile_picker(
    app: &ShellApp,
    state: &mut LayerViewState,
    def: &LayerDef,
    group_id: mv_core::id::AutoRuleGroupId,
    rule_id: AutoRuleId,
) {
    open_rule_tile_picker_at(app, state, def, group_id, rule_id, None, None, None);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn open_rule_tile_picker_at(
    app: &ShellApp,
    state: &mut LayerViewState,
    def: &LayerDef,
    group_id: mv_core::id::AutoRuleGroupId,
    rule_id: AutoRuleId,
    replace_index: Option<usize>,
    initial_ts_id: Option<mv_core::id::TilesetDefId>,
    initial_sel: Option<crate::shared::ui::tile_bounds::TileRect>,
) {
    if let Some(picker) = configure_layer_tile_picker(app, state, def, initial_ts_id, initial_sel) {
        state.auto_tile_picker = Some(super::state::AutoRuleTilePickerState {
            layer_id: def.id,
            group_id,
            rule_id,
            replace_index,
            picker,
        });
    }
}

pub(super) fn next_rule_id(def: &LayerDef) -> AutoRuleId {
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

#[cfg(test)]
mod tests {
    use super::render_compact_rule_card;
    use crate::features::editor::shell_app::ShellApp;
    use crate::features::layers::state::LayerViewState;
    use egui::{vec2, Context, Pos2, RawInput, Rect};
    use mv_canvas::theme::{self, ThemeChoice, Tokens};
    use mv_core::auto_rules::{AutoLayerRuleDef, AutoLayerRuleGroup, AutoTileRect};
    use mv_core::defs::LayerDef;
    use mv_core::id::{AutoRuleGroupId, AutoRuleId, LayerDefId};
    use mv_core::layer::LayerKind;
    use mv_core::project::Project;

    fn collect_texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, Rect)> {
        fn walk(shape: &egui::Shape, out: &mut Vec<(String, Rect)>) {
            match shape {
                egui::Shape::Text(t) => {
                    out.push((
                        t.galley.text().to_string(),
                        t.galley.rect.translate(t.pos.to_vec2()),
                    ));
                }
                egui::Shape::Vec(v) => {
                    for c in v {
                        walk(c, out);
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for cs in shapes {
            walk(&cs.shape, &mut out);
        }
        out
    }

    #[test]
    fn rule_array_row_uses_feliya_layout_without_ldtk_inline_modifiers() {
        let mut project = Project::new("RuleRowTest");
        let mut layer = LayerDef::new(LayerDefId::new(1), "Collisions", LayerKind::IntGrid);
        let mut rule = AutoLayerRuleDef::new(AutoRuleId(1));
        rule.chance = 0.5;
        rule.x_modulo = 3;
        rule.y_modulo = 2;
        rule.perlin_active = true;
        rule.tile_rects.push(AutoTileRect::single(4));
        let mut grp = AutoLayerRuleGroup::new(AutoRuleGroupId(1), "Walls");
        grp.rules.push(rule.clone());
        layer.auto_rule_groups.push(grp.clone());
        project.defs.layers.push(layer.clone());

        let mut app = ShellApp::new(project);
        let mut state = LayerViewState::default();
        let ctx = Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, ThemeChoice::Dark);

        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(320.0, 200.0))),
                ..Default::default()
            },
            |ui| {
                let t = Tokens::get(ui.ctx());
                render_compact_rule_card(
                    &mut app, ui, &t, &mut state, &layer, &grp, &rule, 290.0, false, None, None,
                    true,
                );
            },
        );
        out.textures_delta.clear();

        let texts: Vec<String> = collect_texts(&out.shapes)
            .into_iter()
            .map(|(s, _)| s)
            .collect();

        assert!(
            texts.iter().any(|s| s.contains("Single")),
            "Feliya rule row should show concise rule summary; texts={texts:?}"
        );
        assert!(
            !texts.iter().any(|s| s == "50"
                || s == "%"
                || s == "3-2"
                || s == "P"
                || s == "X"
                || s == "Y"),
            "LDtk 2x5 inline modifiers must be removed from rule row; texts={texts:?}"
        );
    }
}
