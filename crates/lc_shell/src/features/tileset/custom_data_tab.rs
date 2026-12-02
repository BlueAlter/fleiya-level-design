//! Custom Data right panel for the Tileset workspace.
//!
//! Uses the shared resizable [`SidePanelShell`] with optional header and footer,
//! [`reorder_list`] for drag-and-drop reordering, type icons, trash delete buttons,
//! and Entity-compatible [`FieldType`] Value / Array creation in the footer.

use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

use egui::load::Bytes;
use egui::{vec2, Image, ImageSource, RichText, ScrollArea, TextEdit, Ui};
use lc_canvas::icons::Icon;
use lc_canvas::theme::Tokens;
use lc_canvas::widgets::{button, ButtonKind};
use lc_core::defs::TilesetDef;
use lc_core::fields::FieldType;
use lc_core::id::EnumDefId;
use lc_core::project::Project;
use lc_core::Command;
use lc_feature_tileset::SetTileCustomDataCommand;

use super::state::TilesetViewState;
use crate::shared::ui::reorder::reorder_item;
use crate::shared::ui::reorder_list::{reorder_list, ListItem};
use crate::shared::ui::reorder_row::{GhostPreview, ROW_LAYOUT_CARD};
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

/// A typed custom data entry stored per tile in `tileset.custom_data`.
#[derive(Clone, Debug, PartialEq)]
pub struct TileCustomDataEntry {
    pub key: String,
    pub field_type: FieldType,
    pub value: String,
}

impl TileCustomDataEntry {
    fn new(key: String, field_type: FieldType) -> Self {
        let value = default_value_for_type(&field_type);
        Self {
            key,
            field_type,
            value,
        }
    }
}

fn default_value_for_type(ft: &FieldType) -> String {
    match ft {
        FieldType::Int => "0".to_string(),
        FieldType::Float => "0.0".to_string(),
        FieldType::Bool => "false".to_string(),
        FieldType::String | FieldType::Multilines | FieldType::FilePath => String::new(),
        FieldType::Color => "#ffffff".to_string(),
        FieldType::Enum(_) | FieldType::EntityRef | FieldType::Tile => String::new(),
        FieldType::Point => "0, 0".to_string(),
        FieldType::Array(_) => "[]".to_string(),
    }
}

fn icon_for_type(ft: &FieldType) -> Icon {
    match ft {
        FieldType::Int | FieldType::Float => Icon::Code,
        FieldType::Bool => Icon::CheckCircle,
        FieldType::String | FieldType::Multilines | FieldType::FilePath => Icon::Tag,
        FieldType::Color => Icon::Palette,
        FieldType::Enum(_) => Icon::Enum,
        FieldType::EntityRef => Icon::Entity,
        FieldType::Point => Icon::MapPin,
        FieldType::Tile => Icon::Tileset,
        FieldType::Array(_) => Icon::ListPlus,
    }
}

