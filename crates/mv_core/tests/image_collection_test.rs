use glam::UVec2;
use mv_core::defs::{Definitions, ImageCollectionDef, TilesetDef, TilesetImage};
use mv_core::id::TilesetDefId;

#[test]
fn new_collection_has_kind_and_no_atlas_path() {
    let ts = TilesetDef::new_collection(TilesetDefId(7), "Props");
    assert!(ts.is_collection());
    assert!(ts.images().is_empty());
    assert!(ts.path.is_empty());
    assert_eq!(ts.id, TilesetDefId(7));
}

#[test]
fn image_helpers_index_by_tile_id() {
    let mut ts = TilesetDef::new_collection(TilesetDefId(7), "Props");
    ts.collection = Some(ImageCollectionDef {
        images: vec![
            TilesetImage {
                path: "assets/coin.png".into(),
                size: UVec2::new(8, 8),
            },
            TilesetImage {
                path: "assets/hero.png".into(),
                size: UVec2::new(48, 64),
            },
        ],
    });
    assert_eq!(ts.image(1).unwrap().size, UVec2::new(48, 64));
    assert!(ts.image(2).is_none());
    let rect = ts.image_rect(1).unwrap();
    assert_eq!(
        (rect.tileset_id, rect.x, rect.y, rect.w, rect.h),
        (TilesetDefId(7), 0, 0, 48, 64)
    );
    let (path, rect) = ts.image_source(1).unwrap();
    assert_eq!(path, "assets/hero.png");
    assert_eq!(rect, ts.image_rect(1).unwrap());
    assert!(ts.image_source(0).is_some());
    assert!(ts.image_source(9).is_none());
}

#[test]
fn atlas_tileset_has_no_image_source() {
    let ts = TilesetDef::new(
        TilesetDefId(1),
        "Atlas",
        "assets/atlas.png",
        UVec2::splat(16),
    );
    assert!(!ts.is_collection());
    assert!(ts.image_source(0).is_none());
    assert!(ts.image_rect(0).is_none());
}

#[test]
fn atlas_tilesets_filter_excludes_collections() {
    let defs = Definitions {
        tilesets: vec![
            TilesetDef::new(
                TilesetDefId(1),
                "Atlas",
                "assets/atlas.png",
                UVec2::splat(16),
            ),
            TilesetDef::new_collection(TilesetDefId(2), "Props"),
        ],
        ..Default::default()
    };
    let ids: Vec<TilesetDefId> = defs.atlas_tilesets().map(|ts| ts.id).collect();
    assert_eq!(ids, vec![TilesetDefId(1)]);
}

#[test]
fn collection_serde_skips_the_field_for_atlases() {
    let atlas = TilesetDef::new(
        TilesetDefId(1),
        "Atlas",
        "assets/atlas.png",
        UVec2::splat(16),
    );
    let text = ron::to_string(&atlas).unwrap();
    assert!(
        !text.contains("collection"),
        "atlas JSON must not mention collection: {text}"
    );

    let empty = TilesetDef::new_collection(TilesetDefId(2), "Props");
    let text = ron::to_string(&empty).unwrap();
    assert!(
        text.contains("collection"),
        "empty collection must persist its kind: {text}"
    );
    let back: TilesetDef = ron::from_str(&text).unwrap();
    assert!(back.is_collection());
    assert!(back.images().is_empty());
}
