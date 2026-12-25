//! Behavioral and headless interaction tests for the Layers Workspace (`AppMode::Layers`).

use egui::{vec2, Context, Pos2, RawInput, Rect};
use glam::UVec2;
use mv_canvas::theme::{self, ThemeChoice};
use mv_core::defs::{IntGridValueDef, LayerDef, TilesetDef};
use mv_core::grid::Grid;
use mv_core::id::{LayerDefId, LevelId, TilesetDefId, WorldId};
use mv_core::layer::{LayerData, LayerInstance, LayerKind};
use mv_core::level::Level;
use mv_core::project::Project;
use mv_core::world::World;
use mv_feature_layers::{RemoveLayerDefCommand, ReorderLayerDefsCommand, UpdateLayerDefCommand};
use mv_shell::features::editor::app_mode::AppMode;
use mv_shell::features::layers::left_panel::create_new_layer_def;
use mv_shell::features::layers::view::{
    render_layer_view, AUTO_TILE_SUB_TAB, DOCUMENT_SUB_TAB, LAYER_DEF_SUB_TAB,
};
use mv_shell::ShellApp;

fn make_layer_app() -> ShellApp {
    let mut project = Project::new("Layers Workspace Test");
    project.defs.tilesets.push(TilesetDef {
        id: TilesetDefId(1),
        name: "Terrain".to_string(),
        path: "assets/terrain.png".to_string(),
        tile_size: UVec2::new(16, 16),
        spacing: 0,
        padding: 0,
        tags: Vec::new(),
        marking: Default::default(),
        custom_data: Default::default(),
        animations: Default::default(),
        collisions: Default::default(),
        collection: None,
    });

    project.defs.layers.push(LayerDef {
        id: LayerDefId::new(1),
        name: "Collisions".to_string(),
        kind: LayerKind::IntGrid,
        grid_size: UVec2::new(16, 16),
        tileset_id: None,
        int_grid_values: vec![
            IntGridValueDef {
                value: 1,
                name: "Solid".to_string(),
                color: [220, 60, 60, 255],
                ..Default::default()
            },
            IntGridValueDef {
                value: 2,
                name: "Water".to_string(),
                color: [60, 140, 240, 255],
                ..Default::default()
            },
        ],
        ..Default::default()
    });
    project.defs.layers.push(LayerDef {
        id: LayerDefId::new(2),
        name: "GroundTiles".to_string(),
        kind: LayerKind::Tiles,
        grid_size: UVec2::new(16, 16),
        tileset_id: Some(TilesetDefId(1)),
        int_grid_values: Vec::new(),
        ..Default::default()
    });
    project.defs.layers.push(LayerDef {
        id: LayerDefId::new(3),
        name: "Actors".to_string(),
        kind: LayerKind::Entities,
        grid_size: UVec2::new(16, 16),
        tileset_id: None,
        int_grid_values: Vec::new(),
        ..Default::default()
    });

    let mut world = World::new(WorldId::new(1), "Main");
    let mut level = Level::new(LevelId::new(1), "Level_0", UVec2::new(256, 256));
    let mut int_grid = Grid::new(16, 16, 0);
    let _ = int_grid.set(0, 0, 1);
    level.layers.push(LayerInstance::new(
        LayerDefId::new(1),
        LayerData::IntGrid(int_grid),
    ));
    level.layers.push(LayerInstance::new(
        LayerDefId::new(2),
        LayerData::Tiles(Grid::new(16, 16, None)),
    ));
    level.layers.push(LayerInstance::new(
        LayerDefId::new(3),
        LayerData::Entities(Vec::new()),
    ));
    world.levels.push(level);
    project.worlds.push(world);

    let mut app = ShellApp::new(project);
    app.active_mode = AppMode::Layers;
    app.layer_view_state.select_layer(LayerDefId::new(1));
    app
}

fn run_layer_frame(app: &mut ShellApp) -> egui::FullOutput {
    let ctx = Context::default();
    theme::install_fonts(&ctx);
    theme::apply(&ctx, ThemeChoice::Dark);
    let raw_input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0))),
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw_input, |ui| {
        render_layer_view(app, ui);
    });
    out.textures_delta.clear();
    out
}

#[test]
fn empty_project_renders_empty_state_and_creates_layer_with_undo() {
    let mut app = ShellApp::new(Project::new("Empty Layers Test"));
    app.active_mode = AppMode::Layers;

    let _out = run_layer_frame(&mut app);
    assert!(app.project.defs.layers.is_empty());
    assert_eq!(app.layer_view_state.selected_layer_id, None);

    let new_id = create_new_layer_def(&mut app);
    app.process_commands_and_events();
    assert_eq!(app.project.defs.layers.len(), 1);
    assert_eq!(app.layer_view_state.selected_layer_id, Some(new_id));

    app.undo();
    assert!(app.project.defs.layers.is_empty());
}

#[test]
fn layer_workspace_sub_tabs_render_cleanly_without_mutating_project() {
    let mut app = make_layer_app();
    let baseline = app.project.clone();

    app.layer_view_state.active_sub_tab = LAYER_DEF_SUB_TAB;
    let _out_def = run_layer_frame(&mut app);
    assert_eq!(app.project, baseline);
    assert!(app.pending_commands.is_empty());

    app.layer_view_state.active_sub_tab = AUTO_TILE_SUB_TAB;
    let _out_auto = run_layer_frame(&mut app);
    assert_eq!(app.project, baseline);
    assert!(app.pending_commands.is_empty());

    app.layer_view_state.active_sub_tab = DOCUMENT_SUB_TAB;
    let _out_doc = run_layer_frame(&mut app);
    assert_eq!(app.project, baseline);
    assert!(app.pending_commands.is_empty());
}

#[test]
fn layer_workspace_handles_all_four_layer_kinds_and_narrow_width() {
    let mut app = make_layer_app();
    app.project.defs.layers.push(LayerDef {
        id: LayerDefId::new(4),
        name: "AutoDecor".to_string(),
        kind: LayerKind::Auto,
        grid_size: UVec2::new(16, 16),
        tileset_id: Some(TilesetDefId(1)),
        int_grid_values: Vec::new(),
        ..Default::default()
    });

    for id in 1..=4 {
        app.layer_view_state.select_layer(LayerDefId::new(id));
        let _out = run_layer_frame(&mut app);
    }

    // Narrow viewport (< 760px) stacks vertically without panic
    let ctx = Context::default();
    theme::install_fonts(&ctx);
    theme::apply(&ctx, ThemeChoice::Dark);
    let raw_input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(720.0, 768.0))),
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw_input, |ui| {
        render_layer_view(&mut app, ui);
    });
    out.textures_delta.clear();
}

