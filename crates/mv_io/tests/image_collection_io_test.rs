use glam::UVec2;
use mv_core::defs::{ImageCollectionDef, TilesetDef, TilesetImage};
use mv_core::id::TilesetDefId;
use mv_core::Project;
use mv_io::{load_project, save_project};
use std::fs;
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "lc_image_collection_io_{name}_{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn minimal_project() -> Project {
    Project::new("ImageCollectionIo")
}

#[test]
fn empty_collection_round_trips_as_collection() {
    let dir = temp_dir("empty");
    let mut project = minimal_project();
    project
        .defs
        .tilesets
        .push(TilesetDef::new_collection(TilesetDefId(9), "Props"));

    let file = dir.join("project.mvproj");
    save_project(&project, &file).expect("save");
    let mvt = fs::read_to_string(dir.join("tilesets/Props.mvt")).expect("mvt");
    assert!(
        mvt.contains("\"collection\""),
        "collection kind must persist: {mvt}"
    );

    let loaded = load_project(&file).expect("load");
    let ts = loaded.defs.tileset(TilesetDefId(9)).expect("tileset");
    assert!(ts.is_collection());
    assert!(ts.images().is_empty());
    assert!(ts.path.is_empty());
}

#[test]
fn collection_image_paths_are_relative_on_disk_and_resolved_on_load() {
    let dir = temp_dir("images");
    let mut project = minimal_project();
    let mut ts = TilesetDef::new_collection(TilesetDefId(9), "Props");
    ts.collection = Some(ImageCollectionDef {
        images: vec![
            TilesetImage {
                path: "assets/sprites/coin.png".into(),
                size: UVec2::new(8, 8),
            },
            TilesetImage {
                path: "assets/sprites/hero.png".into(),
                size: UVec2::new(48, 64),
            },
        ],
    });
    project.defs.tilesets.push(ts);

    let file = dir.join("project.mvproj");
    save_project(&project, &file).expect("save");

    let mvt = fs::read_to_string(dir.join("tilesets/Props.mvt")).expect("mvt");
    assert!(mvt.contains("../assets/sprites/coin.png"), "{mvt}");
    assert!(mvt.contains("../assets/sprites/hero.png"), "{mvt}");
    assert!(
        !mvt.contains("\"image_size\""),
        "collections have no single atlas image size: {mvt}"
    );

    let loaded = load_project(&file).expect("load");
    let ts = loaded.defs.tileset(TilesetDefId(9)).expect("tileset");
    assert!(ts.is_collection());
    assert_eq!(ts.path, "");
    assert_eq!(ts.images().len(), 2);
    assert_eq!(ts.images()[0].path, "assets/sprites/coin.png");
    assert_eq!(ts.images()[0].size, UVec2::new(8, 8));
    assert_eq!(ts.images()[1].path, "assets/sprites/hero.png");
    assert_eq!(ts.images()[1].size, UVec2::new(48, 64));
}

#[test]
fn atlas_definitions_do_not_gain_collection_fields() {
    let dir = temp_dir("atlas");
    let mut project = minimal_project();
    let mut ts = TilesetDef::new(
        TilesetDefId(1),
        "Atlas",
        "assets/atlas.png",
        UVec2::splat(16),
    );
    ts.name = "Atlas".into();
    project.defs.tilesets.push(ts);
    fs::create_dir_all(dir.join("assets")).expect("assets dir");
    fs::write(dir.join("assets/atlas.png"), b"\x89PNG\r\n\x1a\n").expect("png");

    let file = dir.join("project.mvproj");
    save_project(&project, &file).expect("save");
    let mvt = fs::read_to_string(dir.join("tilesets/Atlas.mvt")).expect("mvt");
    assert!(!mvt.contains("collection"), "{mvt}");

    let loaded = load_project(&file).expect("load");
    let ts = loaded.defs.tileset(TilesetDefId(1)).expect("tileset");
    assert!(!ts.is_collection());
    assert_eq!(ts.path, "assets/atlas.png");
}
