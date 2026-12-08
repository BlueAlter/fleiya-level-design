//! `GENERAL LAYER SETTINGS` collapsible section matching LDtk 1.5.3 `PROJECT LAYERS`.

use egui::{vec2, Button, CornerRadius, DragValue, RichText, Stroke, Ui};
use lc_canvas::theme::Tokens;
use lc_core::defs::LayerDef;
use lc_core::layer::LayerKind;
use lc_feature_layers::{count_layer_def_usage, UpdateLayerDefCommand};

use super::state::LayerViewState;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::checkbox::styled_checkbox;
use crate::shared::ui::section_container::SectionContainer;
use crate::shared::ui::text_field::{text_field, validate_identifier, FieldOutline, FieldStyle};
use crate::shared::ui::workspace_metrics::{card_label, CONTROL_HEIGHT_COMPACT};

/// Shared aligned attribute row with `FORM_LABEL_COL_W` label column.
pub(crate) fn attr_row<R>(
    ui: &mut Ui,
    t: &Tokens,
    label: &str,
    control: impl FnOnce(&mut Ui) -> R,
) -> R {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        card_label(ui, label, t);
        control(ui)
    })
    .inner
}

/// Renders Section 1 (`GENERAL LAYER SETTINGS`) for `def`.
pub fn render_general_layer_settings(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
) {
    let mut draft = def.clone();
    let mut changed = false;
    let mut grid_stroke = false;
    let mut collapse = state.collapse_settings;

    SectionContainer::new("GENERAL LAYER SETTINGS")
        .use_toggle_collapse(true)
        .show(
            ui,
            t,
            &mut collapse,
            |_| {},
            |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;

                // 1. Layer identifier
                attr_row(ui, t, "Layer identifier", |ui| {
                    let mut name_buf = draft.name.clone();
                    let other_names: Vec<&str> = app
                        .project
                        .defs
                        .layers
                        .iter()
                        .filter(|other| other.id != draft.id)
                        .map(|other| other.name.as_str())
                        .collect();
                    let id_err_msg = validate_identifier(&name_buf, &other_names, Some(&def.name))
                        .err()
                        .map(|e| e.to_string());
                    let mut style = FieldStyle::default()
                        .with_hint("Layer identifier")
                        .with_outline_preset(FieldOutline::Hairline);
                    if let Some(ref msg) = id_err_msg {
                        style = style.with_error(msg);
                    }
                    let res = text_field(ui, &mut name_buf, style);
                    if (res.committed || res.changed)
                        && validate_identifier(&name_buf, &other_names, Some(&def.name)).is_ok()
                    {
                        let trimmed = name_buf.trim();
                        if trimmed != draft.name {
                            draft.name = trimmed.to_string();
                            changed = true;
                        }
                    }
                });

                // 3. Documentation
                attr_row(ui, t, "Documentation", |ui| {
                    let mut doc_buf = draft.doc.clone().unwrap_or_default();
                    let style = FieldStyle::default()
                        .with_hint("Optional designer note")
                        .with_outline_preset(FieldOutline::Hairline);
                    if text_field(ui, &mut doc_buf, style).changed {
                        let trimmed = doc_buf.trim().to_string();
                        draft.doc = (!trimmed.is_empty()).then_some(trimmed);
                        changed = true;
                    }
                });

                // 4. Tilesets (for Tiles layers — multi-tileset modal)
                if draft.kind == LayerKind::Tiles {
                    attr_row(ui, t, "Tilesets", |ui| {
                        render_select_tilesets_button(app, ui, t, state, def);
                    });
                }

                // 5. Grid size (dimmed/locked when Auto-layer has an IntGrid source)
                let grid_locked =
                    draft.kind == LayerKind::Auto && draft.auto_source_layer_def_id.is_some();
                attr_row(ui, t, "Grid size", |ui| {
                    ui.add_enabled_ui(!grid_locked, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let mut gx = draft.grid_size.x;
                            if ui
                                .add(
                                    DragValue::new(&mut gx)
                                        .range(1..=1024)
                                        .prefix("W: ")
                                        .suffix(" px"),
                                )
                                .changed()
                            {
                                draft.grid_size.x = gx.max(1);
                                changed = true;
                                grid_stroke = true;
                            }
                            let mut gy = draft.grid_size.y;
                            if ui
                                .add(
                                    DragValue::new(&mut gy)
                                        .range(1..=1024)
                                        .prefix("H: ")
                                        .suffix(" px"),
                                )
                                .changed()
                            {
                                draft.grid_size.y = gy.max(1);
                                changed = true;
                                grid_stroke = true;
                            }
                            for preset in [8u32, 16, 32, 64] {
                                let active =
                                    draft.grid_size.x == preset && draft.grid_size.y == preset;
                                let btn = Button::new(
                                    RichText::new(format!("{preset}"))
                                        .size(11.0)
                                        .color(if active { t.invert_fg } else { t.muted }),
                                )
                                .fill(if active { t.accent } else { t.sunken })
                                .stroke(if active { Stroke::NONE } else { t.hairline() })
                                .corner_radius(CornerRadius::ZERO);
                                if ui.add_sized([30.0, CONTROL_HEIGHT_COMPACT], btn).clicked()
                                    && !active
                                {
                                    draft.grid_size = glam::UVec2::splat(preset);
                                    changed = true;
                                }
                            }
                        });
                    });
                });

                // 6. Offsets
                attr_row(ui, t, "Offsets", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        if ui
                            .add(
                                DragValue::new(&mut draft.px_offset.x)
                                    .range(-4096..=4096)
                                    .prefix("X= ")
                                    .suffix(" px"),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        if ui
                            .add(
                                DragValue::new(&mut draft.px_offset.y)
                                    .range(-4096..=4096)
                                    .prefix("Y= ")
                                    .suffix(" px"),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                    });
                });

                // 7. Opacity (Base % / Inactive %)
                attr_row(ui, t, "Opacity", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let mut base_pct = (draft.display_opacity * 100.0).round() as i32;
                        if ui
                            .add(
                                DragValue::new(&mut base_pct)
                                    .range(0..=100)
                                    .prefix("Base: ")
                                    .suffix("%"),
                            )
                            .changed()
                        {
                            draft.display_opacity = (base_pct.clamp(0, 100) as f32) / 100.0;
                            changed = true;
                        }
                        let mut inactive_pct = (draft.inactive_opacity * 100.0).round() as i32;
                        if ui
                            .add(
                                DragValue::new(&mut inactive_pct)
                                    .range(0..=100)
                                    .prefix("Inactive: ")
                                    .suffix("%"),
                            )
                            .changed()
                        {
                            draft.inactive_opacity = (inactive_pct.clamp(0, 100) as f32) / 100.0;
                            changed = true;
                        }
                    });
                });

                // 8. Parallax (X% / Y% + Scale?)
                attr_row(ui, t, "Parallax", |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let mut px_pct = (draft.parallax_factor.x * 100.0).round() as i32;
                        if ui
                            .add(
                                DragValue::new(&mut px_pct)
                                    .range(-100..=100)
                                    .prefix("X= ")
                                    .suffix("%"),
                            )
                            .changed()
                        {
                            draft.parallax_factor.x = (px_pct.clamp(-100, 100) as f32) / 100.0;
                            changed = true;
                        }
                        let mut py_pct = (draft.parallax_factor.y * 100.0).round() as i32;
                        if ui
                            .add(
                                DragValue::new(&mut py_pct)
                                    .range(-100..=100)
                                    .prefix("Y= ")
                                    .suffix("%"),
                            )
                            .changed()
                        {
                            draft.parallax_factor.y = (py_pct.clamp(-100, 100) as f32) / 100.0;
                            changed = true;
                        }
                        if styled_checkbox(ui, t, &mut draft.parallax_scaling, "Scale ?").changed()
                        {
                            changed = true;
                        }
                    });
                });
            },
        );
    state.collapse_settings = collapse;

    if changed && draft != *def {
        let stroke = if grid_stroke {
            def.id.0.wrapping_add(0x4C59_5202)
        } else {
            def.id.0.wrapping_add(0x4C59_5204)
        };
        app.execute_command(Box::new(UpdateLayerDefCommand::with_stroke(draft, stroke)));
    }
}

