use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use egui::{pos2, vec2, Rect};
use glam::{IVec2, UVec2};
use mv_core::command::{DocKind, UndoStack};
use mv_core::defs::LayerDef;
use mv_core::grid::Grid;
use mv_core::id::{LayerDefId, LevelId, WorldId};
use mv_core::layer::{LayerData, LayerInstance, LayerKind};
use mv_core::level::Level;
use mv_core::project::Project;
use mv_core::world::World;
use mv_feature_level::{register, LevelCanvasState, LevelDocumentView};
use mv_ui_api::assets::NoopAssetService;
use mv_ui_api::canvas::{CanvasCtx, CanvasTool, LayerHandler, LayerRenderCtx};
use mv_ui_api::context::EditorCtx;
use mv_ui_api::inspector::InspectorSection;
use mv_ui_api::registry::Registry;
use mv_ui_api::selection::Selection;
use mv_ui_api::session::SessionState;
use mv_ui_api::view::{CanvasViewCommand, DocumentView};

struct MockLayerHandler {
    kind: LayerKind,
    render_count: Arc<AtomicUsize>,
}

impl LayerHandler for MockLayerHandler {
    fn kind(&self) -> LayerKind {
        self.kind
    }

    fn render(&self, _ctx: &mut LayerRenderCtx) {
        self.render_count.fetch_add(1, Ordering::SeqCst);
    }

    fn tools(&self) -> Vec<Box<dyn CanvasTool>> {
        Vec::new()
    }
}

struct MockCanvasTool {
    name: String,
    inputs: Arc<AtomicUsize>,
}

impl CanvasTool for MockCanvasTool {
    fn name(&self) -> &str {
        &self.name
    }

    fn on_input(&mut self, _cv: &mut CanvasCtx, _cx: &mut EditorCtx) {
        self.inputs.fetch_add(1, Ordering::SeqCst);
    }
}

struct MockInspectorSection {
    render_count: Arc<AtomicUsize>,
}

impl InspectorSection for MockInspectorSection {
    fn applies(&self, sel: &Selection) -> bool {
        matches!(sel, Selection::Level(_))
    }

    fn ui(&mut self, ui: &mut egui::Ui, _cx: &mut EditorCtx, _sel: &Selection) {
        self.render_count.fetch_add(1, Ordering::SeqCst);
        ui.label("MockInspectorActive");
    }
}

fn create_test_project_with_level() -> (Project, LevelId, LayerDefId) {
    let mut project = Project::new("LevelTest");
    let mut world = World::new(WorldId::new(1), "World_1");
    let level_id = LevelId::new(10);
    let mut level = Level::new(level_id, "Forest_1", UVec2::new(320, 240));
    level.world_pos = IVec2::new(0, 0);

    let layer_def_id = LayerDefId::new(100);
    project.defs.layers.push(LayerDef::new(
        layer_def_id,
        "Collisions",
        LayerKind::IntGrid,
    ));
    let layer = LayerInstance::new(layer_def_id, LayerData::IntGrid(Grid::new(20, 15, 0)));
    level.layers.push(layer);

    world.levels.push(level);
    project.worlds.push(world);

    (project, level_id, layer_def_id)
}

#[test]
fn test_level_document_view_metadata_and_validity() {
    let (mut project, level_id, _) = create_test_project_with_level();
    let view = LevelDocumentView::new(level_id);

    assert_eq!(view.title(&project), "Forest_1");
    assert!(view.is_valid(&project));
    assert_eq!(view.doc_kind(), DocKind::Level(level_id));

    // Remove the level: view should become invalid
    project.worlds[0].levels.clear();
    assert!(!view.is_valid(&project));
}

#[test]
fn test_top_toolbar_canvas_commands_drive_the_level_view() {
    let (project, level_id, _) = create_test_project_with_level();
    let mut view = LevelDocumentView::new(level_id);
    view.state_mut().viewport.screen_rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));

    let before = view.canvas_view().expect("level exposes canvas controls");
    assert!(before.grid_visible);
    assert!(before.grid_snap);

    assert!(view.handle_canvas_command(CanvasViewCommand::ZoomIn, &project));
    let zoomed = view.canvas_view().unwrap();
    assert!(zoomed.zoom > before.zoom);

    assert!(view.handle_canvas_command(CanvasViewCommand::ZoomOut, &project));
    let restored = view.canvas_view().unwrap();
    assert!((restored.zoom - before.zoom).abs() < 0.001);

    assert!(view.handle_canvas_command(CanvasViewCommand::ToggleGrid, &project));
    assert!(!view.canvas_view().unwrap().grid_visible);
    assert!(view.handle_canvas_command(CanvasViewCommand::ToggleSnap, &project));
    assert!(!view.canvas_view().unwrap().grid_snap);

    assert!(view.handle_canvas_command(CanvasViewCommand::Fit, &project));
    assert!(view.state().initialized);
}

