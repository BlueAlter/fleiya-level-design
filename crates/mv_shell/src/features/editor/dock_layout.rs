//! Dock layout configuration and persistence for side and bottom panels.

use mv_ui_api::view::PanelId;
use serde::{Deserialize, Serialize};

/// Target slot location for dockable tool panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DockSlotLocation {
    Left,
    Right,
    Bottom,
}

/// Default width of a side dock column and flyout in pixels.
pub const DEFAULT_SIDE_DOCK_WIDTH: f32 = 260.0;
/// Fixed width of a side dock collapsed to its iconic rail.
pub const ICONIC_RAIL_WIDTH: f32 = 40.0;
/// Minimum height of one stacked vertical group inside a side dock.
pub const MIN_GROUP_HEIGHT: f32 = 96.0;
/// Default height of a newly split stacked group.
pub const DEFAULT_GROUP_HEIGHT: f32 = 220.0;

fn default_flyout_width() -> f32 {
    DEFAULT_SIDE_DOCK_WIDTH
}

fn default_group_height() -> f32 {
    DEFAULT_GROUP_HEIGHT
}

/// One stacked tab group inside a side dock column (mirrors `craft_behavior::dock::Group`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DockGroupState {
    /// Ordered panel IDs in this tab group.
    pub panels: Vec<PanelId>,
    /// Currently selected panel tab in this group.
    pub active: Option<PanelId>,
    /// Preferred vertical height when stacked with other groups.
    #[serde(default = "default_group_height")]
    pub height: f32,
    /// Whether this stacked group is collapsed to its tab header.
    #[serde(default)]
    pub collapsed: bool,
}

impl DockGroupState {
    /// Creates a new stacked group with the given panels and active selection.
    pub fn new(panels: Vec<PanelId>, active: Option<PanelId>) -> Self {
        let active = active
            .filter(|id| panels.contains(id))
            .or_else(|| panels.first().cloned());
        Self {
            panels,
            active,
            height: DEFAULT_GROUP_HEIGHT,
            collapsed: false,
        }
    }

    /// Selects a panel tab if present in this group.
    pub fn set_active(&mut self, id: PanelId) {
        if self.panels.contains(&id) {
            self.active = Some(id);
        }
    }
}

/// A floating panel group rendered above the central workspace (`craft-libs` `FloatingGroup`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FloatingPanelGroup {
    /// Stable ID for egui `Area` persistence.
    pub id: u64,
    /// Panels contained in this floating window.
    pub panels: Vec<PanelId>,
    /// Active tab in this floating window.
    pub active: Option<PanelId>,
    /// Top-left position in screen coordinates.
    pub pos: [f32; 2],
    /// Window size `[width, height]`.
    pub size: [f32; 2],
    /// Preferred dock slot when docked back.
    #[serde(default = "default_float_return")]
    pub return_slot: DockSlotLocation,
}

fn default_float_return() -> DockSlotLocation {
    DockSlotLocation::Right
}

/// State of a single dock slot containing a collection of panel tabs and optional stacked groups.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DockSlotState {
    /// Ordered list of panels docked in this slot.
    pub panels: Vec<PanelId>,
    /// Identifier of the currently active panel tab.
    pub active: Option<PanelId>,
    /// Whether this side column is collapsed to an iconic rail (`craft-libs` `IconicColumn`).
    #[serde(default)]
    pub iconic: bool,
    /// Stacked vertical groups inside this column (`craft-libs` `Column.groups`).
    #[serde(default)]
    pub groups: Vec<DockGroupState>,
    /// Remembered flyout width when collapsed to icons.
    #[serde(default = "default_flyout_width")]
    pub flyout_width: f32,
    /// Remembered docked column width when expanded.
    #[serde(default = "default_flyout_width")]
    pub width: f32,
    /// Currently open flyout panel when `iconic` is true.
    #[serde(skip)]
    pub flyout_panel: Option<PanelId>,
}

impl DockSlotState {
    /// Creates a new slot with the given panels and active selection.
    pub fn new(panels: Vec<PanelId>, active: Option<PanelId>) -> Self {
        let active = active
            .filter(|id| panels.contains(id))
            .or_else(|| panels.first().cloned());
        let groups = if panels.is_empty() {
            Vec::new()
        } else {
            vec![DockGroupState::new(panels.clone(), active.clone())]
        };
        Self {
            panels,
            active,
            iconic: false,
            groups,
            flyout_width: DEFAULT_SIDE_DOCK_WIDTH,
            width: DEFAULT_SIDE_DOCK_WIDTH,
            flyout_panel: None,
        }
    }

