//! Right panel content for managing tile collision shapes and collision custom data.

use egui::{
    vec2, Align, Align2, CornerRadius, FontFamily, FontId, Frame, Margin, Rect, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, Ui,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::{self, Tokens};
use mv_core::collision::{CollisionShapeGeometry, TileCollisionDef};
use mv_core::defs::TilesetDef;
use mv_core::id::TilesetDefId;
use mv_core::layer::TileRef;
use mv_core::project::Project;
use mv_core::Command;
use mv_feature_tileset::{RemoveTileCollisionCommand, SetTileCollisionCommand};
use mv_ui_api::AssetService;

use super::custom_data_tab::{
    handle_entries_tile_picker, parse_entries, render_entries_footer, render_entries_scroll,
    serialize_entries,
};
use super::entry_menu::right_click_menu;
use super::right_panel::paint_tile_thumbnail;
use super::state::TilesetViewState;
use crate::shared::ui::context_menu::MenuItem;
use crate::shared::ui::icon_button::{icon_button, IconButtonStyle};

/// Renders the resizable collision right panel with separate resizable Shape and Custom Data panels.
pub fn render_collision_panel(
    ui: &mut Ui,
    t: &Tokens,
    tileset: &TilesetDef,
    project: &Project,
    assets: &dyn AssetService,
    state: &mut TilesetViewState,
    commands: &mut Vec<Box<dyn Command>>,
) {
    let total_shapes: usize = tileset.collisions.values().map(|c| c.shapes.len()).sum();

    // Resolve which (tile_id, shape_id) is currently selected for editing Custom Data.
    let active_tile_id = state.collision_focus_tile.or(state.selected_tile);
    let selected_target = resolve_selected_shape(tileset, active_tile_id, state);

    egui::Panel::right("tileset_collision_panel")
        .default_size(300.0)
        .min_size(220.0)
        .max_size(520.0)
        .resizable(true)
        .frame(Frame::new().fill(t.panel))
        .show(ui, |ui| {
            let panel_w = ui.available_width();
            ui.set_max_width(panel_w);

            // Top Header: SHAPE
            crate::shared::ui::dock_tabs::craft_panel_title_header(
                ui,
                t,
                t.panel,
                |ui| {
                    ui.label(
                        RichText::new("SHAPE")
                            .size(11.5)
                            .strong()
                            .color(t.ink_strong),
                    );
                    ui.label(
                        RichText::new(format!("({total_shapes})"))
                            .size(10.5)
                            .color(t.muted),
                    );
                },
                |ui| {
                    if let Some((tid, _)) = selected_target {
                        ui.label(RichText::new(format!("#{tid}")).size(11.0).color(t.muted));
                    }
                },
            );

            // Bottom Resizable Panel: CUSTOM DATA (for the selected collision shape)
            let avail_h = ui.available_height();
            let max_props_h = (avail_h - 110.0).max(140.0);
            let default_props_h = (avail_h * 0.5).clamp(140.0, max_props_h);

            egui::Panel::bottom("tileset_collision_properties_panel")
                .default_size(default_props_h)
                .min_size(140.0)
                .max_size(max_props_h)
                .resizable(true)
                .frame(Frame::new().fill(t.panel))
                .show(ui, |ui| {
                    ui.painter().hline(
                        ui.max_rect().x_range(),
                        ui.max_rect().top(),
                        Stroke::new(1.0, t.line),
                    );
                    render_custom_properties_panel(
                        ui,
                        t,
                        tileset,
                        project,
                        assets,
                        selected_target,
                        state,
                        commands,
                    );
                });

            // Remaining Top Area: All Collision Shapes across the Atlas
            egui::CentralPanel::default()
                .frame(
                    Frame::new()
                        .fill(t.panel)
                        .inner_margin(Margin::symmetric(10, 8)),
                )
                .show(ui, |ui| {
                    ui.set_max_width(ui.available_width());
                    render_all_shapes_list(
                        ui,
                        t,
                        tileset,
                        project,
                        assets,
                        selected_target,
                        state,
                        commands,
                    );
                });
        });
}

/// Resolves the currently selected `(tile_id, shape_id)` if valid, falling back to the
/// first shape on `active_tile_id` when possible.
fn resolve_selected_shape(
    tileset: &TilesetDef,
    active_tile_id: Option<u32>,
    state: &mut TilesetViewState,
) -> Option<(u32, u32)> {
    if let Some(tid) = active_tile_id {
        if let Some(col) = tileset.collisions.get(&tid) {
            if let Some(sid) = state.selected_collision_shape_id {
                if col.shapes.iter().any(|s| s.id == sid) {
                    return Some((tid, sid));
                }
            }
            if let Some(first) = col.shapes.first() {
                state.selected_collision_shape_id = Some(first.id);
                return Some((tid, first.id));
            }
        }
    }
    None
}

/// Renders the scrollable list of all collision shapes across the tileset atlas.
#[allow(clippy::too_many_arguments)]
fn render_all_shapes_list(
    ui: &mut Ui,
    t: &Tokens,
    tileset: &TilesetDef,
    project: &Project,
    assets: &dyn AssetService,
    selected_target: Option<(u32, u32)>,
    state: &mut TilesetViewState,
    commands: &mut Vec<Box<dyn Command>>,
) {
    let has_any = tileset.collisions.values().any(|c| !c.shapes.is_empty());
    if !has_any {
        ui.centered_and_justified(|ui| {
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new("No collision shapes in atlas")
                        .size(11.5)
                        .color(t.muted),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "Select a tile on the atlas and use toolbar presets or drawing tools.",
                    )
                    .size(10.0)
                    .color(t.muted.gamma_multiply(0.7)),
                );
            });
        });
        return;
    }

    let mut select_req: Option<(u32, u32)> = None;
    let mut modify_req: Option<(u32, TileCollisionDef)> = None;
    let mut remove_req: Option<(u32, u32)> = None;

    // Thin floating scrollbar: no reserved width, so left and right margins match.
    let mut scroll_style = egui::style::ScrollStyle::thin();
    scroll_style.floating_allocated_width = 0.0;
    ui.spacing_mut().scroll = scroll_style;

    ScrollArea::vertical()
        .id_salt("tileset_collision_all_shapes_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let avail_w = ui.available_width().max(1.0);
            ui.set_max_width(avail_w);
            ui.spacing_mut().item_spacing.y = 6.0;

            for (&tile_id, col_def) in &tileset.collisions {
                for shape in &col_def.shapes {
                    let is_selected = selected_target == Some((tile_id, shape.id));
                    let bg_color = if is_selected {
                        theme::tint(t.accent, 0.16)
                    } else {
                        t.sunken
                    };
                    let stroke = if is_selected {
                        Stroke::new(1.5, t.accent)
                    } else {
                        Stroke::new(1.0, t.line)
                    };

                    let mut local_tag = shape.tag.clone();
                    let mut local_one_way = shape.one_way;
                    let mut local_angle = shape.one_way_angle;
                    let mut changed = false;

                    let card = Frame::new()
                        .fill(bg_color)
                        .stroke(stroke)
                        .corner_radius(CornerRadius::ZERO)
                        .inner_margin(Margin::symmetric(8, 6))
                        .show(ui, |ui| {
                            ui.set_width((avail_w - 18.0).max(1.0));
                            ui.vertical(|ui| {
                                // Row 1: Clickable header (thumbnail + #tile_id + badge + summary) + delete
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 5.0;

                                    let header_w = (ui.available_width() - 26.0).max(40.0);
                                    let header_resp = ui
                                        .allocate_ui(vec2(header_w, 22.0), |ui| {
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 5.0;

                                                let thumb_size = 20.0;
                                                let (thumb_rect, _) = ui.allocate_exact_size(
                                                    vec2(thumb_size, thumb_size),
                                                    Sense::hover(),
                                                );
                                                ui.painter().rect_filled(
                                                    thumb_rect,
                                                    CornerRadius::ZERO,
                                                    t.bg,
                                                );
                                                ui.painter().rect_stroke(
                                                    thumb_rect,
                                                    CornerRadius::ZERO,
                                                    t.hairline(),
                                                    StrokeKind::Inside,
                                                );
                                                paint_tile_thumbnail(
                                                    ui.painter(),
                                                    ui.ctx(),
                                                    thumb_rect,
                                                    project,
                                                    assets,
                                                    &TileRef::new(tileset.id, tile_id),
                                                );

                                                ui.label(
                                                    RichText::new(format!("#{tile_id}"))
                                                        .size(11.0)
                                                        .monospace()
                                                        .strong()
                                                        .color(t.ink_strong),
                                                );

                                                let (type_name, summary) = match &shape.geometry {
                                                    CollisionShapeGeometry::Rectangle {
                                                        x,
                                                        y,
                                                        w,
                                                        h,
                                                    } => (
                                                        "BOX",
                                                        format!("{w:.0}x{h:.0} @ {x:.0},{y:.0}"),
                                                    ),
                                                    CollisionShapeGeometry::Polygon { points } => {
                                                        ("POLY", format!("{} pts", points.len()))
                                                    }
                                                    CollisionShapeGeometry::Circle {
                                                        radius,
                                                        ..
                                                    } => ("CIRCLE", format!("r={radius:.0}")),
                                                };

                                                let badge_rect = Rect::from_min_size(
                                                    ui.cursor().min,
                                                    vec2(38.0, 16.0),
                                                );
                                                ui.painter().rect_filled(
                                                    badge_rect,
                                                    CornerRadius::ZERO,
                                                    t.bg,
                                                );
                                                ui.painter().rect_stroke(
                                                    badge_rect,
                                                    CornerRadius::ZERO,
                                                    Stroke::new(1.0, t.line),
                                                    StrokeKind::Inside,
                                                );
                                                ui.painter().text(
                                                    badge_rect.center(),
                                                    Align2::CENTER_CENTER,
                                                    type_name,
                                                    FontId::new(9.5, theme::mono_for(ui.ctx())),
                                                    t.accent_ink,
                                                );
                                                ui.allocate_rect(badge_rect, Sense::hover());

                                                ui.label(
                                                    RichText::new(summary)
                                                        .size(10.5)
                                                        .color(t.muted),
                                                );
                                            });
                                        })
                                        .response
                                        .interact(Sense::click());

                                    if header_resp.clicked() {
                                        select_req = Some((tile_id, shape.id));
                                    }

                                    ui.with_layout(
                                        egui::Layout::right_to_left(Align::Center),
                                        |ui| {
                                            if icon_button(
                                                ui,
                                                Icon::Delete,
                                                22.0,
                                                IconButtonStyle::ghost_danger(),
                                            )
                                            .on_hover_text("Delete this collision shape")
                                            .clicked()
                                            {
                                                remove_req = Some((tile_id, shape.id));
                                            }
                                        },
                                    );
                                });

                                ui.add_space(4.0);

                                // Row 2: Tag and 1-Way flag (uniform 22px height)
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    ui.label(Icon::Tag.rich(ui.ctx(), 11.0, t.muted));
                                    let tag_w = (ui.available_width() - 72.0).max(50.0);
                                    if ui
                                        .add_sized(
                                            [tag_w, 22.0],
                                            egui::TextEdit::singleline(&mut local_tag)
                                                .id(egui::Id::new((
                                                    "col_shape_tag",
                                                    tile_id,
                                                    shape.id,
                                                )))
                                                .hint_text("tag...")
                                                .desired_width(tag_w)
                                                .font(FontId::new(11.0, FontFamily::Proportional)),
                                        )
                                        .changed()
                                    {
                                        changed = true;
                                    }

                                    if ui
                                        .checkbox(
                                            &mut local_one_way,
                                            RichText::new("1-Way").size(10.5),
                                        )
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                });

                                // Row 3: One-Way direction preset ComboBox + angle input (when 1-Way is enabled)
                                if local_one_way {
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        ui.spacing_mut().interact_size.y = 22.0;
                                        ui.label(RichText::new("Dir:").size(10.5).color(t.muted));

                                        let preset_label = match local_angle.round() as i32 {
                                            0 | 360 => "Up (0°)".to_string(),
                                            90 => "Right (90°)".to_string(),
                                            180 => "Down (180°)".to_string(),
                                            270 => "Left (270°)".to_string(),
                                            a => format!("Custom ({a}°)"),
                                        };
                                        let combo_w = (ui.available_width() - 100.0).max(76.0);
                                        ui.allocate_ui(vec2(combo_w, 22.0), |ui| {
                                            egui::ComboBox::from_id_salt((
                                                "col_one_way_dir",
                                                tile_id,
                                                shape.id,
                                            ))
                                            .selected_text(preset_label)
                                            .width(combo_w)
                                            .truncate()
                                            .show_ui(
                                                ui,
                                                |ui| {
                                                    for (lbl, deg) in [
                                                        ("Up (0°)", 0.0_f32),
                                                        ("Right (90°)", 90.0_f32),
                                                        ("Down (180°)", 180.0_f32),
                                                        ("Left (270°)", 270.0_f32),
                                                    ] {
                                                        if ui
                                                            .selectable_label(
                                                                (local_angle - deg).abs() < 0.5,
                                                                lbl,
                                                            )
                                                            .clicked()
                                                        {
                                                            local_angle = deg;
                                                            changed = true;
                                                        }
                                                    }
                                                },
                                            );
                                        });

                                        if ui
                                            .add_sized(
                                                [62.0, 22.0],
                                                egui::DragValue::new(&mut local_angle)
                                                    .range(0.0..=360.0)
                                                    .speed(1.0)
                                                    .suffix("°"),
                                            )
                                            .changed()
                                        {
                                            changed = true;
                                        }
                                    });
                                }
                            });
                        });

                    let picked = right_click_menu(
                        ui,
                        t,
                        egui::Id::new(("col_shape_menu", tile_id, shape.id)),
                        card.response.rect,
                        |_| (),
                        |_| {
                            vec![
                                MenuItem::action("copy", "Copy Collision", Icon::Copy),
                                MenuItem::action_enabled(
                                    state.collision_clipboard.is_some(),
                                    "paste",
                                    "Paste Collision",
                                    Icon::Paste,
                                ),
                            ]
                        },
                    );
                    match picked {
                        Some(("copy", ())) => {
                            state.collision_clipboard = Some(TileCollisionDef {
                                shapes: vec![shape.clone()],
                            });
                        }
                        Some(("paste", ())) => {
                            if let Some(clip) = &state.collision_clipboard {
                                // Append to this tile with fresh shape IDs.
                                let mut updated = col_def.clone();
                                let mut next_id =
                                    updated.shapes.iter().map(|s| s.id).max().unwrap_or(0);
                                for source in &clip.shapes {
                                    next_id += 1;
                                    let mut pasted = source.clone();
                                    pasted.id = next_id;
                                    updated.shapes.push(pasted);
                                }
                                modify_req = Some((tile_id, updated));
                            }
                        }
                        _ => {}
                    }

                    if changed {
                        let mut updated = col_def.clone();
                        if let Some(s) = updated.shapes.iter_mut().find(|s| s.id == shape.id) {
                            s.tag = local_tag;
                            s.one_way = local_one_way;
                            s.one_way_angle = local_angle;
                        }
                        modify_req = Some((tile_id, updated));
                    }
                }
            }
        });

    if let Some((tid, sid)) = select_req {
        state.selected_tile = Some(tid);
        state.selected_collision_shape_id = Some(sid);
        if state.collision_focus_tile.is_some() {
            state.collision_focus_tile = Some(tid);
        }
    }

    if let Some((tid, sid)) = remove_req {
        if let Some(col_def) = tileset.collisions.get(&tid) {
            let mut updated = col_def.clone();
            updated.shapes.retain(|s| s.id != sid);
            if updated.shapes.is_empty() {
                push_rem(commands, tileset.id, tid);
            } else {
                push_col(commands, tileset.id, tid, updated);
            }
            if state.selected_collision_shape_id == Some(sid) {
                state.selected_collision_shape_id = None;
            }
        }
    } else if let Some((tid, updated)) = modify_req {
        push_col(commands, tileset.id, tid, updated);
    }
}

