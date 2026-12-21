//! Canvas rendering and pointer interaction for the world overview tab.

use egui::{
    vec2, Align2, CursorIcon, FontFamily, FontId, Key, PointerButton, Rect, Sense, Stroke, Ui,
};
use glam::IVec2;
use mv_canvas::grid::draw_grid;
use mv_canvas::theme::{self, Tokens};
use mv_core::commands::MoveLevelCommand;
use mv_core::id::LevelId;
use mv_core::level::Level;
use mv_core::world::{World, WorldLayout};
use mv_ui_api::context::EditorCtx;
use mv_ui_api::events::EditorEvent;
use mv_ui_api::selection::Selection;
use mv_ui_api::viewport::Viewport;

use crate::commands::{SetLevelPositionsCommand, WorldScopedCommand};
use crate::layout::{arrange_linear, linear_order, pick_level_at, snap_position, LINEAR_SPACING};
use crate::view::{LevelDrag, WorldViewState};

/// Renders the world canvas and dispatches pointer input for the active depth.
pub fn render_world_canvas(
    ui: &mut Ui,
    world: &World,
    state: &mut WorldViewState,
    grid: IVec2,
    cx: &mut EditorCtx,
) {
    let t = Tokens::get(ui.ctx());
    let rect = ui.available_rect_before_wrap();
    state.viewport.screen_rect = rect;

    let response = ui.allocate_rect(rect, Sense::click_and_drag());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, t.canvas);

    handle_pan_and_zoom(ui, &response, state);

    if (matches!(world.layout, WorldLayout::GridVania) || state.grid_snap) && grid.x == grid.y {
        draw_grid(&painter, rect, &state.viewport, grid.x, &t);
    }

    let pointer_world = response
        .hover_pos()
        .map(|pos| state.viewport.screen_to_world(pos));
    let press_origin = ui.input(|i| i.pointer.press_origin());
    let hovered =
        pointer_world.and_then(|pos| pick_level_at(&world.levels, state.active_depth, pos));
    let is_panning = (ui.input(|i| i.key_down(Key::Space))
        && response.dragged_by(PointerButton::Primary))
        || response.dragged_by(PointerButton::Middle);

    update_drag(
        world,
        state,
        grid,
        &response,
        pointer_world,
        press_origin,
        hovered,
        is_panning,
        cx,
    );

    draw_levels(&painter, rect, world, state, cx, &t);

    if !is_panning {
        if let Some(sel_id) = state.selected_level {
            if let Some(sel_lvl) = world.level(sel_id) {
                if sel_lvl.world_depth == state.active_depth {
                    if let Some(pointer_screen) = response.hover_pos() {
                        if let Some(handle) =
                            hit_level_resize_handle(sel_lvl, &state.viewport, pointer_screen)
                        {
                            ui.ctx().set_cursor_icon(level_resize_cursor(handle));
                        }
                    }
                }
            }
        }
        if hovered.is_some() && state.resize.is_none() {
            let icon = if state.drag.is_some() {
                CursorIcon::Grabbing
            } else {
                CursorIcon::Grab
            };
            ui.ctx().set_cursor_icon(icon);
        }

        if response.secondary_clicked() {
            if let Some(level_id) = hovered {
                select_level(state, cx, level_id);
                state.context_menu_level = Some(level_id);
                state.context_menu_empty_pos = None;
            } else {
                state.context_menu_level = None;
                state.context_menu_empty_pos = pointer_world;
            }
        }

        if let Some(ctx_level_id) = state.context_menu_level {
            response.context_menu(|ui| {
                if ui.button("Open Level").clicked() {
                    cx.emit(EditorEvent::SetActiveLevel(Some(ctx_level_id)));
                    cx.emit(EditorEvent::SelectionChanged(Selection::Level(
                        ctx_level_id,
                    )));
                    cx.emit(EditorEvent::OpenDocument(mv_core::command::DocKind::Level(
                        ctx_level_id,
                    )));
                    state.context_menu_level = None;
                    ui.close();
                }
                if ui.button("Isolate in New Tab").clicked() {
                    cx.emit(EditorEvent::OpenDocument(
                        mv_core::command::DocKind::IsolatedLevel(ctx_level_id),
                    ));
                    state.context_menu_level = None;
                    ui.close();
                }
                ui.separator();
                if ui.button("Duplicate Level").clicked() {
                    if let Some(level) = world.level(ctx_level_id) {
                        let new_id = crate::helpers::next_level_id(cx.project());
                        let new_name = format!("{}_copy", level.name);
                        let offset = IVec2::new(grid.x.max(16) * 2, grid.y.max(16) * 2);
                        cx.exec(crate::commands::DuplicateLevelCommand::new(
                            world.id,
                            ctx_level_id,
                            new_id,
                            new_name,
                            offset,
                        ));
                    }
                    state.context_menu_level = None;
                    ui.close();
                }
                if ui.button("Move to Active Depth").clicked() {
                    if let Some(level) = world.level(ctx_level_id) {
                        cx.exec(WorldScopedCommand::new(
                            MoveLevelCommand::new(
                                ctx_level_id,
                                level.world_pos,
                                state.active_depth,
                            ),
                            world.id,
                        ));
                    }
                    state.context_menu_level = None;
                    ui.close();
                }
            });
        } else if let Some(empty_world_pos) = state.context_menu_empty_pos {
            response.context_menu(|ui| {
                if ui.button("Add Level Here").clicked() {
                    let new_id = crate::helpers::next_level_id(cx.project());
                    let new_name = format!("Level_{}", new_id.0);
                    let size = world.default_new_level_size;
                    let snapped =
                        snap_position(world.layout, grid, empty_world_pos, state.grid_snap);
                    let mut level = Level::new(new_id, new_name, size);
                    level.world_pos = snapped;
                    level.world_depth = state.active_depth;
                    cx.exec(WorldScopedCommand::new(
                        mv_core::commands::AddLevelCommand::new(world.id, level),
                        world.id,
                    ));
                    select_level(state, cx, new_id);
                    state.context_menu_empty_pos = None;
                    ui.close();
                }
                ui.separator();
                if ui.button("Fit All Levels").clicked() {
                    state.fit_to_world(world, rect);
                    state.context_menu_empty_pos = None;
                    ui.close();
                }
                if ui.button("Snap All Levels to Grid").clicked() {
                    let positions: Vec<(LevelId, IVec2)> = world
                        .levels
                        .iter()
                        .filter_map(|lvl| {
                            let pos = snap_position(world.layout, grid, lvl.world_pos, true);
                            (pos != lvl.world_pos).then_some((lvl.id, pos))
                        })
                        .collect();
                    if !positions.is_empty() {
                        cx.exec(SetLevelPositionsCommand::new(world.id, positions));
                    }
                    state.context_menu_empty_pos = None;
                    ui.close();
                }
            });
        }

        let now = ui.input(|i| i.time);
        let on_resize_handle = ui
            .input(|i| i.pointer.interact_pos())
            .zip(state.selected_level)
            .and_then(|(pos, sel_id)| {
                world
                    .level(sel_id)
                    .and_then(|lvl| hit_level_resize_handle(lvl, &state.viewport, pos))
            })
            .is_some();

        if response.drag_stopped() {
            let had_drag = state.drag.as_ref().is_some_and(|d| d.moved);
            let had_resize = state.resize.is_some();
            if let Some(drag) = state.drag.take() {
                if drag.moved {
                    commit_drag(world, state, drag, cx);
                }
            }
            state.resize = None;
            if had_drag || had_resize {
                state.suppress_open_until = now + 0.45;
            }
        } else if response.double_clicked() {
            if now >= state.suppress_open_until
                && state.drag.is_none()
                && state.resize.is_none()
                && !on_resize_handle
            {
                if let Some(level_id) = hovered {
                    cx.emit(EditorEvent::SetActiveLevel(Some(level_id)));
                    cx.emit(EditorEvent::SelectionChanged(Selection::Level(level_id)));
                    cx.emit(EditorEvent::OpenDocument(mv_core::command::DocKind::Level(
                        level_id,
                    )));
                }
            }
        } else if response.clicked() && now >= state.suppress_open_until {
            let additive = ui.input(|i| i.modifiers.command || i.modifiers.shift);
            match hovered {
                Some(level_id) if additive => toggle_level_selection(state, cx, level_id),
                Some(level_id) => select_level(state, cx, level_id),
                None => clear_selection(state, cx),
            }
        }
    }

    draw_drag_preview(&painter, world, state, &t);
    draw_footer(&painter, rect, world, state, &t);

    // Keep `EntityRef` pick mode visible and cancellable while browsing World mode.
    if let Some(mv_ui_api::session::CanvasPickMode::EntityRef {
        level_id: src_lvl_id,
        entity_id: src_ent_id,
        field_name,
        ..
    }) = cx.pick_mode().cloned()
    {
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            cx.emit(EditorEvent::SetCanvasPickMode(None));
            cx.status("Cancelled pick mode");
        } else if let Some(src_lvl) = cx.project().level(src_lvl_id) {
            let Some(src_ent) = src_lvl.entity(src_ent_id) else {
                cx.emit(EditorEvent::SetCanvasPickMode(None));
                cx.status("Source entity no longer exists");
                return;
            };
            let field_def = cx
                .project()
                .defs
                .entity(src_ent.def_id)
                .and_then(|d| d.field_def(&field_name));
            let mut levels_with_candidates: Vec<(mv_core::id::LevelId, usize)> = Vec::new();
            for w in &cx.project().worlds {
                let mut lvls: Vec<&Level> = w.levels.iter().collect();
                lvls.sort_by_key(|l| (l.world_depth, l.world_pos.y, l.world_pos.x, l.id.0));
                for l in lvls {
                    let count = l
                        .layers
                        .iter()
                        .filter_map(|lay| match &lay.data {
                            mv_core::layer::LayerData::Entities(ents) => Some(ents),
                            _ => None,
                        })
                        .flatten()
                        .filter(|e| {
                            let Some(tdef) = cx.project().defs.entity(e.def_id) else {
                                return false;
                            };
                            match field_def {
                                None => true,
                                Some(f) => match f.allowed_refs {
                                    mv_core::fields::AllowedRefs::Any => true,
                                    mv_core::fields::AllowedRefs::OnlySame => {
                                        e.def_id == src_ent.def_id
                                    }
                                    mv_core::fields::AllowedRefs::OnlySpecificEntity => {
                                        f.allowed_refs_entity_id == Some(e.def_id)
                                    }
                                    mv_core::fields::AllowedRefs::OnlyTags => {
                                        f.allowed_ref_tags.iter().any(|tag| {
                                            tdef.tags.iter().any(|tg| tg.eq_ignore_ascii_case(tag))
                                        })
                                    }
                                },
                            }
                        })
                        .count();
                    if count > 0 {
                        levels_with_candidates.push((l.id, count));
                    }
                }
            }
            let total: usize = levels_with_candidates.iter().map(|(_, n)| *n).sum();
            let msg = if total == 0 {
                format!("No valid targets in project for '{field_name}'")
            } else {
                format!(
                    "Pick entity for '{field_name}' \u{00b7} {total} in project (from {})",
                    src_lvl.name
                )
            };
            let banner_pos = rect.center_top() + egui::vec2(-200.0, 10.0);
            egui::Area::new(ui.id().with("world_entity_ref_pick_banner"))
                .fixed_pos(banner_pos)
                .order(egui::Order::Foreground)
                .show(ui.ctx(), |ui| {
                    egui::Frame::new()
                        .fill(t.panel)
                        .stroke(Stroke::new(1.0, t.accent))
                        .corner_radius(4.0)
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new(msg).color(t.ink_strong).size(12.0));
                                if let Some(&(first_lvl, _)) = levels_with_candidates.first() {
                                    if ui.button("Next level with candidates").clicked() {
                                        cx.emit(EditorEvent::OpenDocument(
                                            mv_core::command::DocKind::Level(first_lvl),
                                        ));
                                    }
                                }
                                if ui
                                    .button(egui::RichText::new("CANCEL").color(t.bad))
                                    .clicked()
                                {
                                    cx.emit(EditorEvent::SetCanvasPickMode(None));
                                    cx.status("Cancelled pick mode");
                                }
                            });
                        });
                });
        }
    }
}

