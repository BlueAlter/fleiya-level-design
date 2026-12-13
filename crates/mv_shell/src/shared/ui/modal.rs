//! Universal confirmation & dialog modal component with scrim and keyboard shortcuts.
//!
//! Provides a standardized modal dialog supporting custom body closures,
//! keyboard focus management (Esc cancels, Enter triggers primary/danger),
//! background scrim overlay, and structured buttons. The chrome follows the
//! craft-libs dialog: a title band the user drags to move the window, an
//! optional close action, and buttons ordered the way the platform orders
//! dialog answers.
//!
//! # Usage Example
//! ```ignore
//! use mv_shell::shared::ui::modal::{modal, ModalButton, ModalButtonKind, ModalSpec};
//!
//! let buttons = [
//!     ModalButton::new(1, "Discard", ModalButtonKind::Danger),
//!     ModalButton::new(2, "Cancel", ModalButtonKind::Normal),
//! ];
//! let result = modal(ctx, "discard_dialog", ModalSpec {
//!     title: "Discard Changes?".into(),
//!     body: |ui| { ui.label("Discard unsaved changes?"); },
//!     buttons: &buttons,
//!     width: 320.0,
//!     default_button: None,
//! });
//! ```
//!
//! # Safety & Focus Contract
//! Destructive dialogs (`ModalButtonKind::Danger`) **never** execute on a stray `Enter` key.
//! When a Danger button is present and no explicit `default_button` is configured, initial
//! focus safely goes to the Cancel/Normal button. A Danger action requires an explicit mouse click
//! or deliberate keyboard navigation (Tab to focus it, then Space/Enter).
//! Enum modals must set `default_button` when they must reproduce legacy behavior;
//! the enum refactor will verify this with its characterization tests.

use egui::{
    vec2, Align, Align2, Button, Color32, Context, CornerRadius, FontId, Frame, Id, Key, Layout,
    Margin, Order, Rect, Response, RichText, Sense, Stroke, Ui, Vec2,
};
use mv_canvas::theme::Tokens;

use super::workspace_metrics::CONTROL_HEIGHT_COMPACT;

/// Height of the dialog title band in pixels.
pub const DIALOG_HEADER_HEIGHT: f32 = 40.0;

/// Inner padding of the dialog content card in pixels.
pub const DIALOG_CONTENT_PADDING: f32 = 16.0;

/// Gap between action buttons inside the content card, in pixels.
pub const DIALOG_BUTTON_GAP: f32 = 8.0;

/// Visual classification of a modal button determining its emphasis and colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModalButtonKind {
    /// Accent-filled primary action.
    Primary,
    /// Destructive/danger action (red fill).
    Danger,
    /// Subtle/secondary action (e.g. Cancel or Close).
    Normal,
}

/// Description of a single modal action button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModalButton<ButtonId> {
    /// Unique identifier returned when this button is clicked or triggered.
    pub id: ButtonId,
    /// Display label for the button.
    pub label: String,
    /// Emphasis tier of the button.
    pub kind: ModalButtonKind,
}

impl<ButtonId> ModalButton<ButtonId> {
    /// Constructs a new [`ModalButton`].
    pub fn new(id: ButtonId, label: impl Into<String>, kind: ModalButtonKind) -> Self {
        Self {
            id,
            label: label.into(),
            kind,
        }
    }
}

/// Specification for presenting a modal dialog.
pub struct ModalSpec<'a, ButtonId, F>
where
    F: FnOnce(&mut Ui),
{
    /// Dialog heading.
    pub title: String,
    /// Closure rendering custom body content.
    pub body: F,
    /// List of interactive action buttons at the bottom.
    pub buttons: &'a [ModalButton<ButtonId>],
    /// Preferred width of the dialog frame in pixels.
    pub width: f32,
    /// Explicit button to receive initial keyboard focus.
    ///
    /// When `None` and a [`ModalButtonKind::Danger`] button exists, initial focus
    /// safely defaults to the [`ModalButtonKind::Normal`] button (Cancel).
    /// Enum modals must set `default_button` when they must reproduce legacy behavior.
    pub default_button: Option<ButtonId>,
}

/// Renders the shared dialog chrome (title band + content card, zero gap).
///
/// The dialog is a single sharp outer frame divided into two full-width cards:
/// a themed title band and a content card with [`DIALOG_CONTENT_PADDING`] inner
/// margin. `width` is the content width; the outer frame adds the content
/// padding on both sides.
pub fn dialog_shell<R>(
    ui: &mut Ui,
    t: &Tokens,
    width: f32,
    title: &str,
    body: impl FnOnce(&mut Ui) -> R,
) -> R {
    dialog_shell_with_header(ui, t, width, title, |_| {}, body)
}

