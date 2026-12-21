use glam::UVec2;
use mv_core::grid::Grid;
use mv_core::layer::EntityInstance;
use mv_core::{
    EntityDef, EntityDefId, EntityId, EnumDef, EnumDefId, LayerData, LayerDef, LayerDefId,
    LayerInstance, LayerKind, Level, LevelId, Project, TilesetDef, TilesetDefId, World, WorldId,
};
use mv_io::format::ProjectFile;
use mv_io::{load_project, save_project, IoError};
use std::fs;
use std::path::{Path, PathBuf};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lc_def_files_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn sample_project() -> Project {
    let mut project = Project::new("DefFiles");
    project.defs.tilesets.push(TilesetDef {
        id: TilesetDefId(7),
        name: "Dungeon".to_string(),
        path: "assets/tilesets/dungeon.png".to_string(),
        ..Default::default()
    });
    project
        .defs
        .enums
        .push(EnumDef::new(EnumDefId(3), "BiomeType"));
    project.defs.entities.push(EntityDef {
        id: EntityDefId(11),
        name: "Spawn".to_string(),
        ..Default::default()
    });
    project.defs.layers.push(LayerDef::new(
        LayerDefId(5),
        "Collisions",
        LayerKind::IntGrid,
    ));
    project.defs.layers.push(LayerDef::new(
        LayerDefId(6),
        "Entities",
        LayerKind::Entities,
    ));
    project
}

fn write_png_header(path: &Path, width: u32, height: u32) {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
    fs::write(path, bytes).expect("write png header");
}

#[test]
fn save_writes_one_file_per_kind_and_refs_in_order() {
    let dir = temp_dir("save_layout");
    let project_file = dir.join("project.mvproj");
    fs::create_dir_all(dir.join("assets/tilesets")).expect("assets dir");
    write_png_header(&dir.join("assets/tilesets/dungeon.png"), 64, 32);

    let project = sample_project();
    save_project(&project, &project_file).expect("save succeeds");

    for file in [
        "entity.mve",
        "enum.mvn",
        "tilesets/Dungeon.mvt",
        "layers/Collisions.mvl",
        "layers/Entities.mvl",
    ] {
        assert!(
            dir.join(file).exists(),
            "expected {file} to be written next to the project file"
        );
    }

    let raw = fs::read_to_string(&project_file).expect("read project file");
    let value: serde_json::Value = serde_json::from_str(&raw).expect("parse project");
    assert_eq!(value["format"], "mapveil.project");
    assert_eq!(value["version"], 4);
    assert!(value.get("defs").is_none(), "inline defs must be gone");
    assert_eq!(value["def_refs"]["layers"][0]["id"], 5);
    assert_eq!(value["def_refs"]["layers"][1]["id"], 6);

    let tileset_file = fs::read_to_string(dir.join("tilesets/Dungeon.mvt")).expect("read mvt");
    let tileset_value: serde_json::Value = serde_json::from_str(&tileset_file).expect("parse mvt");
    assert_eq!(tileset_value["format"], "mapveil.tileset");
    assert_eq!(tileset_value["image_size"], serde_json::json!([64, 32]));
    assert_eq!(
        tileset_value["tileset"]["path"],
        "../assets/tilesets/dungeon.png"
    );

    let loaded = load_project(&project_file).expect("load succeeds");
    assert_eq!(loaded.defs.tilesets, project.defs.tilesets);
    assert_eq!(loaded.defs.enums, project.defs.enums);
    assert_eq!(loaded.defs.entities, project.defs.entities);
    assert_eq!(loaded.defs.layers, project.defs.layers);
    assert_eq!(loaded.version, 4);
    assert_eq!(loaded.iid, project.iid);
    assert_eq!(loaded.iid_seed, project.iid_seed);
    assert_eq!(loaded.next_iid, project.next_iid);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn seeded_project_iid_metadata_survives_round_trip() {
    let dir = temp_dir("seed_meta");
    let project_file = dir.join("project.mvproj");
    let project = Project::new_seeded("Seeded", 0xDEAD_BEEF);

    save_project(&project, &project_file).expect("save succeeds");
    let loaded = load_project(&project_file).expect("load succeeds");

    assert_eq!(loaded.iid, project.iid);
    assert!(loaded.iid.is_valid());
    assert_eq!(loaded.iid_seed, 0xDEAD_BEEF);
    assert_eq!(loaded.next_iid, project.next_iid);
    let mut expected = project;
    expected.version = mv_io::SUPPORTED_VERSION;
    assert_eq!(loaded, expected);

    let _ = fs::remove_dir_all(&dir);
}

fn strip_iid_fields(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(map) => {
            map.remove("iid");
            map.remove("iid_seed");
            map.remove("next_iid");
            for child in map.values_mut() {
                strip_iid_fields(child);
            }
        }
        serde_json::Value::Array(items) => {
            for child in items {
                strip_iid_fields(child);
            }
        }
        _ => {}
    }
}

