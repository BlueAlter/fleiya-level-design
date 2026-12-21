use egui::{Context, Pos2, Rect};
use glam::UVec2;
use mv_core::defs::{ImageCollectionDef, TilesetDef, TilesetImage};
use mv_core::id::TilesetDefId;
use mv_core::project::Project;
use mv_shell::features::editor::app_mode::AppMode;
use mv_shell::features::tileset::creation::{create_collection_image, CreateTilesetError};
use mv_shell::features::tileset::view::render_tileset_view;
use mv_shell::ShellApp;
use std::fs;
use std::path::PathBuf;

fn run_tileset_frame(app: &mut ShellApp) -> Vec<String> {
    let ctx = Context::default();
    mv_canvas::theme::install_fonts(&ctx);
    mv_canvas::theme::apply(&ctx, mv_canvas::theme::ThemeChoice::Dark);
    let raw = egui::RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 800.0))),
        ..Default::default()
    };
    // First frame initializes layout/areas; second frame positions and renders them.
    let mut first = ctx.run_ui(raw.clone(), |ui| {
        render_tileset_view(app, ui);
    });
    first.textures_delta.clear();
    let mut output = ctx.run_ui(raw, |ui| {
        render_tileset_view(app, ui);
    });
    output.textures_delta.clear();
    output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) => Some(text.galley.text().to_string()),
            _ => None,
        })
        .collect()
}

fn collection_project() -> Project {
    let mut project = Project::new("Collection View");
    let mut ts = TilesetDef::new_collection(TilesetDefId(1), "Props");
    ts.collection = Some(ImageCollectionDef {
        images: vec![TilesetImage {
            path: "assets/props/coin.png".into(),
            size: UVec2::new(8, 8),
        }],
    });
    project.defs.tilesets.push(ts);
    project
}

fn temp_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("mv_collection_view_{name}_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn collection_view_lists_images_and_reports_add_and_remove() {
    let mut app = ShellApp::new(collection_project());
    app.active_mode = AppMode::Tilesets;
    let texts = run_tileset_frame(&mut app);
    assert!(texts.iter().any(|t| t == "ADD IMAGE"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "coin.png"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "8x8"), "{texts:?}");
    assert!(
        !texts.iter().any(|t| t == "TOOL ATTRIBUTES"),
        "collection view must not show atlas sub-tabs"
    );
}

#[test]
fn collection_view_empty_state_is_shown() {
    let mut project = Project::new("Empty Collection");
    project
        .defs
        .tilesets
        .push(TilesetDef::new_collection(TilesetDefId(1), "Props"));
    let mut app = ShellApp::new(project);
    app.active_mode = AppMode::Tilesets;
    let texts = run_tileset_frame(&mut app);
    assert!(
        texts
            .iter()
            .any(|t| t == "No images yet. Use ADD IMAGE to add one."),
        "{texts:?}"
    );
}

#[test]
fn atlas_tileset_still_uses_the_atlas_view() {
    let mut project = Project::new("Atlas");
    project.defs.tilesets.push(TilesetDef::new(
        TilesetDefId(1),
        "Atlas",
        "assets/atlas.png",
        UVec2::splat(16),
    ));
    let mut app = ShellApp::new(project);
    app.active_mode = AppMode::Tilesets;
    let texts = run_tileset_frame(&mut app);
    assert!(!texts.iter().any(|t| t == "ADD IMAGE"), "{texts:?}");
}

#[test]
fn new_kind_modal_offers_both_kinds() {
    let mut app = ShellApp::new(collection_project());
    app.active_mode = AppMode::Tilesets;
    app.tileset_view_state.pending_new_kind_choice = true;
    let texts = run_tileset_frame(&mut app);
    assert!(texts.iter().any(|t| t == "New Tileset"), "{texts:?}");
    assert!(
        texts.iter().any(|t| t == "Choose the tileset kind."),
        "{texts:?}"
    );
    assert!(texts.iter().any(|t| t == "Tileset"), "{texts:?}");
    assert!(
        texts.iter().any(|t| t == "Collection of Images"),
        "{texts:?}"
    );
}

#[test]
fn create_collection_image_validates_and_returns_relative_size() {
    let root = temp_dir("validate");
    let asset = root.join("assets").join("coin.png");
    fs::create_dir_all(asset.parent().unwrap()).expect("assets dir");
    image::save_buffer(&asset, &[255; 12 * 7 * 4], 12, 7, image::ColorType::Rgba8)
        .expect("write png");

    let image = create_collection_image(&root, &asset).expect("valid png");
    assert_eq!(image.path, "assets/coin.png");
    assert_eq!(image.size, UVec2::new(12, 7));

    let outside_dir = temp_dir("outside_pick");
    let outside = outside_dir.join("outside.png");
    image::save_buffer(&outside, &[0; 4 * 4 * 4], 4, 4, image::ColorType::Rgba8)
        .expect("write outside png");
    assert_eq!(
        create_collection_image(&root, &outside),
        Err(CreateTilesetError::OutsideProject)
    );

    let not_png = root.join("notes.txt");
    fs::write(&not_png, b"hello").expect("write text");
    assert_eq!(
        create_collection_image(&root, &not_png),
        Err(CreateTilesetError::NotPng)
    );
}
