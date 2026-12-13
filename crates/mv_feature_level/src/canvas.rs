//! Canvas host for level documents, providing interactive pan/zoom, grid, layer rendering and tool dispatch.

use egui::{vec2, CursorIcon, Key, PointerButton, Rect, Sense, StrokeKind, Ui};
use glam::IVec2;
use mv_canvas::grid::{draw_grid, selection_rect};
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::floating_window::{floating_window, FloatingWindowState};
use mv_canvas::widgets::primitives::hud;
use mv_core::level::Level;
use mv_ui_api::canvas::{CanvasCtx, CanvasTool, LayerHandler, LayerRenderCtx};
use mv_ui_api::context::EditorCtx;
use mv_ui_api::inspector::InspectorSection;
use mv_ui_api::viewport::Viewport;

/// Transient state for level canvas view, managing viewport and floating properties.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelCanvasState {
    /// 2D coordinate viewport.
    pub viewport: Viewport,
    /// Floating inspector window state.
    pub floating_window: FloatingWindowState,
    /// Whether the floating properties panel is rendered on the canvas (defaults to false).
    pub show_floating_properties: bool,
    /// Whether grid snapping is enabled for tools.
    pub grid_snap: bool,
    /// Whether the visual grid is displayed.
    pub grid_visible: bool,
    /// Whether initial auto-fit has completed.
    pub initialized: bool,
}

impl Default for LevelCanvasState {
    fn default() -> Self {
        Self {
            viewport: Viewport::default(),
            floating_window: FloatingWindowState::default(),
            show_floating_properties: false,
            grid_snap: true,
            grid_visible: true,
            initialized: false,
        }
    }
}

impl LevelCanvasState {
    /// Fits the viewport to frame the given level within `canvas_rect`.
    pub fn fit_to_level(&mut self, level: &Level, canvas_rect: Rect) {
        if canvas_rect.width() <= 0.0 || canvas_rect.height() <= 0.0 {
            return;
        }

        let level_w = (level.size_px.x as f32).max(1.0);
        let level_h = (level.size_px.y as f32).max(1.0);

        let pad_w = (canvas_rect.width() - 64.0).max(32.0);
        let pad_h = (canvas_rect.height() - 64.0).max(32.0);

        let scale_x = pad_w / level_w;
        let scale_y = pad_h / level_h;
        let target_zoom = scale_x.min(scale_y).clamp(self.viewport.min_zoom, 2.0);

        self.viewport.set_zoom(target_zoom);

        // Center level bounding box inside canvas rect
        let level_center_world = glam::vec2(
            level.world_pos.x as f32 + level_w * 0.5,
            level.world_pos.y as f32 + level_h * 0.5,
        );
        let center_offset = (canvas_rect.center() - canvas_rect.min)
            - vec2(level_center_world.x, level_center_world.y) * target_zoom;
        self.viewport.pan = center_offset;
        self.viewport.screen_rect = canvas_rect;
        self.initialized = true;
    }
}

