//! Editor `DISPLAY` settings sub-section (100% LDtk per-type filtered visibility).

use egui::{ComboBox, DragValue, RichText, Ui};
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::combo_item::ComboUiExt;
use mv_core::fields::{EditorDisplayMode, EditorDisplayPos, EditorLinkStyle, FieldDef, FieldType};

use super::attributes_card::{attr_row, attr_wrap_row, buffered_singleline};
use super::field_config_card::render_sub_heading;
use crate::shared::ui::checkbox::styled_checkbox;

fn valid_display_modes(base: &FieldType, is_array: bool) -> Vec<EditorDisplayMode> {
    let mut modes = vec![
        EditorDisplayMode::Hidden,
        EditorDisplayMode::ValueOnly,
        EditorDisplayMode::NameAndValue,
    ];
    if is_array {
        modes.push(EditorDisplayMode::ArrayCountWithLabel);
        modes.push(EditorDisplayMode::ArrayCountNoLabel);
    }
    if matches!(base, FieldType::Enum(_) | FieldType::Tile) {
        modes.push(EditorDisplayMode::EntityTile);
    }
    if !is_array && matches!(base, FieldType::Int | FieldType::Float) {
        modes.push(EditorDisplayMode::RadiusPx);
        modes.push(EditorDisplayMode::RadiusGrid);
    }
    if matches!(base, FieldType::Point) {
        modes.push(EditorDisplayMode::Points);
        modes.push(EditorDisplayMode::PointStar);
        if is_array {
            modes.push(EditorDisplayMode::PointPath);
            modes.push(EditorDisplayMode::PointPathLoop);
        }
    }
    if matches!(base, FieldType::EntityRef) {
        modes.push(EditorDisplayMode::RefLinkBetweenPivots);
        modes.push(EditorDisplayMode::RefLinkBetweenCenters);
    }
    modes
}

