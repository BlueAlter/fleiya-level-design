//! Tests for the layer-aware central editor toolbar.

use egui::Context;
use glam::UVec2;
use mv_core::command::DocKind;
use mv_core::id::{LevelId, WorldId};
use mv_core::layer::LayerKind;
use mv_core::level::Level;
use mv_core::project::Project;
use mv_core::world::World;
use mv_shell::features::editor::toolbar::{
    render_editor_toolbar, tools_for_kind, visible_tool_count,
};
use mv_shell::ShellApp;

fn tool_names(kind: Option<LayerKind>) -> Vec<&'static str> {
    tools_for_kind(kind).iter().map(|spec| spec.tool).collect()
}

#[test]
fn toolbar_tools_follow_the_active_layer_kind() {
    assert_eq!(
        tool_names(Some(LayerKind::Tiles)),
        vec![
            "Paint",
            "Erase",
            "Rectangle",
            "Fill",
            "Eyedropper",
            "Select"
        ]
    );
    assert_eq!(
        tool_names(Some(LayerKind::Auto)),
        vec![
            "Paint",
            "Erase",
            "Rectangle",
            "Fill",
            "Eyedropper",
            "Select"
        ]
    );
    assert_eq!(
        tool_names(Some(LayerKind::IntGrid)),
        vec!["Paint", "Erase", "Rectangle", "Fill"]
    );
    assert_eq!(
        tool_names(Some(LayerKind::Entities)),
        vec!["Paint", "Erase", "Select"]
    );
    // No active layer keeps the tile tools so the toolbar is never empty.
    assert_eq!(tool_names(None), tool_names(Some(LayerKind::Tiles)));
}

#[test]
fn toolbar_reports_how_many_tools_fit() {
    assert_eq!(visible_tool_count(6, 180.0), 6);
    assert_eq!(visible_tool_count(6, 179.0), 5);
    assert_eq!(visible_tool_count(6, 90.0), 3);
    assert_eq!(visible_tool_count(6, 0.0), 0);
    // Never more tools than the layer actually offers.
    assert_eq!(visible_tool_count(4, 900.0), 4);
}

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
