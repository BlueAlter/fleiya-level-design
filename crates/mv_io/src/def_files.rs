//! Per-kind definition files: `entity.mve`, `enum.mvn`, `tilesets/*.mvt`,
//! `layers/*.mvl`.
//!
//! The project file stores ordered [`DefRefs`]; these files store the
//! definitions themselves. Identity is always the stable id, never the path.

use crate::enum_file::read_png_dimensions;
use crate::error::IoError;
use crate::format::{DefRef, DefRefs};
use crate::io::{format_json, write_file_atomic};
use mv_core::defs::Definitions;
use mv_core::{EntityDef, EnumDef, LayerDef, Project, TilesetDef};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Format tag written into `entity.mve`.
pub const ENTITY_FORMAT: &str = "mapveil.entity";
/// Format tag written into `enum.mvn`.
pub const ENUM_FORMAT: &str = "mapveil.enum";
/// Format tag written into every `tilesets/*.mvt`.
pub const TILESET_FORMAT: &str = "mapveil.tileset";
/// Format tag written into every `layers/*.mvl`.
pub const LAYER_FORMAT: &str = "mapveil.layer";

/// Fixed file holding every entity definition.
pub const ENTITY_FILE: &str = "entity.mve";
/// Fixed file holding every enum definition.
pub const ENUM_FILE: &str = "enum.mvn";
/// Folder holding one `.mvt` per tileset.
pub const TILESETS_DIR: &str = "tilesets";
/// Folder holding one `.mvl` per layer.
pub const LAYERS_DIR: &str = "layers";

/// Schema version of the definition files.
pub const DEF_FILE_VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct EntityDefFile {
    format: String,
    version: u32,
    entities: Vec<EntityDef>,
}

#[derive(Serialize, Deserialize)]
struct EnumDefFile {
    format: String,
    version: u32,
    enums: Vec<EnumDef>,
}

#[derive(Serialize, Deserialize)]
struct TilesetDefFile {
    format: String,
    version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    image_size: Option<[u32; 2]>,
    tileset: TilesetDef,
}

#[derive(Serialize, Deserialize)]
struct LayerDefFile {
    format: String,
    version: u32,
    layer: LayerDef,
}

/// Writes every definition file for `project` and returns the ordered refs
/// that belong in the project file.
pub fn write_def_files(project: &Project, project_dir: &Path) -> Result<DefRefs, IoError> {
    let mut refs = DefRefs::default();

    write_json(
        &project_dir.join(ENTITY_FILE),
        &EntityDefFile {
            format: ENTITY_FORMAT.to_string(),
            version: DEF_FILE_VERSION,
            entities: project.defs.entities.clone(),
        },
    )?;
    refs.entities = project
        .defs
        .entities
        .iter()
        .map(|def| DefRef {
            id: def.id,
            file: ENTITY_FILE.to_string(),
        })
        .collect();

    write_json(
        &project_dir.join(ENUM_FILE),
        &EnumDefFile {
            format: ENUM_FORMAT.to_string(),
            version: DEF_FILE_VERSION,
            enums: project.defs.enums.clone(),
        },
    )?;
    refs.enums = project
        .defs
        .enums
        .iter()
        .map(|def| DefRef {
            id: def.id,
            file: ENUM_FILE.to_string(),
        })
        .collect();

    let tileset_stems = assign_stems(
        &project
            .defs
            .tilesets
            .iter()
            .map(|def| (def.id.raw(), def.name.as_str()))
            .collect::<Vec<_>>(),
    );
    for (def, stem) in project.defs.tilesets.iter().zip(tileset_stems) {
        let file = format!("{TILESETS_DIR}/{stem}.mvt");
        let image_size = if def.is_collection() {
            None
        } else {
            read_png_dimensions(&project_dir.join(&def.path)).map(|(width, height)| [width, height])
        };

        let mut file_def = def.clone();
        if let Some(collection) = file_def.collection.as_mut() {
            for image in &mut collection.images {
                image.path = relative_path(TILESETS_DIR, &image.path);
            }
        } else {
            file_def.path = relative_path(TILESETS_DIR, &def.path);
        }
        write_json(
            &project_dir.join(&file),
            &TilesetDefFile {
                format: TILESET_FORMAT.to_string(),
                version: DEF_FILE_VERSION,
                image_size,
                tileset: file_def,
            },
        )?;
        refs.tilesets.push(DefRef { id: def.id, file });
    }

    let layer_stems = assign_stems(
        &project
            .defs
            .layers
            .iter()
            .map(|def| (def.id.raw(), def.name.as_str()))
            .collect::<Vec<_>>(),
    );
    for (def, stem) in project.defs.layers.iter().zip(layer_stems) {
        let file = format!("{LAYERS_DIR}/{stem}.mvl");
        write_json(
            &project_dir.join(&file),
            &LayerDefFile {
                format: LAYER_FORMAT.to_string(),
                version: DEF_FILE_VERSION,
                layer: def.clone(),
            },
        )?;
        refs.layers.push(DefRef { id: def.id, file });
    }

    Ok(refs)
}

