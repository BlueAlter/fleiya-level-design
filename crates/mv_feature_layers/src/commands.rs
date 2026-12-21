//! Commands for creating, updating, removing, and reordering Layer definitions and instances.

use mv_core::command::{Command, DocKind};
use mv_core::defs::LayerDef;
use mv_core::error::CoreError;
use mv_core::grid::Grid;
use mv_core::id::{LayerDefId, LevelId, WorldId};
use mv_core::layer::{LayerData, LayerInstance, LayerKind};
use mv_core::project::Project;

/// Records the location where a matching layer instance was inserted into a level.
pub type InsertedLevelLayer = (WorldId, LevelId, usize);

/// Records a layer instance removed from a level during cascading deletion.
pub type RemovedLayerInstance = (WorldId, LevelId, usize, LayerInstance);

/// Adds a new `LayerDef` to the project and instantiates corresponding layer instances across levels.
#[derive(Debug, Clone)]
pub struct AddLayerDefCommand {
    def: LayerDef,
    inserted_index: Option<usize>,
    inserted_level_layers: Vec<InsertedLevelLayer>,
    prev_next_iid: Option<Option<u64>>,
    next_iid_after: Option<Option<u64>>,
}

impl AddLayerDefCommand {
    /// Creates a command to add a new layer definition.
    pub fn new(def: LayerDef) -> Self {
        Self {
            def,
            inserted_index: None,
            inserted_level_layers: Vec::new(),
            prev_next_iid: None,
            next_iid_after: None,
        }
    }

    /// Accessor for the definition to be added.
    pub fn def(&self) -> &LayerDef {
        &self.def
    }
}

