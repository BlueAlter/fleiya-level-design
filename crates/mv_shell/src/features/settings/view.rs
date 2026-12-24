//! Full-window Settings Workspace (`AppMode::Settings`, Ctrl+6).

use egui::{
    vec2, Align, CornerRadius, CursorIcon, Frame, Layout, Margin, Pos2, Rect, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, Ui,
};
use mv_canvas::icons::paint_icon;
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::{button, hud, ButtonKind};

use super::i18n::{self, keys};
use super::sections::render_category_sections;
use super::state::{SettingsCategory, SettingsViewState, SETTINGS_PANEL_CATEGORIES};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::i18n::tr;
use crate::shared::ui::def_workspace::{def_footer, def_panel_width, DEF_FOOTER_HEIGHT};
use crate::shared::ui::dock_tabs::{panel_header, DOCK_TAB_HEADER_HEIGHT};
use crate::shared::ui::text_field::{text_field, FieldStyle};
use crate::shared::ui::workspace_metrics::{CONTROL_HEIGHT_COMPACT, WORKSPACE_PADDING};
use crate::shared::ui::workspace_dock::{
    handle_scoped_drag_and_drop, render_left_dock_slot, WorkspaceDockGeometry,
};
use mv_ui_api::view::PanelWorkspaceScope;

/// Renders the full Settings Workspace page (`AppMode::Settings`).
pub fn render_settings_view(app: &mut ShellApp, ui: &mut Ui) {
    i18n::register();
    let t = Tokens::get(ui.ctx());
    mv_canvas::theme::apply_form_style(ui, &t);

    let mut state = std::mem::take(&mut app.settings_view_state);
    let show_project_settings =
        app.project_path.is_some() && !app.launcher.opened_settings_from_launcher;
    if !show_project_settings && state.selected_category.is_project() {
        state.selected_category = SettingsCategory::General;
    }

    // The category list is a scoped draggable dock panel, matching the Enums,
    // Entities, Layers, and Tilesets workspaces.
    let full_rect = ui.available_rect_before_wrap();
    let mut layout = state.settings_dock_layout.clone();
    let mut geometry = WorkspaceDockGeometry {
        scope: PanelWorkspaceScope::Settings,
        content_rect: full_rect,
        ..Default::default()
    };
    render_left_dock_slot(
        ui,
        &t,
        &mut layout,
        &mut geometry,
        "settings_mode_left_panel",
        def_panel_width(),
        def_panel_width(),
        440.0,
        |ui, panel_id| {
            if panel_id.as_str() == SETTINGS_PANEL_CATEGORIES {
                render_left_categories(ui, &t, &mut state, show_project_settings);
            }
        },
    );

    egui::CentralPanel::default()
        .frame(Frame::new().fill(t.bg))
        .show(ui, |ui| {
            let full_rect = ui.available_rect_before_wrap();
            let body_bottom = (full_rect.max.y - DEF_FOOTER_HEIGHT).max(full_rect.min.y);

            // The detail page is a bordered panel that sits flush against the
            // workspace edges, matching the enum workspace. The header carries
            // the category title, so the body no longer repeats it.
            let panel_rect =
                Rect::from_min_max(full_rect.min, Pos2::new(full_rect.max.x, body_bottom));
            ui.scope_builder(egui::UiBuilder::new().max_rect(panel_rect), |ui| {
                render_right_content(app, ui, &t, &mut state);
            });

            let footer_rect =
                Rect::from_min_max(Pos2::new(full_rect.min.x, body_bottom), full_rect.max);
            ui.scope_builder(egui::UiBuilder::new().max_rect(footer_rect), |ui| {
                render_footer(app, ui, &t, &mut state);
            });
        });

    handle_scoped_drag_and_drop(ui, &mut layout, &geometry);
    state.settings_dock_layout = layout;
    app.settings_view_state = state;
}

