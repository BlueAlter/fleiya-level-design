//! Left panel showing enum definitions list, search filtering, and quick actions.

use egui::{
    vec2, Align, CornerRadius, CursorIcon, Frame, Id, Layout, Margin, Panel, Pos2, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui,
};

use mv_canvas::icons::Icon;
use mv_canvas::theme::Tokens;
use mv_core::defs::{EnumDef, EnumValueDef};
use mv_core::id::EnumDefId;

use super::types::{
    compute_enum_usage, draw_six_dot_handle, enum_card_menu_items, reorder_item, DeleteTarget,
    EnumListAction, EnumViewState, MoreMenuAction, DRAG_HANDLE_GAP, DRAG_HANDLE_WIDTH,
    ENUM_CARD_GAP, ENUM_CARD_HEIGHT, ENUM_CARD_PADDING_X, ENUM_CARD_PADDING_Y, KEBAB_ICON_GAP,
    KEBAB_ICON_WIDTH,
};
use crate::features::editor::shell_app::ShellApp;
use crate::features::enums::file::EnumFileDialogManager;
use crate::features::enums::metrics::*;
use crate::shared::ui::context_menu::{is_menu_open, show_context_menu, MenuAnchor, MenuItem};
use crate::shared::ui::def_workspace::{group_items_by_tag, tag_group_container, DefItem};
use crate::shared::ui::drag_list::{paint_placeholder, DragListState, DragOutcome, DragTheme};
use crate::shared::ui::icon_button::{icon_button, IconButtonStyle};
use crate::shared::ui::reorder::Slot;

