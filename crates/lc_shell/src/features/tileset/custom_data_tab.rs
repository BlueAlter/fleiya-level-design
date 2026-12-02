//! Custom Data right panel for the Tileset workspace.
//!
//! Uses the shared resizable [`SidePanelShell`] with optional header and footer,
//! [`DragListState`] + [`paint_placeholder`] for variable-height card reordering,
//! and [`super::custom_data_item`] for Tileset-specific Value / Array editing.

use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

use egui::load::Bytes;
use egui::{vec2, CornerRadius, Image, ImageSource, Pos2, Rect, RichText, ScrollArea, Sense, Ui};
use lc_canvas::icons::Icon;
use lc_canvas::theme::Tokens;
use lc_canvas::widgets::{button, ButtonKind};
use lc_core::defs::TilesetDef;
use lc_core::fields::FieldType;
use lc_core::id::EnumDefId;
use lc_core::project::Project;
use lc_core::Command;
use lc_feature_tileset::SetTileCustomDataCommand;
use lc_ui_api::AssetService;

use super::custom_data_item::{
    icon_for_type, join_array_values, render_custom_data_card, split_array_values,
    TileCustomDataEntry,
};
use super::dialog::{show_tileset_dialog, TilesetDialogState};
use super::state::TilesetViewState;
use crate::shared::ui::drag_list::{paint_placeholder, DragOutcome, DragTheme};
use crate::shared::ui::reorder::{reorder_item, Slot as DragSlot};
use crate::shared::ui::split_panel::{PanelSide, SidePanelShell};

fn normalize_svg_for_tint(raw_svg: &str) -> Arc<[u8]> {
    let normalized = raw_svg
        .replace("#000000", "#ffffff")
        .replace("#000;", "#fff;")
        .replace("#000}", "#fff}");
    Arc::from(normalized.into_bytes().into_boxed_slice())
}

fn custom_data_svg_icon() -> ImageSource<'static> {
    static BYTES: OnceLock<Arc<[u8]>> = OnceLock::new();
    let bytes = BYTES.get_or_init(|| {
        normalize_svg_for_tint(include_str!("../../../../../assets/Icons/Custom-Data.svg"))
    });
    ImageSource::Bytes {
        uri: Cow::Borrowed("bytes://tileset/Custom-Data.svg"),
        bytes: Bytes::Shared(Arc::clone(bytes)),
    }
}

fn single_value_icon() -> ImageSource<'static> {
    static BYTES: OnceLock<Arc<[u8]>> = OnceLock::new();
    let bytes = BYTES.get_or_init(|| {
        normalize_svg_for_tint(include_str!("../../../../../assets/Icons/Single-Value.svg"))
    });
    ImageSource::Bytes {
        uri: Cow::Borrowed("bytes://tileset/Single-Value.svg"),
        bytes: Bytes::Shared(Arc::clone(bytes)),
    }
}

fn array_value_icon() -> ImageSource<'static> {
    static BYTES: OnceLock<Arc<[u8]>> = OnceLock::new();
    let bytes = BYTES.get_or_init(|| {
        normalize_svg_for_tint(include_str!("../../../../../assets/Icons/Array-Value.svg"))
    });
    ImageSource::Bytes {
        uri: Cow::Borrowed("bytes://tileset/Array-Value.svg"),
        bytes: Bytes::Shared(Arc::clone(bytes)),
    }
}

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

