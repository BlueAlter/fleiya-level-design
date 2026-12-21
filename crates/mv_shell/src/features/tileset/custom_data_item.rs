//! Dedicated Custom Data item card component for the Tileset workspace.
//!
//! Kept separate from Entity's `fields_editor.rs` so Tileset items can have
//! adaptive card heights (for Arrays), uniform 32px controls without clipping,
//! and Tileset-specific Enum, Color, Point, and Tile pickers.

use egui::{
    vec2, Button, Color32, CornerRadius, CursorIcon, Frame, Margin, RichText, Sense, Stroke, Ui,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::combo_item::ComboUiExt;
use mv_canvas::widgets::{form_drag_value, split_row_widths, RowSlot};
use mv_core::fields::FieldType;
use mv_core::project::Project;

use crate::shared::ui::drag_list::{paint_placeholder, DragListState, DragOutcome, DragTheme};
use crate::shared::ui::icon_button::{icon_button, IconButtonStyle};
use crate::shared::ui::reorder::{reorder_item, Slot as DragSlot};

const CONTROL_H: f32 = mv_canvas::theme::FORM_CONTROL_H;
const ARRAY_SEP: char = '\x1f';

/// A typed custom data entry stored per tile in `tileset.custom_data`.
#[derive(Clone, Debug, PartialEq)]
pub struct TileCustomDataEntry {
    pub key: String,
    pub field_type: FieldType,
    pub value: String,
}

impl TileCustomDataEntry {
    pub fn new(key: String, field_type: FieldType) -> Self {
        let value = default_value_for_type(&field_type);
        Self {
            key,
            field_type,
            value,
        }
    }
}

pub fn default_value_for_type(ft: &FieldType) -> String {
    match ft {
        FieldType::Int => "0".to_string(),
        FieldType::Float => "0.0".to_string(),
        FieldType::Bool => "false".to_string(),
        FieldType::String | FieldType::Multilines | FieldType::FilePath => String::new(),
        FieldType::Color => "#ffffff".to_string(),
        FieldType::Enum(_) | FieldType::EntityRef | FieldType::Tile => String::new(),
        FieldType::Point => "0,0".to_string(),
        FieldType::Array(_) => String::new(),
    }
}

pub fn icon_for_type(ft: &FieldType) -> Icon {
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

pub fn short_badge_for_type(ft: &FieldType) -> &'static str {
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

/// Outcome returned from rendering a single [`TileCustomDataEntry`] card.
pub struct CustomDataCardOutcome {
    pub changed: bool,
    pub delete_requested: bool,
    pub drag_handle_resp: egui::Response,
    pub card_rect: egui::Rect,
    /// `(element_index_if_array)` when a Tile picker button is clicked.
    pub pick_tile: Option<Option<usize>>,
    /// `(element_index_if_array)` when a File browse button is clicked.
    pub browse_file: Option<Option<usize>>,
}

/// Renders a Tileset-specific custom data card with adaptive height and uniform [`CONTROL_H`] controls.
pub fn render_custom_data_card(
    ui: &mut Ui,
    t: &Tokens,
    project: &Project,
    idx: usize,
    entry: &mut TileCustomDataEntry,
) -> CustomDataCardOutcome {
    let mut changed = false;
    let mut delete_requested = false;
    let mut pick_tile = None;
    let mut browse_file = None;
    let mut drag_resp_out: Option<egui::Response> = None;

    let card_w = ui.available_width().max(1.0);
    // Margin::symmetric(8, 6) = 16px horizontal + Stroke(1.0) on both sides = 2px.
    let inner_w = (card_w - 18.0).max(1.0);
    let frame_resp = Frame::new()
        .fill(t.panel)
        .stroke(Stroke::new(1.0, t.line))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            theme::apply_form_style(ui, t);
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.spacing_mut().item_spacing.y = 6.0;

            // Row 1: Drag handle + Type icon + Key input + Delete button
            let row1_gap = 6.0;
            let row1_w = split_row_widths(
                inner_w,
                row1_gap,
                &[
                    RowSlot::Fixed(14.0),
                    RowSlot::Fixed(14.0),
                    RowSlot::Flex(1.0),
                    RowSlot::Fixed(22.0),
                ],
            );
            ui.horizontal(|ui| {
                ui.set_min_width(inner_w);
                ui.set_max_width(inner_w);
                ui.spacing_mut().item_spacing.x = row1_gap;
                let drag_resp = ui
                    .allocate_ui_with_layout(
                        vec2(row1_w[0], CONTROL_H),
                        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                        |ui| {
                            ui.add(
                                egui::Label::new(Icon::Drag.rich(ui.ctx(), 13.0, t.muted))
                                    .sense(Sense::drag()),
                            )
                            .on_hover_cursor(CursorIcon::Grab)
                            .on_hover_text("Drag to reorder")
                        },
                    )
                    .inner;
                drag_resp_out = Some(drag_resp);

                let icon = icon_for_type(&entry.field_type);
                let badge = short_badge_for_type(&entry.field_type);
                ui.allocate_ui_with_layout(
                    vec2(row1_w[1], CONTROL_H),
                    egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                    |ui| {
                        ui.label(icon.rich(ui.ctx(), 13.0, t.accent_ink))
                            .on_hover_text(badge);
                    },
                );

                if ui
                    .add_sized(
                        [row1_w[2].max(1.0), CONTROL_H],
                        theme::form_text_edit(&mut entry.key)
                            .desired_width(row1_w[2].max(1.0))
                            .hint_text("key"),
                    )
                    .changed()
                {
                    changed = true;
                }

                ui.allocate_ui_with_layout(
                    vec2(row1_w[3], CONTROL_H),
                    egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                    |ui| {
                        if icon_button(ui, Icon::Delete, 13.0, IconButtonStyle::ghost())
                            .on_hover_text("Delete custom data")
                            .clicked()
                        {
                            delete_requested = true;
                        }
                    },
                );
            });

            // Row 2: Value editor (or full Array element list)
            match &mut entry.field_type {
                FieldType::Array(inner) => {
                    let mut elems = split_array_values(&entry.value);
                    let mut remove_elem: Option<usize> = None;

                    // Collapsible like the Auto-Tile rule group cards: the header
                    // row stays visible while the element list toggles.
                    let open_id = ui.make_persistent_id(("ts_cd_arr_open", idx, &entry.key));
                    let mut open = ui
                        .ctx()
                        .data_mut(|d| d.get_temp::<bool>(open_id).unwrap_or(true));

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        let chevron = if open {
                            Icon::ChevronDown
                        } else {
                            Icon::ChevronRight
                        };
                        if ui
                            .add(
                                Button::new(chevron.rich(ui.ctx(), 11.0, t.ink_strong))
                                    .frame(false)
                                    .min_size(vec2(18.0, CONTROL_H)),
                            )
                            .on_hover_text(if open {
                                "Collapse array"
                            } else {
                                "Expand array"
                            })
                            .clicked()
                        {
                            open = !open;
                        }
                        ui.label(
                            RichText::new(format!(
                                "Array ({}) • {} item(s)",
                                short_badge_for_type(inner),
                                elems.len()
                            ))
                            .size(11.0)
                            .color(t.muted),
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add_sized(
                                    [54.0, mv_canvas::theme::FORM_CONTROL_H],
                                    egui::Button::new("+ Add"),
                                )
                                .clicked()
                            {
                                elems.push(default_value_for_type(inner));
                                changed = true;
                                open = true;
                            }
                        });
                    });
                    ui.ctx().data_mut(|d| d.insert_temp(open_id, open));

                    if open && !elems.is_empty() {
                        let arr_drag_id = egui::Id::new(("ts_cd_arr_drag", idx, &entry.key));
                        let mut arr_drag = ui.ctx().data_mut(|d| {
                            d.get_temp::<DragListState>(arr_drag_id).unwrap_or_default()
                        });
                        let drag_theme = DragTheme::from_accent(t.accent);
                        let mut elem_rects = Vec::with_capacity(elems.len());

                        ui.vertical(|ui| {
                            ui.set_min_width(inner_w);
                            ui.set_max_width(inner_w);
                            ui.spacing_mut().item_spacing.y = 4.0;
                            let display_slots = arr_drag.layout(elems.len());
                            let arr_gap = 4.0;
                            let arr_w = split_row_widths(
                                inner_w,
                                arr_gap,
                                &[
                                    RowSlot::Fixed(14.0),
                                    RowSlot::Fixed(24.0),
                                    RowSlot::Flex(1.0),
                                    RowSlot::Fixed(22.0),
                                ],
                            );

                            for slot in display_slots {
                                match slot {
                                    DragSlot::Placeholder => {
                                        let ph_h = arr_drag.row_size().map_or(CONTROL_H, |s| s.y);
                                        let (ph_rect, _) = ui.allocate_exact_size(
                                            vec2(inner_w, ph_h),
                                            Sense::hover(),
                                        );
                                        paint_placeholder(ui.painter(), ph_rect, &drag_theme);
                                        if let Some(d_idx) = arr_drag.dragging_index() {
                                            if let Some(d_val) = elems.get(d_idx) {
                                                ui.painter().text(
                                                    egui::pos2(
                                                        ph_rect.min.x + 8.0,
                                                        ph_rect.center().y,
                                                    ),
                                                    egui::Align2::LEFT_CENTER,
                                                    format!("[{d_idx}] {d_val}"),
                                                    egui::FontId::proportional(11.5),
                                                    t.ink_strong.gamma_multiply(0.45),
                                                );
                                            }
                                        }
                                        elem_rects.push(ph_rect);
                                    }
                                    DragSlot::Item(e_idx) => {
                                        let Some(elem_val) = elems.get_mut(e_idx) else {
                                            continue;
                                        };
                                        let row_resp = ui.horizontal(|ui| {
                                            ui.set_min_width(inner_w);
                                            ui.set_max_width(inner_w);
                                            ui.spacing_mut().item_spacing.x = arr_gap;
                                            let handle_resp = ui
                                                .allocate_ui_with_layout(
                                                    vec2(arr_w[0], CONTROL_H),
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
                                            ui.allocate_ui_with_layout(
                                                vec2(arr_w[1], CONTROL_H),
                                                egui::Layout::left_to_right(egui::Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(format!("[{e_idx}]"))
                                                            .size(10.5)
                                                            .monospace()
                                                            .color(t.muted),
                                                    );
                                                },
                                            );
                                            let (ev_changed, ev_pick, ev_browse) = match inner
                                                .as_ref()
                                            {
                                                FieldType::Enum(default_eid) => {
                                                    let (mut eid, mut ev_str) =
                                                        parse_enum_elem(elem_val, *default_eid);
                                                    let mut elem_ft = FieldType::Enum(eid);
                                                    let (c, p, b) = render_single_value_editor(
                                                        ui,
                                                        t,
                                                        project,
                                                        &mut elem_ft,
                                                        &mut ev_str,
                                                        ("ts_cd_arr_elem", idx, e_idx),
                                                        arr_w[2],
                                                    );
                                                    if c {
                                                        if let FieldType::Enum(new_eid) = elem_ft {
                                                            eid = new_eid;
                                                        }
                                                        *elem_val = format!("{}:{}", eid.0, ev_str);
                                                    }
                                                    (c, p, b)
                                                }
                                                other_inner => {
                                                    let mut elem_ft = other_inner.clone();
                                                    render_single_value_editor(
                                                        ui,
                                                        t,
                                                        project,
                                                        &mut elem_ft,
                                                        elem_val,
                                                        ("ts_cd_arr_elem", idx, e_idx),
                                                        arr_w[2],
                                                    )
                                                }
                                            };
                                            if ev_changed {
                                                changed = true;
                                            }
                                            if ev_pick {
                                                pick_tile = Some(Some(e_idx));
                                            }
                                            if ev_browse {
                                                browse_file = Some(Some(e_idx));
                                            }
                                            ui.allocate_ui_with_layout(
                                                vec2(arr_w[3], CONTROL_H),
                                                egui::Layout::centered_and_justified(
                                                    egui::Direction::LeftToRight,
                                                ),
                                                |ui| {
                                                    if icon_button(
                                                        ui,
                                                        Icon::Delete,
                                                        12.0,
                                                        IconButtonStyle::ghost(),
                                                    )
                                                    .on_hover_text("Remove element")
                                                    .clicked()
                                                    {
                                                        remove_elem = Some(e_idx);
                                                    }
                                                },
                                            );
                                            handle_resp
                                        });
                                        let row_rect = row_resp.response.rect;
                                        if row_resp
                                            .inner
                                            .drag_started_by(egui::PointerButton::Primary)
                                        {
                                            arr_drag.begin(ui.ctx(), e_idx, row_rect);
                                        }
                                        elem_rects.push(row_rect);
                                    }
                                }
                            }

                            arr_drag.update(ui, &elem_rects, &drag_theme);
                            if let DragOutcome::Dropped { from, to } = arr_drag.finish(ui) {
                                if reorder_item(&mut elems, from, to) {
                                    changed = true;
                                }
                            }
                        });

                        ui.ctx().data_mut(|d| d.insert_temp(arr_drag_id, arr_drag));
                    }

                    if let Some(rm) = remove_elem {
                        elems.remove(rm);
                        changed = true;
                    }

                    if changed {
                        entry.value = join_array_values(&elems);
                    }
                }
                other_ft => {
                    let (v_changed, v_pick, v_browse) = render_single_value_editor(
                        ui,
                        t,
                        project,
                        other_ft,
                        &mut entry.value,
                        ("ts_cd_val", idx, &entry.key),
                        inner_w,
                    );
                    if v_changed {
                        changed = true;
                    }
                    if v_pick {
                        pick_tile = Some(None);
                    }
                    if v_browse {
                        browse_file = Some(None);
                    }
                }
            }
        });

    let drag_handle_resp = drag_resp_out.unwrap_or_else(|| frame_resp.response.clone());
    CustomDataCardOutcome {
        changed,
        delete_requested,
        drag_handle_resp,
        card_rect: frame_resp.response.rect,
        pick_tile,
        browse_file,
    }
}

