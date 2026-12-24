//! Primary full-window Entity Definitions Workspace (`AppMode::Entities`, Ctrl+3).

use egui::{CornerRadius, Frame, Id, Rect, RichText, ScrollArea, Stroke, Ui};
use mv_canvas::theme::{self, Tokens};
use mv_core::defs::{EntityRenderMode, TilesetRect};
use mv_core::fields::FieldValue;
use mv_core::layer::TileRef;
use mv_feature_entities::{UpdateEntityDefCommand, UpdateEntityFieldCommand};
use mv_ui_api::AssetService;

use super::attributes_card::{render_entity_attributes, render_entity_identifier_bar};
use super::fields_editor::render_entity_fields_section;
use super::i18n::{self, keys};
use super::left_panel::render_left_panel;
use super::preview_panel::render_entity_preview_body;
use super::state::{EntityTileSlot, EntityViewState, ENTITY_PANEL_LIST, ENTITY_PANEL_PREVIEW};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::i18n::{doc, tr};
use crate::shared::ui::def_workspace::def_panel_width;
use crate::shared::ui::drag_list::DragListState;
use crate::shared::ui::markdown_document::render_document_page;
use crate::shared::ui::workspace_dock::{
    handle_scoped_drag_and_drop, render_bottom_dock_slot, render_left_dock_slot,
    render_right_dock_slots, render_top_dock_slot, WorkspaceDockGeometry,
};
use mv_ui_api::view::PanelWorkspaceScope;
use crate::shared::ui::tile_picker::{TilePickerEvent, TilesetData};
use crate::shared::ui::workspace_metrics::WORKSPACE_PADDING;

/// Sub-tab index for the entity definition editor.
pub const ENTITY_DEF_SUB_TAB: usize = 0;
/// Sub-tab index for the entity documentation page.
pub const DOCUMENT_SUB_TAB: usize = 1;

/// Renders the full Entities Workspace page (`AppMode::Entities`).
pub fn render_entity_view(app: &mut ShellApp, ui: &mut Ui) {
    i18n::register();
    let t = Tokens::get(ui.ctx());
    mv_canvas::theme::apply_form_style(ui, &t);

    // Keep selected entity valid
    if !app.project.defs.entities.is_empty() {
        let valid = app
            .entity_view_state
            .selected_entity_id
            .is_some_and(|id| app.project.defs.entity(id).is_some());
        if !valid {
            let fallback = app
                .selected_entity_def
                .filter(|id| app.project.defs.entity(*id).is_some())
                .unwrap_or(app.project.defs.entities[0].id);
            app.entity_view_state.select_entity(fallback);
            app.selected_entity_def = Some(fallback);
        }
    } else {
        app.entity_view_state.selected_entity_id = None;
        app.selected_entity_def = None;
    }

    // Take state out temporarily so sub-panels can borrow `app` mutably.
    let mut state = std::mem::take(&mut app.entity_view_state);

    let full_rect = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(full_rect, CornerRadius::ZERO, t.bg);

    let drag_state_id = Id::new("entity_left_panel_drag_state");
    let mut drag_state = ui.ctx().data_mut(|d| {
        d.get_temp::<DragListState>(drag_state_id)
            .unwrap_or_default()
    });

    let mut layout = state.entity_dock_layout.clone();
    let mut geometry = WorkspaceDockGeometry {
        scope: PanelWorkspaceScope::Entities,
        content_rect: full_rect,
        ..Default::default()
    };

    render_entity_list_dock(
        app,
        ui,
        &t,
        &mut state,
        &mut layout,
        &mut geometry,
        &mut drag_state,
    );

    // Flush left-panel commands (e.g. AddEntityDefCommand) immediately so CentralPanel never flashes empty.
    app.entity_view_state = state.clone();
    app.process_commands_and_events();
    state = std::mem::take(&mut app.entity_view_state);
    state.entity_dock_layout = layout.clone();

    let selected_def = state
        .selected_entity_id
        .and_then(|id| app.project.defs.entity(id).cloned());

    if state.active_sub_tab != DOCUMENT_SUB_TAB {
        render_right_dock_slots(
            ui,
            &t,
            &mut layout,
            &mut geometry,
            "entity_preview_right_panel",
            def_panel_width(),
            220.0,
            520.0,
            |ui, _slot, panel_id| {
                if let Some(ref def) = selected_def {
                    if panel_id.as_str() == ENTITY_PANEL_PREVIEW {
                        render_entity_preview_body(app, ui, &t, &mut state, def);
                    } else if panel_id.as_str() == ENTITY_PANEL_LIST {
                        render_entity_list_in_dock(app, ui, &t, &mut state, &mut drag_state);
                    }
                }
            },
        );
    }

    render_top_dock_slot(
        ui,
        &t,
        &mut layout,
        &mut geometry,
        "entity_mode_top_panel",
        |ui, panel_id| match panel_id.as_str() {
            ENTITY_PANEL_LIST => {
                render_entity_list_in_dock(app, ui, &t, &mut state, &mut drag_state);
            }
            ENTITY_PANEL_PREVIEW => {
                if let Some(ref def) = selected_def {
                    render_entity_preview_body(app, ui, &t, &mut state, def);
                }
            }
            _ => {}
        },
    );
    render_bottom_dock_slot(
        ui,
        &t,
        &mut layout,
        &mut geometry,
        "entity_mode_bottom_panel",
        |ui, panel_id| match panel_id.as_str() {
            ENTITY_PANEL_LIST => {
                render_entity_list_in_dock(app, ui, &t, &mut state, &mut drag_state);
            }
            ENTITY_PANEL_PREVIEW => {
                if let Some(ref def) = selected_def {
                    render_entity_preview_body(app, ui, &t, &mut state, def);
                }
            }
            _ => {}
        },
    );

    egui::CentralPanel::default()
        .frame(Frame::new().fill(t.bg).inner_margin(egui::Margin::ZERO))
        .show(ui, |ui| {
            ui.set_min_width(0.0);
            ui.set_max_width(ui.available_width());
            let content_rect = ui.available_rect_before_wrap();
            render_detail_area(app, ui, &t, &mut state, selected_def.as_ref(), content_rect);
        });

    ui.ctx()
        .data_mut(|d| d.insert_temp(drag_state_id, drag_state));
    handle_scoped_drag_and_drop(ui, &mut layout, &geometry);

    // Tile picker modal (if open)
    render_entity_tile_picker(app, ui, &t, &mut state);
    super::collection_picker::render_collection_picker(app, ui, &t, &mut state);

    state.entity_dock_layout = layout;
    app.entity_view_state = state;
}

