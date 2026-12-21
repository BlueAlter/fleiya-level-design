use egui::epaint::ClippedShape;
use egui::{vec2, Context, FullOutput, Pos2, RawInput, Rect, Shape};
use glam::UVec2;
use mv_core::defs::{EnumDef, EnumValueDef, TilesetDef};
use mv_core::id::{EnumDefId, TilesetDefId};
use mv_core::project::Project;
use mv_shell::features::editor::app_mode::AppMode;
use mv_shell::features::enums::view::render_enum_view;
use mv_shell::ShellApp;

const TOLERANCE: f32 = 0.5;

fn approx_eq(a: f32, b: f32) -> bool {
    (a - b).abs() <= TOLERANCE
}

fn collect_rects(shape: &Shape, out: &mut Vec<Rect>) {
    match shape {
        Shape::Rect(r) => out.push(r.rect),
        Shape::Vec(shapes) => {
            for s in shapes {
                collect_rects(s, out);
            }
        }
        _ => {}
    }
}

fn collect_from_output(shapes: &[ClippedShape], out: &mut Vec<Rect>) {
    for clipped in shapes {
        collect_rects(&clipped.shape, out);
    }
}

fn left_panel_width(output: &FullOutput, height: f32) -> f32 {
    let mut rects = Vec::new();
    collect_from_output(&output.shapes, &mut rects);
    rects
        .into_iter()
        .find(|r| approx_eq(r.min.x, 0.0) && approx_eq(r.min.y, 0.0) && approx_eq(r.max.y, height))
        .expect("left panel background rect not found")
        .width()
}

fn setup_app() -> ShellApp {
    let mut app = ShellApp::new(Project::new("Enum Panel Width Test"));
    app.active_mode = AppMode::Enums;

    app.project.defs.tilesets.push(TilesetDef {
        id: TilesetDefId(1),
        name: "Dungeon_16".to_string(),
        path: "assets/tiles/dungeon.png".to_string(),
        tile_size: UVec2::new(16, 16),
        spacing: 0,
        padding: 0,
        tags: Vec::new(),
        marking: mv_core::defs::TileMarking::EMPTY,
        custom_data: Default::default(),
        animations: Default::default(),
        collisions: Default::default(),
        collection: None,
    });

    for i in 1..=30 {
        app.enum_draft.push(EnumDef {
            id: EnumDefId(i),
            name: format!("VeryLongEnumerationDefinitionNameThatMustNotWidenTheLeftPanel_{i}"),
            tileset_id: Some(TilesetDefId(1)),
            tags: if i % 2 == 0 {
                vec!["A_VeryLongCategoryTagNameThatMustBeTruncated".to_string()]
            } else {
                vec!["Another_VeryLongCategoryTagNameThatMustBeTruncated".to_string()]
            },
            values: vec![EnumValueDef {
                id: "Common".to_string(),
                name: "Common Item".to_string(),
                color: [156, 163, 175, 255],
                tile: None,
            }],
        });
    }

    app.selected_enum_def = Some(EnumDefId(1));
    app.enum_draft_revision = 1;
    app.enum_saved_revision = 1;
    app
}

#[test]
fn enum_left_panel_stays_fixed_width_across_frames() {
    let mut app = setup_app();
    let ctx = Context::default();
    mv_canvas::theme::install_fonts(&ctx);
    mv_canvas::theme::apply(&ctx, mv_canvas::theme::ThemeChoice::Dark);

    let height = 500.0;
    let raw_input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366.0, height))),
        ..Default::default()
    };

    let mut initial_width = None;
    for frame in 0..5 {
        let mut output = ctx.run_ui(raw_input.clone(), |ui| {
            render_enum_view(&mut app, ui);
        });
        output.textures_delta.clear();

        let width = left_panel_width(&output, height);
        assert!(
            width <= 260.0,
            "enum left panel widened to {width} on frame {frame}; expected at most 260"
        );
        assert_eq!(
            *initial_width.get_or_insert(width),
            width,
            "enum left panel width changed on frame {frame}"
        );
    }
}
