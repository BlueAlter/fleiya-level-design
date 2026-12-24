//! Reusable workspace-scoped panel docking component with `can_dragable` isolation.
//!
//! Allows panels to be dragged or moved via context menu between dock slots
//! (`Left`, `Top`, `RightTop`, `RightBottom`, `Bottom`) strictly within their matching
//! [`PanelWorkspaceScope`].

use std::collections::BTreeMap;

use egui::{
    CornerRadius, CursorIcon, Frame, Id, LayerId, Margin, Order, Pos2, Rect, Sense, Stroke,
    StrokeKind, Ui,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::{self, Tokens};
use mv_ui_api::view::{PanelId, PanelWorkspaceScope};

use crate::features::editor::dock_layout::{BottomDockState, DockSlotState};
use crate::shared::ui::context_menu::{show_context_menu, MenuAnchor, MenuItem};
use crate::shared::ui::dock_tabs::{
    craft_dock_tab, paint_craft_grip_ticks, paint_craft_header_bar, DOCK_TAB_HEADER_HEIGHT,
};

/// Dock slots supported within a workspace layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WorkspaceDockSlot {
    Left,
    Top,
    RightTop,
    RightBottom,
    Bottom,
}

impl WorkspaceDockSlot {
    /// Human-readable slot name for context menu actions and status feedback.
    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "Left Dock",
            Self::Top => "Top Dock",
            Self::RightTop => "Right Top Dock",
            Self::RightBottom => "Right Bottom Dock",
            Self::Bottom => "Bottom Dock",
        }
    }
}

/// Metadata describing a panel component inside a workspace dock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspacePanelSpec {
    pub id: PanelId,
    pub title: String,
    pub can_dragable: bool,
    pub workspace_scope: PanelWorkspaceScope,
}

impl WorkspacePanelSpec {
    /// Creates a new workspace panel specification.
    pub fn new(
        id: impl Into<PanelId>,
        title: impl Into<String>,
        workspace_scope: PanelWorkspaceScope,
        can_dragable: bool,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            can_dragable,
            workspace_scope,
        }
    }
}

/// Captured geometry of one rendered workspace dock slot for drag/drop hit-testing.
#[derive(Debug, Clone)]
pub struct ScopedSlotGeometry {
    pub slot_rect: Rect,
    pub tab_strip_rect: Rect,
    pub tab_rects: Vec<(PanelId, Rect)>,
}

/// Captured geometry of all visible dock slots in the current workspace frame.
#[derive(Debug, Clone)]
pub struct WorkspaceDockGeometry {
    pub scope: PanelWorkspaceScope,
    /// Full workspace rect used to register virtual drop zones for empty slots.
    pub content_rect: Rect,
    pub slots: BTreeMap<WorkspaceDockSlot, ScopedSlotGeometry>,
}

impl Default for WorkspaceDockGeometry {
    fn default() -> Self {
        Self {
            scope: PanelWorkspaceScope::Global,
            content_rect: Rect::NOTHING,
            slots: BTreeMap::new(),
        }
    }
}

/// Per-workspace panel dock state isolating dragging & docking to [`Self::scope`].
#[derive(Debug, Clone)]
pub struct WorkspaceDockLayout {
    pub scope: PanelWorkspaceScope,
    pub left: DockSlotState,
    pub top: DockSlotState,
    pub right_top: DockSlotState,
    pub right_bottom: DockSlotState,
    pub bottom: BottomDockState,
    pub specs: Vec<WorkspacePanelSpec>,
    pub dragging: Option<(PanelWorkspaceScope, PanelId)>,
}

impl WorkspaceDockLayout {
    /// Creates a new workspace dock layout scoped to `scope`.
    pub fn new(
        scope: PanelWorkspaceScope,
        specs: Vec<WorkspacePanelSpec>,
        left: DockSlotState,
        right_top: DockSlotState,
        right_bottom: DockSlotState,
        bottom: BottomDockState,
    ) -> Self {
        Self::new_with_top(
            scope,
            specs,
            left,
            DockSlotState::new(Vec::new(), None),
            right_top,
            right_bottom,
            bottom,
        )
    }

    /// Creates a new workspace dock layout including an optional top slot.
    #[allow(clippy::too_many_arguments)]
    pub fn new_with_top(
        scope: PanelWorkspaceScope,
        specs: Vec<WorkspacePanelSpec>,
        left: DockSlotState,
        top: DockSlotState,
        right_top: DockSlotState,
        right_bottom: DockSlotState,
        bottom: BottomDockState,
    ) -> Self {
        Self {
            scope,
            left,
            top,
            right_top,
            right_bottom,
            bottom,
            specs,
            dragging: None,
        }
    }

