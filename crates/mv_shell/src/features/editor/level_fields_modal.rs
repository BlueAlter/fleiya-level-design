//! Modal editor for `Definitions::level_fields` (LDtk `LEVEL CUSTOM FIELDS`).

use egui::{
    vec2, Align, ComboBox, CornerRadius, Frame, Id, Layout, Margin, RichText, ScrollArea, TextEdit,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::Tokens;
use mv_core::fields::{EditorDisplayMode, FieldDef, FieldType};
use mv_core::id::FieldDefId;
use mv_feature_world::{
    AddLevelFieldDefCommand, RemoveLevelFieldDefCommand, UpdateLevelFieldDefCommand,
};

use crate::features::editor::shell_app::ShellApp;

/// Transient state for the `LEVEL CUSTOM FIELDS` modal dialog.
#[derive(Debug, Default)]
pub struct LevelFieldsModalState {
    pub open: bool,
    pub selected_idx: Option<usize>,
    pub adding_array: bool,
    pub show_type_picker: bool,
}

pub fn render_level_fields_modal(app: &mut ShellApp, ctx: &egui::Context) {
    if !app.level_fields_modal.open {
        return;
    }

    let t = Tokens::get(ctx);
    let mut close_req = false;

    egui::Area::new(Id::new("level_custom_fields_modal"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            Frame::new()
                .fill(t.panel)
                .stroke(t.outline())
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_min_size(vec2(640.0, 420.0));
                    ui.set_max_size(vec2(720.0, 520.0));

                    // Header
                    ui.horizontal(|ui| {
                        ui.label(Icon::Tag.rich(ctx, 16.0, t.accent_ink));
                        ui.label(
                            RichText::new("LEVEL CUSTOM FIELDS")
                                .strong()
                                .size(14.0)
                                .color(t.ink_strong),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(Icon::Close.rich(ctx, 14.0, t.ink))
                                        .frame(false),
                                )
                                .clicked()
                            {
                                close_req = true;
                            }
                        });
                    });
                    ui.separator();
                    ui.add_space(6.0);

                    ui.horizontal_top(|ui| {
                        // Left column: + SINGLE VALUE / + ARRAY + field list
                        ui.vertical(|ui| {
                            ui.set_width(210.0);
                            ui.horizontal(|ui| {
                                if ui.button("+ SINGLE VALUE").clicked() {
                                    app.level_fields_modal.adding_array = false;
                                    app.level_fields_modal.show_type_picker = true;
                                }
                                if ui.button("+ ARRAY").clicked() {
                                    app.level_fields_modal.adding_array = true;
                                    app.level_fields_modal.show_type_picker = true;
                                }
                            });

                            if app.level_fields_modal.show_type_picker {
                                ui.add_space(4.0);
                                Frame::new()
                                    .fill(t.sunken)
                                    .stroke(t.hairline())
                                    .inner_margin(Margin::same(6))
                                    .show(ui, |ui| {
                                        let types = [
                                            ("Integer", FieldType::Int),
                                            ("Float", FieldType::Float),
                                            ("Boolean", FieldType::Bool),
                                            ("String", FieldType::String),
                                            ("Multilines", FieldType::Multilines),
                                            ("Color", FieldType::Color),
                                            ("File Path", FieldType::FilePath),
                                            ("Tile", FieldType::Tile),
                                            ("Point", FieldType::Point),
                                        ];
                                        for (label, ftype) in types {
                                            if ui.selectable_label(false, label).clicked() {
                                                let final_type =
                                                    if app.level_fields_modal.adding_array {
                                                        FieldType::Array(Box::new(ftype))
                                                    } else {
                                                        ftype
                                                    };
                                                let next_id = app
                                                    .project
                                                    .defs
                                                    .level_fields
                                                    .iter()
                                                    .map(|f| f.id.0)
                                                    .max()
                                                    .unwrap_or(0)
                                                    + 1;
                                                let mut fdef = FieldDef::new(
                                                    format!("field_{next_id}"),
                                                    final_type,
                                                );
                                                fdef.id = FieldDefId(next_id);
                                                app.execute_command(Box::new(
                                                    AddLevelFieldDefCommand::new(fdef),
                                                ));
                                                app.level_fields_modal.selected_idx =
                                                    Some(app.project.defs.level_fields.len());
                                                app.level_fields_modal.show_type_picker = false;
                                            }
                                        }
                                        if let Some(first_enum) = app.project.defs.enums.first() {
                                            let eid = first_enum.id;
                                            if ui.selectable_label(false, "Enum").clicked() {
                                                let ftype = FieldType::Enum(eid);
                                                let final_type =
                                                    if app.level_fields_modal.adding_array {
                                                        FieldType::Array(Box::new(ftype))
                                                    } else {
                                                        ftype
                                                    };
                                                let next_id = app
                                                    .project
                                                    .defs
                                                    .level_fields
                                                    .iter()
                                                    .map(|f| f.id.0)
                                                    .max()
                                                    .unwrap_or(0)
                                                    + 1;
                                                let mut fdef = FieldDef::new(
                                                    format!("enum_{next_id}"),
                                                    final_type,
                                                );
                                                fdef.id = FieldDefId(next_id);
                                                app.execute_command(Box::new(
                                                    AddLevelFieldDefCommand::new(fdef),
                                                ));
                                                app.level_fields_modal.selected_idx =
                                                    Some(app.project.defs.level_fields.len());
                                                app.level_fields_modal.show_type_picker = false;
                                            }
                                        }
                                    });
                            }

                            ui.add_space(6.0);
                            ScrollArea::vertical()
                                .id_salt("level_fields_list_scroll")
                                .max_height(330.0)
                                .show(ui, |ui| {
                                    let count = app.project.defs.level_fields.len();
                                    if app.level_fields_modal.selected_idx.is_none() && count > 0 {
                                        app.level_fields_modal.selected_idx = Some(0);
                                    }
                                    if let Some(sel) = app.level_fields_modal.selected_idx {
                                        if sel >= count {
                                            app.level_fields_modal.selected_idx =
                                                if count > 0 { Some(count - 1) } else { None };
                                        }
                                    }
                                    let mut remove_idx = None;
                                    for idx in 0..count {
                                        let f = &app.project.defs.level_fields[idx];
                                        let selected =
                                            app.level_fields_modal.selected_idx == Some(idx);
                                        ui.horizontal(|ui| {
                                            if ui.selectable_label(selected, &f.name).clicked() {
                                                app.level_fields_modal.selected_idx = Some(idx);
                                            }
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Center),
                                                |ui| {
                                                    if ui
                                                        .small_button("×")
                                                        .on_hover_text("Delete field")
                                                        .clicked()
                                                    {
                                                        remove_idx = Some(idx);
                                                    }
                                                },
                                            );
                                        });
                                    }
                                    if let Some(idx) = remove_idx {
                                        app.execute_command(Box::new(
                                            RemoveLevelFieldDefCommand::new(idx),
                                        ));
                                    }
                                });
                        });

                        ui.separator();

                        // Right column: field configuration
                        ScrollArea::vertical()
                            .id_salt("level_field_detail_scroll")
                            .max_height(380.0)
                            .show(ui, |ui| {
                                let Some(idx) = app.level_fields_modal.selected_idx else {
                                    ui.label(
                                        RichText::new("Select or add a level custom field.")
                                            .color(t.muted),
                                    );
                                    return;
                                };
                                let Some(mut fdef) =
                                    app.project.defs.level_fields.get(idx).cloned()
                                else {
                                    return;
                                };
                                let mut changed = false;

                                ui.label(
                                    RichText::new("GENERAL SETTINGS").strong().color(t.accent),
                                );
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label("Field identifier");
                                    if ui.add(TextEdit::singleline(&mut fdef.name)).changed() {
                                        changed = true;
                                    }
                                });
                                let mut doc_buf = fdef.doc.clone().unwrap_or_default();
                                ui.horizontal(|ui| {
                                    ui.label("Documentation");
                                    if ui.add(TextEdit::singleline(&mut doc_buf)).changed() {
                                        fdef.doc = if doc_buf.trim().is_empty() {
                                            None
                                        } else {
                                            Some(doc_buf)
                                        };
                                        changed = true;
                                    }
                                });
                                if ui.checkbox(&mut fdef.searchable, "Searchable").changed() {
                                    changed = true;
                                }

                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new("VALUE SPECIFICATIONS")
                                        .strong()
                                        .color(t.accent),
                                );
                                ui.add_space(4.0);
                                if ui.checkbox(&mut fdef.can_be_null, "Can be null").changed() {
                                    changed = true;
                                }
                                if let FieldType::Enum(mut eid) = fdef.base_type().clone() {
                                    let enum_name = app
                                        .project
                                        .defs
                                        .enum_def(eid)
                                        .map(|e| e.name.clone())
                                        .unwrap_or_else(|| "None".to_string());
                                    ui.horizontal(|ui| {
                                        ui.label("Enum");
                                        ComboBox::from_id_salt("lvl_field_enum_pick")
                                            .selected_text(enum_name)
                                            .show_ui(ui, |ui| {
                                                for ed in &app.project.defs.enums {
                                                    if ui
                                                        .selectable_value(&mut eid, ed.id, &ed.name)
                                                        .changed()
                                                    {
                                                        fdef.field_type = if fdef.is_array() {
                                                            FieldType::Array(Box::new(
                                                                FieldType::Enum(eid),
                                                            ))
                                                        } else {
                                                            FieldType::Enum(eid)
                                                        };
                                                        changed = true;
                                                    }
                                                }
                                            });
                                    });
                                }

                                ui.add_space(8.0);
                                ui.label(RichText::new("DISPLAY").strong().color(t.accent));
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.label("Display in editor");
                                    let modes = [
                                        (EditorDisplayMode::Hidden, "Hidden"),
                                        (EditorDisplayMode::ValueOnly, "Show value only"),
                                        (EditorDisplayMode::NameAndValue, "Name and value"),
                                    ];
                                    let cur_lbl = modes
                                        .iter()
                                        .find(|(m, _)| *m == fdef.editor_display_mode)
                                        .map(|(_, l)| *l)
                                        .unwrap_or("Custom");
                                    ComboBox::from_id_salt("lvl_field_disp_mode")
                                        .selected_text(cur_lbl)
                                        .show_ui(ui, |ui| {
                                            for (m, l) in modes {
                                                if ui
                                                    .selectable_value(
                                                        &mut fdef.editor_display_mode,
                                                        m,
                                                        l,
                                                    )
                                                    .changed()
                                                {
                                                    changed = true;
                                                }
                                            }
                                        });
                                    if ui
                                        .checkbox(
                                            &mut fdef.editor_show_in_world,
                                            "Show in world view",
                                        )
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                });
                                if ui
                                    .checkbox(&mut fdef.editor_always_show, "Always show")
                                    .changed()
                                {
                                    changed = true;
                                }
                                if ui
                                    .checkbox(&mut fdef.use_for_smart_color, "Override Level color")
                                    .changed()
                                {
                                    changed = true;
                                }

                                if changed {
                                    app.execute_command(Box::new(UpdateLevelFieldDefCommand::new(
                                        idx, fdef,
                                    )));
                                }
                            });
                    });
                });
        });

    if close_req || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.level_fields_modal.open = false;
        app.level_fields_modal.show_type_picker = false;
    }
}
