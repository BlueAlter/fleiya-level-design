//! Reusable field value editors.
//!
//! These editors are plain functions that mutate a scratch [`FieldValue`] and
//! report what happened. Callers decide which command to execute, so the same
//! code serves the entity definition tab and the floating inspector.

use egui::{
    vec2, Color32, ComboBox, CornerRadius, DragValue, Response, RichText, Stroke, TextEdit, Ui,
};
use mv_canvas::icons::Icon;
use mv_canvas::theme::{form_text_edit, Tokens, FORM_CONTROL_H};
use mv_core::defs::{EnumDef, TilesetDef};
use mv_core::fields::{FieldDef, FieldType, FieldValue, TextLanguageMode};
use mv_core::id::{EntityDefId, EntityId, EnumDefId};
use mv_core::layer::LayerData;
use mv_core::project::Project;
use mv_ui_api::assets::AssetService;

use crate::field_defs::default_field_value;
use crate::tile_paint::paint_entity_tile;

/// One selectable entity reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityChoice {
    /// Referenced entity instance.
    pub id: EntityId,
    /// Human-readable label, e.g. `Player #3`.
    pub label: String,
}

/// Ambient data a field editor needs but does not own.
#[derive(Clone, Copy)]
pub struct FieldEditorContext<'a> {
    /// Enum definitions available to `Enum` fields.
    pub enum_defs: &'a [EnumDef],
    /// Entity instances available to `EntityRef` fields.
    pub entities: &'a [EntityChoice],
    /// Preferred width for text inputs.
    pub width: f32,
    /// Optional numeric lower bound.
    pub min: Option<f64>,
    /// Optional numeric upper bound.
    pub max: Option<f64>,
    /// Optional minimum array length.
    pub array_min_length: Option<u32>,
    /// Optional maximum array length.
    pub array_max_length: Option<u32>,
    /// Whether canvas `Pick` buttons (`Point` / `EntityRef`) are enabled.
    pub can_pick_canvas: bool,
    /// Whether this field allows `Null` (LDtk "Is optional").
    pub can_be_null: bool,
    /// Whether single-point pick mode is currently active for this field.
    pub is_pick_active: bool,
    /// Whether array-point `+` add mode is currently active for this field.
    pub is_add_mode_active: bool,
    /// Whether the browse button for `FilePath` inputs is enabled.
    pub can_browse_file: bool,
    /// Language mode hint for `Multilines`.
    pub text_language_mode: Option<TextLanguageMode>,
    /// Optional prefix for numeric fields.
    pub prefix: Option<&'a str>,
    /// Optional suffix for numeric fields.
    pub suffix: Option<&'a str>,
    /// Optional regex hint for `String` fields.
    pub regex: Option<&'a str>,
    /// Project tilesets for `Tile` thumbnails.
    pub tilesets: &'a [TilesetDef],
    /// Asset service for `Tile` thumbnails.
    pub assets: Option<&'a dyn AssetService>,
}

impl<'a> FieldEditorContext<'a> {
    /// Creates a context with the default input width.
    pub fn new(enum_defs: &'a [EnumDef], entities: &'a [EntityChoice]) -> Self {
        Self {
            enum_defs,
            entities,
            width: 150.0,
            min: None,
            max: None,
            array_min_length: None,
            array_max_length: None,
            can_pick_canvas: false,
            can_be_null: false,
            is_pick_active: false,
            is_add_mode_active: false,
            can_browse_file: true,
            text_language_mode: None,
            prefix: None,
            suffix: None,
            regex: None,
            tilesets: &[],
            assets: None,
        }
    }

    /// Attaches constraints and display hints from a [`FieldDef`].
    pub fn with_field_def(mut self, field: &'a FieldDef) -> Self {
        self.min = field.min;
        self.max = field.max;
        self.array_min_length = field.array_min_length;
        self.array_max_length = field.array_max_length;
        self.can_be_null = field.can_be_null;
        self.text_language_mode = field.text_language_mode;
        self.prefix = field.editor_text_prefix.as_deref();
        self.suffix = field.editor_text_suffix.as_deref();
        self.regex = field.regex.as_deref();
        self
    }

    /// Enables or disables the browse button for `FilePath` inputs.
    pub fn with_file_browsing(mut self, enabled: bool) -> Self {
        self.can_browse_file = enabled;
        self
    }

