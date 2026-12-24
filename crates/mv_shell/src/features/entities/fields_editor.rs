//! LDtk-parity toggleable `ENTITY VALUES` 2-column fixed-height layout.

use egui::{
    vec2, Align, Color32, CornerRadius, Frame, Id, Layout, Margin, Pos2, Rect, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, Ui,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::{self, Tokens};
use mv_core::defs::EntityDef;
use mv_core::fields::{FieldDef, FieldType};
use mv_feature_entities::{
    AddEntityFieldCommand, RemoveEntityFieldCommand, ReorderEntityFieldCommand,
    UpdateEntityFieldCommand,
};

use super::field_config_card::render_selected_field_config;
use super::field_type_grid::{
    clear_type_grid_selector_state, field_type_color, render_add_field_buttons,
    render_type_grid_selector,
};
use super::state::EntityViewState;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::context_menu::{show_context_menu_contents, ContextMenuTheme, MenuItem};
use crate::shared::ui::drag_list::DragListState;
use crate::shared::ui::reorder_list::{reorder_list, ListItem};
use crate::shared::ui::reorder_row::{
    GhostPreview, MoveDirection, Slot as BodySlot, Trailing, ROW_LAYOUT_CARD,
};
use crate::shared::ui::section_container::SectionContainer;

const MIN_CARD_H: f32 = 320.0;
const MAX_CARD_H: f32 = 560.0;

pub(crate) fn compact_type_badge(field: &FieldDef) -> String {
    let base = match field.base_type() {
        FieldType::Int => "123",
        FieldType::Float => "1.2",
        FieldType::Bool => "Bit",
        FieldType::String => "Str",
        FieldType::Multilines => "Txt",
        FieldType::Color => "Clr",
        FieldType::Enum(_) => "Enu",
        FieldType::Point => "Pt",
        FieldType::EntityRef => "Ref",
        FieldType::FilePath => "File",
        FieldType::Tile => "Tile",
        FieldType::Array(_) => "Arr",
    };
    if field.is_array() {
        format!("[{base}]")
    } else {
        base.to_string()
    }
}

/// Renders the center `ENTITY VALUES` section as a 2-column fixed-height layout:
/// an outline-only left field list card and a scrollable right field configuration card.
pub fn render_entity_fields_section(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut EntityViewState,
    def: &EntityDef,
    app_height: f32,
) {
    if def.fields.is_empty() {
        state.selected_field_idx = None;
    } else if state
        .selected_field_idx
        .is_none_or(|idx| idx >= def.fields.len())
    {
        state.selected_field_idx = Some(0);
    }

    let field_count = def.fields.len();
    let header_title = format!("ENTITY VALUES ({field_count} DEFINED)");

    let mut collapsed = state.collapse_fields;
    let container = SectionContainer::new(&header_title).use_toggle_collapse(true);
    let header = container.show_header(ui, t, &mut collapsed, |_| {});
    state.collapse_fields = collapsed;

    let mut add_type: Option<FieldType> = None;
    let mut delete_name: Option<String> = None;
    let mut reorder_pair: Option<(usize, usize)> = None;

    container.show_body(ui, t, &header, |ui| {
        let total_w = ui.available_width().max(240.0);
        let card_h = (app_height - 392.0).clamp(MIN_CARD_H, MAX_CARD_H);
        let (row_rect, _) = ui.allocate_exact_size(vec2(total_w, card_h), Sense::hover());

        let gap = 12.0;
        let left_w = 236.0f32.min((total_w - gap - 240.0).max(160.0));
        let left_rect = Rect::from_min_size(row_rect.min, vec2(left_w, card_h));
        let right_rect = Rect::from_min_max(
            Pos2::new(left_rect.right() + gap, row_rect.top()),
            row_rect.max,
        );

        // Paint both fixed-height cards with crisp zero-radius outlines.
        ui.painter().rect(
            left_rect,
            CornerRadius::ZERO,
            t.bg,
            Stroke::new(1.0, t.hairline().color),
            StrokeKind::Inside,
        );
        ui.painter().rect(
            right_rect,
            CornerRadius::ZERO,
            t.panel,
            Stroke::new(1.0, t.hairline().color),
            StrokeKind::Inside,
        );

        // Left column: outline-only field list card with "+ SINGLE VALUE" / "+ ARRAY" footer.
        let left_header_rect = Rect::from_min_size(
            left_rect.min + vec2(1.0, 1.0),
            vec2((left_rect.width() - 2.0).max(1.0), 28.0),
        );
        let footer_h = 44.0;
        let left_footer_rect = Rect::from_min_max(
            Pos2::new(left_rect.left() + 1.0, left_rect.bottom() - 1.0 - footer_h),
            Pos2::new(left_rect.right() - 1.0, left_rect.bottom() - 1.0),
        );
        let left_list_rect = Rect::from_min_max(
            Pos2::new(left_rect.left() + 1.0, left_header_rect.bottom()),
            Pos2::new(left_rect.right() - 1.0, left_footer_rect.top()),
        );

        ui.painter().hline(
            left_footer_rect.x_range(),
            left_footer_rect.top(),
            Stroke::new(1.0, t.hairline().color),
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(left_header_rect.shrink2(vec2(10.0, 0.0)))
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.set_clip_rect(left_header_rect.intersect(ui.clip_rect()));
                ui.label(
                    RichText::new("FIELD SAMPLES")
                        .size(10.5)
                        .strong()
                        .color(t.accent_ink),
                );
            },
        );

        if !def.fields.is_empty() {
            let list_area = left_list_rect.shrink2(vec2(10.0, 6.0));
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(list_area)
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    ui.set_clip_rect(list_area.intersect(ui.clip_rect()));
                    ui.set_width(list_area.width());
                    ui.set_max_width(list_area.width());
                    ScrollArea::vertical()
                        .id_salt(("entity_field_list_scroll", def.id))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let scroll_w = (ui.available_width() - 8.0).max(100.0);
                            ui.set_width(scroll_w);
                            ui.set_max_width(scroll_w);
                            render_field_list(
                                ui,
                                t,
                                state,
                                def,
                                &mut delete_name,
                                &mut reorder_pair,
                            );
                        });
                },
            );
        } else {
            let empty_area = left_list_rect.shrink2(vec2(10.0, 8.0));
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(empty_area)
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    ui.label(
                        RichText::new("No fields yet.\nUse + SINGLE VALUE or + ARRAY below.")
                            .size(11.0)
                            .color(t.muted),
                    );
                },
            );
        }

        let footer_area = left_footer_rect.shrink2(vec2(10.0, 8.0));
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(footer_area)
                .layout(Layout::top_down(Align::Min)),
            |ui| {
                ui.set_clip_rect(footer_area.intersect(ui.clip_rect()));
                ui.set_width(footer_area.width());
                let footer_w = ui.available_width().max(120.0);
                if let Some(ft) = render_add_field_buttons(ui, app, t, footer_w, def.id) {
                    add_type = Some(ft);
                }
            },
        );

        // Right column: fixed-height scrollable configuration card for the selected field.
        let inner_rect = right_rect.shrink(1.0);
        let content_rect = Rect::from_min_max(
            Pos2::new(inner_rect.left() + 8.0, inner_rect.top()),
            Pos2::new(inner_rect.right() - 8.0, inner_rect.bottom()),
        );
        let content_w = content_rect.width().max(150.0);
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(content_rect)
                .layout(Layout::top_down(Align::Min)),
            |ui| {
                ui.set_clip_rect(content_rect.intersect(ui.clip_rect()));
                ui.set_width(content_w);
                ui.set_max_width(content_w);

                ScrollArea::vertical()
                    .id_salt(("entity_field_config_scroll", def.id))
                    .max_width(content_w)
                    .max_height(content_rect.height().max(80.0))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(content_w);
                        ui.set_max_width(content_w);
                        ui.add_space(6.0);
                        if let Some(sel_idx) = state.selected_field_idx {
                            if let Some(field) = def.fields.get(sel_idx) {
                                render_selected_field_config(
                                    app, ui, t, state, def, sel_idx, field,
                                );
                            }
                        } else {
                            ui.label(
                                RichText::new(
                                    "Select or add a field in the left panel to configure it.",
                                )
                                .size(12.0)
                                .color(t.muted),
                            );
                        }
                    });
            },
        );
    });

    if let Some(ty) = add_type {
        let mut idx = def.fields.len() + 1;
        let mut candidate = format!("field_{idx}");
        while def.field_def(&candidate).is_some() {
            idx += 1;
            candidate = format!("field_{idx}");
        }
        app.execute_command(Box::new(AddEntityFieldCommand::new(
            def.id,
            FieldDef::new(candidate, ty),
        )));
        state.selected_field_idx = Some(def.fields.len());
    }

    if let Some(name) = delete_name.clone() {
        app.execute_command(Box::new(RemoveEntityFieldCommand::new(def.id, name)));
        state.selected_field_idx = None;
        state.field_context_menu = None;
        state.field_context_convert = false;
    }

    if let Some((from, to)) = reorder_pair {
        app.execute_command(Box::new(ReorderEntityFieldCommand::new(def.id, from, to)));
        state.selected_field_idx = Some(to);
        state.field_context_menu = None;
    }

    render_field_context_menu(app, ui, t, state, def);
}

