//! Combined Tileset panel that dynamically adapts to the selected layer type.
//!
//! Replaces separate Tiles, Entities, and Tileset tabs/panels with a unified docked panel.
//! The active layer in the left Layers panel drives the mode:
//! - Tiles / Auto layers: tileset atlas picker with a tileset combobox.
//! - IntGrid layers: LDtk-style value groups plus their paint values.
//! - Entities layers: entity definitions grouped by LDtk tags.
//!
//! Paint tools live in the editor's central top toolbar, not here.

use egui::{
    vec2, Color32, CornerRadius, Frame, Id, Margin, Pos2, Rect, RichText, ScrollArea, TextEdit,
    TextureHandle, Ui,
};
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::{collapsible_group, tile_icon_card};
use mv_core::defs::{IntGridValueDef, LayerDef, TilesetDef};
use mv_core::entity::TilesetRect;
use mv_core::id::{LayerDefId, TilesetDefId};
use mv_core::layer::LayerKind;
use mv_feature_entities::EntitiesPanel;
use mv_ui_api::context::EditorCtx;
use mv_ui_api::events::EditorEvent;
use mv_ui_api::session::TileSelection;
use mv_ui_api::view::{PanelId, PanelView};

use crate::shared::ui::atlas_canvas::{
    load_page_background, render_atlas_canvas, AtlasCanvasState, AtlasEvent,
};
use crate::shared::ui::tile_bounds::{TileGrid, TileRect};

/// Side of a 1:1 IntGrid / entity icon card in the layer-aware palette.
const CARD_SIZE: f32 = 40.0;

/// Combined Tileset panel adapting to active layer kind.
pub struct CombinedTilesetPanel {
    entities_panel: EntitiesPanel,
    last_active_layer: Option<LayerDefId>,
    /// Tileset shown in the atlas; follows the active layer until the user picks another one.
    atlas_tileset: Option<TilesetDefId>,
    /// Shared atlas viewport state (pan, zoom, multi-select).
    atlas: AtlasCanvasState,
    /// Cached repeating page background texture.
    page_bg: Option<TextureHandle>,
    /// Tileset whose fit/selection state was last initialised.
    last_atlas_tileset: Option<TilesetDefId>,
    /// Session tile selection mirrored into the atlas so external clears are honoured.
    last_selection: Option<TileSelection>,
    /// Free-text filter for IntGrid values (name, number, or group name).
    intgrid_filter: String,
}

impl Default for CombinedTilesetPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl CombinedTilesetPanel {
    /// Panel ID constant for the combined tileset panel.
    pub const PANEL_ID: &'static str = "tileset";

    /// Creates a new `CombinedTilesetPanel`.
    pub fn new() -> Self {
        Self {
            entities_panel: EntitiesPanel::new(),
            last_active_layer: None,
            atlas_tileset: None,
            atlas: AtlasCanvasState::new(),
            page_bg: None,
            last_atlas_tileset: None,
            last_selection: None,
            intgrid_filter: String::new(),
        }
    }
}

impl PanelView for CombinedTilesetPanel {
    fn id(&self) -> PanelId {
        PanelId::new(Self::PANEL_ID)
    }

