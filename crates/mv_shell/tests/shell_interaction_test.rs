use egui::Context;
use mv_core::command::{Command, DocKind};
use mv_core::error::CoreError;
use mv_core::id::LevelId;
use mv_core::project::Project;
use mv_shell::features::editor::app_mode::AppMode;
use mv_shell::features::editor::dock_layout::DockSlotLocation;
use mv_shell::ShellApp;
use mv_ui_api::assets::{AssetError, AssetService};
use mv_ui_api::context::EditorCtx;
use mv_ui_api::view::{DocumentView, PanelId};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

struct TestDocView {
    kind: DocKind,
    valid: Arc<AtomicBool>,
}

impl DocumentView for TestDocView {
    fn title(&self, _p: &Project) -> String {
        format!("{:?}", self.kind)
    }

    fn ui(&mut self, _ui: &mut egui::Ui, _cx: &mut EditorCtx) {}

    fn is_valid(&self, _p: &Project) -> bool {
        self.valid.load(Ordering::SeqCst)
    }

    fn doc_kind(&self) -> DocKind {
        self.kind
    }
}

#[derive(Debug)]
struct FocusCommand {
    label: String,
    target: DocKind,
}

impl Command for FocusCommand {
    fn apply(&mut self, _p: &mut Project) -> Result<(), CoreError> {
        Ok(())
    }

