//! Panel dock rendering for side slots and collapsible bottom tray.

use egui::{
    pos2, vec2, CornerRadius, CursorIcon, FontId, Id, LayerId, Order, Panel, Pos2, Rect, RichText,
    Sense, Stroke, StrokeKind, Ui,
};
use mv_canvas::icons::{paint_icon, Icon};
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::chevron;
use mv_ui_api::context::EditorCtx;
use mv_ui_api::view::{PanelId, PanelWorkspaceScope};

use crate::features::editor::dock_layout::{
    BottomDockState, DockSlotLocation, ICONIC_RAIL_WIDTH, MIN_GROUP_HEIGHT,
};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::context_menu::{show_context_menu, MenuAnchor, MenuItem};
use crate::shared::ui::dock_tabs::{
    craft_dock_tab, paint_craft_grip_ticks, paint_craft_header_bar, DOCK_TAB_HEADER_HEIGHT,
};

/// Geometry of one custom dock slot for drag/drop hit-testing.
#[derive(Debug, Clone)]
pub struct DockSlotGeometry {
    /// Full outer rect of the slot.
    pub slot_rect: Rect,
    /// Rect of the horizontal tab strip.
    pub tab_strip_rect: Rect,
    /// Panel id and rect for each tab, in display order.
    pub tab_rects: Vec<(PanelId, Rect)>,
}

impl Default for DockSlotGeometry {
    fn default() -> Self {
        Self {
            slot_rect: Rect::NOTHING,
            tab_strip_rect: Rect::NOTHING,
            tab_rects: Vec::new(),
        }
    }
}

/// Geometry of all custom dock slots for the current frame.
#[derive(Debug, Clone, Default)]
pub struct DockGeometry {
    /// Left dock geometry, if visible.
    pub left: Option<DockSlotGeometry>,
    /// Right dock geometry, if visible.
    pub right: Option<DockSlotGeometry>,
    /// Bottom dock geometry, if visible.
    pub bottom: Option<DockSlotGeometry>,
}

impl DockGeometry {
    fn slot(&self, location: DockSlotLocation) -> Option<&DockSlotGeometry> {
        match location {
            DockSlotLocation::Left => self.left.as_ref(),
            DockSlotLocation::Right => self.right.as_ref(),
            DockSlotLocation::Bottom => self.bottom.as_ref(),
        }
    }

    fn iter(&self) -> impl Iterator<Item = (DockSlotLocation, &DockSlotGeometry)> {
        [
            (DockSlotLocation::Left, self.left.as_ref()),
            (DockSlotLocation::Right, self.right.as_ref()),
            (DockSlotLocation::Bottom, self.bottom.as_ref()),
        ]
        .into_iter()
        .filter_map(|(location, geometry)| geometry.map(|geometry| (location, geometry)))
    }
}

/// Renders the collapsible bottom dock panel in the center column.
pub fn render_bottom_dock(app: &mut ShellApp, ui: &mut Ui) -> Option<DockSlotGeometry> {
    if app.dock_layout.bottom.panels.is_empty() {
        return None;
    }

    let t = Tokens::get(ui.ctx());
    let is_collapsed = app.dock_layout.bottom.collapsed;
    let available_height = ui.available_height();
    let max_height = BottomDockState::max_expanded_height(available_height);
    let min_height = BottomDockState::MIN_EXPANDED_HEIGHT.min(max_height);
    let desired_height = app
        .dock_layout
        .bottom
        .desired_expanded_height(available_height);

    let bar_id = Id::new("bottom_dock");
    if !is_collapsed {
        // `PanelState` is a rendering cache. It can be stale after a collapse
        // or after the window was resized, so normalise it before showing the
        // panel instead of trusting an old full-height rect.
        if let Some(mut state) = egui::panel::PanelState::load(ui.ctx(), bar_id) {
            let stored_height = state.outer_rect.height();
            let collapsed = BottomDockState::COLLAPSED_HEIGHT + 2.0;
            if stored_height < collapsed || stored_height > max_height + 0.5 {
                state.outer_rect.min.y = state.outer_rect.max.y - desired_height;
                ui.ctx().data_mut(|d| d.insert_persisted(bar_id, state));
            }
        }
    }

    let panel = if is_collapsed {
        Panel::bottom("bottom_dock")
            .resizable(false)
            .exact_size(BottomDockState::COLLAPSED_HEIGHT)
    } else {
        Panel::bottom("bottom_dock")
            .resizable(true)
            .default_size(desired_height)
            .min_size(min_height)
            .max_size(max_height)
    };

    let response = panel
        .frame(
            egui::Frame::new()
                .fill(t.panel)
                .inner_margin(egui::Margin::ZERO),
        )
        .show(ui, |ui| {
            let panel_height = ui.max_rect().height();
            // Header bar
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut tab_rects = Vec::new();
            let bar_rect = Rect::from_min_size(
                ui.cursor().min,
                vec2(ui.available_width(), BottomDockState::COLLAPSED_HEIGHT),
            );
            paint_craft_header_bar(ui, &t, bar_rect);
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), BottomDockState::COLLAPSED_HEIGHT),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.add_space(4.0);
                    ui.spacing_mut().item_spacing.x = 0.0;

                    let chev = chevron(ui, !is_collapsed, t.muted);
                    if chev.clicked() {
                        app.dock_layout.bottom.toggle_collapsed();
                    }
                    ui.add_space(2.0);

                    let panels = app.dock_layout.bottom.panels.clone();
                    let active = app.dock_layout.bottom.active.clone();

                    for (idx, panel_id) in panels.iter().enumerate() {
                        let is_selected = active.as_ref() == Some(panel_id);
                        let (title, can_drag) = panel_title_and_drag(app, panel_id);
                        let tab_w = (title.chars().count() as f32 * 7.5 + 28.0).clamp(72.0, 140.0);

                        let btn = craft_dock_tab(
                            ui,
                            &t,
                            Id::new(("bottom_dock_tab", panel_id)),
                            &title,
                            is_selected && !is_collapsed,
                            if can_drag {
                                CursorIcon::Grab
                            } else {
                                CursorIcon::PointingHand
                            },
                            t.panel,
                            tab_w,
                            idx == 0,
                        );
                        tab_rects.push((panel_id.clone(), btn.rect));
                        if can_drag && btn.drag_started_by(egui::PointerButton::Primary) {
                            app.dock_layout.start_drag(panel_id.clone());
                        }
                        if btn.clicked() {
                            if is_selected {
                                // Clicking active tab toggles collapse
                                app.dock_layout.bottom.toggle_collapsed();
                            } else {
                                // Clicking inactive tab selects it and expands
                                app.dock_layout.bottom.active = Some(panel_id.clone());
                                app.dock_layout.bottom.collapsed = false;
                            }
                        }

                        // Context menu to move dock (only when `can_dragable` + scope match)
                        if can_drag {
                            let dock_items = [
                                MenuItem::action(
                                    DockSlotLocation::Left,
                                    "Move to Left Dock",
                                    Icon::ChevronLeft,
                                ),
                                MenuItem::action(
                                    DockSlotLocation::Right,
                                    "Move to Right Dock",
                                    Icon::ChevronRight,
                                ),
                            ];
                            if let Some(target) =
                                show_context_menu(ui, MenuAnchor::context_menu(&btn), &dock_items)
                            {
                                app.dock_layout.move_panel(panel_id, target);
                            }
                        }
                    }

                    let rem_w = ui.available_width();
                    if rem_w > 0.0 {
                        let (grip_r, _) = ui.allocate_exact_size(
                            vec2(rem_w, BottomDockState::COLLAPSED_HEIGHT),
                            Sense::hover(),
                        );
                        paint_craft_grip_ticks(ui, &t, grip_r);
                    }
                },
            );

            // Divider under the header.
            let divider = ui.min_rect().bottom() - 0.5;
            ui.painter()
                .hline(ui.max_rect().x_range(), divider, t.hairline());

            // Content (only if expanded)
            if !is_collapsed {
                ui.spacing_mut().item_spacing.y = 0.0;
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(theme::PANEL_PAD, 8))
                    .show(ui, |ui| {
                        // Use the panel's actual height rather than the
                        // remembered height so the console can grow while the
                        // user drags the divider.
                        ui.set_max_height(
                            (panel_height - BottomDockState::COLLAPSED_HEIGHT - 16.0).max(0.0),
                        );
                        if let Some(active_id) = app.dock_layout.bottom.active.clone() {
                            if let Some(panel) = app.registry.find_panel_mut(&active_id) {
                                let mut cx = EditorCtx::new(
                                    &app.project,
                                    &app.undo_stack,
                                    &app.session,
                                    &mut app.events,
                                    &mut app.pending_commands,
                                    &*app.assets,
                                );
                                panel.ui(ui, &mut cx);
                            }
                        }
                    });
            }

            tab_rects
        });

    let slot_rect = response.response.rect;
    let tab_strip_rect = Rect::from_min_size(
        slot_rect.min,
        egui::vec2(slot_rect.width(), BottomDockState::COLLAPSED_HEIGHT),
    );

    // Update remembered expanded height, clamped to the current window.
    if !is_collapsed {
        let actual_height = response.response.rect.height();
        app.dock_layout.bottom.height = actual_height.clamp(min_height, max_height);
    }

    Some(DockSlotGeometry {
        slot_rect,
        tab_strip_rect,
        tab_rects: response.inner,
    })
}

