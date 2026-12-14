//! Tests for the layer-aware central editor toolbar.

use egui::Context;
use glam::UVec2;
use mv_core::command::DocKind;
use mv_core::id::{LevelId, WorldId};
use mv_core::level::Level;
use mv_core::project::Project;
use mv_core::world::World;
use mv_shell::features::editor::toolbar::render_editor_toolbar;
use mv_shell::ShellApp;

#[test]
fn toolbar_renders_above_an_open_level_document() {
    let mut shell = ShellApp::new(Project::new("Toolbar Test"));
    let mut world = World::new(WorldId(1), "World_1");
    world
        .levels
        .push(Level::new(LevelId(1), "StartRoom", UVec2::new(160, 120)));
    shell.project.worlds.push(world);
    shell.open_document(DocKind::Level(LevelId(1)));

    assert_eq!(
        shell.resolve_active_document(),
        Some(DocKind::Level(LevelId(1)))
    );

    let ctx = Context::default();
    let mut output = ctx.run_ui(Default::default(), |ui| {
        render_editor_toolbar(&mut shell, ui);
    });
    output.textures_delta.clear();
}
