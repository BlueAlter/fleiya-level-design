//! Modal editor for `Definitions::level_fields` (LDtk `LEVEL CUSTOM FIELDS`).
//!
//! Uses the same 80% shell-matched dialog window as `AUTO-LAYER RULES ASSISTANT`
//! with a left `LEVEL FIELDS` list (`+ SINGLE VALUE` / `+ ARRAY` + reorder/delete)
//! and a wide right `FIELD EDITOR` sharing Entity's `render_field_config_form`.

use egui::{
    vec2, Align, Color32, CornerRadius, Frame, Id, Key, Layout, Margin, Order, RichText,
    ScrollArea, Sense, Stroke, StrokeKind, Ui,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::{self, Tokens};
use mv_core::fields::{FieldDef, FieldType};
use mv_core::id::FieldDefId;
use mv_feature_world::{
    AddLevelFieldDefCommand, RemoveLevelFieldDefCommand, ReorderLevelFieldDefCommand,
    UpdateLevelFieldDefCommand,
};

use crate::features::editor::shell_app::ShellApp;
use crate::features::entities::field_config_card::render_field_config_form;
use crate::features::entities::field_type_grid::{
    field_type_color, render_add_field_buttons_for_enums,
};
use crate::features::entities::fields_editor::compact_type_badge;
use crate::shared::ui::drag_list::DragListState;
use crate::shared::ui::reorder_list::{reorder_list, ListItem};
use crate::shared::ui::reorder_row::{
    GhostPreview, MoveDirection, Slot as BodySlot, Trailing, ROW_LAYOUT_CARD,
};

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
    let screen_rect = ctx.content_rect();

    // Full-screen dimmed backdrop
    egui::Area::new(Id::new("level_fields_modal_backdrop"))
        .order(Order::Middle)
        .fixed_pos(screen_rect.min)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(screen_rect.size(), Sense::click());
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, Color32::from_black_alpha(150));
        });

    let win_w = (screen_rect.width() * 0.80).max(620.0).round();
    let win_h = (screen_rect.height() * 0.80).max(460.0).round();
    let content_w = (win_w - 2.0).max(200.0);
    let content_h = (win_h - mv_canvas::theme::TOP_BAR_H - 3.0).max(200.0);
    let mut close_req = false;

    egui::Area::new(Id::new("level_custom_fields_modal"))
        .order(Order::Foreground)
        .fade_in(false)
        .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .show(ctx, |ui| {
            Frame::new()
                .fill(t.panel)
                .stroke(t.hairline())
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::ZERO)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    ui.set_width(win_w);
                    // Shell-matched top bar header
                    Frame::new()
                        .fill(t.panel)
                        .inner_margin(Margin::symmetric(10, 0))
                        .show(ui, |ui| {
                            ui.set_height(mv_canvas::theme::TOP_BAR_H);
                            ui.horizontal_centered(|ui| {
                                let (mark, _) =
                                    ui.allocate_exact_size(vec2(7.0, 7.0), Sense::hover());
                                ui.painter().rect_filled(mark, CornerRadius::ZERO, t.accent);
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new("LEVEL CUSTOM FIELDS")
                                        .size(11.5)
                                        .strong()
                                        .color(t.ink_strong),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    let close_btn = ui
                                        .add_sized(
                                            [
                                                mv_canvas::theme::TOP_BAR_H,
                                                mv_canvas::theme::TOP_BAR_H,
                                            ],
                                            egui::Button::new(Icon::Close.rich(ctx, 13.0, t.ink))
                                                .fill(Color32::TRANSPARENT)
                                                .stroke(Stroke::NONE)
                                                .corner_radius(CornerRadius::ZERO),
                                        )
                                        .on_hover_text("Close");
                                    if close_btn.clicked() {
                                        close_req = true;
                                    }
                                });
                            });
                        });

                    let (sep_rect, _) =
                        ui.allocate_exact_size(vec2(content_w, 1.0), Sense::hover());
                    ui.painter().hline(
                        sep_rect.x_range(),
                        sep_rect.center().y,
                        Stroke::new(1.0, t.line),
                    );

                    Frame::new()
                        .fill(t.bg)
                        .inner_margin(Margin::ZERO)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                            crate::shared::ui::split_panel::lock_fixed_bounds(
                                ui,
                                vec2(content_w, content_h),
                                |ui| {
                                    render_modal_body(app, ui, &t, content_w, content_h);
                                },
                            );
                        });
                });
        });

    if close_req || ctx.input(|i| i.key_pressed(Key::Escape)) {
        app.level_fields_modal.open = false;
        app.level_fields_modal.show_type_picker = false;
    }
}