/// Maps a [`PanelId`] to a semantic Fleiya icon for iconic rail & menus.
pub fn panel_icon_for_id(id: &PanelId) -> Icon {
    match id.as_str() {
        "project" => Icon::Tree,
        "layers" => Icon::Layer,
        "inspector" => Icon::Sliders,
        "tileset" | "tile_palette" => Icon::Tileset,
        "console" => Icon::Code,
        "entities" => Icon::Entity,
        "enums" => Icon::Enum,
        _ => Icon::Window,
    }
}

fn resolve_panel_id(app: &ShellApp, id: &PanelId) -> PanelId {
    if app.registry.find_panel(id).is_some() {
        id.clone()
    } else if id.as_str() == "tileset" {
        PanelId::new("tile_palette")
    } else if id.as_str() == "tile_palette" {
        PanelId::new("tileset")
    } else {
        id.clone()
    }
}

fn panel_title_and_drag(app: &ShellApp, panel_id: &PanelId) -> (String, bool) {
    let resolved = resolve_panel_id(app, panel_id);
    let panel_ref = app.registry.find_panel(&resolved);
    let title = if resolved.as_str() == "tileset" {
        // The combined palette is the dock for whichever layer is selected, so
        // its tab follows the layer kind instead of a fixed "Tileset" label.
        tileset_panel_title(active_layer_kind(app)).to_owned()
    } else {
        panel_ref
            .map(|p| p.title().to_owned())
            .unwrap_or_else(|| panel_id.as_str().to_owned())
    };
    let can_drag = panel_ref.is_none_or(|p| {
        p.can_dragable()
            && matches!(
                p.workspace_scope(),
                PanelWorkspaceScope::LevelEditor | PanelWorkspaceScope::Global
            )
    });
    (title, can_drag)
}

/// Tab title for the combined palette, derived from the active layer kind.
fn tileset_panel_title(kind: Option<mv_core::layer::LayerKind>) -> &'static str {
    use mv_core::layer::LayerKind;
    match kind {
        Some(LayerKind::IntGrid) => "IntGrid",
        Some(LayerKind::Entities) => "Entities",
        Some(LayerKind::Auto) => "Auto Layer",
        Some(LayerKind::Tiles) | None => "Tileset",
    }
}

/// Layer kind selected in the Layers panel, if any.
fn active_layer_kind(app: &ShellApp) -> Option<mv_core::layer::LayerKind> {
    let layer_id = app.session.active_layer?;
    app.project.defs.layer(layer_id).map(|def| def.kind)
}

fn render_panel_body(app: &mut ShellApp, ui: &mut Ui, id: &PanelId) {
    let target_id = resolve_panel_id(app, id);
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(theme::PANEL_PAD, 8))
        .show(ui, |ui| {
            // Pin the body to the dock's current width. Without this a
            // horizontally laid-out toolbar or a long label can report a
            // larger minimum width, which makes the resizable side panel
            // grow by itself every frame it is shown.
            ui.set_width(ui.available_width());
            if let Some(panel) = app.registry.find_panel_mut(&target_id) {
                let mut cx = EditorCtx::new(
                    &app.project,
                    &app.undo_stack,
                    &app.session,
                    &mut app.events,
                    &mut app.pending_commands,
                    &*app.assets,
                );
                panel.ui(ui, &mut cx);
            }
        });
}

#[derive(Clone, PartialEq)]
enum TabMenuAction {
    MoveTo(DockSlotLocation),
    SplitToNewGroup,
    MergeGroups,
    FloatPanel,
    CollapseToIcons,
    ClosePanel,
}

#[derive(Clone, PartialEq)]
enum ColumnMenuAction {
    ToggleIconic,
    MergeGroups,
    RestorePanel(PanelId),
    ResetLayout,
}

