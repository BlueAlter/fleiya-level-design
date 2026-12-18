//! Unified context menu theme and component for Mapveil / Fleiya.
//!
//! Provides a single theme ([`ContextMenuTheme`]) and shared functions ([`show_context_menu`])
//! so that all context menus, dropdown frames, and action menus have consistent styling,
//! 0 corner radius (sharp rectangle), flat full-row hover states, content-derived widths,
//! and predictable placement.

use egui::{
    emath, Align2, Color32, CornerRadius, FontId, Frame, Id, Margin, Popup, Pos2, Rect, Response,
    Sense, Stroke, TextureId, Ui,
};
use mv_canvas::icons::{paint_icon, Icon};
use mv_canvas::theme::Tokens;

/// Minimum width for all context menus.
pub const MENU_MIN_WIDTH: f32 = 130.0;

/// Maximum width for all context menus.
pub const MENU_MAX_WIDTH: f32 = 240.0;

/// Maximum height of a scrollable menu section before it starts scrolling.
pub const MENU_SCROLL_MAX_HEIGHT: f32 = 252.0;

/// Gap between the check indicator and an optional checkable row icon.
const CHECK_ICON_GAP: f32 = 5.0;

/// Extra width reserved by a scrollable section so its scrollbar never overlaps labels.
const SCROLL_BAR_WIDTH: f32 = 8.0;

/// Icon painted on a checkable row (for example a biome enum value).
#[derive(Clone, Debug, PartialEq)]
pub enum MenuCheckIcon {
    /// Solid colour swatch used when the value has no bound tile.
    Swatch(Color32),
    /// Tile cut out of a tileset texture bound to the enum.
    Texture { texture_id: TextureId, uv: Rect },
}

/// Theme definition for all context menus in the app.
///
/// Visual parameters are defined only here, with no hardcoded values at call sites.
#[derive(Clone, Debug)]
pub struct ContextMenuTheme {
    // Frame appearance
    pub frame_fill: Option<Color32>,
    pub frame_stroke: Option<Stroke>,
    pub corner_radius: CornerRadius,
    pub inner_margin: Margin,
    pub shadow: egui::epaint::Shadow,

    // Dimensions
    pub min_width: f32,
    pub max_width: f32,
    pub item_height: f32,
    pub separator_height: f32,

    // Item layout
    pub padding_x: f32,
    pub icon_size: f32,
    pub icon_gap: f32,
    pub font_size: f32,

    // Colors
    pub text_color: Option<Color32>,
    pub hover_fill: Option<Color32>,
    pub destructive_color: Color32,
    pub destructive_hover_fill: Color32,
}

impl Default for ContextMenuTheme {
    fn default() -> Self {
        Self {
            frame_fill: None,                  // Resolves to t.panel
            frame_stroke: None,                // Resolves to t.hairline()
            corner_radius: CornerRadius::ZERO, // Sharp rectangle (rounding 0)
            inner_margin: Margin::symmetric(0, 4),
            shadow: egui::epaint::Shadow {
                offset: [0, 4],
                blur: 8,
                spread: 1,
                color: Color32::from_black_alpha(100),
            },
            min_width: MENU_MIN_WIDTH,
            max_width: MENU_MAX_WIDTH,
            item_height: 26.0,
            separator_height: 5.0,
            padding_x: 10.0,
            icon_size: 13.0,
            icon_gap: 8.0,
            font_size: 12.0,
            text_color: None, // Resolves to t.ink_strong
            hover_fill: None, // Resolves to t.sunken
            destructive_color: Color32::from_rgb(239, 68, 68),
            destructive_hover_fill: Color32::from_rgba_unmultiplied(239, 68, 68, 32),
        }
    }
}

impl ContextMenuTheme {
    /// Creates an `egui::Frame` matching this context menu theme.
    ///
    /// Can also be used directly for popups that share the menu appearance (such as tag/tileset dropdowns).
    pub fn frame(&self, t: &Tokens) -> Frame {
        Frame::new()
            .fill(self.frame_fill.unwrap_or(t.panel))
            .stroke(self.frame_stroke.unwrap_or_else(|| t.hairline()))
            .corner_radius(self.corner_radius)
            .inner_margin(self.inner_margin)
            .shadow(self.shadow)
    }

    /// Computes the menu width clamped between `min_width` and `max_width`
    /// based on measuring the widest label text.
    pub fn compute_menu_width<T: Clone + PartialEq>(
        &self,
        ctx: &egui::Context,
        items: &[MenuItem<T>],
    ) -> f32 {
        let mut widest_label: f32 = 0.0;
        self.collect_widest_label(ctx, items, &mut widest_label);
        let content_w = widest_label + self.icon_size + self.icon_gap + 2.0 * self.padding_x;
        content_w.clamp(self.min_width, self.max_width)
    }