fn short_badge_for_type(ft: &FieldType) -> &'static str {
    match ft {
        FieldType::Int => "123",
        FieldType::Float => "1.2",
        FieldType::Bool => "Bit",
        FieldType::String => "Str",
        FieldType::Multilines => "Txt",
        FieldType::Color => "Clr",
        FieldType::Enum(_) => "Enu",
        FieldType::Point => "Pt",
        FieldType::EntityRef => "Ref",
        FieldType::FilePath => "File",
        FieldType::Tile => "Tile",
        FieldType::Array(_) => "Arr",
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
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for line in trimmed.lines() {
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
    state: &mut TilesetViewState,
    commands: &mut Vec<Box<dyn Command>>,
) {
    let selected_tile = state.selected_tile;
    let raw = selected_tile.and_then(|tid| tileset.custom_data.get(&tid));
    let cell = std::cell::RefCell::new((parse_entries(raw), false));

    SidePanelShell::new("tileset_custom_data_panel", PanelSide::Right)
        .default_width(280.0)
        .min_width(220.0)
        .max_width(480.0)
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
                        RichText::new("No custom data yet. Use + Value or + Array below.")
                            .size(11.5)
                            .color(t.muted),
                    );
                    return;
                }

                let list_items: Vec<ListItem> = entries
                    .iter()
                    .enumerate()
                    .map(|(idx, entry)| {
                        let mut ghost = GhostPreview::new(&entry.key);
                        ghost.icon = Some(icon_for_type(&entry.field_type));
                        ListItem::new(("ts_cd_row", tile_id, idx), ghost)
                    })
                    .collect();

                let mut pending_delete: Option<usize> = None;

                ScrollArea::vertical()
                    .id_salt(("tileset_custom_data_scroll", tile_id))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let events = reorder_list(
                            ui,
                            &mut state.custom_data_drag,
                            &list_items,
                            ROW_LAYOUT_CARD,
                            |ui, idx, body| {
                                let entry = &mut entries[idx];
                                let icon = icon_for_type(&entry.field_type);
                                let badge = short_badge_for_type(&entry.field_type);

                                body.slot(ui, 0, |ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    ui.label(icon.rich(ui.ctx(), 13.0, t.accent_ink))
                                        .on_hover_text(badge);
                                    let key_w = (ui.available_width() * 0.42).clamp(48.0, 96.0);
                                    if ui
                                        .add_sized(
                                            [key_w, 22.0],
                                            TextEdit::singleline(&mut entry.key).hint_text("key"),
                                        )
                                        .changed()
                                    {
                                        *dirty = true;
                                    }
                                    if render_value_editor(ui, project, entry) {
                                        *dirty = true;
                                    }
                                });
                            },
                        );

                        if let Some(del_idx) = events.delete_requested {
                            pending_delete = Some(del_idx);
                        }
                        if let Some((from, to)) = events.moved {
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
                        RichText::new("     Value").size(11.5).strong().color(t.accent_ink),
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
                    let val_icon_rect = egui::Rect::from_min_size(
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
                    let arr_icon_rect = egui::Rect::from_min_size(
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

    let (entries, dirty) = cell.into_inner();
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

fn render_value_editor(
    ui: &mut Ui,
    project: &Project,
    entry: &mut TileCustomDataEntry,
) -> bool {
    let mut changed = false;
    let avail = ui.available_width().max(40.0);

    match &entry.field_type {
        FieldType::Bool => {
            let mut b = entry.value.trim() == "true";
            if ui.checkbox(&mut b, "").changed() {
                entry.value = if b { "true" } else { "false" }.to_string();
                changed = true;
            }
        }
        FieldType::Int => {
            let mut v = entry.value.trim().parse::<i64>().unwrap_or(0);
            if ui
                .add_sized([avail, 22.0], egui::DragValue::new(&mut v))
                .changed()
            {
                entry.value = v.to_string();
                changed = true;
            }
        }
        FieldType::Float => {
            let mut v = entry.value.trim().parse::<f64>().unwrap_or(0.0);
            if ui
                .add_sized([avail, 22.0], egui::DragValue::new(&mut v).speed(0.1))
                .changed()
            {
                entry.value = format!("{v:.3}");
                changed = true;
            }
        }
        FieldType::Enum(enum_id) => {
            let values: Vec<String> = project
                .defs
                .enums
                .iter()
                .find(|e| e.id == *enum_id)
                .map(|e| e.values.iter().map(|v| v.id.clone()).collect())
                .unwrap_or_default();
            egui::ComboBox::from_id_salt(("ts_cd_enum", &entry.key))
                .selected_text(if entry.value.is_empty() {
                    "(none)".to_string()
                } else {
                    entry.value.clone()
                })
                .width(avail)
                .show_ui(ui, |ui| {
                    for val in &values {
                        if ui.selectable_label(entry.value == *val, val).clicked() {
                            entry.value = val.clone();
                            changed = true;
                        }
                    }
                });
        }
        FieldType::EntityRef => {
            egui::ComboBox::from_id_salt(("ts_cd_entity", &entry.key))
                .selected_text(if entry.value.is_empty() {
                    "(entity)".to_string()
                } else {
                    entry.value.clone()
                })
                .width(avail)
                .show_ui(ui, |ui| {
                    for ent in &project.defs.entities {
                        if ui
                            .selectable_label(entry.value == ent.name, &ent.name)
                            .clicked()
                        {
                            entry.value = ent.name.clone();
                            changed = true;
                        }
                    }
                });
        }
        _ => {
            let hint = if matches!(entry.field_type, FieldType::Array(_)) {
                "[a, b, c]"
            } else {
                "value"
            };
            if ui
                .add_sized([avail, 22.0], TextEdit::singleline(&mut entry.value).hint_text(hint))
                .changed()
            {
                changed = true;
            }
        }
    }

    changed
}
