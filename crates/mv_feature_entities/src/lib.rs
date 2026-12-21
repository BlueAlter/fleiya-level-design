//! mv_feature_entities: Entity definition tab, reusable field editors, entity
//! layer support, and the floating entity inspector.

#![forbid(unsafe_code)]

pub mod commands;
pub mod field_commands;
pub mod field_defs;
pub mod field_editors;
pub mod field_instance_commands;
pub mod geometry;
pub mod handler;
pub mod helpers;
pub mod inspector;
pub mod instance_commands;
pub mod limits;
pub mod overlays;
pub mod panel;
pub mod refs;
pub mod stroke;
pub mod tile_paint;
pub mod tool_helpers;
pub mod tools;
pub mod transform;
pub mod view;
pub mod visual_effects;

pub use commands::{
    entity_def_usage, generate_unique_entity_name, AddEntityDefCommand, RemoveEntityDefCommand,
    ReorderEntityDefCommand, UpdateEntityDefCommand,
};
pub use field_commands::{
    AddEntityFieldCommand, RemoveEntityFieldCommand, ReorderEntityFieldCommand,
    UpdateEntityFieldCommand,
};
pub use field_defs::{
    coerce_field_value, coerce_for_field_def, default_field_value, default_field_values,
    default_value_for_field, format_field_value,
};
pub use field_editors::{
    entity_choice_label, entity_choices, entity_def_label, field_type_editor, field_type_label,
    field_value_editor, normalized_value, EntityChoice, FieldEditorContext, FieldEditorResponse,
};
pub use field_instance_commands::{EntityFieldUpdate, SetEntityFieldValuesCommand};
pub use handler::EntitiesLayerHandler;
pub use helpers::{
    count_entity_def_instances, filter_entity_choices, find_entity_def_instances,
    find_entity_location, next_entity_id, ref_candidates_by_level, target_label_for_field,
    EntityLocation,
};
pub use inspector::EntityInspectorSection;
pub use instance_commands::{
    AddEntityInstancesCommand, RemoveEntityInstancesCommand, SetEntityBoundsCommand,
    SetEntityPositionsCommand, SetEntitySizesCommand,
};
pub use limits::{
    can_place_with_limits, instances_in_limit_scope, PlaceEntityWithLimitsCommand,
    ScopedEntityLocation,
};
pub use overlays::{paint_diamond_marker, paint_link_line, paint_link_line_scaled, LinkMetrics};
pub use panel::EntitiesPanel;
pub use stroke::{next_stroke_id, FocusStrokeTracker, StrokeTracker};
pub use tile_paint::paint_entity_tile;
pub use tools::{
    active_entities_layer, clamp_position, grid_size, local_pos, pick_entity_at, placement_def_id,
    selected_in_level, snap_to_grid, EntityCanvasTool,
};
pub use transform::{
    entity_corners_px, entity_pivot_px, entity_rotated_quad_px, flip_horizontal, flip_vertical,
    hit_test_entity_local, normalize_rotation, rotate_by, EntityTransformUpdate,
    SetEntityTransformCommand,
};
pub use view::EntityDefDocumentView;
pub use visual_effects::{
    analyze_field_visual_effects, effective_preview_values, format_overlay_text,
    sample_field_value, FieldVisualImpact, PREVIEW_SAMPLE_ENTITY_ID_BASE,
};

use mv_core::command::DocKind;
use mv_ui_api::registry::Registry;

/// Registers the entity definition document factory, the entity panel, the
/// entity layer handler, and the entity inspector section.
pub fn register(registry: &mut Registry) {
    registry.register_document_factory(|kind| match kind {
        DocKind::EntityDef(entity_def_id) => {
            Some(Box::new(EntityDefDocumentView::new(entity_def_id)))
        }
        _ => None,
    });

    registry.register_panel(Box::new(EntitiesPanel::new()));
    registry.register_layer_handler(Box::new(EntitiesLayerHandler::new()));
    registry.register_inspector_section(Box::new(EntityInspectorSection::new()));
}
