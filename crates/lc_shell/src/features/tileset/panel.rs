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
    vec2, Color32, ComboBox, CornerRadius, Frame, Margin, Pos2, Rect, RichText, ScrollArea, Sense,
    TextureHandle, Ui,
};
use lc_canvas::icons::Icon;
use lc_canvas::theme::Tokens;
use lc_canvas::widgets::hud;
use lc_canvas::widgets::{icon_button, tile_icon_card};
use lc_core::command::DocKind;
use lc_core::defs::{IntGridValueDef, IntGridValueGroupDef, LayerDef, TilesetDef};
use lc_core::entity::TilesetRect;
use lc_core::id::{LayerDefId, TilesetDefId};
use lc_core::layer::LayerKind;
use lc_feature_entities::EntitiesPanel;
use lc_ui_api::context::EditorCtx;
use lc_ui_api::events::EditorEvent;
use lc_ui_api::session::TileSelection;
use lc_ui_api::view::{PanelId, PanelView};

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
        let t = Tokens::get(ui.ctx());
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
                .is_some_and(|id| cx.project().defs.tilesets.iter().any(|ts| ts.id == id))
        {
            self.atlas_tileset = active_layer_def
                .as_ref()
                .and_then(LayerDef::primary_tileset_id)
                .or_else(|| cx.project().defs.tilesets.first().map(|ts| ts.id));
            self.atlas.needs_initial_fit = true;
        }

        let open_tileset = match active_layer_def.as_ref().map(|l| l.kind) {
            Some(LayerKind::Entities) | Some(LayerKind::IntGrid) => None,
            Some(LayerKind::Tiles) | Some(LayerKind::Auto) => active_layer_def
                .as_ref()
                .and_then(LayerDef::primary_tileset_id)
                .or_else(|| cx.project().defs.tilesets.first().map(|ts| ts.id)),
            None => cx.project().defs.tilesets.first().map(|ts| ts.id),
        };

        self.render_header(ui, &t, &active_layer_def, open_tileset, cx);

        match active_layer_def.as_ref().map(|l| l.kind) {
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
            Some(LayerKind::Tiles) | None => {
                self.render_atlas_mode(ui, cx, active_layer_def.as_ref());
            }
        }
    }
}