#[test]
fn layer_reorder_update_and_cascade_delete_roundtrip() {
    let mut app = make_layer_app();

    // Reorder [3, 1, 2]
    app.execute_command(Box::new(ReorderLayerDefsCommand::new(vec![
        LayerDefId::new(3),
        LayerDefId::new(1),
        LayerDefId::new(2),
    ])));
    app.process_commands_and_events();
    assert_eq!(
        app.project
            .defs
            .layers
            .iter()
            .map(|l| l.id)
            .collect::<Vec<_>>(),
        vec![LayerDefId::new(3), LayerDefId::new(1), LayerDefId::new(2)]
    );

    // Update grid_size and IntGrid values
    let mut updated = app.project.defs.layer(LayerDefId::new(1)).unwrap().clone();
    updated.grid_size = UVec2::new(32, 32);
    updated.int_grid_values.push(IntGridValueDef {
        value: 3,
        name: "Hazard".to_string(),
        color: [250, 200, 40, 255],
        ..Default::default()
    });
    app.execute_command(Box::new(UpdateLayerDefCommand::with_stroke(updated, 1)));
    app.process_commands_and_events();
    assert_eq!(
        app.project
            .defs
            .layer(LayerDefId::new(1))
            .unwrap()
            .grid_size,
        UVec2::new(32, 32)
    );
    assert_eq!(
        app.project
            .defs
            .layer(LayerDefId::new(1))
            .unwrap()
            .int_grid_values
            .len(),
        3
    );

    // Cascade delete restores cleanly on undo
    app.execute_command(Box::new(RemoveLayerDefCommand::new(LayerDefId::new(1))));
    app.process_commands_and_events();
    assert!(app.project.defs.layer(LayerDefId::new(1)).is_none());

    app.undo();
    assert!(app.project.defs.layer(LayerDefId::new(1)).is_some());
}

#[test]
fn auto_tile_tab_is_strictly_uninteractable_for_non_auto_rule_layers_except_tab_switching() {
    use egui::{Event, PointerButton};

    let mut app = make_layer_app();
    // Layer 1 = IntGrid without tileset (not auto), Layer 2 = Tiles, Layer 3 = Entities
    for id in [LayerDefId::new(1), LayerDefId::new(2), LayerDefId::new(3)] {
        app.layer_view_state.select_layer(id);
        app.layer_view_state.active_sub_tab = AUTO_TILE_SUB_TAB;
        let baseline = app.project.clone();

        let ctx = Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, ThemeChoice::Dark);

        // Probe clicks across the AUTO TILE workspace body (toolbar, columns, sandbox)
        for probe in [
            Pos2::new(1280.0, 128.0),
            Pos2::new(600.0, 260.0),
            Pos2::new(620.0, 320.0),
            Pos2::new(1220.0, 420.0),
        ] {
            let press = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0))),
                events: vec![
                    Event::PointerMoved(probe),
                    Event::PointerButton {
                        pos: probe,
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers: Default::default(),
                    },
                ],
                ..Default::default()
            };
            let mut o1 = ctx.run_ui(press, |ui| render_layer_view(&mut app, ui));
            o1.textures_delta.clear();

            let release = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0))),
                events: vec![Event::PointerButton {
                    pos: probe,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Default::default(),
                }],
                ..Default::default()
            };
            let mut o2 = ctx.run_ui(release, |ui| render_layer_view(&mut app, ui));
            o2.textures_delta.clear();
            app.process_commands_and_events();
        }

        assert_eq!(
            app.project, baseline,
            "AUTO TILE body must remain completely uninteractable for layer {id:?}"
        );
        assert_eq!(
            app.layer_view_state.center_auto_mode,
            mv_shell::features::layers::state::CenterAutoMode::RuleEditor
        );
        assert!(app.layer_view_state.auto_tile_picker.is_none());

        // Switching tabs via the top sub_tabs strip MUST still work!
        let mut out = run_layer_frame(&mut app);
        let tab_rect = out
            .shapes
            .iter()
            .find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == "LAYERS DEF" => {
                    Some(t.galley.rect.translate(t.pos.to_vec2()))
                }
                _ => None,
            })
            .expect("LAYERS DEF tab label must be rendered");
        out.textures_delta.clear();

        let tab_pos = tab_rect.center();
        let mut o_down = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0))),
                events: vec![
                    Event::PointerMoved(tab_pos),
                    Event::PointerButton {
                        pos: tab_pos,
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers: Default::default(),
                    },
                ],
                ..Default::default()
            },
            |ui| render_layer_view(&mut app, ui),
        );
        o_down.textures_delta.clear();
        let mut o_up = ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0))),
                events: vec![Event::PointerButton {
                    pos: tab_pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Default::default(),
                }],
                ..Default::default()
            },
            |ui| render_layer_view(&mut app, ui),
        );
        o_up.textures_delta.clear();
        assert_eq!(
            app.layer_view_state.active_sub_tab, LAYER_DEF_SUB_TAB,
            "User must still be able to switch tabs away from locked AUTO TILE"
        );
    }
}

