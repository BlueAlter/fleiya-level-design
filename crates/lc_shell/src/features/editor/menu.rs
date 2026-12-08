//! Menu bar rendering and global shortcut handling.

use egui::{RichText, Ui};
use egui_dock::DockState;
use lc_canvas::icons::Icon;
use lc_canvas::theme::{self};
use lc_canvas::widgets::{hud, status_dot};
use lc_core::project::Project;
use lc_io::ShortcutAction;
use lc_ui_api::events::EditorEvent;

use crate::features::editor::app_mode::AppMode;
use crate::features::editor::shell_app::ShellApp;
use crate::features::settings::shortcuts::{actions_in_dispatch_order, to_egui_shortcut};
use crate::shared::ui::icon_button::{icon_button, IconButtonStyle};

/// The clean "SAVED" chip is intentionally hidden from the top bar; the
/// unsaved warning still appears when the project has pending edits.
const SHOW_SAVED_CHIP: bool = false;

/// Handles top-level menu bar rendering.
pub fn render_menu_bar(app: &mut ShellApp, ui: &mut Ui) {
    let t = theme::Tokens::get(ui.ctx());

    egui::Frame::new()
        .fill(t.bg)
        .inner_margin(egui::Margin {
            left: 10,
            right: 0,
            top: 0,
            bottom: 0,
        })
        .show(ui, |ui| {
            let drag_resp = ui.interact(
                ui.max_rect(),
                ui.id().with("header_window_drag"),
                egui::Sense::drag(),
            );
            if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                let controls_left = ui.max_rect().right() - 3.0 * theme::TOP_BAR_H;
                let over_controls = ui
                    .ctx()
                    .input(|i| i.pointer.hover_pos())
                    .is_some_and(|p| p.x >= controls_left);
                if !over_controls {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
            }
            ui.spacing_mut().interact_size.y = theme::TOP_BAR_H;
            egui::MenuBar::new().ui(ui, |ui| {
                // Wordmark: a small accent square plus Archivo display text.
                let (mark, _) = ui.allocate_exact_size(egui::vec2(7.0, 7.0), egui::Sense::hover());
                ui.painter()
                    .rect_filled(mark, egui::CornerRadius::ZERO, t.accent);
                ui.add_space(6.0);
                ui.label(
                    RichText::new("FLEIYA LEVEL DESIGN")
                        .font(egui::FontId::new(16.0, theme::display_for(ui.ctx())))
                        .color(t.ink_strong),
                );
                ui.add_space(12.0);

                menu_button(ui, "FILE", |ui| {
                    if ui.button("New").clicked() {
                        app.project = Project::new("Untitled");
                        app.project_path = None;
                        app.undo_stack.clear();
                        app.open_documents.clear();
                        app.dock_state = DockState::new(Vec::new());
                        app.is_dirty = false;
                        app.status_message = "New project created".to_string();
                        ui.close();
                    }
                    if ui.button("Open...").clicked() {
                        app.request_open_project_dialog();
                        ui.close();
                    }
                    if ui.button("Save (Ctrl+S)").clicked() {
                        app.events.push(EditorEvent::SaveProject);
                        ui.close();
                    }
                    if ui.button("Save As...").clicked() {
                        app.request_save_project_as_dialog();
                        ui.close();
                    }
                });

                menu_button(ui, "WINDOWS", |ui| {
                    if ui.button("Layers Workspace  Ctrl+2").clicked() {
                        app.active_mode = crate::features::editor::app_mode::AppMode::Layers;
                        if app.selected_layer_def.is_none() {
                            app.selected_layer_def = app.project.defs.layers.first().map(|l| l.id);
                        }
                        if let Some(id) = app.selected_layer_def {
                            app.layer_view_state.select_layer(id);
                        }
                        ui.close();
                    }
                    if ui.button("Entities Workspace  Ctrl+3").clicked() {
                        app.active_mode = crate::features::editor::app_mode::AppMode::Entities;
                        if app.selected_entity_def.is_none() {
                            app.selected_entity_def =
                                app.project.defs.entities.first().map(|e| e.id);
                        }
                        if let Some(id) = app.selected_entity_def {
                            app.entity_view_state.select_entity(id);
                        }
                        ui.close();
                    }
                    if ui.button("Tilesets Workspace  Ctrl+4").clicked() {
                        app.active_mode = crate::features::editor::app_mode::AppMode::Tilesets;
                        if app.selected_tileset_def.is_none() {
                            app.selected_tileset_def =
                                app.project.defs.tilesets.first().map(|t| t.id);
                        }
                        if let Some(id) = app.selected_tileset_def {
                            app.tileset_view_state.select_tileset(id);
                        }
                        ui.close();
                    }
                    if ui.button("Enums Workspace  Ctrl+5").clicked() {
                        app.active_mode = AppMode::Enums;
                        ui.close();
                    }
                    if ui.button("Settings Workspace  Ctrl+6").clicked() {
                        app.active_mode = AppMode::Settings;
                        ui.close();
                    }
                    let in_editor = app.active_mode == AppMode::Editor;
                    ui.add_enabled_ui(in_editor, |ui| {
                        if ui
                            .checkbox(&mut app.show_entities_window, "Entities Window")
                            .clicked()
                        {
                            ui.close();
                        }
                        if ui
                            .checkbox(&mut app.show_layer_window, "Layers Window")
                            .clicked()
                        {
                            ui.close();
                        }
                        if !app.dock_layout.closed_panels.is_empty() {
                            ui.separator();
                            let closed = app.dock_layout.closed_panels.clone();
                            for pid in closed {
                                let label = format!("Restore {}", pid.as_str());
                                if ui.button(label).clicked() {
                                    app.dock_layout.restore_panel(
                                        &pid,
                                        crate::features::editor::dock_layout::DockSlotLocation::Right,
                                    );
                                    ui.close();
                                }
                            }
                        }
                        ui.separator();
                        if ui.button("Reset Dock Layout").clicked() {
                            app.dock_layout.reset_default();
                            ui.close();
                        }
                    });
                });

                // Centered workspace title in the top bar (elided if narrow)
                if app.preferences.appearance.show_workspace_titles {
                    let title_text = app.active_mode.workspace_title();
                    let bar_rect = ui.max_rect();
                    let left_bound = ui.cursor().min.x + 8.0;
                    let right_bound = bar_rect.right() - 3.0 * theme::TOP_BAR_H - 12.0;
                    let avail_w = (right_bound - left_bound).max(0.0);
                    if avail_w > 24.0 {
                        let mut job = egui::text::LayoutJob::single_section(
                            title_text.to_owned(),
                            egui::TextFormat {
                                font_id: egui::FontId::new(16.0, theme::display_for(ui.ctx())),
                                color: t.ink_strong,
                                ..Default::default()
                            },
                        );
                        job.wrap = egui::text::TextWrapping {
                            max_width: avail_w,
                            max_rows: 1,
                            break_anywhere: true,
                            overflow_character: Some('…'),
                        };
                        let galley = ui.painter().layout_job(job);
                        let ideal_x = bar_rect.center().x - galley.size().x * 0.5;
                        let clamped_x = ideal_x
                            .max(left_bound)
                            .min((right_bound - galley.size().x).max(left_bound));
                        let title_pos =
                            egui::pos2(clamped_x, bar_rect.center().y - galley.size().y * 0.5);
                        ui.painter().galley(title_pos, galley, t.ink_strong);
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let win_btn_style = IconButtonStyle {
                        corner_radius: egui::CornerRadius::ZERO,
                        ..IconButtonStyle::ghost()
                    };
                    let close_btn_style = IconButtonStyle {
                        corner_radius: egui::CornerRadius::ZERO,
                        ..IconButtonStyle::ghost_danger()
                    };
                    let paint_idle_outline = |ui: &Ui, resp: &egui::Response, draw_right: bool| {
                        if !resp.hovered() && !resp.is_pointer_button_down_on() {
                            let r = resp.rect;
                            let stroke = egui::Stroke::new(1.0, t.line);
                            let painter = ui.painter();
                            // Top
                            painter.line_segment([r.left_top(), r.right_top()], stroke);
                            // Left
                            painter.line_segment([r.left_top(), r.left_bottom()], stroke);
                            // Right (only for Close)
                            if draw_right {
                                painter.line_segment([r.right_top(), r.right_bottom()], stroke);
                            }
                        }
                    };

                    // Window controls: Close, Windowed (Maximize/Restore), Minimize (1:1 full height)
                    let close_resp =
                        icon_button(ui, Icon::Close, theme::TOP_BAR_H, close_btn_style)
                            .on_hover_text("Close");
                    paint_idle_outline(ui, &close_resp, true);
                    if close_resp.clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }

                    let is_maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
                    let win_icon = if is_maximized {
                        Icon::Duplicate
                    } else {
                        Icon::Square
                    };
                    let win_tooltip = if is_maximized { "Restore" } else { "Maximize" };
                    let win_resp = icon_button(ui, win_icon, theme::TOP_BAR_H, win_btn_style)
                        .on_hover_text(win_tooltip);
                    paint_idle_outline(ui, &win_resp, false);
                    if win_resp.clicked() {
                        if is_maximized {
                            ui.ctx()
                                .send_viewport_cmd(egui::ViewportCommand::Maximized(false));
                            if let Some(mon) = ui.input(|i| i.viewport().monitor_size) {
                                ui.ctx()
                                    .send_viewport_cmd(egui::ViewportCommand::InnerSize(mon * 0.6));
                            }
                        } else {
                            ui.ctx()
                                .send_viewport_cmd(egui::ViewportCommand::Maximized(true));
                        }
                    }

                    let min_resp = icon_button(ui, Icon::Remove, theme::TOP_BAR_H, win_btn_style)
                        .on_hover_text("Minimize");
                    paint_idle_outline(ui, &min_resp, false);
                    if min_resp.clicked() {
                        ui.ctx()
                            .send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                    }

                    ui.add_space(8.0);

                    if app.is_dirty() {
                        hud(ui, "UNSAVED", t.warn);
                        ui.add_space(4.0);
                        status_dot(ui, t.warn);
                    } else if SHOW_SAVED_CHIP {
                        hud(ui, "SAVED", t.faint);
                    }
                });
            });
        });
}

