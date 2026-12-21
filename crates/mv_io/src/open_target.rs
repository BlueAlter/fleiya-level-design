//! Resolves any Mapveil project or asset file path (`.mvproj`, `.mvw`,
//! `.mvlevel`, `.mve`, `.mvn`, `.mvt`, `.mvl`) back to its owning project file
//! and target workspace/item.

use std::fs;
use std::path::{Path, PathBuf};

use mv_core::id::{LayerDefId, LevelId, TilesetDefId, WorldId};
use serde::Deserialize;

/// Which Mapveil document or workspace should open for a given file path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenedFileKind {
    /// Root `project.mvproj` (opens Editor workspace).
    Project,
    /// `worlds/<w>/world.mvw` (opens World mode).
    World(Option<WorldId>),
    /// `worlds/<w>/levels/*.mvlevel` (opens that Level in Editor).
    Level(Option<LevelId>),
    /// `entity.mve` (opens Entities workspace).
    Entity,
    /// `enum.mvn` (opens Enums workspace).
    Enum,
    /// `tilesets/*.mvt` (opens Tileset workspace).
    Tileset(Option<TilesetDefId>),
    /// `layers/*.mvl` (opens Layers workspace).
    Layer(Option<LayerDefId>),
}

/// Identifies the [`OpenedFileKind`] from a file path's extension.
///
/// For `.mvw`, `.mvlevel`, `.mvt`, and `.mvl`, attempts to read the file's
/// stable `id` so the editor can focus that exact item after opening.
pub fn classify_opened_file(path: &Path) -> Option<OpenedFileKind> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    match ext.as_str() {
        "mvproj" | "lcproj" => Some(OpenedFileKind::Project),
        "mvw" => Some(OpenedFileKind::World(read_top_level_id(path).map(WorldId))),
        "mvlevel" => Some(OpenedFileKind::Level(read_top_level_id(path).map(LevelId))),
        "mve" => Some(OpenedFileKind::Entity),
        "mvn" => Some(OpenedFileKind::Enum),
        "mvt" => Some(OpenedFileKind::Tileset(
            read_nested_id(path, "tileset").map(TilesetDefId),
        )),
        "mvl" => Some(OpenedFileKind::Layer(
            read_nested_id(path, "layer").map(LayerDefId),
        )),
        _ => None,
    }
}

/// Given any Mapveil file path (project or sub-file), locates the owning
/// `project.mvproj` by walking up parent directories and returns the pair
/// `(project_file, kind)`.
pub fn resolve_project_for_file(path: &Path) -> Option<(PathBuf, OpenedFileKind)> {
    let kind = classify_opened_file(path)?;
    if kind == OpenedFileKind::Project {
        return Some((path.to_path_buf(), kind));
    }
    let project_file = find_parent_project_file(path)?;
    Some((project_file, kind))
}

/// Walks up at most 6 ancestor directories looking for `project.mvproj`
/// (or any `*.mvproj` / `*.lcproj` if none is named `project.mvproj`).
pub fn find_parent_project_file(path: &Path) -> Option<PathBuf> {
    let mut dir = path.parent();
    for _ in 0..6 {
        let Some(current) = dir else {
            break;
        };
        let canonical = current.join("project.mvproj");
        if canonical.is_file() {
            return Some(canonical);
        }
        if let Ok(entries) = fs::read_dir(current) {
            for entry in entries.flatten() {
                let candidate = entry.path();
                if candidate.is_file() {
                    let is_proj = candidate
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| {
                            e.eq_ignore_ascii_case("mvproj") || e.eq_ignore_ascii_case("lcproj")
                        });
                    if is_proj {
                        return Some(candidate);
                    }
                }
            }
        }
        dir = current.parent();
    }
    None
}

#[derive(Deserialize)]
struct IdOnly {
    id: u64,
}

fn read_top_level_id(path: &Path) -> Option<u64> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str::<IdOnly>(&text).ok().map(|v| v.id)
}

fn read_nested_id(path: &Path, key: &str) -> Option<u64> {
    let text = fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    let id_val = value.get(key)?.get("id")?;
    id_val.as_u64()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_all_mapveil_extensions() {
        assert_eq!(
            classify_opened_file(Path::new("game/project.mvproj")),
            Some(OpenedFileKind::Project)
        );
        assert_eq!(
            classify_opened_file(Path::new("game/entity.mve")),
            Some(OpenedFileKind::Entity)
        );
        assert_eq!(
            classify_opened_file(Path::new("game/enum.mvn")),
            Some(OpenedFileKind::Enum)
        );
        assert_eq!(
            classify_opened_file(Path::new("game/worlds/w/world.mvw")),
            Some(OpenedFileKind::World(None))
        );
        assert_eq!(
            classify_opened_file(Path::new("game/worlds/w/levels/level_1.mvlevel")),
            Some(OpenedFileKind::Level(None))
        );
        assert_eq!(
            classify_opened_file(Path::new("game/tilesets/Dungeon.mvt")),
            Some(OpenedFileKind::Tileset(None))
        );
        assert_eq!(
            classify_opened_file(Path::new("game/layers/Ground.mvl")),
            Some(OpenedFileKind::Layer(None))
        );
        assert_eq!(classify_opened_file(Path::new("game/readme.md")), None);
    }

    #[test]
    fn resolves_parent_project_from_nested_level_and_reads_ids() {
        let base = std::env::temp_dir().join(format!("mv_open_target_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let levels_dir = base.join("worlds").join("world_1").join("levels");
        let tilesets_dir = base.join("tilesets");
        let layers_dir = base.join("layers");
        assert!(fs::create_dir_all(&levels_dir).is_ok());
        assert!(fs::create_dir_all(&tilesets_dir).is_ok());
        assert!(fs::create_dir_all(&layers_dir).is_ok());

        let proj = base.join("project.mvproj");
        assert!(fs::write(&proj, "{}").is_ok());

        let level = levels_dir.join("level_42.mvlevel");
        assert!(fs::write(&level, r#"{"id": 42}"#).is_ok());
        assert_eq!(
            resolve_project_for_file(&level),
            Some((proj.clone(), OpenedFileKind::Level(Some(LevelId(42)))))
        );

        let world = base.join("worlds").join("world_1").join("world.mvw");
        assert!(fs::write(&world, r#"{"id": 7}"#).is_ok());
        assert_eq!(
            resolve_project_for_file(&world),
            Some((proj.clone(), OpenedFileKind::World(Some(WorldId(7)))))
        );

        let ts = tilesets_dir.join("Dungeon.mvt");
        assert!(fs::write(&ts, r#"{"tileset": {"id": 9}}"#).is_ok());
        assert_eq!(
            resolve_project_for_file(&ts),
            Some((proj.clone(), OpenedFileKind::Tileset(Some(TilesetDefId(9)))))
        );

        let layer = layers_dir.join("Ground.mvl");
        assert!(fs::write(&layer, r#"{"layer": {"id": 3}}"#).is_ok());
        assert_eq!(
            resolve_project_for_file(&layer),
            Some((proj.clone(), OpenedFileKind::Layer(Some(LayerDefId(3)))))
        );

        let enums = base.join("enum.mvn");
        assert!(fs::write(&enums, "{}").is_ok());
        assert_eq!(
            resolve_project_for_file(&enums),
            Some((proj, OpenedFileKind::Enum))
        );

        let _ = fs::remove_dir_all(&base);
    }
}
