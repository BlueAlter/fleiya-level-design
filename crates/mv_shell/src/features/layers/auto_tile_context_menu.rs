//! Pointer-anchored context menus for the `AUTO TILE` workspace panels.

use egui::{Context, Id, Key, Pos2, Ui};
use mv_canvas::icons::Icon;
use mv_canvas::theme::Tokens;
use mv_core::auto_rules::{AutoLayerRuleGroup, ExcludeTileDef};
use mv_core::defs::LayerDef;
use mv_core::id::{AutoRuleGroupId, AutoRuleId, LayerDefId};
use mv_feature_layers::AddAutoRuleGroupCommand;

use super::auto_tile_groups_col::clone_group_with_new_ids;
use super::auto_tile_rule_card::{execute_rule_menu_action, rule_menu_items, RuleMenuAction};
use super::auto_tile_tab::AutoTileResolved;
use super::exclude_tiles_col::{
    context_menu_items as exclude_menu_items,
    execute_context_menu_action as execute_exclude_action, ExcludeMenuAction,
};
use super::group_context_menu::{execute_group_menu_action, group_menu_items, GroupMenuAction};
use super::state::{CenterAutoMode, LayerViewState};
use crate::features::editor::shell_app::ShellApp;
use crate::shared::ui::context_menu::{show_context_menu_contents, ContextMenuTheme, MenuItem};

/// The panel item that owns the currently open pointer context menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum AutoTileContextTarget {
    ExcludePanel,
    ExcludeItem(u32),
    RulesPanel,
    Group(AutoRuleGroupId),
    Rule {
        group: AutoRuleGroupId,
        rule: AutoRuleId,
    },
}

#[derive(Clone, Copy, Debug)]
struct PointerMenuRequest {
    layer_id: LayerDefId,
    pos: Pos2,
    target: AutoTileContextTarget,
    serial: u64,
}

enum PointerMenuOutcome<T> {
    Action(T),
    Dismissed,
    Open,
}

fn request_state_id() -> Id {
    Id::new("auto_tile_pointer_context_menu_request")
}

fn serial_state_id() -> Id {
    Id::new("auto_tile_pointer_context_menu_serial")
}

/// Returns the pointer position when a secondary click happened this frame.
pub(super) fn secondary_click_pos(ui: &Ui) -> Option<Pos2> {
    if ui.input(|i| i.pointer.secondary_clicked()) {
        ui.input(|i| i.pointer.interact_pos())
    } else {
        None
    }
}

/// Opens (or replaces) the pointer context menu for `target`.
pub(super) fn request_pointer_menu(
    ctx: &Context,
    layer_id: LayerDefId,
    target: AutoTileContextTarget,
    pos: Pos2,
) {
    let serial = ctx.data_mut(|d| {
        let next = d
            .get_temp::<u64>(serial_state_id())
            .unwrap_or(0)
            .wrapping_add(1);
        d.insert_temp(serial_state_id(), next);
        next
    });
    ctx.data_mut(|d| {
        d.insert_temp(
            request_state_id(),
            PointerMenuRequest {
                layer_id,
                pos,
                target,
                serial,
            },
        );
    });
}

/// Clears the active pointer context menu request.
pub(super) fn clear_pointer_menu(ctx: &Context) {
    ctx.data_mut(|d| d.remove::<PointerMenuRequest>(request_state_id()));
}

