//! Project-wide entity instance helpers shared by commands and tools.

use mv_core::fields::{AllowedRefs, FieldDef};
use mv_core::id::{EntityDefId, EntityId, LevelId, WorldId};
use mv_core::layer::{EntityInstance, LayerData};
use mv_core::project::Project;

use crate::field_editors::{entity_choice_label, EntityChoice};

/// Location of an entity instance inside the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntityLocation {
    /// World containing the level.
    pub world_id: WorldId,
    /// Level containing the layer.
    pub level_id: LevelId,
    /// Entity instance identifier.
    pub entity_id: EntityId,
}

/// Lists every instance of `def_id` across all worlds and levels.
pub fn find_entity_def_instances(p: &Project, def_id: EntityDefId) -> Vec<EntityLocation> {
    let mut out = Vec::new();
    for world in &p.worlds {
        for level in &world.levels {
            for layer in &level.layers {
                if let LayerData::Entities(entities) = &layer.data {
                    for entity in entities {
                        if entity.def_id == def_id {
                            out.push(EntityLocation {
                                world_id: world.id,
                                level_id: level.id,
                                entity_id: entity.id,
                            });
                        }
                    }
                }
            }
        }
    }
    out
}

/// Finds the level containing a specific entity instance.
pub fn find_entity_location(p: &Project, entity_id: EntityId) -> Option<EntityLocation> {
    for world in &p.worlds {
        for level in &world.levels {
            for layer in &level.layers {
                if let LayerData::Entities(entities) = &layer.data {
                    if entities.iter().any(|e| e.id == entity_id) {
                        return Some(EntityLocation {
                            world_id: world.id,
                            level_id: level.id,
                            entity_id,
                        });
                    }
                }
            }
        }
    }
    None
}

/// Counts instances of `def_id` across the project.
pub fn count_entity_def_instances(p: &Project, def_id: EntityDefId) -> usize {
    p.worlds
        .iter()
        .flat_map(|w| &w.levels)
        .flat_map(|l| &l.layers)
        .filter_map(|layer| match &layer.data {
            LayerData::Entities(entities) => Some(entities),
            _ => None,
        })
        .flatten()
        .filter(|e| e.def_id == def_id)
        .count()
}

/// Visits every entity instance of `def_id`, mutably.
pub(crate) fn for_each_instance_mut(
    p: &mut Project,
    def_id: EntityDefId,
    mut visit: impl FnMut(LevelId, &mut EntityInstance),
) {
    for world in &mut p.worlds {
        for level in &mut world.levels {
            for layer in &mut level.layers {
                if let LayerData::Entities(entities) = &mut layer.data {
                    for entity in entities {
                        if entity.def_id == def_id {
                            visit(level.id, entity);
                        }
                    }
                }
            }
        }
    }
}

/// Returns the next free entity instance id across the whole project,
/// honoring the monotonic high-water mark when set.
pub fn next_entity_id(p: &Project) -> EntityId {
    let floor = p.max_live_entity_id().saturating_add(1);
    EntityId(p.next_entity_id.unwrap_or(floor).max(floor))
}

/// Groups allowed `EntityRef` candidate IDs by level, ordered by world, then depth,
/// then world position `(y, x)`, then level ID.
pub fn ref_candidates_by_level(
    p: &Project,
    owner_def_id: EntityDefId,
    field: &FieldDef,
) -> Vec<(LevelId, Vec<EntityId>)> {
    let mut out = Vec::new();
    for world in &p.worlds {
        let mut levels: Vec<&mv_core::level::Level> = world.levels.iter().collect();
        levels.sort_by_key(|lvl| (lvl.world_depth, lvl.world_pos.y, lvl.world_pos.x, lvl.id.0));
        for level in levels {
            let mut ids = Vec::new();
            for layer in &level.layers {
                if let LayerData::Entities(entities) = &layer.data {
                    for entity in entities {
                        let Some(target_def) = p.defs.entity(entity.def_id) else {
                            continue;
                        };
                        let allowed = match field.allowed_refs {
                            AllowedRefs::Any => true,
                            AllowedRefs::OnlySame => entity.def_id == owner_def_id,
                            AllowedRefs::OnlySpecificEntity => {
                                field.allowed_refs_entity_id == Some(entity.def_id)
                            }
                            AllowedRefs::OnlyTags => field.allowed_ref_tags.iter().any(|tag| {
                                target_def.tags.iter().any(|t| t.eq_ignore_ascii_case(tag))
                            }),
                        };
                        if allowed {
                            ids.push(entity.id);
                        }
                    }
                }
            }
            if !ids.is_empty() {
                out.push((level.id, ids));
            }
        }
    }
    out
}

