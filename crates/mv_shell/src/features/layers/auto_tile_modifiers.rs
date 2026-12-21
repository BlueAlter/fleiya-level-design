//! Right-panel sub-views for `AUTO TILE`:
//! - 1:1 IntGrid Value Palette (in `Auto Layer` top-right tab)
//! - Group Properties (in `Group Properties` top-right tab)
//! - Live 7x7 Sandbox Preview (in `Preview` bottom-right tab)
//! - Rule Properties + Modulo/Perlin modal triggers (in `Properties` bottom-right tab)

use egui::{
    vec2, Align2, Button, Color32, ComboBox, CornerRadius, FontId, RichText, Sense, Stroke,
    StrokeKind, TextEdit, TextureHandle, Ui,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::combo_item::ComboUiExt;
use mv_core::auto_rules::{
    AutoLayerRuleGroup, AutoTileRect, BiomeRequirementMode, IntGridValueGroupDef,
    ANY_NON_ZERO_PATTERN, GROUP_PATTERN_BASE,
};
use mv_core::defs::{IntGridValueDef, LayerDef, TilesetDef};
use mv_core::fields::FieldType;
use mv_feature_layers::{
    AddAutoRuleGroupCommand, UpdateAutoRuleCommand, UpdateAutoRuleGroupCommand,
};
use mv_ui_api::AssetService;

use super::auto_tile_groups_col::{add_rule_to_group, clone_group_with_new_ids};
use super::auto_tile_rule_card::configure_layer_tile_picker;
use super::auto_tile_rule_props::section_card;
use super::group_context_menu::{biome_menu_items, GroupMenuAction};
use super::rule_pattern_widget::{
    draw_diagonal_hatch, draw_tile_ref_in_rect, draw_tileset_rect_in_rect,
    paint_intgrid_value_visual, render_sandbox_preview,
};
use super::state::LayerViewState;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::checkbox::styled_checkbox;
use crate::shared::ui::context_menu::{show_context_menu, MenuAnchor};
use crate::shared::ui::tile_picker::{TilePickerEvent, TilesetData};

/// Renders the 1:1 square IntGrid Value Palette inside the top-right `Auto Layer` tab.
#[allow(clippy::too_many_arguments)]
pub fn render_intgrid_value_palette(
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    source_values: &[IntGridValueDef],
    source_groups: &[IntGridValueGroupDef],
    exclude_defs: &[mv_core::auto_rules::ExcludeTileDef],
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
            let active =
                state.active_exclude_uid.is_none() && state.pattern_brush_value == val.value;
            // Strictly 1:1 square icon (`48x48`) without a bottom name bar
            let card_sz = vec2(48.0, 48.0);
            let (cr, resp) = ui.allocate_exact_size(card_sz, Sense::click());
            if ui.is_rect_visible(cr) {
                let cp = ui.painter().with_clip_rect(cr);
                cp.rect_filled(cr, CornerRadius::ZERO, t.sunken);
                paint_intgrid_value_visual(
                    &cp,
                    cr,
                    val.value,
                    source_values,
                    source_groups,
                    icon_tileset,
                    icon_tex,
                    false,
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
                state.sandbox_paint_value = val.value;
                state.active_exclude_uid = None;
            }
            resp.on_hover_text(format!("#{} {}", val.value, val.name));
        }
    });

    ui.add_space(5.0);
    let active_any =
        state.active_exclude_uid.is_none() && state.pattern_brush_value == ANY_NON_ZERO_PATTERN;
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
        state.active_exclude_uid = None;
    }

    if !source_groups.is_empty() {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for g in source_groups {
                let gcode = GROUP_PATTERN_BASE + g.uid as i32;
                let act = state.active_exclude_uid.is_none() && state.pattern_brush_value == gcode;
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
                    state.active_exclude_uid = None;
                }
            }
        });
    }

    if !exclude_defs.is_empty() {
        ui.add_space(8.0);
        ui.label(RichText::new("EXCLUDE").size(10.5).strong().color(t.muted));
        ui.add_space(4.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 3.0;
            for ex in exclude_defs {
                let active = state.active_exclude_uid == Some(ex.uid);
                let marker_col = super::exclude_tiles_col::exclude_marker_color(ex, t);
                let row_w = ui.available_width().max(1.0);
                let (r, resp) = ui.allocate_exact_size(vec2(row_w, 24.0), Sense::click());
                if ui.is_rect_visible(r) {
                    let bg = if active {
                        mv_canvas::theme::tint(marker_col, 0.20)
                    } else {
                        t.sunken
                    };
                    let stroke = if active {
                        Stroke::new(1.5, marker_col)
                    } else {
                        Stroke::new(1.5, t.line)
                    };
                    ui.painter().rect_filled(r, CornerRadius::same(3), bg);
                    ui.painter()
                        .rect_stroke(r, CornerRadius::same(3), stroke, StrokeKind::Inside);
                    mv_canvas::icons::paint_icon(
                        ui.painter(),
                        r.left_center() + vec2(12.0, 0.0),
                        Icon::Prohibit,
                        12.0,
                        marker_col,
                    );
                    ui.painter().text(
                        r.left_center() + vec2(26.0, 0.0),
                        Align2::LEFT_CENTER,
                        &ex.name,
                        FontId::proportional(11.0),
                        t.ink_strong,
                    );
                }
                if resp
                    .on_hover_text(
                        "Paint exclude condition on pattern cells (LMB set, RMB clear).\nOnly sees tiles from rules above.",
                    )
                    .clicked()
                    && interactive
                {
                    state.active_exclude_uid = if active { None } else { Some(ex.uid) };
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

    section_card(ui, t, "GENERAL", |ui| {
        egui::Grid::new(("grp_props_general_grid", group.id))
            .num_columns(2)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label(RichText::new("Name:").size(11.0).color(t.muted));
                let name_w = (ui.available_width() - 4.0).max(110.0);
                if ui
                    .add(TextEdit::singleline(&mut grp_draft.name).desired_width(name_w))
                    .changed()
                    && interactive
                {
                    grp_changed = true;
                }
                ui.end_row();

                ui.label(RichText::new("Flags:").size(11.0).color(t.muted));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    if styled_checkbox(ui, t, &mut grp_draft.active, "Active").changed()
                        && interactive
                    {
                        grp_changed = true;
                    }
                    if styled_checkbox(ui, t, &mut grp_draft.is_optional, "Optional").changed()
                        && interactive
                    {
                        grp_changed = true;
                    }
                });
                ui.end_row();
            });
    });

    section_card(ui, t, "APPEARANCE", |ui| {
        egui::Grid::new(("grp_props_appear_grid", group.id))
            .num_columns(2)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label(RichText::new("Color:").size(11.0).color(t.muted));
                ui.horizontal(|ui| {
                    let mut c = grp_draft
                        .color
                        .map(|rgba| Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], 255))
                        .unwrap_or(t.accent);
                    if ui.color_edit_button_srgba(&mut c).changed() && interactive {
                        grp_draft.color = Some([c.r(), c.g(), c.b(), 255]);
                        grp_changed = true;
                    }
                    if grp_draft.color.is_some()
                        && ui.add_enabled(interactive, Button::new("Reset")).clicked()
                        && interactive
                    {
                        grp_draft.color = None;
                        grp_changed = true;
                    }
                });
                ui.end_row();

                ui.label(RichText::new("Icon:").size(11.0).color(t.muted));
                ui.horizontal(|ui| {
                    let (icon_r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
                    let grp_col = grp_draft
                        .color
                        .map(|rgba| Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], 255))
                        .unwrap_or(t.accent);
                    ui.painter()
                        .rect_filled(icon_r, CornerRadius::ZERO, t.sunken);
                    draw_tileset_rect_in_rect(
                        app,
                        ui.ctx(),
                        ui.painter(),
                        icon_r,
                        grp_draft.icon,
                        grp_col,
                    );
                    ui.painter().rect_stroke(
                        icon_r,
                        CornerRadius::ZERO,
                        t.hairline(),
                        StrokeKind::Inside,
                    );

                    if ui
                        .add_enabled(interactive, Button::new("Choose..."))
                        .clicked()
                        && interactive
                    {
                        let icon_ts = grp_draft.icon.as_ref().map(|ic| ic.tileset_id);
                        if let Some(picker) =
                            configure_layer_tile_picker(app, state, def, icon_ts, None)
                        {
                            state.group_icon_picker = Some((group.id, picker));
                        }
                    }
                    if grp_draft.icon.is_some()
                        && ui.add_enabled(interactive, Button::new("Clear")).clicked()
                        && interactive
                    {
                        grp_draft.icon = None;
                        grp_changed = true;
                    }
                });
                ui.end_row();
            });
    });

    section_card(ui, t, "POLICY & BIOMES", |ui| {
        let current_oob: Option<i32> = grp_draft.rules.first().and_then(|r| r.out_of_bounds_value);
        let mixed_oob = grp_draft
            .rules
            .iter()
            .any(|r| r.out_of_bounds_value != current_oob);
        let oob_label = if grp_draft.rules.is_empty() {
            "No rules in group".to_string()
        } else if mixed_oob {
            "Mixed policies".to_string()
        } else {
            match current_oob {
                None => "Strict (never match outside bounds)".to_string(),
                Some(v) if v == ANY_NON_ZERO_PATTERN => "Any non-zero value".to_string(),
                Some(v) => format!("Treat outside as IntGrid #{v}"),
            }
        };

        let biome_summary = if grp_draft.required_biome_values.is_empty() {
            "Any biome (Configure...)".to_string()
        } else {
            let prefix = match grp_draft.biome_requirement_mode {
                BiomeRequirementMode::Require => "Require",
                BiomeRequirementMode::Exclude => "Exclude",
            };
            format!("{prefix}: {}", grp_draft.required_biome_values.join(", "))
        };

        egui::Grid::new(("grp_props_policy_grid", group.id))
            .num_columns(2)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label(RichText::new("Out-of-Bounds:").size(11.0).color(t.muted));
                let combo_w = ui.available_width().max(110.0);
                ui.add_enabled_ui(interactive && !grp_draft.rules.is_empty(), |ui| {
                    ComboBox::from_id_salt(("grp_props_oob_policy", group.id))
                        .selected_text(oob_label)
                        .width(combo_w)
                        .truncate()
                        .show_ui(ui, |ui| {
                            if ui
                                .combo_item(
                                    !mixed_oob && current_oob.is_none(),
                                    "Strict (never match outside bounds)",
                                )
                                .clicked()
                            {
                                for r in &mut grp_draft.rules {
                                    r.out_of_bounds_value = None;
                                }
                                grp_changed = true;
                            }
                            if ui
                                .combo_item(
                                    !mixed_oob && current_oob == Some(ANY_NON_ZERO_PATTERN),
                                    "Any non-zero value",
                                )
                                .clicked()
                            {
                                for r in &mut grp_draft.rules {
                                    r.out_of_bounds_value = Some(ANY_NON_ZERO_PATTERN);
                                }
                                grp_changed = true;
                            }
                            if ui
                                .combo_item(
                                    !mixed_oob
                                        && matches!(current_oob, Some(v) if v != ANY_NON_ZERO_PATTERN),
                                    "Treat outside as IntGrid #1",
                                )
                                .clicked()
                            {
                                for r in &mut grp_draft.rules {
                                    r.out_of_bounds_value = Some(1);
                                }
                                grp_changed = true;
                            }
                        });
                });
                ui.end_row();

                ui.label(RichText::new("Biomes:").size(11.0).color(t.muted));
                let btn_w = ui.available_width().max(110.0);
                let biome_btn = Button::new(
                    RichText::new(biome_summary)
                        .size(11.0)
                        .color(if grp_draft.required_biome_values.is_empty() {
                            t.ink
                        } else {
                            t.accent_ink
                        }),
                )
                .fill(if grp_draft.required_biome_values.is_empty() {
                    t.sunken
                } else {
                    t.accent.gamma_multiply(0.22)
                })
                .stroke(t.hairline())
                .corner_radius(CornerRadius::ZERO);
                let biome_resp =
                    ui.add_enabled(interactive, biome_btn.min_size(vec2(btn_w, 24.0)));
                if interactive {
                    let biome_enum = resolve_layer_biome_enum(app, def);
                    let value_icons = biome_enum
                        .as_ref()
                        .map(|enum_def| {
                            super::group_context_menu::resolve_biome_value_icons(
                                app,
                                ui.ctx(),
                                enum_def,
                            )
                        })
                        .unwrap_or_default();
                    let items = biome_menu_items(&grp_draft, biome_enum.as_ref(), &value_icons);
                    if let Some(action) =
                        show_context_menu(ui, MenuAnchor::button(&biome_resp), &items)
                    {
                        match action {
                            GroupMenuAction::SetBiomeMode(mode) => {
                                grp_draft.biome_requirement_mode = mode;
                                grp_changed = true;
                            }
                            GroupMenuAction::ToggleBiomeValue(index) => {
                                if let Some(value) =
                                    biome_enum.as_ref().and_then(|e| e.values.get(index))
                                {
                                    if let Some(pos) = grp_draft
                                        .required_biome_values
                                        .iter()
                                        .position(|v| v == &value.id)
                                    {
                                        grp_draft.required_biome_values.remove(pos);
                                    } else {
                                        grp_draft.required_biome_values.push(value.id.clone());
                                    }
                                    grp_changed = true;
                                }
                            }
                            _ => {}
                        }
                    }
                }
                ui.end_row();
            });

        if grp_draft.uses_wizard || grp_draft.terrain_locked {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(Icon::Lock.rich(ui.ctx(), 12.0, t.accent_ink));
                ui.label(
                    RichText::new(if grp_draft.terrain_locked {
                        "Terrain Preset (Always Locked)"
                    } else {
                        "Managed by Rules Assistant"
                    })
                    .size(11.0)
                    .color(t.muted),
                );
            });
            if !grp_draft.terrain_locked {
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
                    .add_enabled(
                        interactive,
                        unlock_btn.min_size(vec2(ui.available_width().max(140.0), 24.0)),
                    )
                    .clicked()
                    && interactive
                {
                    grp_draft.uses_wizard = false;
                    grp_changed = true;
                    state.selected_rule_id = group.rules.first().map(|r| r.id);
                }
            }
        }
    });

    let active_rules = grp_draft.rules.iter().filter(|r| r.active).count();
    section_card(
        ui,
        t,
        &format!(
            "ACTIONS ({} total, {} active)",
            grp_draft.rules.len(),
            active_rules
        ),
        |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                if !grp_draft.uses_wizard
                    && !grp_draft.terrain_locked
                    && ui
                        .add_enabled(interactive, Button::new("+ Add Rule"))
                        .clicked()
                    && interactive
                {
                    let fallback_src = app
                        .project
                        .defs
                        .layer(def.auto_source_layer_def_id.unwrap_or(def.id))
                        .map(|l| l.int_grid_values.clone())
                        .unwrap_or_default();
                    add_rule_to_group(app, state, def, group.id, &fallback_src);
                }
                if ui
                    .add_enabled(interactive, Button::new("Duplicate Group"))
                    .clicked()
                    && interactive
                {
                    let cloned = clone_group_with_new_ids(def, group, true);
                    let new_gid = cloned.id;
                    app.execute_command(Box::new(AddAutoRuleGroupCommand::new(def.id, cloned)));
                    state.selected_group_id = Some(new_gid);
                }
                if ui
                    .add_enabled(interactive, Button::new("Duplicate & Remap..."))
                    .clicked()
                    && interactive
                {
                    let dv = app
                        .project
                        .defs
                        .layer(def.auto_source_layer_def_id.unwrap_or(def.id))
                        .and_then(|l| l.int_grid_values.first().map(|v| v.value))
                        .unwrap_or(1);
                    state.group_remap_modal = Some((group.id, dv, dv));
                }
            });
        },
    );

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
    let trimmed_biomes = state.sandbox_biomes_text.trim();
    let has_biomes = !trimmed_biomes.is_empty();
    let biome_btn_label = if has_biomes {
        format!("Biomes: {trimmed_biomes}")
    } else {
        "Biomes: Any (Select...)".to_string()
    };
    let biome_enum = resolve_layer_biome_enum(app, def);
    let biome_btn = Button::new(
        RichText::new(biome_btn_label)
            .size(11.0)
            .color(if has_biomes { t.accent_ink } else { t.ink }),
    )
    .fill(if has_biomes {
        t.accent.gamma_multiply(0.22)
    } else {
        t.sunken
    })
    .stroke(t.hairline())
    .corner_radius(CornerRadius::ZERO);
    let biome_resp = ui.add_enabled(
        interactive,
        biome_btn.min_size(vec2(ui.available_width().max(120.0), 24.0)),
    );
    // The biome picker is a menu, not a modal: it opens next to the button and
    // stays open while several values are toggled.
    if interactive {
        egui::Popup::menu(&biome_resp)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
            ui.set_min_width(260.0);
            if let Some(enum_def) = biome_enum.as_ref() {
                ui.label(
                    RichText::new(format!("Simulate active biomes ({}):", enum_def.name))
                        .size(11.0)
                        .strong()
                        .color(t.ink_strong),
                );
                ui.add_space(4.0);
                let mut active_biomes: Vec<String> = state
                    .sandbox_biomes_text
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                if render_biome_enum_picker_list(
                    app,
                    ui,
                    t,
                    &mut active_biomes,
                    enum_def,
                    true,
                    true,
                ) {
                    state.sandbox_biomes_text = active_biomes.join(", ");
                }
            } else {
                ui.label(
                    RichText::new(
                        "No Biome Enum assigned in LAYERS DEF. Enter simulated biome tags (comma-separated):",
                    )
                    .size(11.0)
                    .color(t.muted),
                );
                ui.add_space(4.0);
                ui.text_edit_singleline(&mut state.sandbox_biomes_text);
            }
        });
    }
    ui.add_space(6.0);

    if state.selected_rule_id.is_none() {
        ui.label(
            RichText::new("Select a rule on the left to preview its output.")
                .size(11.0)
                .color(t.muted),
        );
        ui.add_space(6.0);
    }

    render_sandbox_preview(app, ui, t, state, def, source_values, false);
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

    let Some(mut picker_state) = state.auto_tile_picker.take() else {
        return;
    };
    if picker_state.layer_id != def.id {
        return;
    }
    let Some(ts_id) = picker_state.picker.tileset_id else {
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
    let current_sel = picker_state.picker.selected_tile_rect;
    picker_state
        .picker
        .set_project_root(app.project_path.as_deref().and_then(|p| p.parent()));
    picker_state.picker.marking_colors.clear();
    picker_state.picker.anim_tiles.clear();
    if let Some(enum_def) = ts
        .marking
        .source_enum
        .and_then(|eid| app.project.defs.enum_def(eid))
    {
        for (tag_id, tiles) in &ts.marking.tags {
            if let Some(val) = enum_def.value(tag_id) {
                let mc =
                    Color32::from_rgba_unmultiplied(val.color[0], val.color[1], val.color[2], 210);
                for &tid in tiles {
                    picker_state.picker.marking_colors.entry(tid).or_insert(mc);
                }
            }
        }
    }
    picker_state
        .picker
        .anim_tiles
        .extend(ts.animations.keys().copied());
    match picker_state.picker.show(ui.ctx(), &ts_data, current_sel) {
        TilePickerEvent::Selected(tile_rect) => {
            if let Some(rule) = def
                .rule_group(picker_state.group_id)
                .and_then(|g| g.rule(picker_state.rule_id))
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

                let mut new_rects = Vec::new();
                if rule.tile_mode == mv_core::auto_rules::AutoRuleTileMode::Stamp {
                    let mut stamp_tiles = Vec::new();
                    for dy in 0..tile_rect.h.max(1) {
                        for dx in 0..tile_rect.w.max(1) {
                            let tid = (tile_rect.row + dy) * cols + (tile_rect.col + dx);
                            stamp_tiles.push(tid);
                        }
                    }
                    new_rects.push(AutoTileRect::stamp_in_tileset(
                        stamp_tiles,
                        tile_rect.w.max(1),
                        tile_rect.h.max(1),
                        ts_id,
                    ));
                } else {
                    for dy in 0..tile_rect.h.max(1) {
                        for dx in 0..tile_rect.w.max(1) {
                            let tid = (tile_rect.row + dy) * cols + (tile_rect.col + dx);
                            new_rects.push(AutoTileRect::single_in_tileset(tid, ts_id));
                        }
                    }
                }

                let mut updated = rule;
                if let Some(idx) = picker_state.replace_index {
                    if idx < updated.tile_rects.len() {
                        updated.tile_rects.splice(idx..=idx, new_rects);
                    } else {
                        updated.tile_rects.extend(new_rects);
                    }
                } else {
                    updated.tile_rects.extend(new_rects);
                }
                app.execute_command(Box::new(UpdateAutoRuleCommand::new(
                    def.id,
                    picker_state.group_id,
                    updated,
                )));
            }
            close = true;
        }
        TilePickerEvent::Closed => close = true,
        TilePickerEvent::None | TilePickerEvent::SecondaryClicked(_) => {}
    }

    if !close && picker_state.picker.is_open {
        state.auto_tile_picker = Some(picker_state);
    }
}

