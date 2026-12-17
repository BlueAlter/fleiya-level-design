//! Enum identifier, attributes card, tileset selection, and tag management.

use egui::Ui;

use mv_canvas::icons::Icon;
use mv_canvas::theme::Tokens;

use super::types::{card_label, EnumViewState};
use crate::features::editor::shell_app::ShellApp;
use crate::features::enums::file::EnumFileDialogManager;
use crate::features::enums::metrics::*;
use crate::shared::ui::icon_button::{icon_button, IconButtonStyle};
use crate::shared::ui::section_container::SectionContainer;
use crate::shared::ui::tag_row::tag_row;
use crate::shared::ui::text_field::{text_field, FieldStyle};
use crate::shared::ui::tileset_select::{tileset_select, TilesetSelectItem};

pub fn render_attributes(
    app: &mut ShellApp,
    ui: &mut Ui,
    state: &mut EnumViewState,
    dialog_manager: &std::sync::Arc<EnumFileDialogManager>,
    enum_idx: usize,
) {
    let t = Tokens::get(ui.ctx());
    let current_enum_id = app.enum_draft[enum_idx].id;
    let _is_val_dragging = state.value_drag.is_active();

    // 3. Section: ENUM IDENTIFIER & ATTRIBUTES (Frozen top card)
    let mut collapse_attributes = state.collapse_attributes;
    SectionContainer::new("ENUM IDENTIFIER & ATTRIBUTES")
        .use_toggle_collapse(true)
        .show(
            ui,
            &t,
            &mut collapse_attributes,
            |_| {},
            |ui| {
                ui.set_width(ui.available_width());

                // Row 1: Enum Identifier + Export this enum icon
                ui.horizontal(|ui| {
                    card_label(ui, "Enum Identifier", &t);
                    let export_btn_w = ICON_BUTTON_SIZE_FORM;
                    let gap = ui.spacing().item_spacing.x;
                    let text_w = (ui.available_width() - export_btn_w - gap).max(60.0);
                    let mut name_text = app.enum_draft[enum_idx].name.clone();

                    let style = FieldStyle::default()
                        .with_hint("Identifier")
                        .with_outline(true);

                    let resp = ui
                        .scope(|ui| {
                            ui.set_max_width(text_w);
                            text_field(ui, &mut name_text, style)
                        })
                        .inner;

                    if resp.changed {
                        if name_text.chars().count() > 48 {
                            name_text = name_text.chars().take(48).collect();
                        }
                        app.enum_draft[enum_idx].name = name_text;
                        app.enum_draft_revision += 1;
                    }

                    // Top-right "Export this enum" button (1:1 square: 32x32)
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

                ui.add_space(8.0);

                // Row 2: Tileset dropdown
                ui.horizontal(|ui| {
                    ui.spacing_mut().interact_size.y = CONTROL_HEIGHT_FORM;
                    card_label(ui, "Tileset:", &t);

                    let tileset_items: Vec<TilesetSelectItem<mv_core::id::TilesetDefId>> = app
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

                ui.add_space(8.0);

                // Row 3: Tags row
                ui.horizontal(|ui| {
                    ui.spacing_mut().interact_size.y = CONTROL_HEIGHT_FORM;
                    card_label(ui, "Tags:", &t);

                    let current_tags = app.enum_draft[enum_idx].tags.clone();
                    let all_tags = mv_core::marking::known_tags_for_project(&app.project);
                    let mut changed = false;
                    for event in tag_row(ui, &current_tags, &all_tags) {
                        changed |=
                            super::tags::apply_tag_event(&mut app.enum_draft, enum_idx, event);
                    }
                    if changed {
                        app.enum_draft_revision += 1;
                    }
                });
            },
        );
    state.collapse_attributes = collapse_attributes;
}
