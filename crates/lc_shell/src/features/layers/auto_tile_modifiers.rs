//! Right-panel sub-views for `AUTO TILE`:
//! - 1:1 IntGrid Value Palette (in `Auto Layer` top-right tab)
//! - Group Properties (in `Group Properties` top-right tab)
//! - Live 7x7 Sandbox Preview (in `Preview` bottom-right tab)
//! - Rule Properties + Modulo/Perlin modal triggers (in `Properties` bottom-right tab)

use egui::{
    pos2, vec2, Align2, Button, Color32, ComboBox, CornerRadius, DragValue, FontId, Rect, RichText,
    Sense, Stroke, StrokeKind, TextEdit, TextureHandle, Ui,
};
use lc_canvas::icons::Icon;
use lc_canvas::theme::Tokens;
use lc_core::auto_rules::{
    AutoLayerRuleDef, AutoLayerRuleGroup, AutoRuleCheckerMode, AutoRuleTileMode, AutoTileRect,
    BiomeRequirementMode, IntGridValueGroupDef, ANY_NON_ZERO_PATTERN, GROUP_PATTERN_BASE,
};
use lc_core::defs::{IntGridValueDef, LayerDef, TilesetDef};
use lc_core::fields::FieldType;
use lc_feature_layers::{UpdateAutoRuleCommand, UpdateAutoRuleGroupCommand};
use lc_ui_api::AssetService;

use super::rule_pattern_widget::{
    draw_diagonal_hatch, paint_intgrid_value_visual, render_sandbox_preview,
};
use super::state::{AutoRuleModalKind, LayerViewState};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::checkbox::styled_checkbox;
use crate::shared::ui::tile_picker::{TilePickerEvent, TilesetData};

/// Renders the 1:1 square IntGrid Value Palette inside the top-right `Auto Layer` tab.
#[allow(clippy::too_many_arguments)]
pub fn render_intgrid_value_palette(
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    source_values: &[IntGridValueDef],
    source_groups: &[IntGridValueGroupDef],
    icon_tileset: Option<&TilesetDef>,
    icon_tex: Option<&TextureHandle>,
    interactive: bool,
) {
    ui.label(
        RichText::new("INTGRID VALUE")
            .size(10.5)
            .strong()
            .color(t.muted),
    );
    ui.add_space(4.0);

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(5.0, 5.0);
        for val in source_values {
            let active = state.pattern_brush_value == val.value;
            let vc = Color32::from_rgba_unmultiplied(val.color[0], val.color[1], val.color[2], 255);
            // Strictly 1:1 square card (`48x48`)
            let card_sz = vec2(48.0, 48.0);
            let (cr, resp) = ui.allocate_exact_size(card_sz, Sense::click());
            if ui.is_rect_visible(cr) {
                let cp = ui.painter().with_clip_rect(cr);
                cp.rect_filled(cr, CornerRadius::ZERO, t.sunken);
                let top_r = Rect::from_min_max(cr.min, pos2(cr.max.x, cr.max.y - 15.0));
                paint_intgrid_value_visual(
                    &cp,
                    top_r,
                    val.value,
                    source_values,
                    source_groups,
                    icon_tileset,
                    icon_tex,
                    false,
                );
                let bot_r = Rect::from_min_max(pos2(cr.min.x, cr.max.y - 15.0), cr.max);
                cp.rect_filled(bot_r, CornerRadius::ZERO, vc.gamma_multiply(0.85));
                cp.text(
                    bot_r.center(),
                    Align2::CENTER_CENTER,
                    if val.name.is_empty() {
                        format!("#{}", val.value)
                    } else {
                        val.name.chars().take(7).collect()
                    },
                    FontId::proportional(9.0),
                    Color32::WHITE,
                );
                let b = if active {
                    Stroke::new(2.0, t.ink_strong)
                } else {
                    t.hairline()
                };
                cp.rect_stroke(cr, CornerRadius::ZERO, b, StrokeKind::Inside);
            }
            if resp.clicked() && interactive {
                state.pattern_brush_value = val.value;
            }
            resp.on_hover_text(format!("#{} {}", val.value, val.name));
        }
    });

    ui.add_space(5.0);
    let active_any = state.pattern_brush_value == ANY_NON_ZERO_PATTERN;
    let any_w = ui.available_width().max(120.0);
    let (any_r, any_resp) = ui.allocate_exact_size(vec2(any_w, 24.0), Sense::click());
    if ui.is_rect_visible(any_r) {
        let ap = ui.painter().with_clip_rect(any_r);
        ap.rect_filled(any_r, CornerRadius::ZERO, t.canvas);
        draw_diagonal_hatch(&ap, any_r, Color32::from_white_alpha(18));
        ap.text(
            any_r.center(),
            Align2::CENTER_CENTER,
            "\"Any value\" / \"No value\"",
            FontId::proportional(10.0),
            t.ink_strong,
        );
        ap.rect_stroke(
            any_r,
            CornerRadius::ZERO,
            if active_any {
                Stroke::new(1.5, t.accent)
            } else {
                t.hairline()
            },
            StrokeKind::Inside,
        );
    }
    if any_resp.clicked() && interactive {
        state.pattern_brush_value = ANY_NON_ZERO_PATTERN;
    }

    if !source_groups.is_empty() {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for g in source_groups {
                let gcode = GROUP_PATTERN_BASE + g.uid as i32;
                let act = state.pattern_brush_value == gcode;
                let btn = Button::new(
                    RichText::new(format!("G:{}", g.name))
                        .size(10.0)
                        .color(t.ink_strong),
                )
                .fill(if act { t.accent } else { t.sunken })
                .stroke(t.hairline())
                .corner_radius(CornerRadius::ZERO);
                if ui.add(btn).clicked() && interactive {
                    state.pattern_brush_value = gcode;
                }
            }
        });
    }
}

