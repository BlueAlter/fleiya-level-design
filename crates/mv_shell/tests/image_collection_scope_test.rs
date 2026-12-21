//! Image-collection tilesets are restricted to entities and excluded from
//! layer, rule, enum and icon tileset pickers.

use glam::UVec2;
use mv_core::defs::TilesetDef;
use mv_core::id::TilesetDefId;
use mv_core::layer::LayerKind;
use mv_core::project::Project;
use mv_shell::features::layers::left_panel::create_new_layer_def;
use mv_shell::ShellApp;

#[test]
fn layer_tileset_choices_exclude_collections() {
    let mut project = Project::new("Scope");
    project.defs.tilesets.push(TilesetDef::new(
        TilesetDefId(1),
        "Atlas",
        "assets/atlas.png",
        UVec2::splat(16),
    ));
    project
        .defs
        .tilesets
        .push(TilesetDef::new_collection(TilesetDefId(2), "Props"));
    let ids: Vec<TilesetDefId> = project.defs.atlas_tilesets().map(|ts| ts.id).collect();
    assert_eq!(ids, vec![TilesetDefId(1)]);
}

#[test]
fn entity_tileset_choices_keep_collections() {
    let mut project = Project::new("Scope");
    project
        .defs
        .tilesets
        .push(TilesetDef::new_collection(TilesetDefId(2), "Props"));
    assert_eq!(project.defs.tilesets.len(), 1);
}

#[test]
fn new_layer_ignores_collections_without_atlas() {
    let mut project = Project::new("Scope");
    project
        .defs
        .tilesets
        .push(TilesetDef::new_collection(TilesetDefId(2), "Props"));
    let mut app = ShellApp::new(project);

    let id = create_new_layer_def(&mut app);
    app.process_commands_and_events();
    let layer = app
        .project
        .defs
        .layers
        .iter()
        .find(|layer| layer.id == id)
        .expect("new layer exists");
    assert_eq!(layer.kind, LayerKind::IntGrid);
    assert_eq!(layer.tileset_id, None);
}

#[test]
fn new_layer_uses_atlas_default_not_collection() {
    let mut project = Project::new("Scope");
    project
        .defs
        .tilesets
        .push(TilesetDef::new_collection(TilesetDefId(1), "Props"));
    project.defs.tilesets.push(TilesetDef::new(
        TilesetDefId(2),
        "Atlas",
        "assets/atlas.png",
        UVec2::splat(16),
    ));
    let mut app = ShellApp::new(project);

    let id = create_new_layer_def(&mut app);
    app.process_commands_and_events();
    let layer = app
        .project
        .defs
        .layers
        .iter()
        .find(|layer| layer.id == id)
        .expect("new layer exists");
    assert_eq!(layer.kind, LayerKind::Tiles);
    assert_eq!(layer.tileset_id, Some(TilesetDefId(2)));
}
