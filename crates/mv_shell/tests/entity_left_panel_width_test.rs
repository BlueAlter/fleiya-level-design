use egui::epaint::ClippedShape;
use egui::{vec2, Context, FullOutput, Pos2, RawInput, Rect, Shape};
use glam::UVec2;
use mv_core::entity::EntityDef;
use mv_core::id::EntityDefId;
use mv_core::project::Project;
use mv_shell::features::editor::app_mode::AppMode;
use mv_shell::features::entities::view::render_entity_view;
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
        .filter(|r| {
            approx_eq(r.min.x, 0.0) && approx_eq(r.min.y, 0.0) && approx_eq(r.max.y, height)
        })
        .filter(|r| r.width() > 100.0 && r.width() < 600.0)
        .map(|r| r.width())
        .next()
        .expect("left panel background rect not found")
}

fn setup_app() -> ShellApp {
    let mut app = ShellApp::new(Project::new("Entity Panel Width Test"));
    app.active_mode = AppMode::Entities;

    for i in 1..=30 {
        app.project.defs.entities.push(EntityDef {
            id: EntityDefId(i),
            name: format!("VeryLongEntityDefinitionNameThatMustNotWidenTheLeftPanel_{i}"),
            size_px: UVec2::new(16, 16),
            tags: if i % 2 == 0 {
                vec!["A_VeryLongCategoryTagNameThatMustBeTruncated".to_string()]
            } else {
                vec!["Another_VeryLongCategoryTagNameThatMustBeTruncated".to_string()]
            },
            ..Default::default()
        });
    }

    app.selected_entity_def = Some(EntityDefId(1));
    app.entity_view_state.selected_entity_id = Some(EntityDefId(1));
    app
}

#[test]
fn entity_left_panel_stays_fixed_width_across_frames() {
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
            render_entity_view(&mut app, ui);
        });
        output.textures_delta.clear();

        let width = left_panel_width(&output, height);
        assert!(
            width <= 260.0,
            "entity left panel widened to {width} on frame {frame}; expected at most 260"
        );
        assert_eq!(
            *initial_width.get_or_insert(width),
            width,
            "entity left panel width changed on frame {frame}"
        );
    }
}
