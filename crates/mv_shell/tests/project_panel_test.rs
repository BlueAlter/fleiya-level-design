use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect};
use glam::UVec2;
use mv_core::command::DocKind;
use mv_core::commands::MoveLevelCommand;
use mv_core::id::{LevelId, WorldId};
use mv_core::level::Level;
use mv_core::project::Project;
use mv_core::world::World;
use mv_shell::features::project::ProjectPanel;
use mv_shell::ShellApp;
use mv_ui_api::{EditorCtx, EditorEvent, PanelView};

#[test]
fn test_project_panel_create_add_save_reload() {
    let mut shell = ShellApp::new(Project::new("AdventureGame"));

    // Add a world
    let world_id = WorldId(1);
    let mut world = World::new(world_id, "Overworld");

    // Add a level
    let level_id = LevelId(10);
    let mut level = Level::new(level_id, "Forest_1", UVec2::new(64, 48));
    level.world_depth = 1;
    world.levels.push(level);
    shell.project.worlds.push(world);

    // Open level tab (placeholder DocumentView)
    shell.open_document(DocKind::Level(level_id));
    assert!(shell.open_documents.contains_key(&DocKind::Level(level_id)));
    assert_eq!(shell.dock_state.iter_all_tabs().count(), 1);

    // Save project to disk
    let save_path =
        std::env::temp_dir().join(format!("lc_test_proj_{}.mvproj", std::process::id()));

    shell
        .save_project_to_path(&save_path)
        .expect("Project save must succeed");

    // Reload project in a new ShellApp
    let mut reloaded_shell = ShellApp::new(Project::new("Blank"));
    reloaded_shell
        .open_project_from_path(&save_path)
        .expect("Project load must succeed");

    // Verify tree structure is identical
    assert_eq!(reloaded_shell.project.name, shell.project.name);
    assert_eq!(
        reloaded_shell.project.worlds.len(),
        shell.project.worlds.len()
    );

    let reloaded_world = reloaded_shell
        .project
        .world(world_id)
        .expect("World must exist");
    assert_eq!(reloaded_world.name, "Overworld");
    assert_eq!(reloaded_world.levels.len(), 1);

    let reloaded_level = reloaded_world
        .levels
        .iter()
        .find(|l| l.id == level_id)
        .expect("Level must exist");
    assert_eq!(reloaded_level.name, "Forest_1");
    assert_eq!(reloaded_level.world_depth, 1);
    assert_eq!(reloaded_level.size_px, UVec2::new(64, 48));
}

#[test]
fn test_project_panel_double_click_focus_no_duplicate() {
    let mut shell = ShellApp::new(Project::new("TestProject"));
    let world_id = WorldId(1);
    let mut world = World::new(world_id, "Dungeon");

    let level_id = LevelId(5);
    let level = Level::new(level_id, "Room_A", UVec2::new(32, 32));
    world.levels.push(level);
    shell.project.worlds.push(world);

    // First open
    shell.open_document(DocKind::Level(level_id));
    assert_eq!(shell.open_documents.len(), 1);
    assert_eq!(shell.dock_state.iter_all_tabs().count(), 1);

    // Second open (e.g. double click in tree)
    shell.open_document(DocKind::Level(level_id));
    assert_eq!(
        shell.open_documents.len(),
        1,
        "Double click must not duplicate open document"
    );
    assert_eq!(
        shell.dock_state.iter_all_tabs().count(),
        1,
        "DockState must contain only one tab for the document"
    );

    // Open via event queue
    shell
        .events
        .push(EditorEvent::OpenDocument(DocKind::Level(level_id)));
    // Process commands and events
    let egui_ctx = Context::default();
    let mut output = egui_ctx.run_ui(Default::default(), |ui| {
        shell.ui(ui);
    });
    output.textures_delta.clear();

    assert_eq!(
        shell.open_documents.len(),
        1,
        "Document count must remain 1 after repeated OpenDocument events"
    );
    assert_eq!(shell.dock_state.iter_all_tabs().count(), 1);
}