    fn title(&self) -> &str {
        "Tileset"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut EditorCtx) {
        if cx.active_world_mode().is_some() {
            let t = Tokens::get(ui.ctx());
            ui.vertical_centered(|ui| {
                ui.add_space(24.0);
                ui.label(RichText::new("World mode active").size(11.5).color(t.muted));
                ui.label(
                    RichText::new("Edit World & Level properties in Inspector.")
                        .size(10.5)
                        .color(t.faint),
                );
            });
            return;
        }
        let active_layer_id = cx.active_layer();
        let active_layer_def = cx
            .active_level()
            .and_then(|lid| cx.project().level(lid))
            .and_then(|_lvl| {
                active_layer_id.and_then(|lay_id| cx.project().defs.layer(lay_id).cloned())
            });

        // Follow the selected layer's primary tileset whenever the selection
        // moves to another layer. The user can still pick a different tileset
        // from the atlas toolbar afterwards without the panel fighting that choice.
        let mark_atlas_dirty = if self.last_active_layer != active_layer_id {
            self.last_active_layer = active_layer_id;
            let layer_tileset = active_layer_def
                .as_ref()
                .and_then(LayerDef::primary_tileset_id);
            if layer_tileset != self.atlas_tileset {
                self.atlas_tileset = layer_tileset;
                true
            } else {
                false
            }
        } else {
            false
        };
        if mark_atlas_dirty
            || !self
                .atlas_tileset
                .is_some_and(|id| cx.project().defs.atlas_tilesets().any(|ts| ts.id == id))
        {
            self.atlas_tileset = active_layer_def
                .as_ref()
                .and_then(LayerDef::primary_tileset_id)
                .or_else(|| cx.project().defs.atlas_tilesets().next().map(|ts| ts.id));
            self.atlas.needs_initial_fit = true;
        }

        let open_tileset = match active_layer_def.as_ref().map(|l| l.kind) {
            Some(LayerKind::Entities) | Some(LayerKind::IntGrid) => None,
            Some(LayerKind::Tiles) | Some(LayerKind::Auto) => active_layer_def
                .as_ref()
                .and_then(LayerDef::primary_tileset_id)
                .or_else(|| cx.project().defs.atlas_tilesets().next().map(|ts| ts.id)),
            None => cx.project().defs.atlas_tilesets().next().map(|ts| ts.id),
        };

        match active_layer_def.as_ref().map(|l| l.kind) {
            None => {
                let t = Tokens::get(ui.ctx());
                ui.vertical_centered(|ui| {
                    ui.add_space(24.0);
                    if cx.project().defs.layers.is_empty() {
                        ui.label(RichText::new("No layers in project.").color(t.muted));
                        ui.label(
                            RichText::new("Create a layer in the Layers workspace first.")
                                .color(t.faint),
                        );
                    } else {
                        ui.label(RichText::new("No layer selected.").color(t.muted));
                        ui.label(
                            RichText::new("Select a layer in the Layers panel first.")
                                .color(t.faint),
                        );
                    }
                });
            }
            Some(LayerKind::Entities) => {
                let (required, excluded) = active_layer_def
                    .as_ref()
                    .map(|def| (def.required_tags.as_slice(), def.excluded_tags.as_slice()))
                    .unwrap_or((&[], &[]));
                self.entities_panel.ui_for_layer(ui, cx, required, excluded);
            }
            Some(LayerKind::IntGrid) => {
                self.render_intgrid_mode(ui, cx, active_layer_def.as_ref().unwrap());
            }
            Some(LayerKind::Auto) => {
                self.render_auto_mode(ui, cx, active_layer_def.as_ref().unwrap());
            }
            Some(LayerKind::Tiles) => {
                self.render_atlas_mode(ui, cx, active_layer_def.as_ref(), open_tileset);
            }
        }
    }
}

