//! Enum identifier, attributes card, tileset selection, and tag management.

use egui::{RichText, Ui};

use lc_canvas::icons::Icon;
use lc_canvas::theme::Tokens;

use super::types::EnumViewState;
use crate::features::editor::shell_app::ShellApp;
use crate::features::enums::file::EnumFileDialogManager;
use crate::features::enums::i18n::keys;
use crate::features::enums::metrics::*;
use crate::shared::i18n::tr;
use crate::shared::ui::craft_workspace::{
    workspace_field, workspace_form_group, workspace_group_box,
};
use crate::shared::ui::icon_button::{icon_button, IconButtonStyle};
use crate::shared::ui::tag_row::{tag_row, TagEvent};
use crate::shared::ui::text_field::{text_field, FieldStyle};
use crate::shared::ui::tileset_select::{tileset_select, TilesetSelectItem};

/// Renders the enum heading, description, and `craft-ui` GroupBox + FieldGroup attributes form.
pub fn render_attributes(
    app: &mut ShellApp,
    ui: &mut Ui,
    state: &mut EnumViewState,
    dialog_manager: &std::sync::Arc<EnumFileDialogManager>,
    enum_idx: usize,
) {
    let t = Tokens::get(ui.ctx());
    let current_enum_id = app.enum_draft[enum_idx].id;

    // 1. Title & Description + Export button
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_max_width((ui.available_width() - ICON_BUTTON_SIZE_FORM - 12.0).max(120.0));
            ui.add(
                egui::Label::new(
                    RichText::new(format!("{} (Enum)", app.enum_draft[enum_idx].name))
                        .size(20.0)
                        .strong()
                        .color(t.ink_strong),
                )
                .truncate(),
            );
            ui.label(
                RichText::new(tr(keys::ENUMS_DESCRIPTION))
                    .size(11.5)
                    .color(t.muted),
            );
        });

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let export_btn = icon_button(
                ui,
                Icon::Export,
                ICON_BUTTON_SIZE_FORM,
                IconButtonStyle::bordered(),
            )
            .on_hover_text("Export this enum (.fleiyaenum)");

            if export_btn.clicked() {
                let name_snapshot = app.enum_draft[enum_idx].name.clone();
                dialog_manager.request_export_one(&name_snapshot, current_enum_id);
            }
        });
    });

    ui.add_space(10.0);

    // 2. ENUM IDENTIFIER & ATTRIBUTES card via craft-ui GroupBox + FieldGroup
    workspace_group_box(
        ui,
        "enum_attributes_group",
        "ENUM IDENTIFIER & ATTRIBUTES",
        |ui, _| {
            workspace_form_group(ui, "enum_attributes_form", "Attributes", |ui| {
                // Row 1: Enum Identifier
                workspace_field(ui, "enum_attr_identifier", "Enum Identifier", |ui| {
                    let mut name_text = app.enum_draft[enum_idx].name.clone();
                    let style = FieldStyle::default()
                        .with_hint("Identifier")
                        .with_outline(true);

                    let resp = text_field(ui, &mut name_text, style);
                    if resp.changed {
                        if name_text.chars().count() > 48 {
                            name_text = name_text.chars().take(48).collect();
                        }
                        app.enum_draft[enum_idx].name = name_text;
                        app.enum_draft_revision += 1;
                    }
                });

                // Row 2: Tileset dropdown
                workspace_field(ui, "enum_attr_tileset", "Tileset", |ui| {
                    ui.spacing_mut().interact_size.y = CONTROL_HEIGHT_FORM;

                    let tileset_items: Vec<TilesetSelectItem<lc_core::id::TilesetDefId>> = app
                        .project
                        .defs
                        .tilesets
                        .iter()
                        .map(|ts| TilesetSelectItem::new(ts.id, ts.name.clone()))
                        .collect();

                    let prev_ts = app.enum_draft[enum_idx].tileset_id;
                    let mut chosen_ts = prev_ts;

                    if tileset_select(ui, &tileset_items, &mut chosen_ts, true)
                        && chosen_ts != prev_ts
                    {
                        let has_bound_tiles = app.enum_draft[enum_idx]
                            .values
                            .iter()
                            .any(|v| v.tile.is_some());
                        if has_bound_tiles {
                            state.pending_tileset_change = Some(chosen_ts);
                        } else {
                            app.enum_draft[enum_idx].tileset_id = chosen_ts;
                            if let Some(ed) = app.enum_drafts.get_mut(&current_enum_id) {
                                ed.def.tileset_id = chosen_ts;
                                ed.revision += 1;
                            }
                            if let Some(tid) = chosen_ts {
                                app.enum_tileset_map.insert(current_enum_id, tid);
                            } else {
                                app.enum_tileset_map.remove(&current_enum_id);
                            }
                            app.enum_draft_revision += 1;
                        }
                    }
                });

                // Row 3: Tags row
                workspace_field(ui, "enum_attr_tags", "Tags", |ui| {
                    ui.spacing_mut().interact_size.y = CONTROL_HEIGHT_FORM;

                    let assigned_tag_ids: Vec<crate::features::editor::shell_app::TagId> = app
                        .enum_tags_map
                        .get(&current_enum_id)
                        .cloned()
                        .unwrap_or_default();

                    let assigned_tags: Vec<String> = assigned_tag_ids
                        .iter()
                        .filter_map(|id| {
                            app.tag_registry
                                .iter()
                                .find(|t| t.id == *id)
                                .map(|t| t.name.clone())
                        })
                        .collect();

                    let all_tags: Vec<String> =
                        app.tag_registry.iter().map(|t| t.name.clone()).collect();

                    let events = tag_row(ui, &assigned_tags, &all_tags);
                    for ev in events {
                        match ev {
                            TagEvent::Add(tag_name) => {
                                let tag_id = app.get_or_create_tag(&tag_name);
                                app.assign_tag_to_enum(current_enum_id, tag_id);
                            }
                            TagEvent::Remove(tag_name) => {
                                if let Some(tag) =
                                    app.tag_registry.iter().find(|t| t.name == tag_name)
                                {
                                    app.remove_tag_from_enum(current_enum_id, tag.id);
                                }
                            }
                            TagEvent::Rename { from, to } => {
                                if let Some(tag) = app.tag_registry.iter().find(|t| t.name == from)
                                {
                                    if let Err(e) = app.rename_tag(tag.id, &to) {
                                        state.toast = Some((e, std::time::Instant::now()));
                                    }
                                }
                            }
                        }
                    }
                });
            });
        },
    );
}
