//! Inline Rule Properties panel (`Properties` tab in bottom-right Auto-Tile dock).
//!
//! Houses all rule properties inline (General, Tile Offsets, Modulo & Checker, Perlin Noise)
//! so rule cards in the left panel stay clean Fleiya array rows without inline LDtk modifiers.

use egui::{
    pos2, vec2, Align2, Button, ComboBox, CornerRadius, DragValue, Frame, Margin, Rect, RichText,
    Sense, Stroke, StrokeKind, Ui,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::combo_item::ComboUiExt;
use mv_core::auto_rules::{
    AutoLayerRuleDef, AutoLayerRuleGroup, AutoRuleCheckerMode, AutoRuleTileMode,
};
use mv_core::defs::{IntGridValueDef, LayerDef};
use mv_feature_layers::{UpdateAutoRuleCommand, UpdateAutoRuleGroupCommand};

use super::state::LayerViewState;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::checkbox::styled_checkbox;

/// Renders ALL Rule Properties inline for the selected rule (`Properties` tab).
#[allow(clippy::too_many_arguments)]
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
        if grp.uses_wizard || grp.terrain_locked {
            render_locked_wizard_notice(app, ui, t, state, def, grp, interactive);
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

    ui.add_enabled_ui(interactive, |ui| {
        render_general_section(ui, t, &mut draft, source_values, &mut changed);
        ui.add_space(8.0);
        render_rule_offset_modulo_perlin_groups(
            ui,
            t,
            &mut draft,
            &mut changed,
            &mut state.offset_link_x,
            &mut state.offset_link_y,
        );
    });

    if changed && draft != *rule {
        let stroke = rule.id.0.wrapping_add(0x4155_5401);
        app.execute_command(Box::new(UpdateAutoRuleCommand::with_stroke(
            def.id, group.id, draft, stroke,
        )));
    }
}

fn render_locked_wizard_notice(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    grp: &AutoLayerRuleGroup,
    interactive: bool,
) {
    ui.label(
        RichText::new(if grp.terrain_locked {
            format!("Group '{}' is a locked Terrain preset.", grp.name)
        } else {
            format!(
                "Group '{}' is managed by the Rules Assistant (locked).",
                grp.name
            )
        })
        .size(11.0)
        .color(t.muted),
    );
    if grp.terrain_locked {
        return;
    }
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
}

pub(super) fn section_card(ui: &mut Ui, t: &Tokens, title: &str, body: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(t.sunken)
        .stroke(Stroke::new(1.0, t.line))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(8, 6))
        .show(ui, |ui| {
            let w = ui.available_width();
            ui.set_width(w);
            ui.set_max_width(w);
            ui.label(RichText::new(title).size(10.5).strong().color(t.muted));
            ui.add_space(4.0);
            body(ui);
        });
}