impl CombinedTilesetPanel {
    fn render_intgrid_mode(&mut self, ui: &mut Ui, cx: &mut EditorCtx, layer_def: &LayerDef) {
        let t = Tokens::get(ui.ctx());

        if layer_def.int_grid_values.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(20.0);
                ui.label(
                    RichText::new("No IntGrid values configured for this layer.").color(t.muted),
                );
                ui.label(
                    RichText::new("Define IntGrid values in the Layers workspace.").color(t.faint),
                );
            });
            return;
        }

        let field_w = ui.available_width().max(64.0);
        ui.add(
            TextEdit::singleline(&mut self.intgrid_filter)
                .hint_text("Filter values or #group...")
                .desired_width(field_w),
        );
        ui.add_space(4.0);

        let query = self.intgrid_filter.trim().to_lowercase();
        let ungrouped_label = "UNGROUPED";

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut any_visible = false;

                for group in &layer_def.int_grid_value_groups {
                    let values: Vec<&IntGridValueDef> =
                        intgrid_values_in_group(layer_def, group.uid)
                            .into_iter()
                            .filter(|value| intgrid_value_matches(value, Some(&group.name), &query))
                            .collect();
                    if values.is_empty() {
                        continue;
                    }
                    any_visible = true;
                    let accent = group
                        .color
                        .map(|c| Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]));
                    collapsible_group(
                        ui,
                        &t,
                        Id::new(("intgrid_group", layer_def.id, group.uid)),
                        &group.name.to_uppercase(),
                        values.len(),
                        accent,
                        |ui| render_intgrid_cards(ui, cx, &values),
                    );
                    ui.add_space(4.0);
                }

                let ungrouped: Vec<&IntGridValueDef> = layer_def
                    .int_grid_values
                    .iter()
                    .filter(|value| {
                        value.group_uid.is_none_or(|uid| {
                            !layer_def
                                .int_grid_value_groups
                                .iter()
                                .any(|group| group.uid == uid)
                        })
                    })
                    .filter(|value| intgrid_value_matches(value, None, &query))
                    .collect();
                if !ungrouped.is_empty() {
                    any_visible = true;
                    if !layer_def.int_grid_value_groups.is_empty() {
                        collapsible_group(
                            ui,
                            &t,
                            Id::new(("intgrid_ungrouped", layer_def.id)),
                            ungrouped_label,
                            ungrouped.len(),
                            None,
                            |ui| render_intgrid_cards(ui, cx, &ungrouped),
                        );
                    } else {
                        render_intgrid_cards(ui, cx, &ungrouped);
                    }
                }

                if !any_visible {
                    ui.add_space(8.0);
                    ui.label(RichText::new("No IntGrid values match this filter.").color(t.muted));
                }
            });
    }

    fn render_auto_mode(&mut self, ui: &mut Ui, cx: &mut EditorCtx, layer_def: &LayerDef) {
        let t = Tokens::get(ui.ctx());

        if layer_def.primary_tileset_id().is_none() {
            ui.add_space(4.0);
            ui.label(RichText::new("No tileset assigned to this auto-layer").color(t.warn));
        }

        // Rule groups summary
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let active_groups = layer_def
                .auto_rule_groups
                .iter()
                .filter(|g| g.active)
                .count();
            let total_rules: usize = layer_def
                .auto_rule_groups
                .iter()
                .filter(|g| g.active)
                .map(|g| g.rules.iter().filter(|r| r.active).count())
                .sum();
            ui.label(
                RichText::new(format!(
                    "Rules: {active_groups}/{} groups, {total_rules} active",
                    layer_def.auto_rule_groups.len()
                ))
                .small()
                .color(t.muted),
            );
        });

        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);

        if let Some(source_id) = layer_def.auto_source_layer_def_id {
            if let Some(source_def) = cx.project().defs.layer(source_id).cloned() {
                ui.label(
                    RichText::new(format!("Source IntGrid: {}", source_def.name))
                        .small()
                        .color(t.accent),
                );
                ui.add_space(4.0);
                self.render_intgrid_mode(ui, cx, &source_def);
                return;
            }
        }

        ui.label(
            RichText::new("No source IntGrid layer linked. Link one in the Layers workspace.")
                .color(t.muted),
        );
    }

    /// Renders the layer-aware tile atlas with the shared pan/zoom/multi-select canvas.
    fn render_atlas_mode(
        &mut self,
        ui: &mut Ui,
        cx: &mut EditorCtx,
        layer_def: Option<&LayerDef>,
        open_tileset: Option<TilesetDefId>,
    ) {
        let t = Tokens::get(ui.ctx());
        let tilesets: Vec<(TilesetDefId, String)> = cx
            .project()
            .defs
            .atlas_tilesets()
            .map(|ts| (ts.id, ts.name.clone()))
            .collect();

        if tilesets.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(24.0);
                ui.label(RichText::new("No tilesets defined.").color(t.muted));
                ui.label(
                    RichText::new("Create a tileset definition in the Tilesets workspace.")
                        .color(t.faint),
                );
            });
            return;
        }

        if !tilesets
            .iter()
            .any(|(id, _)| Some(*id) == self.atlas_tileset)
        {
            self.atlas_tileset = layer_def
                .and_then(LayerDef::primary_tileset_id)
                .or_else(|| tilesets.first().map(|(id, _)| *id));
            self.atlas.needs_initial_fit = true;
        }

        self.render_atlas_toolbar(ui, cx, &t, &tilesets, open_tileset);

        let Some(tileset_id) = self.atlas_tileset else {
            return;
        };
        let Some(def) = cx.project().defs.tileset(tileset_id).cloned() else {
            return;
        };

        ui.add_space(4.0);

        let texture = match cx.assets().load_texture(ui.ctx(), &def.path) {
            Ok(texture) => texture,
            Err(err) => {
                ui.vertical_centered(|ui| {
                    ui.add_space(20.0);
                    ui.label(
                        RichText::new(format!("Failed to load texture: {err}"))
                            .color(ui.visuals().error_fg_color),
                    );
                    ui.label(RichText::new(format!("Asset path: \"{}\"", def.path)).color(t.muted));
                });
                return;
            }
        };

        let img_size = texture.size_vec2();
        let grid = tileset_grid(&def, img_size);

        if self.last_atlas_tileset != Some(def.id) {
            self.last_atlas_tileset = Some(def.id);
            self.atlas.needs_initial_fit = true;
            self.last_selection = None;
        }
        self.sync_atlas_selection(cx, &grid);

        self.atlas.suppress_pointer = egui::Popup::is_any_open(ui.ctx());
        let page_bg = load_page_background(ui.ctx(), &mut self.page_bg);

        let (_, events) = render_atlas_canvas(
            ui,
            &t,
            &mut self.atlas,
            &texture,
            page_bg.as_ref(),
            &grid,
            img_size,
            None,
            None,
        );

        for event in events {
            let selection_rect = match event {
                AtlasEvent::Clicked {
                    cell,
                    button: egui::PointerButton::Primary,
                    ..
                } => Some(TileRect::single(cell.0, cell.1)),
                AtlasEvent::DragRectEnd(rect) => Some(rect),
                _ => None,
            };
            if let Some(rect) = selection_rect {
                let selection = selection_from_rect(def.id, &grid, rect);
                self.atlas.selected_tile_rect = Some(rect);
                self.last_selection = Some(selection.clone());
                cx.emit(EditorEvent::SetTileSelection(Some(selection)));
            }
        }
    }

    /// Renders the full-width tileset selector above the atlas.
    fn render_atlas_toolbar(
        &mut self,
        ui: &mut Ui,
        _cx: &mut EditorCtx,
        t: &Tokens,
        tilesets: &[(TilesetDefId, String)],
        _open_tileset: Option<TilesetDefId>,
    ) {
        let items: Vec<crate::shared::ui::tileset_select::TilesetSelectItem<TilesetDefId>> =
            tilesets
                .iter()
                .map(|(id, name)| {
                    crate::shared::ui::tileset_select::TilesetSelectItem::new(*id, name.clone())
                })
                .collect();
        let mut selected = self.atlas_tileset;
        Frame::new()
            .fill(t.sunken)
            .inner_margin(Margin::symmetric(4, 3))
            .show(ui, |ui| {
                ui.set_max_width(ui.available_width());
                if crate::shared::ui::tileset_select::tileset_select_full_width(
                    ui,
                    &items,
                    &mut selected,
                    false,
                ) {
                    if let Some(id) = selected {
                        if self.atlas_tileset != Some(id) {
                            self.atlas_tileset = Some(id);
                            self.atlas.needs_initial_fit = true;
                            self.atlas.selected_tile_rect = None;
                            self.last_selection = None;
                        }
                    }
                }
            });
    }

    /// Mirrors session tile selection into the atlas when it changed externally.
    fn sync_atlas_selection(&mut self, cx: &EditorCtx, grid: &TileGrid) {
        let Some(tileset_id) = self.atlas_tileset else {
            return;
        };
        let session_selection = cx.tile_selection().cloned();
        if session_selection == self.last_selection {
            return;
        }
        self.last_selection = session_selection.clone();
        self.atlas.selected_tile_rect = session_selection
            .filter(|selection| selection.tileset_id == tileset_id)
            .and_then(|selection| rect_from_selection(&selection, grid));
    }
}