    /// Finds panel metadata by ID.
    pub fn panel_spec(&self, id: &PanelId) -> Option<&WorkspacePanelSpec> {
        self.specs.iter().find(|s| &s.id == id)
    }

    /// Returns whether `id` can be dragged and docked inside this workspace.
    pub fn can_drag_panel(&self, id: &PanelId) -> bool {
        self.panel_spec(id).is_some_and(|spec| {
            spec.can_dragable
                && (spec.workspace_scope == self.scope
                    || spec.workspace_scope == PanelWorkspaceScope::Global)
        })
    }

    /// Returns whether a drag originating in `source_scope` may drop into this workspace.
    pub fn can_accept_drop(&self, source_scope: PanelWorkspaceScope, id: &PanelId) -> bool {
        source_scope == self.scope && self.can_drag_panel(id)
    }

    /// Starts dragging `id` if `can_dragable` and `workspace_scope` permit it.
    pub fn start_drag(&mut self, id: PanelId) -> bool {
        if self.can_drag_panel(&id) {
            self.dragging = Some((self.scope, id));
            true
        } else {
            false
        }
    }

    /// Cancels any active panel drag.
    pub fn cancel_drag(&mut self) {
        self.dragging = None;
    }

    /// Returns whether panels may be dropped or moved into `slot`.
    ///
    /// Every workspace exposes draggable tab headers on all dock slots, so any
    /// panel may move between any slot inside its own workspace scope.
    pub fn accepts_slot(&self, _slot: WorkspaceDockSlot) -> bool {
        true
    }

    /// Returns which slot currently holds `id`.
    pub fn slot_of(&self, id: &PanelId) -> Option<WorkspaceDockSlot> {
        if self.left.panels.contains(id) {
            Some(WorkspaceDockSlot::Left)
        } else if self.top.panels.contains(id) {
            Some(WorkspaceDockSlot::Top)
        } else if self.right_top.panels.contains(id) {
            Some(WorkspaceDockSlot::RightTop)
        } else if self.right_bottom.panels.contains(id) {
            Some(WorkspaceDockSlot::RightBottom)
        } else if self.bottom.panels.contains(id) {
            Some(WorkspaceDockSlot::Bottom)
        } else {
            None
        }
    }

    /// Moves `id` to `target` at `index` if permitted by `can_dragable` and `source_scope`.
    pub fn move_panel_scoped(
        &mut self,
        source_scope: PanelWorkspaceScope,
        id: &PanelId,
        target: WorkspaceDockSlot,
        index: usize,
    ) -> bool {
        if !self.can_accept_drop(source_scope, id) || !self.accepts_slot(target) {
            return false;
        }
        let current = self.slot_of(id);
        if current != Some(target) {
            self.left.remove_panel(id);
            self.top.remove_panel(id);
            self.right_top.remove_panel(id);
            self.right_bottom.remove_panel(id);
            self.bottom.remove_panel(id);
        }
        match target {
            WorkspaceDockSlot::Left => self.left.insert_panel(id.clone(), index),
            WorkspaceDockSlot::Top => self.top.insert_panel(id.clone(), index),
            WorkspaceDockSlot::RightTop => self.right_top.insert_panel(id.clone(), index),
            WorkspaceDockSlot::RightBottom => self.right_bottom.insert_panel(id.clone(), index),
            WorkspaceDockSlot::Bottom => {
                self.bottom.collapsed = false;
                if self.bottom.panels.contains(id) {
                    self.bottom.active = Some(id.clone());
                } else {
                    let insert_at = index.min(self.bottom.panels.len());
                    self.bottom.panels.insert(insert_at, id.clone());
                    self.bottom.active = Some(id.clone());
                }
            }
        }
        true
    }

    /// Completes drop of the active drag into `target` at `index`.
    pub fn drop_dragged_at(&mut self, target: WorkspaceDockSlot, index: usize) -> bool {
        let Some((src_scope, id)) = self.dragging.take() else {
            return false;
        };
        self.move_panel_scoped(src_scope, &id, target, index)
    }