fn render_general_section(
    ui: &mut Ui,
    t: &Tokens,
    draft: &mut AutoLayerRuleDef,
    source_values: &[IntGridValueDef],
    changed: &mut bool,
) {
    section_card(ui, t, "GENERAL", |ui| {
        egui::Grid::new(("rule_prop_grid", draft.id))
            .num_columns(2)
            .spacing([10.0, 6.0])
            .show(ui, |ui| {
                ui.label(RichText::new("Active").size(11.0).color(t.muted));
                if styled_checkbox(ui, t, &mut draft.active, "Enabled").changed() {
                    *changed = true;
                }
                ui.end_row();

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
                    *changed = true;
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
                    *changed = true;
                }
                ui.end_row();

                ui.label(RichText::new("Break on match").size(11.0).color(t.muted));
                if styled_checkbox(ui, t, &mut draft.break_on_match, "Stop cascade").changed() {
                    *changed = true;
                }
                ui.end_row();

                ui.label(RichText::new("Erase below").size(11.0).color(t.muted));
                if styled_checkbox(ui, t, &mut draft.erase_rules_below, "Block lower rules")
                    .on_hover_text(
                        "Locks every cell covered by this rule's output (including Stamp footprints) so rules below cannot render behind it.",
                    )
                    .changed()
                {
                    *changed = true;
                }
                ui.end_row();

                ui.label(RichText::new("Symmetry").size(11.0).color(t.muted));
                ui.horizontal(|ui| {
                    if styled_checkbox(ui, t, &mut draft.flip_x, "Flip X").changed() {
                        *changed = true;
                    }
                    if styled_checkbox(ui, t, &mut draft.flip_y, "Flip Y").changed() {
                        *changed = true;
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
                ComboBox::from_id_salt(("rule_oob_policy", draft.id))
                    .selected_text(oob_label)
                    .width(142.0)
                    .truncate()
                    .show_ui(ui, |ui| {
                        if ui
                            .combo_item(
                                draft.out_of_bounds_value.is_none(),
                                "Ignore outside bounds (default)",
                            )
                            .clicked()
                        {
                            draft.out_of_bounds_value = None;
                            *changed = true;
                        }
                        if ui
                            .combo_item(draft.out_of_bounds_value == Some(0), "Empty cells")
                            .clicked()
                        {
                            draft.out_of_bounds_value = Some(0);
                            *changed = true;
                        }
                        for v in source_values {
                            if ui
                                .combo_item(
                                    draft.out_of_bounds_value == Some(v.value),
                                    format!("{} - {}", v.value, v.name),
                                )
                                .clicked()
                            {
                                draft.out_of_bounds_value = Some(v.value);
                                *changed = true;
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
                            *changed = true;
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
                            *changed = true;
                        }
                    });
                    ui.end_row();
                }
            });
    });
}

/// Renders the shared TILE OFFSETS, MODULO & CHECKER, and PERLIN NOISE groups for an auto-rule.
/// Used by both the Layers workspace rule editor and the Level Inspector.
pub(crate) fn render_rule_offset_modulo_perlin_groups(
    ui: &mut Ui,
    t: &Tokens,
    draft: &mut AutoLayerRuleDef,
    changed: &mut bool,
    offset_link_x: &mut bool,
    offset_link_y: &mut bool,
) {
    render_offsets_section(ui, t, draft, changed, offset_link_x, offset_link_y);
    ui.add_space(8.0);
    render_modulo_section(ui, t, draft, changed);
    ui.add_space(8.0);
    render_perlin_section(ui, t, draft, changed);
}

fn render_offsets_section(
    ui: &mut Ui,
    t: &Tokens,
    draft: &mut AutoLayerRuleDef,
    changed: &mut bool,
    offset_link_x: &mut bool,
    offset_link_y: &mut bool,
) {
    section_card(ui, t, "TILE OFFSETS", |ui| {
        egui::Grid::new(("rule_offsets_grid", draft.id))
            .num_columns(2)
            .spacing([8.0, 5.0])
            .show(ui, |ui| {
                ui.label(RichText::new("Tile X offset").size(11.0).color(t.muted));
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            DragValue::new(&mut draft.tile_x_offset)
                                .range(-256..=256)
                                .suffix(" px"),
                        )
                        .changed()
                    {
                        *changed = true;
                    }
                });
                ui.end_row();

                ui.label(RichText::new("Tile Y offset").size(11.0).color(t.muted));
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            DragValue::new(&mut draft.tile_y_offset)
                                .range(-256..=256)
                                .suffix(" px"),
                        )
                        .changed()
                    {
                        *changed = true;
                    }
                });
                ui.end_row();

                render_random_offset_row(
                    ui,
                    t,
                    "Random X",
                    &mut draft.tile_random_x_min,
                    &mut draft.tile_random_x_max,
                    offset_link_x,
                    changed,
                );
                render_random_offset_row(
                    ui,
                    t,
                    "Random Y",
                    &mut draft.tile_random_y_min,
                    &mut draft.tile_random_y_max,
                    offset_link_y,
                    changed,
                );
            });

        let has_offsets = draft.tile_x_offset != 0
            || draft.tile_y_offset != 0
            || draft.tile_random_x_min != 0
            || draft.tile_random_x_max != 0
            || draft.tile_random_y_min != 0
            || draft.tile_random_y_max != 0;
        ui.add_space(4.0);
        if ui
            .add_enabled(has_offsets, Button::new("Reset Offsets").small())
            .clicked()
        {
            draft.tile_x_offset = 0;
            draft.tile_y_offset = 0;
            draft.tile_random_x_min = 0;
            draft.tile_random_x_max = 0;
            draft.tile_random_y_min = 0;
            draft.tile_random_y_max = 0;
            *changed = true;
        }
    });
}

fn render_random_offset_row(
    ui: &mut Ui,
    t: &Tokens,
    label: &str,
    min_val: &mut i32,
    max_val: &mut i32,
    linked: &mut bool,
    changed: &mut bool,
) {
    ui.label(RichText::new(label).size(11.0).color(t.muted));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if ui
            .add(DragValue::new(min_val).range(-256..=256).prefix("min "))
            .changed()
        {
            if *linked {
                *max_val = -*min_val;
            }
            *changed = true;
        }
        let link_ic = if *linked { Icon::Link } else { Icon::Unlink };
        let link_col = if *linked { t.warn } else { t.muted };
        if ui
            .add(Button::new(link_ic.rich(ui.ctx(), 11.0, link_col)).frame(false))
            .on_hover_text("Link min/max symmetrically")
            .clicked()
        {
            *linked = !*linked;
        }
        if ui
            .add(DragValue::new(max_val).range(-256..=256).prefix("max "))
            .changed()
        {
            if *linked {
                *min_val = -*max_val;
            }
            *changed = true;
        }
    });
    ui.end_row();
}

