//! Tileset Definitions full-window mode view and detail editor.

use std::path::Path;
use std::sync::Arc;

use egui::{vec2, Button, Color32, CornerRadius, Frame, Id, Margin, Pos2, Rect, RichText, Ui};
use lc_canvas::theme::{self, Tokens};
use lc_core::defs::TilesetDef;
use lc_core::id::TilesetDefId;
use lc_feature_tileset::{AddTilesetDefCommand, UpdateTilesetDefCommand};
use lc_ui_api::AssetService;

use super::animation_toolbar::render_animation_toolbar;
use super::atlas_view::render_atlas_view;
use super::attributes_card::render_attributes_card;
use super::collision_toolbar::render_collision_toolbar;
use super::creation::{create_tileset_from_png, render_outside_copy_modal, CreateTilesetError};
use super::file_dialog::{TilesetDialogManager, TilesetDialogMessage};
use super::i18n::{self, keys};
use super::left_panel::render_left_panel;
use super::right_panel::render_right_panel;
use super::state::{TilesetCard, TilesetViewState};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::i18n::{doc, tr};
use crate::shared::ui::def_workspace::def_panel_width;
use crate::shared::ui::drag_list::DragListState;
use crate::shared::ui::markdown_document::render_document_page;
use crate::shared::ui::section_container::SectionContainer;
use crate::shared::ui::sub_tabs::sub_tabs;
use crate::shared::ui::workspace_metrics::{CONTROL_HEIGHT_COMPACT, WORKSPACE_PADDING};

/// Sub-tab index for the tileset definition editor (Attributes + Custom Data atlas).
pub const TILESET_DEF_SUB_TAB: usize = 0;
/// Sub-tab index for dedicated tile marking (Enum marking source & value brush).
pub const MARKING_SUB_TAB: usize = 1;
/// Sub-tab index for tile collision editing.
pub const COLLISION_SUB_TAB: usize = 2;
/// Sub-tab index for tile animation editing.
pub const ANIMATION_SUB_TAB: usize = 3;
/// Sub-tab index for tile custom data editing.
pub const CUSTOM_DATA_SUB_TAB: usize = 4;
/// Sub-tab index for the documentation page.
pub const DOCUMENT_SUB_TAB: usize = 5;

/// Chrome sections shown in the detail panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DetailSections {
    /// Whether to draw the title row above content.
    pub title: bool,
    /// Whether to draw the pinned footer bar at bottom (false for tileset workspace).
    pub footer: bool,
}

/// Which chrome sections `tab` shows.
pub const fn sections_for(tab: usize) -> DetailSections {
    match tab {
        DOCUMENT_SUB_TAB => DetailSections {
            title: false,
            footer: false,
        },
        _ => DetailSections {
            title: true,
            footer: false,
        },
    }
}