/// Renders the LDtk-style `Group Properties` tab inside the top-right dock panel.
pub fn render_group_properties_tab(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    selected_group: Option<&AutoLayerRuleGroup>,
    interactive: bool,
) {
    let Some(group) = selected_group else {
        ui.label(
            RichText::new("Select a rule group on the left to edit its properties.")
                .size(11.5)
                .color(t.muted),
        );
        return;
    };

    let mut grp_draft = group.clone();
    let mut grp_changed = false;

    ui.horizontal(|ui| {
        ui.label(RichText::new("Name:").size(11.0).color(t.muted));
        let name_w = (ui.available_width() - 4.0).max(80.0);
        if ui
            .add(TextEdit::singleline(&mut grp_draft.name).desired_width(name_w))
            .changed()
            && interactive
        {
            grp_changed = true;
        }
    });

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        if styled_checkbox(ui, t, &mut grp_draft.active, "Active").changed() && interactive {
            grp_changed = true;
        }
        if styled_checkbox(ui, t, &mut grp_draft.is_optional, "Optional").changed() && interactive {
            grp_changed = true;
        }
    });

    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Color:").size(11.0).color(t.muted));
        let mut c = grp_draft
            .color
            .map(|rgba| Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], 255))
            .unwrap_or(t.accent);
        if ui.color_edit_button_srgba(&mut c).changed() && interactive {
            grp_draft.color = Some([c.r(), c.g(), c.b(), 255]);
            grp_changed = true;
        }
        if grp_draft.color.is_some() && ui.small_button("Reset").clicked() && interactive {
            grp_draft.color = None;
            grp_changed = true;
        }
    });

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(4.0);

    // Biome Enum conditions (resolved from def.biome_field_id -> EnumDef)
    ui.label(
        RichText::new("BIOME CONDITIONS")
            .size(10.5)
            .strong()
            .color(t.muted),
    );
    ui.add_space(3.0);

    let biome_enum = def.biome_field_id.and_then(|fid| {
        app.project
            .defs
            .entities
            .iter()
            .flat_map(|e| e.fields.iter())
            .find(|f| f.id == fid)
            .and_then(|f| match &f.field_type {
                FieldType::Enum(eid) => app.project.defs.enums.iter().find(|ed| ed.id == *eid),
                _ => None,
            })
            .cloned()
    });

    if let Some(enum_def) = biome_enum {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Mode:").size(11.0).color(t.muted));
            let mode_lbl = match grp_draft.biome_requirement_mode {
                BiomeRequirementMode::Require => "Require (any of)",
                BiomeRequirementMode::Exclude => "Exclude (none of)",
            };
            ComboBox::from_id_salt(("grp_biome_mode", group.id))
                .selected_text(mode_lbl)
                .width(140.0)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            grp_draft.biome_requirement_mode == BiomeRequirementMode::Require,
                            "Require (any of)",
                        )
                        .clicked()
                    {
                        grp_draft.biome_requirement_mode = BiomeRequirementMode::Require;
                        grp_changed = true;
                    }
                    if ui
                        .selectable_label(
                            grp_draft.biome_requirement_mode == BiomeRequirementMode::Exclude,
                            "Exclude (none of)",
                        )
                        .clicked()
                    {
                        grp_draft.biome_requirement_mode = BiomeRequirementMode::Exclude;
                        grp_changed = true;
                    }
                });
        });
        ui.add_space(4.0);

        if enum_def.values.is_empty() {
            ui.label(
                RichText::new(format!("Enum '{}' has no values yet.", enum_def.name))
                    .size(10.5)
                    .color(t.muted),
            );
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                for ev in &enum_def.values {
                    let selected = grp_draft.required_biome_values.iter().any(|v| v == &ev.id);
                    let ec =
                        Color32::from_rgba_unmultiplied(ev.color[0], ev.color[1], ev.color[2], 255);
                    let btn = Button::new(RichText::new(&ev.id).size(10.5).color(if selected {
                        Color32::WHITE
                    } else {
                        t.muted
                    }))
                    .fill(if selected {
                        ec.gamma_multiply(0.85)
                    } else {
                        t.sunken
                    })
                    .stroke(if selected {
                        Stroke::new(1.5, ec)
                    } else {
                        t.hairline()
                    })
                    .corner_radius(CornerRadius::ZERO);
                    if ui.add(btn).clicked() && interactive {
                        if selected {
                            grp_draft.required_biome_values.retain(|v| v != &ev.id);
                        } else {
                            grp_draft.required_biome_values.push(ev.id.clone());
                        }
                        grp_changed = true;
                    }
                }
            });
        }
    } else {
        ui.label(
            RichText::new(
                "No Biome enum assigned on this layer (set in LAYERS DEF -> Biome enum).",
            )
            .size(10.5)
            .color(t.muted),
        );
    }

    if grp_draft.uses_wizard {
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label(Icon::Lock.rich(ui.ctx(), 12.0, t.accent_ink));
            ui.label(
                RichText::new("Managed by Rules Assistant")
                    .size(11.0)
                    .color(t.muted),
            );
        });
        ui.add_space(4.0);
        let unlock_btn = Button::new(
            RichText::new("Unlock Rules (Edit Manually)")
                .size(11.0)
                .strong()
                .color(t.invert_fg),
        )
        .fill(t.accent)
        .corner_radius(CornerRadius::ZERO);
        if ui
            .add_sized([ui.available_width().max(140.0), 24.0], unlock_btn)
            .clicked()
            && interactive
        {
            grp_draft.uses_wizard = false;
            grp_changed = true;
            state.selected_rule_id = group.rules.first().map(|r| r.id);
        }
    }

    if grp_changed && grp_draft != *group {
        let stroke = group.id.0.wrapping_add(0x4155_4701);
        app.execute_command(Box::new(UpdateAutoRuleGroupCommand::with_stroke(
            def.id, grp_draft, stroke,
        )));
    }
}

