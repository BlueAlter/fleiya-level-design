//! Floating Layer Definitions window (read-only).
//!
//! Layer definitions are created and edited in the Layers workspace. This
//! compatibility window only inspects the definitions the editor consumes.

use egui::{Frame, Id, Margin, RichText, ScrollArea, Stroke, Ui};
use lc_canvas::icons::Icon;
use lc_canvas::theme::{self, Tokens};
use lc_canvas::widgets::{hline, hud};
use lc_core::layer::LayerKind;

use crate::features::editor::shell_app::ShellApp;

/// Renders the floating Layers window if open.
pub fn render_layer_window(app: &mut ShellApp, ctx: &egui::Context) {
    if !app.show_layer_window {
        return;
    }

    let mut open = app.show_layer_window;
    let t = Tokens::get(ctx);

    egui::Window::new("Layer Definitions")
        .id(Id::new("floating_layer_definitions_window"))
        .open(&mut open)
        .default_size([500.0, 520.0])
        .min_size([380.0, 340.0])
        .resizable(true)
        .collapsible(true)
        .show(ctx, |ui| {
            render_layer_window_contents(app, ui, &t);
        });

    app.show_layer_window = open;
}

fn render_layer_window_contents(app: &mut ShellApp, ui: &mut Ui, t: &Tokens) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(Icon::Layer.glyph()).color(t.accent_ink));
        ui.label(
            RichText::new("LAYERS")
                .font(egui::FontId::new(
                    theme::HUD_SIZE,
                    theme::mono_bold_for(ui.ctx()),
                ))
                .color(t.ink_strong),
        );
    });

    hline(ui);

    if app.project.defs.layers.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(20.0);
            ui.label(RichText::new("No layer definitions in project.").color(t.muted));
            ui.label(
                RichText::new("Create layer definitions in the Layers workspace.").color(t.faint),
            );
        });
        return;
    }

    let layers = app.project.defs.layers.clone();

    if app.selected_layer_def.is_none()
        || !layers.iter().any(|l| Some(l.id) == app.selected_layer_def)
    {
        app.selected_layer_def = layers.first().map(|l| l.id);
    }

    ui.columns(2, |columns| {
        // Left column: Layers list
        ScrollArea::vertical().show(&mut columns[0], |ui| {
            for l in &layers {
                let is_selected = app.selected_layer_def == Some(l.id);

                let item_frame = Frame::new()
                    .fill(if is_selected { t.sunken } else { t.panel })
                    .stroke(if is_selected {
                        Stroke::new(1.0, t.accent)
                    } else {
                        t.hairline()
                    })
                    .inner_margin(Margin::symmetric(6, 4));

                item_frame.show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let icon_str = match l.kind {
                            LayerKind::Tiles => Icon::Tiles.glyph(),
                            LayerKind::IntGrid => Icon::IntGrid.glyph(),
                            LayerKind::Entities => Icon::Entity.glyph(),
                            LayerKind::Auto => Icon::AutoLayer.glyph(),
                        };
                        ui.label(RichText::new(icon_str).color(t.accent_ink));
                        let resp = ui.selectable_label(is_selected, &l.name);
                        if resp.clicked() {
                            app.selected_layer_def = Some(l.id);
                        }
                    });
                });
                ui.add_space(2.0);
            }
        });

        // Right column: Selected layer details (read-only)
        if let Some(selected_id) = app.selected_layer_def {
            if let Some(l) = layers.iter().find(|l| l.id == selected_id) {
                let ui = &mut columns[1];

                ScrollArea::vertical().show(ui, |ui| {
                    hud(ui, "LAYER NAME", t.faint);
                    ui.label(RichText::new(&l.name).strong().color(t.ink_strong));
                    ui.add_space(6.0);

                    hud(ui, "GRID SIZE (PX)", t.faint);
                    ui.label(
                        RichText::new(format!("{} x {}", l.grid_size.x, l.grid_size.y))
                            .color(t.ink_strong),
                    );
                    ui.add_space(6.0);

                    hud(ui, "LAYER KIND", t.faint);
                    ui.label(RichText::new(format!("{:?}", l.kind)).color(t.ink_strong));
                    ui.add_space(6.0);

                    if l.kind == LayerKind::Tiles || l.kind == LayerKind::Auto {
                        hud(ui, "BOUND TILESET", t.faint);
                        let tileset_name = l
                            .tileset_id
                            .and_then(|id| app.project.defs.tileset(id))
                            .map(|ts| ts.name.as_str())
                            .unwrap_or("None");
                        ui.label(RichText::new(tileset_name).color(t.ink_strong));
                        ui.add_space(6.0);
                    }

                    ui.add_space(12.0);
                    ui.label(
                        RichText::new("Edit this definition in the Layers workspace.")
                            .color(t.faint),
                    );
                });
            }
        }
    });
}
