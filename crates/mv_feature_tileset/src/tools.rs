//! Interactive canvas tools for painting, erasing, rectangle fill, flood fill, and eyedropper on Tiles and IntGrid layers.

use egui::{Key, PointerButton};
use glam::UVec2;
use mv_canvas::ids::next_stroke_id;
use mv_core::layer::LayerKind;
use mv_ui_api::canvas::{CanvasCtx, CanvasTool};
use mv_ui_api::context::EditorCtx;

use crate::brush::{pattern_tiles, stamp_cells};
use crate::clipboard::CanvasClipboard;
pub use crate::fill_tools::{EyedropperTool, FillTool};
pub use crate::select::SelectTool;

use crate::paint_commands::{FillValue, PaintIntGridCommand, PaintTilesCommand, RectCommand};

/// Resolves the target `IntGrid` layer definition ID for `active_layer_id`.
/// For `LayerKind::IntGrid`, returns `Some(active_layer_id)`.
/// For `LayerKind::Auto`, returns `auto_source_layer_def_id` if it points to a valid `IntGrid` layer.
pub(crate) fn resolve_intgrid_target(
    defs: &mv_core::defs::Definitions,
    active_layer_id: mv_core::id::LayerDefId,
) -> Option<mv_core::id::LayerDefId> {
    let def = defs.layer(active_layer_id)?;
    match def.kind {
        LayerKind::IntGrid => Some(active_layer_id),
        LayerKind::Auto => def.auto_source_layer_def_id.filter(|src_id| {
            defs.layer(*src_id)
                .is_some_and(|src| src.kind == LayerKind::IntGrid)
        }),
        _ => None,
    }
}

pub(crate) fn resolve_intgrid_value(
    cx: &EditorCtx,
    active_layer_id: mv_core::id::LayerDefId,
) -> i32 {
    if let Some(v) = cx
        .active_tool_name()
        .strip_prefix("IntGrid:")
        .and_then(|s| s.parse::<i32>().ok())
    {
        return v;
    }
    if let Some(v) = cx.active_intgrid_value() {
        return v;
    }
    let target_id =
        resolve_intgrid_target(&cx.project().defs, active_layer_id).unwrap_or(active_layer_id);
    cx.project()
        .defs
        .layer(target_id)
        .and_then(|l| l.int_grid_values.first().map(|v| v.value))
        .unwrap_or(1)
}

/// Canvas tool for painting tiles or integer values.
#[derive(Debug)]
pub struct PaintTool {
    kind: LayerKind,
    active_stroke_id: Option<u64>,
    pub flip_x: bool,
    pub flip_y: bool,
}

impl PaintTool {
    /// Constructs a new `PaintTool` for the given layer kind.
    pub fn new(kind: LayerKind) -> Self {
        Self {
            kind,
            active_stroke_id: None,
            flip_x: false,
            flip_y: false,
        }
    }

    /// Handles keyboard shortcut toggles (X for Flip X, Y for Flip Y).
    pub fn handle_shortcuts(&mut self, cv: &mut CanvasCtx, cx: &mut EditorCtx) {
        if cv.response.hovered() {
            let (flip_x_pressed, flip_y_pressed) = cv
                .response
                .ctx
                .input(|i| (i.key_pressed(Key::X), i.key_pressed(Key::Y)));

            if flip_x_pressed {
                self.flip_x = !self.flip_x;
                cx.status(format!("Tile Flip X: {}", self.flip_x));
            }
            if flip_y_pressed {
                self.flip_y = !self.flip_y;
                cx.status(format!("Tile Flip Y: {}", self.flip_y));
            }
        }
    }
}

impl CanvasTool for PaintTool {
    fn name(&self) -> &str {
        "Paint"
    }

