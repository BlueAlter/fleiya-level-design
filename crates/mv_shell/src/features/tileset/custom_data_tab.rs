//! Custom Data right panel for the Tileset workspace.
//!
//! Uses the shared resizable [`SidePanelShell`] with optional header and footer,
//! [`DragListState`] + [`paint_placeholder`] for variable-height card reordering,
//! and [`super::custom_data_item`] for Tileset-specific Value / Array editing.

use egui::{vec2, CornerRadius, Pos2, RichText, ScrollArea, Sense, Ui};
use mv_canvas::theme::Tokens;
use mv_core::defs::TilesetDef;
use mv_core::fields::FieldType;
use mv_core::id::EnumDefId;
use mv_core::project::Project;
use mv_core::Command;
use mv_feature_tileset::SetTileCustomDataCommand;
use mv_ui_api::AssetService;

use super::custom_data_item::{
    icon_for_type, join_array_values, render_custom_data_card, split_array_values,
    TileCustomDataEntry,
};
use super::entry_menu::entries_context_menu;
use super::state::TilesetViewState;
use crate::shared::ui::drag_list::{paint_placeholder, DragOutcome, DragTheme};
use crate::shared::ui::reorder::{reorder_item, Slot as DragSlot};
use crate::shared::ui::split_panel::{PanelSide, SidePanelShell};

fn type_tag(ft: &FieldType) -> String {
    match ft {
        FieldType::Int => "int".to_string(),
        FieldType::Float => "float".to_string(),
        FieldType::Bool => "bool".to_string(),
        FieldType::String => "str".to_string(),
        FieldType::Multilines => "txt".to_string(),
        FieldType::Color => "color".to_string(),
        FieldType::Enum(id) => format!("enum:{}", id.0),
        FieldType::Point => "point".to_string(),
        FieldType::EntityRef => "entity".to_string(),
        FieldType::FilePath => "file".to_string(),
        FieldType::Tile => "tile".to_string(),
        FieldType::Array(inner) => format!("arr:{}", type_tag(inner)),
    }
}

fn parse_type_tag(tag: &str) -> FieldType {
    if let Some(rest) = tag.strip_prefix("arr:") {
        return FieldType::Array(Box::new(parse_type_tag(rest)));
    }
    if let Some(rest) = tag.strip_prefix("enum:") {
        let id = rest.parse::<u64>().unwrap_or(0);
        return FieldType::Enum(EnumDefId(id));
    }
    match tag {
        "int" => FieldType::Int,
        "float" => FieldType::Float,
        "bool" => FieldType::Bool,
        "txt" => FieldType::Multilines,
        "color" => FieldType::Color,
        "point" => FieldType::Point,
        "entity" => FieldType::EntityRef,
        "file" => FieldType::FilePath,
        "tile" => FieldType::Tile,
        _ => FieldType::String,
    }
}

pub(super) fn parse_entries(raw: Option<&String>) -> Vec<TileCustomDataEntry> {
    let Some(raw) = raw else {
        return Vec::new();
    };
    if raw.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for line in raw.lines() {
        let parts: Vec<&str> = line.splitn(3, '\t').collect();
        if parts.len() == 3 {
            out.push(TileCustomDataEntry {
                key: parts[1].to_string(),
                field_type: parse_type_tag(parts[0]),
                value: parts[2].to_string(),
            });
        } else if !line.trim().is_empty() {
            out.push(TileCustomDataEntry {
                key: format!("prop_{}", out.len() + 1),
                field_type: FieldType::String,
                value: line.to_string(),
            });
        }
    }
    out
}

pub(super) fn serialize_entries(entries: &[TileCustomDataEntry]) -> Option<String> {
    if entries.is_empty() {
        None
    } else {
        let lines: Vec<String> = entries
            .iter()
            .map(|e| {
                let clean_key = e.key.replace(['\t', '\n', '\r'], " ");
                let clean_val = e.value.replace(['\t', '\n', '\r'], " ");
                format!("{}\t{}\t{}", type_tag(&e.field_type), clean_key, clean_val)
            })
            .collect();
        Some(lines.join("\n"))
    }
}

