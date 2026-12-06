//! `AUTO TILE` tab coordinator with strict uninteractable guard + 3-zone LDtk workbench
//! (`Left RULES` + `Center [Rule Editor | Auto-Layer Rules Assistant]` + `Right LIVE SANDBOX PREVIEW`).

use egui::{
    vec2, Color32, ComboBox, CornerRadius, Frame, Id, Margin, RichText, ScrollArea, Sense, Stroke,
    TextureHandle, Ui,
};
use lc_canvas::icons::Icon;
use lc_canvas::theme::Tokens;
use lc_core::auto_rules::{
    AutoRuleCheckerMode, BiomeRequirementMode, IntGridValueGroupDef,
};
use lc_core::defs::{IntGridValueDef, LayerDef, TilesetDef};
use lc_core::layer::LayerKind;
use lc_ui_api::AssetService;

use super::auto_tile_groups_col::{clone_group_with_new_ids, render_groups_and_rules_col};
use super::auto_tile_modifiers::{
    render_auto_rule_tile_picker, render_group_properties_tab, render_intgrid_value_palette,
    render_right_preview_tab, render_right_properties_tab,
};
use super::auto_tile_pattern_col::render_pattern_and_output_col;
use super::left_panel::layer_kind_label;
use super::rule_wizard::render_center_rules_assistant;
use super::state::{
    AutoRuleModalKind, CenterAutoMode, LayerViewState, RightAutoBottomTab, RightAutoTopTab,
};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::checkbox::styled_checkbox;
use crate::shared::ui::dock_tabs::dock_tab_header;
use crate::shared::ui::info_banner::info_banner;
use crate::shared::ui::tile_picker::{TilePickerEvent, TilesetData};
use lc_feature_layers::{
    AddAutoRuleGroupCommand, UpdateAutoRuleCommand, UpdateAutoRuleGroupCommand,
};

struct AutoTileResolved {
    interactive: bool,
    source_layer: Option<LayerDef>,
    source_values: Vec<IntGridValueDef>,
    source_groups: Vec<IntGridValueGroupDef>,
    tileset: Option<TilesetDef>,
    tileset_tex: Option<TextureHandle>,
    icon_tileset: Option<TilesetDef>,
    icon_tex: Option<TextureHandle>,
}