/// Renders the `ENTITY VALUES` list panel (header, scrollable field items, and `+ SINGLE VALUE` / `+ ARRAY` footer)
/// inside the bottom-right resizable panel.
pub(super) fn render_entity_values_list_panel(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut EntityViewState,
    def: &EntityDef,
) {
    if def.fields.is_empty() {
        state.selected_field_idx = None;
    } else if state
        .selected_field_idx
        .is_none_or(|idx| idx >= def.fields.len())
    {
        state.selected_field_idx = Some(0);
    }

    let mut add_type: Option<FieldType> = None;
    let mut delete_name: Option<String> = None;
    let mut reorder_pair: Option<(usize, usize)> = None;

    // Header
    crate::shared::ui::dock_tabs::craft_panel_title_header(
        ui,
        t,
        t.panel,
        |ui| {
            ui.label(
                RichText::new("ENTITY VALUES")
                    .size(11.5)
                    .strong()
                    .color(t.ink_strong),
            );
            ui.label(
                RichText::new(format!("({})", def.fields.len()))
                    .size(10.5)
                    .color(t.muted),
            );
        },
        |_| {},
    );

    // Footer: + SINGLE VALUE / + ARRAY buttons
    egui::Panel::bottom("entity_values_panel_footer")
        .frame(
            Frame::new()
                .fill(t.panel)
                .inner_margin(Margin::symmetric(10, 8)),
        )
        .show(ui, |ui| {
            ui.painter().hline(
                ui.max_rect().x_range(),
                ui.max_rect().top(),
                egui::Stroke::new(1.0, t.line),
            );
            let footer_w = ui.available_width().max(160.0);
            if let Some(ft) = render_add_field_buttons(ui, app, t, footer_w, def.id) {
                add_type = Some(ft);
            }
        });

    // Body: Scrollable field list
    Frame::new()
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            let inner_w = ui.available_width().max(140.0);
            ui.set_max_width(inner_w);

            if def.fields.is_empty() {
                ui.add_space(12.0);
                ui.label(
                    RichText::new("No fields yet.\nUse + SINGLE VALUE or + ARRAY below.")
                        .size(11.5)
                        .color(t.muted),
                );
            } else {
                ScrollArea::vertical()
                    .id_salt(("entity_field_list_scroll", def.id))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let scroll_w = (ui.available_width() - 8.0).max(120.0);
                        ui.set_width(scroll_w);
                        ui.set_max_width(scroll_w);
                        render_field_list(ui, t, state, def, &mut delete_name, &mut reorder_pair);
                    });
            }
        });

    if let Some(ty) = add_type {
        let mut idx = def.fields.len() + 1;
        let mut candidate = format!("field_{idx}");
        while def.field_def(&candidate).is_some() {
            idx += 1;
            candidate = format!("field_{idx}");
        }
        app.execute_command(Box::new(AddEntityFieldCommand::new(
            def.id,
            FieldDef::new(candidate, ty),
        )));
        state.selected_field_idx = Some(def.fields.len());
    }

    if let Some(name) = delete_name.clone() {
        app.execute_command(Box::new(RemoveEntityFieldCommand::new(def.id, name)));
        state.selected_field_idx = None;
        state.field_context_menu = None;
        state.field_context_convert = false;
    }

    if let Some((from, to)) = reorder_pair {
        app.execute_command(Box::new(ReorderEntityFieldCommand::new(def.id, from, to)));
        state.selected_field_idx = Some(to);
        state.field_context_menu = None;
    }

    render_field_context_menu(app, ui, t, state, def);
}

