//! Unified Level/World document view that transitions smoothly between Level Mode and World Mode
//! in the same tab via zoom out/in or double-click.

use egui::Ui;
use mv_core::command::DocKind;
use mv_core::id::{LevelId, WorldId};
use mv_core::project::Project;
use mv_feature_level::LevelDocumentView;
use mv_feature_world::WorldDocumentView;
use mv_ui_api::context::EditorCtx;
use mv_ui_api::events::EditorEvent;
use mv_ui_api::view::{CanvasViewCommand, CanvasViewInfo, DocumentView};
use mv_ui_api::viewport::Viewport;

const ZOOM_OUT_TO_WORLD_THRESHOLD: f32 = 0.18;
const ZOOM_IN_TO_LEVEL_THRESHOLD: f32 = 0.55;

fn sync_viewport(src: &Viewport, dst: &mut Viewport) {
    dst.screen_rect = src.screen_rect;
    dst.pan = src.pan;
    dst.zoom = src.zoom.clamp(dst.min_zoom, dst.max_zoom);
}

/// Constructs a `LevelDocumentView` wired with all standard layer handlers, inspector sections, and tool router.
pub fn build_level_document_view(level_id: LevelId) -> LevelDocumentView {
    let mut view = LevelDocumentView::new(level_id);
    view.add_handler(Box::new(mv_feature_tileset::TilesLayerHandler::new()));
    view.add_handler(Box::new(mv_feature_tileset::IntGridLayerHandler::new()));
    view.add_handler(Box::new(mv_feature_tileset::AutoLayerHandler::new()));
    view.add_handler(Box::new(mv_feature_entities::EntitiesLayerHandler::new()));
    view.add_inspector_section(Box::new(mv_feature_entities::EntityInspectorSection::new()));
    view.set_tool(Box::new(
        crate::features::editor::tool_router::LevelCanvasToolRouter::new(),
    ));
    view
}

/// A single central tab that seamlessly switches between Level Mode and World Mode.
pub struct UnifiedLevelWorldView {
    tab_key: DocKind,
    pub world_id: WorldId,
    pub active_level_id: LevelId,
    pub in_world_mode: bool,
    pub world_view: WorldDocumentView,
    pub level_view: LevelDocumentView,
}

impl UnifiedLevelWorldView {
    /// Creates a new unified view starting in Level Mode for `level_id`.
    pub fn new_level(world_id: WorldId, level_id: LevelId) -> Self {
        Self {
            tab_key: DocKind::Level(level_id),
            world_id,
            active_level_id: level_id,
            in_world_mode: false,
            world_view: WorldDocumentView::new(world_id),
            level_view: build_level_document_view(level_id),
        }
    }

    /// Creates a new unified view starting in World Mode for `world_id`.
    pub fn new_world(world_id: WorldId, fallback_level_id: LevelId) -> Self {
        Self {
            tab_key: DocKind::World(world_id),
            world_id,
            active_level_id: fallback_level_id,
            in_world_mode: true,
            world_view: WorldDocumentView::new(world_id),
            level_view: build_level_document_view(fallback_level_id),
        }
    }

    /// Switches to Level Mode for `level_id` within the same tab, preserving World Mode camera pan & zoom.
    ///
    /// Entering from World Mode hands the world camera to the level once. Repeated calls
    /// while already in Level Mode (command focus) must not touch the camera, or painting
    /// a tile would zoom the view back out to the world framing.
    pub fn enter_level(&mut self, level_id: LevelId, cx: &mut EditorCtx) {
        if self.active_level_id != level_id {
            let prev_init = self.level_view.state().initialized;
            let prev_vp = self.level_view.state().viewport.clone();
            self.active_level_id = level_id;
            self.level_view = build_level_document_view(level_id);
            if !self.in_world_mode && prev_init {
                let level_state = self.level_view.state_mut();
                sync_viewport(&prev_vp, &mut level_state.viewport);
                level_state.initialized = true;
            }
        }
        if self.in_world_mode {
            if self.world_view.state().initialized {
                let world_vp = self.world_view.state().viewport.clone();
                let level_state = self.level_view.state_mut();
                sync_viewport(&world_vp, &mut level_state.viewport);
                level_state.initialized = true;
            }
            self.in_world_mode = false;
        }
        cx.emit(EditorEvent::SetActiveLevel(Some(level_id)));
    }