    /// Enables canvas `Pick` buttons and `Tile` thumbnail rendering.
    pub fn with_canvas_services(
        mut self,
        can_pick_canvas: bool,
        tilesets: &'a [TilesetDef],
        assets: &'a dyn AssetService,
    ) -> Self {
        self.can_pick_canvas = can_pick_canvas;
        self.tilesets = tilesets;
        self.assets = Some(assets);
        self
    }
}

/// What happened while an editor was drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FieldEditorResponse {
    /// The value changed and should be committed.
    pub changed: bool,
    /// A widget in the editor has keyboard focus right now.
    pub has_focus: bool,
    /// A widget in the editor gained keyboard focus this frame.
    pub gained_focus: bool,
    /// A widget in the editor lost keyboard focus this frame.
    pub lost_focus: bool,
    /// A widget in the editor is being dragged right now.
    ///
    /// `DragValue` edits with the pointer and never takes keyboard focus, so
    /// this is the only signal that a numeric drag is still in progress.
    pub dragging: bool,
    /// User clicked `Pick` on a `Point` field (`None` = single, `Some(idx)` = array element).
    pub pick_point: Option<Option<usize>>,
    /// User toggled array `Point` `+` add mode on the canvas.
    pub toggle_add_point: bool,
    /// User clicked `Pick` on an `EntityRef` field (`None` = single, `Some(idx)` = array element).
    pub pick_entity_ref: Option<Option<usize>>,
    /// User clicked `Pick` on a `Tile` field (`None` = single, `Some(idx)` = array element).
    pub pick_tile: Option<Option<usize>>,
    /// User clicked `Browse` on a `FilePath` field (`None` = single, `Some(idx)` = array element).
    pub browse_file: Option<Option<usize>>,
    /// User clicked `Go` to select/reveal a referenced entity.
    pub jump_to_entity: Option<EntityId>,
}

impl FieldEditorResponse {
    fn observe(&mut self, response: &Response) {
        self.changed |= response.changed();
        self.has_focus |= response.has_focus();
        self.gained_focus |= response.gained_focus();
        self.lost_focus |= response.lost_focus();
        self.dragging |= response.dragged();
    }

    /// Whether the editor is in an active interaction that should keep a
    /// stroke id alive across frames without changes (typing pauses, drag
    /// pauses).
    pub fn keeps_stroke(&self) -> bool {
        self.has_focus || self.gained_focus || self.dragging
    }
}

/// Uniform 32px height button matching workspace & inspector form controls.
pub(crate) fn uniform_button(ui: &mut Ui, label: &str, min_w: f32, enabled: bool) -> Response {
    let t = Tokens::get(ui.ctx());
    ui.add_enabled(
        enabled,
        egui::Button::new(RichText::new(label).size(11.5).color(t.ink_strong))
            .fill(t.sunken)
            .stroke(egui::Stroke::new(1.0, t.line_strong))
            .corner_radius(CornerRadius::same(3))
            .min_size(vec2(min_w, FORM_CONTROL_H)),
    )
}