/// Renders ONLY the Live 7x7 Sandbox Preview for the selected rule (`Preview` tab).
#[allow(clippy::too_many_arguments)]
pub fn render_right_preview_tab(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    source_values: &[IntGridValueDef],
    interactive: bool,
) {
    ui.horizontal(|ui| {
        ui.label(RichText::new("Paint:").size(11.0).color(t.muted));
        ComboBox::from_id_salt(("sandbox_paint_combo", def.id))
            .selected_text(format!("#{}", state.sandbox_paint_value))
            .width(86.0)
            .show_ui(ui, |ui| {
                if source_values.is_empty() {
                    ui.selectable_value(&mut state.sandbox_paint_value, 1, "#1 Solid");
                } else {
                    for v in source_values {
                        ui.selectable_value(
                            &mut state.sandbox_paint_value,
                            v.value,
                            format!("#{} {}", v.value, v.name),
                        );
                    }
                }
            });
        if ui.small_button("Clear").clicked() && interactive {
            state.sandbox_grid = lc_core::grid::Grid::new(7, 7, 0);
        }
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new("Biomes:").size(11.0).color(t.muted));
        ui.add(
            TextEdit::singleline(&mut state.sandbox_biomes_text)
                .hint_text("e.g. Tundra")
                .desired_width(136.0),
        );
    });
    ui.add_space(6.0);

    if state.selected_rule_id.is_none() {
        ui.label(
            RichText::new("Select a rule on the left to preview its output.")
                .size(11.0)
                .color(t.muted),
        );
        ui.add_space(6.0);
    }

    render_sandbox_preview(app, ui, t, state, def, source_values, interactive);
}

