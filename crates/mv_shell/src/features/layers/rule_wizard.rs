//! Center Area Mode 2: `AUTO-LAYER RULES ASSISTANT` (Batch 2 Screenshots 2–4).
//! Displays IntGrid value pickers + Auto-Rendered Tiles slot template grids on the left,
//! and an interactive Tileset Atlas picker occupying the wide Center canvas on the right.

use std::collections::HashSet;

use egui::{
    pos2, vec2, Button, Color32, ComboBox, CornerRadius, Frame, Margin, PointerButton, Rect,
    RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui,
};
use mv_canvas::theme::Tokens;
use mv_core::defs::{IntGridValueDef, LayerDef, TilesetDef};
use mv_core::id::AutoRuleGroupId;
use mv_feature_layers::{
    build_wizard_group, ApplyAutoRuleWizardCommand, AutoRuleWizardPreset, AutoRuleWizardSpec,
    AUTOTILE_ASSISTANT_SLOTS,
};
use mv_feature_tileset::compute_tileset_grid;

use super::rule_pattern_widget::draw_tile_in_rect;
use super::state::{CenterAutoMode, LayerViewState};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::atlas_canvas::{
    load_page_background, page_bg_uv, render_atlas_canvas, AtlasEvent, TileOverlayCallback,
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
    let left_w = 336.0f32.min((total_w * 0.48).max(240.0));
    let gap = 12.0;
    let atlas_w = (total_w - left_w - gap).max(200.0);
    let footer_h = CONTROL_HEIGHT_COMPACT + 32.0;
    let body_h = (total_h - footer_h).max(160.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;

        // Left Assistant Form (locked fixed bounds + internal vertical scroll so it never stretches the dialog)
        crate::shared::ui::split_panel::lock_fixed_bounds(ui, vec2(left_w, body_h), |ui| {
            let mut scroll = egui::style::ScrollStyle::thin();
            scroll.floating_allocated_width = 0.0;
            ui.style_mut().spacing.scroll = scroll;
            egui::ScrollArea::vertical()
                .id_salt(("asst_left_scroll", def.id))
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width((left_w - 6.0).max(160.0));
                    render_assistant_left_form(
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
        crate::shared::ui::split_panel::lock_fixed_bounds(ui, vec2(atlas_w, body_h), |ui| {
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

    render_assistant_footer(app, ui, t, state, def, interactive);
}

fn render_assistant_footer(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    interactive: bool,
) {
    ui.add_space(10.0);
    ui.separator();
    ui.add_space(8.0);

    let has_int_grid_values = !def.int_grid_values.is_empty()
        || def
            .auto_source_layer_def_id
            .and_then(|sid| app.project.defs.layer(sid))
            .is_some_and(|src| !src.int_grid_values.is_empty());
    let is_editing = state.assistant.editing_group_id.is_some();
    let can_create = has_int_grid_values
        && (state.assistant.preset != AutoRuleWizardPreset::AssistantSlots
            || !state.assistant.slot_tiles.is_empty());
    let btn_w = 130.0;

    if !has_int_grid_values {
        ui.label(
            RichText::new("Add an IntGrid value first")
                .size(11.0)
                .color(t.muted),
        );
        ui.add_space(4.0);
    }

    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;

        let cancel_btn = Button::new(RichText::new("CANCEL").size(11.5).color(t.muted))
            .fill(t.sunken)
            .stroke(t.hairline())
            .corner_radius(CornerRadius::ZERO);
        if ui
            .add_sized([btn_w, CONTROL_HEIGHT_COMPACT], cancel_btn)
            .clicked()
            && interactive
        {
            state.assistant.editing_group_id = None;
            state.center_auto_mode = CenterAutoMode::RuleEditor;
        }

        let create_label = if is_editing {
            "UPDATE RULES"
        } else {
            "CREATE RULES"
        };
        let create_btn = Button::new(
            RichText::new(create_label)
                .size(11.5)
                .strong()
                .color(if can_create { t.invert_fg } else { t.muted }),
        )
        .fill(if can_create { t.accent } else { t.sunken })
        .corner_radius(CornerRadius::ZERO);
        if ui
            .add_enabled(
                can_create,
                create_btn.min_size(vec2(btn_w, CONTROL_HEIGHT_COMPACT)),
            )
            .clicked()
            && interactive
        {
            let target_gid = state.assistant.editing_group_id.unwrap_or_else(|| {
                AutoRuleGroupId(
                    def.auto_rule_groups
                        .iter()
                        .map(|g| g.id.0)
                        .max()
                        .unwrap_or(0)
                        .saturating_add(1),
                )
            });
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
                tileset_id: state.active_auto_tileset_id,
                exclude_uid: state.assistant.exclude_uid,
            };
            let mut grp = build_wizard_group(target_gid, next_rid, &spec);
            if state.assistant.terrain_locked {
                grp.terrain_locked = true;
            }
            let first_rid = grp.rules.first().map(|r| r.id);
            if let Some(edit_gid) = state.assistant.editing_group_id.take() {
                app.execute_command(Box::new(mv_feature_layers::ReplaceWizardGroupCommand::new(
                    def.id,
                    edit_gid,
                    grp.rules,
                    grp.wizard_settings,
                )));
                state.selected_group_id = Some(edit_gid);
            } else {
                app.execute_command(Box::new(ApplyAutoRuleWizardCommand::new(def.id, grp)));
                state.selected_group_id = Some(target_gid);
            }
            state.selected_rule_id = first_rid;
            state.center_auto_mode = CenterAutoMode::RuleEditor;
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn render_assistant_left_form(
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    source_values: &[IntGridValueDef],
    tileset: Option<&TilesetDef>,
    tileset_tex: Option<&TextureHandle>,
    interactive: bool,
) {
    // EXCLUDE TILES (optional, stamped into the center cell of every generated rule)
    ui.label(
        RichText::new("EXCLUDE TILES")
            .size(11.0)
            .strong()
            .color(t.accent_ink),
    );
    ui.separator();
    let excl_lbl = state
        .assistant
        .exclude_uid
        .and_then(|u| def.exclude_tiles.iter().find(|e| e.uid == u))
        .map(|e| e.name.as_str())
        .unwrap_or("None");
    ComboBox::from_id_salt(("asst_exclude_uid", def.id))
        .selected_text(excl_lbl)
        .width(ui.available_width())
        .truncate()
        .show_ui(ui, |ui| {
            if ui
                .selectable_label(state.assistant.exclude_uid.is_none(), "None")
                .clicked()
            {
                state.assistant.exclude_uid = None;
            }
            for ex in &def.exclude_tiles {
                let marker_col = super::exclude_tiles_col::exclude_marker_color(ex, t);
                let sel = state.assistant.exclude_uid == Some(ex.uid);
                let label = format!("{} {}", mv_canvas::icons::Icon::Prohibit.glyph(), ex.name);
                if ui
                    .selectable_label(sel, RichText::new(label).color(marker_col))
                    .clicked()
                {
                    state.assistant.exclude_uid = Some(ex.uid);
                }
            }
        });
    if def.exclude_tiles.is_empty() {
        ui.label(
            RichText::new("Add items in the EXCLUDE TILES panel.")
                .size(10.0)
                .color(t.muted),
        );
    } else {
        ui.label(
            RichText::new(
                "Cells will not match where an earlier rule already placed one of these tiles.",
            )
            .size(10.0)
            .color(t.muted),
        );
    }
    ui.add_space(10.0);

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
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("2. GROUP OF RULES NAME")
                .size(11.0)
                .strong()
                .color(Color32::from_rgb(235, 185, 70)),
        );
        if state.assistant.terrain_locked {
            ui.label(
                RichText::new("TERRAIN (LOCKED)")
                    .size(10.0)
                    .strong()
                    .color(t.accent_ink),
            );
        }
    });
    ui.separator();
    ui.add(
        egui::TextEdit::singleline(&mut state.assistant.group_name)
            .desired_width(ui.available_width()),
    );

    ui.add_space(8.0);
    // 3. AUTO-RENDERED TILES
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("3. AUTO-RENDERED TILES")
                .size(11.0)
                .strong()
                .color(Color32::from_rgb(235, 185, 70)),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut tint = state
                .assistant
                .template_color
                .map(|c| Color32::from_rgba_unmultiplied(c[0], c[1], c[2], 255))
                .unwrap_or(t.accent);
            if state.assistant.template_color.is_some() && ui.small_button("Reset").clicked() {
                state.assistant.template_color = None;
            }
            if ui
                .color_edit_button_srgba(&mut tint)
                .on_hover_text("Customize TopDown template tile color")
                .changed()
            {
                state.assistant.template_color = Some([tint.r(), tint.g(), tint.b(), 255]);
            }
        });
    });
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

    let tmpl_tint = state
        .assistant
        .template_color
        .map(|c| Color32::from_rgba_unmultiplied(c[0], c[1], c[2], 255))
        .unwrap_or(t.accent);

    // 47-tile SVG slot grids side-by-side: 4x4 primary + 7x5 extended blob variants
    let card_bg = load_page_background(ui.ctx(), &mut state.assistant.page_bg);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        render_slot_panel(
            ui,
            t,
            state,
            0,
            4,
            4,
            26.0,
            tileset,
            tileset_tex,
            card_bg.as_ref(),
            tmpl_tint,
            interactive,
        );
        render_slot_panel(
            ui,
            t,
            state,
            1,
            7,
            5,
            26.0,
            tileset,
            tileset_tex,
            card_bg.as_ref(),
            tmpl_tint,
            interactive,
        );
    });
    ui.horizontal(|ui| {
        let can_auto = tileset.is_some() && tileset_tex.is_some() && interactive;
        if ui
            .add_enabled(can_auto, egui::Button::new("Auto Select"))
            .on_hover_text("Auto-map all 47 slots in order from a standard 12x4 autotile sheet")
            .clicked()
        {
            if let (Some(ts), Some(tex)) = (tileset, tileset_tex) {
                auto_select_assistant_slots(&mut state.assistant.slot_tiles, ts, tex.size_vec2());
            }
        }
        if !state.assistant.slot_tiles.is_empty()
            && ui
                .add_enabled(interactive, egui::Button::new("Clear"))
                .clicked()
        {
            state.assistant.slot_tiles.clear();
        }
        ui.label(
            RichText::new("Click a slot, then click a tile on the Tileset to map it.")
                .size(10.0)
                .color(t.muted),
        );
    });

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
}

