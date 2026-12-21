//! Dockable panel listing entity definitions grouped by tags and starting placement.

use egui::{vec2, Color32, Id, Pos2, Rect, RichText, ScrollArea, TextEdit, Ui};
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::{collapsible_group, tile_icon_card};
use mv_core::command::DocKind;
use mv_core::defs::{EntityDef, TilesetDef};
use mv_core::entity::TilesetRect;
use mv_core::layer::TileRef;
use mv_ui_api::context::EditorCtx;
use mv_ui_api::events::EditorEvent;
use mv_ui_api::view::{PanelId, PanelView};
use std::collections::BTreeMap;

use crate::helpers::count_entity_def_instances;

/// Side of a 1:1 entity icon card.
const CARD_SIZE: f32 = 40.0;

/// Where an entity definition's palette icon comes from.
enum EntityIconSource {
    /// Explicit pixel rectangle (`ui_tile_rect` or canvas `tile_rect`).
    Rect(TilesetRect),
    /// Legacy single-tile reference that needs the loaded grid to resolve.
    Tile(TileRef),
}

/// Dockable panel for entity definitions, grouped by LDtk tags with quick placement.
#[derive(Default)]
pub struct EntitiesPanel {
    filter: String,
}

impl EntitiesPanel {
    /// Panel ID constant for the entity definitions panel.
    pub const PANEL_ID: &'static str = "entities";

    /// Creates a new `EntitiesPanel`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl PanelView for EntitiesPanel {
    fn id(&self) -> PanelId {
        PanelId::new(Self::PANEL_ID)
    }

    fn title(&self) -> &str {
        "Entities"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut EditorCtx) {
        self.ui_for_layer(ui, cx, &[], &[]);
    }
}

impl EntitiesPanel {
    /// Renders entity definitions grouped by tags, filtered by an Entities layer.
    ///
    /// `required_tags` keeps entities carrying at least one of the tags;
    /// `excluded_tags` removes entities carrying any of them.
    pub fn ui_for_layer(
        &mut self,
        ui: &mut Ui,
        cx: &mut EditorCtx,
        required_tags: &[String],
        excluded_tags: &[String],
    ) {
        let t = Tokens::get(ui.ctx());

        if cx.project().defs.entities.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(20.0);
                ui.label(RichText::new("No entity definitions.").color(t.muted));
                ui.label(
                    RichText::new("Open Entities Workspace (Ctrl+3) to create entities.")
                        .color(t.faint),
                );
            });
            return;
        }

        let field_w = ui.available_width().max(64.0);
        ui.add(
            TextEdit::singleline(&mut self.filter)
                .hint_text("Filter entities or #tag...")
                .desired_width(field_w),
        );
        ui.add_space(4.0);

        let q = self.filter.trim().to_lowercase();
        let defs: Vec<EntityDef> = cx
            .project()
            .defs
            .entities
            .iter()
            .filter(|e| {
                let matches_query = q.is_empty()
                    || e.name.to_lowercase().contains(&q)
                    || e.tags.iter().any(|tag| tag.to_lowercase().contains(&q));
                let passes_required = required_tags.is_empty()
                    || e.tags.iter().any(|tag| required_tags.contains(tag));
                let passes_excluded = !e.tags.iter().any(|tag| excluded_tags.contains(tag));
                matches_query && passes_required && passes_excluded
            })
            .cloned()
            .collect();

        let mut groups = group_entities_by_tags(defs);

        let active_tool = cx.active_tool_name().to_string();

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if groups.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new("No entities match this filter.").color(t.muted));
                }
                for group in &mut groups {
                    let items = std::mem::take(&mut group.items);
                    collapsible_group(
                        ui,
                        &t,
                        Id::new(("entity_tag_group", group.label.as_str())),
                        &group.label,
                        items.len(),
                        Some(t.accent),
                        |ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                                for def in &items {
                                    let place_tool = format!("Place #{}", def.id.0);
                                    let placing = cx.active_entity_def() == Some(def.id)
                                        || active_tool == place_tool;
                                    let usage = count_entity_def_instances(cx.project(), def.id);
                                    let fallback_color = Color32::from_rgba_unmultiplied(
                                        def.color[0],
                                        def.color[1],
                                        def.color[2],
                                        def.color[3],
                                    );
                                    let icon = entity_icon_source(def)
                                        .and_then(|source| entity_icon_texture(ui, cx, source));
                                    let label = match def.doc.as_deref().filter(|d| !d.trim().is_empty()) {
                                        Some(doc) => format!(
                                            "{}\n{doc}\nused {usage}x\nClick to place · Double-click to edit",
                                            def.name
                                        ),
                                        None => format!(
                                            "{}\nused {usage}x\nClick to place · Double-click to edit",
                                            def.name
                                        ),
                                    };

                                    let response = tile_icon_card(
                                        ui,
                                        CARD_SIZE,
                                        &label,
                                        icon,
                                        fallback_color,
                                        placing,
                                    );

                                    if response.double_clicked() {
                                        cx.emit(EditorEvent::OpenDocument(DocKind::EntityDef(
                                            def.id,
                                        )));
                                    } else if response.clicked() {
                                        cx.emit(EditorEvent::SetActiveTool(place_tool.clone()));
                                        cx.status(format!("Place '{}' on the canvas", def.name));
                                    }
                                }
                            });
                        },
                    );
                    group.items = items;
                    ui.add_space(4.0);
                }
            });
    }
}

