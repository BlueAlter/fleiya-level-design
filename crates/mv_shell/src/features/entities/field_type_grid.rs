//! Symmetric `+ SINGLE VALUE` & `+ ARRAY` buttons with LDtk's 11-type colored grid popup.

use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

use egui::load::Bytes;
use egui::{
    vec2, Color32, CornerRadius, CursorIcon, Image, ImageSource, Layout, Popup, PopupCloseBehavior,
    RichText, Sense, Stroke, StrokeKind, Ui,
};
use mv_canvas::theme::{self, Tokens};
use mv_core::defs::EnumDef;
use mv_core::fields::FieldType;
use mv_core::id::EnumDefId;

use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::card_grid::{card_grid, CardGridStyle, CardVisual, GridCard};
use crate::shared::ui::search_picker::{
    search_picker_contents, PickerChoice, PickerItem, SearchPickerConfig, SearchPickerState,
};
use crate::shared::ui::workspace_metrics::CONTROL_HEIGHT_COMPACT;

#[derive(Clone, Copy)]
enum TypeCardKind {
    Int,
    Float,
    Bool,
    String,
    Multilines,
    Color,
    Enum,
    FilePath,
    Tile,
    EntityRef,
    Point,
}

/// Returns the LDtk semantic badge/card color for a base [`FieldType`].
pub fn field_type_color(base: &FieldType) -> Color32 {
    match base {
        FieldType::Int | FieldType::Float => Color32::from_rgb(55, 135, 155),
        FieldType::Bool => Color32::from_rgb(138, 92, 148),
        FieldType::String | FieldType::Multilines => Color32::from_rgb(162, 82, 46),
        FieldType::Color | FieldType::Tile => Color32::from_rgb(108, 154, 62),
        FieldType::Enum(_) => Color32::from_rgb(164, 54, 54),
        FieldType::FilePath | FieldType::EntityRef | FieldType::Point | FieldType::Array(_) => {
            Color32::from_rgb(84, 92, 152)
        }
    }
}

const TYPE_CARDS: [GridCard<TypeCardKind>; 11] = [
    GridCard {
        title: "Integer",
        visual: CardVisual::Glyph("123"),
        hint: "Integer number",
        color: Color32::from_rgb(55, 135, 155),
        key: TypeCardKind::Int,
    },
    GridCard {
        title: "Float",
        visual: CardVisual::Glyph("1.0"),
        hint: "Floating-point number",
        color: Color32::from_rgb(55, 135, 155),
        key: TypeCardKind::Float,
    },
    GridCard {
        title: "Boolean",
        visual: CardVisual::Glyph("✓"),
        hint: "True / False flag",
        color: Color32::from_rgb(138, 92, 148),
        key: TypeCardKind::Bool,
    },
    GridCard {
        title: "String",
        visual: CardVisual::Glyph("\"Ab\""),
        hint: "Single-line text",
        color: Color32::from_rgb(162, 82, 46),
        key: TypeCardKind::String,
    },
    GridCard {
        title: "Multilines",
        visual: CardVisual::Glyph("\"Ab\\n\""),
        hint: "Multi-line text block",
        color: Color32::from_rgb(162, 82, 46),
        key: TypeCardKind::Multilines,
    },
    GridCard {
        title: "Color",
        visual: CardVisual::Glyph("Col"),
        hint: "RGBA color value",
        color: Color32::from_rgb(108, 154, 62),
        key: TypeCardKind::Color,
    },
    GridCard {
        title: "Enum",
        visual: CardVisual::Glyph("Enu"),
        hint: "Value from an Enum definition",
        color: Color32::from_rgb(164, 54, 54),
        key: TypeCardKind::Enum,
    },
    GridCard {
        title: "File path",
        visual: CardVisual::Glyph("*.*"),
        hint: "Relative file path",
        color: Color32::from_rgb(84, 92, 152),
        key: TypeCardKind::FilePath,
    },
    GridCard {
        title: "Tile",
        visual: CardVisual::Glyph("Tile"),
        hint: "Tileset tile rectangle",
        color: Color32::from_rgb(108, 154, 62),
        key: TypeCardKind::Tile,
    },
    GridCard {
        title: "Entity ref",
        visual: CardVisual::Glyph("Ent"),
        hint: "Reference to another entity instance",
        color: Color32::from_rgb(84, 92, 152),
        key: TypeCardKind::EntityRef,
    },
    GridCard {
        title: "Point",
        visual: CardVisual::Glyph("X,Y"),
        hint: "Grid coordinate point",
        color: Color32::from_rgb(84, 92, 152),
        key: TypeCardKind::Point,
    },
];