    fn on_input(&mut self, cv: &mut CanvasCtx, cx: &mut EditorCtx) {
        self.handle_shortcuts(cv, cx);

        let active_layer_id = cv.active_layer_id.or_else(|| {
            cx.project()
                .level(cv.active_level_id)
                .and_then(|l| l.layers.first().map(|layer| layer.def_id))
        });
        let active_layer_id = match active_layer_id {
            Some(id) => id,
            None => return,
        };

        let is_drag = cv.response.dragged_by(PointerButton::Secondary)
            || cv.response.dragged_by(PointerButton::Primary);
        let is_click = cv.response.clicked_by(PointerButton::Secondary)
            || cv.response.clicked_by(PointerButton::Primary);

        if is_drag || is_click {
            let grid_pos = match cv.grid_pos {
                Some(pos) if pos.x >= 0 && pos.y >= 0 => pos,
                _ => return,
            };

            let stroke_id = *self.active_stroke_id.get_or_insert_with(next_stroke_id);

            let layer_kind = cx
                .project()
                .defs
                .layers
                .iter()
                .find(|l| l.id == active_layer_id)
                .map(|l| l.kind)
                .unwrap_or(self.kind);

            match layer_kind {
                LayerKind::Tiles => {
                    if let Some(ts) = cx.tile_selection() {
                        let cells = stamp_cells(
                            ts,
                            UVec2::new(grid_pos.x as u32, grid_pos.y as u32),
                            self.flip_x,
                            self.flip_y,
                        );

                        let cmd = PaintTilesCommand::with_stroke(
                            cv.active_level_id,
                            active_layer_id,
                            cells,
                            stroke_id,
                        );
                        cx.exec(cmd);
                    }
                }
                LayerKind::IntGrid | LayerKind::Auto => {
                    if let Some(target_id) =
                        resolve_intgrid_target(&cx.project().defs, active_layer_id)
                    {
                        let val = resolve_intgrid_value(cx, active_layer_id);
                        let cmd = PaintIntGridCommand::with_stroke(
                            cv.active_level_id,
                            target_id,
                            vec![(grid_pos.x as u32, grid_pos.y as u32, val)],
                            stroke_id,
                        );
                        cx.exec(cmd);
                    }
                }
                _ => {}
            }
        }

        if !is_drag && self.active_stroke_id.is_some() {
            self.active_stroke_id = None;
        }
    }
}

/// Canvas tool for erasing tiles or resetting integer values.
#[derive(Debug)]
pub struct EraseTool {
    kind: LayerKind,
    active_stroke_id: Option<u64>,
}

impl EraseTool {
    /// Constructs a new `EraseTool` for the given layer kind.
    pub fn new(kind: LayerKind) -> Self {
        Self {
            kind,
            active_stroke_id: None,
        }
    }
}

impl CanvasTool for EraseTool {
    fn name(&self) -> &str {
        "Erase"
    }

    fn on_input(&mut self, cv: &mut CanvasCtx, cx: &mut EditorCtx) {
        let active_layer_id = cv.active_layer_id.or_else(|| {
            cx.project()
                .level(cv.active_level_id)
                .and_then(|l| l.layers.first().map(|layer| layer.def_id))
        });
        let active_layer_id = match active_layer_id {
            Some(id) => id,
            None => return,
        };

        let is_drag = cv.response.dragged_by(PointerButton::Secondary)
            || cv.response.dragged_by(PointerButton::Primary);
        let is_click = cv.response.clicked_by(PointerButton::Secondary)
            || cv.response.clicked_by(PointerButton::Primary);

        if is_drag || is_click {
            let grid_pos = match cv.grid_pos {
                Some(pos) if pos.x >= 0 && pos.y >= 0 => pos,
                _ => return,
            };

            let stroke_id = *self.active_stroke_id.get_or_insert_with(next_stroke_id);

            let layer_kind = cx
                .project()
                .defs
                .layers
                .iter()
                .find(|l| l.id == active_layer_id)
                .map(|l| l.kind)
                .unwrap_or(self.kind);

            match layer_kind {
                LayerKind::Tiles => {
                    let cmd = PaintTilesCommand::with_stroke(
                        cv.active_level_id,
                        active_layer_id,
                        vec![(grid_pos.x as u32, grid_pos.y as u32, None)],
                        stroke_id,
                    );
                    cx.exec(cmd);
                }
                LayerKind::IntGrid | LayerKind::Auto => {
                    if let Some(target_id) =
                        resolve_intgrid_target(&cx.project().defs, active_layer_id)
                    {
                        let cmd = PaintIntGridCommand::with_stroke(
                            cv.active_level_id,
                            target_id,
                            vec![(grid_pos.x as u32, grid_pos.y as u32, 0)],
                            stroke_id,
                        );
                        cx.exec(cmd);
                    }
                }
                _ => {}
            }
        }

        if !is_drag && self.active_stroke_id.is_some() {
            self.active_stroke_id = None;
        }
    }
}

/// Canvas tool for dragging rectangular tile or integer fills.
#[derive(Debug)]
pub struct RectTool {
    kind: LayerKind,
    start_grid: Option<UVec2>,
    current_grid: Option<UVec2>,
    is_erase: bool,
    active_stroke_id: Option<u64>,
    pub flip_x: bool,
    pub flip_y: bool,
}