/// Draws an editor for `value` according to `field_type`.
pub fn field_value_editor(
    ui: &mut Ui,
    value: &mut FieldValue,
    field_type: &FieldType,
    ctx: &FieldEditorContext<'_>,
) -> FieldEditorResponse {
    let mut out = FieldEditorResponse::default();

    match field_type {
        FieldType::Int => {
            let mut current = match value {
                FieldValue::Int(v) => *v,
                _ => 0,
            };
            let min = ctx.min.map(|v| v.ceil() as i64).unwrap_or(i64::MIN);
            let max = ctx.max.map(|v| v.floor() as i64).unwrap_or(i64::MAX);
            let mut dv = DragValue::new(&mut current).speed(1.0).range(min..=max);
            if let Some(p) = ctx.prefix {
                dv = dv.prefix(p);
            }
            if let Some(s) = ctx.suffix {
                dv = dv.suffix(s);
            }
            let response = ui.add(dv);
            if response.changed() {
                *value = FieldValue::Int(current.clamp(min, max));
            }
            out.observe(&response);
        }
        FieldType::Float => {
            let mut current = match value {
                FieldValue::Float(v) => *v,
                _ => 0.0,
            };
            let min = ctx.min.unwrap_or(f64::NEG_INFINITY);
            let max = ctx.max.unwrap_or(f64::INFINITY);
            let mut dv = DragValue::new(&mut current).speed(0.05).range(min..=max);
            if let Some(p) = ctx.prefix {
                dv = dv.prefix(p);
            }
            if let Some(s) = ctx.suffix {
                dv = dv.suffix(s);
            }
            let response = ui.add(dv);
            if response.changed() {
                *value = FieldValue::Float(current.clamp(min, max));
            }
            out.observe(&response);
        }
        FieldType::Bool => {
            let mut current = match value {
                FieldValue::Bool(v) => *v,
                _ => false,
            };
            let response = ui.checkbox(&mut current, "");
            if response.changed() {
                *value = FieldValue::Bool(current);
            }
            out.observe(&response);
        }
        FieldType::String => {
            let mut current = match value {
                FieldValue::String(v) => v.clone(),
                _ => String::new(),
            };
            let w = ctx.width.min(ui.available_width()).max(32.0);
            let response = ui.add(form_text_edit(&mut current).desired_width(w));
            if response.changed() {
                *value = FieldValue::String(current);
            }
            out.observe(&response);
        }
        FieldType::Multilines => {
            let mut current = match value {
                FieldValue::Multilines(v) => v.clone(),
                FieldValue::String(v) => v.clone(),
                _ => String::new(),
            };
            let w = ctx.width.min(ui.available_width()).max(32.0);
            let response = ui.add(
                TextEdit::multiline(&mut current)
                    .desired_rows(3)
                    .desired_width(w),
            );
            if response.changed() {
                *value = FieldValue::Multilines(current);
            }
            out.observe(&response);
        }
        FieldType::FilePath => {
            let mut current = match value {
                FieldValue::FilePath(v) => v.clone(),
                FieldValue::String(v) => v.clone(),
                _ => String::new(),
            };
            ui.horizontal(|ui| {
                let w = if ctx.can_browse_file {
                    (ctx.width - 34.0).max(60.0)
                } else {
                    ctx.width
                };
                let response = ui.add(
                    form_text_edit(&mut current)
                        .hint_text("relative/path/to/file")
                        .min_size(vec2(0.0, 32.0))
                        .vertical_align(egui::Align::Center)
                        .margin(egui::Margin::symmetric(8, 6))
                        .desired_width(w),
                );
                if response.changed() {
                    *value = FieldValue::FilePath(current);
                }
                out.observe(&response);
                if ctx.can_browse_file
                    && uniform_button(ui, "...", 26.0, true)
                        .on_hover_text("Browse file")
                        .clicked()
                {
                    out.browse_file = Some(None);
                }
            });
        }
        FieldType::Tile => {
            let current = match value {
                FieldValue::Tile(rect) => *rect,
                _ => None,
            };
            let t = Tokens::get(ui.ctx());
            ui.horizontal(|ui| {
                if let (Some(r), Some(assets)) = (current, ctx.assets) {
                    if let Some(ts) = ctx.tilesets.iter().find(|ts| ts.id == r.tileset_id) {
                        if let Ok(tex) = assets.load_texture(ui.ctx(), &ts.path) {
                            let (thumb_rect, _) =
                                ui.allocate_exact_size(vec2(20.0, 20.0), egui::Sense::hover());
                            ui.painter()
                                .rect_filled(thumb_rect, CornerRadius::same(2), t.sunken);
                            paint_entity_tile(
                                ui.painter(),
                                &tex,
                                r,
                                thumb_rect,
                                mv_core::defs::TileRenderMode::FitInside,
                                [0; 4],
                                1.0,
                                1.0,
                                glam::Vec2::splat(0.5),
                            );
                        }
                    }
                }
                let btn_label = current
                    .map(|r| format!("{}x{}", r.w, r.h))
                    .unwrap_or_else(|| "Pick Tile".to_string());
                if uniform_button(ui, &btn_label, 58.0, true)
                    .on_hover_text("Pick tile from tileset")
                    .clicked()
                {
                    out.pick_tile = Some(None);
                }
                if current.is_some() && uniform_button(ui, "Clear", 42.0, true).clicked() {
                    *value = FieldValue::Tile(None);
                    out.changed = true;
                }
            });
        }
        FieldType::Color => {
            let mut current = match value {
                FieldValue::Color(v) => Color32::from_rgba_unmultiplied(v[0], v[1], v[2], v[3]),
                _ => Color32::WHITE,
            };
            ui.horizontal(|ui| {
                let response = ui.color_edit_button_srgba(&mut current);
                if response.changed() {
                    *value = FieldValue::Color(current.to_array());
                }
                out.observe(&response);
                ui.label(
                    RichText::new(format!(
                        "#{:02X}{:02X}{:02X}",
                        current.r(),
                        current.g(),
                        current.b()
                    ))
                    .size(10.5)
                    .monospace()
                    .color(Tokens::get(ui.ctx()).muted),
                );
            });
        }
        FieldType::Enum(enum_id) => {
            let mut current = match value {
                FieldValue::Enum(v) => v.clone(),
                _ => String::new(),
            };
            let mut picked = false;
            let enum_def = ctx.enum_defs.iter().find(|e| e.id == *enum_id);
            let avail_w = ctx.width.min(ui.available_width()).max(48.0);
            let has_badge = enum_def.and_then(|d| d.value(&current)).is_some();
            let combo_w = if has_badge {
                (avail_w - 22.0).max(40.0)
            } else {
                avail_w
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if let Some(def) = enum_def {
                    if let Some(val) = def.value(&current) {
                        paint_enum_value_badge(ui, ctx, val, 18.0);
                    }
                }
                let response = ComboBox::from_id_salt(ui.id().with(("enum_field_combo", *enum_id)))
                    .width(combo_w)
                    .truncate()
                    .selected_text(enum_label(ctx.enum_defs, *enum_id, &current))
                    .show_ui(ui, |ui| {
                        if let Some(def) = enum_def {
                            for option in &def.values {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    paint_enum_value_badge(ui, ctx, option, 16.0);
                                    if ui
                                        .selectable_value(
                                            &mut current,
                                            option.id.clone(),
                                            &option.name,
                                        )
                                        .clicked()
                                    {
                                        picked = true;
                                    }
                                });
                            }
                        } else {
                            ui.label(RichText::new("Enum definition missing").weak());
                        }
                    });
                if picked {
                    *value = FieldValue::Enum(current);
                    out.changed = true;
                }
                out.observe(&response.response);
            });
        }
        FieldType::Point => {
            let t = Tokens::get(ui.ctx());
            let current = match value {
                FieldValue::Point(v) => Some(*v),
                _ => None,
            };
            let is_required_empty = current.is_none() && !ctx.can_be_null;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let (label, fg, stroke_col) = match current {
                    Some(cell) => (
                        format!("{},{}", cell.x, cell.y),
                        t.ink_strong,
                        if ctx.is_pick_active { t.accent } else { t.line },
                    ),
                    None => (
                        "<NO POINT>".to_string(),
                        if is_required_empty { t.bad } else { t.muted },
                        if ctx.is_pick_active {
                            t.accent
                        } else if is_required_empty {
                            t.bad
                        } else {
                            t.line
                        },
                    ),
                };
                let box_w = if current.is_some() {
                    (ctx.width.min(ui.available_width()) - 28.0).max(64.0)
                } else {
                    ctx.width.min(ui.available_width()).max(84.0)
                };
                let pick_btn = egui::Button::new(RichText::new(label).size(11.0).color(fg))
                    .fill(t.sunken)
                    .stroke(Stroke::new(1.0, stroke_col))
                    .corner_radius(egui::CornerRadius::same(3))
                    .min_size(vec2(box_w, 24.0));
                if ui
                    .add_enabled(ctx.can_pick_canvas, pick_btn)
                    .on_hover_text("Click to pick a grid cell on the canvas")
                    .clicked()
                {
                    out.pick_point = Some(None);
                }
                if current.is_some() {
                    let clr_btn = egui::Button::new(RichText::new("X").size(11.0).color(t.muted))
                        .fill(t.sunken)
                        .stroke(Stroke::new(1.0, t.line))
                        .corner_radius(egui::CornerRadius::same(3))
                        .min_size(vec2(24.0, 24.0));
                    if ui.add(clr_btn).on_hover_text("Clear point").clicked() {
                        *value = FieldValue::Null;
                        out.changed = true;
                    }
                }
            });
            if is_required_empty {
                ui.label(RichText::new("<Value required>").size(10.5).color(t.bad));
            }
        }
        FieldType::EntityRef => {
            let mut current = match value {
                FieldValue::EntityRef(v) => *v,
                _ => None,
            };
            let selected = current
                .and_then(|id| ctx.entities.iter().find(|e| e.id == id))
                .map(|e| e.label.as_str())
                .unwrap_or("None");
            let mut picked = false;
            let avail_w = ctx.width.min(ui.available_width()).max(48.0);
            let extra_w = if ctx.can_pick_canvas { 42.0 } else { 0.0 }
                + if current.is_some() { 34.0 } else { 0.0 };
            let stack_buttons = extra_w > 0.0 && (avail_w - extra_w) < 96.0;
            let combo_w = if stack_buttons {
                avail_w
            } else {
                (avail_w - extra_w).max(60.0)
            };
            let draw_combo = |ui: &mut Ui, current: &mut Option<EntityId>, picked: &mut bool| {
                ComboBox::from_id_salt(ui.id().with("entity_ref_combo"))
                    .width(combo_w)
                    .truncate()
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        if ui.selectable_value(current, None, "None").clicked() {
                            *picked = true;
                        }
                        for choice in ctx.entities {
                            if ui
                                .selectable_value(current, Some(choice.id), &choice.label)
                                .clicked()
                            {
                                *picked = true;
                            }
                        }
                    })
            };
            let draw_buttons = |ui: &mut Ui, current: Option<EntityId>, out: &mut FieldEditorResponse| {
                if ctx.can_pick_canvas
                    && uniform_button(ui, "Pick", 38.0, true)
                        .on_hover_text("Pick target entity on canvas")
                        .clicked()
                {
                    out.pick_entity_ref = Some(None);
                }
                if let Some(target_id) = current {
                    if uniform_button(ui, "Go", 30.0, true)
                        .on_hover_text("Select referenced entity")
                        .clicked()
                    {
                        out.jump_to_entity = Some(target_id);
                    }
                }
            };
            if stack_buttons {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let response = draw_combo(ui, &mut current, &mut picked);
                    out.observe(&response.response);
                    ui.horizontal(|ui| {
                        draw_buttons(ui, current, &mut out);
                    });
                });
            } else {
                ui.horizontal(|ui| {
                    let response = draw_combo(ui, &mut current, &mut picked);
                    out.observe(&response.response);
                    draw_buttons(ui, current, &mut out);
                });
            }
            if picked {
                *value = FieldValue::EntityRef(current);
                out.changed = true;
            }
        }
        FieldType::Array(inner) => {
            let mut items = match value {
                FieldValue::Array(items) => std::mem::take(items),
                _ => Vec::new(),
            };
            let t = Tokens::get(ui.ctx());
            if matches!(inner.as_ref(), FieldType::Point) {
                let mut remove_idx: Option<usize> = None;
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    if items.is_empty() {
                        ui.label(
                            RichText::new("<NO POINTS>")
                                .size(11.0)
                                .color(if !ctx.can_be_null { t.bad } else { t.muted }),
                        );
                    } else {
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                            for (index, item) in items.iter().enumerate() {
                                let label = match item {
                                    FieldValue::Point(pt) => format!("<{},{}>", pt.x, pt.y),
                                    _ => "<null>".to_string(),
                                };
                                let chip = egui::Button::new(
                                    RichText::new(label).size(11.0).color(t.ink_strong),
                                )
                                .fill(t.sunken)
                                .stroke(Stroke::new(1.0, t.line))
                                .corner_radius(egui::CornerRadius::same(3));
                                let resp =
                                    ui.add(chip).on_hover_text("Right-click to remove point");
                                if resp.secondary_clicked() {
                                    remove_idx = Some(index);
                                }
                            }
                        });
                    }
                    if let Some(idx) = remove_idx {
                        items.remove(idx);
                        out.changed = true;
                    }
                    let active = ctx.is_add_mode_active;
                    let add_btn = egui::Button::new(
                        RichText::new("+").size(13.0).strong().color(if active {
                            t.invert_fg
                        } else {
                            t.ink_strong
                        }),
                    )
                    .fill(if active { t.accent } else { t.sunken })
                    .stroke(Stroke::new(1.0, if active { t.accent } else { t.line }))
                    .corner_radius(egui::CornerRadius::same(3))
                    .min_size(vec2(28.0, 24.0));
                    if ui
                        .add_enabled(ctx.can_pick_canvas, add_btn)
                        .on_hover_text(if active {
                            "Exit point add mode (Esc or click again)"
                        } else {
                            "Enter point add mode (click canvas to append points)"
                        })
                        .clicked()
                    {
                        out.toggle_add_point = true;
                    }
                });
                *value = FieldValue::Array(items);
                return out;
            }
            let min_len = ctx.array_min_length.unwrap_or(0) as usize;
            let max_len = ctx.array_max_length.unwrap_or(u32::MAX) as usize;
            let open_id = ui.make_persistent_id(("entity_arr_open", field_type_label(inner)));
            let mut open = ui
                .ctx()
                .data_mut(|d| d.get_temp::<bool>(open_id).unwrap_or(true));
            let mut removed = None;
            let mut swap_pair: Option<(usize, usize)> = None;

            ui.vertical(|ui| {
                ui.horizontal_wrapped(|ui| {
                    let chevron = if open {
                        Icon::ChevronDown
                    } else {
                        Icon::ChevronRight
                    };
                    if ui
                        .add(
                            egui::Button::new(chevron.rich(ui.ctx(), 11.0, t.ink_strong))
                                .frame(false)
                                .min_size(vec2(18.0, 20.0)),
                        )
                        .clicked()
                    {
                        open = !open;
                    }
                    ui.label(
                        RichText::new(format!(
                            "Array ({}) • {} item(s)",
                            field_type_label(inner),
                            items.len()
                        ))
                        .size(11.0)
                        .color(t.muted),
                    );
                    if uniform_button(ui, "+ Add", 48.0, items.len() < max_len)
                        .on_hover_text("Add array item")
                        .clicked()
                    {
                        items.push(default_field_value(inner, ctx.enum_defs));
                        out.changed = true;
                        open = true;
                    }
                });
                ui.ctx().data_mut(|d| d.insert_temp(open_id, open));

                if open {
                    let count = items.len();
                    for (index, item) in items.iter_mut().enumerate() {
                        ui.push_id(index, |ui| {
                            let avail = ui.available_width();
                            let index_w = 26.0;
                            let btn_count =
                                usize::from(index > 0) + usize::from(index + 1 < count) + 1;
                            let action_w = btn_count as f32 * 26.0;
                            let is_compound = matches!(
                                inner.as_ref(),
                                FieldType::EntityRef
                                    | FieldType::FilePath
                                    | FieldType::Tile
                                    | FieldType::Array(_)
                            );
                            let min_inline_editor_w = if is_compound { 160.0 } else { 80.0 };
                            let stack_actions =
                                (avail - index_w - action_w) < min_inline_editor_w;

                            let mut apply_response = |response: FieldEditorResponse| {
                                out.changed |= response.changed;
                                out.has_focus |= response.has_focus;
                                out.gained_focus |= response.gained_focus;
                                out.lost_focus |= response.lost_focus;
                                out.dragging |= response.dragging;
                                if response.pick_point.is_some() {
                                    out.pick_point = Some(Some(index));
                                }
                                if response.pick_entity_ref.is_some() {
                                    out.pick_entity_ref = Some(Some(index));
                                }
                                if response.pick_tile.is_some() {
                                    out.pick_tile = Some(Some(index));
                                }
                                if response.browse_file.is_some() {
                                    out.browse_file = Some(Some(index));
                                }
                                if response.jump_to_entity.is_some() {
                                    out.jump_to_entity = response.jump_to_entity;
                                }
                            };

                            let draw_actions =
                                |ui: &mut Ui,
                                 swap_pair: &mut Option<(usize, usize)>,
                                 removed: &mut Option<usize>| {
                                    if index > 0
                                        && uniform_button(ui, "↑", 22.0, true)
                                            .on_hover_text("Move up")
                                            .clicked()
                                    {
                                        *swap_pair = Some((index, index - 1));
                                    }
                                    if index + 1 < count
                                        && uniform_button(ui, "↓", 22.0, true)
                                            .on_hover_text("Move down")
                                            .clicked()
                                    {
                                        *swap_pair = Some((index, index + 1));
                                    }
                                    if uniform_button(ui, "-", 22.0, count > min_len)
                                        .on_hover_text("Remove item")
                                        .clicked()
                                    {
                                        *removed = Some(index);
                                    }
                                };

                            let mut item_ctx = *ctx;
                            if stack_actions {
                                item_ctx.width = (avail - index_w).max(60.0);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 3.0;
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(format!("[{index}]"))
                                                .size(10.5)
                                                .monospace()
                                                .color(t.faint),
                                        );
                                        let response =
                                            field_value_editor(ui, item, inner, &item_ctx);
                                        apply_response(response);
                                    });
                                    ui.horizontal(|ui| {
                                        ui.add_space(index_w);
                                        draw_actions(ui, &mut swap_pair, &mut removed);
                                    });
                                });
                            } else {
                                item_ctx.width = (avail - index_w - action_w).max(60.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("[{index}]"))
                                            .size(10.5)
                                            .monospace()
                                            .color(t.faint),
                                    );
                                    let response = field_value_editor(ui, item, inner, &item_ctx);
                                    apply_response(response);
                                    draw_actions(ui, &mut swap_pair, &mut removed);
                                });
                            }
                        });
                    }
                }
            });

            if let Some((a, b)) = swap_pair {
                if a < items.len() && b < items.len() {
                    items.swap(a, b);
                    out.changed = true;
                }
            }
            if let Some(index) = removed {
                if index < items.len() {
                    items.remove(index);
                    out.changed = true;
                }
            }
            if out.changed {
                *value = FieldValue::Array(items);
            }
        }
    }

    out
}