    /// Lists panels currently in `slot` together with the active panel ID.
    pub fn slot_panels(&self, slot: WorkspaceDockSlot) -> (&[PanelId], Option<&PanelId>) {
        match slot {
            WorkspaceDockSlot::Left => (&self.left.panels, self.left.active.as_ref()),
            WorkspaceDockSlot::Top => (&self.top.panels, self.top.active.as_ref()),
            WorkspaceDockSlot::RightTop => (&self.right_top.panels, self.right_top.active.as_ref()),
            WorkspaceDockSlot::RightBottom => {
                (&self.right_bottom.panels, self.right_bottom.active.as_ref())
            }
            WorkspaceDockSlot::Bottom => (&self.bottom.panels, self.bottom.active.as_ref()),
        }
    }

    /// Sets the active tab inside `slot`.
    pub fn set_active(&mut self, slot: WorkspaceDockSlot, id: PanelId) {
        match slot {
            WorkspaceDockSlot::Left => self.left.set_active(id),
            WorkspaceDockSlot::Top => self.top.set_active(id),
            WorkspaceDockSlot::RightTop => self.right_top.set_active(id),
            WorkspaceDockSlot::RightBottom => self.right_bottom.set_active(id),
            WorkspaceDockSlot::Bottom => {
                if self.bottom.active.as_ref() == Some(&id) {
                    self.bottom.toggle_collapsed();
                } else {
                    self.bottom.active = Some(id);
                    self.bottom.collapsed = false;
                }
            }
        }
    }
}

/// Renders a dockable tab strip for `slot` with `can_dragable` + scope-isolated context menu.
pub fn render_scoped_tab_strip(
    ui: &mut Ui,
    t: &Tokens,
    layout: &mut WorkspaceDockLayout,
    slot: WorkspaceDockSlot,
    slot_rect: Rect,
) -> ScopedSlotGeometry {
    let (panels, active) = layout.slot_panels(slot);
    let panels = panels.to_vec();
    let active = active.cloned();
    let is_bottom_collapsed = slot == WorkspaceDockSlot::Bottom && layout.bottom.collapsed;

    let mut pending_click: Option<PanelId> = None;
    let mut pending_drag: Option<PanelId> = None;
    let mut pending_move: Option<(PanelId, WorkspaceDockSlot)> = None;

    let hdr_rect = Rect::from_min_size(
        ui.cursor().min,
        egui::vec2(ui.available_width(), DOCK_TAB_HEADER_HEIGHT),
    );
    paint_craft_header_bar(ui, t, hdr_rect);

    let tab_strip_resp = ui.allocate_ui_with_layout(
        egui::vec2(ui.available_width(), DOCK_TAB_HEADER_HEIGHT),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            let mut tab_rects = Vec::with_capacity(panels.len());
            let tab_w = if panels.len() <= 1 {
                ui.available_width().max(64.0)
            } else {
                (ui.available_width() / panels.len() as f32).clamp(64.0, 140.0)
            };
            ui.spacing_mut().item_spacing.x = 0.0;
            for pid in &panels {
                let spec = layout.panel_spec(pid);
                let title = spec
                    .map(|s| s.title.as_str())
                    .unwrap_or_else(|| pid.as_str());
                let selected = active.as_ref() == Some(pid) && !is_bottom_collapsed;
                let draggable = layout.can_drag_panel(pid);

                let btn = craft_dock_tab(
                    ui,
                    t,
                    Id::new(("ws_dock_tab", layout.scope, slot, pid)),
                    title,
                    selected,
                    if draggable {
                        CursorIcon::Grab
                    } else {
                        CursorIcon::PointingHand
                    },
                    t.panel,
                    tab_w,
                    false,
                );
                tab_rects.push((pid.clone(), btn.rect));

                if draggable && btn.drag_started_by(egui::PointerButton::Primary) {
                    pending_drag = Some(pid.clone());
                }
                if btn.clicked() {
                    pending_click = Some(pid.clone());
                }

                if draggable {
                    let targets = [
                        (WorkspaceDockSlot::Left, Icon::ChevronLeft),
                        (WorkspaceDockSlot::Top, Icon::ChevronUp),
                        (WorkspaceDockSlot::RightTop, Icon::ChevronRight),
                        (WorkspaceDockSlot::RightBottom, Icon::Layer),
                        (WorkspaceDockSlot::Bottom, Icon::ChevronDown),
                    ];
                    let menu_items: Vec<MenuItem<WorkspaceDockSlot>> = targets
                        .into_iter()
                        .filter(|(dst, _)| *dst != slot && layout.accepts_slot(*dst))
                        .map(|(dst, icon)| {
                            MenuItem::action(dst, format!("Move to {}", dst.label()), icon)
                        })
                        .collect();
                    if let Some(dst) =
                        show_context_menu(ui, MenuAnchor::context_menu(&btn), &menu_items)
                    {
                        pending_move = Some((pid.clone(), dst));
                    }
                }
            }
            let rem_w = ui.available_width();
            if rem_w > 0.0 {
                let (grip_r, _) = ui
                    .allocate_exact_size(egui::vec2(rem_w, DOCK_TAB_HEADER_HEIGHT), Sense::hover());
                paint_craft_grip_ticks(ui, t, grip_r);
            }
            tab_rects
        },
    );

    let tab_strip_rect = tab_strip_resp.response.rect;

    if let Some(pid) = pending_drag {
        layout.start_drag(pid);
    }
    if let Some(pid) = pending_click {
        layout.set_active(slot, pid);
    }
    if let Some((pid, dst)) = pending_move {
        let scope = layout.scope;
        layout.move_panel_scoped(scope, &pid, dst, usize::MAX);
    }

    ScopedSlotGeometry {
        slot_rect,
        tab_strip_rect,
        tab_rects: tab_strip_resp.inner,
    }
}