fn render_modulo_section(
    ui: &mut Ui,
    t: &Tokens,
    draft: &mut AutoLayerRuleDef,
    changed: &mut bool,
) {
    section_card(ui, t, "MODULO & CHECKER", |ui| {
        egui::Grid::new(("rule_modulo_grid", draft.id))
            .num_columns(2)
            .spacing([8.0, 5.0])
            .show(ui, |ui| {
                ui.label(RichText::new("X modulo").size(11.0).color(t.muted));
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(DragValue::new(&mut draft.x_modulo).range(1..=32))
                        .changed()
                    {
                        draft.x_modulo = draft.x_modulo.max(1);
                        *changed = true;
                    }
                    ui.label(RichText::new("+").size(11.0).color(t.muted));
                    if ui
                        .add(DragValue::new(&mut draft.x_offset).range(0..=31))
                        .changed()
                    {
                        *changed = true;
                    }
                });
                ui.end_row();

                ui.label(RichText::new("Y modulo").size(11.0).color(t.muted));
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add(DragValue::new(&mut draft.y_modulo).range(1..=32))
                        .changed()
                    {
                        draft.y_modulo = draft.y_modulo.max(1);
                        *changed = true;
                    }
                    ui.label(RichText::new("+").size(11.0).color(t.muted));
                    if ui
                        .add(DragValue::new(&mut draft.y_offset).range(0..=31))
                        .changed()
                    {
                        *changed = true;
                    }
                });
                ui.end_row();

                ui.label(RichText::new("Checker").size(11.0).color(t.muted));
                let chk_lbl = match draft.checker {
                    AutoRuleCheckerMode::None => "None",
                    AutoRuleCheckerMode::Horizontal => "Horizontal",
                    AutoRuleCheckerMode::Vertical => "Vertical",
                };
                let chk_w = ui.available_width().clamp(64.0, 120.0);
                ComboBox::from_id_salt(("rule_detail_checker", draft.id))
                    .selected_text(chk_lbl)
                    .width(chk_w)
                    .truncate()
                    .show_ui(ui, |ui| {
                        for (mode, lbl) in [
                            (AutoRuleCheckerMode::None, "None"),
                            (AutoRuleCheckerMode::Horizontal, "Horizontal"),
                            (AutoRuleCheckerMode::Vertical, "Vertical"),
                        ] {
                            if ui.combo_item(draft.checker == mode, lbl).clicked() {
                                draft.checker = mode;
                                *changed = true;
                            }
                        }
                    });
                ui.end_row();
            });

        ui.add_space(6.0);
        let mod_active = draft.x_modulo > 1
            || draft.y_modulo > 1
            || draft.x_offset != 0
            || draft.y_offset != 0
            || draft.checker != AutoRuleCheckerMode::None;
        let reset_modulo = |ui: &mut Ui, draft: &mut AutoLayerRuleDef, changed: &mut bool| {
            if ui
                .add_enabled(mod_active, Button::new("Reset Modulo").small())
                .clicked()
            {
                draft.x_modulo = 1;
                draft.y_modulo = 1;
                draft.x_offset = 0;
                draft.y_offset = 0;
                draft.checker = AutoRuleCheckerMode::None;
                *changed = true;
            }
        };
        if ui.available_width() < 210.0 {
            ui.vertical(|ui| {
                paint_modulo_preview_grid(ui, t, draft);
                ui.add_space(6.0);
                reset_modulo(ui, draft, changed);
            });
        } else {
            ui.horizontal(|ui| {
                paint_modulo_preview_grid(ui, t, draft);
                ui.add_space(8.0);
                reset_modulo(ui, draft, changed);
            });
        }
    });
}

