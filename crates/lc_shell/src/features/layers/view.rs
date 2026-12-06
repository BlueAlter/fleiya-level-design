//! Primary full-window Layer Definitions Workspace (`AppMode::Layers`, Ctrl+2).

use egui::{Button, Color32, CornerRadius, Frame, Id, RichText, ScrollArea, Stroke, Ui};
use lc_canvas::theme::Tokens;
use lc_core::defs::LayerDef;
use lc_core::layer::LayerKind;

use super::attributes_card::render_general_layer_settings;
use super::auto_tile_dock::render_auto_tile_workspace_docks;
use super::auto_tile_tab::render_auto_tile_tab;
use super::i18n::{self, keys};
use super::int_grid_editor::render_intgrid_settings_section;
use super::left_panel::{layer_kind_label, render_left_panel};
use super::state::LayerViewState;
use super::type_settings_card::render_type_specific_section;
use super::visuals_card::render_display_options_section;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::i18n::{doc, tr};
use crate::shared::ui::def_workspace::def_panel_width;
use crate::shared::ui::drag_list::DragListState;
use crate::shared::ui::markdown_document::render_document_page;
use crate::shared::ui::sub_tabs::sub_tabs;
use crate::shared::ui::workspace_metrics::{CONTROL_HEIGHT_COMPACT, WORKSPACE_PADDING};

/// Sub-tab index for the layer definition editor (`LAYERS DEF`).
pub const LAYER_DEF_SUB_TAB: usize = 0;
/// Sub-tab index for the auto-layer rules editor (`AUTO TILE`).
pub const AUTO_TILE_SUB_TAB: usize = 1;
/// Sub-tab index for the layer documentation page (`DOCUMENT`).
pub const DOCUMENT_SUB_TAB: usize = 2;

/// Renders the full Layers Workspace page (`AppMode::Layers`).
pub fn render_layer_view(app: &mut ShellApp, ui: &mut Ui) {
    i18n::register();
    let t = Tokens::get(ui.ctx());

    // Keep selected layer valid
    if !app.project.defs.layers.is_empty() {
        let valid = app
            .layer_view_state
            .selected_layer_id
            .is_some_and(|id| app.project.defs.layer(id).is_some());
        if !valid {
            let fallback = app
                .selected_layer_def
                .filter(|id| app.project.defs.layer(*id).is_some())
                .unwrap_or(app.project.defs.layers[0].id);
            app.layer_view_state.select_layer(fallback);
            app.selected_layer_def = Some(fallback);
        }
    } else {
        app.layer_view_state.selected_layer_id = None;
        app.selected_layer_def = None;
    }

    // Take state out temporarily so sub-panels can borrow `app` mutably.
    let mut state = std::mem::take(&mut app.layer_view_state);

    let full_rect = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(full_rect, CornerRadius::ZERO, t.bg);

    let drag_state_id = Id::new("layer_left_panel_drag_state");
    let mut drag_state = ui.ctx().data_mut(|d| {
        d.get_temp::<DragListState>(drag_state_id)
            .unwrap_or_default()
    });

    let active_def = state
        .selected_layer_id
        .and_then(|id| app.project.defs.layer(id).cloned());

    let mut auto_dock_geometry = None;
    if state.active_sub_tab == AUTO_TILE_SUB_TAB {
        if let Some(ref def) = active_def {
            app.layer_view_state = state.clone();
            auto_dock_geometry = Some(render_auto_tile_workspace_docks(
                app, ui, &t, &mut state, def,
            ));
            app.layer_view_state = state;
            app.process_commands_and_events();
            state = std::mem::take(&mut app.layer_view_state);
        }
    } else {
        let left_enabled = state.multi_tileset_modal.is_none();
        app.layer_view_state = state.clone();
        egui::Panel::left("layer_mode_left_panel")
            .default_size(def_panel_width())
            .min_size(def_panel_width())
            .max_size(440.0)
            .resizable(true)
            .frame(Frame::new().fill(t.panel))
            .show(ui, |ui| {
                crate::shared::ui::split_panel::lock_panel_content_width(ui, |ui| {
                    ui.add_enabled_ui(left_enabled, |ui| {
                        render_left_panel(app, ui, &t, &mut drag_state);
                    });
                });
            });
        state = std::mem::take(&mut app.layer_view_state);
        ui.ctx()
            .data_mut(|d| d.insert_temp(drag_state_id, drag_state));

        // Flush left-panel commands (e.g. AddLayerDefCommand) immediately so CentralPanel never flashes empty.
        app.layer_view_state = state;
        app.process_commands_and_events();
        state = std::mem::take(&mut app.layer_view_state);
    }

    let selected_def = state
        .selected_layer_id
        .and_then(|id| app.project.defs.layer(id).cloned());

    let modal_open = state.multi_tileset_modal.is_some();
    egui::CentralPanel::default()
        .frame(Frame::new().fill(t.bg).inner_margin(egui::Margin::ZERO))
        .show(ui, |ui| {
            ui.set_min_width(0.0);
            ui.set_max_width(ui.available_width());
            ui.add_enabled_ui(!modal_open, |ui| {
                render_detail_area(app, ui, &t, &mut state, selected_def.as_ref());
            });
        });

    if modal_open {
        super::attributes_card::render_multi_tileset_modal(app, ui, &t, &mut state);
    }

    if let Some(ref geom) = auto_dock_geometry {
        crate::shared::ui::workspace_dock::handle_scoped_drag_and_drop(
            ui,
            &mut state.auto_dock_layout,
            geom,
        );
    }

    app.layer_view_state = state;
}