#[test]
fn legacy_v2_project_without_iids_loads_fills_and_saves_version_three() {
    let dir = temp_dir("v2_iid_fill");
    let project_file = dir.join("project.mvproj");
    fs::create_dir_all(dir.join("assets/tilesets")).expect("assets dir");
    write_png_header(&dir.join("assets/tilesets/dungeon.png"), 64, 32);

    let mut project = sample_project();
    project.iid = Default::default();
    project.iid_seed = 0;
    project.next_iid = None;
    let mut world = World::new(WorldId(2), "OldWorld");
    let mut level = Level::new(LevelId(4), "OldLevel", UVec2::new(64, 64));
    level.layers.push(LayerInstance::new(
        LayerDefId(5),
        LayerData::IntGrid(Grid::new(4, 4, 0)),
    ));
    level.layers.push(LayerInstance::new(
        LayerDefId(6),
        LayerData::Entities(vec![EntityInstance {
            id: EntityId(9),
            def_id: EntityDefId(11),
            size_px: UVec2::splat(16),
            ..Default::default()
        }]),
    ));
    world.levels.push(level);
    project.worlds.push(world);
    save_project(&project, &project_file).expect("write base project");

    let project_json = fs::read_to_string(&project_file).expect("read project");
    let mut project_value: serde_json::Value =
        serde_json::from_str(&project_json).expect("parse project");
    strip_iid_fields(&mut project_value);
    project_value["version"] = serde_json::json!(2);
    fs::write(
        &project_file,
        serde_json::to_string_pretty(&project_value).expect("serialize v2 project"),
    )
    .expect("write v2 project");

    let world_path = dir.join(
        project_value["worlds"][0]["file"]
            .as_str()
            .expect("world file path"),
    );
    let mut world_value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&world_path).expect("read world"))
            .expect("parse world");
    strip_iid_fields(&mut world_value);
    world_value["version"] = serde_json::json!(1);
    fs::write(
        &world_path,
        serde_json::to_string_pretty(&world_value).expect("serialize v1 world"),
    )
    .expect("write v1 world");

    let level_path = world_path.parent().expect("world dir").join(
        world_value["levels"][0]["file"]
            .as_str()
            .expect("level file"),
    );
    let mut level_value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&level_path).expect("read level"))
            .expect("parse level");
    strip_iid_fields(&mut level_value);
    level_value["version"] = serde_json::json!(1);
    fs::write(
        &level_path,
        serde_json::to_string_pretty(&level_value).expect("serialize v1 level"),
    )
    .expect("write v1 level");

    // Sanity check: the written v2 fixture really has no IID keys anywhere.
    let legacy_project = fs::read_to_string(&project_file).expect("read legacy project");
    let legacy_world = fs::read_to_string(&world_path).expect("read legacy world");
    let legacy_level = fs::read_to_string(&level_path).expect("read legacy level");
    for (name, raw) in [
        ("project", &legacy_project),
        ("world", &legacy_world),
        ("level", &legacy_level),
    ] {
        assert!(
            !raw.contains("\"iid\""),
            "{name} legacy fixture unexpectedly contains an IID"
        );
    }

    let loaded = load_project(&project_file).expect("legacy project loads");
    assert_eq!(loaded.version, 4);
    assert!(loaded.iid.is_valid());
    let loaded_world = loaded.world(WorldId(2)).expect("world loaded");
    assert!(loaded_world.iid.is_valid());
    let loaded_level = loaded_world.level(LevelId(4)).expect("level loaded");
    assert!(loaded_level.iid.is_valid());
    let int_grid = loaded_level
        .layer(LayerDefId(5))
        .expect("int grid layer loaded");
    let entities = loaded_level
        .layer(LayerDefId(6))
        .expect("entities layer loaded");
    assert!(int_grid.iid.is_valid());
    assert!(entities.iid.is_valid());
    let LayerData::Entities(list) = &entities.data else {
        panic!("entity layer must stay an Entities layer");
    };
    let entity = list.first().expect("entity loaded");
    assert!(entity.iid.is_valid());

    let mut all_iids = loaded.all_iids();
    let total = all_iids.len();
    all_iids.sort();
    all_iids.dedup();
    assert_eq!(total, 6, "project + world + level + 2 layers + entity");
    assert_eq!(all_iids.len(), total, "filled IIDs must be unique");

    save_project(&loaded, &project_file).expect("save upgraded project");
    let saved_project: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&project_file).expect("read saved project"))
            .expect("parse saved project");
    assert_eq!(saved_project["version"], 4);
    assert_eq!(saved_project["iid"], loaded.iid.as_str());
    assert_eq!(saved_project["iid_seed"], 0);
    assert_eq!(saved_project["next_iid"], 6);

    let saved_world: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&world_path).expect("read saved world"))
            .expect("parse saved world");
    assert_eq!(saved_world["version"], 2);
    assert_eq!(saved_world["iid"], loaded_world.iid.as_str());

    let saved_level: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&level_path).expect("read saved level"))
            .expect("parse saved level");
    assert_eq!(saved_level["version"], 2);
    assert_eq!(saved_level["iid"], loaded_level.iid.as_str());
    let saved_layers = saved_level["layers"].as_array().expect("saved layers");
    for layer in saved_layers {
        let iid = layer["iid"].as_str().expect("saved layer iid");
        assert!(!iid.is_empty(), "saved layer iid must be populated");
    }
    let saved_entities = saved_layers[1]["data"]["Entities"]
        .as_array()
        .expect("saved entity list");
    let saved_entity_iid = saved_entities[0]["iid"].as_str().expect("saved entity iid");
    assert!(!saved_entity_iid.is_empty());

    let reloaded = load_project(&project_file).expect("upgraded project reloads");
    assert_eq!(reloaded, loaded, "IIDs and counters stay stable on reload");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn version_one_inline_defs_load_and_convert_on_save() {
    let dir = temp_dir("v1_convert");
    let project_file = dir.join("project.mvproj");
    let project = sample_project();

    let v1 = ProjectFile {
        format: None,
        version: 1,
        name: "Legacy".to_string(),
        settings: project.settings.clone(),
        defs: Some(project.defs.clone()),
        def_refs: None,
        level_fields: Vec::new(),
        worlds: Vec::new(),
        next_entity_id: None,
        iid: Default::default(),
        iid_seed: 0,
        next_iid: None,
    };
    fs::write(
        &project_file,
        serde_json::to_string_pretty(&v1).expect("serialize v1"),
    )
    .expect("write v1 project");

    let loaded = load_project(&project_file).expect("v1 project loads");
    assert_eq!(loaded.defs, project.defs);
    assert_eq!(loaded.version, 4);

    save_project(&loaded, &project_file).expect("converting save succeeds");

    let raw = fs::read_to_string(&project_file).expect("read converted project");
    let value: serde_json::Value = serde_json::from_str(&raw).expect("parse converted project");
    assert_eq!(value["version"], 4);
    assert!(value.get("defs").is_none());
    assert!(value["def_refs"]["tilesets"].is_array());
    assert!(dir.join("tilesets/Dungeon.mvt").exists());

    let reloaded = load_project(&project_file).expect("converted project loads");
    assert_eq!(reloaded.defs, project.defs);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn missing_definition_file_error_names_the_file() {
    let dir = temp_dir("missing");
    let project_file = dir.join("project.mvproj");
    save_project(&sample_project(), &project_file).expect("save succeeds");

    let missing = dir.join("tilesets/Dungeon.mvt");
    fs::remove_file(&missing).expect("remove tileset file");

    match load_project(&project_file) {
        Err(IoError::Fs { path, .. }) => assert_eq!(path, missing),
        other => panic!("expected IoError::Fs for {missing:?}, got {other:?}"),
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn wrong_format_reports_a_corrupt_file() {
    let dir = temp_dir("wrong_format");
    let project_file = dir.join("project.mvproj");
    save_project(&sample_project(), &project_file).expect("save succeeds");

    fs::write(
        dir.join("entity.mve"),
        r#"{ "format": "mapveil.enum", "version": 1, "enums": [] }"#,
    )
    .expect("overwrite entity file");

    match load_project(&project_file) {
        Err(IoError::Corrupt { path, details }) => {
            assert_eq!(path, dir.join("entity.mve"));
            assert!(details.contains("mapveil.entity"), "details: {details}");
        }
        other => panic!("expected IoError::Corrupt, got {other:?}"),
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn id_mismatch_reports_the_definition_file() {
    let dir = temp_dir("id_mismatch");
    let project_file = dir.join("project.mvproj");
    save_project(&sample_project(), &project_file).expect("save succeeds");

    let tileset_file = dir.join("tilesets/Dungeon.mvt");
    let raw = fs::read_to_string(&tileset_file).expect("read mvt");
    fs::write(&tileset_file, raw.replace("\"id\": 7", "\"id\": 99")).expect("rewrite id");

    match load_project(&project_file) {
        Err(IoError::Corrupt { path, details }) => {
            assert_eq!(path, tileset_file);
            assert!(
                details.contains("expected tileset id 7"),
                "details: {details}"
            );
        }
        other => panic!("expected IoError::Corrupt, got {other:?}"),
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn world_biome_enum_and_level_biome_round_trip() {
    let dir = temp_dir("biome_round_trip");
    let project_file = dir.join("project.mvproj");
    let mut project = sample_project();
    let mut world = World::new(WorldId(2), "BiomeWorld");
    world.biome_enum_id = Some(EnumDefId(3));
    let mut level = Level::new(LevelId(4), "BiomeLevel", UVec2::new(64, 64));
    level.biome = Some("Tundra".to_string());
    world.levels.push(level);
    project.worlds.push(world);

    save_project(&project, &project_file).expect("save succeeds");
    let loaded = load_project(&project_file).expect("load succeeds");
    let loaded_world = loaded.world(WorldId(2)).expect("world loaded");
    assert_eq!(loaded_world.biome_enum_id, Some(EnumDefId(3)));
    assert_eq!(
        loaded_world
            .level(LevelId(4))
            .and_then(|l| l.biome.as_deref()),
        Some("Tundra")
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn save_prunes_orphans_but_never_images() {
    let dir = temp_dir("prune");
    let project_file = dir.join("project.mvproj");
    let mut project = sample_project();
    save_project(&project, &project_file).expect("first save");

    fs::write(dir.join("tilesets/Stale.mvt"), "{}").expect("write stale mvt");
    fs::write(dir.join("tilesets/keep.png"), b"png").expect("write png");

    project.defs.tilesets[0].name = "Cavern".to_string();
    save_project(&project, &project_file).expect("second save");

    assert!(!dir.join("tilesets/Stale.mvt").exists(), "orphan pruned");
    assert!(
        !dir.join("tilesets/Dungeon.mvt").exists(),
        "renamed def removes its old file"
    );
    assert!(
        dir.join("tilesets/Cavern.mvt").exists(),
        "renamed file written"
    );
    assert!(
        dir.join("tilesets/keep.png").exists(),
        "images are never pruned"
    );

    let loaded = load_project(&project_file).expect("load after rename");
    assert_eq!(loaded.defs.tilesets[0].name, "Cavern");

    let _ = fs::remove_dir_all(&dir);
}