/// Draws a type picker for a field definition.
///
/// Returns the new type only when the user changed it. Enum and array types
/// keep their parameters where possible.
pub fn field_type_editor(
    ui: &mut Ui,
    current: &FieldType,
    enum_defs: &[EnumDef],
) -> Option<FieldType> {
    let mut selected = current.clone();

    ComboBox::from_id_salt(ui.next_auto_id())
        .selected_text(field_type_label(&selected))
        .show_ui(ui, |ui| {
            for candidate in [
                FieldType::Int,
                FieldType::Float,
                FieldType::Bool,
                FieldType::String,
                FieldType::Multilines,
                FieldType::Color,
                FieldType::Point,
                FieldType::FilePath,
                FieldType::EntityRef,
                FieldType::Tile,
            ] {
                if ui
                    .selectable_label(selected == candidate, field_type_label(&candidate))
                    .clicked()
                {
                    selected = candidate;
                }
            }

            let enum_selected = matches!(selected, FieldType::Enum(_));
            if ui.selectable_label(enum_selected, "Enum").clicked() && !enum_selected {
                selected = enum_defs
                    .first()
                    .map(|e| FieldType::Enum(e.id))
                    .unwrap_or(FieldType::Enum(EnumDefId(0)));
            }

            let array_selected = matches!(selected, FieldType::Array(_));
            if ui.selectable_label(array_selected, "Array").clicked() && !array_selected {
                selected = FieldType::Array(Box::new(FieldType::Int));
            }
        });

    match &mut selected {
        FieldType::Enum(enum_id) => {
            let current_name = enum_defs
                .iter()
                .find(|e| e.id == *enum_id)
                .map(|e| e.name.as_str())
                .unwrap_or("Missing enum");
            ComboBox::from_id_salt(ui.next_auto_id())
                .selected_text(current_name)
                .show_ui(ui, |ui| {
                    for def in enum_defs {
                        ui.selectable_value(enum_id, def.id, &def.name);
                    }
                });
        }
        FieldType::Array(inner) => {
            ui.horizontal(|ui| {
                ui.label("of");
                if let Some(new_inner) = field_type_editor(ui, inner, enum_defs) {
                    **inner = new_inner;
                }
            });
        }
        _ => {}
    }

    (selected != *current).then_some(selected)
}