/// Same as [`dialog_shell`], but lets callers add trailing header controls (for example a
/// close button). `header_right` is rendered right-aligned inside the title band.
pub fn dialog_shell_with_header<R>(
    ui: &mut Ui,
    t: &Tokens,
    width: f32,
    title: &str,
    header_right: impl FnOnce(&mut Ui),
    body: impl FnOnce(&mut Ui) -> R,
) -> R {
    dialog_shell_impl(ui, t, width, title, false, header_right, body).inner
}

/// What [`dialog_shell_with_header_ex`] returns: the body output and the title
/// band response, whose drag delta the host applies to its window.
pub struct DialogShellOutput<R> {
    /// Output of the content card's body closure.
    pub inner: R,
    /// Response of the draggable title band.
    pub header: Response,
}

/// [`dialog_shell_with_header`] with a draggable title band, reporting it so a
/// host that owns the surrounding [`egui::Area`] can move the window.
pub fn dialog_shell_with_header_ex<R>(
    ui: &mut Ui,
    t: &Tokens,
    width: f32,
    title: &str,
    header_right: impl FnOnce(&mut Ui),
    body: impl FnOnce(&mut Ui) -> R,
) -> DialogShellOutput<R> {
    dialog_shell_impl(ui, t, width, title, true, header_right, body)
}

fn dialog_shell_impl<R>(
    ui: &mut Ui,
    t: &Tokens,
    width: f32,
    title: &str,
    draggable: bool,
    header_right: impl FnOnce(&mut Ui),
    body: impl FnOnce(&mut Ui) -> R,
) -> DialogShellOutput<R> {
    let padding = DIALOG_CONTENT_PADDING;
    let outer = Frame::new()
        .fill(t.panel)
        .stroke(Stroke::new(1.0, t.line_strong))
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(Margin::same(0));

    outer
        .show(ui, |ui| {
            ui.set_width(width + 2.0 * padding);
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);

            // Card 1: title band, flush against the content card (no gap).
            let header = Frame::new()
                .fill(t.sunken)
                .inner_margin(Margin {
                    left: padding as i8,
                    right: padding as i8,
                    top: 0,
                    bottom: 0,
                })
                .show(ui, |ui| {
                    // Registered before the header controls so those keep their
                    // clicks; the whole band drags the dialog window when the
                    // host owns the area.
                    let band =
                        Rect::from_min_size(ui.max_rect().min, vec2(width, DIALOG_HEADER_HEIGHT));
                    let sense = if draggable {
                        Sense::DRAG
                    } else {
                        Sense::hover()
                    };
                    let drag = ui.interact(band, ui.id().with("dialog_title_band"), sense);
                    let drag = if draggable {
                        drag.on_hover_cursor(egui::CursorIcon::Move)
                    } else {
                        drag
                    };
                    ui.allocate_ui_with_layout(
                        vec2(width, DIALOG_HEADER_HEIGHT),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.label(
                                RichText::new(title)
                                    .font(FontId::proportional(13.5))
                                    .strong()
                                    .color(t.ink_strong),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), header_right);
                        },
                    );
                    drag
                });
            ui.painter().hline(
                header.response.rect.x_range(),
                header.response.rect.max.y,
                Stroke::new(1.0, t.line_strong),
            );

            // Card 2: content, full width, with inner padding for its items.
            let inner = Frame::new()
                .fill(t.panel)
                .inner_margin(Margin::same(padding as i8))
                .show(ui, |ui| {
                    ui.set_width(width);
                    body(ui)
                })
                .inner;

            DialogShellOutput {
                inner,
                header: header.inner,
            }
        })
        .inner
}

/// Splits `total` into equal-width segments separated by `gap`.
///
/// One button fills the row, two buttons get 50/50, and three or more share the row equally.
pub fn button_widths(total: f32, count: usize, gap: f32) -> Vec<f32> {
    if count == 0 {
        return Vec::new();
    }
    let gaps = gap * (count.saturating_sub(1)) as f32;
    let usable = (total - gaps).max(0.0);
    let each = usable / count as f32;
    vec![each; count]
}

/// Display order of the modal buttons, following the platform's dialog convention.
///
/// Windows puts the committing answers first (Accept, then a destructive proceed)
/// and Cancel last; macOS and Linux put Cancel first and the accepting answer last.
/// Ties keep the order the caller gave.
pub fn modal_button_order<ButtonId>(
    buttons: &[ModalButton<ButtonId>],
    windows: bool,
) -> Vec<usize> {
    let rank = |kind: ModalButtonKind| -> u8 {
        match (windows, kind) {
            (true, ModalButtonKind::Primary) => 0,
            (true, ModalButtonKind::Danger) => 1,
            (true, ModalButtonKind::Normal) => 2,
            (false, ModalButtonKind::Normal) => 0,
            (false, ModalButtonKind::Danger) => 1,
            (false, ModalButtonKind::Primary) => 2,
        }
    };
    let mut order: Vec<usize> = (0..buttons.len()).collect();
    order.sort_by_key(|&at| rank(buttons[at].kind));
    order
}