/// Renders a side dock slot (`Left` or `Right`), supporting `craft-libs` Iconic Rail,
/// `ColumnBar` collapse/menu, stacked vertical groups with splitters, and floating/closing.
pub fn render_dock_slot(
    app: &mut ShellApp,
    ui: &mut Ui,
    location: DockSlotLocation,
) -> DockSlotGeometry {
    let t = Tokens::get(ui.ctx());
    let slot_rect = ui.max_rect();

    match location {
        DockSlotLocation::Left => app.dock_layout.left.sync_groups(),
        DockSlotLocation::Right => app.dock_layout.right.sync_groups(),
        DockSlotLocation::Bottom => {}
    }

    let is_iconic = match location {
        DockSlotLocation::Left => app.dock_layout.left.iconic,
        DockSlotLocation::Right => app.dock_layout.right.iconic,
        DockSlotLocation::Bottom => false,
    };

    if is_iconic {
        render_column_bar(app, ui, &t, location, true);
        render_iconic_rail(app, ui, &t, location);
        return DockSlotGeometry {
            slot_rect,
            tab_strip_rect: Rect::NOTHING,
            tab_rects: Vec::new(),
        };
    }

    let groups = match location {
        DockSlotLocation::Left => app.dock_layout.left.groups.clone(),
        DockSlotLocation::Right => app.dock_layout.right.groups.clone(),
        DockSlotLocation::Bottom => {
            return DockSlotGeometry {
                slot_rect,
                tab_strip_rect: Rect::NOTHING,
                tab_rects: Vec::new(),
            }
        }
    };

    let mut all_tab_rects = Vec::new();
    let mut first_tab_strip = Rect::from_min_size(
        pos2(slot_rect.min.x, ui.cursor().min.y),
        vec2(slot_rect.width(), theme::TAB_H),
    );
    let group_count = groups.len();
    let last_expanded_idx = groups.iter().rposition(|g| !g.collapsed);
    let mut split_target: Option<PanelId> = None;
    let mut merge_groups_req = false;
    let mut toggle_iconic_req = false;
    let mut float_target: Option<(PanelId, [f32; 2])> = None;
    let mut close_target: Option<PanelId> = None;
    let mut move_target: Option<(PanelId, DockSlotLocation)> = None;

    for (g_idx, grp) in groups.iter().enumerate() {
        let strip_top = ui.cursor().min.y;
        let tab_strip_rect = Rect::from_min_size(
            pos2(slot_rect.min.x, strip_top),
            vec2(slot_rect.width(), DOCK_TAB_HEADER_HEIGHT),
        );
        if g_idx == 0 {
            first_tab_strip = tab_strip_rect;
        }
        paint_craft_header_bar(ui, &t, tab_strip_rect);

        // Full-width craft-libs DockGroup header: flush tabs + grip ticks + column/group controls
        let group_tabs = ui
            .allocate_ui_with_layout(
                vec2(ui.available_width(), DOCK_TAB_HEADER_HEIGHT),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    let mut rects = Vec::new();
                    let show_col_controls = g_idx == 0;
                    let right_controls_w = if show_col_controls { 48.0 } else { 0.0 };
                    let left_chevron_w = if group_count > 1 { 22.0 } else { 0.0 };
                    let tabs_budget =
                        (ui.available_width() - right_controls_w - left_chevron_w).max(64.0);
                    let tab_width =
                        (tabs_budget / grp.panels.len().max(1) as f32).clamp(56.0, 132.0);

                    if group_count > 1 {
                        let chev = chevron(ui, !grp.collapsed, t.muted);
                        if chev.clicked() {
                            let slot = match location {
                                DockSlotLocation::Left => &mut app.dock_layout.left,
                                DockSlotLocation::Right => &mut app.dock_layout.right,
                                DockSlotLocation::Bottom => unreachable!(),
                            };
                            if let Some(g) = slot.groups.get_mut(g_idx) {
                                g.collapsed = !g.collapsed;
                            }
                        }
                    }
                    ui.spacing_mut().item_spacing.x = 0.0;
                    for (t_idx, panel_id) in grp.panels.iter().enumerate() {
                        let is_selected = grp.active.as_ref() == Some(panel_id);
                        let (title, can_drag) = panel_title_and_drag(app, panel_id);
                        let btn = craft_dock_tab(
                            ui,
                            &t,
                            Id::new(("dock_slot_tab", location, g_idx, panel_id)),
                            &title,
                            is_selected && !grp.collapsed,
                            if can_drag {
                                CursorIcon::Grab
                            } else {
                                CursorIcon::PointingHand
                            },
                            t.panel,
                            tab_width,
                            t_idx == 0 && group_count > 1,
                        );
                        rects.push((panel_id.clone(), btn.rect));

                        if can_drag && btn.drag_started_by(egui::PointerButton::Primary) {
                            app.dock_layout.start_drag(panel_id.clone());
                        }
                        if btn.clicked() {
                            let slot = match location {
                                DockSlotLocation::Left => &mut app.dock_layout.left,
                                DockSlotLocation::Right => &mut app.dock_layout.right,
                                DockSlotLocation::Bottom => unreachable!(),
                            };
                            if let Some(g) = slot.groups.get_mut(g_idx) {
                                g.set_active(panel_id.clone());
                                g.collapsed = false;
                            }
                            slot.active = Some(panel_id.clone());
                        }

                        if can_drag {
                            let mut items = Vec::new();
                            if location != DockSlotLocation::Left {
                                items.push(MenuItem::action(
                                    TabMenuAction::MoveTo(DockSlotLocation::Left),
                                    "Move to Left Dock",
                                    Icon::ChevronLeft,
                                ));
                            }
                            if location != DockSlotLocation::Right {
                                items.push(MenuItem::action(
                                    TabMenuAction::MoveTo(DockSlotLocation::Right),
                                    "Move to Right Dock",
                                    Icon::ChevronRight,
                                ));
                            }
                            if location != DockSlotLocation::Bottom {
                                items.push(MenuItem::action(
                                    TabMenuAction::MoveTo(DockSlotLocation::Bottom),
                                    "Move to Bottom Dock",
                                    Icon::ChevronDown,
                                ));
                            }
                            if grp.panels.len() > 1 {
                                items.push(MenuItem::separator());
                                items.push(MenuItem::action(
                                    TabMenuAction::SplitToNewGroup,
                                    "Split into New Group",
                                    Icon::SplitVertical,
                                ));
                            }
                            if group_count > 1 {
                                items.push(MenuItem::action(
                                    TabMenuAction::MergeGroups,
                                    "Merge Stacked Groups",
                                    Icon::Layer,
                                ));
                            }
                            items.push(MenuItem::separator());
                            items.push(MenuItem::action(
                                TabMenuAction::FloatPanel,
                                "Float Panel",
                                Icon::Window,
                            ));
                            items.push(MenuItem::action(
                                TabMenuAction::CollapseToIcons,
                                "Collapse to Icons",
                                Icon::Collapse,
                            ));
                            items.push(MenuItem::destructive(
                                TabMenuAction::ClosePanel,
                                "Close Panel",
                                Icon::Close,
                            ));

                            if let Some(action) =
                                show_context_menu(ui, MenuAnchor::context_menu(&btn), &items)
                            {
                                match action {
                                    TabMenuAction::MoveTo(loc) => {
                                        move_target = Some((panel_id.clone(), loc));
                                    }
                                    TabMenuAction::SplitToNewGroup => {
                                        split_target = Some(panel_id.clone());
                                    }
                                    TabMenuAction::MergeGroups => {
                                        merge_groups_req = true;
                                    }
                                    TabMenuAction::FloatPanel => {
                                        let p = btn.rect.center();
                                        float_target = Some((
                                            panel_id.clone(),
                                            [(p.x - 140.0).max(24.0), (p.y + 12.0).max(48.0)],
                                        ));
                                    }
                                    TabMenuAction::CollapseToIcons => {
                                        toggle_iconic_req = true;
                                    }
                                    TabMenuAction::ClosePanel => {
                                        close_target = Some(panel_id.clone());
                                    }
                                }
                            }
                        }
                    }

                    // Grip ticks in remaining header room + right-aligned column controls
                    let rem_w = (ui.available_width() - right_controls_w).max(0.0);
                    if rem_w > 0.0 {
                        let (grip_r, _) = ui.allocate_exact_size(
                            vec2(rem_w, DOCK_TAB_HEADER_HEIGHT),
                            Sense::hover(),
                        );
                        paint_craft_grip_ticks(ui, &t, grip_r);
                    }
                    if show_col_controls {
                        render_inline_column_controls(app, ui, &t, location);
                    }
                    rects
                },
            )
            .inner;
        all_tab_rects.extend(group_tabs);

        // Group body
        if !grp.collapsed {
            let active_panel = match location {
                DockSlotLocation::Left => app
                    .dock_layout
                    .left
                    .groups
                    .get(g_idx)
                    .and_then(|g| g.active.clone()),
                DockSlotLocation::Right => app
                    .dock_layout
                    .right
                    .groups
                    .get(g_idx)
                    .and_then(|g| g.active.clone()),
                DockSlotLocation::Bottom => None,
            };

            let is_fill_group = Some(g_idx) == last_expanded_idx;
            let remaining_h = ui.available_height().max(MIN_GROUP_HEIGHT);
            let body_h = if is_fill_group {
                remaining_h
            } else {
                let max_h = (remaining_h - MIN_GROUP_HEIGHT).max(MIN_GROUP_HEIGHT);
                grp.height.clamp(MIN_GROUP_HEIGHT, max_h)
            };

            if let Some(active_id) = active_panel {
                ui.allocate_ui_with_layout(
                    vec2(ui.available_width(), body_h),
                    egui::Layout::top_down(egui::Align::LEFT),
                    |ui| {
                        ui.set_min_height(body_h);
                        ui.set_max_height(body_h);
                        render_panel_body(app, ui, &active_id);
                    },
                );
            }

            // Draggable horizontal splitter between stacked groups
            if g_idx + 1 < group_count && !is_fill_group {
                let (sep_rect, sep_resp) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 5.0), Sense::drag());
                let active_sep = sep_resp.hovered() || sep_resp.dragged();
                if active_sep {
                    ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
                }
                ui.painter().hline(
                    sep_rect.x_range(),
                    sep_rect.center().y,
                    if active_sep {
                        Stroke::new(1.5, t.accent)
                    } else {
                        t.hairline()
                    },
                );
                if sep_resp.dragged_by(egui::PointerButton::Primary) {
                    let dy = sep_resp.drag_delta().y;
                    let slot = match location {
                        DockSlotLocation::Left => &mut app.dock_layout.left,
                        DockSlotLocation::Right => &mut app.dock_layout.right,
                        DockSlotLocation::Bottom => unreachable!(),
                    };
                    if let Some(g) = slot.groups.get_mut(g_idx) {
                        g.height = (g.height + dy).max(MIN_GROUP_HEIGHT);
                    }
                }
            }
        }
    }

    if let Some((pid, target)) = move_target {
        app.dock_layout.move_panel(&pid, target);
    }
    if let Some(pid) = split_target {
        match location {
            DockSlotLocation::Left => app.dock_layout.left.split_into_new_group(&pid),
            DockSlotLocation::Right => app.dock_layout.right.split_into_new_group(&pid),
            DockSlotLocation::Bottom => {}
        }
    }
    if merge_groups_req {
        match location {
            DockSlotLocation::Left => app.dock_layout.left.merge_groups(),
            DockSlotLocation::Right => app.dock_layout.right.merge_groups(),
            DockSlotLocation::Bottom => {}
        }
    }
    if toggle_iconic_req {
        match location {
            DockSlotLocation::Left => app.dock_layout.left.toggle_iconic(),
            DockSlotLocation::Right => app.dock_layout.right.toggle_iconic(),
            DockSlotLocation::Bottom => {}
        }
    }
    if let Some((pid, pos)) = float_target {
        app.dock_layout.float_panel(&pid, pos);
    }
    if let Some(pid) = close_target {
        app.dock_layout.close_panel(&pid);
    }

    DockSlotGeometry {
        slot_rect,
        tab_strip_rect: first_tab_strip,
        tab_rects: all_tab_rects,
    }
}