impl Command for AddLayerDefCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        if p.defs.layer(self.def.id).is_some() {
            return Err(CoreError::DefNotFound(format!(
                "LayerDef with id {:?} already exists",
                self.def.id
            )));
        }

        let idx = p.defs.layers.len();
        self.inserted_index = Some(idx);
        p.defs.layers.push(self.def.clone());

        self.prev_next_iid = Some(p.next_iid);
        let instance_count: usize = p
            .worlds
            .iter()
            .filter(|world| world.layer_matches(&self.def))
            .map(|world| world.levels.len())
            .sum();
        let mut new_iids = Vec::with_capacity(instance_count);
        for _ in 0..instance_count {
            new_iids.push(p.allocate_iid());
        }
        let mut new_iids = new_iids.into_iter();

        // Instantiate layer instance in each level matching LayerDef (filtered by World layer tags)
        self.inserted_level_layers.clear();
        for world in &mut p.worlds {
            if !world.layer_matches(&self.def) {
                continue;
            }
            for level in &mut world.levels {
                let cell_w = (level.size_px.x / self.def.grid_size.x.max(1)).max(1);
                let cell_h = (level.size_px.y / self.def.grid_size.y.max(1)).max(1);

                let data = match self.def.kind {
                    LayerKind::IntGrid => LayerData::IntGrid(Grid::new(cell_w, cell_h, 0)),
                    LayerKind::Tiles => LayerData::Tiles(Grid::new(cell_w, cell_h, None)),
                    LayerKind::Entities => LayerData::Entities(Vec::new()),
                    LayerKind::Auto => LayerData::Auto,
                };

                let mut instance = LayerInstance::new(self.def.id, data);
                if self.def.layer_has_auto_rules() {
                    instance.auto_seed = mv_core::layer::random_auto_seed();
                }
                if let Some(iid) = new_iids.next() {
                    instance.iid = iid;
                }
                let inst_idx = level.layers.len();
                level.layers.push(instance);
                self.inserted_level_layers
                    .push((world.id, level.id, inst_idx));
            }
        }
        if self.next_iid_after.is_none() {
            self.next_iid_after = Some(p.next_iid);
        } else {
            p.next_iid = self.next_iid_after.flatten();
        }

        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some(idx) = self.inserted_index.take() {
            if idx < p.defs.layers.len() && p.defs.layers[idx].id == self.def.id {
                p.defs.layers.remove(idx);
            } else if let Some(pos) = p.defs.layers.iter().position(|l| l.id == self.def.id) {
                p.defs.layers.remove(pos);
            }
        }

        for (world_id, level_id, idx) in self.inserted_level_layers.drain(..).rev() {
            if let Some(world) = p.world_mut(world_id) {
                if let Some(level) = world.level_mut(level_id) {
                    if idx < level.layers.len() && level.layers[idx].def_id == self.def.id {
                        level.layers.remove(idx);
                    } else if let Some(pos) =
                        level.layers.iter().position(|l| l.def_id == self.def.id)
                    {
                        level.layers.remove(pos);
                    }
                }
            }
        }

        if let Some(prev) = self.prev_next_iid.take() {
            p.next_iid = prev;
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        format!("Add Layer \"{}\"", self.def.name)
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::LayerDef(self.def.id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Updates an existing `LayerDef` properties and syncs matching level layer instances on kind/grid changes.
#[derive(Debug, Clone)]
pub struct UpdateLayerDefCommand {
    updated: LayerDef,
    stroke_id: Option<u64>,
    previous: Option<LayerDef>,
    previous_index: Option<usize>,
    previous_instances: Vec<RemovedLayerInstance>,
}

impl UpdateLayerDefCommand {
    /// Creates a command to update an existing layer definition.
    pub fn new(updated: LayerDef) -> Self {
        Self {
            updated,
            stroke_id: None,
            previous: None,
            previous_index: None,
            previous_instances: Vec::new(),
        }
    }

    /// Creates a mergeable command tagged with a continuous UI stroke identifier.
    pub fn with_stroke(updated: LayerDef, stroke_id: u64) -> Self {
        Self {
            updated,
            stroke_id: Some(stroke_id),
            previous: None,
            previous_index: None,
            previous_instances: Vec::new(),
        }
    }

    /// Accessor for the updated definition.
    pub fn updated(&self) -> &LayerDef {
        &self.updated
    }
}

fn rebuild_layer_data_for_update(
    old_data: &LayerData,
    new_kind: LayerKind,
    cell_w: u32,
    cell_h: u32,
) -> LayerData {
    match (old_data, new_kind) {
        (LayerData::IntGrid(old_grid), LayerKind::IntGrid) => {
            let mut next = Grid::new(cell_w, cell_h, 0);
            let copy_w = old_grid.width().min(cell_w);
            let copy_h = old_grid.height().min(cell_h);
            for y in 0..copy_h {
                for x in 0..copy_w {
                    if let Some(&val) = old_grid.get(x, y) {
                        if val != 0 {
                            let _ = next.set(x, y, val);
                        }
                    }
                }
            }
            LayerData::IntGrid(next)
        }
        (LayerData::Tiles(old_grid), LayerKind::Tiles) => {
            let mut next = Grid::new(cell_w, cell_h, None);
            let copy_w = old_grid.width().min(cell_w);
            let copy_h = old_grid.height().min(cell_h);
            for y in 0..copy_h {
                for x in 0..copy_w {
                    if let Some(&tile) = old_grid.get(x, y) {
                        if tile.is_some() {
                            let _ = next.set(x, y, tile);
                        }
                    }
                }
            }
            LayerData::Tiles(next)
        }
        (LayerData::Entities(entities), LayerKind::Entities) => {
            LayerData::Entities(entities.clone())
        }
        (LayerData::Auto, LayerKind::Auto) => LayerData::Auto,
        (_, LayerKind::IntGrid) => LayerData::IntGrid(Grid::new(cell_w, cell_h, 0)),
        (_, LayerKind::Tiles) => LayerData::Tiles(Grid::new(cell_w, cell_h, None)),
        (_, LayerKind::Entities) => LayerData::Entities(Vec::new()),
        (_, LayerKind::Auto) => LayerData::Auto,
    }
}

impl Command for UpdateLayerDefCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let idx = p
            .defs
            .layers
            .iter()
            .position(|l| l.id == self.updated.id)
            .ok_or_else(|| CoreError::DefNotFound(format!("LayerDef {:?}", self.updated.id)))?;

        let prev_def = p.defs.layers[idx].clone();
        let kind_changed = prev_def.kind != self.updated.kind;
        let grid_changed = prev_def.grid_size != self.updated.grid_size;

        self.previous = Some(prev_def);
        self.previous_index = Some(idx);
        self.previous_instances.clear();

        if kind_changed || grid_changed {
            let grid_w = self.updated.grid_size.x.max(1);
            let grid_h = self.updated.grid_size.y.max(1);
            for world in &mut p.worlds {
                for level in &mut world.levels {
                    let cell_w = (level.size_px.x / grid_w).max(1);
                    let cell_h = (level.size_px.y / grid_h).max(1);
                    if let Some((inst_idx, inst)) = level
                        .layers
                        .iter_mut()
                        .enumerate()
                        .find(|(_, l)| l.def_id == self.updated.id)
                    {
                        self.previous_instances
                            .push((world.id, level.id, inst_idx, inst.clone()));
                        inst.data = rebuild_layer_data_for_update(
                            &inst.data,
                            self.updated.kind,
                            cell_w,
                            cell_h,
                        );
                    }
                }
            }
        }

        p.defs.layers[idx] = self.updated.clone();
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let (Some(prev), Some(idx)) = (self.previous.take(), self.previous_index.take()) {
            if idx < p.defs.layers.len() && p.defs.layers[idx].id == self.updated.id {
                p.defs.layers[idx] = prev;
            } else if let Some(pos) = p.defs.layers.iter().position(|l| l.id == self.updated.id) {
                p.defs.layers[pos] = prev;
            }
        }

        for (world_id, level_id, inst_idx, prev_inst) in self.previous_instances.drain(..) {
            if let Some(world) = p.world_mut(world_id) {
                if let Some(level) = world.level_mut(level_id) {
                    if inst_idx < level.layers.len()
                        && level.layers[inst_idx].def_id == self.updated.id
                    {
                        level.layers[inst_idx] = prev_inst;
                    } else if let Some(pos) = level
                        .layers
                        .iter()
                        .position(|l| l.def_id == self.updated.id)
                    {
                        level.layers[pos] = prev_inst;
                    }
                }
            }
        }
    }

    fn merge(&mut self, next: &dyn Command) -> bool {
        if let Some(other) = next.as_any().downcast_ref::<Self>() {
            if self.updated.id == other.updated.id && self.stroke_id == other.stroke_id {
                if self.previous_instances.is_empty() && !other.previous_instances.is_empty() {
                    return false;
                }
                self.updated = other.updated.clone();
                return true;
            }
        }
        false
    }

    fn label(&self) -> String {
        format!("Edit Layer \"{}\"", self.updated.name)
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::LayerDef(self.updated.id))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Removes a `LayerDef` and cascades deletion to matching layer instances in levels
/// as well as Auto-Layer source/culling references pointing to it.
#[derive(Debug, Clone)]
pub struct RemoveLayerDefCommand {
    layer_def_id: LayerDefId,
    cascade: bool,
    removed_def: Option<LayerDef>,
    removed_index: Option<usize>,
    removed_instances: Vec<RemovedLayerInstance>,
    cleared_source_refs: Vec<LayerDefId>,
    cleared_killer_refs: Vec<LayerDefId>,
}

impl RemoveLayerDefCommand {
    /// Creates a command to remove a layer definition with cascade.
    pub fn new(layer_def_id: LayerDefId) -> Self {
        Self::with_cascade(layer_def_id, true)
    }

    /// Creates a command with explicit cascade setting.
    pub fn with_cascade(layer_def_id: LayerDefId, cascade: bool) -> Self {
        Self {
            layer_def_id,
            cascade,
            removed_def: None,
            removed_index: None,
            removed_instances: Vec::new(),
            cleared_source_refs: Vec::new(),
            cleared_killer_refs: Vec::new(),
        }
    }

    /// Checks if any instances of this layer have non-empty data.
    pub fn has_data(p: &Project, id: LayerDefId) -> bool {
        for world in &p.worlds {
            for level in &world.levels {
                if let Some(instance) = level.layer(id) {
                    match &instance.data {
                        LayerData::IntGrid(grid) => {
                            if grid.cells().iter().any(|&v| v != 0) {
                                return true;
                            }
                        }
                        LayerData::Tiles(grid) => {
                            if grid.cells().iter().any(|t| t.is_some()) {
                                return true;
                            }
                        }
                        LayerData::Entities(entities) => {
                            if !entities.is_empty() {
                                return true;
                            }
                        }
                        LayerData::Auto => {}
                    }
                }
            }
        }
        false
    }
}

impl Command for RemoveLayerDefCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let idx = p
            .defs
            .layers
            .iter()
            .position(|l| l.id == self.layer_def_id)
            .ok_or_else(|| CoreError::DefNotFound(format!("LayerDef {:?}", self.layer_def_id)))?;

        if !self.cascade && Self::has_data(p, self.layer_def_id) {
            return Err(CoreError::DefNotFound(format!(
                "LayerDef {:?} contains placed tiles or entities and cannot be removed without cascade",
                self.layer_def_id
            )));
        }

        // Remove instances from all levels
        self.removed_instances.clear();
        for world in &mut p.worlds {
            for level in &mut world.levels {
                if let Some(inst_idx) = level
                    .layers
                    .iter()
                    .position(|l| l.def_id == self.layer_def_id)
                {
                    let removed = level.layers.remove(inst_idx);
                    self.removed_instances
                        .push((world.id, level.id, inst_idx, removed));
                }
            }
        }

        self.removed_index = Some(idx);
        self.removed_def = Some(p.defs.layers.remove(idx));

        // Cascade-clear Auto-Layer references pointing to the removed layer
        self.cleared_source_refs.clear();
        self.cleared_killer_refs.clear();
        for other in &mut p.defs.layers {
            if other.auto_source_layer_def_id == Some(self.layer_def_id) {
                other.auto_source_layer_def_id = None;
                self.cleared_source_refs.push(other.id);
            }
            if other.auto_tiles_killed_by_other_layer_id == Some(self.layer_def_id) {
                other.auto_tiles_killed_by_other_layer_id = None;
                self.cleared_killer_refs.push(other.id);
            }
        }
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        for other_id in self.cleared_source_refs.drain(..) {
            if let Some(other) = p.defs.layer_mut(other_id) {
                other.auto_source_layer_def_id = Some(self.layer_def_id);
            }
        }
        for other_id in self.cleared_killer_refs.drain(..) {
            if let Some(other) = p.defs.layer_mut(other_id) {
                other.auto_tiles_killed_by_other_layer_id = Some(self.layer_def_id);
            }
        }

        if let (Some(def), Some(idx)) = (self.removed_def.take(), self.removed_index.take()) {
            if idx <= p.defs.layers.len() {
                p.defs.layers.insert(idx, def);
            } else {
                p.defs.layers.push(def);
            }
        }

        // Restore instances to levels at original indices
        for (world_id, level_id, idx, instance) in self.removed_instances.drain(..) {
            if let Some(world) = p.world_mut(world_id) {
                if let Some(level) = world.level_mut(level_id) {
                    if idx <= level.layers.len() {
                        level.layers.insert(idx, instance);
                    } else {
                        level.layers.push(instance);
                    }
                }
            }
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        let name = self
            .removed_def
            .as_ref()
            .map(|l| l.name.as_str())
            .unwrap_or("Layer");
        format!("Remove Layer \"{name}\"")
    }

    fn focus(&self) -> Option<DocKind> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Reorders `LayerDef`s in the project and syncs the render order of level layer instances.
#[derive(Debug, Clone)]
pub struct ReorderLayerDefsCommand {
    new_order: Vec<LayerDefId>,
    previous_order: Option<Vec<LayerDefId>>,
}

impl ReorderLayerDefsCommand {
    /// Creates a command to reorder layer definitions according to `new_order`.
    pub fn new(new_order: Vec<LayerDefId>) -> Self {
        Self {
            new_order,
            previous_order: None,
        }
    }
}

impl Command for ReorderLayerDefsCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        self.previous_order = Some(p.defs.layers.iter().map(|l| l.id).collect());

        // Reorder project defs
        let mut reordered_defs = Vec::with_capacity(p.defs.layers.len());
        for &id in &self.new_order {
            if let Some(pos) = p.defs.layers.iter().position(|l| l.id == id) {
                reordered_defs.push(p.defs.layers.remove(pos));
            }
        }
        reordered_defs.append(&mut p.defs.layers);
        p.defs.layers = reordered_defs;

        // Reorder layer instances in each level
        for world in &mut p.worlds {
            for level in &mut world.levels {
                let mut reordered_inst = Vec::with_capacity(level.layers.len());
                for &id in &self.new_order {
                    if let Some(pos) = level.layers.iter().position(|l| l.def_id == id) {
                        reordered_inst.push(level.layers.remove(pos));
                    }
                }
                reordered_inst.append(&mut level.layers);
                level.layers = reordered_inst;
            }
        }

        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some(prev) = self.previous_order.take() {
            let mut reordered_defs = Vec::with_capacity(p.defs.layers.len());
            for &id in &prev {
                if let Some(pos) = p.defs.layers.iter().position(|l| l.id == id) {
                    reordered_defs.push(p.defs.layers.remove(pos));
                }
            }
            reordered_defs.append(&mut p.defs.layers);
            p.defs.layers = reordered_defs;

            for world in &mut p.worlds {
                for level in &mut world.levels {
                    let mut reordered_inst = Vec::with_capacity(level.layers.len());
                    for &id in &prev {
                        if let Some(pos) = level.layers.iter().position(|l| l.def_id == id) {
                            reordered_inst.push(level.layers.remove(pos));
                        }
                    }
                    reordered_inst.append(&mut level.layers);
                    level.layers = reordered_inst;
                }
            }
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        "Reorder Layers".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// Toggles the visibility flag of a layer instance in a specific level.
///
/// `Auto` layers are derived from a source `IntGrid` layer, so a level can exist
/// without an instance for them; the canvas paints a virtual, visible instance in
/// that case. Toggling such a layer materialises the instance so the flag has a
/// home, and undo removes it again.
#[derive(Debug, Clone)]
pub struct ToggleLayerVisibilityCommand {
    level_id: LevelId,
    layer_def_id: LayerDefId,
    previous_visible: Option<bool>,
    created_instance: bool,
    prev_next_iid: Option<Option<u64>>,
    next_iid_after: Option<Option<u64>>,
}

impl ToggleLayerVisibilityCommand {
    /// Creates a command to toggle layer visibility in a level.
    pub fn new(level_id: LevelId, layer_def_id: LayerDefId) -> Self {
        Self {
            level_id,
            layer_def_id,
            previous_visible: None,
            created_instance: false,
            prev_next_iid: None,
            next_iid_after: None,
        }
    }
}

impl Command for ToggleLayerVisibilityCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let def_kind = p.defs.layer(self.layer_def_id).map(|d| d.kind);
        let level = p
            .level_mut(self.level_id)
            .ok_or(CoreError::LevelNotFound(self.level_id))?;

        if let Some(layer) = level.layer_mut(self.layer_def_id) {
            self.previous_visible = Some(layer.visible);
            layer.visible = !layer.visible;
            return Ok(());
        }

        // Only Auto layers render without an instance, so only they can be
        // toggled from the virtual, visible state.
        if def_kind != Some(LayerKind::Auto) {
            return Err(CoreError::LayerNotFound(self.layer_def_id));
        }

        self.prev_next_iid = Some(p.next_iid);
        let mut instance = LayerInstance::new(self.layer_def_id, LayerData::Auto);
        if p.defs
            .layer(self.layer_def_id)
            .is_some_and(|d| d.layer_has_auto_rules())
        {
            instance.auto_seed = mv_core::layer::random_auto_seed();
        }
        instance.iid = p.allocate_iid();
        if self.next_iid_after.is_none() {
            self.next_iid_after = Some(p.next_iid);
        } else {
            p.next_iid = self.next_iid_after.flatten();
        }
        instance.visible = false;
        let level = p
            .level_mut(self.level_id)
            .ok_or(CoreError::LevelNotFound(self.level_id))?;
        level.layers.push(instance);
        self.previous_visible = None;
        self.created_instance = true;
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        let Some(level) = p.level_mut(self.level_id) else {
            return;
        };

        if self.created_instance {
            self.created_instance = false;
            if let Some(idx) = level
                .layers
                .iter()
                .position(|l| l.def_id == self.layer_def_id)
            {
                level.layers.remove(idx);
            }
            if let Some(prev) = self.prev_next_iid.take() {
                p.next_iid = prev;
            }
            return;
        }

        if let Some(prev) = self.previous_visible.take() {
            if let Some(layer) = level.layer_mut(self.layer_def_id) {
                layer.visible = prev;
            }
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        "Toggle Layer Visibility".to_string()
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
    use super::*;
    use glam::UVec2;
    use mv_core::defs::IntGridValueDef;
    use mv_core::id::IdGenerator;
    use mv_core::level::Level;
    use mv_core::world::World;

    fn setup_test_project_with_layers() -> (Project, LayerDefId, LevelId, IdGenerator) {
        let mut gen = IdGenerator::new();
        let layer_def_id = gen.next_layer_def_id();
        let layer_def = LayerDef {
            id: layer_def_id,
            name: "Collisions".to_string(),
            kind: LayerKind::IntGrid,
            grid_size: UVec2::new(16, 16),
            tileset_id: None,
            int_grid_values: vec![IntGridValueDef {
                value: 1,
                name: "Solid".to_string(),
                color: [255, 0, 0, 255],
                ..Default::default()
            }],
            ..Default::default()
        };

        let mut project = Project::new("Layer Test");
        project.defs.layers.push(layer_def);

        let world_id = gen.next_world_id();
        let level_id = gen.next_level_id();
        let mut level = Level::new(level_id, "Level_0".to_string(), UVec2::new(64, 64));

        let instance = LayerInstance::new(layer_def_id, LayerData::IntGrid(Grid::new(4, 4, 0)));
        level.layers.push(instance);

        let mut world = World::new(world_id, "World_0".to_string());
        world.levels.push(level);
        project.worlds.push(world);

        (project, layer_def_id, level_id, gen)
    }

    #[test]
    fn test_add_layer_def_command_apply_and_revert() {
        let (mut project, existing_id, level_id, mut gen) = setup_test_project_with_layers();
        let new_id = gen.next_layer_def_id();
        let new_def = LayerDef {
            id: new_id,
            name: "Tiles Layer".to_string(),
            kind: LayerKind::Tiles,
            grid_size: UVec2::new(16, 16),
            tileset_id: None,
            int_grid_values: Vec::new(),
            ..Default::default()
        };

        let mut cmd = AddLayerDefCommand::new(new_def.clone());
        assert_eq!(cmd.focus(), Some(DocKind::LayerDef(new_id)));

        // Apply
        cmd.apply(&mut project).expect("apply should succeed");
        assert_eq!(project.defs.layers.len(), 2);
        assert_eq!(project.defs.layer(new_id), Some(&new_def));

        // Instance in level must also be created
        let level = project.level(level_id).unwrap();
        assert_eq!(level.layers.len(), 2);
        assert_eq!(level.layers[1].def_id, new_id);

        // Revert
        cmd.revert(&mut project);
        assert_eq!(project.defs.layers.len(), 1);
        assert!(project.defs.layer(new_id).is_none());
        assert!(project.defs.layer(existing_id).is_some());

        let level = project.level(level_id).unwrap();
        assert_eq!(level.layers.len(), 1);
        assert_eq!(level.layers[0].def_id, existing_id);
    }

    #[test]
    fn test_update_layer_def_command_apply_revert_merge() {
        let (mut project, layer_id, _, _) = setup_test_project_with_layers();
        let mut updated = project.defs.layer(layer_id).unwrap().clone();
        updated.name = "Collisions Renamed".to_string();

        let mut cmd1 = UpdateLayerDefCommand::new(updated.clone());
        cmd1.apply(&mut project).expect("apply should succeed");
        assert_eq!(
            project.defs.layer(layer_id).unwrap().name,
            "Collisions Renamed"
        );

        // Merge with consecutive edit
        let mut updated2 = updated.clone();
        updated2.name = "Collisions Final".to_string();
        let cmd2 = UpdateLayerDefCommand::new(updated2);

        assert!(cmd1.merge(&cmd2));
        assert_eq!(cmd1.updated.name, "Collisions Final");

        cmd1.revert(&mut project);
        assert_eq!(project.defs.layer(layer_id).unwrap().name, "Collisions");
    }

    #[test]
    fn test_remove_layer_def_command_cascade_and_revert() {
        let (mut project, layer_id, level_id, _) = setup_test_project_with_layers();

        // Put some data in grid
        {
            let level = project.level_mut(level_id).unwrap();
            let layer = level.layer_mut(layer_id).unwrap();
            if let LayerData::IntGrid(ref mut g) = layer.data {
                g.set(0, 0, 1).unwrap();
            }
        }

        assert!(RemoveLayerDefCommand::has_data(&project, layer_id));

        // Non-cascade should fail
        let mut blocking_cmd = RemoveLayerDefCommand::with_cascade(layer_id, false);
        assert!(blocking_cmd.apply(&mut project).is_err());

        // Cascading remove
        let mut cascade_cmd = RemoveLayerDefCommand::new(layer_id);
        cascade_cmd
            .apply(&mut project)
            .expect("cascade apply should succeed");

        assert!(project.defs.layer(layer_id).is_none());
        assert!(project.defs.layers.is_empty());
        assert!(project.level(level_id).unwrap().layers.is_empty());

        // Revert
        cascade_cmd.revert(&mut project);
        assert!(project.defs.layer(layer_id).is_some());
        assert_eq!(project.defs.layers.len(), 1);

        let level = project.level(level_id).unwrap();
        assert_eq!(level.layers.len(), 1);
        if let LayerData::IntGrid(ref g) = level.layers[0].data {
            assert_eq!(g.get(0, 0), Some(&1));
        } else {
            panic!("expected IntGrid layer data");
        }
    }

    #[test]
    fn test_reorder_layer_defs_command() {
        let (mut project, l1, level_id, mut gen) = setup_test_project_with_layers();
        let l2 = gen.next_layer_def_id();
        project.defs.layers.push(LayerDef {
            id: l2,
            name: "L2".to_string(),
            kind: LayerKind::Entities,
            grid_size: UVec2::new(16, 16),
            tileset_id: None,
            int_grid_values: Vec::new(),
            ..Default::default()
        });

        let level = project.level_mut(level_id).unwrap();
        level
            .layers
            .push(LayerInstance::new(l2, LayerData::Entities(Vec::new())));

        assert_eq!(project.defs.layers[0].id, l1);
        assert_eq!(project.defs.layers[1].id, l2);

        // Reorder l2 before l1
        let mut cmd = ReorderLayerDefsCommand::new(vec![l2, l1]);
        cmd.apply(&mut project).expect("apply should succeed");

        assert_eq!(project.defs.layers[0].id, l2);
        assert_eq!(project.defs.layers[1].id, l1);

        let level = project.level(level_id).unwrap();
        assert_eq!(level.layers[0].def_id, l2);
        assert_eq!(level.layers[1].def_id, l1);

        // Revert
        cmd.revert(&mut project);
        assert_eq!(project.defs.layers[0].id, l1);
        assert_eq!(project.defs.layers[1].id, l2);

        let level = project.level(level_id).unwrap();
        assert_eq!(level.layers[0].def_id, l1);
        assert_eq!(level.layers[1].def_id, l2);
    }

    #[test]
    fn test_toggle_layer_visibility_command() {
        let (mut project, layer_id, level_id, _) = setup_test_project_with_layers();
        assert!(
            project
                .level(level_id)
                .unwrap()
                .layer(layer_id)
                .unwrap()
                .visible
        );

        let mut cmd = ToggleLayerVisibilityCommand::new(level_id, layer_id);
        cmd.apply(&mut project).expect("apply should succeed");
        assert!(
            !project
                .level(level_id)
                .unwrap()
                .layer(layer_id)
                .unwrap()
                .visible
        );

        cmd.revert(&mut project);
        assert!(
            project
                .level(level_id)
                .unwrap()
                .layer(layer_id)
                .unwrap()
                .visible
        );
    }

    #[test]
    fn test_add_layer_def_seeds_auto_rule_layer() {
        let (mut project, _, level_id, _) = setup_test_project_with_layers();
        let mut def = LayerDef::new(LayerDefId(99), "Props", LayerKind::Auto);
        def.auto_rule_groups
            .push(mv_core::auto_rules::AutoLayerRuleGroup::new(
                mv_core::id::AutoRuleGroupId(1),
                "Default",
            ));
        def.tileset_id = Some(mv_core::id::TilesetDefId(3));

        let mut cmd = AddLayerDefCommand::new(def);
        cmd.apply(&mut project).expect("apply should succeed");

        let seed = project
            .level(level_id)
            .and_then(|l| l.layer(LayerDefId(99)))
            .map(|inst| inst.auto_seed);
        assert!(matches!(seed, Some(s) if s != 0));
    }
}
