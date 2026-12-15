//! Theme-aware slider styling.
//!
//! egui paints the slider rail with `widgets.inactive.bg_fill`. The editor theme
//! maps that to [`Tokens::panel`], which is the same fill as cards and settings
//! panels, so the rail became invisible. [`themed_slider`] applies slider-only
//! visuals with a contrasting rail, an accent trailing fill and an outlined
//! handle, without touching other widgets.

use egui::{Response, Slider, Stroke, Ui};
use mv_canvas::theme::Tokens;

/// Height of the themed slider rail in points.
pub const SLIDER_RAIL_HEIGHT: f32 = 6.0;

/// Runs `add` inside a scope with slider-specific visuals applied.
pub fn slider_scope<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let t = Tokens::get(ui.ctx());
    ui.scope(|ui| {
        ui.spacing_mut().slider_rail_height = SLIDER_RAIL_HEIGHT;
        let v = ui.visuals_mut();
        v.slider_trailing_fill = true;
        v.selection.bg_fill = t.accent;
        // The rail always uses the inactive fill; keep it lighter than cards.
        v.widgets.inactive.bg_fill = t.line_strong;
        v.widgets.inactive.weak_bg_fill = t.line_strong;
        v.widgets.inactive.fg_stroke = Stroke::new(1.5, t.ink_strong);
        // Hovered/active handle: pressed well plus the same strong outline.
        v.widgets.hovered.bg_fill = t.sunken;
        v.widgets.hovered.weak_bg_fill = t.sunken;
        v.widgets.hovered.fg_stroke = Stroke::new(1.5, t.ink_strong);
        v.widgets.active.bg_fill = t.sunken;
        v.widgets.active.weak_bg_fill = t.sunken;
        v.widgets.active.fg_stroke = Stroke::new(1.5, t.ink_strong);
        add(ui)
    })
    .inner
}

/// Adds a [`Slider`] with the editor's themed rail, trailing fill and handle.
pub fn themed_slider(ui: &mut Ui, slider: Slider<'_>) -> Response {
    slider_scope(ui, |ui| ui.add(slider))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::epaint::RectShape;
    use egui::{Context, Pos2, RawInput, Rect};
    use mv_canvas::theme::{self, ThemeChoice};

    fn render_slider(value: f32) -> (Vec<RectShape>, Tokens) {
        let ctx = Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, ThemeChoice::Dark);
        let t = Tokens::get(&ctx);
        let mut value = value;
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(400.0, 120.0))),
                ..Default::default()
            },
            |ui| {
                ui.spacing_mut().slider_width = 180.0;
                themed_slider(ui, Slider::new(&mut value, 0.0..=100.0));
            },
        );
        out.textures_delta.clear();

        fn walk(shape: &egui::Shape, out: &mut Vec<RectShape>) {
            match shape {
                egui::Shape::Rect(r) => out.push(r.clone()),
                egui::Shape::Vec(v) => {
                    for child in v {
                        walk(child, out);
                    }
                }
                _ => {}
            }
        }
        let mut rects = Vec::new();
        for s in &out.shapes {
            walk(&s.shape, &mut rects);
        }
        (rects, t)
    }

    #[test]
    fn rail_uses_a_contrasting_fill() {
        let (rects, t) = render_slider(50.0);
        let rail = rects
            .iter()
            .find(|r| (r.rect.height() - SLIDER_RAIL_HEIGHT).abs() < 0.5)
            .expect("themed slider must paint a rail");
        assert_eq!(rail.fill, t.line_strong);
        assert_ne!(
            rail.fill, t.panel,
            "the rail must not blend into the settings card"
        );
    }

    #[test]
    fn trailing_fill_marks_the_current_value() {
        let (rects, t) = render_slider(50.0);
        let trailing = rects
            .iter()
            .filter(|r| (r.rect.height() - SLIDER_RAIL_HEIGHT).abs() < 0.5)
            .find(|r| r.fill == t.accent)
            .expect("the filled portion of the rail must use the accent color");
        assert!(
            trailing.rect.width() > 0.0,
            "a non-zero value must paint a trailing fill"
        );
    }

    #[test]
    fn handle_is_outlined_and_visible() {
        let (rects, t) = render_slider(50.0);
        let handle = rects
            .iter()
            .find(|r| {
                r.stroke.width >= 1.0
                    && r.stroke.color == t.ink_strong
                    && r.fill == t.line_strong
                    && r.rect.height() > SLIDER_RAIL_HEIGHT
            })
            .expect("themed slider must paint an outlined handle");
        assert!(handle.rect.width() > 0.0);
    }
}
