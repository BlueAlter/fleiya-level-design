//! Bottom-left `EXCLUDE TILES` panel for the `AUTO TILE` workspace.
//!
//! Displays a flat, reorderable list of [`ExcludeTileDef`] entries for the
//! active layer. Each entry blocks matching tiles emitted by **earlier** rules.

use egui::{
    pos2, vec2, Button, Color32, CornerRadius, CursorIcon, Frame, Key, Margin, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, Ui,
};
use mv_canvas::icons::{paint_icon, Icon};
use mv_canvas::theme::{self, Tokens};
use mv_core::auto_rules::ExcludeTileDef;
use mv_core::defs::LayerDef;
use mv_core::layer::TileRef;
use mv_feature_layers::{
    AddExcludeTileCommand, RemoveExcludeTileCommand, ReorderExcludeTilesCommand,
    UpdateExcludeTileCommand,
};
use mv_ui_api::AssetService;

use super::auto_tile_context_menu::{
    request_pointer_menu, secondary_click_pos, AutoTileContextTarget,
};
use super::rule_pattern_widget::draw_tile_ref_in_rect;
use super::state::LayerViewState;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::context_menu::MenuItem;
use crate::shared::ui::drag_list::{paint_placeholder, DragOutcome, DragTheme};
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

/// Pointer context-menu actions for the `EXCLUDE TILES` panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ExcludeMenuAction {
    Add,
    Copy,
    Cut,
    Paste,
    Rename,
    Duplicate,
    Clear,
    Delete,
}

fn next_exclude_uid(def: &LayerDef) -> u32 {
    def.exclude_tiles
        .iter()
        .map(|e| e.uid)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
}

fn add_new_exclude(app: &mut ShellApp, state: &mut LayerViewState, def: &LayerDef) {
    let uid = next_exclude_uid(def);
    let item = ExcludeTileDef::new(uid, format!("Exclude {uid}"));
    state.selected_exclude_uid = Some(uid);
    state.renaming_exclude_uid = None;
    state.exclude_rename_buf.clear();
    app.execute_command(Box::new(AddExcludeTileCommand::new(def.id, item)));
}

fn duplicate_exclude(
    app: &mut ShellApp,
    state: &mut LayerViewState,
    def: &LayerDef,
    source: ExcludeTileDef,
) {
    let uid = next_exclude_uid(def);
    let mut copy = source;
    copy.uid = uid;
    copy.name = format!("{} Copy", copy.name);
    state.selected_exclude_uid = Some(uid);
    state.renaming_exclude_uid = None;
    state.exclude_rename_buf.clear();
    app.execute_command(Box::new(AddExcludeTileCommand::new(def.id, copy)));
}

fn remove_exclude(app: &mut ShellApp, state: &mut LayerViewState, def: &LayerDef, uid: u32) {
    if state.selected_exclude_uid == Some(uid) {
        state.selected_exclude_uid = None;
    }
    if state.active_exclude_uid == Some(uid) {
        state.active_exclude_uid = None;
    }
    if state.renaming_exclude_uid == Some(uid) {
        state.renaming_exclude_uid = None;
        state.exclude_rename_buf.clear();
    }
    app.execute_command(Box::new(RemoveExcludeTileCommand::new(def.id, uid)));
}

pub(super) fn context_menu_items(
    state: &LayerViewState,
    _def: &LayerDef,
    target: AutoTileContextTarget,
    item: Option<&ExcludeTileDef>,
) -> Vec<MenuItem<ExcludeMenuAction>> {
    let has_clip = state.copied_exclude_tile.is_some();
    match target {
        AutoTileContextTarget::ExcludePanel => vec![
            MenuItem::action(ExcludeMenuAction::Add, "Add Exclude Tile", Icon::Add),
            MenuItem::separator(),
            MenuItem::action_enabled(
                has_clip,
                ExcludeMenuAction::Paste,
                "Paste Exclude Tile",
                Icon::Paste,
            ),
        ],
        AutoTileContextTarget::ExcludeItem(_) => {
            let has_tiles = item.is_some_and(|it| !it.tiles.is_empty());
            vec![
                MenuItem::action(ExcludeMenuAction::Copy, "Copy", Icon::Copy),
                MenuItem::action(ExcludeMenuAction::Cut, "Cut", Icon::Clear),
                MenuItem::action_enabled(has_clip, ExcludeMenuAction::Paste, "Paste", Icon::Paste),
                MenuItem::action(ExcludeMenuAction::Duplicate, "Duplicate", Icon::Duplicate),
                MenuItem::action(ExcludeMenuAction::Rename, "Rename", Icon::Pencil),
                MenuItem::separator(),
                MenuItem::action_enabled(
                    has_tiles,
                    ExcludeMenuAction::Clear,
                    "Clear Tiles",
                    Icon::Refresh,
                ),
                MenuItem::separator(),
                MenuItem::action(ExcludeMenuAction::Delete, "Delete", Icon::Delete),
            ]
        }
        _ => Vec::new(),
    }
}