/// Renders the bottom CUSTOM DATA panel for the selected collision shape,
/// reusing the exact same item cards, drag-and-drop, and Value/Array footer as Custom Data.
#[allow(clippy::too_many_arguments)]
fn render_custom_properties_panel(
    ui: &mut Ui,
    t: &Tokens,
    tileset: &TilesetDef,
    project: &Project,
    assets: &dyn AssetService,
    selected_target: Option<(u32, u32)>,
    state: &mut TilesetViewState,
    commands: &mut Vec<Box<dyn Command>>,
) {
    // Header
    crate::shared::ui::dock_tabs::craft_panel_title_header(
        ui,
        t,
        t.panel,
        |ui| {
            ui.label(
                RichText::new("CUSTOM DATA")
                    .size(11.5)
                    .strong()
                    .color(t.ink_strong),
            );
        },
        |ui| {
            let badge = match selected_target {
                Some((tid, _)) => format!("#{tid}"),
                None => "No shape".to_string(),
            };
            ui.label(RichText::new(badge).size(11.0).color(t.muted));
        },
    );

    let Some((tile_id, shape_id)) = selected_target else {
        Frame::new()
            .inner_margin(Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.centered_and_justified(|ui| {
                    ui.label(
                        RichText::new("Select a shape above to edit custom data.")
                            .size(11.0)
                            .color(t.muted),
                    );
                });
            });
        return;
    };

    let Some(col_def) = tileset.collisions.get(&tile_id) else {
        return;
    };
    let Some(shape) = col_def.shapes.iter().find(|s| s.id == shape_id) else {
        return;
    };

    let mut entries = parse_entries(Some(&shape.custom_data));
    let mut dirty = false;
    let mut tile_pick_req: Option<(usize, Option<usize>)> = None;

    // Footer at bottom of Custom Data panel (Value / Array / Clear)
    egui::Panel::bottom("tileset_collision_properties_footer")
        .frame(
            Frame::new()
                .fill(t.panel)
                .inner_margin(Margin::symmetric(10, 8)),
        )
        .show(ui, |ui| {
            render_entries_footer(ui, t, project, &mut entries, &mut dirty);
        });

    // Body: custom_data_item cards
    Frame::new()
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width());
            if entries.is_empty() {
                ui.add_space(12.0);
                ui.label(
                    RichText::new("No custom data yet. Use Value or Array below.")
                        .size(11.0)
                        .color(t.muted),
                );
            }
            render_entries_scroll(
                ui,
                t,
                project,
                assets,
                ("tileset_col_props_scroll", tile_id, shape_id),
                &mut entries,
                &mut dirty,
                &mut state.collision_prop_drag,
                &mut tile_pick_req,
            );
        });

    handle_entries_tile_picker(
        ui.ctx(),
        "ts_col_prop_tile_picker_dialog",
        tileset.id,
        project,
        assets,
        tile_pick_req,
        &mut entries,
        &mut dirty,
    );

    if dirty {
        let mut updated_col = col_def.clone();
        if let Some(s) = updated_col.shapes.iter_mut().find(|s| s.id == shape_id) {
            s.custom_data = serialize_entries(&entries).unwrap_or_default();
        }
        push_col(commands, tileset.id, tile_id, updated_col);
    }
}

fn push_col(
    commands: &mut Vec<Box<dyn Command>>,
    tileset_id: TilesetDefId,
    tile_id: u32,
    col: TileCollisionDef,
) {
    commands.push(Box::new(SetTileCollisionCommand::new(
        tileset_id, tile_id, col,
    )));
}

fn push_rem(commands: &mut Vec<Box<dyn Command>>, tileset_id: TilesetDefId, tile_id: u32) {
    commands.push(Box::new(RemoveTileCollisionCommand::new(
        tileset_id, tile_id,
    )));
}