fn render_detail_area(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: Option<&LayerDef>,
) {
    if let Some(err) = state.error_message.clone() {
        let mut dismiss = false;
        Frame::new()
            .fill(t.bad.gamma_multiply(0.15))
            .stroke(Stroke::new(1.0, t.bad))
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(egui::Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&err).color(t.bad).strong());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Dismiss").clicked() {
                            dismiss = true;
                        }
                    });
                });
            });
        if dismiss {
            state.error_message = None;
        }
        ui.add_space(8.0);
    }

    let Some(def) = def else {
        ui.centered_and_justified(|ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(tr(keys::EMPTY_MESSAGE))
                        .size(16.0)
                        .color(t.ink_strong),
                );
                ui.add_space(10.0);
                let btn = Button::new(
                    RichText::new(tr(keys::EMPTY_CREATE))
                        .size(13.0)
                        .color(t.invert_fg),
                )
                .fill(t.accent)
                .corner_radius(CornerRadius::ZERO);
                if ui.add(btn).clicked() {
                    state.show_new_layer_modal = true;
                }
            });
        });
        return;
    };

    let panel_h = ui.available_height();
    Frame::new()
        .fill(t.bg)
        .stroke(t.hairline())
        .corner_radius(CornerRadius::ZERO)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height((panel_h - 2.0).max(0.0));
            ui.spacing_mut().item_spacing.y = 0.0;

            let doc_mode = app.preferences.appearance.documentation_mode;
            if doc_mode != lc_io::DocumentationDisplayMode::TabBar
                && state.active_sub_tab == DOCUMENT_SUB_TAB
            {
                state.active_sub_tab = 0;
            }
            let def_label = tr(keys::TAB_DEFINITION);
            let auto_label = tr(keys::TAB_AUTO_TILE);
            let doc_label = tr(keys::TAB_DOCUMENT);
            let mut tabs: Vec<(usize, &str)> = vec![(0usize, &def_label), (1usize, &auto_label)];
            if doc_mode == lc_io::DocumentationDisplayMode::TabBar {
                tabs.push((DOCUMENT_SUB_TAB, &doc_label));
            }
            if let Some(picked) = crate::shared::ui::dock_tabs::dock_tab_header(
                ui,
                t,
                Id::new("layer_detail_panel_tabs"),
                state.active_sub_tab,
                &tabs,
                t.bg,
            ) {
                state.active_sub_tab = picked;
            }

            Frame::new()
                .inner_margin(egui::Margin::same(WORKSPACE_PADDING as i8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if doc_mode == lc_io::DocumentationDisplayMode::Dialog {
                        crate::shared::ui::markdown_document::render_documentation_dialog_button(
                            ui,
                            t,
                            &state.doc_cache,
                            &mut state.doc_scroll,
                            "layer_document_dialog",
                            "Layer Documentation",
                            doc("layer", "overview"),
                        );
                    }

                    if state.active_sub_tab == DOCUMENT_SUB_TAB {
                        ui.add_space(12.0 - 15.0);
                        render_document_page(
                            ui,
                            t,
                            &state.doc_cache,
                            &mut state.doc_scroll,
                            "layer_document_scroll",
                            doc("layer", "overview"),
                        );
                        return;
                    }

                    if state.active_sub_tab == AUTO_TILE_SUB_TAB {
                        render_auto_tile_tab(app, ui, t, state, def);
                        return;
                    }

                    ScrollArea::vertical()
                        .id_salt(("layer_detail_scroll", def.id))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            render_general_layer_settings(app, ui, t, state, def);
                            ui.add_space(10.0);
                            render_display_options_section(app, ui, t, state, def);
                            ui.add_space(10.0);
                            if def.kind == LayerKind::IntGrid {
                                render_intgrid_settings_section(app, ui, t, state, def);
                            } else {
                                render_type_specific_section(app, ui, t, state, def);
                            }
                            ui.add_space(16.0);
                        });
                });
        });
}
