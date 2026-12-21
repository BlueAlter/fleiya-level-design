//! mv_feature_tileset: Tileset definition tab, tile palette panel, tile commands, and layer handlers.

#![forbid(unsafe_code)]

pub mod animation_commands;
pub mod auto_render;
mod brush;
pub mod clipboard;
pub mod collision_commands;
pub mod commands;
pub mod custom_data_commands;
mod fill_tools;
pub mod handler;
pub mod helpers;
pub mod image_commands;
pub mod marking_command;
pub mod marking_commands;
pub mod paint_commands;
pub mod palette;
pub mod reorder_command;
mod select;
pub mod tag_commands;
pub mod tile_draw;
pub mod tools;
pub mod view;

pub use animation_commands::{
    AddAnimationFrameCommand, RemoveAnimationFrameCommand, RemoveTileAnimationCommand,
    SetTileAnimationCommand,
};
pub use clipboard::TileClipboard;
pub use collision_commands::{
    BatchSetTileCollisionCommand, RemoveTileCollisionCommand, SetTileCollisionCommand,
};
pub use commands::{
    AddTilesetDefCommand, RemoveTilesetDefCommand, ReorderTilesetDefCommand,
    SetTileCustomDataCommand, UpdateTilesetDefCommand,
};
pub use handler::{AutoLayerHandler, IntGridLayerHandler, TilesLayerHandler};
pub use helpers::{
    compute_tileset_grid, generate_unique_tileset_name, mode_availability, tileset_usage_counts,
    GridMetrics, ModeEntry,
};
pub use image_commands::{AddTilesetImageCommand, RemoveTilesetImageCommand};
pub use marking_commands::{
    compute_tile_count, AddTilesetTagCommand, PaintTileTagsCommand, PruneTilesetMarkingsCommand,
    RemoveTilesetTagCommand, RenameTilesetTagCommand, SetMarkingSourceCommand,
    SetTileMarkingCommand, SetTilesetSourceEnumCommand,
};
pub use paint_commands::{
    FillCommand, FillValue, PaintIntGridCommand, PaintTilesCommand, RectCommand,
};
pub use palette::TilePalettePanel;
pub use tools::{
    EraseTool, EyedropperTool, FillTool, PaintTool, RectTool, SelectTool, TileCanvasTool,
};
pub use view::TilesetDocumentView;

use mv_core::command::DocKind;
use mv_ui_api::registry::Registry;

/// Registers the tileset document view factory, tile palette panel, and layer handlers with the application registry.
pub fn register(registry: &mut Registry) {
    registry.register_document_factory(|kind| match kind {
        DocKind::TilesetDef(tileset_id) => Some(Box::new(TilesetDocumentView::new(tileset_id))),
        _ => None,
    });

    registry.register_panel(Box::new(TilePalettePanel::new()));

    registry.register_layer_handler(Box::new(TilesLayerHandler::new()));
    registry.register_layer_handler(Box::new(IntGridLayerHandler::new()));
    registry.register_layer_handler(Box::new(AutoLayerHandler::new()));
}
