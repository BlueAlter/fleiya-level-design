//! Scoped draggable dock slots (`Left`, `RightTop`, `RightBottom`, `Bottom`) for the `AUTO TILE` workspace.

use egui::{vec2, ComboBox, Frame, Id, Margin, RichText, ScrollArea, Sense, Stroke, Ui};
use mv_canvas::theme::Tokens;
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
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::split_panel::lock_panel_content_width;
use crate::shared::ui::workspace_dock::{
    render_bottom_dock_slot, render_right_dock_slots, render_scoped_tab_strip,
    render_top_dock_slot, WorkspaceDockGeometry, WorkspaceDockSlot,
};
use crate::shared::ui::def_workspace::def_panel_width;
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
    let content_rect = ui.available_rect_before_wrap();
    let mut geometry = WorkspaceDockGeometry {
        scope: PanelWorkspaceScope::AutoTile,
        content_rect,
        ..Default::default()
    };
    let mut layout = state.auto_dock_layout.clone();

    let wizard_open = state.center_auto_mode == CenterAutoMode::RulesAssistant;
    let modal_open = state.group_color_modal.is_some()
        || state.group_oob_modal.is_some()
        || state.group_remap_modal.is_some();
    let panels_enabled = ctx.interactive && !wizard_open && !modal_open;

    // 1. Left Dock Slot: draggable tab header, optional exclude-tiles subpanel, active panel body.
    if !layout.left.panels.is_empty() {
        let resp = egui::Panel::left("layer_auto_rules_left_panel")
            .default_size(def_panel_width())
            .min_size(240.0)
            .max_size(480.0)
            .resizable(true)
            .frame(Frame::new().fill(t.panel))
            .show_separator_line(false)
            .show(ui, |ui| {
                lock_panel_content_width(ui, |ui| {
                    let slot_rect = ui.max_rect();
                    let geom = render_scoped_tab_strip(
                        ui,
                        t,
                        &mut layout,
                        WorkspaceDockSlot::Left,
                        slot_rect,
                    );
                    geometry.slots.insert(WorkspaceDockSlot::Left, geom);

                    let avail_h = ui.available_height();
                    let max_excl_h = (avail_h - 140.0).max(120.0);
                    let default_excl_h = (avail_h * 0.35).clamp(120.0, max_excl_h);
                    egui::Panel::bottom("layer_auto_exclude_tiles_panel")
                        .default_size(default_excl_h)
                        .min_size(120.0)
                        .max_size(max_excl_h)
                        .resizable(true)
                        .frame(Frame::new().fill(t.panel))
                        .show_separator_line(false)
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

                    let active_id = layout.left.active.clone();
                    egui::CentralPanel::default()
                        .frame(Frame::new().fill(t.panel))
                        .show(ui, |ui| {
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

    // 2. Top Dock Slot
    render_top_dock_slot(
        ui,
        t,
        &mut layout,
        &mut geometry,
        "layer_auto_top_panel",
        |ui, panel_id| {
            render_slot_body(
                app,
                ui,
                t,
                state,
                def,
                &ctx,
                panel_id,
                panels_enabled,
                "top",
            );
        },
    );

    // 3. Right Dock Slots (RightTop + RightBottom)
    render_right_dock_slots(
        ui,
        t,
        &mut layout,
        &mut geometry,
        "layer_auto_right_panel",
        def_panel_width(),
        240.0,
        520.0,
        |ui, slot, panel_id| {
            let salt = match slot {
                WorkspaceDockSlot::RightBottom => "right_bottom",
                _ => "right_top",
            };
            render_slot_body(
                app,
                ui,
                t,
                state,
                def,
                &ctx,
                panel_id,
                panels_enabled,
                salt,
            );
        },
    );

    // 4. Optional Bottom Dock Slot inside Center area
    render_bottom_dock_slot(
        ui,
        t,
        &mut layout,
        &mut geometry,
        "auto_tile_bottom_dock",
        |ui, panel_id| {
            render_slot_body(
                app,
                ui,
                t,
                state,
                def,
                &ctx,
                panel_id,
                panels_enabled,
                "bottom",
            );
        },
    );

    state.auto_dock_layout = layout;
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