/// A menu-bar button in the editor's mono HUD style.
fn menu_button(ui: &mut Ui, text: &str, add: impl FnOnce(&mut Ui)) {
    let label = RichText::new(text)
        .font(egui::FontId::new(
            theme::HUD_SIZE,
            theme::mono_bold_for(ui.ctx()),
        ))
        .color(theme::Tokens::get(ui.ctx()).muted);
    ui.menu_button(label, add);
}

/// Handles application-wide keyboard shortcuts using user-configured bindings.
pub fn handle_global_shortcuts(app: &mut ShellApp, ctx: &egui::Context) {
    if app.active_mode == AppMode::Settings && app.settings_view_state.capturing_shortcut.is_some()
    {
        return;
    }

    let ctrl_2 = egui::KeyboardShortcut::new(egui::Modifiers::CTRL, egui::Key::Num2);
    if ctx.input_mut(|i| i.consume_shortcut(&ctrl_2)) {
        app.active_mode = AppMode::Layers;
        if app.selected_layer_def.is_none() {
            app.selected_layer_def = app.project.defs.layers.first().map(|l| l.id);
        }
        if let Some(id) = app.selected_layer_def {
            app.layer_view_state.select_layer(id);
        }
    }

    let ordered = actions_in_dispatch_order(&app.preferences.shortcuts);
    for (action, binding) in ordered {
        let shortcut = to_egui_shortcut(binding);
        if ctx.input_mut(|i| i.consume_shortcut(&shortcut)) {
            dispatch_shortcut_action(app, action);
        }
    }
}