fn prepare_auto_tile_context(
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

/// Renders the left resizable `AUTO RULES` panel when inside the `AUTO TILE` tab.
pub(super) fn render_auto_tile_left_panel(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
) {
    let ctx = prepare_auto_tile_context(app, ui, state, def);

    egui::Panel::left("layer_auto_rules_left_panel")
        .default_size(320.0)
        .min_size(310.0)
        .max_size(480.0)
        .resizable(true)
        .frame(Frame::new().fill(t.panel))
        .show(ui, |ui| {
            crate::shared::ui::split_panel::lock_panel_content_width(ui, |ui| {
                let panel_w = ui.available_width();
                ui.set_max_width(panel_w);

                Frame::new()
                    .inner_margin(Margin::same(
                        crate::shared::ui::workspace_metrics::WORKSPACE_PADDING as i8,
                    ))
                    .show(ui, |ui| {
                        let body_w = ui.available_width();
                        ui.set_width(body_w);
                        ui.set_max_width(body_w);
                        let body_rect = ui.available_rect_before_wrap();
                        let wizard_open = state.center_auto_mode == CenterAutoMode::RulesAssistant;
                        let any_group_modal = state.group_color_modal.is_some()
                            || state.group_oob_modal.is_some()
                            || state.group_biome_modal.is_some()
                            || state.group_remap_modal.is_some();
                        let modal_open = state.active_rule_modal.is_some() || any_group_modal;
                        let enabled = ctx.interactive && !wizard_open && !modal_open;
                        ui.add_enabled_ui(enabled, |ui| {
                            render_groups_and_rules_col(
                                app,
                                ui,
                                t,
                                state,
                                def,
                                &ctx.source_values,
                                &ctx.source_groups,
                                ctx.tileset.as_ref(),
                                ctx.tileset_tex.as_ref(),
                                enabled,
                            );
                        });
                        if !enabled {
                            let _ = ui.interact(
                                body_rect,
                                Id::new(("auto_tile_left_lock_guard", def.id)),
                                Sense::click_and_drag(),
                            );
                        }
                    });
            });
        });
}

/// Renders the right resizable panel split into:
/// - Top: `AUTO LAYER` ComboBox listing all `IntGrid` & `Auto` layers
/// - Bottom: `SANDBOX & RULE DETAILS`
pub(super) fn render_auto_tile_right_panel(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
) {
    let ctx = prepare_auto_tile_context(app, ui, state, def);

    egui::Panel::right("layer_auto_right_panel")
        .default_size(300.0)
        .min_size(220.0)
        .max_size(520.0)
        .resizable(true)
        .frame(Frame::new().fill(t.panel))
        .show(ui, |ui| {
            crate::shared::ui::split_panel::lock_panel_content_width(ui, |ui| {
                let panel_w = ui.available_width();
                ui.set_max_width(panel_w);

                // Top Dock Header: Auto Layer | Group Properties
                let top_tabs = [
                    (RightAutoTopTab::AutoLayer, "Auto Layer"),
                    (RightAutoTopTab::GroupProperties, "Group Properties"),
                ];
                if let Some(picked) = dock_tab_header(
                    ui,
                    t,
                    Id::new(("auto_right_top_dock", def.id)),
                    state.right_auto_top_tab,
                    &top_tabs,
                    t.panel,
                ) {
                    state.right_auto_top_tab = picked;
                }

                // Bottom Resizable Panel: Preview | Properties
                let avail_h = ui.available_height();
                let max_bottom_h = (avail_h - 140.0).max(140.0);
                let default_bottom_h = (avail_h * 0.54).clamp(140.0, max_bottom_h);
                let any_group_modal = state.group_color_modal.is_some()
                    || state.group_oob_modal.is_some()
                    || state.group_biome_modal.is_some()
                    || state.group_remap_modal.is_some();
                let modal_open = state.active_rule_modal.is_some() || any_group_modal;
                let wizard_open = state.center_auto_mode == CenterAutoMode::RulesAssistant;
                let right_enabled = ctx.interactive && !wizard_open && !modal_open;

                egui::Panel::bottom("layer_auto_modifiers_panel")
                    .default_size(default_bottom_h)
                    .min_size(140.0)
                    .max_size(max_bottom_h)
                    .resizable(true)
                    .frame(Frame::new().fill(t.panel))
                    .show(ui, |ui| {
                        ui.painter().hline(
                            ui.max_rect().x_range(),
                            ui.max_rect().top(),
                            Stroke::new(1.0, t.line),
                        );
                        ui.add_enabled_ui(right_enabled, |ui| {
                            render_right_modifiers_col(
                                app,
                                ui,
                                t,
                                state,
                                def,
                                &ctx.source_values,
                                right_enabled,
                            );
                        });
                    });

                // Remaining Top Area: Auto Layer (ComboBox + 1:1 IntGrid Value) or Group Properties
                egui::CentralPanel::default()
                    .frame(
                        Frame::new()
                            .fill(t.panel)
                            .inner_margin(Margin::symmetric(10, 8)),
                    )
                    .show(ui, |ui| {
                        ui.add_enabled_ui(right_enabled, |ui| {
                            let inner_w = ui.available_width().max(120.0);
                            ui.set_max_width(inner_w);
                            let mut scroll = egui::style::ScrollStyle::thin();
                            scroll.floating_allocated_width = 0.0;
                            ui.style_mut().spacing.scroll = scroll;

                            ScrollArea::vertical()
                                .id_salt(("auto_right_top_scroll", def.id))
                                .auto_shrink([false, false])
                                .show(ui, |ui| match state.right_auto_top_tab {
                                    RightAutoTopTab::AutoLayer => {
                                        ui.label(
                                            RichText::new("Target Layer (IntGrid / Auto Rules)")
                                                .size(10.5)
                                                .color(t.muted),
                                        );
                                        ui.add_space(4.0);

                                        let auto_layers: Vec<(
                                            lc_core::id::LayerDefId,
                                            String,
                                            LayerKind,
                                        )> = app
                                            .project
                                            .defs
                                            .layers
                                            .iter()
                                            .filter(|l| {
                                                matches!(
                                                    l.kind,
                                                    LayerKind::IntGrid | LayerKind::Auto
                                                )
                                            })
                                            .map(|l| (l.id, l.name.clone(), l.kind))
                                            .collect();

                                        let selected_label = if matches!(
                                            def.kind,
                                            LayerKind::IntGrid | LayerKind::Auto
                                        ) {
                                            format!("{} ({})", def.name, layer_kind_label(def.kind))
                                        } else {
                                            "Pick IntGrid / Auto layer...".to_string()
                                        };

                                        ui.spacing_mut().interact_size.y = 22.0;
                                        ui.allocate_ui(vec2(inner_w, 22.0), |ui| {
                                            ComboBox::from_id_salt("auto_tile_target_layer_combo")
                                                .selected_text(selected_label)
                                                .width(inner_w)
                                                .truncate()
                                                .show_ui(ui, |ui| {
                                                    if auto_layers.is_empty() {
                                                        ui.label(
                                                            RichText::new(
                                                                "No IntGrid or Auto layers yet.",
                                                            )
                                                            .size(11.0)
                                                            .color(t.muted),
                                                        );
                                                    } else {
                                                        for (lid, lname, lkind) in &auto_layers {
                                                            let label = format!(
                                                                "{lname} ({})",
                                                                layer_kind_label(*lkind)
                                                            );
                                                            if ui
                                                                .selectable_label(
                                                                    def.id == *lid,
                                                                    label,
                                                                )
                                                                .clicked()
                                                            {
                                                                app.selected_layer_def = Some(*lid);
                                                                state.select_layer(*lid);
                                                            }
                                                        }
                                                    }
                                                });
                                        });

                                        ui.add_space(6.0);
                                        let src_text = match def.kind {
                                            LayerKind::Auto => ctx
                                                .source_layer
                                                .as_ref()
                                                .map(|l| format!("Source: {}", l.name))
                                                .unwrap_or_else(|| {
                                                    "Source: (Unbound IntGrid)".to_string()
                                                }),
                                            LayerKind::IntGrid => {
                                                format!("Source: {} (Self)", def.name)
                                            }
                                            _ => "Source: N/A".to_string(),
                                        };
                                        ui.label(RichText::new(src_text).size(11.0).color(t.muted));

                                        ui.add_space(8.0);
                                        ui.separator();
                                        ui.add_space(6.0);

                                        render_intgrid_value_palette(
                                            ui,
                                            t,
                                            state,
                                            &ctx.source_values,
                                            &ctx.source_groups,
                                            ctx.icon_tileset.as_ref(),
                                            ctx.icon_tex.as_ref(),
                                            right_enabled,
                                        );
                                    }
                                    RightAutoTopTab::GroupProperties => {
                                        let selected_group = state
                                            .selected_group_id
                                            .and_then(|gid| def.rule_group(gid))
                                            .cloned();
                                        render_group_properties_tab(
                                            app,
                                            ui,
                                            t,
                                            state,
                                            def,
                                            selected_group.as_ref(),
                                            right_enabled,
                                        );
                                    }
                                });
                        });
                    });
            });
        });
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
    let modal_open = ctx.interactive && (state.active_rule_modal.is_some() || any_group_modal);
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
        let win_w = (screen_rect.width() * 0.78).clamp(620.0, 960.0);
        let win_h = (screen_rect.height() * 0.78).clamp(480.0, 720.0);
        egui::Window::new("AUTO-LAYER RULES ASSISTANT")
            .id(Id::new("auto_rules_assistant_dialog"))
            .order(egui::Order::Foreground)
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .default_size([win_w, win_h])
            .frame(
                Frame::window(ui.style())
                    .fill(t.panel)
                    .stroke(t.outline())
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::same(12)),
            )
            .show(ui.ctx(), |ui| {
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
        if state.active_rule_modal.is_some() {
            render_rule_modifier_modal(app, ui, t, state, def);
        } else {
            render_group_context_modals(app, ui, t, state, def, &ctx.source_values);
        }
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

fn render_rule_modifier_modal(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
) {
    let Some((gid, rid, kind)) = state.active_rule_modal else {
        return;
    };
    let Some(rule) = def.rule_group(gid).and_then(|g| g.rule(rid)).cloned() else {
        state.active_rule_modal = None;
        return;
    };

    let screen_rect = ui.ctx().content_rect();
    egui::Area::new(Id::new("auto_rule_modifier_backdrop"))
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

    let title = match kind {
        AutoRuleModalKind::Modulo => format!("RULE #{} — MODULO", rid.0),
        AutoRuleModalKind::Perlin => format!("RULE #{} — PERLIN NOISE", rid.0),
        AutoRuleModalKind::Offsets => format!("RULE #{} — TILE OFFSETS", rid.0),
    };
    let modal_size = match kind {
        AutoRuleModalKind::Modulo => [360.0, 380.0],
        AutoRuleModalKind::Perlin => [310.0, 175.0],
        AutoRuleModalKind::Offsets => [400.0, 230.0],
    };
    let mut open = true;
    let mut draft = rule.clone();
    let mut changed = false;

    let win_resp = egui::Window::new(title)
        .id(Id::new(("auto_rule_modifier_dialog", kind as u8)))
        .order(egui::Order::Foreground)
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .pivot(egui::Align2::CENTER_CENTER)
        .default_pos(screen_rect.center())
        .fixed_size(modal_size)
        .frame(
            Frame::window(ui.style())
                .fill(t.panel)
                .stroke(t.outline())
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::same(12)),
        )
        .show(ui.ctx(), |ui| {
            let inner_w = (modal_size[0] - 24.0).max(200.0);
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);
            match kind {
                AutoRuleModalKind::Modulo => {
                    info_banner::<fn(&mut Ui)>(
                        ui,
                        t,
                        "Modulo values allow you to limit this rule to every X columns or every Y rows.",
                        None,
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("X modulo").size(10.5).color(t.muted));
                                    if ui
                                        .add(egui::DragValue::new(&mut draft.x_modulo).range(1..=32))
                                        .changed()
                                    {
                                        draft.x_modulo = draft.x_modulo.max(1);
                                        changed = true;
                                    }
                                });
                                ui.label(RichText::new("+").size(12.0).color(t.muted));
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("Offset").size(10.5).color(t.muted));
                                    if ui
                                        .add(egui::DragValue::new(&mut draft.x_offset).range(0..=31))
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                });
                            });
                            ui.add_space(6.0);
                            // 8x8 Modulo visual preview grid
                            let cell_sz = 19.0;
                            let grid_w = cell_sz * 8.0;
                            let (grid_rect, _) = ui.allocate_exact_size(
                                vec2(grid_w, grid_w),
                                Sense::hover(),
                            );
                            let p = ui.painter();
                            let xm = draft.x_modulo.max(1) as i32;
                            let ym = draft.y_modulo.max(1) as i32;
                            for cy in 0..8i32 {
                                for cx in 0..8i32 {
                                    let cr = egui::Rect::from_min_size(
                                        egui::pos2(
                                            grid_rect.min.x + cx as f32 * cell_sz,
                                            grid_rect.min.y + cy as f32 * cell_sz,
                                        ),
                                        vec2(cell_sz - 1.0, cell_sz - 1.0),
                                    );
                                    let pass_mod = (cx - draft.x_offset).rem_euclid(xm) == 0
                                        && (cy - draft.y_offset).rem_euclid(ym) == 0;
                                    let pass_chk = match draft.checker {
                                        AutoRuleCheckerMode::None => true,
                                        AutoRuleCheckerMode::Horizontal => (cx + cy) % 2 == 0,
                                        AutoRuleCheckerMode::Vertical => (cx + cy) % 2 != 0,
                                    };
                                    let pass = pass_mod && pass_chk;
                                    p.rect_filled(
                                        cr,
                                        CornerRadius::ZERO,
                                        if pass {
                                            Color32::from_rgb(60, 140, 75)
                                        } else {
                                            t.sunken
                                        },
                                    );
                                    p.rect_stroke(
                                        cr,
                                        CornerRadius::ZERO,
                                        t.hairline(),
                                        egui::StrokeKind::Inside,
                                    );
                                    if pass {
                                        p.text(
                                            cr.center(),
                                            egui::Align2::CENTER_CENTER,
                                            Icon::Check.glyph(),
                                            egui::FontId::new(
                                                10.0,
                                                lc_canvas::icons::family(ui.ctx()),
                                            ),
                                            Color32::WHITE,
                                        );
                                    }
                                }
                            }
                        });
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            if ui.small_button("Reset").clicked() {
                                draft.x_modulo = 1;
                                draft.y_modulo = 1;
                                draft.x_offset = 0;
                                draft.y_offset = 0;
                                draft.checker = AutoRuleCheckerMode::None;
                                changed = true;
                            }
                            ui.add_space(28.0);
                            ui.label(RichText::new("Y modulo").size(10.5).color(t.muted));
                            if ui
                                .add(egui::DragValue::new(&mut draft.y_modulo).range(1..=32))
                                .changed()
                            {
                                draft.y_modulo = draft.y_modulo.max(1);
                                changed = true;
                            }
                            ui.add_space(4.0);
                            ui.label(RichText::new("+").size(12.0).color(t.muted));
                            ui.label(RichText::new("Offset").size(10.5).color(t.muted));
                            if ui
                                .add(egui::DragValue::new(&mut draft.y_offset).range(0..=31))
                                .changed()
                            {
                                changed = true;
                            }
                        });
                    });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Checkboard mode").size(11.0).color(t.muted));
                        let chk_lbl = match draft.checker {
                            AutoRuleCheckerMode::None => "Off",
                            AutoRuleCheckerMode::Horizontal => "Horizontal",
                            AutoRuleCheckerMode::Vertical => "Vertical",
                        };
                        ComboBox::from_id_salt(("modal_checker_combo", rid))
                            .selected_text(chk_lbl)
                            .width(120.0)
                            .show_ui(ui, |ui| {
                                for (mode, lbl) in [
                                    (AutoRuleCheckerMode::None, "Off"),
                                    (AutoRuleCheckerMode::Horizontal, "Horizontal"),
                                    (AutoRuleCheckerMode::Vertical, "Vertical"),
                                ] {
                                    if ui.selectable_label(draft.checker == mode, lbl).clicked() {
                                        draft.checker = mode;
                                        changed = true;
                                    }
                                }
                            });
                    });
                }
                AutoRuleModalKind::Perlin => {
                    egui::Grid::new("modal_perlin_grid")
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                            ui.label(RichText::new("Seed").size(11.5).color(t.muted));
                            ui.horizontal(|ui| {
                                if ui
                                    .add(egui::DragValue::new(&mut draft.perlin_seed))
                                    .changed()
                                {
                                    draft.perlin_active = true;
                                    changed = true;
                                }
                                let rand_btn = egui::Button::new(
                                    RichText::new("RANDOM")
                                        .size(10.5)
                                        .strong()
                                        .color(t.invert_fg),
                                )
                                .fill(t.accent)
                                .corner_radius(CornerRadius::ZERO);
                                if ui.add_sized([68.0, 22.0], rand_btn).clicked() {
                                    let nanos = ui.ctx().input(|i| (i.time * 100000.0) as i32);
                                    draft.perlin_seed = draft
                                        .perlin_seed
                                        .wrapping_mul(1_664_525)
                                        .wrapping_add(1_013_904_223 ^ nanos)
                                        .abs()
                                        % 10_000_000;
                                    draft.perlin_active = true;
                                    changed = true;
                                }
                            });
                            ui.end_row();

                            ui.label(RichText::new("Scale").size(11.5).color(t.muted));
                            ui.horizontal(|ui| {
                                let mut scale_pct = (draft.perlin_scale * 100.0).round() as i32;
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut scale_pct)
                                            .range(1..=200)
                                            .speed(1.0),
                                    )
                                    .changed()
                                {
                                    draft.perlin_scale =
                                        (scale_pct.clamp(1, 200) as f32) / 100.0;
                                    draft.perlin_active = true;
                                    changed = true;
                                }
                                ui.label(RichText::new("%").size(11.5).color(t.muted));
                            });
                            ui.end_row();

                            ui.label(RichText::new("Octaves").size(11.5).color(t.muted));
                            if ui
                                .add(egui::DragValue::new(&mut draft.perlin_octaves).range(1..=6))
                                .changed()
                            {
                                draft.perlin_active = true;
                                changed = true;
                            }
                            ui.end_row();
                        });
                }
                AutoRuleModalKind::Offsets => {
                    egui::Grid::new("modal_offsets_grid")
                        .num_columns(2)
                        .spacing([10.0, 8.0])
                        .show(ui, |ui| {
                            ui.label(RichText::new("Tile X offset").size(11.0).color(t.muted));
                            ui.horizontal(|ui| {
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut draft.tile_x_offset)
                                            .range(-256..=256),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                                ui.label(RichText::new("px").size(11.0).color(t.muted));
                                if ui
                                    .add(
                                        egui::Button::new(Icon::Delete.rich(ui.ctx(), 11.0, t.muted))
                                            .frame(false),
                                    )
                                    .clicked()
                                {
                                    draft.tile_x_offset = 0;
                                    changed = true;
                                }
                            });
                            ui.end_row();

                            ui.label(RichText::new("Tile Y offset").size(11.0).color(t.muted));
                            ui.horizontal(|ui| {
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut draft.tile_y_offset)
                                            .range(-256..=256),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                                ui.label(RichText::new("px").size(11.0).color(t.muted));
                                if ui
                                    .add(
                                        egui::Button::new(Icon::Delete.rich(ui.ctx(), 11.0, t.muted))
                                            .frame(false),
                                    )
                                    .clicked()
                                {
                                    draft.tile_y_offset = 0;
                                    changed = true;
                                }
                            });
                            ui.end_row();

                            ui.label(
                                RichText::new("Tile random X offset")
                                    .size(11.0)
                                    .color(t.muted),
                            );
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("min=").size(10.5).color(t.muted));
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut draft.tile_random_x_min)
                                            .range(-256..=256),
                                    )
                                    .changed()
                                {
                                    if state.offset_link_x {
                                        draft.tile_random_x_max = -draft.tile_random_x_min;
                                    }
                                    changed = true;
                                }
                                ui.label(RichText::new("px,").size(10.5).color(t.muted));
                                let link_ic = if state.offset_link_x {
                                    Icon::Link
                                } else {
                                    Icon::Unlink
                                };
                                if ui
                                    .add(
                                        egui::Button::new(link_ic.rich(
                                            ui.ctx(),
                                            11.0,
                                            if state.offset_link_x {
                                                Color32::from_rgb(245, 190, 60)
                                            } else {
                                                t.muted
                                            },
                                        ))
                                        .frame(false),
                                    )
                                    .on_hover_text("Link min/max symmetrically")
                                    .clicked()
                                {
                                    state.offset_link_x = !state.offset_link_x;
                                }
                                ui.label(RichText::new("max=").size(10.5).color(t.muted));
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut draft.tile_random_x_max)
                                            .range(-256..=256),
                                    )
                                    .changed()
                                {
                                    if state.offset_link_x {
                                        draft.tile_random_x_min = -draft.tile_random_x_max;
                                    }
                                    changed = true;
                                }
                                ui.label(RichText::new("px").size(10.5).color(t.muted));
                                if ui
                                    .add(
                                        egui::Button::new(Icon::Delete.rich(ui.ctx(), 11.0, t.muted))
                                            .frame(false),
                                    )
                                    .clicked()
                                {
                                    draft.tile_random_x_min = 0;
                                    draft.tile_random_x_max = 0;
                                    changed = true;
                                }
                            });
                            ui.end_row();

                            ui.label(
                                RichText::new("Tile random Y offset")
                                    .size(11.0)
                                    .color(t.muted),
                            );
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("min=").size(10.5).color(t.muted));
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut draft.tile_random_y_min)
                                            .range(-256..=256),
                                    )
                                    .changed()
                                {
                                    if state.offset_link_y {
                                        draft.tile_random_y_max = -draft.tile_random_y_min;
                                    }
                                    changed = true;
                                }
                                ui.label(RichText::new("px,").size(10.5).color(t.muted));
                                let link_ic = if state.offset_link_y {
                                    Icon::Link
                                } else {
                                    Icon::Unlink
                                };
                                if ui
                                    .add(
                                        egui::Button::new(link_ic.rich(
                                            ui.ctx(),
                                            11.0,
                                            if state.offset_link_y {
                                                Color32::from_rgb(245, 190, 60)
                                            } else {
                                                t.muted
                                            },
                                        ))
                                        .frame(false),
                                    )
                                    .on_hover_text("Link min/max symmetrically")
                                    .clicked()
                                {
                                    state.offset_link_y = !state.offset_link_y;
                                }
                                ui.label(RichText::new("max=").size(10.5).color(t.muted));
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut draft.tile_random_y_max)
                                            .range(-256..=256),
                                    )
                                    .changed()
                                {
                                    if state.offset_link_y {
                                        draft.tile_random_y_min = -draft.tile_random_y_max;
                                    }
                                    changed = true;
                                }
                                ui.label(RichText::new("px").size(10.5).color(t.muted));
                                if ui
                                    .add(
                                        egui::Button::new(Icon::Delete.rich(ui.ctx(), 11.0, t.muted))
                                            .frame(false),
                                    )
                                    .clicked()
                                {
                                    draft.tile_random_y_min = 0;
                                    draft.tile_random_y_max = 0;
                                    changed = true;
                                }
                            });
                            ui.end_row();
                        });
                    ui.add_space(10.0);
                    let reset_btn = egui::Button::new(
                        RichText::new(format!("{} RESET ALL OFFSETS", Icon::Delete.glyph()))
                            .font(egui::FontId::new(11.0, lc_canvas::icons::family(ui.ctx())))
                            .color(Color32::WHITE),
                    )
                    .fill(Color32::from_rgb(160, 40, 25))
                    .corner_radius(CornerRadius::ZERO);
                    if ui
                        .add_sized([ui.available_width().max(180.0), 28.0], reset_btn)
                        .clicked()
                    {
                        draft.tile_x_offset = 0;
                        draft.tile_y_offset = 0;
                        draft.tile_random_x_min = 0;
                        draft.tile_random_x_max = 0;
                        draft.tile_random_y_min = 0;
                        draft.tile_random_y_max = 0;
                        changed = true;
                    }
                }
            }

            ui.add_space(10.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let close_btn =
                    egui::Button::new(RichText::new("Done").size(11.5).strong().color(t.invert_fg))
                        .fill(t.accent)
                        .corner_radius(CornerRadius::ZERO);
                if ui.add_sized([72.0, 24.0], close_btn).clicked() {
                    state.active_rule_modal = None;
                }
            });
        });

    if let Some(r) = win_resp {
        ui.ctx().move_to_top(r.response.layer_id);
    }

    if changed && draft != rule {
        let stroke = rule.id.0.wrapping_add(0x4155_5401);
        app.execute_command(Box::new(UpdateAutoRuleCommand::with_stroke(
            def.id, gid, draft, stroke,
        )));
    }
    if !open || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.active_rule_modal = None;
    }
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

