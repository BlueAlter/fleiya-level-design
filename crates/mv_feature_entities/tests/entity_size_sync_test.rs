//! Instance size synchronization when an entity definition changes size
//! (e.g. picking an image-collection tile).

use glam::{UVec2, Vec2};
use mv_core::command::Command;
use mv_core::defs::EntityDef;
use mv_core::id::{EntityDefId, EntityId, LayerDefId, LevelId, WorldId};
use mv_core::layer::{EntityInstance, LayerData, LayerInstance};
use mv_core::level::Level;
use mv_core::project::Project;
use mv_core::world::World;
use mv_feature_entities::UpdateEntityDefCommand;

fn project_with_instance() -> Project {
    let mut project = Project::new("Size Sync");
    let mut def = EntityDef::default();
    def.id = EntityDefId(1);
    def.size_px = UVec2::new(16, 16);
    def.resizable_x = true;
    def.resizable_y = true;
    project.defs.entities.push(def);

    let mut level = Level::new(LevelId(1), "Level", UVec2::new(256, 256));
    level.layers.push(LayerInstance::new(
        LayerDefId(1),
        LayerData::Entities(vec![EntityInstance {
            id: EntityId(1),
            def_id: EntityDefId(1),
            size_px: UVec2::splat(16),
            ..Default::default()
        }]),
    ));
    let mut world = World::new(WorldId(1), "World");
    world.levels.push(level);
    project.worlds.push(world);
    project
}

#[test]
fn instance_size_sync_resizes_every_instance_and_reverts() {
    let mut project = project_with_instance();
    let def = project.defs.entity(EntityDefId(1)).unwrap().clone();

    let mut updated = def.clone();
    updated.size_px = UVec2::new(48, 64);
    let mut cmd = UpdateEntityDefCommand::with_instance_size_sync(updated);
    cmd.apply(&mut project).unwrap();
    assert_eq!(
        project.defs.entity(EntityDefId(1)).unwrap().size_px,
        UVec2::new(48, 64)
    );
    let instance = &match &project.worlds[0].levels[0].layers[0].data {
        LayerData::Entities(entities) => entities,
        _ => panic!("expected entities layer"),
    }[0];
    assert_eq!(instance.size_px, UVec2::new(48, 64));

    cmd.revert(&mut project);
    assert_eq!(
        project.defs.entity(EntityDefId(1)).unwrap().size_px,
        UVec2::new(16, 16)
    );
    let instance = &match &project.worlds[0].levels[0].layers[0].data {
        LayerData::Entities(entities) => entities,
        _ => panic!("expected entities layer"),
    }[0];
    assert_eq!(instance.size_px, UVec2::splat(16));
    let _ = (Vec2::ZERO, UVec2::new(16, 16));
}

#[test]
fn default_update_keeps_resizable_instance_size() {
    let mut project = project_with_instance();
    let def = project.defs.entity(EntityDefId(1)).unwrap().clone();
    let mut updated = def.clone();
    updated.size_px = UVec2::new(48, 64);

    let mut cmd = UpdateEntityDefCommand::new(updated);
    cmd.apply(&mut project).unwrap();
    let instance = &match &project.worlds[0].levels[0].layers[0].data {
        LayerData::Entities(entities) => entities,
        _ => panic!("expected entities layer"),
    }[0];
    assert_eq!(instance.size_px, UVec2::splat(16));
}