/// Resolves the active Biome [`mv_core::defs::EnumDef`] assigned on `def`
/// (preferring `def.biome_enum_id` and falling back to legacy `def.biome_field_id`).
pub(super) fn resolve_layer_biome_enum(
    app: &ShellApp,
    def: &LayerDef,
) -> Option<mv_core::defs::EnumDef> {
    def.biome_enum_id
        .and_then(|eid| {
            app.project
                .defs
                .enums
                .iter()
                .find(|ed| ed.id == eid)
                .cloned()
        })
        .or_else(|| {
            def.biome_field_id.and_then(|fid| {
                app.project
                    .defs
                    .entities
                    .iter()
                    .flat_map(|e| e.fields.iter())
                    .find(|f| f.id == fid)
                    .and_then(|f| match &f.field_type {
                        FieldType::Enum(eid) => {
                            app.project.defs.enums.iter().find(|ed| ed.id == *eid)
                        }
                        _ => None,
                    })
                    .cloned()
            })
        })
}

/// Shared Fleiya-styled Biome Enum picker list displaying icons/color swatches for each value.
pub(super) fn render_biome_enum_picker_list(
    app: &ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    selected_values: &mut Vec<String>,
    enum_def: &mv_core::defs::EnumDef,
    case_insensitive: bool,
    interactive: bool,
) -> bool {
    let mut changed = false;

    if enum_def.values.is_empty() {
        ui.label(
            RichText::new(format!("Enum '{}' has no values yet.", enum_def.name))
                .size(11.0)
                .color(t.muted),
        );
        return false;
    }

    let is_selected = |vals: &[String], id: &str| -> bool {
        if case_insensitive {
            vals.iter().any(|v| v.eq_ignore_ascii_case(id))
        } else {
            vals.iter().any(|v| v == id)
        }
    };

    egui::ScrollArea::vertical()
        .id_salt(("biome_picker_scroll", enum_def.id))
        .max_height(240.0)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let row_w = ui.available_width().max(180.0);
            for ev in &enum_def.values {
                let selected = is_selected(selected_values, &ev.id);
                let ec =
                    Color32::from_rgba_unmultiplied(ev.color[0], ev.color[1], ev.color[2], 255);
                let (row_rect, row_resp) =
                    ui.allocate_exact_size(vec2(row_w, 28.0), Sense::click());
                let hovered = row_resp.hovered();
                let bg = if selected {
                    t.accent.gamma_multiply(0.22)
                } else if hovered {
                    t.sunken
                } else {
                    t.panel
                };
                let border = if selected {
                    Stroke::new(1.0, t.accent)
                } else {
                    t.hairline()
                };
                ui.painter().rect_filled(row_rect, CornerRadius::ZERO, bg);
                ui.painter()
                    .rect_stroke(row_rect, CornerRadius::ZERO, border, StrokeKind::Inside);

                let icon_r = egui::Rect::from_min_size(
                    egui::pos2(row_rect.min.x + 6.0, row_rect.center().y - 9.0),
                    vec2(18.0, 18.0),
                );
                ui.painter()
                    .rect_filled(icon_r, CornerRadius::ZERO, t.sunken);
                draw_tile_ref_in_rect(app, ui.ctx(), ui.painter(), icon_r, ev.tile, ec);
                ui.painter().rect_stroke(
                    icon_r,
                    CornerRadius::ZERO,
                    t.hairline(),
                    StrokeKind::Inside,
                );

                ui.painter().text(
                    egui::pos2(icon_r.max.x + 8.0, row_rect.center().y),
                    Align2::LEFT_CENTER,
                    if ev.name.is_empty() { &ev.id } else { &ev.name },
                    FontId::proportional(11.5),
                    if selected { t.ink_strong } else { t.ink },
                );

                if selected {
                    ui.painter().text(
                        egui::pos2(row_rect.max.x - 10.0, row_rect.center().y),
                        Align2::RIGHT_CENTER,
                        "✓",
                        FontId::proportional(12.0),
                        t.accent_ink,
                    );
                }

                if row_resp.clicked() && interactive {
                    if selected {
                        if case_insensitive {
                            selected_values.retain(|v| !v.eq_ignore_ascii_case(&ev.id));
                        } else {
                            selected_values.retain(|v| v != &ev.id);
                        }
                    } else {
                        selected_values.push(ev.id.clone());
                    }
                    changed = true;
                }
            }
        });

    if !selected_values.is_empty() {
        ui.add_space(4.0);
        if ui
            .add_enabled(interactive, Button::new("Clear Selection"))
            .clicked()
            && interactive
        {
            selected_values.clear();
            changed = true;
        }
    }

    changed
}
