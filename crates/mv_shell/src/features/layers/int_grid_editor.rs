//! `INTGRID SETTINGS` section matching LDtk Screenshot 6 (`Values interface icons`, framed `Grid values`, tile icons, groups, and Auto-layer bindings).

use egui::{pos2, vec2, Button, Color32, ComboBox, CornerRadius, Id, Rect, RichText, Stroke, Ui};
use mv_canvas::icons::Icon;
use mv_canvas::theme::Tokens;
use mv_core::auto_rules::IntGridValueGroupDef;
use mv_core::defs::{IntGridValueDef, LayerDef, TilesetRect};
use mv_feature_layers::{next_int_grid_value_id, UpdateLayerDefCommand};
use mv_ui_api::AssetService;

use super::attributes_card::attr_row;
use super::auto_tile_rule_card::configure_tile_picker;
use super::state::LayerViewState;
use super::type_settings_card::render_layer_ops_modals;
use super::visuals_card::render_autolayer_bindings;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::icon_button::{icon_button, IconButtonStyle};
use crate::shared::ui::reorder_list::{reorder_list, ListItem};
use crate::shared::ui::reorder_row::{GhostPreview, Slot as BodySlot, Trailing, ROW_LAYOUT_VALUES};
use crate::shared::ui::section_container::SectionContainer;
use crate::shared::ui::swatch::{color_swatch, tile_icon_button, TileIconData};
use crate::shared::ui::text_field::{text_field, FieldOutline, FieldStyle};
use crate::shared::ui::tile_picker::{TilePickerEvent, TilesetData};
use crate::shared::ui::workspace_metrics::{CONTROL_HEIGHT_COMPACT, CONTROL_HEIGHT_FORM};

const INTGRID_PALETTE: [[u8; 4]; 6] = [
    [96, 165, 250, 255],
    [240, 160, 60, 255],
    [148, 200, 120, 255],
    [239, 68, 68, 255],
    [168, 85, 247, 255],
    [61, 214, 184, 255],
];

/// Resolves a [`TilesetRect`] into a [`TileIconData`] texture + UV rect for swatches.
pub(crate) fn resolve_tile_icon_data(
    app: &ShellApp,
    ctx: &egui::Context,
    rect: Option<TilesetRect>,
) -> Option<TileIconData> {
    let r = rect?;
    let ts = app.project.defs.tileset(r.tileset_id)?;
    let tex = app.assets.load_texture(ctx, &ts.path).ok()?;
    let sz = tex.size_vec2();
    if sz.x <= 0.0 || sz.y <= 0.0 {
        return None;
    }
    let uv = Rect::from_min_max(
        pos2(r.x as f32 / sz.x, r.y as f32 / sz.y),
        pos2((r.x + r.w) as f32 / sz.x, (r.y + r.h) as f32 / sz.y),
    );
    Some(TileIconData::new(tex.id(), uv))
}

/// Renders the always-enabled multi-tileset picker button for `Values interface icons`.
fn render_icons_tilesets_button(
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
) {
    let count = def.effective_int_grid_icons_tileset_ids().len();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if mv_canvas::widgets::button_sized(
            ui,
            "Select Tilesets",
            mv_canvas::widgets::ButtonKind::Secondary,
            true,
            vec2(124.0, CONTROL_HEIGHT_COMPACT),
        )
        .clicked()
        {
            state.intgrid_icons_tileset_modal = Some(def.id);
            state.intgrid_icons_tileset_search.clear();
        }
        ui.label(
            RichText::new(format!("({count})"))
                .size(11.5)
                .color(t.muted),
        );
    });
}

