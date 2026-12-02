//! Values section, reorderable value rows via `craft-ui` `List<u64>`, bound tile well,
//! color swatch + picker popover, and identifier text field.

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use craft_behavior::{
    ColumnKey, ColumnWidth, DisplayOrder, EditEvent, IconId, ItemSource, ReorderKeys, Selection,
};
use craft_theme::Srgba;
use craft_ui_contract::contract::overlay::Anchor;
use craft_ui_contract::contract::{
    Bind, CollectionEvent, ColumnSpec, Props as _, ReorderRule, SelectMode, ShowCollection as _,
    ShowContainer as _,
};
use craft_ui_contract::primitives::IconSpec;
use craft_ui_contract::runtime::env::Label;
use craft_ui_widgets::choice::Swatch;
use craft_ui_widgets::display::Icon as CraftIcon;
use craft_ui_widgets::list::{List, ListRow, RowEvent, TrailingFace, TrailingPart};
use craft_ui_widgets::popover::Popover;
use craft_ui_widgets::text::TextField;
use egui::{Color32, CornerRadius, Id, Painter, Rect, Stroke, StrokeKind, Ui};

use lc_canvas::theme::Tokens;
use lc_core::defs::EnumValueDef;

use super::tile_well::{resolve_tile_icon, EnumTileWell};
use super::types::{DeleteTarget, EnumViewState, CONTROL_HEIGHT};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::craft_workspace::{
    move_reordered_item, workspace_section_collapsible, WorkspaceSlotFn,
};
use crate::shared::ui::swatch::TileIconData;
use crate::shared::ui::tile_bounds::TileRect;
use crate::shared::ui::tile_picker::PickerTarget;

const COL_HANDLE: ColumnKey = ColumnKey::new("enum_val_handle");
const COL_TILE: ColumnKey = ColumnKey::new("enum_val_tile");
const COL_COLOR: ColumnKey = ColumnKey::new("enum_val_color");
const COL_NAME: ColumnKey = ColumnKey::new("enum_val_name");
const DELETE_PART: TrailingPart = TrailingPart::new(0);

/// Renders the collapsible `ENUM VALUES` section (`craft-ui` Section) and its reorderable value rows.
pub fn render_values(app: &mut ShellApp, ui: &mut Ui, state: &mut EnumViewState, enum_idx: usize) {
    let t = Tokens::get(ui.ctx());
    let current_enum_id = app.enum_draft[enum_idx].id;
    let val_count = app.enum_draft[enum_idx].values.len();
    let add_clicked = Cell::new(false);
    let mut values_open = state.values_open;

    let title = format!("ENUM VALUES ({val_count} DEFINED)");
    let t_controls = t;
    let controls: WorkspaceSlotFn<'_> = Box::new(|ui, _| {
        let add_btn = ui
            .add_sized(
                [110.0, CONTROL_HEIGHT],
                egui::Button::new(
                    egui::RichText::new("+ Add Value")
                        .size(12.0)
                        .strong()
                        .color(t_controls.invert_fg),
                )
                .fill(t_controls.accent)
                .corner_radius(CornerRadius::ZERO),
            )
            .on_hover_text("Add a new value to this enum");
        if !ui.is_sizing_pass() && add_btn.clicked() {
            add_clicked.set(true);
        }
    });

    workspace_section_collapsible(
        ui,
        "enum_values_section",
        &title,
        &mut values_open,
        Some(controls),
        |ui, _| {
            render_value_rows(app, ui, state, enum_idx, current_enum_id);
        },
    );

    state.values_open = values_open;

    if add_clicked.get() {
        let enum_def = &mut app.enum_draft[enum_idx];
        let next_num = enum_def.values.len() + 1;
        let new_id = format!("Value_{next_num}");

        let default_colors: [[u8; 4]; 6] = [
            [156, 163, 175, 255], // Gray
            [61, 214, 184, 255],  // Teal
            [45, 129, 255, 255],  // Blue
            [168, 85, 247, 255],  // Purple
            [255, 193, 77, 255],  // Amber
            [239, 68, 68, 255],   // Red
        ];
        let color = default_colors[(next_num - 1) % default_colors.len()];

        let new_val = EnumValueDef {
            id: new_id.clone(),
            name: new_id,
            color,
            tile: None,
        };

        enum_def.values.push(new_val);
        state.ensure_value_uids(enum_def.id, enum_def.values.len());
        app.enum_draft_revision += 1;
    }
}

