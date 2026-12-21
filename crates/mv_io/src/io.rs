//! Load and save logic for multi-file project workspaces.

use crate::def_files::{prune_def_files, read_def_files, write_def_files};
use crate::error::IoError;
use crate::format::{
    LevelFile, LevelManifestEntry, ProjectFile, WorldFile, WorldManifestEntry, LEVEL_EXT,
    LEVEL_FORMAT, PROJECT_FORMAT, WORLD_FILE, WORLD_FORMAT,
};
use mv_core::{Level, Project, World};
use std::fs;
use std::path::Path;

/// Version currently supported by this binary.
pub const SUPPORTED_VERSION: u32 = 4;

/// Version written to `world.mvw` and `.mvlevel` files. Version 2 added `iid`
/// fields to worlds, levels and their instances.
const WORLD_LEVEL_VERSION: u32 = 2;

/// Loads a multi-file project workspace from disk.
pub fn load_project(project_file: &Path) -> Result<Project, IoError> {
    let project_dir = project_file.parent().unwrap_or_else(|| Path::new("."));

    // 1. Read project.mvproj
    let proj_content = fs::read_to_string(project_file).map_err(|e| {
        tracing::error!(path = %project_file.display(), error = %e, "Failed to read project file");
        IoError::Fs {
            path: project_file.to_path_buf(),
            source: e,
        }
    })?;

    let project_file_data: ProjectFile = serde_json::from_str(&proj_content).map_err(|e| {
        tracing::error!(path = %project_file.display(), error = %e, "Failed to parse project JSON");
        IoError::Json {
            path: project_file.to_path_buf(),
            source: e,
        }
    })?;

    if project_file_data.version > SUPPORTED_VERSION {
        let err = IoError::UnsupportedVersion {
            version: project_file_data.version,
            max_supported: SUPPORTED_VERSION,
            path: project_file.to_path_buf(),
        };
        tracing::error!(%err, "Unsupported project version");
        return Err(err);
    }

    if let Some(format) = project_file_data.format.as_deref() {
        if format != PROJECT_FORMAT {
            return Err(IoError::Corrupt {
                path: project_file.to_path_buf(),
                details: format!("expected format {PROJECT_FORMAT}, found {format}"),
            });
        }
    }

    // Version 2 stores definitions in their own files; version 1 keeps them
    // inline. A ref list wins when both are present.
    let mut defs = match (&project_file_data.def_refs, &project_file_data.defs) {
        (Some(refs), _) => read_def_files(project_dir, refs)?,
        (None, Some(defs)) => defs.clone(),
        (None, None) => {
            return Err(IoError::Corrupt {
                path: project_file.to_path_buf(),
                details: "project file has neither def_refs nor defs".to_string(),
            });
        }
    };
    if defs.level_fields.is_empty() && !project_file_data.level_fields.is_empty() {
        defs.level_fields = project_file_data.level_fields;
    }

    let mut worlds = Vec::with_capacity(project_file_data.worlds.len());

    // 2. Load each world
    for world_entry in &project_file_data.worlds {
        let world_path = project_dir.join(&world_entry.file);
        let world_dir = world_path.parent().unwrap_or_else(|| Path::new("."));

        let world_content = fs::read_to_string(&world_path).map_err(|e| {
            tracing::error!(path = %world_path.display(), error = %e, "Failed to read world file");
            IoError::Fs {
                path: world_path.clone(),
                source: e,
            }
        })?;

        let world_file_data: WorldFile = serde_json::from_str(&world_content).map_err(|e| {
            tracing::error!(path = %world_path.display(), error = %e, "Failed to parse world JSON");
            IoError::Json {
                path: world_path.clone(),
                source: e,
            }
        })?;

        if world_file_data.version > SUPPORTED_VERSION {
            let err = IoError::UnsupportedVersion {
                version: world_file_data.version,
                max_supported: SUPPORTED_VERSION,
                path: world_path,
            };
            tracing::error!(%err, "Unsupported world version");
            return Err(err);
        }

        if let Some(format) = world_file_data.format.as_deref() {
            if format != WORLD_FORMAT {
                return Err(IoError::Corrupt {
                    path: world_path,
                    details: format!("expected format {WORLD_FORMAT}, found {format}"),
                });
            }
        }

        let mut levels = Vec::with_capacity(world_file_data.levels.len());

        // 3. Load each level in world
        for level_entry in &world_file_data.levels {
            let level_path = world_dir.join(&level_entry.file);

            let level_content = fs::read_to_string(&level_path).map_err(|e| {
                tracing::error!(path = %level_path.display(), error = %e, "Failed to read level file");
                IoError::Fs {
                    path: level_path.clone(),
                    source: e,
                }
            })?;

            let level_file_data: LevelFile = serde_json::from_str(&level_content).map_err(|e| {
                tracing::error!(path = %level_path.display(), error = %e, "Failed to parse level JSON");
                IoError::Json {
                    path: level_path.clone(),
                    source: e,
                }
            })?;

            if level_file_data.version > SUPPORTED_VERSION {
                let err = IoError::UnsupportedVersion {
                    version: level_file_data.version,
                    max_supported: SUPPORTED_VERSION,
                    path: level_path,
                };
                tracing::error!(%err, "Unsupported level version");
                return Err(err);
            }

            if let Some(format) = level_file_data.format.as_deref() {
                if format != LEVEL_FORMAT {
                    return Err(IoError::Corrupt {
                        path: level_path,
                        details: format!("expected format {LEVEL_FORMAT}, found {format}"),
                    });
                }
            }

            levels.push(Level {
                id: level_file_data.id,
                iid: level_file_data.iid,
                name: level_file_data.name,
                world_pos: level_file_data.world_pos,
                world_depth: level_file_data.world_depth,
                size_px: level_file_data.size_px,
                layers: level_file_data.layers,
                fields: level_file_data.fields,
                use_auto_identifier: false,
                bg_color: None,
                bg_rel_path: None,
                biome: level_file_data.biome,
            });
        }

        worlds.push(World {
            id: world_file_data.id,
            iid: world_file_data.iid,
            name: world_file_data.name,
            layout: world_file_data.layout,
            default_grid: world_file_data.default_grid,
            default_new_level_size: glam::UVec2::splat(256),
            levels,
            included_layer_tags: world_file_data.included_layer_tags,
            excluded_layer_tags: world_file_data.excluded_layer_tags,
            biome_enum_id: world_file_data.biome_enum_id,
        });
    }

    let mut project = Project {
        version: project_file_data.version,
        name: project_file_data.name,
        defs,
        worlds,
        settings: project_file_data.settings,
        next_entity_id: project_file_data.next_entity_id,
        iid: project_file_data.iid,
        iid_seed: project_file_data.iid_seed,
        next_iid: project_file_data.next_iid,
    };
    // Old files have no IIDs; fill them in memory and report the current
    // version so the next save writes the upgraded schema.
    if project_file_data.version < 4 {
        project.migrate_point_fields_px_to_cell();
    }
    project.ensure_iids();
    project.ensure_auto_seeds();
    project.version = SUPPORTED_VERSION;
    Ok(project)
}

