//! `AUTO TILE` tab coordinator with strict uninteractable guard + 3-zone LDtk workbench
//! (`Left RULES` + `Center [Rule Editor | Auto-Layer Rules Assistant]` + `Right LIVE SANDBOX PREVIEW`).

use egui::{
    vec2, Color32, ComboBox, CornerRadius, Frame, Id, Margin, RichText, ScrollArea, Sense, Stroke,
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
use super::state::{CenterAutoMode, LayerViewState, RightAutoBottomTab};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::info_banner::info_banner;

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
        .min_size(crate::shared::ui::workspace_metrics::LEFT_PANEL_WIDTH)
        .max_size(440.0)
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
                        let enabled = ctx.interactive && !wizard_open;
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

                // Top Header: AUTO LAYER
                crate::shared::ui::split_panel::render_panel_title_bar(
                    ui,
                    t,
                    "AUTO LAYER",
                    |_| {},
                );

                // Bottom Resizable Panel: Tabbed Preview / Placeholder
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
                        let wizard_open = state.center_auto_mode == CenterAutoMode::RulesAssistant;
                        let enabled = ctx.interactive && !wizard_open;
                        ui.add_enabled_ui(enabled, |ui| {
                            render_right_modifiers_col(
                                app,
                                ui,
                                t,
                                state,
                                def,
                                &ctx.source_values,
                                &ctx.source_groups,
                                ctx.tileset.as_ref(),
                                ctx.tileset_tex.as_ref(),
                                ctx.icon_tileset.as_ref(),
                                ctx.icon_tex.as_ref(),
                                enabled,
                            );
                        });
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

                        let selected_label =
                            if matches!(def.kind, LayerKind::IntGrid | LayerKind::Auto) {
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
    ui.add_enabled_ui(ctx.interactive && !wizard_open, |ui| {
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
            ctx.interactive && !wizard_open,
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
            .order(egui::Order::Foreground)
            .fixed_pos(screen_rect.min)
            .show(ui.ctx(), |ui| {
                let (_, bg_resp) =
                    ui.allocate_exact_size(screen_rect.size(), Sense::click_and_drag());
                ui.painter()
                    .rect_filled(bg_resp.rect, CornerRadius::ZERO, Color32::from_black_alpha(150));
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
    if interactive && def.kind == LayerKind::Auto && (source_layer.is_none() || tileset.is_none()) {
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

#[allow(clippy::too_many_arguments)]
fn render_right_modifiers_col(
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
    let selected_group = state
        .selected_group_id
        .and_then(|gid| def.rule_group(gid))
        .cloned();
    let selected_rule = selected_group
        .as_ref()
        .and_then(|g| state.selected_rule_id.and_then(|rid| g.rule(rid)))
        .cloned();

    // Dock-tab header strip: Preview | Placeholder (2 dock tabs, not buttons)
    let hdr_h = 28.0;
    let total_w = ui.available_width().max(120.0);
    let (hdr_rect, _) = ui.allocate_exact_size(vec2(total_w, hdr_h), Sense::hover());
    ui.painter().rect_filled(hdr_rect, CornerRadius::ZERO, t.sunken);
    ui.painter().hline(
        hdr_rect.x_range(),
        hdr_rect.bottom(),
        Stroke::new(1.0, t.line_strong),
    );

    let tabs = [
        (RightAutoBottomTab::Preview, "Preview"),
        (RightAutoBottomTab::Placeholder, "Placeholder"),
    ];
    let tab_w = (total_w * 0.5).floor();
    for (idx, (tab, label)) in tabs.iter().enumerate() {
        let x0 = hdr_rect.min.x + idx as f32 * tab_w;
        let x1 = if idx + 1 == tabs.len() {
            hdr_rect.max.x
        } else {
            x0 + tab_w
        };
        let tab_rect = egui::Rect::from_min_max(egui::pos2(x0, hdr_rect.min.y), egui::pos2(x1, hdr_rect.max.y));
        let resp = ui
            .interact(
                tab_rect,
                Id::new(("auto_right_dock_tab", def.id, idx)),
                Sense::click(),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let active = state.right_auto_bottom_tab == *tab;
        if active {
            // Seamlessly merge active dock tab with t.panel body below + top accent indicator
            ui.painter().rect_filled(
                egui::Rect::from_min_max(tab_rect.min, egui::pos2(tab_rect.max.x, tab_rect.max.y + 1.0)),
                CornerRadius::ZERO,
                t.panel,
            );
            ui.painter().hline(
                tab_rect.x_range(),
                tab_rect.min.y + 1.0,
                Stroke::new(2.0, t.accent),
            );
            if idx > 0 {
                ui.painter().vline(
                    tab_rect.min.x,
                    tab_rect.y_range(),
                    Stroke::new(1.0, t.line_strong),
                );
            }
            if idx + 1 < tabs.len() {
                ui.painter().vline(
                    tab_rect.max.x,
                    tab_rect.y_range(),
                    Stroke::new(1.0, t.line_strong),
                );
            }
        }
        let fg = if active {
            t.ink_strong
        } else if resp.hovered() {
            t.ink
        } else {
            t.muted
        };
        ui.painter().text(
            tab_rect.center(),
            egui::Align2::CENTER_CENTER,
            *label,
            egui::FontId::proportional(11.5),
            fg,
        );
        if resp.clicked() {
            state.right_auto_bottom_tab = *tab;
        }
    }

    Frame::new()
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width());
            match state.right_auto_bottom_tab {
                RightAutoBottomTab::Preview => {
                    let mut scroll = egui::style::ScrollStyle::thin();
                    scroll.floating_allocated_width = 0.0;
                    ui.style_mut().spacing.scroll = scroll;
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
                                source_groups,
                                tileset,
                                tileset_tex,
                                icon_tileset,
                                icon_tex,
                                interactive,
                            );
                        });
                }
                RightAutoBottomTab::Placeholder => {
                    ui.vertical_centered(|ui| {
                        ui.add_space(28.0);
                        ui.label(
                            RichText::new("Placeholder")
                                .size(12.0)
                                .color(t.muted),
                        );
                    });
                }
            }
        });
}
