//! Interactive editor controls.

use egui::{
    vec2, Align, Color32, CornerRadius, CursorIcon, FontId, Frame, Id, Layout, Margin, Rect,
    Response, RichText, Sense, Stroke, StrokeKind, TextureId, Ui,
};

use super::primitives::{caps, paint_centred};
use crate::grid::draw_checkerboard;
use crate::icons::{self, paint_icon, Icon};
use crate::theme::{self, Tokens};

/// Visual weight of a button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    /// Inverted primary action.
    Primary,
    /// Outlined secondary action.
    Secondary,
    /// Borderless action.
    Ghost,
    /// Destructive action.
    Danger,
}

/// A square, mono-labelled button.
pub fn button(ui: &mut Ui, text: &str, kind: ButtonKind, enabled: bool) -> Response {
    button_impl(ui, text, kind, enabled, None)
}

/// A square, mono-labelled button with an exact size.
pub fn button_sized(
    ui: &mut Ui,
    text: &str,
    kind: ButtonKind,
    enabled: bool,
    size: egui::Vec2,
) -> Response {
    button_impl(ui, text, kind, enabled, Some(size))
}

fn button_impl(
    ui: &mut Ui,
    text: &str,
    kind: ButtonKind,
    enabled: bool,
    fixed_size: Option<egui::Vec2>,
) -> Response {
    let t = Tokens::get(ui.ctx());
    let galley = caps(
        ui,
        text,
        theme::HUD_SIZE,
        theme::mono_bold_for(ui.ctx()),
        theme::BUTTON_SPACING,
        t.ink,
    );
    let size = fixed_size.unwrap_or_else(|| vec2(galley.size().x + 20.0, theme::CONTROL_H));
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let hovered = enabled && resp.hovered();

    let (fill, stroke, ink) = match (kind, enabled, hovered) {
        (_, false, _) => (Color32::TRANSPARENT, t.line, t.faint),
        (ButtonKind::Primary, true, false) => (t.invert_bg, t.invert_bg, t.invert_fg),
        (ButtonKind::Primary, true, true) => (t.accent, t.accent, Color32::WHITE),
        (ButtonKind::Secondary, true, false) => (Color32::TRANSPARENT, t.line, t.ink),
        (ButtonKind::Secondary, true, true) => (t.sunken, t.line_strong, t.ink_strong),
        (ButtonKind::Ghost, true, false) => (Color32::TRANSPARENT, Color32::TRANSPARENT, t.muted),
        (ButtonKind::Ghost, true, true) => (t.sunken, Color32::TRANSPARENT, t.ink_strong),
        (ButtonKind::Danger, true, false) => (Color32::TRANSPARENT, t.bad, t.bad),
        (ButtonKind::Danger, true, true) => (t.bad, t.bad, Color32::WHITE),
    };

    {
        let p = ui.painter();
        if fill != Color32::TRANSPARENT {
            p.rect_filled(rect, CornerRadius::ZERO, fill);
        }
        if stroke != Color32::TRANSPARENT {
            p.rect_stroke(
                rect,
                CornerRadius::ZERO,
                Stroke::new(1.0, stroke),
                StrokeKind::Inside,
            );
        }
    }

    let galley = caps(
        ui,
        text,
        theme::HUD_SIZE,
        theme::mono_bold_for(ui.ctx()),
        theme::BUTTON_SPACING,
        ink,
    );
    paint_centred(ui, rect, galley, ink);

    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, text));
    if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    }
}