fn intgrid_values_in_group(layer_def: &LayerDef, uid: u32) -> Vec<&IntGridValueDef> {
    layer_def
        .int_grid_values
        .iter()
        .filter(|value| value.group_uid == Some(uid))
        .collect()
}

/// Matches an IntGrid value against the filter box. `#` prefixes match the number.
fn intgrid_value_matches(value: &IntGridValueDef, group_name: Option<&str>, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    let query = query.strip_prefix('#').unwrap_or(query);
    value.name.to_lowercase().contains(query)
        || value.value.to_string() == query
        || group_name.is_some_and(|name| name.to_lowercase().contains(query))
}

fn render_intgrid_cards(ui: &mut Ui, cx: &mut EditorCtx, values: &[&IntGridValueDef]) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
        for value in values {
            let color = Color32::from_rgba_unmultiplied(
                value.color[0],
                value.color[1],
                value.color[2],
                value.color[3],
            );
            let is_active = cx.active_intgrid_value() == Some(value.value);
            let icon = value
                .tile
                .and_then(|rect| tileset_icon_texture(ui, cx, rect));
            let label = format!(
                "#{} {}\nClick to select this IntGrid value",
                value.value, value.name
            );

            let response = tile_icon_card(ui, CARD_SIZE, &label, icon, color, is_active);
            paint_intgrid_value_badge(ui, response.rect, value.value);

            if response.clicked() {
                cx.emit(EditorEvent::SetActiveIntGridValue(Some(value.value)));
            }
        }
    });
}