/// Renders the level canvas host.
pub fn render_level_canvas(
    ui: &mut Ui,
    level: &Level,
    state: &mut LevelCanvasState,
    layer_handlers: &[Box<dyn LayerHandler>],
    inspector_sections: &mut [Box<dyn InspectorSection>],
    active_tool: &mut Option<Box<dyn CanvasTool>>,
    cx: &mut EditorCtx,
) {
    let t = Tokens::get(ui.ctx());
    let available_rect = ui.available_rect_before_wrap();
    state.viewport.screen_rect = available_rect;

    if !state.initialized {
        state.fit_to_level(level, available_rect);
    }

    // Allocate interactive canvas surface
    let response = ui.allocate_rect(available_rect, Sense::click_and_drag());
    let painter = ui.painter().with_clip_rect(available_rect);

    // Fill outer workspace well (matches atlas canvas background)
    painter.rect_filled(available_rect, 0.0, t.sunken);

    // 1. Pan & Zoom Input Handling
    let is_space = ui.input(|i| i.key_down(Key::Space));
    let middle_down = response.dragged_by(PointerButton::Middle);
    let primary_drag = response.dragged_by(PointerButton::Primary);
    let is_panning = middle_down || (is_space && primary_drag);

    if is_panning {
        let delta = response.drag_delta();
        state.viewport.pan_by(delta);
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if is_space && response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }

    // Zooming via scroll wheel focused at cursor position
    if response.hovered() {
        let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_y != 0.0 {
            let factor = if scroll_y > 0.0 { 1.15 } else { 1.0 / 1.15 };
            if let Some(mouse_pos) = response.hover_pos() {
                state.viewport.zoom_at(factor, mouse_pos);
            }
        }
    }

    // Keyboard shortcuts for zoom
    if response.hovered() || response.has_focus() {
        if ui.input(|i| i.key_pressed(Key::Equals)) {
            state.viewport.zoom_at(1.2, available_rect.center());
        }
        if ui.input(|i| i.key_pressed(Key::Minus)) {
            state.viewport.zoom_at(1.0 / 1.2, available_rect.center());
        }
        if ui.input(|i| {
            i.key_pressed(Key::Num0) || (i.modifiers.command && i.key_pressed(Key::Num0))
        }) {
            state.viewport.set_zoom(1.0);
        }
    }

    // 2. Draw Level Bounds with theme-matched surface & shadow
    let level_min_world = level.world_pos;
    let level_max_world =
        level.world_pos + IVec2::new(level.size_px.x as i32, level.size_px.y as i32);
    let level_screen_min = state.viewport.world_to_screen(level_min_world);
    let level_screen_max = state.viewport.world_to_screen(level_max_world);
    let level_screen_rect = Rect::from_two_pos(level_screen_min, level_screen_max);
    let clipped_level_rect = level_screen_rect.intersect(available_rect);

    let active_layer_def = cx.active_layer().and_then(|id| cx.project().defs.layer(id));
    let active_grid_size = active_layer_def
        .map(|d| IVec2::new(d.grid_size.x.max(1) as i32, d.grid_size.y.max(1) as i32))
        .unwrap_or_else(|| {
            let dg = cx.project().settings.default_grid_size;
            IVec2::new(dg.x.max(1) as i32, dg.y.max(1) as i32)
        });

    if clipped_level_rect.is_positive() {
        painter.add(theme::shadow(&t).as_shape(level_screen_rect, 0.0));
        let level_surface = theme::mix(t.sunken, t.ink_strong, if t.dark { 0.055 } else { 0.035 });
        painter.rect_filled(clipped_level_rect, 0.0, level_surface);
    }

    // Level border outline
    painter.rect_stroke(
        level_screen_rect,
        0.0,
        egui::Stroke::new(1.5, t.line_strong),
        StrokeKind::Outside,
    );

    // 3. Grid Drawing (strictly inside level bounds, never outside)
    if state.grid_visible && clipped_level_rect.is_positive() {
        draw_grid(
            &painter,
            clipped_level_rect,
            &state.viewport,
            active_grid_size.x.max(1),
            &t,
        );
    }

    // 4. Layer Render Loop with Viewport Culling
    let (vis_min, vis_max) = state.viewport.visible_world_bounds();
    let level_offscreen = level_max_world.x < vis_min.x
        || level_min_world.x > vis_max.x
        || level_max_world.y < vis_min.y
        || level_min_world.y > vis_max.y;

    if !level_offscreen {
        for layer in &level.layers {
            if !layer.visible {
                continue;
            }

            let kind = layer.kind();
            if let Some(handler) = layer_handlers.iter().find(|h| h.kind() == kind) {
                let is_active = cx.active_layer() == Some(layer.def_id);
                let mut layer_ctx = LayerRenderCtx {
                    painter: &painter,
                    viewport: &state.viewport,
                    layer,
                    level,
                    project: cx.project(),
                    selection: cx.selection(),
                    is_active,
                    opacity: 1.0,
                    assets: cx.assets(),
                };
                handler.render(&mut layer_ctx);
            }
        }
    }

    // 4b. Canvas Tile Selection & Hover Indicator
    if let mv_ui_api::selection::Selection::Tiles { layer_id, cells } = cx.selection() {
        if cx.active_layer() == Some(*layer_id) {
            for cell in cells {
                let cell_rect =
                    state
                        .viewport
                        .grid_to_screen(*cell, level.world_pos, active_grid_size);
                selection_rect(&painter, cell_rect, &t);
            }
        }
    }

    // 5. Tool Input Dispatch
    if !is_panning && response.hovered() {
        let pointer_pos = response.hover_pos();
        let world_pos = pointer_pos.map(|p| state.viewport.screen_to_world(p));
        let grid_pos = pointer_pos.map(|p| {
            state
                .viewport
                .screen_to_grid(p, level.world_pos, active_grid_size)
        });

        // Hover tile / brush footprint indicator for tile-based layers
        if let (Some(gpos), Some(layer_def)) = (grid_pos, active_layer_def) {
            if matches!(
                layer_def.kind,
                mv_core::layer::LayerKind::Tiles
                    | mv_core::layer::LayerKind::Auto
                    | mv_core::layer::LayerKind::IntGrid
            ) && gpos.x >= 0
                && gpos.y >= 0
            {
                let (brush_w, brush_h) = if layer_def.kind == mv_core::layer::LayerKind::Tiles
                    && !matches!(
                        cx.active_tool_name(),
                        "Erase" | "Select" | "Eyedropper" | "Picker"
                    ) {
                    if let Some(ts) = cx.tile_selection() {
                        let w = ts.width.max(1) as i32;
                        let h = ((ts.tiles.len() as u32).div_ceil(ts.width.max(1))).max(1) as i32;
                        (w, h)
                    } else {
                        (1, 1)
                    }
                } else {
                    (1, 1)
                };
                let tl = state
                    .viewport
                    .grid_to_screen(gpos, level.world_pos, active_grid_size)
                    .min;
                let br = state
                    .viewport
                    .grid_to_screen(
                        gpos + IVec2::new(brush_w, brush_h),
                        level.world_pos,
                        active_grid_size,
                    )
                    .min;
                let hover_rect = Rect::from_two_pos(tl, br).intersect(clipped_level_rect);
                if hover_rect.is_positive() {
                    if cx.active_tool_name() == "Erase" {
                        painter.rect_filled(hover_rect, 0.0, theme::tint(t.bad, 0.18));
                        painter.rect_stroke(
                            hover_rect,
                            0.0,
                            egui::Stroke::new(1.5, t.bad),
                            StrokeKind::Inside,
                        );
                    } else {
                        let is_paint_tool =
                            !matches!(cx.active_tool_name(), "Select" | "Eyedropper" | "Picker");
                        if is_paint_tool {
                            match layer_def.kind {
                                mv_core::layer::LayerKind::Tiles
                                | mv_core::layer::LayerKind::Auto => {
                                    if let Some(ts_sel) = cx.tile_selection() {
                                        if let Some(ts_def) =
                                            cx.project().defs.tileset(ts_sel.tileset_id)
                                        {
                                            if let Ok(tex) =
                                                cx.assets().load_texture(ui.ctx(), &ts_def.path)
                                            {
                                                let tex_w = tex.size()[0].max(1) as f32;
                                                let tex_h = tex.size()[1].max(1) as f32;
                                                let tile_w = ts_def.tile_size.x.max(1) as f32;
                                                let tile_h = ts_def.tile_size.y.max(1) as f32;
                                                let cols = ((tex.size()[0] as u32
                                                    + ts_def.spacing)
                                                    / (ts_def.tile_size.x.max(1) + ts_def.spacing))
                                                    .max(1);
                                                let sel_w = ts_sel.width.max(1);
                                                for (idx, &tile_id) in
                                                    ts_sel.tiles.iter().enumerate()
                                                {
                                                    let dx = (idx as u32 % sel_w) as i32;
                                                    let dy = (idx as u32 / sel_w) as i32;
                                                    let cell_rect = state
                                                        .viewport
                                                        .grid_to_screen(
                                                            gpos + IVec2::new(dx, dy),
                                                            level.world_pos,
                                                            active_grid_size,
                                                        )
                                                        .intersect(clipped_level_rect);
                                                    if !cell_rect.is_positive() {
                                                        continue;
                                                    }
                                                    let tx = tile_id % cols;
                                                    let ty = tile_id / cols;
                                                    let px_x = ts_def.padding as f32
                                                        + tx as f32
                                                            * (tile_w + ts_def.spacing as f32);
                                                    let px_y = ts_def.padding as f32
                                                        + ty as f32
                                                            * (tile_h + ts_def.spacing as f32);
                                                    let uv = Rect::from_min_max(
                                                        egui::pos2(px_x / tex_w, px_y / tex_h),
                                                        egui::pos2(
                                                            (px_x + tile_w) / tex_w,
                                                            (px_y + tile_h) / tex_h,
                                                        ),
                                                    );
                                                    painter.image(
                                                        tex.id(),
                                                        cell_rect,
                                                        uv,
                                                        egui::Color32::from_white_alpha(160),
                                                    );
                                                }
                                            }
                                        }
                                    }
                                }
                                mv_core::layer::LayerKind::IntGrid => {
                                    if let Some(val) = cx.active_intgrid_value() {
                                        if let Some(ig_val) = layer_def
                                            .int_grid_values
                                            .iter()
                                            .find(|v| v.value == val)
                                        {
                                            let c = ig_val.color;
                                            painter.rect_filled(
                                                hover_rect,
                                                0.0,
                                                egui::Color32::from_rgba_unmultiplied(
                                                    c[0], c[1], c[2], 140,
                                                ),
                                            );
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                        selection_rect(&painter, hover_rect, &t);
                    }
                }
            } else if layer_def.kind == mv_core::layer::LayerKind::Entities
                && gpos.x >= 0
                && gpos.y >= 0
                && !matches!(
                    cx.active_tool_name(),
                    "Erase" | "Select" | "Eyedropper" | "Picker"
                )
            {
                if let Some(entity_def_id) = cx.active_entity_def() {
                    if let Some(entity_def) = cx.project().defs.entity(entity_def_id) {
                        let tl = state
                            .viewport
                            .grid_to_screen(gpos, level.world_pos, active_grid_size)
                            .min;
                        let size_px = egui::vec2(
                            entity_def.size_px.x.max(1) as f32 * state.viewport.zoom,
                            entity_def.size_px.y.max(1) as f32 * state.viewport.zoom,
                        );
                        let preview_rect =
                            Rect::from_min_size(tl, size_px).intersect(clipped_level_rect);
                        if preview_rect.is_positive() {
                            let c = entity_def.color;
                            painter.rect_filled(
                                preview_rect,
                                2.0,
                                egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], 100),
                            );
                            if let (Some(ts_id), Some(tile_rect)) =
                                (entity_def.tileset_id, entity_def.tile_rect)
                            {
                                if let Some(ts_def) = cx.project().defs.tileset(ts_id) {
                                    if let Ok(tex) =
                                        cx.assets().load_texture(ui.ctx(), &ts_def.path)
                                    {
                                        let tex_w = tex.size()[0].max(1) as f32;
                                        let tex_h = tex.size()[1].max(1) as f32;
                                        let uv = Rect::from_min_max(
                                            egui::pos2(
                                                tile_rect.x as f32 / tex_w,
                                                tile_rect.y as f32 / tex_h,
                                            ),
                                            egui::pos2(
                                                (tile_rect.x + tile_rect.w) as f32 / tex_w,
                                                (tile_rect.y + tile_rect.h) as f32 / tex_h,
                                            ),
                                        );
                                        painter.image(
                                            tex.id(),
                                            preview_rect,
                                            uv,
                                            egui::Color32::from_white_alpha(180),
                                        );
                                    }
                                }
                            }
                            painter.rect_stroke(
                                preview_rect,
                                2.0,
                                egui::Stroke::new(1.5, egui::Color32::from_rgb(c[0], c[1], c[2])),
                                StrokeKind::Inside,
                            );
                        }
                    }
                }
            }
        }

        if let Some(tool) = active_tool {
            let mut cv = CanvasCtx {
                viewport: &state.viewport,
                pointer_pos,
                world_pos,
                grid_pos,
                modifiers: ui.input(|i| i.modifiers),
                response: &response,
                active_layer_id: cx.active_layer(),
                active_level_id: level.id,
            };

            tool.on_input(&mut cv, cx);
        }
    }

    // 6. Floating Properties Window (if enabled)
    if state.show_floating_properties {
        render_floating_inspector(ui, available_rect, level, state, inspector_sections, cx);
    }
}

/// Renders the floating properties window hosting applicable inspector sections.
fn render_floating_inspector(
    ui: &mut Ui,
    canvas_rect: Rect,
    level: &Level,
    state: &mut LevelCanvasState,
    inspector_sections: &mut [Box<dyn InspectorSection>],
    cx: &mut EditorCtx,
) {
    let t = Tokens::get(ui.ctx());
    floating_window(
        ui,
        level.id,
        "PROPERTIES",
        canvas_rect,
        &mut state.floating_window,
        |ui| {
            let sel = cx.selection().clone();
            let mut any_rendered = false;

            for section in inspector_sections.iter_mut() {
                if section.applies(&sel) {
                    section.ui(ui, cx, &sel);
                    any_rendered = true;
                }
            }

            if !any_rendered {
                // Fallback: Default level summary properties
                ui.horizontal(|ui| {
                    hud(ui, "LEVEL", t.faint);
                    ui.label(
                        egui::RichText::new(&level.name)
                            .strong()
                            .color(t.ink_strong),
                    );
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    hud(ui, "POSITION", t.faint);
                    ui.label(format!("{}, {}", level.world_pos.x, level.world_pos.y));
                });
                ui.horizontal(|ui| {
                    hud(ui, "SIZE", t.faint);
                    ui.label(format!("{} x {} px", level.size_px.x, level.size_px.y));
                });
                ui.horizontal(|ui| {
                    hud(ui, "DEPTH", t.faint);
                    ui.label(format!("{}", level.world_depth));
                });
                ui.horizontal(|ui| {
                    hud(ui, "LAYERS", t.faint);
                    ui.label(format!("{}", level.layers.len()));
                });
            }
        },
    );
}