fn handle_pan_and_zoom(ui: &mut Ui, response: &egui::Response, state: &mut WorldViewState) {
    let is_space = ui.input(|i| i.key_down(Key::Space));
    let middle_down = response.dragged_by(PointerButton::Middle);
    let primary_drag = response.dragged_by(PointerButton::Primary);
    let is_panning = middle_down || (is_space && primary_drag);

    if is_panning {
        state.viewport.pan_by(response.drag_delta());
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
    } else if is_space && response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::Grab);
    }

    if response.hovered() {
        let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
        if scroll_y != 0.0 {
            let factor = if scroll_y > 0.0 { 1.15 } else { 1.0 / 1.15 };
            if let Some(mouse_pos) = response.hover_pos() {
                state.viewport.zoom_at(factor, mouse_pos);
            }
        }
    }
}

// Drag updates need the world/state/pointer inputs together; splitting them
// into a struct would only move the parameter list without simplifying it.
#[allow(clippy::too_many_arguments)]
fn update_drag(
    world: &World,
    state: &mut WorldViewState,
    grid: IVec2,
    response: &egui::Response,
    pointer_world: Option<IVec2>,
    press_origin: Option<egui::Pos2>,
    hovered: Option<LevelId>,
    is_panning: bool,
    cx: &mut EditorCtx,
) {
    if is_panning {
        state.drag = None;
        return;
    }

    if response.drag_started_by(PointerButton::Primary) {
        if let (Some(sel_id), Some(press_screen)) = (state.selected_level, press_origin) {
            if let Some(sel_lvl) = world.level(sel_id) {
                if sel_lvl.world_depth == state.active_depth {
                    if let Some(handle) =
                        hit_level_resize_handle(sel_lvl, &state.viewport, press_screen)
                    {
                        let start_world = state.viewport.screen_to_world(press_screen);
                        state.resize = Some(crate::view::LevelResizeDrag {
                            level_id: sel_id,
                            handle,
                            start_world,
                            original_pos: sel_lvl.world_pos,
                            original_size: sel_lvl.size_px,
                            stroke_id: (sel_id.0 << 16) ^ 0x5245_535A,
                        });
                        return;
                    }
                }
            }
        }
        let start_level = press_origin
            .map(|pos| {
                let world_pos = state.viewport.screen_to_world(pos);
                pick_level_at(&world.levels, state.active_depth, world_pos)
            })
            .unwrap_or(hovered);
        if let Some(level_id) = start_level {
            if let Some(level) = world.level(level_id) {
                let start_world = press_origin
                    .map(|pos| state.viewport.screen_to_world(pos))
                    .or(pointer_world)
                    .unwrap_or(level.world_pos);
                let keep_multi = state.is_level_selected(level_id);
                if !keep_multi {
                    select_level(state, cx, level_id);
                }
                let extras: Vec<(LevelId, IVec2)> = if keep_multi {
                    state
                        .selected_levels
                        .iter()
                        .copied()
                        .filter(|id| *id != level_id)
                        .filter_map(|id| world.level(id).map(|l| (id, l.world_pos)))
                        .collect()
                } else {
                    Vec::new()
                };
                state.drag = Some(LevelDrag {
                    level_id,
                    start_world,
                    original_pos: level.world_pos,
                    preview_pos: level.world_pos,
                    extras,
                    moved: false,
                });
            }
        }
    }

    if let Some(resize) = state.resize {
        if !response.dragged_by(PointerButton::Primary) {
            return;
        }
        let Some(pointer) = pointer_world else {
            return;
        };
        let alt_down = response.ctx.input(|i| i.modifiers.alt);
        let snap = state.grid_snap && !alt_down;
        let delta = pointer - resize.start_world;
        let (new_pos, new_size) = crate::layout::compute_resized_level_bounds(
            resize.original_pos,
            resize.original_size,
            resize.handle,
            delta,
            world.layout,
            grid,
            snap,
        );
        cx.exec(crate::inspector_commands::ResizeLevelCommand::with_stroke(
            resize.level_id,
            new_pos,
            new_size,
            resize.stroke_id,
        ));
        return;
    }

    let alt_down = response.ctx.input(|i| i.modifiers.alt);
    let grid_snap = state.grid_snap && !alt_down;
    let layout = world.layout;
    let Some(drag) = state.drag.as_mut() else {
        return;
    };
    if !response.dragged_by(PointerButton::Primary) {
        return;
    }
    let Some(pointer) = pointer_world else {
        return;
    };

    let delta = pointer - drag.start_world;
    if delta != IVec2::ZERO {
        drag.moved = true;
    }
    drag.preview_pos = snap_position(layout, grid, drag.original_pos + delta, grid_snap);
}

