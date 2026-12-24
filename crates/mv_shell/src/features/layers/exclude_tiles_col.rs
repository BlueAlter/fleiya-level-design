//! Bottom-left `EXCLUDE TILES` panel for the `AUTO TILE` workspace.
//!
//! Displays a flat, reorderable list of [`ExcludeTileDef`] entries for the
//! active layer. Each entry blocks matching tiles emitted by **earlier** rules.

use egui::{
    vec2, Align2, Button, Color32, CornerRadius, CursorIcon, FontId, Frame, Margin, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, Ui,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::{split_row_widths, RowSlot};
use mv_core::auto_rules::ExcludeTileDef;
use mv_core::defs::LayerDef;
use mv_core::layer::TileRef;
use mv_feature_layers::{
    AddExcludeTileCommand, RemoveExcludeTileCommand, ReorderExcludeTilesCommand,
    UpdateExcludeTileCommand,
};
use mv_ui_api::AssetService;

use super::rule_pattern_widget::draw_tile_ref_in_rect;
use super::state::LayerViewState;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::context_menu::{show_context_menu, MenuAnchor, MenuItem};
use crate::shared::ui::drag_list::{paint_placeholder, DragOutcome, DragTheme};
use crate::shared::ui::icon_button::{icon_button, IconButtonStyle};
use crate::shared::ui::reorder::Slot as DragSlot;
use crate::shared::ui::tile_picker::{TilePicker, TilePickerEvent, TilesetData};
use crate::shared::ui::workspace_metrics::WORKSPACE_PADDING;

/// Resolves the marker color for an [`ExcludeTileDef`].
pub(super) fn exclude_marker_color(item: &ExcludeTileDef, t: &Tokens) -> Color32 {
    match item.color {
        Some([r, g, b, _]) => Color32::from_rgb(r, g, b),
        None => t.accent,
    }
}

/// Counts how many auto rules in `def` reference `uid` in their `exclude_pattern`.
pub(super) fn count_exclude_usage(def: &LayerDef, uid: u32) -> usize {
    def.auto_rule_groups
        .iter()
        .flat_map(|g| &g.rules)
        .filter(|r| r.exclude_pattern.contains(&uid))
        .count()
}

/// Renders the bottom-left `EXCLUDE TILES` panel inside the `AUTO TILE` workspace.
pub(super) fn render_exclude_tiles_panel(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    interactive: bool,
) {
    let panel_w = ui.available_width().max(1.0);
    let pad = WORKSPACE_PADDING as i8;
    ui.set_min_width(panel_w);
    ui.set_max_width(panel_w);

    // Header: title + count (left) and "+ Add" button (flush right)
    Frame::new()
        .fill(t.panel)
        .inner_margin(Margin::symmetric(pad, 6))
        .show(ui, |ui| {
            let inner_w = ui.available_width().max(1.0);
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("EXCLUDE TILES")
                        .size(10.5)
                        .strong()
                        .color(t.ink_strong),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(format!("({})", def.exclude_tiles.len()))
                        .size(10.0)
                        .color(t.muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add_enabled(
                            interactive,
                            Button::new(RichText::new("+ Add").size(10.5).color(t.ink_strong))
                                .min_size(vec2(52.0, 22.0))
                                .fill(t.sunken)
                                .stroke(t.hairline())
                                .corner_radius(CornerRadius::same(3)),
                        )
                        .on_hover_text("Add a new Exclude Tile set")
                        .clicked()
                    {
                        let next_uid = def
                            .exclude_tiles
                            .iter()
                            .map(|e| e.uid)
                            .max()
                            .unwrap_or(0)
                            .saturating_add(1);
                        let item = ExcludeTileDef::new(next_uid, format!("Exclude {next_uid}"));
                        state.selected_exclude_uid = Some(next_uid);
                        app.execute_command(Box::new(AddExcludeTileCommand::new(def.id, item)));
                    }
                });
            });
        });

    ui.painter().hline(
        ui.max_rect().x_range(),
        ui.cursor().top(),
        Stroke::new(1.0, t.line),
    );

    if !interactive {
        Frame::new().inner_margin(Margin::same(pad)).show(ui, |ui| {
            ui.label(
                RichText::new("Exclude Tiles require an Auto-Layer or IntGrid with auto rules.")
                    .size(10.5)
                    .color(t.muted),
            );
        });
        return;
    }

    let mut scroll_style = egui::style::ScrollStyle::thin();
    scroll_style.floating_allocated_width = 0.0;
    ui.spacing_mut().scroll = scroll_style;

    let mut update_req: Option<ExcludeTileDef> = None;
    let mut remove_req: Option<u32> = None;
    let mut dup_req: Option<ExcludeTileDef> = None;
    let mut open_picker_uid: Option<u32> = None;
    let mut reorder_req: Option<(usize, usize)> = None;
    let mut panel_add_req = false;

    ScrollArea::vertical()
        .id_salt(("auto_exclude_tiles_scroll", def.id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let outer_w = ui.available_width().max(1.0);
            let avail_w = (outer_w - f32::from(pad) * 2.0).max(1.0);
            Frame::new()
                .inner_margin(Margin::same(pad))
                .show(ui, |ui| {
                    ui.set_min_width(avail_w);
                    ui.set_max_width(avail_w);
                    ui.spacing_mut().item_spacing.y = 5.0;

                    if def.exclude_tiles.is_empty() {
                        // Sense::click so the empty panel itself can receive a right-click.
                        let (rect, resp) =
                            ui.allocate_exact_size(vec2(avail_w, 56.0), Sense::click());
                        ui.painter().text(
                            rect.min + vec2(2.0, 2.0),
                            Align2::LEFT_TOP,
                            "No exclude tiles. Right-click here to paste, or click + Add.",
                            FontId::proportional(11.0),
                            t.muted,
                        );
                        match show_context_menu(
                            ui,
                            MenuAnchor::context_menu(&resp),
                            &[
                                MenuItem::action_enabled(
                                    interactive,
                                    "add",
                                    "Add Exclude Tile",
                                    Icon::Add,
                                ),
                                MenuItem::action_enabled(
                                    state.copied_exclude_tile.is_some(),
                                    "paste",
                                    "Paste Exclude Tile",
                                    Icon::Paste,
                                ),
                            ],
                        ) {
                            Some("add") => panel_add_req = true,
                            Some("paste") => {
                                if let Some(clip) = state.copied_exclude_tile.clone() {
                                    dup_req = Some(clip);
                                }
                            }
                            _ => {}
                        }
                        return;
                    }

                    let drag_theme = DragTheme::from_accent(t.accent);
                    let display_slots = state.exclude_drag.layout(def.exclude_tiles.len());
                    let mut slot_rects = Vec::with_capacity(def.exclude_tiles.len());

                    for slot in display_slots {
                        match slot {
                            DragSlot::Placeholder => {
                                let ph_h = state.exclude_drag.row_size().map_or(52.0, |s| s.y);
                                let (ph_rect, _) =
                                    ui.allocate_exact_size(vec2(avail_w, ph_h), Sense::hover());
                                paint_placeholder(ui.painter(), ph_rect, &drag_theme);
                                slot_rects.push(ph_rect);
                            }
                            DragSlot::Item(idx) => {
                                let Some(item) = def.exclude_tiles.get(idx) else {
                                    continue;
                                };
                                let is_selected = state.selected_exclude_uid == Some(item.uid);
                                let marker_col = exclude_marker_color(item, t);
                                let usage = count_exclude_usage(def, item.uid);

                                // Margin::symmetric(8, 6) = 16px horizontal (stroke is inside)
                                let card_pad_x = 8i8;
                                let card_inner_w = (avail_w - f32::from(card_pad_x) * 2.0).max(1.0);
                                let border = if is_selected {
                                    Stroke::new(1.5, t.accent)
                                } else {
                                    Stroke::new(1.5, t.line)
                                };
                                let fill = if is_selected {
                                    theme::tint(t.accent, 0.14)
                                } else {
                                    t.sunken
                                };

                                let mut draft = item.clone();
                                let mut item_dirty = false;
                                let mut drag_resp_opt = None;

                                let frame_resp = Frame::new()
                                    .fill(fill)
                                    .stroke(border)
                                    .corner_radius(CornerRadius::same(4))
                                    .outer_margin(Margin::ZERO)
                                    .inner_margin(Margin::symmetric(card_pad_x, 6))
                                    .show(ui, |ui| {
                                        ui.set_min_width(card_inner_w);
                                        ui.set_max_width(card_inner_w);
                                        ui.spacing_mut().item_spacing.y = 4.0;

                                        // Row 1: Drag handle + color swatch (⊘) + name + delete
                                        let r1_gap = 4.0;
                                        let r1 = split_row_widths(
                                            card_inner_w,
                                            r1_gap,
                                            &[
                                                RowSlot::Fixed(12.0),
                                                RowSlot::Fixed(22.0),
                                                RowSlot::Flex(1.0),
                                                RowSlot::Fixed(20.0),
                                            ],
                                        );
                                        ui.allocate_ui_with_layout(
                                            vec2(card_inner_w, 24.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.spacing_mut().item_spacing.x = r1_gap;

                                                let dr = ui
                                                    .allocate_ui_with_layout(
                                                        vec2(r1[0], 24.0),
                                                        egui::Layout::centered_and_justified(
                                                            egui::Direction::LeftToRight,
                                                        ),
                                                        |ui| {
                                                            ui.add(
                                                                egui::Label::new(Icon::Drag.rich(
                                                                    ui.ctx(),
                                                                    12.0,
                                                                    t.muted,
                                                                ))
                                                                .sense(Sense::drag()),
                                                            )
                                                            .on_hover_cursor(CursorIcon::Grab)
                                                            .on_hover_text("Drag to reorder")
                                                        },
                                                    )
                                                    .inner;
                                                drag_resp_opt = Some(dr);

                                                // Color swatch with ⊘
                                                let mut c32 = marker_col;
                                                let (sw_rect, _) = ui.allocate_exact_size(
                                                    vec2(r1[1], 20.0),
                                                    Sense::hover(),
                                                );
                                                ui.painter().rect_filled(
                                                    sw_rect,
                                                    CornerRadius::same(3),
                                                    t.bg,
                                                );
                                                ui.painter().rect_stroke(
                                                    sw_rect,
                                                    CornerRadius::same(3),
                                                    Stroke::new(1.0, c32),
                                                    StrokeKind::Inside,
                                                );
                                                let sw_resp = ui.put(
                                                    sw_rect.shrink(1.0),
                                                    egui::Button::new(Icon::Prohibit.rich(
                                                        ui.ctx(),
                                                        12.0,
                                                        c32,
                                                    ))
                                                    .fill(Color32::TRANSPARENT)
                                                    .stroke(Stroke::NONE),
                                                );
                                                sw_resp.context_menu(|ui| {
                                                    if ui.color_edit_button_srgba(&mut c32).changed()
                                                    {
                                                        draft.color =
                                                            Some([c32.r(), c32.g(), c32.b(), 255]);
                                                        item_dirty = true;
                                                    }
                                                });
                                                sw_resp.on_hover_text(
                                                    "Exclude marker (right-click to change color)",
                                                );

                                                let name_w = r1[2].max(1.0);
                                                if state.renaming_exclude_uid == Some(item.uid) {
                                                    let edit_resp = ui
                                                        .allocate_ui(vec2(name_w, 24.0), |ui| {
                                                            ui.add(
                                                                egui::TextEdit::singleline(
                                                                    &mut state.exclude_rename_buf,
                                                                )
                                                                .desired_width(name_w)
                                                                .clip_text(true)
                                                                .hint_text("Exclude name"),
                                                            )
                                                        })
                                                        .inner;
                                                    if !edit_resp.has_focus() {
                                                        edit_resp.request_focus();
                                                    }
                                                    let enter =
                                                        ui.input(|i| i.key_pressed(egui::Key::Enter));
                                                    let esc =
                                                        ui.input(|i| i.key_pressed(egui::Key::Escape));
                                                    let clicked_outside = ui.input(|i| {
                                                        i.pointer.any_pressed()
                                                            && i.pointer.interact_pos().is_some_and(
                                                                |pos| !edit_resp.rect.contains(pos),
                                                            )
                                                    });
                                                    if esc {
                                                        state.renaming_exclude_uid = None;
                                                    } else if enter
                                                        || edit_resp.lost_focus()
                                                        || clicked_outside
                                                    {
                                                        let trimmed =
                                                            state.exclude_rename_buf.trim();
                                                        if !trimmed.is_empty()
                                                            && trimmed != item.name
                                                        {
                                                            draft.name = trimmed.to_string();
                                                            item_dirty = true;
                                                        }
                                                        state.renaming_exclude_uid = None;
                                                    }
                                                } else {
                                                    let name_resp = ui
                                                        .allocate_ui(vec2(name_w, 24.0), |ui| {
                                                            ui.with_layout(
                                                                egui::Layout::left_to_right(
                                                                    egui::Align::Center,
                                                                ),
                                                                |ui| {
                                                                    ui.add(
                                                                        egui::Label::new(
                                                                            RichText::new(&item.name)
                                                                                .size(12.0)
                                                                                .color(t.ink_strong),
                                                                        )
                                                                        .truncate()
                                                                        .sense(Sense::click()),
                                                                    )
                                                                },
                                                            )
                                                            .inner
                                                        })
                                                        .inner;
                                                    if name_resp.double_clicked() {
                                                        state.selected_exclude_uid =
                                                            Some(item.uid);
                                                        state.renaming_exclude_uid =
                                                            Some(item.uid);
                                                        state.exclude_rename_buf =
                                                            item.name.clone();
                                                        ui.ctx().request_repaint();
                                                    } else if name_resp.clicked() {
                                                        state.selected_exclude_uid =
                                                            Some(item.uid);
                                                    }
                                                }

                                                let del_tip = if usage > 0 {
                                                    format!("Delete (used by {usage} rule(s); clears references)")
                                                } else {
                                                    "Delete exclude tile".to_string()
                                                };
                                                if ui
                                                    .allocate_ui_with_layout(
                                                        vec2(r1[3], 24.0),
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            icon_button(
                                                                ui,
                                                                Icon::Delete,
                                                                16.0,
                                                                IconButtonStyle::ghost_danger(),
                                                            )
                                                            .on_hover_text(del_tip)
                                                            .clicked()
                                                        },
                                                    )
                                                    .inner
                                                {
                                                    remove_req = Some(item.uid);
                                                }
                                            },
                                        );

                                        // Row 2: Thumbnail strip + "+ Tile" button
                                        ui.horizontal_wrapped(|ui| {
                                            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                                            let max_shown = 5usize;
                                            let mut rm_tile_idx: Option<usize> = None;
                                            for (ti, tref) in
                                                draft.tiles.iter().take(max_shown).enumerate()
                                            {
                                                let (tr, tre_resp) = ui.allocate_exact_size(
                                                    vec2(20.0, 20.0),
                                                    Sense::click(),
                                                );
                                                ui.painter().rect_filled(
                                                    tr,
                                                    CornerRadius::same(2),
                                                    t.bg,
                                                );
                                                draw_tile_ref_in_rect(
                                                    app,
                                                    ui.ctx(),
                                                    ui.painter(),
                                                    tr,
                                                    Some(*tref),
                                                    t.sunken,
                                                );
                                                ui.painter().rect_stroke(
                                                    tr,
                                                    CornerRadius::same(2),
                                                    t.hairline(),
                                                    StrokeKind::Inside,
                                                );
                                                if tre_resp
                                                    .on_hover_text(format!(
                                                        "Tile #{} (right-click to remove)",
                                                        tref.tile_id
                                                    ))
                                                    .secondary_clicked()
                                                {
                                                    rm_tile_idx = Some(ti);
                                                }
                                            }
                                            if draft.tiles.len() > max_shown {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "+{}",
                                                        draft.tiles.len() - max_shown
                                                    ))
                                                    .size(10.0)
                                                    .color(t.muted),
                                                );
                                            }
                                            if ui
                                                .add(
                                                    Button::new(
                                                        RichText::new("+ Tile")
                                                            .size(10.0)
                                                            .color(t.ink),
                                                    )
                                                    .min_size(vec2(40.0, 20.0))
                                                    .fill(t.panel)
                                                    .stroke(t.hairline())
                                                    .corner_radius(CornerRadius::same(2)),
                                                )
                                                .on_hover_text("Add tile(s) to this exclude set")
                                                .clicked()
                                            {
                                                open_picker_uid = Some(item.uid);
                                            }
                                            if let Some(ti) = rm_tile_idx {
                                                draft.tiles.remove(ti);
                                                item_dirty = true;
                                            }
                                        });
                                    });

                                // Right-click anywhere on the card opens the context menu without
                                // stealing left-clicks from child widgets (`+ Tile`, `TextEdit`, delete).
                                let has_clip = state.copied_exclude_tile.is_some();
                                let menu_id = egui::Id::new(("exclude_tile_ctx", def.id, item.uid));
                                if frame_resp.response.hovered()
                                    && ui.input(|i| i.pointer.secondary_clicked())
                                {
                                    egui::Popup::open_id(ui.ctx(), menu_id);
                                }
                                if frame_resp.response.hovered()
                                    && ui.input(|i| i.pointer.primary_clicked())
                                {
                                    state.selected_exclude_uid = Some(item.uid);
                                }
                                if let Some(dr) = drag_resp_opt {
                                    if dr.drag_started_by(egui::PointerButton::Primary) {
                                        state.exclude_drag.begin(
                                            ui.ctx(),
                                            idx,
                                            frame_resp.response.rect,
                                        );
                                    }
                                }

                                let picked = show_context_menu(
                                    ui,
                                    MenuAnchor::context_menu_with_id(&frame_resp.response, menu_id),
                                    &[
                                        MenuItem::action("copy", "Copy", Icon::Copy),
                                        MenuItem::action("cut", "Cut", Icon::Clear),
                                        MenuItem::action_enabled(
                                            has_clip,
                                            "paste",
                                            "Paste",
                                            Icon::Paste,
                                        ),
                                        MenuItem::action("dup", "Duplicate", Icon::Duplicate),
                                        MenuItem::action("rename", "Rename", Icon::Pencil),
                                        MenuItem::separator(),
                                        MenuItem::action_enabled(
                                            !item.tiles.is_empty(),
                                            "clear",
                                            "Clear Tiles",
                                            Icon::Refresh,
                                        ),
                                        MenuItem::action("del", "Delete", Icon::Delete),
                                    ],
                                );
                                match picked {
                                    Some("copy") => {
                                        state.copied_exclude_tile = Some(item.clone());
                                    }
                                    Some("cut") => {
                                        state.copied_exclude_tile = Some(item.clone());
                                        remove_req = Some(item.uid);
                                    }
                                    Some("paste") => {
                                        if let Some(clip) = state.copied_exclude_tile.clone() {
                                            dup_req = Some(clip);
                                        }
                                    }
                                    Some("dup") => dup_req = Some(item.clone()),
                                    Some("rename") => {
                                        state.selected_exclude_uid = Some(item.uid);
                                        state.renaming_exclude_uid = Some(item.uid);
                                        state.exclude_rename_buf = item.name.clone();
                                        ui.ctx().request_repaint();
                                    }
                                    Some("clear") => {
                                        draft.tiles.clear();
                                        item_dirty = true;
                                    }
                                    Some("del") => remove_req = Some(item.uid),
                                    _ => {}
                                }

                                if item_dirty {
                                    update_req = Some(draft);
                                }
                                slot_rects.push(frame_resp.response.rect);
                            }
                        }
                    }

                    state.exclude_drag.update(ui, &slot_rects, &drag_theme);
                    if let DragOutcome::Dropped { from, to } = state.exclude_drag.finish(ui) {
                        reorder_req = Some((from, to));
                    }

                    // Empty strip below the list: right-click target for Add/Paste
                    // even when no item exists to open a menu from.
                    let (_strip_rect, strip_resp) =
                        ui.allocate_exact_size(vec2(avail_w, 36.0), Sense::click());
                    match show_context_menu(
                        ui,
                        MenuAnchor::context_menu(&strip_resp),
                        &[
                            MenuItem::action("add", "Add Exclude Tile", Icon::Add),
                            MenuItem::action_enabled(
                                state.copied_exclude_tile.is_some(),
                                "paste",
                                "Paste Exclude Tile",
                                Icon::Paste,
                            ),
                        ],
                    ) {
                        Some("add") => panel_add_req = true,
                        Some("paste") => {
                            if let Some(clip) = state.copied_exclude_tile.clone() {
                                dup_req = Some(clip);
                            }
                        }
                        _ => {}
                    }
                });
        });

    if panel_add_req {
        let next_uid = def
            .exclude_tiles
            .iter()
            .map(|e| e.uid)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let item = ExcludeTileDef::new(next_uid, format!("Exclude {next_uid}"));
        state.selected_exclude_uid = Some(next_uid);
        app.execute_command(Box::new(AddExcludeTileCommand::new(def.id, item)));
    }
    if let Some((from, to)) = reorder_req {
        app.execute_command(Box::new(ReorderExcludeTilesCommand::new(def.id, from, to)));
    }
    if let Some(uid) = open_picker_uid {
        let bound_ts = def.effective_tileset_ids();
        let ts_id = state
            .active_auto_tileset_id
            .or_else(|| bound_ts.first().copied())
            .or_else(|| app.project.defs.atlas_tilesets().next().map(|t| t.id));
        if let Some(ts_id) = ts_id {
            let mut picker = TilePicker::new();
            picker.set_project_root(app.project_path.as_deref().and_then(|p| p.parent()));
            picker.available_tilesets = bound_ts
                .iter()
                .filter_map(|id| {
                    app.project
                        .defs
                        .tileset(*id)
                        .map(|ts| (ts.id, ts.name.clone()))
                })
                .collect();
            picker.project_tilesets = app
                .project
                .defs
                .tilesets
                .iter()
                .map(|ts| (ts.id, ts.name.clone()))
                .collect();
            picker.open(Some(format!("exclude:{uid}")), Some(ts_id), None);
            state.exclude_tile_picker = Some((def.id, uid, picker));
            // Wait until next frame before calling `picker.show(...)` so the click
            // on "+ Tile" (outside the centered modal rect) is not treated as a
            // backdrop click that immediately closes the picker.
            ui.ctx().request_repaint();
        }
    }
    if let Some(upd) = update_req {
        app.execute_command(Box::new(UpdateExcludeTileCommand::new(def.id, upd)));
    }
    if let Some(src) = dup_req {
        let next_uid = def
            .exclude_tiles
            .iter()
            .map(|e| e.uid)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let mut copy = src;
        copy.uid = next_uid;
        copy.name = format!("{} Copy", copy.name);
        state.selected_exclude_uid = Some(next_uid);
        app.execute_command(Box::new(AddExcludeTileCommand::new(def.id, copy)));
    }
    if let Some(uid) = remove_req {
        if state.renaming_exclude_uid == Some(uid) {
            state.renaming_exclude_uid = None;
        }
        if state.selected_exclude_uid == Some(uid) {
            state.selected_exclude_uid = None;
        }
        if state.active_exclude_uid == Some(uid) {
            state.active_exclude_uid = None;
        }
        app.execute_command(Box::new(RemoveExcludeTileCommand::new(def.id, uid)));
    }

    // Drive the open shared TilePicker modal for adding tiles to an ExcludeTileDef
    // Skip on the frame it was just opened (see comment above).
    if open_picker_uid.is_none() {
        if let Some((pick_layer_id, pick_uid, mut picker)) = state.exclude_tile_picker.take() {
            if pick_layer_id == def.id && picker.is_open {
                let ts_opt = picker
                    .tileset_id
                    .and_then(|ts_id| app.project.defs.tileset(ts_id).cloned().map(|d| (ts_id, d)));
                if let Some((ts_id, ts_def)) = ts_opt {
                    let ts_data = TilesetData::from(&ts_def);
                    let cols = app
                        .assets
                        .load_texture(ui.ctx(), &ts_def.path)
                        .ok()
                        .map(|tex| {
                            let tw = ts_def.tile_size.x.max(1);
                            let eff_w = (tex.size()[0] as u32)
                                .saturating_sub(ts_def.padding.saturating_mul(2));
                            ((eff_w + ts_def.spacing) / (tw + ts_def.spacing)).max(1)
                        })
                        .unwrap_or(1);
                    let cur = picker.selected_tile_rect;
                    picker.allow_right_click_unselect = true;
                    picker.selected_tile_ids = def
                        .exclude_tiles
                        .iter()
                        .find(|e| e.uid == pick_uid)
                        .map(|e| {
                            e.tiles
                                .iter()
                                .filter(|tr| tr.tileset_id == ts_id)
                                .map(|tr| tr.tile_id)
                                .collect()
                        })
                        .unwrap_or_default();
                    match picker.show(ui.ctx(), &ts_data, cur) {
                        TilePickerEvent::Selected(rect) => {
                            if let Some(existing) =
                                def.exclude_tiles.iter().find(|e| e.uid == pick_uid)
                            {
                                let mut upd = existing.clone();
                                for dy in 0..rect.h.max(1) {
                                    for dx in 0..rect.w.max(1) {
                                        let tid = (rect.row + dy) * cols + (rect.col + dx);
                                        let tref = TileRef::new(ts_id, tid);
                                        if !upd.tiles.iter().any(|t| {
                                            t.tileset_id == tref.tileset_id
                                                && t.tile_id == tref.tile_id
                                        }) {
                                            upd.tiles.push(tref);
                                        }
                                    }
                                }
                                app.execute_command(Box::new(UpdateExcludeTileCommand::new(
                                    def.id, upd,
                                )));
                            }
                            picker.close();
                        }
                        TilePickerEvent::SecondaryClicked(rect) => {
                            if let Some(existing) =
                                def.exclude_tiles.iter().find(|e| e.uid == pick_uid)
                            {
                                let tid = rect.row * cols + rect.col;
                                let mut upd = existing.clone();
                                let before = upd.tiles.len();
                                upd.tiles
                                    .retain(|tr| !(tr.tileset_id == ts_id && tr.tile_id == tid));
                                if upd.tiles.len() != before {
                                    picker.selected_tile_ids.remove(&tid);
                                    app.execute_command(Box::new(UpdateExcludeTileCommand::new(
                                        def.id, upd,
                                    )));
                                }
                            }
                            state.exclude_tile_picker = Some((pick_layer_id, pick_uid, picker));
                        }
                        TilePickerEvent::Closed => {
                            picker.close();
                        }
                        TilePickerEvent::None => {
                            state.exclude_tile_picker = Some((pick_layer_id, pick_uid, picker));
                        }
                    }
                }
            }
        }
    }
}
