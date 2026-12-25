//! Universal Tile Picker modal component for tile selection in enums and layers.
//!
//! Provides an LDtk-style page-based workspace where the tileset sits centered
//! within a scrollable, pannable, and zoomable workspace. Supports single tile
//! selection with a click and rectangular multi-tile selection by dragging with
//! either mouse button.

use std::collections::HashMap;
use std::path::PathBuf;

use egui::{
    vec2, Color32, ColorImage, CornerRadius, Frame, Id, Margin, Modifiers, Order, PointerButton,
    Pos2, Rect, RichText, Stroke, TextureHandle, TextureOptions,
};
use mv_canvas::theme::Tokens;
use mv_canvas::widgets::combo_item::ComboUiExt;
use mv_core::defs::TilesetDef;
use mv_core::id::TilesetDefId;

use super::tile_bounds::{TileGrid, TileRect};

pub use super::atlas_canvas::{
    load_page_background, page_bg_uv, render_atlas_canvas, AtlasCanvasState, AtlasEvent,
    PickerView, PAGE_BG_BYTES, PAGE_BG_CELL,
};

/// Event emitted by the [`TilePicker`] component after user interaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TilePickerEvent {
    /// No event occurred this frame.
    None,
    /// A tile or multi-tile rectangular region was selected.
    Selected(TileRect),
    /// A tile was right-clicked (used by callers with `allow_right_click_unselect`).
    SecondaryClicked(TileRect),
    /// The popup was closed via Escape, Close button, or clicking the backdrop.
    Closed,
}

/// Normalized tileset metadata consumed by the [`TilePicker`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TilesetData {
    /// Unique tileset definition ID.
    pub id: TilesetDefId,
    /// Human-readable display name.
    pub name: String,
    /// Relative path to the image file from project root.
    pub path: String,
    /// Size of an individual tile in pixels.
    pub tile_size: glam::UVec2,
    /// Spacing between adjacent tiles in pixels.
    pub spacing: u32,
    /// Padding around the tileset border in pixels.
    pub padding: u32,
    /// Whether this is a placeholder or empty tileset representation.
    pub is_empty: bool,
}

impl TilesetData {
    /// Creates an empty tileset data placeholder.
    pub fn empty() -> Self {
        Self {
            id: TilesetDefId(0),
            name: String::new(),
            path: String::new(),
            tile_size: glam::UVec2::new(16, 16),
            spacing: 0,
            padding: 0,
            is_empty: true,
        }
    }

    /// Returns `true` if this represents a missing or unbound tileset.
    pub fn is_empty(&self) -> bool {
        self.is_empty || self.path.trim().is_empty()
    }
}

impl From<&TilesetDef> for TilesetData {
    fn from(def: &TilesetDef) -> Self {
        Self {
            id: def.id,
            name: def.name.clone(),
            path: def.path.clone(),
            tile_size: def.tile_size,
            spacing: def.spacing,
            padding: def.padding,
            is_empty: false,
        }
    }
}

/// Cached texture information including actual decoded dimensions and scale factor.
#[derive(Clone)]
pub struct CachedTextureInfo {
    pub handle: TextureHandle,
    pub real_size: (u32, u32),
    pub texture_size: (u32, u32),
    pub scale: f32,
}

/// Target identifying which enum and value opened the tile picker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickerTarget {
    pub enum_id: mv_core::id::EnumDefId,
    pub value_id: String,
}

