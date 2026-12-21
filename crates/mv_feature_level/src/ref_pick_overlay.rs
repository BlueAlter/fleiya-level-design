//! Cross-level `EntityRef` pick overlay, neighbor badges, and banner.
//!
//! Lives inside `mv_feature_level` using only `mv_core`, `mv_canvas`, and
//! `mv_ui_api` types so picking works regardless of which tool or layer is active.

use egui::{
    vec2, Align2, Color32, CursorIcon, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Ui,
};
use mv_canvas::theme::Tokens;
use mv_core::command::DocKind;
use mv_core::fields::{AllowedRefs, FieldDef};
use mv_core::id::{EntityDefId, EntityId, LevelId};
use mv_core::layer::{EntityInstance, LayerData};
use mv_core::level::Level;
use mv_core::project::Project;
use mv_ui_api::context::EditorCtx;
use mv_ui_api::events::EditorEvent;
use mv_ui_api::session::CanvasPickMode;

/// Resolved context for an active [`CanvasPickMode::EntityRef`].
pub struct ActiveRefPick {
    pub source_level_id: LevelId,
    pub source_level_name: String,
    pub source_entity_id: EntityId,
    pub owner_def_id: EntityDefId,
    pub field_name: String,
    pub array_index: Option<usize>,
    pub field_def: Option<FieldDef>,
}

/// Resolves the active `EntityRef` pick mode against `project`, returning `None`
/// if not in `EntityRef` pick mode or `Err(())` if the source entity no longer exists.
pub fn resolve_active_ref_pick(
    project: &Project,
    pick: &CanvasPickMode,
) -> Option<Result<ActiveRefPick, ()>> {
    let CanvasPickMode::EntityRef {
        level_id,
        entity_id,
        field_name,
        array_index,
    } = pick
    else {
        return None;
    };
    let Some(src_level) = project.level(*level_id) else {
        return Some(Err(()));
    };
    let Some(src_ent) = src_level.entity(*entity_id) else {
        return Some(Err(()));
    };
    let field_def = project
        .defs
        .entity(src_ent.def_id)
        .and_then(|d| d.field_def(field_name))
        .cloned();
    Some(Ok(ActiveRefPick {
        source_level_id: *level_id,
        source_level_name: src_level.name.clone(),
        source_entity_id: *entity_id,
        owner_def_id: src_ent.def_id,
        field_name: field_name.clone(),
        array_index: *array_index,
        field_def,
    }))
}

/// Returns `true` when `entity` satisfies the `allowed_refs` filter of `field_def`.
pub fn is_ref_candidate(
    project: &Project,
    owner_def_id: EntityDefId,
    field_def: Option<&FieldDef>,
    entity: &EntityInstance,
) -> bool {
    let Some(target_def) = project.defs.entity(entity.def_id) else {
        return false;
    };
    let Some(field) = field_def else {
        return true;
    };
    match field.allowed_refs {
        AllowedRefs::Any => true,
        AllowedRefs::OnlySame => entity.def_id == owner_def_id,
        AllowedRefs::OnlySpecificEntity => field.allowed_refs_entity_id == Some(entity.def_id),
        AllowedRefs::OnlyTags => field
            .allowed_ref_tags
            .iter()
            .any(|tag| target_def.tags.iter().any(|t| t.eq_ignore_ascii_case(tag))),
    }
}

/// Counts valid `EntityRef` candidates in a single level.
pub fn count_candidates_in_level(
    project: &Project,
    level: &Level,
    owner_def_id: EntityDefId,
    field_def: Option<&FieldDef>,
) -> usize {
    let mut count = 0;
    for layer in &level.layers {
        if let LayerData::Entities(entities) = &layer.data {
            for entity in entities {
                if is_ref_candidate(project, owner_def_id, field_def, entity) {
                    count += 1;
                }
            }
        }
    }
    count
}

/// Lists all levels that contain at least one candidate, ordered by world, depth,
/// position `(y, x)`, and level ID.
pub fn candidate_levels(
    project: &Project,
    owner_def_id: EntityDefId,
    field_def: Option<&FieldDef>,
) -> Vec<(LevelId, usize)> {
    let mut out = Vec::new();
    for world in &project.worlds {
        let mut levels: Vec<&Level> = world.levels.iter().collect();
        levels.sort_by_key(|lvl| (lvl.world_depth, lvl.world_pos.y, lvl.world_pos.x, lvl.id.0));
        for lvl in levels {
            let n = count_candidates_in_level(project, lvl, owner_def_id, field_def);
            if n > 0 {
                out.push((lvl.id, n));
            }
        }
    }
    out
}