fn commit_drag(world: &World, state: &WorldViewState, drag: LevelDrag, cx: &mut EditorCtx) {
    match world.layout {
        WorldLayout::Free | WorldLayout::GridVania => {
            let delta = drag.preview_pos - drag.original_pos;
            if delta == IVec2::ZERO {
                return;
            }
            if drag.extras.is_empty() {
                let depth = world
                    .level(drag.level_id)
                    .map(|level| level.world_depth)
                    .unwrap_or(state.active_depth);
                cx.exec(WorldScopedCommand::new(
                    MoveLevelCommand::new(drag.level_id, drag.preview_pos, depth),
                    world.id,
                ));
                if let Some(level) = world.level(drag.level_id) {
                    cx.status(format!(
                        "Moved {} to {}, {}",
                        level.name, drag.preview_pos.x, drag.preview_pos.y
                    ));
                }
            } else {
                let mut positions = Vec::with_capacity(1 + drag.extras.len());
                positions.push((drag.level_id, drag.preview_pos));
                for (id, orig_pos) in drag.extras {
                    positions.push((id, orig_pos + delta));
                }
                let count = positions.len();
                cx.exec(SetLevelPositionsCommand::new(world.id, positions));
                cx.status(format!("Moved {count} levels"));
            }
        }
        WorldLayout::LinearHorizontal | WorldLayout::LinearVertical => {
            let order = linear_order(&world.levels, world.layout, drag.level_id, drag.preview_pos);
            let positions = arrange_linear(&world.levels, &order, world.layout, LINEAR_SPACING);
            if positions.is_empty() {
                return;
            }
            cx.exec(SetLevelPositionsCommand::new(world.id, positions));
            if let Some(level) = world.level(drag.level_id) {
                cx.status(format!("Reordered {}", level.name));
            }
        }
    }
}