#[test]
fn auto_tile_tab_renders_interactive_rules_and_sidebar_groups_by_tag() {
    use mv_core::auto_rules::{AutoLayerRuleDef, AutoLayerRuleGroup, AutoTileRect};
    use mv_core::id::{AutoRuleGroupId, AutoRuleId};

    let mut app = make_layer_app();
    // Add tags so left panel exercises collapsible tag grouping
    if let Some(l1) = app.project.defs.layer_mut(LayerDefId::new(1)) {
        l1.tags = vec!["Tundra".to_string()];
        l1.tileset_id = Some(TilesetDefId(1)); // IntGrid + Tileset -> uses_auto_rules() == true!
        let mut r = AutoLayerRuleDef::new(AutoRuleId(1));
        r.set_pattern_at(1, 1, 1);
        r.tile_rects.push(AutoTileRect::single(4));
        let mut g = AutoLayerRuleGroup::new(AutoRuleGroupId(1), "SnowEdges");
        g.rules.push(r);
        l1.auto_rule_groups.push(g);
    }
    if let Some(l2) = app.project.defs.layer_mut(LayerDefId::new(2)) {
        l2.tags = vec!["Desert".to_string()];
    }

    app.layer_view_state.select_layer(LayerDefId::new(1));
    app.layer_view_state.active_sub_tab = AUTO_TILE_SUB_TAB;
    let out = run_layer_frame(&mut app);

    let mut labels = Vec::new();
    for cs in &out.shapes {
        if let egui::Shape::Text(t) = &cs.shape {
            labels.push(t.galley.text().to_string());
        }
    }
    assert!(labels.iter().any(|s| s.contains("SnowEdges")));
    assert!(labels.iter().any(|s| s == "Individual tiles"));
    assert!(labels.iter().any(|s| s.eq_ignore_ascii_case("Preview")));
    assert!(labels.iter().any(|s| s == "INTGRID VALUE"));

    // Verify layer sidebar groups by tag in LAYERS DEF tab
    app.layer_view_state.active_sub_tab = LAYER_DEF_SUB_TAB;
    let out_def = run_layer_frame(&mut app);
    let def_labels: Vec<String> = out_def
        .shapes
        .iter()
        .filter_map(|cs| match &cs.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect();
    assert!(def_labels
        .iter()
        .any(|s| s == "TUNDRA" || s.contains("TUNDRA")));
    assert!(def_labels
        .iter()
        .any(|s| s == "DESERT" || s.contains("DESERT")));
}

#[test]
fn center_rules_assistant_renders_and_creates_rules_with_undo() {
    use mv_shell::features::layers::state::CenterAutoMode;

    let mut app = make_layer_app();
    if let Some(l1) = app.project.defs.layer_mut(LayerDefId::new(1)) {
        l1.tileset_id = Some(TilesetDefId(1));
    }

    app.layer_view_state.select_layer(LayerDefId::new(1));
    app.layer_view_state.active_sub_tab = AUTO_TILE_SUB_TAB;
    app.layer_view_state.center_auto_mode = CenterAutoMode::RulesAssistant;

    let ctx = Context::default();
    theme::install_fonts(&ctx);
    theme::apply(&ctx, ThemeChoice::Dark);
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0));
    let mut out = ctx.run_ui(
        RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ui| render_layer_view(&mut app, ui),
    );
    out.textures_delta.clear();
    // Second frame completes anchored Window sizing/titlebar pass
    out = ctx.run_ui(
        RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ui| render_layer_view(&mut app, ui),
    );
    out.textures_delta.clear();

    let labels: Vec<String> = out
        .shapes
        .iter()
        .filter_map(|cs| match &cs.shape {
            egui::Shape::Text(t) => Some(t.galley.text().to_string()),
            _ => None,
        })
        .collect();
    assert!(labels.iter().any(|s| s == "AUTO-LAYER RULES ASSISTANT"));
    assert!(labels.iter().any(|s| s == "1. INTGRID VALUES"));
    assert!(labels.iter().any(|s| s == "2. GROUP OF RULES NAME"));
    assert!(labels.iter().any(|s| s == "3. AUTO-RENDERED TILES"));
    assert!(labels.iter().any(|s| s == "4. OPTIONS"));
    assert!(labels.iter().any(|s| s.contains("TILESET ATLAS:")));
}

#[test]
fn assistant_dialog_size_never_auto_stretches_when_content_changes() {
    use mv_shell::features::layers::state::CenterAutoMode;

    let mut app = make_layer_app();
    if let Some(l1) = app.project.defs.layer_mut(LayerDefId::new(1)) {
        l1.tileset_id = Some(TilesetDefId(1));
    }
    app.layer_view_state.select_layer(LayerDefId::new(1));
    app.layer_view_state.active_sub_tab = AUTO_TILE_SUB_TAB;
    app.layer_view_state.center_auto_mode = CenterAutoMode::RulesAssistant;

    let find_dialog_rect = |shapes: &[egui::epaint::ClippedShape]| -> Rect {
        let mut bounds = Rect::NOTHING;
        for cs in shapes {
            if let egui::Shape::Rect(r) = &cs.shape {
                if r.rect.width() >= 600.0 && r.rect.height() >= 450.0 && r.rect.width() < 1200.0 {
                    bounds = bounds.union(r.rect);
                }
            }
        }
        bounds
    };

    let out1 = run_layer_frame(&mut app);
    let rect1 = find_dialog_rect(&out1.shapes);
    assert!(rect1.width() > 600.0 && rect1.height() > 450.0);

    // Mutate assistant with a very long group name and active slot
    app.layer_view_state.assistant.group_name = "VeryLongGroupName_".repeat(12);
    app.layer_view_state.assistant.selected_slot_idx = Some(7);

    let out2 = run_layer_frame(&mut app);
    let rect2 = find_dialog_rect(&out2.shapes);
    assert!(
        (rect2.width() - rect1.width()).abs() < 1.5
            && (rect2.height() - rect1.height()).abs() < 1.5,
        "Assistant dialog must stay fixed-size instead of auto-stretching: before={rect1:?}, after={rect2:?}"
    );
}

#[test]
fn biome_combobox_works_with_project_enum_without_entity_fields() {
    use egui::{Event, PointerButton};
    use mv_core::defs::{EnumDef, EnumValueDef};
    use mv_core::id::EnumDefId;

    let mut app = make_layer_app();
    let mut biome_enum = EnumDef::new(EnumDefId(77), "WorldBiomes");
    biome_enum.values.push(EnumValueDef {
        id: "Tundra".to_string(),
        name: "Tundra".to_string(),
        color: [120, 180, 240, 255],
        tile: None,
    });
    app.project.defs.enums.push(biome_enum);
    assert!(app.project.defs.entities.is_empty());

    app.layer_view_state.select_layer(LayerDefId::new(1));
    app.layer_view_state.collapse_settings = true;
    app.layer_view_state.collapse_visual = true;
    app.layer_view_state.collapse_kind_config = false;
    app.layer_view_state.active_sub_tab = 0;

    let ctx = Context::default();
    theme::install_fonts(&ctx);
    theme::apply(&ctx, ThemeChoice::Dark);
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0));

    let mut out = ctx.run_ui(
        RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ui| render_layer_view(&mut app, ui),
    );
    out.textures_delta.clear();

    let combo_rect = out
        .shapes
        .iter()
        .find_map(|cs| match &cs.shape {
            egui::Shape::Text(t) if t.galley.text() == "No biome enum" => {
                Some(t.galley.rect.translate(t.pos.to_vec2()))
            }
            _ => None,
        })
        .expect("Biome ComboBox must render in LAYERS DEF");

    let click_pos = combo_rect.center();
    for pressed in [true, false] {
        let mut o = ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                events: vec![
                    Event::PointerMoved(click_pos),
                    Event::PointerButton {
                        pos: click_pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
                ..Default::default()
            },
            |ui| render_layer_view(&mut app, ui),
        );
        o.textures_delta.clear();
    }

    let opened = ctx.run_ui(
        RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ui| render_layer_view(&mut app, ui),
    );
    let has_enum_option = opened.shapes.iter().any(|cs| {
        matches!(
            &cs.shape,
            egui::Shape::Text(t) if t.galley.text() == "WorldBiomes"
        )
    });
    assert!(
        has_enum_option,
        "Clicking enabled Biome ComboBox must reveal project Enum 'WorldBiomes' even without Entity fields"
    );
}

