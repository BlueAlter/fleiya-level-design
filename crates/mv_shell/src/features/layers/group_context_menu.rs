//! Fleiya-style context menu for Auto-Tile Rule Groups (`⋮` button and right-click).

use egui::{Color32, Context, Ui};
use mv_canvas::icons::Icon;
use mv_core::auto_rules::{AutoLayerRuleGroup, BiomeRequirementMode};
use mv_core::defs::{EnumDef, EnumValueDef, IntGridValueDef, LayerDef};
use mv_feature_layers::{
    AddAutoRuleCommand, AddAutoRuleGroupCommand, RemoveAutoRuleGroupCommand,
    UpdateAutoRuleGroupCommand,
};
use mv_ui_api::AssetService;

use super::auto_tile_groups_col::{add_rule_to_group, clone_group_with_new_ids};
use super::auto_tile_rule_card::configure_layer_tile_picker;
use super::rule_pattern_widget::tile_uv_rect;
use super::state::LayerViewState;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::context_menu::{
    show_context_menu, MenuAnchor, MenuCheckIcon, MenuItem, MENU_SCROLL_MAX_HEIGHT,
};

/// Actions supported on an Auto-Tile rule group in Fleiya's context menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupMenuAction {
    EditInAssistant,
    UnlockManual,
    AddRule,
    PasteRule,
    Rename,
    ToggleOptional,
    Copy,
    Cut,
    Paste,
    Duplicate,
    DuplicateAndRemap,
    AssignColor,
    ChooseIcon,
    RemoveIcon,
    OutOfBoundsPolicy,
    BiomeFilter,
    SetBiomeMode(BiomeRequirementMode),
    ToggleBiomeValue(usize),
    Delete,
}

/// Resolves the row icon for every value of `enum_def`.
///
/// The tile is cut from the tileset bound to the enum (falling back to the tile's
/// own tileset), so every value shows the exact tile used by the biome enum. Values
/// without a usable tile fall back to their colour swatch.
pub fn resolve_biome_value_icons(
    app: &ShellApp,
    ctx: &Context,
    enum_def: &EnumDef,
) -> Vec<MenuCheckIcon> {
    enum_def
        .values
        .iter()
        .map(|value| {
            let swatch = biome_value_swatch(value);
            let Some(tile_ref) = value.tile else {
                return MenuCheckIcon::Swatch(swatch);
            };
            let tileset_id = enum_def.tileset_id.unwrap_or(tile_ref.tileset_id);
            let Some(tileset) = app.project.defs.tileset(tileset_id) else {
                return MenuCheckIcon::Swatch(swatch);
            };
            let Ok(texture) = app.assets.load_texture(ctx, &tileset.path) else {
                return MenuCheckIcon::Swatch(swatch);
            };
            let uv = tile_uv_rect(
                tileset,
                texture.size_vec2(),
                tile_ref.tile_id,
                tile_ref.flip_x,
                tile_ref.flip_y,
            );
            MenuCheckIcon::Texture {
                texture_id: texture.id(),
                uv,
            }
        })
        .collect()
}

/// Colour swatch used for a biome value that has no renderable tile icon.
fn biome_value_swatch(value: &EnumValueDef) -> Color32 {
    Color32::from_rgba_unmultiplied(value.color[0], value.color[1], value.color[2], 255)
}

