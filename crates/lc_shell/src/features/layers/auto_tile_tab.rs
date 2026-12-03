//! `AUTO TILE` tab coordinator with strict uninteractable guard + 3-zone LDtk workbench
//! (`Left RULES` + `Center [Rule Editor | Auto-Layer Rules Assistant]` + `Right LIVE SANDBOX PREVIEW`).

use egui::{
    vec2, Button, ComboBox, CornerRadius, Frame, Id, Margin, RichText, ScrollArea, Sense, Stroke,
    TextureHandle, Ui,
};
use lc_canvas::theme::Tokens;
use lc_core::auto_rules::IntGridValueGroupDef;
use lc_core::defs::{IntGridValueDef, LayerDef, TilesetDef};
use lc_core::layer::LayerKind;
use lc_ui_api::AssetService;

use super::auto_tile_groups_col::render_groups_and_rules_col;
use super::auto_tile_modifiers::{render_auto_rule_tile_picker, render_rule_modifiers_and_preview};
use super::auto_tile_pattern_col::render_pattern_and_output_col;
use super::left_panel::layer_kind_label;
use super::rule_wizard::render_center_rules_assistant;
use super::state::{CenterAutoMode, LayerViewState, RulesAssistantState};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::info_banner::info_banner;
use crate::shared::ui::workspace_metrics::CONTROL_HEIGHT_COMPACT;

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

    let tileset: Option<TilesetDef> = def
        .tileset_id
        .and_then(|tid| app.project.defs.tileset(tid))
        .cloned();
    let tileset_tex: Option<TextureHandle> = tileset
        .as_ref()
        .and_then(|ts| app.assets.load_texture(ui.ctx(), &ts.path).ok());

    let icon_tileset: Option<TilesetDef> = source_layer
        .as_ref()
        .and_then(|src| src.effective_int_grid_icons_tileset())
        .or(def.tileset_id)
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
                let rule_valid = state
                    .selected_rule_id
                    .is_some_and(|rid| grp.rule(rid).is_some());
                if !rule_valid {
                    state.selected_rule_id = grp.rules.first().map(|r| r.id);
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
        .default_size(278.0)
        .min_size(220.0)
        .max_size(440.0)
        .resizable(true)
        .frame(Frame::new().fill(t.panel))
        .show(ui, |ui| {
            let panel_w = ui.available_width();
            ui.set_max_width(panel_w);

            Frame::new()
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("AUTO RULES")
                                .size(11.5)
                                .strong()
                                .color(t.ink_strong),
                        );
                        ui.label(
                            RichText::new(format!("({})", def.auto_rule_groups.len()))
                                .size(10.5)
                                .color(t.muted),
                        );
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
                    let body_rect = ui.available_rect_before_wrap();
                    ui.add_enabled_ui(ctx.interactive, |ui| {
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
                            ctx.interactive,
                        );
                    });
                    if !ctx.interactive {
                        let _ = ui.interact(
                            body_rect,
                            Id::new(("auto_tile_left_lock_guard", def.id)),
                            Sense::click_and_drag(),
                        );
                    }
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
            let panel_w = ui.available_width();
            ui.set_max_width(panel_w);

            // Top Header: AUTO LAYER
            Frame::new()
                .inner_margin(Margin::symmetric(10, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(
                        RichText::new("AUTO LAYER")
                            .size(11.5)
                            .strong()
                            .color(t.ink_strong),
                    );
                });
            ui.painter().hline(
                ui.available_rect_before_wrap().x_range(),
                ui.cursor().min.y,
                Stroke::new(1.0, t.line),
            );

            // Bottom Resizable Panel: SANDBOX & RULE DETAILS
            let avail_h = ui.available_height();
            let max_bottom_h = (avail_h - 110.0).max(140.0);
            let default_bottom_h = (avail_h * 0.65).clamp(140.0, max_bottom_h);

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
                    render_right_modifiers_col(
                        app,
                        ui,
                        t,
                        state,
                        def,
                        &ctx.source_values,
                        ctx.tileset.as_ref(),
                        ctx.tileset_tex.as_ref(),
                        ctx.interactive,
                    );
                });

            // Remaining Top Area: Target Layer ComboBox (IntGrid & Auto Rules layers)
            egui::CentralPanel::default()
                .frame(
                    Frame::new()
                        .fill(t.panel)
                        .inner_margin(Margin::symmetric(10, 8)),
                )
                .show(ui, |ui| {
                    let inner_w = ui.available_width().max(120.0);
                    ui.set_max_width(inner_w);

                    ui.label(
                        RichText::new("Target Layer (IntGrid / Auto Rules)")
                            .size(10.5)
                            .color(t.muted),
                    );
                    ui.add_space(4.0);

                    let auto_layers: Vec<(lc_core::id::LayerDefId, String, LayerKind)> = app
                        .project
                        .defs
                        .layers
                        .iter()
                        .filter(|l| matches!(l.kind, LayerKind::IntGrid | LayerKind::Auto))
                        .map(|l| (l.id, l.name.clone(), l.kind))
                        .collect();

                    let selected_label = if matches!(def.kind, LayerKind::IntGrid | LayerKind::Auto)
                    {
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
                                        RichText::new("No IntGrid or Auto layers yet.")
                                            .size(11.0)
                                            .color(t.muted),
                                    );
                                } else {
                                    for (lid, lname, lkind) in &auto_layers {
                                        let label =
                                            format!("{lname} ({})", layer_kind_label(*lkind));
                                        if ui
                                            .selectable_label(def.id == *lid, label)
                                            .clicked()
                                        {
                                            app.selected_layer_def = Some(*lid);
                                            state.select_layer(*lid);
                                        }
                                    }
                                }
                            });
                    });

                    ui.add_space(8.0);
                    let src_text = match def.kind {
                        LayerKind::Auto => ctx
                            .source_layer
                            .as_ref()
                            .map(|l| format!("Source: {}", l.name))
                            .unwrap_or_else(|| "Source: (Unbound IntGrid)".to_string()),
                        LayerKind::IntGrid => format!("Source: {} (Self)", def.name),
                        _ => "Source: N/A".to_string(),
                    };
                    ui.label(RichText::new(src_text).size(11.0).color(t.muted));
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
    ui.add_enabled_ui(ctx.interactive, |ui| {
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
            ctx.interactive,
        );
    });

    if !ctx.interactive {
        let _lock_guard = ui.interact(
            body_rect,
            Id::new(("auto_tile_uninteractable_guard", def.id)),
            Sense::click_and_drag(),
        );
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
    // 1. Top Toolbar: Source info + Center Mode Switcher [Rule Editor | Rules Assistant]
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let src_text = match def.kind {
            LayerKind::Auto => source_layer
                .map(|l| format!("Source: {}", l.name))
                .unwrap_or_else(|| "Source: (Unbound IntGrid)".to_string()),
            LayerKind::IntGrid => format!("Source: {} (Self)", def.name),
            _ => "Source: N/A".to_string(),
        };
        ui.label(RichText::new(src_text).size(11.5).color(t.muted));

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let asst_active = state.center_auto_mode == CenterAutoMode::RulesAssistant;
            let asst_btn = Button::new(RichText::new("RULES ASSISTANT").size(11.0).strong().color(
                if asst_active {
                    t.invert_fg
                } else {
                    t.ink_strong
                },
            ))
            .fill(if asst_active { t.accent } else { t.sunken })
            .stroke(t.hairline())
            .corner_radius(CornerRadius::ZERO);
            if ui
                .add_sized([128.0, CONTROL_HEIGHT_COMPACT], asst_btn)
                .clicked()
                && interactive
            {
                if state.assistant.layer_id != def.id {
                    let dv = source_values.first().map(|v| v.value).unwrap_or(1);
                    let dn = source_values
                        .first()
                        .map(|v| v.name.clone())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| "AutoTerrain".to_string());
                    state.assistant = RulesAssistantState::for_layer(def.id, dv, &dn);
                }
                state.center_auto_mode = CenterAutoMode::RulesAssistant;
            }

            let ed_active = state.center_auto_mode == CenterAutoMode::RuleEditor;
            let ed_btn = Button::new(
                RichText::new("RULE EDITOR")
                    .size(11.0)
                    .strong()
                    .color(if ed_active { t.invert_fg } else { t.ink_strong }),
            )
            .fill(if ed_active { t.accent } else { t.sunken })
            .stroke(t.hairline())
            .corner_radius(CornerRadius::ZERO);
            if ui
                .add_sized([106.0, CONTROL_HEIGHT_COMPACT], ed_btn)
                .clicked()
                && interactive
            {
                state.center_auto_mode = CenterAutoMode::RuleEditor;
            }
        });
    });

    if interactive && def.kind == LayerKind::Auto && (source_layer.is_none() || tileset.is_none()) {
        ui.add_space(6.0);
        info_banner::<fn(&mut Ui)>(
            ui,
            t,
            "Assign both an Auto-Layer source and Auto-layer tileset in LAYERS DEF so Auto-Layer rules can match IntGrid values.",
            None,
        );
    }

    ui.add_space(8.0);

    // 2. Center Wizard / Rule Editor fills the entire center area
    render_center_workbench(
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

#[allow(clippy::too_many_arguments)]
fn render_center_workbench(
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
    match state.center_auto_mode {
        CenterAutoMode::RuleEditor => render_pattern_and_output_col(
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
        ),
        CenterAutoMode::RulesAssistant => render_center_rules_assistant(
            app,
            ui,
            t,
            state,
            def,
            source_values,
            tileset,
            tileset_tex,
            interactive,
        ),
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
    tileset: Option<&TilesetDef>,
    tileset_tex: Option<&TextureHandle>,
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

    Frame::new()
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("SANDBOX & RULE DETAILS")
                    .size(11.5)
                    .strong()
                    .color(t.ink_strong),
            );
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
            ScrollArea::vertical()
                .id_salt(("auto_mod_scroll", def.id))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    render_rule_modifiers_and_preview(
                        app,
                        ui,
                        t,
                        state,
                        def,
                        selected_group.as_ref(),
                        selected_rule.as_ref(),
                        source_values,
                        tileset,
                        tileset_tex,
                        interactive,
                    );
                });
        });
}