/// Handles drag ghost, scoped drop indicator, and drop completion inside a workspace.
pub fn handle_scoped_drag_and_drop(
    ui: &Ui,
    layout: &mut WorkspaceDockLayout,
    geometry: &WorkspaceDockGeometry,
) {
    let Some((src_scope, panel_id)) = layout.dragging.clone() else {
        return;
    };
    if !layout.can_accept_drop(src_scope, &panel_id) {
        layout.cancel_drag();
        return;
    }

    let ctx = ui.ctx();
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        layout.cancel_drag();
        return;
    }

    let Some(pointer) = ctx.pointer_interact_pos() else {
        if ctx.input(|i| i.pointer.any_released()) {
            layout.cancel_drag();
        }
        return;
    };

    let t = Tokens::get(ctx);
    let title = layout
        .panel_spec(&panel_id)
        .map(|s| s.title.as_str())
        .unwrap_or_else(|| panel_id.as_str());

    egui::Area::new(Id::new(("scoped_dock_ghost", layout.scope)))
        .order(Order::Tooltip)
        .fixed_pos(pointer + egui::vec2(14.0, 14.0))
        .interactable(false)
        .constrain_to(ctx.content_rect())
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(t.panel)
                .stroke(Stroke::new(1.0, t.accent))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_max_width(220.0);
                    ui.label(
                        egui::RichText::new(title.to_uppercase())
                            .font(egui::FontId::new(theme::HUD_SIZE, theme::mono_for(ctx)))
                            .color(t.ink_strong),
                    );
                });
        });

    let target = (geometry.scope == src_scope)
        .then(|| scoped_drop_target(geometry, pointer))
        .flatten()
        .filter(|(slot, _)| layout.accepts_slot(*slot));
    if let Some((slot, index)) = target {
        if let Some(geom) = geometry.slots.get(&slot) {
            paint_scoped_drop_indicator(ctx, &t, geom, index);
        } else if let Some(rect) = virtual_slot_rect(geometry, slot) {
            paint_virtual_drop_indicator(ctx, &t, slot, rect);
        }
        ctx.set_cursor_icon(CursorIcon::Grabbing);
    } else {
        ctx.set_cursor_icon(CursorIcon::NoDrop);
    }

    if ctx.input(|i| i.pointer.any_released()) {
        if let Some((slot, index)) = target {
            layout.drop_dragged_at(slot, index);
        } else {
            layout.cancel_drag();
        }
    }
}

fn scoped_drop_target(
    geometry: &WorkspaceDockGeometry,
    pointer: Pos2,
) -> Option<(WorkspaceDockSlot, usize)> {
    if let Some(hit) = geometry.slots.iter().find_map(|(&slot, geom)| {
        geom.slot_rect
            .contains(pointer)
            .then(|| (slot, scoped_insertion_index(geom, pointer)))
    }) {
        return Some(hit);
    }
    // Empty slots have no rendered chrome, so reserve screen-edge drop zones.
    for slot in [
        WorkspaceDockSlot::Left,
        WorkspaceDockSlot::Top,
        WorkspaceDockSlot::RightTop,
        WorkspaceDockSlot::RightBottom,
        WorkspaceDockSlot::Bottom,
    ] {
        if geometry.slots.contains_key(&slot) {
            continue;
        }
        if let Some(rect) = virtual_slot_rect(geometry, slot) {
            if rect.contains(pointer) {
                return Some((slot, usize::MAX));
            }
        }
    }
    None
}

