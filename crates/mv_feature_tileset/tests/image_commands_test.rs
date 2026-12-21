use glam::UVec2;
use mv_core::command::Command;
use mv_core::defs::{TilesetDef, TilesetImage};
use mv_core::entity::EntityDef;
use mv_core::id::{EntityDefId, TilesetDefId};
use mv_core::layer::TileRef;
use mv_core::project::Project;
use mv_feature_tileset::{AddTilesetImageCommand, RemoveTilesetImageCommand};

fn project_with_collection() -> Project {
    let mut project = Project::new("Test");
    project
        .defs
        .tilesets
        .push(TilesetDef::new_collection(TilesetDefId(1), "Props"));
    project
}

fn image(path: &str, w: u32, h: u32) -> TilesetImage {
    TilesetImage {
        path: path.into(),
        size: UVec2::new(w, h),
    }
}

#[test]
fn add_appends_and_revert_drops_the_tail() {
    let mut project = project_with_collection();
    let mut cmd = AddTilesetImageCommand::new(TilesetDefId(1), image("assets/a.png", 8, 8));
    cmd.apply(&mut project).unwrap();
    assert_eq!(
        project
            .defs
            .tileset(TilesetDefId(1))
            .unwrap()
            .images()
            .len(),
        1
    );
    cmd.revert(&mut project);
    assert!(project
        .defs
        .tileset(TilesetDefId(1))
        .unwrap()
        .images()
        .is_empty());
}

#[test]
fn add_rejects_an_atlas_tileset() {
    let mut project = Project::new("Test");
    project.defs.tilesets.push(TilesetDef::new(
        TilesetDefId(2),
        "Atlas",
        "assets/atlas.png",
        UVec2::splat(16),
    ));
    let mut cmd = AddTilesetImageCommand::new(TilesetDefId(2), image("assets/a.png", 8, 8));
    assert!(cmd.apply(&mut project).is_err());
}

#[test]
fn remove_shifts_entity_refs_and_clears_the_removed_one() {
    let mut project = project_with_collection();
    for (i, name) in ["a", "b", "c"].iter().enumerate() {
        let mut add = AddTilesetImageCommand::new(
            TilesetDefId(1),
            image(&format!("assets/{name}.png"), 8 + i as u32, 8),
        );
        add.apply(&mut project).unwrap();
    }
    let mut def = EntityDef::default();
    def.id = EntityDefId(5);
    def.tile = Some(TileRef::new(TilesetDefId(1), 2));
    project.defs.entities.push(def);

    let mut remove = RemoveTilesetImageCommand::new(TilesetDefId(1), 1);
    remove.apply(&mut project).unwrap();
    let ts = project.defs.tileset(TilesetDefId(1)).unwrap();
    assert_eq!(ts.images().len(), 2);
    assert_eq!(ts.images()[0].path, "assets/a.png");
    assert_eq!(ts.images()[1].path, "assets/c.png");
    assert_eq!(
        project
            .defs
            .entity(EntityDefId(5))
            .unwrap()
            .tile
            .unwrap()
            .tile_id,
        1,
        "a ref above the removed image shifts down by one"
    );

    remove.revert(&mut project);
    assert_eq!(
        project
            .defs
            .tileset(TilesetDefId(1))
            .unwrap()
            .images()
            .len(),
        3
    );
    assert_eq!(
        project
            .defs
            .entity(EntityDefId(5))
            .unwrap()
            .tile
            .unwrap()
            .tile_id,
        2
    );
}

#[test]
fn remove_of_a_referenced_image_clears_the_ref() {
    let mut project = project_with_collection();
    let mut add = AddTilesetImageCommand::new(TilesetDefId(1), image("assets/a.png", 8, 8));
    add.apply(&mut project).unwrap();
    let mut def = EntityDef::default();
    def.id = EntityDefId(6);
    def.tile = Some(TileRef::new(TilesetDefId(1), 0));
    project.defs.entities.push(def);

    let mut remove = RemoveTilesetImageCommand::new(TilesetDefId(1), 0);
    remove.apply(&mut project).unwrap();
    assert!(project.defs.entity(EntityDefId(6)).unwrap().tile.is_none());
    remove.revert(&mut project);
    assert_eq!(
        project
            .defs
            .entity(EntityDefId(6))
            .unwrap()
            .tile
            .unwrap()
            .tile_id,
        0
    );
}

#[test]
fn remove_rejects_out_of_range_and_other_tilesets_refs_survive() {
    let mut project = project_with_collection();
    let mut add = AddTilesetImageCommand::new(TilesetDefId(1), image("assets/a.png", 8, 8));
    add.apply(&mut project).unwrap();

    let mut other = EntityDef::default();
    other.id = EntityDefId(7);
    other.tile = Some(TileRef::new(TilesetDefId(99), 0));
    project.defs.entities.push(other);

    let mut remove = RemoveTilesetImageCommand::new(TilesetDefId(1), 0);
    remove.apply(&mut project).unwrap();
    assert_eq!(
        project
            .defs
            .entity(EntityDefId(7))
            .unwrap()
            .tile
            .unwrap()
            .tile_id,
        0,
        "refs to other tilesets are untouched"
    );

    let mut bad = RemoveTilesetImageCommand::new(TilesetDefId(1), 5);
    assert!(bad.apply(&mut project).is_err());
}