/// Renders symmetric equal-width `+ SINGLE VALUE` and `+ ARRAY` buttons that open
/// LDtk's 5-column colored type grid picker popup.
pub fn render_add_field_buttons(
    ui: &mut Ui,
    app: &ShellApp,
    t: &Tokens,
    left_w: f32,
    entity_id: mv_core::id::EntityDefId,
) -> Option<FieldType> {
    render_add_field_buttons_for_enums(
        ui,
        &app.project.defs.enums,
        t,
        left_w,
        ("entity_add", entity_id),
        true,
        true,
    )
}

/// Shared `+ SINGLE VALUE` and `+ ARRAY` colored type-grid popup trigger for Entities and Tileset Custom Data.
pub(crate) fn render_add_field_buttons_for_enums(
    ui: &mut Ui,
    enums: &[EnumDef],
    t: &Tokens,
    left_w: f32,
    salt: impl std::hash::Hash + Copy + std::fmt::Debug,
    show_back: bool,
    allow_entity_ref: bool,
) -> Option<FieldType> {
    let mut picked: Option<FieldType> = None;
    let gap = 6.0;
    let btn_w = ((left_w - gap) * 0.5).max(80.0);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        if let Some(ft) = render_grid_trigger(
            ui,
            enums,
            t,
            ("add_single", salt),
            "+ SINGLE VALUE",
            "Add a field that contains a single value.",
            false,
            btn_w,
            show_back,
            allow_entity_ref,
        ) {
            picked = Some(ft);
        }
        if let Some(ft) = render_grid_trigger(
            ui,
            enums,
            t,
            ("add_array", salt),
            "+ ARRAY",
            "Add a field that contains an array of multiple values.",
            true,
            btn_w,
            show_back,
            allow_entity_ref,
        ) {
            picked = Some(ft);
        }
    });

    picked
}

fn single_value_svg_icon() -> ImageSource<'static> {
    static BYTES: OnceLock<Arc<[u8]>> = OnceLock::new();
    let bytes = BYTES.get_or_init(|| {
        let raw = include_str!("../../../../../assets/Icons/Single-Value.svg")
            .replace("#000000", "#ffffff")
            .replace("#000;", "#fff;")
            .replace("#000}", "#fff}");
        Arc::from(raw.into_bytes().into_boxed_slice())
    });
    ImageSource::Bytes {
        uri: Cow::Borrowed("bytes://entities/Single-Value.svg"),
        bytes: Bytes::Shared(Arc::clone(bytes)),
    }
}

fn array_value_svg_icon() -> ImageSource<'static> {
    static BYTES: OnceLock<Arc<[u8]>> = OnceLock::new();
    let bytes = BYTES.get_or_init(|| {
        let raw = include_str!("../../../../../assets/Icons/Array-Value.svg")
            .replace("#000000", "#ffffff")
            .replace("#000;", "#fff;")
            .replace("#000}", "#fff}");
        Arc::from(raw.into_bytes().into_boxed_slice())
    });
    ImageSource::Bytes {
        uri: Cow::Borrowed("bytes://entities/Array-Value.svg"),
        bytes: Bytes::Shared(Arc::clone(bytes)),
    }
}