/// Reads the definitions referenced by `refs`. Ref order is preserved.
pub fn read_def_files(project_dir: &Path, refs: &DefRefs) -> Result<Definitions, IoError> {
    let mut defs = Definitions::new();

    let mut entity_file: Option<Vec<EntityDef>> = None;
    for reference in &refs.entities {
        let path = project_dir.join(&reference.file);
        if entity_file.is_none() {
            let parsed: EntityDefFile = read_json(&path, ENTITY_FORMAT)?;
            entity_file = Some(parsed.entities);
        }
        let Some(list) = entity_file.as_ref() else {
            continue;
        };
        defs.entities.push(find_def(
            list,
            |def| def.id == reference.id,
            reference.id.raw(),
            &path,
        )?);
    }

    let mut enum_file: Option<Vec<EnumDef>> = None;
    for reference in &refs.enums {
        let path = project_dir.join(&reference.file);
        if enum_file.is_none() {
            let parsed: EnumDefFile = read_json(&path, ENUM_FORMAT)?;
            enum_file = Some(parsed.enums);
        }
        let Some(list) = enum_file.as_ref() else {
            continue;
        };
        defs.enums.push(find_def(
            list,
            |def| def.id == reference.id,
            reference.id.raw(),
            &path,
        )?);
    }

    for reference in &refs.tilesets {
        let path = project_dir.join(&reference.file);
        let parsed: TilesetDefFile = read_json(&path, TILESET_FORMAT)?;
        if parsed.tileset.id != reference.id {
            return Err(IoError::Corrupt {
                path,
                details: format!(
                    "expected tileset id {}, found {}",
                    reference.id.raw(),
                    parsed.tileset.id.raw()
                ),
            });
        }

        let mut def = parsed.tileset;
        if let Some(collection) = def.collection.as_mut() {
            for image in &mut collection.images {
                image.path = resolve_path(TILESETS_DIR, &image.path);
            }
        } else {
            def.path = resolve_path(TILESETS_DIR, &def.path);
            warn_on_image_size_mismatch(project_dir, &def, parsed.image_size);
        }
        defs.tilesets.push(def);
    }

    for reference in &refs.layers {
        let path = project_dir.join(&reference.file);
        let parsed: LayerDefFile = read_json(&path, LAYER_FORMAT)?;
        if parsed.layer.id != reference.id {
            return Err(IoError::Corrupt {
                path,
                details: format!(
                    "expected layer id {}, found {}",
                    reference.id.raw(),
                    parsed.layer.id.raw()
                ),
            });
        }
        defs.layers.push(parsed.layer);
    }

    Ok(defs)
}

/// Deletes `.mvt`/`.mvl` files under `tilesets/` and `layers/` that no ref
/// points at. Other files (including every `.png`) are never touched.
pub fn prune_def_files(project_dir: &Path, refs: &DefRefs) {
    prune_folder(
        &project_dir.join(TILESETS_DIR),
        "mvt",
        refs.tilesets.iter().map(|reference| &reference.file),
    );
    prune_folder(
        &project_dir.join(LAYERS_DIR),
        "mvl",
        refs.layers.iter().map(|reference| &reference.file),
    );
}

fn prune_folder<'a>(dir: &Path, extension: &str, refs: impl Iterator<Item = &'a String>) {
    let referenced: Vec<&str> = refs
        .map(|file| file.rsplit('/').next().unwrap_or(file.as_str()))
        .collect();

    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return,
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some(extension) {
            continue;
        }
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        if referenced.contains(&name) {
            continue;
        }
        if let Err(error) = fs::remove_file(&path) {
            tracing::warn!(
                path = %path.display(),
                error = %error,
                "Failed to prune orphaned definition file"
            );
        }
    }
}

