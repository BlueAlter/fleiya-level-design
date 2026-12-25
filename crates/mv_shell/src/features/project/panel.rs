//! Project panel displaying the Worlds asset list.
//!
//! Renders worlds as direct asset items using the shared reorderable list component.
//! Double-clicking any world directly opens that world tab, which displays all of its levels.

use std::sync::{Arc, OnceLock};

use egui::text::{LayoutJob, TextWrapping};
use egui::{
    vec2, FontId, Id, Image, ImageSource, Pos2, Rect, RichText, ScrollArea, TextEdit, TextFormat,
    Ui,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::{button, hline, ButtonKind};
use mv_core::command::{Command, DocKind};
use mv_core::commands::{
    AddLevelCommand, AddWorldCommand, RemoveWorldCommand, RenameWorldCommand, ReorderWorldsCommand,
};
use mv_core::id::{LevelId, WorldId};
use mv_core::level::Level;
use mv_core::project::Project;
use mv_core::world::World;
use mv_ui_api::{EditorCtx, EditorEvent, PanelId, PanelView};

use crate::shared::ui::context_menu::{show_context_menu_contents, ContextMenuTheme, MenuItem};
use crate::shared::ui::drag_list::DragListState;
use crate::shared::ui::icon_button::{icon_button, IconButtonStyle};
use crate::shared::ui::reorder_list::{reorder_list, ListItem};
use crate::shared::ui::reorder_row::{GhostPreview, Slot as RowSlot, Trailing, ROW_LAYOUT_CARD};

const WORLD_ICON_SIZE: f32 = 14.0;
/// Inner height of a `ROW_LAYOUT_CARD` row, shared by every row control.
const WORLD_ROW_CONTROL_H: f32 = ROW_LAYOUT_CARD.height - 2.0 * ROW_LAYOUT_CARD.padding_y;
const WORLD_ROW_ICON_BOX: f32 = WORLD_ROW_CONTROL_H;
const WORLD_ROW_ICON_SIZE: f32 = 16.0;

fn world_icon_source() -> ImageSource<'static> {
    static WORLD: OnceLock<Arc<[u8]>> = OnceLock::new();
    crate::shared::ui::svg_icon::normalized_svg_source(
        "bytes://project_panel/world.svg",
        include_str!("../../../../../assets/Icons/World.svg"),
        &WORLD,
    )
}

fn world_icon_image(tint: egui::Color32) -> Image<'static> {
    Image::new(world_icon_source())
        .fit_to_exact_size(vec2(WORLD_ICON_SIZE, WORLD_ICON_SIZE))
        .tint(tint)
}

