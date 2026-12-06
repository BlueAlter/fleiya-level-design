//! `AUTO TILE` tab coordinator with strict uninteractable guard + 3-zone LDtk workbench
//! (`Left RULES` + `Center [Rule Editor | Auto-Layer Rules Assistant]` + `Right LIVE SANDBOX PREVIEW`).

use egui::{vec2, Color32, CornerRadius, Frame, Id, Margin, RichText, Sense, TextureHandle, Ui};
use lc_canvas::theme::Tokens;
use lc_core::auto_rules::{BiomeRequirementMode, IntGridValueGroupDef};
use lc_core::defs::{IntGridValueDef, LayerDef, TilesetDef};
use lc_core::layer::LayerKind;
use lc_ui_api::AssetService;

use super::auto_tile_groups_col::clone_group_with_new_ids;
use super::auto_tile_modifiers::render_auto_rule_tile_picker;
use super::auto_tile_pattern_col::render_pattern_and_output_col;
use super::rule_wizard::render_center_rules_assistant;
use super::state::{CenterAutoMode, LayerViewState};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::info_banner::info_banner;
use crate::shared::ui::tile_picker::{TilePickerEvent, TilesetData};
use lc_feature_layers::{AddAutoRuleGroupCommand, UpdateAutoRuleGroupCommand};

pub(super) struct AutoTileResolved {
    pub(super) interactive: bool,
    pub(super) source_layer: Option<LayerDef>,
    pub(super) source_values: Vec<IntGridValueDef>,
    pub(super) source_groups: Vec<IntGridValueGroupDef>,
    pub(super) tileset: Option<TilesetDef>,
    pub(super) tileset_tex: Option<TextureHandle>,
    pub(super) icon_tileset: Option<TilesetDef>,
    pub(super) icon_tex: Option<TextureHandle>,
}

pub(super) fn prepare_auto_tile_context(
    app: &ShellApp,
    ui: &Ui,
    state: &mut LayerViewState,
    def: &LayerDef,
) -> AutoTileResolved {
    let interactive = def.uses_auto_rules();

    let source_layer: Option<LayerDef> = match def.kind {
        LayerKind::IntGrid => Some(def.clone()),
        LayerKind::Auto => def
            .auto_source_layer_def_id
            .and_then(|sid| app.project.defs.layer(sid))
            .cloned(),
        _ => None,
    };
    let source_values: Vec<IntGridValueDef> = source_layer
        .as_ref()
        .map(|l| l.int_grid_values.clone())
        .unwrap_or_default();
    let source_groups: Vec<IntGridValueGroupDef> = source_layer
        .as_ref()
        .map(|l| l.int_grid_value_groups.clone())
        .unwrap_or_default();

    let bound_ts = def.effective_tileset_ids();
    if state
        .active_auto_tileset_id
        .is_none_or(|id| !bound_ts.contains(&id))
    {
        state.active_auto_tileset_id = bound_ts.first().copied();
    }
    let active_ts_id = state
        .active_auto_tileset_id
        .or_else(|| def.primary_tileset_id());
    let tileset: Option<TilesetDef> = active_ts_id
        .and_then(|tid| app.project.defs.tileset(tid))
        .cloned();
    let tileset_tex: Option<TextureHandle> = tileset
        .as_ref()
        .and_then(|ts| app.assets.load_texture(ui.ctx(), &ts.path).ok());

    let icon_tileset: Option<TilesetDef> = source_layer
        .as_ref()
        .and_then(|src| src.effective_int_grid_icons_tileset())
        .or(active_ts_id)
        .and_then(|tid| app.project.defs.tileset(tid))
        .cloned();
    let icon_tex: Option<TextureHandle> = icon_tileset
        .as_ref()
        .and_then(|ts| app.assets.load_texture(ui.ctx(), &ts.path).ok());

    if let Some(first_grp) = def.auto_rule_groups.first() {
        let grp_valid = state
            .selected_group_id
            .is_some_and(|gid| def.rule_group(gid).is_some());
        if !grp_valid {
            state.selected_group_id = Some(first_grp.id);
        }
        if let Some(gid) = state.selected_group_id {
            if let Some(grp) = def.rule_group(gid) {
                if grp.uses_wizard {
                    state.selected_rule_id = None;
                } else {
                    let rule_valid = state
                        .selected_rule_id
                        .is_some_and(|rid| grp.rule(rid).is_some());
                    if !rule_valid {
                        state.selected_rule_id = grp.rules.first().map(|r| r.id);
                    }
                }
            }
        }
    } else {
        state.selected_group_id = None;
        state.selected_rule_id = None;
    }

    AutoTileResolved {
        interactive,
        source_layer,
        source_values,
        source_groups,
        tileset,
        tileset_tex,
        icon_tileset,
        icon_tex,
    }
}

