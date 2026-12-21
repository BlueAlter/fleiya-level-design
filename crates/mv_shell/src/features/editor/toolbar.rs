//! Top editor toolbar: layer-aware painting tools plus canvas view controls.
//!
//! The toolbar sits above the central document tab bar (between the left and
//! right docks) and replaces the old floating canvas overlay. Tools follow the
//! active layer kind, mirroring LDtk:
//!
//! - Tiles / Auto layers: paint, erase, rectangle, fill, eyedropper, select.
//! - IntGrid layers: paint, erase, rectangle, fill.
//! - Entities layers: place, erase, select.
//!
//! When the centre column is too narrow for every tool, the hidden tools stay
//! reachable through the overflow menu button at the end of the tool group.

use egui::{vec2, Color32, CornerRadius, CursorIcon, Layout, Rect, RichText, Sense, Ui};
use mv_canvas::icons::{paint_icon, Icon};
use mv_canvas::theme::Tokens;
use mv_core::layer::LayerKind;
use mv_ui_api::view::CanvasViewCommand;

use crate::features::editor::shell_app::ShellApp;

/// Height of the central top toolbar (matches [`crate::shared::ui::dock_tabs::DOCK_TAB_HEADER_HEIGHT`]).
pub const TOOLBAR_HEIGHT: f32 = crate::shared::ui::dock_tabs::DOCK_TAB_HEADER_HEIGHT;