/// Dedicated Tile Picker modal popup state.
#[derive(Clone)]
pub struct TilePicker {
    /// Whether the modal popup is currently visible.
    pub is_open: bool,
    /// ID of the tileset currently loaded in the picker.
    pub tileset_id: Option<TilesetDefId>,
    /// Currently committed selection, if any.
    pub selected_tile_rect: Option<TileRect>,
    /// Tile ID currently hovered by the pointer, if any.
    pub hovered_tile: Option<u32>,
    /// View transformation (zoom level and screen offset).
    pub view: PickerView,
    /// Whether tile grid lines are drawn over the texture.
    pub show_grid: bool,
    /// Target enum and value that opened this picker, if applicable.
    pub target: Option<PickerTarget>,
    /// Target enum value ID that opened this picker, if applicable.
    pub target_val_id: Option<String>,
    /// Flag requesting initial fit zoom and centering calculation.
    pub needs_initial_fit: bool,
    /// Previously displayed tileset ID for detecting switches.
    pub last_tileset_id: Option<TilesetDefId>,
    /// In-memory texture cache keyed by tileset ID.
    pub textures: HashMap<TilesetDefId, Result<CachedTextureInfo, String>>,
    /// Cached neutral tiled background texture used behind the tileset page.
    pub page_bg: Option<TextureHandle>,
    /// Multi-select drag start cell, if a mouse button drag is active.
    pub drag_start_cell: Option<(u32, u32)>,
    /// Whether a rect multi-selection drag is currently active.
    pub is_right_dragging: bool,
    /// Button that started the active rect drag, persisted across frames so
    /// left-drag selection is not mistaken for a right-drag (or lost).
    pub last_drag_button: Option<PointerButton>,
    /// Active live selection during a drag.
    pub live_drag_rect: Option<TileRect>,
    /// Optional list of layer-bound tilesets `(id, name)` available for switching via a ComboBox.
    pub available_tilesets: Vec<(TilesetDefId, String)>,
    /// Optional list of remaining project tilesets `(id, name)` shown below layer tilesets.
    pub project_tilesets: Vec<(TilesetDefId, String)>,
    /// Last rendered screen rect of the floating top-left tileset ComboBox.
    floating_combo_rect: Option<Rect>,
    /// Project root directory for resolving relative tileset paths.
    pub project_root: Option<PathBuf>,
    /// Optional per-tile marking color overlay `(tile_id -> Color32)`.
    pub marking_colors: HashMap<u32, egui::Color32>,
    /// Optional set of animation anchor tile IDs to badge in the picker.
    pub anim_tiles: std::collections::HashSet<u32>,
    /// Optional set of already-selected tile IDs highlighted in red (e.g. Exclude Tiles).
    pub selected_tile_ids: std::collections::HashSet<u32>,
    /// When `true`, right-clicking a tile emits [`TilePickerEvent::SecondaryClicked`] without closing.
    pub allow_right_click_unselect: bool,
    /// When `true`, clicking outside the popup closes the picker (`TilePickerEvent::Closed`).
    pub close_on_backdrop_click: bool,
    /// When `true`, selecting/dragging a tile or pressing Enter closes the picker.
    pub close_on_pick: bool,
}

impl Default for TilePicker {
    fn default() -> Self {
        Self {
            is_open: false,
            tileset_id: None,
            selected_tile_rect: None,
            hovered_tile: None,
            view: PickerView::default(),
            show_grid: true,
            target: None,
            target_val_id: None,
            needs_initial_fit: true,
            last_tileset_id: None,
            textures: HashMap::new(),
            page_bg: None,
            drag_start_cell: None,
            is_right_dragging: false,
            last_drag_button: None,
            live_drag_rect: None,
            available_tilesets: Vec::new(),
            project_tilesets: Vec::new(),
            floating_combo_rect: None,
            project_root: None,
            marking_colors: HashMap::new(),
            anim_tiles: std::collections::HashSet::new(),
            selected_tile_ids: std::collections::HashSet::new(),
            allow_right_click_unselect: false,
            close_on_backdrop_click: true,
            close_on_pick: true,
        }
    }
}

impl TilePicker {
    /// Creates a new inactive `TilePicker` component.
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens the picker modal for a target enum value and bound tile rect.
    pub fn open(
        &mut self,
        target_val_id: Option<String>,
        tileset_id: Option<TilesetDefId>,
        selected_rect: Option<TileRect>,
    ) {
        let target = target_val_id.map(|vid| PickerTarget {
            enum_id: mv_core::id::EnumDefId(0),
            value_id: vid,
        });
        self.open_target(target, tileset_id, selected_rect);
    }

    /// Opens the picker modal with a structured PickerTarget containing enum and value IDs.
    pub fn open_target(
        &mut self,
        target: Option<PickerTarget>,
        tileset_id: Option<TilesetDefId>,
        selected_rect: Option<TileRect>,
    ) {
        self.is_open = true;
        self.target_val_id = target.as_ref().map(|t| t.value_id.clone());
        self.target = target;
        if self.tileset_id != tileset_id {
            self.tileset_id = tileset_id;
            self.needs_initial_fit = true;
        }
        self.selected_tile_rect = selected_rect;
        self.hovered_tile = None;
        self.drag_start_cell = None;
        self.is_right_dragging = false;
        self.last_drag_button = None;
        self.live_drag_rect = None;
    }

