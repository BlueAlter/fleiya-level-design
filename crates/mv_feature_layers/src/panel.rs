//! Dockable panel listing the level's layers with the same visual items as the
//! Layers workspace: kind icon and name only, plus a visibility toggle.
//!
//! Definition management (create, edit, reorder, delete) stays in the Layers
//! workspace; this panel only selects layers and toggles their visibility.

use egui::emath::GuiRounding;
use egui::load::TexturePoll;
use egui::{
    vec2, Align, CornerRadius, FontId, Frame, Id, Layout, Margin, Pos2, Rect, RichText, ScrollArea,
    Sense, Stroke, StrokeKind, TextEdit, Ui,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::{self, Tokens};
use mv_canvas::widgets::{collapsible_group, hline};
use mv_core::command::{Command, DocKind};
use mv_core::defs::LayerDef;
use mv_core::layer::LayerKind;
use mv_ui_api::context::EditorCtx;
use mv_ui_api::events::EditorEvent;
use mv_ui_api::view::{PanelId, PanelView};

use crate::commands::ToggleLayerVisibilityCommand;
use crate::kind_icons::{layer_kind_color, layer_kind_svg};

/// Deferred actions emitted during UI traversal to prevent borrow conflicts with `cx.project()`.
#[derive(Default)]
struct ActionQueue {
    commands: Vec<Box<dyn Command>>,
    events: Vec<EditorEvent>,
}

impl ActionQueue {
    fn exec(&mut self, cmd: impl Command + 'static) {
        self.commands.push(Box::new(cmd));
    }

    fn emit(&mut self, event: EditorEvent) {
        self.events.push(event);
    }
}

/// Dockable panel view for inspecting and selecting the layers of a level.
#[derive(Default)]
pub struct LayersPanel {
    search_query: String,
}

impl LayersPanel {
    /// Identifier constant for the Layers dockable panel.
    pub const PANEL_ID: &'static str = "layers";

    /// Creates a new `LayersPanel`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl PanelView for LayersPanel {
    fn id(&self) -> PanelId {
        PanelId::new(Self::PANEL_ID)
    }

    fn title(&self) -> &str {
        "Layers"
    }

    fn ui(&mut self, ui: &mut Ui, cx: &mut EditorCtx) {
        let t = Tokens::get(ui.ctx());
        if cx.active_world_mode().is_some() {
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
        let project = cx.project();
        // The active document is the reliable level source right after project load;
        // `active_level` is normally set when a level tab is opened.
        let active_level_id = cx.active_level().or_else(|| match cx.active_document() {
            Some(DocKind::Level(id)) => Some(id),
            _ => None,
        });
        let level_opt = active_level_id.and_then(|lid| project.level(lid));
        let active_layer_id = cx.active_layer();
        let mut actions = ActionQueue::default();

        let active_world = active_level_id
            .and_then(|lid| project.level_and_world(lid))
            .map(|(w, _)| w);

        // Layer defs from project (filtered by active world's layer tag filter, and excluding hide_in_list)
        let all_layer_defs: Vec<LayerDef> = project
            .defs
            .layers
            .iter()
            .filter(|def| !def.hide_in_list)
            .filter(|def| active_world.is_none_or(|w| w.layer_matches(def)))
            .cloned()
            .collect();
        let total_count = all_layer_defs.len();
        let has_project_layers = !project.defs.layers.is_empty();

        // Single header: icon + title + count.
        ui.horizontal(|ui| {
            ui.label(Icon::Layer.rich(ui.ctx(), 14.0, t.accent_ink));
            ui.label(
                RichText::new("LAYERS")
                    .font(FontId::new(theme::HUD_SIZE, theme::mono_bold_for(ui.ctx())))
                    .color(t.ink_strong),
            );
            ui.label(
                RichText::new(format!("{total_count}"))
                    .font(FontId::new(theme::HUD_SIZE, theme::mono_for(ui.ctx())))
                    .color(t.muted),
            );
        });

        hline(ui);

        // Search input.
        ui.horizontal(|ui| {
            ui.label(Icon::Search.rich(ui.ctx(), 12.0, t.faint));
            ui.add(
                TextEdit::singleline(&mut self.search_query)
                    .hint_text("Search layers...")
                    .desired_width(f32::INFINITY),
            );
        });

        ui.add_space(4.0);

        let query = self.search_query.trim().to_lowercase();
        let filtered_layers: Vec<LayerDef> = all_layer_defs
            .into_iter()
            .filter(|def| query.is_empty() || def.name.to_lowercase().contains(&query))
            .collect();

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if filtered_layers.is_empty() {
                    ui.vertical_centered(|ui| {
                        ui.add_space(20.0);
                        if !has_project_layers {
                            ui.label(RichText::new("No layers in project.").color(t.muted));
                            ui.label(
                                RichText::new("Create layer definitions in the Layers workspace.")
                                    .color(t.faint),
                            );
                        } else if query.is_empty() {
                            ui.label(
                                RichText::new("No layers available for this world.").color(t.muted),
                            );
                        } else {
                            ui.label(RichText::new("No layers match the search.").color(t.muted));
                        }
                    });
                    return;
                }

                let mut ui_tags: Vec<String> = Vec::new();
                for def in &filtered_layers {
                    for tag in &def.ui_tags {
                        if !ui_tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                            ui_tags.push(tag.clone());
                        }
                    }
                }

                if ui_tags.is_empty() {
                    for def in &filtered_layers {
                        render_layer_card(
                            ui,
                            &t,
                            def,
                            active_layer_id,
                            level_opt,
                            "",
                            &mut actions,
                        );
                    }
                } else {
                    for def in filtered_layers.iter().filter(|d| d.ui_tags.is_empty()) {
                        render_layer_card(
                            ui,
                            &t,
                            def,
                            active_layer_id,
                            level_opt,
                            "__untagged__",
                            &mut actions,
                        );
                    }
                    for tag in &ui_tags {
                        let group_layers: Vec<&LayerDef> = filtered_layers
                            .iter()
                            .filter(|d| d.ui_tags.iter().any(|t| t.eq_ignore_ascii_case(tag)))
                            .collect();
                        if group_layers.is_empty() {
                            continue;
                        }
                        collapsible_group(
                            ui,
                            &t,
                            Id::new(("layers_panel_ui_tag", tag.to_lowercase())),
                            tag,
                            group_layers.len(),
                            Some(t.accent),
                            |ui| {
                                for def in group_layers {
                                    render_layer_card(
                                        ui,
                                        &t,
                                        def,
                                        active_layer_id,
                                        level_opt,
                                        tag,
                                        &mut actions,
                                    );
                                }
                            },
                        );
                        ui.add_space(6.0);
                    }
                }
            });

        // Apply deferred actions.
        for event in actions.events {
            cx.emit(event);
        }
        for cmd in actions.commands {
            cx.exec_boxed(cmd);
        }
    }
}