fn draw_levels(
    painter: &egui::Painter,
    canvas_rect: Rect,
    world: &World,
    state: &WorldViewState,
    cx: &EditorCtx,
    t: &Tokens,
) {
    let mut visible: Vec<&Level> = world
        .levels
        .iter()
        .filter(|level| level_screen_rect(level, &state.viewport).intersects(canvas_rect))
        .collect();
    // Paint order: unselected inactive -> unselected active -> selected inactive -> selected active,
    // so selected levels across any depth stay readable and are never covered by unselected levels.
    visible.sort_by_key(|level| {
        let is_active = level.world_depth == state.active_depth;
        let is_selected = state.is_level_selected(level.id);
        (is_selected, is_active)
    });

    for level in visible {
        let screen_rect = level_screen_rect(level, &state.viewport);
        let is_active = level.world_depth == state.active_depth;
        let is_selected = state.is_level_selected(level.id);
        let opaque = is_active || is_selected;
        let depth_alpha = if opaque { 1.0 } else { 0.45 };

        let bg = level
            .effective_bg_color(&cx.project().defs.level_fields, &cx.project().defs.enums)
            .map(|c| egui::Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]))
            .unwrap_or(t.sunken);
        let fill = if opaque { bg } else { bg.gamma_multiply(0.55) };
        painter.rect_filled(screen_rect, 0.0, fill);

        // Render IntGrid cells inside the level rectangle so level shapes are visible in World Mode.
        let level_clip = screen_rect.intersect(canvas_rect);
        if level_clip.is_positive() && screen_rect.width() >= 8.0 && screen_rect.height() >= 8.0 {
            let int_painter = painter.with_clip_rect(level_clip);
            let scale_x = screen_rect.width() / level.size_px.x.max(1) as f32;
            let scale_y = screen_rect.height() / level.size_px.y.max(1) as f32;
            for layer_inst in &level.layers {
                if !layer_inst.visible {
                    continue;
                }
                let Some(layer_def) = cx.project().defs.layer(layer_inst.def_id) else {
                    continue;
                };
                if !world.layer_renders_in_world(layer_def, &cx.project().defs.layers) {
                    continue;
                }
                if let mv_core::layer::LayerData::IntGrid(grid) = &layer_inst.data {
                    let cell_w = layer_def.grid_size.x.max(1) as f32 * scale_x;
                    let cell_h = layer_def.grid_size.y.max(1) as f32 * scale_y;
                    for gy in 0..grid.height() {
                        for gx in 0..grid.width() {
                            let Some(&val) = grid.get(gx, gy) else {
                                continue;
                            };
                            if val == 0 {
                                continue;
                            }
                            let c = layer_def
                                .int_grid_values
                                .iter()
                                .find(|v| v.value == val)
                                .map(|v| {
                                    egui::Color32::from_rgba_unmultiplied(
                                        v.color[0], v.color[1], v.color[2], v.color[3],
                                    )
                                })
                                .unwrap_or_else(|| egui::Color32::from_rgb(90, 140, 200))
                                .gamma_multiply(depth_alpha * layer_inst.opacity * 0.85);
                            let r = Rect::from_min_size(
                                egui::pos2(
                                    screen_rect.min.x + gx as f32 * cell_w,
                                    screen_rect.min.y + gy as f32 * cell_h,
                                ),
                                vec2(cell_w.max(1.0), cell_h.max(1.0)),
                            );
                            int_painter.rect_filled(r, 0.0, c);
                        }
                    }
                }
            }
        }

        let smart_col = mv_canvas::field_overlays::level_smart_color(cx.project(), level);
        let stroke = if is_selected {
            Stroke::new(1.5, smart_col.unwrap_or(t.accent))
        } else if let Some(col) = smart_col {
            Stroke::new(1.5, col.gamma_multiply(depth_alpha))
        } else if is_active {
            Stroke::new(1.0, t.line_strong)
        } else {
            Stroke::new(1.0, t.line)
        };
        painter.rect_stroke(screen_rect, 0.0, stroke, egui::StrokeKind::Inside);

        mv_canvas::field_overlays::render_level_field_overlays(
            &painter,
            cx.project(),
            cx.assets(),
            level,
            screen_rect,
            state.viewport.zoom,
            depth_alpha,
            true,
        );

        if is_selected && is_active {
            for (_, h_rect) in level_resize_handle_rects(screen_rect) {
                painter.rect_filled(h_rect, 0.0, t.bg);
                painter.rect_stroke(
                    h_rect,
                    0.0,
                    Stroke::new(1.0, t.accent),
                    egui::StrokeKind::Inside,
                );
            }
        }

        if screen_rect.height() >= 16.0 && screen_rect.width() >= 24.0 {
            let clip = screen_rect.intersect(canvas_rect);
            let label_painter = painter.with_clip_rect(clip);
            let ink = if is_active { t.ink } else { t.faint };
            label_painter.text(
                screen_rect.min + vec2(5.0, 4.0),
                Align2::LEFT_TOP,
                &level.name,
                FontId::new(11.0, FontFamily::Monospace),
                ink,
            );
            if screen_rect.height() >= 30.0 {
                label_painter.text(
                    screen_rect.left_bottom() + vec2(5.0, -4.0),
                    Align2::LEFT_BOTTOM,
                    format!("D{}", level.world_depth),
                    FontId::new(10.0, FontFamily::Monospace),
                    if is_active { t.muted } else { t.faint },
                );
            }
        }
    }
}