impl RectTool {
    /// Constructs a new `RectTool` for the given layer kind.
    pub fn new(kind: LayerKind) -> Self {
        Self {
            kind,
            start_grid: None,
            current_grid: None,
            is_erase: false,
            active_stroke_id: None,
            flip_x: false,
            flip_y: false,
        }
    }

    /// Runs rectangle fill (`erase = false`) or rectangle erase (`erase = true`).
    pub fn run_rect(&mut self, cv: &mut CanvasCtx, cx: &mut EditorCtx, erase: bool) {
        let active_layer_id = cv.active_layer_id.or_else(|| {
            cx.project()
                .level(cv.active_level_id)
                .and_then(|l| l.layers.first().map(|layer| layer.def_id))
        });
        let active_layer_id = match active_layer_id {
            Some(id) => id,
            None => return,
        };

        let layer_kind = cx
            .project()
            .defs
            .layers
            .iter()
            .find(|l| l.id == active_layer_id)
            .map(|l| l.kind)
            .unwrap_or(self.kind);

        let btn = if erase {
            PointerButton::Secondary
        } else {
            PointerButton::Primary
        };

        if cv.response.drag_started_by(btn) {
            if let Some(pos) = cv.grid_pos {
                if pos.x >= 0 && pos.y >= 0 {
                    let g = UVec2::new(pos.x as u32, pos.y as u32);
                    self.start_grid = Some(g);
                    self.current_grid = Some(g);
                    self.is_erase = erase;
                    self.active_stroke_id = Some(next_stroke_id());
                }
            }
        }

        if cv.response.dragged_by(btn) {
            if let Some(pos) = cv.grid_pos {
                if pos.x >= 0 && pos.y >= 0 {
                    self.current_grid = Some(UVec2::new(pos.x as u32, pos.y as u32));
                }
            }
        }

        if cv.response.drag_stopped_by(btn) {
            if let (Some(start), Some(current), Some(stroke_id)) =
                (self.start_grid, self.current_grid, self.active_stroke_id)
            {
                let fill_val = match layer_kind {
                    LayerKind::Tiles => {
                        if erase {
                            FillValue::Tile(None)
                        } else {
                            match cx.tile_selection() {
                                Some(ts) if ts.tiles.len() > 1 => FillValue::TilePattern {
                                    tiles: pattern_tiles(ts, self.flip_x, self.flip_y),
                                    width: ts.width.max(1),
                                },
                                Some(ts) => {
                                    let tile = ts.primary_tile().map(|mut t| {
                                        t.flip_x = self.flip_x;
                                        t.flip_y = self.flip_y;
                                        t
                                    });
                                    FillValue::Tile(tile)
                                }
                                None => FillValue::Tile(None),
                            }
                        }
                    }
                    LayerKind::IntGrid | LayerKind::Auto => {
                        if erase {
                            FillValue::Int(0)
                        } else {
                            FillValue::Int(resolve_intgrid_value(cx, active_layer_id))
                        }
                    }
                    _ => {
                        self.start_grid = None;
                        self.current_grid = None;
                        self.is_erase = false;
                        self.active_stroke_id = None;
                        return;
                    }
                };
                let target_layer_id = if matches!(layer_kind, LayerKind::IntGrid | LayerKind::Auto)
                {
                    match resolve_intgrid_target(&cx.project().defs, active_layer_id) {
                        Some(id) => id,
                        None => {
                            self.start_grid = None;
                            self.current_grid = None;
                            self.is_erase = false;
                            self.active_stroke_id = None;
                            return;
                        }
                    }
                } else {
                    active_layer_id
                };

                let cmd = RectCommand::with_stroke(
                    cv.active_level_id,
                    target_layer_id,
                    start,
                    current,
                    fill_val,
                    stroke_id,
                );
                cx.exec(cmd);
            }
            self.start_grid = None;
            self.current_grid = None;
            self.is_erase = false;
            self.active_stroke_id = None;
        }
    }