/// Saves a project workspace to multi-file JSON on disk.
pub fn save_project(project: &Project, project_file: &Path) -> Result<(), IoError> {
    let project_dir = project_file.parent().unwrap_or_else(|| Path::new("."));

    fs::create_dir_all(project_dir).map_err(|e| {
        tracing::error!(path = %project_dir.display(), error = %e, "Failed to create project directory");
        IoError::Fs {
            path: project_dir.to_path_buf(),
            source: e,
        }
    })?;

    let mut world_manifest_entries = Vec::with_capacity(project.worlds.len());

    // 1. Save worlds and their levels
    for world in &project.worlds {
        let world_folder_name = format!("world_{}", world.id.raw());
        let rel_world_dir = Path::new("worlds").join(&world_folder_name);
        let abs_world_dir = project_dir.join(&rel_world_dir);
        let abs_levels_dir = abs_world_dir.join("levels");

        fs::create_dir_all(&abs_levels_dir).map_err(|e| {
            tracing::error!(path = %abs_levels_dir.display(), error = %e, "Failed to create levels directory");
            IoError::Fs {
                path: abs_levels_dir.clone(),
                source: e,
            }
        })?;

        let rel_world_file = rel_world_dir.join(WORLD_FILE);
        let abs_world_file = project_dir.join(&rel_world_file);

        let mut level_manifest_entries = Vec::with_capacity(world.levels.len());

        for level in &world.levels {
            let level_filename = format!("level_{}.{LEVEL_EXT}", level.id.raw());
            let rel_level_file = Path::new("levels").join(&level_filename);
            let abs_level_file = abs_world_dir.join(&rel_level_file);

            let level_file_data = LevelFile {
                format: Some(LEVEL_FORMAT.to_string()),
                version: WORLD_LEVEL_VERSION,
                id: level.id,
                iid: level.iid.clone(),
                name: level.name.clone(),
                world_pos: level.world_pos,
                world_depth: level.world_depth,
                size_px: level.size_px,
                layers: level.layers.clone(),
                fields: level.fields.clone(),
                biome: level.biome.clone(),
            };

            let level_json = format_json(&level_file_data, &abs_level_file)?;
            write_file_atomic(&abs_level_file, level_json)?;

            level_manifest_entries.push(LevelManifestEntry {
                id: level.id,
                name: level.name.clone(),
                world_pos: level.world_pos,
                world_depth: level.world_depth,
                file: format!("levels/{level_filename}"),
            });
        }

        let world_file_data = WorldFile {
            format: Some(WORLD_FORMAT.to_string()),
            version: WORLD_LEVEL_VERSION,
            id: world.id,
            iid: world.iid.clone(),
            name: world.name.clone(),
            layout: world.layout,
            default_grid: world.default_grid,
            included_layer_tags: world.included_layer_tags.clone(),
            excluded_layer_tags: world.excluded_layer_tags.clone(),
            biome_enum_id: world.biome_enum_id,
            levels: level_manifest_entries,
        };

        let world_json = format_json(&world_file_data, &abs_world_file)?;
        write_file_atomic(&abs_world_file, world_json)?;

        world_manifest_entries.push(WorldManifestEntry {
            id: world.id,
            name: world.name.clone(),
            file: format!("worlds/{world_folder_name}/{WORLD_FILE}"),
        });
    }

    // 2. Save definitions in their own files
    let def_refs = write_def_files(project, project_dir)?;

    // 3. Save project.mvproj
    let project_file_data = ProjectFile {
        format: Some(PROJECT_FORMAT.to_string()),
        version: SUPPORTED_VERSION,
        name: project.name.clone(),
        settings: project.settings.clone(),
        defs: None,
        def_refs: Some(def_refs.clone()),
        level_fields: project.defs.level_fields.clone(),
        worlds: world_manifest_entries,
        next_entity_id: project.next_entity_id,
        iid: project.iid.clone(),
        iid_seed: project.iid_seed,
        next_iid: project.next_iid,
    };

    let project_json = format_json(&project_file_data, project_file)?;
    write_file_atomic(project_file, project_json)?;

    // 4. Remove definition files nothing references any more. Runs last so a
    // crash leaves the previous project file pointing at existing files.
    prune_def_files(project_dir, &def_refs);

    Ok(())
}