#[allow(clippy::too_many_arguments)]
fn render_grid_trigger(
    ui: &mut Ui,
    enums: &[EnumDef],
    t: &Tokens,
    salt: impl egui::AsId,
    label: &str,
    tooltip: &str,
    wrap_array: bool,
    width: f32,
    show_back: bool,
    allow_entity_ref: bool,
) -> Option<FieldType> {
    let btn_id = ui.make_persistent_id(salt);
    let popup_id = btn_id.with("type_grid_popup");

    let (rect, mut resp) =
        ui.allocate_exact_size(vec2(width, CONTROL_HEIGHT_COMPACT), Sense::click());
    resp = resp
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(tooltip);

    if ui.is_rect_visible(rect) {
        let is_open = Popup::is_id_open(ui.ctx(), popup_id);
        let fill = if is_open || resp.hovered() {
            theme::tint(t.accent, 0.85)
        } else {
            t.accent
        };
        let border = if is_open || resp.hovered() {
            Stroke::new(1.0, t.ink_strong)
        } else {
            t.hairline()
        };
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::ZERO, fill);
        p.rect_stroke(rect, CornerRadius::ZERO, border, StrokeKind::Inside);
        let icon_src = if wrap_array {
            array_value_svg_icon()
        } else {
            single_value_svg_icon()
        };
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::left_to_right(egui::Align::Center)),
        );
        child.add_space(8.0);
        child.add(
            Image::new(icon_src)
                .tint(t.invert_fg)
                .fit_to_exact_size(vec2(13.0, 13.0)),
        );
        child.add_space(4.0);
        child.add(
            egui::Label::new(RichText::new(label).size(11.0).strong().color(t.invert_fg))
                .selectable(false)
                .truncate(),
        );
    }

    let mut chosen: Option<FieldType> = None;

    Popup::from_toggle_button_response(&resp)
        .id(popup_id)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let (picked_type, close_popup) = render_type_grid_selector_for_enums(
                ui,
                enums,
                t,
                popup_id,
                None,
                true,
                show_back,
                allow_entity_ref,
            );
            if let Some(ft) = picked_type {
                chosen = Some(ft);
                Popup::close_id(ui.ctx(), popup_id);
            } else if close_popup {
                Popup::close_id(ui.ctx(), popup_id);
            }
        });

    if !Popup::is_id_open(ui.ctx(), popup_id) {
        clear_type_grid_selector_state(ui.ctx(), popup_id);
    }

    chosen.map(|ft| {
        if wrap_array {
            FieldType::Array(Box::new(ft))
        } else {
            ft
        }
    })
}

/// Resets transient Enum-substep state for a type-grid selector instance.
pub(crate) fn clear_type_grid_selector_state(ctx: &egui::Context, selector_id: egui::Id) {
    ctx.data_mut(|d| {
        d.insert_temp(selector_id.with("picking_enum"), false);
        d.insert_temp(selector_id.with("picking_enum_prev"), false);
    });
}

/// Renders the 11-type grid and Tileset-matching searchable Enum picker inside a popup/menu.
///
/// Returns `(chosen_base_type, should_close)`.
pub(crate) fn render_type_grid_selector(
    ui: &mut Ui,
    app: &ShellApp,
    t: &Tokens,
    selector_id: egui::Id,
    current_enum: Option<EnumDefId>,
    auto_single_enum: bool,
) -> (Option<FieldType>, bool) {
    render_type_grid_selector_for_enums(
        ui,
        &app.project.defs.enums,
        t,
        selector_id,
        current_enum,
        auto_single_enum,
        true,
        true,
    )
}