/// Explicitly configured interface-icon tilesets (no layer fallback).
fn explicit_icons_tileset_ids(def: &LayerDef) -> Vec<mv_core::id::TilesetDefId> {
    let mut out = Vec::new();
    if let Some(id) = def.int_grid_icons_tileset_id {
        out.push(id);
    }
    for &id in &def.int_grid_icons_tileset_ids {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// Renders the `Select Tilesets` dialog used by `Values interface icons`.
fn render_intgrid_icons_tileset_modal(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
) {
    let Some(layer_id) = state.intgrid_icons_tileset_modal else {
        return;
    };
    let Some(def) = app.project.defs.layer(layer_id).cloned() else {
        state.intgrid_icons_tileset_modal = None;
        return;
    };

    let screen_rect = ui.ctx().content_rect();
    egui::Area::new(egui::Id::new("intgrid_icons_tileset_backdrop"))
        .order(egui::Order::Middle)
        .fade_in(false)
        .fixed_pos(screen_rect.min)
        .show(ui.ctx(), |ui| {
            let (_, bg_resp) =
                ui.allocate_exact_size(screen_rect.size(), egui::Sense::click_and_drag());
            ui.painter().rect_filled(
                bg_resp.rect,
                CornerRadius::ZERO,
                egui::Color32::from_black_alpha(150),
            );
        });

    let mut draft = def.clone();
    let mut changed = false;
    let mut close_clicked = false;

    egui::Area::new(egui::Id::new("intgrid_icons_tileset_dialog"))
        .order(egui::Order::Foreground)
        .fade_in(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ui.ctx(), |ui| {
            crate::shared::ui::modal::dialog_shell_with_header(
                ui,
                t,
                440.0,
                &format!("VALUES INTERFACE ICONS — {}", def.name),
                |ui| {
                    close_clicked = ui
                        .add(
                            egui::Button::new(
                                mv_canvas::icons::Icon::Close.rich(ui.ctx(), 13.0, t.ink),
                            )
                            .fill(egui::Color32::TRANSPARENT)
                            .stroke(egui::Stroke::NONE),
                        )
                        .on_hover_text("Close")
                        .clicked();
                },
                |ui| {
                    ui.set_height(348.0);
                    crate::shared::ui::split_panel::lock_panel_content_width(ui, |ui| {
                        let explicit = explicit_icons_tileset_ids(&draft);
                        let list_w = ui.available_width().max(220.0);
                        let list_h = (ui.available_height() - 76.0).max(140.0);

                        ui.label(
                            RichText::new("TILESETS (check to enable for interface icons)")
                                .size(11.0)
                                .strong()
                                .color(t.accent_ink),
                        );
                        ui.add_space(4.0);
                        ui.add(
                            egui::TextEdit::singleline(&mut state.intgrid_icons_tileset_search)
                                .hint_text("Search tilesets...")
                                .desired_width(list_w),
                        );
                        ui.add_space(6.0);

                        let query = state.intgrid_icons_tileset_search.trim().to_lowercase();
                        egui::Frame::new()
                            .fill(t.canvas)
                            .stroke(t.hairline())
                            .corner_radius(CornerRadius::ZERO)
                            .inner_margin(egui::Margin::same(6))
                            .show(ui, |ui| {
                                ui.set_width((list_w - 14.0).max(200.0));
                                ui.set_min_height(list_h);
                                egui::ScrollArea::vertical()
                                    .id_salt("intgrid_icons_ts_scroll")
                                    .max_height(list_h)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        let mut any = false;
                                        for ts in app.project.defs.atlas_tilesets() {
                                            if !query.is_empty()
                                                && !ts.name.to_lowercase().contains(&query)
                                            {
                                                continue;
                                            }
                                            any = true;
                                            let already = explicit.contains(&ts.id);
                                            let is_default = explicit.first() == Some(&ts.id);
                                            let mut marked = already;
                                            egui::Frame::new()
                                                .fill(t.sunken)
                                                .stroke(if already {
                                                    egui::Stroke::new(1.0, t.accent)
                                                } else {
                                                    t.hairline()
                                                })
                                                .corner_radius(CornerRadius::ZERO)
                                                .inner_margin(egui::Margin::symmetric(8, 6))
                                                .show(ui, |ui| {
                                                    ui.set_width(ui.available_width());
                                                    ui.horizontal(|ui| {
                                                        let name_color = if already {
                                                            t.ink_strong
                                                        } else {
                                                            t.muted
                                                        };
                                                        if ui
                                                            .checkbox(
                                                                &mut marked,
                                                                RichText::new(&ts.name)
                                                                    .size(11.5)
                                                                    .strong()
                                                                    .color(name_color),
                                                            )
                                                            .changed()
                                                        {
                                                            if marked {
                                                                draft.add_int_grid_icons_tileset(
                                                                    ts.id,
                                                                );
                                                            } else {
                                                                draft
                                                                    .remove_int_grid_icons_tileset(
                                                                        ts.id,
                                                                    );
                                                            }
                                                            changed = true;
                                                        }
                                                        ui.with_layout(
                                                            egui::Layout::right_to_left(
                                                                egui::Align::Center,
                                                            ),
                                                            |ui| {
                                                                let meta = if is_default {
                                                                    format!(
                                                                        "DEFAULT • {}×{}px",
                                                                        ts.tile_size.x,
                                                                        ts.tile_size.y
                                                                    )
                                                                } else {
                                                                    format!(
                                                                        "{}×{}px",
                                                                        ts.tile_size.x,
                                                                        ts.tile_size.y
                                                                    )
                                                                };
                                                                ui.label(
                                                                    RichText::new(meta)
                                                                        .size(10.5)
                                                                        .color(t.muted),
                                                                );
                                                            },
                                                        );
                                                    });
                                                });
                                            ui.add_space(4.0);
                                        }
                                        if !any {
                                            ui.label(
                                                RichText::new("No matching tilesets.")
                                                    .size(11.0)
                                                    .color(t.muted),
                                            );
                                        }
                                    });
                            });

                        ui.add_space(10.0);
                        ui.label(
                            RichText::new(
                                "Checked tilesets appear in the tile picker for IntGrid value icons. With none checked, the layer's own tilesets are used.",
                            )
                            .size(10.5)
                            .color(t.muted),
                        );
                        ui.add_space(8.0);
                        let done_btn =
                            egui::Button::new(RichText::new("Done").size(11.5).strong().color(t.invert_fg))
                                .fill(t.accent)
                                .corner_radius(CornerRadius::ZERO);
                        if ui
                            .add_sized([ui.available_width(), 26.0], done_btn)
                            .clicked()
                        {
                            state.intgrid_icons_tileset_modal = None;
                        }
                    });
                },
            );
        });

    if changed && draft != def {
        let stroke = def.id.0.wrapping_add(0x4C59_5206);
        app.execute_command(Box::new(UpdateLayerDefCommand::with_stroke(draft, stroke)));
    }

    if close_clicked || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.intgrid_icons_tileset_modal = None;
    }
}

