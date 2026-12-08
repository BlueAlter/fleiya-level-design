//! Full-width header tab strip for docked panels.
//!
//! The header paints one flat bar with equal-width tabs. The active tab merges
//! into the panel body (`body_fill`) and carries a 2 px accent line on top,
//! which makes it read as a real panel header instead of a floating button
//! strip.

use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, FontId, Id, Rect, Sense, Stroke, Ui,
};
use lc_canvas::theme::Tokens;

/// Height of the header bar in logical pixels.
pub const DOCK_TAB_HEADER_HEIGHT: f32 = 28.0;

/// Paints the full-width `craft-libs`-style dock header background and bottom hairline.
pub fn paint_craft_header_bar(ui: &Ui, t: &Tokens, rect: Rect) {
    ui.painter().rect_filled(rect, CornerRadius::ZERO, t.sunken);
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, t.line_strong),
    );
}

/// Paints subtle `craft-libs` `GripMarks` upright ticks centered in `strip` when wide enough.
pub fn paint_craft_grip_ticks(ui: &Ui, t: &Tokens, strip: Rect) {
    if strip.width() < 38.0 || strip.height() < 10.0 {
        return;
    }
    let count: usize = 9;
    let gap = 3.0;
    let total_w = (count.saturating_sub(1)) as f32 * gap;
    let start_x = strip.center().x - total_w * 0.5;
    let y0 = strip.center().y - 2.5;
    let y1 = strip.center().y + 2.5;
    let stroke = Stroke::new(1.0, t.faint);
    for i in 0..count {
        let x = (start_x + i as f32 * gap).round();
        ui.painter().vline(x, y0..=y1, stroke);
    }
}

/// Renders one `craft-libs`-style dock tab inside a full-width header bar.
///
/// The active tab merges seamlessly into `body_fill` with a 2 px top accent bar
/// and 1 px vertical dividers, eliminating empty button-strip gaps.
pub fn craft_dock_tab(
    ui: &mut Ui,
    t: &Tokens,
    id: Id,
    label: &str,
    active: bool,
    hovered_cursor: CursorIcon,
    body_fill: Color32,
    width: f32,
    show_left_divider: bool,
) -> egui::Response {
    let w = width.max(48.0);
    let (tab_rect, resp) = ui.allocate_exact_size(vec2(w, DOCK_TAB_HEADER_HEIGHT), Sense::click_and_drag());
    let resp = resp.on_hover_cursor(hovered_cursor);
    let _ = id;

    if active {
        ui.painter().rect_filled(
            Rect::from_min_max(tab_rect.min, pos2(tab_rect.max.x, tab_rect.max.y + 1.0)),
            CornerRadius::ZERO,
            body_fill,
        );
        ui.painter().hline(
            tab_rect.x_range(),
            tab_rect.min.y + 1.0,
            Stroke::new(2.0, t.accent),
        );
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(tab_rect, CornerRadius::ZERO, t.bg);
    }

    let div_stroke = Stroke::new(1.0, t.line_strong);
    if show_left_divider {
        ui.painter()
            .vline(tab_rect.min.x, tab_rect.y_range(), div_stroke);
    }
    ui.painter()
        .vline(tab_rect.max.x, tab_rect.y_range(), div_stroke);

    let fg = if active {
        t.ink_strong
    } else if resp.hovered() {
        t.ink
    } else {
        t.muted
    };
    let max_text_w = (tab_rect.width() - 12.0).max(0.0);
    let mut job = egui::text::LayoutJob::single_section(
        label.to_owned(),
        egui::TextFormat {
            font_id: FontId::proportional(11.5),
            color: fg,
            ..Default::default()
        },
    );
    job.wrap = egui::text::TextWrapping {
        max_width: max_text_w,
        max_rows: 1,
        break_anywhere: true,
        overflow_character: Some('…'),
    };
    let galley = ui.painter().layout_job(job);
    let text_pos = pos2(
        tab_rect.center().x - galley.size().x * 0.5,
        tab_rect.center().y - galley.size().y * 0.5,
    );
    ui.painter().galley(text_pos, galley, fg);

    resp
}

/// Renders a single full-width `craft-libs` panel header bar (`28 px`) matching a 1-tab
/// `dock_tab_header` / `craft_dock_tab` (`body_fill`, `2 px` top accent line, `1 px` bottom border).
pub fn craft_panel_title_header(
    ui: &mut Ui,
    t: &Tokens,
    body_fill: Color32,
    left_fn: impl FnOnce(&mut Ui),
    right_fn: impl FnOnce(&mut Ui),
) {
    let total_w = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(vec2(total_w, DOCK_TAB_HEADER_HEIGHT), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, body_fill);
    ui.painter()
        .hline(rect.x_range(), rect.min.y + 1.0, Stroke::new(2.0, t.accent));
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        Stroke::new(1.0, t.line_strong),
    );

    let inner = rect.shrink2(vec2(10.0, 0.0));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    left_fn(&mut child);
    child.with_layout(egui::Layout::right_to_left(egui::Align::Center), right_fn);
}