/// Renders the complete Tileset workspace page.
pub fn render_tileset_view(app: &mut ShellApp, ui: &mut Ui) {
    i18n::register();
    let t = Tokens::get(ui.ctx());

    // Persistent dialog manager
    let dialog_mgr_id = Id::new("tileset_file_dialog_manager");
    let dialog_mgr = ui.ctx().data_mut(|d| {
        d.get_temp::<Arc<TilesetDialogManager>>(dialog_mgr_id)
            .unwrap_or_else(|| {
                let m = Arc::new(TilesetDialogManager::new());
                d.insert_temp(dialog_mgr_id, m.clone());
                m
            })
    });

    // Poll completed dialog messages
    while let Some(msg) = dialog_mgr.poll() {
        match msg {
            TilesetDialogMessage::NewTileset(path) => {
                let project_root = app
                    .project_path
                    .as_deref()
                    .and_then(|p| p.parent())
                    .unwrap_or(Path::new("."));
                let existing: Vec<String> = app
                    .project
                    .defs
                    .tilesets
                    .iter()
                    .map(|t| t.name.clone())
                    .collect();

                match create_tileset_from_png(project_root, &path, &existing) {
                    Ok(mut def) => {
                        let next_id = TilesetDefId(
                            app.project
                                .defs
                                .tilesets
                                .iter()
                                .map(|ts| ts.id.0)
                                .max()
                                .unwrap_or(0)
                                + 1,
                        );
                        def.id = next_id;
                        app.execute_command(Box::new(AddTilesetDefCommand::new(def)));
                        app.selected_tileset_def = Some(next_id);
                        app.tileset_view_state.select_tileset(next_id);
                        app.tileset_view_state.active_sub_tab = TILESET_DEF_SUB_TAB;
                        app.tileset_view_state.active_mode = "None".to_string();
                        app.tileset_view_state.reset_atlas_fit(next_id);
                        app.tileset_view_state.error_message = None;
                    }
                    Err(CreateTilesetError::OutsideProject) => {
                        app.tileset_view_state.pending_outside_copy = Some(path);
                    }
                    Err(e) => {
                        app.status_message = e.to_string();
                        app.tileset_view_state.error_message = Some(e.to_string());
                    }
                }
            }
            TilesetDialogMessage::BrowseSourceImage(ts_id, path) => {
                let project_root = app
                    .project_path
                    .as_deref()
                    .and_then(|p| p.parent())
                    .unwrap_or(Path::new("."));
                let canonical_root = project_root
                    .canonicalize()
                    .unwrap_or_else(|_| project_root.to_path_buf());
                let canonical_file = path.canonicalize().unwrap_or_else(|_| path.clone());

                if let Ok(rel) = canonical_file.strip_prefix(&canonical_root) {
                    let rel_str = rel.to_string_lossy().replace('\\', "/");
                    if let Some(existing) = app.project.defs.tileset(ts_id) {
                        let mut updated = existing.clone();
                        updated.path = rel_str;
                        app.execute_command(Box::new(UpdateTilesetDefCommand::new(updated)));
                    }
                } else {
                    app.status_message = tr(keys::ERROR_OUTSIDE_ROOT).to_string();
                    app.tileset_view_state.error_message =
                        Some(tr(keys::ERROR_OUTSIDE_ROOT).to_string());
                }
            }
        }
    }

    // Sync selected tileset definition
    let tilesets_count = app.project.defs.tilesets.len();
    if tilesets_count > 0 {
        let valid_selected = app
            .tileset_view_state
            .selected_tileset_id
            .map(|id| app.project.defs.tileset(id).is_some())
            .unwrap_or(false);

        if !valid_selected {
            let fallback_id = app
                .selected_tileset_def
                .filter(|id| app.project.defs.tileset(*id).is_some())
                .unwrap_or_else(|| app.project.defs.tilesets[0].id);
            app.tileset_view_state.select_tileset(fallback_id);
            app.selected_tileset_def = Some(fallback_id);
        } else if let Some(ext_id) = app.selected_tileset_def {
            if ext_id != app.tileset_view_state.selected_tileset_id.unwrap()
                && app.project.defs.tileset(ext_id).is_some()
            {
                app.tileset_view_state.select_tileset(ext_id);
            }
        }
    } else {
        app.tileset_view_state.selected_tileset_id = None;
        app.selected_tileset_def = None;
    }

    // Outer workspace background
    let full_rect = ui.available_rect_before_wrap();
    ui.painter()
        .rect_filled(full_rect, CornerRadius::ZERO, t.bg);

    // Left panel drag list state
    let drag_state_id = Id::new("tileset_left_panel_drag_state");
    let mut drag_state = ui.ctx().data_mut(|d| {
        d.get_temp::<DragListState>(drag_state_id)
            .unwrap_or_default()
    });

    egui::Panel::left("tileset_mode_left_panel")
        .default_size(def_panel_width())
        .min_size(def_panel_width())
        .max_size(440.0)
        .resizable(true)
        .frame(Frame::new().fill(t.panel))
        .show(ui, |ui| {
            render_left_panel(app, ui, &t, dialog_mgr.as_ref(), &mut drag_state);
        });

    ui.ctx()
        .data_mut(|d| d.insert_temp(drag_state_id, drag_state));

    // Flush left-panel / file-dialog commands (e.g. AddTilesetDefCommand) immediately so CentralPanel never flashes empty.
    app.process_commands_and_events();

    let tileset = app
        .tileset_view_state
        .selected_tileset_id
        .and_then(|id| app.project.defs.tileset(id).cloned());

    if app.tileset_view_state.active_sub_tab == CUSTOM_DATA_SUB_TAB {
        if let Some(ref ts) = tileset {
            let mut commands = Vec::new();
            super::custom_data_tab::render_custom_data_panel(
                ui,
                &t,
                ts,
                &app.project,
                app.assets.as_ref(),
                &mut app.tileset_view_state,
                &mut commands,
            );
            for cmd in commands {
                app.execute_command(cmd);
            }
        }
    } else if app.tileset_view_state.active_sub_tab == ANIMATION_SUB_TAB {
        if let Some(ref ts) = tileset {
            let mut commands = Vec::new();
            super::animation_panel::render_animation_panel(
                ui,
                &t,
                ts,
                &app.project,
                app.assets.as_ref(),
                &mut app.tileset_view_state,
                &mut commands,
            );
            for cmd in commands {
                app.execute_command(cmd);
            }
        }
    } else if app.tileset_view_state.active_sub_tab == COLLISION_SUB_TAB {
        if let Some(ref ts) = tileset {
            let mut commands = Vec::new();
            super::collision_panel::render_collision_panel(
                ui,
                &t,
                ts,
                &app.project,
                app.assets.as_ref(),
                &mut app.tileset_view_state,
                &mut commands,
            );
            for cmd in commands {
                app.execute_command(cmd);
            }
        }
    } else if app.tileset_view_state.active_sub_tab == MARKING_SUB_TAB {
        if let Some(ref ts) = tileset {
            let mut commands = Vec::new();
            super::right_panel::render_marking_panel(
                ui,
                &t,
                ts,
                &app.project,
                app.assets.as_ref(),
                &mut app.tileset_view_state,
                &mut commands,
            );
            for cmd in commands {
                app.execute_command(cmd);
            }
        }
    }

    egui::CentralPanel::default()
        .frame(Frame::new().fill(t.bg).inner_margin(Margin::ZERO))
        .show(ui, |ui| {
            ui.set_min_width(0.0);
            ui.set_max_width(ui.available_width());
            let content_rect = ui.available_rect_before_wrap();
            render_detail_area(app, ui, &t, &dialog_mgr, tileset.as_ref(), content_rect);
        });
}