/// Builds the nested biome-condition menu for `grp`.
///
/// The first section selects the requirement mode; the enum values live in a
/// scrollable section so long biome lists stay usable.
/// When the layer has no biome enum assigned, the submenu only explains what to do.
pub fn biome_menu_items(
    grp: &AutoLayerRuleGroup,
    biome_enum: Option<&EnumDef>,
    value_icons: &[MenuCheckIcon],
) -> Vec<MenuItem<GroupMenuAction>> {
    let mut items = Vec::new();
    items.push(MenuItem::heading("REQUIREMENT"));
    items.push(MenuItem::check(
        GroupMenuAction::SetBiomeMode(BiomeRequirementMode::Require),
        "Require any of",
        grp.biome_requirement_mode == BiomeRequirementMode::Require,
    ));
    items.push(MenuItem::check(
        GroupMenuAction::SetBiomeMode(BiomeRequirementMode::Exclude),
        "Exclude none of",
        grp.biome_requirement_mode == BiomeRequirementMode::Exclude,
    ));

    match biome_enum {
        Some(enum_def) if !enum_def.values.is_empty() => {
            items.push(MenuItem::separator());
            items.push(MenuItem::heading(enum_def.name.to_uppercase()));
            let mut values = Vec::with_capacity(enum_def.values.len());
            for (index, value) in enum_def.values.iter().enumerate() {
                let icon = value_icons
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| MenuCheckIcon::Swatch(biome_value_swatch(value)));
                values.push(MenuItem::check_with_icon(
                    GroupMenuAction::ToggleBiomeValue(index),
                    value.name.clone(),
                    grp.required_biome_values
                        .iter()
                        .any(|selected| selected == &value.id),
                    icon,
                ));
            }
            items.push(MenuItem::scroll(MENU_SCROLL_MAX_HEIGHT, values));
        }
        _ => {
            items.push(MenuItem::separator());
            items.push(MenuItem::heading("No Biome Enum assigned"));
            items.push(MenuItem::heading("Assign one in LAYERS DEF"));
        }
    }

    items
}

/// Builds grouped Fleiya-style menu entries for `grp` (no LDtk icon strip or all-caps labels).
pub fn build_group_menu_items(
    grp: &AutoLayerRuleGroup,
    has_clipboard: bool,
    has_rule_clipboard: bool,
    biome_enum: Option<&EnumDef>,
    value_icons: &[MenuCheckIcon],
) -> Vec<MenuItem<GroupMenuAction>> {
    let mut items = Vec::new();
    if grp.uses_wizard {
        items.push(MenuItem::action(
            GroupMenuAction::EditInAssistant,
            "Edit in Assistant",
            Icon::AutoLayer,
        ));
    }
    if grp.uses_wizard && !grp.terrain_locked {
        items.push(MenuItem::action(
            GroupMenuAction::UnlockManual,
            "Unlock Manual Rules",
            Icon::Unlock,
        ));
    } else if !grp.terrain_locked && !grp.uses_wizard {
        items.push(MenuItem::action(
            GroupMenuAction::AddRule,
            "Add Rule",
            Icon::Add,
        ));
    }
    if !grp.terrain_locked && !grp.uses_wizard {
        items.push(MenuItem::action_enabled(
            has_rule_clipboard,
            GroupMenuAction::PasteRule,
            "Paste Rule",
            Icon::Paste,
        ));
    }
    items.push(MenuItem::action(
        GroupMenuAction::Rename,
        "Rename Group",
        Icon::Pencil,
    ));
    items.push(MenuItem::action(
        GroupMenuAction::ToggleOptional,
        if grp.is_optional {
            "Mark as Required"
        } else {
            "Mark as Optional"
        },
        Icon::CheckCircle,
    ));
    items.push(MenuItem::separator());

    items.push(MenuItem::action(
        GroupMenuAction::Copy,
        "Copy Group",
        Icon::Copy,
    ));
    items.push(MenuItem::action(
        GroupMenuAction::Cut,
        "Cut Group",
        Icon::Clear,
    ));
    items.push(MenuItem::action_enabled(
        has_clipboard,
        GroupMenuAction::Paste,
        "Paste Group",
        Icon::Paste,
    ));
    items.push(MenuItem::action(
        GroupMenuAction::Duplicate,
        "Duplicate Group",
        Icon::Duplicate,
    ));
    items.push(MenuItem::action(
        GroupMenuAction::DuplicateAndRemap,
        "Duplicate & Remap IntGrid...",
        Icon::Layer,
    ));
    items.push(MenuItem::separator());

    items.push(MenuItem::action(
        GroupMenuAction::AssignColor,
        "Set Group Color...",
        Icon::Palette,
    ));
    items.push(MenuItem::action(
        GroupMenuAction::ChooseIcon,
        "Choose Group Icon...",
        Icon::Tileset,
    ));
    if grp.icon.is_some() {
        items.push(MenuItem::action(
            GroupMenuAction::RemoveIcon,
            "Clear Group Icon",
            Icon::Close,
        ));
    }
    items.push(MenuItem::separator());

    items.push(MenuItem::action(
        GroupMenuAction::OutOfBoundsPolicy,
        "Out-of-Bounds Policy...",
        Icon::Grid,
    ));
    items.push(MenuItem::submenu(
        GroupMenuAction::BiomeFilter,
        "Biome Conditions",
        Icon::Enum,
        biome_menu_items(grp, biome_enum, value_icons),
    ));
    items.push(MenuItem::separator());
    items.push(MenuItem::destructive(
        GroupMenuAction::Delete,
        "Delete Group",
        Icon::Delete,
    ));
    items
}