/// Renders the inline collapse-to-icons chevron and `⋮` column menu inside the top group header.
fn render_inline_column_controls(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    location: DockSlotLocation,
) {
    let arrow_icon = match location {
        DockSlotLocation::Left => Icon::ChevronLeft,
        DockSlotLocation::Right => Icon::ChevronRight,
        DockSlotLocation::Bottom => Icon::ChevronDown,
    };
    let (arrow_rect, arrow_resp) =
        ui.allocate_exact_size(vec2(24.0, DOCK_TAB_HEADER_HEIGHT), Sense::click());
    let arrow_resp = arrow_resp
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Collapse to icons");
    if arrow_resp.hovered() {
        ui.painter()
            .rect_filled(arrow_rect, CornerRadius::ZERO, t.bg);
    }
    paint_icon(
        ui.painter(),
        arrow_rect.center(),
        arrow_icon,
        12.0,
        if arrow_resp.hovered() {
            t.ink_strong
        } else {
            t.muted
        },
    );
    if arrow_resp.clicked() {
        match location {
            DockSlotLocation::Left => app.dock_layout.left.toggle_iconic(),
            DockSlotLocation::Right => app.dock_layout.right.toggle_iconic(),
            DockSlotLocation::Bottom => {}
        }
    }

    let (menu_rect, menu_resp) =
        ui.allocate_exact_size(vec2(24.0, DOCK_TAB_HEADER_HEIGHT), Sense::click());
    let menu_resp = menu_resp
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text("Column options");
    if menu_resp.hovered() {
        ui.painter()
            .rect_filled(menu_rect, CornerRadius::ZERO, t.bg);
    }
    paint_icon(
        ui.painter(),
        menu_rect.center(),
        Icon::DotsThreeVertical,
        12.0,
        if menu_resp.hovered() {
            t.ink_strong
        } else {
            t.muted
        },
    );

    let group_len = match location {
        DockSlotLocation::Left => app.dock_layout.left.groups.len(),
        DockSlotLocation::Right => app.dock_layout.right.groups.len(),
        DockSlotLocation::Bottom => 1,
    };
    let mut items = vec![MenuItem::action(
        ColumnMenuAction::ToggleIconic,
        "Collapse to Icons",
        Icon::Collapse,
    )];
    if group_len > 1 {
        items.push(MenuItem::action(
            ColumnMenuAction::MergeGroups,
            "Merge Stacked Groups",
            Icon::Layer,
        ));
    }
    if !app.dock_layout.closed_panels.is_empty() {
        let restore_items: Vec<MenuItem<ColumnMenuAction>> = app
            .dock_layout
            .closed_panels
            .iter()
            .map(|pid| {
                let (title, _) = panel_title_and_drag(app, pid);
                MenuItem::action(
                    ColumnMenuAction::RestorePanel(pid.clone()),
                    title,
                    panel_icon_for_id(pid),
                )
            })
            .collect();
        items.push(MenuItem::submenu(
            ColumnMenuAction::ToggleIconic,
            "Restore Closed Panel",
            Icon::Add,
            restore_items,
        ));
    }
    items.push(MenuItem::separator());
    items.push(MenuItem::action(
        ColumnMenuAction::ResetLayout,
        "Reset Dock Layout",
        Icon::Refresh,
    ));

    if let Some(action) = show_context_menu(ui, MenuAnchor::button(&menu_resp), &items) {
        match action {
            ColumnMenuAction::ToggleIconic => match location {
                DockSlotLocation::Left => app.dock_layout.left.toggle_iconic(),
                DockSlotLocation::Right => app.dock_layout.right.toggle_iconic(),
                DockSlotLocation::Bottom => {}
            },
            ColumnMenuAction::MergeGroups => match location {
                DockSlotLocation::Left => app.dock_layout.left.merge_groups(),
                DockSlotLocation::Right => app.dock_layout.right.merge_groups(),
                DockSlotLocation::Bottom => {}
            },
            ColumnMenuAction::RestorePanel(pid) => {
                app.dock_layout.restore_panel(&pid, location);
            }
            ColumnMenuAction::ResetLayout => {
                app.dock_layout.reset_default();
            }
        }
    }
}