/// Derives one file stem per definition, in id order. Names are cosmetic:
/// identity is the id held inside the file.
pub fn assign_stems(entries: &[(u64, &str)]) -> Vec<String> {
    let mut used: Vec<String> = Vec::with_capacity(entries.len());
    let mut stems = Vec::with_capacity(entries.len());

    for (id, name) in entries {
        let mut base = sanitize_stem(name);
        if base.is_empty() {
            base = format!("def_{id}");
        }
        if is_windows_reserved(&base) {
            base.insert(0, '_');
        }
        if base.len() > 60 {
            base.truncate(60);
            base = base.trim_end_matches(['_', ' ']).to_string();
        }

        let mut stem = base.clone();
        if used.iter().any(|other| other.eq_ignore_ascii_case(&stem)) {
            stem = format!("{base}_{id}");
        }
        used.push(stem.clone());
        stems.push(stem);
    }

    stems
}

fn sanitize_stem(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        let mapped = if ch.is_ascii_alphanumeric() || ch == ' ' || ch == '-' {
            ch
        } else {
            '_'
        };
        if mapped == '_' && out.ends_with('_') {
            continue;
        }
        out.push(mapped);
    }
    out.trim_matches([' ', '_']).replace(' ', "_")
}

fn is_windows_reserved(stem: &str) -> bool {
    let lower = stem.to_ascii_lowercase();
    matches!(lower.as_str(), "con" | "prn" | "aux" | "nul")
        || lower.strip_prefix("com").is_some_and(is_single_digit)
        || lower.strip_prefix("lpt").is_some_and(is_single_digit)
}

fn is_single_digit(value: &str) -> bool {
    value.len() == 1 && value.as_bytes().first().is_some_and(u8::is_ascii_digit)
}

/// Expresses the project-root-relative `target` relative to `from_dir`.
/// Both arguments use `/` separators.
pub fn relative_path(from_dir: &str, target: &str) -> String {
    if target.is_empty() || is_absolute_path(target) {
        return target.to_string();
    }

    let from: Vec<&str> = split_components(from_dir);
    let to: Vec<&str> = split_components(target);
    let common = from
        .iter()
        .zip(&to)
        .take_while(|(left, right)| left == right)
        .count();

    let mut parts: Vec<&str> = vec![".."; from.len().saturating_sub(common)];
    if let Some(rest) = to.get(common..) {
        parts.extend_from_slice(rest);
    }
    if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

/// Resolves `relative` against `base_dir`. Both arguments use `/` separators.
pub fn resolve_path(base_dir: &str, relative: &str) -> String {
    if relative.is_empty() || is_absolute_path(relative) {
        return relative.to_string();
    }

    let mut parts: Vec<&str> = split_components(base_dir);
    for component in relative.split('/') {
        match component {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn split_components(path: &str) -> Vec<&str> {
    path.split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect()
}

fn is_absolute_path(path: &str) -> bool {
    path.starts_with('/') || path.starts_with('\\') || path.as_bytes().get(1) == Some(&b':')
}

fn check_envelope(
    path: &Path,
    found: Option<&str>,
    expected: &str,
    version: u32,
) -> Result<(), IoError> {
    match found {
        Some(found) if found == expected => {}
        Some(found) => {
            return Err(IoError::Corrupt {
                path: path.to_path_buf(),
                details: format!("expected format {expected}, found {found}"),
            });
        }
        None => {
            return Err(IoError::Corrupt {
                path: path.to_path_buf(),
                details: format!("missing format field (expected {expected})"),
            });
        }
    }
    if version > DEF_FILE_VERSION {
        return Err(IoError::UnsupportedVersion {
            version,
            max_supported: DEF_FILE_VERSION,
            path: path.to_path_buf(),
        });
    }
    Ok(())
}

fn find_def<T: Clone>(
    defs: &[T],
    matches: impl Fn(&T) -> bool,
    id: u64,
    path: &Path,
) -> Result<T, IoError> {
    defs.iter()
        .find(|def| matches(def))
        .cloned()
        .ok_or_else(|| IoError::Corrupt {
            path: path.to_path_buf(),
            details: format!("definition id {id} is not in this file"),
        })
}

fn warn_on_image_size_mismatch(project_dir: &Path, def: &TilesetDef, recorded: Option<[u32; 2]>) {
    let Some(recorded) = recorded else {
        return;
    };
    let Some((width, height)) = read_png_dimensions(&project_dir.join(&def.path)) else {
        return;
    };
    if recorded != [width, height] {
        tracing::warn!(
            tileset = %def.name,
            recorded = ?recorded,
            found = ?[width, height],
            "Tileset image size differs from the recorded size"
        );
    }
}

/// Reads one definition file, checking its `format` and `version` before the
/// typed parse so a swapped file reports itself instead of a missing field.
fn read_json<T: DeserializeOwned>(path: &Path, expected_format: &str) -> Result<T, IoError> {
    let content = fs::read_to_string(path).map_err(|error| {
        tracing::error!(path = %path.display(), error = %error, "Failed to read definition file");
        IoError::Fs {
            path: path.to_path_buf(),
            source: error,
        }
    })?;
    let value: serde_json::Value = serde_json::from_str(&content).map_err(|error| {
        tracing::error!(path = %path.display(), error = %error, "Failed to parse definition file");
        IoError::Json {
            path: path.to_path_buf(),
            source: error,
        }
    })?;

    let found = value.get("format").and_then(|format| format.as_str());
    let version = value
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0) as u32;
    check_envelope(path, found, expected_format, version)?;

    serde_json::from_value(value).map_err(|error| {
        tracing::error!(path = %path.display(), error = %error, "Failed to parse definition file");
        IoError::Json {
            path: path.to_path_buf(),
            source: error,
        }
    })
}

fn write_json<T: Serialize>(path: &Path, data: &T) -> Result<(), IoError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| IoError::Fs {
            path: parent.to_path_buf(),
            source: error,
        })?;
    }
    let json = format_json(data, path)?;
    write_file_atomic(path, json)
}