fn render_left_categories(
    ui: &mut Ui,
    t: &Tokens,
    state: &mut SettingsViewState,
    show_project: bool,
) {
    let rect = ui.available_rect_before_wrap();
    let inner = rect.shrink(WORKSPACE_PADDING);
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.set_width(inner.width());
        ui.vertical_centered(|ui| {
            hud(ui, tr(keys::HEADER), t.muted);
        });
        ui.add_space(8.0);

        let _ = text_field(
            ui,
            &mut state.search_query,
            FieldStyle::default()
                .with_hint(tr(keys::SEARCH_HINT))
                .with_height(CONTROL_HEIGHT_COMPACT)
                .with_outline(true),
        );
        ui.add_space(12.0);

        let query_lower = state.search_query.trim().to_lowercase();

        ScrollArea::vertical()
            .id_salt("settings_category_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                hud(ui, tr(keys::GROUP_APPLICATION), t.faint);
                ui.add_space(6.0);
                for cat in SettingsCategory::APPLICATION {
                    if cat.matches_query(&query_lower) {
                        category_row(ui, t, state, cat);
                    }
                }

                if show_project {
                    ui.add_space(12.0);
                    hud(ui, tr(keys::GROUP_PROJECT), t.faint);
                    ui.add_space(6.0);
                    for cat in SettingsCategory::PROJECT {
                        if cat.matches_query(&query_lower) {
                            category_row(ui, t, state, cat);
                        }
                    }
                }
            });
    });
}

fn category_row(ui: &mut Ui, t: &Tokens, state: &mut SettingsViewState, cat: SettingsCategory) {
    let selected = state.selected_category == cat;
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 34.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);

    let (fill, stroke, text_col) = if selected {
        (t.sunken, Stroke::new(1.0, t.accent), t.ink_strong)
    } else if resp.hovered() {
        (t.sunken, t.hairline(), t.ink_strong)
    } else {
        (t.bg, t.hairline(), t.ink)
    };

    ui.painter()
        .rect(rect, CornerRadius::ZERO, fill, stroke, StrokeKind::Inside);
    paint_icon(
        ui.painter(),
        Pos2::new(rect.min.x + 16.0, rect.center().y),
        cat.icon(),
        14.0,
        if selected { t.accent_ink } else { t.muted },
    );
    ui.painter().text(
        Pos2::new(rect.min.x + 32.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        cat.label(),
        egui::FontId::new(13.0, theme::medium_for(ui.ctx())),
        text_col,
    );

    if resp.clicked() {
        state.selected_category = cat;
        state.capturing_shortcut = None;
    }
    ui.add_space(5.0);
}

fn render_right_content(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut SettingsViewState,
) {
    let query_lower = state.search_query.trim().to_lowercase();
    let active_cat = state.selected_category;

    let panel_h = ui.available_height();
    let (header_title, header_subtitle) = if query_lower.is_empty() {
        (
            active_cat.label().to_string(),
            Some(active_cat.description().to_string()),
        )
    } else {
        (
            "Search Results".to_string(),
            Some(state.search_query.trim().to_string()),
        )
    };

    Frame::new()
        .fill(t.bg)
        .stroke(t.hairline())
        .corner_radius(CornerRadius::ZERO)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_min_height((panel_h - 2.0).max(0.0));

            panel_header(
                ui,
                t,
                &header_title,
                header_subtitle.as_deref().filter(|s| !s.is_empty()),
            );

            Frame::new()
                .inner_margin(Margin::same(WORKSPACE_PADDING as i8))
                .show(ui, |ui| {
                    ui.set_min_height(
                        (panel_h - 2.0 - DOCK_TAB_HEADER_HEIGHT - 2.0 * WORKSPACE_PADDING).max(0.0),
                    );
                    ui.set_width(ui.available_width());
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;

                        if let Some(notice) = state.notice.clone() {
                            let mut dismiss = false;
                            Frame::new()
                                .fill(theme::tint(t.accent, 0.12))
                                .stroke(Stroke::new(1.0, t.accent))
                                .corner_radius(CornerRadius::ZERO)
                                .inner_margin(Margin::symmetric(12, 8))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(&notice).color(t.ink_strong));
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| {
                                                if button(ui, "DISMISS", ButtonKind::Ghost, true)
                                                    .clicked()
                                                {
                                                    dismiss = true;
                                                }
                                            },
                                        );
                                    });
                                });
                            if dismiss {
                                state.notice = None;
                            }
                            ui.add_space(10.0);
                        }

                        ScrollArea::vertical()
                            .id_salt(("settings_detail_scroll", active_cat, &query_lower))
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                if query_lower.is_empty() {
                                    render_category_sections(app, ui, t, state, active_cat, "");
                                } else {
                                    let matching: Vec<SettingsCategory> = SettingsCategory::ALL
                                        .iter()
                                        .copied()
                                        .filter(|c| c.matches_query(&query_lower))
                                        .collect();
                                    if matching.is_empty() {
                                        Frame::new()
                                            .fill(t.panel)
                                            .stroke(t.hairline())
                                            .corner_radius(CornerRadius::ZERO)
                                            .inner_margin(Margin::same(16))
                                            .show(ui, |ui| {
                                                ui.set_width(ui.available_width());
                                                ui.label(
                                                    RichText::new(
                                                        "No settings matched your query.",
                                                    )
                                                    .color(t.muted),
                                                );
                                            });
                                    } else {
                                        for cat in matching {
                                            render_category_sections(
                                                app,
                                                ui,
                                                t,
                                                state,
                                                cat,
                                                &query_lower,
                                            );
                                            ui.add_space(14.0);
                                        }
                                    }
                                }
                                ui.add_space(16.0);
                            });
                    });
                });
        });
}