/// Renders the standard modal button row using [`button_widths`], with the
/// buttons placed in the platform's order for their roles.
///
/// The buttons are created in the caller's order and only their rectangles are
/// ordered, so keyboard traversal keeps the order the caller gave them.
fn modal_button_row<ButtonId: Clone + PartialEq>(
    ui: &mut Ui,
    t: &Tokens,
    buttons: &[ModalButton<ButtonId>],
    initial_focus: Option<&ButtonId>,
) -> Option<ButtonId> {
    if buttons.is_empty() {
        return None;
    }
    let widths = button_widths(ui.available_width(), buttons.len(), DIALOG_BUTTON_GAP);
    let order = modal_button_order(buttons, cfg!(target_os = "windows"));
    let mut slot_of = vec![0usize; buttons.len()];
    for (slot, &at) in order.iter().enumerate() {
        slot_of[at] = slot;
    }

    let row_height = CONTROL_HEIGHT_COMPACT;
    let (row_rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), row_height), Sense::hover());

    let mut clicked = None;
    for (at, btn) in buttons.iter().enumerate() {
        let slot = slot_of[at];
        let x = row_rect.left() + slot as f32 * (widths[slot] + DIALOG_BUTTON_GAP);
        let button_rect = Rect::from_min_size(
            egui::pos2(x, row_rect.top()),
            vec2(widths[slot], row_height),
        );

        let mut button_widget = Button::new(match btn.kind {
            ModalButtonKind::Danger => RichText::new(&btn.label).color(Color32::WHITE),
            ModalButtonKind::Primary => RichText::new(&btn.label).color(t.invert_fg),
            ModalButtonKind::Normal => RichText::new(&btn.label).color(t.ink),
        })
        .corner_radius(CornerRadius::ZERO);

        match btn.kind {
            ModalButtonKind::Danger => {
                button_widget = button_widget.fill(Color32::from_rgb(220, 38, 38));
            }
            ModalButtonKind::Primary => {
                button_widget = button_widget.fill(t.accent);
            }
            ModalButtonKind::Normal => {
                button_widget = button_widget.fill(t.sunken).stroke(t.hairline());
            }
        }

        let resp = ui.put(button_rect, button_widget);
        if Some(&btn.id) == initial_focus && ui.memory(|m| m.focused().is_none()) {
            resp.request_focus();
        }
        if resp.clicked() {
            clicked = Some(btn.id.clone());
        }
    }
    clicked
}

/// Action determined from keyboard events during modal presentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModalKeyAction {
    /// Enter key was pressed to trigger the primary or destructive action.
    TriggerPrimary,
    /// Escape key was pressed to cancel the dialog.
    Cancel,
    /// No modal navigation key was pressed.
    None,
}

/// Pure function to evaluate modal keyboard shortcuts.
pub fn handle_modal_keys(esc_pressed: bool, enter_pressed: bool) -> ModalKeyAction {
    if esc_pressed {
        ModalKeyAction::Cancel
    } else if enter_pressed {
        ModalKeyAction::TriggerPrimary
    } else {
        ModalKeyAction::None
    }
}

/// Determines which modal button receives initial keyboard focus.
///
/// When an explicit `default_button` is supplied, that button is focused.
/// If any button has [`ModalButtonKind::Danger`] and no default is set,
/// initial focus safely defaults to the [`ModalButtonKind::Normal`] button (Cancel).
/// Otherwise, focus defaults to the [`ModalButtonKind::Primary`] button.
pub fn determine_initial_focus_button<ButtonId: PartialEq + Clone>(
    default_button: Option<&ButtonId>,
    buttons: &[ModalButton<ButtonId>],
) -> Option<ButtonId> {
    if let Some(id) = default_button {
        return Some(id.clone());
    }
    let has_danger = buttons.iter().any(|b| b.kind == ModalButtonKind::Danger);
    if has_danger {
        buttons
            .iter()
            .find(|b| b.kind == ModalButtonKind::Normal)
            .map(|b| b.id.clone())
    } else {
        buttons
            .iter()
            .find(|b| b.kind == ModalButtonKind::Primary)
            .or_else(|| buttons.first())
            .map(|b| b.id.clone())
    }
}

/// Resolves a [`ModalKeyAction`] to a specific button ID from the available buttons.
///
/// Enter (`TriggerPrimary`) triggers only a [`ModalButtonKind::Primary`] button,
/// **NEVER** a [`ModalButtonKind::Danger`] button. A destructive action requires an explicit
/// click or tabbing to focus it first.
pub fn resolve_modal_action<ButtonId: Clone>(
    action: ModalKeyAction,
    buttons: &[ModalButton<ButtonId>],
) -> Option<ButtonId> {
    match action {
        ModalKeyAction::TriggerPrimary => buttons
            .iter()
            .find(|b| b.kind == ModalButtonKind::Primary)
            .map(|b| b.id.clone()),
        ModalKeyAction::Cancel => buttons
            .iter()
            .find(|b| b.kind == ModalButtonKind::Normal)
            .or_else(|| buttons.last())
            .map(|b| b.id.clone()),
        ModalKeyAction::None => None,
    }
}

