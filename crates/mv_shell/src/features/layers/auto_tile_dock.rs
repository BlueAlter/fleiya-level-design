//! Scoped draggable dock slots (`Left`, `RightTop`, `RightBottom`, `Bottom`) for the `AUTO TILE` workspace.

use egui::{vec2, ComboBox, Frame, Id, Margin, RichText, ScrollArea, Sense, Stroke, Ui};
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::chevron;
use mv_canvas::widgets::combo_item::ComboUiExt;
use mv_core::defs::LayerDef;
use mv_core::layer::LayerKind;
use mv_ui_api::view::{PanelId, PanelWorkspaceScope};

use super::auto_tile_groups_col::render_groups_and_rules_col;
use super::auto_tile_modifiers::{
    render_group_properties_tab, render_intgrid_value_palette, render_right_preview_tab,
};
use super::auto_tile_rule_props::render_right_properties_tab;
use super::auto_tile_tab::{prepare_auto_tile_context, AutoTileResolved};
use super::left_panel::layer_kind_label;
use super::state::{
    CenterAutoMode, LayerViewState, AUTO_PANEL_GROUP_PROPS, AUTO_PANEL_LAYER, AUTO_PANEL_PREVIEW,
    AUTO_PANEL_RULES, AUTO_PANEL_RULE_PROPS,
};
use crate::features::editor::dock_layout::BottomDockState;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::split_panel::lock_panel_content_width;
use crate::shared::ui::workspace_dock::{
    render_scoped_tab_strip, WorkspaceDockGeometry, WorkspaceDockSlot,
};
use crate::shared::ui::workspace_metrics::WORKSPACE_PADDING;