fn render_layer_card(
    ui: &mut Ui,
    t: &Tokens,
    def: &LayerDef,
    active_layer_id: Option<mv_core::id::LayerDefId>,
    level_opt: Option<&mv_core::level::Level>,
    group_salt: &str,
    actions: &mut ActionQueue,
) {
    let is_selected = active_layer_id == Some(def.id);
    let is_visible = level_opt
        .and_then(|lvl| lvl.layers.iter().find(|l| l.def_id == def.id))
        .map(|l| l.visible)
        .unwrap_or(true);

    let card_frame = Frame::new()
        .fill(if is_selected { t.sunken } else { t.panel })
        .stroke(if is_selected {
            Stroke::new(1.5, t.accent)
        } else {
            t.hairline()
        })
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(10, 6));

    let mut toggle_visibility = false;
    let mut eye_rect = None;
    let card_resp = card_frame
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                render_kind_icon(ui, t, def.kind, !is_visible);

                let text_color = if !is_visible {
                    t.faint
                } else if is_selected {
                    t.ink_strong
                } else {
                    t.ink
                };
                ui.add(
                    egui::Label::new(RichText::new(&def.name).strong().color(text_color))
                        .truncate()
                        .selectable(false),
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (icon, tooltip, color) = if is_visible {
                        (Icon::Eye, "Hide layer", t.muted)
                    } else {
                        (Icon::EyeOff, "Show layer", t.faint)
                    };
                    let button = egui::Button::new(icon.rich(ui.ctx(), 14.0, color)).frame(false);
                    let can_toggle = level_opt.is_some();
                    let resp = ui.add_enabled(can_toggle, button);
                    let resp = if can_toggle {
                        resp.on_hover_text(tooltip)
                    } else {
                        resp.on_disabled_hover_text("Open a level to toggle visibility")
                    };
                    eye_rect = Some(resp.rect);
                    if resp.clicked() {
                        toggle_visibility = true;
                    }
                });
            });
        })
        .response;

    if toggle_visibility {
        if let Some(lvl) = level_opt {
            actions.exec(ToggleLayerVisibilityCommand::new(lvl.id, def.id));
        }
    } else {
        // Register the row click area *excluding* the eye button so the
        // toggle keeps receiving its own clicks (a full-card overlap
        // would sit on top of the button and swallow them).
        let click_max_x = eye_rect.map_or(card_resp.rect.max.x, |r| {
            (r.left() - 4.0).max(card_resp.rect.min.x)
        });
        let click_rect = Rect::from_min_max(
            card_resp.rect.min,
            Pos2::new(click_max_x, card_resp.rect.max.y),
        );
        let row_resp = ui.interact(
            click_rect,
            ui.id().with(("layer_row", group_salt, def.id)),
            Sense::click(),
        );
        if row_resp.clicked() {
            actions.emit(EditorEvent::SetActiveLayer(Some(def.id)));
        }
        if row_resp.double_clicked() {
            actions.emit(EditorEvent::OpenDocument(DocKind::LayerDef(def.id)));
        }
    }

    ui.add_space(5.0);
}

/// Paints the same 22x22 SVG kind icon used by the Layers workspace list.
fn render_kind_icon(ui: &mut Ui, t: &Tokens, kind: LayerKind, dimmed: bool) {
    let (icon_rect, _) = ui.allocate_exact_size(vec2(22.0, 22.0), Sense::hover());
    if !ui.is_rect_visible(icon_rect) {
        return;
    }

    // Snap the painted rect to physical pixels. A selected card uses a 1.5px
    // stroke instead of a hairline, which offsets its content by half a point;
    // sampling the SVG texture at that fractional position with bilinear
    // filtering is what makes the icon look blurry only when selected.
    let ppp = ui.ctx().pixels_per_point();
    let icon_rect = icon_rect.round_to_pixels(ppp);

    let mut color = layer_kind_color(kind);
    if dimmed {
        color = color.gamma_multiply(0.45);
    }

    let p = ui.painter();
    p.rect_filled(icon_rect, CornerRadius::ZERO, t.sunken);

    let svg_rect = icon_rect.shrink(3.0).round_to_pixels(ppp);
    if let Ok(TexturePoll::Ready { texture }) =
        egui::Image::new(layer_kind_svg(kind)).load_for_size(ui.ctx(), svg_rect.size())
    {
        p.image(
            texture.id,
            svg_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            color,
        );
    }

    p.rect_stroke(
        icon_rect,
        CornerRadius::ZERO,
        Stroke::new(1.0, color),
        StrokeKind::Inside,
    );
}