fn render_field_list(
    ui: &mut Ui,
    t: &Tokens,
    state: &mut EntityViewState,
    def: &EntityDef,
    delete_name: &mut Option<String>,
    reorder_pair: &mut Option<(usize, usize)>,
) {
    let drag_id = Id::new(("entity_fields_drag", def.id));
    let mut drag_state = ui
        .ctx()
        .data_mut(|d| d.get_temp::<DragListState>(drag_id).unwrap_or_default());

    let items: Vec<ListItem> = def
        .fields
        .iter()
        .enumerate()
        .map(|(idx, field)| {
            let is_selected = state.selected_field_idx == Some(idx);
            ListItem::new(
                format!("field_{}_{}", def.id.0, field.name),
                GhostPreview {
                    label: field.name.clone(),
                    color: is_selected.then_some(t.accent),
                    icon: None,
                },
            )
            .with_slots([BodySlot::Flex, BodySlot::Fixed(54.0)])
            .clickable(true)
            .selected(is_selected)
            .use_custom_color(false)
            .trailing(Trailing::Delete {
                tooltip: Some("Delete field".into()),
                disabled_reason: None,
            })
        })
        .collect();

    let events = reorder_list(
        ui,
        &mut drag_state,
        &items,
        ROW_LAYOUT_CARD,
        |ui, idx, body| {
            let Some(field) = def.fields.get(idx) else {
                return;
            };
            let is_selected = state.selected_field_idx == Some(idx);
            let badge = compact_type_badge(field);

            body.slot(ui, 0, |ui| {
                let text = if field.can_be_null {
                    format!("{}?", field.name)
                } else {
                    field.name.clone()
                };
                let label_resp = ui.add(
                    egui::Label::new(RichText::new(text).strong().color(if is_selected {
                        t.ink_strong
                    } else {
                        t.ink
                    }))
                    .truncate()
                    .sense(Sense::click()),
                );
                if label_resp.clicked() {
                    state.selected_field_idx = Some(idx);
                }
            });

            body.slot(ui, 1, |ui| {
                let type_color = field_type_color(field.base_type());
                let (pill_rect, pill_resp) =
                    ui.allocate_exact_size(vec2(50.0, 20.0), Sense::click());
                if ui.is_rect_visible(pill_rect) {
                    let pill_fill = theme::tint(type_color, if is_selected { 0.85 } else { 0.62 });
                    let p = ui.painter();
                    p.rect_filled(pill_rect, CornerRadius::ZERO, pill_fill);
                    p.rect_stroke(
                        pill_rect,
                        CornerRadius::ZERO,
                        egui::Stroke::new(1.0, type_color),
                        egui::StrokeKind::Inside,
                    );
                    let mut child =
                        ui.new_child(egui::UiBuilder::new().max_rect(pill_rect).layout(
                            egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                        ));
                    child.add(
                        egui::Label::new(
                            RichText::new(&badge)
                                .size(10.5)
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .selectable(false),
                    );
                }
                let pill_resp = pill_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                if pill_resp.clicked() {
                    state.selected_field_idx = Some(idx);
                }
            });
        },
    );

    if let Some(sel) = events.selected {
        state.selected_field_idx = Some(sel);
    }
    if let Some(del_idx) = events.delete_requested {
        if let Some(field) = def.fields.get(del_idx) {
            *delete_name = Some(field.name.clone());
        }
    }
    if let Some((from, to)) = events.moved {
        *reorder_pair = Some((from, to));
    }
    if let Some((idx, dir)) = events.move_requested {
        let target = match dir {
            MoveDirection::Up => idx.saturating_sub(1),
            MoveDirection::Down => (idx + 1).min(def.fields.len().saturating_sub(1)),
        };
        if target != idx {
            *reorder_pair = Some((idx, target));
        }
    }
    if let Some((idx, pos)) = events.context_menu_requested {
        state.selected_field_idx = Some(idx);
        state.field_context_menu = Some((def.id, idx, pos));
        state.field_context_convert = false;
        clear_type_grid_selector_state(ui.ctx(), Id::new(("entity_field_ctx_menu", def.id, idx)));
    }

    ui.ctx().data_mut(|d| d.insert_temp(drag_id, drag_state));
}

fn render_field_context_menu(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    state: &mut EntityViewState,
    def: &EntityDef,
) {
    let Some((menu_def_id, field_idx, pos)) = state.field_context_menu else {
        return;
    };
    if menu_def_id != def.id {
        return;
    }
    let Some(field) = def.fields.get(field_idx).cloned() else {
        state.field_context_menu = None;
        state.field_context_convert = false;
        return;
    };

    let popup_id = Id::new(("entity_field_ctx_menu", def.id, field_idx));
    let theme = ContextMenuTheme::default();
    let mut closed = false;
    let mut pending_action: Option<&'static str> = None;
    let mut pending_convert_base: Option<FieldType> = None;

    let area_resp = egui::Area::new(popup_id)
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ui.ctx(), |ui| {
            theme.frame(t).show(ui, |ui| {
                if state.field_context_convert {
                    ui.label(
                        RichText::new("CONVERT FIELD TYPE")
                            .size(11.0)
                            .strong()
                            .color(t.accent_ink),
                    );
                    ui.add_space(4.0);
                    let cur_enum = match field.base_type() {
                        FieldType::Enum(id) => Some(*id),
                        _ => None,
                    };
                    let (picked, should_close) =
                        render_type_grid_selector(ui, app, t, popup_id, cur_enum, false);
                    if let Some(new_base) = picked {
                        pending_convert_base = Some(new_base);
                        closed = true;
                    } else if should_close {
                        closed = true;
                    }
                    ui.add_space(4.0);
                    if ui.button("<- Back").clicked() {
                        state.field_context_convert = false;
                        clear_type_grid_selector_state(ui.ctx(), popup_id);
                    }
                } else {
                    let array_label = if field.is_array() {
                        "Convert to Single value"
                    } else {
                        "Convert to Array"
                    };
                    let items = [
                        MenuItem::action("toggle_array", array_label, Icon::Layer),
                        MenuItem::action("convert_type", "Convert type...", Icon::Settings),
                        MenuItem::separator(),
                        MenuItem::action("duplicate", "Duplicate", Icon::Duplicate),
                        MenuItem::destructive("delete", "Delete", Icon::Delete),
                    ];
                    let menu_w = theme.compute_menu_width(ui.ctx(), &items);
                    if let Some(action) = show_context_menu_contents(ui, &theme, t, menu_w, &items)
                    {
                        match action {
                            "convert_type" => {
                                state.field_context_convert = true;
                                clear_type_grid_selector_state(ui.ctx(), popup_id);
                            }
                            "toggle_array" => {
                                pending_action = Some("toggle_array");
                                closed = true;
                            }
                            "duplicate" => {
                                pending_action = Some("duplicate");
                                closed = true;
                            }
                            "delete" => {
                                pending_action = Some("delete");
                                closed = true;
                            }
                            _ => {}
                        }
                    }
                }
            });
        });

    if let Some(pointer_pos) = ui.input(|i| i.pointer.interact_pos()) {
        if ui.input(|i| i.pointer.any_pressed()) && !area_resp.response.rect.contains(pointer_pos) {
            closed = true;
        }
    }

    if let Some(new_base) = pending_convert_base {
        let mut updated = field.clone();
        let clean_base = match new_base {
            FieldType::Array(inner) => *inner,
            other => other,
        };
        updated.field_type = if field.is_array() {
            FieldType::Array(Box::new(clean_base))
        } else {
            clean_base
        };
        app.execute_command(Box::new(UpdateEntityFieldCommand::new(
            def.id,
            field.name.clone(),
            updated,
        )));
    } else if let Some(action) = pending_action {
        match action {
            "toggle_array" => {
                let mut updated = field.clone();
                let base = field.base_type().clone();
                updated.field_type = if field.is_array() {
                    base
                } else {
                    FieldType::Array(Box::new(base))
                };
                app.execute_command(Box::new(UpdateEntityFieldCommand::new(
                    def.id,
                    field.name.clone(),
                    updated,
                )));
            }
            "duplicate" => {
                let mut suffix_idx = 2usize;
                let mut candidate = format!("{}_copy", field.name);
                while def.field_def(&candidate).is_some() {
                    candidate = format!("{}_copy_{suffix_idx}", field.name);
                    suffix_idx += 1;
                }
                let mut dup = field.clone();
                dup.name = candidate;
                app.execute_command(Box::new(AddEntityFieldCommand::new(def.id, dup)));
                state.selected_field_idx = Some(def.fields.len());
            }
            "delete" => {
                app.execute_command(Box::new(RemoveEntityFieldCommand::new(
                    def.id,
                    field.name.clone(),
                )));
                state.selected_field_idx = None;
            }
            _ => {}
        }
    }

    if closed {
        state.field_context_menu = None;
        state.field_context_convert = false;
        clear_type_grid_selector_state(ui.ctx(), popup_id);
    }
}