#[test]
fn test_project_panel_drag_level_move_depth_and_undo() {
    let mut shell = ShellApp::new(Project::new("TestProject"));
    let world_id = WorldId(2);
    let mut world = World::new(world_id, "Cave");

    let level_id = LevelId(8);
    let mut level = Level::new(level_id, "Entrance", UVec2::new(32, 32));
    level.world_depth = 0;
    world.levels.push(level);
    shell.project.worlds.push(world);

    // Initial depth is 0
    let level = shell.project.level(level_id).expect("Level exists");
    assert_eq!(level.world_depth, 0);

    // Issue MoveLevelCommand (simulating drag to depth 3)
    let move_cmd = MoveLevelCommand::new(level_id, level.world_pos, 3);
    shell.pending_commands.push(Box::new(move_cmd));

    let egui_ctx = Context::default();
    let mut output = egui_ctx.run_ui(Default::default(), |ui| {
        shell.ui(ui);
    });
    output.textures_delta.clear();

    // Verify depth changed to 3
    let level = shell.project.level(level_id).expect("Level exists");
    assert_eq!(level.world_depth, 3);
    assert!(shell.is_dirty());

    // Undo move
    shell.undo();
    let level = shell.project.level(level_id).expect("Level exists");
    assert_eq!(level.world_depth, 0, "Undo must restore original depth 0");

    // Redo move
    shell.redo();
    let level = shell.project.level(level_id).expect("Level exists");
    assert_eq!(level.world_depth, 3, "Redo must re-apply depth 3");
}

#[test]
fn test_project_panel_renders_without_panic() {
    let mut panel = ProjectPanel::new();
    let mut project = Project::new("TestProject");
    let world_id = WorldId(1);
    let mut world = World::new(world_id, "MainWorld");
    let level = Level::new(LevelId(1), "Start", UVec2::new(16, 16));
    world.levels.push(level);
    project.worlds.push(world);

    let undo_stack = mv_core::command::UndoStack::new();
    let session = mv_ui_api::session::SessionState::default();
    let assets = mv_ui_api::assets::NoopAssetService;
    let mut events = Vec::new();
    let mut pending_commands = Vec::new();

    let egui_ctx = Context::default();
    let mut output = egui_ctx.run_ui(Default::default(), |ui| {
        let mut cx = EditorCtx::new(
            &project,
            &undo_stack,
            &session,
            &mut events,
            &mut pending_commands,
            &assets,
        );
        panel.ui(ui, &mut cx);
    });
    output.textures_delta.clear();

    assert_eq!(panel.id().as_str(), "project");
    assert_eq!(panel.title(), "Project");
}

fn collect_render_info(
    shapes: &[egui::epaint::ClippedShape],
    texts: &mut Vec<String>,
    textured: &mut usize,
) {
    fn visit(shape: &egui::Shape, texts: &mut Vec<String>, textured: &mut usize) {
        match shape {
            egui::Shape::Text(t) => texts.push(t.galley.text().to_string()),
            egui::Shape::Rect(r) => {
                if r.fill_texture_id() != egui::TextureId::default() {
                    *textured += 1;
                }
            }
            egui::Shape::Vec(nested) => {
                for s in nested {
                    visit(s, texts, textured);
                }
            }
            _ => {}
        }
    }
    for clipped in shapes {
        visit(&clipped.shape, texts, textured);
    }
}

#[test]
fn test_project_panel_renders_world_labels_and_svg_icon() {
    let mut panel = ProjectPanel::new();
    let mut project = Project::new("TestProject");
    let world_id = WorldId(1);
    let mut world = World::new(world_id, "MainWorld");
    world
        .levels
        .push(Level::new(LevelId(1), "Start", UVec2::new(16, 16)));
    world
        .levels
        .push(Level::new(LevelId(2), "Cave", UVec2::new(16, 16)));
    world
        .levels
        .push(Level::new(LevelId(3), "Castle", UVec2::new(16, 16)));
    project.worlds.push(world);

    let undo_stack = mv_core::command::UndoStack::new();
    let session = mv_ui_api::session::SessionState::default();
    let assets = mv_ui_api::assets::NoopAssetService;
    let mut events = Vec::new();
    let mut pending_commands = Vec::new();

    let egui_ctx = Context::default();
    mv_canvas::theme::install_fonts(&egui_ctx);
    mv_canvas::theme::apply(&egui_ctx, mv_canvas::theme::ThemeChoice::Dark);
    let mut output = egui_ctx.run_ui(Default::default(), |ui| {
        let mut cx = EditorCtx::new(
            &project,
            &undo_stack,
            &session,
            &mut events,
            &mut pending_commands,
            &assets,
        );
        panel.ui(ui, &mut cx);
    });
    output.textures_delta.clear();

    let mut texts = Vec::new();
    let mut textured = 0;
    collect_render_info(&output.shapes, &mut texts, &mut textured);

    assert!(texts.iter().any(|t| t == "WORLDS"), "texts: {texts:?}");
    assert!(texts.iter().any(|t| t == "+ WORLD"), "texts: {texts:?}");
    assert!(texts.iter().any(|t| t == "1"), "texts: {texts:?}");
    assert!(
        texts
            .iter()
            .any(|t| t.contains("MainWorld") && t.contains("(3 levels)")),
        "texts: {texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t == "MAPS" || t == "+ MAP"),
        "old map labels must not render: {texts:?}"
    );
    assert!(
        textured >= 2,
        "header and world row should render the World SVG icon, got {textured} textured rects"
    );
}