/// Short label for a field type, used in pickers and field rows.
pub fn field_type_label(field_type: &FieldType) -> &'static str {
    match field_type {
        FieldType::Int => "Int",
        FieldType::Float => "Float",
        FieldType::Bool => "Bool",
        FieldType::String => "String",
        FieldType::Multilines => "Multilines",
        FieldType::Color => "Color",
        FieldType::Enum(_) => "Enum",
        FieldType::Point => "Point",
        FieldType::FilePath => "FilePath",
        FieldType::EntityRef => "EntityRef",
        FieldType::Tile => "Tile",
        FieldType::Array(_) => "Array",
    }
}

fn paint_enum_value_badge(
    ui: &mut Ui,
    ctx: &FieldEditorContext<'_>,
    val: &mv_core::defs::EnumValueDef,
    size_px: f32,
) {
    if let (Some(tile_ref), Some(assets)) = (val.tile, ctx.assets) {
        if let Some(ts) = ctx.tilesets.iter().find(|t| t.id == tile_ref.tileset_id) {
            if let Ok(tex) = assets.load_texture(ui.ctx(), &ts.path) {
                let tex_sz = tex.size_vec2();
                if tex_sz.x > 0.0 && tex_sz.y > 0.0 {
                    let tw = ts.tile_size.x.max(1);
                    let th = ts.tile_size.y.max(1);
                    let stride_x = tw + ts.spacing;
                    let stride_y = th + ts.spacing;
                    let eff_w = (tex_sz.x as u32).saturating_sub(ts.padding * 2);
                    let cols = (eff_w + ts.spacing)
                        .checked_div(stride_x)
                        .unwrap_or(1)
                        .max(1);
                    let col = tile_ref.tile_id % cols;
                    let row = tile_ref.tile_id / cols;
                    let tile_rect = mv_core::defs::TilesetRect::new(
                        tile_ref.tileset_id,
                        ts.padding + col * stride_x,
                        ts.padding + row * stride_y,
                        tw,
                        th,
                    );
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(size_px, size_px), egui::Sense::hover());
                    paint_entity_tile(
                        ui.painter(),
                        &tex,
                        tile_rect,
                        rect,
                        mv_core::defs::TileRenderMode::FitInside,
                        [0; 4],
                        1.0,
                        1.0,
                        glam::Vec2::splat(0.5),
                    );
                    return;
                }
            }
        }
    }
    let col =
        Color32::from_rgba_unmultiplied(val.color[0], val.color[1], val.color[2], val.color[3]);
    let (dot_rect, _) = ui.allocate_exact_size(
        vec2(size_px.min(12.0), size_px.min(12.0)),
        egui::Sense::hover(),
    );
    ui.painter()
        .circle_filled(dot_rect.center(), (size_px * 0.25).clamp(3.5, 5.0), col);
}