/// One tag bucket in the entities palette; untagged entities come first.
struct EntityGroup {
    label: String,
    items: Vec<EntityDef>,
}

/// Groups entity definitions by tag, LDtk-style: `UNTAGGED` first, then tags A-Z.
fn group_entities_by_tags(defs: Vec<EntityDef>) -> Vec<EntityGroup> {
    let mut untagged = Vec::new();
    let mut by_tag: BTreeMap<String, (String, Vec<EntityDef>)> = BTreeMap::new();
    for def in defs {
        let mut tagged = false;
        for tag in &def.tags {
            let norm = tag.trim();
            if norm.is_empty() {
                continue;
            }
            tagged = true;
            let entry = by_tag
                .entry(norm.to_lowercase())
                .or_insert_with(|| (norm.to_string(), Vec::new()));
            entry.1.push(def.clone());
        }
        if !tagged {
            untagged.push(def);
        }
    }

    let mut groups = Vec::new();
    if !untagged.is_empty() {
        groups.push(EntityGroup {
            label: "UNTAGGED".to_string(),
            items: untagged,
        });
    }
    for (_key, (display, items)) in by_tag {
        groups.push(EntityGroup {
            label: display.to_uppercase(),
            items,
        });
    }
    groups
}

/// Picks the icon source in LDtk priority: panel icon, legacy tile, canvas tile rect.
fn entity_icon_source(def: &EntityDef) -> Option<EntityIconSource> {
    if let Some(rect) = def.ui_tile_rect {
        return Some(EntityIconSource::Rect(rect));
    }
    if let Some(tile) = def.tile {
        return Some(EntityIconSource::Tile(tile));
    }
    def.tile_rect.map(EntityIconSource::Rect)
}

/// Resolves an entity icon source to a texture ID and normalized UV rect.
fn entity_icon_texture(
    ui: &Ui,
    cx: &EditorCtx,
    source: EntityIconSource,
) -> Option<(egui::TextureId, Rect)> {
    let tileset_id = match source {
        EntityIconSource::Rect(rect) => rect.tileset_id,
        EntityIconSource::Tile(tile) => tile.tileset_id,
    };
    let tileset = cx.project().defs.tileset(tileset_id)?;
    let (texture_path, x, y, w, h, flip_x, flip_y) = match source {
        EntityIconSource::Rect(rect) => {
            if tileset.is_collection() || rect.w == 0 || rect.h == 0 {
                return None;
            }
            (
                tileset.path.as_str(),
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                false,
                false,
            )
        }
        EntityIconSource::Tile(tile) => {
            if let Some((path, rect)) = tileset.image_source(tile.tile_id) {
                (
                    path,
                    rect.x,
                    rect.y,
                    rect.w,
                    rect.h,
                    tile.flip_x,
                    tile.flip_y,
                )
            } else if tileset.is_collection() {
                return None;
            } else {
                let texture = cx.assets().load_texture(ui.ctx(), &tileset.path).ok()?;
                let size = texture.size_vec2();
                if size.x <= 0.0 || size.y <= 0.0 {
                    return None;
                }
                let (x, y, w, h) = tile_ref_pixel_rect(tileset, tile.tile_id, size)?;
                (tileset.path.as_str(), x, y, w, h, tile.flip_x, tile.flip_y)
            }
        }
    };
    let texture = cx.assets().load_texture(ui.ctx(), texture_path).ok()?;
    let size = texture.size_vec2();
    if size.x <= 0.0 || size.y <= 0.0 {
        return None;
    }

    let mut min = Pos2::new(x as f32 / size.x, y as f32 / size.y);
    let mut max = Pos2::new((x + w) as f32 / size.x, (y + h) as f32 / size.y);
    if flip_x {
        std::mem::swap(&mut min.x, &mut max.x);
    }
    if flip_y {
        std::mem::swap(&mut min.y, &mut max.y);
    }
    Some((texture.id(), Rect::from_min_max(min, max)))
}

