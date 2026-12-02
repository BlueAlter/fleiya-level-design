//! Enum Definitions workspace view, detail editor, and modal dialogs
//! powered by `craft-ui-panels` and `craft-ui-widgets`.

pub mod attributes;
pub mod file_ops;
pub mod footer;
pub mod left_panel;
pub mod left_panel_preview;
pub mod modals;
pub mod tile_picker;
mod tile_well;
pub mod types;
pub mod values;

pub use attributes::*;
pub use file_ops::*;
pub use footer::*;
pub use left_panel::*;
pub use modals::*;
pub use tile_picker::*;
pub use types::*;
pub use values::*;

use std::cell::Cell;

use egui::{Frame, Margin, Ui};
use lc_canvas::theme::Tokens;

use crate::features::editor::shell_app::ShellApp;
use crate::features::enums::file::EnumFileDialogManager;
use crate::features::enums::i18n;
use crate::features::enums::metrics::WORKSPACE_PADDING;
use crate::shared::i18n::{doc, tr};
use crate::shared::ui::craft_runtime::ensure_craft_ui_installed;
use crate::shared::ui::craft_workspace::{
    split_workspace, workspace_panel, workspace_tab_strip, SplitWorkspaceConfig, WorkspacePane,
    WorkspaceSlotFn,
};
use crate::shared::ui::markdown_document::render_markdown_document;
use crate::shared::ui::tag_input::input_blocker;

