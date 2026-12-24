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
use std::time::{Duration, Instant};

/// Opt-in per-frame timing/counts for the world canvas (`MAPVEIL_PERF=1`).
#[derive(Default)]
struct WorldPerfFrame {
    enabled: bool,
    start: Option<Instant>,
    hash: Duration,
    mesh: Duration,
    submit: Duration,
    overlay: Duration,
    levels_visible: u32,
    intgrid_cells: u64,
    mesh_vertices: u64,
}

impl WorldPerfFrame {
    fn start() -> Self {
        fn env_enabled() -> bool {
            static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            *ENABLED.get_or_init(|| {
                std::env::var("MAPVEIL_PERF")
                    .map(|v| v == "1")
                    .unwrap_or(false)
            })
        }
        if env_enabled() {
            Self {
                enabled: true,
                start: Some(Instant::now()),
                ..Self::default()
            }
        } else {
            Self::default()
        }
    }
}

/// Renders the world canvas and dispatches pointer input for the active depth.
pub fn render_world_canvas(
    ui: &mut Ui,
    world: &World,
    state: &mut WorldViewState,
    grid: IVec2,
    cx: &mut EditorCtx,
) {
    let t = Tokens::get(ui.ctx());
    let mut perf = WorldPerfFrame::start();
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

    draw_levels(&painter, rect, world, state, cx, &t, &mut perf);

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
                ui.separator();
                if ui
                    .button(egui::RichText::new("Delete Level").color(t.bad))
                    .clicked()
                {
                    let deleted_name = world
                        .level(ctx_level_id)
                        .map(|l| l.name.clone())
                        .unwrap_or_else(|| format!("Level {}", ctx_level_id.0));
                    cx.exec(WorldScopedCommand::new(
                        mv_core::commands::RemoveLevelCommand::new(world.id, ctx_level_id),
                        world.id,
                    ));
                    state.selected_levels.remove(&ctx_level_id);
                    if state.selected_level == Some(ctx_level_id) {
                        state.selected_level = state.selected_levels.iter().next().copied();
                    }
                    if state.selected_level.is_none() {
                        cx.emit(EditorEvent::SelectionChanged(Selection::None));
                        cx.emit(EditorEvent::SetActiveLevel(None));
                    }
                    cx.emit(EditorEvent::CloseDocument(
                        mv_core::command::DocKind::Level(ctx_level_id),
                    ));
                    cx.emit(EditorEvent::CloseDocument(
                        mv_core::command::DocKind::IsolatedLevel(ctx_level_id),
                    ));
                    cx.emit(EditorEvent::Status(format!(
                        "Deleted level '{deleted_name}'"
                    )));
                    state.context_menu_level = None;
                    ui.close();
                }
            });
        } else if let Some(empty_world_pos) = state.context_menu_empty_pos {
            response.context_menu(|ui| {
                if ui.button("Add Level Here").clicked() {
                    let new_id = crate::helpers::next_level_id(cx.project());
                    let new_name = world.next_level_name();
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
                if ui.button("Import Level...").clicked() {
                    let snapped =
                        snap_position(world.layout, grid, empty_world_pos, state.grid_snap);
                    cx.emit(EditorEvent::ImportLevel {
                        world_id: world.id,
                        world_pos: Some(snapped),
                    });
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
    if perf.enabled {
        draw_perf_overlay(&painter, rect, &perf, &t);
    }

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
    perf: &mut WorldPerfFrame,
) {
    let mut visible: Vec<&Level> = world
        .levels
        .iter()
        .filter(|level| level_screen_rect(level, &state.viewport).intersects(canvas_rect))
        .collect();
    if perf.enabled {
        perf.levels_visible += visible.len() as u32;
    }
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

        // Render level contents according to `state.render_mode` (batched into 1 Mesh per tileset / 1 untextured Mesh).
        let level_clip = screen_rect.intersect(canvas_rect);
        if level_clip.is_positive() && screen_rect.width() >= 8.0 && screen_rect.height() >= 8.0 {
            let int_painter = painter.with_clip_rect(level_clip);
            let scale_x = screen_rect.width() / level.size_px.x.max(1) as f32;
            let scale_y = screen_rect.height() / level.size_px.y.max(1) as f32;

            match state.render_mode {
                crate::view::WorldRenderMode::IntGrid => {
                    let mut fill_mesh = egui::Mesh::default();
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
                            if perf.enabled {
                                perf.intgrid_cells +=
                                    u64::from(grid.width()) * u64::from(grid.height());
                            }
                            let mesh_timer = perf.enabled.then(Instant::now);
                            let mut color_lut =
                                std::collections::HashMap::<i32, egui::Color32>::new();
                            for v in &layer_def.int_grid_values {
                                color_lut.insert(
                                    v.value,
                                    egui::Color32::from_rgba_unmultiplied(
                                        v.color[0], v.color[1], v.color[2], v.color[3],
                                    ),
                                );
                            }
                            let cell_w = layer_def.grid_size.x.max(1) as f32 * scale_x;
                            let cell_h = layer_def.grid_size.y.max(1) as f32 * scale_y;
                            let alpha = depth_alpha * layer_inst.opacity * 0.85;
                            for gy in 0..grid.height() {
                                for gx in 0..grid.width() {
                                    let Some(&val) = grid.get(gx, gy) else {
                                        continue;
                                    };
                                    if val == 0 {
                                        continue;
                                    }
                                    let c = color_lut
                                        .get(&val)
                                        .copied()
                                        .unwrap_or_else(|| egui::Color32::from_rgb(90, 140, 200))
                                        .gamma_multiply(alpha);
                                    let r = Rect::from_min_size(
                                        egui::pos2(
                                            screen_rect.min.x + gx as f32 * cell_w,
                                            screen_rect.min.y + gy as f32 * cell_h,
                                        ),
                                        vec2(cell_w.max(1.0), cell_h.max(1.0)),
                                    );
                                    let base = fill_mesh.vertices.len() as u32;
                                    let uv = egui::Pos2::ZERO;
                                    fill_mesh.vertices.push(egui::epaint::Vertex {
                                        pos: r.left_top(),
                                        uv,
                                        color: c,
                                    });
                                    fill_mesh.vertices.push(egui::epaint::Vertex {
                                        pos: r.right_top(),
                                        uv,
                                        color: c,
                                    });
                                    fill_mesh.vertices.push(egui::epaint::Vertex {
                                        pos: r.right_bottom(),
                                        uv,
                                        color: c,
                                    });
                                    fill_mesh.vertices.push(egui::epaint::Vertex {
                                        pos: r.left_bottom(),
                                        uv,
                                        color: c,
                                    });
                                    fill_mesh.indices.extend_from_slice(&[
                                        base,
                                        base + 1,
                                        base + 2,
                                        base,
                                        base + 2,
                                        base + 3,
                                    ]);
                                }
                            }
                            if let Some(timer) = mesh_timer {
                                perf.mesh += timer.elapsed();
                            }
                        }
                    }
                    if !fill_mesh.is_empty() {
                        if perf.enabled {
                            perf.mesh_vertices += fill_mesh.vertices.len() as u64;
                        }
                        let submit_timer = perf.enabled.then(Instant::now);
                        int_painter.add(egui::Shape::mesh(fill_mesh));
                        if let Some(timer) = submit_timer {
                            perf.submit += timer.elapsed();
                        }
                    }
                }
                crate::view::WorldRenderMode::TileColor | crate::view::WorldRenderMode::Tiles => {
                    let flat_color_block =
                        state.render_mode == crate::view::WorldRenderMode::TileColor;
                    render_world_level_tiles_batched(
                        &int_painter,
                        world,
                        level,
                        screen_rect,
                        scale_x,
                        scale_y,
                        depth_alpha,
                        flat_color_block,
                        cx,
                        perf,
                    );
                }
            }
        }

        let overlay_timer = perf.enabled.then(Instant::now);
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
        if let Some(timer) = overlay_timer {
            perf.overlay += timer.elapsed();
        }
    }
}

fn draw_perf_overlay(
    painter: &egui::Painter,
    canvas_rect: Rect,
    perf: &WorldPerfFrame,
    t: &Tokens,
) {
    let frame_ms = perf
        .start
        .map_or(0.0, |s| s.elapsed().as_secs_f64() * 1000.0);
    let text = format!(
        "PERF frame {frame_ms:.2}ms | levels {} | intgrid cells {} | verts {}\nhash {:.2}ms | mesh {:.2}ms | submit {:.2}ms | overlay {:.2}ms",
        perf.levels_visible,
        perf.intgrid_cells,
        perf.mesh_vertices,
        perf.hash.as_secs_f64() * 1000.0,
        perf.mesh.as_secs_f64() * 1000.0,
        perf.submit.as_secs_f64() * 1000.0,
        perf.overlay.as_secs_f64() * 1000.0,
    );
    painter.text(
        canvas_rect.left_top() + vec2(8.0, 8.0),
        Align2::LEFT_TOP,
        text,
        FontId::new(10.0, FontFamily::Monospace),
        t.warn,
    );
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

/// Renders a level's `Tiles`, `Auto`, and `IntGrid` layers in World view batched into
/// one `egui::Mesh` per tileset. When `flat_color_block` is `true` (`TileColor` mode),
/// each tile samples its center UV so the GPU emits a crisp LDtk-style flat color block.
#[allow(clippy::too_many_arguments)]
fn render_world_level_tiles_batched(
    painter: &egui::Painter,
    world: &World,
    level: &Level,
    screen_rect: Rect,
    scale_x: f32,
    scale_y: f32,
    depth_alpha: f32,
    flat_color_block: bool,
    cx: &EditorCtx,
    perf: &mut WorldPerfFrame,
) {
    use std::cell::RefCell;
    use std::collections::{hash_map::DefaultHasher, HashMap};
    use std::hash::{Hash, Hasher};
    use std::sync::Arc;

    use mv_core::auto_rules::EvaluatedAutoTile;
    use mv_core::auto_rules_eval::evaluate_auto_rules_with_excludes;
    use mv_core::id::{LayerDefId, LevelId, TilesetDefId};
    use mv_core::layer::{LayerData, LayerKind};

    thread_local! {
        static WORLD_AUTO_CACHE: RefCell<
            HashMap<(LevelId, LayerDefId), (u64, Arc<Vec<EvaluatedAutoTile>>)>
        > = RefCell::new(HashMap::new());
    }

    struct TexBatch {
        tex: egui::TextureHandle,
        tex_size: egui::Vec2,
        tw: u32,
        th: u32,
        padding: u32,
        stride_x: u32,
        stride_y: u32,
        cols: u32,
        mesh: egui::Mesh,
    }

    let push_tile = |batches: &mut HashMap<TilesetDefId, Option<TexBatch>>,
                     draw_order: &mut Vec<TilesetDefId>,
                     ts_id: TilesetDefId,
                     tile_id: u32,
                     flip_x: bool,
                     flip_y: bool,
                     r: Rect,
                     tint: egui::Color32| {
        let entry = batches.entry(ts_id).or_insert_with(|| {
            let ts = cx.project().defs.tileset(ts_id)?;
            let tex = cx.assets().load_texture(painter.ctx(), &ts.path).ok()?;
            let tex_size = tex.size_vec2();
            if tex_size.x <= 0.0 || tex_size.y <= 0.0 {
                return None;
            }
            let tw = ts.tile_size.x.max(1);
            let th = ts.tile_size.y.max(1);
            let stride_x = tw + ts.spacing;
            let stride_y = th + ts.spacing;
            let eff_w = (tex_size.x as u32).saturating_sub(ts.padding * 2);
            let cols = (eff_w + ts.spacing)
                .checked_div(stride_x)
                .unwrap_or(1)
                .max(1);
            draw_order.push(ts_id);
            Some(TexBatch {
                mesh: egui::Mesh::with_texture(tex.id()),
                tex,
                tex_size,
                tw,
                th,
                padding: ts.padding,
                stride_x,
                stride_y,
                cols,
            })
        });
        let Some(b) = entry.as_mut() else {
            return;
        };
        let col = tile_id % b.cols;
        let row = tile_id / b.cols;
        let px = (b.padding + col * b.stride_x) as f32;
        let py = (b.padding + row * b.stride_y) as f32;
        let mut u0 = px / b.tex_size.x;
        let mut u1 = (px + b.tw as f32) / b.tex_size.x;
        let mut v0 = py / b.tex_size.y;
        let mut v1 = (py + b.th as f32) / b.tex_size.y;
        if flat_color_block {
            let uc = (u0 + u1) * 0.5;
            let vc = (v0 + v1) * 0.5;
            u0 = uc;
            u1 = uc;
            v0 = vc;
            v1 = vc;
        } else {
            if flip_x {
                std::mem::swap(&mut u0, &mut u1);
            }
            if flip_y {
                std::mem::swap(&mut v0, &mut v1);
            }
        }
        let base = b.mesh.vertices.len() as u32;
        b.mesh.vertices.push(egui::epaint::Vertex {
            pos: r.left_top(),
            uv: egui::pos2(u0, v0),
            color: tint,
        });
        b.mesh.vertices.push(egui::epaint::Vertex {
            pos: r.right_top(),
            uv: egui::pos2(u1, v0),
            color: tint,
        });
        b.mesh.vertices.push(egui::epaint::Vertex {
            pos: r.right_bottom(),
            uv: egui::pos2(u1, v1),
            color: tint,
        });
        b.mesh.vertices.push(egui::epaint::Vertex {
            pos: r.left_bottom(),
            uv: egui::pos2(u0, v1),
            color: tint,
        });
        b.mesh
            .indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        let _ = &b.tex;
    };

    let mut fallback_mesh = egui::Mesh::default();
    let mut batches: HashMap<TilesetDefId, Option<TexBatch>> = HashMap::new();
    let mut draw_order: Vec<TilesetDefId> = Vec::new();
    let mut hash_time = Duration::ZERO;
    let mesh_timer = perf.enabled.then(Instant::now);

    for def in cx.project().defs.layers.iter().rev() {
        if !world.layer_renders_in_world(def, &cx.project().defs.layers) {
            continue;
        }
        let layer_inst = level.layer(def.id);
        if let Some(inst) = layer_inst {
            if !inst.visible {
                continue;
            }
        } else if def.kind != LayerKind::Auto {
            continue;
        }
        let opacity = layer_inst.map_or(1.0, |i| i.opacity.clamp(0.0, 1.0));
        let alpha = (depth_alpha * opacity).clamp(0.0, 1.0);
        let tint = egui::Color32::WHITE.gamma_multiply(alpha);
        let cell_w = def.grid_size.x.max(1) as f32 * scale_x;
        let cell_h = def.grid_size.y.max(1) as f32 * scale_y;

        match def.kind {
            LayerKind::Tiles => {
                if let Some(LayerData::Tiles(grid)) = layer_inst.map(|i| &i.data) {
                    for gy in 0..grid.height() {
                        for gx in 0..grid.width() {
                            if let Some(Some(tr)) = grid.get(gx, gy) {
                                let r = Rect::from_min_size(
                                    egui::pos2(
                                        screen_rect.min.x + gx as f32 * cell_w,
                                        screen_rect.min.y + gy as f32 * cell_h,
                                    ),
                                    vec2(cell_w.max(1.0), cell_h.max(1.0)),
                                );
                                push_tile(
                                    &mut batches,
                                    &mut draw_order,
                                    tr.tileset_id,
                                    tr.tile_id,
                                    tr.flip_x,
                                    tr.flip_y,
                                    r,
                                    tint,
                                );
                            }
                        }
                    }
                }
            }
            LayerKind::Auto | LayerKind::IntGrid => {
                if def.layer_has_auto_rules() {
                    let (src_grid, src_vals) = if def.kind == LayerKind::Auto {
                        let Some(src_id) = def.auto_source_layer_def_id else {
                            continue;
                        };
                        let Some(src_def) = cx.project().defs.layer(src_id) else {
                            continue;
                        };
                        let Some(LayerData::IntGrid(g)) = level.layer(src_id).map(|i| &i.data)
                        else {
                            continue;
                        };
                        (g, src_def.int_grid_values.as_slice())
                    } else {
                        let Some(LayerData::IntGrid(g)) = layer_inst.map(|i| &i.data) else {
                            continue;
                        };
                        (g, def.int_grid_values.as_slice())
                    };
                    let auto_seed = layer_inst.map_or(0, |i| i.auto_seed);
                    if perf.enabled {
                        perf.intgrid_cells +=
                            u64::from(src_grid.width()) * u64::from(src_grid.height());
                    }
                    let hash_timer = perf.enabled.then(Instant::now);
                    let mut h = DefaultHasher::new();
                    level.id.hash(&mut h);
                    def.id.hash(&mut h);
                    let seed = h
                        .finish()
                        .wrapping_add(auto_seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
                    let mut fp_h = DefaultHasher::new();
                    seed.hash(&mut fp_h);
                    src_grid.width().hash(&mut fp_h);
                    src_grid.height().hash(&mut fp_h);
                    for y in 0..src_grid.height() {
                        for x in 0..src_grid.width() {
                            src_grid.get(x, y).hash(&mut fp_h);
                        }
                    }
                    def.auto_rule_groups.len().hash(&mut fp_h);
                    for g in &def.auto_rule_groups {
                        g.id.hash(&mut fp_h);
                        g.active.hash(&mut fp_h);
                        g.rules.len().hash(&mut fp_h);
                        for r in &g.rules {
                            r.id.hash(&mut fp_h);
                            r.active.hash(&mut fp_h);
                            r.pattern.hash(&mut fp_h);
                            r.exclude_pattern.hash(&mut fp_h);
                            r.tile_rects.hash(&mut fp_h);
                            r.chance.to_bits().hash(&mut fp_h);
                            r.break_on_match.hash(&mut fp_h);
                        }
                    }
                    let fp = fp_h.finish();
                    if let Some(timer) = hash_timer {
                        let elapsed = timer.elapsed();
                        hash_time += elapsed;
                        perf.hash += elapsed;
                    }
                    let tiles = WORLD_AUTO_CACHE.with(|c| {
                        let cached = c
                            .borrow()
                            .get(&(level.id, def.id))
                            .filter(|(cfp, _)| *cfp == fp)
                            .map(|(_, t)| Arc::clone(t));
                        if let Some(t) = cached {
                            t
                        } else {
                            let biomes: Vec<String> = level.biome.iter().cloned().collect();
                            let t = Arc::new(evaluate_auto_rules_with_excludes(
                                src_grid,
                                src_vals,
                                &def.auto_rule_groups,
                                &def.exclude_tiles,
                                &biomes,
                                None,
                                seed,
                            ));
                            c.borrow_mut()
                                .insert((level.id, def.id), (fp, Arc::clone(&t)));
                            t
                        }
                    });
                    let fallback_ts = def.primary_tileset_id();
                    for tile in tiles.iter().rev() {
                        let Some(ts_id) = tile.tileset_id.or(fallback_ts) else {
                            continue;
                        };
                        let r = Rect::from_min_size(
                            egui::pos2(
                                screen_rect.min.x + tile.x as f32 * cell_w,
                                screen_rect.min.y + tile.y as f32 * cell_h,
                            ),
                            vec2(cell_w.max(1.0), cell_h.max(1.0)),
                        );
                        push_tile(
                            &mut batches,
                            &mut draw_order,
                            ts_id,
                            tile.tile_id,
                            tile.flip_x,
                            tile.flip_y,
                            r,
                            egui::Color32::WHITE
                                .gamma_multiply((tile.alpha * alpha).clamp(0.0, 1.0)),
                        );
                    }
                } else if let Some(LayerData::IntGrid(grid)) = layer_inst.map(|i| &i.data) {
                    if perf.enabled {
                        perf.intgrid_cells += u64::from(grid.width()) * u64::from(grid.height());
                    }
                    let mut color_lut = HashMap::<i32, egui::Color32>::new();
                    for v in &def.int_grid_values {
                        color_lut.insert(
                            v.value,
                            egui::Color32::from_rgba_unmultiplied(
                                v.color[0], v.color[1], v.color[2], v.color[3],
                            ),
                        );
                    }
                    for gy in 0..grid.height() {
                        for gx in 0..grid.width() {
                            let Some(&val) = grid.get(gx, gy) else {
                                continue;
                            };
                            if val == 0 {
                                continue;
                            }
                            let c = color_lut
                                .get(&val)
                                .copied()
                                .unwrap_or_else(|| egui::Color32::from_rgb(90, 140, 200))
                                .gamma_multiply(alpha * 0.85);
                            let r = Rect::from_min_size(
                                egui::pos2(
                                    screen_rect.min.x + gx as f32 * cell_w,
                                    screen_rect.min.y + gy as f32 * cell_h,
                                ),
                                vec2(cell_w.max(1.0), cell_h.max(1.0)),
                            );
                            let base = fallback_mesh.vertices.len() as u32;
                            let uv = egui::Pos2::ZERO;
                            fallback_mesh.vertices.push(egui::epaint::Vertex {
                                pos: r.left_top(),
                                uv,
                                color: c,
                            });
                            fallback_mesh.vertices.push(egui::epaint::Vertex {
                                pos: r.right_top(),
                                uv,
                                color: c,
                            });
                            fallback_mesh.vertices.push(egui::epaint::Vertex {
                                pos: r.right_bottom(),
                                uv,
                                color: c,
                            });
                            fallback_mesh.vertices.push(egui::epaint::Vertex {
                                pos: r.left_bottom(),
                                uv,
                                color: c,
                            });
                            fallback_mesh.indices.extend_from_slice(&[
                                base,
                                base + 1,
                                base + 2,
                                base,
                                base + 2,
                                base + 3,
                            ]);
                        }
                    }
                }
            }
            LayerKind::Entities => {}
        }
    }

    if let Some(timer) = mesh_timer {
        perf.mesh += timer.elapsed().saturating_sub(hash_time);
    }
    if perf.enabled {
        perf.mesh_vertices += fallback_mesh.vertices.len() as u64;
    }
    let submit_timer = perf.enabled.then(Instant::now);
    if !fallback_mesh.is_empty() {
        painter.add(egui::Shape::mesh(fallback_mesh));
    }
    for ts_id in draw_order {
        if let Some(Some(b)) = batches.remove(&ts_id) {
            if perf.enabled {
                perf.mesh_vertices += b.mesh.vertices.len() as u64;
            }
            if !b.mesh.is_empty() {
                painter.add(egui::Shape::mesh(b.mesh));
            }
        }
    }
    if let Some(timer) = submit_timer {
        perf.submit += timer.elapsed();
    }
}