    /// Reconciles `groups` with `panels` and `active` after direct field edits or deserialization.
    pub fn sync_groups(&mut self) {
        if self.panels.is_empty() {
            self.groups.clear();
            self.active = None;
            self.flyout_panel = None;
            return;
        }

        // Prune panels from groups that are no longer in `self.panels`, and drop empty groups.
        for g in &mut self.groups {
            g.panels.retain(|p| self.panels.contains(p));
            if let Some(ref a) = g.active {
                if !g.panels.contains(a) {
                    g.active = g.panels.first().cloned();
                }
            } else {
                g.active = g.panels.first().cloned();
            }
        }
        self.groups.retain(|g| !g.panels.is_empty());

        // Ensure every panel in `self.panels` appears in at least one group.
        if self.groups.is_empty() {
            self.groups.push(DockGroupState::new(
                self.panels.clone(),
                self.active.clone(),
            ));
        } else {
            for p in &self.panels {
                if !self.groups.iter().any(|g| g.panels.contains(p)) {
                    if let Some(first) = self.groups.first_mut() {
                        first.panels.push(p.clone());
                        if first.active.is_none() {
                            first.active = Some(p.clone());
                        }
                    }
                }
            }
        }

        // Keep `self.active` valid.
        if self
            .active
            .as_ref()
            .is_none_or(|a| !self.panels.contains(a))
        {
            self.active = self.panels.first().cloned();
        }
        if let Some(ref fp) = self.flyout_panel {
            if !self.panels.contains(fp) {
                self.flyout_panel = None;
            }
        }
    }

    /// Rebuilds flat `panels` from `groups` order.
    fn rebuild_panels_from_groups(&mut self) {
        self.panels = self
            .groups
            .iter()
            .flat_map(|g| g.panels.iter().cloned())
            .collect();
        if self
            .active
            .as_ref()
            .is_none_or(|a| !self.panels.contains(a))
        {
            self.active = self
                .groups
                .first()
                .and_then(|g| g.active.clone())
                .or_else(|| self.panels.first().cloned());
        }
    }

    /// Selects a panel tab if present.
    pub fn set_active(&mut self, id: PanelId) {
        if self.panels.contains(&id) {
            self.active = Some(id.clone());
            self.sync_groups();
            for g in &mut self.groups {
                if g.panels.contains(&id) {
                    g.active = Some(id.clone());
                }
            }
        }
    }

    /// Returns the index of a panel in this slot, if present.
    pub fn position(&self, id: &PanelId) -> Option<usize> {
        self.panels.iter().position(|panel| panel == id)
    }

    /// Inserts a panel at `index` and focuses it.
    ///
    /// If the panel already belongs to this slot it is removed first and the
    /// index is adjusted, so dropping a tab onto its own position is a no-op.
    pub fn insert_panel(&mut self, id: PanelId, index: usize) {
        let mut index = index;
        if let Some(current) = self.position(&id) {
            self.panels.remove(current);
            if current < index {
                index -= 1;
            }
        }

        let index = index.min(self.panels.len());
        self.panels.insert(index, id.clone());
        self.active = Some(id.clone());
        if self.groups.is_empty() {
            self.sync_groups();
        }
        if let Some(g) = self.groups.first_mut() {
            if !g.panels.contains(&id) {
                g.panels.insert(index.min(g.panels.len()), id.clone());
            }
            g.active = Some(id);
        }
    }

    /// Adds a panel to this slot and focuses it.
    pub fn add_panel(&mut self, id: PanelId) {
        if !self.panels.contains(&id) {
            self.panels.push(id.clone());
        }
        self.active = Some(id.clone());
        self.sync_groups();
        for g in &mut self.groups {
            if g.panels.contains(&id) {
                g.active = Some(id.clone());
            }
        }
    }

    /// Removes a panel from this slot.
    pub fn remove_panel(&mut self, id: &PanelId) {
        self.panels.retain(|p| p != id);
        for g in &mut self.groups {
            g.panels.retain(|p| p != id);
            if g.active.as_ref() == Some(id) {
                g.active = g.panels.first().cloned();
            }
        }
        self.groups.retain(|g| !g.panels.is_empty());
        if self.active.as_ref() == Some(id) {
            self.active = self.panels.first().cloned();
        }
        if self.flyout_panel.as_ref() == Some(id) {
            self.flyout_panel = None;
        }
    }