fn render_entity_list_dock(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut EntityViewState,
    layout: &mut crate::shared::ui::workspace_dock::WorkspaceDockLayout,
    geometry: &mut WorkspaceDockGeometry,
    drag_state: &mut DragListState,
) {
    render_left_dock_slot(
        ui,
        t,
        layout,
        geometry,
        "entity_mode_left_panel",
        def_panel_width(),
        def_panel_width(),
        440.0,
        |ui, panel_id| {
            if panel_id.as_str() == ENTITY_PANEL_LIST {
                render_entity_list_in_dock(app, ui, t, state, drag_state);
            }
        },
    );
}

fn render_entity_list_in_dock(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut EntityViewState,
    drag_state: &mut DragListState,
) {
    let saved_layout = state.entity_dock_layout.clone();
    app.entity_view_state = state.clone();
    render_left_panel(app, ui, t, drag_state);
    *state = std::mem::take(&mut app.entity_view_state);
    state.entity_dock_layout = saved_layout;
}

fn render_detail_area(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut EntityViewState,
    def: Option<&mv_core::defs::EntityDef>,
    content_rect: Rect,
) {
    if let Some(err) = state.error_message.clone() {
        let mut dismiss = false;
        Frame::new()
            .fill(theme::tint(t.bad, 0.15))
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
            if doc_mode != mv_io::DocumentationDisplayMode::TabBar
                && state.active_sub_tab == DOCUMENT_SUB_TAB
            {
                state.active_sub_tab = 0;
            }
            let def_label = tr(keys::TAB_DEFINITION);
            let doc_label = tr(keys::TAB_DOCUMENT);
            let mut tabs: Vec<(usize, &str)> = vec![(0usize, def_label)];
            if doc_mode == mv_io::DocumentationDisplayMode::TabBar {
                tabs.push((DOCUMENT_SUB_TAB, doc_label));
            }
            if let Some(picked) = crate::shared::ui::dock_tabs::dock_tab_header(
                ui,
                t,
                Id::new("entity_detail_panel_tabs"),
                state.active_sub_tab,
                &tabs,
                t.bg,
            ) {
                state.active_sub_tab = picked;
            }

            Frame::new()
                .inner_margin(egui::Margin {
                    left: WORKSPACE_PADDING as i8 - 1,
                    right: WORKSPACE_PADDING as i8,
                    top: WORKSPACE_PADDING as i8,
                    bottom: WORKSPACE_PADDING as i8,
                })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if doc_mode == mv_io::DocumentationDisplayMode::Dialog {
                        crate::shared::ui::markdown_document::render_documentation_dialog_button(
                            ui,
                            t,
                            &state.doc_cache,
                            &mut state.doc_scroll,
                            "entity_document_dialog",
                            "Entity Documentation",
                            doc("entity", "overview"),
                        );
                    }

                    if state.active_sub_tab == DOCUMENT_SUB_TAB {
                        ui.add_space(12.0 - 15.0);
                        render_document_page(
                            ui,
                            t,
                            &state.doc_cache,
                            &mut state.doc_scroll,
                            "entity_document_scroll",
                            doc("entity", "overview"),
                        );
                        return;
                    }

                    let center_w = ui.available_width().max(240.0);
                    let app_height = content_rect.height();

                    ScrollArea::vertical()
                        .id_salt(("entity_detail_scroll", def.id))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(center_w);
                            ui.set_max_width(center_w);
                            render_entity_identifier_bar(app, ui, t, def);
                            ui.add_space(10.0);
                            render_entity_attributes(app, ui, t, state, def);
                            ui.add_space(10.0);
                            render_entity_fields_section(app, ui, t, state, def, app_height);
                            ui.add_space(16.0);
                        });
                });
        });
}