#[test]
fn biome_combobox_lists_only_project_enums() {
    use egui::{Event, PointerButton};
    use mv_core::defs::{EntityDef, EnumDef, EnumValueDef};
    use mv_core::fields::{FieldDef, FieldType};
    use mv_core::id::{EntityDefId, EnumDefId};

    let mut app = make_layer_app();
    let mut biome_enum = EnumDef::new(EnumDefId(77), "WorldBiomes");
    biome_enum.values.push(EnumValueDef {
        id: "Tundra".to_string(),
        name: "Tundra".to_string(),
        color: [120, 180, 240, 255],
        tile: None,
    });
    app.project.defs.enums.push(biome_enum);
    let mut hero = EntityDef::new(EntityDefId(5), "Hero");
    hero.fields
        .push(FieldDef::new("HeroClass", FieldType::Enum(EnumDefId(77))));
    app.project.defs.entities.push(hero);

    app.layer_view_state.select_layer(LayerDefId::new(1));
    app.layer_view_state.collapse_settings = true;
    app.layer_view_state.collapse_visual = true;
    app.layer_view_state.collapse_kind_config = false;
    app.layer_view_state.active_sub_tab = 0;

    let ctx = Context::default();
    theme::install_fonts(&ctx);
    theme::apply(&ctx, ThemeChoice::Dark);
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0));

    let mut out = ctx.run_ui(
        RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ui| render_layer_view(&mut app, ui),
    );
    out.textures_delta.clear();

    let combo_rect = out
        .shapes
        .iter()
        .find_map(|cs| match &cs.shape {
            egui::Shape::Text(t) if t.galley.text() == "No biome enum" => {
                Some(t.galley.rect.translate(t.pos.to_vec2()))
            }
            _ => None,
        })
        .expect("Biome ComboBox must render in LAYERS DEF");

    let click_pos = combo_rect.center();
    for pressed in [true, false] {
        let mut o = ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                events: vec![
                    Event::PointerMoved(click_pos),
                    Event::PointerButton {
                        pos: click_pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Default::default(),
                    },
                ],
                ..Default::default()
            },
            |ui| render_layer_view(&mut app, ui),
        );
        o.textures_delta.clear();
    }

    let opened = ctx.run_ui(
        RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        },
        |ui| render_layer_view(&mut app, ui),
    );
    let texts: Vec<&str> = opened
        .shapes
        .iter()
        .filter_map(|cs| match &cs.shape {
            egui::Shape::Text(t) => Some(t.galley.text()),
            _ => None,
        })
        .collect();
    assert!(
        texts.contains(&"WorldBiomes"),
        "project enum must be listed"
    );
    assert!(
        !texts.contains(&"Hero.HeroClass"),
        "entity enum fields must not be listed in the biome picker"
    );
}

#[test]
fn output_preview_shows_add_button_and_keeps_center_width_fixed_for_many_tiles() {
    use mv_core::auto_rules::{AutoLayerRuleDef, AutoLayerRuleGroup, AutoTileRect};
    use mv_core::id::{AutoRuleGroupId, AutoRuleId};

    let mut app = make_layer_app();
    if let Some(l1) = app.project.defs.layer_mut(LayerDefId::new(1)) {
        l1.tileset_id = Some(TilesetDefId(1));
        let mut grp = AutoLayerRuleGroup::new(AutoRuleGroupId(1), "G1");
        let mut rule = AutoLayerRuleDef::new(AutoRuleId(1));
        rule.resize_pattern(7);
        for tid in 0..24u32 {
            rule.tile_rects
                .push(AutoTileRect::single_in_tileset(tid, TilesetDefId(1)));
        }
        grp.rules.push(rule);
        l1.auto_rule_groups.push(grp);
    }

    app.layer_view_state.select_layer(LayerDefId::new(1));
    app.layer_view_state.active_sub_tab = AUTO_TILE_SUB_TAB;
    app.layer_view_state.selected_group_id = Some(AutoRuleGroupId(1));
    app.layer_view_state.selected_rule_id = Some(AutoRuleId(1));

    let out = run_layer_frame(&mut app);
    let mut has_plus = false;
    let mut max_text_x = 0.0f32;
    for cs in &out.shapes {
        if let egui::Shape::Text(t) = &cs.shape {
            if t.galley.text() == "+" {
                has_plus = true;
            }
            max_text_x = max_text_x.max(t.pos.x + t.galley.size().x);
        }
    }
    assert!(
        has_plus,
        "Output preview must render explicit '+' Add Tile button"
    );
    assert!(
        max_text_x <= 1366.0,
        "Adding 24 output tiles must scroll horizontally inside fixed bounds instead of stretching past screen width (max_x={max_text_x})"
    );
}

#[test]
fn auto_tile_dock_layout_allows_scoped_move_and_rejects_cross_workspace() {
    use mv_shell::features::layers::state::{LayerViewState, AUTO_PANEL_RULES};
    use mv_shell::shared::ui::workspace_dock::WorkspaceDockSlot;
    use mv_ui_api::view::{PanelId, PanelWorkspaceScope};

    let mut state = LayerViewState::default();
    let rules_id = PanelId::new(AUTO_PANEL_RULES);
    assert!(state.auto_dock_layout.move_panel_scoped(
        PanelWorkspaceScope::AutoTile,
        &rules_id,
        WorkspaceDockSlot::Bottom,
        0
    ));
    assert_eq!(
        state.auto_dock_layout.slot_of(&rules_id),
        Some(WorkspaceDockSlot::Bottom)
    );
    assert!(!state.auto_dock_layout.move_panel_scoped(
        PanelWorkspaceScope::LevelEditor,
        &rules_id,
        WorkspaceDockSlot::RightTop,
        0
    ));
    assert_eq!(
        state.auto_dock_layout.slot_of(&rules_id),
        Some(WorkspaceDockSlot::Bottom)
    );
}

struct AutoTileHarness {
    ctx: Context,
}