/// Renders all visible dock slots for the `AUTO TILE` workspace (`PanelWorkspaceScope::AutoTile`)
/// and captures their geometry for scoped drag-and-drop.
pub(super) fn render_auto_tile_workspace_docks(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
) -> WorkspaceDockGeometry {
    let ctx = prepare_auto_tile_context(app, ui, state, def);
    let mut geometry = WorkspaceDockGeometry {
        scope: PanelWorkspaceScope::AutoTile,
        ..Default::default()
    };

    let wizard_open = state.center_auto_mode == CenterAutoMode::RulesAssistant;
    let modal_open = state.group_color_modal.is_some()
        || state.group_oob_modal.is_some()
        || state.group_remap_modal.is_some();
    let panels_enabled = ctx.interactive && !wizard_open && !modal_open;

    // 1. Left Dock Slot
    if !state.auto_dock_layout.left.panels.is_empty() {
        let resp = egui::Panel::left("layer_auto_rules_left_panel")
            .default_size(320.0)
            .min_size(260.0)
            .max_size(480.0)
            .resizable(true)
            .frame(Frame::new().fill(t.panel))
            .show(ui, |ui| {
                lock_panel_content_width(ui, |ui| {
                    let slot_rect = ui.max_rect();
                    geometry.slots.insert(
                        WorkspaceDockSlot::Left,
                        crate::shared::ui::workspace_dock::ScopedSlotGeometry {
                            slot_rect,
                            tab_strip_rect: egui::Rect::NOTHING,
                            tab_rects: Vec::new(),
                        },
                    );

                    let avail_h = ui.available_height();
                    let max_excl_h = (avail_h - 140.0).max(120.0);
                    let default_excl_h = (avail_h * 0.35).clamp(120.0, max_excl_h);
                    egui::Panel::bottom("layer_auto_exclude_tiles_panel")
                        .default_size(default_excl_h)
                        .min_size(120.0)
                        .max_size(max_excl_h)
                        .resizable(true)
                        .frame(Frame::new().fill(t.panel))
                        .show(ui, |ui| {
                            ui.painter().hline(
                                ui.max_rect().x_range(),
                                ui.max_rect().top(),
                                Stroke::new(1.0, t.line),
                            );
                            super::exclude_tiles_col::render_exclude_tiles_panel(
                                app,
                                ui,
                                t,
                                state,
                                def,
                                ctx.interactive,
                            );
                        });

                    egui::CentralPanel::default()
                        .frame(Frame::new().fill(t.panel))
                        .show(ui, |ui| {
                            if let Some(active_id) = state.auto_dock_layout.left.active.clone() {
                                render_slot_body(
                                    app,
                                    ui,
                                    t,
                                    state,
                                    def,
                                    &ctx,
                                    &active_id,
                                    panels_enabled,
                                    "left",
                                );
                            }
                        });
                });
            });
        if let Some(slot_geom) = geometry.slots.get_mut(&WorkspaceDockSlot::Left) {
            slot_geom.slot_rect = resp.response.rect;
        }
    }

    // 2. Right Dock Slots (RightTop + RightBottom stacked cleanly inside Right panel)
    let has_right_top = !state.auto_dock_layout.right_top.panels.is_empty();
    let has_right_bottom = !state.auto_dock_layout.right_bottom.panels.is_empty();
    if has_right_top || has_right_bottom {
        egui::Panel::right("layer_auto_right_panel")
            .default_size(310.0)
            .min_size(240.0)
            .max_size(520.0)
            .resizable(true)
            .frame(Frame::new().fill(t.panel))
            .show(ui, |ui| {
                lock_panel_content_width(ui, |ui| {
                    let avail_h = ui.available_height();
                    if has_right_bottom && has_right_top {
                        let max_bottom_h = (avail_h - 140.0).max(140.0);
                        let default_bottom_h = (avail_h * 0.54).clamp(140.0, max_bottom_h);
                        let bot_resp = egui::Panel::bottom("layer_auto_modifiers_panel")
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
                                let slot_rect = ui.max_rect();
                                let geom = render_scoped_tab_strip(
                                    ui,
                                    t,
                                    &mut state.auto_dock_layout,
                                    WorkspaceDockSlot::RightBottom,
                                    slot_rect,
                                );
                                geometry.slots.insert(WorkspaceDockSlot::RightBottom, geom);
                                if let Some(active_id) =
                                    state.auto_dock_layout.right_bottom.active.clone()
                                {
                                    render_slot_body(
                                        app,
                                        ui,
                                        t,
                                        state,
                                        def,
                                        &ctx,
                                        &active_id,
                                        panels_enabled,
                                        "right_bottom",
                                    );
                                }
                            });
                        if let Some(slot_geom) =
                            geometry.slots.get_mut(&WorkspaceDockSlot::RightBottom)
                        {
                            slot_geom.slot_rect = bot_resp.response.rect;
                        }
                    }

                    // Remaining CentralPanel inside right dock holds RightTop (or RightBottom if RightTop is empty)
                    let central_slot = if has_right_top {
                        WorkspaceDockSlot::RightTop
                    } else {
                        WorkspaceDockSlot::RightBottom
                    };
                    let top_resp = egui::CentralPanel::default()
                        .frame(Frame::new().fill(t.panel))
                        .show(ui, |ui| {
                            let slot_rect = ui.max_rect();
                            let geom = render_scoped_tab_strip(
                                ui,
                                t,
                                &mut state.auto_dock_layout,
                                central_slot,
                                slot_rect,
                            );
                            geometry.slots.insert(central_slot, geom);
                            let active_id = match central_slot {
                                WorkspaceDockSlot::RightTop => {
                                    state.auto_dock_layout.right_top.active.clone()
                                }
                                _ => state.auto_dock_layout.right_bottom.active.clone(),
                            };
                            if let Some(active_id) = active_id {
                                render_slot_body(
                                    app,
                                    ui,
                                    t,
                                    state,
                                    def,
                                    &ctx,
                                    &active_id,
                                    panels_enabled,
                                    "right_top",
                                );
                            }
                        });
                    if let Some(slot_geom) = geometry.slots.get_mut(&central_slot) {
                        slot_geom.slot_rect = top_resp.response.rect;
                    }
                });
            });
    }

    // 3. Optional Bottom Dock Slot inside Center area (only when panels were docked here)
    if !state.auto_dock_layout.bottom.panels.is_empty() {
        let is_collapsed = state.auto_dock_layout.bottom.collapsed;
        let avail_h = ui.available_height();
        let max_h = BottomDockState::max_expanded_height(avail_h);
        let min_h = BottomDockState::MIN_EXPANDED_HEIGHT.min(max_h);
        let desired_h = state
            .auto_dock_layout
            .bottom
            .desired_expanded_height(avail_h);

        let bar_id = Id::new("auto_tile_bottom_dock");
        if !is_collapsed {
            if let Some(mut pstate) = egui::panel::PanelState::load(ui.ctx(), bar_id) {
                let stored_h = pstate.outer_rect.height();
                if stored_h < BottomDockState::COLLAPSED_HEIGHT + 2.0 || stored_h > max_h + 0.5 {
                    pstate.outer_rect.min.y = pstate.outer_rect.max.y - desired_h;
                    ui.ctx().data_mut(|d| d.insert_persisted(bar_id, pstate));
                }
            }
        }

        let panel = if is_collapsed {
            egui::Panel::bottom("auto_tile_bottom_dock")
                .resizable(false)
                .exact_size(BottomDockState::COLLAPSED_HEIGHT)
        } else {
            egui::Panel::bottom("auto_tile_bottom_dock")
                .resizable(true)
                .default_size(desired_h)
                .min_size(min_h)
                .max_size(max_h)
        };
        let bot_resp = panel
            .frame(Frame::new().fill(t.panel).inner_margin(Margin::ZERO))
            .show(ui, |ui| {
                ui.painter().hline(
                    ui.max_rect().x_range(),
                    ui.max_rect().top(),
                    Stroke::new(1.0, t.line),
                );
                let panel_h = ui.max_rect().height();
                let mut tab_geom = None;
                ui.horizontal(|ui| {
                    ui.add_space(4.0);
                    if chevron(ui, !is_collapsed, t.muted).clicked() {
                        state.auto_dock_layout.bottom.toggle_collapsed();
                    }
                    let slot_rect = ui.max_rect();
                    tab_geom = Some(render_scoped_tab_strip(
                        ui,
                        t,
                        &mut state.auto_dock_layout,
                        WorkspaceDockSlot::Bottom,
                        slot_rect,
                    ));
                });
                if let Some(g) = tab_geom {
                    geometry.slots.insert(WorkspaceDockSlot::Bottom, g);
                }

                if !is_collapsed {
                    ui.set_max_height((panel_h - theme::TAB_H - 8.0).max(0.0));
                    if let Some(active_id) = state.auto_dock_layout.bottom.active.clone() {
                        render_slot_body(
                            app,
                            ui,
                            t,
                            state,
                            def,
                            &ctx,
                            &active_id,
                            panels_enabled,
                            "bottom",
                        );
                    }
                }
            });
        let actual_rect = bot_resp.response.rect;
        if !is_collapsed {
            state.auto_dock_layout.bottom.height = actual_rect.height().clamp(min_h, max_h);
        }
        if let Some(slot_geom) = geometry.slots.get_mut(&WorkspaceDockSlot::Bottom) {
            slot_geom.slot_rect = actual_rect;
        }
    }

    super::auto_tile_context_menu::render_auto_tile_context_menu(
        app,
        ui.ctx(),
        t,
        state,
        def,
        &ctx,
    );

    geometry
}

