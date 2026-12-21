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
    pub intgrid_overlay: bool,
    pub collisions_visible: bool,
    pub auto_rules_visible: bool,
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
            intgrid_overlay: true,
            collisions_visible: false,
            auto_rules_visible: true,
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

    // 2. Draw Neighbor Levels (same world & same world_depth, dimmed like LDtk)
    let mut clicked_neighbor: Option<mv_core::id::LevelId> = None;
    let mut pointer_over_neighbor = false;
    let active_min = state.viewport.world_to_screen(level.world_pos);
    let active_max = state.viewport.world_to_screen(
        level.world_pos + IVec2::new(level.size_px.x as i32, level.size_px.y as i32),
    );
    let active_rect = Rect::from_two_pos(active_min, active_max);
    let active_ref_pick = cx
        .pick_mode()
        .and_then(|pm| crate::ref_pick_overlay::resolve_active_ref_pick(cx.project(), pm));
    let is_entity_ref_pick = matches!(active_ref_pick, Some(Ok(_)));
    if matches!(active_ref_pick, Some(Err(()))) {
        cx.emit(mv_ui_api::events::EditorEvent::SetCanvasPickMode(None));
        cx.status("Source entity no longer exists");
    }

    let pointer_activated = (response.double_clicked()
        || (is_entity_ref_pick && response.clicked_by(egui::PointerButton::Primary)))
        && !is_panning;
    let pointer_pos = response
        .interact_pointer_pos()
        .or_else(|| ui.ctx().input(|i| i.pointer.interact_pos()));
    let active_world = cx.project().level_and_world(level.id).map(|(w, _)| w);
    for neighbor in neighbor_levels(cx.project(), level) {
        let n_min = state.viewport.world_to_screen(neighbor.world_pos);
        let n_max = state.viewport.world_to_screen(
            neighbor.world_pos + IVec2::new(neighbor.size_px.x as i32, neighbor.size_px.y as i32),
        );
        let n_rect = Rect::from_two_pos(n_min, n_max);
        let n_clipped = n_rect.intersect(available_rect);
        if !n_clipped.is_positive() {
            continue;
        }
        let n_surface = theme::mix(t.sunken, t.ink_strong, if t.dark { 0.03 } else { 0.02 });
        painter.rect_filled(n_clipped, 0.0, n_surface);
        let n_painter = painter.with_clip_rect(n_clipped);
        for layer_inst in neighbor.layers.iter().rev() {
            if !layer_inst.visible {
                continue;
            }
            if let Some(def) = cx.project().defs.layer(layer_inst.def_id) {
                if !active_world
                    .is_none_or(|w| w.layer_renders_in_world(def, &cx.project().defs.layers))
                {
                    continue;
                }
            }
            for handler in layer_handlers {
                if handler.kind() == layer_inst.kind() {
                    let mut layer_ctx = LayerRenderCtx {
                        painter: &n_painter,
                        viewport: &state.viewport,
                        layer: layer_inst,
                        level: neighbor,
                        project: cx.project(),
                        selection: cx.selection(),
                        is_active: false,
                        show_intgrid_overlay: false,
                        show_collisions: false,
                        show_auto_rules: state.auto_rules_visible,
                        erased_cells: None,
                        opacity: (layer_inst.opacity * 0.45).clamp(0.0, 1.0),
                        assets: cx.assets(),
                    };
                    handler.render(&mut layer_ctx);
                }
            }
        }
        // Dim neighbor level so the active level remains clearly in focus.
        painter.rect_filled(n_clipped, 0.0, t.sunken.gamma_multiply(0.55));
        painter.rect_stroke(n_rect, 0.0, t.hairline(), egui::StrokeKind::Inside);
        let neighbor_label = if let Some(Ok(ref pick)) = active_ref_pick {
            let n = crate::ref_pick_overlay::count_candidates_in_level(
                cx.project(),
                neighbor,
                pick.owner_def_id,
                pick.field_def.as_ref(),
            );
            if n > 0 {
                format!(
                    "{} \u{00b7} {n} candidate{}",
                    neighbor.name,
                    if n == 1 { "" } else { "s" }
                )
            } else {
                neighbor.name.clone()
            }
        } else {
            neighbor.name.clone()
        };
        painter.text(
            n_rect.min + vec2(6.0, 4.0),
            egui::Align2::LEFT_TOP,
            neighbor_label,
            egui::FontId::proportional(11.0),
            t.muted,
        );
        if let Some(pos) = pointer_pos {
            if n_clipped.contains(pos) && !active_rect.contains(pos) {
                pointer_over_neighbor = true;
                if pointer_activated {
                    clicked_neighbor = Some(neighbor.id);
                }
            }
        }
    }

    if let Some(nid) = clicked_neighbor {
        cx.emit(mv_ui_api::events::EditorEvent::OpenDocument(
            mv_core::command::DocKind::Level(nid),
        ));
    }

    // 3. Draw Active Level Bounds with theme-matched surface & shadow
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
        painter.rect_stroke(
            level_screen_rect,
            0.0,
            egui::Stroke::new(2.0, t.accent),
            egui::StrokeKind::Outside,
        );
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

    // 3. Layer Render Loop with Viewport Culling
    let (vis_min, vis_max) = state.viewport.visible_world_bounds();
    let level_offscreen = level_max_world.x < vis_min.x
        || level_min_world.x > vis_max.x
        || level_max_world.y < vis_min.y
        || level_min_world.y > vis_max.y;

    if !level_offscreen {
        let active_world = cx.project().level_and_world(level.id).map(|(w, _)| w);
        let erased_above = if state.auto_rules_visible {
            compute_erased_above_map(level, cx.project(), active_world)
        } else {
            std::collections::HashMap::new()
        };
        // Render layers in `defs.layers` bottom-to-top order (`rev()`) so the topmost
        // layer in the Layers panel always renders on top of lower layers (including
        // `Auto` layers interleaved with `IntGrid` / `Tiles` / `Entities` layers).
        for def in cx.project().defs.layers.iter().rev() {
            if !active_world
                .is_none_or(|w| w.layer_renders_in_world(def, &cx.project().defs.layers))
            {
                continue;
            }
            let virtual_auto;
            let layer: &mv_core::layer::LayerInstance = if let Some(inst) = level.layer(def.id) {
                inst
            } else if def.kind == mv_core::layer::LayerKind::Auto {
                virtual_auto =
                    mv_core::layer::LayerInstance::new(def.id, mv_core::layer::LayerData::Auto);
                &virtual_auto
            } else {
                continue;
            };

            if !layer.visible {
                continue;
            }

            let kind = layer.kind();
            if let Some(handler) = layer_handlers.iter().find(|h| h.kind() == kind) {
                let is_active = cx.active_layer() == Some(layer.def_id);
                let mut offset_level;
                let render_level = if layer.px_offset != IVec2::ZERO {
                    offset_level = level.clone();
                    offset_level.world_pos += layer.px_offset;
                    &offset_level
                } else {
                    level
                };
                let mut layer_ctx = LayerRenderCtx {
                    painter: &painter,
                    viewport: &state.viewport,
                    layer,
                    level: render_level,
                    project: cx.project(),
                    selection: cx.selection(),
                    is_active,
                    show_intgrid_overlay: state.intgrid_overlay,
                    show_collisions: state.collisions_visible,
                    show_auto_rules: state.auto_rules_visible,
                    erased_cells: erased_above.get(&def.id),
                    opacity: layer.opacity.clamp(0.0, 1.0),
                    assets: cx.assets(),
                };
                handler.render(&mut layer_ctx);
            }
        }
    }

    // 4. Grid Drawing (always on top of tiles, strictly inside level bounds)
    if state.grid_visible && clipped_level_rect.is_positive() {
        draw_grid(
            &painter,
            clipped_level_rect,
            &state.viewport,
            active_grid_size.x.max(1),
            &t,
        );
    }

    // 4a. Level custom field overlays & smart-color border
    if !level_offscreen {
        if let Some(smart_col) = mv_canvas::field_overlays::level_smart_color(cx.project(), level) {
            painter.rect_stroke(
                level_screen_rect,
                0.0,
                egui::Stroke::new(2.0, smart_col),
                egui::StrokeKind::Inside,
            );
        }
        mv_canvas::field_overlays::render_level_field_overlays(
            &painter,
            cx.project(),
            cx.assets(),
            level,
            level_screen_rect,
            state.viewport.zoom,
            1.0,
            false,
        );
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

    // 5. Tool Input Dispatch & Overlay
    if !is_panning
        && (response.hovered()
            || response.dragged_by(PointerButton::Primary)
            || response.dragged_by(PointerButton::Secondary))
    {
        let pointer_pos = response
            .hover_pos()
            .or_else(|| ui.input(|i| i.pointer.latest_pos()));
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
                let secondary_down = ui.input(|i| i.pointer.secondary_down());
                let modifiers = ui.input(|i| i.modifiers);
                let is_select_mode = modifiers.command && modifiers.shift;
                let is_pick_mode = modifiers.alt && !modifiers.command && !modifiers.shift;
                if is_pick_mode {
                    ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                }

                let (brush_w, brush_h) = if layer_def.kind == mv_core::layer::LayerKind::Tiles
                    && !secondary_down
                    && !is_select_mode
                    && !is_pick_mode
                {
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
                    if secondary_down {
                        painter.rect_filled(hover_rect, 0.0, theme::tint(t.bad, 0.18));
                        painter.rect_stroke(
                            hover_rect,
                            0.0,
                            egui::Stroke::new(1.5, t.bad),
                            StrokeKind::Inside,
                        );
                    } else if is_select_mode {
                        painter.rect_filled(hover_rect, 0.0, theme::tint(t.accent, 0.14));
                        painter.rect_stroke(
                            hover_rect,
                            0.0,
                            egui::Stroke::new(1.5, t.accent),
                            StrokeKind::Inside,
                        );
                    } else if !is_pick_mode {
                        let is_paint_tool = true;
                        if is_paint_tool {
                            match layer_def.kind {
                                mv_core::layer::LayerKind::Tiles => {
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
                                mv_core::layer::LayerKind::IntGrid
                                | mv_core::layer::LayerKind::Auto => {
                                    let source_def =
                                        if layer_def.kind == mv_core::layer::LayerKind::Auto {
                                            layer_def
                                                .auto_source_layer_def_id
                                                .and_then(|sid| cx.project().defs.layer(sid))
                                        } else {
                                            Some(layer_def)
                                        };
                                    if let (Some(val), Some(src_def)) =
                                        (cx.active_intgrid_value(), source_def)
                                    {
                                        if let Some(ig_val) =
                                            src_def.int_grid_values.iter().find(|v| v.value == val)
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
                grid_snap: state.grid_snap,
            };

            tool.render_overlay(&painter, &cv, cx, clipped_level_rect);
            if !pointer_over_neighbor && !is_entity_ref_pick {
                tool.on_input(&mut cv, cx);
            }
        }
    }

    // 5b. Cross-level EntityRef pick overlay & banner (works with any active tool/layer)
    if let Some(Ok(ref pick)) = active_ref_pick {
        let primary_clicked = response.clicked_by(egui::PointerButton::Primary) && !is_panning;
        crate::ref_pick_overlay::render_entity_ref_pick_overlay(
            ui,
            &painter,
            &state.viewport,
            level,
            available_rect,
            pointer_pos,
            pointer_over_neighbor,
            primary_clicked,
            pick,
            cx,
            &t,
        );
        crate::ref_pick_overlay::render_entity_ref_pick_banner(
            ui,
            available_rect,
            Some(level.id),
            pick,
            cx,
            &t,
        );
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

/// Returns all sibling levels in the same world and at the same `world_depth` as `active`.
pub fn neighbor_levels<'a>(
    project: &'a mv_core::project::Project,
    active: &Level,
) -> Vec<&'a Level> {
    let Some(world) = project
        .worlds
        .iter()
        .find(|w| w.levels.iter().any(|l| l.id == active.id))
    else {
        return Vec::new();
    };
    world
        .levels
        .iter()
        .filter(|l| l.id != active.id && l.world_depth == active.world_depth)
        .collect()
}

/// Computes, for each layer in `project.defs.layers`, the set of grid cells `(x, y)` erased
/// by **higher** visible layers whose active auto-rules have `erase_rules_below == true`.
///
/// Results are cached per `LevelId` using a content fingerprint so large levels do not
/// re-evaluate auto-rules every frame when nothing changed.
fn compute_erased_above_map(
    level: &Level,
    project: &mv_core::project::Project,
    active_world: Option<&mv_core::world::World>,
) -> std::collections::HashMap<mv_core::id::LayerDefId, std::collections::HashSet<(i32, i32)>> {
    use std::cell::RefCell;
    use std::collections::{hash_map::DefaultHasher, HashMap, HashSet};
    use std::hash::{Hash, Hasher};

    use mv_core::auto_rules_eval::evaluate_auto_rules_with_excludes;
    use mv_core::layer::{LayerData, LayerKind};

    type ErasedMap = HashMap<mv_core::id::LayerDefId, HashSet<(i32, i32)>>;
    thread_local! {
        static ERASED_CACHE: RefCell<HashMap<mv_core::id::LevelId, (u64, ErasedMap)>> =
            RefCell::new(HashMap::new());
    }

    let any_erase = project.defs.layers.iter().any(|d| {
        d.layer_has_auto_rules()
            && d.auto_rule_groups
                .iter()
                .filter(|g| g.active)
                .flat_map(|g| &g.rules)
                .any(|r| r.active && r.erase_rules_below)
    });
    if !any_erase {
        return HashMap::new();
    }

    // Build a fast fingerprint covering layer order, visibility, seeds, grids, and erase flags.
    let mut fp_hasher = DefaultHasher::new();
    level.id.hash(&mut fp_hasher);
    level.biome.hash(&mut fp_hasher);
    for def in &project.defs.layers {
        def.id.hash(&mut fp_hasher);
        active_world
            .is_none_or(|w| w.layer_renders_in_world(def, &project.defs.layers))
            .hash(&mut fp_hasher);
        if let Some(inst) = level.layer(def.id) {
            inst.visible.hash(&mut fp_hasher);
            inst.auto_seed.hash(&mut fp_hasher);
            if let LayerData::IntGrid(ref g) = inst.data {
                g.width().hash(&mut fp_hasher);
                g.height().hash(&mut fp_hasher);
                for y in 0..g.height() {
                    for x in 0..g.width() {
                        g.get(x, y).hash(&mut fp_hasher);
                    }
                }
            }
        }
        let has_erase = def
            .auto_rule_groups
            .iter()
            .filter(|g| g.active)
            .flat_map(|g| &g.rules)
            .any(|r| r.active && r.erase_rules_below);
        has_erase.hash(&mut fp_hasher);
        if has_erase {
            for g in &def.auto_rule_groups {
                g.id.hash(&mut fp_hasher);
                g.active.hash(&mut fp_hasher);
                for r in &g.rules {
                    r.id.hash(&mut fp_hasher);
                    r.active.hash(&mut fp_hasher);
                    r.erase_rules_below.hash(&mut fp_hasher);
                    r.pattern.hash(&mut fp_hasher);
                    r.exclude_pattern.hash(&mut fp_hasher);
                    r.size.hash(&mut fp_hasher);
                    r.chance.to_bits().hash(&mut fp_hasher);
                    r.break_on_match.hash(&mut fp_hasher);
                    r.flip_x.hash(&mut fp_hasher);
                    r.flip_y.hash(&mut fp_hasher);
                    r.x_modulo.hash(&mut fp_hasher);
                    r.y_modulo.hash(&mut fp_hasher);
                    r.x_offset.hash(&mut fp_hasher);
                    r.y_offset.hash(&mut fp_hasher);
                    r.tile_rects.hash(&mut fp_hasher);
                    r.tile_mode.hash(&mut fp_hasher);
                    r.pivot_x.to_bits().hash(&mut fp_hasher);
                    r.pivot_y.to_bits().hash(&mut fp_hasher);
                    r.out_of_bounds_value.hash(&mut fp_hasher);
                    r.perlin_active.hash(&mut fp_hasher);
                    r.perlin_seed.hash(&mut fp_hasher);
                    r.perlin_scale.to_bits().hash(&mut fp_hasher);
                    r.perlin_octaves.hash(&mut fp_hasher);
                }
            }
            for ex in &def.exclude_tiles {
                ex.uid.hash(&mut fp_hasher);
                ex.tiles.hash(&mut fp_hasher);
            }
        }
    }
    let fingerprint = fp_hasher.finish();

    if let Some(hit) = ERASED_CACHE.with(|cache| {
        cache
            .borrow()
            .get(&level.id)
            .filter(|(fp, _)| *fp == fingerprint)
            .map(|(_, map)| map.clone())
    }) {
        return hit;
    }

    let mut cumulative: HashSet<(i32, i32)> = HashSet::new();
    let mut out: ErasedMap = HashMap::new();

    // `defs.layers` is ordered top-to-bottom.
    for def in &project.defs.layers {
        if !cumulative.is_empty() {
            out.insert(def.id, cumulative.clone());
        }
        if !active_world.is_none_or(|w| w.layer_renders_in_world(def, &project.defs.layers)) {
            continue;
        }
        let Some(inst) = level.layer(def.id) else {
            continue;
        };
        if !inst.visible || !def.layer_has_auto_rules() {
            continue;
        }
        let erase_rule_ids: HashSet<mv_core::id::AutoRuleId> = def
            .auto_rule_groups
            .iter()
            .filter(|g| g.active)
            .flat_map(|g| &g.rules)
            .filter(|r| r.active && r.erase_rules_below)
            .map(|r| r.id)
            .collect();
        if erase_rule_ids.is_empty() {
            continue;
        }

        let (src_grid, src_vals) = if def.kind == LayerKind::Auto {
            let Some(src_id) = def.auto_source_layer_def_id else {
                continue;
            };
            let Some(src_def) = project.defs.layers.iter().find(|l| l.id == src_id) else {
                continue;
            };
            let Some(src_inst) = level.layer(src_id) else {
                continue;
            };
            let LayerData::IntGrid(ref g) = src_inst.data else {
                continue;
            };
            (g, src_def.int_grid_values.as_slice())
        } else {
            let LayerData::IntGrid(ref g) = inst.data else {
                continue;
            };
            (g, def.int_grid_values.as_slice())
        };

        let mut hasher = DefaultHasher::new();
        level.id.hash(&mut hasher);
        def.id.hash(&mut hasher);
        let seed = hasher
            .finish()
            .wrapping_add(inst.auto_seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let biomes: Vec<String> = level.biome.iter().cloned().collect();
        let tiles = evaluate_auto_rules_with_excludes(
            src_grid,
            src_vals,
            &def.auto_rule_groups,
            &def.exclude_tiles,
            &biomes,
            None,
            seed,
        );
        for tile in tiles {
            if erase_rule_ids.contains(&tile.rule_id) {
                cumulative.insert((tile.x, tile.y));
            }
        }
    }

    ERASED_CACHE.with(|cache| {
        cache
            .borrow_mut()
            .insert(level.id, (fingerprint, out.clone()));
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mv_core::id::{LevelId, WorldId};
    use mv_core::project::Project;
    use mv_core::world::World;

    #[test]
    fn neighbor_levels_filters_by_same_world_and_depth() {
        let mut project = Project::new("Test");
        let mut world = World::new(WorldId(1), "World");
        let sz = glam::UVec2::new(256, 256);
        let mut l1 = Level::new(LevelId(1), "L1", sz);
        l1.world_depth = 0;
        let mut l2 = Level::new(LevelId(2), "L2", sz);
        l2.world_depth = 0;
        let mut l3 = Level::new(LevelId(3), "L3_OtherDepth", sz);
        l3.world_depth = 1;
        world.levels.push(l1.clone());
        world.levels.push(l2);
        world.levels.push(l3);
        project.worlds.push(world);

        let neighbors = neighbor_levels(&project, &l1);
        assert_eq!(neighbors.len(), 1);
        assert_eq!(neighbors[0].id, LevelId(2));
    }
}
