use lc_core::{EntityDef, EntityDefId, EnumDef, EnumDefId, LayerDef, LayerDefId, LayerKind};
use lc_core::{Project, TilesetDef, TilesetDefId};
use lc_io::format::ProjectFile;
use lc_io::{load_project, save_project, IoError};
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
    assert_eq!(value["version"], 2);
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
    assert_eq!(loaded.version, 2);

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
        worlds: Vec::new(),
        next_entity_id: None,
    };
    fs::write(
        &project_file,
        serde_json::to_string_pretty(&v1).expect("serialize v1"),
    )
    .expect("write v1 project");

    let loaded = load_project(&project_file).expect("v1 project loads");
    assert_eq!(loaded.defs, project.defs);
    assert_eq!(loaded.version, 1);

    save_project(&loaded, &project_file).expect("converting save succeeds");

    let raw = fs::read_to_string(&project_file).expect("read converted project");
    let value: serde_json::Value = serde_json::from_str(&raw).expect("parse converted project");
    assert_eq!(value["version"], 2);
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