/// Computes the pixel rect of a legacy tile ID using the loaded texture dimensions.
fn tile_ref_pixel_rect(
    tileset: &TilesetDef,
    tile_id: u32,
    size: egui::Vec2,
) -> Option<(u32, u32, u32, u32)> {
    let tile_w = tileset.tile_size.x.max(1);
    let tile_h = tileset.tile_size.y.max(1);
    let spacing = tileset.spacing;
    let padding = tileset.padding;

    let eff_w = (size.x.max(0.0) as u32).saturating_sub(padding * 2);
    let eff_h = (size.y.max(0.0) as u32).saturating_sub(padding * 2);
    let cols = (eff_w + spacing).checked_div(tile_w + spacing)?;
    let rows = (eff_h + spacing).checked_div(tile_h + spacing)?;
    if cols == 0 || rows == 0 {
        return None;
    }

    let col = tile_id % cols;
    let row = tile_id / cols;
    if row >= rows {
        return None;
    }

    Some((
        padding + col * (tile_w + spacing),
        padding + row * (tile_h + spacing),
        tile_w,
        tile_h,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::UVec2;
    use mv_core::entity::TilesetRect;
    use mv_core::id::TilesetDefId;

    fn def_with(
        tile: Option<TileRef>,
        tile_rect: Option<TilesetRect>,
        ui: Option<TilesetRect>,
    ) -> EntityDef {
        EntityDef {
            tile,
            tile_rect,
            ui_tile_rect: ui,
            ..Default::default()
        }
    }

    #[test]
    fn entity_icon_prefers_panel_rect_then_legacy_tile() {
        let tileset_rect = TilesetRect::new(TilesetDefId(2), 16, 32, 16, 16);
        let def = def_with(
            Some(TileRef::new(TilesetDefId(1), 5)),
            Some(tileset_rect),
            Some(TilesetRect::new(TilesetDefId(3), 0, 0, 8, 8)),
        );
        match entity_icon_source(&def) {
            Some(EntityIconSource::Rect(rect)) => {
                assert_eq!(rect.tileset_id, TilesetDefId(3));
            }
            _ => panic!("expected the UI tile rect to win"),
        }

        let legacy = def_with(
            Some(TileRef::new(TilesetDefId(1), 5)),
            Some(tileset_rect),
            None,
        );
        match entity_icon_source(&legacy) {
            Some(EntityIconSource::Tile(tile)) => {
                assert_eq!(tile.tile_id, 5);
            }
            _ => panic!("expected the legacy tile to win over the canvas rect"),
        }
    }

    #[test]
    fn legacy_tile_id_maps_to_a_pixel_rect() {
        let tileset = TilesetDef {
            tile_size: UVec2::new(16, 16),
            spacing: 0,
            padding: 0,
            ..Default::default()
        };
        let (x, y, w, h) =
            tile_ref_pixel_rect(&tileset, 6, egui::vec2(64.0, 64.0)).expect("tile rect");
        assert_eq!((x, y, w, h), (32, 16, 16, 16));
    }

    fn named_def(name: &str, tags: &[&str]) -> EntityDef {
        EntityDef {
            name: name.to_string(),
            tags: tags.iter().map(|tag| (*tag).to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn entity_tags_group_untagged_first_then_sorted() {
        let groups = group_entities_by_tags(vec![
            named_def("Actor", &["Region", "actor"]),
            named_def("Chest", &["Loot"]),
            named_def("Wall", &[]),
            named_def("Blank", &["  "]),
        ]);

        let labels: Vec<&str> = groups.iter().map(|g| g.label.as_str()).collect();
        assert_eq!(labels, vec!["UNTAGGED", "ACTOR", "LOOT", "REGION"]);
        assert_eq!(
            groups[0].items.len(),
            2,
            "blank and missing tags are untagged"
        );
        assert_eq!(groups[1].items.len(), 1);
        // Multi-tag entities appear once per tag bucket.
        assert_eq!(groups[3].items[0].name, "Actor");
    }
}