fn paint_modulo_preview_grid(ui: &mut Ui, t: &Tokens, draft: &AutoLayerRuleDef) {
    let cell_sz = 13.0;
    let grid_w = cell_sz * 8.0;
    let (grid_rect, _) = ui.allocate_exact_size(vec2(grid_w, grid_w), Sense::hover());
    let p = ui.painter();
    let xm = draft.x_modulo.max(1) as i32;
    let ym = draft.y_modulo.max(1) as i32;
    for cy in 0..8i32 {
        for cx in 0..8i32 {
            let cr = Rect::from_min_size(
                pos2(
                    grid_rect.min.x + cx as f32 * cell_sz,
                    grid_rect.min.y + cy as f32 * cell_sz,
                ),
                vec2(cell_sz - 1.0, cell_sz - 1.0),
            );
            let pass_mod = (cx - draft.x_offset).rem_euclid(xm) == 0
                && (cy - draft.y_offset).rem_euclid(ym) == 0;
            let pass_chk = match draft.checker {
                AutoRuleCheckerMode::None => true,
                AutoRuleCheckerMode::Horizontal => (cx + cy) % 2 == 0,
                AutoRuleCheckerMode::Vertical => (cx + cy) % 2 != 0,
            };
            let pass = pass_mod && pass_chk;
            p.rect_filled(cr, CornerRadius::ZERO, if pass { t.good } else { t.canvas });
            p.rect_stroke(cr, CornerRadius::ZERO, t.hairline(), StrokeKind::Inside);
            if pass {
                p.text(
                    cr.center(),
                    Align2::CENTER_CENTER,
                    Icon::Check.glyph(),
                    egui::FontId::new(8.0, mv_canvas::icons::family(ui.ctx())),
                    t.invert_fg,
                );
            }
        }
    }
}

fn render_perlin_section(
    ui: &mut Ui,
    t: &Tokens,
    draft: &mut AutoLayerRuleDef,
    changed: &mut bool,
) {
    section_card(ui, t, "PERLIN NOISE", |ui| {
        if styled_checkbox(ui, t, &mut draft.perlin_active, "Enable Perlin").changed() {
            *changed = true;
        }
        ui.add_space(4.0);
        egui::Grid::new(("rule_perlin_grid", draft.id))
            .num_columns(2)
            .spacing([8.0, 5.0])
            .show(ui, |ui| {
                ui.label(RichText::new("Seed").size(11.0).color(t.muted));
                ui.horizontal_wrapped(|ui| {
                    if ui.add(DragValue::new(&mut draft.perlin_seed)).changed() {
                        draft.perlin_active = true;
                        *changed = true;
                    }
                    let rand_btn =
                        Button::new(RichText::new("Random").size(10.5).color(t.ink_strong))
                            .fill(t.accent.gamma_multiply(0.75))
                            .stroke(Stroke::new(1.0, t.accent))
                            .corner_radius(CornerRadius::ZERO)
                            .small();
                    if ui.add(rand_btn).clicked() {
                        let nanos = ui.ctx().input(|i| (i.time * 100_000.0) as i32);
                        draft.perlin_seed = draft
                            .perlin_seed
                            .wrapping_mul(1_664_525)
                            .wrapping_add(1_013_904_223 ^ nanos)
                            .abs()
                            % 10_000_000;
                        draft.perlin_active = true;
                        *changed = true;
                    }
                });
                ui.end_row();

                ui.label(RichText::new("Scale").size(11.0).color(t.muted));
                let mut scale_pct = (draft.perlin_scale * 100.0).round() as i32;
                if ui
                    .add(
                        DragValue::new(&mut scale_pct)
                            .range(1..=200)
                            .speed(1.0)
                            .suffix("%"),
                    )
                    .changed()
                {
                    draft.perlin_scale = (scale_pct.clamp(1, 200) as f32) / 100.0;
                    draft.perlin_active = true;
                    *changed = true;
                }
                ui.end_row();

                ui.label(RichText::new("Octaves").size(11.0).color(t.muted));
                if ui
                    .add(DragValue::new(&mut draft.perlin_octaves).range(1..=6))
                    .changed()
                {
                    draft.perlin_active = true;
                    *changed = true;
                }
                ui.end_row();
            });
    });
}

#[cfg(test)]
mod tests {
    use super::render_right_properties_tab;
    use crate::features::editor::shell_app::ShellApp;
    use crate::features::layers::state::LayerViewState;
    use egui::{vec2, Context, Pos2, RawInput, Rect};
    use mv_canvas::theme::{self, ThemeChoice, Tokens};
    use mv_core::auto_rules::{AutoLayerRuleDef, AutoLayerRuleGroup};
    use mv_core::defs::{IntGridValueDef, LayerDef};
    use mv_core::id::{AutoRuleGroupId, AutoRuleId, LayerDefId};
    use mv_core::layer::LayerKind;
    use mv_core::project::Project;