/// Renders a modal dialog over a scrim covering the whole window.
///
/// Returns `Some(ButtonId)` if a button was clicked or triggered via keyboard.
/// Outside clicks are absorbed and do NOT close the modal.
pub fn modal<ButtonId, F>(
    ctx: &Context,
    id: impl egui::AsId,
    spec: ModalSpec<'_, ButtonId, F>,
) -> Option<ButtonId>
where
    ButtonId: Clone + PartialEq + 'static,
    F: FnOnce(&mut Ui),
{
    let base_id = Id::new(id);
    let mut clicked_button = None;

    // 1. Scrim overlay: covers the entire screen, blocks clicks underneath.
    let screen_rect = ctx.viewport_rect();
    egui::Area::new(base_id.with("scrim_area"))
        .order(Order::Middle)
        .fade_in(false)
        .fixed_pos(screen_rect.min)
        .show(ctx, |ui| {
            let (rect, _resp) = ui.allocate_exact_size(screen_rect.size(), Sense::click_and_drag());
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(160));
        });

    let ModalSpec {
        title,
        body,
        buttons,
        width,
        default_button,
    } = spec;
    let initial_focus_id = determine_initial_focus_button(default_button.as_ref(), buttons);
    // The close action stands in for Cancel, so it only shows when the dialog
    // has a safe answer to fall back on.
    let has_cancel = buttons.iter().any(|b| b.kind == ModalButtonKind::Normal);
    let mut header_close = false;

    // The title band moves the window; the offset is kept between frames and
    // clamped so the dialog cannot be dragged out of the viewport.
    let offset_id = base_id.with("dialog_offset");
    let offset: Vec2 = ctx
        .memory(|m| m.data.get_temp(offset_id))
        .unwrap_or(Vec2::ZERO);
    let mut next_offset = offset;
    let mut dialog_size = Vec2::ZERO;

    // 2. Dialog window centered in foreground, split into title band + content cards.
    egui::Area::new(base_id.with("dialog_area"))
        .order(Order::Foreground)
        .fade_in(false)
        .anchor(Align2::CENTER_CENTER, offset)
        .show(ctx, |ui| {
            let t = Tokens::get(ctx);
            let shell = dialog_shell_with_header_ex(
                ui,
                &t,
                width,
                &title,
                |ui| {
                    if has_cancel {
                        let resp = ui
                            .add(
                                Button::new(mv_canvas::icons::Icon::Close.rich(
                                    ui.ctx(),
                                    12.0,
                                    t.ink,
                                ))
                                .sense(Sense::CLICK)
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE),
                            )
                            .on_hover_text("Close (ESC)");
                        if resp.clicked() {
                            header_close = true;
                        }
                    }
                },
                |ui| {
                    body(ui);
                    if buttons.is_empty() {
                        return None;
                    }
                    ui.add_space(16.0);
                    modal_button_row(ui, &t, buttons, initial_focus_id.as_ref())
                },
            );
            clicked_button = shell.inner;
            dialog_size = ui.min_rect().size();
            if shell.header.dragged_by(egui::PointerButton::Primary) && !header_close {
                next_offset = offset + shell.header.drag_delta();
            }
        });

    if dialog_size != Vec2::ZERO {
        let screen = ctx.viewport_rect();
        let limit = ((screen.size() - dialog_size) * 0.5).max(Vec2::ZERO);
        let clamped = vec2(
            next_offset.x.clamp(-limit.x, limit.x),
            next_offset.y.clamp(-limit.y, limit.y),
        );
        if clamped != offset {
            ctx.memory_mut(|m| m.data.insert_temp(offset_id, clamped));
        }
    }

    // 3. Header close acts like Cancel; otherwise keyboard shortcuts apply
    // (Enter triggers Primary only, never Danger without focus).
    if clicked_button.is_none() && header_close {
        clicked_button = resolve_modal_action(ModalKeyAction::Cancel, buttons);
    }
    if clicked_button.is_none() {
        let esc = ctx.input(|i| i.key_pressed(Key::Escape));
        let enter = ctx.input(|i| i.key_pressed(Key::Enter));
        let key_action = handle_modal_keys(esc, enter);
        if let Some(btn_id) = resolve_modal_action(key_action, buttons) {
            clicked_button = Some(btn_id);
        }
    }

    clicked_button
}

#[cfg(test)]
mod tests;