fn render_column_bar(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    location: DockSlotLocation,
    is_iconic: bool,
) {
    let bar_h = 24.0;
    let (bar_rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), bar_h), Sense::hover());
    ui.painter().rect_filled(bar_rect, CornerRadius::ZERO, t.bg);
    ui.painter()
        .hline(bar_rect.x_range(), bar_rect.bottom() - 0.5, t.hairline());

    let arrow_icon = match (location, is_iconic) {
        (DockSlotLocation::Left, false) => Icon::ChevronLeft,
        (DockSlotLocation::Left, true) => Icon::ChevronRight,
        (DockSlotLocation::Right, false) => Icon::ChevronRight,
        (DockSlotLocation::Right, true) => Icon::ChevronLeft,
        (DockSlotLocation::Bottom, _) => Icon::ChevronDown,
    };
    let arrow_tip = if is_iconic {
        "Expand panel column"
    } else {
        "Collapse to icons"
    };

    let arrow_rect = Rect::from_center_size(
        pos2(bar_rect.left() + 14.0, bar_rect.center().y),
        vec2(20.0, 20.0),
    );
    let arrow_resp = ui
        .interact(
            arrow_rect,
            Id::new(("dock_col_arrow", location)),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(arrow_tip);
    if arrow_resp.hovered() {
        ui.painter()
            .rect_filled(arrow_rect, CornerRadius::ZERO, t.sunken);
    }
    paint_icon(
        ui.painter(),
        arrow_rect.center(),
        arrow_icon,
        12.0,
        if arrow_resp.hovered() {
            t.ink_strong
        } else {
            t.muted
        },
    );
    if arrow_resp.clicked() {
        match location {
            DockSlotLocation::Left => app.dock_layout.left.toggle_iconic(),
            DockSlotLocation::Right => app.dock_layout.right.toggle_iconic(),
            DockSlotLocation::Bottom => {}
        }
    }

    if !is_iconic {
        let menu_rect = Rect::from_center_size(
            pos2(bar_rect.right() - 14.0, bar_rect.center().y),
            vec2(20.0, 20.0),
        );
        let menu_resp = ui
            .interact(
                menu_rect,
                Id::new(("dock_col_menu", location)),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text("Column options");
        if menu_resp.hovered() {
            ui.painter()
                .rect_filled(menu_rect, CornerRadius::ZERO, t.sunken);
        }
        paint_icon(
            ui.painter(),
            menu_rect.center(),
            Icon::DotsThreeVertical,
            12.0,
            if menu_resp.hovered() {
                t.ink_strong
            } else {
                t.muted
            },
        );

        let group_len = match location {
            DockSlotLocation::Left => app.dock_layout.left.groups.len(),
            DockSlotLocation::Right => app.dock_layout.right.groups.len(),
            DockSlotLocation::Bottom => 1,
        };
        let mut items = vec![MenuItem::action(
            ColumnMenuAction::ToggleIconic,
            "Collapse to Icons",
            Icon::Collapse,
        )];
        if group_len > 1 {
            items.push(MenuItem::action(
                ColumnMenuAction::MergeGroups,
                "Merge Stacked Groups",
                Icon::Layer,
            ));
        }
        if !app.dock_layout.closed_panels.is_empty() {
            let restore_items: Vec<MenuItem<ColumnMenuAction>> = app
                .dock_layout
                .closed_panels
                .iter()
                .map(|pid| {
                    let (title, _) = panel_title_and_drag(app, pid);
                    MenuItem::action(
                        ColumnMenuAction::RestorePanel(pid.clone()),
                        title,
                        panel_icon_for_id(pid),
                    )
                })
                .collect();
            items.push(MenuItem::submenu(
                ColumnMenuAction::ToggleIconic,
                "Restore Closed Panel",
                Icon::Add,
                restore_items,
            ));
        }
        items.push(MenuItem::separator());
        items.push(MenuItem::action(
            ColumnMenuAction::ResetLayout,
            "Reset Dock Layout",
            Icon::Refresh,
        ));

        if let Some(action) = show_context_menu(ui, MenuAnchor::button(&menu_resp), &items) {
            match action {
                ColumnMenuAction::ToggleIconic => match location {
                    DockSlotLocation::Left => app.dock_layout.left.toggle_iconic(),
                    DockSlotLocation::Right => app.dock_layout.right.toggle_iconic(),
                    DockSlotLocation::Bottom => {}
                },
                ColumnMenuAction::MergeGroups => match location {
                    DockSlotLocation::Left => app.dock_layout.left.merge_groups(),
                    DockSlotLocation::Right => app.dock_layout.right.merge_groups(),
                    DockSlotLocation::Bottom => {}
                },
                ColumnMenuAction::RestorePanel(pid) => {
                    app.dock_layout.restore_panel(&pid, location);
                }
                ColumnMenuAction::ResetLayout => {
                    app.dock_layout.reset_default();
                }
            }
        }
    }
}

fn render_iconic_rail(app: &mut ShellApp, ui: &mut Ui, t: &Tokens, location: DockSlotLocation) {
    let (groups, active_flyout) = match location {
        DockSlotLocation::Left => (
            app.dock_layout.left.groups.clone(),
            app.dock_layout.left.flyout_panel.clone(),
        ),
        DockSlotLocation::Right => (
            app.dock_layout.right.groups.clone(),
            app.dock_layout.right.flyout_panel.clone(),
        ),
        DockSlotLocation::Bottom => return,
    };

    ui.spacing_mut().item_spacing.y = 2.0;
    ui.add_space(4.0);

    for (g_idx, grp) in groups.iter().enumerate() {
        if g_idx > 0 {
            ui.add_space(2.0);
            let (sep_r, _) = ui.allocate_exact_size(vec2(ICONIC_RAIL_WIDTH, 1.0), Sense::hover());
            ui.painter()
                .hline(sep_r.x_range(), sep_r.center().y, t.hairline());
            ui.add_space(2.0);
        }

        for panel_id in &grp.panels {
            let (title, can_drag) = panel_title_and_drag(app, panel_id);
            let is_open = active_flyout.as_ref() == Some(panel_id);
            let (cell_rect, cell_resp) =
                ui.allocate_exact_size(vec2(ICONIC_RAIL_WIDTH, 36.0), Sense::click());
            let hovered = cell_resp.hovered();

            if is_open || hovered {
                ui.painter()
                    .rect_filled(cell_rect, CornerRadius::ZERO, t.sunken);
            }
            if is_open {
                let bar_x = if location == DockSlotLocation::Left {
                    cell_rect.right() - 2.0
                } else {
                    cell_rect.left()
                };
                let bar_rect =
                    Rect::from_min_size(pos2(bar_x, cell_rect.top() + 4.0), vec2(2.0, 28.0));
                ui.painter()
                    .rect_filled(bar_rect, CornerRadius::ZERO, t.accent);
            }

            paint_icon(
                ui.painter(),
                cell_rect.center(),
                panel_icon_for_id(panel_id),
                16.0,
                if is_open || hovered {
                    t.ink_strong
                } else {
                    t.muted
                },
            );

            let cell_resp = cell_resp
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(&title);

            if can_drag && cell_resp.drag_started_by(egui::PointerButton::Primary) {
                app.dock_layout.start_drag(panel_id.clone());
            }

            if cell_resp.clicked() {
                let slot = match location {
                    DockSlotLocation::Left => &mut app.dock_layout.left,
                    DockSlotLocation::Right => &mut app.dock_layout.right,
                    DockSlotLocation::Bottom => unreachable!(),
                };
                if slot.flyout_panel.as_ref() == Some(panel_id) {
                    slot.flyout_panel = None;
                } else {
                    slot.flyout_panel = Some(panel_id.clone());
                    slot.set_active(panel_id.clone());
                }
            }

            let items = [
                MenuItem::action(
                    TabMenuAction::CollapseToIcons,
                    "Expand Column",
                    Icon::Expand,
                ),
                MenuItem::action(TabMenuAction::FloatPanel, "Float Panel", Icon::Window),
                MenuItem::destructive(TabMenuAction::ClosePanel, "Close Panel", Icon::Close),
            ];
            if let Some(action) =
                show_context_menu(ui, MenuAnchor::context_menu(&cell_resp), &items)
            {
                match action {
                    TabMenuAction::CollapseToIcons => match location {
                        DockSlotLocation::Left => app.dock_layout.left.toggle_iconic(),
                        DockSlotLocation::Right => app.dock_layout.right.toggle_iconic(),
                        DockSlotLocation::Bottom => {}
                    },
                    TabMenuAction::FloatPanel => {
                        let p = cell_rect.center();
                        app.dock_layout
                            .float_panel(panel_id, [(p.x + 24.0).min(800.0), p.y.max(48.0)]);
                    }
                    TabMenuAction::ClosePanel => app.dock_layout.close_panel(panel_id),
                    _ => {}
                }
            }
        }
    }
}

/// Renders the `craft-libs`-style floating Flyout when a side dock is in iconic mode.
pub fn render_side_flyout(
    app: &mut ShellApp,
    ctx: &egui::Context,
    location: DockSlotLocation,
    rail_rect: Rect,
) {
    let (is_iconic, flyout_id, flyout_w) = match location {
        DockSlotLocation::Left => (
            app.dock_layout.left.iconic,
            app.dock_layout.left.flyout_panel.clone(),
            app.dock_layout.left.flyout_width,
        ),
        DockSlotLocation::Right => (
            app.dock_layout.right.iconic,
            app.dock_layout.right.flyout_panel.clone(),
            app.dock_layout.right.flyout_width,
        ),
        DockSlotLocation::Bottom => return,
    };
    if !is_iconic {
        return;
    }
    let Some(panel_id) = flyout_id else {
        return;
    };

    let t = Tokens::get(ctx);
    let w = flyout_w.clamp(220.0, 460.0);
    let h = rail_rect.height().max(200.0);
    let pos = match location {
        DockSlotLocation::Left => pos2(rail_rect.right(), rail_rect.top()),
        DockSlotLocation::Right => pos2((rail_rect.left() - w).max(0.0), rail_rect.top()),
        DockSlotLocation::Bottom => return,
    };

    let (title, _) = panel_title_and_drag(app, &panel_id);
    let mut close_flyout = false;
    let mut expand_col = false;
    let mut float_now = false;

    let resp = egui::Area::new(Id::new(("dock_flyout_area", location)))
        .order(Order::Foreground)
        .fade_in(false)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(t.panel)
                .stroke(t.outline())
                .corner_radius(CornerRadius::ZERO)
                .shadow(theme::shadow(&t))
                .show(ui, |ui| {
                    ui.set_width(w);
                    ui.set_height(h);

                    // Flyout header
                    ui.allocate_ui_with_layout(
                        vec2(w, theme::TAB_H),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.add_space(10.0);
                            paint_icon(
                                ui.painter(),
                                pos2(ui.cursor().min.x + 6.0, ui.max_rect().center().y),
                                panel_icon_for_id(&panel_id),
                                13.0,
                                t.accent_ink,
                            );
                            ui.add_space(18.0);
                            ui.label(
                                RichText::new(title.to_uppercase())
                                    .font(FontId::new(theme::HUD_SIZE, theme::mono_bold_for(ctx)))
                                    .color(t.ink_strong),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_space(6.0);
                                    if ui
                                        .add(
                                            egui::Button::new(Icon::Close.rich(ctx, 12.0, t.muted))
                                                .frame(false),
                                        )
                                        .on_hover_text("Close flyout")
                                        .clicked()
                                    {
                                        close_flyout = true;
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                Icon::Expand.rich(ctx, 12.0, t.muted),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text("Expand column")
                                        .clicked()
                                    {
                                        expand_col = true;
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                Icon::Window.rich(ctx, 12.0, t.muted),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text("Float panel")
                                        .clicked()
                                    {
                                        float_now = true;
                                    }
                                },
                            );
                        },
                    );
                    let div_y = ui.min_rect().bottom() - 0.5;
                    ui.painter()
                        .hline(ui.max_rect().x_range(), div_y, t.hairline());

                    render_panel_body(app, ui, &panel_id);
                });
        });

    let flyout_rect = resp.response.rect;
    // Outer edge resize handle (`FlyoutResize` in craft-libs)
    let resize_x = if location == DockSlotLocation::Left {
        flyout_rect.right() - 4.0
    } else {
        flyout_rect.left()
    };
    let resize_rect = Rect::from_min_size(pos2(resize_x, flyout_rect.top()), vec2(6.0, h));
    let resize_resp = ctx.read_response(Id::new(("dock_flyout_resize", location)));
    let _ = resize_resp;
    egui::Area::new(Id::new(("dock_flyout_resize_area", location)))
        .order(Order::Foreground)
        .fade_in(false)
        .fixed_pos(resize_rect.min)
        .show(ctx, |ui| {
            let (_, r) = ui.allocate_exact_size(resize_rect.size(), Sense::drag());
            if r.hovered() || r.dragged() {
                ctx.set_cursor_icon(CursorIcon::ResizeHorizontal);
            }
            if r.dragged_by(egui::PointerButton::Primary) {
                let dx = r.drag_delta().x;
                let signed_dx = if location == DockSlotLocation::Left {
                    dx
                } else {
                    -dx
                };
                match location {
                    DockSlotLocation::Left => {
                        app.dock_layout.left.flyout_width =
                            (app.dock_layout.left.flyout_width + signed_dx).clamp(220.0, 460.0);
                    }
                    DockSlotLocation::Right => {
                        app.dock_layout.right.flyout_width =
                            (app.dock_layout.right.flyout_width + signed_dx).clamp(220.0, 460.0);
                    }
                    DockSlotLocation::Bottom => {}
                }
            }
        });

    // Click outside both rail and flyout closes flyout
    if ctx.input(|i| i.pointer.any_pressed()) {
        if let Some(pos) = ctx.pointer_interact_pos() {
            if !flyout_rect.contains(pos)
                && !rail_rect.contains(pos)
                && !egui::Popup::is_any_open(ctx)
            {
                close_flyout = true;
            }
        }
    }

    if expand_col {
        match location {
            DockSlotLocation::Left => app.dock_layout.left.toggle_iconic(),
            DockSlotLocation::Right => app.dock_layout.right.toggle_iconic(),
            DockSlotLocation::Bottom => {}
        }
    } else if float_now {
        app.dock_layout
            .float_panel(&panel_id, [pos.x.max(24.0), pos.y.max(48.0)]);
    } else if close_flyout || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        match location {
            DockSlotLocation::Left => app.dock_layout.left.flyout_panel = None,
            DockSlotLocation::Right => app.dock_layout.right.flyout_panel = None,
            DockSlotLocation::Bottom => {}
        }
    }
}

