use glam::{IVec2, UVec2};
use mv_core::*;

/// Property-style test helper: applying and then reverting any command must yield
/// a Project that is byte-for-byte / structurally equal to the original.
fn assert_apply_revert<C: Command>(original: &Project, mut command: C) {
    let mut working = original.clone();
    command.apply(&mut working).expect("Command apply failed");
    assert_ne!(
        original,
        &working,
        "Command must actually mutate the project on apply: {}",
        command.label()
    );
    command.revert(&mut working);
    assert_eq!(
        original,
        &working,
        "Command revert must restore identical project state for: {}",
        command.label()
    );
}

#[test]
fn add_world_assigns_valid_iid_reverts_and_reapplies_same_iid() {
    let mut project = create_sample_project();
    let before = project.clone();
    let mut command = AddWorldCommand::new(World::new(WorldId(3), "SkyWorld"));

    command.apply(&mut project).expect("AddWorld apply failed");
    let after = project.clone();
    let world = project.world(WorldId(3)).expect("added world exists");
    assert!(world.iid.is_valid(), "world must receive a valid IID");
    let assigned_iid = world.iid.clone();
    assert_ne!(project.next_iid, before.next_iid);

    command.revert(&mut project);
    assert_eq!(project, before, "revert restores world list and counters");

    command.apply(&mut project).expect("AddWorld redo failed");
    assert_eq!(project, after, "redo reuses the same IID and counters");
    assert_eq!(
        project.world(WorldId(3)).map(|w| &w.iid),
        Some(&assigned_iid)
    );
}

#[test]
fn add_level_assigns_iids_to_level_layers_and_entities() {
    let mut project = create_sample_project();
    let before = project.clone();
    let mut level = Level::new(LevelId(200), "Dungeon", UVec2::new(256, 256));
    let layer = LayerInstance::new(
        LayerDefId(1),
        LayerData::Entities(vec![EntityInstance {
            id: EntityId(1),
            ..Default::default()
        }]),
    );
    level.layers.push(layer);

    let mut command = AddLevelCommand::new(WorldId(1), level);
    command.apply(&mut project).expect("AddLevel apply failed");
    let after = project.clone();

    let added = project.level(LevelId(200)).expect("added level exists");
    let layer = added.layers.first().expect("layer exists");
    let entity = match &layer.data {
        LayerData::Entities(list) => list.first(),
        _ => None,
    };
    assert!(added.iid.is_valid());
    assert!(layer.iid.is_valid());
    let entity = entity.expect("entity exists");
    assert!(entity.iid.is_valid());
    let mut unique = vec![added.iid.clone(), layer.iid.clone(), entity.iid.clone()];
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), 3, "level, layer and entity IIDs are unique");

    command.revert(&mut project);
    assert_eq!(project, before, "revert restores project and IID counter");

    command.apply(&mut project).expect("AddLevel redo failed");
    assert_eq!(project, after, "redo reproduces the same IIDs and counters");
}

fn create_sample_project() -> Project {
    let mut project = Project::new("CommandTestProject");
    let mut world1 = World::new(WorldId(1), "Overworld");
    world1
        .levels
        .push(Level::new(LevelId(101), "Level_A", UVec2::new(100, 100)));
    world1
        .levels
        .push(Level::new(LevelId(102), "Level_B", UVec2::new(100, 100)));
    world1
        .levels
        .push(Level::new(LevelId(103), "Level_C", UVec2::new(100, 100)));

    let world2 = World::new(WorldId(2), "Underworld");
    project.worlds.push(world1);
    project.worlds.push(world2);
    project
}

#[test]
fn test_all_commands_apply_revert_property() {
    let project = create_sample_project();

    // 1. AddWorldCommand
    let new_world = World::new(WorldId(3), "SkyWorld");
    assert_apply_revert(&project, AddWorldCommand::new(new_world));

    // 2. RenameWorldCommand
    assert_apply_revert(
        &project,
        RenameWorldCommand::new(WorldId(1), "RenamedOverworld"),
    );

    // 3. RemoveWorldCommand
    assert_apply_revert(&project, RemoveWorldCommand::new(WorldId(2)));

    // 4. AddLevelCommand
    let new_level = Level::new(LevelId(104), "Level_D", UVec2::new(200, 200));
    assert_apply_revert(&project, AddLevelCommand::new(WorldId(1), new_level));

    // 5. RenameLevelCommand
    assert_apply_revert(
        &project,
        RenameLevelCommand::new(LevelId(101), "Renamed_Level_A"),
    );

    // 6. RemoveLevelCommand
    assert_apply_revert(&project, RemoveLevelCommand::new(WorldId(1), LevelId(102)));

    // 7. MoveLevelCommand
    assert_apply_revert(
        &project,
        MoveLevelCommand::new(LevelId(101), IVec2::new(50, 60), 2),
    );

    // 8. ReorderWorldsCommand
    assert_apply_revert(
        &project,
        ReorderWorldsCommand::new(vec![WorldId(2), WorldId(1)]),
    );
}