/// Renders the scrollable list of custom data / custom property cards with drag-and-drop.
#[allow(clippy::too_many_arguments)]
pub(super) fn render_entries_scroll(
    ui: &mut Ui,
    t: &Tokens,
    project: &Project,
    assets: &dyn AssetService,
    scroll_salt: impl std::hash::Hash + std::fmt::Debug,
    entries: &mut Vec<TileCustomDataEntry>,
    dirty: &mut bool,
    drag: &mut crate::shared::ui::drag_list::DragListState,
    tile_pick_req: &mut Option<(usize, Option<usize>)>,
) {
    let drag_theme = DragTheme::from_accent(t.accent);
    let mut slot_rects = Vec::with_capacity(entries.len());
    let mut pending_delete: Option<usize> = None;

    // Thin floating scrollbar: no reserved width, so left and right margins match.
    let mut scroll_style = egui::style::ScrollStyle::thin();
    scroll_style.floating_allocated_width = 0.0;
    ui.spacing_mut().scroll = scroll_style;

    let scroll_output = ScrollArea::vertical()
        .id_salt(scroll_salt)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let avail_w = ui.available_width().max(1.0);
            ui.set_min_width(avail_w);
            ui.set_max_width(avail_w);
            ui.spacing_mut().item_spacing.y = 6.0;
            let display_slots = drag.layout(entries.len());

            for slot in display_slots {
                match slot {
                    DragSlot::Placeholder => {
                        let ph_h = drag
                            .row_size()
                            .map_or(mv_canvas::theme::FORM_CONTROL_H * 2.0, |s| s.y);
                        let (ph_rect, _) =
                            ui.allocate_exact_size(vec2(avail_w, ph_h), Sense::hover());
                        paint_placeholder(ui.painter(), ph_rect, &drag_theme);
                        if let Some(drag_idx) = drag.dragging_index() {
                            if let Some(dragged) = entries.get(drag_idx) {
                                let ghost_fg = t.ink_strong.gamma_multiply(0.45);
                                let icon = icon_for_type(&dragged.field_type);
                                ui.painter().text(
                                    Pos2::new(ph_rect.min.x + 12.0, ph_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    format!("{}  {}", icon.glyph(), dragged.key),
                                    egui::FontId::proportional(13.0),
                                    ghost_fg,
                                );
                            }
                        }
                        slot_rects.push(ph_rect);
                    }
                    DragSlot::Item(idx) => {
                        let outcome =
                            render_custom_data_card(ui, t, project, idx, &mut entries[idx]);
                        if outcome.changed {
                            *dirty = true;
                        }
                        if outcome.delete_requested {
                            pending_delete = Some(idx);
                        }
                        if let Some(elem_opt) = outcome.pick_tile {
                            *tile_pick_req = Some((idx, elem_opt));
                        }
                        if let Some(elem_opt) = outcome.browse_file {
                            let root = assets.project_dir();
                            if let Some(picked) = crate::shared::file_dialog::pick_file_relative_to(
                                root.as_deref(),
                                &[],
                            ) {
                                let entry = &mut entries[idx];
                                let updated = match elem_opt {
                                    None => {
                                        entry.value = picked;
                                        true
                                    }
                                    Some(e_idx) => {
                                        let mut elems = split_array_values(&entry.value);
                                        if let Some(slot) = elems.get_mut(e_idx) {
                                            *slot = picked;
                                            entry.value = join_array_values(&elems);
                                            true
                                        } else {
                                            false
                                        }
                                    }
                                };
                                if updated {
                                    *dirty = true;
                                }
                            }
                        }
                        if outcome
                            .drag_handle_resp
                            .drag_started_by(egui::PointerButton::Primary)
                        {
                            drag.begin(ui.ctx(), idx, outcome.card_rect);
                        }
                        slot_rects.push(outcome.card_rect);
                    }
                }
            }

            drag.update(ui, &slot_rects, &drag_theme);
            if let DragOutcome::Dropped { from, to } = drag.finish(ui) {
                if reorder_item(entries, from, to) {
                    *dirty = true;
                }
            }
        });

    entries_context_menu(ui, t, scroll_output.inner_rect, &slot_rects, entries, dirty);

    if let Some(del_idx) = pending_delete {
        if del_idx < entries.len() {
            entries.remove(del_idx);
            *dirty = true;
        }
    }
}