fn world_row_text_job(
    ui: &Ui,
    name: &str,
    level_count: usize,
    selected: bool,
    max_width: f32,
) -> LayoutJob {
    let t = Tokens::get(ui.ctx());
    let mut job = LayoutJob {
        wrap: TextWrapping::truncate_at_width(max_width.max(0.0)),
        ..Default::default()
    };
    job.append(
        name,
        0.0,
        TextFormat {
            font_id: FontId::new(12.0, theme::medium_for(ui.ctx())),
            color: if selected { t.ink_strong } else { t.ink },
            ..Default::default()
        },
    );
    let count_suffix = if level_count == 1 {
        "  (1 level)".to_string()
    } else {
        format!("  ({level_count} levels)")
    };
    job.append(
        &count_suffix,
        0.0,
        TextFormat {
            font_id: FontId::new(11.0, theme::mono_for(ui.ctx())),
            color: t.muted,
            ..Default::default()
        },
    );
    job
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum WorldMenuAction {
    OpenWorldTab,
    AddLevel,
    RenameWorld,
    DeleteWorld,
}

fn world_menu_items() -> [MenuItem<WorldMenuAction>; 5] {
    [
        MenuItem::action(WorldMenuAction::OpenWorldTab, "Open World Tab", Icon::World),
        MenuItem::action(WorldMenuAction::AddLevel, "Add Level", Icon::Add),
        MenuItem::action(WorldMenuAction::RenameWorld, "Rename World", Icon::Pencil),
        MenuItem::separator(),
        MenuItem::destructive(WorldMenuAction::DeleteWorld, "Delete World", Icon::Delete),
    ]
}

/// Internal action queue to defer event and command emissions during UI rendering,
/// avoiding borrow conflicts with `cx.project()`.
#[derive(Default)]
struct ActionQueue {
    commands: Vec<Box<dyn Command>>,
    events: Vec<EditorEvent>,
    status: Option<String>,
}

impl ActionQueue {
    fn exec(&mut self, cmd: impl Command + 'static) {
        self.commands.push(Box::new(cmd));
    }

    fn emit(&mut self, event: EditorEvent) {
        self.events.push(event);
    }

    fn status(&mut self, msg: impl Into<String>) {
        self.status = Some(msg.into());
    }
}

/// Project panel displaying worlds as an asset list.
#[derive(Default)]
pub struct ProjectPanel {
    selected_doc: Option<DocKind>,
    renaming_world: Option<(WorldId, String)>,
    context_menu: Option<(WorldId, Pos2)>,
    drag_state: DragListState,
}

impl ProjectPanel {
    /// Creates a new project panel.
    pub fn new() -> Self {
        Self::default()
    }
}

impl PanelView for ProjectPanel {
    fn id(&self) -> PanelId {
        PanelId::new("project")
    }

    fn title(&self) -> &str {
        "Project"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut EditorCtx) {
        egui_extras::install_image_loaders(ui.ctx());
        let mut actions = ActionQueue::default();
        let t = Tokens::get(ui.ctx());
        let project = cx.project();
        let previous_context_menu = self.context_menu;

        // Header: project worlds count and quick "add world" action.
        ui.horizontal(|ui| {
            ui.add(world_icon_image(t.accent_ink));
            ui.label(
                RichText::new("WORLDS")
                    .font(FontId::new(theme::HUD_SIZE, theme::mono_bold_for(ui.ctx())))
                    .color(t.ink_strong),
            );
            ui.label(
                RichText::new(format!("{}", project.worlds.len()))
                    .font(FontId::new(theme::HUD_SIZE, theme::mono_for(ui.ctx())))
                    .color(t.muted),
            );

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if button(ui, "+ WORLD", ButtonKind::Ghost, true).clicked() {
                    let next_id = project.worlds.iter().map(|w| w.id.0).max().unwrap_or(0) + 1;
                    let new_world_name = format!("World_{next_id}");
                    let cmd = AddWorldCommand::new(World::new(WorldId(next_id), new_world_name));
                    actions.exec(cmd);
                    actions.status(format!("Added World_{next_id}"));
                }
            });
        });

        hline(ui);

        ScrollArea::vertical()
            .id_salt("project_worlds_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if project.worlds.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(20.0);
                        ui.label(RichText::new("No worlds in project.").color(t.muted));
                        if ui.button("+ Add First World").clicked() {
                            let cmd =
                                AddWorldCommand::new(World::new(WorldId(1), "World_1".to_string()));
                            actions.exec(cmd);
                        }
                    });
                } else {
                    self.render_world_list(ui, &mut actions, project, &t);
                }
            });

        let menu_preexisting =
            self.context_menu.is_some() && self.context_menu == previous_context_menu;
        self.render_context_menu(ui, &mut actions, project, &t, menu_preexisting);

        // Apply deferred actions to EditorCtx
        for event in actions.events {
            cx.emit(event);
        }
        for cmd in actions.commands {
            cx.exec_boxed(cmd);
        }
        if let Some(msg) = actions.status {
            cx.status(msg);
        }
    }
}