/// Renders the center `AUTO TILE` wizard/editor area for `def`.
pub fn render_auto_tile_tab(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
) {
    let ctx = prepare_auto_tile_context(app, ui, state, def);

    if !ctx.interactive {
        let lock_reason = match def.kind {
            LayerKind::Tiles => {
                "Auto-Tile Rules are disabled for Tiles layers. Pick an IntGrid or Auto-Layer in the top-right panel."
            }
            LayerKind::Entities => {
                "Auto-Tile Rules are disabled for Entities layers. Pick an IntGrid or Auto-Layer in the top-right panel."
            }
            LayerKind::IntGrid => {
                "This IntGrid layer has no bound Tileset. Bind an Auto-layer tileset in LAYERS DEF -> INTGRID SETTINGS to unlock Auto-Tile Rules."
            }
            LayerKind::Auto => "Auto-Layer locked.",
        };
        info_banner::<fn(&mut Ui)>(ui, t, lock_reason, None);
        ui.add_space(6.0);
    }

    let body_rect = ui.available_rect_before_wrap();
    let wizard_open = ctx.interactive && state.center_auto_mode == CenterAutoMode::RulesAssistant;
    let any_group_modal = state.group_color_modal.is_some()
        || state.group_oob_modal.is_some()
        || state.group_biome_modal.is_some()
        || state.group_remap_modal.is_some();
    let modal_open = ctx.interactive && any_group_modal;
    let center_enabled = ctx.interactive && !wizard_open && !modal_open;
    ui.add_enabled_ui(center_enabled, |ui| {
        render_auto_tile_body(
            app,
            ui,
            t,
            state,
            def,
            ctx.source_layer.as_ref(),
            &ctx.source_values,
            &ctx.source_groups,
            ctx.tileset.as_ref(),
            ctx.tileset_tex.as_ref(),
            ctx.icon_tileset.as_ref(),
            ctx.icon_tex.as_ref(),
            center_enabled,
        );
    });

    if !ctx.interactive {
        let _lock_guard = ui.interact(
            body_rect,
            Id::new(("auto_tile_uninteractable_guard", def.id)),
            Sense::click_and_drag(),
        );
    } else if wizard_open {
        let _lock_guard = ui.interact(
            body_rect,
            Id::new(("auto_tile_wizard_lock_guard", def.id)),
            Sense::click_and_drag(),
        );

        let screen_rect = ui.ctx().content_rect();
        egui::Area::new(Id::new("auto_rules_assistant_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen_rect.min)
            .show(ui.ctx(), |ui| {
                let (_, bg_resp) =
                    ui.allocate_exact_size(screen_rect.size(), Sense::click_and_drag());
                ui.painter().rect_filled(
                    bg_resp.rect,
                    CornerRadius::ZERO,
                    Color32::from_black_alpha(150),
                );
            });

        let mut open = true;
        let win_w = (screen_rect.width() * 0.78).clamp(620.0, 960.0).round();
        let win_h = (screen_rect.height() * 0.78).clamp(480.0, 720.0).round();
        let inner_w = (win_w - 24.0).max(200.0);
        let inner_h = (win_h - 48.0).max(200.0);
        egui::Window::new("AUTO-LAYER RULES ASSISTANT")
            .id(Id::new("auto_rules_assistant_dialog"))
            .order(egui::Order::Foreground)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .fixed_size([win_w, win_h])
            .min_size([win_w, win_h])
            .max_size([win_w, win_h])
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .frame(
                Frame::window(ui.style())
                    .fill(t.panel)
                    .stroke(t.outline())
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::same(12)),
            )
            .show(ui.ctx(), |ui| {
                crate::shared::ui::split_panel::lock_fixed_bounds(
                    ui,
                    vec2(inner_w, inner_h),
                    |ui| {
                        render_center_rules_assistant(
                            app,
                            ui,
                            t,
                            state,
                            def,
                            &ctx.source_values,
                            ctx.tileset.as_ref(),
                            ctx.tileset_tex.as_ref(),
                            true,
                        );
                    },
                );
            });

        if !open || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            state.center_auto_mode = CenterAutoMode::RuleEditor;
        }
    } else if modal_open {
        let _lock_guard = ui.interact(
            body_rect,
            Id::new(("auto_tile_rule_modal_lock_guard", def.id)),
            Sense::click_and_drag(),
        );
        render_group_context_modals(app, ui, t, state, def, &ctx.source_values);
    } else if state.group_icon_picker.is_some() {
        render_group_icon_picker(app, ui, state, def);
    } else {
        render_auto_rule_tile_picker(app, ui, state, def);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_auto_tile_body(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    source_layer: Option<&LayerDef>,
    source_values: &[IntGridValueDef],
    source_groups: &[IntGridValueGroupDef],
    tileset: Option<&TilesetDef>,
    tileset_tex: Option<&TextureHandle>,
    icon_tileset: Option<&TilesetDef>,
    icon_tex: Option<&TextureHandle>,
    interactive: bool,
) {
    if interactive
        && def.kind == LayerKind::Auto
        && (source_layer.is_none() || !def.has_any_tileset())
    {
        info_banner::<fn(&mut Ui)>(
            ui,
            t,
            "Assign both an Auto-Layer source and Auto-layer tileset in LAYERS DEF so Auto-Layer rules can match IntGrid values.",
            None,
        );
        ui.add_space(6.0);
    }

    // Center Rule Editor fills the entire center area
    render_pattern_and_output_col(
        app,
        ui,
        t,
        state,
        def,
        source_values,
        source_groups,
        tileset,
        tileset_tex,
        icon_tileset,
        icon_tex,
        interactive,
    );
}

fn render_group_context_modals(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    source_values: &[IntGridValueDef],
) {
    let screen_rect = ui.ctx().content_rect();
    egui::Area::new(Id::new("auto_group_modal_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(screen_rect.min)
        .show(ui.ctx(), |ui| {
            let (_, bg_resp) = ui.allocate_exact_size(screen_rect.size(), Sense::click_and_drag());
            ui.painter().rect_filled(
                bg_resp.rect,
                CornerRadius::ZERO,
                Color32::from_black_alpha(150),
            );
        });

    // 1. Group Color Modal
    if let Some(gid) = state.group_color_modal {
        if let Some(grp) = def.rule_group(gid).cloned() {
            let mut open = true;
            egui::Window::new(format!("GROUP COLOR — {}", grp.name))
                .id(Id::new("group_color_modal_win"))
                .order(egui::Order::Foreground)
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .pivot(egui::Align2::CENTER_CENTER)
                .default_pos(screen_rect.center())
                .show(ui.ctx(), |ui| {
                    let mut c = grp.color.unwrap_or([90, 140, 220, 255]);
                    let mut col32 = Color32::from_rgba_unmultiplied(c[0], c[1], c[2], 255);
                    if ui.color_edit_button_srgba(&mut col32).changed() {
                        c = [col32.r(), col32.g(), col32.b(), 255];
                        let mut upd = grp.clone();
                        upd.color = Some(c);
                        app.execute_command(Box::new(UpdateAutoRuleGroupCommand::new(def.id, upd)));
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("Clear Color").clicked() {
                            let mut upd = grp.clone();
                            upd.color = None;
                            app.execute_command(Box::new(UpdateAutoRuleGroupCommand::new(
                                def.id, upd,
                            )));
                            state.group_color_modal = None;
                        }
                        if ui.button("Done").clicked() {
                            state.group_color_modal = None;
                        }
                    });
                });
            if !open || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                state.group_color_modal = None;
            }
        } else {
            state.group_color_modal = None;
        }
        return;
    }

    // 2. Batch Out-of-Bounds Policy Modal
    if let Some(gid) = state.group_oob_modal {
        if let Some(grp) = def.rule_group(gid).cloned() {
            let mut open = true;
            egui::Window::new(format!("OUT-OF-BOUNDS POLICY — {}", grp.name))
                .id(Id::new("group_oob_modal_win"))
                .order(egui::Order::Foreground)
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .pivot(egui::Align2::CENTER_CENTER)
                .default_pos(screen_rect.center())
                .show(ui.ctx(), |ui| {
                    ui.label(
                        RichText::new("Apply Out-of-Bounds policy to all rules in this group:")
                            .size(11.5)
                            .color(t.muted),
                    );
                    ui.add_space(6.0);
                    let mut picked: Option<Option<i32>> = None;
                    if ui.button("Ignore outside bounds (default)").clicked() {
                        picked = Some(None);
                    }
                    if ui.button("0 - Empty cells").clicked() {
                        picked = Some(Some(0));
                    }
                    for v in source_values {
                        if ui.button(format!("{} - {}", v.value, v.name)).clicked() {
                            picked = Some(Some(v.value));
                        }
                    }
                    if let Some(val) = picked {
                        let mut upd = grp.clone();
                        for r in &mut upd.rules {
                            r.out_of_bounds_value = val;
                        }
                        app.execute_command(Box::new(UpdateAutoRuleGroupCommand::new(def.id, upd)));
                        state.group_oob_modal = None;
                    }
                });
            if !open || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                state.group_oob_modal = None;
            }
        } else {
            state.group_oob_modal = None;
        }
        return;
    }

    // 3. Assign Biome Enum Modal
    if let Some(gid) = state.group_biome_modal {
        if let Some(grp) = def.rule_group(gid).cloned() {
            let mut open = true;
            egui::Window::new(format!("BIOME ENUM — {}", grp.name))
                .id(Id::new("group_biome_modal_win"))
                .order(egui::Order::Foreground)
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .pivot(egui::Align2::CENTER_CENTER)
                .default_pos(screen_rect.center())
                .show(ui.ctx(), |ui| {
                    let mut upd = grp.clone();
                    let mut changed = false;
                    let mut buf = upd.required_biome_values.join(", ");
                    ui.label(
                        RichText::new("Required Biome Values (comma-separated):")
                            .size(11.0)
                            .color(t.muted),
                    );
                    if ui.text_edit_singleline(&mut buf).changed() {
                        upd.required_biome_values = buf
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        changed = true;
                    }
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(
                                upd.biome_requirement_mode == BiomeRequirementMode::Require,
                                "Require",
                            )
                            .clicked()
                        {
                            upd.biome_requirement_mode = BiomeRequirementMode::Require;
                            changed = true;
                        }
                        if ui
                            .selectable_label(
                                upd.biome_requirement_mode == BiomeRequirementMode::Exclude,
                                "Exclude",
                            )
                            .clicked()
                        {
                            upd.biome_requirement_mode = BiomeRequirementMode::Exclude;
                            changed = true;
                        }
                    });
                    if changed {
                        app.execute_command(Box::new(UpdateAutoRuleGroupCommand::new(def.id, upd)));
                    }
                    if ui.button("Done").clicked() {
                        state.group_biome_modal = None;
                    }
                });
            if !open || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                state.group_biome_modal = None;
            }
        } else {
            state.group_biome_modal = None;
        }
        return;
    }

    // 4. Duplicate and Remap Modal
    if let Some((gid, mut from_val, mut to_val)) = state.group_remap_modal {
        if let Some(grp) = def.rule_group(gid).cloned() {
            let mut open = true;
            let mut commit = false;
            let mut cancel_clicked = false;
            egui::Window::new(format!("DUPLICATE & REMAP — {}", grp.name))
                .id(Id::new("group_remap_modal_win"))
                .order(egui::Order::Foreground)
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .pivot(egui::Align2::CENTER_CENTER)
                .default_pos(screen_rect.center())
                .show(ui.ctx(), |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("From IntGrid ID:").size(11.0).color(t.muted));
                        ui.add(egui::DragValue::new(&mut from_val).range(1..=999));
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("To IntGrid ID:").size(11.0).color(t.muted));
                        ui.add(egui::DragValue::new(&mut to_val).range(1..=999));
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("Duplicate & Remap").clicked() {
                            commit = true;
                        }
                        if ui.button("Cancel").clicked() {
                            cancel_clicked = true;
                        }
                    });
                });
            if commit {
                let mut cloned = clone_group_with_new_ids(def, &grp, true);
                for r in &mut cloned.rules {
                    for cell in &mut r.pattern {
                        if *cell == from_val {
                            *cell = to_val;
                        } else if *cell == -from_val {
                            *cell = -to_val;
                        }
                    }
                }
                let new_gid = cloned.id;
                app.execute_command(Box::new(AddAutoRuleGroupCommand::new(def.id, cloned)));
                state.selected_group_id = Some(new_gid);
                state.group_remap_modal = None;
            } else if cancel_clicked || !open || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                state.group_remap_modal = None;
            } else {
                state.group_remap_modal = Some((gid, from_val, to_val));
            }
        } else {
            state.group_remap_modal = None;
        }
    }
}