fn dispatch_shortcut_action(app: &mut ShellApp, action: ShortcutAction) {
    match action {
        ShortcutAction::SaveProject => {
            app.events.push(EditorEvent::SaveProject);
        }
        ShortcutAction::Undo => {
            app.undo();
        }
        ShortcutAction::Redo | ShortcutAction::RedoAlt => {
            app.redo();
        }
        ShortcutAction::ToggleBottomDock => {
            app.dock_layout.toggle_bottom_dock();
        }
        ShortcutAction::WorkspaceEditor => {
            if app.preferences.general.enable_editor_workspace {
                app.active_mode = AppMode::Editor;
            }
        }
        ShortcutAction::WorkspaceEntities => {
            app.active_mode = AppMode::Entities;
            if app.selected_entity_def.is_none() {
                app.selected_entity_def = app.project.defs.entities.first().map(|e| e.id);
            }
            if let Some(id) = app.selected_entity_def {
                app.entity_view_state.select_entity(id);
            }
        }
        ShortcutAction::WorkspaceTilesets => {
            app.active_mode = AppMode::Tilesets;
            if app.selected_tileset_def.is_none() {
                app.selected_tileset_def = app.project.defs.tilesets.first().map(|t| t.id);
            }
            if let Some(id) = app.selected_tileset_def {
                app.tileset_view_state.select_tileset(id);
            }
        }
        ShortcutAction::WorkspaceEnums => {
            app.active_mode = AppMode::Enums;
        }
        ShortcutAction::WorkspaceSettings | ShortcutAction::OpenSettingsAlt => {
            app.active_mode = AppMode::Settings;
        }
    }
}
