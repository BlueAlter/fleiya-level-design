//! Resizable left panel showing enum definitions list, search filtering, and quick actions
//! powered by `craft-ui-widgets::list::List` and `craft-ui-panels::sections::Section`.

use egui::{
    Align2, Area, Color32, CornerRadius, Frame, IdSalt, Margin, Order, Pos2, Rect, RichText,
    Stroke, StrokeKind, TextEdit, Ui,
};

use lc_canvas::icons::Icon;
use lc_canvas::theme::Tokens;
use lc_core::defs::{EnumDef, EnumValueDef};
use lc_core::id::EnumDefId;

use super::types::{
    compute_enum_usage, enum_card_menu_items, DeleteTarget, EnumListAction, EnumViewState,
    MoreMenuAction,
};
use crate::features::editor::shell_app::ShellApp;
use crate::features::enums::file::EnumFileDialogManager;
use crate::features::enums::metrics::*;
use crate::shared::ui::context_menu::{
    show_context_menu, show_context_menu_contents, ContextMenuTheme, MenuAnchor, MenuItem,
};
use crate::shared::ui::craft_workspace::{
    move_reordered_item, workspace_list, workspace_section_fixed, WorkspaceListItem,
};
use crate::shared::ui::icon_button::{icon_button, IconButtonStyle};