/// Draws the numeric IntGrid value in the card corner so icon cards stay identifiable.
fn paint_intgrid_value_badge(ui: &Ui, card_rect: Rect, value: i32) {
    let galley = ui.painter().layout_no_wrap(
        value.to_string(),
        egui::FontId::new(9.0, egui::FontFamily::Monospace),
        Color32::WHITE,
    );
    let pad = vec2(4.0, 1.0);
    let badge_rect = Rect::from_min_size(card_rect.min + vec2(2.0, 2.0), galley.size() + pad * 2.0);
    ui.painter().rect_filled(
        badge_rect,
        CornerRadius::ZERO,
        Color32::from_black_alpha(170),
    );
    ui.painter()
        .galley_with_override_text_color(badge_rect.min + pad, galley, Color32::WHITE);
}

/// Builds the tile grid for a tileset definition using the loaded texture's real size.
fn tileset_grid(def: &TilesetDef, img_size: egui::Vec2) -> TileGrid {
    let tile_w = def.tile_size.x.max(1);
    let tile_h = def.tile_size.y.max(1);
    let padding = def.padding;
    let spacing = def.spacing;
    let eff_w = (img_size.x.max(0.0) as u32).saturating_sub(padding * 2);
    let eff_h = (img_size.y.max(0.0) as u32).saturating_sub(padding * 2);
    let cols = (eff_w + spacing).checked_div(tile_w + spacing).unwrap_or(0);
    let rows = (eff_h + spacing).checked_div(tile_h + spacing).unwrap_or(0);
    TileGrid::new(tile_w, tile_h, spacing, padding, cols, rows)
}

/// Resolves a tileset pixel rectangle to a texture ID and normalized UV rect.
fn tileset_icon_texture(
    ui: &Ui,
    cx: &EditorCtx,
    rect: TilesetRect,
) -> Option<(egui::TextureId, Rect)> {
    let tileset = cx.project().defs.tileset(rect.tileset_id)?;
    let texture = cx.assets().load_texture(ui.ctx(), &tileset.path).ok()?;
    let size = texture.size_vec2();
    if size.x <= 0.0 || size.y <= 0.0 || rect.w == 0 || rect.h == 0 {
        return None;
    }
    let uv = Rect::from_min_max(
        Pos2::new(rect.x as f32 / size.x, rect.y as f32 / size.y),
        Pos2::new(
            (rect.x + rect.w) as f32 / size.x,
            (rect.y + rect.h) as f32 / size.y,
        ),
    );
    Some((texture.id(), uv))
}

/// Converts a committed atlas rectangle into the session's tile selection.
fn selection_from_rect(tileset_id: TilesetDefId, grid: &TileGrid, rect: TileRect) -> TileSelection {
    let tiles: Vec<u32> = rect.cells().map(|(c, r)| grid.tile_id(c, r)).collect();
    if tiles.len() == 1 {
        TileSelection::single(tileset_id, tiles[0])
    } else {
        TileSelection::rect(tileset_id, tiles, rect.w.max(1))
    }
}

