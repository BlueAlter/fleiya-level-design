//! Advanced LDtk layer operations: baking Auto-Layers to Tiles and moving Entities across layers.

use mv_core::command::{Command, DocKind};
use mv_core::defs::LayerDef;
use mv_core::error::CoreError;
use mv_core::grid::Grid;
use mv_core::id::{LayerDefId, LevelId};
use mv_core::layer::{EntityInstance, LayerData, LayerKind, TileRef};
use mv_core::project::Project;

/// Bakes an Auto-Layer (`LayerKind::Auto`) or IntGrid+Tileset layer into a static `LayerKind::Tiles` layer.
#[derive(Debug, Clone)]
pub struct BakeAutoLayerCommand {
    layer_id: LayerDefId,
    seed: u64,
    prev_def: Option<LayerDef>,
    prev_level_layers: Vec<(LevelId, LayerData)>,
}

impl BakeAutoLayerCommand {
    /// Creates a command baking `layer_id` with deterministic evaluation `seed`.
    pub fn new(layer_id: LayerDefId, seed: u64) -> Self {
        Self {
            layer_id,
            seed,
            prev_def: None,
            prev_level_layers: Vec::new(),
        }
    }
}

impl Command for BakeAutoLayerCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let def = p
            .defs
            .layer(self.layer_id)
            .cloned()
            .ok_or_else(|| CoreError::DefNotFound(format!("LayerDef {:?}", self.layer_id)))?;
        if !def.uses_auto_rules() {
            return Err(CoreError::DefNotFound(
                "Only Auto-Layers or IntGrid layers with a bound Tileset can be baked.".into(),
            ));
        }
        let tileset_id = def.primary_tileset_id().ok_or_else(|| {
            CoreError::DefNotFound("Layer must have a bound Tileset to bake auto-tiles.".into())
        })?;
        let source_id = match def.kind {
            LayerKind::Auto => def.auto_source_layer_def_id.ok_or_else(|| {
                CoreError::DefNotFound(
                    "Auto-Layer requires a Source IntGrid layer before baking.".into(),
                )
            })?,
            _ => def.id,
        };
        let source_values = p
            .defs
            .layer(source_id)
            .map(|l| l.int_grid_values.clone())
            .unwrap_or_default();

        self.prev_def = Some(def.clone());
        self.prev_level_layers.clear();

        let killed_by_id = def.auto_tiles_killed_by_other_layer_id;

        for world in &mut p.worlds {
            for level in &mut world.levels {
                let Some(idx) = level.layers.iter().position(|l| l.def_id == self.layer_id) else {
                    continue;
                };
                self.prev_level_layers
                    .push((level.id, level.layers[idx].data.clone()));

                let cols = (level.size_px.x / def.grid_size.x.max(1)).max(1);
                let rows = (level.size_px.y / def.grid_size.y.max(1)).max(1);
                let mut tile_grid: Grid<Option<TileRef>> = Grid::new(cols, rows, None);

                if let Some(LayerData::IntGrid(src_grid)) = level.layer(source_id).map(|l| &l.data)
                {
                    let killer_grid = killed_by_id.and_then(|kid| {
                        level.layer(kid).and_then(|l| match &l.data {
                            LayerData::IntGrid(g) => Some(g),
                            _ => None,
                        })
                    });
                    let evaluated = mv_core::auto_rules_eval::evaluate_auto_rules_with_excludes(
                        src_grid,
                        &source_values,
                        &def.auto_rule_groups,
                        &def.exclude_tiles,
                        &[],
                        killer_grid,
                        self.seed,
                    );
                    for et in evaluated {
                        if let (Ok(gx), Ok(gy)) = (u32::try_from(et.x), u32::try_from(et.y)) {
                            let _ = tile_grid.set(
                                gx,
                                gy,
                                Some(TileRef {
                                    tileset_id: et.tileset_id.unwrap_or(tileset_id),
                                    tile_id: et.tile_id,
                                    flip_x: et.flip_x,
                                    flip_y: et.flip_y,
                                }),
                            );
                        }
                    }
                }

                level.layers[idx].data = LayerData::Tiles(tile_grid);
            }
        }

        if let Some(layer_def) = p.defs.layer_mut(self.layer_id) {
            layer_def.kind = LayerKind::Tiles;
            layer_def.auto_source_layer_def_id = None;
            layer_def.auto_tiles_killed_by_other_layer_id = None;
            layer_def.auto_rule_groups.clear();
            layer_def.int_grid_values.clear();
            layer_def.int_grid_value_groups.clear();
        }
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some(prev) = self.prev_def.take() {
            if let Some(slot) = p.defs.layer_mut(self.layer_id) {
                *slot = prev;
            }
        }
        for (level_id, prev_data) in self.prev_level_layers.drain(..) {
            if let Some(level) = p.level_mut(level_id) {
                if let Some(layer) = level.layer_mut(self.layer_id) {
                    layer.data = prev_data;
                }
            }
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        "Bake Auto-Layer to Tiles".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::LayerDef(self.layer_id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Moves all entity instances from one `Entities` layer definition to another across every level.
#[derive(Debug, Clone)]
pub struct MoveEntitiesToLayerCommand {
    from_layer_id: LayerDefId,
    to_layer_id: LayerDefId,
    /// Snapshot per level `(level_id, prev_from_entities, prev_to_entities)`.
    snapshots: Vec<(LevelId, Vec<EntityInstance>, Vec<EntityInstance>)>,
}

impl MoveEntitiesToLayerCommand {
    /// Creates a command moving all entities from `from_layer_id` to `to_layer_id`.
    pub fn new(from_layer_id: LayerDefId, to_layer_id: LayerDefId) -> Self {
        Self {
            from_layer_id,
            to_layer_id,
            snapshots: Vec::new(),
        }
    }
}

impl Command for MoveEntitiesToLayerCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        if self.from_layer_id == self.to_layer_id {
            return Err(CoreError::DefNotFound(
                "Source and target Entities layers must be different.".into(),
            ));
        }
        let from_kind = p
            .defs
            .layer(self.from_layer_id)
            .map(|l| l.kind)
            .ok_or_else(|| CoreError::DefNotFound(format!("LayerDef {:?}", self.from_layer_id)))?;
        let to_kind = p
            .defs
            .layer(self.to_layer_id)
            .map(|l| l.kind)
            .ok_or_else(|| CoreError::DefNotFound(format!("LayerDef {:?}", self.to_layer_id)))?;
        if from_kind != LayerKind::Entities || to_kind != LayerKind::Entities {
            return Err(CoreError::DefNotFound(
                "Both layers must have kind Entities.".into(),
            ));
        }

        self.snapshots.clear();
        for world in &mut p.worlds {
            for level in &mut world.levels {
                let from_entities = match level.layer(self.from_layer_id).map(|l| &l.data) {
                    Some(LayerData::Entities(v)) => v.clone(),
                    _ => continue,
                };
                if from_entities.is_empty() {
                    continue;
                }
                let to_entities = match level.layer(self.to_layer_id).map(|l| &l.data) {
                    Some(LayerData::Entities(v)) => v.clone(),
                    _ => continue,
                };
                self.snapshots
                    .push((level.id, from_entities.clone(), to_entities));

                if let Some(from_inst) = level.layer_mut(self.from_layer_id) {
                    from_inst.data = LayerData::Entities(Vec::new());
                }
                if let Some(to_inst) = level.layer_mut(self.to_layer_id) {
                    if let LayerData::Entities(ref mut target_vec) = to_inst.data {
                        target_vec.extend(from_entities);
                    }
                }
            }
        }
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        for (level_id, prev_from, prev_to) in self.snapshots.drain(..) {
            if let Some(level) = p.level_mut(level_id) {
                if let Some(from_inst) = level.layer_mut(self.from_layer_id) {
                    from_inst.data = LayerData::Entities(prev_from);
                }
                if let Some(to_inst) = level.layer_mut(self.to_layer_id) {
                    to_inst.data = LayerData::Entities(prev_to);
                }
            }
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        "Move Entities to Layer".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::LayerDef(self.from_layer_id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Updates per-level `LayerInstance` properties (`visible`, `opacity`, `px_offset`, `doc`)
/// without modifying the global `LayerDef` in the Layers workspace.
#[derive(Debug, Clone)]
pub struct UpdateLayerInstanceCommand {
    level_id: mv_core::id::LevelId,
    layer_def_id: LayerDefId,
    visible: bool,
    opacity: f32,
    px_offset: glam::IVec2,
    doc: Option<String>,
    previous: Option<(bool, f32, glam::IVec2, Option<String>)>,
    stroke_id: Option<u64>,
}

impl UpdateLayerInstanceCommand {
    /// Creates a command updating per-level layer instance properties.
    pub fn new(
        level_id: mv_core::id::LevelId,
        layer_def_id: LayerDefId,
        visible: bool,
        opacity: f32,
        px_offset: glam::IVec2,
        doc: Option<String>,
    ) -> Self {
        Self {
            level_id,
            layer_def_id,
            visible,
            opacity: opacity.clamp(0.0, 1.0),
            px_offset,
            doc,
            previous: None,
            stroke_id: None,
        }
    }

    /// Creates a command that merges consecutive edits sharing `stroke_id`.
    pub fn with_stroke(
        level_id: mv_core::id::LevelId,
        layer_def_id: LayerDefId,
        visible: bool,
        opacity: f32,
        px_offset: glam::IVec2,
        doc: Option<String>,
        stroke_id: u64,
    ) -> Self {
        Self {
            stroke_id: Some(stroke_id),
            ..Self::new(level_id, layer_def_id, visible, opacity, px_offset, doc)
        }
    }
}

impl Command for UpdateLayerInstanceCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let level = p
            .level_mut(self.level_id)
            .ok_or(CoreError::LevelNotFound(self.level_id))?;
        let layer = level
            .layer_mut(self.layer_def_id)
            .ok_or(CoreError::LayerNotFound(self.layer_def_id))?;
        if self.previous.is_none() {
            self.previous = Some((
                layer.visible,
                layer.opacity,
                layer.px_offset,
                layer.doc.clone(),
            ));
        }
        layer.visible = self.visible;
        layer.opacity = self.opacity.clamp(0.0, 1.0);
        layer.px_offset = self.px_offset;
        layer.doc = self.doc.clone();
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some((vis, op, off, ref doc)) = self.previous {
            if let Some(layer) = p
                .level_mut(self.level_id)
                .and_then(|l| l.layer_mut(self.layer_def_id))
            {
                layer.visible = vis;
                layer.opacity = op;
                layer.px_offset = off;
                layer.doc = doc.clone();
            }
        }
    }

    fn merge(&mut self, next: &dyn Command) -> bool {
        let Some(other) = next.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if self.level_id == other.level_id
            && self.layer_def_id == other.layer_def_id
            && self.stroke_id.is_some()
            && self.stroke_id == other.stroke_id
        {
            self.visible = other.visible;
            self.opacity = other.opacity;
            self.px_offset = other.px_offset;
            self.doc = other.doc.clone();
            return true;
        }
        false
    }

    fn label(&self) -> String {
        "Edit Layer Instance".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::Level(self.level_id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Rerolls the auto-rule random seed of one layer instance in one level.
///
/// If the level does not yet contain an instance for `layer_def_id` (and the
/// layer definition exists), this command creates the instance with `seed` so
/// that undo removes it again cleanly.
#[derive(Debug, Clone)]
pub struct RerollAutoSeedCommand {
    level_id: LevelId,
    layer_def_id: LayerDefId,
    seed: u64,
    previous: Option<u64>,
    created_instance: bool,
    prev_next_iid: Option<Option<u64>>,
    next_iid_after: Option<Option<u64>>,
}

impl RerollAutoSeedCommand {
    /// Creates a command that sets the layer instance auto seed to `seed`.
    pub fn new(level_id: LevelId, layer_def_id: LayerDefId, seed: u64) -> Self {
        Self {
            level_id,
            layer_def_id,
            seed,
            previous: None,
            created_instance: false,
            prev_next_iid: None,
            next_iid_after: None,
        }
    }
}

impl Command for RerollAutoSeedCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let def_info = p
            .defs
            .layer(self.layer_def_id)
            .map(|d| (d.kind, d.grid_size));
        let level_size = p
            .level(self.level_id)
            .ok_or(CoreError::LevelNotFound(self.level_id))?
            .size_px;

        if let Some(layer) = p
            .level_mut(self.level_id)
            .and_then(|l| l.layer_mut(self.layer_def_id))
        {
            if self.previous.is_none() {
                self.previous = Some(layer.auto_seed);
            }
            layer.auto_seed = self.seed;
            return Ok(());
        }

        let Some((kind, grid_size)) = def_info else {
            return Err(CoreError::LayerNotFound(self.layer_def_id));
        };

        let cell_w = (level_size.x / grid_size.x.max(1)).max(1);
        let cell_h = (level_size.y / grid_size.y.max(1)).max(1);
        let data = match kind {
            LayerKind::IntGrid => LayerData::IntGrid(Grid::new(cell_w, cell_h, 0)),
            LayerKind::Tiles => LayerData::Tiles(Grid::new(cell_w, cell_h, None)),
            LayerKind::Entities => LayerData::Entities(Vec::new()),
            LayerKind::Auto => LayerData::Auto,
        };

        self.prev_next_iid = Some(p.next_iid);
        let mut instance = mv_core::layer::LayerInstance::new(self.layer_def_id, data);
        instance.iid = p.allocate_iid();
        if self.next_iid_after.is_none() {
            self.next_iid_after = Some(p.next_iid);
        } else {
            p.next_iid = self.next_iid_after.flatten();
        }
        instance.auto_seed = self.seed;

        let level = p
            .level_mut(self.level_id)
            .ok_or(CoreError::LevelNotFound(self.level_id))?;
        level.layers.push(instance);
        self.created_instance = true;
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if self.created_instance {
            self.created_instance = false;
            if let Some(level) = p.level_mut(self.level_id) {
                if let Some(idx) = level
                    .layers
                    .iter()
                    .position(|l| l.def_id == self.layer_def_id)
                {
                    level.layers.remove(idx);
                }
            }
            if let Some(prev_next) = self.prev_next_iid {
                p.next_iid = prev_next;
            }
            return;
        }

        if let Some(prev) = self.previous {
            if let Some(layer) = p
                .level_mut(self.level_id)
                .and_then(|l| l.layer_mut(self.layer_def_id))
            {
                layer.auto_seed = prev;
            }
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        "Randomize Auto Layer".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::Level(self.level_id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use glam::UVec2;
    use mv_core::layer::LayerInstance;
    use mv_core::level::Level;
    use mv_core::world::World;

    use super::*;

    fn make_project_with_auto_layer() -> (Project, LevelId, LayerDefId) {
        let mut project = Project::new("AutoSeedTest");
        let layer_id = LayerDefId(5);
        let level_id = LevelId(10);

        let mut world = World::new(mv_core::id::WorldId(1), "Main");
        let mut level = Level::new(level_id, "Level_0", UVec2::new(64, 64));
        level
            .layers
            .push(LayerInstance::new(layer_id, LayerData::Auto));
        world.levels.push(level);
        project.worlds.push(world);
        (project, level_id, layer_id)
    }

    #[test]
    fn reroll_auto_seed_applies_and_reverts() {
        let (mut project, level_id, layer_id) = make_project_with_auto_layer();
        assert_eq!(
            project
                .level(level_id)
                .and_then(|l| l.layer(layer_id))
                .map(|i| i.auto_seed),
            Some(0)
        );

        let mut cmd = RerollAutoSeedCommand::new(level_id, layer_id, 1);
        cmd.apply(&mut project).expect("apply should succeed");
        assert_eq!(
            project
                .level(level_id)
                .and_then(|l| l.layer(layer_id))
                .map(|i| i.auto_seed),
            Some(1)
        );

        cmd.revert(&mut project);
        assert_eq!(
            project
                .level(level_id)
                .and_then(|l| l.layer(layer_id))
                .map(|i| i.auto_seed),
            Some(0)
        );
    }

    #[test]
    fn reroll_auto_seed_creates_missing_instance_and_undo_removes_it() {
        let mut project = Project::new("AutoSeedCreateTest");
        let layer_id = LayerDefId(5);
        let level_id = LevelId(10);

        let mut def = LayerDef::new(layer_id, "Props", LayerKind::Auto);
        def.auto_rule_groups
            .push(mv_core::auto_rules::AutoLayerRuleGroup::new(
                mv_core::id::AutoRuleGroupId(1),
                "Default",
            ));
        def.tileset_id = Some(mv_core::id::TilesetDefId(3));
        project.defs.layers.push(def);

        let mut world = World::new(mv_core::id::WorldId(1), "Main");
        world
            .levels
            .push(Level::new(level_id, "Level_0", UVec2::new(64, 64)));
        project.worlds.push(world);

        assert!(project
            .level(level_id)
            .and_then(|l| l.layer(layer_id))
            .is_none());

        let seed = mv_core::layer::random_auto_seed();
        let mut cmd = RerollAutoSeedCommand::new(level_id, layer_id, seed);
        cmd.apply(&mut project)
            .expect("apply should create instance");
        assert_eq!(
            project
                .level(level_id)
                .and_then(|l| l.layer(layer_id))
                .map(|i| i.auto_seed),
            Some(seed)
        );
        assert_ne!(seed, 0);

        cmd.revert(&mut project);
        assert!(project
            .level(level_id)
            .and_then(|l| l.layer(layer_id))
            .is_none());
    }

    #[test]
    fn reroll_auto_seed_reports_missing_level_or_layer() {
        let (mut project, level_id, layer_id) = make_project_with_auto_layer();

        let mut bad_level = RerollAutoSeedCommand::new(LevelId(999), layer_id, 7);
        assert!(matches!(
            bad_level.apply(&mut project),
            Err(CoreError::LevelNotFound(LevelId(999)))
        ));

        let mut bad_layer = RerollAutoSeedCommand::new(level_id, LayerDefId(999), 7);
        assert!(matches!(
            bad_layer.apply(&mut project),
            Err(CoreError::LayerNotFound(LayerDefId(999)))
        ));
    }
}
