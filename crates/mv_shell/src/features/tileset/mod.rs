//! Tileset definitions workspace, atlas view, and panels.

pub mod animation_panel;
pub mod animation_preview;
pub mod animation_toolbar;
pub mod atlas_overlay;
pub mod atlas_view;
pub mod attributes_card;
pub mod collection_view;
pub mod collision_interaction;
pub mod collision_overlay;
pub mod collision_panel;
pub mod collision_toolbar;
pub mod creation;
pub mod custom_data_item;
pub mod custom_data_tab;
pub mod custom_properties;
pub mod dialog;
mod entry_menu;
pub mod file_dialog;
pub mod file_picker;
pub mod i18n;
pub mod left_panel;
pub mod panel;
pub mod right_panel;
pub mod state;
pub mod tags_row;
pub mod view;

pub use view::render_tileset_view;
