//! Right-click menus for copying and pasting custom data and collision shapes.

use egui::{Id, Pos2, Rect, Ui};
use lc_canvas::icons::Icon;
use lc_canvas::theme::Tokens;

use super::custom_data_item::TileCustomDataEntry;
use crate::shared::ui::context_menu::{show_context_menu_contents, ContextMenuTheme, MenuItem};

/// Shows a right-click menu over `area`.
///
/// `context` captures what was under the pointer when the menu opened.
/// Returns the clicked action together with that context.
pub(super) fn right_click_menu<C: Clone + Send + Sync + 'static>(
    ui: &mut Ui,
    t: &Tokens,
    id: Id,
    area: Rect,
    context: impl FnOnce(Pos2) -> C,
    items: impl FnOnce(&C) -> Vec<MenuItem<&'static str>>,
) -> Option<(&'static str, C)> {
    if ui.input(|i| i.pointer.secondary_clicked()) && ui.rect_contains_pointer(area) {
        if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
            let ctx_value = context(pos);
            ui.ctx().data_mut(|d| d.insert_temp(id, (pos, ctx_value)));
        }
    }

    let (pos, ctx_value) = ui.ctx().data(|d| d.get_temp::<(Pos2, C)>(id))?;
    let items = items(&ctx_value);
    if items.is_empty() {
        ui.ctx().data_mut(|d| d.remove::<(Pos2, C)>(id));
        return None;
    }

    let theme = ContextMenuTheme::default();
    let menu_w = theme.compute_menu_width(ui.ctx(), &items);
    let mut picked = None;
    let area_resp = egui::Area::new(id.with("area"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ui.ctx(), |ui| {
            theme.frame(t).show(ui, |ui| {
                picked = show_context_menu_contents(ui, &theme, t, menu_w, &items);
            });
        });

    let pressed_outside = ui.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|p| !area_resp.response.rect.contains(p))
    });
    let escaped = ui.input(|i| i.key_pressed(egui::Key::Escape));
    if picked.is_some() || pressed_outside || escaped {
        ui.ctx().data_mut(|d| d.remove::<(Pos2, C)>(id));
    }
    picked.map(|action| (action, ctx_value))
}

/// Copy / paste menu shared by tile custom data and collision shape custom data.
pub(super) fn entries_context_menu(
    ui: &mut Ui,
    t: &Tokens,
    area: Rect,
    card_rects: &[Rect],
    entries: &mut Vec<TileCustomDataEntry>,
    dirty: &mut bool,
) {
    // One clipboard for the whole app, so data can move between both panels.
    let clip_id = Id::new("tileset_custom_data_clipboard");
    let clipboard = ui
        .ctx()
        .data(|d| d.get_temp::<Vec<TileCustomDataEntry>>(clip_id))
        .unwrap_or_default();

    let picked = right_click_menu(
        ui,
        t,
        Id::new("tileset_custom_data_menu"),
        area,
        |pos| card_rects.iter().position(|r| r.contains(pos)),
        |card| {
            let mut items = Vec::new();
            if card.is_some() {
                items.push(MenuItem::action("copy", "Copy", Icon::Copy));
            }
            if !entries.is_empty() {
                items.push(MenuItem::action("copy_all", "Copy All", Icon::Copy));
            }
            items.push(MenuItem::action_enabled(
                !clipboard.is_empty(),
                "paste",
                "Paste",
                Icon::Paste,
            ));
            items
        },
    );

    let Some((action, card)) = picked else {
        return;
    };
    match action {
        "copy" => {
            if let Some(entry) = card.and_then(|i| entries.get(i)) {
                let copied = vec![entry.clone()];
                ui.ctx().data_mut(|d| d.insert_temp(clip_id, copied));
            }
        }
        "copy_all" => {
            let copied = entries.clone();
            ui.ctx().data_mut(|d| d.insert_temp(clip_id, copied));
        }
        "paste" => {
            // Same key is overwritten, new keys are appended.
            for item in clipboard {
                match entries.iter_mut().find(|e| e.key == item.key) {
                    Some(existing) => *existing = item,
                    None => entries.push(item),
                }
                *dirty = true;
            }
        }
        _ => {}
    }
}