/// Renders a compact `Select Tilesets` button + bound tileset count `(N)` (without tileset names).
pub(super) fn render_select_tilesets_button(
    _app: &ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
) {
    let count = def.effective_tileset_ids().len();

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let btn = egui::Button::new(
            RichText::new("Select Tilesets")
                .size(11.5)
                .strong()
                .color(t.ink_strong),
        )
        .fill(t.sunken)
        .stroke(t.hairline())
        .corner_radius(CornerRadius::ZERO);
        if ui.add_sized([124.0, CONTROL_HEIGHT_COMPACT], btn).clicked() {
            state.multi_tileset_modal = Some(def.id);
            state.multi_tileset_search.clear();
            state.pending_remove_tileset = None;
        }
        ui.label(
            RichText::new(format!("({count})"))
                .size(11.5)
                .color(t.muted),
        );
    });
}

fn count_tileset_usage_in_layer(
    project: &lc_core::project::Project,
    def: &LayerDef,
    ts_id: lc_core::id::TilesetDefId,
) -> usize {
    let mut count = 0usize;

    for world in &project.worlds {
        for level in &world.levels {
            for layer in &level.layers {
                if layer.def_id != def.id {
                    continue;
                }
                if let lc_core::layer::LayerData::Tiles(grid) = &layer.data {
                    count += grid
                        .cells()
                        .iter()
                        .filter(|cell| cell.is_some_and(|tr| tr.tileset_id == ts_id))
                        .count();
                }
            }
        }
    }

    let primary = def.primary_tileset_id();
    for grp in &def.auto_rule_groups {
        for rule in &grp.rules {
            for tr in &rule.tile_rects {
                let effective = tr.tileset_id.or(primary);
                if effective == Some(ts_id) {
                    count += 1;
                }
            }
        }
    }

    for val in &def.int_grid_values {
        if let Some(tile) = val.tile {
            if tile.tileset_id == ts_id {
                count += 1;
            }
        }
    }

    count
}