#[allow(clippy::too_many_arguments)]
fn render_slot_body(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    ctx: &AutoTileResolved,
    panel_id: &PanelId,
    panels_enabled: bool,
    slot_salt: &str,
) {
    let lock_id = Id::new(("auto_tile_slot_lock", slot_salt, def.id));
    let mut body_rect = ui.available_rect_before_wrap();
    let pad = if panel_id.as_str() == AUTO_PANEL_RULES {
        Margin::same(WORKSPACE_PADDING as i8)
    } else {
        Margin::symmetric(10, 8)
    };

    Frame::new().inner_margin(pad).show(ui, |ui| {
        let body_w = ui.available_width().max(120.0);
        ui.set_width(body_w);
        ui.set_max_width(body_w);
        body_rect = ui.available_rect_before_wrap();

        ui.add_enabled_ui(panels_enabled, |ui| {
            let mut scroll = egui::style::ScrollStyle::thin();
            scroll.floating_allocated_width = 0.0;
            ui.style_mut().spacing.scroll = scroll;

            if panel_id.as_str() == AUTO_PANEL_RULES {
                render_auto_panel_content(app, ui, t, state, def, ctx, panel_id, panels_enabled);
            } else {
                ScrollArea::vertical()
                    .id_salt(("auto_panel_scroll", slot_salt, panel_id.as_str(), def.id))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_max_width(ui.available_width());
                        render_auto_panel_content(
                            app,
                            ui,
                            t,
                            state,
                            def,
                            ctx,
                            panel_id,
                            panels_enabled,
                        );
                    });
            }
        });
    });

    if !panels_enabled {
        let _ = ui.interact(body_rect, lock_id, Sense::click_and_drag());
    }
}

#[allow(clippy::too_many_arguments)]
fn render_auto_panel_content(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    ctx: &AutoTileResolved,
    panel_id: &PanelId,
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

    match panel_id.as_str() {
        AUTO_PANEL_RULES => {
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
                interactive,
            );
        }
        AUTO_PANEL_LAYER => {
            let inner_w = ui.available_width().max(120.0);
            ui.label(
                RichText::new("Target Layer (IntGrid / Auto Rules)")
                    .size(10.5)
                    .color(t.muted),
            );
            ui.add_space(4.0);

            let auto_layers: Vec<(mv_core::id::LayerDefId, String, LayerKind)> = app
                .project
                .defs
                .layers
                .iter()
                .filter(|l| matches!(l.kind, LayerKind::IntGrid | LayerKind::Auto))
                .map(|l| (l.id, l.name.clone(), l.kind))
                .collect();

            let selected_label = if matches!(def.kind, LayerKind::IntGrid | LayerKind::Auto) {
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
                                let label = format!("{lname} ({})", layer_kind_label(*lkind));
                                if ui.combo_item(def.id == *lid, label).clicked() {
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
                    .unwrap_or_else(|| "Source: (Unbound IntGrid)".to_string()),
                LayerKind::IntGrid => format!("Source: {} (Self)", def.name),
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
                &def.exclude_tiles,
                ctx.icon_tileset.as_ref(),
                ctx.icon_tex.as_ref(),
                interactive,
            );
        }
        AUTO_PANEL_GROUP_PROPS => {
            render_group_properties_tab(
                app,
                ui,
                t,
                state,
                def,
                selected_group.as_ref(),
                interactive,
            );
        }
        AUTO_PANEL_PREVIEW => {
            render_right_preview_tab(app, ui, t, state, def, &ctx.source_values, interactive);
        }
        AUTO_PANEL_RULE_PROPS => {
            render_right_properties_tab(
                app,
                ui,
                t,
                state,
                def,
                selected_group.as_ref(),
                selected_rule.as_ref(),
                &ctx.source_values,
                interactive,
            );
        }
        _ => {}
    }
}