#[test]
fn test_level_removal_preserves_exact_order_on_revert() {
    let mut project = create_sample_project();
    let original = project.clone();

    // Remove middle level (Level_B, index 1)
    let mut cmd = RemoveLevelCommand::new(WorldId(1), LevelId(102));
    cmd.apply(&mut project).expect("RemoveLevel apply failed");

    let world = project.world(WorldId(1)).expect("World 1 exists");
    assert_eq!(world.levels.len(), 2);
    assert_eq!(world.levels[0].name, "Level_A");
    assert_eq!(world.levels[1].name, "Level_C");

    // Revert and ensure Level_B is back at index 1 exactly
    cmd.revert(&mut project);
    assert_eq!(project, original);

    let restored_world = project.world(WorldId(1)).expect("World 1 exists");
    assert_eq!(restored_world.levels.len(), 3);
    assert_eq!(restored_world.levels[0].id, LevelId(101));
    assert_eq!(restored_world.levels[1].id, LevelId(102));
    assert_eq!(restored_world.levels[2].id, LevelId(103));
}

#[test]
fn test_world_removal_preserves_exact_order_on_revert() {
    let mut project = create_sample_project();
    project.worlds.push(World::new(WorldId(3), "ThirdWorld"));
    let original = project.clone();

    // Remove middle world (Underworld, index 1)
    let mut cmd = RemoveWorldCommand::new(WorldId(2));
    cmd.apply(&mut project).expect("RemoveWorld apply failed");

    assert_eq!(project.worlds.len(), 2);
    assert_eq!(project.worlds[0].id, WorldId(1));
    assert_eq!(project.worlds[1].id, WorldId(3));

    cmd.revert(&mut project);
    assert_eq!(project, original);
    assert_eq!(project.worlds[0].id, WorldId(1));
    assert_eq!(project.worlds[1].id, WorldId(2));
    assert_eq!(project.worlds[2].id, WorldId(3));
}

#[test]
fn test_move_level_command_merging() {
    let mut project = create_sample_project();
    let original = project.clone();
    let mut undo_stack = UndoStack::new();

    let level_id = LevelId(101);

    // Initial state: pos (0, 0), depth 0
    let level = project.level(level_id).expect("Level exists");
    assert_eq!(level.world_pos, IVec2::ZERO);
    assert_eq!(level.world_depth, 0);

    // Simulate drag gesture: series of MoveLevelCommand events
    undo_stack
        .execute(
            Box::new(MoveLevelCommand::new(level_id, IVec2::new(10, 10), 0)),
            &mut project,
        )
        .expect("Command 1 failed");

    undo_stack
        .execute(
            Box::new(MoveLevelCommand::new(level_id, IVec2::new(20, 25), 0)),
            &mut project,
        )
        .expect("Command 2 failed");

    undo_stack
        .execute(
            Box::new(MoveLevelCommand::new(level_id, IVec2::new(50, 75), 3)),
            &mut project,
        )
        .expect("Command 3 failed");

    // All consecutive moves for the same level must have collapsed into 1 undo entry
    let updated_level = project.level(level_id).expect("Level exists");
    assert_eq!(updated_level.world_pos, IVec2::new(50, 75));
    assert_eq!(updated_level.world_depth, 3);
    assert!(undo_stack.can_undo());
    assert!(!undo_stack.can_redo());

    // Single undo must revert all collapsed moves back to original state!
    let undo_result = undo_stack.undo(&mut project);
    assert!(undo_result.is_some());
    assert_eq!(undo_result.unwrap().0, "Move Level");
    assert_eq!(project, original);
    assert!(!undo_stack.can_undo());
    assert!(undo_stack.can_redo());

    // Single redo must re-apply the final collapsed state
    let redo_result = undo_stack.redo(&mut project).expect("redo succeeded");
    assert!(redo_result.is_some());
    let redone_level = project.level(level_id).expect("Level exists");
    assert_eq!(redone_level.world_pos, IVec2::new(50, 75));
    assert_eq!(redone_level.world_depth, 3);
}