fn render_entity_tile_picker(
    app: &mut ShellApp,
    ui: &mut Ui,
    _t: &Tokens,
    state: &mut EntityViewState,
) {
    let Some((entity_id, slot, mut picker)) = state.tile_picker.take() else {
        return;
    };

    let Some(ts_id) = picker.tileset_id else {
        return;
    };
    let Some(ts) = app.project.defs.tileset(ts_id).cloned() else {
        return;
    };
    let ts_data = TilesetData::from(&ts);
    let tex_size = app
        .assets
        .load_texture(ui.ctx(), &ts.path)
        .ok()
        .map(|tex| tex.size_vec2());

    let mut close_picker = false;
    let current_sel = picker.selected_tile_rect;
    picker.set_project_root(app.project_path.as_deref().and_then(|p| p.parent()));
    match picker.show(ui.ctx(), &ts_data, current_sel) {
        TilePickerEvent::Selected(tile_rect) => {
            if let Some(def) = app.project.defs.entity(entity_id).cloned() {
                let tw = ts.tile_size.x.max(1);
                let th = ts.tile_size.y.max(1);
                let px_x = ts.padding + tile_rect.col * (tw + ts.spacing);
                let px_y = ts.padding + tile_rect.row * (th + ts.spacing);
                let px_w = tile_rect.w * tw + tile_rect.w.saturating_sub(1) * ts.spacing;
                let px_h = tile_rect.h * th + tile_rect.h.saturating_sub(1) * ts.spacing;
                let rect = TilesetRect::new(ts_id, px_x, px_y, px_w, px_h);

                match slot {
                    EntityTileSlot::MainTile => {
                        let mut updated = def;
                        updated.render_mode = EntityRenderMode::Tile;
                        updated.tileset_id = Some(ts_id);
                        updated.tile_rect = Some(rect);
                        if let Some(sz) = tex_size {
                            let eff_w = (sz.x as u32).saturating_sub(ts.padding * 2);
                            let cols = (eff_w + ts.spacing)
                                .checked_div(tw + ts.spacing)
                                .unwrap_or(1)
                                .max(1);
                            let tile_id = tile_rect.row * cols + tile_rect.col;
                            updated.tile = Some(TileRef::new(ts_id, tile_id));
                        }
                        app.execute_command(Box::new(UpdateEntityDefCommand::new(updated)));
                    }
                    EntityTileSlot::UiTile => {
                        let mut updated = def;
                        updated.ui_tile_rect = Some(rect);
                        app.execute_command(Box::new(UpdateEntityDefCommand::new(updated)));
                    }
                    EntityTileSlot::FieldDefaultTile(field_idx) => {
                        if let Some(orig_field) = def.fields.get(field_idx).cloned() {
                            let mut updated_field = orig_field.clone();
                            updated_field.default_value = Some(FieldValue::Tile(Some(rect)));
                            app.execute_command(Box::new(UpdateEntityFieldCommand::new(
                                entity_id,
                                orig_field.name,
                                updated_field,
                            )));
                        }
                    }
                }
            }
            close_picker = true;
        }
        TilePickerEvent::Closed => {
            close_picker = true;
        }
        TilePickerEvent::None | TilePickerEvent::SecondaryClicked(_) => {}
    }

    if !close_picker {
        state.tile_picker = Some((entity_id, slot, picker));
    }
}
