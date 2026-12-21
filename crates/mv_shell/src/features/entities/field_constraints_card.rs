//! Type-specific `VALUE SPECIFICATIONS` constraints (Limits, Regex, Language, FileTypes, EntityRef).

use egui::{ComboBox, DragValue, RichText, Ui};
use mv_canvas::theme::Tokens;
use mv_core::fields::{AllowedRefs, FieldDef, FieldType, TextLanguageMode};

use super::attributes_card::{attr_row, attr_wrap_row, buffered_text_field};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::checkbox::styled_checkbox;
use crate::shared::ui::text_field::{FieldOutline, FieldStyle};

/// Renders type-specific constraint rows inside the `VALUE SPECIFICATIONS` section.
pub fn render_type_constraints(
    app: &ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    host_salt: u64,
    field_idx: usize,
    draft: &mut FieldDef,
    changed: &mut bool,
) {
    match draft.base_type().clone() {
        FieldType::Int | FieldType::Float => {
            ui.add_space(6.0);
            attr_wrap_row(ui, t, "Limits", |ui| {
                let mut has_min = draft.min.is_some();
                if styled_checkbox(ui, t, &mut has_min, "Min").changed() {
                    draft.min = has_min.then_some(0.0);
                    *changed = true;
                }
                if let Some(ref mut min_val) = draft.min {
                    if ui.add(DragValue::new(min_val).speed(0.5)).changed() {
                        *changed = true;
                    }
                }
                ui.add_space(4.0);
                ui.label(RichText::new("to").color(t.muted));
                ui.add_space(4.0);
                let mut has_max = draft.max.is_some();
                if styled_checkbox(ui, t, &mut has_max, "Max").changed() {
                    draft.max = has_max.then_some(100.0);
                    *changed = true;
                }
                if let Some(ref mut max_val) = draft.max {
                    if ui.add(DragValue::new(max_val).speed(0.5)).changed() {
                        *changed = true;
                    }
                }
            });
        }
        FieldType::String => {
            ui.add_space(6.0);
            attr_row(ui, t, "Regex check", |ui| {
                let external = draft.regex.clone().unwrap_or_default();
                let (res, text) = buffered_text_field(
                    ui,
                    ("field_regex", host_salt, field_idx),
                    &external,
                    FieldStyle::default()
                        .with_hint("(none)")
                        .with_outline_preset(FieldOutline::Hairline),
                );
                if res.changed || res.committed {
                    let next = if res.committed {
                        let trimmed = text.trim().to_string();
                        (!trimmed.is_empty()).then_some(trimmed)
                    } else {
                        (!text.trim().is_empty()).then_some(text)
                    };
                    if next != draft.regex {
                        draft.regex = next;
                        *changed = true;
                    }
                }
            });
        }
        FieldType::Multilines => {
            ui.add_space(6.0);
            attr_row(ui, t, "Language", |ui| {
                let mut lang = draft.text_language_mode.unwrap_or_default();
                ComboBox::from_id_salt(("field_lang_mode", host_salt, field_idx))
                    .selected_text(format!("{lang:?}"))
                    .show_ui(ui, |ui| {
                        for m in [
                            TextLanguageMode::Plain,
                            TextLanguageMode::Markdown,
                            TextLanguageMode::Json,
                            TextLanguageMode::Lua,
                            TextLanguageMode::Python,
                            TextLanguageMode::Js,
                            TextLanguageMode::C,
                            TextLanguageMode::Haxe,
                            TextLanguageMode::Ruby,
                            TextLanguageMode::Xml,
                            TextLanguageMode::Log,
                        ] {
                            if ui
                                .selectable_value(&mut lang, m, format!("{m:?}"))
                                .clicked()
                            {
                                draft.text_language_mode = Some(lang);
                                *changed = true;
                            }
                        }
                    });
            });
        }
        FieldType::FilePath => {
            ui.add_space(6.0);
            attr_row(ui, t, "File extensions", |ui| {
                let external = draft.accept_file_types.join(", ");
                let (res, text) = buffered_text_field(
                    ui,
                    ("field_accept_ext", host_salt, field_idx),
                    &external,
                    FieldStyle::default()
                        .with_hint("Any file (e.g. png, json)")
                        .with_outline_preset(FieldOutline::Hairline),
                );
                if res.changed || res.committed {
                    let parsed: Vec<String> = text
                        .split(',')
                        .map(|s| s.trim().trim_start_matches('.').to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    if parsed != draft.accept_file_types {
                        draft.accept_file_types = parsed;
                        *changed = true;
                    }
                }
            });
        }
        FieldType::Point => {
            ui.add_space(6.0);
            attr_row(ui, t, "Point bounds", |ui| {
                if styled_checkbox(ui, t, &mut draft.allow_out_of_bounds, "Allow out of bounds")
                    .changed()
                {
                    *changed = true;
                }
            });
        }
        FieldType::EntityRef => {
            ui.add_space(6.0);
            attr_wrap_row(ui, t, "Reference options", |ui| {
                if draft.allowed_refs == AllowedRefs::OnlySame {
                    if styled_checkbox(ui, t, &mut draft.symmetrical_ref, "Symmetrical").changed() {
                        *changed = true;
                    }
                } else {
                    draft.symmetrical_ref = false;
                    ui.label(
                        RichText::new("Symmetrical (OnlySame)")
                            .size(11.0)
                            .color(t.faint),
                    );
                }
                ui.add_space(8.0);
                if styled_checkbox(ui, t, &mut draft.auto_chain_ref, "Auto-chain").changed() {
                    *changed = true;
                }
            });
            ui.add_space(6.0);
            attr_row(ui, t, "Allowed references", |ui| {
                ComboBox::from_id_salt(("field_allowed_refs", host_salt, field_idx))
                    .selected_text(format!("{:?}", draft.allowed_refs))
                    .show_ui(ui, |ui| {
                        for ar in [
                            AllowedRefs::OnlySame,
                            AllowedRefs::Any,
                            AllowedRefs::OnlySpecificEntity,
                            AllowedRefs::OnlyTags,
                        ] {
                            if ui
                                .selectable_value(&mut draft.allowed_refs, ar, format!("{ar:?}"))
                                .clicked()
                            {
                                if ar != AllowedRefs::OnlySame {
                                    draft.symmetrical_ref = false;
                                }
                                *changed = true;
                            }
                        }
                    });
            });
            if draft.allowed_refs == AllowedRefs::OnlySpecificEntity {
                ui.add_space(4.0);
                attr_row(ui, t, "Target Entity", |ui| {
                    let target_name = draft
                        .allowed_refs_entity_id
                        .and_then(|id| app.project.defs.entity(id))
                        .map(|e| e.name.as_str())
                        .unwrap_or("Select Entity...");
                    ComboBox::from_id_salt(("field_ref_target", host_salt, field_idx))
                        .selected_text(target_name)
                        .show_ui(ui, |ui| {
                            for ent in &app.project.defs.entities {
                                if ui
                                    .selectable_value(
                                        &mut draft.allowed_refs_entity_id,
                                        Some(ent.id),
                                        &ent.name,
                                    )
                                    .clicked()
                                {
                                    *changed = true;
                                }
                            }
                        });
                });
            } else if draft.allowed_refs == AllowedRefs::OnlyTags {
                ui.add_space(4.0);
                attr_row(ui, t, "Target Tags", |ui| {
                    let mut known_tags: std::collections::BTreeSet<String> =
                        std::collections::BTreeSet::new();
                    for ent in &app.project.defs.entities {
                        for tag in &ent.tags {
                            let trimmed = tag.trim();
                            if !trimmed.is_empty() {
                                known_tags.insert(trimmed.to_string());
                            }
                        }
                    }
                    let mut all_tags: Vec<(String, bool)> =
                        known_tags.iter().cloned().map(|tag| (tag, true)).collect();
                    for saved in &draft.allowed_ref_tags {
                        if !known_tags.contains(saved) {
                            all_tags.push((saved.clone(), false));
                        }
                    }

                    let btn_label = if draft.allowed_ref_tags.is_empty() {
                        "Select tags...".to_string()
                    } else {
                        draft.allowed_ref_tags.join(", ")
                    };

                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ComboBox::from_id_salt(("field_ref_tags_combo", host_salt, field_idx))
                            .selected_text(btn_label)
                            .width(ui.available_width().max(120.0))
                            .truncate()
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                            .show_ui(ui, |ui| {
                                if all_tags.is_empty() {
                                    ui.label(
                                        RichText::new(
                                            "No tags defined. Add tags in the Entity definition.",
                                        )
                                        .size(11.0)
                                        .color(t.muted),
                                    );
                                    return;
                                }
                                let mut next_tags = draft.allowed_ref_tags.clone();
                                for (tag, is_known) in &all_tags {
                                    let is_selected = next_tags.contains(tag);
                                    let prefix = if is_selected { "✓ " } else { "   " };
                                    let text = RichText::new(format!("{prefix}{tag}")).color(
                                        if *is_known {
                                            if is_selected {
                                                t.ink_strong
                                            } else {
                                                t.ink
                                            }
                                        } else {
                                            t.muted
                                        },
                                    );
                                    let mut resp = ui.selectable_label(is_selected, text);
                                    if !*is_known {
                                        resp = resp.on_hover_text("Tag not used by any entity");
                                    }
                                    if resp.clicked() {
                                        if is_selected {
                                            next_tags.retain(|existing| existing != tag);
                                        } else {
                                            next_tags.push(tag.clone());
                                            next_tags.sort();
                                        }
                                        if next_tags != draft.allowed_ref_tags {
                                            draft.allowed_ref_tags = next_tags.clone();
                                            *changed = true;
                                        }
                                    }
                                }
                            });

                        if !draft.allowed_ref_tags.is_empty() {
                            let mut remove_tag: Option<String> = None;
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                                for tag in &draft.allowed_ref_tags {
                                    let is_known = known_tags.contains(tag);
                                    let chip = egui::Button::new(
                                        RichText::new(format!("{tag} ×"))
                                            .size(10.5)
                                            .color(if is_known { t.ink_strong } else { t.muted }),
                                    )
                                    .fill(t.sunken)
                                    .stroke(egui::Stroke::new(
                                        1.0,
                                        if is_known { t.accent } else { t.line },
                                    ))
                                    .corner_radius(egui::CornerRadius::same(3));
                                    let mut resp = ui.add(chip);
                                    resp = if is_known {
                                        resp.on_hover_text("Click to remove tag")
                                    } else {
                                        resp.on_hover_text(
                                            "Tag not used by any entity (click to remove)",
                                        )
                                    };
                                    if resp.clicked() {
                                        remove_tag = Some(tag.clone());
                                    }
                                }
                            });
                            if let Some(tag) = remove_tag {
                                draft.allowed_ref_tags.retain(|existing| existing != &tag);
                                *changed = true;
                            }
                        }
                    });
                });
            }
        }
        _ => {}
    }
}