fn draw_drag_preview(painter: &egui::Painter, world: &World, state: &WorldViewState, t: &Tokens) {
    let Some(drag) = state.drag.as_ref() else {
        return;
    };
    if !drag.moved {
        return;
    }
    let Some(level) = world.level(drag.level_id) else {
        return;
    };
    let delta = drag.preview_pos - drag.original_pos;
    let draw_ghost = |lvl: &Level, pos: IVec2| -> Rect {
        let min = state.viewport.world_to_screen(pos);
        let max = state.viewport.world_to_screen(
            pos + IVec2::new(lvl.size_px.x.max(1) as i32, lvl.size_px.y.max(1) as i32),
        );
        let ghost = Rect::from_two_pos(min, max);
        painter.rect_filled(ghost, 0.0, theme::tint(t.accent, 0.16));
        painter.rect_stroke(
            ghost,
            0.0,
            Stroke::new(1.5, t.accent),
            egui::StrokeKind::Inside,
        );
        ghost
    };
    let ghost = draw_ghost(level, drag.preview_pos);
    for &(id, orig_pos) in &drag.extras {
        if let Some(extra_lvl) = world.level(id) {
            draw_ghost(extra_lvl, orig_pos + delta);
        }
    }

    if matches!(
        world.layout,
        WorldLayout::LinearHorizontal | WorldLayout::LinearVertical
    ) {
        let line_stroke = Stroke::new(1.0, t.accent);
        if matches!(world.layout, WorldLayout::LinearHorizontal) {
            painter.vline(ghost.left(), ghost.y_range(), line_stroke);
        } else {
            painter.hline(ghost.x_range(), ghost.top(), line_stroke);
        }
    }
}