    fn collect_widest_label<T: Clone + PartialEq>(
        &self,
        ctx: &egui::Context,
        items: &[MenuItem<T>],
        widest_label: &mut f32,
    ) {
        let font_size = self.font_size;
        for item in items {
            // Scrollable sections contribute the width of their widest row.
            if let MenuItem::Scroll { items: block, .. } = item {
                let mut inner_w: f32 = 0.0;
                self.collect_widest_label(ctx, block, &mut inner_w);
                *widest_label = widest_label.max(inner_w + SCROLL_BAR_WIDTH);
                continue;
            }
            let Some(label) = item.label() else {
                continue;
            };
            let label = label.to_owned();
            let text_w = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                ctx.fonts_mut(|f| {
                    f.layout_no_wrap(
                        label.clone(),
                        FontId::proportional(font_size),
                        Color32::WHITE,
                    )
                    .size()
                    .x
                })
            }))
            .unwrap_or_else(|_| label.chars().count() as f32 * font_size * 0.6);

            // Submenu rows also reserve space for the right-hand chevron.
            let extra = match item {
                MenuItem::Submenu { .. } => 14.0,
                MenuItem::Check { icon: Some(_), .. } => self.icon_size + CHECK_ICON_GAP,
                _ => 0.0,
            };
            *widest_label = widest_label.max(text_w + extra);
        }
    }
}

/// An item in a context menu.
#[derive(Clone, Debug)]
pub enum MenuItem<T: Clone + PartialEq> {
    /// Action item with an ID, text label, icon, and destructive flag.
    Action {
        id: T,
        label: String,
        icon: Icon,
        destructive: bool,
    },
    /// Greyed-out action that stays visible but cannot be clicked.
    Disabled { label: String, icon: Icon },
    /// Checkable item. Clicking it toggles the value and keeps the menu open,
    /// which allows selecting several values in a row.
    Check {
        id: T,
        label: String,
        checked: bool,
        /// Optional tile/swatch icon shown after the check indicator.
        icon: Option<MenuCheckIcon>,
    },
    /// Non-interactive section heading.
    Heading(String),
    /// Nested menu opened to the right of the row.
    Submenu {
        id: T,
        label: String,
        icon: Icon,
        items: Vec<MenuItem<T>>,
    },
    /// Vertically scrollable section of rows (used when a list can grow long).
    ///
    /// The section renders at most `max_height` pixels and scrolls beyond that.
    /// Only non-nested rows (actions, checks, headings, separators) are expected here.
    Scroll {
        max_height: f32,
        items: Vec<MenuItem<T>>,
    },
    /// Visual separator line between items.
    Separator,
}

impl<T: Clone + PartialEq> MenuItem<T> {
    /// Creates a normal action menu item.
    pub fn action(id: T, label: impl Into<String>, icon: Icon) -> Self {
        Self::Action {
            id,
            label: label.into(),
            icon,
            destructive: false,
        }
    }

    /// Creates an action that is greyed out when `enabled` is false.
    pub fn action_enabled(enabled: bool, id: T, label: impl Into<String>, icon: Icon) -> Self {
        if enabled {
            Self::action(id, label, icon)
        } else {
            Self::Disabled {
                label: label.into(),
                icon,
            }
        }
    }

    /// Creates a destructive action menu item (styled in red).
    pub fn destructive(id: T, label: impl Into<String>, icon: Icon) -> Self {
        Self::Action {
            id,
            label: label.into(),
            icon,
            destructive: true,
        }
    }

    /// Creates a checkable item that keeps the menu open when toggled.
    pub fn check(id: T, label: impl Into<String>, checked: bool) -> Self {
        Self::Check {
            id,
            label: label.into(),
            checked,
            icon: None,
        }
    }

    /// Creates a checkable item with an icon (tile or colour swatch).
    pub fn check_with_icon(
        id: T,
        label: impl Into<String>,
        checked: bool,
        icon: MenuCheckIcon,
    ) -> Self {
        Self::Check {
            id,
            label: label.into(),
            checked,
            icon: Some(icon),
        }
    }

    /// Creates a non-interactive section heading.
    pub fn heading(label: impl Into<String>) -> Self {
        Self::Heading(label.into())
    }

    /// Creates a vertically scrollable section limited to `max_height` pixels.
    pub fn scroll(max_height: f32, items: Vec<MenuItem<T>>) -> Self {
        Self::Scroll { max_height, items }
    }

    /// Creates a nested submenu opened to the right of the row.
    pub fn submenu(id: T, label: impl Into<String>, icon: Icon, items: Vec<MenuItem<T>>) -> Self {
        Self::Submenu {
            id,
            label: label.into(),
            icon,
            items,
        }
    }

    /// Returns the label of this item, when it has one.
    pub fn label(&self) -> Option<&str> {
        match self {
            Self::Action { label, .. }
            | Self::Disabled { label, .. }
            | Self::Check { label, .. }
            | Self::Submenu { label, .. }
            | Self::Heading(label) => Some(label),
            Self::Scroll { .. } | Self::Separator => None,
        }
    }

    /// Returns whether this item opens a submenu.
    pub fn is_submenu(&self) -> bool {
        matches!(self, Self::Submenu { .. })
    }

    /// Creates a separator item.
    pub fn separator() -> Self {
        Self::Separator
    }
}