/// Builds the full group context menu for the current clipboard and biome state.
pub(super) fn group_menu_items(
    app: &ShellApp,
    ctx: &Context,
    state: &LayerViewState,
    def: &LayerDef,
    grp: &AutoLayerRuleGroup,
) -> Vec<MenuItem<GroupMenuAction>> {
    let biome_enum = super::auto_tile_modifiers::resolve_layer_biome_enum(app, def);
    let value_icons: Vec<MenuCheckIcon> = biome_enum
        .as_ref()
        .map(|enum_def| resolve_biome_value_icons(app, ctx, enum_def))
        .unwrap_or_default();
    build_group_menu_items(
        grp,
        state.copied_rule_group.is_some(),
        state.copied_rule.is_some(),
        biome_enum.as_ref(),
        &value_icons,
    )
}

/// Shows the Fleiya group context menu anchored at `anchor` and applies the chosen action.
#[allow(clippy::too_many_arguments)]
pub fn show_group_context_menu(
    app: &mut ShellApp,
    ui: &mut Ui,
    anchor: MenuAnchor<'_>,
    state: &mut LayerViewState,
    def: &LayerDef,
    grp: &AutoLayerRuleGroup,
    source_values: &[IntGridValueDef],
) {
    let items = group_menu_items(app, ui.ctx(), state, def, grp);
    let Some(action) = show_context_menu(ui, anchor, &items) else {
        return;
    };
    execute_group_menu_action(app, state, def, grp, source_values, action);
}

/// Returns the group as it currently exists in the project, falling back to the
/// snapshot passed by the caller when it can no longer be found.
fn latest_group(app: &ShellApp, def: &LayerDef, grp: &AutoLayerRuleGroup) -> AutoLayerRuleGroup {
    app.project
        .defs
        .layer(def.id)
        .and_then(|layer| layer.rule_group(grp.id))
        .cloned()
        .unwrap_or_else(|| grp.clone())
}