fn parse_entries(raw: Option<&String>) -> Vec<TileCustomDataEntry> {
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

fn serialize_entries(entries: &[TileCustomDataEntry]) -> Option<String> {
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

/// Renders the resizable Custom Data right panel using [`SidePanelShell`].
pub fn render_custom_data_panel(
    ui: &mut Ui,
    t: &Tokens,
    tileset: &TilesetDef,
    project: &Project,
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
                    ui.add(
                        Image::new(custom_data_svg_icon())
                            .tint(t.accent_ink)
                            .fit_to_exact_size(vec2(14.0, 14.0)),
                    );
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
                    return;
                }

                let mut drag = drag_cell.borrow_mut();
                let drag_theme = DragTheme::from_accent(t.accent);
                let mut slot_rects = Vec::with_capacity(entries.len());
                let mut pending_delete: Option<usize> = None;

                ScrollArea::vertical()
                    .id_salt(("tileset_custom_data_scroll", tile_id))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let avail_w = ui.available_width();
                        ui.set_min_width(avail_w);
                        ui.set_max_width(avail_w);
                        ui.spacing_mut().item_spacing.y = 6.0;
                        let display_slots = drag.layout(entries.len());

                        for slot in display_slots {
                            match slot {
                                DragSlot::Placeholder => {
                                    let ph_h = drag.row_size().map_or(62.0, |s| s.y);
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
                                    let outcome = render_custom_data_card(
                                        ui,
                                        t,
                                        project,
                                        idx,
                                        &mut entries[idx],
                                    );
                                    if outcome.changed {
                                        *dirty = true;
                                    }
                                    if outcome.delete_requested {
                                        pending_delete = Some(idx);
                                    }
                                    if let Some(elem_opt) = outcome.pick_tile {
                                        *tile_pick_req.borrow_mut() = Some((idx, elem_opt));
                                    }
                                    if outcome.drag_handle_resp.drag_started() {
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

                if let Some(del_idx) = pending_delete {
                    if del_idx < entries.len() {
                        entries.remove(del_idx);
                        *dirty = true;
                    }
                }
            },
            |ui| {
                let Some(_tile_id) = selected_tile else {
                    ui.label(RichText::new("Select a tile first").size(11.0).color(t.muted));
                    return;
                };

                let add_types: &[(&str, FieldType)] = &[
                    ("String", FieldType::String),
                    ("Int", FieldType::Int),
                    ("Float", FieldType::Float),
                    ("Bool", FieldType::Bool),
                    ("Color", FieldType::Color),
                    (
                        "Enum",
                        FieldType::Enum(
                            project
                                .defs
                                .enums
                                .first()
                                .map(|e| e.id)
                                .unwrap_or(EnumDefId(0)),
                        ),
                    ),
                    ("EntityRef", FieldType::EntityRef),
                    ("Point", FieldType::Point),
                    ("Tile", FieldType::Tile),
                ];

                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let val_btn = ui.menu_button(
                        RichText::new("     Value")
                            .size(11.5)
                            .strong()
                            .color(t.accent_ink),
                        |ui| {
                            for (label, ft) in add_types {
                                if ui.button(*label).clicked() {
                                    let mut borrow = cell.borrow_mut();
                                    let (entries, dirty) = &mut *borrow;
                                    let key = format!("prop_{}", entries.len() + 1);
                                    entries.push(TileCustomDataEntry::new(key, ft.clone()));
                                    *dirty = true;
                                    ui.close();
                                }
                            }
                        },
                    );
                    let val_icon_rect = Rect::from_min_size(
                        val_btn.response.rect.left_center() + vec2(4.0, -7.0),
                        vec2(14.0, 14.0),
                    );
                    Image::new(single_value_icon())
                        .tint(t.accent_ink)
                        .paint_at(ui, val_icon_rect);

                    let arr_btn = ui.menu_button(
                        RichText::new("     Array").size(11.5).strong().color(t.ink),
                        |ui| {
                            for (label, ft) in add_types {
                                if ui.button(*label).clicked() {
                                    let mut borrow = cell.borrow_mut();
                                    let (entries, dirty) = &mut *borrow;
                                    let key = format!("arr_{}", entries.len() + 1);
                                    entries.push(TileCustomDataEntry::new(
                                        key,
                                        FieldType::Array(Box::new(ft.clone())),
                                    ));
                                    *dirty = true;
                                    ui.close();
                                }
                            }
                        },
                    );
                    let arr_icon_rect = Rect::from_min_size(
                        arr_btn.response.rect.left_center() + vec2(4.0, -7.0),
                        vec2(14.0, 14.0),
                    );
                    Image::new(array_value_icon())
                        .tint(t.ink)
                        .paint_at(ui, arr_icon_rect);

                    let has_entries = !cell.borrow().0.is_empty();
                    if has_entries && button(ui, "Clear", ButtonKind::Ghost, true).clicked() {
                        let mut borrow = cell.borrow_mut();
                        borrow.0.clear();
                        borrow.1 = true;
                    }
                });
            },
        );

    state.custom_data_drag = drag_cell.into_inner();
    let (mut entries, mut dirty) = cell.into_inner();

    // Tile picker dialog for Tile / Array(Tile) entries
    let dialog_id = egui::Id::new("ts_cd_tile_picker_dialog");
    let mut dialog = ui.ctx().data_mut(|d| {
        d.get_temp::<TilesetDialogState>(dialog_id)
            .unwrap_or_default()
    });
    if let Some((entry_idx, elem_opt)) = tile_pick_req.into_inner() {
        let target_key = match elem_opt {
            Some(e_idx) => format!("{entry_idx}:{e_idx}"),
            None => format!("{entry_idx}"),
        };
        dialog.open(target_key, Some(tileset.id), None);
    }
    if let Some((target_key, tile_ref_opt)) = show_tileset_dialog(ui.ctx(), &mut dialog, project, assets) {
        let mut parts = target_key.split(':');
        if let Some(Ok(entry_idx)) = parts.next().map(str::parse::<usize>) {
            if let Some(entry) = entries.get_mut(entry_idx) {
                let new_val = tile_ref_opt.map(|tr| tr.tile_id.to_string()).unwrap_or_default();
                if let Some(Ok(e_idx)) = parts.next().map(str::parse::<usize>) {
                    let mut elems = split_array_values(&entry.value);
                    if let Some(el) = elems.get_mut(e_idx) {
                        *el = new_val;
                        entry.value = join_array_values(&elems);
                        dirty = true;
                    }
                } else {
                    entry.value = new_val;
                    dirty = true;
                }
            }
        }
    }
    ui.ctx().data_mut(|d| d.insert_temp(dialog_id, dialog));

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