fn render_group_icon_picker(
    app: &mut ShellApp,
    ui: &mut Ui,
    state: &mut LayerViewState,
    def: &LayerDef,
) {
    let Some((gid, mut picker)) = state.group_icon_picker.take() else {
        return;
    };
    let Some(ts_id) = picker.tileset_id else {
        return;
    };
    let Some(ts) = app.project.defs.tileset(ts_id).cloned() else {
        return;
    };
    let ts_data = TilesetData::from(&ts);
    let current_sel = picker.selected_tile_rect;
    let mut close = false;
    match picker.show(ui.ctx(), &ts_data, current_sel) {
        TilePickerEvent::Selected(tile_rect) => {
            if let Some(grp) = def.rule_group(gid).cloned() {
                let mut upd = grp;
                let tw = ts.tile_size.x.max(1);
                let th = ts.tile_size.y.max(1);
                let px = ts.padding + tile_rect.col * (tw + ts.spacing);
                let py = ts.padding + tile_rect.row * (th + ts.spacing);
                upd.icon = Some(lc_core::entity::TilesetRect::new(
                    ts_id,
                    px,
                    py,
                    tw * tile_rect.w.max(1),
                    th * tile_rect.h.max(1),
                ));
                app.execute_command(Box::new(UpdateAutoRuleGroupCommand::new(def.id, upd)));
            }
            close = true;
        }
        TilePickerEvent::Closed => close = true,
        TilePickerEvent::None => {}
    }
    if !close && picker.is_open {
        state.group_icon_picker = Some((gid, picker));
    }
}