/// Renders detached `craft-libs`-style floating panel groups (`FloatingGroup`).
pub fn render_floating_panels(app: &mut ShellApp, ctx: &egui::Context) {
    let float_count = app.dock_layout.floating.len();
    if float_count == 0 {
        return;
    }

    let t = Tokens::get(ctx);
    let screen = ctx.content_rect();
    let mut dock_back: Option<(PanelId, DockSlotLocation)> = None;
    let mut close_pid: Option<PanelId> = None;

    for idx in 0..float_count {
        let Some(mut fg) = app.dock_layout.floating.get(idx).cloned() else {
            continue;
        };
        let active_id = fg
            .active
            .clone()
            .or_else(|| fg.panels.first().cloned())
            .unwrap_or_else(|| PanelId::new("project"));
        let w = fg.size[0].clamp(220.0, (screen.width() - 32.0).max(220.0));
        let h = fg.size[1].clamp(180.0, (screen.height() - 48.0).max(180.0));
        let x = fg.pos[0].clamp(screen.left(), (screen.right() - w).max(screen.left()));
        let y = fg.pos[1].clamp(screen.top(), (screen.bottom() - h).max(screen.top()));

        egui::Area::new(Id::new(("floating_panel_group", fg.id)))
            .order(Order::Foreground)
            .fade_in(false)
            .fixed_pos(pos2(x, y))
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(t.panel)
                    .stroke(t.outline())
                    .corner_radius(CornerRadius::ZERO)
                    .shadow(theme::shadow(&t))
                    .show(ui, |ui| {
                        ui.set_width(w);
                        ui.set_height(h);

                        // Draggable title/tab strip
                        let (hdr_rect, hdr_resp) =
                            ui.allocate_exact_size(vec2(w, theme::TAB_H), Sense::drag());
                        ui.painter().rect_filled(hdr_rect, CornerRadius::ZERO, t.bg);
                        ui.painter().hline(
                            hdr_rect.x_range(),
                            hdr_rect.bottom() - 0.5,
                            t.hairline(),
                        );
                        if hdr_resp.hovered() || hdr_resp.dragged() {
                            ctx.set_cursor_icon(if hdr_resp.dragged() {
                                CursorIcon::Grabbing
                            } else {
                                CursorIcon::Grab
                            });
                        }
                        if hdr_resp.dragged_by(egui::PointerButton::Primary) {
                            let d = hdr_resp.drag_delta();
                            fg.pos[0] += d.x;
                            fg.pos[1] += d.y;
                        }

                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(hdr_rect));
                        child.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.add_space(8.0);
                            paint_icon(
                                ui.painter(),
                                pos2(ui.cursor().min.x + 6.0, hdr_rect.center().y),
                                panel_icon_for_id(&active_id),
                                12.0,
                                t.accent_ink,
                            );
                            ui.add_space(16.0);
                            let (title, _) = panel_title_and_drag(app, &active_id);
                            ui.label(
                                RichText::new(title.to_uppercase())
                                    .font(FontId::new(theme::HUD_SIZE, theme::mono_bold_for(ctx)))
                                    .color(t.ink_strong),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.add_space(6.0);
                                    if ui
                                        .add(
                                            egui::Button::new(Icon::Close.rich(ctx, 12.0, t.muted))
                                                .frame(false),
                                        )
                                        .on_hover_text("Close panel")
                                        .clicked()
                                    {
                                        close_pid = Some(active_id.clone());
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                Icon::Collapse.rich(ctx, 12.0, t.muted),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text("Dock back")
                                        .clicked()
                                    {
                                        dock_back = Some((active_id.clone(), fg.return_slot));
                                    }
                                },
                            );
                        });

                        // Body
                        let body_h = (h - theme::TAB_H - 12.0).max(60.0);
                        ui.allocate_ui_with_layout(
                            vec2(w, body_h),
                            egui::Layout::top_down(egui::Align::LEFT),
                            |ui| {
                                ui.set_max_height(body_h);
                                render_panel_body(app, ui, &active_id);
                            },
                        );

                        // Bottom-right resize grip
                        let grip_rect = Rect::from_min_size(
                            pos2(ui.max_rect().right() - 12.0, ui.max_rect().bottom() - 12.0),
                            vec2(12.0, 12.0),
                        );
                        let grip_resp = ui.interact(
                            grip_rect,
                            Id::new(("floating_panel_resize", fg.id)),
                            Sense::drag(),
                        );
                        if grip_resp.hovered() || grip_resp.dragged() {
                            ctx.set_cursor_icon(CursorIcon::ResizeNwSe);
                        }
                        if grip_resp.dragged_by(egui::PointerButton::Primary) {
                            let d = grip_resp.drag_delta();
                            fg.size[0] = (fg.size[0] + d.x).max(220.0);
                            fg.size[1] = (fg.size[1] + d.y).max(180.0);
                        }
                        ui.painter().line_segment(
                            [
                                pos2(grip_rect.left() + 3.0, grip_rect.bottom() - 2.0),
                                pos2(grip_rect.right() - 2.0, grip_rect.top() + 3.0),
                            ],
                            t.hairline(),
                        );
                    });
            });

        if let Some(slot_fg) = app.dock_layout.floating.get_mut(idx) {
            slot_fg.pos = fg.pos;
            slot_fg.size = fg.size;
        }
    }

    if let Some((pid, loc)) = dock_back {
        app.dock_layout.move_panel(&pid, loc);
    }
    if let Some(pid) = close_pid {
        app.dock_layout.close_panel(&pid);
    }
}