fn virtual_slot_rect(geometry: &WorkspaceDockGeometry, slot: WorkspaceDockSlot) -> Option<Rect> {
    let r = geometry.content_rect;
    if r == Rect::NOTHING || !r.is_positive() {
        return None;
    }
    const EDGE: f32 = 44.0;
    let half = r.height() * 0.5;
    Some(match slot {
        WorkspaceDockSlot::Left => Rect::from_min_max(r.min, Pos2::new(r.min.x + EDGE, r.max.y)),
        WorkspaceDockSlot::Top => Rect::from_min_max(r.min, Pos2::new(r.center().x, r.min.y + EDGE)),
        WorkspaceDockSlot::RightTop => Rect::from_min_max(
            Pos2::new(r.max.x - EDGE, r.min.y),
            Pos2::new(r.max.x, r.min.y + half),
        ),
        WorkspaceDockSlot::RightBottom => Rect::from_min_max(
            Pos2::new(r.max.x - EDGE, r.min.y + half),
            r.max,
        ),
        WorkspaceDockSlot::Bottom => {
            Rect::from_min_max(Pos2::new(r.min.x, r.max.y - EDGE), r.max)
        }
    })
}

fn paint_virtual_drop_indicator(
    ctx: &egui::Context,
    t: &Tokens,
    slot: WorkspaceDockSlot,
    rect: Rect,
) {
    let painter = ctx.layer_painter(LayerId::new(
        Order::Foreground,
        Id::new("scoped_dock_drop_indicator"),
    ));
    painter.rect(
        rect.shrink(1.0),
        CornerRadius::ZERO,
        theme::tint(t.accent, 0.12),
        Stroke::new(1.0, t.accent),
        StrokeKind::Inside,
    );
    let _ = slot;
}

fn scoped_insertion_index(slot: &ScopedSlotGeometry, pointer: Pos2) -> usize {
    if !slot.tab_strip_rect.y_range().contains(pointer.y) {
        return slot.tab_rects.len();
    }
    for (idx, (_, rect)) in slot.tab_rects.iter().enumerate() {
        if pointer.x < rect.center().x {
            return idx;
        }
    }
    slot.tab_rects.len()
}

fn paint_scoped_drop_indicator(
    ctx: &egui::Context,
    t: &Tokens,
    slot: &ScopedSlotGeometry,
    index: usize,
) {
    let painter = ctx.layer_painter(LayerId::new(
        Order::Foreground,
        Id::new("scoped_dock_drop_indicator"),
    ));
    painter.rect(
        slot.slot_rect.shrink(1.0),
        CornerRadius::ZERO,
        theme::tint(t.accent, 0.08),
        Stroke::new(1.0, t.accent),
        StrokeKind::Inside,
    );
    let x = if slot.tab_rects.is_empty() {
        slot.tab_strip_rect.left() + 6.0
    } else if index >= slot.tab_rects.len() {
        slot.tab_rects
            .last()
            .map(|(_, rect)| rect.right() + 2.0)
            .unwrap_or(slot.tab_strip_rect.right() - 6.0)
    } else {
        slot.tab_rects[index].1.left()
    };
    let y0 = slot.tab_strip_rect.top() + 3.0;
    let y1 = slot.tab_strip_rect.bottom() - 3.0;
    let stroke = Stroke::new(2.0, t.accent);
    painter.line_segment([Pos2::new(x, y0), Pos2::new(x, y1)], stroke);
    painter.line_segment([Pos2::new(x - 3.0, y0), Pos2::new(x + 3.0, y0)], stroke);
    painter.line_segment([Pos2::new(x - 3.0, y1), Pos2::new(x + 3.0, y1)], stroke);
}