    /// Switches to World Mode within the same tab, selecting `self.active_level_id` and preserving Level Mode camera pan & zoom.
    pub fn enter_world(&mut self, project: &Project) {
        self.in_world_mode = true;
        self.world_view.state_mut().selected_level = Some(self.active_level_id);
        if let Some(level) = project.level(self.active_level_id) {
            self.world_view.state_mut().active_depth = level.world_depth;
        }
        if self.level_view.state().initialized {
            let level_vp = self.level_view.state().viewport.clone();
            let world_state = self.world_view.state_mut();
            sync_viewport(&level_vp, &mut world_state.viewport);
            world_state.initialized = true;
        }
    }
}

impl DocumentView for UnifiedLevelWorldView {
    fn title(&self, p: &Project) -> String {
        if self.in_world_mode {
            self.world_view.title(p)
        } else {
            self.level_view.title(p)
        }
    }

    fn is_valid(&self, p: &Project) -> bool {
        if self.in_world_mode {
            self.world_view.is_valid(p)
        } else {
            self.level_view.is_valid(p)
        }
    }

    fn doc_kind(&self) -> DocKind {
        self.tab_key
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut EditorCtx) {
        let scroll_y = ui.input(|i| i.smooth_scroll_delta.y);
        if self.in_world_mode {
            self.world_view.ui(ui, cx);
            if scroll_y > 0.0 && self.world_view.state().viewport.zoom >= ZOOM_IN_TO_LEVEL_THRESHOLD
            {
                let pointer_level = ui.input(|i| i.pointer.hover_pos()).and_then(|pos| {
                    let world_pos = self.world_view.state().viewport.screen_to_world(pos);
                    cx.project().world(self.world_id).and_then(|w| {
                        mv_feature_world::layout::pick_level_at(
                            &w.levels,
                            self.world_view.state().active_depth,
                            world_pos,
                        )
                    })
                });
                if let Some(target) = pointer_level.or(self.world_view.state().selected_level) {
                    self.enter_level(target, cx);
                }
            }
        } else {
            self.level_view.ui(ui, cx);
            let zoom_out_threshold =
                (cx.session().world_zoom_out_threshold_pct.clamp(10, 80) as f32) / 100.0;
            if scroll_y < 0.0 && self.level_view.state().viewport.zoom <= zoom_out_threshold {
                let project = cx.project().clone();
                self.enter_world(&project);
            }
        }
    }

    fn canvas_view(&self) -> Option<CanvasViewInfo> {
        if self.in_world_mode {
            self.world_view.canvas_view()
        } else {
            self.level_view.canvas_view()
        }
    }

    fn handle_canvas_command(&mut self, command: CanvasViewCommand, project: &Project) -> bool {
        if self.in_world_mode {
            self.world_view.handle_canvas_command(command, project)
        } else {
            let handled = self.level_view.handle_canvas_command(command, project);
            if matches!(command, CanvasViewCommand::ZoomOut)
                && self.level_view.state().viewport.zoom <= ZOOM_OUT_TO_WORLD_THRESHOLD
            {
                self.enter_world(project);
            }
            handled
        }
    }

    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::UVec2;
    use mv_core::command::{Command, UndoStack};
    use mv_core::level::Level;
    use mv_core::world::World;
    use mv_ui_api::assets::NoopAssetService;
    use mv_ui_api::session::SessionState;