fn render_pointer_menu<T: Clone + PartialEq>(
    ctx: &Context,
    t: &Tokens,
    request: &PointerMenuRequest,
    items: &[MenuItem<T>],
) -> PointerMenuOutcome<T> {
    let theme = ContextMenuTheme::default();
    let menu_w = theme.compute_menu_width(ctx, items);
    let mut picked = None;
    let area_resp = egui::Area::new(Id::new((
        "auto_tile_pointer_context_menu_area",
        request.serial,
    )))
    .order(egui::Order::Foreground)
    .fixed_pos(request.pos)
    .show(ctx, |ui| {
        theme.frame(t).show(ui, |ui| {
            picked = show_context_menu_contents(ui, &theme, t, menu_w, items);
        });
    });

    let pressed_outside = ctx.input(|i| {
        i.pointer.any_pressed()
            && i.pointer
                .interact_pos()
                .is_some_and(|pos| !area_resp.response.rect.contains(pos))
    });
    let escaped = ctx.input(|i| i.key_pressed(Key::Escape));

    if let Some(action) = picked {
        PointerMenuOutcome::Action(action)
    } else if pressed_outside || escaped {
        clear_pointer_menu(ctx);
        PointerMenuOutcome::Dismissed
    } else {
        PointerMenuOutcome::Open
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RulesPanelMenuAction {
    AddGroup,
    PasteGroup,
}

fn rules_panel_menu_items(state: &LayerViewState) -> Vec<MenuItem<RulesPanelMenuAction>> {
    vec![
        MenuItem::action(
            RulesPanelMenuAction::AddGroup,
            "Create Empty Group",
            Icon::Folder,
        ),
        MenuItem::separator(),
        MenuItem::action_enabled(
            state.copied_rule_group.is_some(),
            RulesPanelMenuAction::PasteGroup,
            "Paste Group",
            Icon::Paste,
        ),
    ]
}

fn execute_rules_panel_action(
    app: &mut ShellApp,
    state: &mut LayerViewState,
    def: &LayerDef,
    action: RulesPanelMenuAction,
) {
    match action {
        RulesPanelMenuAction::AddGroup => {
            let gid = AutoRuleGroupId(
                def.auto_rule_groups
                    .iter()
                    .map(|g| g.id.0)
                    .max()
                    .unwrap_or(0)
                    .saturating_add(1),
            );
            let grp = AutoLayerRuleGroup::new(gid, format!("Group_{}", gid.0));
            app.execute_command(Box::new(AddAutoRuleGroupCommand::new(def.id, grp)));
            state.selected_group_id = Some(gid);
            state.selected_rule_id = None;
            state.center_auto_mode = CenterAutoMode::RuleEditor;
        }
        RulesPanelMenuAction::PasteGroup => {
            if let Some(clip) = state.copied_rule_group.clone() {
                let cloned = clone_group_with_new_ids(def, &clip, false);
                let new_gid = cloned.id;
                app.execute_command(Box::new(AddAutoRuleGroupCommand::new(def.id, cloned)));
                state.selected_group_id = Some(new_gid);
                state.selected_rule_id = None;
                state.center_auto_mode = CenterAutoMode::RuleEditor;
            }
        }
    }
}

/// Renders the one active pointer context menu for the current Auto-Tile layer.
pub(super) fn render_auto_tile_context_menu(
    app: &mut ShellApp,
    ctx: &Context,
    t: &Tokens,
    state: &mut LayerViewState,
    def: &LayerDef,
    auto_ctx: &AutoTileResolved,
) {
    let Some(request) = ctx.data(|d| d.get_temp::<PointerMenuRequest>(request_state_id())) else {
        return;
    };
    let modal_open = state.group_color_modal.is_some()
        || state.group_oob_modal.is_some()
        || state.group_remap_modal.is_some();
    if request.layer_id != def.id
        || !auto_ctx.interactive
        || state.center_auto_mode == CenterAutoMode::RulesAssistant
        || modal_open
    {
        clear_pointer_menu(ctx);
        return;
    }

    let target = match request.target {
        AutoTileContextTarget::Rule { group, .. }
            if def
                .rule_group(group)
                .is_some_and(|grp| grp.uses_wizard || grp.terrain_locked) =>
        {
            AutoTileContextTarget::Group(group)
        }
        other => other,
    };

    match target {
        AutoTileContextTarget::ExcludePanel | AutoTileContextTarget::ExcludeItem(_) => {
            let item: Option<ExcludeTileDef> = match target {
                AutoTileContextTarget::ExcludeItem(uid) => {
                    def.exclude_tiles.iter().find(|e| e.uid == uid).cloned()
                }
                _ => None,
            };
            if matches!(target, AutoTileContextTarget::ExcludeItem(_)) && item.is_none() {
                clear_pointer_menu(ctx);
                return;
            }
            let item_ref = item.as_ref();
            let items: Vec<MenuItem<ExcludeMenuAction>> =
                exclude_menu_items(state, def, target, item_ref);
            if let PointerMenuOutcome::Action(action) =
                render_pointer_menu(ctx, t, &request, &items)
            {
                clear_pointer_menu(ctx);
                execute_exclude_action(app, state, def, target, item, action);
            }
        }
        AutoTileContextTarget::RulesPanel => {
            let items = rules_panel_menu_items(state);
            if let PointerMenuOutcome::Action(action) =
                render_pointer_menu(ctx, t, &request, &items)
            {
                clear_pointer_menu(ctx);
                execute_rules_panel_action(app, state, def, action);
            }
        }
        AutoTileContextTarget::Group(gid) => {
            let Some(grp) = def.rule_group(gid).cloned() else {
                clear_pointer_menu(ctx);
                return;
            };
            let items: Vec<MenuItem<GroupMenuAction>> =
                group_menu_items(app, ctx, state, def, &grp);
            if let PointerMenuOutcome::Action(action) =
                render_pointer_menu(ctx, t, &request, &items)
            {
                if !matches!(
                    action,
                    GroupMenuAction::SetBiomeMode(_) | GroupMenuAction::ToggleBiomeValue(_)
                ) {
                    clear_pointer_menu(ctx);
                }
                execute_group_menu_action(app, state, def, &grp, &auto_ctx.source_values, action);
            }
        }
        AutoTileContextTarget::Rule { group, rule } => {
            let Some(grp) = def.rule_group(group).cloned() else {
                clear_pointer_menu(ctx);
                return;
            };
            let Some(rule_def) = grp.rule(rule).cloned() else {
                clear_pointer_menu(ctx);
                return;
            };
            let items: Vec<MenuItem<RuleMenuAction>> = rule_menu_items(state);
            if let PointerMenuOutcome::Action(action) =
                render_pointer_menu(ctx, t, &request, &items)
            {
                clear_pointer_menu(ctx);
                execute_rule_menu_action(app, state, def, &grp, &rule_def, action);
            }
        }
    }
}