#[test]
fn test_project_panel_empty_state_uses_world_copy() {
    let mut panel = ProjectPanel::new();
    let project = Project::new("EmptyProject");

    let undo_stack = mv_core::command::UndoStack::new();
    let session = mv_ui_api::session::SessionState::default();
    let assets = mv_ui_api::assets::NoopAssetService;
    let mut events = Vec::new();
    let mut pending_commands = Vec::new();

    let egui_ctx = Context::default();
    mv_canvas::theme::install_fonts(&egui_ctx);
    mv_canvas::theme::apply(&egui_ctx, mv_canvas::theme::ThemeChoice::Dark);
    let mut output = egui_ctx.run_ui(Default::default(), |ui| {
        let mut cx = EditorCtx::new(
            &project,
            &undo_stack,
            &session,
            &mut events,
            &mut pending_commands,
            &assets,
        );
        panel.ui(ui, &mut cx);
    });
    output.textures_delta.clear();

    let mut texts = Vec::new();
    let mut textured = 0;
    collect_render_info(&output.shapes, &mut texts, &mut textured);
    assert!(
        texts.iter().any(|t| t == "No worlds in project."),
        "texts: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "+ ADD FIRST WORLD"),
        "texts: {texts:?}"
    );
    assert!(
        !texts
            .iter()
            .any(|t| t.contains("No maps") || t.contains("ADD FIRST MAP")),
        "old map copy must not render: {texts:?}"
    );
    assert!(textured >= 1, "header should render the World SVG icon");
}

fn find_text_rect_in(shapes: &[egui::epaint::ClippedShape], needle: &str) -> Option<Rect> {
    fn walk(shape: &egui::Shape, needle: &str) -> Option<Rect> {
        match shape {
            egui::Shape::Text(t) if t.galley.text().contains(needle) => {
                Some(Rect::from_min_size(t.pos, t.galley.size()))
            }
            egui::Shape::Vec(v) => v.iter().find_map(|s| walk(s, needle)),
            _ => None,
        }
    }
    shapes.iter().find_map(|s| walk(&s.shape, needle))
}