/// Renders Section 3 (`INTGRID SETTINGS`) for an `IntGrid` layer definition.
pub fn render_intgrid_settings_section(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
) {
    let mut draft = def.clone();
    let mut changed = false;
    let mut add_clicked = false;
    let mut add_group_clicked = false;
    let mut collapse = state.collapse_kind_config;

    SectionContainer::new("INTGRID SETTINGS")
        .use_toggle_collapse(true)
        .show(
            ui,
            t,
            &mut collapse,
            |_| {},
            |ui| {
                // 1. Values interface icons tilesets (multi-tileset, always enabled)
                attr_row(ui, t, "Values interface icons", |ui| {
                    render_icons_tilesets_button(ui, t, state, &draft);
                });
                ui.add_space(6.0);

                // 2. Framed Grid values table (LDtk Screenshot 6)
                let icon_ts_ids = draft.effective_int_grid_icons_tileset_ids();
                attr_row(ui, t, "Grid values", |ui| {
                    egui::Frame::new()
                        .fill(t.canvas)
                        .stroke(t.hairline())
                        .corner_radius(CornerRadius::ZERO)
                        .inner_margin(egui::Margin::same(6))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(ui.available_width());
                                render_grid_values_inner(
                                    app,
                                    ui,
                                    t,
                                    state,
                                    def,
                                    &mut draft,
                                    &mut changed,
                                    &mut add_clicked,
                                    &mut add_group_clicked,
                                    &icon_ts_ids,
                                );
                            });
                        });
                });
                ui.add_space(8.0);
                render_autolayer_bindings(app, ui, t, state, &mut draft, &mut changed, false);
            },
        );
    state.collapse_kind_config = collapse;

    if add_group_clicked {
        let next_uid = draft
            .int_grid_value_groups
            .iter()
            .map(|g| g.uid)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let color = INTGRID_PALETTE[(next_uid as usize) % INTGRID_PALETTE.len()];
        let mut grp = IntGridValueGroupDef::new(next_uid, format!("Group_{next_uid}"));
        grp.color = Some(color);
        draft.int_grid_value_groups.push(grp);
        changed = true;
    }

    if add_clicked {
        let next_val = next_int_grid_value_id(&draft.int_grid_values);
        let color = INTGRID_PALETTE[((next_val - 1) as usize) % INTGRID_PALETTE.len()];
        draft.int_grid_values.push(IntGridValueDef {
            value: next_val,
            name: format!("Value_{next_val}"),
            color,
            ..Default::default()
        });
        changed = true;
    }

    if changed && draft != *def {
        let stroke = def.id.0.wrapping_add(0x4C59_5205);
        app.execute_command(Box::new(UpdateLayerDefCommand::with_stroke(draft, stroke)));
    }

    render_intgrid_tile_picker(app, ui, state, def);
    render_intgrid_icons_tileset_modal(app, ui, t, state);
    render_layer_ops_modals(app, ui, state, def);
}