pub fn split_array_values(raw: &str) -> Vec<String> {
    if raw.is_empty() || raw == "[]" {
        return Vec::new();
    }
    let mut parts = raw.split(ARRAY_SEP);
    if let Some(first) = parts.next() {
        if let Ok(count) = first.parse::<usize>() {
            let mut out: Vec<String> = parts.take(count).map(ToString::to_string).collect();
            while out.len() < count {
                out.push(String::new());
            }
            return out;
        }
    }
    raw.split(ARRAY_SEP).map(ToString::to_string).collect()
}

pub fn join_array_values(elems: &[String]) -> String {
    if elems.is_empty() {
        return String::new();
    }
    let mut out = format!("{}{}", elems.len(), ARRAY_SEP);
    let body = elems
        .iter()
        .map(|s| s.replace(ARRAY_SEP, " "))
        .collect::<Vec<_>>()
        .join(&ARRAY_SEP.to_string());
    out.push_str(&body);
    out
}

/// Renders a single value editor with uniform [`CONTROL_H`] height and fixed width `avail`.
/// Returns `(changed, tile_pick_clicked, browse_file_clicked)`.
fn render_single_value_editor(
    ui: &mut Ui,
    t: &Tokens,
    project: &Project,
    ft: &mut FieldType,
    val: &mut String,
    salt: impl egui::AsId,
    avail: f32,
) -> (bool, bool, bool) {
    let mut changed = false;
    let mut pick_tile = false;
    let mut browse_file = false;
    let avail = avail.max(1.0);

    match ft {
        FieldType::Bool => {
            let mut b = val.trim() == "true";
            ui.allocate_ui_with_layout(
                vec2(avail, CONTROL_H),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    let label = if b { "true" } else { "false" };
                    if ui.checkbox(&mut b, label).changed() {
                        *val = if b { "true" } else { "false" }.to_string();
                        changed = true;
                    }
                },
            );
        }
        FieldType::Int => {
            let mut v = val.trim().parse::<i64>().unwrap_or(0);
            if form_drag_value(ui, avail, &mut v, |dv| dv).changed() {
                *val = v.to_string();
                changed = true;
            }
        }
        FieldType::Float => {
            let mut v = val.trim().parse::<f64>().unwrap_or(0.0);
            if form_drag_value(ui, avail, &mut v, |dv| dv.speed(0.1)).changed() {
                *val = format!("{v:.3}");
                changed = true;
            }
        }
        FieldType::Color => {
            let mut c = parse_hex_color(val).unwrap_or(Color32::WHITE);
            let gap = 4.0;
            let cols = split_row_widths(avail, gap, &[RowSlot::Fixed(32.0), RowSlot::Flex(1.0)]);
            ui.horizontal(|ui| {
                ui.set_min_width(avail);
                ui.set_max_width(avail);
                ui.spacing_mut().item_spacing.x = gap;
                ui.allocate_ui_with_layout(
                    vec2(cols[0], CONTROL_H),
                    egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                    |ui| {
                        if ui.color_edit_button_srgba(&mut c).changed() {
                            *val = format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b());
                            changed = true;
                        }
                    },
                );
                if ui
                    .add_sized(
                        [cols[1].max(1.0), CONTROL_H],
                        theme::form_text_edit(val)
                            .desired_width(cols[1].max(1.0))
                            .hint_text("#rrggbb"),
                    )
                    .changed()
                {
                    changed = true;
                }
            });
        }
        FieldType::Point => {
            let (mut x, mut y) = parse_point(val);
            let gap = 4.0;
            let cols = split_row_widths(
                avail,
                gap,
                &[
                    RowSlot::Fixed(10.0),
                    RowSlot::Flex(1.0),
                    RowSlot::Fixed(10.0),
                    RowSlot::Flex(1.0),
                ],
            );
            ui.horizontal(|ui| {
                ui.set_min_width(avail);
                ui.set_max_width(avail);
                ui.spacing_mut().item_spacing.x = gap;
                ui.allocate_ui_with_layout(
                    vec2(cols[0], CONTROL_H),
                    egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                    |ui| {
                        ui.label(RichText::new("X").size(10.5).color(t.muted));
                    },
                );
                if form_drag_value(ui, cols[1], &mut x, |dv| dv).changed() {
                    *val = format!("{x},{y}");
                    changed = true;
                }
                ui.allocate_ui_with_layout(
                    vec2(cols[2], CONTROL_H),
                    egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                    |ui| {
                        ui.label(RichText::new("Y").size(10.5).color(t.muted));
                    },
                );
                if form_drag_value(ui, cols[3], &mut y, |dv| dv).changed() {
                    *val = format!("{x},{y}");
                    changed = true;
                }
            });
        }
        FieldType::Enum(enum_id) => {
            let id_hash = egui::Id::new(salt);
            let gap = 4.0;
            let cols = split_row_widths(avail, gap, &[RowSlot::Flex(1.0), RowSlot::Flex(1.0)]);
            ui.horizontal(|ui| {
                ui.set_min_width(avail);
                ui.set_max_width(avail);
                ui.spacing_mut().item_spacing.x = gap;
                let enum_name = project
                    .defs
                    .enums
                    .iter()
                    .find(|e| e.id == *enum_id)
                    .map(|e| e.name.as_str())
                    .unwrap_or("Pick Enum");
                ui.allocate_ui(egui::vec2(cols[0].max(1.0), CONTROL_H), |ui| {
                    egui::ComboBox::from_id_salt(id_hash.with("def"))
                        .selected_text(enum_name)
                        .width(cols[0].max(1.0))
                        .height(CONTROL_H)
                        .truncate()
                        .show_ui(ui, |ui| {
                            if project.defs.enums.is_empty() {
                                ui.label(RichText::new("No enums defined").color(t.muted));
                            } else {
                                for e in &project.defs.enums {
                                    if ui.combo_item(*enum_id == e.id, &e.name).clicked() {
                                        *enum_id = e.id;
                                        *val = e
                                            .values
                                            .first()
                                            .map(|v| v.id.clone())
                                            .unwrap_or_default();
                                        changed = true;
                                    }
                                }
                            }
                        });
                });

                let values: Vec<String> = project
                    .defs
                    .enums
                    .iter()
                    .find(|e| e.id == *enum_id)
                    .map(|e| e.values.iter().map(|v| v.id.clone()).collect())
                    .unwrap_or_default();
                ui.allocate_ui(egui::vec2(cols[1].max(1.0), CONTROL_H), |ui| {
                    egui::ComboBox::from_id_salt(id_hash.with("val"))
                        .selected_text(if val.is_empty() {
                            "(value)"
                        } else {
                            val.as_str()
                        })
                        .width(cols[1].max(1.0))
                        .height(CONTROL_H)
                        .truncate()
                        .show_ui(ui, |ui| {
                            for v in &values {
                                if ui.combo_item(val == v, v).clicked() {
                                    *val = v.clone();
                                    changed = true;
                                }
                            }
                        });
                });
            });
        }
        FieldType::EntityRef => {
            ui.allocate_ui(egui::vec2(avail, CONTROL_H), |ui| {
                egui::ComboBox::from_id_salt(egui::Id::new(salt).with("entity"))
                    .selected_text(if val.is_empty() {
                        "(entity)"
                    } else {
                        val.as_str()
                    })
                    .width(avail)
                    .height(CONTROL_H)
                    .truncate()
                    .show_ui(ui, |ui| {
                        for ent in &project.defs.entities {
                            if ui.combo_item(val == &ent.name, &ent.name).clicked() {
                                *val = ent.name.clone();
                                changed = true;
                            }
                        }
                    });
            });
        }
        FieldType::Tile => {
            let label = if val.is_empty() {
                "Pick Tile...".to_string()
            } else {
                format!("Tile #{val}")
            };
            if ui
                .add_sized(
                    [avail, CONTROL_H],
                    egui::Button::new(RichText::new(label).size(11.5).color(t.ink)),
                )
                .clicked()
            {
                pick_tile = true;
            }
        }
        FieldType::FilePath => {
            let gap = 4.0;
            let cols = split_row_widths(avail, gap, &[RowSlot::Flex(1.0), RowSlot::Fixed(28.0)]);
            ui.horizontal(|ui| {
                ui.set_min_width(avail);
                ui.set_max_width(avail);
                ui.spacing_mut().item_spacing.x = gap;
                if ui
                    .add_sized(
                        [cols[0].max(1.0), CONTROL_H],
                        theme::form_text_edit(val)
                            .desired_width(cols[0].max(1.0))
                            .hint_text("relative/path/to/file"),
                    )
                    .changed()
                {
                    changed = true;
                }
                if ui
                    .add_sized([cols[1].max(1.0), CONTROL_H], Button::new("..."))
                    .on_hover_text("Browse file")
                    .clicked()
                {
                    browse_file = true;
                }
            });
        }
        _ => {
            if ui
                .add_sized(
                    [avail, CONTROL_H],
                    theme::form_text_edit(val)
                        .desired_width(avail)
                        .hint_text("value"),
                )
                .changed()
            {
                changed = true;
            }
        }
    }

    (changed, pick_tile, browse_file)
}

fn parse_enum_elem(
    raw: &str,
    default_eid: mv_core::id::EnumDefId,
) -> (mv_core::id::EnumDefId, String) {
    if let Some((left, right)) = raw.split_once(':') {
        if let Ok(id) = left.parse::<u64>() {
            return (mv_core::id::EnumDefId(id), right.to_string());
        }
    }
    (default_eid, raw.to_string())
}

fn parse_hex_color(s: &str) -> Option<Color32> {
    let hex = s.trim().strip_prefix('#')?;
    if hex.len() == 6 {
        let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
        Some(Color32::from_rgb(r, g, b))
    } else {
        None
    }
}

fn parse_point(s: &str) -> (i32, i32) {
    let mut parts = s.split(',').map(|p| p.trim().parse::<i32>().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0))
}
