//! Interactive `craft-ui` tile preview well and tileset UV resolver for enum value rows.

use craft_behavior::{Metrics, Sense};
use craft_ui_contract::contract::{
    Common, Component, Cx, MeasureCx, Outcome, PaintUi, Pointer as _, Props as _, Role,
};
use craft_ui_contract::style::{ComponentStyle, FocusLook, StyleCx};
use egui::{Color32, CornerRadius, Pos2, Rect, Response, Stroke, StrokeKind, Ui, Vec2};

use lc_canvas::grid::draw_checkerboard;
use lc_canvas::theme::Tokens;
use lc_core::defs::EnumValueDef;
use lc_ui_api::AssetService;

use crate::shared::ui::swatch::TileIconData;
use crate::shared::ui::tile_bounds::{TileGrid, TileRect};

#[derive(Clone, Debug, PartialEq, ComponentStyle)]
pub(super) struct TileWellStyle {
    #[style(metrics)]
    metrics: Metrics,
    #[style(focus)]
    focus: FocusLook,
    side: f32,
}

#[derive(Debug)]
pub(super) struct TileWellOutput {
    pub response: Response,
    pub clicked: bool,
    pub secondary_clicked: bool,
}

impl Outcome for TileWellOutput {
    type Value = craft_ui_contract::contract::NoValue;

    fn response(&self) -> &Response {
        &self.response
    }
}

impl<E> craft_ui_contract::contract::ItemOutput<E> for TileWellOutput {
    fn into_event(self) -> Option<E> {
        None
    }
}

/// Interactive square tile preview button supporting primary click (pick tile) and
/// secondary click (clear tile).
#[derive(craft_ui_contract::contract::Component, craft_ui_contract::contract::Props)]
#[component(content_painter, unregistered)]
pub(super) struct EnumTileWell {
    #[common]
    common: Common,
    tile: Option<TileIconData>,
    clicked: bool,
}

impl EnumTileWell {
    pub(super) fn new(tile: Option<TileIconData>, value_name: &str) -> Self {
        Self {
            common: Common::new(),
            tile,
            clicked: false,
        }
        .label(format!("Tile for {value_name}"))
        .tooltip("Click to pick tile, right-click to clear")
    }
}

impl Component for EnumTileWell {
    const ROLE: Role = Role::BUTTON;
    const PARTS: bool = false;
    const SHOWS_LABEL: bool = false;
    const OVERLAYS: bool = false;
    type Style = TileWellStyle;
    type Output = TileWellOutput;

    fn style(cx: &StyleCx<'_>, _: EnumTileWellStyleKey) -> TileWellStyle {
        TileWellStyle {
            metrics: Metrics::new(),
            focus: cx.focus_look(),
            side: cx.control().height,
        }
    }

    fn measure(&mut self, cx: &MeasureCx<'_, Self>) -> Vec2 {
        Vec2::splat(cx.style.side)
    }

    fn sense(&self) -> Sense {
        Sense::CLICK | Sense::FOCUS | Sense::CONTEXT_CLICK
    }

    fn update(&mut self, cx: &mut Cx<'_, Self>) {
        self.clicked = cx.activation().is_some();
    }

    fn paint(&mut self, ui: &mut PaintUi<'_>, cx: &Cx<'_, Self>) {
        let t = Tokens::get(&cx.ctx);
        let pcx = ui.content_painter(cx);
        let rect = cx.rect;

        pcx.painter
            .rect_filled(rect, CornerRadius::same(3), t.sunken);
        let draw_rect = rect.shrink(1.0);
        draw_checkerboard(&pcx.painter, draw_rect, 4.0, &t);

        if let Some(tile_data) = self.tile {
            pcx.painter.image(
                tile_data.texture_id,
                draw_rect,
                tile_data.uv,
                Color32::WHITE,
            );
        }

        let border_color = if cx.response.hovered() {
            t.ink_strong
        } else {
            t.line
        };
        pcx.painter.rect_stroke(
            rect,
            CornerRadius::same(3),
            Stroke::new(1.0, border_color),
            StrokeKind::Inside,
        );
    }

    fn finish(self, cx: Cx<'_, Self>) -> TileWellOutput {
        let secondary_released = cx.ctx.input(|i| {
            i.pointer.button_released(egui::PointerButton::Secondary)
                && i.pointer
                    .latest_pos()
                    .is_some_and(|pos| cx.rect.contains(pos))
        });
        let secondary_clicked =
            cx.context_requested() || cx.response.secondary_clicked() || secondary_released;
        TileWellOutput {
            response: cx.response.clone(),
            clicked: self.clicked,
            secondary_clicked,
        }
    }
}

pub(super) fn resolve_tile_icon(
    defs: &lc_core::defs::Definitions,
    assets: &dyn AssetService,
    tile_rects: &std::collections::HashMap<(lc_core::id::EnumDefId, String), TileRect>,
    ui: &Ui,
    enum_id: lc_core::id::EnumDefId,
    val: &EnumValueDef,
    tileset_id: Option<lc_core::id::TilesetDefId>,
) -> Option<TileIconData> {
    let tr = val.tile.as_ref()?;
    let ts_id = tileset_id?;
    let tileset = defs.tileset(ts_id)?;
    let tex = assets.load_texture(ui.ctx(), &tileset.path).ok()?;
    let sz = tex.size_vec2();
    let img_w = sz.x as u32;
    let img_h = sz.y as u32;
    let tile_w = tileset.tile_size.x.max(1);
    let tile_h = tileset.tile_size.y.max(1);
    let padding = tileset.padding;
    let spacing = tileset.spacing;
    let eff_w = img_w.saturating_sub(padding * 2);
    let eff_h = img_h.saturating_sub(padding * 2);
    let stride_x = tile_w + spacing;
    let stride_y = tile_h + spacing;
    let cols = (eff_w + spacing).checked_div(stride_x).unwrap_or(1).max(1);
    let rows = (eff_h + spacing).checked_div(stride_y).unwrap_or(1).max(1);
    let grid = TileGrid::new(tile_w, tile_h, spacing, padding, cols, rows);

    let tile_rect = tile_rects
        .get(&(enum_id, val.id.clone()))
        .copied()
        .unwrap_or_else(|| TileRect::single(tr.tile_id % cols, tr.tile_id / cols));

    let region_page = tile_rect.union_rect(&grid);
    let u0 = region_page.min.x / img_w as f32;
    let v0 = region_page.min.y / img_h as f32;
    let u1 = region_page.max.x / img_w as f32;
    let v1 = region_page.max.y / img_h as f32;
    Some(TileIconData::new(
        tex.id(),
        Rect::from_min_max(Pos2::new(u0, v0), Pos2::new(u1, v1)),
    ))
}
