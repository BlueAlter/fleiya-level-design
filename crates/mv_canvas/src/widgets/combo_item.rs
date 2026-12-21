//! Themed ComboBox item widget with readable selected contrast and zero hover shift.
//!
//! Draws a constant-width `StrokeKind::Inside` outline (transparent when idle)
//! so hovering never resizes the item or shifts neighbouring rows.

use egui::{
    vec2, Align2, Color32, CornerRadius, Response, Sense, Stroke, StrokeKind, Ui, WidgetText,
};

use crate::theme::Tokens;

/// Renders one themed row inside an `egui::ComboBox` popup.
///
/// Selected rows use `t.invert_fg` on `t.accent` so the label stays readable
/// across both dark and light themes.
pub fn combo_item(ui: &mut Ui, selected: bool, label: impl Into<WidgetText>) -> Response {
    let t = Tokens::get(ui.ctx());
    let text: WidgetText = label.into();
    let pad_x = 8.0;
    let row_h: f32 = 24.0;
    let font_id = egui::TextStyle::Body.resolve(ui.style());
    let galley = text.into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, font_id);
    let desired_w = (galley.size().x + pad_x * 2.0).max(ui.available_width().max(0.0));
    let desired = vec2(desired_w, row_h.max(galley.size().y + 6.0));
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let (fill, fg, border_col) = if selected {
            (
                t.accent,
                t.invert_fg,
                if hovered {
                    t.ink_strong
                } else {
                    Color32::TRANSPARENT
                },
            )
        } else if hovered {
            (t.sunken, t.ink_strong, t.line_strong)
        } else {
            (Color32::TRANSPARENT, t.ink, Color32::TRANSPARENT)
        };

        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::same(2), fill);
        // Constant 1.0px inside stroke: hovering only changes color, never geometry.
        p.rect_stroke(
            rect,
            CornerRadius::same(2),
            Stroke::new(1.0, border_col),
            StrokeKind::Inside,
        );
        let text_pos = egui::pos2(rect.min.x + pad_x, rect.center().y);
        p.text(
            text_pos,
            Align2::LEFT_CENTER,
            galley.text(),
            egui::TextStyle::Body.resolve(ui.style()),
            fg,
        );
    }

    resp
}

/// Renders one themed selectable value row inside an `egui::ComboBox` popup.
pub fn combo_value<Value: PartialEq>(
    ui: &mut Ui,
    current_value: &mut Value,
    selected_value: Value,
    text: impl Into<WidgetText>,
) -> Response {
    let is_selected = *current_value == selected_value;
    let mut resp = combo_item(ui, is_selected, text);
    if resp.clicked() && !is_selected {
        *current_value = selected_value;
        resp.mark_changed();
    }
    resp
}

/// Convenience extension methods for rendering themed ComboBox rows on [`egui::Ui`].
pub trait ComboUiExt {
    /// Draws a themed ComboBox item with constant-width inside outline.
    fn combo_item(&mut self, selected: bool, label: impl Into<WidgetText>) -> Response;

    /// Draws a themed ComboBox value row that updates `current_value` on click.
    fn combo_value<Value: PartialEq>(
        &mut self,
        current_value: &mut Value,
        selected_value: Value,
        text: impl Into<WidgetText>,
    ) -> Response;
}

impl ComboUiExt for Ui {
    fn combo_item(&mut self, selected: bool, label: impl Into<WidgetText>) -> Response {
        combo_item(self, selected, label)
    }

    fn combo_value<Value: PartialEq>(
        &mut self,
        current_value: &mut Value,
        selected_value: Value,
        text: impl Into<WidgetText>,
    ) -> Response {
        combo_value(self, current_value, selected_value, text)
    }
}