/// A square icon button with a tooltip.
pub fn icon_button(ui: &mut Ui, icon: Icon, tip: &str) -> Response {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) =
        ui.allocate_exact_size(vec2(theme::CONTROL_H, theme::CONTROL_H), Sense::click());
    let hovered = resp.hovered();
    {
        let p = ui.painter();
        if hovered {
            p.rect_filled(rect, CornerRadius::ZERO, t.sunken);
        }
        icons::paint_icon(
            p,
            rect.center(),
            icon,
            14.0,
            if hovered { t.ink_strong } else { t.muted },
        );
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
    resp.on_hover_text(tip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A tool toggle with an accent underline when active.
pub fn tool_button(ui: &mut Ui, text: &str, active: bool, tip: &str) -> Response {
    let t = Tokens::get(ui.ctx());
    let galley = caps(
        ui,
        text,
        theme::HUD_SIZE,
        theme::mono_for(ui.ctx()),
        theme::HUD_SPACING,
        t.ink,
    );
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 16.0, 26.0), Sense::click());
    let hovered = resp.hovered();
    let (fill, ink) = if active {
        (t.sunken, t.ink_strong)
    } else if hovered {
        (t.sunken, t.ink)
    } else {
        (Color32::TRANSPARENT, t.muted)
    };
    {
        let p = ui.painter();
        if fill != Color32::TRANSPARENT {
            p.rect_filled(rect, CornerRadius::ZERO, fill);
        }
        if active {
            p.hline(rect.x_range(), rect.max.y - 0.5, Stroke::new(1.0, t.accent));
        }
    }
    let galley = caps(
        ui,
        text,
        theme::HUD_SIZE,
        theme::mono_for(ui.ctx()),
        theme::HUD_SPACING,
        ink,
    );
    paint_centred(ui, rect, galley, ink);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    resp.on_hover_text(tip)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A dock/document tab. Active tabs are inverted with an accent underline.
pub fn dock_tab(ui: &mut Ui, text: &str, active: bool) -> Response {
    let galley = caps(
        ui,
        text,
        theme::HUD_SIZE,
        theme::mono_for(ui.ctx()),
        theme::HUD_SPACING,
        Tokens::get(ui.ctx()).ink,
    );
    dock_tab_sized(ui, text, active, galley.size().x + 20.0)
}

/// A dock/document tab with a fixed width, eliding long labels.
pub fn dock_tab_sized(ui: &mut Ui, text: &str, active: bool, width: f32) -> Response {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) =
        ui.allocate_exact_size(vec2(width.max(24.0), theme::TAB_H), Sense::click_and_drag());
    let hovered = resp.hovered();
    let (fill, ink) = if active {
        (t.bg, t.ink_strong)
    } else if hovered {
        (t.sunken, t.ink)
    } else {
        (t.panel, t.muted)
    };
    {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::ZERO, fill);
        if active {
            p.hline(rect.x_range(), rect.max.y - 0.5, Stroke::new(1.0, t.accent));
        }
        p.vline(rect.max.x - 0.5, rect.y_range(), t.hairline());
    }

    let format = egui::TextFormat {
        font_id: FontId::new(theme::HUD_SIZE, theme::mono_for(ui.ctx())),
        color: ink,
        extra_letter_spacing: theme::HUD_SPACING,
        ..Default::default()
    };
    let mut job = egui::text::LayoutJob::single_section(text.to_uppercase(), format);
    job.wrap = egui::text::TextWrapping::truncate_at_width((width - 16.0).max(0.0));
    let galley = ui.painter().layout_job(job);
    paint_centred(ui, rect, galley, ink);

    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A tree row with indentation and an inverted selected state.
pub fn tree_row(ui: &mut Ui, text: &str, selected: bool, depth: usize) -> Response {
    let t = Tokens::get(ui.ctx());
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, theme::ROW_H), Sense::click());
    let hovered = resp.hovered();
    let (fill, ink) = if selected {
        (t.invert_bg, t.invert_fg)
    } else if hovered {
        (t.sunken, t.ink_strong)
    } else {
        (Color32::TRANSPARENT, t.ink)
    };
    if fill != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
    }

    let text_x = rect.left() + 8.0 + depth as f32 * 12.0;
    let format = egui::TextFormat {
        font_id: FontId::new(12.0, theme::medium_for(ui.ctx())),
        color: ink,
        ..Default::default()
    };
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), format);
    job.wrap = egui::text::TextWrapping::truncate_at_width((rect.right() - text_x - 8.0).max(0.0));
    let galley = ui.painter().layout_job(job);
    ui.painter().galley_with_override_text_color(
        egui::pos2(text_x, rect.center().y - galley.size().y / 2.0),
        galley,
        ink,
    );

    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A toggle chip used for filters and compact options.
pub fn toggle_chip(ui: &mut Ui, text: &str, active: bool, accent: Color32) -> Response {
    let t = Tokens::get(ui.ctx());
    let galley = caps(
        ui,
        text,
        theme::HUD_SIZE,
        theme::mono_for(ui.ctx()),
        theme::HUD_SPACING,
        accent,
    );
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 14.0, 22.0), Sense::click());
    let hovered = resp.hovered();
    let (fill, stroke, ink) = if active {
        (theme::tint(accent, 0.14), accent, accent)
    } else if hovered {
        (t.sunken, t.line_strong, t.ink)
    } else {
        (Color32::TRANSPARENT, t.line, t.muted)
    };
    {
        let p = ui.painter();
        if fill != Color32::TRANSPARENT {
            p.rect_filled(rect, CornerRadius::ZERO, fill);
        }
        p.rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(1.0, stroke),
            StrokeKind::Inside,
        );
    }
    let galley = caps(
        ui,
        text,
        theme::HUD_SIZE,
        theme::mono_for(ui.ctx()),
        theme::HUD_SPACING,
        ink,
    );
    paint_centred(ui, rect, galley, ink);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, text));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A square 1:1 card showing a tile icon or a flat colour fallback.