#[derive(Clone, Copy)]
struct SvgFillRect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    opacity: f32,
}

fn auto_rule_svg_source(svg_row: u8, svg_col: u8) -> Option<&'static str> {
    Some(match (svg_row, svg_col) {
        (0, 0) => include_str!("../../../../../assets/Auto Rules/tile_r0_c0.svg"),
        (0, 1) => include_str!("../../../../../assets/Auto Rules/tile_r0_c1.svg"),
        (0, 2) => include_str!("../../../../../assets/Auto Rules/tile_r0_c2.svg"),
        (0, 3) => include_str!("../../../../../assets/Auto Rules/tile_r0_c3.svg"),
        (0, 4) => include_str!("../../../../../assets/Auto Rules/tile_r0_c4.svg"),
        (0, 5) => include_str!("../../../../../assets/Auto Rules/tile_r0_c5.svg"),
        (0, 6) => include_str!("../../../../../assets/Auto Rules/tile_r0_c6.svg"),
        (0, 7) => include_str!("../../../../../assets/Auto Rules/tile_r0_c7.svg"),
        (0, 8) => include_str!("../../../../../assets/Auto Rules/tile_r0_c8.svg"),
        (0, 9) => include_str!("../../../../../assets/Auto Rules/tile_r0_c9.svg"),
        (1, 0) => include_str!("../../../../../assets/Auto Rules/tile_r1_c0.svg"),
        (1, 1) => include_str!("../../../../../assets/Auto Rules/tile_r1_c1.svg"),
        (1, 2) => include_str!("../../../../../assets/Auto Rules/tile_r1_c2.svg"),
        (1, 3) => include_str!("../../../../../assets/Auto Rules/tile_r1_c3.svg"),
        (1, 4) => include_str!("../../../../../assets/Auto Rules/tile_r1_c4.svg"),
        (1, 5) => include_str!("../../../../../assets/Auto Rules/tile_r1_c5.svg"),
        (1, 6) => include_str!("../../../../../assets/Auto Rules/tile_r1_c6.svg"),
        (1, 7) => include_str!("../../../../../assets/Auto Rules/tile_r1_c7.svg"),
        (1, 8) => include_str!("../../../../../assets/Auto Rules/tile_r1_c8.svg"),
        (1, 9) => include_str!("../../../../../assets/Auto Rules/tile_r1_c9.svg"),
        (2, 0) => include_str!("../../../../../assets/Auto Rules/tile_r2_c0.svg"),
        (2, 1) => include_str!("../../../../../assets/Auto Rules/tile_r2_c1.svg"),
        (2, 2) => include_str!("../../../../../assets/Auto Rules/tile_r2_c2.svg"),
        (2, 3) => include_str!("../../../../../assets/Auto Rules/tile_r2_c3.svg"),
        (2, 4) => include_str!("../../../../../assets/Auto Rules/tile_r2_c4.svg"),
        (2, 5) => include_str!("../../../../../assets/Auto Rules/tile_r2_c5.svg"),
        (2, 6) => include_str!("../../../../../assets/Auto Rules/tile_r2_c6.svg"),
        (2, 7) => include_str!("../../../../../assets/Auto Rules/tile_r2_c7.svg"),
        (2, 8) => include_str!("../../../../../assets/Auto Rules/tile_r2_c8.svg"),
        (2, 9) => include_str!("../../../../../assets/Auto Rules/tile_r2_c9.svg"),
        (2, 10) => include_str!("../../../../../assets/Auto Rules/tile_r2_c10.svg"),
        (3, 0) => include_str!("../../../../../assets/Auto Rules/tile_r3_c0.svg"),
        (3, 1) => include_str!("../../../../../assets/Auto Rules/tile_r3_c1.svg"),
        (3, 2) => include_str!("../../../../../assets/Auto Rules/tile_r3_c2.svg"),
        (3, 3) => include_str!("../../../../../assets/Auto Rules/tile_r3_c3.svg"),
        (3, 4) => include_str!("../../../../../assets/Auto Rules/tile_r3_c4.svg"),
        (3, 5) => include_str!("../../../../../assets/Auto Rules/tile_r3_c5.svg"),
        (3, 6) => include_str!("../../../../../assets/Auto Rules/tile_r3_c6.svg"),
        (3, 7) => include_str!("../../../../../assets/Auto Rules/tile_r3_c7.svg"),
        (3, 8) => include_str!("../../../../../assets/Auto Rules/tile_r3_c8.svg"),
        (3, 9) => include_str!("../../../../../assets/Auto Rules/tile_r3_c9.svg"),
        (3, 10) => include_str!("../../../../../assets/Auto Rules/tile_r3_c10.svg"),
        (4, 4) => include_str!("../../../../../assets/Auto Rules/tile_r4_c4.svg"),
        (4, 5) => include_str!("../../../../../assets/Auto Rules/tile_r4_c5.svg"),
        (4, 6) => include_str!("../../../../../assets/Auto Rules/tile_r4_c6.svg"),
        (4, 7) => include_str!("../../../../../assets/Auto Rules/tile_r4_c7.svg"),
        (4, 8) => include_str!("../../../../../assets/Auto Rules/tile_r4_c8.svg"),
        _ => return None,
    })
}