impl CombinedTilesetPanel {
    fn render_header(
        &self,
        ui: &mut Ui,
        t: &Tokens,
        active_layer_def: &Option<LayerDef>,
        open_tileset: Option<TilesetDefId>,
        cx: &mut EditorCtx,
    ) {
        Frame::new()
            .fill(t.sunken)
            .inner_margin(Margin::symmetric(8, 4))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(layer_def) = active_layer_def {
                        let (icon_glyph, kind_name) = match layer_def.kind {
                            LayerKind::Tiles => (Icon::Tiles.glyph(), "Tiles"),
                            LayerKind::Entities => (Icon::Entity.glyph(), "Entities"),
                            LayerKind::IntGrid => (Icon::IntGrid.glyph(), "IntGrid"),
                            LayerKind::Auto => (Icon::AutoLayer.glyph(), "AutoLayer"),
                        };
                        ui.label(RichText::new(icon_glyph).color(t.accent_ink));
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("{kind_name}: {}", layer_def.name))
                                    .strong()
                                    .color(t.ink_strong),
                            )
                            .truncate(),
                        );
                    } else {
                        ui.label(RichText::new(Icon::Tileset.glyph()).color(t.accent_ink));
                        ui.label(RichText::new("TILESET").strong().color(t.ink_strong));
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(tileset_id) = open_tileset {
                            let button =
                                egui::Button::new(Icon::Tileset.rich(ui.ctx(), 13.0, t.muted))
                                    .frame(false);
                            if ui
                                .add(button)
                                .on_hover_text("Edit this tileset in the Tilesets workspace")
                                .clicked()
                            {
                                cx.emit(EditorEvent::OpenDocument(DocKind::TilesetDef(tileset_id)));
                            }
                        }
                    });
                });
            });
    }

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

        ui.add_space(4.0);
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for group in &layer_def.int_grid_value_groups {
                    let values = intgrid_values_in_group(layer_def, group.uid);
                    if values.is_empty() {
                        continue;
                    }
                    render_intgrid_group_header(ui, &t, group, values.len());
                    render_intgrid_cards(ui, cx, &values);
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
                    .collect();
                if !ungrouped.is_empty() {
                    if !layer_def.int_grid_value_groups.is_empty() {
                        render_ungrouped_header(ui, &t, ungrouped.len());
                    }
                    render_intgrid_cards(ui, cx, &ungrouped);
                }
            });
    }

    fn render_auto_mode(&mut self, ui: &mut Ui, cx: &mut EditorCtx, layer_def: &LayerDef) {
        let t = Tokens::get(ui.ctx());

        Frame::new()
            .fill(t.panel)
            .inner_margin(Margin::symmetric(8, 6))
            .show(ui, |ui| {
                hud(ui, "AUTO-LAYER CONFIGURATION", t.accent_ink);
                ui.add(
                    egui::Label::new(RichText::new(format!("Layer: {}", layer_def.name)).strong())
                        .truncate(),
                );
                if let Some(ts_id) = layer_def.primary_tileset_id() {
                    if let Some(ts) = cx.project().defs.tileset(ts_id) {
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("Tileset: {}", ts.name)).color(t.muted),
                            )
                            .truncate(),
                        );
                    }
                } else {
                    ui.label(RichText::new("No tileset assigned to this auto-layer").color(t.warn));
                }
            });

        ui.add_space(4.0);
        // Also render the tile atlas for reference and manual overrides.
        self.render_atlas_mode(ui, cx, Some(layer_def));
    }

    /// Renders the layer-aware tile atlas with the shared pan/zoom/multi-select canvas.
    fn render_atlas_mode(&mut self, ui: &mut Ui, cx: &mut EditorCtx, layer_def: Option<&LayerDef>) {
        let t = Tokens::get(ui.ctx());
        let tilesets: Vec<(TilesetDefId, String)> = cx
            .project()
            .defs
            .tilesets
            .iter()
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

        self.render_atlas_toolbar(ui, cx, &t, &tilesets);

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
                self.last_selection = Some(selection.clone());
                cx.emit(EditorEvent::SetTileSelection(Some(selection)));
            }
        }
    }

    /// Renders the tileset combo plus atlas fit, grid and clear controls.
    fn render_atlas_toolbar(
        &mut self,
        ui: &mut Ui,
        cx: &mut EditorCtx,
        t: &Tokens,
        tilesets: &[(TilesetDefId, String)],
    ) {
        Frame::new()
            .fill(t.sunken)
            .inner_margin(Margin::symmetric(6, 3))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let controls_w = 3.0 * 28.0 + 2.0 * 4.0;
                    let combo_w = (ui.available_width() - controls_w - 6.0).clamp(64.0, 200.0);
                    let selected_name = self
                        .atlas_tileset
                        .and_then(|id| {
                            tilesets
                                .iter()
                                .find(|(tid, _)| *tid == id)
                                .map(|(_, name)| name.as_str())
                        })
                        .unwrap_or("Select tileset");

                    let mut picked = None;
                    ComboBox::from_id_salt("combined_atlas_tileset")
                        .width(combo_w)
                        .truncate()
                        .selected_text(selected_name)
                        .show_ui(ui, |ui| {
                            for (id, name) in tilesets {
                                let selected = self.atlas_tileset == Some(*id);
                                if ui.selectable_label(selected, name).clicked() {
                                    picked = Some(*id);
                                }
                            }
                        });
                    if let Some(id) = picked {
                        if self.atlas_tileset != Some(id) {
                            self.atlas_tileset = Some(id);
                            self.atlas.needs_initial_fit = true;
                            self.atlas.selected_tile_rect = None;
                            self.last_selection = None;
                        }
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if icon_button(ui, Icon::Clear, "Clear tile selection").clicked() {
                            self.atlas.selected_tile_rect = None;
                            self.last_selection = None;
                            cx.emit(EditorEvent::SetTileSelection(None));
                        }
                        let grid_tip = if self.atlas.show_grid {
                            "Hide tile grid"
                        } else {
                            "Show tile grid"
                        };
                        if icon_button(ui, Icon::Grid, grid_tip).clicked() {
                            self.atlas.show_grid = !self.atlas.show_grid;
                        }
                        if icon_button(ui, Icon::Fit, "Fit atlas in view").clicked() {
                            self.atlas.needs_initial_fit = true;
                        }
                    });
                });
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

fn render_intgrid_group_header(
    ui: &mut Ui,
    t: &Tokens,
    group: &IntGridValueGroupDef,
    count: usize,
) {
    let swatch = group
        .color
        .map(|c| Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]))
        .unwrap_or(t.muted);
    Frame::new()
        .fill(t.sunken)
        .inner_margin(Margin::symmetric(6, 3))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                ui.painter().rect_filled(dot, CornerRadius::ZERO, swatch);
                ui.add(
                    egui::Label::new(
                        RichText::new(group.name.to_uppercase())
                            .size(10.0)
                            .strong()
                            .color(t.accent_ink),
                    )
                    .truncate(),
                );
                ui.label(RichText::new(format!("({count})")).size(9.5).color(t.faint));
            });
        });
    ui.add_space(2.0);
}

fn render_ungrouped_header(ui: &mut Ui, t: &Tokens, count: usize) {
    Frame::new()
        .fill(t.sunken)
        .inner_margin(Margin::symmetric(6, 3))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("UNGROUPED")
                        .size(10.0)
                        .strong()
                        .color(t.faint),
                );
                ui.label(RichText::new(format!("({count})")).size(9.5).color(t.faint));
            });
        });
    ui.add_space(2.0);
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
            let tool_name = format!("IntGrid:{}", value.value);
            let is_active = cx.active_tool_name() == tool_name;
            let icon = value
                .tile
                .and_then(|rect| tileset_icon_texture(ui, cx, rect));
            let label = format!(
                "#{} {}\nClick to paint this IntGrid value",
                value.value, value.name
            );

            let response = tile_icon_card(ui, CARD_SIZE, &label, icon, color, is_active);
            paint_intgrid_value_badge(ui, response.rect, value.value);

            if response.clicked() {
                cx.emit(EditorEvent::SetActiveTool(tool_name));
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