struct EnumValueOrder<'a> {
    uids: &'a [u64],
    values: &'a [EnumValueDef],
}

impl DisplayOrder<u64> for EnumValueOrder<'_> {
    fn len(&self) -> usize {
        self.uids.len()
    }

    fn key(&self, at: usize) -> u64 {
        self.uids[at]
    }

    fn index_of(&self, key: &u64) -> Option<usize> {
        self.uids.iter().position(|uid| uid == key)
    }

    fn text(&self, at: usize) -> Option<Cow<'_, str>> {
        self.values.get(at).map(|v| Cow::Borrowed(v.id.as_str()))
    }
}

impl ItemSource<u64> for EnumValueOrder<'_> {}

struct RowRenderData {
    uid: u64,
    id_text: String,
    val_color: Color32,
    tile_data: Option<TileIconData>,
}

#[derive(Default)]
struct RowInteractions {
    tile_pick_uid: Option<u64>,
    tile_clear_uid: Option<u64>,
    swatch_toggle: Option<(u64, Rect)>,
    swatch_rects: HashMap<u64, Rect>,
    name_edits: Vec<(u64, String)>,
    border_overlays: Vec<(Color32, Rect, egui::LayerId)>,
}

fn render_value_rows(
    app: &mut ShellApp,
    ui: &mut Ui,
    state: &mut EnumViewState,
    enum_idx: usize,
    current_enum_id: lc_core::id::EnumDefId,
) {
    let val_count = app.enum_draft[enum_idx].values.len();
    let uids = state.ensure_value_uids(current_enum_id, val_count).to_vec();
    let enum_ts_id = app.enum_draft[enum_idx].tileset_id;
    let enum_values = &app.enum_draft[enum_idx].values;

    let rows: Vec<RowRenderData> = enum_values
        .iter()
        .zip(uids.iter().copied())
        .map(|(val, uid)| {
            let val_color =
                Color32::from_rgba_unmultiplied(val.color[0], val.color[1], val.color[2], 255);
            let ts_id = enum_ts_id.or_else(|| val.tile.map(|tile| tile.tileset_id));
            let tile_data = resolve_tile_icon(
                &app.project.defs,
                &*app.assets,
                &app.enum_value_tile_rects,
                ui,
                current_enum_id,
                val,
                ts_id,
            );
            RowRenderData {
                uid,
                id_text: val.id.clone(),
                val_color,
                tile_data,
            }
        })
        .collect();

    let interactions = Rc::new(RefCell::new(RowInteractions::default()));
    let sel_key_id = Id::unique(("enum_values_selected_uid", current_enum_id));
    let selected_uid = ui.ctx().data(|d| d.get_temp::<u64>(sel_key_id));
    let mut selection = selected_uid.map_or_else(Selection::default, Selection::single);

    let columns = vec![
        ColumnSpec::new(COL_HANDLE, "Move", ColumnWidth::Content),
        ColumnSpec::new(COL_TILE, "Tile", ColumnWidth::Content),
        ColumnSpec::new(COL_COLOR, "Color", ColumnWidth::Content),
        ColumnSpec::new(COL_NAME, "Identifier", ColumnWidth::fill(1.0)),
    ];

    let source = EnumValueOrder {
        uids: &uids,
        values: &app.enum_draft[enum_idx].values,
    };

    let reorder_locked = state.tag_editing_id.is_some() || state.tag_inline_new_active;
    let mut list = List::<u64>::new("Enum Values")
        .id_salt("enum_values_craft_list")
        .header(false)
        .natural_height(true)
        .empty("No enum values defined")
        .columns(columns)
        .select(SelectMode::Single)
        .selection(Bind::bound(&mut selection));

    if !reorder_locked {
        list = list.reorder(ReorderRule::new().keys(ReorderKeys::AltArrows));
    }

    let out = list.show_items(ui, &source, &mut |&uid, icx| {
        let Some(row_data) = rows.iter().find(|r| r.uid == uid) else {
            return ListRow::new("").state(icx.row.clone());
        };

        let srgba = Srgba::rgb(
            f32::from(row_data.val_color.r()) / 255.0,
            f32::from(row_data.val_color.g()) / 255.0,
            f32::from(row_data.val_color.b()) / 255.0,
        );
        let val_color = row_data.val_color;

        let int_tile = Rc::clone(&interactions);
        let int_swatch = Rc::clone(&interactions);
        let int_name = Rc::clone(&interactions);

        ListRow::new(row_data.id_text.clone())
            .cells(icx.cells())
            .state(icx.row.clone())
            .cell(COL_HANDLE, "")
            .cell_field(
                COL_HANDLE,
                CraftIcon::new(IconSpec::svg(IconId::new("dots-six-vertical"))),
                |_| {},
            )
            .cell(COL_TILE, "")
            .cell_field(
                COL_TILE,
                EnumTileWell::new(row_data.tile_data, &row_data.id_text),
                move |tile_out| {
                    let mut st = int_tile.borrow_mut();
                    if tile_out.secondary_clicked {
                        st.tile_clear_uid = Some(uid);
                    } else if tile_out.clicked {
                        st.tile_pick_uid = Some(uid);
                    }
                },
            )
            .cell(COL_COLOR, "")
            .cell_field(
                COL_COLOR,
                Swatch::new(format!("Color for {}", row_data.id_text), srgba),
                move |sw_out| {
                    let mut st = int_swatch.borrow_mut();
                    st.swatch_rects.insert(uid, sw_out.response.rect);
                    if sw_out.clicked {
                        st.swatch_toggle = Some((uid, sw_out.response.rect));
                    }
                },
            )
            .cell_field(
                COL_NAME,
                TextField::new(
                    format!("Identifier for {}", row_data.id_text),
                    Bind::given(row_data.id_text.clone()),
                )
                .placeholder("Value Identifier"),
                move |tf_out| {
                    let mut st = int_name.borrow_mut();
                    st.border_overlays.push((
                        val_color,
                        tf_out.response.rect,
                        tf_out.response.layer_id,
                    ));
                    for ev in tf_out.events {
                        if let EditEvent::Update { value, .. }
                        | EditEvent::Commit { after: value, .. }
                        | EditEvent::Set { after: value, .. } = ev
                        {
                            st.name_edits.push((uid, value));
                        }
                    }
                },
            )
            .trailing_part(
                DELETE_PART,
                TrailingFace::Icon(IconSpec::svg(IconId::new("trash"))),
                "Delete value",
            )
    });

    if let Some(lead) = selection.lead {
        ui.ctx().data_mut(|d| d.insert_temp(sel_key_id, lead));
    } else {
        ui.ctx().data_mut(|d| d.remove::<u64>(sel_key_id));
    }

    let interactions = interactions.take();
    for (border_color, rect, layer_id) in interactions.border_overlays {
        Painter::new(ui.ctx().clone(), layer_id, rect).rect_stroke(
            rect,
            CornerRadius::ZERO,
            Stroke::new(1.5, border_color),
            StrokeKind::Inside,
        );
    }

    // Apply row text edits
    for (uid, new_name) in interactions.name_edits {
        if let Some(idx) = uids.iter().position(|&u| u == uid) {
            if let Some(val_mut) = app.enum_draft[enum_idx].values.get_mut(idx) {
                if val_mut.id != new_name {
                    val_mut.id = new_name.clone();
                    val_mut.name = new_name;
                    app.enum_draft_revision += 1;
                }
            }
        }
    }

    // Apply tile clear or open TilePicker
    if let Some(uid) = interactions.tile_clear_uid {
        if let Some(idx) = uids.iter().position(|&u| u == uid) {
            let val_mut = &mut app.enum_draft[enum_idx].values[idx];
            if val_mut.tile.is_some() {
                let val_id = val_mut.id.clone();
                val_mut.tile = None;
                app.enum_value_tile_rects.remove(&(current_enum_id, val_id));
                app.enum_draft_revision += 1;
            }
        }
    } else if let Some(uid) = interactions.tile_pick_uid {
        if let Some(idx) = uids.iter().position(|&u| u == uid) {
            let enum_def = &app.enum_draft[enum_idx];
            let val = &enum_def.values[idx];
            let active_ts = enum_def
                .tileset_id
                .or_else(|| val.tile.map(|t| t.tileset_id));
            let current_rect = app
                .enum_value_tile_rects
                .get(&(current_enum_id, val.id.clone()))
                .copied()
                .or_else(|| {
                    val.tile
                        .map(|t| TileRect::single(t.tile_id % 16, t.tile_id / 16))
                });
            state.tile_picker.open_target(
                Some(PickerTarget {
                    enum_id: current_enum_id,
                    value_id: val.id.clone(),
                }),
                active_ts,
                current_rect,
            );
        }
    }

    // Toggle & show color picker popover for clicked swatch
    if let Some((uid, _)) = interactions.swatch_toggle {
        state.color_picker_uid = if state.color_picker_uid == Some(uid) {
            None
        } else {
            Some(uid)
        };
    }

    if let Some(uid) = state.color_picker_uid {
        if let (Some(idx), Some(&anchor_rect)) = (
            uids.iter().position(|&u| u == uid),
            interactions.swatch_rects.get(&uid),
        ) {
            let mut open = true;
            let raw_c = app.enum_draft[enum_idx].values[idx].color;
            let mut egui_color = Color32::from_rgba_unmultiplied(raw_c[0], raw_c[1], raw_c[2], 255);
            let mut changed = false;

            Popover::new(Label::from("Enum Value Color"), Bind::bound(&mut open))
                .id_salt("enum_value_color_popover")
                .overlay(|ov| ov.anchor(Anchor::Rect(anchor_rect)))
                .show(ui, |ui, _| {
                    ui.spacing_mut().slider_width = 180.0;
                    if egui::color_picker::color_picker_color32(
                        ui,
                        &mut egui_color,
                        egui::color_picker::Alpha::Opaque,
                    ) {
                        changed = true;
                    }
                });

            if changed {
                app.enum_draft[enum_idx].values[idx].color =
                    [egui_color.r(), egui_color.g(), egui_color.b(), 255];
                app.enum_draft_revision += 1;
            }
            if !open {
                state.color_picker_uid = None;
            }
        } else {
            state.color_picker_uid = None;
        }
    }

    // Process List events: Reorder (drag drop & Alt+Arrows) and Delete button
    for event in &out.events {
        match event {
            CollectionEvent::Reorder(
                EditEvent::Set { after: mv, .. } | EditEvent::Commit { after: mv, .. },
            ) => {
                if let Some(from) = uids.iter().position(|&u| u == mv.key) {
                    let enum_def = &mut app.enum_draft[enum_idx];
                    if move_reordered_item(&mut enum_def.values, from, mv.to) {
                        if let Some(uid_vec) = state.value_uids.get_mut(&current_enum_id) {
                            move_reordered_item(uid_vec, from, mv.to);
                        }
                        app.enum_draft_revision += 1;
                    }
                }
            }
            CollectionEvent::Item(uid, RowEvent::Trailing { part, .. }) if *part == DELETE_PART => {
                if let Some(idx) = uids.iter().position(|&u| u == *uid) {
                    let val_id = app.enum_draft[enum_idx].values[idx].id.clone();
                    state.pending_delete = Some(DeleteTarget::EnumValue {
                        enum_id: current_enum_id,
                        val_id: val_id.clone(),
                        name: val_id,
                    });
                }
            }
            _ => {}
        }
    }
}