fn svg_attr_f32(tag: &str, name: &str) -> Option<f32> {
    let key = format!("{name}=\"");
    let start = tag.find(&key)? + key.len();
    let end = tag[start..].find('"')? + start;
    tag[start..end].parse::<f32>().ok()
}

fn parse_svg_path_rects(d: &str, opacity: f32, out: &mut Vec<SvgFillRect>) {
    for sub in d.split('M').skip(1) {
        let Some(h_pos) = sub.find('h') else {
            continue;
        };
        let xy = sub[..h_pos].trim();
        let mut xy_parts = xy
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|s| !s.is_empty());
        let (Some(xs), Some(ys)) = (xy_parts.next(), xy_parts.next()) else {
            continue;
        };
        let (Ok(x), Ok(y)) = (xs.parse::<f32>(), ys.parse::<f32>()) else {
            continue;
        };
        let rest_h = &sub[h_pos + 1..];
        let Some(v_pos) = rest_h.find('v') else {
            continue;
        };
        let Ok(w) = rest_h[..v_pos].trim().parse::<f32>() else {
            continue;
        };
        let rest_v = &rest_h[v_pos + 1..];
        let v_end = rest_v
            .find(|c: char| c.is_ascii_alphabetic())
            .unwrap_or(rest_v.len());
        let Ok(h) = rest_v[..v_end].trim().parse::<f32>() else {
            continue;
        };
        if w > 0.0 && h > 0.0 {
            out.push(SvgFillRect {
                x,
                y,
                w,
                h,
                opacity,
            });
        }
    }
}

