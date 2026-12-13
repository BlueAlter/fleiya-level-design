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
use crate::shared::ui::context_menu::{show_context_menu, MenuAnchor, MenuItem};

/// Height of the central top toolbar (matches [`crate::shared::ui::dock_tabs::DOCK_TAB_HEADER_HEIGHT`]).
pub const TOOLBAR_HEIGHT: f32 = crate::shared::ui::dock_tabs::DOCK_TAB_HEADER_HEIGHT;
/// Width reserved per tool button (button plus spacing).
const TOOL_SLOT_WIDTH: f32 = 30.0;
/// Width of the overflow button.
const OVERFLOW_WIDTH: f32 = 30.0;
/// Width reserved for the zoom / grid / snap view controls.
const VIEW_CONTROLS_WIDTH: f32 = 202.0;

/// One tool button displayed by the editor toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ToolSpec {
    /// Phosphor icon shown on the button.
    pub icon: Icon,
    /// Tool name stored in [`mv_ui_api::session::SessionState::active_tool_name`].
    pub tool: &'static str,
    /// Hover tooltip.
    pub tooltip: &'static str,
}

const TILES_TOOLS: &[ToolSpec] = &[
    ToolSpec {
        icon: Icon::Brush,
        tool: "Paint",
        tooltip: "Paint / stamp tiles (B)",
    },
    ToolSpec {
        icon: Icon::Eraser,
        tool: "Erase",
        tooltip: "Erase tiles (E)",
    },
    ToolSpec {
        icon: Icon::Rectangle,
        tool: "Rectangle",
        tooltip: "Rectangle fill (R)",
    },
    ToolSpec {
        icon: Icon::Bucket,
        tool: "Fill",
        tooltip: "Flood fill (F)",
    },
    ToolSpec {
        icon: Icon::Picker,
        tool: "Eyedropper",
        tooltip: "Pick a tile from the canvas (I)",
    },
    ToolSpec {
        icon: Icon::Cursor,
        tool: "Select",
        tooltip: "Select a canvas region for copy/paste",
    },
];

const INTGRID_TOOLS: &[ToolSpec] = &[
    ToolSpec {
        icon: Icon::Brush,
        tool: "Paint",
        tooltip: "Paint IntGrid values (B)",
    },
    ToolSpec {
        icon: Icon::Eraser,
        tool: "Erase",
        tooltip: "Erase IntGrid values (E)",
    },
    ToolSpec {
        icon: Icon::Rectangle,
        tool: "Rectangle",
        tooltip: "Rectangle fill (R)",
    },
    ToolSpec {
        icon: Icon::Bucket,
        tool: "Fill",
        tooltip: "Flood fill (F)",
    },
];

const ENTITY_TOOLS: &[ToolSpec] = &[
    ToolSpec {
        icon: Icon::Brush,
        tool: "Paint",
        tooltip: "Place the selected entity (B)",
    },
    ToolSpec {
        icon: Icon::Eraser,
        tool: "Erase",
        tooltip: "Erase entities (E)",
    },
    ToolSpec {
        icon: Icon::Cursor,
        tool: "Select",
        tooltip: "Select entities on the canvas",
    },
];

/// Returns the toolbar tools for the active layer kind.
pub fn tools_for_kind(kind: Option<LayerKind>) -> &'static [ToolSpec] {
    match kind {
        Some(LayerKind::IntGrid) => INTGRID_TOOLS,
        Some(LayerKind::Entities) => ENTITY_TOOLS,
        Some(LayerKind::Tiles) | Some(LayerKind::Auto) | None => TILES_TOOLS,
    }
}

/// Number of tools that fit before the overflow button has to be shown.
pub fn visible_tool_count(total: usize, available_width: f32) -> usize {
    let slots = (available_width.max(0.0) / TOOL_SLOT_WIDTH).floor() as usize;
    slots.min(total)
}

/// Renders the central top toolbar.
pub fn render_editor_toolbar(app: &mut ShellApp, ui: &mut Ui) {
    let active_kind = app.resolve_active_document();
    let canvas_view = active_kind
        .and_then(|kind| app.open_documents.get(&kind))
        .and_then(|doc| doc.canvas_view());

    let layer_def = app
        .session
        .active_layer
        .and_then(|id| app.project.defs.layer(id));
    let layer_kind = layer_def.map(|def| def.kind);
    let layer_label = layer_def
        .map(|def| format!("{:?} layer: {}", def.kind, def.name))
        .unwrap_or_else(|| "No active layer".to_string());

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

            let tools = tools_for_kind(layer_kind);
            let view_reserve = if canvas_view.is_some() {
                VIEW_CONTROLS_WIDTH + 6.0
            } else {
                0.0
            };
            let tool_budget = (ui.available_width() - view_reserve).max(0.0);
            let visible = visible_tool_count(tools.len(), tool_budget - OVERFLOW_WIDTH);
            let has_overflow = visible < tools.len();
            let visible = if has_overflow {
                visible_tool_count(tools.len(), tool_budget - OVERFLOW_WIDTH)
            } else {
                tools.len()
            };
            let active_tool = app.session.active_tool_name.clone();

            for spec in tools.iter().take(visible) {
                if tool_button(
                    ui,
                    spec.icon,
                    active_tool == spec.tool,
                    spec.tooltip,
                    canvas_view.is_some(),
                )
                .clicked()
                {
                    app.events
                        .push(mv_ui_api::events::EditorEvent::SetActiveTool(
                            spec.tool.to_string(),
                        ));
                }
            }

            if has_overflow {
                let hidden: Vec<ToolSpec> = tools.iter().skip(visible).copied().collect();
                let resp = icon_button(ui, Icon::DotsThree, "More tools", false, true, false);
                let items: Vec<MenuItem<usize>> = hidden
                    .iter()
                    .enumerate()
                    .map(|(idx, spec)| MenuItem::action(idx, spec.tool, spec.icon))
                    .collect();
                if let Some(idx) = show_context_menu(ui, MenuAnchor::button(&resp), &items) {
                    if let Some(spec) = hidden.get(idx) {
                        app.events
                            .push(mv_ui_api::events::EditorEvent::SetActiveTool(
                                spec.tool.to_string(),
                            ));
                    }
                }
            }

            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(6.0);
                if let Some(view) = canvas_view {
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
    if let Some(doc) = app.open_documents.get_mut(&kind) {
        doc.handle_canvas_command(command, &app.project);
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

fn tool_button(
    ui: &mut Ui,
    icon: Icon,
    active: bool,
    tooltip: &str,
    enabled: bool,
) -> egui::Response {
    icon_button(ui, icon, tooltip, active, enabled, true)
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
