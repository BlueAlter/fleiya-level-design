//! Central workspace for image-collection tilesets: list of images with add/remove.

use std::path::Path;

use egui::{vec2, Color32, CornerRadius, Frame, Layout, Margin, RichText, ScrollArea, Sense, Ui};
use mv_canvas::icons::Icon;
use mv_canvas::theme::Tokens;
use mv_core::defs::TilesetDef;
use mv_feature_tileset::RemoveTilesetImageCommand;
use mv_ui_api::AssetService;

use super::attributes_card::render_identifier_row;
use super::file_dialog::TilesetDialogManager;
use super::i18n::keys;
use super::tags_row::render_tags_row;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::i18n::tr;
use crate::shared::ui::section_container::SectionContainer;
use crate::shared::ui::workspace_metrics::WORKSPACE_PADDING;

/// Renders the image-collection tileset editor (header + image list).
pub fn render_collection_view(
    app: &mut ShellApp,
    ui: &mut Ui,
    t: &Tokens,
    tileset: &TilesetDef,
    dialogs: &TilesetDialogManager,
) {
    let mut add_clicked = false;
    let mut remove_index: Option<usize> = None;

    Frame::new()
        .fill(t.bg)
        .inner_margin(Margin::same(WORKSPACE_PADDING as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(&tileset.name)
                        .size(16.0)
                        .strong()
                        .color(t.ink_strong),
                );
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    let button = egui::Button::new(
                        RichText::new("ADD IMAGE")
                            .size(11.0)
                            .strong()
                            .color(t.invert_fg),
                    )
                    .fill(t.accent)
                    .corner_radius(CornerRadius::same(3));
                    if ui.add(button).clicked() {
                        add_clicked = true;
                    }
                });
            });

            ui.add_space(8.0);

            let mut collapsed = app.tileset_view_state.is_attributes_collapsed;
            SectionContainer::new(tr(keys::CARD_IDENTIFIER_ATTRIBUTES))
                .use_outline(true)
                .use_toggle_collapse(true)
                .fill(t.panel)
                .margin(Margin::same(12))
                .header_height(28.0)
                .show(
                    ui,
                    t,
                    &mut collapsed,
                    |_| {},
                    |ui| {
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            render_identifier_row(app, ui, t, tileset);
                            ui.add_space(8.0);
                            render_tags_row(app, ui, t, tileset);
                        });
                    },
                );
            app.tileset_view_state.is_attributes_collapsed = collapsed;

            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);

            if tileset.images().is_empty() {
                ui.label(
                    RichText::new("No images yet. Use ADD IMAGE to add one.")
                        .size(12.0)
                        .color(t.muted),
                );
            } else {
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (index, image) in tileset.images().iter().enumerate() {
                            Frame::new()
                                .fill(t.panel)
                                .stroke(t.hairline())
                                .corner_radius(CornerRadius::ZERO)
                                .inner_margin(Margin::symmetric(8, 6))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        match app.assets.load_texture(ui.ctx(), &image.path) {
                                            Ok(tex) => {
                                                ui.add(
                                                    egui::Image::new(&tex)
                                                        .fit_to_exact_size(vec2(48.0, 48.0)),
                                                );
                                            }
                                            Err(_) => {
                                                let (rect, _) = ui.allocate_exact_size(
                                                    vec2(48.0, 48.0),
                                                    Sense::hover(),
                                                );
                                                ui.painter().rect_filled(
                                                    rect,
                                                    CornerRadius::ZERO,
                                                    t.sunken,
                                                );
                                            }
                                        }
                                        ui.add_space(8.0);
                                        ui.vertical(|ui| {
                                            let file_name = Path::new(&image.path)
                                                .file_name()
                                                .and_then(|name| name.to_str())
                                                .unwrap_or(&image.path);
                                            ui.label(
                                                RichText::new(file_name).size(12.0).color(t.ink),
                                            );
                                            ui.label(
                                                RichText::new(format!(
                                                    "{}x{}",
                                                    image.size.x, image.size.y
                                                ))
                                                .size(11.0)
                                                .color(t.muted),
                                            );
                                        });
                                        ui.with_layout(
                                            Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                let button = egui::Button::new(Icon::Close.rich(
                                                    ui.ctx(),
                                                    12.0,
                                                    t.muted,
                                                ))
                                                .fill(Color32::TRANSPARENT)
                                                .stroke(egui::Stroke::NONE);
                                                if ui
                                                    .add(button)
                                                    .on_hover_text("Remove image")
                                                    .clicked()
                                                {
                                                    remove_index = Some(index);
                                                }
                                            },
                                        );
                                    });
                                });
                            ui.add_space(6.0);
                        }
                    });
            }
        });

    if add_clicked {
        dialogs.request_new_collection_image(tileset.id);
    }
    if let Some(index) = remove_index {
        app.execute_command(Box::new(RemoveTilesetImageCommand::new(tileset.id, index)));
    }
}