fn parse_svg_fill_rects(svg: &str) -> Vec<SvgFillRect> {
    let mut out = Vec::new();
    let mut rest = svg;
    while let Some(pos) = rest.find("<rect ") {
        let after = &rest[pos + 6..];
        let Some(end) = after.find('>') else {
            break;
        };
        let tag = &after[..end];
        if tag.contains("class=\"tile-fill\"") {
            let x = svg_attr_f32(tag, "x").unwrap_or(0.0);
            let y = svg_attr_f32(tag, "y").unwrap_or(0.0);
            let w = svg_attr_f32(tag, "width").unwrap_or(0.0);
            let h = svg_attr_f32(tag, "height").unwrap_or(0.0);
            let opacity = svg_attr_f32(tag, "opacity").unwrap_or(1.0);
            if w > 0.0 && h > 0.0 {
                out.push(SvgFillRect {
                    x,
                    y,
                    w,
                    h,
                    opacity,
                });
            }
        }
        rest = &after[end + 1..];
    }
    let mut g_rest = svg;
    while let Some(g_pos) = g_rest.find("<g ") {
        let after_g = &g_rest[g_pos + 3..];
        let Some(g_end) = after_g.find('>') else {
            break;
        };
        let g_tag = &after_g[..g_end];
        if g_tag.contains("class=\"tile-fill\"") {
            let opacity = svg_attr_f32(g_tag, "opacity").unwrap_or(1.0);
            let inner_end = after_g[g_end + 1..]
                .find("</g>")
                .unwrap_or(after_g.len() - (g_end + 1));
            let mut inner = &after_g[g_end + 1..g_end + 1 + inner_end];
            while let Some(p_pos) = inner.find("d=\"") {
                let d_start = &inner[p_pos + 3..];
                let Some(d_end) = d_start.find('"') else {
                    break;
                };
                parse_svg_path_rects(&d_start[..d_end], opacity, &mut out);
                inner = &d_start[d_end + 1..];
            }
        }
        g_rest = &after_g[g_end + 1..];
    }
    out
}

