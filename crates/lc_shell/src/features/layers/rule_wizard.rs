//! Center Area Mode 2: `AUTO-LAYER RULES ASSISTANT` (Batch 2 Screenshots 2–4).
//! Displays IntGrid value pickers + Auto-Rendered Tiles slot template grids on the left,
//! and an interactive Tileset Atlas picker occupying the wide Center canvas on the right.

use std::collections::HashSet;

use egui::{
    pos2, vec2, Button, Color32, ComboBox, CornerRadius, Frame, Margin, PointerButton, Rect,
    RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui,
};
use lc_canvas::theme::Tokens;
use lc_core::defs::{IntGridValueDef, LayerDef, TilesetDef};
use lc_core::id::AutoRuleGroupId;
use lc_feature_layers::{
    build_wizard_group, ApplyAutoRuleWizardCommand, AutoRuleWizardPreset, AutoRuleWizardSpec,
    AUTOTILE_ASSISTANT_SLOTS,
};
use lc_feature_tileset::compute_tileset_grid;

use super::rule_pattern_widget::draw_tile_in_rect;
use super::state::{CenterAutoMode, LayerViewState};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::atlas_canvas::{
    load_page_background, render_atlas_canvas, AtlasEvent, TileOverlayCallback,
};
use crate::shared::ui::checkbox::styled_checkbox;
use crate::shared::ui::tile_bounds::TileGrid;
use crate::shared::ui::workspace_metrics::CONTROL_HEIGHT_COMPACT;

/// Renders the `AUTO-LAYER RULES ASSISTANT` inside the Center Area (`CenterAutoMode::RulesAssistant`).
#[allow(clippy::too_many_arguments)]
pub fn render_center_rules_assistant(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    source_values: &[IntGridValueDef],
    tileset: Option<&TilesetDef>,
    tileset_tex: Option<&TextureHandle>,
    interactive: bool,
) {
    if state.assistant.layer_id != def.id {
        state.assistant.layer_id = def.id;
    }

    let total_w = ui.available_width().max(480.0);
    let total_h = ui.available_height().max(240.0);
    ui.set_max_size(vec2(total_w, total_h));
    let left_w = 278.0f32.min((total_w * 0.44).max(220.0));
    let gap = 12.0;
    let atlas_w = (total_w - left_w - gap).max(200.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;

        // Left Assistant Form (locked fixed bounds + internal vertical scroll so it never stretches the dialog)
        crate::shared::ui::split_panel::lock_fixed_bounds(ui, vec2(left_w, total_h), |ui| {
            let mut scroll = egui::style::ScrollStyle::thin();
            scroll.floating_allocated_width = 0.0;
            ui.style_mut().spacing.scroll = scroll;
            egui::ScrollArea::vertical()
                .id_salt(("asst_left_scroll", def.id))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width((left_w - 6.0).max(160.0));
                    render_assistant_left_form(
                        app,
                        ui,
                        t,
                        state,
                        def,
                        source_values,
                        tileset,
                        tileset_tex,
                        interactive,
                    );
                });
        });

        ui.add_space(gap);

        // Right Wide Tileset Atlas Viewer (locked fixed bounds)
        crate::shared::ui::split_panel::lock_fixed_bounds(ui, vec2(atlas_w, total_h), |ui| {
            render_assistant_tileset_atlas(
                app,
                ui,
                t,
                state,
                def,
                tileset,
                tileset_tex,
                interactive,
            );
        });
    });
}