pub(super) fn execute_context_menu_action(
    app: &mut ShellApp,
    state: &mut LayerViewState,
    def: &LayerDef,
    _target: AutoTileContextTarget,
    item: Option<ExcludeTileDef>,
    action: ExcludeMenuAction,
) {
    match action {
        ExcludeMenuAction::Add => add_new_exclude(app, state, def),
        ExcludeMenuAction::Copy => {
            if let Some(item) = item {
                state.copied_exclude_tile = Some(item);
            }
        }
        ExcludeMenuAction::Cut => {
            if let Some(item) = item {
                state.copied_exclude_tile = Some(item.clone());
                remove_exclude(app, state, def, item.uid);
            }
        }
        ExcludeMenuAction::Paste => {
            if let Some(clip) = state.copied_exclude_tile.clone() {
                duplicate_exclude(app, state, def, clip);
            }
        }
        ExcludeMenuAction::Rename => {
            if let Some(item) = item {
                state.selected_exclude_uid = Some(item.uid);
                state.renaming_exclude_uid = Some(item.uid);
                state.exclude_rename_buf = item.name;
            }
        }
        ExcludeMenuAction::Duplicate => {
            if let Some(item) = item {
                duplicate_exclude(app, state, def, item);
            }
        }
        ExcludeMenuAction::Clear => {
            if let Some(mut item) = item {
                if !item.tiles.is_empty() {
                    item.tiles.clear();
                    app.execute_command(Box::new(UpdateExcludeTileCommand::new(def.id, item)));
                }
            }
        }
        ExcludeMenuAction::Delete => {
            if let Some(item) = item {
                remove_exclude(app, state, def, item.uid);
            }
        }
    }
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
    let panel_rect = ui.max_rect();
    let panel_w = ui.available_width().max(1.0);
    let pad = WORKSPACE_PADDING as i8;
    ui.set_min_width(panel_w);
    ui.set_max_width(panel_w);

    // Header: title + count (left) and "+ Add" button (flush right)
    Frame::new()
        .fill(t.panel)
        .inner_margin(Margin::same(pad))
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
                        state.renaming_exclude_uid = None;
                        state.exclude_rename_buf.clear();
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
    let mut open_picker_uid: Option<u32> = None;
    let mut reorder_req: Option<(usize, usize)> = None;
    let mut item_rects: Vec<(Rect, u32)> = Vec::new();
    let mut native_menu_rects: Vec<Rect> = Vec::new();

    ScrollArea::vertical()
        .id_salt(("auto_exclude_tiles_scroll", def.id))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let outer_w = ui.available_width().max(1.0);
            let avail_w = (outer_w - f32::from(pad) * 2.0).max(1.0);
            Frame::new().inner_margin(Margin::same(pad)).show(ui, |ui| {
                ui.set_min_width(avail_w);
                ui.set_max_width(avail_w);
                ui.spacing_mut().item_spacing.y = 5.0;

                if def.exclude_tiles.is_empty() {
                    ui.label(
                        RichText::new(
                            "No exclude tiles. Right-click here to paste, or click + Add.",
                        )
                        .size(11.0)
                        .color(t.muted),
                    );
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

                            // Uniform 8px card padding (stroke is painted inside the frame).
                            let card_pad = 8i8;
                            let card_inner_w = (avail_w - f32::from(card_pad) * 2.0).max(1.0);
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

                            let is_renaming = state.renaming_exclude_uid == Some(item.uid);
                            let mut edit_resp_opt: Option<egui::Response> = None;
                            let frame_resp = Frame::new()
                                .fill(fill)
                                .stroke(border)
                                .corner_radius(CornerRadius::same(4))
                                .outer_margin(Margin::ZERO)
                                .inner_margin(Margin::same(card_pad))
                                .show(ui, |ui| {
                                    ui.set_min_width(card_inner_w);
                                    ui.set_max_width(card_inner_w);
                                    ui.spacing_mut().item_spacing.y = 4.0;

                                    // Row 1: Drag handle + color swatch (⊘) + name + actions menu.
                                    // The menu button lives in its own right-to-left trailing
                                    // strip (like the group header) so it never scales with the
                                    // name/input field and always stays pinned at the far right.
                                    let row_h = 22.0;
                                    let r1_gap = 4.0;
                                    let action_reserve: f32 = 34.0;
                                    ui.allocate_ui_with_layout(
                                        vec2(card_inner_w, row_h),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = r1_gap;

                                            // Drag handle: same 22px height as the other row controls.
                                            let (drag_rect, drag_resp) = ui.allocate_exact_size(
                                                vec2(12.0, row_h),
                                                Sense::drag(),
                                            );
                                            let drag_color =
                                                if drag_resp.hovered() || drag_resp.dragged() {
                                                    t.ink_strong
                                                } else {
                                                    t.muted
                                                };
                                            paint_icon(
                                                ui.painter(),
                                                drag_rect.center(),
                                                Icon::Drag,
                                                12.0,
                                                drag_color,
                                            );
                                            let drag_resp = drag_resp
                                                .on_hover_cursor(CursorIcon::Grab)
                                                .on_hover_text("Drag to reorder");
                                            drag_resp_opt = Some(drag_resp);

                                            // Color swatch with ⊘ (22x22, matching row height)
                                            let mut c32 = marker_col;
                                            let (sw_rect, sw_resp) = ui.allocate_exact_size(
                                                vec2(22.0, row_h),
                                                Sense::click(),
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
                                            paint_icon(
                                                ui.painter(),
                                                sw_rect.center(),
                                                Icon::Prohibit,
                                                12.0,
                                                c32,
                                            );
                                            native_menu_rects.push(sw_rect);
                                            sw_resp.context_menu(|ui| {
                                                if ui.color_edit_button_srgba(&mut c32).changed() {
                                                    draft.color =
                                                        Some([c32.r(), c32.g(), c32.b(), 255]);
                                                    item_dirty = true;
                                                }
                                            });
                                            sw_resp.on_hover_text(
                                                "Exclude marker (right-click to change color)",
                                            );

                                            let name_w = (ui.available_width() - action_reserve)
                                                .max(32.0);
                                            let edit_resp = ui
                                                .allocate_ui_with_layout(
                                                    vec2(name_w, row_h),
                                                    egui::Layout::left_to_right(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        if is_renaming {
                                                            let resp = ui.add_sized(
                                                                [name_w, row_h],
                                                                egui::TextEdit::singleline(
                                                                    &mut state.exclude_rename_buf,
                                                                )
                                                                .desired_width(name_w)
                                                                .margin(Margin::symmetric(4, 2))
                                                                .clip_text(true)
                                                                .hint_text("Exclude name"),
                                                            );
                                                            if !resp.has_focus() {
                                                                resp.request_focus();
                                                            }
                                                            Some(resp)
                                                        } else {
                                                            let display_name =
                                                                if draft.name.trim().is_empty() {
                                                                    "Exclude name"
                                                                } else {
                                                                    draft.name.as_str()
                                                                };
                                                            let label = ui.add(
                                                                egui::Label::new(
                                                                    RichText::new(display_name)
                                                                        .size(11.5)
                                                                        .color(t.ink_strong),
                                                                )
                                                                .truncate()
                                                                .sense(Sense::click()),
                                                            );
                                                            if label.double_clicked() {
                                                                state.selected_exclude_uid =
                                                                    Some(item.uid);
                                                                state.renaming_exclude_uid =
                                                                    Some(item.uid);
                                                                state.exclude_rename_buf =
                                                                    draft.name.clone();
                                                            } else if label.clicked() {
                                                                state.selected_exclude_uid =
                                                                    Some(item.uid);
                                                            }
                                                            None
                                                        }
                                                    },
                                                )
                                                .inner;
                                            edit_resp_opt = edit_resp;

                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.spacing_mut().item_spacing.x = 2.0;
                                                    let action_resp = ui.add(
                                                        Button::new(
                                                            Icon::DotsThreeVertical.rich(
                                                                ui.ctx(),
                                                                13.0,
                                                                t.ink_strong,
                                                            ),
                                                        )
                                                        .frame(false)
                                                        .small()
                                                        .min_size(vec2(row_h, row_h)),
                                                    );
                                                    let action_tip = if usage > 0 {
                                                        format!(
                                                            "More actions (used by {usage} rule(s))"
                                                        )
                                                    } else {
                                                        "More actions (Rename, Duplicate, Delete...)"
                                                            .to_string()
                                                    };
                                                    let action_resp =
                                                        action_resp.on_hover_text(action_tip);
                                                    if action_resp.clicked() {
                                                        state.selected_exclude_uid =
                                                            Some(item.uid);
                                                        request_pointer_menu(
                                                            ui.ctx(),
                                                            def.id,
                                                            AutoTileContextTarget::ExcludeItem(
                                                                item.uid,
                                                            ),
                                                            pos2(
                                                                (action_resp.rect.right() - 180.0)
                                                                    .max(4.0),
                                                                action_resp.rect.bottom() + 2.0,
                                                            ),
                                                        );
                                                    }
                                                },
                                            );
                                        },
                                    );

                                    if let Some(edit_resp) = edit_resp_opt {
                                        let enter = ui.input(|i| i.key_pressed(Key::Enter));
                                        let escape = ui.input(|i| i.key_pressed(Key::Escape));
                                        let clicked_outside = ui.input(|i| {
                                            i.pointer.any_pressed()
                                                && i.pointer.interact_pos().is_some_and(|pos| {
                                                    !edit_resp.rect.contains(pos)
                                                })
                                        });
                                        if escape {
                                            state.renaming_exclude_uid = None;
                                            state.exclude_rename_buf.clear();
                                        } else if enter || edit_resp.lost_focus() || clicked_outside
                                        {
                                            let trimmed =
                                                state.exclude_rename_buf.trim().to_string();
                                            if !trimmed.is_empty() && trimmed != draft.name {
                                                draft.name = trimmed;
                                                item_dirty = true;
                                            }
                                            state.renaming_exclude_uid = None;
                                            state.exclude_rename_buf.clear();
                                        }
                                        native_menu_rects.push(edit_resp.rect);
                                    }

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
                                            native_menu_rects.push(tr);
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
                                                    RichText::new("+ Tile").size(10.0).color(t.ink),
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

                            let card_rect = frame_resp.response.rect;
                            if ui.input(|i| i.pointer.primary_clicked())
                                && ui.rect_contains_pointer(card_rect)
                            {
                                state.selected_exclude_uid = Some(item.uid);
                            }
                            if let Some(dr) = drag_resp_opt {
                                if dr.drag_started_by(egui::PointerButton::Primary) {
                                    state.exclude_drag.begin(ui.ctx(), idx, card_rect);
                                }
                            }

                            if item_dirty {
                                update_req = Some(draft);
                            }
                            slot_rects.push(card_rect);
                            item_rects.push((card_rect, item.uid));
                        }
                    }
                }

                state.exclude_drag.update(ui, &slot_rects, &drag_theme);
                if let DragOutcome::Dropped { from, to } = state.exclude_drag.finish(ui) {
                    reorder_req = Some((from, to));
                }
            });
        });

    if let Some(pos) = secondary_click_pos(ui) {
        if panel_rect.contains(pos) {
            let over_native_menu = native_menu_rects.iter().any(|rect| rect.contains(pos));
            if !over_native_menu {
                let target = item_rects
                    .iter()
                    .rev()
                    .find(|(rect, _)| rect.contains(pos))
                    .map(|(_, uid)| AutoTileContextTarget::ExcludeItem(*uid))
                    .unwrap_or(AutoTileContextTarget::ExcludePanel);
                request_pointer_menu(ui.ctx(), def.id, target, pos);
            }
        }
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
            picker.close_on_backdrop_click = false;
            picker.close_on_pick = false;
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
                    picker.close_on_backdrop_click = false;
                    picker.close_on_pick = false;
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
                            // Exclude picker closes only with Esc; keep it open for more picks.
                            state.exclude_tile_picker = Some((pick_layer_id, pick_uid, picker));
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