/// Anchor specification for context menus.
#[derive(Clone, Copy)]
pub enum MenuAnchor<'a> {
    /// Button trigger with toggle behavior: appears directly below the button,
    /// right-aligned to the button's right edge so it never overflows the panel.
    Button {
        response: &'a Response,
        popup_id: Option<Id>,
    },
    /// Right-click context menu on a widget: appears at the cursor position.
    ContextMenu {
        response: &'a Response,
        popup_id: Option<Id>,
    },
    /// Render directly inside an existing open menu popup UI.
    InsideUi,
}

impl<'a> MenuAnchor<'a> {
    pub fn button(response: &'a Response) -> Self {
        Self::Button {
            response,
            popup_id: None,
        }
    }

    pub fn button_with_id(response: &'a Response, popup_id: Id) -> Self {
        Self::Button {
            response,
            popup_id: Some(popup_id),
        }
    }

    pub fn context_menu(response: &'a Response) -> Self {
        Self::ContextMenu {
            response,
            popup_id: None,
        }
    }

    pub fn context_menu_with_id(response: &'a Response, popup_id: Id) -> Self {
        Self::ContextMenu {
            response,
            popup_id: Some(popup_id),
        }
    }

    pub fn inside_ui() -> Self {
        Self::InsideUi
    }
}

/// Shows a context menu with the default [`ContextMenuTheme`].
///
/// Returns `Some(action_id)` if an action was clicked, or `None` otherwise.
/// The action is returned as a value and should be executed AFTER drawing finishes.
pub fn show_context_menu<T: Clone + PartialEq>(
    ui: &mut Ui,
    anchor: MenuAnchor<'_>,
    items: &[MenuItem<T>],
) -> Option<T> {
    show_context_menu_with_theme(ui, anchor, &ContextMenuTheme::default(), items)
}

/// Shows a context menu with a custom [`ContextMenuTheme`].
pub fn show_context_menu_with_theme<T: Clone + PartialEq>(
    ui: &mut Ui,
    anchor: MenuAnchor<'_>,
    theme: &ContextMenuTheme,
    items: &[MenuItem<T>],
) -> Option<T> {
    let t = Tokens::get(ui.ctx());
    let menu_w = theme.compute_menu_width(ui.ctx(), items);
    let needs_manual_close = items
        .iter()
        .any(|item| item.is_submenu() || matches!(item, MenuItem::Check { .. }));
    let close_behavior = if needs_manual_close {
        egui::PopupCloseBehavior::IgnoreClicks
    } else {
        egui::PopupCloseBehavior::CloseOnClick
    };

    match anchor {
        MenuAnchor::Button { response, popup_id } => {
            let id = popup_id.unwrap_or_else(|| response.id.with("context_menu_popup"));
            // Clear stale submenu state when the menu is (re)opening.
            let was_open = Popup::is_id_open(ui.ctx(), id);
            if !was_open {
                clear_submenu_state(ui.ctx(), id);
            }
            let shown = Popup::menu(response)
                .id(id)
                .align(emath::RectAlign::BOTTOM_END)
                .align_alternatives(&[
                    emath::RectAlign::TOP_END,
                    emath::RectAlign::BOTTOM_START,
                    emath::RectAlign::TOP_START,
                ])
                .close_behavior(close_behavior)
                .frame(theme.frame(&t))
                .width(menu_w)
                .show(|popup_ui| {
                    show_context_menu_contents_impl(popup_ui, theme, &t, menu_w, items, id)
                });
            close_if_clicked_outside(ui.ctx(), id, was_open, shown.as_ref(), needs_manual_close);
            shown.and_then(|r| r.inner)
        }
        MenuAnchor::ContextMenu { response, popup_id } => {
            let id = popup_id.unwrap_or_else(|| response.id.with("context_menu_popup"));
            let was_open = Popup::is_id_open(ui.ctx(), id);
            if !was_open {
                clear_submenu_state(ui.ctx(), id);
            }
            let shown = Popup::context_menu(response)
                .id(id)
                .align(emath::RectAlign::BOTTOM_START)
                .align_alternatives(&[
                    emath::RectAlign::TOP_START,
                    emath::RectAlign::BOTTOM_END,
                    emath::RectAlign::TOP_END,
                ])
                .close_behavior(close_behavior)
                .frame(theme.frame(&t))
                .width(menu_w)
                .show(|popup_ui| {
                    show_context_menu_contents_impl(popup_ui, theme, &t, menu_w, items, id)
                });
            close_if_clicked_outside(ui.ctx(), id, was_open, shown.as_ref(), needs_manual_close);
            shown.and_then(|r| r.inner)
        }
        MenuAnchor::InsideUi => {
            let menu_id = ui.id().with("inside_ui_context_menu");
            show_context_menu_contents_impl(ui, theme, &t, menu_w, items, menu_id)
        }
    }
}

/// Renders the list of menu items inside an open popup or container.
pub fn show_context_menu_contents<T: Clone + PartialEq>(
    ui: &mut Ui,
    theme: &ContextMenuTheme,
    t: &Tokens,
    menu_w: f32,
    items: &[MenuItem<T>],
) -> Option<T> {
    let menu_id = ui.id().with("context_menu_contents");
    show_context_menu_contents_impl(ui, theme, t, menu_w, items, menu_id)
}