#[allow(clippy::too_many_arguments)]
fn render_assistant_left_form(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    source_values: &[IntGridValueDef],
    tileset: Option<&TilesetDef>,
    tileset_tex: Option<&TextureHandle>,
    interactive: bool,
) {
    // 1. INTGRID VALUES
    ui.label(
        RichText::new("1. INTGRID VALUES")
            .size(11.0)
            .strong()
            .color(Color32::from_rgb(235, 185, 70)),
    );
    ui.separator();
    ui.label(
        RichText::new("Main IntGrid value")
            .size(11.0)
            .color(t.muted),
    );

    let main_val_obj = source_values
        .iter()
        .find(|v| v.value == state.assistant.int_grid_value);
    let main_lbl = main_val_obj
        .map(|v| format!("{} ({})", v.name, v.value))
        .unwrap_or_else(|| format!("Value ({})", state.assistant.int_grid_value));

    ComboBox::from_id_salt(("asst_main_val", def.id))
        .selected_text(main_lbl)
        .width(ui.available_width())
        .truncate()
        .show_ui(ui, |ui| {
            for v in source_values {
                let c = Color32::from_rgba_unmultiplied(v.color[0], v.color[1], v.color[2], 255);
                let sel = state.assistant.int_grid_value == v.value;
                let row_btn = Button::new(
                    RichText::new(format!("{} ({})", v.name, v.value))
                        .size(12.0)
                        .strong()
                        .color(Color32::WHITE),
                )
                .fill(c.gamma_multiply(if sel { 0.9 } else { 0.6 }))
                .stroke(if sel {
                    Stroke::new(1.5, Color32::WHITE)
                } else {
                    Stroke::NONE
                })
                .corner_radius(CornerRadius::ZERO);
                if ui.add_sized([220.0, 26.0], row_btn).clicked() {
                    state.assistant.int_grid_value = v.value;
                    if !v.name.is_empty() {
                        state.assistant.group_name = v.name.clone();
                    }
                    ui.close();
                }
            }
        });

    ui.add_space(4.0);
    ui.label(
        RichText::new("Outer IntGrid value")
            .size(11.0)
            .color(t.muted),
    );
    let outer_lbl = state
        .assistant
        .outer_int_grid_value
        .and_then(|ov| source_values.iter().find(|v| v.value == ov))
        .map(|v| format!("{} ({})", v.name, v.value))
        .unwrap_or_else(|| "< Any other IntGrid value >".to_string());
    ComboBox::from_id_salt(("asst_outer_val", def.id))
        .selected_text(outer_lbl)
        .width(ui.available_width())
        .truncate()
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(
                    state.assistant.outer_int_grid_value.is_none(),
                    "< Any other IntGrid value >",
                )
                .clicked()
            {
                state.assistant.outer_int_grid_value = None;
            }
            for v in source_values {
                let c = Color32::from_rgba_unmultiplied(v.color[0], v.color[1], v.color[2], 255);
                let sel = state.assistant.outer_int_grid_value == Some(v.value);
                let row_btn = Button::new(
                    RichText::new(format!("{} ({})", v.name, v.value))
                        .size(12.0)
                        .color(Color32::WHITE),
                )
                .fill(c.gamma_multiply(if sel { 0.9 } else { 0.6 }))
                .corner_radius(CornerRadius::ZERO);
                if ui.add_sized([220.0, 24.0], row_btn).clicked() {
                    state.assistant.outer_int_grid_value = Some(v.value);
                    ui.close();
                }
            }
        });

    ui.add_space(8.0);
    // 2. GROUP OF RULES NAME
    ui.label(
        RichText::new("2. GROUP OF RULES NAME")
            .size(11.0)
            .strong()
            .color(Color32::from_rgb(235, 185, 70)),
    );
    ui.separator();
    ui.add(
        egui::TextEdit::singleline(&mut state.assistant.group_name)
            .desired_width(ui.available_width()),
    );

    ui.add_space(8.0);
    // 3. AUTO-RENDERED TILES
    ui.label(
        RichText::new("3. AUTO-RENDERED TILES")
            .size(11.0)
            .strong()
            .color(Color32::from_rgb(235, 185, 70)),
    );
    ui.separator();

    ComboBox::from_id_salt(("asst_preset", def.id))
        .selected_text(state.assistant.preset.label())
        .width(ui.available_width())
        .truncate()
        .show_ui(ui, |ui| {
            for p in [
                AutoRuleWizardPreset::AssistantSlots,
                AutoRuleWizardPreset::SolidBorders3x3,
                AutoRuleWizardPreset::PlatformHorizontal,
                AutoRuleWizardPreset::SimpleFill,
            ] {
                ui.selectable_value(&mut state.assistant.preset, p, p.label());
            }
        });
    ui.add_space(6.0);

    // Side-by-side 4x4 + 2x2 slot grids matching LDtk Batch 2 Screenshot 2
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        render_slot_panel(ui, t, state, 0, 4, 4, tileset, tileset_tex, interactive);
        render_slot_panel(ui, t, state, 1, 2, 2, tileset, tileset_tex, interactive);
    });
    ui.label(
        RichText::new("Click a slot, then click a tile on the Tileset to map it.")
            .size(10.0)
            .color(t.muted),
    );

    ui.add_space(8.0);
    // 4. OPTIONS
    ui.label(
        RichText::new("4. OPTIONS")
            .size(11.0)
            .strong()
            .color(Color32::from_rgb(235, 185, 70)),
    );
    ui.separator();
    styled_checkbox(
        ui,
        t,
        &mut state.assistant.allow_stack,
        "Allow rules to stack",
    );

    ui.add_space(10.0);
    // CREATE RULES / CANCEL bar
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let can_create = state.assistant.preset != AutoRuleWizardPreset::AssistantSlots
            || !state.assistant.slot_tiles.is_empty();
        let half_w = ((ui.available_width() - 6.0) * 0.5).max(90.0);
        let create_btn = Button::new(
            RichText::new("CREATE RULES")
                .size(11.5)
                .strong()
                .color(if can_create { t.invert_fg } else { t.muted }),
        )
        .fill(if can_create { t.accent } else { t.sunken })
        .corner_radius(CornerRadius::ZERO);
        if ui
            .add_enabled(
                can_create,
                create_btn.min_size(vec2(half_w, CONTROL_HEIGHT_COMPACT)),
            )
            .clicked()
            && interactive
        {
            let next_gid = AutoRuleGroupId(
                def.auto_rule_groups
                    .iter()
                    .map(|g| g.id.0)
                    .max()
                    .unwrap_or(0)
                    .saturating_add(1),
            );
            let next_rid = def
                .auto_rule_groups
                .iter()
                .flat_map(|g| g.rules.iter().map(|r| r.id.0))
                .max()
                .unwrap_or(0)
                .saturating_add(1);
            let spec = AutoRuleWizardSpec {
                group_name: if state.assistant.group_name.trim().is_empty() {
                    "AutoTerrain".to_string()
                } else {
                    state.assistant.group_name.trim().to_string()
                },
                int_grid_value: state.assistant.int_grid_value,
                outer_int_grid_value: state.assistant.outer_int_grid_value,
                preset: state.assistant.preset,
                sample_tiles: state.assistant.sample_tiles.clone(),
                slot_tiles: state.assistant.slot_tiles.clone(),
                allow_stack: state.assistant.allow_stack,
            };
            let grp = build_wizard_group(next_gid, next_rid, &spec);
            let first_rid = grp.rules.first().map(|r| r.id);
            app.execute_command(Box::new(ApplyAutoRuleWizardCommand::new(def.id, grp)));
            state.selected_group_id = Some(next_gid);
            state.selected_rule_id = first_rid;
            state.center_auto_mode = CenterAutoMode::RuleEditor;
        }

        let cancel_btn = Button::new(RichText::new("CANCEL").size(11.5).color(t.muted))
            .fill(t.sunken)
            .stroke(t.hairline())
            .corner_radius(CornerRadius::ZERO);
        if ui
            .add_sized([half_w, CONTROL_HEIGHT_COMPACT], cancel_btn)
            .clicked()
            && interactive
        {
            state.center_auto_mode = CenterAutoMode::RuleEditor;
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn render_slot_panel(
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    panel_id: u8,
    cols: u8,
    rows: u8,
    tileset: Option<&TilesetDef>,
    tileset_tex: Option<&TextureHandle>,
    interactive: bool,
) {
    let cell = 28.0;
    let gap = 2.0;
    let total_w = cols as f32 * cell + (cols.saturating_sub(1)) as f32 * gap;
    let total_h = rows as f32 * cell + (rows.saturating_sub(1)) as f32 * gap;
    let (rect, _) = ui.allocate_exact_size(vec2(total_w, total_h), Sense::hover());
    ui.painter()
        .rect_filled(rect.expand(2.0), CornerRadius::ZERO, t.canvas);

    for (idx, slot) in AUTOTILE_ASSISTANT_SLOTS.iter().enumerate() {
        if slot.panel != panel_id {
            continue;
        }
        let r = egui::Rect::from_min_size(
            pos2(
                rect.min.x + slot.col as f32 * (cell + gap),
                rect.min.y + slot.row as f32 * (cell + gap),
            ),
            vec2(cell, cell),
        );
        let resp = ui.interact(
            r,
            egui::Id::new(("asst_slot", panel_id, idx)),
            Sense::click(),
        );
        let is_sel = state.assistant.selected_slot_idx == Some(idx);
        let mapped_tid = state.assistant.slot_tiles.get(&idx).copied();

        {
            let p = ui.painter().with_clip_rect(r);
            p.rect_filled(r, CornerRadius::ZERO, t.sunken);
            if let Some(tid) = mapped_tid {
                draw_tile_in_rect(
                    &p,
                    r.shrink(1.0),
                    tileset,
                    tileset_tex,
                    tid,
                    false,
                    false,
                    Color32::WHITE,
                );
            } else {
                // Draw mini 3x3 neighbor diagram
                let sub = (cell - 6.0) / 3.0;
                for &(px, py, is_inner) in slot.pattern {
                    let sr = egui::Rect::from_min_size(
                        pos2(
                            r.min.x + 3.0 + px as f32 * sub,
                            r.min.y + 3.0 + py as f32 * sub,
                        ),
                        vec2(sub, sub),
                    );
                    p.rect_filled(
                        sr.shrink(0.4),
                        CornerRadius::ZERO,
                        if is_inner {
                            Color32::from_gray(150)
                        } else {
                            Color32::from_rgb(180, 70, 70)
                        },
                    );
                }
            }
            let stroke = if is_sel {
                Stroke::new(2.0, Color32::from_rgb(100, 220, 120))
            } else if resp.hovered() {
                Stroke::new(1.0, t.ink_strong)
            } else {
                t.hairline()
            };
            p.rect_stroke(r, CornerRadius::ZERO, stroke, StrokeKind::Inside);
        }

        if interactive {
            if resp.clicked() {
                state.assistant.selected_slot_idx = Some(idx);
                state.assistant.preset = AutoRuleWizardPreset::AssistantSlots;
            } else if resp.secondary_clicked() {
                state.assistant.slot_tiles.remove(&idx);
            }
        }
        resp.on_hover_text(slot.label);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_assistant_tileset_atlas(
    app: &ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    tileset: Option<&TilesetDef>,
    tileset_tex: Option<&TextureHandle>,
    interactive: bool,
) {
    let avail = ui.available_size();
    Frame::new()
        .fill(t.canvas)
        .stroke(t.hairline())
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(Margin::same(8))
        .show(ui, |ui| {
            let inner_w = (avail.x - 16.0).max(160.0);
            let inner_h = (avail.y - 16.0).max(160.0);
            ui.set_min_size(vec2(inner_w, inner_h));
            ui.set_max_size(vec2(inner_w, inner_h));

            let Some(ts) = tileset else {
                ui.label(
                    RichText::new("No tileset bound to this layer.")
                        .size(12.0)
                        .color(t.muted),
                );
                return;
            };

            let bound_ts = def.effective_tileset_ids();
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !bound_ts.is_empty() {
                        ComboBox::from_id_salt(("asst_atlas_tileset_combo", def.id))
                            .selected_text(&ts.name)
                            .width(150.0)
                            .truncate()
                            .show_ui(ui, |ui| {
                                for ts_id in &bound_ts {
                                    if let Some(opt_ts) = app.project.defs.tileset(*ts_id) {
                                        let lbl = if Some(opt_ts.id) == def.primary_tileset_id() {
                                            format!("{} (DEFAULT)", opt_ts.name)
                                        } else {
                                            opt_ts.name.clone()
                                        };
                                        if ui.selectable_label(ts.id == opt_ts.id, lbl).clicked()
                                            && interactive
                                        {
                                            state.active_auto_tileset_id = Some(opt_ts.id);
                                            state.assistant.atlas_canvas.needs_initial_fit = true;
                                        }
                                    }
                                }
                            });
                    }

                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!(
                                    "TILESET ATLAS: {} (Click tile to map active slot)",
                                    ts.name
                                ))
                                .size(11.0)
                                .strong()
                                .color(t.muted),
                            )
                            .truncate(),
                        );
                    });
                });
            });
            ui.add_space(6.0);

            let Some(tex) = tileset_tex else {
                ui.label(
                    RichText::new(format!("Could not load tileset texture: {}", ts.path))
                        .size(11.5)
                        .color(t.muted),
                );
                return;
            };

            let sz = tex.size();
            let (img_w, img_h) = (sz[0] as u32, sz[1] as u32);
            if img_w == 0 || img_h == 0 {
                return;
            }

            if state.assistant.atlas_tileset_id != Some(ts.id) {
                state.assistant.atlas_tileset_id = Some(ts.id);
                state.assistant.atlas_canvas.needs_initial_fit = true;
            }

            let metrics =
                compute_tileset_grid([img_w, img_h], ts.tile_size, ts.spacing, ts.padding);
            let grid = TileGrid::new(
                ts.tile_size.x.max(1),
                ts.tile_size.y.max(1),
                ts.spacing,
                ts.padding,
                metrics.cols,
                metrics.rows,
            );
            let page_bg = load_page_background(ui.ctx(), &mut state.assistant.atlas_page_bg);
            let mapped_tiles: HashSet<u32> = state.assistant.slot_tiles.values().copied().collect();

            let mut overlay = |painter: &egui::Painter, (col, row): (u32, u32), cell_rect: Rect| {
                let tid = grid.tile_id(col, row);
                if mapped_tiles.contains(&tid) {
                    painter.rect_stroke(
                        cell_rect,
                        CornerRadius::ZERO,
                        Stroke::new(1.5, Color32::from_rgb(100, 220, 120)),
                        StrokeKind::Inside,
                    );
                }
            };
            let overlay_opt =
                (!mapped_tiles.is_empty()).then_some(&mut overlay as &mut TileOverlayCallback<'_>);

            state.assistant.atlas_canvas.suppress_pointer =
                !interactive || egui::Popup::is_any_open(ui.ctx());
            let (_, events) = render_atlas_canvas(
                ui,
                t,
                &mut state.assistant.atlas_canvas,
                tex,
                page_bg.as_ref(),
                &grid,
                vec2(img_w as f32, img_h as f32),
                overlay_opt,
                None,
            );

            if interactive {
                for ev in events {
                    if let AtlasEvent::Clicked {
                        tile_id,
                        button: PointerButton::Primary,
                        ..
                    } = ev
                    {
                        if let Some(slot_idx) = state.assistant.selected_slot_idx {
                            state.assistant.preset = AutoRuleWizardPreset::AssistantSlots;
                            state.assistant.slot_tiles.insert(slot_idx, tile_id);
                        }
                    }
                }
            }
        });
}