    fn render_overlay(
        &self,
        painter: &egui::Painter,
        cv: &CanvasCtx,
        cx: &EditorCtx,
        clipped_level_rect: egui::Rect,
    ) {
        let (Some(start), Some(current)) = (self.start_grid, self.current_grid) else {
            return;
        };
        let Some(level) = cx.project().level(cv.active_level_id) else {
            return;
        };
        let grid_size = cv
            .active_layer_id
            .and_then(|id| cx.project().defs.layer(id))
            .map(|d| glam::IVec2::new(d.grid_size.x.max(1) as i32, d.grid_size.y.max(1) as i32))
            .unwrap_or_else(|| glam::IVec2::splat(16));

        let min_x = start.x.min(current.x) as i32;
        let min_y = start.y.min(current.y) as i32;
        let max_x = start.x.max(current.x) as i32 + 1;
        let max_y = start.y.max(current.y) as i32 + 1;

        let tl = cv
            .viewport
            .grid_to_screen(glam::IVec2::new(min_x, min_y), level.world_pos, grid_size)
            .min;
        let br = cv
            .viewport
            .grid_to_screen(glam::IVec2::new(max_x, max_y), level.world_pos, grid_size)
            .min;
        let rect = egui::Rect::from_two_pos(tl, br).intersect(clipped_level_rect);
        if !rect.is_positive() {
            return;
        }

        let t = mv_canvas::theme::Tokens::get(painter.ctx());
        let color = if self.is_erase { t.bad } else { t.accent };
        painter.rect_filled(rect, 0.0, mv_canvas::theme::tint(color, 0.18));
        painter.rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.5, color),
            egui::StrokeKind::Inside,
        );

        let w = (max_x - min_x).max(1);
        let h = (max_y - min_y).max(1);
        painter.text(
            rect.left_top() + egui::vec2(4.0, 2.0),
            egui::Align2::LEFT_TOP,
            format!("{w}x{h}"),
            egui::FontId::monospace(10.0),
            t.ink_strong,
        );
    }
}

impl CanvasTool for RectTool {
    fn name(&self) -> &str {
        "Rectangle"
    }

    fn on_input(&mut self, cv: &mut CanvasCtx, cx: &mut EditorCtx) {
        self.run_rect(cv, cx, false);
    }
}

/// Unified composite canvas tool that dynamically delegates to sub-tools based on `cx.active_tool_name()`.
#[derive(Debug)]
pub struct TileCanvasTool {
    paint: PaintTool,
    erase: EraseTool,
    rect: RectTool,
    fill: FillTool,
    eyedropper: EyedropperTool,
    select: crate::select::SelectTool,
    clipboard: CanvasClipboard,
}

impl TileCanvasTool {
    /// Constructs a unified tile canvas tool.
    pub fn new(kind: LayerKind) -> Self {
        Self {
            paint: PaintTool::new(kind),
            erase: EraseTool::new(kind),
            rect: RectTool::new(kind),
            fill: FillTool::new(kind),
            eyedropper: EyedropperTool::new(kind),
            select: crate::select::SelectTool::new(kind),
            clipboard: CanvasClipboard::new(),
        }
    }
}

impl Default for TileCanvasTool {
    fn default() -> Self {
        Self::new(LayerKind::Tiles)
    }
}

impl CanvasTool for TileCanvasTool {
    fn name(&self) -> &str {
        "Tiles"
    }

    fn on_input(&mut self, cv: &mut CanvasCtx, cx: &mut EditorCtx) {
        if self.clipboard.handle_shortcuts(cv, cx) {
            return;
        }

        let ctrl_shift = cv.modifiers.command && cv.modifiers.shift;
        let alt = cv.modifiers.alt && !cv.modifiers.command && !cv.modifiers.shift;
        let ctrl_only = cv.modifiers.command && !cv.modifiers.shift && !cv.modifiers.alt;
        let shift_only = cv.modifiers.shift && !cv.modifiers.command && !cv.modifiers.alt;
        let f_down = cv.response.ctx.input(|i| i.key_down(Key::F));
        let secondary = cv.response.clicked_by(PointerButton::Secondary)
            || cv.response.drag_started_by(PointerButton::Secondary)
            || cv.response.dragged_by(PointerButton::Secondary)
            || cv.response.drag_stopped_by(PointerButton::Secondary);

        if ctrl_shift {
            self.select.on_input(cv, cx);
        } else if alt {
            self.eyedropper.on_input(cv, cx);
        } else if ctrl_only || f_down {
            self.fill.on_input(cv, cx);
        } else if shift_only {
            self.rect.run_rect(cv, cx, secondary);
        } else if secondary {
            self.erase.on_input(cv, cx);
        } else {
            self.paint.on_input(cv, cx);
        }
    }

    fn render_overlay(
        &self,
        painter: &egui::Painter,
        cv: &CanvasCtx,
        cx: &EditorCtx,
        clipped_level_rect: egui::Rect,
    ) {
        self.rect
            .render_overlay(painter, cv, cx, clipped_level_rect);
    }
}