    /// Opens the picker modal with a value ID string for compatibility.
    pub fn open_legacy(
        &mut self,
        target_val_id: Option<String>,
        tileset_id: Option<TilesetDefId>,
        selected_rect: Option<TileRect>,
    ) {
        self.open(target_val_id, tileset_id, selected_rect);
    }

    /// Opens the picker modal from a legacy single tile ID.
    pub fn open_tile_id(
        &mut self,
        target_val_id: Option<String>,
        tileset_id: Option<TilesetDefId>,
        selected_tile: Option<u32>,
        cols: u32,
    ) {
        let rect = selected_tile.map(|id| {
            let col = id.checked_rem(cols).unwrap_or(0);
            let row = id.checked_div(cols).unwrap_or(0);
            TileRect::single(col, row)
        });
        self.open(target_val_id, tileset_id, rect);
    }

    /// Closes the picker modal and resets active interaction states.
    pub fn close(&mut self) {
        self.is_open = false;
        self.target = None;
        self.target_val_id = None;
        self.hovered_tile = None;
        self.drag_start_cell = None;
        self.is_right_dragging = false;
        self.last_drag_button = None;
        self.live_drag_rect = None;
        self.floating_combo_rect = None;
    }

    /// Returns `true` if the modal is currently open.
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    /// Returns top-left selected tile ID, if any.
    pub fn selected_tile_id(&self, grid: &TileGrid) -> Option<u32> {
        self.selected_tile_rect.map(|r| r.top_left_id(grid))
    }