/// Renders the main content area to the right of the tileset list.
fn render_detail_area(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    dialogs: &Arc<TilesetDialogManager>,
    tileset: Option<&TilesetDef>,
    content_rect: Rect,
) {
    // Confirmation modal for copying outside images into project assets
    render_outside_copy_modal(app, ui, t);

    // Visible error banner (never fail silently)
    if let Some(err) = app.tileset_view_state.error_message.clone() {
        let mut dismiss = false;
        let danger_color = t.bad;
        let danger_fill = theme::tint(danger_color, 0.15);
        Frame::new()
            .fill(danger_fill)
            .stroke(egui::Stroke::new(1.0, danger_color))
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(egui::Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(&err)
                            .font(egui::FontId::proportional(12.5))
                            .color(danger_color)
                            .strong(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .button(RichText::new("Dismiss").size(11.0).color(t.muted))
                            .clicked()
                        {
                            dismiss = true;
                        }
                    });
                });
            });
        if dismiss {
            app.tileset_view_state.error_message = None;
        }
        ui.add_space(8.0);
    }

    let Some(tileset) = tileset else {
        // Empty State: No tilesets
        ui.centered_and_justified(|ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(tr(keys::EMPTY_MESSAGE))
                        .font(egui::FontId::proportional(16.0))
                        .color(t.ink_strong),
                );
                ui.add_space(10.0);
                let btn = Button::new(
                    RichText::new(tr(keys::EMPTY_CREATE_BUTTON))
                        .font(egui::FontId::proportional(13.0))
                        .color(t.invert_fg),
                )
                .fill(t.accent)
                .corner_radius(CornerRadius::ZERO);
                if ui.add(btn).clicked() {
                    dialogs.request_new_tileset();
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
                && app.tileset_view_state.active_sub_tab == DOCUMENT_SUB_TAB
            {
                app.tileset_view_state.set_sub_tab(TILESET_DEF_SUB_TAB);
            }
            let def_label = tr(keys::TAB_DEFINITION);
            let mark_label = tr(keys::TAB_MARKING);
            let col_label = tr(keys::TAB_COLLISION);
            let anim_label = tr(keys::TAB_ANIMATION);
            let cd_label = tr(keys::TAB_CUSTOM_DATA);
            let doc_label = tr(keys::TAB_DOCUMENT);
            let mut tabs: Vec<(usize, &str)> = vec![
                (TILESET_DEF_SUB_TAB, &def_label),
                (MARKING_SUB_TAB, &mark_label),
                (COLLISION_SUB_TAB, &col_label),
                (ANIMATION_SUB_TAB, &anim_label),
                (CUSTOM_DATA_SUB_TAB, &cd_label),
            ];
            if doc_mode == lc_io::DocumentationDisplayMode::TabBar {
                tabs.push((DOCUMENT_SUB_TAB, &doc_label));
            }
            let active = app.tileset_view_state.active_sub_tab;
            if let Some(picked) = crate::shared::ui::dock_tabs::dock_tab_header(
                ui,
                t,
                Id::new("tileset_detail_panel_tabs"),
                active,
                &tabs,
                t.bg,
            ) {
                app.tileset_view_state.set_sub_tab(picked);
            }

            Frame::new()
                .inner_margin(Margin::same(WORKSPACE_PADDING as i8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if doc_mode == lc_io::DocumentationDisplayMode::Dialog {
                        crate::shared::ui::markdown_document::render_documentation_dialog_button(
                            ui,
                            t,
                            &app.tileset_view_state.doc_cache,
                            &mut app.tileset_view_state.doc_scroll,
                            "tileset_document_dialog",
                            "Tileset Documentation",
                            doc("tileset", "overview"),
                        );
                    }

                    let active_tab = app.tileset_view_state.active_sub_tab;
                    if let Some(tab_mode) = TilesetViewState::mode_for_sub_tab(active_tab) {
                        if app.tileset_view_state.active_mode != tab_mode {
                            app.tileset_view_state.active_mode = tab_mode.to_string();
                        }
                    }

                    let sections = sections_for(active_tab);

                    // Content dispatch based on sub-tab with separate id_salt
                    if active_tab == DOCUMENT_SUB_TAB {
                        ui.scope_builder(
                            egui::UiBuilder::new().id_salt("tileset_tab_document"),
                            |ui| {
                                // CommonMarkViewer prepends a 15 px newline before the first heading.
                                // Compensate so the first heading lands at the same y as the TILESET DEF title.
                                ui.add_space(12.0 - 15.0);
                                render_document_page(
                                    ui,
                                    t,
                                    &app.tileset_view_state.doc_cache,
                                    &mut app.tileset_view_state.doc_scroll,
                                    "tileset_document_scroll",
                                    doc("tileset", "overview"),
                                );
                            },
                        );
                    } else {
                        let tab_salt = match active_tab {
                            MARKING_SUB_TAB => "tileset_tab_marking",
                            COLLISION_SUB_TAB => "tileset_tab_collision",
                            ANIMATION_SUB_TAB => "tileset_tab_animation",
                            CUSTOM_DATA_SUB_TAB => "tileset_tab_custom_data",
                            _ => "tileset_tab_definition",
                        };
                        ui.scope_builder(egui::UiBuilder::new().id_salt(tab_salt), |ui| {
                            let mut tex = app.assets.load_texture(ui.ctx(), &tileset.path).ok();

                            // Attributes card is only shown in TILESET DEF; MARKING / COLLISION / ANIMATION
                            // get the full vertical canvas space.
                            if active_tab == TILESET_DEF_SUB_TAB {
                                render_attributes_card(
                                    app,
                                    ui,
                                    t,
                                    tileset,
                                    dialogs.as_ref(),
                                    tex.as_mut(),
                                );
                                ui.add_space(10.0);
                            }

                            // Center area:
                            // - TILESET DEF: preview only (full width, no right panel)
                            // - MARKING / COLLISION / ANIMATION / CUSTOM DATA: resizable right panel + atlas in remaining area
                            let show_tools_panel = false;
                            let mode_card_w = if show_tools_panel { 240.0 } else { 0.0 };
                            let gap = if show_tools_panel {
                                WORKSPACE_PADDING
                            } else {
                                0.0
                            };
                            let atlas_card_w =
                                (ui.available_width() - mode_card_w - gap).max(100.0);

                            let (img_w, img_h) = if let Some(ref tex_handle) = tex {
                                let sz = tex_handle.size();
                                (sz[0] as u32, sz[1] as u32)
                            } else {
                                (0, 0)
                            };

                            let atlas_tooltip = if img_w > 0 && img_h > 0 {
                                let metrics = lc_feature_tileset::compute_tileset_grid(
                                    [img_w, img_h],
                                    tileset.tile_size,
                                    tileset.spacing,
                                    tileset.padding,
                                );
                                format!(
                                    "Atlas {}x{} px, {} x {} tiles ({})",
                                    img_w, img_h, metrics.cols, metrics.rows, metrics.total_tiles
                                )
                            } else if !tileset.path.is_empty() {
                                "Source image file could not be loaded.".to_string()
                            } else {
                                "No image assigned.".to_string()
                            };

                            let header_h = 24.0;
                            let header_gap = 4.0;
                            let card_top = ui.cursor().min.y + header_h + header_gap;
                            let card_bottom = content_rect.max.y;
                            let card_h = (card_bottom - card_top).max(60.0);

                            let mut dummy_collapsed = false;
                            let atlas_selected =
                                app.tileset_view_state.focused_card == Some(TilesetCard::Atlas);
                            let tools_selected = app.tileset_view_state.focused_card
                                == Some(TilesetCard::ToolAttributes);

                            let mut atlas_clicked = false;
                            let mut tools_clicked = false;

                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;

                                ui.allocate_ui(
                                    vec2(atlas_card_w, header_h + header_gap + card_h),
                                    |ui| {
                                        ui.vertical(|ui| {
                                            ui.spacing_mut().item_spacing.y = 0.0;
                                            let atlas_section = SectionContainer::new("TILE ATLAS")
                                                .title_tooltip(Some(&atlas_tooltip))
                                                .use_outline(true)
                                                .use_toggle_collapse(false)
                                                .selected(atlas_selected)
                                                .fill(t.canvas)
                                                .margin(Margin::ZERO)
                                                .header_height(header_h)
                                                .header_gap(header_gap)
                                                .size(vec2(atlas_card_w, card_h));
                                            let atlas_header = atlas_section.show_header(
                                                ui,
                                                t,
                                                &mut dummy_collapsed,
                                                |ui| {
                                                    if active_tab == COLLISION_SUB_TAB {
                                                        ui.add_space(12.0);
                                                        ui.label(
                                                            RichText::new("TOOLS")
                                                                .size(11.0)
                                                                .strong()
                                                                .color(t.accent_ink),
                                                        );
                                                        ui.add_space(10.0);
                                                        render_collision_toolbar(
                                                            app, ui, t, tileset,
                                                        );
                                                    } else if active_tab == ANIMATION_SUB_TAB {
                                                        ui.add_space(12.0);
                                                        ui.label(
                                                            RichText::new("TOOLS")
                                                                .size(11.0)
                                                                .strong()
                                                                .color(t.accent_ink),
                                                        );
                                                        ui.add_space(10.0);
                                                        render_animation_toolbar(
                                                            app, ui, t, tileset,
                                                        );
                                                    }
                                                },
                                            );
                                            let atlas_resp = atlas_section.show_body(
                                                ui,
                                                t,
                                                &atlas_header,
                                                |ui| {
                                                    render_atlas_view(
                                                        app,
                                                        ui,
                                                        t,
                                                        tileset,
                                                        tex.as_ref(),
                                                    );
                                                },
                                            );
                                            atlas_clicked = atlas_resp.clicked_inside;
                                        });
                                    },
                                );

                                if show_tools_panel {
                                    ui.add_space(gap);

                                    ui.allocate_ui(
                                        vec2(mode_card_w, header_h + header_gap + card_h),
                                        |ui| {
                                            ui.vertical(|ui| {
                                                ui.spacing_mut().item_spacing.y = 0.0;
                                                let tools_resp =
                                                    SectionContainer::new("TOOL ATTRIBUTES")
                                                        .use_outline(true)
                                                        .use_toggle_collapse(false)
                                                        .selected(tools_selected)
                                                        .fill(t.panel)
                                                        .margin(Margin::ZERO)
                                                        .header_height(header_h)
                                                        .header_gap(header_gap)
                                                        .size(vec2(mode_card_w, card_h))
                                                        .show(
                                                            ui,
                                                            t,
                                                            &mut dummy_collapsed,
                                                            |_| {},
                                                            |ui| {
                                                                let mut commands = Vec::new();
                                                                render_right_panel(
                                                                    ui,
                                                                    t,
                                                                    tileset,
                                                                    &app.project,
                                                                    app.assets.as_ref(),
                                                                    &mut app.tileset_view_state,
                                                                    &mut commands,
                                                                );
                                                                for cmd in commands {
                                                                    app.execute_command(cmd);
                                                                }
                                                            },
                                                        );
                                                tools_clicked = tools_resp.clicked_inside;
                                            });
                                        },
                                    );
                                }
                            });

                            if atlas_clicked {
                                app.tileset_view_state.focused_card = Some(TilesetCard::Atlas);
                            } else if tools_clicked {
                                app.tileset_view_state.focused_card =
                                    Some(TilesetCard::ToolAttributes);
                            }
                        });
                    }
                });
        });
}
