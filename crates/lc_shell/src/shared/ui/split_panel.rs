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
        let max_left =
            (total_width - self.min_right_width - SPLITTER_WIDTH).max(self.min_left_width);
        let left_width = ui
            .ctx()
            .data_mut(|d| d.get_persisted::<f32>(self.id))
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
            let new_width =
                (left_width + splitter_resp.drag_delta().x).clamp(self.min_left_width, max_left);
            ui.ctx()
                .data_mut(|d| d.insert_persisted(self.id, new_width));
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

/// Locks a panel's inner content to its allocated `available_size()` so
/// overflowing children or scrollbar reservations never cause a resizable
/// `egui::Panel` to auto-widen on subsequent frames.
pub fn lock_panel_content_width(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    let avail = ui.available_size();
    let (rect, _) = ui.allocate_exact_size(avail, Sense::hover());
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child.set_max_width(rect.width());
    add_contents(&mut child);
}

/// Renders a dialog-window-style title bar header for panels (`t.sunken` fill,
/// `WORKSPACE_PADDING` horizontal margin, bold title, optional right-side content,
/// and a crisp bottom separator line).
pub fn render_panel_title_bar(
    ui: &mut Ui,
    t: &lc_canvas::theme::Tokens,
    title: &str,
    right_fn: impl FnOnce(&mut Ui),
) {
    let h_pad = super::workspace_metrics::WORKSPACE_PADDING as i8;
    let frame_resp = egui::Frame::new()
        .fill(t.sunken)
        .inner_margin(egui::Margin::symmetric(h_pad, 7))
        .show(ui, |ui| {
            let w = ui.available_width();
            ui.set_width(w);
            ui.set_max_width(w);
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(title)
                        .size(12.0)
                        .strong()
                        .color(t.ink_strong),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    right_fn(ui);
                });
            });
        });
    ui.painter().hline(
        frame_resp.response.rect.x_range(),
        frame_resp.response.rect.bottom(),
        egui::Stroke::new(1.0, t.line_strong),
    );
}

/// Side placement for [`SidePanelShell`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelSide {
    Left,
    Right,
}

/// Shared resizable side panel shell with optional header and footer slots.
pub struct SidePanelShell {
    id: Id,
    side: PanelSide,
    default_width: f32,
    min_width: f32,
    max_width: f32,
    use_header: bool,
    use_footer: bool,
}

impl SidePanelShell {
    /// Creates a new resizable side panel shell.
    pub fn new(id_source: impl AsId, side: PanelSide) -> Self {
        Self {
            id: Id::new(id_source),
            side,
            default_width: 280.0,
            min_width: 220.0,
            max_width: 480.0,
            use_header: false,
            use_footer: false,
        }
    }

    pub fn default_width(mut self, width: f32) -> Self {
        self.default_width = width;
        self
    }

    pub fn min_width(mut self, width: f32) -> Self {
        self.min_width = width;
        self
    }

    pub fn max_width(mut self, width: f32) -> Self {
        self.max_width = width;
        self
    }

    /// Enables or disables the top header bar.
    pub fn use_header(mut self, use_header: bool) -> Self {
        self.use_header = use_header;
        self
    }

    /// Enables or disables the bottom footer bar.
    pub fn use_footer(mut self, use_footer: bool) -> Self {
        self.use_footer = use_footer;
        self
    }

    /// Shows the resizable side panel with optional header and footer slots.
    pub fn show(
        self,
        ui: &mut Ui,
        fill: egui::Color32,
        stroke_color: egui::Color32,
        header_fn: impl FnOnce(&mut Ui),
        body_fn: impl FnOnce(&mut Ui),
        footer_fn: impl FnOnce(&mut Ui),
    ) {
        let panel = match self.side {
            PanelSide::Left => egui::Panel::left(self.id),
            PanelSide::Right => egui::Panel::right(self.id),
        };
        panel
            .default_size(self.default_width)
            .min_size(self.min_width)
            .max_size(self.max_width)
            .resizable(true)
            .frame(egui::Frame::new().fill(fill))
            .show(ui, |ui| {
                lock_panel_content_width(ui, |ui| {
                    let panel_w = ui.available_width();
                    ui.set_max_width(panel_w);
                    if self.use_header {
                        egui::Frame::new()
                            .inner_margin(egui::Margin::symmetric(10, 8))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                header_fn(ui);
                            });
                        ui.painter().hline(
                            ui.available_rect_before_wrap().x_range(),
                            ui.cursor().min.y,
                            egui::Stroke::new(1.0, stroke_color),
                        );
                    }

                    if self.use_footer {
                        egui::Panel::bottom(self.id.with("footer"))
                            .frame(
                                egui::Frame::new()
                                    .fill(fill)
                                    .inner_margin(egui::Margin::symmetric(10, 8)),
                            )
                            .show(ui, |ui| {
                                ui.painter().hline(
                                    ui.max_rect().x_range(),
                                    ui.max_rect().top(),
                                    egui::Stroke::new(1.0, stroke_color),
                                );
                                footer_fn(ui);
                            });
                    }

                    egui::Frame::new()
                        .fill(fill)
                        .inner_margin(egui::Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            ui.set_max_width(ui.available_width());
                            body_fn(ui);
                        });
                });
            });
    }
}

/// Locks a container to an exact `[width, height]` so dynamic child content can never auto-resize it.
pub fn lock_fixed_bounds(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    add_contents: impl FnOnce(&mut egui::Ui),
) {
    let clamped = egui::vec2(size.x.max(1.0), size.y.max(1.0));
    ui.allocate_ui_with_layout(clamped, egui::Layout::top_down(egui::Align::Min), |ui| {
        ui.set_min_size(clamped);
        ui.set_max_size(clamped);
        add_contents(ui);
    });
}