/// Builds the human-readable target label shown in the pick banner.
pub fn target_label(
    project: &Project,
    owner_def_id: EntityDefId,
    field_def: Option<&FieldDef>,
) -> String {
    let Some(field) = field_def else {
        return "any entity".to_string();
    };
    match field.allowed_refs {
        AllowedRefs::Any => "any entity".to_string(),
        AllowedRefs::OnlySame => project
            .defs
            .entity(owner_def_id)
            .map(|d| d.name.clone())
            .unwrap_or_else(|| "same entity".to_string()),
        AllowedRefs::OnlySpecificEntity => field
            .allowed_refs_entity_id
            .and_then(|id| project.defs.entity(id))
            .map(|d| d.name.clone())
            .unwrap_or_else(|| "entity".to_string()),
        AllowedRefs::OnlyTags => {
            if field.allowed_ref_tags.is_empty() {
                "tagged entity".to_string()
            } else {
                field.allowed_ref_tags.join("/")
            }
        }
    }
}

/// Renders candidate rings, non-candidate dimming, source badge, tooltips,
/// cursor feedback, and consumes clicks / `Escape` during `EntityRef` pick mode.
#[allow(clippy::too_many_arguments)]
pub fn render_entity_ref_pick_overlay(
    ui: &mut Ui,
    painter: &Painter,
    viewport: &mv_ui_api::viewport::Viewport,
    level: &Level,
    available_rect: Rect,
    pointer_pos: Option<Pos2>,
    pointer_over_neighbor: bool,
    primary_clicked: bool,
    active_pick: &ActiveRefPick,
    cx: &mut EditorCtx,
    t: &Tokens,
) {
    if ui.ctx().input(|i| i.key_pressed(egui::Key::Escape)) {
        cx.emit(EditorEvent::SetCanvasPickMode(None));
        cx.status("Cancelled pick mode");
        return;
    }

    let time = ui.ctx().input(|i| i.time);
    let pulse = 0.55 + 0.45 * ((time * 4.0).sin() as f32 * 0.5 + 0.5);
    ui.ctx().request_repaint();

    let accent = active_pick
        .field_def
        .as_ref()
        .and_then(|f| f.editor_display_color)
        .map(|[r, g, b, a]| Color32::from_rgba_unmultiplied(r, g, b, a))
        .unwrap_or(t.accent);
    let source_color = t.warn;

    let mut hovered_entity: Option<(EntityId, bool, String, Rect)> = None;

    for layer in &level.layers {
        if !layer.visible {
            continue;
        }
        let LayerData::Entities(entities) = &layer.data else {
            continue;
        };
        for entity in entities {
            let min = viewport.world_to_screen(level.world_pos + entity.pos_px);
            let max = viewport
                .world_to_screen(level.world_pos + entity.pos_px + entity.size_px.as_ivec2());
            let rect = Rect::from_two_pos(min, max).expand(2.0);
            if !rect.intersects(available_rect) {
                continue;
            }
            let is_source = active_pick.source_level_id == level.id
                && active_pick.source_entity_id == entity.id;
            let allowed = is_ref_candidate(
                cx.project(),
                active_pick.owner_def_id,
                active_pick.field_def.as_ref(),
                entity,
            );
            let def_name = cx
                .project()
                .defs
                .entity(entity.def_id)
                .map(|d| d.name.as_str())
                .unwrap_or("Entity");

            if is_source {
                painter.rect_stroke(
                    rect.expand(2.0),
                    2.0,
                    Stroke::new(2.0, source_color),
                    StrokeKind::Outside,
                );
                painter.text(
                    rect.left_top() + vec2(0.0, -3.0),
                    Align2::LEFT_BOTTOM,
                    "source",
                    FontId::proportional(10.0),
                    source_color,
                );
            }

            if allowed {
                let is_hovered =
                    !pointer_over_neighbor && pointer_pos.is_some_and(|p| rect.contains(p));
                let ring_col = if is_hovered {
                    accent
                } else {
                    accent.gamma_multiply(pulse)
                };
                draw_dashed_rect(painter, rect, Stroke::new(2.0, ring_col));
                // Small corner badge dot
                painter.circle_filled(rect.right_top() + vec2(-2.0, 2.0), 3.0, accent);
                if is_hovered {
                    hovered_entity = Some((
                        entity.id,
                        true,
                        format!("{def_name} #{} \u{00b7} {}", entity.id.0, level.name),
                        rect,
                    ));
                }
            } else {
                // Dim non-candidate entity
                painter.rect_filled(rect, 0.0, t.sunken.gamma_multiply(0.65));
                if !pointer_over_neighbor && pointer_pos.is_some_and(|p| rect.contains(p)) {
                    hovered_entity = Some((
                        entity.id,
                        false,
                        format!("{def_name} #{} (not allowed)", entity.id.0),
                        rect,
                    ));
                }
            }
        }
    }

    if let Some((ent_id, allowed, label, rect)) = hovered_entity {
        if allowed {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
            if primary_clicked {
                cx.emit(EditorEvent::PickEntityRef {
                    source_level_id: active_pick.source_level_id,
                    source_entity_id: active_pick.source_entity_id,
                    field_name: active_pick.field_name.clone(),
                    array_index: active_pick.array_index,
                    target_level_id: level.id,
                    target_entity_id: ent_id,
                });
                return;
            }
        } else {
            ui.ctx().set_cursor_icon(CursorIcon::NotAllowed);
            if primary_clicked {
                cx.status("Entity is not allowed by AllowedRefs filter");
            }
        }
        // Tooltip pill above hovered entity
        let galley = painter.layout_no_wrap(label, FontId::proportional(11.0), t.ink_strong);
        let tip_rect = Rect::from_min_size(
            rect.left_top() - vec2(0.0, galley.size().y + 10.0),
            galley.size() + vec2(10.0, 4.0),
        );
        painter.rect_filled(tip_rect, 3.0, t.panel);
        painter.rect_stroke(tip_rect, 3.0, t.hairline(), StrokeKind::Inside);
        painter.galley(tip_rect.min + vec2(5.0, 2.0), galley, t.ink_strong);
    }
}