fn render_modal_body(app: &mut ShellApp, ui: &mut Ui, t: &Tokens, total_w: f32, total_h: f32) {
    let count = app.project.defs.level_fields.len();
    if count == 0 {
        app.level_fields_modal.selected_idx = None;
    } else if app
        .level_fields_modal
        .selected_idx
        .is_none_or(|idx| idx >= count)
    {
        app.level_fields_modal.selected_idx = Some(0);
    }

    let left_w = 276.0f32.min((total_w * 0.34).max(220.0));
    let right_w = (total_w - left_w - 1.0).max(240.0);

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);

        // Left panel: LEVEL FIELDS list + + SINGLE VALUE / + ARRAY
        crate::shared::ui::split_panel::lock_fixed_bounds(ui, vec2(left_w, total_h), |ui| {
            Frame::new()
                .fill(t.panel)
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::ZERO)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    render_left_fields_panel(app, ui, t, left_w, total_h);
                });
        });

        let (div_rect, _) = ui.allocate_exact_size(vec2(1.0, total_h), Sense::hover());
        ui.painter().vline(
            div_rect.center().x,
            div_rect.y_range(),
            Stroke::new(1.0, t.line),
        );

        // Right panel: Large FIELD EDITOR
        crate::shared::ui::split_panel::lock_fixed_bounds(ui, vec2(right_w, total_h), |ui| {
            Frame::new()
                .fill(t.panel)
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(Margin::ZERO)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    render_right_field_editor(app, ui, t, right_w, total_h);
                });
        });
    });
}

const PANEL_HEADER_H: f32 = 32.0;

fn render_panel_header(ui: &mut Ui, t: &Tokens, width: f32, title: &str, count: Option<usize>) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, PANEL_HEADER_H), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::ZERO, t.panel);
    ui.painter()
        .hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, t.line));
    let inner = rect.shrink2(vec2(12.0, 0.0));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.spacing_mut().item_spacing.x = 6.0;
    child.label(RichText::new(title).size(11.5).strong().color(t.ink_strong));
    if let Some(n) = count {
        child.label(RichText::new(format!("({n})")).size(10.5).color(t.muted));
    }
}

fn render_left_fields_panel(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    panel_w: f32,
    panel_h: f32,
) {
    let fields = app.project.defs.level_fields.clone();
    let mut add_type: Option<FieldType> = None;
    let mut delete_idx: Option<usize> = None;
    let mut reorder_pair: Option<(usize, usize)> = None;

    let add_bar_h = 48.0;
    let list_h = (panel_h - PANEL_HEADER_H - add_bar_h).max(80.0);

    render_panel_header(ui, t, panel_w, "LEVEL FIELDS", Some(fields.len()));

    // Scrollable field list
    Frame::new()
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            let inner_w = (panel_w - 20.0).max(80.0);
            let inner_h = (list_h - 16.0).max(60.0);
            ui.set_min_size(vec2(inner_w, inner_h));
            ui.set_max_size(vec2(inner_w, inner_h));

            if fields.is_empty() {
                ui.add_space(12.0);
                ui.label(
                    RichText::new("No level fields yet.\nUse + SINGLE VALUE or + ARRAY below.")
                        .size(11.5)
                        .color(t.muted),
                );
            } else {
                ScrollArea::vertical()
                    .id_salt("level_fields_list_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let scroll_w = (ui.available_width() - 4.0).max(100.0);
                        ui.set_width(scroll_w);
                        ui.set_max_width(scroll_w);

                        let drag_id = Id::new("level_fields_drag");
                        let mut drag_state = ui
                            .ctx()
                            .data_mut(|d| d.get_temp::<DragListState>(drag_id).unwrap_or_default());

                        let items: Vec<ListItem> = fields
                            .iter()
                            .enumerate()
                            .map(|(idx, field)| {
                                let is_selected = app.level_fields_modal.selected_idx == Some(idx);
                                ListItem::new(
                                    format!("lvl_field_{}_{}", field.id.0, field.name),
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
                                let Some(field) = fields.get(idx) else {
                                    return;
                                };
                                let is_selected = app.level_fields_modal.selected_idx == Some(idx);
                                let badge = compact_type_badge(field);

                                body.slot(ui, 0, |ui| {
                                    let text = if field.can_be_null {
                                        format!("{}?", field.name)
                                    } else {
                                        field.name.clone()
                                    };
                                    let label_resp =
                                        ui.add(
                                            egui::Label::new(RichText::new(text).strong().color(
                                                if is_selected { t.ink_strong } else { t.ink },
                                            ))
                                            .truncate()
                                            .sense(Sense::click()),
                                        );
                                    if label_resp.clicked() {
                                        app.level_fields_modal.selected_idx = Some(idx);
                                    }
                                });

                                body.slot(ui, 1, |ui| {
                                    let type_color = field_type_color(field.base_type());
                                    let (pill_rect, pill_resp) =
                                        ui.allocate_exact_size(vec2(50.0, 20.0), Sense::click());
                                    if ui.is_rect_visible(pill_rect) {
                                        let pill_fill = theme::tint(
                                            type_color,
                                            if is_selected { 0.85 } else { 0.62 },
                                        );
                                        let p = ui.painter();
                                        p.rect_filled(pill_rect, CornerRadius::ZERO, pill_fill);
                                        p.rect_stroke(
                                            pill_rect,
                                            CornerRadius::ZERO,
                                            Stroke::new(1.0, type_color),
                                            StrokeKind::Inside,
                                        );
                                        let mut child = ui.new_child(
                                            egui::UiBuilder::new().max_rect(pill_rect).layout(
                                                Layout::centered_and_justified(
                                                    egui::Direction::LeftToRight,
                                                ),
                                            ),
                                        );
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
                                    let pill_resp =
                                        pill_resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                                    if pill_resp.clicked() {
                                        app.level_fields_modal.selected_idx = Some(idx);
                                    }
                                });
                            },
                        );

                        if let Some(sel) = events.selected {
                            app.level_fields_modal.selected_idx = Some(sel);
                        }
                        if let Some(del) = events.delete_requested {
                            delete_idx = Some(del);
                        }
                        if let Some((from, to)) = events.moved {
                            reorder_pair = Some((from, to));
                        }
                        if let Some((idx, dir)) = events.move_requested {
                            let target = match dir {
                                MoveDirection::Up => idx.saturating_sub(1),
                                MoveDirection::Down => {
                                    (idx + 1).min(fields.len().saturating_sub(1))
                                }
                            };
                            if target != idx {
                                reorder_pair = Some((idx, target));
                            }
                        }

                        ui.ctx().data_mut(|d| d.insert_temp(drag_id, drag_state));
                    });
            }
        });

    // Add field buttons at bottom of left panel
    Frame::new()
        .fill(t.panel)
        .inner_margin(Margin::symmetric(10, 8))
        .show(ui, |ui| {
            let footer_w = (panel_w - 20.0).max(140.0);
            ui.set_width(footer_w);
            if let Some(ft) = render_add_field_buttons_for_enums(
                ui,
                &app.project.defs.enums,
                t,
                footer_w,
                ("level_fields_add", 0u64),
                true,
                false,
            ) {
                add_type = Some(ft);
            }
        });

    if let Some(ty) = add_type {
        let next_id = fields.iter().map(|f| f.id.0).max().unwrap_or(0) + 1;
        let mut idx = fields.len() + 1;
        let mut candidate = format!("field_{idx}");
        while fields.iter().any(|f| f.name == candidate) {
            idx += 1;
            candidate = format!("field_{idx}");
        }
        let mut fdef = FieldDef::new(candidate, ty);
        fdef.id = FieldDefId(next_id);
        app.execute_command(Box::new(AddLevelFieldDefCommand::new(fdef)));
        app.level_fields_modal.selected_idx = Some(fields.len());
    }

    if let Some(idx) = delete_idx {
        app.execute_command(Box::new(RemoveLevelFieldDefCommand::new(idx)));
        app.level_fields_modal.selected_idx = None;
    }

    if let Some((from, to)) = reorder_pair {
        app.execute_command(Box::new(ReorderLevelFieldDefCommand::new(from, to)));
        app.level_fields_modal.selected_idx = Some(to);
    }
}