/// Renders the `Value` / `Array` footer controls for custom data or collision properties.
pub(super) fn render_entries_footer(
    ui: &mut Ui,
    t: &Tokens,
    project: &Project,
    entries: &mut Vec<TileCustomDataEntry>,
    dirty: &mut bool,
) {
    let avail_w = ui.available_width().max(1.0);
    let footer_h = mv_canvas::theme::FORM_CONTROL_H;

    ui.horizontal(|ui| {
        ui.set_min_width(avail_w);
        ui.set_max_width(avail_w);
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.allocate_ui(vec2(avail_w, footer_h), |ui| {
            if let Some(ft) =
                crate::features::entities::field_type_grid::render_add_field_buttons_for_enums(
                    ui,
                    &project.defs.enums,
                    t,
                    avail_w,
                    "ts_cd_grid",
                    false,
                    false,
                )
            {
                let key = if matches!(ft, FieldType::Array(_)) {
                    format!("arr_{}", entries.len() + 1)
                } else {
                    format!("prop_{}", entries.len() + 1)
                };
                entries.push(TileCustomDataEntry::new(key, ft));
                *dirty = true;
            }
        });
    });
}

/// Computes tile grid columns for `tileset` given an optional texture width in pixels.
fn tileset_cols(tileset: &TilesetDef, tex_width: Option<f32>) -> u32 {
    let Some(w) = tex_width else {
        return 1;
    };
    let tw = tileset.tile_size.x.max(1);
    let eff_w = (w as u32).saturating_sub(tileset.padding * 2);
    ((eff_w + tileset.spacing) / (tw + tileset.spacing)).max(1)
}

/// Handles the shared `TilePicker` modal for `Tile` / `Array(Tile)` entries.
/// Used by both Custom Data and Collision Custom Data panels.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_entries_tile_picker(
    ctx: &egui::Context,
    dialog_salt: &str,
    tileset_id: mv_core::id::TilesetDefId,
    project: &Project,
    project_root: Option<&std::path::Path>,
    assets: &dyn AssetService,
    tile_pick_req: Option<(usize, Option<usize>)>,
    entries: &mut [TileCustomDataEntry],
    dirty: &mut bool,
) {
    use crate::shared::ui::tile_picker::{TilePicker, TilePickerEvent, TilesetData};

    let picker_id = egui::Id::new(("shared_tile_picker", dialog_salt));
    let mut picker = ctx.data_mut(|d| d.get_temp::<TilePicker>(picker_id).unwrap_or_default());
    picker.set_project_root(project_root);

    let Some(tileset_def) = project.defs.tileset(tileset_id) else {
        ctx.data_mut(|d| d.insert_temp(picker_id, picker));
        return;
    };
    let tex_width = assets
        .load_texture(ctx, &tileset_def.path)
        .ok()
        .map(|tex| tex.size_vec2().x);
    let cols = tileset_cols(tileset_def, tex_width);

    if let Some((entry_idx, elem_opt)) = tile_pick_req {
        let target_key = match elem_opt {
            Some(e_idx) => format!("{entry_idx}:{e_idx}"),
            None => format!("{entry_idx}"),
        };
        let existing_tile_id = entries.get(entry_idx).and_then(|entry| match elem_opt {
            Some(e_idx) => split_array_values(&entry.value)
                .get(e_idx)
                .and_then(|s| s.trim().parse::<u32>().ok()),
            None => entry.value.trim().parse::<u32>().ok(),
        });
        picker.open_tile_id(Some(target_key), Some(tileset_id), existing_tile_id, cols);
    }

    if picker.is_open {
        let ts_data = TilesetData::from(tileset_def);
        let current_sel = picker.selected_tile_rect;
        match picker.show(ctx, &ts_data, current_sel) {
            TilePickerEvent::Selected(tile_rect) => {
                if let Some(target_key) = picker.target_val_id.clone() {
                    let tile_id = tile_rect.row * cols + tile_rect.col;
                    let mut parts = target_key.split(':');
                    if let Some(Ok(entry_idx)) = parts.next().map(str::parse::<usize>) {
                        if let Some(entry) = entries.get_mut(entry_idx) {
                            let new_val = tile_id.to_string();
                            if let Some(Ok(e_idx)) = parts.next().map(str::parse::<usize>) {
                                let mut elems = split_array_values(&entry.value);
                                if let Some(el) = elems.get_mut(e_idx) {
                                    *el = new_val;
                                    entry.value = join_array_values(&elems);
                                    *dirty = true;
                                }
                            } else {
                                entry.value = new_val;
                                *dirty = true;
                            }
                        }
                    }
                }
                picker.close();
            }
            TilePickerEvent::Closed => {
                picker.close();
            }
            TilePickerEvent::None | TilePickerEvent::SecondaryClicked(_) => {}
        }
    }

    ctx.data_mut(|d| d.insert_temp(picker_id, picker));
}