    /// Splits `id` out into its own stacked vertical group in this slot.
    pub fn split_into_new_group(&mut self, id: &PanelId) {
        self.sync_groups();
        if self.panels.len() <= 1 || !self.panels.contains(id) {
            return;
        }
        for g in &mut self.groups {
            g.panels.retain(|p| p != id);
            if g.active.as_ref() == Some(id) {
                g.active = g.panels.first().cloned();
            }
        }
        self.groups.retain(|g| !g.panels.is_empty());
        self.groups
            .push(DockGroupState::new(vec![id.clone()], Some(id.clone())));
        self.active = Some(id.clone());
        self.rebuild_panels_from_groups();
    }

    /// Merges all stacked groups in this slot back into a single tab group.
    pub fn merge_groups(&mut self) {
        self.sync_groups();
        if self.groups.len() <= 1 {
            return;
        }
        let active = self.active.clone();
        self.rebuild_panels_from_groups();
        self.groups = vec![DockGroupState::new(self.panels.clone(), active)];
    }

    /// Toggles collapse-to-icons (`IconicColumn`) state.
    pub fn toggle_iconic(&mut self) {
        self.iconic = !self.iconic;
        if !self.iconic {
            self.flyout_panel = None;
        }
    }
}

/// State of the bottom dock slot with collapse toggle and height memory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BottomDockState {
    /// Ordered list of panels docked in the bottom slot.
    pub panels: Vec<PanelId>,
    /// Identifier of the currently active panel tab.
    pub active: Option<PanelId>,
    /// Whether the dock is collapsed to a thin header bar.
    pub collapsed: bool,
    /// Height in pixels when expanded.
    pub height: f32,
}

impl BottomDockState {
    /// Default height of the bottom dock in pixels.
    pub const DEFAULT_HEIGHT: f32 = 180.0;
    /// Collapsed header bar height in pixels.
    pub const COLLAPSED_HEIGHT: f32 = 28.0;
    /// Smallest useful expanded height in pixels.
    pub const MIN_EXPANDED_HEIGHT: f32 = 96.0;
    /// Maximum expanded height as a fraction of the central area.
    pub const MAX_HEIGHT_FRACTION: f32 = 0.55;

    /// Maximum expanded height for the available central area.
    pub fn max_expanded_height(available_height: f32) -> f32 {
        (available_height * Self::MAX_HEIGHT_FRACTION).max(Self::COLLAPSED_HEIGHT + 1.0)
    }

    /// Height to use when expanding, clamped to the available central area.
    pub fn desired_expanded_height(&self, available_height: f32) -> f32 {
        let max = Self::max_expanded_height(available_height);
        self.height.clamp(Self::MIN_EXPANDED_HEIGHT.min(max), max)
    }

    /// Creates a new bottom dock state.
    pub fn new(panels: Vec<PanelId>, active: Option<PanelId>) -> Self {
        Self {
            panels,
            active,
            collapsed: false,
            height: Self::DEFAULT_HEIGHT,
        }
    }

    /// Selects a panel tab if present.
    pub fn set_active(&mut self, id: PanelId) {
        if self.panels.contains(&id) {
            self.active = Some(id);
        }
    }

    /// Returns the index of a panel in this slot, if present.
    pub fn position(&self, id: &PanelId) -> Option<usize> {
        self.panels.iter().position(|panel| panel == id)
    }

    /// Inserts a panel at `index` and focuses it.
    pub fn insert_panel(&mut self, id: PanelId, index: usize) {
        let mut index = index;
        if let Some(current) = self.position(&id) {
            self.panels.remove(current);
            if current < index {
                index -= 1;
            }
        }

        let index = index.min(self.panels.len());
        self.panels.insert(index, id.clone());
        self.active = Some(id);
    }

    /// Adds a panel to the bottom slot and focuses it.
    pub fn add_panel(&mut self, id: PanelId) {
        if !self.panels.contains(&id) {
            self.panels.push(id.clone());
        }
        self.active = Some(id);
    }

    /// Removes a panel from the bottom slot.
    pub fn remove_panel(&mut self, id: &PanelId) {
        self.panels.retain(|p| p != id);
        if self.active.as_ref() == Some(id) {
            self.active = self.panels.first().cloned();
        }
    }