/// Rebuilds the atlas rectangle that encloses a session tile selection.
fn rect_from_selection(selection: &TileSelection, grid: &TileGrid) -> Option<TileRect> {
    let mut cells = selection.tiles.iter().map(|&tile_id| grid.col_row(tile_id));
    let first = cells.next()?;
    let (mut min, mut max) = (first, first);
    for cell in cells {
        min = (min.0.min(cell.0), min.1.min(cell.1));
        max = (max.0.max(cell.0), max.1.max(cell.1));
    }
    Some(TileRect::from_cells(min, max).clamp(grid.cols, grid.rows))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::UVec2;
    use mv_core::defs::IntGridValueGroupDef;

    fn layer_with_groups() -> LayerDef {
        LayerDef {
            id: LayerDefId(1),
            name: "Collisions".to_string(),
            kind: LayerKind::IntGrid,
            grid_size: UVec2::new(16, 16),
            int_grid_value_groups: vec![
                IntGridValueGroupDef {
                    uid: 1,
                    name: "Walls".to_string(),
                    color: Some([240, 160, 60, 255]),
                },
                IntGridValueGroupDef {
                    uid: 2,
                    name: "Hazards".to_string(),
                    color: None,
                },
            ],
            int_grid_values: vec![
                IntGridValueDef {
                    value: 1,
                    name: "Solid".to_string(),
                    group_uid: Some(1),
                    ..Default::default()
                },
                IntGridValueDef {
                    value: 2,
                    name: "Ladder".to_string(),
                    group_uid: Some(1),
                    ..Default::default()
                },
                IntGridValueDef {
                    value: 3,
                    name: "Spikes".to_string(),
                    group_uid: Some(2),
                    ..Default::default()
                },
                IntGridValueDef {
                    value: 4,
                    name: "Loose".to_string(),
                    group_uid: None,
                    ..Default::default()
                },
                IntGridValueDef {
                    value: 5,
                    name: "Orphan".to_string(),
                    group_uid: Some(99),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn intgrid_groups_collect_their_values_in_order() {
        let layer = layer_with_groups();
        let walls: Vec<i32> = intgrid_values_in_group(&layer, 1)
            .into_iter()
            .map(|v| v.value)
            .collect();
        let hazards: Vec<i32> = intgrid_values_in_group(&layer, 2)
            .into_iter()
            .map(|v| v.value)
            .collect();
        assert_eq!(walls, vec![1, 2]);
        assert_eq!(hazards, vec![3]);
        // Values pointing at a missing group stay reachable as ungrouped.
        assert_eq!(intgrid_values_in_group(&layer, 99).len(), 1);
    }

    #[test]
    fn intgrid_filter_matches_name_number_and_group() {
        let layer = layer_with_groups();
        let solid = &layer.int_grid_values[0];
        let spikes = &layer.int_grid_values[2];

        assert!(intgrid_value_matches(solid, Some("Walls"), ""));
        assert!(intgrid_value_matches(solid, Some("Walls"), "sol"));
        assert!(intgrid_value_matches(solid, Some("Walls"), "#1"));
        assert!(intgrid_value_matches(solid, Some("Walls"), "walls"));
        assert!(!intgrid_value_matches(spikes, Some("Hazards"), "solid"));
        assert!(intgrid_value_matches(spikes, Some("Hazards"), "haz"));
    }

    #[test]
    fn atlas_rect_and_session_selection_round_trip() {
        let grid = TileGrid::new(16, 16, 0, 0, 4, 4);

        let rect = TileRect::from_cells((1, 1), (2, 3));
        let selection = selection_from_rect(TilesetDefId(7), &grid, rect);
        assert_eq!(selection.tileset_id, TilesetDefId(7));
        assert_eq!(selection.width, 2);
        assert_eq!(selection.tiles, vec![5, 6, 9, 10, 13, 14]);

        let rebuilt = rect_from_selection(&selection, &grid).expect("rect");
        assert_eq!(
            (rebuilt.col, rebuilt.row, rebuilt.w, rebuilt.h),
            (1, 1, 2, 3)
        );

        let single = selection_from_rect(TilesetDefId(7), &grid, TileRect::single(3, 2));
        assert_eq!(single.tiles, vec![11]);
        assert_eq!(single.width, 1);
    }

    #[test]
    fn tileset_grid_uses_loaded_texture_size_and_spacing() {
        let def = TilesetDef {
            id: TilesetDefId(1),
            name: "Grid".to_string(),
            path: "unused.png".to_string(),
            tile_size: UVec2::new(16, 16),
            spacing: 2,
            padding: 1,
            ..Default::default()
        };
        let grid = tileset_grid(&def, egui::vec2(64.0, 48.0));
        assert_eq!((grid.cols, grid.rows), (3, 2));
        assert_eq!((grid.padding, grid.spacing), (1, 2));
    }
}
