//! Universal workspace layout & spacing metrics (Design Tokens).
//!
//! Standardized metrics and layout helpers for all editor workspaces
//! (Enums, Tileset, Entities, Layers, Worlds).
//! See `docs/WORKSPACE_STANDARDS.md` for full specification and layout contracts.
//!
//! # Usage Example
//! ```ignore
//! use mv_shell::shared::ui::workspace_metrics::*;
//!
//! ui.horizontal(|ui| {
//!     card_label(ui, "Identifier", &tokens);
//!     ui.text_edit_singleline(&mut name);
//! });
//! ```

use egui::text::{LayoutJob, TextFormat, TextWrapping};
use egui::{pos2, vec2, Color32, Sense, Ui};
use mv_canvas::theme::Tokens;

/// Padding on all four sides of both panels (left panel and detail panel).
pub const WORKSPACE_PADDING: f32 = 12.0;

/// Fixed width of the left list/hierarchy panel.
pub const LEFT_PANEL_WIDTH: f32 = 260.0;

/// Compact control height (toolbars, search inputs, tab strips, footer buttons).
pub const CONTROL_HEIGHT_COMPACT: f32 = 28.0;

/// Form control height (card fields, dropdowns/combos, tag chips, values rows, action triggers).
pub const CONTROL_HEIGHT_FORM: f32 = 32.0;

/// Width of the card label column in form definition cards.
pub const FORM_LABEL_COL_W: f32 = 110.0;

/// Exact square size of compact icon buttons (e.g. toolbar kebab 28x28).
pub const ICON_BUTTON_SIZE_COMPACT: f32 = CONTROL_HEIGHT_COMPACT;

/// Exact square size of form icon buttons (export 32x32, tags "+" and "⌄" 32x32, trash 32x32).
pub const ICON_BUTTON_SIZE_FORM: f32 = CONTROL_HEIGHT_FORM;

/// Size of row delete buttons (matches standard form control size).
pub const ICON_BUTTON_SIZE_DELETE: f32 = ICON_BUTTON_SIZE_FORM;

/// Framing style of a reorderable row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowFrame {
    /// Framed card with background fill, 1px outline, corner radius 4, and hover/selected styling.
    Card,
    /// Transparent row with no row fill, no outline, and no hover/selected row styling.
    None,
}

/// Layout metrics configuration for reorderable rows and cards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReorderRowLayout {
    /// Overall height of the row or card.
    pub height: f32,
    /// Horizontal inset/padding on left and right of the row.
    pub padding_x: f32,
    /// Vertical inset/padding on top and bottom of the row.
    pub padding_y: f32,
    /// Width allocated for the drag handle on the left.
    pub handle_w: f32,
    /// Gap between drag handle and the first body slot.
    pub handle_gap: f32,
    /// Horizontal gap between inner body slots.
    pub slot_gap: f32,
    /// Width and height of the trailing action button (delete or kebab).
    pub trailing_w: f32,
    /// Gap between the last body slot and the trailing action button.
    pub trailing_gap: f32,
    /// Vertical space between consecutive rows.
    pub row_gap: f32,
    /// Row framing style (Card or None).
    pub frame: RowFrame,
}

/// Standard row layout preset for enum values and form items.
pub const ROW_LAYOUT_VALUES: ReorderRowLayout = ReorderRowLayout {
    height: CONTROL_HEIGHT_FORM,
    padding_x: 0.0,
    padding_y: 0.0,
    handle_w: 20.0,
    handle_gap: 8.0,
    slot_gap: 8.0,
    trailing_w: ICON_BUTTON_SIZE_DELETE,
    trailing_gap: 8.0,
    row_gap: 8.0,
    frame: RowFrame::None,
};

/// Standard row layout preset for left list definition cards.
pub const ROW_LAYOUT_CARD: ReorderRowLayout = ReorderRowLayout {
    height: 36.0,
    padding_x: 11.0,
    padding_y: 7.0,
    handle_w: 16.0,
    handle_gap: 12.0,
    slot_gap: 8.0,
    trailing_w: 20.0,
    trailing_gap: 8.0,
    row_gap: 5.0,
    frame: RowFrame::Card,
};