    /// Toggles the collapsed state.
    pub fn toggle_collapsed(&mut self) {
        self.collapsed = !self.collapsed;
    }
}

/// Complete shell panel docking layout configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShellDockLayout {
    /// Left dock slot (typically Project panel).
    pub left: DockSlotState,
    /// Right dock slot (typically Layers, Palette, Tools).
    pub right: DockSlotState,
    /// Bottom dock slot (typically Console).
    pub bottom: BottomDockState,
    /// Floating panel groups detached above the workspace.
    #[serde(default)]
    pub floating: Vec<FloatingPanelGroup>,
    /// Panels closed by the user that can be restored from the window/column menu.
    #[serde(default)]
    pub closed_panels: Vec<PanelId>,
    /// Monotonic ID counter for floating groups.
    #[serde(default = "default_next_float_id")]
    pub next_float_id: u64,
    /// Transient ID of the panel tab currently being dragged by the user, if any.
    #[serde(skip)]
    pub dragging_panel: Option<PanelId>,
}

fn default_next_float_id() -> u64 {
    1
}

impl Default for ShellDockLayout {
    fn default() -> Self {
        Self {
            left: DockSlotState::new(
                vec![PanelId::new("project"), PanelId::new("layers")],
                Some(PanelId::new("project")),
            ),
            right: DockSlotState::new(
                vec![PanelId::new("inspector"), PanelId::new("tileset")],
                Some(PanelId::new("inspector")),
            ),
            bottom: BottomDockState::new(
                vec![PanelId::new("console")],
                Some(PanelId::new("console")),
            ),
            floating: Vec::new(),
            closed_panels: Vec::new(),
            next_float_id: 1,
            dragging_panel: None,
        }
    }
}

impl ShellDockLayout {
    /// Begins dragging a panel tab.
    pub fn start_drag(&mut self, id: PanelId) {
        self.dragging_panel = Some(id);
    }

    /// Completes the drop of the currently dragged panel into `target`, returning true if moved.
    pub fn drop_dragged(&mut self, target: DockSlotLocation) -> bool {
        self.drop_dragged_at(target, usize::MAX)
    }

    /// Completes the drop at a specific tab index in `target`.
    pub fn drop_dragged_at(&mut self, target: DockSlotLocation, index: usize) -> bool {
        if let Some(id) = self.dragging_panel.take() {
            self.move_panel_to(&id, target, index);
            if target == DockSlotLocation::Bottom {
                self.bottom.collapsed = false;
            }
            true
        } else {
            false
        }
    }

    /// Cancels dragging without moving.
    pub fn cancel_drag(&mut self) {
        self.dragging_panel = None;
    }

    /// Returns the slot currently containing `id`.
    pub fn slot_of(&self, id: &PanelId) -> Option<DockSlotLocation> {
        if self.left.panels.contains(id) {
            Some(DockSlotLocation::Left)
        } else if self.right.panels.contains(id) {
            Some(DockSlotLocation::Right)
        } else if self.bottom.panels.contains(id) {
            Some(DockSlotLocation::Bottom)
        } else {
            None
        }
    }

    /// Moves a panel from its current slot to the specified target slot.
    pub fn move_panel(&mut self, id: &PanelId, target: DockSlotLocation) {
        self.move_panel_to(id, target, usize::MAX);
    }

    /// Moves a panel to a specific tab index in the target slot.
    pub fn move_panel_to(&mut self, id: &PanelId, target: DockSlotLocation, index: usize) {
        self.remove_from_floating_and_closed(id);
        let source = self.slot_of(id);
        if source != Some(target) {
            // Remove from every slot first; the target slot's insert handles
            // same-slot reordering without losing the source index.
            self.left.remove_panel(id);
            self.right.remove_panel(id);
            self.bottom.remove_panel(id);
        }

        match target {
            DockSlotLocation::Left => self.left.insert_panel(id.clone(), index),
            DockSlotLocation::Right => self.right.insert_panel(id.clone(), index),
            DockSlotLocation::Bottom => self.bottom.insert_panel(id.clone(), index),
        }
    }