impl AutoTileHarness {
    fn new() -> Self {
        let ctx = Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, ThemeChoice::Dark);
        Self { ctx }
    }

    fn frame(&mut self, app: &mut ShellApp, events: Vec<egui::Event>) -> egui::FullOutput {
        let raw_input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0))),
            events,
            ..Default::default()
        };
        let mut out = self.ctx.run_ui(raw_input, |ui| render_layer_view(app, ui));
        out.textures_delta.clear();
        out
    }

    fn render(&mut self, app: &mut ShellApp) -> egui::FullOutput {
        self.frame(app, Vec::new())
    }

    fn click(
        &mut self,
        app: &mut ShellApp,
        pos: Pos2,
        button: egui::PointerButton,
    ) -> egui::FullOutput {
        let modifiers = egui::Modifiers::NONE;
        let _ = self.frame(
            app,
            vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    modifiers,
                },
            ],
        );
        self.frame(
            app,
            vec![egui::Event::PointerButton {
                pos,
                button,
                pressed: false,
                modifiers,
            }],
        )
    }
}

fn find_text_rect(out: &egui::FullOutput, needle: &str) -> Option<Rect> {
    fn walk(shape: &egui::Shape, needle: &str, contains: bool) -> Option<Rect> {
        match shape {
            egui::Shape::Text(t)
                if if contains {
                    t.galley.text().contains(needle)
                } else {
                    t.galley.text() == needle
                } =>
            {
                Some(t.galley.rect.translate(t.pos.to_vec2()))
            }
            egui::Shape::Vec(v) => v.iter().find_map(|s| walk(s, needle, contains)),
            _ => None,
        }
    }
    out.shapes
        .iter()
        .find_map(|cs| walk(&cs.shape, needle, false))
}

fn find_text_rect_containing(out: &egui::FullOutput, needle: &str) -> Option<Rect> {
    fn walk(shape: &egui::Shape, needle: &str) -> Option<Rect> {
        match shape {
            egui::Shape::Text(t) if t.galley.text().contains(needle) => {
                Some(t.galley.rect.translate(t.pos.to_vec2()))
            }
            egui::Shape::Vec(v) => v.iter().find_map(|s| walk(s, needle)),
            _ => None,
        }
    }
    out.shapes.iter().find_map(|cs| walk(&cs.shape, needle))
}

fn push_auto_int_grid_layer(app: &mut ShellApp, id: LayerDefId, name: &str) {
    app.project.defs.layers.push(LayerDef {
        id,
        name: name.to_string(),
        kind: LayerKind::IntGrid,
        grid_size: glam::UVec2::new(16, 16),
        tileset_id: Some(TilesetDefId(1)),
        int_grid_values: vec![IntGridValueDef {
            value: 1,
            name: "Solid".to_string(),
            color: [220, 60, 60, 255],
            ..Default::default()
        }],
        ..Default::default()
    });
}

#[test]
fn exclude_empty_panel_context_menu_pastes_into_another_layer() {
    use egui::PointerButton;
    use mv_core::auto_rules::ExcludeTileDef;
    use mv_core::layer::TileRef;

    let mut app = make_layer_app();
    push_auto_int_grid_layer(&mut app, LayerDefId::new(4), "OtherAuto");
    let source = ExcludeTileDef {
        uid: 3,
        name: "Water".to_string(),
        color: None,
        tiles: vec![TileRef::new(TilesetDefId(1), 7)],
    };
    app.layer_view_state.copied_exclude_tile = Some(source.clone());
    app.layer_view_state.select_layer(LayerDefId::new(4));
    app.layer_view_state.active_sub_tab = AUTO_TILE_SUB_TAB;

    let mut h = AutoTileHarness::new();
    let out = h.render(&mut app);
    let empty_msg = find_text_rect_containing(&out, "No exclude tiles")
        .expect("empty exclude panel message must render");

    let _ = h.click(&mut app, empty_msg.center(), PointerButton::Secondary);
    let menu = h.render(&mut app);
    let paste = find_text_rect(&menu, "Paste Exclude Tile")
        .expect("empty exclude panel must show Paste Exclude Tile");
    h.click(&mut app, paste.center(), PointerButton::Primary);
    app.process_commands_and_events();

    let target = app
        .project
        .defs
        .layer(LayerDefId::new(4))
        .expect("target auto layer must exist");
    assert_eq!(target.exclude_tiles.len(), 1);
    let pasted = &target.exclude_tiles[0];
    assert_eq!(
        pasted.uid, 1,
        "paste in target layer must allocate a fresh UID"
    );
    assert_eq!(pasted.name, "Water Copy");
    assert_eq!(pasted.tiles, source.tiles);
}