#[test]
fn test_project_panel_right_click_world_opens_themed_context_menu_repeatedly() {
    let mut panel = ProjectPanel::new();
    let mut project = Project::new("TestProject");
    let mut world = World::new(WorldId(1), "MainWorld");
    world
        .levels
        .push(Level::new(LevelId(1), "Start", UVec2::new(16, 16)));
    project.worlds.push(world);

    let undo_stack = mv_core::command::UndoStack::new();
    let session = mv_ui_api::session::SessionState::default();
    let assets = mv_ui_api::assets::NoopAssetService;
    let mut events = Vec::new();
    let mut pending_commands = Vec::new();

    let egui_ctx = Context::default();
    mv_canvas::theme::install_fonts(&egui_ctx);
    mv_canvas::theme::apply(&egui_ctx, mv_canvas::theme::ThemeChoice::Dark);
    let full = Rect::from_min_size(Pos2::ZERO, egui::vec2(360.0, 480.0));

    let mut run_panel = |ctx: &Context,
                         events: Vec<Event>,
                         events_out: &mut Vec<EditorEvent>,
                         commands_out: &mut Vec<Box<dyn mv_core::command::Command>>|
     -> egui::FullOutput {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(full),
                events,
                ..Default::default()
            },
            |ui| {
                let mut cx = EditorCtx::new(
                    &project,
                    &undo_stack,
                    &session,
                    events_out,
                    commands_out,
                    &assets,
                );
                panel.ui(ui, &mut cx);
            },
        );
        output.textures_delta.clear();
        output
    };

    let out0 = run_panel(&egui_ctx, Vec::new(), &mut events, &mut pending_commands);
    let world_text_rect = find_text_rect_in(&out0.shapes, "MainWorld")
        .expect("world row label must render before right-click");
    let pos = world_text_rect.center();

    let click = |button: PointerButton| {
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
            Event::PointerButton {
                pos,
                button,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ]
    };

    // First right-click opens the menu at the pointer position.
    let _ = run_panel(
        &egui_ctx,
        click(PointerButton::Secondary),
        &mut events,
        &mut pending_commands,
    );
    let out_menu = run_panel(&egui_ctx, Vec::new(), &mut events, &mut pending_commands);
    assert!(find_text_rect_in(&out_menu.shapes, "Open World Tab").is_some());
    assert!(find_text_rect_in(&out_menu.shapes, "Add Level").is_some());
    assert!(find_text_rect_in(&out_menu.shapes, "Rename World").is_some());
    assert!(find_text_rect_in(&out_menu.shapes, "Delete World").is_some());

    // Escape closes it.
    let _ = run_panel(
        &egui_ctx,
        vec![Event::Key {
            key: egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
        &mut events,
        &mut pending_commands,
    );
    let out_closed = run_panel(&egui_ctx, Vec::new(), &mut events, &mut pending_commands);
    assert!(
        find_text_rect_in(&out_closed.shapes, "Open World Tab").is_none(),
        "context menu must close on Escape"
    );

    // Right-clicking the same row again must reopen the menu reliably.
    let _ = run_panel(
        &egui_ctx,
        click(PointerButton::Secondary),
        &mut events,
        &mut pending_commands,
    );
    let out_menu_again = run_panel(&egui_ctx, Vec::new(), &mut events, &mut pending_commands);
    assert!(
        find_text_rect_in(&out_menu_again.shapes, "Open World Tab").is_some(),
        "context menu must reopen on repeated right-click"
    );
}

fn project_panel_find_all_text_rects(
    shapes: &[egui::epaint::ClippedShape],
    needle: &str,
) -> Vec<Rect> {
    fn walk(shape: &egui::Shape, needle: &str, out: &mut Vec<Rect>) {
        match shape {
            egui::Shape::Text(t) if t.galley.text() == needle => {
                out.push(t.galley.rect.translate(t.pos.to_vec2()));
            }
            egui::Shape::Vec(v) => {
                for s in v {
                    walk(s, needle, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for cs in shapes {
        walk(&cs.shape, needle, &mut out);
    }
    out
}

fn project_panel_rects(shapes: &[egui::epaint::ClippedShape]) -> Vec<Rect> {
    fn walk(shape: &egui::Shape, out: &mut Vec<Rect>) {
        match shape {
            egui::Shape::Rect(r) => out.push(r.rect),
            egui::Shape::Vec(v) => {
                for s in v {
                    walk(s, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for cs in shapes {
        walk(&cs.shape, &mut out);
    }
    out
}

#[test]
fn project_world_rename_field_matches_row_control_height_and_center() {
    use egui::{Event, Modifiers};
    use mv_canvas::icons::Icon;

    let mut panel = ProjectPanel::new();
    let mut project = Project::new("TestProject");
    let mut world = World::new(WorldId(1), "MainWorld");
    world
        .levels
        .push(Level::new(LevelId(1), "Start", UVec2::new(16, 16)));
    project.worlds.push(world);

    let undo_stack = mv_core::command::UndoStack::new();
    let session = mv_ui_api::session::SessionState::default();
    let assets = mv_ui_api::assets::NoopAssetService;
    let mut events = Vec::new();
    let mut pending_commands = Vec::new();

    let egui_ctx = Context::default();
    mv_canvas::theme::install_fonts(&egui_ctx);
    mv_canvas::theme::apply(&egui_ctx, mv_canvas::theme::ThemeChoice::Dark);
    let full = Rect::from_min_size(Pos2::ZERO, egui::vec2(360.0, 480.0));

    let mut run_panel = |ctx: &Context,
                         events: Vec<Event>,
                         events_out: &mut Vec<EditorEvent>,
                         commands_out: &mut Vec<Box<dyn mv_core::command::Command>>|
     -> egui::FullOutput {
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(full),
                events,
                ..Default::default()
            },
            |ui| {
                let mut cx = EditorCtx::new(
                    &project,
                    &undo_stack,
                    &session,
                    events_out,
                    commands_out,
                    &assets,
                );
                panel.ui(ui, &mut cx);
            },
        );
        output.textures_delta.clear();
        output
    };

    let out0 = run_panel(&egui_ctx, Vec::new(), &mut events, &mut pending_commands);
    let label = find_text_rect_in(&out0.shapes, "MainWorld")
        .expect("world label must render before rename");
    let kebab = project_panel_find_all_text_rects(&out0.shapes, Icon::DotsThreeVertical.glyph())
        .into_iter()
        .min_by(|a, b| {
            (a.center().y - label.center().y)
                .abs()
                .partial_cmp(&(b.center().y - label.center().y).abs())
                .unwrap()
        })
        .expect("world row kebab must render");
    assert!(
        (label.center().y - kebab.center().y).abs() <= 1.0,
        "world label must be vertically centered with row actions: label={label:?} kebab={kebab:?}"
    );

    let pos = label.center();
    let right_click = |button: PointerButton| {
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
            Event::PointerButton {
                pos,
                button,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ]
    };
    let _ = run_panel(
        &egui_ctx,
        right_click(PointerButton::Secondary),
        &mut events,
        &mut pending_commands,
    );
    let menu = run_panel(&egui_ctx, Vec::new(), &mut events, &mut pending_commands);
    let rename = find_text_rect_in(&menu.shapes, "Rename World").expect("Rename World menu item");
    let rename_pos = rename.center();
    let click_rename = vec![
        Event::PointerMoved(rename_pos),
        Event::PointerButton {
            pos: rename_pos,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        },
        Event::PointerButton {
            pos: rename_pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        },
    ];
    let _ = run_panel(&egui_ctx, click_rename, &mut events, &mut pending_commands);
    let rename_frame = run_panel(&egui_ctx, Vec::new(), &mut events, &mut pending_commands);

    let input_text = find_text_rect_in(&rename_frame.shapes, "MainWorld")
        .expect("rename TextEdit text must render");
    let field_rect = project_panel_rects(&rename_frame.shapes)
        .into_iter()
        .filter(|r| {
            r.contains(input_text.center())
                && r.width() >= 100.0
                && r.width() <= 140.0
                && r.height() >= 18.0
                && r.height() <= 26.0
        })
        .min_by(|a, b| {
            (a.width() * a.height())
                .partial_cmp(&(b.width() * b.height()))
                .unwrap()
        })
        .expect("rename TextEdit field frame must render");
    let row_kebab =
        project_panel_find_all_text_rects(&rename_frame.shapes, Icon::DotsThreeVertical.glyph())
            .into_iter()
            .min_by(|a, b| {
                (a.center().y - field_rect.center().y)
                    .abs()
                    .partial_cmp(&(b.center().y - field_rect.center().y).abs())
                    .unwrap()
            })
            .expect("world row kebab must render during rename");
    let check = project_panel_find_all_text_rects(&rename_frame.shapes, Icon::Check.glyph())
        .into_iter()
        .min_by(|a, b| {
            (a.center().y - field_rect.center().y)
                .abs()
                .partial_cmp(&(b.center().y - field_rect.center().y).abs())
                .unwrap()
        })
        .expect("rename confirm button must render");

    let expected_h = mv_shell::shared::ui::reorder_row::ROW_LAYOUT_CARD.height
        - 2.0 * mv_shell::shared::ui::reorder_row::ROW_LAYOUT_CARD.padding_y;
    assert!(
        (field_rect.height() - expected_h).abs() <= 1.0,
        "world rename field height must match row control height {expected_h}, got {:?}",
        field_rect
    );
    assert!(
        (field_rect.center().y - row_kebab.center().y).abs() <= 1.0,
        "world rename field must be centered with row actions: field={field_rect:?} kebab={row_kebab:?}"
    );
    assert!(
        (check.center().y - field_rect.center().y).abs() <= 1.0,
        "world rename confirm button must share the field center: check={check:?} field={field_rect:?}"
    );
}