/// Renders ONLY the Rule Properties for the selected rule (`Properties` tab).
pub fn render_right_properties_tab(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    selected_group: Option<&AutoLayerRuleGroup>,
    selected_rule: Option<&AutoLayerRuleDef>,
    source_values: &[IntGridValueDef],
    interactive: bool,
) {
    if let Some(grp) = selected_group {
        if grp.uses_wizard {
            ui.label(
                RichText::new(format!(
                    "Group '{}' is managed by the Rules Assistant (locked).",
                    grp.name
                ))
                .size(11.0)
                .color(t.muted),
            );
            ui.add_space(6.0);
            let unlock_btn = Button::new(
                RichText::new("Unlock Rules (Edit Manually)")
                    .size(11.0)
                    .strong()
                    .color(t.invert_fg),
            )
            .fill(t.accent)
            .corner_radius(CornerRadius::ZERO);
            if ui
                .add_sized([ui.available_width().max(140.0), 24.0], unlock_btn)
                .clicked()
                && interactive
            {
                let mut upd = grp.clone();
                upd.uses_wizard = false;
                app.execute_command(Box::new(UpdateAutoRuleGroupCommand::new(def.id, upd)));
                state.selected_rule_id = grp.rules.first().map(|r| r.id);
            }
            return;
        }
    }

    let (Some(group), Some(rule)) = (selected_group, selected_rule) else {
        ui.label(
            RichText::new("Select a rule on the left to inspect its properties.")
                .size(11.0)
                .color(t.muted),
        );
        return;
    };

    let mut draft = rule.clone();
    let mut changed = false;

    ui.label(
        RichText::new(format!("RULE #{} PROPERTIES", rule.id.0))
            .size(11.0)
            .strong()
            .color(t.accent_ink),
    );
    ui.add_space(6.0);

    egui::Grid::new(("rule_prop_grid", rule.id))
        .num_columns(2)
        .spacing([10.0, 6.0])
        .show(ui, |ui| {
            ui.label(RichText::new("Chance (%)").size(11.0).color(t.muted));
            let mut pct = (draft.chance * 100.0).round() as i32;
            if ui
                .add(
                    DragValue::new(&mut pct)
                        .range(0..=100)
                        .speed(1.0)
                        .suffix("%"),
                )
                .changed()
            {
                draft.chance = (pct.clamp(0, 100) as f32) / 100.0;
                changed = true;
            }
            ui.end_row();

            ui.label(RichText::new("Alpha").size(11.0).color(t.muted));
            if ui
                .add(
                    DragValue::new(&mut draft.alpha)
                        .range(0.0..=1.0)
                        .speed(0.02),
                )
                .changed()
            {
                draft.alpha = draft.alpha.clamp(0.0, 1.0);
                changed = true;
            }
            ui.end_row();

            ui.label(RichText::new("Break on match").size(11.0).color(t.muted));
            if styled_checkbox(ui, t, &mut draft.break_on_match, "Stop cascade").changed() {
                changed = true;
            }
            ui.end_row();

            ui.label(RichText::new("Symmetry").size(11.0).color(t.muted));
            ui.horizontal(|ui| {
                if styled_checkbox(ui, t, &mut draft.flip_x, "Flip X").changed() {
                    changed = true;
                }
                if styled_checkbox(ui, t, &mut draft.flip_y, "Flip Y").changed() {
                    changed = true;
                }
            });
            ui.end_row();

            ui.label(RichText::new("Checker").size(11.0).color(t.muted));
            let chk_lbl = match draft.checker {
                AutoRuleCheckerMode::None => "None",
                AutoRuleCheckerMode::Horizontal => "Horizontal",
                AutoRuleCheckerMode::Vertical => "Vertical",
            };
            ComboBox::from_id_salt(("rule_detail_checker", rule.id))
                .selected_text(chk_lbl)
                .width(120.0)
                .show_ui(ui, |ui| {
                    for mode in [
                        AutoRuleCheckerMode::None,
                        AutoRuleCheckerMode::Horizontal,
                        AutoRuleCheckerMode::Vertical,
                    ] {
                        let lbl = match mode {
                            AutoRuleCheckerMode::None => "None",
                            AutoRuleCheckerMode::Horizontal => "Horizontal",
                            AutoRuleCheckerMode::Vertical => "Vertical",
                        };
                        if ui.selectable_label(draft.checker == mode, lbl).clicked() {
                            draft.checker = mode;
                            changed = true;
                        }
                    }
                });
            ui.end_row();

            ui.label(RichText::new("Out-of-bounds").size(11.0).color(t.muted));
            let oob_label = match draft.out_of_bounds_value {
                None => "Ignore outside bounds".to_string(),
                Some(0) => "Empty cells".to_string(),
                Some(v) => {
                    let name = source_values
                        .iter()
                        .find(|ig| ig.value == v)
                        .map(|ig| ig.name.as_str())
                        .unwrap_or("Value");
                    format!("{v} - {name}")
                }
            };
            ComboBox::from_id_salt(("rule_oob_policy", rule.id))
                .selected_text(oob_label)
                .width(146.0)
                .truncate()
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            draft.out_of_bounds_value.is_none(),
                            "Ignore outside bounds (default)",
                        )
                        .clicked()
                    {
                        draft.out_of_bounds_value = None;
                        changed = true;
                    }
                    if ui
                        .selectable_label(draft.out_of_bounds_value == Some(0), "Empty cells")
                        .clicked()
                    {
                        draft.out_of_bounds_value = Some(0);
                        changed = true;
                    }
                    for v in source_values {
                        if ui
                            .selectable_label(
                                draft.out_of_bounds_value == Some(v.value),
                                format!("{} - {}", v.value, v.name),
                            )
                            .clicked()
                        {
                            draft.out_of_bounds_value = Some(v.value);
                            changed = true;
                        }
                    }
                });
            ui.end_row();

            if draft.tile_mode == AutoRuleTileMode::Stamp {
                ui.label(RichText::new("Stamp Pivot").size(11.0).color(t.muted));
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            DragValue::new(&mut draft.pivot_x)
                                .range(0.0..=1.0)
                                .speed(0.1)
                                .prefix("X:"),
                        )
                        .changed()
                    {
                        draft.pivot_x = draft.pivot_x.clamp(0.0, 1.0);
                        changed = true;
                    }
                    if ui
                        .add(
                            DragValue::new(&mut draft.pivot_y)
                                .range(0.0..=1.0)
                                .speed(0.1)
                                .prefix("Y:"),
                        )
                        .changed()
                    {
                        draft.pivot_y = draft.pivot_y.clamp(0.0, 1.0);
                        changed = true;
                    }
                });
                ui.end_row();
            }
        });

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(8.0);

    // Modulo & Perlin modal triggers
    let half_w = ((ui.available_width() - 6.0) * 0.5).max(80.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let mod_on = draft.x_modulo > 1 || draft.y_modulo > 1;
        let mod_btn = Button::new(
            RichText::new(format!("Modulo ({}-{})", draft.x_modulo, draft.y_modulo))
                .size(11.0)
                .strong()
                .color(if mod_on { Color32::BLACK } else { t.ink_strong }),
        )
        .fill(if mod_on {
            Color32::from_rgb(205, 175, 45)
        } else {
            t.sunken
        })
        .stroke(t.hairline())
        .corner_radius(CornerRadius::ZERO);
        if ui.add_sized([half_w, 26.0], mod_btn).clicked() && interactive {
            state.active_rule_modal = Some((group.id, rule.id, AutoRuleModalKind::Modulo));
        }

        let perlin_on = draft.perlin_active;
        let perlin_btn = Button::new(
            RichText::new(if perlin_on {
                "Perlin (ON)"
            } else {
                "Perlin (OFF)"
            })
            .size(11.0)
            .strong()
            .color(if perlin_on {
                Color32::BLACK
            } else {
                t.ink_strong
            }),
        )
        .fill(if perlin_on {
            Color32::from_rgb(205, 175, 45)
        } else {
            t.sunken
        })
        .stroke(t.hairline())
        .corner_radius(CornerRadius::ZERO);
        if ui.add_sized([half_w, 26.0], perlin_btn).clicked() && interactive {
            state.active_rule_modal = Some((group.id, rule.id, AutoRuleModalKind::Perlin));
        }
    });

    if changed && draft != *rule {
        let stroke = rule.id.0.wrapping_add(0x4155_5401);
        app.execute_command(Box::new(UpdateAutoRuleCommand::with_stroke(
            def.id, group.id, draft, stroke,
        )));
    }
}