    /// Renders the tile picker modal on the screen.
    ///
    /// Handles all navigation, clicks, drag multi-selection, hover, and keyboard shortcuts.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        tileset: &TilesetData,
        selected: Option<TileRect>,
    ) -> TilePickerEvent {
        if !self.is_open {
            return TilePickerEvent::None;
        }

        // Initialize selection from caller if provided and picker hasn't set one yet
        if selected.is_some() && self.selected_tile_rect.is_none() {
            self.selected_tile_rect = selected;
        }

        let t = Tokens::get(ctx);
        let screen_rect = ctx.viewport_rect();

        // 1. Consume keyboard shortcuts active while the modal is open
        let toggle_grid = ctx.input_mut(|i| {
            i.consume_key(Modifiers::CTRL, egui::Key::H)
                || i.consume_key(Modifiers::COMMAND, egui::Key::H)
        });
        if toggle_grid {
            self.show_grid = !self.show_grid;
        }

        let esc_pressed = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, egui::Key::Escape));
        if esc_pressed {
            if self.is_right_dragging {
                // Esc cancels active drag first without closing the modal
                self.is_right_dragging = false;
                self.drag_start_cell = None;
                self.live_drag_rect = None;
            } else {
                self.close();
                return TilePickerEvent::Closed;
            }
        }

        let enter_pressed = ctx.input_mut(|i| i.consume_key(Modifiers::NONE, egui::Key::Enter));
        if enter_pressed {
            return if let Some(rect) = self.selected_tile_rect {
                if self.close_on_pick {
                    self.is_open = false;
                }
                TilePickerEvent::Selected(rect)
            } else {
                self.close();
                TilePickerEvent::Closed
            };
        }

        // 2. Fixed Modal Dimensions & Position (centered ~80% of screen)
        let popup_w = (screen_rect.width() * 0.8).clamp(380.0, 1400.0).round();
        let popup_h = (screen_rect.height() * 0.8).clamp(280.0, 900.0).round();
        let popup_size = vec2(popup_w, popup_h);

        let popup_min = Pos2::new(
            screen_rect.min.x + ((screen_rect.width() - popup_w) / 2.0).round(),
            screen_rect.min.y + ((screen_rect.height() - popup_h) / 2.0).round(),
        );
        let popup_rect = Rect::from_min_size(popup_min, popup_size);

        // 3. Subtle dark backdrop behind modal (Order::Foreground)
        egui::Area::new(Id::new("tile_picker_backdrop"))
            .order(Order::Foreground)
            .fade_in(false)
            .fixed_pos(Pos2::ZERO)
            .show(ctx, |ui| {
                ui.painter().rect_filled(
                    screen_rect,
                    CornerRadius::ZERO,
                    Color32::from_black_alpha(140),
                );
            });

        // Detect click outside popup to close (only when not actively dragging or popup open)
        if self.close_on_backdrop_click
            && !self.is_right_dragging
            && !egui::Popup::is_any_open(ctx)
            && ctx.input(|i| i.pointer.button_clicked(egui::PointerButton::Primary))
        {
            if let Some(pos) = ctx.input(|i| i.pointer.interact_pos()) {
                if !popup_rect.contains(pos) {
                    self.close();
                    return TilePickerEvent::Closed;
                }
            }
        }

        let mut event = TilePickerEvent::None;
        // Full-bleed content: only the theme outline separates the atlas from the
        // canvas behind it, so the page fills the whole dialog.
        let border = 1.0;
        let content_w = (popup_w - 2.0 * border).max(200.0);
        let content_h = (popup_h - 2.0 * border).max(200.0);
        let content_rect =
            Rect::from_min_size(popup_min + vec2(border, border), vec2(content_w, content_h));

        // 4. Headerless dialog: the atlas page is the dialog, edged by the theme
        // outline so the tileset still reads as a floating window.
        egui::Area::new(Id::new("tile_picker_window"))
            .order(Order::Foreground)
            .fade_in(false)
            .fixed_pos(popup_min)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(t.panel)
                    .stroke(t.outline())
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::ZERO)
                    .show(ui, |ui| {
                        ui.set_width(content_w);
                        ui.set_height(content_h);
                        if tileset.is_empty() {
                            self.render_empty_state(ui, &t, &mut event);
                        } else {
                            self.render_canvas_state(ui, &t, tileset, content_rect, &mut event);
                        }
                    });
            });

        self.render_floating_tileset_combo(ctx, &t, content_rect);

        if self.close_on_pick && event != TilePickerEvent::None && event != TilePickerEvent::Closed {
            self.is_open = false;
        }

        event
    }

    /// Renders the empty state when the enum has no tileset bound.
    fn render_empty_state(&mut self, ui: &mut egui::Ui, t: &Tokens, event: &mut TilePickerEvent) {
        ui.vertical_centered(|ui| {
            let total_h = ui.available_height();
            ui.add_space(total_h * 0.35);

            ui.label(
                RichText::new("No tileset bound to this enum")
                    .size(15.0)
                    .strong()
                    .color(t.ink_strong),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "Assign a tileset in the Enum Identifier card to pick tile graphics.",
                )
                .size(12.0)
                .color(t.muted),
            );
            ui.add_space(20.0);

            let close_btn = ui.add(
                egui::Button::new(RichText::new("Close").size(12.0).color(t.ink_strong))
                    .fill(t.sunken)
                    .stroke(Stroke::new(1.0, t.line_strong))
                    .corner_radius(CornerRadius::ZERO)
                    .min_size(vec2(100.0, 28.0)),
            );

            if close_btn.clicked() {
                self.close();
                *event = TilePickerEvent::Closed;
            }
        });
    }

    /// Renders the full interactive tileset canvas area.
    fn render_canvas_state(
        &mut self,
        ui: &mut egui::Ui,
        t: &Tokens,
        tileset: &TilesetData,
        _popup_rect: Rect,
        event: &mut TilePickerEvent,
    ) {
        // Detect tileset switch to trigger auto-fit
        if self.last_tileset_id != Some(tileset.id) {
            self.last_tileset_id = Some(tileset.id);
            self.needs_initial_fit = true;
        }

        let texture_result = self.get_or_load_texture(ui.ctx(), tileset);
        let tex_info = match texture_result {
            Ok(ref info) => info.clone(),
            Err(ref err_msg) => {
                ui.vertical_centered(|ui| {
                    let total_h = ui.available_height();
                    ui.add_space(total_h * 0.35);
                    ui.label(
                        RichText::new("Failed to load tileset image")
                            .size(15.0)
                            .strong()
                            .color(Color32::from_rgb(239, 68, 68)),
                    );
                    ui.add_space(6.0);
                    ui.label(RichText::new(err_msg).size(11.5).color(t.muted));
                    ui.add_space(20.0);
                    let close_btn = ui.add(
                        egui::Button::new(RichText::new("Close").size(12.0).color(t.ink_strong))
                            .fill(t.sunken)
                            .stroke(Stroke::new(1.0, t.line_strong))
                            .corner_radius(CornerRadius::ZERO)
                            .min_size(vec2(100.0, 28.0)),
                    );
                    if close_btn.clicked() {
                        self.close();
                        *event = TilePickerEvent::Closed;
                    }
                });
                return;
            }
        };

        let (real_w, real_h) = tex_info.real_size;
        let img_w = real_w;
        let img_h = real_h;

        let tile_size = if tileset.tile_size.x == 0 || tileset.tile_size.y == 0 {
            Self::detect_tile_size(&tileset.path, img_w, img_h)
        } else {
            tileset.tile_size
        };

        let tile_w = tile_size.x.max(1);
        let tile_h = tile_size.y.max(1);
        let padding = tileset.padding;
        let spacing = tileset.spacing;

        let eff_w = img_w.saturating_sub(padding * 2);
        let eff_h = img_h.saturating_sub(padding * 2);
        let stride_x = tile_w + spacing;
        let stride_y = tile_h + spacing;

        let cols = (eff_w + spacing).checked_div(stride_x).unwrap_or(0);
        let rows = (eff_h + spacing).checked_div(stride_y).unwrap_or(0);
        let grid = TileGrid::new(tile_w, tile_h, spacing, padding, cols, rows);

        let suppress_pointer = egui::Popup::is_any_open(ui.ctx())
            || self.floating_combo_rect.is_some_and(|r| {
                ui.ctx().input(|i| {
                    i.pointer
                        .interact_pos()
                        .or_else(|| i.pointer.hover_pos())
                        .is_some_and(|p| r.contains(p))
                })
            });

        let mut canvas_state = AtlasCanvasState {
            view: self.view,
            hovered_tile: self.hovered_tile,
            selected_tile_rect: self.selected_tile_rect,
            live_drag_rect: self.live_drag_rect,
            drag_start_cell: self.drag_start_cell,
            is_right_dragging: self.is_right_dragging,
            last_drag_button: self.last_drag_button,
            show_grid: self.show_grid,
            needs_initial_fit: self.needs_initial_fit,
            suppress_pointer,
        };

        let bg_handle = self.page_background(ui.ctx());
        let has_overlays = !self.marking_colors.is_empty()
            || !self.anim_tiles.is_empty()
            || !self.selected_tile_ids.is_empty();
        let marking_colors = &self.marking_colors;
        let anim_tiles = &self.anim_tiles;
        let selected_tile_ids = &self.selected_tile_ids;
        let danger_col = t.bad;
        let mut overlay =
            |painter: &egui::Painter, (col, row): (u32, u32), cell_rect: egui::Rect| {
                let tid = grid.tile_id(col, row);
                if let Some(&mc) = marking_colors.get(&tid) {
                    painter.rect_stroke(
                        cell_rect.shrink(1.0),
                        egui::CornerRadius::ZERO,
                        egui::Stroke::new(1.5, mc),
                        egui::StrokeKind::Inside,
                    );
                }
                if anim_tiles.contains(&tid) {
                    let badge = egui::Rect::from_min_size(
                        cell_rect.min + egui::vec2(1.0, 1.0),
                        egui::vec2(7.0, 7.0),
                    );
                    painter.rect_filled(
                        badge,
                        egui::CornerRadius::ZERO,
                        egui::Color32::from_rgb(80, 210, 120),
                    );
                }
                if selected_tile_ids.contains(&tid) {
                    painter.rect_filled(
                        cell_rect,
                        egui::CornerRadius::ZERO,
                        danger_col.gamma_multiply(0.28),
                    );
                    painter.rect_stroke(
                        cell_rect,
                        egui::CornerRadius::ZERO,
                        egui::Stroke::new(2.0, danger_col),
                        egui::StrokeKind::Inside,
                    );
                }
            };
        let overlay_opt: Option<&mut crate::shared::ui::atlas_canvas::TileOverlayCallback<'_>> =
            if has_overlays {
                Some(&mut overlay)
            } else {
                None
            };
        let (_, events) = render_atlas_canvas(
            ui,
            t,
            &mut canvas_state,
            &tex_info.handle,
            bg_handle.as_ref(),
            &grid,
            vec2(img_w as f32, img_h as f32),
            overlay_opt,
            None,
        );

        self.view = canvas_state.view;
        self.hovered_tile = canvas_state.hovered_tile;
        self.selected_tile_rect = canvas_state.selected_tile_rect;
        self.live_drag_rect = canvas_state.live_drag_rect;
        self.drag_start_cell = canvas_state.drag_start_cell;
        self.is_right_dragging = canvas_state.is_right_dragging;
        self.last_drag_button = canvas_state.last_drag_button;
        self.needs_initial_fit = canvas_state.needs_initial_fit;

        for ev in events {
            match ev {
                AtlasEvent::DragRectEnd(sel) => {
                    self.selected_tile_rect = Some(sel);
                    if self.close_on_pick {
                        self.is_open = false;
                    }
                    *event = TilePickerEvent::Selected(sel);
                }
                AtlasEvent::Clicked {
                    cell,
                    button: PointerButton::Primary,
                    ..
                } => {
                    let sel = TileRect::single(cell.0, cell.1);
                    self.selected_tile_rect = Some(sel);
                    if self.close_on_pick {
                        self.is_open = false;
                    }
                    *event = TilePickerEvent::Selected(sel);
                }
                AtlasEvent::Clicked {
                    cell,
                    button: PointerButton::Secondary,
                    ..
                } if self.allow_right_click_unselect => {
                    *event = TilePickerEvent::SecondaryClicked(TileRect::single(cell.0, cell.1));
                }
                _ => {}
            }
        }
    }

    /// Auto-detects tile size from image filename or dimensions without hardcoding.
    pub fn detect_tile_size(path: &str, img_w: u32, img_h: u32) -> glam::UVec2 {
        if let Some(stem) = std::path::Path::new(path)
            .file_stem()
            .and_then(|s| s.to_str())
        {
            if let Some(pos) = stem.rfind('_') {
                if let Ok(num) = stem[pos + 1..].parse::<u32>() {
                    if (4..=256).contains(&num) {
                        return glam::UVec2::new(num, num);
                    }
                }
            }
        }
        for candidate in [16, 32, 24, 8, 48, 64] {
            if img_w.is_multiple_of(candidate) && img_h.is_multiple_of(candidate) {
                return glam::UVec2::new(candidate, candidate);
            }
        }
        glam::UVec2::new(16, 16)
    }

    /// Renders the floating top-left tileset ComboBox when multiple tilesets are available.
    fn render_floating_tileset_combo(&mut self, ctx: &egui::Context, t: &Tokens, popup_rect: Rect) {
        let other_project: Vec<(TilesetDefId, String)> = self
            .project_tilesets
            .iter()
            .filter(|(id, _)| !self.available_tilesets.iter().any(|(aid, _)| aid == id))
            .cloned()
            .collect();
        let total = self.available_tilesets.len() + other_project.len();
        if total == 0 {
            self.floating_combo_rect = None;
            return;
        }

        let current_name = self
            .tileset_id
            .and_then(|id| {
                self.available_tilesets
                    .iter()
                    .chain(other_project.iter())
                    .find(|(tid, _)| *tid == id)
                    .map(|(_, n)| n.as_str())
            })
            .unwrap_or("Select Tileset");

        let area_pos = Pos2::new(popup_rect.min.x + 12.0, popup_rect.min.y + 12.0);
        let area_resp = egui::Area::new(Id::new("tile_picker_floating_tileset_combo"))
            .order(Order::Foreground)
            .fixed_pos(area_pos)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(Color32::from_black_alpha(220))
                    .stroke(Stroke::new(1.0, t.line_strong))
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(Margin::symmetric(6, 4))
                    .show(ui, |ui| {
                        egui::ComboBox::from_id_salt("tile_picker_tileset_combo")
                            .selected_text(current_name)
                            .width(190.0)
                            .truncate()
                            .show_ui(ui, |ui| {
                                if !self.available_tilesets.is_empty() {
                                    ui.label(
                                        RichText::new("LAYER TILESETS")
                                            .size(10.0)
                                            .strong()
                                            .color(t.accent_ink),
                                    );
                                    for (tid, name) in &self.available_tilesets {
                                        let sel = self.tileset_id == Some(*tid);
                                        if ui.combo_item(sel, name).clicked() {
                                            self.tileset_id = Some(*tid);
                                            self.needs_initial_fit = true;
                                            self.selected_tile_rect = None;
                                        }
                                    }
                                }
                                if !self.available_tilesets.is_empty() && !other_project.is_empty()
                                {
                                    ui.separator();
                                }
                                if !other_project.is_empty() {
                                    ui.label(
                                        RichText::new("PROJECT TILESETS")
                                            .size(10.0)
                                            .strong()
                                            .color(t.muted),
                                    );
                                    for (tid, name) in &other_project {
                                        let sel = self.tileset_id == Some(*tid);
                                        if ui.combo_item(sel, name).clicked() {
                                            self.tileset_id = Some(*tid);
                                            self.needs_initial_fit = true;
                                            self.selected_tile_rect = None;
                                        }
                                    }
                                }
                            });
                    });
            });
        ctx.move_to_top(area_resp.response.layer_id);
        self.floating_combo_rect = Some(area_resp.response.rect);
    }

    /// Loads (once) and returns the embedded neutral page background texture.
    ///
    /// The texture repeats via [`TextureOptions::NEAREST_REPEAT`], so a single
    /// image quad can tile it across the whole tileset page.
    fn page_background(&mut self, ctx: &egui::Context) -> Option<TextureHandle> {
        load_page_background(ctx, &mut self.page_bg)
    }

    /// Loads or fetches a cached TextureHandle for the specified tileset.
    fn get_or_load_texture(
        &mut self,
        ctx: &egui::Context,
        tileset: &TilesetData,
    ) -> Result<CachedTextureInfo, String> {
        if let Some(cached) = self.textures.get(&tileset.id) {
            return cached.clone();
        }

        let res = Self::load_image_to_texture(ctx, tileset, self.project_root.as_deref());
        self.textures.insert(tileset.id, res.clone());
        res
    }

    /// Sets the project root directory for resolving relative tileset paths.
    pub fn set_project_root(&mut self, root: Option<&std::path::Path>) {
        let next = root.map(std::path::Path::to_path_buf);
        if self.project_root != next {
            self.project_root = next;
            self.textures.clear();
        }
    }

    /// Reads tileset image file bytes and uploads them as a NEAREST TextureHandle.
    fn load_image_to_texture(
        ctx: &egui::Context,
        tileset: &TilesetData,
        project_root: Option<&std::path::Path>,
    ) -> Result<CachedTextureInfo, String> {
        let raw_path = PathBuf::from(&tileset.path);
        let mut candidate_paths = Vec::new();
        if raw_path.is_absolute() {
            candidate_paths.push(raw_path);
        } else {
            if let Some(root) = project_root {
                candidate_paths.push(root.join(&raw_path));
            }
            candidate_paths.push(raw_path);
        }

        let mut loaded_bytes = None;
        let mut last_err = String::new();

        for p in &candidate_paths {
            match mv_io::read_bytes(p) {
                Ok(bytes) => {
                    loaded_bytes = Some(bytes);
                    break;
                }
                Err(e) => {
                    last_err = format!("{}: {e}", p.display());
                }
            }
        }

        let bytes = loaded_bytes.ok_or_else(|| {
            if last_err.is_empty() {
                format!("File not found: {}", tileset.path)
            } else {
                last_err
            }
        })?;

        let img = image::load_from_memory(&bytes)
            .map_err(|e| format!("Failed to decode image {}: {e}", tileset.path))?;
        let mut rgba = img.to_rgba8();
        let (real_w, real_h) = rgba.dimensions();

        let max_side = ctx.input(|i| i.max_texture_side) as u32;
        let scale = if real_w > max_side || real_h > max_side {
            let s_w = max_side as f32 / real_w as f32;
            let s_h = max_side as f32 / real_h as f32;
            s_w.min(s_h)
        } else {
            1.0
        };

        if scale < 1.0 {
            let target_w = (real_w as f32 * scale).round() as u32;
            let target_h = (real_h as f32 * scale).round() as u32;
            rgba = image::imageops::resize(
                &rgba,
                target_w,
                target_h,
                image::imageops::FilterType::Nearest,
            );
        }

        let (tex_w, tex_h) = rgba.dimensions();
        let size = [tex_w as usize, tex_h as usize];
        let pixels = rgba.into_raw();

        let color_image = ColorImage::from_rgba_unmultiplied(size, &pixels);
        let handle = ctx.load_texture(
            format!("tile_picker_{:?}", tileset.id),
            color_image,
            TextureOptions::NEAREST,
        );

        Ok(CachedTextureInfo {
            handle,
            real_size: (real_w, real_h),
            texture_size: (tex_w, tex_h),
            scale,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_page_background_decodes() {
        let img = image::load_from_memory(PAGE_BG_BYTES).expect("embedded bg must decode");
        assert_eq!((img.width(), img.height()), (16, 16));
        assert_eq!(PAGE_BG_CELL, 16.0);
    }

    #[test]
    fn page_bg_uv_tiles_by_page_cell() {
        // Page-space rect: a 64x32 tileset repeats the 16 px pattern 4x2 times,
        // independent of the zoom used to draw it.
        let page = Rect::from_min_size(Pos2::new(40.0, 10.0), vec2(64.0, 32.0));
        let uv = page_bg_uv(page);
        assert_eq!(uv.min, Pos2::ZERO);
        assert_eq!(uv.width(), 4.0);
        assert_eq!(uv.height(), 2.0);
    }

    #[test]
    fn page_bg_uv_is_zero_for_empty_rect() {
        let uv = page_bg_uv(Rect::ZERO);
        assert_eq!(uv.width(), 0.0);
        assert_eq!(uv.height(), 0.0);
    }

    #[test]
    fn left_drag_selects_a_multi_tile_rect() {
        use egui::{vec2, Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect};
        use mv_canvas::theme::{self, ThemeChoice};

        let ctx = Context::default();
        theme::install_fonts(&ctx);
        theme::apply(&ctx, ThemeChoice::Dark);

        let tileset = TilesetData {
            id: TilesetDefId(1),
            name: "dungeon".to_string(),
            path: "examples/sample_project/assets/tilesets/dungeon.png".to_string(),
            tile_size: glam::UVec2::new(16, 16),
            spacing: 0,
            padding: 0,
            is_empty: false,
        };
        let mut picker = TilePicker::new();
        picker.open(None, Some(tileset.id), None);

        let screen = Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 800.0));
        let run = |events: Vec<Event>, picker: &mut TilePicker| {
            let raw_input = RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let mut event = TilePickerEvent::None;
            let mut output = ctx.run_ui(raw_input, |ui| {
                let selected = picker.selected_tile_rect;
                event = picker.show(ui.ctx(), &tileset, selected);
            });
            output.textures_delta.clear();
            event
        };

        let start = Pos2::new(500.0, 400.0);
        let end = Pos2::new(700.0, 560.0);
        let press = Event::PointerButton {
            pos: start,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        };
        let release = Event::PointerButton {
            pos: end,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        };

        // First pass lays out the area; egui only enables widgets from the
        // second pass onwards, so warm it up before sending pointer events.
        let _ = run(Vec::new(), &mut picker);

        assert_eq!(run(vec![press], &mut picker), TilePickerEvent::None);
        assert_eq!(
            run(vec![Event::PointerMoved(end)], &mut picker),
            TilePickerEvent::None
        );
        assert_eq!(
            picker.last_drag_button,
            Some(PointerButton::Primary),
            "the drag button must survive across frames"
        );
        match run(vec![release], &mut picker) {
            TilePickerEvent::Selected(rect) => assert!(
                rect.w >= 2 && rect.h >= 2,
                "left-drag should select a rectangle, got {}x{}",
                rect.w,
                rect.h
            ),
            other => panic!("expected a rectangle selection, got {other:?}"),
        }
    }
}