    fn collect_texts(shapes: &[egui::epaint::ClippedShape]) -> Vec<(String, Rect)> {
        fn walk(shape: &egui::Shape, out: &mut Vec<(String, Rect)>) {
            match shape {
                egui::Shape::Text(t) => {
                    out.push((
                        t.galley.text().to_string(),
                        t.galley.rect.translate(t.pos.to_vec2()),
                    ));
                }
                egui::Shape::Vec(v) => {
                    for c in v {
                        walk(c, out);
                    }
                }
                _ => {}
            }
        }
        let mut out = Vec::new();
        for cs in shapes {
            walk(&cs.shape, &mut out);
        }
        out
    }

    fn setup_app_with_rule() -> (
        ShellApp,
        LayerViewState,
        LayerDef,
        AutoLayerRuleGroup,
        AutoLayerRuleDef,
    ) {
        let mut project = Project::new("PropsTest");
        let mut layer = LayerDef::new(LayerDefId::new(1), "Collisions", LayerKind::IntGrid);
        let mut rule = AutoLayerRuleDef::new(AutoRuleId(7));
        rule.tile_x_offset = 4;
        rule.tile_random_x_max = 3;
        let mut grp = AutoLayerRuleGroup::new(AutoRuleGroupId(1), "Walls");
        grp.rules.push(rule.clone());
        layer.auto_rule_groups.push(grp.clone());
        project.defs.layers.push(layer.clone());

        let app = ShellApp::new(project);
        let state = LayerViewState::default();
        (app, state, layer, grp, rule)
    }

    #[test]
    fn properties_tab_renders_general_offsets_modulo_and_perlin_inline() {
        let (mut app, mut state, def, grp, rule) = setup_app_with_rule();
        let src_vals = vec![IntGridValueDef {
            value: 1,
            name: "Solid".to_string(),
            color: [200, 60, 60, 255],
            ..Default::default()
        }];
        let ctx = Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, ThemeChoice::Dark);

        let mut out = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(320.0, 900.0))),
                ..Default::default()
            },
            |ui| {
                let t = Tokens::get(ui.ctx());
                render_right_properties_tab(
                    &mut app,
                    ui,
                    &t,
                    &mut state,
                    &def,
                    Some(&grp),
                    Some(&rule),
                    &src_vals,
                    true,
                );
            },
        );
        out.textures_delta.clear();

        let texts: Vec<String> = collect_texts(&out.shapes)
            .into_iter()
            .map(|(s, _)| s)
            .collect();
        assert!(texts.iter().any(|s| s.contains("RULE #7")));
        assert!(texts.iter().any(|s| s == "Chance (%)"));
        assert!(texts.iter().any(|s| s == "TILE OFFSETS"));
        assert!(texts.iter().any(|s| s == "Tile X offset"));
        assert!(texts.iter().any(|s| s == "MODULO & CHECKER"));
        assert!(texts.iter().any(|s| s == "X modulo"));
        assert!(texts.iter().any(|s| s == "PERLIN NOISE"));
        assert!(texts.iter().any(|s| s == "Enable Perlin"));
    }

    #[test]
    fn properties_tab_reset_offsets_mutates_rule_inline() {
        let (mut app, mut state, def, grp, rule) = setup_app_with_rule();
        let ctx = Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, ThemeChoice::Dark);

        let mut out1 = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(320.0, 900.0))),
                ..Default::default()
            },
            |ui| {
                let t = Tokens::get(ui.ctx());
                render_right_properties_tab(
                    &mut app,
                    ui,
                    &t,
                    &mut state,
                    &def,
                    Some(&grp),
                    Some(&rule),
                    &[],
                    true,
                );
            },
        );
        out1.textures_delta.clear();

        let reset_pos = collect_texts(&out1.shapes)
            .into_iter()
            .find_map(|(s, r)| (s == "Reset Offsets").then_some(r.center()))
            .expect("Reset Offsets button must render inline");

        let mut out2 = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(320.0, 900.0))),
                events: vec![
                    egui::Event::PointerMoved(reset_pos),
                    egui::Event::PointerButton {
                        pos: reset_pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                    egui::Event::PointerButton {
                        pos: reset_pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            },
            |ui| {
                let t = Tokens::get(ui.ctx());
                render_right_properties_tab(
                    &mut app,
                    ui,
                    &t,
                    &mut state,
                    &def,
                    Some(&grp),
                    Some(&rule),
                    &[],
                    true,
                );
            },
        );
        out2.textures_delta.clear();
        app.process_commands_and_events();

        let updated = app
            .project
            .defs
            .layer(def.id)
            .and_then(|l| l.rule_group(grp.id))
            .and_then(|g| g.rule(rule.id))
            .expect("rule must exist");
        assert_eq!(updated.tile_x_offset, 0);
        assert_eq!(updated.tile_random_x_max, 0);
    }
}
