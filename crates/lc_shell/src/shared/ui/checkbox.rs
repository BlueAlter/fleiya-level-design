//! Standardized square-cornered theme-aware checkbox (`CornerRadius::ZERO`).

use egui::{
    vec2, Align, Color32, CornerRadius, CursorIcon, Layout, Pos2, Response, RichText, Sense,
    Stroke, StrokeKind, Ui,
};
use lc_canvas::icons::{paint_icon, Icon};
use lc_canvas::theme::{self, Tokens};

use super::workspace_metrics::CONTROL_HEIGHT_FORM;

/// Size in pixels of the square checkbox indicator box.
pub const CHECKBOX_BOX_SIZE: f32 = 18.0;

/// Renders a crisp square checkbox matching PhotoCraft theme `Tokens`, vertically centered to
/// [`CONTROL_HEIGHT_FORM`] (`32.0 px`).
///
/// Both clicking the box and clicking the label toggle `checked`.
pub fn styled_checkbox(ui: &mut Ui, t: &Tokens, checked: &mut bool, label: &str) -> Response {
    let mut inner_resp: Option<Response> = None;
    let row_resp = ui
        .horizontal(|ui| {
            ui.set_min_height(CONTROL_HEIGHT_FORM);
            ui.spacing_mut().item_spacing.x = 8.0;
            let enabled = ui.is_enabled();
            let label_col = if enabled { t.ink } else { t.muted };
            let resp = ui.allocate_ui_with_layout(
                vec2(CHECKBOX_BOX_SIZE, CONTROL_HEIGHT_FORM),
                Layout::left_to_right(Align::Center),
                |ui| paint_checkbox_box(ui, t, checked),
            );
            let mut combined = resp.inner;
            if !label.is_empty() {
                let mut lbl_resp = ui.add(
                    egui::Label::new(RichText::new(label).color(label_col)).sense(Sense::click()),
                );
                if enabled {
                    lbl_resp = lbl_resp.on_hover_cursor(CursorIcon::PointingHand);
                }
                if enabled && lbl_resp.clicked() && !combined.clicked() {
                    *checked = !*checked;
                    combined.mark_changed();
                }
                combined = combined.union(lbl_resp);
            }
            inner_resp = Some(combined);
        })
        .response;
    inner_resp.unwrap_or(row_resp)
}

/// Renders a standalone square checkbox without label text inside a [`CONTROL_HEIGHT_FORM`] slot.
pub fn styled_checkbox_square(ui: &mut Ui, t: &Tokens, checked: &mut bool) -> Response {
    ui.allocate_ui_with_layout(
        vec2(CHECKBOX_BOX_SIZE, CONTROL_HEIGHT_FORM),
        Layout::left_to_right(Align::Center),
        |ui| paint_checkbox_box(ui, t, checked),
    )
    .inner
}

fn blend_color(a: Color32, b: Color32, factor: f32) -> Color32 {
    let f = factor.clamp(0.0, 1.0);
    let inv = 1.0 - f;
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 * inv + b.r() as f32 * f).round() as u8,
        (a.g() as f32 * inv + b.g() as f32 * f).round() as u8,
        (a.b() as f32 * inv + b.b() as f32 * f).round() as u8,
        255,
    )
}

fn checkbox_colors(
    t: &Tokens,
    checked: bool,
    hovered_or_focused: bool,
    enabled: bool,
) -> (Color32, Color32, Color32) {
    if !enabled {
        return if checked {
            (t.faint, t.faint, t.invert_fg)
        } else {
            (theme::tint(t.ink, 0.03), t.line_strong, t.invert_fg)
        };
    }

    if checked {
        let border = if hovered_or_focused {
            t.accent_ink
        } else {
            t.accent
        };
        (t.accent, border, t.invert_fg)
    } else if hovered_or_focused {
        (theme::tint(t.accent, 0.16), t.accent, t.invert_fg)
    } else {
        // Subtle ink tint + strong neutral outline so unchecked boxes never vanish into
        // `t.bg`, `t.panel`, or `t.sunken` cards before hover.
        let fill = theme::tint(t.ink, if t.dark { 0.08 } else { 0.06 });
        let border = blend_color(t.line_strong, t.faint, 0.65);
        (fill, border, t.invert_fg)
    }
}