#[allow(clippy::too_many_arguments)]
fn render_right_modifiers_col(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    source_values: &[IntGridValueDef],
    interactive: bool,
) {
    let selected_group = state
        .selected_group_id
        .and_then(|gid| def.rule_group(gid))
        .cloned();
    let selected_rule = selected_group
        .as_ref()
        .and_then(|g| state.selected_rule_id.and_then(|rid| g.rule(rid)))
        .cloned();

    let bottom_tabs = [
        (RightAutoBottomTab::Preview, "Preview"),
        (RightAutoBottomTab::Properties, "Properties"),
    ];
    if let Some(picked) = dock_tab_header(
        ui,
        t,
        Id::new(("auto_right_dock_tab", def.id)),
        state.right_auto_bottom_tab,
        &bottom_tabs,
        t.panel,
    ) {
        state.right_auto_bottom_tab = picked;
    }

    Frame::new()
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width());
            let mut scroll = egui::style::ScrollStyle::thin();
            scroll.floating_allocated_width = 0.0;
            ui.style_mut().spacing.scroll = scroll;
            ScrollArea::vertical()
                .id_salt(("auto_mod_scroll", def.id, state.right_auto_bottom_tab as u8))
                .auto_shrink([false, false])
                .show(ui, |ui| match state.right_auto_bottom_tab {
                    RightAutoBottomTab::Preview => {
                        render_right_preview_tab(
                            app,
                            ui,
                            t,
                            state,
                            def,
                            source_values,
                            interactive,
                        );
                    }
                    RightAutoBottomTab::Properties => {
                        render_right_properties_tab(
                            app,
                            ui,
                            t,
                            state,
                            def,
                            selected_group.as_ref(),
                            selected_rule.as_ref(),
                            source_values,
                            interactive,
                        );
                    }
                });
        });
}