/// Renders the central top toolbar.
pub fn render_editor_toolbar(app: &mut ShellApp, ui: &mut Ui) {
    let active_kind = app.resolve_active_document();
    let canvas_view = active_kind
        .and_then(|kind| app.open_documents.get(&kind))
        .and_then(|doc| doc.canvas_view());

    let is_world_mode = active_kind
        .and_then(|kind| app.open_documents.get(&kind))
        .and_then(|doc| doc.as_any())
        .and_then(|a| {
            a.downcast_ref::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>()
        })
        .is_some_and(|u| u.in_world_mode);

    let layer_def = app
        .session
        .active_layer
        .and_then(|id| app.project.defs.layer(id));
    let layer_kind = layer_def.map(|def| def.kind);
    let layer_label = if is_world_mode {
        "World Overview".to_string()
    } else if matches!(
        active_kind,
        Some(mv_core::command::DocKind::IsolatedLevel(_))
    ) {
        layer_def
            .map(|def| format!("{:?} layer: {} (Isolated)", def.kind, def.name))
            .unwrap_or_else(|| "Isolated Level".to_string())
    } else {
        layer_def
            .map(|def| format!("{:?} layer: {}", def.kind, def.name))
            .unwrap_or_else(|| "No active layer".to_string())
    };

    let t = Tokens::get(ui.ctx());
    let bar_rect = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), TOOLBAR_HEIGHT));
    ui.painter()
        .rect_filled(bar_rect, CornerRadius::ZERO, t.panel);
    ui.painter()
        .hline(bar_rect.x_range(), bar_rect.bottom() - 0.5, t.hairline());

    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), TOOLBAR_HEIGHT),
        Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.add_space(8.0);
            let (kind_rect, kind_resp) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
            let (kind_icon, kind_color) = layer_kind_icon(layer_kind, &t);
            paint_icon(
                ui.painter(),
                kind_rect.center(),
                kind_icon,
                14.0,
                kind_color,
            );
            kind_resp.on_hover_text(&layer_label);

            separator(ui, &t);

            if is_world_mode {
                if let Some(kind) = active_kind {
                    if let Some(doc) = app.open_documents.get_mut(&kind) {
                        if let Some(unified) = doc
                            .as_any_mut()
                            .and_then(|a| a.downcast_mut::<crate::features::editor::unified_canvas::UnifiedLevelWorldView>())
                        {
                            if let Some(world) = app.project.world(unified.world_id).cloned() {
                                let grid = mv_feature_world::layout::world_grid(
                                    &world,
                                    app.project.settings.default_grid_size,
                                );
                                let canvas_rect = unified.world_view.state().viewport.screen_rect;
                                let mut cx = mv_ui_api::context::EditorCtx::new(
                                    &app.project,
                                    &app.undo_stack,
                                    &app.session,
                                    &mut app.events,
                                    &mut app.pending_commands,
                                    &*app.assets,
                                );
                                unified.world_view.state_mut().render_mode =
                                    match app.preferences.canvas.world_render_mode {
                                        mv_io::WorldRenderMode::TileColor => {
                                            mv_feature_world::view::WorldRenderMode::TileColor
                                        }
                                        mv_io::WorldRenderMode::IntGrid => {
                                            mv_feature_world::view::WorldRenderMode::IntGrid
                                        }
                                        mv_io::WorldRenderMode::Tiles => {
                                            mv_feature_world::view::WorldRenderMode::Tiles
                                        }
                                    };
                                mv_feature_world::view::render_world_toolbar_controls(
                                    ui,
                                    &world,
                                    unified.world_view.state_mut(),
                                    grid,
                                    canvas_rect,
                                    &mut cx,
                                );
                            }
                        }
                    }
                }
            } else {
                ui.label(RichText::new(&layer_label).small().color(t.muted));
            }

            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(6.0);
                if let Some(view) = canvas_view {
                    if icon_button(
                        ui,
                        Icon::Shape,
                        if view.collisions_visible {
                            "Hide tile collisions"
                        } else {
                            "Show tile collisions"
                        },
                        view.collisions_visible,
                        true,
                        false,
                    )
                    .clicked()
                    {
                        apply_command(app, CanvasViewCommand::ToggleCollisions);
                    }
                    if icon_button(
                        ui,
                        Icon::IntGrid,
                        if view.intgrid_overlay {
                            "Hide IntGrid overlay"
                        } else {
                            "Show IntGrid overlay"
                        },
                        view.intgrid_overlay,
                        true,
                        false,
                    )
                    .clicked()
                    {
                        apply_command(app, CanvasViewCommand::ToggleIntGridOverlay);
                    }
                    if icon_button(
                        ui,
                        Icon::AutoLayer,
                        if view.auto_rules_visible {
                            "Disable all auto rules"
                        } else {
                            "Enable all auto rules"
                        },
                        view.auto_rules_visible,
                        true,
                        false,
                    )
                    .clicked()
                    {
                        apply_command(app, CanvasViewCommand::ToggleAutoRules);
                    }
                    if icon_button(
                        ui,
                        Icon::Snap,
                        if view.grid_snap {
                            "Disable grid snap"
                        } else {
                            "Enable grid snap"
                        },
                        view.grid_snap,
                        true,
                        false,
                    )
                    .clicked()
                    {
                        apply_command(app, CanvasViewCommand::ToggleSnap);
                    }
                    if icon_button(
                        ui,
                        Icon::Grid,
                        if view.grid_visible {
                            "Hide visual grid"
                        } else {
                            "Show visual grid"
                        },
                        view.grid_visible,
                        true,
                        false,
                    )
                    .clicked()
                    {
                        apply_command(app, CanvasViewCommand::ToggleGrid);
                    }
                    if icon_button(ui, Icon::Fit, "Fit level to canvas", false, true, false)
                        .clicked()
                    {
                        apply_command(app, CanvasViewCommand::Fit);
                    }
                    if icon_button(ui, Icon::ZoomIn, "Zoom in (+ key)", false, true, false)
                        .clicked()
                    {
                        apply_command(app, CanvasViewCommand::ZoomIn);
                    }
                    hud_label(ui, &format!("{:.0}%", view.zoom * 100.0), &t);
                    if icon_button(ui, Icon::ZoomOut, "Zoom out (- key)", false, true, false)
                        .clicked()
                    {
                        apply_command(app, CanvasViewCommand::ZoomOut);
                    }
                } else {
                    ui.label(RichText::new("NO LEVEL CANVAS").size(10.0).color(t.faint));
                }
            });
        },
    );
}