pub fn render_left_panel(
    app: &mut ShellApp,
    ui: &mut Ui,
    state: &mut EnumViewState,
    dialog_manager: &std::sync::Arc<EnumFileDialogManager>,
) {
    let t = Tokens::get(ui.ctx());

    Panel::left("enum_mode_left_panel")
        .default_size(LEFT_PANEL_WIDTH)
        .min_size(LEFT_PANEL_WIDTH)
        .max_size(440.0)
        .resizable(true)
        .frame(
            Frame::new()
                .fill(t.panel)
                // Match the Settings and definition panels: the same padding on
                // every side keeps the first row and the body aligned.
                .inner_margin(Margin::same(WORKSPACE_PADDING as i8)),
        )
        .show(ui, |ui| {
            crate::shared::ui::split_panel::lock_panel_content_width(ui, |ui| {
                ui.set_width(ui.available_width());
                // Pin the list to the panel content width so the cards line up with the
                // search box instead of re-reading a widget-dependent width per row.
                let list_w = ui.available_width();

                // 1. Top action row: "+ New Enum" (stretches) + square 1:1 "..." button
                let btn_h = CONTROL_HEIGHT_COMPACT;
                let gap = 6.0;
                let dots_btn_size = ICON_BUTTON_SIZE_COMPACT;
                let new_btn_w = (ui.available_width() - dots_btn_size - gap).max(1.0);

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;

                    let new_btn = ui.add_sized(
                        [new_btn_w, btn_h],
                        egui::Button::new(
                            RichText::new("+ New Enum")
                                .size(12.0)
                                .strong()
                                .color(t.invert_fg),
                        )
                        .fill(t.accent)
                        .corner_radius(CornerRadius::same(3)),
                    );
                    if new_btn.clicked() {
                        let next_id =
                            EnumDefId(app.enum_draft.iter().map(|e| e.id.0).max().unwrap_or(0) + 1);
                        let name = format!("Enum_{}", next_id.0);
                        let def = EnumDef {
                            id: next_id,
                            name,
                            tileset_id: None,
                            tags: Vec::new(),
                            values: vec![
                                EnumValueDef {
                                    id: "Common".to_string(),
                                    name: "Common".to_string(),
                                    color: [156, 163, 175, 255],
                                    tile: None,
                                },
                                EnumValueDef {
                                    id: "Uncommon".to_string(),
                                    name: "Uncommon".to_string(),
                                    color: [61, 214, 184, 255],
                                    tile: None,
                                },
                            ],
                        };
                        state.ensure_value_uids(next_id, 2);
                        app.enum_drafts.insert(
                            next_id,
                            crate::features::editor::shell_app::EnumDraft::new(def.clone()),
                        );
                        app.enum_draft.push(def);
                        app.selected_enum_def = Some(next_id);
                        app.enum_draft_revision += 1;
                        state.active_sub_tab = 0;
                        ui.ctx().request_repaint();
                    }

                    // Standardized 1:1 square button (exact 28x28)
                    let dots_resp = icon_button(
                        ui,
                        Icon::DotsThreeVertical,
                        dots_btn_size,
                        IconButtonStyle::bordered(),
                    )
                    .on_hover_text("More actions (Import / Export All)");

                    let more_menu_items = [
                        MenuItem::action(MoreMenuAction::Import, "Import...", Icon::Import),
                        MenuItem::action(MoreMenuAction::ExportAll, "Export All...", Icon::Export),
                    ];

                    if let Some(act) = show_context_menu(
                        ui,
                        MenuAnchor::button_with_id(
                            &dots_resp,
                            Id::new("enum_left_more_menu_popup"),
                        ),
                        &more_menu_items,
                    ) {
                        match act {
                            MoreMenuAction::Import => dialog_manager.request_import(),
                            MoreMenuAction::ExportAll => {
                                dialog_manager.request_export_all(&app.project.name);
                            }
                        }
                    }
                });

                ui.add_space(8.0);

                // 2. Search box (Section C & Item 7: centered text, 8px margin, 28px height)
                ui.add_sized(
                    [ui.available_width(), 28.0],
                    TextEdit::singleline(&mut state.search_query)
                        .id(Id::new("enum_search_query"))
                        .hint_text("Search enums...")
                        .vertical_align(Align::Center)
                        .margin(Margin::symmetric(8, 0)),
                );

                ui.add_space(12.0);

                // 3. Header: ENUM DEFINITIONS (N)
                let draft_enums = &app.enum_draft;
                ui.label(
                    RichText::new(format!("ENUM DEFINITIONS ({})", draft_enums.len()))
                        .size(11.0)
                        .strong()
                        .color(t.accent_ink),
                );

                ui.add_space(10.0);

                // 4. Cards list. Tags group the list exactly like the entity, layer and
                // tileset panels; a list with no tagged definitions stays flat.
                let query = state.search_query.trim().to_lowercase();
                let filtered_indices: Vec<usize> = draft_enums
                    .iter()
                    .enumerate()
                    .filter(|(_, e)| query.is_empty() || e.name.to_lowercase().contains(&query))
                    .map(|(idx, _)| idx)
                    .collect();

                let group_items: Vec<DefItem<EnumDefId>> = draft_enums
                    .iter()
                    .map(|e| DefItem::new(e.id, e.name.clone()).with_tags(e.tags.clone()))
                    .collect();
                let groups = group_items_by_tag(&group_items, &filtered_indices);

                let mut card_rects = Vec::with_capacity(filtered_indices.len());
                let mut delete_btn_rects = Vec::with_capacity(filtered_indices.len());
                let drag_theme = DragTheme::from_accent(t.accent);
                let mut pending_list_action: Option<EnumListAction> = None;
                let mut pending_reorders: Vec<(usize, usize)> = Vec::new();
                let selected_changed = state.previous_selected_enum != app.selected_enum_def;

                // Use the app scroll style (invisible until hovered) like the other
                // definition panels; `ScrollStyle::thin` paints its background over the
                // right edge of every card.
                ScrollArea::vertical()
                    .id_salt("enum_cards_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.set_min_width(list_w);
                        ui.set_max_width(list_w);
                        if filtered_indices.is_empty() {
                            ui.vertical_centered(|ui| {
                                ui.add_space(20.0);
                                ui.label(RichText::new("No matching enums").color(t.muted));
                            });
                        } else if groups.len() == 1 && groups[0].label.is_empty() {
                            if let Some(movement) = render_enum_group_list(
                                ui,
                                &t,
                                EnumGroupSpec {
                                    enums: draft_enums,
                                    indices: &groups[0].item_indices,
                                    scope: "flat",
                                },
                                &mut app.selected_enum_def,
                                &mut state.enum_drag,
                                &drag_theme,
                                &mut card_rects,
                                &mut delete_btn_rects,
                                &mut pending_list_action,
                                selected_changed,
                            ) {
                                pending_reorders.push(movement);
                            }
                        } else {
                            for group in &groups {
                                // Every group owns its drag state; a shared one would let a
                                // drag started in one group resolve against another group's rows.
                                let grp_drag_id = Id::new(("enum_tag_group_drag", &group.label));
                                let mut grp_drag = ui.ctx().data_mut(|d| {
                                    d.get_temp::<DragListState>(grp_drag_id).unwrap_or_default()
                                });
                                let mut movement: Option<(usize, usize)> = None;
                                tag_group_container(
                                    ui,
                                    &t,
                                    ("enum_tag_group_open", &group.label),
                                    &group.label,
                                    group.item_indices.len(),
                                    group.key.is_some(),
                                    |ui| {
                                        movement = render_enum_group_list(
                                            ui,
                                            &t,
                                            EnumGroupSpec {
                                                enums: draft_enums,
                                                indices: &group.item_indices,
                                                scope: &group.label,
                                            },
                                            &mut app.selected_enum_def,
                                            &mut grp_drag,
                                            &drag_theme,
                                            &mut card_rects,
                                            &mut delete_btn_rects,
                                            &mut pending_list_action,
                                            selected_changed,
                                        );
                                    },
                                );
                                ui.ctx().data_mut(|d| d.insert_temp(grp_drag_id, grp_drag));
                                if let Some(movement) = movement {
                                    pending_reorders.push(movement);
                                }
                                ui.add_space(6.0);
                            }
                        }
                    });

                state.card_rects.clone_from(&card_rects);
                state.delete_btn_rects.clone_from(&delete_btn_rects);

                for (from, to) in pending_reorders {
                    if reorder_item(&mut app.enum_draft, from, to) {
                        app.enum_draft_revision += 1;
                    }
                }

                if let Some(action) = pending_list_action {
                    match action {
                        EnumListAction::Duplicate(id) => {
                            if let Some(new_id) = app.duplicate_enum(id) {
                                app.selected_enum_def = Some(new_id);
                            }
                        }
                        EnumListAction::Delete(id) => {
                            let (entity_count, field_count) = compute_enum_usage(&app.project, id);
                            let target_name = app
                                .enum_draft
                                .iter()
                                .find(|e| e.id == id)
                                .map(|e| e.name.clone())
                                .unwrap_or_default();
                            state.pending_delete = Some(DeleteTarget::Enum {
                                id,
                                name: target_name,
                                entity_count,
                                field_count,
                            });
                        }
                    }
                }
            });
        });
}