fn draw_footer(
    painter: &egui::Painter,
    canvas_rect: Rect,
    world: &World,
    state: &WorldViewState,
    t: &Tokens,
) {
    let active = world
        .levels
        .iter()
        .filter(|level| level.world_depth == state.active_depth)
        .count();
    let text = format!(
        "{} levels · {} active · depth {} · {}",
        world.levels.len(),
        active,
        state.active_depth,
        layout_name(world.layout)
    );
    painter.text(
        canvas_rect.left_bottom() + vec2(12.0, -10.0),
        Align2::LEFT_BOTTOM,
        text,
        FontId::new(11.0, FontFamily::Monospace),
        t.faint,
    );
}

fn layout_name(layout: WorldLayout) -> &'static str {
    match layout {
        WorldLayout::Free => "Free",
        WorldLayout::GridVania => "GridVania",
        WorldLayout::LinearHorizontal => "Linear H",
        WorldLayout::LinearVertical => "Linear V",
    }
}

/// Screen-space rectangle covered by a level at the current zoom and pan.
pub fn level_screen_rect(level: &Level, viewport: &Viewport) -> Rect {
    let min = viewport.world_to_screen(level.world_pos);
    let max = viewport.world_to_screen(
        level.world_pos + IVec2::new(level.size_px.x.max(1) as i32, level.size_px.y.max(1) as i32),
    );
    Rect::from_two_pos(min, max)
}