/// Renders the left dock column (all visible `Left` panels) with a draggable tab header.
///
/// The body closure receives the remaining panel UI and the active panel ID, so callers
/// can dispatch any workspace panel in any slot without sharing state across workspaces.
#[allow(clippy::too_many_arguments)]
pub fn render_left_dock_slot(
    ui: &mut Ui,
    t: &Tokens,
    layout: &mut WorkspaceDockLayout,
    geometry: &mut WorkspaceDockGeometry,
    id_salt: &str,
    default_width: f32,
    min_width: f32,
    max_width: f32,
    body: impl FnOnce(&mut Ui, &PanelId),
) {
    if layout.left.panels.is_empty() {
        return;
    }
    let resp = egui::Panel::left(Id::new(id_salt))
        .default_size(default_width)
        .min_size(min_width)
        .max_size(max_width)
        .resizable(true)
        .frame(Frame::new().fill(t.panel))
        .show_separator_line(false)
        .show(ui, |ui| {
            crate::shared::ui::split_panel::lock_panel_content_width(ui, |ui| {
                let slot_rect = ui.max_rect();
                let geom = render_scoped_tab_strip(ui, t, layout, WorkspaceDockSlot::Left, slot_rect);
                geometry.slots.insert(WorkspaceDockSlot::Left, geom);
                if let Some(active) = layout.left.active.clone() {
                    body(ui, &active);
                }
            });
        });
    if let Some(geom) = geometry.slots.get_mut(&WorkspaceDockSlot::Left) {
        geom.slot_rect = resp.response.rect;
    }
}

/// Renders the right dock column, stacking `RightTop` and `RightBottom` panels cleanly.
///
/// Each visible slot gets its own draggable tab strip. The body closure is called for
/// the active panel of each rendered slot.
#[allow(clippy::too_many_arguments)]
pub fn render_right_dock_slots(
    ui: &mut Ui,
    t: &Tokens,
    layout: &mut WorkspaceDockLayout,
    geometry: &mut WorkspaceDockGeometry,
    id_salt: &str,
    default_width: f32,
    min_width: f32,
    max_width: f32,
    mut body: impl FnMut(&mut Ui, WorkspaceDockSlot, &PanelId),
) {
    let has_top = !layout.right_top.panels.is_empty();
    let has_bottom = !layout.right_bottom.panels.is_empty();
    if !has_top && !has_bottom {
        return;
    }
    let resp = egui::Panel::right(Id::new(id_salt))
        .default_size(default_width)
        .min_size(min_width)
        .max_size(max_width)
        .resizable(true)
        .frame(Frame::new().fill(t.panel))
        .show_separator_line(false)
        .show(ui, |ui| {
            crate::shared::ui::split_panel::lock_panel_content_width(ui, |ui| {
                if has_top && has_bottom {
                    let avail_h = ui.available_height();
                    let max_bottom_h = (avail_h - 140.0).max(140.0);
                    let default_bottom_h = (avail_h * 0.54).clamp(140.0, max_bottom_h);
                    let bot_resp = egui::Panel::bottom(Id::new(format!("{id_salt}_bottom")))
                        .default_size(default_bottom_h)
                        .min_size(140.0)
                        .max_size(max_bottom_h)
                        .resizable(true)
                        .frame(Frame::new().fill(t.panel))
                        .show_separator_line(false)
                        .show(ui, |ui| {
                            ui.painter().hline(
                                ui.max_rect().x_range(),
                                ui.max_rect().top(),
                                Stroke::new(1.0, t.line),
                            );
                            let slot_rect = ui.max_rect();
                            let geom = render_scoped_tab_strip(
                                ui,
                                t,
                                layout,
                                WorkspaceDockSlot::RightBottom,
                                slot_rect,
                            );
                            geometry.slots.insert(WorkspaceDockSlot::RightBottom, geom);
                            if let Some(active) = layout.right_bottom.active.clone() {
                                with_right_body_frame(ui, |ui| {
                                    body(ui, WorkspaceDockSlot::RightBottom, &active);
                                });
                            }
                        });
                    if let Some(geom) = geometry.slots.get_mut(&WorkspaceDockSlot::RightBottom) {
                        geom.slot_rect = bot_resp.response.rect;
                    }
                    let top_resp = egui::CentralPanel::default()
                        .frame(Frame::new().fill(t.panel))
                        .show(ui, |ui| {
                            let slot_rect = ui.max_rect();
                            let geom = render_scoped_tab_strip(
                                ui,
                                t,
                                layout,
                                WorkspaceDockSlot::RightTop,
                                slot_rect,
                            );
                            geometry.slots.insert(WorkspaceDockSlot::RightTop, geom);
                            if let Some(active) = layout.right_top.active.clone() {
                                with_right_body_frame(ui, |ui| {
                                    body(ui, WorkspaceDockSlot::RightTop, &active);
                                });
                            }
                        });
                    if let Some(geom) = geometry.slots.get_mut(&WorkspaceDockSlot::RightTop) {
                        geom.slot_rect = top_resp.response.rect;
                    }
                } else {
                    let slot = if has_top {
                        WorkspaceDockSlot::RightTop
                    } else {
                        WorkspaceDockSlot::RightBottom
                    };
                    let slot_rect = ui.max_rect();
                    let geom = render_scoped_tab_strip(ui, t, layout, slot, slot_rect);
                    geometry.slots.insert(slot, geom);
                    let active = if has_top {
                        layout.right_top.active.clone()
                    } else {
                        layout.right_bottom.active.clone()
                    };
                    if let Some(active) = active {
                        with_right_body_frame(ui, |ui| {
                            body(ui, slot, &active);
                        });
                    }
                }
            });
        });
    // Fix slot geometry to the full panel rect for single-slot renders.
    for slot in [WorkspaceDockSlot::RightTop, WorkspaceDockSlot::RightBottom] {
        if let Some(geom) = geometry.slots.get_mut(&slot) {
            if geom.slot_rect == Rect::NOTHING || geom.slot_rect.height() <= 0.0 {
                geom.slot_rect = resp.response.rect;
            }
        }
    }
}