/// Renders a panel header with equal-width tabs and returns the tab picked this
/// frame, if any.
pub fn dock_tab_header<T: Copy + PartialEq>(
    ui: &mut Ui,
    t: &Tokens,
    id: Id,
    active_tab: T,
    tabs: &[(T, &str)],
    body_fill: Color32,
) -> Option<T> {
    if tabs.is_empty() {
        return None;
    }
    let total_w = ui.available_width().max(120.0);
    let (hdr_rect, _) =
        ui.allocate_exact_size(vec2(total_w, DOCK_TAB_HEADER_HEIGHT), Sense::hover());
    ui.painter()
        .rect_filled(hdr_rect, CornerRadius::ZERO, t.sunken);
    ui.painter().hline(
        hdr_rect.x_range(),
        hdr_rect.bottom(),
        Stroke::new(1.0, t.line_strong),
    );

    let mut picked = None;
    let tab_w = (total_w / tabs.len().max(1) as f32).floor();
    for (idx, (tab, label)) in tabs.iter().enumerate() {
        let x0 = hdr_rect.min.x + idx as f32 * tab_w;
        let x1 = if idx + 1 == tabs.len() {
            hdr_rect.max.x
        } else {
            x0 + tab_w
        };
        let tab_rect = Rect::from_min_max(pos2(x0, hdr_rect.min.y), pos2(x1, hdr_rect.max.y));
        let resp = ui
            .interact(tab_rect, id.with(idx), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        let active = active_tab == *tab;
        if active {
            ui.painter().rect_filled(
                Rect::from_min_max(tab_rect.min, pos2(tab_rect.max.x, tab_rect.max.y + 1.0)),
                CornerRadius::ZERO,
                body_fill,
            );
            ui.painter().hline(
                tab_rect.x_range(),
                tab_rect.min.y + 1.0,
                Stroke::new(2.0, t.accent),
            );
            if idx > 0 {
                ui.painter().vline(
                    tab_rect.min.x,
                    tab_rect.y_range(),
                    Stroke::new(1.0, t.line_strong),
                );
            }
            if idx + 1 < tabs.len() {
                ui.painter().vline(
                    tab_rect.max.x,
                    tab_rect.y_range(),
                    Stroke::new(1.0, t.line_strong),
                );
            }
        }
        let fg = if active {
            t.ink_strong
        } else if resp.hovered() {
            t.ink
        } else {
            t.muted
        };
        let max_text_w = (tab_rect.width() - 8.0).max(0.0);
        let mut job = egui::text::LayoutJob::single_section(
            (*label).to_owned(),
            egui::TextFormat {
                font_id: FontId::proportional(11.5),
                color: fg,
                ..Default::default()
            },
        );
        job.wrap = egui::text::TextWrapping {
            max_width: max_text_w,
            max_rows: 1,
            break_anywhere: true,
            overflow_character: Some('…'),
        };
        let galley = ui.painter().layout_job(job);
        let text_pos = pos2(
            tab_rect.center().x - galley.size().x * 0.5,
            tab_rect.center().y - galley.size().y * 0.5,
        );
        ui.painter().galley(text_pos, galley, fg);
        if resp.clicked() {
            picked = Some(*tab);
        }
    }
    picked
}

/// Renders a flat panel header with a left-aligned title.
///
/// Used by workspaces whose detail panel is a single page rather than a tabbed
/// document (for example Settings). The bar matches [`dock_tab_header`] so all
/// bordered panels share the same header height, fill and bottom hairline.
pub fn panel_header(ui: &mut Ui, t: &Tokens, title: &str, subtitle: Option<&str>) -> Rect {
    let total_w = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(vec2(total_w, DOCK_TAB_HEADER_HEIGHT), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, t.sunken);
    ui.painter().hline(
        rect.x_range(),
        rect.bottom(),
        Stroke::new(1.0, t.line_strong),
    );

    ui.painter().text(
        pos2(rect.min.x + 12.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(11.5),
        t.ink_strong,
    );

    // Only show the description when there is room, so it never collides with
    // the title on narrow layouts.
    if let Some(subtitle) = subtitle {
        if total_w > 560.0 {
            ui.painter().text(
                pos2(rect.max.x - 12.0, rect.center().y),
                Align2::RIGHT_CENTER,
                subtitle,
                FontId::proportional(11.0),
                t.muted,
            );
        }
    }

    rect
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Context;

    #[test]
    fn dock_tab_header_returns_none_without_clicks() {
        let ctx = Context::default();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let tabs = [(0usize, "Enum"), (1usize, "Document")];
            assert_eq!(
                dock_tab_header(
                    ui,
                    &Tokens::DARK,
                    Id::new("test_dock_tabs"),
                    0,
                    &tabs,
                    Tokens::DARK.panel,
                ),
                None
            );
        });
        output.textures_delta.clear();
    }

    #[test]
    fn clicking_the_second_tab_reports_it() {
        use egui::{vec2, Event, Modifiers, PointerButton, Pos2, RawInput, Rect};

        let ctx = Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let click_pos = std::cell::Cell::new(Pos2::ZERO);
        let mut run = |events: Vec<Event>| {
            let raw_input = RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let mut picked = None;
            let mut output = ctx.run_ui(raw_input, |ui| {
                let tabs = [(0usize, "Enum"), (1usize, "Document")];
                picked = dock_tab_header(
                    ui,
                    &Tokens::DARK,
                    Id::new("test_dock_tabs_click"),
                    0,
                    &tabs,
                    Tokens::DARK.panel,
                );
                // Second of two equal tabs, vertically centred in the header.
                click_pos.set(ui.min_rect().min + vec2(600.0, DOCK_TAB_HEADER_HEIGHT / 2.0));
            });
            output.textures_delta.clear();
            picked
        };

        // Frame 1 lays the header out; egui enables interaction from then on.
        assert_eq!(run(Vec::new()), None);
        let pos = click_pos.get();
        assert_eq!(
            run(vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::NONE,
                },
            ]),
            None
        );
        assert_eq!(
            run(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }]),
            Some(1),
            "releasing over the Document tab must report it"
        );
    }

    #[test]
    fn panel_header_uses_the_shared_header_height() {
        let ctx = Context::default();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let before = ui.min_rect().min;
            let rect = panel_header(ui, &Tokens::DARK, "Appearance", Some("Description"));
            assert!((rect.min - before).length() < 0.5);
            assert!((rect.height() - DOCK_TAB_HEADER_HEIGHT).abs() < 0.5);
        });
        output.textures_delta.clear();
    }

    #[test]
    fn panel_header_left_aligns_title_and_right_aligns_description() {
        use egui::{vec2, Pos2, RawInput};

        let ctx = Context::default();
        let mut header_rect = Rect::ZERO;
        let raw_input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(raw_input, |ui| {
            header_rect = panel_header(
                ui,
                &Tokens::DARK,
                "Appearance",
                Some("Choose editor color palette"),
            );
        });

        let mut texts = Vec::new();
        for clipped in &output.shapes {
            collect_texts(&clipped.shape, &mut texts);
        }
        output.textures_delta.clear();

        let title = texts
            .iter()
            .find(|t| t.galley.job.text == "Appearance")
            .expect("header title should be painted");
        let subtitle = texts
            .iter()
            .find(|t| t.galley.job.text == "Choose editor color palette")
            .expect("header description should be painted");

        assert!(
            (title.pos.x - (header_rect.min.x + 12.0)).abs() < 0.5,
            "title must start 12 px from the left edge"
        );
        assert!(
            (subtitle.pos.x + subtitle.galley.size().x - (header_rect.max.x - 12.0)).abs() < 0.5,
            "description must end 12 px from the right edge"
        );

        let title_center_y = title.pos.y + title.galley.size().y / 2.0;
        let subtitle_center_y = subtitle.pos.y + subtitle.galley.size().y / 2.0;
        assert!(
            (title_center_y - header_rect.center().y).abs() < 0.5,
            "title must be vertically centred"
        );
        assert!(
            (subtitle_center_y - header_rect.center().y).abs() < 0.5,
            "description must be vertically centred"
        );
    }

    fn collect_texts<'a>(shape: &'a egui::Shape, out: &mut Vec<&'a egui::epaint::TextShape>) {
        match shape {
            egui::Shape::Text(text) => out.push(text),
            egui::Shape::Vec(children) => {
                for child in children {
                    collect_texts(child, out);
                }
            }
            _ => {}
        }
    }

    #[test]
    fn header_height_is_stable() {
        let ctx = Context::default();
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let before = ui.min_rect().min;
            let tabs = [(0usize, "Enum"), (1usize, "Document")];
            dock_tab_header(
                ui,
                &Tokens::DARK,
                Id::new("test_dock_tabs_height"),
                0,
                &tabs,
                Tokens::DARK.panel,
            );
            let header = ui.min_rect();
            assert!((header.min - before).length() < 0.5);
            assert!((header.height() - DOCK_TAB_HEADER_HEIGHT).abs() < 0.5);
        });
        output.textures_delta.clear();
    }
}