/// Primary entrypoint rendering the Enum Definitions workspace.
pub fn render_enum_view(app: &mut ShellApp, ui: &mut Ui) {
    i18n::register();
    ensure_craft_ui_installed(ui.ctx());

    let t = Tokens::get(ui.ctx());
    let state_id = egui::Id::unique("enum_mode_view_transient_state");
    let mut state = ui
        .ctx()
        .data_mut(|d| d.get_temp::<EnumViewState>(state_id).unwrap_or_default());

    let dialog_mgr = egui::Id::unique("enum_file_dialog_mgr");
    let dialog_manager = ui.ctx().data_mut(|d| {
        d.get_temp::<std::sync::Arc<EnumFileDialogManager>>(dialog_mgr)
            .unwrap_or_else(|| {
                let m = std::sync::Arc::new(EnumFileDialogManager::new());
                d.insert_temp(dialog_mgr, m.clone());
                m
            })
    });

    // 0. Poll background file dialog results
    if let Some(msg) = dialog_manager.poll() {
        handle_file_dialog_message(app, &mut state, msg);
    }

    // Ensure a valid enum is selected from draft
    let enums = &app.enum_draft;
    if app.selected_enum_def.is_none() || !enums.iter().any(|e| Some(e.id) == app.selected_enum_def)
    {
        app.selected_enum_def = enums
            .iter()
            .find(|e| e.name == "ItemRarity")
            .map(|e| e.id)
            .or_else(|| enums.first().map(|e| e.id));
    }

    // Reinforce text selection disabling on all styles
    ui.ctx().all_styles_mut(|s| {
        s.interaction.selectable_labels = false;
        s.interaction.multi_widget_text_select = false;
    });

    let selected_enum_info = app
        .selected_enum_def
        .and_then(|id| app.enum_draft.iter().find(|e| e.id == id))
        .map(|e| (e.id, e.name.clone(), e.values.len()));

    let (entity_count, field_count) = if let Some(ref info) = selected_enum_info {
        match state.cached_usage {
            Some((cid, vcnt, ec, fc)) if cid == info.0 && vcnt == info.2 => (ec, fc),
            _ => {
                let (ec, fc) = compute_enum_usage(&app.project, info.0);
                state.cached_usage = Some((info.0, info.2, ec, fc));
                (ec, fc)
            }
        }
    } else {
        (0, 0)
    };

    let tab_labels = [
        tr(i18n::keys::ENUMS_TAB_DEFINITION),
        tr(i18n::keys::ENUMS_TAB_DOCUMENT),
    ];

    egui::CentralPanel::default()
        .frame(Frame::new().fill(t.bg).inner_margin(Margin::ZERO))
        .show(ui, |ui| {
            split_workspace(
                ui,
                "enum_mode_split_workspace",
                SplitWorkspaceConfig::default(),
                |ui, pane, _rect| match pane {
                    WorkspacePane::Left => {
                        render_left_panel(app, ui, &mut state, &dialog_manager);
                    }
                    WorkspacePane::Main => {
                        ui.set_width(ui.available_width());
                        ui.set_height(ui.available_height());

                        // Shared craft-ui TabStrip pinned at top of detail workspace
                        Frame::new()
                            .fill(t.bg)
                            .inner_margin(Margin::symmetric(WORKSPACE_PADDING as i8, 6))
                            .show(ui, |ui| {
                                workspace_tab_strip(
                                    ui,
                                    "enum_mode_tab_strip",
                                    &tab_labels,
                                    &mut state.active_sub_tab,
                                );
                            });

                        let sel_id = app.selected_enum_def;
                        let selected_idx =
                            sel_id.and_then(|id| app.enum_draft.iter().position(|e| e.id == id));

                        if state.active_sub_tab == DOCUMENT_SUB_TAB {
                            let doc_cache = state.doc_cache.clone();
                            let t_doc = t;
                            workspace_panel(
                                ui,
                                "enum_doc_panel",
                                "Enum Documentation",
                                false,
                                false,
                                None,
                                |ui, _| {
                                    let mut cache = match doc_cache.lock() {
                                        Ok(guard) => guard,
                                        Err(poisoned) => poisoned.into_inner(),
                                    };
                                    render_markdown_document(
                                        ui,
                                        &t_doc,
                                        &mut cache,
                                        doc("enum", "overview"),
                                    );
                                },
                            );
                        } else if let Some(enum_idx) = selected_idx {
                            let save_clicked = Cell::new(false);
                            let revert_clicked = Cell::new(false);
                            let is_dirty = app.enum_is_dirty();
                            let footer_id = selected_enum_info.as_ref().map(|e| e.0);
                            let panel_title = selected_enum_info
                                .as_ref()
                                .map_or_else(|| "Enum".to_string(), |e| e.1.clone());
                            let t_footer = t;

                            let footer: WorkspaceSlotFn<'_> = Box::new(|ui, _| {
                                let actions = render_detail_footer_bar(
                                    ui,
                                    &t_footer,
                                    footer_id,
                                    entity_count,
                                    field_count,
                                    is_dirty,
                                );
                                if !ui.is_sizing_pass() {
                                    if actions.save {
                                        save_clicked.set(true);
                                    }
                                    if actions.revert {
                                        revert_clicked.set(true);
                                    }
                                }
                            });

                            workspace_panel(
                                ui,
                                "enum_def_detail_panel",
                                &panel_title,
                                false,
                                false,
                                Some(footer),
                                |ui, _| {
                                    render_attributes(
                                        app,
                                        ui,
                                        &mut state,
                                        &dialog_manager,
                                        enum_idx,
                                    );
                                    ui.add_space(10.0);
                                    render_values(app, ui, &mut state, enum_idx);
                                },
                            );

                            if save_clicked.get() {
                                perform_enum_save(app, &mut state);
                            }
                            if revert_clicked.get() {
                                state.revert_confirm_open = true;
                            }
                        } else {
                            ui.vertical_centered(|ui| {
                                ui.add_space(40.0);
                                ui.label(
                                    egui::RichText::new(
                                        "Select an enum definition from the left panel to edit.",
                                    )
                                    .color(t.muted),
                                );
                            });
                        }
                    }
                },
            );
        });

    // Reset color picker drag tracking on mouse release
    if ui.input(|i| i.pointer.any_released()) {
        state.color_picker_dragging = false;
    }

    // 3. Confirmation modals and TilePicker
    render_modals(app, ui, &mut state);

    sync_enum_draft_shadows(app);

    if state.tag_editing_id.is_some() || state.tag_inline_new_active {
        input_blocker(ui.ctx());
    }

    state.previous_selected_enum = app.selected_enum_def;
    ui.ctx().data_mut(|d| d.insert_temp(state_id, state));
}
