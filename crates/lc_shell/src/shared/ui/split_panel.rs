//! Resizable split panel helper for definition workspaces (Enums, Entities, Tilesets).
//!
//! Enforces a minimum left-pane width (default `220.0`) and allows free expansion
//! up to the remaining workspace width minus `min_right_width`.

use egui::{AsId, CursorIcon, Id, Sense, Ui};

const SPLITTER_WIDTH: f32 = 6.0;

/// Reusable horizontal split panel with a draggable divider.
pub struct ResizableSplitPanel {
    id: Id,
    default_left_width: f32,
    min_left_width: f32,
    min_right_width: f32,
}

impl ResizableSplitPanel {
    /// Creates a new split panel keyed by `id_source`.
    pub fn new(id_source: impl AsId) -> Self {
        Self {
            id: Id::new(id_source),
            default_left_width: 220.0,
            min_left_width: 220.0,
            min_right_width: 240.0,
        }
    }

    /// Sets the minimum width of the left pane.
    pub fn min_left_width(mut self, width: f32) -> Self {
        self.min_left_width = width;
        self
    }

    /// Sets the minimum width of the right pane.
    pub fn min_right_width(mut self, width: f32) -> Self {
        self.min_right_width = width;
        self
    }

    /// Computes `(left_width, right_width, max_left, total_height)` for the current `ui`.
    pub fn measure(&self, ui: &Ui) -> (f32, f32, f32, f32) {
        let total_width = ui.available_width();
        let total_height = ui.available_height();
        let max_left = (total_width - self.min_right_width - SPLITTER_WIDTH).max(self.min_left_width);
        let left_width = ui
            .ctx()
            .data(|d| d.get_temp::<f32>(self.id))
            .unwrap_or(self.default_left_width)
            .clamp(self.min_left_width, max_left);
        let right_width = (total_width - left_width - SPLITTER_WIDTH).max(1.0);
        (left_width, right_width, max_left, total_height)
    }

    /// Renders the draggable vertical splitter and updates the persisted left width.
    pub fn splitter(&self, ui: &mut Ui, left_width: f32, max_left: f32, total_height: f32) {
        let (splitter_rect, splitter_resp) =
            ui.allocate_exact_size(egui::vec2(SPLITTER_WIDTH, total_height), Sense::drag());

        if splitter_resp.hovered() || splitter_resp.dragged() {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }

        if splitter_resp.dragged() {
            let new_width = (left_width + splitter_resp.drag_delta().x)
                .clamp(self.min_left_width, max_left);
            ui.ctx().data_mut(|d| d.insert_temp(self.id, new_width));
        }

        let active = splitter_resp.hovered() || splitter_resp.dragged();
        let line_color = if active {
            ui.visuals().selection.stroke.color
        } else {
            ui.visuals().widgets.noninteractive.bg_stroke.color
        };
        ui.painter().vline(
            splitter_rect.center().x,
            splitter_rect.y_range(),
            egui::Stroke::new(if active { 2.0 } else { 1.0 }, line_color),
        );
    }
}