/// Renders the 2-panel `Select Tilesets` modal dialog (with backdrop + confirmation dialog).
pub(super) fn render_multi_tileset_modal(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
) {
    let Some(layer_id) = state.multi_tileset_modal else {
        return;
    };
    let Some(def) = app.project.defs.layer(layer_id).cloned() else {
        state.multi_tileset_modal = None;
        state.pending_remove_tileset = None;
        return;
    };

    let screen_rect = ui.ctx().content_rect();
    egui::Area::new(egui::Id::new("layer_multi_tileset_backdrop"))
        .order(egui::Order::Foreground)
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

    let confirm_open = state.pending_remove_tileset.is_some();
    let mut draft = def.clone();
    let mut changed = false;
    let mut close_clicked = false;

    egui::Area::new(egui::Id::new("layer_multi_tileset_dialog"))
        .order(egui::Order::Foreground)
        .fade_in(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ui.ctx(), |ui| {
            crate::shared::ui::modal::dialog_shell_with_header(
                ui,
                t,
                588.0,
                &format!("SELECT TILESETS — {}", def.name),
                |ui| {
                    close_clicked = ui
                        .add_enabled(
                            !confirm_open,
                            egui::Button::new(
                                lc_canvas::icons::Icon::Close.rich(ui.ctx(), 13.0, t.ink),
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
                if confirm_open {
                    ui.disable();
                }
                let bound = draft.effective_tileset_ids();
                let avail_w = ui.available_width();
                let col_w = ((avail_w - 12.0) * 0.5).max(180.0);
                let list_h = (ui.available_height() - 44.0).max(180.0);

                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;

                    // Left Panel: Search bar + All Tilesets (left-click to add)
                    ui.allocate_ui_with_layout(
                        vec2(col_w, list_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(col_w);
                            ui.label(
                                RichText::new("ALL TILESETS (Left-click to add)")
                                    .size(11.0)
                                    .strong()
                                    .color(t.accent_ink),
                            );
                            ui.add_space(4.0);
                            ui.add(
                                egui::TextEdit::singleline(&mut state.multi_tileset_search)
                                    .hint_text("Search tilesets...")
                                    .desired_width(col_w),
                            );
                            ui.add_space(6.0);

                            let query = state.multi_tileset_search.trim().to_lowercase();
                            egui::Frame::new()
                                .fill(t.canvas)
                                .stroke(t.hairline())
                                .corner_radius(CornerRadius::ZERO)
                                .inner_margin(egui::Margin::same(6))
                                .show(ui, |ui| {
                                    ui.set_width((col_w - 14.0).max(120.0));
                                    ui.set_min_height((list_h - 62.0).max(120.0));
                                    egui::ScrollArea::vertical()
                                        .id_salt("multi_ts_all_scroll")
                                        .max_height((list_h - 62.0).max(120.0))
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            let mut any = false;
                                            for ts in &app.project.defs.tilesets {
                                                if !query.is_empty()
                                                    && !ts.name.to_lowercase().contains(&query)
                                                {
                                                    continue;
                                                }
                                                any = true;
                                                let already = bound.contains(&ts.id);
                                                let row_fill = if already {
                                                    t.sunken.gamma_multiply(0.85)
                                                } else {
                                                    t.sunken
                                                };
                                                let resp = egui::Frame::new()
                                                    .fill(row_fill)
                                                    .stroke(t.hairline())
                                                    .corner_radius(CornerRadius::ZERO)
                                                    .inner_margin(egui::Margin::symmetric(8, 6))
                                                    .show(ui, |ui| {
                                                        ui.set_width(ui.available_width());
                                                        ui.horizontal(|ui| {
                                                            if already {
                                                                let (dot_rect, _) = ui
                                                                    .allocate_exact_size(
                                                                        vec2(14.0, 14.0),
                                                                        egui::Sense::hover(),
                                                                    );
                                                                ui.painter().circle_filled(
                                                                    dot_rect.center(),
                                                                    5.0,
                                                                    t.good,
                                                                );
                                                            }
                                                            ui.label(
                                                                RichText::new(&ts.name)
                                                                    .size(11.5)
                                                                    .strong()
                                                                    .color(if already {
                                                                        t.muted
                                                                    } else {
                                                                        t.ink_strong
                                                                    }),
                                                            );
                                                            ui.with_layout(
                                                                egui::Layout::right_to_left(
                                                                    egui::Align::Center,
                                                                ),
                                                                |ui| {
                                                                    ui.label(
                                                                        RichText::new(format!(
                                                                            "{}×{}px",
                                                                            ts.tile_size.x,
                                                                            ts.tile_size.y
                                                                        ))
                                                                        .size(10.5)
                                                                        .color(t.muted),
                                                                    );
                                                                },
                                                            );
                                                        });
                                                    })
                                                    .response
                                                    .interact(egui::Sense::click())
                                                    .on_hover_cursor(
                                                        egui::CursorIcon::PointingHand,
                                                    );
                                                if resp.clicked() && !already {
                                                    let was_empty =
                                                        draft.primary_tileset_id().is_none();
                                                    draft.add_tileset(ts.id);
                                                    if draft.kind == LayerKind::Tiles && was_empty {
                                                        let stats = count_layer_def_usage(
                                                            &app.project,
                                                            def.id,
                                                        );
                                                        if stats.placed_items == 0 {
                                                            draft.grid_size = ts.tile_size;
                                                        }
                                                    }
                                                    changed = true;
                                                }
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
                        },
                    );

                    // Right Panel: Tilesets used by this layer (right-click to remove)
                    ui.allocate_ui_with_layout(
                        vec2(col_w, list_h),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(col_w);
                            ui.label(
                                RichText::new("LAYER TILESETS (Right-click to remove)")
                                    .size(11.0)
                                    .strong()
                                    .color(t.accent_ink),
                            );
                            ui.add_space(4.0);
                            egui::Frame::new()
                                .fill(t.canvas)
                                .stroke(t.hairline())
                                .corner_radius(CornerRadius::ZERO)
                                .inner_margin(egui::Margin::same(6))
                                .show(ui, |ui| {
                                    ui.set_width((col_w - 14.0).max(120.0));
                                    ui.set_min_height((list_h - 32.0).max(120.0));
                                    egui::ScrollArea::vertical()
                                        .id_salt("multi_ts_used_scroll")
                                        .max_height((list_h - 32.0).max(120.0))
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            if bound.is_empty() {
                                                ui.label(
                                                    RichText::new(
                                                        "No tilesets assigned. Left-click a tileset on the left to add.",
                                                    )
                                                    .size(11.0)
                                                    .color(t.muted),
                                                );
                                            } else {
                                                for (idx, ts_id) in bound.iter().enumerate() {
                                                    let ts_opt = app.project.defs.tileset(*ts_id);
                                                    let ts_name = ts_opt
                                                        .map(|ts| ts.name.as_str())
                                                        .unwrap_or("Unknown Tileset");
                                                    let size_lbl = ts_opt
                                                        .map(|ts| {
                                                            if idx == 0 {
                                                                format!(
                                                                    "DEFAULT • {}×{}px",
                                                                    ts.tile_size.x, ts.tile_size.y
                                                                )
                                                            } else {
                                                                format!(
                                                                    "{}×{}px",
                                                                    ts.tile_size.x, ts.tile_size.y
                                                                )
                                                            }
                                                        })
                                                        .unwrap_or_default();

                                                    let resp = egui::Frame::new()
                                                        .fill(t.sunken)
                                                        .stroke(if idx == 0 {
                                                            egui::Stroke::new(1.0, t.accent)
                                                        } else {
                                                            t.hairline()
                                                        })
                                                        .corner_radius(CornerRadius::ZERO)
                                                        .inner_margin(egui::Margin::symmetric(8, 6))
                                                        .show(ui, |ui| {
                                                            ui.set_width(ui.available_width());
                                                            ui.horizontal(|ui| {
                                                                ui.label(
                                                                    RichText::new(ts_name)
                                                                        .size(11.5)
                                                                        .strong()
                                                                        .color(t.ink_strong),
                                                                );
                                                                ui.with_layout(
                                                                    egui::Layout::right_to_left(
                                                                        egui::Align::Center,
                                                                    ),
                                                                    |ui| {
                                                                        ui.label(
                                                                            RichText::new(size_lbl)
                                                                                .size(10.5)
                                                                                .color(t.muted),
                                                                        );
                                                                    },
                                                                );
                                                            });
                                                        })
                                                        .response
                                                        .interact(egui::Sense::click())
                                                        .on_hover_text(
                                                            "Right-click to remove from layer",
                                                        );

                                                    if resp.secondary_clicked() {
                                                        let usage = count_tileset_usage_in_layer(
                                                            &app.project,
                                                            &def,
                                                            *ts_id,
                                                        );
                                                        if usage > 0 {
                                                            state.pending_remove_tileset =
                                                                Some((def.id, *ts_id, usage));
                                                        } else {
                                                            draft.remove_tileset(*ts_id);
                                                            changed = true;
                                                        }
                                                    }
                                                    ui.add_space(4.0);
                                                }
                                            }
                                        });
                                });
                        },
                    );
                });

                ui.add_space(10.0);
                ui.label(
                    RichText::new("Left-click left list to add • Right-click right list to remove")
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
                    state.multi_tileset_modal = None;
                }
            });
                },
            );
        });

    if changed && draft != def {
        let stroke = def.id.0.wrapping_add(0x4C59_5204);
        app.execute_command(Box::new(UpdateLayerDefCommand::with_stroke(draft, stroke)));
    }

    // Confirmation dialog when removing a tileset whose tiles are still in use
    if let Some((confirm_layer_id, ts_id, usage)) = state.pending_remove_tileset {
        let ts_name = app
            .project
            .defs
            .tileset(ts_id)
            .map(|ts| ts.name.as_str())
            .unwrap_or("this tileset");
        let buttons = [
            crate::shared::ui::modal::ModalButton::new(
                1u8,
                "Cancel",
                crate::shared::ui::modal::ModalButtonKind::Normal,
            ),
            crate::shared::ui::modal::ModalButton::new(
                2u8,
                "Remove Anyway",
                crate::shared::ui::modal::ModalButtonKind::Danger,
            ),
        ];
        if let Some(choice) = crate::shared::ui::modal::modal(
            ui.ctx(),
            "confirm_remove_layer_tileset",
            crate::shared::ui::modal::ModalSpec {
                title: "Tileset In Use".to_string(),
                body: |ui| {
                    ui.label(format!(
                        "{usage} tile(s) or rule(s) in layer '{}' currently use '{ts_name}'. Remove it anyway?",
                        def.name
                    ));
                },
                buttons: &buttons,
                width: 360.0,
                default_button: Some(1),
            },
        ) {
            if choice == 2 {
                if let Some(mut upd) = app.project.defs.layer(confirm_layer_id).cloned() {
                    upd.remove_tileset(ts_id);
                    let stroke = confirm_layer_id.0.wrapping_add(0x4C59_5204);
                    app.execute_command(Box::new(UpdateLayerDefCommand::with_stroke(upd, stroke)));
                }
            }
            state.pending_remove_tileset = None;
        }
    }

    if close_clicked || (!confirm_open && ui.input(|i| i.key_pressed(egui::Key::Escape))) {
        state.multi_tileset_modal = None;
        state.pending_remove_tileset = None;
    }
}