#[test]
fn exclude_rename_from_context_menu_commits_inline_name() {
    use egui::{Key, Modifiers, PointerButton};
    use mv_core::auto_rules::ExcludeTileDef;

    let mut app = make_layer_app();
    if let Some(layer) = app.project.defs.layer_mut(LayerDefId::new(1)) {
        layer.tileset_id = Some(TilesetDefId(1));
        layer.exclude_tiles.push(ExcludeTileDef::new(1, "Water"));
    }
    app.layer_view_state.select_layer(LayerDefId::new(1));
    app.layer_view_state.active_sub_tab = AUTO_TILE_SUB_TAB;

    let mut h = AutoTileHarness::new();
    let out = h.render(&mut app);
    let name_rect = find_text_rect(&out, "Water").expect("exclude name label must render");

    let _ = h.click(&mut app, name_rect.center(), PointerButton::Secondary);
    let menu = h.render(&mut app);
    let rename = find_text_rect(&menu, "Rename").expect("exclude context menu must have Rename");
    h.click(&mut app, rename.center(), PointerButton::Primary);
    let editing = h.render(&mut app);
    assert_eq!(app.layer_view_state.renaming_exclude_uid, Some(1));
    assert!(
        find_text_rect(&editing, "Water").is_some(),
        "inline rename editor must display the current name"
    );

    app.layer_view_state.exclude_rename_buf = "Lava".to_string();
    let _ = h.frame(
        &mut app,
        vec![egui::Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
    );
    app.process_commands_and_events();

    let layer = app.project.defs.layer(LayerDefId::new(1)).unwrap();
    assert_eq!(layer.exclude_tiles[0].name, "Lava");
    assert_eq!(app.layer_view_state.renaming_exclude_uid, None);
}

#[test]
fn rule_context_menu_pastes_rule_into_group_and_group_pastes_into_other_layer() {
    use egui::PointerButton;
    use mv_core::auto_rules::{AutoLayerRuleDef, AutoLayerRuleGroup, AutoTileRect};
    use mv_core::id::{AutoRuleGroupId, AutoRuleId};

    let mut app = make_layer_app();
    push_auto_int_grid_layer(&mut app, LayerDefId::new(4), "OtherAuto");
    if let Some(layer) = app.project.defs.layer_mut(LayerDefId::new(1)) {
        layer.tileset_id = Some(TilesetDefId(1));
        let mut rule = AutoLayerRuleDef::new(AutoRuleId(1));
        rule.set_pattern_at(1, 1, 1);
        rule.tile_rects.push(AutoTileRect::single(4));
        let mut group = AutoLayerRuleGroup::new(AutoRuleGroupId(1), "Walls");
        group.rules.push(rule);
        layer.auto_rule_groups.push(group);
    }
    app.layer_view_state.select_layer(LayerDefId::new(1));
    app.layer_view_state.active_sub_tab = AUTO_TILE_SUB_TAB;

    let mut h = AutoTileHarness::new();
    let out = h.render(&mut app);
    let rule_summary =
        find_text_rect(&out, "Single • 1 tile").expect("rule list item summary must render");
    let _ = h.click(&mut app, rule_summary.center(), PointerButton::Secondary);
    let rule_menu = h.render(&mut app);
    let copy_rule = find_text_rect(&rule_menu, "Copy Rule")
        .expect("right-clicking a rule list item must open its menu");
    h.click(&mut app, copy_rule.center(), PointerButton::Primary);
    let _ = h.render(&mut app);
    assert!(app.layer_view_state.copied_rule.is_some());

    let out = h.render(&mut app);
    let group_name = find_text_rect(&out, "Walls").expect("group name must render");
    let _ = h.click(&mut app, group_name.center(), PointerButton::Secondary);
    let group_menu = h.render(&mut app);
    let paste_rule = find_text_rect(&group_menu, "Paste Rule")
        .expect("group context menu must offer Paste Rule");
    h.click(&mut app, paste_rule.center(), PointerButton::Primary);
    app.process_commands_and_events();

    let group = app
        .project
        .defs
        .layer(LayerDefId::new(1))
        .and_then(|l| l.rule_group(AutoRuleGroupId(1)))
        .expect("source group must remain");
    assert_eq!(group.rules.len(), 2);
    assert_eq!(group.rules[1].id, AutoRuleId(2));

    let out = h.render(&mut app);
    let group_name = find_text_rect(&out, "Walls").expect("group name must render");
    let _ = h.click(&mut app, group_name.center(), PointerButton::Secondary);
    let group_menu = h.render(&mut app);
    let copy_group = find_text_rect(&group_menu, "Copy Group")
        .expect("group context menu must offer Copy Group");
    h.click(&mut app, copy_group.center(), PointerButton::Primary);
    let _ = h.render(&mut app);
    assert!(app.layer_view_state.copied_rule_group.is_some());

    app.layer_view_state.select_layer(LayerDefId::new(4));
    let out = h.render(&mut app);
    let empty_msg = find_text_rect_containing(&out, "No rule groups yet")
        .expect("empty rules panel message must render");
    let _ = h.click(&mut app, empty_msg.center(), PointerButton::Secondary);
    let panel_menu = h.render(&mut app);
    let paste_group = find_text_rect(&panel_menu, "Paste Group")
        .expect("empty rules panel must show Paste Group");
    h.click(&mut app, paste_group.center(), PointerButton::Primary);
    app.process_commands_and_events();

    let target = app
        .project
        .defs
        .layer(LayerDefId::new(4))
        .expect("target auto layer must exist");
    assert_eq!(target.auto_rule_groups.len(), 1);
    let pasted = &target.auto_rule_groups[0];
    assert_eq!(pasted.id, AutoRuleGroupId(1));
    assert_eq!(pasted.name, "Walls");
    assert_eq!(pasted.rules.len(), 2);
    assert_eq!(pasted.rules[0].id, AutoRuleId(1));
    assert_eq!(pasted.rules[1].id, AutoRuleId(2));
}

#[test]
fn selecting_rule_then_exclude_keeps_selection_and_exclude_menu() {
    use egui::PointerButton;
    use mv_core::auto_rules::{AutoLayerRuleDef, AutoLayerRuleGroup, AutoTileRect, ExcludeTileDef};
    use mv_core::id::{AutoRuleGroupId, AutoRuleId};

    let mut app = make_layer_app();
    if let Some(layer) = app.project.defs.layer_mut(LayerDefId::new(1)) {
        layer.tileset_id = Some(TilesetDefId(1));
        for (gid, rid, name) in [(1u64, 1u64, "Walls"), (2u64, 2u64, "Floors")] {
            let mut rule = AutoLayerRuleDef::new(AutoRuleId(rid));
            rule.set_pattern_at(1, 1, 1);
            rule.tile_rects.push(AutoTileRect::single(4));
            let mut group = AutoLayerRuleGroup::new(AutoRuleGroupId(gid), name);
            group.rules.push(rule);
            layer.auto_rule_groups.push(group);
        }
        layer.exclude_tiles.push(ExcludeTileDef::new(1, "Water"));
    }
    app.layer_view_state.select_layer(LayerDefId::new(1));
    app.layer_view_state.active_sub_tab = AUTO_TILE_SUB_TAB;

    let mut h = AutoTileHarness::new();
    let out = h.render(&mut app);
    let walls = find_text_rect(&out, "Walls").unwrap();
    let _ = h.click(&mut app, walls.center(), PointerButton::Primary);
    assert_eq!(
        app.layer_view_state.selected_group_id,
        Some(AutoRuleGroupId(1)),
        "click Walls selects"
    );

    let out = h.render(&mut app);
    let water = find_text_rect(&out, "Water").unwrap();
    let _ = h.click(&mut app, water.center(), PointerButton::Primary);
    assert_eq!(
        app.layer_view_state.selected_exclude_uid,
        Some(1),
        "click exclude selects"
    );

    let out = h.render(&mut app);
    let floors = find_text_rect(&out, "Floors").unwrap();
    let _ = h.click(&mut app, floors.center(), PointerButton::Primary);
    assert_eq!(
        app.layer_view_state.selected_group_id,
        Some(AutoRuleGroupId(2)),
        "after selecting exclude, clicking another group must still select it"
    );

    let out = h.render(&mut app);
    let water = find_text_rect(&out, "Water").unwrap();
    let _ = h.click(&mut app, water.center(), PointerButton::Secondary);
    let menu = h.render(&mut app);
    assert!(
        find_text_rect(&menu, "Rename").is_some(),
        "after selecting rules/groups, right-clicking exclude must open its menu"
    );
}

#[test]
fn selecting_exclude_then_rule_item_still_selects_rule() {
    use egui::PointerButton;
    use mv_core::auto_rules::{AutoLayerRuleDef, AutoLayerRuleGroup, AutoTileRect, ExcludeTileDef};
    use mv_core::id::{AutoRuleGroupId, AutoRuleId};

    let mut app = make_layer_app();
    if let Some(layer) = app.project.defs.layer_mut(LayerDefId::new(1)) {
        layer.tileset_id = Some(TilesetDefId(1));
        let mut rule = AutoLayerRuleDef::new(AutoRuleId(1));
        rule.set_pattern_at(1, 1, 1);
        rule.tile_rects.push(AutoTileRect::single(4));
        let mut group = AutoLayerRuleGroup::new(AutoRuleGroupId(1), "Walls");
        group.rules.push(rule);
        layer.auto_rule_groups.push(group);
        layer.exclude_tiles.push(ExcludeTileDef::new(1, "Water"));
    }
    app.layer_view_state.select_layer(LayerDefId::new(1));
    app.layer_view_state.active_sub_tab = AUTO_TILE_SUB_TAB;

    let mut h = AutoTileHarness::new();
    let out = h.render(&mut app);
    let water = find_text_rect(&out, "Water").unwrap();
    let _ = h.click(&mut app, water.center(), PointerButton::Primary);
    assert_eq!(app.layer_view_state.selected_exclude_uid, Some(1));

    app.layer_view_state.selected_group_id = Some(AutoRuleGroupId(1));
    app.layer_view_state.selected_rule_id = None;
    let out = h.render(&mut app);
    let summary = find_text_rect(&out, "Single • 1 tile").unwrap();
    let _ = h.click(&mut app, summary.center(), PointerButton::Primary);
    assert_eq!(
        app.layer_view_state.selected_rule_id,
        Some(AutoRuleId(1)),
        "clicking rule item after selecting exclude must select the rule"
    );
}

fn find_all_text_rects(out: &egui::FullOutput, needle: &str) -> Vec<Rect> {
    fn walk(shape: &egui::Shape, needle: &str, out: &mut Vec<Rect>) {
        match shape {
            egui::Shape::Text(t) if t.galley.text() == needle => {
                out.push(t.galley.rect.translate(t.pos.to_vec2()));
            }
            egui::Shape::Vec(v) => {
                for s in v {
                    walk(s, needle, out);
                }
            }
            _ => {}
        }
    }
    let mut out_rects = Vec::new();
    for cs in &out.shapes {
        walk(&cs.shape, needle, &mut out_rects);
    }
    out_rects
}

#[test]
fn wizard_locked_rule_selection_keeps_panels_interactive() {
    use egui::{Key, Modifiers, PointerButton};
    use mv_core::auto_rules::{AutoLayerRuleDef, AutoLayerRuleGroup, AutoTileRect, ExcludeTileDef};
    use mv_core::id::{AutoRuleGroupId, AutoRuleId};
    use mv_shell::features::layers::state::CenterAutoMode;

    let mut app = make_layer_app();
    if let Some(layer) = app.project.defs.layer_mut(LayerDefId::new(1)) {
        layer.tileset_id = Some(TilesetDefId(1));
        for (gid, rid, name, wizard) in [(1u64, 1u64, "Walls", true), (2u64, 2u64, "Floors", false)]
        {
            let mut rule = AutoLayerRuleDef::new(AutoRuleId(rid));
            rule.set_pattern_at(1, 1, 1);
            rule.tile_rects.push(AutoTileRect::single(4));
            let mut group = AutoLayerRuleGroup::new(AutoRuleGroupId(gid), name);
            group.uses_wizard = wizard;
            group.rules.push(rule);
            layer.auto_rule_groups.push(group);
        }
        layer.exclude_tiles.push(ExcludeTileDef::new(1, "Water"));
        layer.exclude_tiles.push(ExcludeTileDef::new(2, "Lava"));
    }
    app.layer_view_state.select_layer(LayerDefId::new(1));
    app.layer_view_state.active_sub_tab = AUTO_TILE_SUB_TAB;

    let mut h = AutoTileHarness::new();
    let out = h.render(&mut app);
    let summaries = find_all_text_rects(&out, "Single • 1 tile");
    assert!(summaries.len() >= 2);
    let _ = h.click(&mut app, summaries[0].center(), PointerButton::Primary);
    assert_eq!(
        app.layer_view_state.selected_group_id,
        Some(AutoRuleGroupId(1)),
        "clicking a rule in a wizard-locked group selects its group"
    );
    assert_eq!(app.layer_view_state.selected_rule_id, None);
    assert_eq!(
        app.layer_view_state.center_auto_mode,
        CenterAutoMode::RuleEditor,
        "clicking a locked rule must not auto-open the Rules Assistant modal"
    );

    let out = h.render(&mut app);
    let water = find_text_rect(&out, "Water").expect("exclude item must render");
    let _ = h.click(&mut app, water.center(), PointerButton::Primary);
    assert_eq!(app.layer_view_state.selected_exclude_uid, Some(1));

    let out = h.render(&mut app);
    let water = find_text_rect(&out, "Water").unwrap();
    let _ = h.click(&mut app, water.center(), PointerButton::Secondary);
    let menu = h.render(&mut app);
    assert!(
        find_text_rect(&menu, "Rename").is_some(),
        "exclude context menu must open after selecting a wizard-locked rule"
    );
    let _ = h.frame(
        &mut app,
        vec![egui::Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
    );

    let out = h.render(&mut app);
    let floors = find_text_rect(&out, "Floors").expect("second group must render");
    let _ = h.click(&mut app, floors.center(), PointerButton::Primary);
    assert_eq!(
        app.layer_view_state.selected_group_id,
        Some(AutoRuleGroupId(2))
    );

    // Right-clicking a wizard-locked rule must target the group menu, not expose rule edits.
    let out = h.render(&mut app);
    let summaries = find_all_text_rects(&out, "Single • 1 tile");
    let _ = h.click(&mut app, summaries[0].center(), PointerButton::Secondary);
    let menu = h.render(&mut app);
    assert!(
        find_text_rect(&menu, "Edit in Assistant").is_some(),
        "locked rule right-click must open the group menu"
    );
    assert!(
        find_text_rect(&menu, "Copy Rule").is_none(),
        "locked rule right-click must not bypass the group lock"
    );
}

#[test]
fn exclude_row_actions_button_opens_menu_with_delete() {
    use egui::PointerButton;
    use mv_canvas::icons::Icon;
    use mv_core::auto_rules::ExcludeTileDef;

    let mut app = make_layer_app();
    if let Some(layer) = app.project.defs.layer_mut(LayerDefId::new(1)) {
        layer.tileset_id = Some(TilesetDefId(1));
        layer.exclude_tiles.push(ExcludeTileDef::new(1, "Water"));
    }
    app.layer_view_state.select_layer(LayerDefId::new(1));
    app.layer_view_state.active_sub_tab = AUTO_TILE_SUB_TAB;

    let mut h = AutoTileHarness::new();
    let out = h.render(&mut app);
    let water = find_text_rect(&out, "Water").expect("exclude name must render");
    let dots = find_all_text_rects(&out, Icon::DotsThreeVertical.glyph())
        .into_iter()
        .filter(|r| (r.center().y - water.center().y).abs() < 8.0)
        .min_by(|a, b| {
            (a.center().y - water.center().y)
                .abs()
                .partial_cmp(&(b.center().y - water.center().y).abs())
                .unwrap()
        })
        .expect("exclude row must render a more-actions button");

    let _ = h.click(&mut app, dots.center(), PointerButton::Primary);
    let menu = h.render(&mut app);
    assert!(
        find_text_rect(&menu, "Rename").is_some(),
        "exclude row actions button must open the item context menu"
    );
    let delete = find_text_rect(&menu, "Delete").expect("context menu must keep Delete");
    h.click(&mut app, delete.center(), PointerButton::Primary);
    app.process_commands_and_events();

    let layer = app.project.defs.layer(LayerDefId::new(1)).unwrap();
    assert!(
        layer.exclude_tiles.is_empty(),
        "Delete in the exclude context menu must remove the item"
    );
}

#[test]
fn exclude_row_controls_share_vertical_center() {
    use mv_canvas::icons::Icon;
    use mv_core::auto_rules::ExcludeTileDef;

    let mut app = make_layer_app();
    if let Some(layer) = app.project.defs.layer_mut(LayerDefId::new(1)) {
        layer.tileset_id = Some(TilesetDefId(1));
        layer.exclude_tiles.push(ExcludeTileDef::new(1, "Water"));
    }
    app.layer_view_state.select_layer(LayerDefId::new(1));
    app.layer_view_state.active_sub_tab = AUTO_TILE_SUB_TAB;

    let mut h = AutoTileHarness::new();
    let assert_row_center = |out: &egui::FullOutput, label: &str| {
        let name = find_text_rect(out, "Water").expect("exclude name/editor text must render");
        let nearby = |glyph: &str| -> Rect {
            find_all_text_rects(out, glyph)
                .into_iter()
                .filter(|r| (r.center().y - name.center().y).abs() < 10.0)
                .min_by(|a, b| {
                    (a.center().y - name.center().y)
                        .abs()
                        .partial_cmp(&(b.center().y - name.center().y).abs())
                        .unwrap()
                })
                .unwrap_or_else(|| panic!("{label}: missing glyph {glyph:?} in row"))
        };
        let drag = nearby(Icon::Drag.glyph());
        let swatch = nearby(Icon::Prohibit.glyph());
        let menu = nearby(Icon::DotsThreeVertical.glyph());
        let centers = [
            name.center().y,
            drag.center().y,
            swatch.center().y,
            menu.center().y,
        ];
        let min = centers.iter().copied().fold(f32::INFINITY, f32::min);
        let max = centers.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        assert!(
            max - min <= 1.0,
            "{label}: row controls must share the same vertical center, got {centers:?}"
        );
    };

    let out = h.render(&mut app);
    assert_row_center(&out, "name label");

    app.layer_view_state.renaming_exclude_uid = Some(1);
    app.layer_view_state.exclude_rename_buf = "Water".to_string();
    let out = h.render(&mut app);
    assert_row_center(&out, "rename TextEdit");
}

fn collect_shape_rects(out: &egui::FullOutput) -> Vec<Rect> {
    fn walk(shape: &egui::Shape, out: &mut Vec<Rect>) {
        match shape {
            egui::Shape::Rect(r) => out.push(r.rect),
            egui::Shape::Vec(v) => {
                for s in v {
                    walk(s, out);
                }
            }
            _ => {}
        }
    }
    let mut rects = Vec::new();
    for cs in &out.shapes {
        walk(&cs.shape, &mut rects);
    }
    rects
}

#[test]
fn exclude_row_reserves_separator_gap_before_context_actions() {
    use mv_canvas::icons::Icon;
    use mv_core::auto_rules::ExcludeTileDef;

    let mut app = make_layer_app();
    if let Some(layer) = app.project.defs.layer_mut(LayerDefId::new(1)) {
        layer.tileset_id = Some(TilesetDefId(1));
        layer.exclude_tiles.push(ExcludeTileDef::new(1, "Water"));
    }
    app.layer_view_state.select_layer(LayerDefId::new(1));
    app.layer_view_state.active_sub_tab = AUTO_TILE_SUB_TAB;
    app.layer_view_state.renaming_exclude_uid = Some(1);
    app.layer_view_state.exclude_rename_buf = "Water".to_string();

    let mut h = AutoTileHarness::new();
    let out = h.render(&mut app);
    let name_text = find_text_rect(&out, "Water").expect("exclude rename text must render");
    let actions_glyph = find_all_text_rects(&out, Icon::DotsThreeVertical.glyph())
        .into_iter()
        .filter(|r| (r.center().y - name_text.center().y).abs() < 10.0)
        .min_by(|a, b| {
            (a.center().y - name_text.center().y)
                .abs()
                .partial_cmp(&(b.center().y - name_text.center().y).abs())
                .unwrap()
        })
        .expect("exclude row actions button glyph must render");

    let field_rect = collect_shape_rects(&out)
        .into_iter()
        .filter(|r| r.contains(name_text.center()) && r.width() >= 80.0 && r.height() <= 28.0)
        .min_by(|a, b| {
            (a.width() * a.height())
                .partial_cmp(&(b.width() * b.height()))
                .unwrap()
        })
        .expect("exclude rename TextEdit frame must render");
    let action_rect = Rect::from_center_size(actions_glyph.center(), egui::vec2(22.0, 22.0));
    let gap = action_rect.left() - field_rect.right();
    assert!(
        gap >= 8.0,
        "context actions button must be separated from the name field: field={field_rect:?} action={action_rect:?} gap={gap}"
    );

    // Header title and card outer edges share the same panel padding.
    let header = find_text_rect(&out, "EXCLUDE TILES").expect("exclude header must render");
    let card_rect = collect_shape_rects(&out)
        .into_iter()
        .filter(|r| {
            r.contains(field_rect.center()) && r.width() >= field_rect.width() && r.height() >= 40.0
        })
        .min_by(|a, b| {
            (a.width() * a.height())
                .partial_cmp(&(b.width() * b.height()))
                .unwrap()
        })
        .expect("exclude card frame must render");
    assert!(
        (header.left() - card_rect.left()).abs() <= 1.0,
        "exclude header and card must share the panel horizontal margin: header={header:?} card={card_rect:?}"
    );
}