/// Read-only inputs for one tag group of enum cards.
struct EnumGroupSpec<'a> {
    /// Every enum definition, in project order.
    enums: &'a [EnumDef],
    /// Indices into `enums` that belong to this group.
    indices: &'a [usize],
    /// Group label, used to keep egui ids unique across groups.
    scope: &'a str,
}

/// Renders one group of enum cards and returns the `(from, to)` reorder request
/// produced when a drag finishes in this group.
#[allow(clippy::too_many_arguments)]
fn render_enum_group_list(
    ui: &mut Ui,
    t: &Tokens,
    spec: EnumGroupSpec<'_>,
    selected: &mut Option<EnumDefId>,
    drag: &mut DragListState,
    drag_theme: &DragTheme,
    card_rects: &mut Vec<Rect>,
    delete_btn_rects: &mut Vec<Rect>,
    pending_action: &mut Option<EnumListAction>,
    scroll_to_selected: bool,
) -> Option<(usize, usize)> {
    let EnumGroupSpec {
        enums,
        indices,
        scope,
    } = spec;
    let list_w = ui.available_width();
    // Rects of this group only: `drag.update` snaps against the list it belongs to.
    let mut group_rects: Vec<Rect> = Vec::with_capacity(indices.len());

    for slot in drag.layout(indices.len()) {
        let order_idx = match slot {
            Slot::Item(i) => i,
            Slot::Placeholder => {
                let ph_h = drag.row_size().map_or(ENUM_CARD_HEIGHT, |size| size.y);
                let (ph_rect, _) = ui.allocate_exact_size(vec2(list_w, ph_h), Sense::hover());
                paint_placeholder(ui.painter(), ph_rect, drag_theme);
                if let Some(drag_idx) = drag.dragging_index() {
                    if let Some(&real_idx) = indices.get(drag_idx) {
                        if let Some(dragged_enum) = enums.get(real_idx) {
                            let ghost_fg = t.ink_strong.gamma_multiply(0.45);
                            let handle_rect = Rect::from_min_size(
                                ph_rect.min + vec2(8.0, 0.0),
                                vec2(16.0, ph_rect.height()),
                            );
                            draw_six_dot_handle(ui.painter(), handle_rect, false, t);
                            ui.painter().text(
                                Pos2::new(handle_rect.max.x + 8.0, ph_rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                &dragged_enum.name,
                                egui::FontId::proportional(13.0),
                                ghost_fg,
                            );
                        }
                    }
                }
                group_rects.push(ph_rect);
                card_rects.push(ph_rect);
                delete_btn_rects.push(ph_rect);
                ui.add_space(ENUM_CARD_GAP);
                continue;
            }
        };
        let Some(&real_idx) = indices.get(order_idx) else {
            continue;
        };
        let e = match enums.get(real_idx) {
            Some(e) => e,
            None => continue,
        };
        let is_selected = *selected == Some(e.id);
        let card_w = list_w;
        let content_h = ENUM_CARD_HEIGHT - 2.0 * ENUM_CARD_PADDING_Y - 2.0;

        let (row_rect, row_resp) =
            ui.allocate_exact_size(vec2(card_w, ENUM_CARD_HEIGHT), Sense::click());
        group_rects.push(row_rect);
        card_rects.push(row_rect);

        let del_btn_rect = Rect::from_min_size(
            Pos2::new(
                row_rect.max.x - ENUM_CARD_PADDING_X - 1.0 - KEBAB_ICON_WIDTH,
                row_rect.min.y + ENUM_CARD_PADDING_Y + 1.0,
            ),
            vec2(KEBAB_ICON_WIDTH, content_h),
        );
        delete_btn_rects.push(del_btn_rect);

        // The same enum can appear under several tag groups, so the scope is part of
        // the id; without it egui would confuse the copies with each other.
        let row_id = Id::new(("enum_row", scope, e.id));
        let kebab_id = row_id.with("kebab");
        let kebab_popup_id = row_id.with("kebab_popup");
        let context_popup_id = row_id.with("context_popup");

        let is_kebab_open = is_menu_open(ui.ctx(), kebab_popup_id);
        let is_context_open = is_menu_open(ui.ctx(), context_popup_id);
        let is_menu_open = is_kebab_open || is_context_open;

        let card_fill = if is_selected {
            t.sunken
        } else if is_menu_open {
            t.sunken.linear_multiply(0.8)
        } else {
            t.panel
        };

        let stroke_color = if is_selected {
            t.accent
        } else if is_menu_open {
            t.accent.linear_multiply(0.6)
        } else if row_resp.hovered() {
            t.muted.linear_multiply(0.5)
        } else {
            t.hairline().color
        };
        let card_stroke = Stroke::new(1.0, stroke_color);

        // 1. Draw card background & border
        ui.painter().rect(
            row_rect,
            CornerRadius::same(4),
            card_fill,
            card_stroke,
            StrokeKind::Inside,
        );

        // 2. Drag handle on left: Sense::drag() only on the handle!
        let handle_rect = Rect::from_min_size(
            Pos2::new(
                row_rect.min.x + ENUM_CARD_PADDING_X + 1.0,
                row_rect.min.y + ENUM_CARD_PADDING_Y + 1.0,
            ),
            vec2(DRAG_HANDLE_WIDTH, content_h),
        );
        let handle_resp = ui.interact(handle_rect, row_id.with("handle"), Sense::drag());
        if handle_resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        if handle_resp.drag_started_by(egui::PointerButton::Primary) {
            drag.begin(ui.ctx(), order_idx, row_rect);
            ui.memory_mut(|m| {
                if let Some(fid) = m.focused() {
                    m.surrender_focus(fid);
                }
                m.stop_text_input();
            });
        }
        let handle_painter = ui.painter().with_clip_rect(handle_rect);
        draw_six_dot_handle(&handle_painter, handle_rect, handle_resp.hovered(), t);

        // 3. Truncated label for enum name
        let text_start_x = handle_rect.max.x + DRAG_HANDLE_GAP;
        let text_end_x = del_btn_rect.min.x - KEBAB_ICON_GAP;
        let text_rect = Rect::from_min_max(
            Pos2::new(text_start_x, row_rect.min.y + ENUM_CARD_PADDING_Y + 1.0),
            Pos2::new(
                text_end_x.max(text_start_x + 10.0),
                row_rect.max.y - ENUM_CARD_PADDING_Y - 1.0,
            ),
        );
        ui.new_child(
            egui::UiBuilder::new()
                .max_rect(text_rect)
                .layout(Layout::left_to_right(Align::Center)),
        )
        .add(
            egui::Label::new(RichText::new(&e.name).strong().color(if is_selected {
                t.ink_strong
            } else {
                t.ink
            }))
            .truncate()
            .selectable(false),
        );

        // 4. Kebab button (⋮): separate widget allocated on top of card
        let kebab_btn = ui
            .interact(del_btn_rect, kebab_id, Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Enum actions");

        let kebab_color = if kebab_btn.hovered() || is_menu_open {
            t.ink_strong
        } else {
            t.muted
        };
        mv_canvas::icons::paint_icon(
            ui.painter(),
            del_btn_rect.center(),
            Icon::DotsThreeVertical,
            13.0,
            kebab_color,
        );

        let card_items = enum_card_menu_items(e.id);

        if let Some(act) = show_context_menu(
            ui,
            MenuAnchor::button_with_id(&kebab_btn, kebab_popup_id),
            &card_items,
        ) {
            *pending_action = Some(act);
        }

        if let Some(act) = show_context_menu(
            ui,
            MenuAnchor::context_menu_with_id(&row_resp, context_popup_id),
            &card_items,
        ) {
            *pending_action = Some(act);
        }

        if row_resp.clicked() && !kebab_btn.clicked() && !handle_resp.dragged() {
            *selected = Some(e.id);
        }

        if scroll_to_selected && is_selected {
            row_resp.scroll_to_me(Some(Align::Center));
        }

        ui.add_space(ENUM_CARD_GAP);
    }

    drag.update(ui, &group_rects, drag_theme);

    match drag.finish(ui) {
        DragOutcome::Dropped { from, to } => {
            let from_real = *indices.get(from)?;
            // Insertion index inside the group, translated back to project order.
            let to_real = match indices.get(to) {
                Some(&idx) => idx,
                None => indices.last()? + 1,
            };
            Some((from_real, to_real))
        }
        _ => None,
    }
}