fn clear_submenu_state(ctx: &egui::Context, menu_id: Id) {
    ctx.data_mut(|d| {
        d.remove::<Option<usize>>(menu_id.with("open_submenu"));
        d.remove::<egui::Rect>(menu_id.with("submenu_rect"));
    });
}

fn close_if_clicked_outside<T: Clone + PartialEq>(
    ctx: &egui::Context,
    menu_id: Id,
    was_open: bool,
    shown: Option<&egui::InnerResponse<Option<T>>>,
    needs_manual_close: bool,
) {
    if !needs_manual_close || !was_open {
        return;
    }
    let Some(shown) = shown else {
        return;
    };
    if !ctx.input(|i| i.pointer.any_click()) {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) else {
        return;
    };
    let submenu_rect = ctx.data(|d| d.get_temp::<egui::Rect>(menu_id.with("submenu_rect")));
    let inside =
        shown.response.rect.contains(pos) || submenu_rect.is_some_and(|rect| rect.contains(pos));
    if !inside {
        Popup::close_id(ctx, menu_id);
        clear_submenu_state(ctx, menu_id);
    }
}

fn show_context_menu_contents_impl<T: Clone + PartialEq>(
    ui: &mut Ui,
    theme: &ContextMenuTheme,
    t: &Tokens,
    menu_w: f32,
    items: &[MenuItem<T>],
    menu_id: Id,
) -> Option<T> {
    let open_submenu_id = menu_id.with("open_submenu");
    let submenu_rect_id = menu_id.with("submenu_rect");
    // Stale rect from a previous frame must not keep an outside click "inside".
    ui.ctx()
        .data_mut(|d| d.remove::<egui::Rect>(submenu_rect_id));
    let mut open_submenu = ui
        .ctx()
        .data(|d| d.get_temp::<Option<usize>>(open_submenu_id))
        .flatten();

    // egui may run several passes inside a single frame (for example the popup
    // sizing pass). A click must only be handled once, otherwise toggling a
    // submenu would open and close it again within the same frame.
    let frame_nr = ui.ctx().cumulative_frame_nr();
    let click_frame_id = menu_id.with("click_frame");
    let click_consumed = ui.ctx().data(|d| d.get_temp::<u64>(click_frame_id)) == Some(frame_nr);
    let click_active = !click_consumed && ui.ctx().input(|i| i.pointer.any_click());

    let mut selected_action: Option<T> = None;
    let mut open_row_rect: Option<Rect> = None;
    let mut click_used = false;

    render_menu_rows(
        ui,
        theme,
        t,
        menu_w,
        items,
        menu_id,
        &mut open_submenu,
        &mut open_row_rect,
        &mut selected_action,
        click_active,
        &mut click_used,
    );

    // The submenu stays open only while the pointer is over its row or its panel.
    if open_submenu.is_some() {
        let hover = ui.ctx().pointer_hover_pos();
        let submenu_rect = ui.ctx().data(|d| d.get_temp::<egui::Rect>(submenu_rect_id));
        let still_inside = hover.is_some_and(|pos| {
            open_row_rect.is_some_and(|rect| rect.contains(pos))
                || submenu_rect.is_some_and(|rect| rect.contains(pos))
        });
        if !still_inside {
            open_submenu = None;
        }
    }

    ui.ctx()
        .data_mut(|d| d.insert_temp(open_submenu_id, open_submenu));
    if click_used {
        ui.ctx()
            .data_mut(|d| d.insert_temp(click_frame_id, frame_nr));
    }

    selected_action
}