///
/// Layer-aware panels use this to present IntGrid values and entity
/// definitions as icon cards instead of vertical list rows.
pub fn tile_icon_card(
    ui: &mut Ui,
    size: f32,
    label: &str,
    texture: Option<(TextureId, Rect)>,
    fallback: Color32,
    active: bool,
) -> Response {
    let t = Tokens::get(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let hovered = resp.hovered();

    if ui.is_rect_visible(rect) {
        let painter = ui.painter().with_clip_rect(rect);
        let inner = rect.shrink(1.0);
        painter.rect_filled(rect, CornerRadius::ZERO, t.panel);

        if let Some((texture_id, uv)) = texture {
            draw_checkerboard(&painter, inner, 8.0, &t);
            painter.image(texture_id, inner, uv, Color32::WHITE);
        } else {
            painter.rect_filled(inner, CornerRadius::ZERO, fallback);
        }

        let stroke = if active {
            Stroke::new(2.0, t.accent)
        } else if hovered {
            Stroke::new(1.0, t.ink_strong)
        } else {
            Stroke::new(1.0, t.line)
        };
        painter.rect_stroke(rect, CornerRadius::ZERO, stroke, StrokeKind::Inside);
    }

    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    resp.on_hover_text(label)
        .on_hover_cursor(CursorIcon::PointingHand)
}

/// A compact collapsible category group used by definition and palette panels.
///
/// Draws a 24 px header with a chevron, an upper-case label and an item count,
/// then the body while the group is expanded. `accent` tints the header; `None`
/// keeps the neutral (untagged / ungrouped) style. Collapse state is stored in
/// egui's temporary memory under `id`, so it survives panel resizes.
pub fn collapsible_group(
    ui: &mut Ui,
    t: &Tokens,
    id: Id,
    title: &str,
    count: usize,
    accent: Option<Color32>,
    body: impl FnOnce(&mut Ui),
) {
    let mut collapsed = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(id).unwrap_or(false));

    let group_w = ui.available_width().max(40.0);
    ui.set_max_width(group_w);

    Frame::new()
        .fill(Color32::TRANSPARENT)
        .stroke(t.hairline())
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(Margin::same(0))
        .show(ui, |ui| {
            ui.set_max_width(group_w);
            let header_w = group_w;
            let (header_rect, resp) = ui.allocate_exact_size(vec2(header_w, 24.0), Sense::click());
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            if resp.clicked() {
                collapsed = !collapsed;
                ui.ctx().data_mut(|d| d.insert_temp(id, collapsed));
            }

            if ui.is_rect_visible(header_rect) {
                let (base_alpha, hover_alpha) = if accent.is_some() {
                    (
                        if t.dark { 0.18 } else { 0.15 },
                        if t.dark { 0.28 } else { 0.24 },
                    )
                } else {
                    (
                        if t.dark { 0.09 } else { 0.07 },
                        if t.dark { 0.16 } else { 0.13 },
                    )
                };
                let accent_color = accent.unwrap_or(t.accent);
                let bg = theme::tint(
                    accent_color,
                    if resp.hovered() {
                        hover_alpha
                    } else {
                        base_alpha
                    },
                );
                let line_col = if accent.is_some() {
                    theme::tint(accent_color, 0.45)
                } else {
                    t.line
                };
                let painter = ui.painter();
                painter.rect_filled(header_rect, CornerRadius::ZERO, bg);
                painter.line_segment(
                    [header_rect.left_bottom(), header_rect.right_bottom()],
                    Stroke::new(1.0, line_col),
                );
                paint_icon(
                    painter,
                    egui::pos2(header_rect.min.x + 12.0, header_rect.center().y),
                    if collapsed {
                        Icon::ChevronRight
                    } else {
                        Icon::ChevronDown
                    },
                    10.0,
                    t.accent_ink,
                );
            }

            let text_rect = Rect::from_min_max(
                egui::pos2(header_rect.min.x + 24.0, header_rect.min.y),
                header_rect.max,
            );
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(text_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );
            child.add(
                egui::Label::new(
                    RichText::new(format!("{title} ({count})"))
                        .size(10.5)
                        .strong()
                        .color(t.accent_ink),
                )
                .truncate()
                .selectable(false),
            );

            if !collapsed {
                Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(Margin::same(6))
                    .show(ui, |ui| {
                        let inner_w = (group_w - 12.0).max(32.0);
                        ui.set_min_width(inner_w);
                        ui.set_max_width(inner_w);
                        let mut clip = ui.clip_rect();
                        clip.min.x = clip.min.x.max(ui.max_rect().min.x);
                        clip.max.x = clip.max.x.min(ui.max_rect().min.x + inner_w);
                        ui.set_clip_rect(clip);
                        body(ui);
                    });
            }
        });
}