pub(crate) fn format_json<T: serde::Serialize>(data: &T, path: &Path) -> Result<String, IoError> {
    serde_json::to_string_pretty(data)
        .map(|mut s| {
            s.push('\n');
            s
        })
        .map_err(|e| {
            tracing::error!(path = %path.display(), error = %e, "JSON formatting failed");
            IoError::Json {
                path: path.to_path_buf(),
                source: e,
            }
        })
}

pub(crate) fn write_file_atomic(path: &Path, content: String) -> Result<(), IoError> {
    let tmp_path = path.with_extension("tmp_atomic");
    fs::write(&tmp_path, content).map_err(|e| {
        tracing::error!(path = %tmp_path.display(), error = %e, "File write to temporary file failed");
        IoError::Fs {
            path: tmp_path.clone(),
            source: e,
        }
    })?;

    fs::rename(&tmp_path, path).map_err(|e| {
        tracing::error!(from = %tmp_path.display(), to = %path.display(), error = %e, "Atomic file rename failed");
        IoError::Fs {
            path: path.to_path_buf(),
            source: e,
        }
    })
}

/// Reads raw binary bytes of an asset or file from disk.
pub fn read_bytes(path: &Path) -> Result<Vec<u8>, IoError> {
    fs::read(path).map_err(|e| {
        tracing::error!(path = %path.display(), error = %e, "Failed to read file bytes");
        IoError::Fs {
            path: path.to_path_buf(),
            source: e,
        }
    })
}
