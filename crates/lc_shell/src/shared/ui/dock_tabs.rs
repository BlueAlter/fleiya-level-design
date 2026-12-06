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
        ui.painter().text(
            tab_rect.center(),
            Align2::CENTER_CENTER,
            *label,
            FontId::proportional(11.5),
            fg,
        );
        if resp.clicked() {
            picked = Some(*tab);
        }
    }
    picked
}

/// Renders a flat panel header with a centred title and optional description.
///
/// Used by workspaces whose detail panel is a single page rather than a tabbed
/// document (for example Settings). The bar matches [`dock_tab_header`] so all
/// bordered panels share the same header height, fill and bottom hairline.
/// The title and description are stacked and centred on both axes; when the
/// header is narrow, only the centred title is shown.
pub fn panel_header(ui: &mut Ui, t: &Tokens, title: &str, subtitle: Option<&str>) -> Rect {
    let total_w = ui.available_width().max(1.0);
    let (rect, _) = ui.allocate_exact_size(vec2(total_w, DOCK_TAB_HEADER_HEIGHT), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, t.sunken);
    ui.painter().hline(
        rect.x_range(),
        rect.bottom(),
        Stroke::new(1.0, t.line_strong),
    );

    let show_subtitle = subtitle.is_some() && total_w > 560.0;
    let title_y = if show_subtitle {
        rect.center().y - 5.5
    } else {
        rect.center().y
    };

    ui.painter().text(
        pos2(rect.center().x, title_y),
        Align2::CENTER_CENTER,
        title,
        FontId::proportional(11.5),
        t.ink_strong,
    );

    if let Some(subtitle) = subtitle {
        if show_subtitle {
            ui.painter().text(
                pos2(rect.center().x, rect.center().y + 6.0),
                Align2::CENTER_CENTER,
                subtitle,
                FontId::proportional(9.5),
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
    fn panel_header_centres_title_and_description() {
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

        let title_center_x = title.pos.x + title.galley.size().x / 2.0;
        let subtitle_center_x = subtitle.pos.x + subtitle.galley.size().x / 2.0;
        assert!(
            (title_center_x - header_rect.center().x).abs() < 0.5,
            "title must be horizontally centred"
        );
        assert!(
            (subtitle_center_x - header_rect.center().x).abs() < 0.5,
            "description must be horizontally centred"
        );

        let title_center_y = title.pos.y + title.galley.size().y / 2.0;
        let subtitle_center_y = subtitle.pos.y + subtitle.galley.size().y / 2.0;
        assert!(
            title_center_y < header_rect.center().y && subtitle_center_y > header_rect.center().y,
            "title and description must straddle the header centre"
        );
        assert!(
            title_center_y > header_rect.min.y && subtitle_center_y < header_rect.max.y,
            "title and description must stay inside the header"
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