/// Renders one flat list of menu rows.
///
/// Scrollable sections recurse into this function with their own throwaway
/// submenu state, so only non-nested rows (actions, checks, headings) are expected there.
#[allow(clippy::too_many_arguments)]
fn render_menu_rows<T: Clone + PartialEq>(
    ui: &mut Ui,
    theme: &ContextMenuTheme,
    t: &Tokens,
    menu_w: f32,
    items: &[MenuItem<T>],
    menu_id: Id,
    open_submenu: &mut Option<usize>,
    open_row_rect: &mut Option<Rect>,
    selected_action: &mut Option<T>,
    click_active: bool,
    click_used: &mut bool,
) {
    ui.set_width(menu_w);
    ui.set_max_width(menu_w);
    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);

    for (index, item) in items.iter().enumerate() {
        match item {
            MenuItem::Separator => paint_separator_row(ui, theme, t, menu_w),
            MenuItem::Heading(label) => paint_heading_row(ui, theme, t, menu_w, label),
            MenuItem::Disabled { label, icon } => {
                let (item_rect, _) =
                    ui.allocate_exact_size(egui::vec2(menu_w, theme.item_height), Sense::hover());
                let color = t.muted.gamma_multiply(0.45);
                let cy = item_rect.center().y;
                let icon_x = item_rect.min.x + theme.padding_x + theme.icon_size / 2.0;
                paint_icon(
                    ui.painter(),
                    Pos2::new(icon_x, cy),
                    *icon,
                    theme.icon_size,
                    color,
                );
                ui.painter().text(
                    Pos2::new(icon_x + theme.icon_size / 2.0 + theme.icon_gap, cy),
                    Align2::LEFT_CENTER,
                    label,
                    FontId::proportional(theme.font_size),
                    color,
                );
            }
            MenuItem::Action {
                id,
                label,
                icon,
                destructive,
            } => {
                let (item_rect, item_resp) =
                    ui.allocate_exact_size(egui::vec2(menu_w, theme.item_height), Sense::click());
                paint_action_row(
                    ui,
                    theme,
                    t,
                    item_rect,
                    item_resp.hovered(),
                    *destructive,
                    *icon,
                    label,
                );

                if click_active && item_resp.clicked() {
                    *selected_action = Some(id.clone());
                    *click_used = true;
                    ui.close();
                }
            }
            MenuItem::Check {
                id,
                label,
                checked,
                icon,
            } => {
                let item_resp =
                    paint_check_row(ui, theme, t, menu_w, label, *checked, icon.as_ref());
                // Toggling keeps the menu open so several values can be picked in a row.
                if click_active && item_resp.clicked() {
                    *selected_action = Some(id.clone());
                    *click_used = true;
                }
            }
            MenuItem::Submenu {
                label,
                icon,
                items: sub_items,
                ..
            } => {
                let (item_rect, item_resp) =
                    ui.allocate_exact_size(egui::vec2(menu_w, theme.item_height), Sense::click());
                let is_open = *open_submenu == Some(index);
                let is_hovered = item_resp.hovered();
                paint_action_row(
                    ui,
                    theme,
                    t,
                    item_rect,
                    is_hovered || is_open,
                    false,
                    *icon,
                    label,
                );
                paint_icon(
                    ui.painter(),
                    Pos2::new(
                        item_rect.max.x - theme.padding_x - 4.0,
                        item_rect.center().y,
                    ),
                    Icon::ChevronRight,
                    10.0,
                    if is_hovered || is_open {
                        t.ink_strong
                    } else {
                        t.muted
                    },
                );

                // A row closed by click must stay closed until the pointer leaves
                // it, otherwise the hover rule below would reopen it immediately.
                let hover_block_id = menu_id.with("hover_block");
                let mut hover_blocked =
                    ui.ctx().data(|d| d.get_temp::<usize>(hover_block_id)) == Some(index);
                let mut clicked_closed = false;

                if click_active && item_resp.clicked() {
                    // Click toggles the submenu; the click guard above makes sure a
                    // multi-pass frame does not toggle it twice.
                    if is_open {
                        *open_submenu = None;
                        clicked_closed = true;
                        ui.ctx().data_mut(|d| d.insert_temp(hover_block_id, index));
                    } else {
                        *open_submenu = Some(index);
                        ui.ctx().data_mut(|d| d.remove::<usize>(hover_block_id));
                    }
                    *click_used = true;
                } else if hover_blocked && !is_hovered {
                    ui.ctx().data_mut(|d| d.remove::<usize>(hover_block_id));
                    hover_blocked = false;
                }

                // Hovering a row (or a sibling while one is open) switches the submenu.
                if !clicked_closed && !hover_blocked && is_hovered && *open_submenu != Some(index) {
                    *open_submenu = Some(index);
                }

                if *open_submenu == Some(index) {
                    *open_row_rect = Some(item_rect);
                    let submenu_id = menu_id.with(("submenu", index));
                    let sub_w = theme.compute_menu_width(ui.ctx(), sub_items);
                    let shown = Popup::from_response(&item_resp)
                        .id(submenu_id)
                        .open(true)
                        .align(emath::RectAlign::RIGHT_START)
                        .align_alternatives(&[
                            emath::RectAlign::LEFT_START,
                            emath::RectAlign::RIGHT_END,
                            emath::RectAlign::LEFT_END,
                        ])
                        .gap(0.0)
                        .width(sub_w)
                        .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
                        .frame(theme.frame(t))
                        .show(|sub_ui| {
                            show_context_menu_contents_impl(
                                sub_ui, theme, t, sub_w, sub_items, submenu_id,
                            )
                        });
                    if let Some(inner) = shown {
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(menu_id.with("submenu_rect"), inner.response.rect);
                        });
                        if inner.inner.is_some() {
                            *selected_action = inner.inner;
                        }
                    }
                }
            }
            MenuItem::Scroll {
                max_height,
                items: block,
            } => {
                // Keep room for the scrollbar so it never covers row labels.
                let block_w = (menu_w - SCROLL_BAR_WIDTH).max(1.0);
                egui::ScrollArea::vertical()
                    .id_salt(menu_id.with(("scroll", index)))
                    .max_height(*max_height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let mut nested_open: Option<usize> = None;
                        let mut nested_row: Option<Rect> = None;
                        render_menu_rows(
                            ui,
                            theme,
                            t,
                            block_w,
                            block,
                            menu_id,
                            &mut nested_open,
                            &mut nested_row,
                            selected_action,
                            click_active,
                            click_used,
                        );
                    });
            }
        }
    }
}