/// Renders the canvas editor `DISPLAY` configuration rows matching LDtk `FieldDefsForm` rules.
pub fn render_editor_display_settings(
    ui: &mut Ui,
    t: &Tokens,
    host_salt: u64,
    is_level_field: bool,
    field_idx: usize,
    draft: &mut FieldDef,
    changed: &mut bool,
) {
    render_sub_heading(ui, t, "DISPLAY");
    let base = draft.base_type().clone();
    let modes = valid_display_modes(&base, draft.is_array());
    if !modes.contains(&draft.editor_display_mode) {
        draft.editor_display_mode = EditorDisplayMode::Hidden;
        *changed = true;
    }

    let is_text_display = matches!(
        draft.editor_display_mode,
        EditorDisplayMode::ValueOnly
            | EditorDisplayMode::NameAndValue
            | EditorDisplayMode::ArrayCountWithLabel
            | EditorDisplayMode::ArrayCountNoLabel
    );
    let is_link_display = matches!(
        draft.editor_display_mode,
        EditorDisplayMode::PointStar
            | EditorDisplayMode::PointPath
            | EditorDisplayMode::PointPathLoop
            | EditorDisplayMode::RefLinkBetweenPivots
            | EditorDisplayMode::RefLinkBetweenCenters
    );

    attr_wrap_row(ui, t, "Display in editor", |ui| {
        ComboBox::from_id_salt(("field_display_mode", host_salt, field_idx))
            .selected_text(format!("{:?}", draft.editor_display_mode))
            .show_ui(ui, |ui| {
                for m in &modes {
                    if ui
                        .combo_value(&mut draft.editor_display_mode, *m, format!("{m:?}"))
                        .clicked()
                    {
                        *changed = true;
                    }
                }
            });

        if is_text_display {
            ui.add_space(6.0);
            ComboBox::from_id_salt(("field_display_pos", host_salt, field_idx))
                .selected_text(format!("{:?}", draft.editor_display_pos))
                .show_ui(ui, |ui| {
                    for p in [
                        EditorDisplayPos::Above,
                        EditorDisplayPos::Center,
                        EditorDisplayPos::Beneath,
                    ] {
                        if ui
                            .combo_value(&mut draft.editor_display_pos, p, format!("{p:?}"))
                            .clicked()
                        {
                            *changed = true;
                        }
                    }
                });
            ui.add_space(6.0);
            ui.label(RichText::new("Scale").color(t.muted));
            if ui
                .add(
                    DragValue::new(&mut draft.editor_display_scale)
                        .speed(0.05)
                        .range(0.1..=4.0),
                )
                .changed()
            {
                *changed = true;
            }
        }
    });

    if is_link_display {
        ui.add_space(6.0);
        ComboBox::from_id_salt(("field_link_style", host_salt, field_idx))
            .selected_text(format!("{:?}", draft.editor_link_style))
            .show_ui(ui, |ui| {
                for ls in [
                    EditorLinkStyle::StraightArrow,
                    EditorLinkStyle::CurvedArrow,
                    EditorLinkStyle::ArrowsLine,
                    EditorLinkStyle::DashedLine,
                    EditorLinkStyle::ZigZag,
                ] {
                    if ui
                        .combo_value(&mut draft.editor_link_style, ls, format!("{ls:?}"))
                        .clicked()
                    {
                        *changed = true;
                    }
                }
            });
        ui.add_space(6.0);
        let default_rgba = t.accent.to_srgba_unmultiplied();
        let mut rgba = draft.editor_display_color.unwrap_or(default_rgba);
        let mut col = egui::Color32::from_rgba_unmultiplied(rgba[0], rgba[1], rgba[2], rgba[3]);
        if ui
            .color_edit_button_srgba(&mut col)
            .on_hover_text("Override arrow/point color in editor")
            .changed()
        {
            rgba = col.to_srgba_unmultiplied();
            draft.editor_display_color = Some(rgba);
            *changed = true;
        }
        if draft.editor_display_color.is_some()
            && ui
                .add(
                    egui::Button::new(RichText::new("X").size(10.5).color(t.muted))
                        .fill(t.sunken)
                        .stroke(egui::Stroke::new(1.0, t.line))
                        .corner_radius(egui::CornerRadius::same(3)),
                )
                .on_hover_text("Reset to entity color")
                .clicked()
        {
            draft.editor_display_color = None;
            *changed = true;
        }
    }

    if matches!(base, FieldType::Int | FieldType::Float) {
        ui.add_space(6.0);
        attr_wrap_row(ui, t, "Prefix / suffix", |ui| {
            let ext_prefix = draft.editor_text_prefix.clone().unwrap_or_default();
            let (p_resp, p_text) = buffered_singleline(
                ui,
                ("field_prefix", host_salt, field_idx),
                &ext_prefix,
                58.0,
                "$",
            );
            if p_resp.changed() || p_resp.lost_focus() {
                let next = if p_resp.lost_focus() {
                    let trimmed = p_text.trim().to_string();
                    (!trimmed.is_empty()).then_some(trimmed)
                } else {
                    (!p_text.trim().is_empty()).then_some(p_text)
                };
                if next != draft.editor_text_prefix {
                    draft.editor_text_prefix = next;
                    *changed = true;
                }
            }
            ui.label(RichText::new("1234").color(t.faint));
            let ext_suffix = draft.editor_text_suffix.clone().unwrap_or_default();
            let (s_resp, s_text) = buffered_singleline(
                ui,
                ("field_suffix", host_salt, field_idx),
                &ext_suffix,
                58.0,
                "px",
            );
            if s_resp.changed() || s_resp.lost_focus() {
                let next = if s_resp.lost_focus() {
                    let trimmed = s_text.trim().to_string();
                    (!trimmed.is_empty()).then_some(trimmed)
                } else {
                    (!s_text.trim().is_empty()).then_some(s_text)
                };
                if next != draft.editor_text_suffix {
                    draft.editor_text_suffix = next;
                    *changed = true;
                }
            }
        });
    }

    ui.add_space(6.0);
    attr_row(ui, t, "Always show", |ui| {
        if draft.editor_display_mode != EditorDisplayMode::Hidden {
            if styled_checkbox(ui, t, &mut draft.editor_always_show, "").changed() {
                *changed = true;
            }
        } else {
            ui.label(
                RichText::new("Select a display mode above to enable")
                    .size(11.0)
                    .color(t.faint),
            );
        }
    });

    if matches!(base, FieldType::String | FieldType::Multilines) {
        ui.add_space(6.0);
        attr_row(ui, t, "Only show excerpt", |ui| {
            if styled_checkbox(ui, t, &mut draft.editor_cut_long_values, "Cut long values")
                .changed()
            {
                *changed = true;
            }
        });
    }

    if is_level_field {
        ui.add_space(6.0);
        attr_row(ui, t, "Show in world view", |ui| {
            if styled_checkbox(ui, t, &mut draft.editor_show_in_world, "").changed() {
                *changed = true;
            }
        });
    }

    if matches!(base, FieldType::Color | FieldType::Enum(_)) {
        ui.add_space(6.0);
        let label = if is_level_field {
            "Override Level color"
        } else {
            "Override Entity color"
        };
        attr_row(ui, t, label, |ui| {
            if styled_checkbox(ui, t, &mut draft.use_for_smart_color, "").changed() {
                *changed = true;
            }
        });
    }
}