/// Font size for form field labels; two wrapped rows fit inside [`CONTROL_HEIGHT_FORM`].
pub const FORM_LABEL_FONT_SIZE: f32 = 12.0;

/// Maximum number of wrapped rows a form label may occupy inside one compact row.
pub const FORM_LABEL_MAX_ROWS: usize = 2;

/// Renders a fixed-width form label whose text wraps to at most two lines.
///
/// Long field names stay fully readable inside narrow label columns instead of
/// spilling over the adjacent control. Text that still overflows after two lines
/// is elided with `…` and exposes the full label in a hover tooltip.
pub fn form_label(ui: &mut Ui, text: &str, width: f32, color: Color32) {
    let (rect, response) = ui.allocate_exact_size(vec2(width, CONTROL_HEIGHT_FORM), Sense::hover());

    let mut font_id = egui::TextStyle::Body.resolve(ui.style());
    font_id.size = FORM_LABEL_FONT_SIZE;
    let format = TextFormat {
        font_id,
        color,
        line_height: Some(14.0),
        ..Default::default()
    };
    let mut job = LayoutJob::single_section(text.to_owned(), format);
    job.wrap = TextWrapping {
        max_width: width.max(1.0),
        max_rows: FORM_LABEL_MAX_ROWS,
        break_anywhere: false,
        overflow_character: Some('…'),
    };
    let galley = ui.painter().layout_job(job);
    let elided = galley.elided;
    let pos = pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
    ui.painter().galley(pos, galley, color);

    if elided {
        response.on_hover_text(text);
    }
}