/// Polls and renders the visual `TilePicker` modal (Screenshot 14) for Auto-Rule output tiles/stamps.
pub fn render_auto_rule_tile_picker(
    app: &mut ShellApp,
    ui: &mut Ui,
    state: &mut LayerViewState,
    def: &LayerDef,
) {
    if !def.uses_auto_rules() {
        state.auto_tile_picker = None;
        return;
    }

    let Some((layer_id, group_id, rule_id, mut picker)) = state.auto_tile_picker.take() else {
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
    let tex_size = app
        .assets
        .load_texture(ui.ctx(), &ts.path)
        .ok()
        .map(|tex| tex.size_vec2());

    let mut close = false;
    let current_sel = picker.selected_tile_rect;
    match picker.show(ui.ctx(), &ts_data, current_sel) {
        TilePickerEvent::Selected(tile_rect) => {
            if let Some(rule) = def
                .rule_group(group_id)
                .and_then(|g| g.rule(rule_id))
                .cloned()
            {
                let tw = ts.tile_size.x.max(1);
                let eff_w = tex_size
                    .map(|sz| (sz.x as u32).saturating_sub(ts.padding * 2))
                    .unwrap_or(tw * (tile_rect.col + tile_rect.w).max(1));
                let cols = (eff_w + ts.spacing)
                    .checked_div(tw + ts.spacing)
                    .unwrap_or(1)
                    .max(1);

                let mut updated = rule;
                if updated.tile_mode == lc_core::auto_rules::AutoRuleTileMode::Stamp {
                    let mut stamp_tiles = Vec::new();
                    for dy in 0..tile_rect.h.max(1) {
                        for dx in 0..tile_rect.w.max(1) {
                            let tid = (tile_rect.row + dy) * cols + (tile_rect.col + dx);
                            stamp_tiles.push(tid);
                        }
                    }
                    updated.tile_rects.push(AutoTileRect::stamp_in_tileset(
                        stamp_tiles,
                        tile_rect.w.max(1),
                        tile_rect.h.max(1),
                        ts_id,
                    ));
                } else {
                    for dy in 0..tile_rect.h.max(1) {
                        for dx in 0..tile_rect.w.max(1) {
                            let tid = (tile_rect.row + dy) * cols + (tile_rect.col + dx);
                            updated
                                .tile_rects
                                .push(AutoTileRect::single_in_tileset(tid, ts_id));
                        }
                    }
                }
                app.execute_command(Box::new(UpdateAutoRuleCommand::new(
                    def.id, group_id, updated,
                )));
            }
            close = true;
        }
        TilePickerEvent::Closed => close = true,
        TilePickerEvent::None => {}
    }

    if !close && picker.is_open {
        state.auto_tile_picker = Some((layer_id, group_id, rule_id, picker));
    }
}