impl ProjectPanel {
    fn render_world_list(
        &mut self,
        ui: &mut Ui,
        actions: &mut ActionQueue,
        project: &Project,
        t: &Tokens,
    ) {
        let list_items: Vec<ListItem> = project
            .worlds
            .iter()
            .map(|world| {
                let is_selected = self.selected_doc == Some(DocKind::World(world.id));
                let is_renaming = self
                    .renaming_world
                    .as_ref()
                    .is_some_and(|(id, _)| *id == world.id);
                ListItem::new(
                    ("project_world_item", world.id.0),
                    GhostPreview {
                        label: world.name.clone(),
                        color: None,
                        icon: Some(Icon::World),
                    },
                )
                .with_slots([RowSlot::Fixed(WORLD_ROW_ICON_BOX), RowSlot::Flex])
                .selected(is_selected)
                .clickable(!is_renaming)
                .use_context_menu(!is_renaming)
                .trailing(Trailing::Kebab)
            })
            .collect();

        let mut rename_finished = false;
        let self_renaming = &mut self.renaming_world;
        let selected_doc = &mut self.selected_doc;
        let events = reorder_list(
            ui,
            &mut self.drag_state,
            &list_items,
            ROW_LAYOUT_CARD,
            |ui, idx, body| {
                let Some(world) = project.worlds.get(idx) else {
                    return;
                };
                let is_selected = *selected_doc == Some(DocKind::World(world.id));
                let is_renaming = self_renaming
                    .as_ref()
                    .is_some_and(|(id, _)| *id == world.id);

                body.slot(ui, 0, |ui| {
                    let (icon_box, _) = ui.allocate_exact_size(
                        vec2(WORLD_ROW_ICON_BOX, WORLD_ROW_ICON_BOX),
                        egui::Sense::hover(),
                    );
                    let icon_rect = Rect::from_center_size(
                        icon_box.center(),
                        vec2(WORLD_ROW_ICON_SIZE, WORLD_ROW_ICON_SIZE),
                    );
                    if ui.is_rect_visible(icon_rect) {
                        Image::new(world_icon_source())
                            .tint(t.accent_ink)
                            .paint_at(ui, icon_rect);
                    }
                });

                body.slot(ui, 1, |ui| {
                    let row_w = ui.available_width();
                    if is_renaming {
                        if let Some((_, name_buf)) = self_renaming.as_mut() {
                            ui.allocate_ui_with_layout(
                                vec2(row_w, WORLD_ROW_CONTROL_H),
                                egui::Layout::left_to_right(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    let edit_w = 120.0_f32
                                        .min((row_w - WORLD_ROW_CONTROL_H - 4.0).max(32.0));
                                    let resp = ui.add(
                                        TextEdit::singleline(name_buf)
                                            .desired_width(edit_w)
                                            .min_size(vec2(edit_w, WORLD_ROW_CONTROL_H))
                                            .vertical_align(egui::Align::Center)
                                            .margin(egui::Margin::symmetric(4, 2))
                                            .clip_text(true),
                                    );
                                    if resp.lost_focus()
                                        || ui.input(|i| i.key_pressed(egui::Key::Enter))
                                    {
                                        rename_finished = true;
                                    }
                                    let confirm = icon_button(
                                        ui,
                                        Icon::Check,
                                        WORLD_ROW_CONTROL_H,
                                        IconButtonStyle::ghost(),
                                    )
                                    .on_hover_text("Confirm rename");
                                    if confirm.clicked() {
                                        rename_finished = true;
                                    }
                                },
                            );
                        }
                    } else {
                        let max_width = row_w;
                        let job = world_row_text_job(
                            ui,
                            &world.name,
                            world.levels.len(),
                            is_selected,
                            max_width,
                        );
                        ui.allocate_ui_with_layout(
                            vec2(row_w, WORLD_ROW_CONTROL_H),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.add(egui::Label::new(job).selectable(false));
                            },
                        );
                    }
                });
            },
        );

