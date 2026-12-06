//! Shared Markdown document page for DOCUMENT tabs.
//!
//! Long-form documentation lives in `assets/localization/<lang>/docs/...` and is
//! registered as a catalog by its domain (see `lc_ui_api::i18n`). This module
//! owns the view state and the list layout shared by every document tab; the
//! domain only chooses the topic/page and the scroll id.
//!
//! `egui_commonmark` sizes list marker slots from the body text height while
//! the app theme reserves `spacing.interact_size.y` (28 px) per row, which puts
//! the marker ~6 px above its text line. Scoping the interact size to the body
//! height fixes the alignment; markers (and bold text) take their color from
//! `visuals.widgets.active`, set to the accent here. Both overrides live in
//! this scope, so the global theme is never touched.

use std::sync::{Arc, Mutex};

use egui::{FontId, ScrollArea, TextStyle, Ui};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use lc_canvas::theme::Tokens;

use super::markdown_table::{render_markdown_table, split_markdown_tables, DocBlock};

/// Markdown cache of a DOCUMENT sub-tab (view state, never in `Project`).
pub type DocumentCache = Arc<Mutex<CommonMarkCache>>;

/// Creates an empty cache for a new document tab.
pub fn new_document_cache() -> DocumentCache {
    Arc::new(Mutex::new(CommonMarkCache::default()))
}

/// Applies the DOCUMENT-only list layout before Markdown is rendered.
fn apply_document_list_layout(ui: &mut Ui, t: &Tokens) {
    let body = ui.text_style_height(&TextStyle::Body);
    ui.spacing_mut().interact_size.y = body;
    ui.visuals_mut().widgets.active.fg_stroke.color = t.accent;
}

/// Renders `markdown` with the DOCUMENT list layout (Body-height rows, accent
/// markers).
///
/// Exposed so the list-alignment regression test can render a controlled
/// document without duplicating the scope setup.
pub fn render_markdown_document(
    ui: &mut Ui,
    t: &Tokens,
    cache: &mut CommonMarkCache,
    markdown: &str,
) {
    let blocks = split_markdown_tables(markdown);
    let has_table = blocks.iter().any(|b| matches!(b, DocBlock::Table(_)));
    if !has_table {
        ui.scope(|ui| {
            apply_document_list_layout(ui, t);
            CommonMarkViewer::new().show(ui, cache, markdown);
        });
        return;
    }

    ui.vertical(|ui| {
        for block in blocks {
            match block {
                DocBlock::Markdown(slice) => {
                    ui.scope(|ui| {
                        apply_document_list_layout(ui, t);
                        CommonMarkViewer::new().show(ui, cache, slice);
                    });
                }
                DocBlock::Table(table) => {
                    ui.add_space(6.0);
                    render_markdown_table(ui, t, &table);
                    ui.add_space(8.0);
                }
            }
        }
    });
}

/// Renders one documentation page in the shared DOCUMENT layout.
///
/// The page gets theme text styles, its own vertical [`ScrollArea`] and the
/// list-marker fix. `id_salt` distinguishes the scroll state of several document
/// tabs, and `scroll` stores the offset between frames (view state, never
/// project data).
pub fn render_document_page(
    ui: &mut Ui,
    t: &Tokens,
    cache: &DocumentCache,
    scroll: &mut f32,
    id_salt: &str,
    markdown: &str,
) {
    let mut style = ui.style().as_ref().clone();
    style.visuals.override_text_color = Some(t.ink);
    style.visuals.hyperlink_color = t.accent;
    style.visuals.widgets.noninteractive.fg_stroke.color = t.ink_strong;
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::proportional(18.0));
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(12.5));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(12.0));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(11.0));

    ui.scope(|ui| {
        ui.set_style(style);
        let output = ScrollArea::vertical()
            .id_salt(id_salt)
            .auto_shrink([false, false])
            .vertical_scroll_offset(*scroll)
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
            .show(ui, |ui| {
                let mut cache = match cache.lock() {
                    Ok(guard) => guard,
                    Err(poisoned) => poisoned.into_inner(),
                };
                render_markdown_document(ui, t, &mut cache, markdown);
            });
        *scroll = output.state.offset.y;
    });
}

/// Renders a compact `? Documentation` button that opens a modal dialog showing
/// the given Markdown document when `DocumentationDisplayMode::Dialog` is active.
pub fn render_documentation_dialog_button(
    ui: &mut Ui,
    t: &Tokens,
    cache: &DocumentCache,
    scroll: &mut f32,
    id_salt: &str,
    title: &str,
    markdown: &str,
) {
    let open_id = egui::Id::new(id_salt).with("doc_dialog_open");
    let mut is_open = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(open_id).unwrap_or(false));

    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if lc_canvas::widgets::button(
                ui,
                "? Documentation",
                lc_canvas::widgets::ButtonKind::Secondary,
                true,
            )
            .clicked()
            {
                is_open = true;
                ui.ctx().request_repaint();
            }
        });
    });
    ui.add_space(10.0);

    if is_open {
        let mut open = true;
        egui::Window::new(title)
            .id(egui::Id::new(id_salt).with("doc_dialog_window"))
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ui.ctx().content_rect().center())
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size([620.0, 480.0])
            .show(ui.ctx(), |ui| {
                render_document_page(ui, t, cache, scroll, id_salt, markdown);
            });
        is_open = open;
    }

    ui.ctx().data_mut(|d| d.insert_temp(open_id, is_open));
}