    /// Removes `id` from any floating groups and from `closed_panels`.
    fn remove_from_floating_and_closed(&mut self, id: &PanelId) {
        self.closed_panels.retain(|p| p != id);
        for fg in &mut self.floating {
            fg.panels.retain(|p| p != id);
            if fg.active.as_ref() == Some(id) {
                fg.active = fg.panels.first().cloned();
            }
        }
        self.floating.retain(|fg| !fg.panels.is_empty());
    }

    /// Detaches a panel into a floating group window at `pos`.
    pub fn float_panel(&mut self, id: &PanelId, pos: [f32; 2]) {
        if self.floating.iter().any(|fg| fg.panels.contains(id)) {
            return;
        }
        let return_slot = self.slot_of(id).unwrap_or(DockSlotLocation::Right);
        self.left.remove_panel(id);
        self.right.remove_panel(id);
        self.bottom.remove_panel(id);
        self.closed_panels.retain(|p| p != id);

        let float_id = self.next_float_id.max(1);
        self.next_float_id = float_id + 1;
        self.floating.push(FloatingPanelGroup {
            id: float_id,
            panels: vec![id.clone()],
            active: Some(id.clone()),
            pos,
            size: [280.0, 360.0],
            return_slot,
        });
    }

    /// Closes/hides a panel into `closed_panels` so it can be restored later.
    pub fn close_panel(&mut self, id: &PanelId) {
        self.left.remove_panel(id);
        self.right.remove_panel(id);
        self.bottom.remove_panel(id);
        self.remove_from_floating_and_closed(id);
        self.closed_panels.push(id.clone());
    }

    /// Restores a closed panel to `target` (or its default slot).
    pub fn restore_panel(&mut self, id: &PanelId, target: DockSlotLocation) {
        self.move_panel_to(id, target, usize::MAX);
        if target == DockSlotLocation::Bottom {
            self.bottom.collapsed = false;
        }
    }

    /// Resets the entire dock layout back to Fleiya's default essentials arrangement.
    pub fn reset_default(&mut self) {
        *self = Self::default();
    }

    /// Toggles bottom dock collapsed state.
    pub fn toggle_bottom_dock(&mut self) {
        self.bottom.toggle_collapsed();
    }

    /// Ensures a panel is registered in a dock slot if not already present.
    pub fn ensure_panel(&mut self, id: PanelId, default_loc: DockSlotLocation) {
        if id.as_str() == "entities" {
            self.left.remove_panel(&id);
            self.right.remove_panel(&id);
            self.bottom.remove_panel(&id);
            return;
        }

        let mut loc = default_loc;
        if id.as_str() == "tileset" || id.as_str() == "tile_palette" || id.as_str() == "inspector" {
            loc = DockSlotLocation::Right;
        } else if id.as_str() == "layers" || id.as_str() == "project" {
            loc = DockSlotLocation::Left;
        }

        let is_present = self.left.panels.contains(&id)
            || self.right.panels.contains(&id)
            || self.bottom.panels.contains(&id)
            || self.floating.iter().any(|fg| fg.panels.contains(&id))
            || self.closed_panels.contains(&id)
            || (id.as_str() == "tile_palette"
                && (self.left.panels.contains(&PanelId::new("tileset"))
                    || self.right.panels.contains(&PanelId::new("tileset"))
                    || self.bottom.panels.contains(&PanelId::new("tileset"))
                    || self
                        .floating
                        .iter()
                        .any(|fg| fg.panels.contains(&PanelId::new("tileset")))
                    || self.closed_panels.contains(&PanelId::new("tileset"))))
            || (id.as_str() == "tileset"
                && (self.left.panels.contains(&PanelId::new("tile_palette"))
                    || self.right.panels.contains(&PanelId::new("tile_palette"))
                    || self.bottom.panels.contains(&PanelId::new("tile_palette"))
                    || self
                        .floating
                        .iter()
                        .any(|fg| fg.panels.contains(&PanelId::new("tile_palette")))
                    || self.closed_panels.contains(&PanelId::new("tile_palette"))));

        if !is_present {
            match loc {
                DockSlotLocation::Left => self.left.add_panel(id),
                DockSlotLocation::Right => self.right.add_panel(id),
                DockSlotLocation::Bottom => self.bottom.add_panel(id),
            }
        }
    }

    /// Persists layout state into egui context storage.
    pub fn save_to_memory(&self, ctx: &egui::Context) {
        ctx.data_mut(|d| {
            d.insert_persisted(egui::Id::new("shell_dock_layout"), self.clone());
        });
    }