    fn revert(&mut self, _p: &mut Project) {}

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        self.label.clone()
    }

    fn focus(&self) -> Option<DocKind> {
        Some(self.target)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[derive(Debug)]
struct FailingCommand;

impl Command for FailingCommand {
    fn apply(&mut self, _p: &mut Project) -> Result<(), CoreError> {
        Err(CoreError::DefNotFound(
            "Target entity was deleted".to_string(),
        ))
    }

    fn revert(&mut self, _p: &mut Project) {}

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        "FailingCommand".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[test]
fn test_command_error_surfacing_in_status_bar() {
    let mut app = ShellApp::new(Project::new("ErrorSurfacingProject"));

    // Push failing command into pending commands queue
    app.pending_commands.push(Box::new(FailingCommand));

    let ctx = Context::default();
    let raw_input = egui::RawInput::default();
    let mut output = ctx.run_ui(raw_input, |ui| {
        app.ui(ui);
    });
    output.textures_delta.clear();

    assert!(
        app.status_message
            .starts_with("Error executing FailingCommand"),
        "Status bar must surface command apply error: {}",
        app.status_message
    );
    assert!(
        app.status_message.contains("Target entity was deleted"),
        "Status bar message must contain typed error details: {}",
        app.status_message
    );
}

#[test]
fn test_panel_tab_drag_and_drop_between_docks() {
    let mut app = ShellApp::new(Project::new("DnDTestProject"));
    let console_id = PanelId::new("console");

    // Initially console is in bottom dock
    assert!(app.dock_layout.bottom.panels.contains(&console_id));
    assert!(!app.dock_layout.left.panels.contains(&console_id));

    // Simulate drag start
    app.dock_layout.start_drag(console_id.clone());
    assert_eq!(app.dock_layout.dragging_panel, Some(console_id.clone()));

    // Drop into left dock
    let moved = app.dock_layout.drop_dragged(DockSlotLocation::Left);
    assert!(moved);
    assert_eq!(app.dock_layout.dragging_panel, None);
    assert!(app.dock_layout.left.panels.contains(&console_id));
    assert!(!app.dock_layout.bottom.panels.contains(&console_id));

    // Drag from left to right dock
    app.dock_layout.start_drag(console_id.clone());
    app.dock_layout.drop_dragged(DockSlotLocation::Right);
    assert!(app.dock_layout.right.panels.contains(&console_id));
    assert!(!app.dock_layout.left.panels.contains(&console_id));
}

#[test]
fn test_panel_tab_reorder_and_insert_at_index() {
    let mut app = ShellApp::new(Project::new("DnDIndexTestProject"));
    let project_id = PanelId::new("project");
    let console_id = PanelId::new("console");

    // Insert Project at the front of the bottom dock.
    app.dock_layout.start_drag(project_id.clone());
    assert!(app.dock_layout.drop_dragged_at(DockSlotLocation::Bottom, 0));
    assert_eq!(
        app.dock_layout.bottom.panels,
        vec![project_id.clone(), console_id.clone()]
    );
    assert!(!app.dock_layout.bottom.collapsed);

    // Reorder within the same dock by dropping past the last tab.
    app.dock_layout.start_drag(project_id.clone());
    assert!(app
        .dock_layout
        .drop_dragged_at(DockSlotLocation::Bottom, usize::MAX));
    assert_eq!(app.dock_layout.bottom.panels, vec![console_id, project_id]);
}

#[test]
fn test_escape_cancels_panel_drag() {
    let mut app = ShellApp::new(Project::new("DragEscapeProject"));
    app.active_mode = AppMode::Editor;
    app.dock_layout.start_drag(PanelId::new("console"));
    assert!(app.dock_layout.dragging_panel.is_some());

    let ctx = Context::default();
    let mut raw_input = egui::RawInput::default();
    raw_input.events.push(egui::Event::Key {
        key: egui::Key::Escape,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    });

    let mut output = ctx.run_ui(raw_input, |ui| {
        app.ui(ui);
    });
    output.textures_delta.clear();

    assert_eq!(
        app.dock_layout.dragging_panel, None,
        "Escape must cancel a panel drag"
    );
}

#[test]
fn test_asset_service_typed_errors_and_invalidation() {
    let service = mv_shell::ShellAssetService::new();
    let ctx = Context::default();

    // 1. Empty path -> InvalidPath
    let err_empty = service.load_texture(&ctx, "   ");
    assert!(matches!(err_empty, Err(AssetError::InvalidPath(_))));

    // 2. Non-existent file -> NotFound
    let err_not_found = service.load_texture(&ctx, "textures/missing_tileset.png");
    assert!(matches!(err_not_found, Err(AssetError::NotFound(_))));

    // 3. Invalidation works without panic
    service.invalidate("textures/missing_tileset.png");
    service.invalidate("*");
}

#[test]
fn test_undo_redo_jumps_to_focus_document() {
    let mut app = ShellApp::new(Project::new("UndoFocusProject"));
    let valid = Arc::new(AtomicBool::new(true));
    let valid_c1 = valid.clone();

    app.registry_mut().register_document_factory(move |kind| {
        Some(Box::new(TestDocView {
            kind,
            valid: valid_c1.clone(),
        }))
    });

    // Execute command focusing Level(1)
    let cmd = Box::new(FocusCommand {
        label: "Edit Level 1".to_string(),
        target: DocKind::Level(LevelId(1)),
    });
    let _ = app.undo_stack.execute(cmd, &mut app.project);

    // Switch focus to ProjectSettings
    app.open_document(DocKind::ProjectSettings);
    app.session.active_document = Some(DocKind::ProjectSettings);
    assert_eq!(app.session.active_document, Some(DocKind::ProjectSettings));

    // Trigger undo -> must jump back to Level(1)
    app.undo();
    assert_eq!(
        app.session.active_document,
        Some(DocKind::Level(LevelId(1)))
    );
    assert_eq!(app.session.active_level, Some(LevelId(1)));

    // Switch focus back to ProjectSettings
    app.open_document(DocKind::ProjectSettings);
    app.session.active_document = Some(DocKind::ProjectSettings);

    // Trigger redo -> must jump back to Level(1)
    app.redo();
    assert_eq!(
        app.session.active_document,
        Some(DocKind::Level(LevelId(1)))
    );
    assert_eq!(app.session.active_level, Some(LevelId(1)));
}

#[test]
fn test_active_level_cleared_when_closing_tab_or_switching() {
    let mut app = ShellApp::new(Project::new("ActiveLevelProject"));
    let valid = Arc::new(AtomicBool::new(true));
    let valid_c = valid.clone();

    app.registry_mut().register_document_factory(move |kind| {
        Some(Box::new(TestDocView {
            kind,
            valid: valid_c.clone(),
        }))
    });

    let level_doc = DocKind::Level(LevelId(42));
    app.open_document(level_doc);
    app.session.active_document = Some(level_doc);
    app.session.active_level = Some(LevelId(42));

    // Close the level tab
    app.close_document(&level_doc);
    assert_eq!(app.session.active_document, None);
    assert_eq!(app.session.active_level, None);
}

#[test]
fn test_drag_cancelled_when_released_outside_dock() {
    let mut app = ShellApp::new(Project::new("DragCancelProject"));
    app.active_mode = AppMode::Editor;
    let console_id = PanelId::new("console");

    app.dock_layout.start_drag(console_id);
    assert!(app.dock_layout.dragging_panel.is_some());

    let ctx = Context::default();
    let mut raw_input = egui::RawInput::default();
    raw_input.events.push(egui::Event::PointerButton {
        pos: egui::pos2(500.0, 500.0),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });

    let mut output = ctx.run_ui(raw_input, |ui| {
        app.ui(ui);
    });
    output.textures_delta.clear();

    assert_eq!(
        app.dock_layout.dragging_panel, None,
        "Releasing pointer outside docks must cancel dragging"
    );
}

/// A paint command re-focuses its level on every stroke. Focusing the level already on
/// screen must not hand the camera back to the world framing, or the first tile drawn on
/// a freshly opened level would re-fit the canvas.
#[test]
fn test_refocusing_the_same_level_keeps_its_camera() {
    use glam::UVec2;
    use mv_core::id::WorldId;
    use mv_core::level::Level;
    use mv_core::world::World;
    use mv_shell::features::editor::unified_canvas::UnifiedLevelWorldView;

    let world_id = WorldId::new(1);
    let level_id = LevelId::new(1);
    let mut project = Project::new("CameraProject");
    let mut world = World::new(world_id, "World_1");
    world
        .levels
        .push(Level::new(level_id, "Level_1", UVec2::new(256, 256)));
    project.worlds.push(world);

    let mut app = ShellApp::new(project);
    app.open_document(DocKind::World(world_id));
    app.open_document(DocKind::Level(level_id));

    let tab = DocKind::World(world_id);
    let pan = egui::vec2(400.0, 300.0);
    {
        let view = app
            .open_documents
            .get_mut(&tab)
            .and_then(|doc| doc.as_any_mut())
            .and_then(|any| any.downcast_mut::<UnifiedLevelWorldView>())
            .expect("world tab must hold the unified view");
        assert!(!view.in_world_mode, "opening a level must leave World Mode");
        assert_eq!(view.active_level_id, level_id);
        let state = view.level_view.state_mut();
        state.viewport.pan = pan;
        state.viewport.set_zoom(1.5);
    }

    app.open_document(DocKind::Level(level_id));

    let view = app
        .open_documents
        .get(&tab)
        .and_then(|doc| doc.as_any())
        .and_then(|any| any.downcast_ref::<UnifiedLevelWorldView>())
        .expect("world tab must still hold the unified view");
    let state = view.level_view.state();
    assert_eq!(state.viewport.pan, pan, "refocus must keep the level pan");
    assert!(
        (state.viewport.zoom - 1.5).abs() < 1e-6,
        "refocus must keep the level zoom, got {}",
        state.viewport.zoom
    );
}

/// One world owns one tab: opening any of its levels from World Mode switches the
/// existing tab instead of stacking a second document for the same world.
#[test]
fn test_opening_a_level_from_a_world_tab_reuses_the_tab() {
    use glam::UVec2;
    use mv_core::id::WorldId;
    use mv_core::level::Level;
    use mv_core::world::World;
    use mv_shell::features::editor::unified_canvas::UnifiedLevelWorldView;

    let world_id = WorldId::new(1);
    let first = LevelId::new(1);
    let second = LevelId::new(2);
    let mut project = Project::new("ReuseProject");
    let mut world = World::new(world_id, "World_1");
    world
        .levels
        .push(Level::new(first, "Level_1", UVec2::new(256, 256)));
    world
        .levels
        .push(Level::new(second, "Level_2", UVec2::new(256, 256)));
    project.worlds.push(world);

    let mut app = ShellApp::new(project);
    app.open_document(DocKind::World(world_id));
    app.open_document(DocKind::Level(first));
    app.open_document(DocKind::Level(second));

    assert_eq!(
        app.open_documents.len(),
        1,
        "one world owns one tab, whatever level is shown"
    );
    let view = app
        .open_documents
        .get(&DocKind::World(world_id))
        .and_then(|doc| doc.as_any())
        .and_then(|any| any.downcast_ref::<UnifiedLevelWorldView>())
        .expect("world tab must hold the unified view");
    assert_eq!(view.active_level_id, second);
    assert!(!view.in_world_mode);
}