fn paint_separator_row(ui: &mut Ui, theme: &ContextMenuTheme, t: &Tokens, menu_w: f32) {
    let (sep_rect, _) =
        ui.allocate_exact_size(egui::vec2(menu_w, theme.separator_height), Sense::hover());
    ui.painter().hline(
        (sep_rect.min.x + theme.padding_x)..=(sep_rect.max.x - theme.padding_x),
        sep_rect.center().y,
        Stroke::new(1.0, t.muted.linear_multiply(0.2)),
    );
}

fn paint_heading_row(ui: &mut Ui, theme: &ContextMenuTheme, t: &Tokens, menu_w: f32, label: &str) {
    let (item_rect, _) = ui.allocate_exact_size(egui::vec2(menu_w, 20.0), Sense::hover());
    ui.painter().text(
        Pos2::new(item_rect.min.x + theme.padding_x, item_rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(10.0),
        t.faint,
    );
}

fn paint_check_row(
    ui: &mut Ui,
    theme: &ContextMenuTheme,
    t: &Tokens,
    menu_w: f32,
    label: &str,
    checked: bool,
    icon: Option<&MenuCheckIcon>,
) -> Response {
    let (item_rect, item_resp) =
        ui.allocate_exact_size(egui::vec2(menu_w, theme.item_height), Sense::click());
    let is_hovered = item_resp.hovered();
    if is_hovered {
        ui.painter().rect_filled(
            item_rect,
            theme.corner_radius,
            theme.hover_fill.unwrap_or(t.sunken),
        );
    }

    let cy = item_rect.center().y;
    let box_rect = egui::Rect::from_center_size(
        Pos2::new(
            item_rect.min.x + theme.padding_x + theme.icon_size / 2.0,
            cy,
        ),
        egui::vec2(theme.icon_size, theme.icon_size),
    );
    super::checkbox::paint_checkbox_indicator(ui.painter(), t, box_rect, checked, is_hovered);

    let mut text_start_x = item_rect.min.x + theme.padding_x + theme.icon_size + theme.icon_gap;
    if let Some(icon) = icon {
        let icon_rect = egui::Rect::from_center_size(
            Pos2::new(
                item_rect.min.x
                    + theme.padding_x
                    + theme.icon_size
                    + CHECK_ICON_GAP
                    + theme.icon_size / 2.0,
                cy,
            ),
            egui::vec2(theme.icon_size, theme.icon_size),
        );
        ui.painter()
            .rect_filled(icon_rect, CornerRadius::ZERO, t.sunken);
        match icon {
            MenuCheckIcon::Swatch(color) => {
                ui.painter()
                    .rect_filled(icon_rect, CornerRadius::ZERO, *color);
            }
            MenuCheckIcon::Texture { texture_id, uv } => {
                ui.painter()
                    .image(*texture_id, icon_rect, *uv, Color32::WHITE);
            }
        }
        ui.painter().rect_stroke(
            icon_rect,
            CornerRadius::ZERO,
            t.hairline(),
            egui::StrokeKind::Inside,
        );
        text_start_x += theme.icon_size + CHECK_ICON_GAP;
    }

    let fg_color = if is_hovered || checked {
        t.ink_strong
    } else {
        theme.text_color.unwrap_or(t.ink)
    };
    ui.painter().text(
        Pos2::new(text_start_x, cy),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(theme.font_size),
        fg_color,
    );

    item_resp
}

/// Paints the shared flat row background, left icon and label for action/submenu rows.
#[allow(clippy::too_many_arguments)]
fn paint_action_row(
    ui: &Ui,
    theme: &ContextMenuTheme,
    t: &Tokens,
    item_rect: egui::Rect,
    highlighted: bool,
    destructive: bool,
    icon: Icon,
    label: &str,
) {
    if highlighted {
        let fill = if destructive {
            theme.destructive_hover_fill
        } else {
            theme.hover_fill.unwrap_or(t.sunken)
        };
        ui.painter()
            .rect_filled(item_rect, theme.corner_radius, fill);
    }

    let (fg_color, icon_color) = if destructive {
        (theme.destructive_color, theme.destructive_color)
    } else if highlighted {
        (t.ink_strong, t.ink_strong)
    } else {
        (theme.text_color.unwrap_or(t.ink), t.muted)
    };

    let cy = item_rect.center().y;
    paint_icon(
        ui.painter(),
        Pos2::new(
            item_rect.min.x + theme.padding_x + theme.icon_size / 2.0,
            cy,
        ),
        icon,
        theme.icon_size,
        icon_color,
    );
    ui.painter().text(
        Pos2::new(
            item_rect.min.x + theme.padding_x + theme.icon_size + theme.icon_gap,
            cy,
        ),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(theme.font_size),
        fg_color,
    );
}

/// Checks whether a menu popup with the specified `Id` is currently open in egui memory.
pub fn is_menu_open(ctx: &egui::Context, popup_id: Id) -> bool {
    Popup::is_id_open(ctx, popup_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_context_menu_theme_defaults() {
        let theme = ContextMenuTheme::default();
        assert_eq!(theme.corner_radius, CornerRadius::ZERO);
        assert_eq!(theme.min_width, MENU_MIN_WIDTH);
        assert_eq!(theme.max_width, MENU_MAX_WIDTH);
        assert_eq!(theme.item_height, 26.0);
        assert_eq!(theme.font_size, 12.0);
        assert_eq!(theme.icon_size, 13.0);
        assert_eq!(theme.icon_gap, 8.0);
        assert_eq!(theme.padding_x, 10.0);
    }

    #[test]
    fn test_menu_width_computation() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
        let theme = ContextMenuTheme::default();

        // 1. Very short items are clamped to MENU_MIN_WIDTH (130px)
        let short_items = [
            MenuItem::action("act1", "A", Icon::Copy),
            MenuItem::action("act2", "B", Icon::Delete),
        ];
        let w_short = theme.compute_menu_width(&ctx, &short_items);
        assert_eq!(w_short, MENU_MIN_WIDTH);

        // 2. Normal items fit content
        let normal_items = [
            MenuItem::action("dup", "Duplicate", Icon::Copy),
            MenuItem::action("del", "Delete", Icon::Delete),
        ];
        let w_normal = theme.compute_menu_width(&ctx, &normal_items);
        assert!(w_normal >= MENU_MIN_WIDTH);
        assert!(w_normal <= MENU_MAX_WIDTH);

        // 3. Very long items are clamped to MENU_MAX_WIDTH (240px)
        let long_items = [
            MenuItem::action(
                "long",
                "This is an extraordinarily long action label that definitely exceeds the maximum menu width",
                Icon::File,
            ),
        ];
        let w_long = theme.compute_menu_width(&ctx, &long_items);
        assert_eq!(w_long, MENU_MAX_WIDTH);
    }

    #[test]
    fn test_menu_item_constructors() {
        let a = MenuItem::action(1, "Test Action", Icon::Copy);
        match a {
            MenuItem::Action {
                id,
                label,
                icon,
                destructive,
            } => {
                assert_eq!(id, 1);
                assert_eq!(label, "Test Action");
                assert_eq!(icon, Icon::Copy);
                assert!(!destructive);
            }
            MenuItem::Separator => panic!("Expected Action"),
            _ => panic!("Expected Action"),
        }

        let d = MenuItem::destructive(2, "Delete Item", Icon::Delete);
        match d {
            MenuItem::Action {
                id,
                label,
                icon,
                destructive,
            } => {
                assert_eq!(id, 2);
                assert_eq!(label, "Delete Item");
                assert_eq!(icon, Icon::Delete);
                assert!(destructive);
            }
            _ => panic!("Expected Action"),
        }

        let s: MenuItem<i32> = MenuItem::separator();
        match s {
            MenuItem::Separator => {}
            _ => panic!("Expected Separator"),
        }
    }

    #[test]
    fn test_check_heading_and_submenu_constructors() {
        let check = MenuItem::check(7i32, "Forest", true);
        assert_eq!(check.label(), Some("Forest"));
        assert!(!check.is_submenu());
        match check {
            MenuItem::Check {
                id,
                label,
                checked,
                icon,
            } => {
                assert_eq!(id, 7);
                assert_eq!(label, "Forest");
                assert!(checked);
                assert!(icon.is_none());
            }
            _ => panic!("Expected Check"),
        }

        let icon = MenuCheckIcon::Swatch(Color32::RED);
        let with_icon = MenuItem::check_with_icon(3i32, "Desert", false, icon.clone());
        match with_icon {
            MenuItem::Check {
                icon: Some(found), ..
            } => assert_eq!(found, icon),
            _ => panic!("Expected Check with icon"),
        }

        let heading: MenuItem<i32> = MenuItem::heading("REQUIREMENT");
        assert_eq!(heading.label(), Some("REQUIREMENT"));
        assert!(matches!(heading, MenuItem::Heading(_)));

        let submenu = MenuItem::submenu(
            9i32,
            "Biome Conditions",
            Icon::Enum,
            vec![MenuItem::check(8i32, "Desert", false)],
        );
        assert_eq!(submenu.label(), Some("Biome Conditions"));
        assert!(submenu.is_submenu());
        match submenu {
            MenuItem::Submenu {
                id,
                label,
                icon,
                items,
            } => {
                assert_eq!(id, 9);
                assert_eq!(label, "Biome Conditions");
                assert_eq!(icon, Icon::Enum);
                assert_eq!(items.len(), 1);
            }
            _ => panic!("Expected Submenu"),
        }
    }

    #[test]
    fn test_scroll_section_measures_widest_row() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
        let theme = ContextMenuTheme::default();

        let flat = [MenuItem::check(1u8, "Deep Forest Biome Value", false)];
        let scroll = [MenuItem::scroll(
            100.0,
            vec![MenuItem::check(1u8, "Deep Forest Biome Value", false)],
        )];
        let flat_w = theme.compute_menu_width(&ctx, &flat);
        let scroll_w = theme.compute_menu_width(&ctx, &scroll);
        assert!(
            scroll_w > flat_w,
            "scrollable sections must reserve room for the scrollbar: {scroll_w} <= {flat_w}"
        );
        assert!(
            flat_w < MENU_MAX_WIDTH,
            "test label must not hit the width cap"
        );
    }

    #[test]
    fn test_submenu_width_reserves_chevron_space() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
        let theme = ContextMenuTheme::default();

        let action = [MenuItem::action(1u8, "Biome Conditions", Icon::Enum)];
        let submenu = [MenuItem::submenu(
            1u8,
            "Biome Conditions",
            Icon::Enum,
            vec![MenuItem::heading("REQUIREMENT")],
        )];
        let action_w = theme.compute_menu_width(&ctx, &action);
        let submenu_w = theme.compute_menu_width(&ctx, &submenu);
        assert!(
            submenu_w >= action_w,
            "submenu rows must reserve room for the chevron: {submenu_w} < {action_w}"
        );

        // Headings participate in width measurement as well.
        let long_heading: [MenuItem<i32>; 1] = [MenuItem::heading(
            "This heading is deliberately long enough to hit the menu width cap",
        )];
        assert_eq!(
            theme.compute_menu_width(&ctx, &long_heading),
            MENU_MAX_WIDTH
        );
    }

    #[test]
    fn test_context_menu_frame_helper() {
        let ctx = egui::Context::default();
        let t = Tokens::get(&ctx);
        let theme = ContextMenuTheme::default();
        let frame = theme.frame(&t);
        assert_eq!(frame.corner_radius, CornerRadius::ZERO);
    }

    #[test]
    fn test_submenu_hover_opens_and_click_toggles() {
        use egui::{vec2, Event, Modifiers, PointerButton, Pos2, RawInput, Rect};

        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
        let button_rect = Rect::from_min_size(Pos2::new(20.0, 20.0), vec2(140.0, 24.0));
        let response_id = std::cell::Cell::new(Id::NULL);
        let items = vec![
            MenuItem::action(0u8, "Duplicate", Icon::Copy),
            MenuItem::submenu(
                1u8,
                "Biome Conditions",
                Icon::Enum,
                vec![MenuItem::check(2u8, "Forest", false)],
            ),
        ];

        let run = |events: Vec<Event>| {
            let mut output = ctx.run_ui(
                RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ui| {
                    let resp = ui.allocate_rect(button_rect, Sense::click());
                    response_id.set(resp.id);
                    show_context_menu(ui, MenuAnchor::button(&resp), &items);
                },
            );
            output.textures_delta.clear();
        };

        let open_submenu_of = |id: Id| {
            ctx.data(|d| d.get_temp::<Option<usize>>(id.with("open_submenu")))
                .flatten()
        };

        run(Vec::new());
        let center = button_rect.center();
        run(vec![
            Event::PointerMoved(center),
            Event::PointerButton {
                pos: center,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ]);
        run(vec![Event::PointerButton {
            pos: center,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }]);
        let popup_id = response_id.get().with("context_menu_popup");
        assert!(
            Popup::is_id_open(&ctx, popup_id),
            "button click should open the menu"
        );

        // Second row (index 1) starts below the 4 px frame margin and the first 26 px row.
        let row_pos = Pos2::new(
            button_rect.max.x - 30.0,
            button_rect.max.y + 4.0 + 26.0 + 13.0,
        );

        // Hovering the row opens the submenu. egui hit-tests against the previous
        // frame's widget rects, so a freshly shown popup needs one extra frame.
        run(vec![Event::PointerMoved(row_pos)]);
        run(vec![Event::PointerMoved(Pos2::new(
            row_pos.x + 1.0,
            row_pos.y,
        ))]);
        assert_eq!(
            open_submenu_of(popup_id),
            Some(1),
            "hovering the row should open the submenu"
        );
        assert!(
            ctx.data(|d| d.get_temp::<egui::Rect>(popup_id.with("submenu_rect")))
                .is_some(),
            "the submenu popup should have rendered"
        );

        // A following idle frame keeps it open while the pointer stays on the row.
        run(Vec::new());
        assert_eq!(
            open_submenu_of(popup_id),
            Some(1),
            "the submenu must stay open while hovered"
        );

        // Clicking the open row closes the submenu but not the parent menu.
        run(vec![Event::PointerButton {
            pos: row_pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }]);
        run(vec![Event::PointerButton {
            pos: row_pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }]);
        assert_eq!(
            open_submenu_of(popup_id),
            None,
            "clicking the open row should close the submenu"
        );
        assert!(
            Popup::is_id_open(&ctx, popup_id),
            "clicking a submenu row must not close the parent menu"
        );

        // Hover alone must not immediately reopen it; a second click does.
        run(Vec::new());
        assert_eq!(
            open_submenu_of(popup_id),
            None,
            "the closed submenu must not reopen from the same hover"
        );
        run(vec![Event::PointerButton {
            pos: row_pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }]);
        run(vec![Event::PointerButton {
            pos: row_pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }]);
        assert_eq!(
            open_submenu_of(popup_id),
            Some(1),
            "clicking a closed row should open the submenu again"
        );

        // Moving the pointer away closes the submenu.
        run(vec![Event::PointerMoved(Pos2::new(700.0, 500.0))]);
        assert_eq!(
            open_submenu_of(popup_id),
            None,
            "leaving the submenu should close it"
        );
        assert!(
            Popup::is_id_open(&ctx, popup_id),
            "leaving the submenu must not close the parent menu"
        );
    }
}