fn with_right_body_frame(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    // Matches the workspace standard right column: content spans
    // x = 1114..1354 on a 1366px viewport (8px left, 12px right inset).
    Frame::new()
        .inner_margin(Margin {
            left: 8,
            right: 12,
            top: 8,
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_max_width(ui.available_width());
            add_contents(ui);
        });
}

/// Renders the top dock slot with a draggable tab header when panels are present.
#[allow(clippy::too_many_arguments)]
pub fn render_top_dock_slot(
    ui: &mut Ui,
    t: &Tokens,
    layout: &mut WorkspaceDockLayout,
    geometry: &mut WorkspaceDockGeometry,
    id_salt: &str,
    body: impl FnOnce(&mut Ui, &PanelId),
) {
    if layout.top.panels.is_empty() {
        return;
    }
    let resp = egui::Panel::top(Id::new(id_salt))
        .default_size(180.0)
        .min_size(100.0)
        .max_size(420.0)
        .resizable(true)
        .frame(Frame::new().fill(t.panel))
        .show_separator_line(false)
        .show(ui, |ui| {
            crate::shared::ui::split_panel::lock_panel_content_width(ui, |ui| {
                let slot_rect = ui.max_rect();
                let geom = render_scoped_tab_strip(ui, t, layout, WorkspaceDockSlot::Top, slot_rect);
                geometry.slots.insert(WorkspaceDockSlot::Top, geom);
                if let Some(active) = layout.top.active.clone() {
                    Frame::new()
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            body(ui, &active);
                        });
                }
            });
        });
    if let Some(geom) = geometry.slots.get_mut(&WorkspaceDockSlot::Top) {
        geom.slot_rect = resp.response.rect;
    }
}

