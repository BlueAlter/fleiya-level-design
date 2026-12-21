//! Reusable colored card grid used by "add field type" and "new layer" popups.
//!
//! Each card is plain data ([`GridCard`]): change title, hint, color, glyph or icon
//! in one table entry without touching any drawing code.

use egui::{
    pos2, vec2, Color32, CornerRadius, CursorIcon, Direction, Image, ImageSource, Layout, Rect,
    Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use mv_canvas::theme::{self, Tokens};

/// Default size of one 1x1 card.
pub const CARD_SIZE: Vec2 = vec2(74.0, 66.0);
/// Default gap between cards.
pub const CARD_SPACING: f32 = 6.0;
const CARD_TITLE_H: f32 = 20.0;
const CARD_ICON_PX: f32 = 24.0;

/// What is drawn next to the card title.
#[derive(Clone, Copy)]
pub enum CardVisual {
    /// Short text such as `123` or `X,Y`.
    Glyph(&'static str),
    /// SVG/Image provider, e.g. `layer_kind_svg`.
    Icon(fn() -> ImageSource<'static>),
}

/// One card definition. `K` is the value returned when the card is clicked.
#[derive(Clone, Copy)]
pub struct GridCard<K> {
    pub key: K,
    pub title: &'static str,
    pub hint: &'static str,
    pub color: Color32,
    pub visual: CardVisual,
}

/// Layout settings for a card grid.
#[derive(Clone, Copy)]
pub struct CardGridStyle {
    pub columns: usize,
    pub card_size: Vec2,
    pub spacing: f32,
    /// `true`: title on top, glyph/icon below. `false`: icon on top, title below.
    pub title_first: bool,
}

impl CardGridStyle {
    /// Field type picker (Entity, Custom Data, Level Fields).
    pub const FIELD_TYPES: Self = Self {
        columns: 5,
        card_size: CARD_SIZE,
        spacing: CARD_SPACING,
        title_first: true,
    };

    /// New layer picker.
    pub const LAYER_KINDS: Self = Self {
        columns: 4,
        card_size: CARD_SIZE,
        spacing: CARD_SPACING,
        title_first: false,
    };

    /// Total width of a full row of cards.
    pub fn grid_width(&self) -> f32 {
        let cols = self.columns.max(1) as f32;
        self.card_size.x * cols + self.spacing * (cols - 1.0)
    }
}

/// Draws one card and returns its click response.
pub fn card_button<K>(
    ui: &mut Ui,
    t: &Tokens,
    card: &GridCard<K>,
    style: &CardGridStyle,
) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(style.card_size, Sense::click());
    resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    if !card.hint.is_empty() {
        resp = resp.on_hover_text(card.hint);
    }

    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let p = ui.painter().clone();
        let bg = theme::tint(card.color, if hovered { 0.92 } else { 0.72 });
        p.rect_filled(rect, CornerRadius::ZERO, bg);
        p.rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(1.0, if hovered { t.ink_strong } else { card.color }),
            StrokeKind::Inside,
        );
        let inner = rect.shrink(4.0);
        p.rect_stroke(
            inner,
            CornerRadius::ZERO,
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 70)),
            StrokeKind::Inside,
        );

        let (title_rect, visual_rect) = if style.title_first {
            (
                Rect::from_min_max(inner.min, pos2(inner.max.x, inner.min.y + CARD_TITLE_H)),
                Rect::from_min_max(pos2(inner.min.x, inner.min.y + CARD_TITLE_H), inner.max),
            )
        } else {
            (
                Rect::from_min_max(pos2(inner.min.x, inner.max.y - CARD_TITLE_H), inner.max),
                Rect::from_min_max(inner.min, pos2(inner.max.x, inner.max.y - CARD_TITLE_H)),
            )
        };

        let centered = Layout::centered_and_justified(Direction::LeftToRight);

        let mut title_ui =
            ui.new_child(egui::UiBuilder::new().max_rect(title_rect).layout(centered));
        title_ui.add(
            egui::Label::new(
                RichText::new(card.title)
                    .size(11.0)
                    .strong()
                    .color(Color32::WHITE),
            )
            .selectable(false),
        );

        let mut visual_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(visual_rect)
                .layout(centered),
        );
        match card.visual {
            CardVisual::Glyph(text) => {
                visual_ui.add(
                    egui::Label::new(
                        RichText::new(text)
                            .size(16.0)
                            .strong()
                            .color(Color32::from_rgba_unmultiplied(255, 255, 255, 190)),
                    )
                    .selectable(false),
                );
            }
            CardVisual::Icon(icon) => {
                visual_ui.add(
                    Image::new(icon())
                        .tint(Color32::WHITE)
                        .fit_to_exact_size(vec2(CARD_ICON_PX, CARD_ICON_PX)),
                );
            }
        }
    }

    resp
}

/// Draws all cards in rows of `style.columns` and returns the clicked card's key.
pub fn card_grid<K: Copy>(
    ui: &mut Ui,
    t: &Tokens,
    cards: &[GridCard<K>],
    style: &CardGridStyle,
) -> Option<K> {
    let cols = style.columns.max(1);
    let rows = cards.len().div_ceil(cols);
    let mut picked: Option<K> = None;

    ui.scope(|ui| {
        ui.set_min_width(style.grid_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        for (row, chunk) in cards.chunks(cols).enumerate() {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = style.spacing;
                for card in chunk {
                    if card_button(ui, t, card, style).clicked() {
                        picked = Some(card.key);
                    }
                }
            });
            if row + 1 < rows {
                ui.add_space(style.spacing);
            }
        }
    });

    picked
}

/// Result of [`show_card_popup_area`].
pub enum CardPopupResult<K> {
    /// Popup is still open and nothing was picked.
    Open,
    /// A card was clicked.
    Picked(K),
    /// Escape or a click outside the popup.
    Closed,
}

/// Floating popup with a heading and a card grid, for popups without a toggle button response.
pub fn show_card_popup_area<K: Copy>(
    ctx: &egui::Context,
    id: egui::Id,
    pos: egui::Pos2,
    heading: &str,
    t: &Tokens,
    cards: &[GridCard<K>],
    style: &CardGridStyle,
) -> CardPopupResult<K> {
    let mut picked: Option<K> = None;

    let area = egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            egui::Frame::popup(ui.style())
                .fill(t.panel)
                .stroke(t.outline())
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(heading)
                            .size(11.0)
                            .strong()
                            .color(t.accent_ink),
                    );
                    ui.add_space(6.0);
                    picked = card_grid(ui, t, cards, style);
                });
        });

    if let Some(key) = picked {
        return CardPopupResult::Picked(key);
    }

    let area_rect = area.response.rect;
    let close = ctx.input(|i| {
        i.key_pressed(egui::Key::Escape)
            || (i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !area_rect.contains(p)))
    });
    if close {
        CardPopupResult::Closed
    } else {
        CardPopupResult::Open
    }
}
