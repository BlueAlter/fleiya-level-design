//! Tags row for the Tileset attributes card.

use egui::Ui;
use mv_canvas::theme::Tokens;
use mv_core::defs::TilesetDef;
use mv_core::marking::known_tags_for_project;
use mv_feature_tileset::{AddTilesetTagCommand, RemoveTilesetTagCommand, RenameTilesetTagCommand};

use super::attributes_card::def_attribute_row;
use super::i18n::keys;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::i18n::tr;
use crate::shared::ui::tag_row::{tag_row, TagEvent};
use crate::shared::ui::workspace_metrics::CONTROL_HEIGHT_FORM;

/// Renders the Tags row for a tileset definition.
pub fn render_tags_row(app: &mut ShellApp, ui: &mut Ui, t: &Tokens, tileset: &TilesetDef) {
    def_attribute_row(ui, t, tr(keys::FIELD_TAGS), |ui| {
        ui.spacing_mut().interact_size.y = CONTROL_HEIGHT_FORM;

        let all_tags = known_tags_for_project(&app.project);

        let events = tag_row(ui, &tileset.tags, &all_tags);
        for ev in events {
            match ev {
                TagEvent::Add(tag_name) => {
                    app.execute_command(Box::new(AddTilesetTagCommand::new(tileset.id, tag_name)));
                }
                TagEvent::Remove(tag_name) => {
                    app.execute_command(Box::new(RemoveTilesetTagCommand::new(
                        tileset.id, tag_name,
                    )));
                }
                TagEvent::Rename { from, to } => {
                    app.execute_command(Box::new(RenameTilesetTagCommand::new(
                        tileset.id, from, to,
                    )));
                }
            }
        }
    });
}