/// Renders the floating top banner for `EntityRef` pick mode (shared layout
/// between Level canvas and World canvas).
pub fn render_entity_ref_pick_banner(
    ui: &mut Ui,
    available_rect: Rect,
    current_level_id: Option<LevelId>,
    active_pick: &ActiveRefPick,
    cx: &mut EditorCtx,
    t: &Tokens,
) {
    let levels = candidate_levels(
        cx.project(),
        active_pick.owner_def_id,
        active_pick.field_def.as_ref(),
    );
    let here_count = current_level_id
        .and_then(|cid| levels.iter().find(|(lid, _)| *lid == cid).map(|(_, n)| *n))
        .unwrap_or(0);
    let total_count: usize = levels.iter().map(|(_, n)| *n).sum();
    let other_count = total_count.saturating_sub(here_count);
    let tgt_label = target_label(
        cx.project(),
        active_pick.owner_def_id,
        active_pick.field_def.as_ref(),
    );

    let msg = if total_count == 0 {
        format!(
            "No valid targets in project for '{}'",
            active_pick.field_name
        )
    } else if current_level_id.is_some() {
        format!(
            "Pick {tgt_label} for '{}' \u{00b7} {here_count} here \u{00b7} {other_count} in other levels",
            active_pick.field_name
        )
    } else {
        format!(
            "Pick {tgt_label} for '{}' \u{00b7} {total_count} in project",
            active_pick.field_name
        )
    };

    let banner_pos = available_rect.center_top() + vec2(-220.0, 10.0);
    egui::Area::new(ui.id().with("entity_ref_pick_banner"))
        .fixed_pos(banner_pos)
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(t.panel)
                .stroke(Stroke::new(1.0, t.accent))
                .corner_radius(4.0)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(msg).color(t.ink_strong).size(12.0));
                        if current_level_id != Some(active_pick.source_level_id) {
                            ui.label(
                                egui::RichText::new(format!(
                                    "(from {})",
                                    active_pick.source_level_name
                                ))
                                .color(t.muted)
                                .size(11.0),
                            );
                        }
                        if !levels.is_empty() {
                            let next_level = current_level_id
                                .and_then(|cid| levels.iter().position(|(lid, _)| *lid == cid))
                                .map(|idx| levels[(idx + 1) % levels.len()].0)
                                .unwrap_or(levels[0].0);
                            if levels.len() > 1 || current_level_id != Some(next_level) {
                                if ui.button("Next level with candidates").clicked() {
                                    cx.emit(EditorEvent::OpenDocument(DocKind::Level(next_level)));
                                }
                            }
                        }
                        if ui
                            .button(egui::RichText::new("CANCEL").color(t.bad))
                            .clicked()
                        {
                            cx.emit(EditorEvent::SetCanvasPickMode(None));
                            cx.status("Cancelled pick mode");
                        }
                    });
                });
        });
}

fn draw_dashed_rect(painter: &Painter, rect: Rect, stroke: Stroke) {
    let dash = 5.0;
    let gap = 3.0;
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
    ];
    for i in 0..4 {
        let a = corners[i];
        let b = corners[(i + 1) % 4];
        let d = b - a;
        let len = d.length();
        if len <= 0.1 {
            continue;
        }
        let dir = d / len;
        let mut s = 0.0;
        while s < len {
            let e = (s + dash).min(len);
            painter.line_segment([a + dir * s, a + dir * e], stroke);
            s += dash + gap;
        }
    }
}
