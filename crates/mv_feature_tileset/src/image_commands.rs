//! Commands that add and remove images inside an image-collection tileset.

use mv_core::command::{Command, DocKind};
use mv_core::defs::TilesetImage;
use mv_core::error::CoreError;
use mv_core::id::{EntityDefId, TilesetDefId};
use mv_core::layer::TileRef;
use mv_core::project::Project;

/// Appends one image to an image-collection tileset.
#[derive(Debug, Clone)]
pub struct AddTilesetImageCommand {
    tileset_id: TilesetDefId,
    image: TilesetImage,
    applied: bool,
}

impl AddTilesetImageCommand {
    /// Creates a command that adds `image` to the collection `tileset_id`.
    pub fn new(tileset_id: TilesetDefId, image: TilesetImage) -> Self {
        Self {
            tileset_id,
            image,
            applied: false,
        }
    }
}

impl Command for AddTilesetImageCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let ts = p
            .defs
            .tileset_mut(self.tileset_id)
            .ok_or_else(|| CoreError::DefNotFound(format!("TilesetDef {:?}", self.tileset_id)))?;
        let collection = ts.collection.as_mut().ok_or_else(|| {
            CoreError::InvalidOperation(format!(
                "TilesetDef {:?} is not an image collection",
                self.tileset_id
            ))
        })?;
        collection.images.push(self.image.clone());
        self.applied = true;
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if !self.applied {
            return;
        }
        self.applied = false;
        if let Some(collection) = p
            .defs
            .tileset_mut(self.tileset_id)
            .and_then(|ts| ts.collection.as_mut())
        {
            if collection.images.last() == Some(&self.image) {
                collection.images.pop();
            }
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        "Add Tileset Image".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::TilesetDef(self.tileset_id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Removes one image from an image-collection tileset, keeping tile-ID
/// references on entity definitions valid.
#[derive(Debug, Clone)]
pub struct RemoveTilesetImageCommand {
    tileset_id: TilesetDefId,
    index: usize,
    removed: Option<TilesetImage>,
    shifted_refs: Vec<(EntityDefId, Option<TileRef>)>,
}

impl RemoveTilesetImageCommand {
    /// Creates a command that removes the image at `index` from `tileset_id`.
    pub fn new(tileset_id: TilesetDefId, index: usize) -> Self {
        Self {
            tileset_id,
            index,
            removed: None,
            shifted_refs: Vec::new(),
        }
    }
}

impl Command for RemoveTilesetImageCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let ts = p
            .defs
            .tileset_mut(self.tileset_id)
            .ok_or_else(|| CoreError::DefNotFound(format!("TilesetDef {:?}", self.tileset_id)))?;
        let collection = ts.collection.as_mut().ok_or_else(|| {
            CoreError::InvalidOperation(format!(
                "TilesetDef {:?} is not an image collection",
                self.tileset_id
            ))
        })?;
        if self.index >= collection.images.len() {
            return Err(CoreError::InvalidOperation(format!(
                "Image index {} out of range for {:?}",
                self.index, self.tileset_id
            )));
        }
        self.removed = Some(collection.images.remove(self.index));
        self.shifted_refs.clear();
        for def in &mut p.defs.entities {
            let Some(tile) = def.tile else {
                continue;
            };
            if tile.tileset_id != self.tileset_id {
                continue;
            }
            let old = Some(tile);
            let tile_id = tile.tile_id as usize;
            if tile_id == self.index {
                def.tile = None;
                self.shifted_refs.push((def.id, old));
            } else if tile_id > self.index {
                def.tile = Some(TileRef {
                    tile_id: tile.tile_id - 1,
                    ..tile
                });
                self.shifted_refs.push((def.id, old));
            }
        }
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some(removed) = self.removed.take() {
            if let Some(collection) = p
                .defs
                .tileset_mut(self.tileset_id)
                .and_then(|ts| ts.collection.as_mut())
            {
                let at = self.index.min(collection.images.len());
                collection.images.insert(at, removed);
            }
        }
        for (id, old) in self.shifted_refs.drain(..) {
            if let Some(def) = p.defs.entities.iter_mut().find(|def| def.id == id) {
                def.tile = old;
            }
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        "Remove Tileset Image".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::TilesetDef(self.tileset_id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