#[allow(clippy::too_many_arguments)]
fn render_type_grid_selector_for_enums(
    ui: &mut Ui,
    enums: &[EnumDef],
    t: &Tokens,
    selector_id: egui::Id,
    current_enum: Option<EnumDefId>,
    auto_single_enum: bool,
    show_back: bool,
    allow_entity_ref: bool,
) -> (Option<FieldType>, bool) {
    ui.set_min_width(CardGridStyle::FIELD_TYPES.grid_width());

    let enum_pick_id = selector_id.with("picking_enum");
    let enum_prev_id = selector_id.with("picking_enum_prev");
    let picking_enum = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(enum_pick_id).unwrap_or(false));
    let prev_picking = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(enum_prev_id).unwrap_or(false));
    let just_entered_enum = picking_enum && !prev_picking;
    ui.ctx()
        .data_mut(|d| d.insert_temp(enum_prev_id, picking_enum));

    let mut chosen: Option<FieldType> = None;
    let mut should_close = false;

    if picking_enum {
        ui.label(
            RichText::new("PICK ENUM DEFINITION")
                .size(11.0)
                .strong()
                .color(t.accent_ink),
        );
        ui.add_space(4.0);
        if enums.is_empty() {
            ui.label(
                RichText::new("No Enum defined yet. Create one in Enums Workspace.")
                    .size(11.5)
                    .color(t.warn),
            );
        } else if let Some(ed_id) = render_enum_search_picker_for_enums(
            ui,
            enums,
            selector_id.with("enum_search_picker"),
            current_enum,
            just_entered_enum,
        ) {
            chosen = Some(FieldType::Enum(ed_id));
            ui.ctx().data_mut(|d| {
                d.insert_temp(enum_pick_id, false);
                d.insert_temp(enum_prev_id, false);
            });
            should_close = true;
        }
        if show_back {
            ui.add_space(6.0);
            if ui.button("<- Back to types").clicked() {
                ui.ctx().data_mut(|d| d.insert_temp(enum_pick_id, false));
            }
        }
    } else {
        let cards = visible_type_cards(allow_entity_ref);
        if let Some(kind) = card_grid(ui, t, &cards, &CardGridStyle::FIELD_TYPES) {
            match kind {
                TypeCardKind::Int => chosen = Some(FieldType::Int),
                TypeCardKind::Float => chosen = Some(FieldType::Float),
                TypeCardKind::Bool => chosen = Some(FieldType::Bool),
                TypeCardKind::String => chosen = Some(FieldType::String),
                TypeCardKind::Multilines => chosen = Some(FieldType::Multilines),
                TypeCardKind::Color => chosen = Some(FieldType::Color),
                TypeCardKind::Enum => {
                    if auto_single_enum && enums.len() == 1 {
                        chosen = Some(FieldType::Enum(enums[0].id));
                    } else if !show_back && enums.is_empty() {
                        chosen = Some(FieldType::Enum(EnumDefId(0)));
                    } else {
                        ui.ctx().data_mut(|d| d.insert_temp(enum_pick_id, true));
                    }
                }
                TypeCardKind::FilePath => chosen = Some(FieldType::FilePath),
                TypeCardKind::Tile => chosen = Some(FieldType::Tile),
                TypeCardKind::EntityRef => chosen = Some(FieldType::EntityRef),
                TypeCardKind::Point => chosen = Some(FieldType::Point),
            }
            if chosen.is_some() {
                should_close = true;
            }
        }
    }

    (chosen, should_close)
}

fn render_enum_search_picker_for_enums(
    ui: &mut Ui,
    enums: &[EnumDef],
    picker_id: egui::Id,
    current_enum: Option<EnumDefId>,
    just_opened: bool,
) -> Option<EnumDefId> {
    let items: Vec<PickerItem<EnumDefId>> = enums
        .iter()
        .map(|ed| PickerItem::new(ed.id, ed.name.clone()).with_groups(ed.tags.clone()))
        .collect();

    let state_id = picker_id.with("state");
    let mut picker_state: SearchPickerState = ui
        .ctx()
        .data_mut(|d| d.get_temp(state_id).unwrap_or_default());

    let mut cfg = SearchPickerConfig::new("Search enums...");
    cfg.width = ui.available_width().max(240.0);
    cfg.max_rows = 6;
    cfg.current = current_enum;

    let result =
        match search_picker_contents(ui, picker_id, &items, &mut picker_state, &cfg, just_opened) {
            Some(PickerChoice::Item(id)) => Some(id),
            _ => None,
        };
    ui.ctx().data_mut(|d| d.insert_temp(state_id, picker_state));
    result
}

fn visible_type_cards(allow_entity_ref: bool) -> Vec<GridCard<TypeCardKind>> {
    TYPE_CARDS
        .iter()
        .copied()
        .filter(|spec| allow_entity_ref || !matches!(spec.key, TypeCardKind::EntityRef))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entity_ref_type_card_only_shown_for_entity_fields() {
        assert_eq!(visible_type_cards(true).len(), TYPE_CARDS.len());
        assert!(visible_type_cards(true)
            .iter()
            .any(|spec| matches!(spec.key, TypeCardKind::EntityRef)));

        let restricted = visible_type_cards(false);
        assert_eq!(restricted.len(), TYPE_CARDS.len() - 1);
        assert!(restricted
            .iter()
            .all(|spec| !matches!(spec.key, TypeCardKind::EntityRef)));
    }
}
