//! Project panel displaying the Worlds asset list.
//!
//! Renders worlds as direct asset items without collapsible trees, matching an asset-tree system.
//! Double-clicking any world directly opens that world tab, which displays all of its levels.

use std::sync::{Arc, OnceLock};

use egui::text::{LayoutJob, TextWrapping};
use egui::{
    vec2, CornerRadius, FontId, Image, ImageSource, Rect, Response, RichText, ScrollArea, Sense,
    TextEdit, TextFormat, Ui,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::{button, hline, ButtonKind};
use mv_core::command::{Command, DocKind};
use mv_core::commands::{AddLevelCommand, AddWorldCommand, RemoveWorldCommand, RenameWorldCommand};
use mv_core::id::{LevelId, WorldId};
use mv_core::level::Level;
use mv_core::project::Project;
use mv_core::world::World;
use mv_ui_api::{EditorCtx, EditorEvent, PanelId, PanelView};

use crate::shared::ui::context_menu::{show_context_menu, MenuAnchor, MenuItem};

const WORLD_ROW_ICON_SIZE: f32 = 14.0;
const WORLD_ROW_PADDING_X: f32 = 8.0;
const WORLD_ROW_ICON_GAP: f32 = 8.0;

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
        .fit_to_exact_size(vec2(WORLD_ROW_ICON_SIZE, WORLD_ROW_ICON_SIZE))
        .tint(tint)
}

/// Renders one world row with the embedded World SVG icon, name and muted level count.
fn world_tree_row(ui: &mut Ui, name: &str, level_count: usize, selected: bool) -> Response {
    let t = Tokens::get(ui.ctx());
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, theme::ROW_H), Sense::click());
    let hovered = resp.hovered();
    let (fill, ink) = if selected {
        (t.invert_bg, t.invert_fg)
    } else if hovered {
        (t.sunken, t.ink_strong)
    } else {
        (egui::Color32::TRANSPARENT, t.ink)
    };
    if fill != egui::Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::ZERO, fill);
    }

    let icon_rect = Rect::from_center_size(
        egui::pos2(
            rect.left() + WORLD_ROW_PADDING_X + WORLD_ROW_ICON_SIZE * 0.5,
            rect.center().y,
        ),
        vec2(WORLD_ROW_ICON_SIZE, WORLD_ROW_ICON_SIZE),
    );
    let icon_color = if selected { t.invert_fg } else { t.accent_ink };
    Image::new(world_icon_source())
        .tint(icon_color)
        .paint_at(ui, icon_rect);

    let text_x = icon_rect.max.x + WORLD_ROW_ICON_GAP;
    let text_w = (rect.right() - WORLD_ROW_PADDING_X - text_x).max(0.0);
    let mut job = LayoutJob::default();
    job.wrap = TextWrapping::truncate_at_width(text_w);
    job.append(
        name,
        0.0,
        TextFormat {
            font_id: FontId::new(12.0, theme::medium_for(ui.ctx())),
            color: ink,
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
            color: if selected {
                t.invert_fg.gamma_multiply(0.78)
            } else {
                t.muted
            },
            ..Default::default()
        },
    );
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        egui::pos2(text_x, rect.center().y - galley.size().y / 2.0),
        galley,
        ink,
    );

    let label = format!("{name} ({level_count} levels)");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &label));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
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

        ScrollArea::vertical().show(ui, |ui| {
            if project.worlds.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space(20.0);
                    ui.label(RichText::new("No worlds in project.").color(t.muted));
                    if button(ui, "+ ADD FIRST WORLD", ButtonKind::Primary, true).clicked() {
                        let cmd =
                            AddWorldCommand::new(World::new(WorldId(1), "World_1".to_string()));
                        actions.exec(cmd);
                    }
                });
            } else {
                for world in &project.worlds {
                    self.render_world_asset(ui, &mut actions, world, project);
                }
            }
        });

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
    fn render_world_asset(
        &mut self,
        ui: &mut Ui,
        actions: &mut ActionQueue,
        world: &World,
        project: &Project,
    ) {
        let world_id = world.id;
        let is_selected = self.selected_doc == Some(DocKind::World(world_id));

        // If currently in inline rename mode for this world
        if let Some((renaming_id, ref mut name_buf)) = self.renaming_world {
            if renaming_id == world_id {
                let mut finish_rename = false;
                ui.horizontal(|ui| {
                    let accent_ink = Tokens::get(ui.ctx()).accent_ink;
                    ui.add(world_icon_image(accent_ink));
                    let resp = ui.add(TextEdit::singleline(name_buf).desired_width(120.0));
                    if resp.lost_focus() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        finish_rename = true;
                    }
                    if ui.small_button("✔").clicked() {
                        finish_rename = true;
                    }
                });

                if finish_rename {
                    let trimmed = name_buf.trim();
                    if !trimmed.is_empty() && trimmed != world.name {
                        actions.exec(RenameWorldCommand::new(world_id, trimmed.to_string()));
                        actions.status(format!("Renamed world to {trimmed}"));
                    }
                    self.renaming_world = None;
                }
                return;
            }
        }

        let level_count = world.levels.len();
        let row_resp = world_tree_row(ui, &world.name, level_count, is_selected);

        // Double-click directly opens the world tab (which displays all levels)
        if row_resp.double_clicked() {
            self.selected_doc = Some(DocKind::World(world_id));
            actions.emit(EditorEvent::OpenDocument(DocKind::World(world_id)));
            actions.status(format!("Opened world {}", world.name));
        } else if row_resp.clicked() {
            self.selected_doc = Some(DocKind::World(world_id));
        }

        // Context menu on world item
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        enum WorldMenuAction {
            OpenWorldTab,
            AddLevel,
            RenameWorld,
            DeleteWorld,
        }

        let menu_items = [
            MenuItem::action(WorldMenuAction::OpenWorldTab, "Open World Tab", Icon::World),
            MenuItem::action(WorldMenuAction::AddLevel, "Add Level", Icon::Add),
            MenuItem::action(WorldMenuAction::RenameWorld, "Rename World", Icon::Pencil),
            MenuItem::separator(),
            MenuItem::destructive(WorldMenuAction::DeleteWorld, "Delete World", Icon::Delete),
        ];

        if let Some(act) = show_context_menu(ui, MenuAnchor::context_menu(&row_resp), &menu_items) {
            match act {
                WorldMenuAction::OpenWorldTab => {
                    self.selected_doc = Some(DocKind::World(world_id));
                    actions.emit(EditorEvent::OpenDocument(DocKind::World(world_id)));
                }
                WorldMenuAction::AddLevel => {
                    let next_id = project
                        .worlds
                        .iter()
                        .flat_map(|w| &w.levels)
                        .map(|l| l.id.0)
                        .max()
                        .unwrap_or(0)
                        + 1;
                    let level_name = format!("Level_{next_id}");
                    let level = Level::new(LevelId(next_id), level_name, glam::UVec2::new(32, 32));
                    actions.exec(AddLevelCommand::new(world_id, level));
                }
                WorldMenuAction::RenameWorld => {
                    self.renaming_world = Some((world_id, world.name.clone()));
                }
                WorldMenuAction::DeleteWorld => {
                    actions.exec(RemoveWorldCommand::new(world_id));
                }
            }
        }
    }
}