/// Handles the drag preview, the drop indicator and the final drop.
pub fn handle_drag_and_drop(app: &mut ShellApp, ui: &mut Ui, geometry: &DockGeometry) {
    let Some(panel_id) = app.dock_layout.dragging_panel.clone() else {
        return;
    };

    let ctx = ui.ctx();
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.dock_layout.cancel_drag();
        return;
    }

    let Some(pointer) = ctx.pointer_interact_pos() else {
        if ctx.input(|i| i.pointer.any_released()) {
            app.dock_layout.cancel_drag();
        }
        return;
    };

    let target = drop_target(geometry, pointer);
    paint_drag_ghost(ui, &panel_id, pointer, app);

    if let Some((location, index)) = target {
        if let Some(slot) = geometry.slot(location) {
            paint_drop_indicator(ui, slot, index);
        }
        ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    } else {
        ctx.set_cursor_icon(egui::CursorIcon::NoDrop);
    }

    if ctx.input(|i| i.pointer.any_released()) {
        if let Some((location, index)) = target {
            app.dock_layout.drop_dragged_at(location, index);
            app.status_message = format!("Moved panel to {location:?} dock");
        } else {
            app.dock_layout.cancel_drag();
        }
    }
}

fn drop_target(geometry: &DockGeometry, pointer: Pos2) -> Option<(DockSlotLocation, usize)> {
    geometry.iter().find_map(|(location, slot)| {
        slot.slot_rect
            .contains(pointer)
            .then(|| (location, insertion_index(slot, pointer)))
    })
}