#[cfg(test)]
mod tests {
    use super::render_center_rules_assistant;
    use crate::features::editor::shell_app::ShellApp;
    use crate::features::layers::state::LayerViewState;
    use egui::{
        vec2, Color32, ColorImage, Context, Event, PointerButton, Pos2, RawInput, Rect,
        TextureOptions,
    };
    use lc_canvas::theme::{self, ThemeChoice, Tokens};
    use lc_core::defs::{IntGridValueDef, LayerDef, TilesetDef};
    use lc_core::id::{LayerDefId, TilesetDefId};
    use lc_core::layer::LayerKind;
    use lc_core::project::Project;

    #[test]
    fn assistant_atlas_auto_fits_pans_and_maps_clicked_tile() {
        let mut project = Project::new("WizardAtlasTest");
        let ts = TilesetDef {
            id: TilesetDefId(1),
            name: "DungeonTiles".to_string(),
            path: "dungeon.png".to_string(),
            tile_size: glam::UVec2::new(16, 16),
            spacing: 0,
            padding: 0,
            ..Default::default()
        };
        project.defs.tilesets.push(ts.clone());
        let mut layer = LayerDef::new(LayerDefId::new(1), "Walls", LayerKind::IntGrid);
        layer.tileset_id = Some(ts.id);
        project.defs.layers.push(layer.clone());

        let mut app = ShellApp::new(project);
        let mut state = LayerViewState::default();
        state.assistant.selected_slot_idx = Some(5);
        let src_vals = vec![IntGridValueDef {
            value: 1,
            name: "Solid".to_string(),
            color: [200, 60, 60, 255],
            ..Default::default()
        }];

        let ctx = Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, ThemeChoice::Dark);
        let tex = ctx.load_texture(
            "test_dungeon",
            ColorImage::filled([64, 64], Color32::DARK_GRAY),
            TextureOptions::NEAREST,
        );

