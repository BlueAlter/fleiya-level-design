//! Undoable commands for managing per-layer [`ExcludeTileDef`] entries used by
//! Auto-Layer rule `exclude_pattern` matrices.

use std::any::Any;

use mv_core::auto_rules::ExcludeTileDef;
use mv_core::command::{Command, DocKind};
use mv_core::error::CoreError;
use mv_core::id::{AutoRuleGroupId, AutoRuleId, LayerDefId};
use mv_core::project::Project;

/// Adds a new [`ExcludeTileDef`] to `layer_id`.
#[derive(Debug, Clone)]
pub struct AddExcludeTileCommand {
    layer_id: LayerDefId,
    item: ExcludeTileDef,
}

impl AddExcludeTileCommand {
    pub fn new(layer_id: LayerDefId, item: ExcludeTileDef) -> Self {
        Self { layer_id, item }
    }
}

impl Command for AddExcludeTileCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let def = p
            .defs
            .layer_mut(self.layer_id)
            .ok_or(CoreError::LayerNotFound(self.layer_id))?;
        def.exclude_tiles.retain(|e| e.uid != self.item.uid);
        def.exclude_tiles.push(self.item.clone());
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some(def) = p.defs.layer_mut(self.layer_id) {
            def.exclude_tiles.retain(|e| e.uid != self.item.uid);
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        format!("Add Exclude Tile '{}'", self.item.name)
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::LayerDef(self.layer_id))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Updates an existing [`ExcludeTileDef`] (matched by `uid`) on `layer_id`.
#[derive(Debug, Clone)]
pub struct UpdateExcludeTileCommand {
    layer_id: LayerDefId,
    next: ExcludeTileDef,
    prev: Option<ExcludeTileDef>,
}

impl UpdateExcludeTileCommand {
    pub fn new(layer_id: LayerDefId, next: ExcludeTileDef) -> Self {
        Self {
            layer_id,
            next,
            prev: None,
        }
    }
}

impl Command for UpdateExcludeTileCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let def = p
            .defs
            .layer_mut(self.layer_id)
            .ok_or(CoreError::LayerNotFound(self.layer_id))?;
        if let Some(slot) = def
            .exclude_tiles
            .iter_mut()
            .find(|e| e.uid == self.next.uid)
        {
            if self.prev.is_none() {
                self.prev = Some(slot.clone());
            }
            *slot = self.next.clone();
        }
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let (Some(prev), Some(def)) = (&self.prev, p.defs.layer_mut(self.layer_id)) {
            if let Some(slot) = def.exclude_tiles.iter_mut().find(|e| e.uid == prev.uid) {
                *slot = prev.clone();
            }
        }
    }

    fn merge(&mut self, next: &dyn Command) -> bool {
        let Some(other) = next.as_any().downcast_ref::<Self>() else {
            return false;
        };
        if self.layer_id == other.layer_id && self.next.uid == other.next.uid {
            self.next = other.next.clone();
            true
        } else {
            false
        }
    }

    fn label(&self) -> String {
        format!("Update Exclude Tile '{}'", self.next.name)
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::LayerDef(self.layer_id))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Removes an [`ExcludeTileDef`] by `uid` and zeroes all references to it in
/// `AutoLayerRuleDef::exclude_pattern` within the same layer.
#[derive(Debug, Clone)]
pub struct RemoveExcludeTileCommand {
    layer_id: LayerDefId,
    uid: u32,
    removed: Option<(usize, ExcludeTileDef)>,
    prev_patterns: Vec<(AutoRuleGroupId, AutoRuleId, Vec<u32>)>,
}

impl RemoveExcludeTileCommand {
    pub fn new(layer_id: LayerDefId, uid: u32) -> Self {
        Self {
            layer_id,
            uid,
            removed: None,
            prev_patterns: Vec::new(),
        }
    }
}

impl Command for RemoveExcludeTileCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let def = p
            .defs
            .layer_mut(self.layer_id)
            .ok_or(CoreError::LayerNotFound(self.layer_id))?;
        if let Some(idx) = def.exclude_tiles.iter().position(|e| e.uid == self.uid) {
            let item = def.exclude_tiles.remove(idx);
            if self.removed.is_none() {
                self.removed = Some((idx, item));
            }
        }
        let record = self.prev_patterns.is_empty();
        for g in &mut def.auto_rule_groups {
            for r in &mut g.rules {
                if r.exclude_pattern.contains(&self.uid) {
                    if record {
                        self.prev_patterns
                            .push((g.id, r.id, r.exclude_pattern.clone()));
                    }
                    for cell in &mut r.exclude_pattern {
                        if *cell == self.uid {
                            *cell = 0;
                        }
                    }
                    if r.exclude_pattern.iter().all(|&v| v == 0) {
                        r.exclude_pattern.clear();
                    }
                }
            }
        }
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        let Some(def) = p.defs.layer_mut(self.layer_id) else {
            return;
        };
        if let Some((idx, item)) = &self.removed {
            def.exclude_tiles.retain(|e| e.uid != item.uid);
            let pos = (*idx).min(def.exclude_tiles.len());
            def.exclude_tiles.insert(pos, item.clone());
        }
        for (gid, rid, pat) in &self.prev_patterns {
            if let Some(r) = def
                .auto_rule_groups
                .iter_mut()
                .find(|g| g.id == *gid)
                .and_then(|g| g.rules.iter_mut().find(|r| r.id == *rid))
            {
                r.exclude_pattern = pat.clone();
            }
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        format!("Remove Exclude Tile #{}", self.uid)
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::LayerDef(self.layer_id))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