/// Renders a fixed-width form label column (110px) ensuring consistent control alignment.
pub fn card_label(ui: &mut Ui, text: &str, t: &Tokens) {
    form_label(ui, text, FORM_LABEL_COL_W, t.ink_strong);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{vec2, Context, Pos2, RawInput, Rect};
    use mv_canvas::theme::{self, ThemeChoice};

    #[test]
    fn test_constants_invariants() {
        const {
            assert!(ICON_BUTTON_SIZE_COMPACT == CONTROL_HEIGHT_COMPACT);
            assert!(ICON_BUTTON_SIZE_FORM == CONTROL_HEIGHT_FORM);
            assert!(ICON_BUTTON_SIZE_DELETE == CONTROL_HEIGHT_FORM);
            assert!(LEFT_PANEL_WIDTH > 200.0);
            assert!(WORKSPACE_PADDING > 0.0);
            assert!(FORM_LABEL_COL_W > 80.0);
            assert!(ROW_LAYOUT_VALUES.height == 32.0);
            assert!(ROW_LAYOUT_VALUES.handle_w == 20.0);
            assert!(ROW_LAYOUT_VALUES.handle_gap == 8.0);
            assert!(ROW_LAYOUT_VALUES.slot_gap == 8.0);
            assert!(ROW_LAYOUT_VALUES.trailing_w == 32.0);
            assert!(ROW_LAYOUT_VALUES.trailing_gap == 8.0);
            assert!(ROW_LAYOUT_VALUES.row_gap == 8.0);
            assert!(ROW_LAYOUT_CARD.height == 36.0);
            assert!(ROW_LAYOUT_CARD.padding_x == 11.0);
            assert!(ROW_LAYOUT_CARD.padding_y == 7.0);
            assert!(ROW_LAYOUT_CARD.handle_w == 16.0);
            assert!(ROW_LAYOUT_CARD.handle_gap == 12.0);
            assert!(ROW_LAYOUT_CARD.slot_gap == 8.0);
            assert!(ROW_LAYOUT_CARD.trailing_w == 20.0);
            assert!(ROW_LAYOUT_CARD.trailing_gap == 8.0);
            assert!(ROW_LAYOUT_CARD.row_gap == 5.0);
        }
    }

    fn collect_text_shapes(
        shapes: &[egui::epaint::ClippedShape],
        out: &mut Vec<egui::epaint::TextShape>,
    ) {
        fn walk(shape: &egui::Shape, out: &mut Vec<egui::epaint::TextShape>) {
            match shape {
                egui::Shape::Text(t) => out.push(t.clone()),
                egui::Shape::Vec(v) => {
                    for child in v {
                        walk(child, out);
                    }
                }
                _ => {}
            }
        }
        for s in shapes {
            walk(&s.shape, out);
        }
    }

    fn fresh_ctx() -> Context {
        let ctx = Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, ThemeChoice::Dark);
        ctx
    }

    fn run_label(ctx: &Context, text: &str) -> egui::FullOutput {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                ..Default::default()
            },
            |ui| {
                let t = Tokens::get(ui.ctx());
                card_label(ui, text, &t);
            },
        );
        output.textures_delta.clear();
        output
    }

    #[test]
    fn test_card_label_headless_render() {
        let ctx = fresh_ctx();
        let output = run_label(&ctx, "Test Label");

        assert!(
            !output.shapes.is_empty(),
            "card_label should produce render shapes"
        );
    }

    #[test]
    fn long_card_label_wraps_two_rows_without_elision() {
        let ctx = fresh_ctx();
        let output = run_label(&ctx, "Values interface icons");
        let mut texts = Vec::new();
        collect_text_shapes(&output.shapes, &mut texts);
        let label = texts
            .iter()
            .find(|t| t.galley.text() == "Values interface icons")
            .expect("the rendered label shape must exist");

        assert_eq!(
            label.galley.rows.len(),
            2,
            "long labels should wrap to two rows"
        );
        assert!(
            !label.galley.elided,
            "the audited labels should fit within two rows"
        );
        assert!(
            label.galley.size().x <= FORM_LABEL_COL_W + 0.5,
            "wrapped label width {} exceeds the label column",
            label.galley.size().x
        );
        assert!(
            label.galley.size().y <= CONTROL_HEIGHT_FORM + 0.5,
            "two wrapped rows ({} px) must fit inside the form row",
            label.galley.size().y
        );
    }

    #[test]
    fn excessive_card_label_elides_and_shows_tooltip_on_hover() {
        let label = "This label is intentionally far too long to fit inside two rows of the form label column";
        let ctx = fresh_ctx();
        ctx.all_styles_mut(|style| {
            style.interaction.tooltip_delay = 0.0;
            style.interaction.show_tooltips_only_when_still = false;
        });

        let first = run_label(&ctx, label);
        let mut texts = Vec::new();
        collect_text_shapes(&first.shapes, &mut texts);
        let shape = texts
            .iter()
            .find(|t| t.galley.text() == label)
            .expect("the rendered label shape must exist")
            .clone();
        assert!(shape.galley.elided, "excessively long text must elide");
        assert_eq!(
            shape.galley.rows.len(),
            FORM_LABEL_MAX_ROWS,
            "elision must stop at the configured row limit"
        );
        assert!(
            shape.galley.size().x <= FORM_LABEL_COL_W + 0.5,
            "elided label must stay inside the label column"
        );

        let hover_pos = shape.pos + vec2(8.0, 8.0);
        let mut tooltip_shown = false;
        for _ in 0..4 {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0))),
                    events: vec![egui::Event::PointerMoved(hover_pos)],
                    ..Default::default()
                },
                |ui| {
                    let t = Tokens::get(ui.ctx());
                    card_label(ui, label, &t);
                },
            );
            output.textures_delta.clear();
            let mut texts = Vec::new();
            collect_text_shapes(&output.shapes, &mut texts);
            if texts.iter().filter(|t| t.galley.text() == label).count() >= 2 {
                tooltip_shown = true;
                break;
            }
        }
        assert!(
            tooltip_shown,
            "hovering an elided label must show the full text in a tooltip"
        );
    }
}