/// A thin progress bar.
pub fn progress(ui: &mut Ui, fraction: f32) {
    let t = Tokens::get(ui.ctx());
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 4.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, t.sunken);
    let fill = egui::Rect::from_min_size(
        rect.min,
        vec2(rect.width() * fraction.clamp(0.0, 1.0), rect.height()),
    );
    ui.painter().rect_filled(fill, CornerRadius::ZERO, t.accent);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{vec2, Context, Pos2, RawInput, Rect};

    #[test]
    fn button_sized_uses_theme_button_style_and_exact_size() {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        crate::theme::apply(&ctx, crate::theme::ThemeChoice::Dark);
        let tokens = Tokens::DARK;

        let mut rect = None;
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))),
                ..Default::default()
            },
            |ui| {
                let response = button_sized(
                    ui,
                    "Select Tilesets",
                    ButtonKind::Secondary,
                    true,
                    vec2(124.0, 28.0),
                );
                rect = Some(response.rect);
            },
        );
        output.textures_delta.clear();

        let rect = rect.expect("button must allocate a rect");
        assert_eq!(rect.size(), vec2(124.0, 28.0));

        let mut has_themed_border = false;
        let mut has_uppercase_label = false;
        fn walk(
            shape: &egui::Shape,
            rect: Rect,
            tokens: &Tokens,
            border: &mut bool,
            label: &mut bool,
        ) {
            match shape {
                egui::Shape::Rect(r) if r.rect == rect => {
                    assert_eq!(r.corner_radius, CornerRadius::ZERO);
                    assert_eq!(r.fill, Color32::TRANSPARENT);
                    assert_eq!(r.stroke, Stroke::new(1.0, tokens.line));
                    *border = true;
                }
                egui::Shape::Text(t) => {
                    if t.galley.text() == "SELECT TILESETS" {
                        assert_eq!(t.galley.job.sections[0].format.color, tokens.ink);
                        *label = true;
                    }
                }
                egui::Shape::Vec(v) => {
                    for child in v {
                        walk(child, rect, tokens, border, label);
                    }
                }
                _ => {}
            }
        }
        for clipped in &output.shapes {
            walk(
                &clipped.shape,
                rect,
                &tokens,
                &mut has_themed_border,
                &mut has_uppercase_label,
            );
        }

        assert!(
            has_themed_border,
            "button must use the theme secondary border"
        );
        assert!(
            has_uppercase_label,
            "button must use the theme mono caps label"
        );
    }

    #[test]
    fn tile_icon_card_is_a_square_button() {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        crate::theme::apply(&ctx, crate::theme::ThemeChoice::Dark);

        let mut card_size = None;
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))),
                ..Default::default()
            },
            |ui| {
                let response = tile_icon_card(
                    ui,
                    32.0,
                    "Solid",
                    None,
                    Color32::from_rgb(200, 80, 60),
                    false,
                );
                card_size = Some(response.rect.size());
            },
        );
        output.textures_delta.clear();

        assert_eq!(card_size, Some(vec2(32.0, 32.0)));
        assert!(
            !output.shapes.is_empty(),
            "the card should paint a background and border"
        );
    }

    #[test]
    fn collapsible_group_renders_its_body_expanded() {
        let ctx = Context::default();
        crate::theme::install_fonts(&ctx);
        crate::theme::apply(&ctx, crate::theme::ThemeChoice::Dark);

        let mut height = 0.0;
        let mut body_lines = 0;
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))),
                ..Default::default()
            },
            |ui| {
                collapsible_group(
                    ui,
                    &Tokens::DARK,
                    Id::new("test_group"),
                    "WALLS",
                    3,
                    Some(Color32::from_rgb(240, 160, 60)),
                    |ui| {
                        body_lines = 1;
                        ui.label("child");
                    },
                );
                height = ui.min_rect().height();
            },
        );
        output.textures_delta.clear();

        assert_eq!(body_lines, 1, "expanded groups must run their body");
        assert!(
            height > 24.0,
            "header plus body should be taller than the header alone"
        );
    }
}