fn paint_checkbox_box(ui: &mut Ui, t: &Tokens, checked: &mut bool) -> Response {
    let enabled = ui.is_enabled();
    let (rect, mut resp) =
        ui.allocate_exact_size(vec2(CHECKBOX_BOX_SIZE, CHECKBOX_BOX_SIZE), Sense::click());
    if enabled {
        resp = resp.on_hover_cursor(CursorIcon::PointingHand);
        if resp.clicked() {
            *checked = !*checked;
            resp.mark_changed();
        }
    }

    if ui.is_rect_visible(rect) {
        let hovered_or_focused = enabled && (resp.hovered() || resp.has_focus());
        paint_checkbox_indicator(ui.painter(), t, rect, *checked, hovered_or_focused);
    }

    resp
}

/// Paints a checkbox indicator inside `rect` using the same theme colours as
/// [`styled_checkbox`]. The caller owns the input handling; this only draws.
pub fn paint_checkbox_indicator(
    painter: &egui::Painter,
    t: &Tokens,
    rect: egui::Rect,
    checked: bool,
    hovered_or_focused: bool,
) {
    let (fill, border_col, check_col) = checkbox_colors(t, checked, hovered_or_focused, true);
    painter.rect_filled(rect, CornerRadius::ZERO, fill);
    painter.rect_stroke(
        rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, border_col),
        StrokeKind::Inside,
    );
    if checked {
        paint_icon(
            painter,
            Pos2::new(rect.center().x, rect.center().y),
            Icon::Check,
            12.0,
            check_col,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{vec2, Context, Pos2, RawInput, Rect};
    use lc_canvas::theme::{self, ThemeChoice};

    #[test]
    fn styled_checkbox_toggles_on_click_and_uses_zero_radius() {
        let ctx = Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, ThemeChoice::Dark);
        let t = Tokens::get(&ctx);

        let mut val = false;
        let full = Rect::from_min_size(Pos2::ZERO, vec2(240.0, 64.0));

        // Initial render to determine center of checkbox box
        let mut out0 = ctx.run_ui(
            RawInput {
                screen_rect: Some(full),
                ..Default::default()
            },
            |ui| {
                styled_checkbox(ui, &t, &mut val, "Active");
            },
        );
        out0.textures_delta.clear();
        let box_rect = out0
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Rect(r)
                    if (r.rect.width() - CHECKBOX_BOX_SIZE).abs() < 0.5
                        && (r.rect.height() - CHECKBOX_BOX_SIZE).abs() < 0.5 =>
                {
                    assert_eq!(r.corner_radius, CornerRadius::ZERO);
                    Some(r.rect)
                }
                _ => None,
            })
            .expect("checkbox rect must render at 18x18");

        let click = box_rect.center();
        for pressed in [true, false] {
            let mut out = ctx.run_ui(
                RawInput {
                    screen_rect: Some(full),
                    events: vec![
                        egui::Event::PointerMoved(click),
                        egui::Event::PointerButton {
                            pos: click,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                },
                |ui| {
                    styled_checkbox(ui, &t, &mut val, "Active");
                },
            );
            out.textures_delta.clear();
        }
        assert!(val, "clicking styled_checkbox must toggle value to true");
    }

    #[test]
    fn normal_unchecked_checkbox_contrasts_with_all_surfaces() {
        for tokens in [
            Tokens::DARK,
            Tokens::LIGHT,
            Tokens::PRO_DARK,
            Tokens::SOLARIZED_DARK,
            Tokens::NORD_LIGHT,
            Tokens::EVERFOREST_DARK,
            Tokens::SOFT_DARK,
        ] {
            let (fill, border, _) = checkbox_colors(&tokens, false, false, true);
            assert!(
                fill.a() > 0 && fill != tokens.sunken && fill != tokens.bg && fill != tokens.panel,
                "unchecked normal fill must not match container tokens"
            );
            for bg in [tokens.bg, tokens.panel, tokens.sunken] {
                let dr = (border.r() as i32 - bg.r() as i32).abs();
                let dg = (border.g() as i32 - bg.g() as i32).abs();
                let db = (border.b() as i32 - bg.b() as i32).abs();
                assert!(
                    dr + dg + db >= 30,
                    "border {:?} lacks contrast against background {:?} (delta={})",
                    border,
                    bg,
                    dr + dg + db
                );
            }
        }
    }
}