#[test]
fn test_undo_stack_clear_and_labels() {
    let mut project = create_sample_project();
    let mut undo_stack = UndoStack::new();

    undo_stack
        .execute(
            Box::new(RenameWorldCommand::new(WorldId(1), "NewName")),
            &mut project,
        )
        .expect("Rename succeeded");

    assert_eq!(undo_stack.undo_label().as_deref(), Some("Rename World"));
    assert_eq!(undo_stack.redo_label(), None);

    undo_stack.undo(&mut project);
    assert_eq!(undo_stack.undo_label(), None);
    assert_eq!(undo_stack.redo_label().as_deref(), Some("Rename World"));

    undo_stack.clear();
    assert!(!undo_stack.can_undo());
    assert!(!undo_stack.can_redo());
}

#[derive(Debug, Clone)]
struct MockPaintTilesCommand {
    stroke_id: u64,
    level_id: LevelId,
    layer_id: LayerDefId,
    /// (cell_coord, new_tile_id, previous_tile_id)
    tiles: Vec<(IVec2, u32, Option<u32>)>,
}

impl Command for MockPaintTilesCommand {
    fn apply(&mut self, _p: &mut Project) -> Result<(), mv_core::error::CoreError> {
        Ok(())
    }

    fn revert(&mut self, _p: &mut Project) {}

    fn merge(&mut self, next: &dyn Command) -> bool {
        if let Some(other) = next.as_any().downcast_ref::<MockPaintTilesCommand>() {
            if self.stroke_id == other.stroke_id
                && self.level_id == other.level_id
                && self.layer_id == other.layer_id
            {
                self.tiles.extend(other.tiles.iter().copied());
                return true;
            }
        }
        false
    }

    fn label(&self) -> String {
        "Paint Tiles".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::Level(self.level_id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[test]
fn test_paint_stroke_multi_frame_undo_merging() {
    let mut project = create_sample_project();
    let mut undo_stack = UndoStack::new();

    let stroke_id = 42;
    let level_id = LevelId(101);
    let layer_id = LayerDefId(1);

    // Frame 1: Mouse down at (0, 0)
    undo_stack
        .execute(
            Box::new(MockPaintTilesCommand {
                stroke_id,
                level_id,
                layer_id,
                tiles: vec![(IVec2::new(0, 0), 10, None)],
            }),
            &mut project,
        )
        .expect("Frame 1 apply");

    // Frame 2: Dragged to (1, 0)
    undo_stack
        .execute(
            Box::new(MockPaintTilesCommand {
                stroke_id,
                level_id,
                layer_id,
                tiles: vec![(IVec2::new(1, 0), 10, None)],
            }),
            &mut project,
        )
        .expect("Frame 2 apply");

    // Frame 3: Dragged to (2, 1)
    undo_stack
        .execute(
            Box::new(MockPaintTilesCommand {
                stroke_id,
                level_id,
                layer_id,
                tiles: vec![(IVec2::new(2, 1), 10, None)],
            }),
            &mut project,
        )
        .expect("Frame 3 apply");

    // Frame 4: Dragged to (3, 2)
    undo_stack
        .execute(
            Box::new(MockPaintTilesCommand {
                stroke_id,
                level_id,
                layer_id,
                tiles: vec![(IVec2::new(3, 2), 10, None)],
            }),
            &mut project,
        )
        .expect("Frame 4 apply");

    // Frame 5: Mouse released at (4, 2)
    undo_stack
        .execute(
            Box::new(MockPaintTilesCommand {
                stroke_id,
                level_id,
                layer_id,
                tiles: vec![(IVec2::new(4, 2), 10, None)],
            }),
            &mut project,
        )
        .expect("Frame 5 apply");

    // The entire multi-frame stroke must have merged into ONE command on the undo stack!
    assert_eq!(undo_stack.undo_label().as_deref(), Some("Paint Tiles"));

    // Exactly one undo operation reverts the entire stroke
    let undo_result = undo_stack.undo(&mut project);
    assert!(undo_result.is_some());
    assert_eq!(undo_result.unwrap().0, "Paint Tiles");

    // Undo stack is now empty (cannot undo again)
    assert!(
        !undo_stack.can_undo(),
        "Stroke must produce exactly ONE undo step, not 5 separate steps"
    );
    assert!(undo_stack.can_redo());

    // Single redo restores the whole stroke
    let redo_result = undo_stack.redo(&mut project).expect("redo succeeded");
    assert!(redo_result.is_some());
    assert!(!undo_stack.can_redo());
    assert!(undo_stack.can_undo());
}