    /// Loads persisted layout state from egui context storage, if present.
    pub fn load_from_memory(ctx: &egui::Context) -> Option<Self> {
        ctx.data_mut(|d| d.get_persisted(egui::Id::new("shell_dock_layout")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel(id: &str) -> PanelId {
        PanelId::new(id)
    }

    #[test]
    fn insert_panel_reorders_within_a_slot() {
        let mut slot = DockSlotState::new(
            vec![panel("project"), panel("console"), panel("tools")],
            Some(panel("project")),
        );

        slot.insert_panel(panel("console"), 0);
        assert_eq!(
            slot.panels,
            vec![panel("console"), panel("project"), panel("tools")]
        );

        slot.insert_panel(panel("project"), 2);
        assert_eq!(
            slot.panels,
            vec![panel("console"), panel("project"), panel("tools")]
        );
    }

    #[test]
    fn move_panel_to_index_across_slots() {
        let mut layout = ShellDockLayout::default();

        layout.move_panel_to(&panel("console"), DockSlotLocation::Left, 0);
        assert_eq!(
            layout.left.panels,
            vec![panel("console"), panel("project"), panel("layers")]
        );
        assert!(layout.bottom.panels.is_empty());

        layout.move_panel_to(&panel("project"), DockSlotLocation::Right, 1);
        assert_eq!(
            layout.right.panels,
            vec![panel("inspector"), panel("project"), panel("tileset")]
        );
        assert!(layout.left.panels.contains(&panel("console")));
    }

    #[test]
    fn moving_to_the_same_position_is_a_no_op() {
        let mut layout = ShellDockLayout::default();
        layout.left.insert_panel(panel("console"), 1);

        layout.move_panel_to(&panel("console"), DockSlotLocation::Left, 1);
        assert_eq!(
            layout.left.panels,
            vec![panel("project"), panel("console"), panel("layers")]
        );

        layout.move_panel_to(&panel("console"), DockSlotLocation::Left, 3);
        assert_eq!(
            layout.left.panels,
            vec![panel("project"), panel("layers"), panel("console")]
        );
    }

    #[test]
    fn bottom_dock_height_is_clamped_to_available_space() {
        let mut bottom = BottomDockState::new(vec![panel("console")], Some(panel("console")));

        assert_eq!(bottom.desired_expanded_height(800.0), 180.0);

        bottom.height = 1_000.0;
        assert_eq!(
            bottom.desired_expanded_height(800.0),
            BottomDockState::max_expanded_height(800.0)
        );

        bottom.height = 10.0;
        assert_eq!(
            bottom.desired_expanded_height(800.0),
            BottomDockState::MIN_EXPANDED_HEIGHT
        );

        assert_eq!(bottom.desired_expanded_height(100.0), 55.0);
    }

    #[test]
    fn craft_dock_split_iconic_float_and_close_roundtrip() {
        let mut layout = ShellDockLayout::default();

        // Split layers into a second stacked group in Left dock
        layout.left.split_into_new_group(&panel("layers"));
        assert_eq!(layout.left.groups.len(), 2);
        assert_eq!(layout.left.groups[0].panels, vec![panel("project")]);
        assert_eq!(layout.left.groups[1].panels, vec![panel("layers")]);

        // Merge back
        layout.left.merge_groups();
        assert_eq!(layout.left.groups.len(), 1);
        assert_eq!(layout.left.panels, vec![panel("project"), panel("layers")]);

        // Iconic rail toggle
        layout.left.toggle_iconic();
        assert!(layout.left.iconic);
        layout.left.toggle_iconic();
        assert!(!layout.left.iconic);

        // Float & re-dock
        layout.float_panel(&panel("tileset"), [120.0, 80.0]);
        assert_eq!(layout.floating.len(), 1);
        assert!(!layout.right.panels.contains(&panel("tileset")));
        layout.move_panel(&panel("tileset"), DockSlotLocation::Right);
        assert!(layout.floating.is_empty());
        assert!(layout.right.panels.contains(&panel("tileset")));

        // Close & restore
        layout.close_panel(&panel("project"));
        assert!(layout.closed_panels.contains(&panel("project")));
        assert!(!layout.left.panels.contains(&panel("project")));
        layout.restore_panel(&panel("project"), DockSlotLocation::Left);
        assert!(!layout.closed_panels.contains(&panel("project")));
        assert!(layout.left.panels.contains(&panel("project")));
    }
}