#[allow(clippy::too_many_arguments)]
fn render_grid_values_inner(
    app: &ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    draft: &mut LayerDef,
    changed: &mut bool,
    add_clicked: &mut bool,
    add_group_clicked: &mut bool,
    icon_ts_ids: &[mv_core::id::TilesetDefId],
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        // Match the 32x32 delete button used by each IntGrid value row.
        let button_h = CONTROL_HEIGHT_FORM;
        ui.spacing_mut().interact_size = egui::vec2(0.0, button_h);
        let folder_w = button_h;
        let plus_w = (ui.available_width() - folder_w - 6.0).max(80.0);
        let top_plus = Button::new(Icon::Add.rich(ui.ctx(), 14.0, t.ink_strong))
            .fill(t.sunken)
            .stroke(t.hairline())
            .corner_radius(CornerRadius::ZERO)
            .min_size(egui::vec2(plus_w, button_h));
        if ui
            .add_sized([plus_w, button_h], top_plus)
            .on_hover_text("Add IntGrid value")
            .clicked()
        {
            *add_clicked = true;
        }
        if icon_button(ui, Icon::Folder, folder_w, IconButtonStyle::bordered())
            .on_hover_text("Create IntGrid value group")
            .clicked()
        {
            *add_group_clicked = true;
        }
    });

    if !draft.int_grid_value_groups.is_empty() {
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let mut remove_group_uid: Option<u32> = None;
            for grp in &mut draft.int_grid_value_groups {
                let gcol = grp
                    .color
                    .map(|c| Color32::from_rgba_unmultiplied(c[0], c[1], c[2], 255))
                    .unwrap_or(t.accent);
                egui::Frame::new()
                    .fill(t.sunken)
                    .stroke(Stroke::new(1.0, gcol.gamma_multiply(0.6)))
                    .corner_radius(CornerRadius::same(3))
                    .inner_margin(egui::Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let mut c = gcol;
                            if color_swatch(
                                ui,
                                Id::new(("intgrid_grp_col", def.id, grp.uid)),
                                &mut c,
                            )
                            .changed()
                            {
                                grp.color = Some([c.r(), c.g(), c.b(), 255]);
                                *changed = true;
                            }
                            if ui
                                .add(egui::TextEdit::singleline(&mut grp.name).desired_width(78.0))
                                .changed()
                            {
                                *changed = true;
                            }
                            if ui.small_button("×").clicked() {
                                remove_group_uid = Some(grp.uid);
                            }
                        });
                    });
            }
            if let Some(uid) = remove_group_uid {
                draft.int_grid_value_groups.retain(|g| g.uid != uid);
                for v in &mut draft.int_grid_values {
                    if v.group_uid == Some(uid) {
                        v.group_uid = None;
                    }
                }
                *changed = true;
            }
        });
    }

    ui.add_space(6.0);

    if draft.int_grid_values.is_empty() {
        ui.label(
            RichText::new("No IntGrid values defined yet.")
                .size(11.5)
                .color(t.muted),
        );
    } else {
        let group_snapshot = draft.int_grid_value_groups.clone();
        let icon_previews: Vec<Option<TileIconData>> = draft
            .int_grid_values
            .iter()
            .map(|v| resolve_tile_icon_data(app, ui.ctx(), v.tile))
            .collect();

        let list_items: Vec<ListItem> = draft
            .int_grid_values
            .iter()
            .map(|val| {
                let col =
                    Color32::from_rgba_unmultiplied(val.color[0], val.color[1], val.color[2], 255);
                let mut ghost = GhostPreview::new(&val.name);
                ghost.color = Some(col);
                let item = ListItem::new(("intgrid_val", def.id, val.value), ghost);
                let item = if group_snapshot.is_empty() {
                    item.with_slots([
                        BodySlot::Fixed(40.0),
                        BodySlot::Fixed(CONTROL_HEIGHT_FORM),
                        BodySlot::Fixed(CONTROL_HEIGHT_FORM),
                        BodySlot::Flex,
                    ])
                } else {
                    item.with_slots([
                        BodySlot::Fixed(40.0),
                        BodySlot::Fixed(CONTROL_HEIGHT_FORM),
                        BodySlot::Fixed(CONTROL_HEIGHT_FORM),
                        BodySlot::Flex,
                        BodySlot::Fixed(96.0),
                    ])
                };
                item.trailing(Trailing::Delete {
                    tooltip: Some("Delete IntGrid value".to_string()),
                    disabled_reason: None,
                })
            })
            .collect();

        let mut open_tile_idx: Option<usize> = None;
        let events = reorder_list(
            ui,
            &mut state.intgrid_drag,
            &list_items,
            ROW_LAYOUT_VALUES,
            |ui, idx, body| {
                let Some(val) = draft.int_grid_values.get_mut(idx) else {
                    return;
                };
                let val_color =
                    Color32::from_rgba_unmultiplied(val.color[0], val.color[1], val.color[2], 255);

                // Slot 0: Value number badge
                body.slot(ui, 0, |ui| {
                    let (badge_rect, _) = ui
                        .allocate_exact_size(vec2(40.0, CONTROL_HEIGHT_FORM), egui::Sense::hover());
                    if ui.is_rect_visible(badge_rect) {
                        let p = ui.painter();
                        p.rect_filled(
                            badge_rect,
                            CornerRadius::same(3),
                            val_color.gamma_multiply(0.18),
                        );
                        p.rect_stroke(
                            badge_rect,
                            CornerRadius::same(3),
                            Stroke::new(1.0, val_color.gamma_multiply(0.65)),
                            egui::StrokeKind::Inside,
                        );
                        p.text(
                            badge_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            format!("{}", val.value),
                            egui::FontId::monospace(11.5),
                            t.ink_strong,
                        );
                    }
                });

                // Slot 1: Color swatch
                body.slot(ui, 1, |ui| {
                    let mut col = val_color;
                    if color_swatch(ui, Id::new(("intgrid_swatch", def.id, val.value)), &mut col)
                        .changed()
                    {
                        val.color = [col.r(), col.g(), col.b(), 255];
                        *changed = true;
                    }
                });

                // Slot 2: Interface tile icon button
                body.slot(ui, 2, |ui| {
                    let preview = icon_previews.get(idx).copied().flatten();
                    let resp = tile_icon_button(ui, preview);
                    if resp.clicked() {
                        open_tile_idx = Some(idx);
                    } else if resp.secondary_clicked() && val.tile.is_some() {
                        val.tile = None;
                        *changed = true;
                    }
                });

                // Slot 3: Value name field tinted with value color
                body.slot(ui, 3, |ui| {
                    let mut name_buf = val.name.clone();
                    let style = FieldStyle::default()
                        .with_hint("IntGrid value name")
                        .with_outline_preset(FieldOutline::Color(val_color));
                    if text_field(ui, &mut name_buf, style).changed {
                        val.name = name_buf;
                        *changed = true;
                    }
                });

                // Optional Slot 4: Group assignment
                if !group_snapshot.is_empty() {
                    body.slot(ui, 4, |ui| {
                        let grp_label = val
                            .group_uid
                            .and_then(|uid| group_snapshot.iter().find(|g| g.uid == uid))
                            .map(|g| g.name.as_str())
                            .unwrap_or("No group");
                        ComboBox::from_id_salt(("intgrid_val_grp", def.id, val.value))
                            .selected_text(grp_label)
                            .width(92.0)
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(val.group_uid.is_none(), "No group")
                                    .clicked()
                                {
                                    val.group_uid = None;
                                    *changed = true;
                                }
                                for g in &group_snapshot {
                                    if ui
                                        .selectable_label(val.group_uid == Some(g.uid), &g.name)
                                        .clicked()
                                    {
                                        val.group_uid = Some(g.uid);
                                        *changed = true;
                                    }
                                }
                            });
                    });
                }
            },
        );

        if let Some(idx) = open_tile_idx {
            let current_ts = draft
                .int_grid_values
                .get(idx)
                .and_then(|v| v.tile)
                .map(|tile| tile.tileset_id);
            if let Some(picker) = configure_tile_picker(
                app,
                icon_ts_ids,
                icon_ts_ids.first().copied(),
                current_ts,
                None,
            ) {
                state.intgrid_tile_picker = Some((def.id, idx, picker));
            }
        }

        if let Some((from, to)) = events.moved {
            if from < draft.int_grid_values.len() && to < draft.int_grid_values.len() && from != to
            {
                let moved = draft.int_grid_values.remove(from);
                draft.int_grid_values.insert(to, moved);
                *changed = true;
            }
        }

        if let Some(idx) = events.delete_requested {
            if idx < draft.int_grid_values.len() {
                draft.int_grid_values.remove(idx);
                *changed = true;
            }
        }
    }

    ui.add_space(6.0);
    let bottom_plus = Button::new(Icon::Add.rich(ui.ctx(), 14.0, t.invert_fg))
        .fill(t.accent)
        .corner_radius(CornerRadius::ZERO);
    if ui
        .add_sized(
            [ui.available_width().max(80.0), CONTROL_HEIGHT_COMPACT],
            bottom_plus,
        )
        .on_hover_text("Add IntGrid value")
        .clicked()
    {
        *add_clicked = true;
    }
}