fn insertion_index(slot: &DockSlotGeometry, pointer: Pos2) -> usize {
    if !slot.tab_strip_rect.y_range().contains(pointer.y) {
        return slot.tab_rects.len();
    }

    for (index, (_, rect)) in slot.tab_rects.iter().enumerate() {
        if pointer.x < rect.center().x {
            return index;
        }
    }

    slot.tab_rects.len()
}

fn paint_drag_ghost(ui: &Ui, panel_id: &PanelId, pointer: Pos2, app: &ShellApp) {
    let t = Tokens::get(ui.ctx());
    let title = app
        .registry
        .find_panel(panel_id)
        .map(|panel| panel.title())
        .unwrap_or_else(|| panel_id.as_str());

    egui::Area::new(Id::new("dock_drag_ghost"))
        .order(Order::Tooltip)
        .fixed_pos(pointer + egui::vec2(14.0, 14.0))
        .interactable(false)
        .constrain_to(ui.ctx().content_rect())
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(t.panel)
                .stroke(Stroke::new(1.0, t.accent))
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_max_width(220.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(title.to_uppercase())
                                .font(egui::FontId::new(
                                    theme::HUD_SIZE,
                                    theme::mono_for(ui.ctx()),
                                ))
                                .color(t.ink_strong),
                        )
                        .truncate(),
                    );
                });
        });
}

fn paint_drop_indicator(ui: &Ui, slot: &DockSlotGeometry, index: usize) {
    let t = Tokens::get(ui.ctx());
    let painter = ui.ctx().layer_painter(LayerId::new(
        Order::Foreground,
        Id::new("dock_drop_indicator"),
    ));

    painter.rect(
        slot.slot_rect.shrink(1.0),
        CornerRadius::ZERO,
        theme::tint(t.accent, 0.08),
        Stroke::new(1.0, t.accent),
        StrokeKind::Inside,
    );

    let x = if slot.tab_rects.is_empty() {
        slot.tab_strip_rect.left() + 8.0
    } else if index >= slot.tab_rects.len() {
        slot.tab_rects
            .last()
            .map(|(_, rect)| rect.right() + 2.0)
            .unwrap_or(slot.tab_strip_rect.right() - 8.0)
    } else {
        slot.tab_rects[index].1.left()
    };
    let y0 = slot.tab_strip_rect.top() + 3.0;
    let y1 = slot.tab_strip_rect.bottom() - 3.0;
    let stroke = Stroke::new(2.0, t.accent);
    painter.line_segment([Pos2::new(x, y0), Pos2::new(x, y1)], stroke);
    // Small end caps make the insertion point readable even when it lands on
    // a tab boundary or the right edge of the strip.
    painter.line_segment([Pos2::new(x - 3.0, y0), Pos2::new(x + 3.0, y0)], stroke);
    painter.line_segment([Pos2::new(x - 3.0, y1), Pos2::new(x + 3.0, y1)], stroke);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{pos2, vec2};

    fn slot() -> DockSlotGeometry {
        DockSlotGeometry {
            slot_rect: Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 200.0)),
            tab_strip_rect: Rect::from_min_size(pos2(0.0, 0.0), vec2(300.0, 28.0)),
            tab_rects: vec![
                (
                    PanelId::new("a"),
                    Rect::from_min_size(pos2(8.0, 0.0), vec2(90.0, 28.0)),
                ),
                (
                    PanelId::new("b"),
                    Rect::from_min_size(pos2(98.0, 0.0), vec2(90.0, 28.0)),
                ),
                (
                    PanelId::new("c"),
                    Rect::from_min_size(pos2(188.0, 0.0), vec2(90.0, 28.0)),
                ),
            ],
        }
    }

    #[test]
    fn insertion_index_uses_tab_centres_and_appends_outside_the_strip() {
        let slot = slot();
        assert_eq!(insertion_index(&slot, pos2(50.0, 10.0)), 0);
        assert_eq!(insertion_index(&slot, pos2(100.0, 10.0)), 1);
        assert_eq!(insertion_index(&slot, pos2(150.0, 10.0)), 2);
        assert_eq!(insertion_index(&slot, pos2(250.0, 10.0)), 3);
        assert_eq!(insertion_index(&slot, pos2(290.0, 10.0)), 3);
        assert_eq!(insertion_index(&slot, pos2(150.0, 100.0)), 3);
    }

    #[test]
    fn tileset_tab_title_follows_the_active_layer_kind() {
        use mv_core::layer::LayerKind;
        assert_eq!(tileset_panel_title(Some(LayerKind::Tiles)), "Tileset");
        assert_eq!(tileset_panel_title(Some(LayerKind::IntGrid)), "IntGrid");
        assert_eq!(tileset_panel_title(Some(LayerKind::Entities)), "Entities");
        assert_eq!(tileset_panel_title(Some(LayerKind::Auto)), "Auto Layer");
        assert_eq!(tileset_panel_title(None), "Tileset");
    }

    #[test]
    fn drop_target_finds_the_hovered_slot_and_rejects_the_central_area() {
        let geometry = DockGeometry {
            left: Some(slot()),
            right: None,
            bottom: None,
        };

        assert_eq!(
            drop_target(&geometry, pos2(150.0, 100.0)),
            Some((DockSlotLocation::Left, 3))
        );
        assert_eq!(drop_target(&geometry, pos2(500.0, 100.0)), None);
    }
}