fn enum_label(enum_defs: &[EnumDef], id: EnumDefId, value: &str) -> String {
    let Some(def) = enum_defs.iter().find(|e| e.id == id) else {
        return format!("Missing enum ({value})");
    };
    def.value(value)
        .map(|v| v.name.clone())
        .unwrap_or_else(|| value.to_string())
}

/// Ensures `value` matches `field_type` before it is displayed.
///
/// Used by the definition tab and inspector so legacy or hand-edited files do
/// not render an empty editor.
pub fn normalized_value(
    value: &FieldValue,
    field_type: &FieldType,
    enums: &[EnumDef],
) -> FieldValue {
    crate::field_defs::coerce_field_value(value, field_type, enums)
}

/// Returns a stable identifier for an entity choice list entry.
pub fn entity_choice_label(def_name: &str, id: EntityId) -> String {
    format!("{def_name} #{}", id.0)
}

/// Collects every entity instance in the project as a reference choice.
///
/// Used by `EntityRef` editors in the definition tab and the floating
/// inspector.
pub fn entity_choices(p: &Project) -> Vec<EntityChoice> {
    let mut out = Vec::new();
    for world in &p.worlds {
        for level in &world.levels {
            for layer in &level.layers {
                if let LayerData::Entities(entities) = &layer.data {
                    for entity in entities {
                        let def_name = p
                            .defs
                            .entity(entity.def_id)
                            .map(|d| d.name.as_str())
                            .unwrap_or("Entity");
                        out.push(EntityChoice {
                            id: entity.id,
                            label: entity_choice_label(def_name, entity.id),
                        });
                    }
                }
            }
        }
    }
    out
}

/// Formats an entity definition reference for labels.
pub fn entity_def_label(def_name: &str, id: EntityDefId) -> String {
    format!("{def_name} (#{})", id.0)
}