/// Renders the resizable left sidebar of enum definitions using `craft-ui` Section & List.
pub fn render_left_panel(
    app: &mut ShellApp,
    ui: &mut Ui,
    state: &mut EnumViewState,
    dialog_manager: &std::sync::Arc<EnumFileDialogManager>,
) {
    let t = Tokens::get(ui.ctx());
    let full_rect = ui.max_rect();
    state.card_rects = vec![full_rect];
    state.delete_btn_rects.clear();

    Frame::new()
        .fill(t.panel)
        .inner_margin(Margin::same(WORKSPACE_PADDING as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(ui.available_height());

            // 1. Top action row: "+ New Enum" (dynamic stretch) + square 1:1 "..." button
            let btn_h = CONTROL_HEIGHT_COMPACT;
            let gap = 6.0;
            let dots_btn_size = ICON_BUTTON_SIZE_COMPACT;
            let new_btn_w = (ui.available_width() - dots_btn_size - gap).max(1.0);

            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;

                let new_btn = ui.add_sized(
                    [new_btn_w, btn_h],
                    egui::Button::new(
                        RichText::new("+ New Enum")
                            .size(12.0)
                            .strong()
                            .color(t.invert_fg),
                    )
                    .fill(t.accent)
                    .corner_radius(CornerRadius::ZERO),
                );
                if new_btn.clicked() {
                    let next_id =
                        EnumDefId(app.enum_draft.iter().map(|e| e.id.0).max().unwrap_or(0) + 1);
                    let name = format!("Enum_{}", next_id.0);
                    let def = EnumDef {
                        id: next_id,
                        name,
                        tileset_id: None,
                        tags: Vec::new(),
                        values: vec![
                            EnumValueDef {
                                id: "Common".to_string(),
                                name: "Common".to_string(),
                                color: [156, 163, 175, 255],
                                tile: None,
                            },
                            EnumValueDef {
                                id: "Uncommon".to_string(),
                                name: "Uncommon".to_string(),
                                color: [61, 214, 184, 255],
                                tile: None,
                            },
                        ],
                    };
                    state.ensure_value_uids(next_id, 2);
                    app.enum_drafts.insert(
                        next_id,
                        crate::features::editor::shell_app::EnumDraft::new(def.clone()),
                    );
                    app.enum_draft.push(def);
                    app.selected_enum_def = Some(next_id);
                    app.enum_draft_revision += 1;
                }

                let dots_resp = icon_button(
                    ui,
                    Icon::DotsThreeVertical,
                    dots_btn_size,
                    IconButtonStyle::bordered(),
                )
                .on_hover_text("More actions (Import / Export All)");

                let more_menu_items = [
                    MenuItem::action(MoreMenuAction::Import, "Import...", Icon::Import),
                    MenuItem::action(MoreMenuAction::ExportAll, "Export All...", Icon::Export),
                ];

                if let Some(act) = show_context_menu(
                    ui,
                    MenuAnchor::button_with_id(
                        &dots_resp,
                        ui.scope_id().with("enum_left_more_menu_popup"),
                    ),
                    &more_menu_items,
                ) {
                    match act {
                        MoreMenuAction::Import => dialog_manager.request_import(),
                        MoreMenuAction::ExportAll => {
                            dialog_manager.request_export_all(&app.project.name);
                        }
                    }
                }
            });

            ui.add_space(8.0);

            // 2. Full-width search box (adapts seamlessly when panel is resized)
            ui.add_sized(
                [ui.available_width(), 28.0],
                TextEdit::singleline(&mut state.search_query)
                    .id_salt("enum_search_query")
                    .hint_text("Search enums...")
                    .align(Align2::LEFT_CENTER)
                    .margin(Margin::symmetric(8, 0)),
            );

            ui.add_space(10.0);

            // 3. Section + craft-ui List
            let query = state.search_query.trim().to_lowercase();
            let filtered_enums: Vec<&EnumDef> = app
                .enum_draft
                .iter()
                .filter(|e| query.is_empty() || e.name.to_lowercase().contains(&query))
                .collect();

            let section_title = format!("ENUM DEFINITIONS ({})", app.enum_draft.len());
            let mut list_events = None;

            workspace_section_fixed(ui, "enum_defs_section", &section_title, None, |ui, _| {
                let list_items: Vec<WorkspaceListItem<'_, EnumDefId>> = filtered_enums
                    .iter()
                    .map(|e| {
                        let colors: Vec<Color32> = e
                            .values
                            .iter()
                            .take(4)
                            .map(|v| {
                                Color32::from_rgba_premultiplied(
                                    v.color[0], v.color[1], v.color[2], 255,
                                )
                            })
                            .collect();
                        let border_color = t.line;
                        WorkspaceListItem {
                            key: e.id,
                            title: e.name.clone(),
                            trailing: Some(format!("{}", e.values.len())),
                            thumb: Some(Box::new(move |pcx, rect| {
                                let p = &pcx.painter;
                                if colors.is_empty() {
                                    p.rect_stroke(
                                        rect,
                                        CornerRadius::ZERO,
                                        Stroke::new(1.0, border_color),
                                        StrokeKind::Inside,
                                    );
                                } else {
                                    let count = colors.len() as f32;
                                    let slice_w = (rect.width() / count).max(2.0);
                                    for (idx, color) in colors.iter().enumerate() {
                                        let r = Rect::from_min_max(
                                            Pos2::new(
                                                rect.min.x + idx as f32 * slice_w,
                                                rect.min.y,
                                            ),
                                            Pos2::new(
                                                (rect.min.x + (idx + 1) as f32 * slice_w)
                                                    .min(rect.max.x),
                                                rect.max.y,
                                            ),
                                        );
                                        p.rect_filled(r, CornerRadius::ZERO, *color);
                                    }
                                    p.rect_stroke(
                                        rect,
                                        CornerRadius::ZERO,
                                        Stroke::new(1.0, border_color),
                                        StrokeKind::Inside,
                                    );
                                }
                            })),
                        }
                    })
                    .collect();

                list_events = Some(workspace_list(
                    ui,
                    "enum_defs_craft_list",
                    "Enum Definitions",
                    "No matching enums",
                    list_items,
                    app.selected_enum_def.as_ref(),
                    query.is_empty(),
                ));
            });

            if let Some(ev) = list_events {
                if let Some(selected_id) = ev.selected {
                    app.selected_enum_def = Some(selected_id);
                }

                if let Some((from_id, to_filtered_idx)) = ev.reordered {
                    if let Some(from_real) = app.enum_draft.iter().position(|e| e.id == from_id) {
                        let to_real = if to_filtered_idx < filtered_enums.len() {
                            let target_id = filtered_enums[to_filtered_idx].id;
                            app.enum_draft
                                .iter()
                                .position(|e| e.id == target_id)
                                .unwrap_or(from_real)
                        } else {
                            app.enum_draft.len().saturating_sub(1)
                        };
                        if move_reordered_item(&mut app.enum_draft, from_real, to_real) {
                            app.enum_draft_revision += 1;
                        }
                    }
                }

                if let Some((menu_id, pos)) = ev.context_menu {
                    state.list_context_menu = Some((menu_id, pos));
                }
            }

            // Floating context menu triggered from craft-ui list row menu / right-click
            let mut pending_list_action: Option<EnumListAction> = None;
            if let Some((menu_id, pos)) = state.list_context_menu {
                let items = enum_card_menu_items(menu_id);
                let theme = ContextMenuTheme::default();
                let area_resp = Area::new(ui.scope_id().with(IdSalt::new("enum_list_ctx_menu")))
                    .order(Order::Foreground)
                    .fixed_pos(pos)
                    .show(ui.ctx(), |ui| {
                        theme
                            .frame(&t)
                            .show(ui, |ui| {
                                show_context_menu_contents(ui, &theme, &t, 180.0, &items)
                            })
                            .inner
                    });
                if let Some(act) = area_resp.inner {
                    pending_list_action = Some(act);
                    state.list_context_menu = None;
                } else if ui.input(|i| i.key_pressed(egui::Key::Escape))
                    || (ui.input(|i| i.pointer.any_click()) && !area_resp.response.hovered())
                {
                    state.list_context_menu = None;
                }
            }

            if let Some(action) = pending_list_action {
                match action {
                    EnumListAction::Duplicate(id) => {
                        if let Some(new_id) = app.duplicate_enum(id) {
                            app.selected_enum_def = Some(new_id);
                        }
                    }
                    EnumListAction::Delete(id) => {
                        let (entity_count, field_count) = compute_enum_usage(&app.project, id);
                        let target_name = app
                            .enum_draft
                            .iter()
                            .find(|e| e.id == id)
                            .map(|e| e.name.clone())
                            .unwrap_or_default();
                        state.pending_delete = Some(DeleteTarget::Enum {
                            id,
                            name: target_name,
                            entity_count,
                            field_count,
                        });
                    }
                }
            }
        });
}