fn paint_svg_template_tile(
    painter: &egui::Painter,
    rect: Rect,
    svg_row: u8,
    svg_col: u8,
    tint: Color32,
) {
    let Some(svg) = auto_rule_svg_source(svg_row, svg_col) else {
        return;
    };
    let sx = rect.width() / 16.0;
    let sy = rect.height() / 16.0;
    for r in parse_svg_fill_rects(svg) {
        let rr = Rect::from_min_size(
            pos2(rect.min.x + r.x * sx, rect.min.y + r.y * sy),
            vec2(r.w * sx, r.h * sy),
        );
        let col = if r.opacity < 0.99 {
            tint.gamma_multiply(r.opacity)
        } else {
            tint
        };
        painter.rect_filled(rr, CornerRadius::ZERO, col);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_slot_panel(
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    panel_id: u8,
    cols: u8,
    rows: u8,
    cell: f32,
    tileset: Option<&TilesetDef>,
    tileset_tex: Option<&TextureHandle>,
    card_bg: Option<&TextureHandle>,
    tmpl_tint: Color32,
    interactive: bool,
) {
    let gap = 1.0;
    let pad = 4.0;
    let total_w = cols as f32 * cell + (cols.saturating_sub(1)) as f32 * gap + 2.0 * pad;
    let total_h = rows as f32 * cell + (rows.saturating_sub(1)) as f32 * gap + 2.0 * pad;
    let (card, _) = ui.allocate_exact_size(vec2(total_w, total_h), Sense::hover());
    ui.painter().rect_filled(card, CornerRadius::ZERO, t.sunken);
    if let Some(bg) = card_bg {
        ui.painter()
            .with_clip_rect(card)
            .image(bg.id(), card, page_bg_uv(card), Color32::WHITE);
    }
    ui.painter().rect_stroke(
        card,
        CornerRadius::ZERO,
        Stroke::new(1.0, t.line_strong),
        StrokeKind::Inside,
    );
    let rect = card.shrink(pad);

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
            if let Some(tid) = mapped_tid {
                draw_tile_in_rect(
                    &p,
                    r,
                    tileset,
                    tileset_tex,
                    tid,
                    false,
                    false,
                    Color32::WHITE,
                );
            } else {
                paint_svg_template_tile(&p, r, slot.svg_row, slot.svg_col, tmpl_tint);
            }
            let stroke = if is_sel {
                Some(Stroke::new(2.0, Color32::from_rgb(100, 220, 120)))
            } else if resp.hovered() {
                Some(Stroke::new(1.0, t.ink_strong))
            } else {
                None
            };
            if let Some(stroke) = stroke {
                p.rect_stroke(r, CornerRadius::ZERO, stroke, StrokeKind::Inside);
            }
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
        .fill(t.sunken)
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
            let mapped_tiles: HashSet<u32> = state.assistant.slot_tiles.values().copied().collect();
            let enum_def = ts
                .marking
                .source_enum
                .and_then(|eid| app.project.defs.enum_def(eid));

            let mut overlay = |painter: &egui::Painter, (col, row): (u32, u32), cell_rect: Rect| {
                let tid = grid.tile_id(col, row);
                if let Some(tag_id) = ts.marking.tags_at(tid).first() {
                    if let Some(col_arr) = enum_def.and_then(|ed| ed.value(tag_id)).map(|v| v.color)
                    {
                        let mc = Color32::from_rgba_unmultiplied(
                            col_arr[0], col_arr[1], col_arr[2], 210,
                        );
                        painter.rect_stroke(
                            cell_rect.shrink(1.0),
                            CornerRadius::ZERO,
                            Stroke::new(1.5, mc),
                            StrokeKind::Inside,
                        );
                    }
                }
                if ts.animations.contains_key(&tid) {
                    let badge = Rect::from_min_size(cell_rect.min + vec2(1.0, 1.0), vec2(7.0, 7.0));
                    painter.rect_filled(badge, CornerRadius::ZERO, Color32::from_rgb(80, 210, 120));
                }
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
            let page_bg = load_page_background(ui.ctx(), &mut state.assistant.page_bg);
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

fn auto_select_assistant_slots(
    slot_tiles: &mut std::collections::BTreeMap<usize, u32>,
    ts: &mv_core::defs::TilesetDef,
    tex_size: egui::Vec2,
) {
    let tw = ts.tile_size.x.max(1);
    let th = ts.tile_size.y.max(1);
    let eff_w = (tex_size.x as u32).saturating_sub(ts.padding * 2);
    let eff_h = (tex_size.y as u32).saturating_sub(ts.padding * 2);
    let cols = (eff_w + ts.spacing)
        .checked_div(tw + ts.spacing)
        .unwrap_or(1)
        .max(1);
    let rows = (eff_h + ts.spacing)
        .checked_div(th + ts.spacing)
        .unwrap_or(1)
        .max(1);

    slot_tiles.clear();
    for (idx, slot) in AUTOTILE_ASSISTANT_SLOTS.iter().enumerate() {
        let atlas_col = if slot.panel == 0 {
            slot.col as u32
        } else {
            4 + slot.col as u32
        };
        let atlas_row = slot.row as u32;
        if atlas_col < cols && atlas_row < rows {
            slot_tiles.insert(idx, atlas_row * cols + atlas_col);
        }
    }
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
    use mv_canvas::theme::{self, ThemeChoice, Tokens};
    use mv_core::defs::{IntGridValueDef, LayerDef, TilesetDef};
    use mv_core::id::{LayerDefId, TilesetDefId};
    use mv_core::layer::LayerKind;
    use mv_core::project::Project;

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

    #[test]
    fn all_47_svg_templates_parse_non_empty_fill_rects() {
        use super::{auto_rule_svg_source, parse_svg_fill_rects};
        use mv_feature_layers::wizard::AUTOTILE_ASSISTANT_SLOTS;

        assert_eq!(AUTOTILE_ASSISTANT_SLOTS.len(), 47);
        for slot in AUTOTILE_ASSISTANT_SLOTS {
            let svg = auto_rule_svg_source(slot.svg_row, slot.svg_col)
                .expect("every slot must have an embedded SVG");
            let rects = parse_svg_fill_rects(svg);
            assert!(
                !rects.is_empty(),
                "slot {} (r{} c{}) parsed 0 fill rects",
                slot.label,
                slot.svg_row,
                slot.svg_col
            );
        }
    }

    #[test]
    fn auto_select_maps_all_47_slots_for_12x4_sheet() {
        let ts = TilesetDef {
            id: TilesetDefId(1),
            name: "Grass".to_string(),
            path: "grass.png".to_string(),
            tile_size: glam::UVec2::new(16, 16),
            spacing: 0,
            padding: 0,
            ..Default::default()
        };
        let mut map = std::collections::BTreeMap::new();
        super::auto_select_assistant_slots(&mut map, &ts, egui::vec2(192.0, 80.0));
        assert_eq!(map.len(), 47);
        assert_eq!(map.get(&0), Some(&0));
        assert!(map.values().any(|&tid| tid == 4));
    }
}