/// Returns the paths that [`write_def_files`] would produce for a definition
/// count. Used by the pruner tests and the sample rewrite tool.
pub fn def_file_paths(project_dir: &Path, refs: &DefRefs) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    paths.extend(refs.entities.iter().map(|reference| &reference.file));
    paths.extend(refs.enums.iter().map(|reference| &reference.file));
    paths.extend(refs.tilesets.iter().map(|reference| &reference.file));
    paths.extend(refs.layers.iter().map(|reference| &reference.file));
    paths
        .into_iter()
        .map(|file| project_dir.join(file))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stems_are_sanitized_and_unique() {
        let stems = assign_stems(&[
            (1, "Dungeon Tiles"),
            (2, "dungeon tiles"),
            (3, "a/b:c"),
            (4, ""),
            (5, "CON"),
            (6, "__walls__"),
        ]);

        assert_eq!(
            stems,
            vec![
                "Dungeon_Tiles".to_string(),
                "dungeon_tiles_2".to_string(),
                "a_b_c".to_string(),
                "def_4".to_string(),
                "_CON".to_string(),
                "walls".to_string(),
            ]
        );
    }

    #[test]
    fn stems_are_truncated() {
        let long = "a".repeat(120);
        let stems = assign_stems(&[(1, long.as_str())]);
        assert_eq!(stems.first().map(String::len), Some(60));
    }

    #[test]
    fn relative_and_resolve_round_trip() {
        let relative = relative_path(TILESETS_DIR, "assets/tilesets/dungeon.png");
        assert_eq!(relative, "../assets/tilesets/dungeon.png");
        assert_eq!(
            resolve_path(TILESETS_DIR, &relative),
            "assets/tilesets/dungeon.png"
        );

        assert_eq!(relative_path("a/b", "a/c/x.png"), "../c/x.png");
        assert_eq!(resolve_path("a/b", "../c/x.png"), "a/c/x.png");
        assert_eq!(relative_path("", "entity.mve"), "entity.mve");
        assert_eq!(resolve_path("", "entity.mve"), "entity.mve");
    }

    #[test]
    fn absolute_paths_are_preserved() {
        assert_eq!(
            relative_path(TILESETS_DIR, "C:/art/tiles.png"),
            "C:/art/tiles.png"
        );
        assert_eq!(
            resolve_path(TILESETS_DIR, "/art/tiles.png"),
            "/art/tiles.png"
        );
    }
}