fn apply_command(app: &mut ShellApp, command: CanvasViewCommand) {
    let Some(kind) = app.resolve_active_document() else {
        return;
    };
    let is_toggle = matches!(
        command,
        CanvasViewCommand::ToggleGrid
            | CanvasViewCommand::ToggleSnap
            | CanvasViewCommand::ToggleIntGridOverlay
            | CanvasViewCommand::ToggleCollisions
            | CanvasViewCommand::ToggleAutoRules
    );
    if let Some(doc) = app.open_documents.get_mut(&kind) {
        doc.handle_canvas_command(command, &app.project);
        if is_toggle {
            if let Some(info) = doc.canvas_view() {
                app.preferences.canvas.show_grid_by_default = info.grid_visible;
                app.preferences.canvas.snap_to_grid_by_default = info.grid_snap;
                app.preferences.canvas.show_intgrid_overlay = info.intgrid_overlay;
                app.preferences.canvas.show_collisions = info.collisions_visible;
                app.preferences.canvas.show_auto_rules = info.auto_rules_visible;
            }
        }
    }
    if is_toggle {
        app.save_preferences();
        // Sync the toggled state to every other open document so switching tabs never resets it.
        for (&other_kind, doc) in app.open_documents.iter_mut() {
            if other_kind == kind {
                continue;
            }
            if let Some(info) = doc.canvas_view() {
                match command {
                    CanvasViewCommand::ToggleGrid
                        if info.grid_visible != app.preferences.canvas.show_grid_by_default =>
                    {
                        doc.handle_canvas_command(command, &app.project);
                    }
                    CanvasViewCommand::ToggleSnap
                        if info.grid_snap != app.preferences.canvas.snap_to_grid_by_default =>
                    {
                        doc.handle_canvas_command(command, &app.project);
                    }
                    CanvasViewCommand::ToggleIntGridOverlay
                        if info.intgrid_overlay != app.preferences.canvas.show_intgrid_overlay =>
                    {
                        doc.handle_canvas_command(command, &app.project);
                    }
                    CanvasViewCommand::ToggleCollisions
                        if info.collisions_visible != app.preferences.canvas.show_collisions =>
                    {
                        doc.handle_canvas_command(command, &app.project);
                    }
                    CanvasViewCommand::ToggleAutoRules
                        if info.auto_rules_visible != app.preferences.canvas.show_auto_rules =>
                    {
                        doc.handle_canvas_command(command, &app.project);
                    }
                    _ => {}
                }
            }
        }
    }
}

fn layer_kind_icon(kind: Option<LayerKind>, t: &Tokens) -> (Icon, Color32) {
    match kind {
        Some(LayerKind::Tiles) => (
            Icon::Tiles,
            mv_feature_layers::kind_icons::layer_kind_color(LayerKind::Tiles),
        ),
        Some(LayerKind::IntGrid) => (
            Icon::IntGrid,
            mv_feature_layers::kind_icons::layer_kind_color(LayerKind::IntGrid),
        ),
        Some(LayerKind::Entities) => (
            Icon::Entity,
            mv_feature_layers::kind_icons::layer_kind_color(LayerKind::Entities),
        ),
        Some(LayerKind::Auto) => (
            Icon::AutoLayer,
            mv_feature_layers::kind_icons::layer_kind_color(LayerKind::Auto),
        ),
        None => (Icon::Layer, t.faint),
    }
}

fn separator(ui: &mut Ui, t: &Tokens) {
    let (rect, _) = ui.allocate_exact_size(vec2(9.0, 20.0), Sense::hover());
    ui.painter()
        .vline(rect.center().x, rect.y_range(), t.hairline());
}

fn hud_label(ui: &mut Ui, text: &str, t: &Tokens) {
    ui.label(
        RichText::new(text)
            .size(10.5)
            .monospace()
            .color(t.ink_strong),
    );
}

fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    tooltip: &str,
    active: bool,
    enabled: bool,
    tool: bool,
) -> egui::Response {
    let t = Tokens::get(ui.ctx());
    let size = if tool { 26.0 } else { 24.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(size, 24.0), Sense::click());
    let hovered = enabled && resp.hovered();
    let fill = if active {
        mv_canvas::theme::tint(t.accent, 0.16)
    } else if hovered {
        t.sunken
    } else {
        Color32::TRANSPARENT
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
    }
    let color = if !enabled {
        t.faint
    } else if active {
        t.accent_ink
    } else if hovered {
        t.ink_strong
    } else {
        t.muted
    };
    paint_icon(ui.painter(), rect.center(), icon, 14.0, color);

    if enabled {
        resp.on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(tooltip)
    } else {
        resp.on_hover_text(tooltip)
    }
}