fn select_level(state: &mut WorldViewState, cx: &mut EditorCtx, level_id: LevelId) {
    state.selected_levels.clear();
    state.selected_levels.insert(level_id);
    state.selected_level = Some(level_id);
    cx.emit(EditorEvent::SelectionChanged(Selection::Level(level_id)));
    cx.emit(EditorEvent::SetActiveLevel(Some(level_id)));
}

fn toggle_level_selection(state: &mut WorldViewState, cx: &mut EditorCtx, level_id: LevelId) {
    if state.selected_levels.is_empty() {
        if let Some(prev) = state.selected_level {
            state.selected_levels.insert(prev);
        }
    }
    if state.selected_levels.contains(&level_id) {
        state.selected_levels.remove(&level_id);
        state.selected_level = state.selected_levels.iter().next().copied();
    } else {
        state.selected_levels.insert(level_id);
        state.selected_level = Some(level_id);
    }
    match state.selected_level {
        Some(primary) => {
            cx.emit(EditorEvent::SelectionChanged(Selection::Level(primary)));
            cx.emit(EditorEvent::SetActiveLevel(Some(primary)));
        }
        None => {
            cx.emit(EditorEvent::SelectionChanged(Selection::None));
        }
    }
}

fn clear_selection(state: &mut WorldViewState, cx: &mut EditorCtx) {
    if state.selected_level.is_none() && state.selected_levels.is_empty() {
        return;
    }
    state.selected_level = None;
    state.selected_levels.clear();
    cx.emit(EditorEvent::SelectionChanged(Selection::None));
}

