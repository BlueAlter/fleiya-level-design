//! Cross-feature regression tests for T-0024 IID parity.
//!
//! `mv_feature_world` cannot depend on `mv_feature_entities`, so the uniqueness
//! check against `find_entity_location` lives here in the shell test crate.

use std::collections::BTreeSet;

use glam::{IVec2, UVec2};
use mv_core::command::Command;
use mv_core::fields::{FieldValue, FieldValues};
use mv_core::id::{EntityDefId, EntityId, LayerDefId, LevelId, WorldId};
use mv_core::layer::{EntityInstance, LayerData, LayerInstance};
use mv_core::level::Level;
use mv_core::project::Project;
use mv_core::world::World;
use mv_feature_entities::find_entity_location;
use mv_feature_world::DuplicateLevelCommand;

fn project_with_refs() -> Project {
    let mut project = Project::new_seeded("Duplicate Regression", 77);
    let world_id = WorldId::new(1);
    let mut world = World::new(world_id, "Overworld");

    let mut source = Level::new(LevelId(1), "Source", UVec2::new(160, 120));
    let mut fields = FieldValues::new();
    fields.set("partner", FieldValue::EntityRef(Some(EntityId(2))));
    fields.set("external", FieldValue::EntityRef(Some(EntityId(99))));
    source.layers.push(LayerInstance::new(
        LayerDefId(5),
        LayerData::Entities(vec![
            EntityInstance {
                id: EntityId(1),
                def_id: EntityDefId(1),
                size_px: UVec2::splat(16),
                fields,
                ..Default::default()
            },
            EntityInstance {
                id: EntityId(2),
                def_id: EntityDefId(1),
                pos_px: IVec2::new(32, 0),
                size_px: UVec2::splat(16),
                ..Default::default()
            },
        ]),
    ));

    let mut other = Level::new(LevelId(2), "Other", UVec2::new(160, 120));
    other.layers.push(LayerInstance::new(
        LayerDefId(5),
        LayerData::Entities(vec![EntityInstance {
            id: EntityId(99),
            def_id: EntityDefId(1),
            size_px: UVec2::splat(16),
            ..Default::default()
        }]),
    ));

    world.levels.push(source);
    world.levels.push(other);
    project.worlds.push(world);
    project.ensure_iids();
    project
}

fn entity_ids(level: &Level) -> Vec<EntityId> {
    let mut out = Vec::new();
    for layer in &level.layers {
        if let LayerData::Entities(entities) = &layer.data {
            out.extend(entities.iter().map(|entity| entity.id));
        }
    }
    out
}

#[test]
fn duplicated_level_keeps_every_entity_location_unique() {
    let mut project = project_with_refs();
    let before = project.clone();
    let world_id = WorldId::new(1);
    let mut command = DuplicateLevelCommand::new(
        world_id,
        LevelId(1),
        LevelId(3),
        "Source copy",
        IVec2::new(0, 140),
    );

    command.apply(&mut project).expect("duplicate applies");
    let after = project.clone();

    let world = project.world(world_id).expect("world exists");
    let copy = world.level(LevelId(3)).expect("copy exists");
    assert!(copy.iid.is_valid());
    let copy_ids = entity_ids(copy);
    assert_eq!(copy_ids.len(), 2);
    assert!(copy_ids
        .iter()
        .all(|id| *id != EntityId(1) && *id != EntityId(2)));

    let mut all_ids = BTreeSet::new();
    let mut seen_locations = BTreeSet::new();
    for level in &world.levels {
        for id in entity_ids(level) {
            assert!(all_ids.insert(id), "entity id {id:?} was reused");
            let location = find_entity_location(&project, id)
                .unwrap_or_else(|| panic!("entity {id:?} has no location"));
            assert_eq!(location.world_id, world_id);
            assert_eq!(location.level_id, level.id);
            assert_eq!(location.entity_id, id);
            assert!(
                seen_locations.insert((location.world_id, location.level_id, location.entity_id)),
                "duplicate location for {id:?}"
            );
        }
    }
    assert_eq!(all_ids.len(), 5, "2 source + 2 copy + 1 other");

    // Internal copy refs follow the remap; the external ref to level 2 is dropped.
    let copy_layer = copy.layer(LayerDefId(5)).expect("copy layer");
    let LayerData::Entities(copy_entities) = &copy_layer.data else {
        panic!("copy layer must stay an Entities layer");
    };
    let first = copy_entities
        .iter()
        .find(|entity| entity.id == copy_ids[0])
        .expect("first copy entity");
    assert_eq!(
        first.fields.get("partner"),
        Some(&FieldValue::EntityRef(Some(copy_ids[1])))
    );
    assert_eq!(
        first.fields.get("external"),
        Some(&FieldValue::EntityRef(None))
    );

    command.revert(&mut project);
    assert_eq!(project, before, "revert restores ids, IIDs and counters");
    command.apply(&mut project).expect("redo applies");
    assert_eq!(project, after, "redo reuses the duplicated ids and IIDs");
}