        if rename_finished {
            if let Some((world_id, name_buf)) = self.renaming_world.take() {
                let trimmed = name_buf.trim();
                let current_name = project
                    .world(world_id)
                    .map(|world| world.name.as_str())
                    .unwrap_or("");
                if !trimmed.is_empty() && trimmed != current_name {
                    actions.exec(RenameWorldCommand::new(world_id, trimmed.to_string()));
                    actions.status(format!("Renamed world to {trimmed}"));
                }
            }
        }

        let double_clicked = ui.input(|i| {
            i.pointer
                .button_double_clicked(egui::PointerButton::Primary)
        });

        if let Some(idx) = events.selected {
            if let Some(world) = project.worlds.get(idx) {
                self.selected_doc = Some(DocKind::World(world.id));
                if double_clicked {
                    actions.emit(EditorEvent::OpenDocument(DocKind::World(world.id)));
                    actions.status(format!("Opened world {}", world.name));
                }
            }
        }

        if let Some((idx, pos)) = events.context_menu_requested {
            if let Some(world) = project.worlds.get(idx) {
                self.context_menu = Some((world.id, pos));
            }
        }

        if let Some((from, to)) = events.moved {
            if from < project.worlds.len() && to < project.worlds.len() && from != to {
                let mut order: Vec<WorldId> = project.worlds.iter().map(|world| world.id).collect();
                if from < order.len() {
                    let moved = order.remove(from);
                    let target = to.min(order.len());
                    order.insert(target, moved);
                    actions.exec(ReorderWorldsCommand::new(order));
                }
            }
        }
    }

    fn render_context_menu(
        &mut self,
        ui: &mut Ui,
        actions: &mut ActionQueue,
        project: &Project,
        t: &Tokens,
        menu_preexisting: bool,
    ) {
        let Some((world_id, pos)) = self.context_menu else {
            return;
        };

        let menu_items = world_menu_items();
        let theme = ContextMenuTheme::default();
        let menu_w = theme.compute_menu_width(ui.ctx(), &menu_items);
        let popup_id = Id::new(("project_world_context_menu", world_id.0));
        let mut closed = false;
        let mut selected_action: Option<WorldMenuAction> = None;

        let area_resp = egui::Area::new(popup_id)
            .order(egui::Order::Foreground)
            .fixed_pos(pos)
            .show(ui.ctx(), |ui| {
                theme.frame(t).show(ui, |ui| {
                    if let Some(action) =
                        show_context_menu_contents(ui, &theme, t, menu_w, &menu_items)
                    {
                        selected_action = Some(action);
                        closed = true;
                    }
                });
            });

        if menu_preexisting {
            if let Some(pointer_pos) = ui.input(|i| i.pointer.interact_pos()) {
                if ui.input(|i| i.pointer.any_pressed())
                    && !area_resp.response.rect.contains(pointer_pos)
                {
                    closed = true;
                }
            }
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            closed = true;
        }

        if closed {
            self.context_menu = None;
        }

        if let Some(action) = selected_action {
            match action {
                WorldMenuAction::OpenWorldTab => {
                    self.selected_doc = Some(DocKind::World(world_id));
                    actions.emit(EditorEvent::OpenDocument(DocKind::World(world_id)));
                }
                WorldMenuAction::AddLevel => {
                    let next_id = project
                        .worlds
                        .iter()
                        .flat_map(|world| &world.levels)
                        .map(|level| level.id.0)
                        .max()
                        .unwrap_or(0)
                        + 1;
                    let level_name = project
                        .world(world_id)
                        .map(|w| w.next_level_name())
                        .unwrap_or_else(|| "Level_1".to_string());
                    let level = Level::new(LevelId(next_id), level_name, glam::UVec2::new(32, 32));
                    actions.exec(AddLevelCommand::new(world_id, level));
                }
                WorldMenuAction::RenameWorld => {
                    if let Some(world) = project.world(world_id) {
                        self.renaming_world = Some((world_id, world.name.clone()));
                    }
                }
                WorldMenuAction::DeleteWorld => {
                    actions.exec(RemoveWorldCommand::new(world_id));
                }
            }
        }
    }
}