    #[test]
    fn enter_world_and_enter_level_preserve_viewport_pan_and_zoom() {
        let mut project = Project::new("Test");
        let wid = WorldId::new(1);
        let l1 = LevelId::new(1);
        let l2 = LevelId::new(2);
        let mut world = World::new(wid, "World");
        world
            .levels
            .push(Level::new(l1, "Level_1", UVec2::new(256, 256)));
        world
            .levels
            .push(Level::new(l2, "Level_2", UVec2::new(512, 256)));
        project.worlds.push(world);

        let mut unified = UnifiedLevelWorldView::new_level(wid, l1);
        let rect = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(800.0, 600.0));
        {
            let st = unified.level_view.state_mut();
            st.viewport.screen_rect = rect;
            st.viewport.pan = egui::vec2(240.0, 135.0);
            st.viewport.set_zoom(0.16);
            st.initialized = true;
        }

        unified.enter_world(&project);
        assert!(unified.in_world_mode);
        let w_st = unified.world_view.state();
        assert!(w_st.initialized);
        assert_eq!(w_st.viewport.screen_rect, rect);
        assert_eq!(w_st.viewport.pan, egui::vec2(240.0, 135.0));
        assert!((w_st.viewport.zoom - 0.16).abs() < 1e-6);

        // Simulate panning and zooming in World Mode, then entering Level 2.
        {
            let w_mut = unified.world_view.state_mut();
            w_mut.viewport.pan = egui::vec2(-80.0, 42.0);
            w_mut.viewport.set_zoom(0.58);
        }

        let undo = UndoStack::new();
        let session = SessionState::default();
        let mut events = Vec::new();
        let mut pending: Vec<Box<dyn Command>> = Vec::new();
        let assets = NoopAssetService;
        let mut cx = EditorCtx::new(
            &project,
            &undo,
            &session,
            &mut events,
            &mut pending,
            &assets,
        );
        unified.enter_level(l2, &mut cx);

        assert!(!unified.in_world_mode);
        assert_eq!(unified.active_level_id, l2);
        let l_st = unified.level_view.state();
        assert!(l_st.initialized);
        assert_eq!(l_st.viewport.screen_rect, rect);
        assert_eq!(l_st.viewport.pan, egui::vec2(-80.0, 42.0));
        assert!((l_st.viewport.zoom - 0.58).abs() < 1e-6);
    }

    /// Paint commands re-focus their level on every stroke. That repeat call must not
    /// hand the level camera back to the world framing the user already left.
    #[test]
    fn repeated_enter_level_keeps_the_level_camera() {
        let mut project = Project::new("Test");
        let wid = WorldId::new(1);
        let l1 = LevelId::new(1);
        let mut world = World::new(wid, "World");
        world
            .levels
            .push(Level::new(l1, "Level_1", UVec2::new(256, 256)));
        project.worlds.push(world);

        let mut unified = UnifiedLevelWorldView::new_world(wid, l1);
        let rect = egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(800.0, 600.0));
        {
            let w_st = unified.world_view.state_mut();
            w_st.viewport.screen_rect = rect;
            w_st.viewport.pan = egui::vec2(12.0, 34.0);
            w_st.viewport.set_zoom(0.1);
            w_st.initialized = true;
        }

        let undo = UndoStack::new();
        let session = SessionState::default();
        let mut events = Vec::new();
        let mut pending: Vec<Box<dyn Command>> = Vec::new();
        let assets = NoopAssetService;
        let mut cx = EditorCtx::new(
            &project,
            &undo,
            &session,
            &mut events,
            &mut pending,
            &assets,
        );

        unified.enter_level(l1, &mut cx);
        {
            let l_mut = unified.level_view.state_mut();
            l_mut.viewport.pan = egui::vec2(400.0, 300.0);
            l_mut.viewport.set_zoom(1.5);
        }

        unified.enter_level(l1, &mut cx);

        let l_st = unified.level_view.state();
        assert_eq!(l_st.viewport.pan, egui::vec2(400.0, 300.0));
        assert!((l_st.viewport.zoom - 1.5).abs() < 1e-6);
    }
}