/// Renders the bottom dock slot with a draggable tab header when panels are present.
#[allow(clippy::too_many_arguments)]
pub fn render_bottom_dock_slot(
    ui: &mut Ui,
    t: &Tokens,
    layout: &mut WorkspaceDockLayout,
    geometry: &mut WorkspaceDockGeometry,
    id_salt: &str,
    body: impl FnOnce(&mut Ui, &PanelId),
) {
    if layout.bottom.panels.is_empty() {
        return;
    }
    let collapsed = layout.bottom.collapsed;
    let avail_h = ui.available_height();
    let max_h = BottomDockState::max_expanded_height(avail_h);
    let min_h = BottomDockState::MIN_EXPANDED_HEIGHT.min(max_h);
    let desired_h = layout.bottom.desired_expanded_height(avail_h);
    let mut toggle = false;
    let panel = if collapsed {
        egui::Panel::bottom(Id::new(id_salt))
            .resizable(false)
            .exact_size(BottomDockState::COLLAPSED_HEIGHT)
    } else {
        egui::Panel::bottom(Id::new(id_salt))
            .resizable(true)
            .default_size(desired_h)
            .min_size(min_h)
            .max_size(max_h)
    };
    let resp = panel
        .frame(Frame::new().fill(t.panel))
        .show_separator_line(false)
        .show(ui, |ui| {
            crate::shared::ui::split_panel::lock_panel_content_width(ui, |ui| {
                ui.painter().hline(
                    ui.max_rect().x_range(),
                    ui.max_rect().top(),
                    Stroke::new(1.0, t.line),
                );
                let panel_h = ui.max_rect().height();
                let mut tab_geom = None;
                ui.horizontal(|ui| {
                    let slot_rect = ui.max_rect();
                    let chev = ui.allocate_exact_size(
                        egui::vec2(20.0, DOCK_TAB_HEADER_HEIGHT),
                        Sense::click(),
                    );
                    if chev.1.clicked() {
                        toggle = true;
                    }
                    mv_canvas::icons::paint_icon(
                        ui.painter(),
                        chev.0.center(),
                        if collapsed {
                            mv_canvas::icons::Icon::ChevronRight
                        } else {
                            mv_canvas::icons::Icon::ChevronDown
                        },
                        12.0,
                        t.muted,
                    );
                    tab_geom = Some(render_scoped_tab_strip(
                        ui,
                        t,
                        layout,
                        WorkspaceDockSlot::Bottom,
                        slot_rect,
                    ));
                });
                if let Some(geom) = tab_geom {
                    geometry.slots.insert(WorkspaceDockSlot::Bottom, geom);
                }
                if !collapsed {
                    ui.set_max_height((panel_h - DOCK_TAB_HEADER_HEIGHT).max(0.0));
                    if let Some(active) = layout.bottom.active.clone() {
                        Frame::new()
                            .inner_margin(Margin::same(12))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                body(ui, &active);
                            });
                    }
                }
            });
        });
    if toggle {
        layout.bottom.toggle_collapsed();
    }
    let actual_rect = resp.response.rect;
    if !collapsed {
        layout.bottom.height = actual_rect.height().clamp(min_h, max_h);
    }
    if let Some(geom) = geometry.slots.get_mut(&WorkspaceDockSlot::Bottom) {
        geom.slot_rect = actual_rect;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_layout() -> WorkspaceDockLayout {
        let specs = vec![
            WorkspacePanelSpec::new(
                "auto_rules",
                "AUTO RULES",
                PanelWorkspaceScope::AutoTile,
                true,
            ),
            WorkspacePanelSpec::new(
                "pinned_info",
                "PINNED INFO",
                PanelWorkspaceScope::AutoTile,
                false,
            ),
        ];
        WorkspaceDockLayout::new(
            PanelWorkspaceScope::AutoTile,
            specs,
            DockSlotState::new(
                vec![PanelId::new("auto_rules")],
                Some(PanelId::new("auto_rules")),
            ),
            DockSlotState::new(
                vec![PanelId::new("pinned_info")],
                Some(PanelId::new("pinned_info")),
            ),
            DockSlotState::new(Vec::new(), None),
            BottomDockState::new(Vec::new(), None),
        )
    }

    #[test]
    fn non_draggable_panel_rejects_drag_and_move() {
        let mut layout = test_layout();
        let pinned = PanelId::new("pinned_info");
        assert!(!layout.can_drag_panel(&pinned));
        assert!(!layout.start_drag(pinned.clone()));
        assert!(!layout.move_panel_scoped(
            PanelWorkspaceScope::AutoTile,
            &pinned,
            WorkspaceDockSlot::Left,
            0
        ));
        assert_eq!(layout.slot_of(&pinned), Some(WorkspaceDockSlot::RightTop));
    }

    #[test]
    fn auto_tile_panels_move_to_every_dock_slot() {
        let mut layout = test_layout();
        let rules = PanelId::new("auto_rules");
        for slot in [
            WorkspaceDockSlot::Left,
            WorkspaceDockSlot::Top,
            WorkspaceDockSlot::RightTop,
            WorkspaceDockSlot::RightBottom,
            WorkspaceDockSlot::Bottom,
        ] {
            assert!(layout.accepts_slot(slot));
            assert!(layout.move_panel_scoped(
                PanelWorkspaceScope::AutoTile,
                &rules,
                slot,
                0
            ));
            assert_eq!(layout.slot_of(&rules), Some(slot));
        }
    }

    #[test]
    fn cross_workspace_drop_is_rejected() {
        let mut layout = test_layout();
        let rules = PanelId::new("auto_rules");
        assert!(!layout.move_panel_scoped(
            PanelWorkspaceScope::LevelEditor,
            &rules,
            WorkspaceDockSlot::RightBottom,
            0
        ));
        assert_eq!(layout.slot_of(&rules), Some(WorkspaceDockSlot::Left));

        assert!(layout.move_panel_scoped(
            PanelWorkspaceScope::AutoTile,
            &rules,
            WorkspaceDockSlot::RightBottom,
            0
        ));
        assert_eq!(layout.slot_of(&rules), Some(WorkspaceDockSlot::RightBottom));
    }
}
