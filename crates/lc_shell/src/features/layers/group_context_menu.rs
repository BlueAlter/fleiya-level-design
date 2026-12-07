//! Fleiya-style context menu for Auto-Tile Rule Groups (`⋮` button and right-click).

use egui::Ui;
use lc_canvas::icons::Icon;
use lc_core::auto_rules::{AutoLayerRuleGroup, BiomeRequirementMode};
use lc_core::defs::{EnumDef, IntGridValueDef, LayerDef};
use lc_feature_layers::{
    AddAutoRuleGroupCommand, RemoveAutoRuleGroupCommand, UpdateAutoRuleGroupCommand,
};

use super::auto_tile_groups_col::{add_rule_to_group, clone_group_with_new_ids};
use super::auto_tile_rule_card::configure_layer_tile_picker;
use super::state::LayerViewState;
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::context_menu::{show_context_menu, MenuAnchor, MenuItem};

/// Actions supported on an Auto-Tile rule group in Fleiya's context menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupMenuAction {
    UnlockManual,
    AddRule,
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

/// Builds the nested biome-condition menu for `grp`.
///
/// The first section selects the requirement mode, the rest toggles enum values.
/// When the layer has no biome enum assigned, the submenu only explains what to do.
pub fn biome_menu_items(
    grp: &AutoLayerRuleGroup,
    biome_enum: Option<&EnumDef>,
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
            for (index, value) in enum_def.values.iter().enumerate() {
                items.push(MenuItem::check(
                    GroupMenuAction::ToggleBiomeValue(index),
                    value.name.clone(),
                    grp.required_biome_values
                        .iter()
                        .any(|selected| selected == &value.id),
                ));
            }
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
    biome_enum: Option<&EnumDef>,
) -> Vec<MenuItem<GroupMenuAction>> {
    let mut items = Vec::new();
    if grp.uses_wizard {
        items.push(MenuItem::action(
            GroupMenuAction::UnlockManual,
            "Unlock Manual Rules",
            Icon::Unlock,
        ));
    } else {
        items.push(MenuItem::action(
            GroupMenuAction::AddRule,
            "Add Rule",
            Icon::Add,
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
    if has_clipboard {
        items.push(MenuItem::action(
            GroupMenuAction::Paste,
            "Paste Group",
            Icon::Paste,
        ));
    }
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
        biome_menu_items(grp, biome_enum),
    ));
    items.push(MenuItem::separator());
    items.push(MenuItem::destructive(
        GroupMenuAction::Delete,
        "Delete Group",
        Icon::Delete,
    ));
    items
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
    let biome_enum = super::auto_tile_modifiers::resolve_layer_biome_enum(app, def);
    let items = build_group_menu_items(grp, state.copied_rule_group.is_some(), biome_enum.as_ref());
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
        GroupMenuAction::UnlockManual => {
            let mut upd = grp.clone();
            upd.uses_wizard = false;
            app.execute_command(Box::new(UpdateAutoRuleGroupCommand::new(def.id, upd)));
            state.selected_group_id = Some(grp.id);
            state.selected_rule_id = grp.rules.first().map(|r| r.id);
        }
        GroupMenuAction::AddRule => {
            add_rule_to_group(app, state, def, grp.id, source_values);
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
    use lc_core::defs::{EnumDef, EnumValueDef, TilesetDef};
    use lc_core::id::{AutoRuleGroupId, EnumDefId, LayerDefId, TilesetDefId};
    use lc_core::layer::LayerKind;
    use lc_core::project::Project;

    #[test]
    fn fleiya_group_menu_uses_title_case_without_ldtk_all_caps() {
        let mut grp = AutoLayerRuleGroup::new(AutoRuleGroupId(1), "Walls");
        grp.uses_wizard = true;
        let items = build_group_menu_items(&grp, true, None);
        let labels: Vec<&str> = items.iter().filter_map(|it| it.label()).collect();
        assert!(labels.contains(&"Unlock Manual Rules"));
        assert!(labels.contains(&"Choose Group Icon..."));
        assert!(labels.contains(&"Out-of-Bounds Policy..."));
        assert!(!labels.iter().any(|l| *l == l.to_uppercase()));
    }

    #[test]
    fn biome_menu_marks_active_mode_and_values() {
        let mut grp = AutoLayerRuleGroup::new(AutoRuleGroupId(1), "G1");
        grp.biome_requirement_mode = BiomeRequirementMode::Exclude;
        grp.required_biome_values.push("desert".to_string());
        let enum_def = biome_enum_fixture();

        let items = biome_menu_items(&grp, Some(&enum_def));
        let checks: Vec<(&str, bool)> = items
            .iter()
            .filter_map(|item| match item {
                MenuItem::Check { label, checked, .. } => Some((label.as_str(), *checked)),
                _ => None,
            })
            .collect();

        assert!(checks.contains(&("Require any of", false)));
        assert!(checks.contains(&("Exclude none of", true)));
        assert!(checks.contains(&("Forest", false)));
        assert!(checks.contains(&("Desert", true)));

        // The enum name is shown as an uppercase section heading.
        assert!(items.iter().any(|item| item.label() == Some("BIOME")));
    }

    #[test]
    fn biome_menu_without_enum_explains_what_to_do() {
        let grp = AutoLayerRuleGroup::new(AutoRuleGroupId(1), "G1");
        let items = biome_menu_items(&grp, None);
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
        use lc_core::command::Command;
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