fn level_resize_handle_rects(screen_rect: Rect) -> [(crate::layout::LevelResizeHandle, Rect); 8] {
    use crate::layout::LevelResizeHandle;
    let c = screen_rect.center();
    let hs = vec2(7.0, 7.0);
    [
        (
            LevelResizeHandle::TopLeft,
            Rect::from_center_size(screen_rect.left_top(), hs),
        ),
        (
            LevelResizeHandle::Top,
            Rect::from_center_size(egui::pos2(c.x, screen_rect.top()), hs),
        ),
        (
            LevelResizeHandle::TopRight,
            Rect::from_center_size(screen_rect.right_top(), hs),
        ),
        (
            LevelResizeHandle::Right,
            Rect::from_center_size(egui::pos2(screen_rect.right(), c.y), hs),
        ),
        (
            LevelResizeHandle::BottomRight,
            Rect::from_center_size(screen_rect.right_bottom(), hs),
        ),
        (
            LevelResizeHandle::Bottom,
            Rect::from_center_size(egui::pos2(c.x, screen_rect.bottom()), hs),
        ),
        (
            LevelResizeHandle::BottomLeft,
            Rect::from_center_size(screen_rect.left_bottom(), hs),
        ),
        (
            LevelResizeHandle::Left,
            Rect::from_center_size(egui::pos2(screen_rect.left(), c.y), hs),
        ),
    ]
}

fn hit_level_resize_handle(
    level: &Level,
    viewport: &Viewport,
    pointer_screen: egui::Pos2,
) -> Option<crate::layout::LevelResizeHandle> {
    let screen_rect = level_screen_rect(level, viewport);
    for (handle, rect) in level_resize_handle_rects(screen_rect) {
        if rect.expand(3.0).contains(pointer_screen) {
            return Some(handle);
        }
    }
    None
}

fn level_resize_cursor(handle: crate::layout::LevelResizeHandle) -> CursorIcon {
    use crate::layout::LevelResizeHandle;
    match handle {
        LevelResizeHandle::TopLeft | LevelResizeHandle::BottomRight => CursorIcon::ResizeNwSe,
        LevelResizeHandle::TopRight | LevelResizeHandle::BottomLeft => CursorIcon::ResizeNeSw,
        LevelResizeHandle::Top | LevelResizeHandle::Bottom => CursorIcon::ResizeVertical,
        LevelResizeHandle::Left | LevelResizeHandle::Right => CursorIcon::ResizeHorizontal,
    }
}