#[test]
fn test_level_canvas_fit_and_pan_zoom() {
    let (_, level_id, _) = create_test_project_with_level();
    let level = Level::new(level_id, "Test", UVec2::new(400, 300));
    let mut state = LevelCanvasState::default();
    let canvas_rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0));

    state.fit_to_level(&level, canvas_rect);
    assert!(state.initialized);
    assert!(state.viewport.zoom > 0.0);

    let old_pan = state.viewport.pan;
    state.viewport.pan_by(vec2(100.0, -50.0));
    assert_eq!(state.viewport.pan, old_pan + vec2(100.0, -50.0));

    let old_zoom = state.viewport.zoom;
    state.viewport.zoom_at(2.0, pos2(400.0, 300.0));
    assert!((state.viewport.zoom - old_zoom * 2.0).abs() < 0.01);
}

#[test]
fn test_layer_render_loop_and_viewport_culling() {
    let (project, level_id, _) = create_test_project_with_level();
    let render_counter = Arc::new(AtomicUsize::new(0));

    let handler = Box::new(MockLayerHandler {
        kind: LayerKind::IntGrid,
        render_count: render_counter.clone(),
    });

    let mut view = LevelDocumentView::new(level_id).with_handler(handler);

    let ctx = egui::Context::default();
    let undo_stack = UndoStack::new();
    let session = SessionState::default();
    let mut events = Vec::new();
    let mut pending_commands = Vec::new();
    let assets = NoopAssetService;

    // First frame: level is in view, handler should render
    let mut output = ctx.run_ui(Default::default(), |ui| {
        let mut cx = EditorCtx::new(
            &project,
            &undo_stack,
            &session,
            &mut events,
            &mut pending_commands,
            &assets,
        );
        view.ui(ui, &mut cx);
    });
    output.textures_delta.clear();

    assert_eq!(render_counter.load(Ordering::SeqCst), 1);

    // Pan viewport far away: layer should be culled
    view.state_mut().viewport.pan_by(vec2(100_000.0, 100_000.0));

    let mut output = ctx.run_ui(Default::default(), |ui| {
        let mut cx = EditorCtx::new(
            &project,
            &undo_stack,
            &session,
            &mut events,
            &mut pending_commands,
            &assets,
        );
        view.ui(ui, &mut cx);
    });
    output.textures_delta.clear();

    // Count should not have incremented because the layer is culled
    assert_eq!(render_counter.load(Ordering::SeqCst), 1);
}

#[test]
fn test_invisible_layer_is_not_rendered() {
    let (mut project, level_id, _) = create_test_project_with_level();
    project.level_mut(level_id).expect("level exists").layers[0].visible = false;

    let render_counter = Arc::new(AtomicUsize::new(0));
    let handler = Box::new(MockLayerHandler {
        kind: LayerKind::IntGrid,
        render_count: render_counter.clone(),
    });
    let mut view = LevelDocumentView::new(level_id).with_handler(handler);

    let ctx = egui::Context::default();
    let undo_stack = UndoStack::new();
    let session = SessionState::default();
    let mut events = Vec::new();
    let mut pending_commands = Vec::new();
    let assets = NoopAssetService;

    let mut render_frame = |project: &Project| {
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let mut cx = EditorCtx::new(
                project,
                &undo_stack,
                &session,
                &mut events,
                &mut pending_commands,
                &assets,
            );
            view.ui(ui, &mut cx);
        });
        output.textures_delta.clear();
    };

    // Hidden layers are skipped entirely by the canvas render loop.
    render_frame(&project);
    assert_eq!(render_counter.load(Ordering::SeqCst), 0);

    // Making the layer visible renders it on the next frame.
    project.level_mut(level_id).expect("level exists").layers[0].visible = true;
    render_frame(&project);
    assert_eq!(render_counter.load(Ordering::SeqCst), 1);

    // Hiding it again stops rendering.
    project.level_mut(level_id).expect("level exists").layers[0].visible = false;
    render_frame(&project);
    assert_eq!(render_counter.load(Ordering::SeqCst), 1);
}