/// Renders the resizable Custom Data right panel using [`SidePanelShell`].
#[allow(clippy::too_many_arguments)]
pub fn render_custom_data_panel(
    ui: &mut Ui,
    t: &Tokens,
    tileset: &TilesetDef,
    project: &Project,
    project_root: Option<&std::path::Path>,
    assets: &dyn AssetService,
    state: &mut TilesetViewState,
    commands: &mut Vec<Box<dyn Command>>,
) {
    let selected_tile = state.selected_tile;
    let raw = selected_tile.and_then(|tid| tileset.custom_data.get(&tid));
    let cell = std::cell::RefCell::new((parse_entries(raw), false));
    let drag_cell = std::cell::RefCell::new(std::mem::take(&mut state.custom_data_drag));
    let tile_pick_req: std::cell::RefCell<Option<(usize, Option<usize>)>> =
        std::cell::RefCell::new(None);

    SidePanelShell::new("tileset_custom_data_panel", PanelSide::Right)
        .default_width(300.0)
        .min_width(220.0)
        .max_width(520.0)
        .use_header(true)
        .use_footer(true)
        .show(
            ui,
            t.panel,
            t.line,
            |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("CUSTOM DATA")
                            .size(11.5)
                            .strong()
                            .color(t.ink_strong),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let badge = match selected_tile {
                            Some(tid) => format!("#{}", tid),
                            None => "No tile".to_string(),
                        };
                        ui.label(RichText::new(badge).size(11.0).color(t.muted));
                    });
                });
            },
            |ui| {
                let Some(tile_id) = selected_tile else {
                    ui.centered_and_justified(|ui| {
                        ui.label(
                            RichText::new("Select a tile in the atlas to edit custom data.")
                                .size(12.0)
                                .color(t.muted),
                        );
                    });
                    return;
                };

                let mut borrow = cell.borrow_mut();
                let (entries, dirty) = &mut *borrow;
                if entries.is_empty() {
                    ui.add_space(16.0);
                    ui.label(
                        RichText::new("No custom data yet. Use Value or Array below.")
                            .size(11.5)
                            .color(t.muted),
                    );
                }

                let mut drag = drag_cell.borrow_mut();
                let mut pick_req = tile_pick_req.borrow_mut();
                render_entries_scroll(
                    ui,
                    t,
                    project,
                    assets,
                    ("tileset_custom_data_scroll", tile_id),
                    entries,
                    dirty,
                    &mut drag,
                    &mut pick_req,
                );
            },
            |ui| {
                ui.add_enabled_ui(selected_tile.is_some(), |ui| {
                    let mut borrow = cell.borrow_mut();
                    let (entries, dirty) = &mut *borrow;
                    render_entries_footer(ui, t, project, entries, dirty);
                });
            },
        );

    state.custom_data_drag = drag_cell.into_inner();
    let (mut entries, mut dirty) = cell.into_inner();

    handle_entries_tile_picker(
        ui.ctx(),
        "ts_cd_tile_picker_dialog",
        tileset.id,
        project,
        project_root,
        assets,
        tile_pick_req.into_inner(),
        &mut entries,
        &mut dirty,
    );

    let _ = CornerRadius::ZERO;

    if dirty {
        if let Some(tile_id) = selected_tile {
            commands.push(Box::new(SetTileCustomDataCommand::new(
                tileset.id,
                tile_id,
                serialize_entries(&entries),
            )));
        }
    }
}