/// Executes a chosen [`GroupMenuAction`].
pub fn execute_group_menu_action(
    app: &mut ShellApp,
    state: &mut LayerViewState,
    def: &LayerDef,
    grp: &AutoLayerRuleGroup,
    source_values: &[IntGridValueDef],
    action: GroupMenuAction,
) {
    match action {
        GroupMenuAction::EditInAssistant => {
            if let Some(settings) = grp.wizard_settings.as_ref() {
                let mut asst = super::state::RulesAssistantState::for_layer(
                    def.id,
                    settings.int_grid_value,
                    &grp.name,
                );
                asst.editing_group_id = Some(grp.id);
                asst.outer_int_grid_value = settings.outer_int_grid_value;
                asst.preset = mv_feature_layers::AutoRuleWizardPreset::from_key(&settings.preset);
                asst.slot_tiles = settings.slot_tiles.clone();
                asst.sample_tiles = settings.sample_tiles.clone();
                asst.allow_stack = settings.allow_stack;
                asst.exclude_uid = settings.exclude_uid;
                asst.terrain_locked = grp.terrain_locked;
                if let Some(ts_id) = settings.tileset_id {
                    state.active_auto_tileset_id = Some(ts_id);
                }
                state.assistant = asst;
                state.center_auto_mode = super::state::CenterAutoMode::RulesAssistant;
            } else {
                // Reconstruct best-effort settings for legacy wizard groups created before `wizard_settings`.
                let first_rule = grp.rules.first();
                let main_val = first_rule
                    .and_then(|r| {
                        let c = r.size / 2;
                        let v = r.pattern_at(c, c);
                        (v > 0).then_some(v)
                    })
                    .or_else(|| source_values.first().map(|v| v.value))
                    .unwrap_or(1);
                let mut asst =
                    super::state::RulesAssistantState::for_layer(def.id, main_val, &grp.name);
                asst.editing_group_id = Some(grp.id);
                asst.terrain_locked = grp.terrain_locked;
                asst.allow_stack = first_rule.is_some_and(|r| !r.break_on_match);
                asst.preset = mv_feature_layers::AutoRuleWizardPreset::AssistantSlots;
                if let Some(ts_id) = first_rule
                    .and_then(|r| r.tile_rects.first())
                    .and_then(|tr| tr.tileset_id)
                {
                    state.active_auto_tileset_id = Some(ts_id);
                }
                for r in &grp.rules {
                    let Some(tile_id) = r
                        .tile_rects
                        .first()
                        .and_then(|tr| tr.tiles.first().copied())
                    else {
                        continue;
                    };
                    let mut rule_coords: Vec<(u8, u8, bool)> = Vec::new();
                    for py in 0..r.size {
                        for px in 0..r.size {
                            let cond = r.pattern_at(px, py);
                            if cond != 0 {
                                rule_coords.push((px, py, cond > 0));
                            }
                        }
                    }
                    if let Some((slot_idx, _)) = mv_feature_layers::AUTOTILE_ASSISTANT_SLOTS
                        .iter()
                        .enumerate()
                        .find(|(_, slot)| {
                            slot.pattern.len() == rule_coords.len()
                                && slot.pattern.iter().all(|p| rule_coords.contains(p))
                        })
                    {
                        asst.slot_tiles.entry(slot_idx).or_insert(tile_id);
                    }
                }
                state.assistant = asst;
                state.center_auto_mode = super::state::CenterAutoMode::RulesAssistant;
            }
        }
        GroupMenuAction::UnlockManual => {
            if grp.terrain_locked {
                return;
            }
            let mut upd = grp.clone();
            upd.uses_wizard = false;
            upd.wizard_settings = None;
            app.execute_command(Box::new(UpdateAutoRuleGroupCommand::new(def.id, upd)));
            state.selected_group_id = Some(grp.id);
            state.selected_rule_id = grp.rules.first().map(|r| r.id);
        }
        GroupMenuAction::AddRule => {
            if grp.terrain_locked || grp.uses_wizard {
                return;
            }
            add_rule_to_group(app, state, def, grp.id, source_values);
        }
        GroupMenuAction::PasteRule => {
            if grp.terrain_locked || grp.uses_wizard {
                return;
            }
            if let Some(mut pasted) = state.copied_rule.clone() {
                pasted.id = super::auto_tile_rule_card::next_rule_id(def);
                let rid = pasted.id;
                app.execute_command(Box::new(AddAutoRuleCommand::new(def.id, grp.id, pasted)));
                state.selected_group_id = Some(grp.id);
                state.selected_rule_id = Some(rid);
                state.center_auto_mode = super::state::CenterAutoMode::RuleEditor;
            }
        }
        GroupMenuAction::Rename => {
            state.selected_group_id = Some(grp.id);
            state.renaming_group_id = Some(grp.id);
            state.group_rename_buf = grp.name.clone();
        }
        GroupMenuAction::ToggleOptional => {
            let mut upd = grp.clone();
            upd.is_optional = !grp.is_optional;
            app.execute_command(Box::new(UpdateAutoRuleGroupCommand::new(def.id, upd)));
        }
        GroupMenuAction::Copy => {
            state.copied_rule_group = Some(grp.clone());
        }
        GroupMenuAction::Cut => {
            state.copied_rule_group = Some(grp.clone());
            app.execute_command(Box::new(RemoveAutoRuleGroupCommand::new(def.id, grp.id)));
        }
        GroupMenuAction::Paste => {
            if let Some(clip) = state.copied_rule_group.clone() {
                let cloned = clone_group_with_new_ids(def, &clip, false);
                let new_gid = cloned.id;
                app.execute_command(Box::new(AddAutoRuleGroupCommand::new(def.id, cloned)));
                state.selected_group_id = Some(new_gid);
            }
        }
        GroupMenuAction::Duplicate => {
            let cloned = clone_group_with_new_ids(def, grp, true);
            let new_gid = cloned.id;
            app.execute_command(Box::new(AddAutoRuleGroupCommand::new(def.id, cloned)));
            state.selected_group_id = Some(new_gid);
        }
        GroupMenuAction::DuplicateAndRemap => {
            let def_val = source_values.first().map(|v| v.value).unwrap_or(1);
            state.group_remap_modal = Some((grp.id, def_val, def_val));
        }
        GroupMenuAction::AssignColor => {
            state.group_color_modal = Some(grp.id);
        }
        GroupMenuAction::ChooseIcon => {
            let icon_ts = grp.icon.as_ref().map(|ic| ic.tileset_id);
            if let Some(picker) = configure_layer_tile_picker(app, state, def, icon_ts, None) {
                state.group_icon_picker = Some((grp.id, picker));
            }
        }
        GroupMenuAction::RemoveIcon => {
            let mut upd = grp.clone();
            upd.icon = None;
            app.execute_command(Box::new(UpdateAutoRuleGroupCommand::new(def.id, upd)));
        }
        GroupMenuAction::OutOfBoundsPolicy => {
            state.group_oob_modal = Some(grp.id);
        }
        // The biome row only opens a submenu; it never returns an action.
        GroupMenuAction::BiomeFilter => {}
        GroupMenuAction::SetBiomeMode(mode) => {
            let mut upd = latest_group(app, def, grp);
            upd.biome_requirement_mode = mode;
            app.execute_command(Box::new(UpdateAutoRuleGroupCommand::new(def.id, upd)));
        }
        GroupMenuAction::ToggleBiomeValue(index) => {
            let Some(value) = super::auto_tile_modifiers::resolve_layer_biome_enum(app, def)
                .and_then(|enum_def| enum_def.values.get(index).cloned())
            else {
                return;
            };
            let mut upd = latest_group(app, def, grp);
            if let Some(pos) = upd
                .required_biome_values
                .iter()
                .position(|selected| selected == &value.id)
            {
                upd.required_biome_values.remove(pos);
            } else {
                upd.required_biome_values.push(value.id);
            }
            app.execute_command(Box::new(UpdateAutoRuleGroupCommand::new(def.id, upd)));
        }
        GroupMenuAction::Delete => {
            app.execute_command(Box::new(RemoveAutoRuleGroupCommand::new(def.id, grp.id)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mv_core::defs::{EnumDef, EnumValueDef, TilesetDef};
    use mv_core::id::{AutoRuleGroupId, EnumDefId, LayerDefId, TilesetDefId};
    use mv_core::layer::LayerKind;
    use mv_core::project::Project;

    #[test]
    fn fleiya_group_menu_uses_title_case_without_ldtk_all_caps() {
        let mut grp = AutoLayerRuleGroup::new(AutoRuleGroupId(1), "Walls");
        grp.uses_wizard = true;
        let items = build_group_menu_items(&grp, true, true, None, &[]);
        let labels: Vec<&str> = items.iter().filter_map(|it| it.label()).collect();
        assert!(labels.contains(&"Unlock Manual Rules"));
        assert!(labels.contains(&"Choose Group Icon..."));
        assert!(labels.contains(&"Out-of-Bounds Policy..."));
        assert!(!labels.iter().any(|l| *l == l.to_uppercase()));
    }

    /// Flattens checks nested inside scrollable sections.
    fn collect_checks(items: &[MenuItem<GroupMenuAction>]) -> Vec<(&str, bool)> {
        let mut checks = Vec::new();
        for item in items {
            match item {
                MenuItem::Check { label, checked, .. } => checks.push((label.as_str(), *checked)),
                MenuItem::Scroll { items: block, .. } => checks.extend(collect_checks(block)),
                _ => {}
            }
        }
        checks
    }

    #[test]
    fn biome_menu_marks_active_mode_and_values() {
        let mut grp = AutoLayerRuleGroup::new(AutoRuleGroupId(1), "G1");
        grp.biome_requirement_mode = BiomeRequirementMode::Exclude;
        grp.required_biome_values.push("desert".to_string());
        let enum_def = biome_enum_fixture();

        let items = biome_menu_items(&grp, Some(&enum_def), &[]);
        let checks = collect_checks(&items);

        assert!(checks.contains(&("Require any of", false)));
        assert!(checks.contains(&("Exclude none of", true)));
        assert!(checks.contains(&("Forest", false)));
        assert!(checks.contains(&("Desert", true)));

        // The enum name is shown as an uppercase section heading.
        assert!(items.iter().any(|item| item.label() == Some("BIOME")));
    }

    #[test]
    fn biome_values_are_scrollable_and_always_show_an_icon() {
        let grp = AutoLayerRuleGroup::new(AutoRuleGroupId(1), "G1");
        let mut enum_def = EnumDef::new(EnumDefId(5), "Biome");
        for i in 0..40 {
            enum_def.values.push(EnumValueDef {
                id: format!("value_{i}"),
                name: format!("Value {i}"),
                color: [10, 20, 30, 255],
                tile: None,
            });
        }

        let items = biome_menu_items(&grp, Some(&enum_def), &[]);
        let scroll = items
            .iter()
            .find_map(|item| match item {
                MenuItem::Scroll { items: block, .. } => Some(block),
                _ => None,
            })
            .expect("biome values must live in a scrollable section");
        assert_eq!(scroll.len(), enum_def.values.len());
        for item in scroll {
            match item {
                MenuItem::Check {
                    icon: Some(MenuCheckIcon::Swatch(color)),
                    ..
                } => assert_eq!(*color, Color32::from_rgba_unmultiplied(10, 20, 30, 255)),
                _ => panic!("every biome value must carry an icon"),
            }
        }
    }

    #[test]
    fn resolvable_value_icons_fall_back_to_swatches() {
        let mut project = Project::new("test");
        let mut enum_def = biome_enum_fixture();
        enum_def.values[0].tile = Some(mv_core::layer::TileRef::new(TilesetDefId(99), 3));
        project.defs.enums.push(enum_def.clone());
        let app = ShellApp::new(project);
        let ctx = egui::Context::default();
        let icons = resolve_biome_value_icons(&app, &ctx, &enum_def);
        assert_eq!(icons.len(), enum_def.values.len());
        assert!(
            icons
                .iter()
                .all(|icon| matches!(icon, MenuCheckIcon::Swatch(_))),
            "missing tilesets/textures must fall back to swatches"
        );
    }

    #[test]
    fn biome_menu_without_enum_explains_what_to_do() {
        let grp = AutoLayerRuleGroup::new(AutoRuleGroupId(1), "G1");
        let items = biome_menu_items(&grp, None, &[]);
        assert!(items
            .iter()
            .any(|item| item.label() == Some("No Biome Enum assigned")));
        assert!(items
            .iter()
            .any(|item| item.label() == Some("Assign one in LAYERS DEF")));
        let check_count = items
            .iter()
            .filter(|item| matches!(item, MenuItem::Check { .. }))
            .count();
        assert_eq!(
            check_count, 2,
            "without an enum only the two requirement-mode checks are shown"
        );
    }

    #[test]
    fn biome_menu_actions_update_group_through_commands() {
        let enum_def = biome_enum_fixture();
        let mut project = Project::new("test");
        project.defs.enums.push(enum_def.clone());

        let mut layer = LayerDef::new(LayerDefId(1), "Int", LayerKind::IntGrid);
        layer.biome_enum_id = Some(enum_def.id);
        let grp = AutoLayerRuleGroup::new(AutoRuleGroupId(1), "G1");
        layer.auto_rule_groups.push(grp.clone());
        project.defs.layers.push(layer.clone());

        let mut app = ShellApp::new(project);
        let mut state = LayerViewState::default();

        execute_group_menu_action(
            &mut app,
            &mut state,
            &layer,
            &grp,
            &[],
            GroupMenuAction::ToggleBiomeValue(1),
        );
        apply_pending_commands(&mut app);
        let updated = app
            .project
            .defs
            .layer(layer.id)
            .and_then(|def| def.rule_group(grp.id))
            .cloned()
            .expect("group should exist");
        assert_eq!(updated.required_biome_values, vec!["desert".to_string()]);

        execute_group_menu_action(
            &mut app,
            &mut state,
            &layer,
            &grp,
            &[],
            GroupMenuAction::SetBiomeMode(BiomeRequirementMode::Exclude),
        );
        apply_pending_commands(&mut app);
        let updated = app
            .project
            .defs
            .layer(layer.id)
            .and_then(|def| def.rule_group(grp.id))
            .cloned()
            .expect("group should exist");
        assert_eq!(
            updated.biome_requirement_mode,
            BiomeRequirementMode::Exclude
        );

        // Toggling the same value again removes it.
        execute_group_menu_action(
            &mut app,
            &mut state,
            &layer,
            &updated,
            &[],
            GroupMenuAction::ToggleBiomeValue(1),
        );
        apply_pending_commands(&mut app);
        let updated = app
            .project
            .defs
            .layer(layer.id)
            .and_then(|def| def.rule_group(grp.id))
            .cloned()
            .expect("group should exist");
        assert!(updated.required_biome_values.is_empty());
    }

    fn apply_pending_commands(app: &mut ShellApp) {
        for mut cmd in std::mem::take(&mut app.pending_commands) {
            cmd.apply(&mut app.project).expect("command should apply");
        }
    }

    fn biome_enum_fixture() -> EnumDef {
        let mut enum_def = EnumDef::new(EnumDefId(5), "Biome");
        enum_def.values.push(EnumValueDef {
            id: "forest".to_string(),
            name: "Forest".to_string(),
            color: [40, 120, 60, 255],
            tile: None,
        });
        enum_def.values.push(EnumValueDef {
            id: "desert".to_string(),
            name: "Desert".to_string(),
            color: [200, 170, 90, 255],
            tile: None,
        });
        enum_def
    }

    #[test]
    fn group_icon_menu_action_populates_floating_combobox_tilesets() {
        let mut project = Project::new("test");
        project.defs.tilesets.push(TilesetDef {
            id: TilesetDefId(1),
            name: "Dungeon".to_string(),
            ..Default::default()
        });
        project.defs.tilesets.push(TilesetDef {
            id: TilesetDefId(2),
            name: "Props".to_string(),
            ..Default::default()
        });
        let mut layer = LayerDef::new(LayerDefId(1), "Int", LayerKind::IntGrid);
        layer.tileset_id = Some(TilesetDefId(1));
        let grp = AutoLayerRuleGroup::new(AutoRuleGroupId(1), "G1");
        layer.auto_rule_groups.push(grp.clone());
        project.defs.layers.push(layer.clone());

        let app = ShellApp::new(project);
        let mut state = LayerViewState::default();
        execute_group_menu_action(
            &mut ShellApp::new(app.project.clone()),
            &mut state,
            &layer,
            &grp,
            &[],
            GroupMenuAction::ChooseIcon,
        );
        let (_, picker) = state
            .group_icon_picker
            .expect("group icon picker should open");
        assert_eq!(picker.available_tilesets.len(), 1);
        assert!(picker.available_tilesets[0].1.contains("(DEFAULT)"));
        assert_eq!(picker.project_tilesets.len(), 1);
        assert_eq!(picker.project_tilesets[0].1, "Props");
    }
}