fn render_right_field_editor(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    panel_w: f32,
    panel_h: f32,
) {
    let fields = app.project.defs.level_fields.clone();
    let sel_idx = app.level_fields_modal.selected_idx;
    let header_title = if let Some(field) = sel_idx.and_then(|i| fields.get(i)) {
        format!("FIELD EDITOR — {}", field.name)
    } else {
        format!("FIELD EDITOR ({} DEFINED)", fields.len())
    };

    render_panel_header(ui, t, panel_w, &header_title, None);

    // Scrollable Field Editor body
    Frame::new()
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            let inner_w = (panel_w - 24.0).max(140.0);
            let inner_h = (panel_h - PANEL_HEADER_H - 20.0).max(100.0);
            ui.set_min_size(vec2(inner_w, inner_h));
            ui.set_max_size(vec2(inner_w, inner_h));

            ScrollArea::vertical()
                .id_salt("level_field_detail_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let content_w = (inner_w - 8.0).max(130.0);
                    ui.set_width(content_w);
                    ui.set_max_width(content_w);

                    if let Some(idx) = sel_idx {
                        if let Some(orig) = fields.get(idx).cloned() {
                            let updated = ui
                                .push_id(("level_field_cfg", idx), |ui| {
                                    render_field_config_form(
                                        app,
                                        ui,
                                        t,
                                        0x4C56_4C46,
                                        &fields,
                                        idx,
                                        &orig,
                                        None,
                                        true,
                                        None,
                                    )
                                })
                                .inner;

                            if let Some(draft) = updated {
                                let stroke = 0x4C56_4C46u64.wrapping_add(idx as u64);
                                app.execute_command(Box::new(
                                    UpdateLevelFieldDefCommand::with_stroke(idx, draft, stroke),
                                ));
                            }
                            return;
                        }
                    }

                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("Select or add a level custom field in the left panel.")
                            .size(12.0)
                            .color(t.muted),
                    );
                });
        });
}