        let screen = Rect::from_min_size(Pos2::ZERO, vec2(960.0, 640.0));
        let mut out1 = ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| {
                let t = Tokens::get(ui.ctx());
                render_center_rules_assistant(
                    &mut app,
                    ui,
                    &t,
                    &mut state,
                    &layer,
                    &src_vals,
                    Some(&ts),
                    Some(&tex),
                    true,
                );
            },
        );
        out1.textures_delta.clear();

        assert!(!state.assistant.atlas_canvas.needs_initial_fit);
        assert!(
            state.assistant.atlas_canvas.view.zoom > 1.0,
            "Atlas should auto-fit to viewport rather than staying fixed 28px; zoom={}",
            state.assistant.atlas_canvas.view.zoom
        );
        let offset_before = state.assistant.atlas_canvas.view.offset;

        // Middle-drag over the right atlas area across frames pans the view
        let drag_start = Pos2::new(650.0, 320.0);
        let drag_end = Pos2::new(690.0, 345.0);
        let mut out2a = ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                events: vec![
                    Event::PointerMoved(drag_start),
                    Event::PointerButton {
                        pos: drag_start,
                        button: PointerButton::Middle,
                        pressed: true,
                        modifiers: Default::default(),
                    },
                ],
                ..Default::default()
            },
            |ui| {
                let t = Tokens::get(ui.ctx());
                render_center_rules_assistant(
                    &mut app,
                    ui,
                    &t,
                    &mut state,
                    &layer,
                    &src_vals,
                    Some(&ts),
                    Some(&tex),
                    true,
                );
            },
        );
        out2a.textures_delta.clear();

        let mut out2b = ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                events: vec![Event::PointerMoved(drag_end)],
                ..Default::default()
            },
            |ui| {
                let t = Tokens::get(ui.ctx());
                render_center_rules_assistant(
                    &mut app,
                    ui,
                    &t,
                    &mut state,
                    &layer,
                    &src_vals,
                    Some(&ts),
                    Some(&tex),
                    true,
                );
            },
        );
        out2b.textures_delta.clear();

        let mut out2c = ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                events: vec![Event::PointerButton {
                    pos: drag_end,
                    button: PointerButton::Middle,
                    pressed: false,
                    modifiers: Default::default(),
                }],
                ..Default::default()
            },
            |ui| {
                let t = Tokens::get(ui.ctx());
                render_center_rules_assistant(
                    &mut app,
                    ui,
                    &t,
                    &mut state,
                    &layer,
                    &src_vals,
                    Some(&ts),
                    Some(&tex),
                    true,
                );
            },
        );
        out2c.textures_delta.clear();

        assert_ne!(
            state.assistant.atlas_canvas.view.offset, offset_before,
            "Middle-dragging the Rules Assistant atlas should pan the viewport"
        );

        // Primary-click on the centered atlas maps a tile to the active slot
        let tile_center = state
            .assistant
            .atlas_canvas
            .view
            .page_to_screen(Pos2::new(8.0, 8.0));
        let mut out3a = ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                events: vec![
                    Event::PointerMoved(tile_center),
                    Event::PointerButton {
                        pos: tile_center,
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers: Default::default(),
                    },
                ],
                ..Default::default()
            },
            |ui| {
                let t = Tokens::get(ui.ctx());
                render_center_rules_assistant(
                    &mut app,
                    ui,
                    &t,
                    &mut state,
                    &layer,
                    &src_vals,
                    Some(&ts),
                    Some(&tex),
                    true,
                );
            },
        );
        out3a.textures_delta.clear();
        let mut out3b = ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                events: vec![Event::PointerButton {
                    pos: tile_center,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Default::default(),
                }],
                ..Default::default()
            },
            |ui| {
                let t = Tokens::get(ui.ctx());
                render_center_rules_assistant(
                    &mut app,
                    ui,
                    &t,
                    &mut state,
                    &layer,
                    &src_vals,
                    Some(&ts),
                    Some(&tex),
                    true,
                );
            },
        );
        out3b.textures_delta.clear();
        assert_eq!(state.assistant.slot_tiles.get(&5), Some(&0));
    }
}