fn render_intgrid_tile_picker(
    app: &mut ShellApp,
    ui: &mut Ui,
    state: &mut LayerViewState,
    def: &LayerDef,
) {
    let Some((layer_id, val_idx, mut picker)) = state.intgrid_tile_picker.take() else {
        return;
    };
    if layer_id != def.id {
        return;
    }
    let Some(ts_id) = picker.tileset_id else {
        return;
    };
    let Some(ts) = app.project.defs.tileset(ts_id).cloned() else {
        return;
    };
    let ts_data = TilesetData::from(&ts);
    let current_sel = picker.selected_tile_rect;
    let mut keep_open = true;

    picker.set_project_root(app.project_path.as_deref().and_then(|p| p.parent()));
    match picker.show(ui.ctx(), &ts_data, current_sel) {
        TilePickerEvent::Selected(rect) => {
            if let Some(val) = def.int_grid_values.get(val_idx) {
                let mut draft = def.clone();
                if let Some(slot) = draft.int_grid_values.get_mut(val_idx) {
                    let tw = ts.tile_size.x.max(1);
                    let th = ts.tile_size.y.max(1);
                    let px = ts.padding + rect.col * (tw + ts.spacing);
                    let py = ts.padding + rect.row * (th + ts.spacing);
                    slot.tile = Some(TilesetRect::new(
                        ts_id,
                        px,
                        py,
                        tw * rect.w.max(1),
                        th * rect.h.max(1),
                    ));
                    let _ = val;
                    app.execute_command(Box::new(UpdateLayerDefCommand::new(draft)));
                }
            }
            keep_open = false;
        }
        TilePickerEvent::Closed => keep_open = false,
        TilePickerEvent::None | TilePickerEvent::SecondaryClicked(_) => {}
    }

    if keep_open && picker.is_open {
        state.intgrid_tile_picker = Some((layer_id, val_idx, picker));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::epaint::ClippedShape;
    use egui::{Context, Pos2, RawInput};
    use mv_core::defs::{IntGridValueDef, TilesetDef};
    use mv_core::id::{LayerDefId, TilesetDefId};
    use mv_core::layer::LayerKind;

    use crate::shared::ui::workspace_metrics::{FORM_LABEL_COL_W, FORM_LABEL_MAX_ROWS};

    fn clickable_button_rects(shapes: &[ClippedShape]) -> Vec<Rect> {
        fn walk(shape: &egui::Shape, out: &mut Vec<Rect>) {
            match shape {
                egui::Shape::Rect(r)
                    if (r.rect.width() - 124.0).abs() < 0.5
                        && (r.rect.height() - CONTROL_HEIGHT_COMPACT).abs() < 0.5 =>
                {
                    out.push(r.rect);
                }
                egui::Shape::Vec(v) => {
                    for child in v {
                        walk(child, out);
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for s in shapes {
            walk(&s.shape, &mut out);
        }
        out.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
        out
    }

    fn run_section_shapes(
        ctx: &Context,
        app: &mut ShellApp,
        state: &mut LayerViewState,
        def: &LayerDef,
        events: Vec<egui::Event>,
    ) -> (Vec<egui::epaint::TextShape>, Vec<Rect>) {
        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    Pos2::ZERO,
                    egui::vec2(900.0, 700.0),
                )),
                events,
                ..Default::default()
            },
            |ui| {
                let t = Tokens::get(ui.ctx());
                render_intgrid_settings_section(app, ui, &t, state, def);
            },
        );
        out.textures_delta.clear();
        let mut texts = Vec::new();
        fn walk(shape: &egui::Shape, out: &mut Vec<egui::epaint::TextShape>) {
            match shape {
                egui::Shape::Text(t) => out.push(t.clone()),
                egui::Shape::Vec(v) => {
                    for child in v {
                        walk(child, out);
                    }
                }
                _ => {}
            }
        }
        for s in &out.shapes {
            walk(&s.shape, &mut texts);
        }
        (texts, clickable_button_rects(&out.shapes))
    }

    fn run_section(
        ctx: &Context,
        app: &mut ShellApp,
        state: &mut LayerViewState,
        def: &LayerDef,
        events: Vec<egui::Event>,
    ) -> (Vec<String>, Vec<Rect>) {
        let (shapes, buttons) = run_section_shapes(ctx, app, state, def, events);
        (
            shapes
                .into_iter()
                .map(|t| t.galley.text().to_string())
                .collect(),
            buttons,
        )
    }

    fn fresh_ctx() -> Context {
        let ctx = Context::default();
        mv_canvas::theme::install_fonts(&ctx);
        mv_canvas::theme::apply(&ctx, mv_canvas::theme::ThemeChoice::Dark);
        ctx
    }

    fn test_app_with_tilesets() -> (ShellApp, LayerDef) {
        let mut app = ShellApp::default();
        for (id, name) in [(TilesetDefId(1), "Terrain"), (TilesetDefId(2), "Props")] {
            let ts = TilesetDef {
                id,
                name: name.to_string(),
                path: format!("{name}.png"),
                ..Default::default()
            };
            app.project.defs.tilesets.push(ts);
        }
        let mut def = LayerDef::new(LayerDefId(1), "Collisions", LayerKind::IntGrid);
        def.int_grid_values.push(IntGridValueDef {
            value: 1,
            name: "Solid".to_string(),
            color: [255, 0, 0, 255],
            ..Default::default()
        });
        app.project.defs.layers.push(def.clone());
        (app, def)
    }

    #[test]
    fn icons_row_uses_always_enabled_select_tilesets_button() {
        let ctx = fresh_ctx();
        let (mut app, def) = test_app_with_tilesets();
        let mut state = LayerViewState::default();
        let (texts, buttons) = run_section(&ctx, &mut app, &mut state, &def, Vec::new());

        assert!(texts.iter().any(|t| t == "Values interface icons"));
        assert!(
            texts.iter().any(|t| t == "SELECT TILESETS"),
            "the icons control must stay an enabled multi-select button, got {texts:?}"
        );
        assert!(texts.iter().any(|t| t == "(0)"));
        assert!(
            !buttons.is_empty(),
            "the Select Tilesets button must be allocated and clickable"
        );
    }

    #[test]
    fn long_icons_label_wraps_without_overlapping_select_tilesets_button() {
        let ctx = fresh_ctx();
        let (mut app, def) = test_app_with_tilesets();
        let mut state = LayerViewState::default();
        let (texts, buttons) = run_section_shapes(&ctx, &mut app, &mut state, &def, Vec::new());
        let label = texts
            .iter()
            .find(|t| t.galley.text() == "Values interface icons")
            .expect("the Values interface icons label must render");
        let label_rect = Rect::from_min_size(label.pos, label.galley.size());
        let button = buttons
            .first()
            .copied()
            .expect("the Select Tilesets button must exist");

        assert!(
            label.galley.rows.len() <= FORM_LABEL_MAX_ROWS,
            "label must stay within the two-row limit"
        );
        assert!(
            !label.galley.elided,
            "the audited label should be fully readable"
        );
        assert!(
            label_rect.width() <= FORM_LABEL_COL_W + 0.5,
            "label width {} exceeds the label column",
            label_rect.width()
        );
        assert!(
            !label_rect.intersects(button),
            "wrapped label {label_rect:?} must not overlap the button {button:?}"
        );
        assert!(
            button.min.x >= label_rect.min.x + FORM_LABEL_COL_W - 0.5,
            "the control must still start after the fixed label column"
        );
    }

    #[test]
    fn clicking_icons_select_tilesets_opens_the_modal() {
        let ctx = fresh_ctx();
        let (mut app, def) = test_app_with_tilesets();
        let mut state = LayerViewState {
            intgrid_icons_tileset_search: "stale".to_string(),
            ..Default::default()
        };

        let (_, buttons) = run_section(&ctx, &mut app, &mut state, &def, Vec::new());
        let icons_btn = buttons
            .first()
            .copied()
            .expect("icons Select Tilesets button must exist");
        let pos = icons_btn.center();

        for pressed in [true, false] {
            run_section(
                &ctx,
                &mut app,
                &mut state,
                &def,
                vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
            );
        }

        assert_eq!(state.intgrid_icons_tileset_modal, Some(def.id));
        assert!(
            state.intgrid_icons_tileset_search.is_empty(),
            "opening the dialog must reset the search query"
        );
    }

    #[test]
    fn opened_tile_picker_offers_tileset_combo() {
        let (app, def) = test_app_with_tilesets();
        let icon_ids = def.effective_int_grid_icons_tileset_ids();
        let picker = configure_tile_picker(&app, &icon_ids, icon_ids.first().copied(), None, None)
            .expect("a picker must open even without bound icon tilesets");

        assert_eq!(picker.tileset_id, Some(TilesetDefId(1)));
        assert!(picker.available_tilesets.is_empty());
        assert!(
            picker
                .project_tilesets
                .iter()
                .any(|(id, _)| *id == TilesetDefId(1))
                && picker
                    .project_tilesets
                    .iter()
                    .any(|(id, _)| *id == TilesetDefId(2)),
            "every project tileset must be reachable from the picker combo"
        );
    }

    #[test]
    fn icon_tilesets_are_used_by_the_tile_picker_combo() {
        let (app, mut def) = test_app_with_tilesets();
        def.add_int_grid_icons_tileset(TilesetDefId(2));
        let icon_ids = def.effective_int_grid_icons_tileset_ids();
        assert_eq!(icon_ids, vec![TilesetDefId(2)]);

        let picker = configure_tile_picker(&app, &icon_ids, icon_ids.first().copied(), None, None)
            .expect("picker must open for icon tilesets");
        assert_eq!(picker.tileset_id, Some(TilesetDefId(2)));
        assert_eq!(
            picker.available_tilesets,
            vec![(TilesetDefId(2), "Props (DEFAULT)".to_string())]
        );
        assert!(picker
            .project_tilesets
            .iter()
            .any(|(id, _)| *id == TilesetDefId(1)));
    }
}