#[test]
fn test_floating_inspector_sections_and_fallback() {
    let (project, level_id, _) = create_test_project_with_level();
    let inspector_counter = Arc::new(AtomicUsize::new(0));

    let section = Box::new(MockInspectorSection {
        render_count: inspector_counter.clone(),
    });

    let mut view = LevelDocumentView::new(level_id).with_inspector_section(section);
    view.state_mut().show_floating_properties = true;

    let ctx = egui::Context::default();
    let undo_stack = UndoStack::new();
    let mut session = SessionState::default();
    let mut events = Vec::new();
    let mut pending_commands = Vec::new();
    let assets = NoopAssetService;

    // Selection is None: mock inspector should not apply, count stays 0
    let mut output = ctx.run_ui(Default::default(), |ui| {
        let mut cx = EditorCtx::new(
            &project,
            &undo_stack,
            &session,
            &mut events,
            &mut pending_commands,
            &assets,
        );
        view.ui(ui, &mut cx);
    });
    output.textures_delta.clear();

    assert_eq!(inspector_counter.load(Ordering::SeqCst), 0);

    // Selection is Level: mock inspector should apply and render
    session.selection = Selection::Level(level_id);
    let mut output = ctx.run_ui(Default::default(), |ui| {
        let mut cx = EditorCtx::new(
            &project,
            &undo_stack,
            &session,
            &mut events,
            &mut pending_commands,
            &assets,
        );
        view.ui(ui, &mut cx);
    });
    output.textures_delta.clear();

    assert_eq!(inspector_counter.load(Ordering::SeqCst), 1);
}

#[test]
fn test_tool_management() {
    let (_, level_id, _) = create_test_project_with_level();
    let mut view = LevelDocumentView::new(level_id);

    let tool_counter = Arc::new(AtomicUsize::new(0));
    let tool = Box::new(MockCanvasTool {
        name: "MockPaint".to_string(),
        inputs: tool_counter,
    });

    view.set_tool(tool);
    assert!(view.tool().is_some());
    assert_eq!(view.tool().unwrap().name(), "MockPaint");

    view.clear_tool();
    assert!(view.tool().is_none());
}

#[test]
fn test_factory_registration() {
    let mut registry = Registry::new();
    register(&mut registry);

    let level_id = LevelId::new(20);
    let doc = registry.create_document(DocKind::Level(level_id));
    assert!(doc.is_some());
    assert_eq!(doc.unwrap().doc_kind(), DocKind::Level(level_id));

    // Other doc kinds should return None
    assert!(registry.create_document(DocKind::ProjectSettings).is_none());
}

#[test]
fn test_hidden_auto_layer_is_not_rendered_even_without_a_stored_instance() {
    // A level can have no instance for an Auto layer (new levels start empty and
    // Auto layers are derived from an IntGrid source). The canvas paints a
    // virtual, visible instance in that case, so toggling visibility must
    // materialise a hidden instance and stop the render.
    let auto_id = LayerDefId::new(300);
    let mut project = Project::new("AutoVisibility");
    let mut world = World::new(WorldId::new(1), "World_1");
    let level_id = LevelId::new(20);
    let mut level = Level::new(level_id, "Auto_Level", UVec2::new(320, 240));
    level.world_pos = IVec2::new(0, 0);
    world.levels.push(level);
    project.worlds.push(world);
    project.defs.layers.push(mv_core::defs::LayerDef::new(
        auto_id,
        "Walls",
        LayerKind::Auto,
    ));

    let render_counter = Arc::new(AtomicUsize::new(0));
    let handler = Box::new(MockLayerHandler {
        kind: LayerKind::Auto,
        render_count: render_counter.clone(),
    });
    let mut view = LevelDocumentView::new(level_id).with_handler(handler);

    let ctx = egui::Context::default();
    let undo_stack = UndoStack::new();
    let session = SessionState::default();
    let mut events = Vec::new();
    let mut pending_commands = Vec::new();
    let assets = NoopAssetService;

    let mut render_frame = |project: &Project| {
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let mut cx = EditorCtx::new(
                project,
                &undo_stack,
                &session,
                &mut events,
                &mut pending_commands,
                &assets,
            );
            view.ui(ui, &mut cx);
        });
        output.textures_delta.clear();
    };

    // No instance yet: the virtual Auto layer is visible and renders.
    render_frame(&project);
    assert_eq!(render_counter.load(Ordering::SeqCst), 1);

    // Storing a hidden instance (what the visibility toggle does) stops it.
    project
        .level_mut(level_id)
        .expect("level exists")
        .layers
        .push(LayerInstance::new(auto_id, LayerData::Auto));
    project
        .level_mut(level_id)
        .expect("level exists")
        .layer_mut(auto_id)
        .expect("instance exists")
        .visible = false;
    render_frame(&project);
    assert_eq!(render_counter.load(Ordering::SeqCst), 1);
}