/// Human-readable description of what `field.allowed_refs` permits for the pick banner.
pub fn target_label_for_field(p: &Project, owner_def_id: EntityDefId, field: &FieldDef) -> String {
    match field.allowed_refs {
        AllowedRefs::Any => "any entity".to_string(),
        AllowedRefs::OnlySame => p
            .defs
            .entity(owner_def_id)
            .map(|d| d.name.clone())
            .unwrap_or_else(|| "same entity".to_string()),
        AllowedRefs::OnlySpecificEntity => field
            .allowed_refs_entity_id
            .and_then(|id| p.defs.entity(id))
            .map(|d| d.name.clone())
            .unwrap_or_else(|| "entity".to_string()),
        AllowedRefs::OnlyTags => {
            if field.allowed_ref_tags.is_empty() {
                "tagged entity".to_string()
            } else {
                field.allowed_ref_tags.join("/")
            }
        }
    }
}

/// Filters project entity instances according to [`FieldDef::allowed_refs`] rules.
pub fn filter_entity_choices(
    p: &Project,
    owner_def_id: EntityDefId,
    field: &FieldDef,
) -> Vec<EntityChoice> {
    let mut out = Vec::new();
    for world in &p.worlds {
        for level in &world.levels {
            for layer in &level.layers {
                if let LayerData::Entities(entities) = &layer.data {
                    for entity in entities {
                        let Some(target_def) = p.defs.entity(entity.def_id) else {
                            continue;
                        };
                        let allowed = match field.allowed_refs {
                            AllowedRefs::Any => true,
                            AllowedRefs::OnlySame => entity.def_id == owner_def_id,
                            AllowedRefs::OnlySpecificEntity => {
                                field.allowed_refs_entity_id == Some(entity.def_id)
                            }
                            AllowedRefs::OnlyTags => field.allowed_ref_tags.iter().any(|tag| {
                                target_def.tags.iter().any(|t| t.eq_ignore_ascii_case(tag))
                            }),
                        };
                        if allowed {
                            out.push(EntityChoice {
                                id: entity.id,
                                label: entity_choice_label(&target_def.name, entity.id),
                            });
                        }
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mv_core::defs::EntityDef;
    use mv_core::fields::FieldType;
    use mv_core::layer::LayerInstance;
    use mv_core::level::Level;
    use mv_core::world::World;

    #[test]
    fn ref_candidates_by_level_handles_all_allowed_refs_modes() {
        let mut p = Project::new("Refs");
        let mut def_a = EntityDef::new(EntityDefId(1), "Door");
        def_a.tags.push("portal".into());
        let mut def_b = EntityDef::new(EntityDefId(2), "Key");
        def_b.tags.push("pickup".into());
        p.defs.entities.push(def_a);
        p.defs.entities.push(def_b);

        let mut world = World::new(WorldId(1), "W");
        let mut l1 = Level::new(LevelId(1), "L1", glam::UVec2::new(128, 128));
        l1.layers.push(LayerInstance::new(
            mv_core::id::LayerDefId(1),
            LayerData::Entities(vec![
                EntityInstance {
                    id: EntityId(1),
                    def_id: EntityDefId(1),
                    ..Default::default()
                },
                EntityInstance {
                    id: EntityId(2),
                    def_id: EntityDefId(2),
                    ..Default::default()
                },
            ]),
        ));
        let mut l2 = Level::new(LevelId(2), "L2", glam::UVec2::new(128, 128));
        l2.layers.push(LayerInstance::new(
            mv_core::id::LayerDefId(1),
            LayerData::Entities(vec![EntityInstance {
                id: EntityId(3),
                def_id: EntityDefId(1),
                ..Default::default()
            }]),
        ));
        world.levels.push(l1);
        world.levels.push(l2);
        p.worlds.push(world);

        let mut f = FieldDef::new("target", FieldType::EntityRef);
        f.allowed_refs = AllowedRefs::Any;
        assert_eq!(
            ref_candidates_by_level(&p, EntityDefId(1), &f),
            vec![
                (LevelId(1), vec![EntityId(1), EntityId(2)]),
                (LevelId(2), vec![EntityId(3)]),
            ]
        );

        f.allowed_refs = AllowedRefs::OnlySame;
        assert_eq!(
            ref_candidates_by_level(&p, EntityDefId(1), &f),
            vec![
                (LevelId(1), vec![EntityId(1)]),
                (LevelId(2), vec![EntityId(3)])
            ]
        );

        f.allowed_refs = AllowedRefs::OnlySpecificEntity;
        f.allowed_refs_entity_id = Some(EntityDefId(2));
        assert_eq!(
            ref_candidates_by_level(&p, EntityDefId(1), &f),
            vec![(LevelId(1), vec![EntityId(2)])]
        );

        f.allowed_refs = AllowedRefs::OnlyTags;
        f.allowed_ref_tags = vec!["portal".into()];
        assert_eq!(
            ref_candidates_by_level(&p, EntityDefId(2), &f),
            vec![
                (LevelId(1), vec![EntityId(1)]),
                (LevelId(2), vec![EntityId(3)])
            ]
        );
    }
}