/// Reorders an [`ExcludeTileDef`] from index `from` to index `to` on `layer_id`.
#[derive(Debug, Clone)]
pub struct ReorderExcludeTilesCommand {
    layer_id: LayerDefId,
    from: usize,
    to: usize,
}

impl ReorderExcludeTilesCommand {
    pub fn new(layer_id: LayerDefId, from: usize, to: usize) -> Self {
        Self { layer_id, from, to }
    }
}

impl Command for ReorderExcludeTilesCommand {
    fn apply(&mut self, p: &mut Project) -> Result<(), CoreError> {
        let def = p
            .defs
            .layer_mut(self.layer_id)
            .ok_or(CoreError::LayerNotFound(self.layer_id))?;
        move_item(&mut def.exclude_tiles, self.from, self.to);
        Ok(())
    }

    fn revert(&mut self, p: &mut Project) {
        if let Some(def) = p.defs.layer_mut(self.layer_id) {
            move_item(&mut def.exclude_tiles, self.to, self.from);
        }
    }

    fn merge(&mut self, _next: &dyn Command) -> bool {
        false
    }

    fn label(&self) -> String {
        "Reorder Exclude Tiles".to_string()
    }

    fn focus(&self) -> Option<DocKind> {
        Some(DocKind::LayerDef(self.layer_id))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

fn move_item<T>(list: &mut Vec<T>, from: usize, to: usize) {
    if from >= list.len() || to >= list.len() || from == to {
        return;
    }
    let item = list.remove(from);
    list.insert(to, item);
}

#[cfg(test)]
mod tests {
    use super::*;
    use mv_core::auto_rules::{AutoLayerRuleDef, AutoLayerRuleGroup};
    use mv_core::defs::LayerDef;
    use mv_core::layer::LayerKind;

    fn sample_project() -> (Project, LayerDefId) {
        let mut p = Project::new("Excl");
        let lid = LayerDefId(1);
        let mut def = LayerDef::new(lid, "Auto", LayerKind::Auto);
        let mut r = AutoLayerRuleDef::new(AutoRuleId(10));
        r.size = 3;
        r.pattern = vec![0; 9];
        r.set_exclude_at(1, 1, 1);
        def.auto_rule_groups.push(AutoLayerRuleGroup {
            id: AutoRuleGroupId(5),
            rules: vec![r],
            ..Default::default()
        });
        def.exclude_tiles.push(ExcludeTileDef::new(1, "One"));
        def.exclude_tiles.push(ExcludeTileDef::new(2, "Two"));
        p.defs.layers.push(def);
        (p, lid)
    }

    #[test]
    fn add_update_reorder_remove_and_revert_restore_patterns() {
        let (mut p, lid) = sample_project();

        let mut add = AddExcludeTileCommand::new(lid, ExcludeTileDef::new(3, "Three"));
        assert!(add.apply(&mut p).is_ok());
        assert_eq!(p.defs.layer(lid).unwrap().exclude_tiles.len(), 3);
        add.revert(&mut p);
        assert_eq!(p.defs.layer(lid).unwrap().exclude_tiles.len(), 2);

        let mut upd = UpdateExcludeTileCommand::new(lid, ExcludeTileDef::new(1, "Renamed"));
        assert!(upd.apply(&mut p).is_ok());
        assert_eq!(p.defs.layer(lid).unwrap().exclude_tiles[0].name, "Renamed");
        upd.revert(&mut p);
        assert_eq!(p.defs.layer(lid).unwrap().exclude_tiles[0].name, "One");

        let mut reorder = ReorderExcludeTilesCommand::new(lid, 0, 1);
        assert!(reorder.apply(&mut p).is_ok());
        assert_eq!(p.defs.layer(lid).unwrap().exclude_tiles[0].uid, 2);
        reorder.revert(&mut p);
        assert_eq!(p.defs.layer(lid).unwrap().exclude_tiles[0].uid, 1);

        let mut rem = RemoveExcludeTileCommand::new(lid, 1);
        assert!(rem.apply(&mut p).is_ok());
        let def_after = p.defs.layer(lid).unwrap();
        assert_eq!(def_after.exclude_tiles.len(), 1);
        assert_eq!(def_after.auto_rule_groups[0].rules[0].exclude_at(1, 1), 0);

        rem.revert(&mut p);
        let def_restored = p.defs.layer(lid).unwrap();
        assert_eq!(def_restored.exclude_tiles.len(), 2);
        assert_eq!(def_restored.exclude_tiles[0].uid, 1);
        assert_eq!(
            def_restored.auto_rule_groups[0].rules[0].exclude_at(1, 1),
            1
        );
    }
}