fn render_footer(app: &mut ShellApp, ui: &mut Ui, t: &Tokens, state: &mut SettingsViewState) {
    let left_status = if state.selected_category.is_project() {
        tr(keys::FOOTER_PROJECT)
    } else if app.preferences_path.is_some() {
        tr(keys::FOOTER_SAVED)
    } else {
        tr(keys::FOOTER_MEMORY_ONLY)
    };
    let resettable = state.selected_category.is_resettable();

    def_footer(ui, t, left_status, |ui| {
        if button(
            ui,
            tr(keys::RESET_SECTION),
            ButtonKind::Secondary,
            resettable,
        )
        .clicked()
            && resettable
        {
            reset_active_category(app, ui.ctx(), state);
        }
        if (app.project_path.is_none() || app.launcher.opened_settings_from_launcher)
            && button(ui, "Back to Launcher", ButtonKind::Ghost, true).clicked()
        {
            app.open_launcher();
        }
    });
}

fn reset_active_category(app: &mut ShellApp, ctx: &egui::Context, state: &mut SettingsViewState) {
    if !state.selected_category.is_resettable() {
        return;
    }
    match state.selected_category {
        SettingsCategory::General => {
            app.preferences.general = mv_io::GeneralPreferences::default();
            app.apply_preferences(ctx);
            app.save_preferences();
        }
        SettingsCategory::Appearance => {
            app.preferences.appearance = mv_io::AppearancePreferences::default();
            app.apply_preferences(ctx);
            app.save_preferences();
        }
        SettingsCategory::Canvas => {
            app.preferences.canvas = mv_io::CanvasPreferences::default();
            app.save_preferences();
        }
        SettingsCategory::Keybindings => {
            app.preferences.shortcuts.reset_all();
            app.save_preferences();
            state.capturing_shortcut = None;
        }
        SettingsCategory::System => {
            app.preferences.system = mv_io::SystemPreferences::default();
            app.save_preferences();
        }
        SettingsCategory::ProjectDefaults => {
            let defaults = mv_core::ProjectSettings::default();
            if app.project.settings != defaults {
                app.execute_command(Box::new(mv_core::UpdateProjectSettingsCommand::new(
                    defaults,
                )));
            }
        }
        SettingsCategory::ProjectGeneral
        | SettingsCategory::ProjectContent
        | SettingsCategory::ProjectAdvanced => {}
    }
    state.notice = Some(format!(
        "Reset '{}' to defaults.",
        state.selected_category.label()
    ));
}
