//! Headless integration tests for the Settings Workspace (`AppMode::Settings`),
//! custom keybinding dispatch, and project settings commands.

use egui::{vec2, Context, Event, Key, Modifiers, Pos2, RawInput, Rect};
use mv_canvas::theme::{self, ThemeChoice, Tokens};
use mv_core::command::DocKind;
use mv_core::project::Project;
use mv_core::{ProjectSettings, RenameProjectCommand, UpdateProjectSettingsCommand};
use mv_io::{ShortcutAction, ShortcutBinding, ShortcutKey, ThemeFamilyPreference, ThemePreference};
use mv_shell::features::editor::app_mode::{render_workspace_rail, AppMode};
use mv_shell::features::editor::menu::handle_global_shortcuts;
use mv_shell::features::settings::SettingsCategory;
use mv_shell::shared::ui::def_workspace::{def_panel_width, DEF_FOOTER_HEIGHT};
use mv_shell::ShellApp;

fn run_key_frame(ctx: &Context, key: Key, modifiers: Modifiers) {
    let mut raw_input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0))),
        ..Default::default()
    };
    raw_input.events.push(Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    });
    let mut out = ctx.run_ui(raw_input, |_| {});
    out.textures_delta.clear();
}

#[test]
fn ctrl_6_and_ctrl_comma_switch_to_settings_workspace() {
    let ctx = Context::default();
    theme::install_fonts(&ctx);
    theme::apply(&ctx, ThemeChoice::Dark);

    let mut app = ShellApp::new(Project::new("Settings Nav"));
    assert_eq!(app.active_mode, AppMode::Editor);
    assert_eq!(AppMode::Settings.workspace_title(), "SETTINGS WORKSPACE");

    run_key_frame(&ctx, Key::Num6, Modifiers::CTRL);
    handle_global_shortcuts(&mut app, &ctx);
    assert_eq!(app.active_mode, AppMode::Settings);

    app.active_mode = AppMode::Enums;
    run_key_frame(&ctx, Key::Comma, Modifiers::CTRL);
    handle_global_shortcuts(&mut app, &ctx);
    assert_eq!(app.active_mode, AppMode::Settings);
}

#[test]
fn rail_highlights_settings_button_when_settings_mode_active() {
    let ctx = Context::default();
    theme::install_fonts(&ctx);
    theme::apply(&ctx, ThemeChoice::Dark);
    let t = Tokens::get(&ctx);

    let mut active_mode = AppMode::Settings;
    let raw_input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(44.0, 768.0))),
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw_input, |ui| {
        render_workspace_rail(ui, &mut active_mode, false, true, &t);
    });
    out.textures_delta.clear();

    let accent_count = out
        .shapes
        .iter()
        .filter(|clipped| matches!(&clipped.shape, egui::Shape::Rect(r) if r.fill == t.accent))
        .count();
    assert_eq!(
        accent_count, 1,
        "Exactly one rail button (Settings) must be highlighted when AppMode::Settings is active"
    );
}

#[test]
fn settings_workspace_renders_every_category_and_search_without_panicking() {
    let ctx = Context::default();
    theme::install_fonts(&ctx);
    theme::apply(&ctx, ThemeChoice::Dark);

    let mut app = ShellApp::new(Project::new("Settings Render"));
    app.active_mode = AppMode::Settings;

    for category in SettingsCategory::ALL {
        app.settings_view_state.selected_category = category;
        app.settings_view_state.search_query.clear();
        let raw_input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(raw_input, |ui| {
            app.ui(ui);
        });
        out.textures_delta.clear();
        assert!(!out.shapes.is_empty());
    }

    // Search filtering path
    app.settings_view_state.search_query = "grid".to_string();
    let raw_input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0))),
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw_input, |ui| {
        app.ui(ui);
    });
    out.textures_delta.clear();
    assert!(!out.shapes.is_empty());
}

#[test]
fn settings_left_header_is_centred_and_the_footer_is_outlined() {
    let ctx = Context::default();
    theme::install_fonts(&ctx);
    theme::apply(&ctx, ThemeChoice::Dark);

    let mut app = ShellApp::new(Project::new("Settings Chrome"));
    app.active_mode = AppMode::Settings;
    app.settings_view_state.selected_category = SettingsCategory::General;

    let raw_input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0))),
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw_input, |ui| {
        app.ui(ui);
    });
    out.textures_delta.clear();

    let rail_width = 44.0;
    let left_panel_right = rail_width + def_panel_width();
    let header = out
        .shapes
        .iter()
        .find_map(|clipped| {
            if let egui::Shape::Text(t) = &clipped.shape {
                if t.galley.text() == "SETTINGS" {
                    return Some(t);
                }
            }
            None
        })
        .expect("the left SETTINGS header must render");
    let header_center_x = header.pos.x + header.galley.size().x / 2.0;
    let expected_center_x = (rail_width + left_panel_right) / 2.0;
    assert!(
        (header_center_x - expected_center_x).abs() < 1.0,
        "SETTINGS header must be centred in the left panel, got {header_center_x} instead of {expected_center_x}"
    );

    let footer = out
        .shapes
        .iter()
        .find_map(|clipped| {
            if let egui::Shape::Rect(r) = &clipped.shape {
                if r.stroke.width > 0.0
                    && (r.rect.height() - DEF_FOOTER_HEIGHT).abs() < 0.5
                    && r.rect.max.y <= 768.0
                    && r.rect.max.y >= 700.0
                    && r.rect.min.x >= rail_width - 0.5
                {
                    return Some(r.rect);
                }
            }
            None
        })
        .expect("the Settings footer must paint an outline");
    assert!(
        (footer.min.x - left_panel_right).abs() < 1.0,
        "the footer outline must start at the left panel edge, got {footer:?}"
    );
}

#[test]
fn custom_keybinding_dispatch_uses_rebound_shortcut() {
    let ctx = Context::default();
    let mut app = ShellApp::new(Project::new("Custom Shortcuts"));

    // Rebind WorkspaceSettings from Ctrl+6 to F9
    app.preferences.shortcuts.set(
        ShortcutAction::WorkspaceSettings,
        ShortcutBinding::new(ShortcutKey::F9, false, false, false),
    );

    // Old Ctrl+6 must no longer trigger Settings
    run_key_frame(&ctx, Key::Num6, Modifiers::CTRL);
    handle_global_shortcuts(&mut app, &ctx);
    assert_eq!(app.active_mode, AppMode::Editor);

    // New F9 must switch to Settings
    run_key_frame(&ctx, Key::F9, Modifiers::NONE);
    handle_global_shortcuts(&mut app, &ctx);
    assert_eq!(app.active_mode, AppMode::Settings);

    // While capturing a shortcut inside Settings, global shortcuts are suppressed
    app.active_mode = AppMode::Settings;
    app.settings_view_state.capturing_shortcut = Some(ShortcutAction::WorkspaceEnums);
    run_key_frame(&ctx, Key::Num5, Modifiers::CTRL);
    handle_global_shortcuts(&mut app, &ctx);
    assert_eq!(app.active_mode, AppMode::Settings);
}

#[test]
fn set_theme_syncs_preferences_and_project_commands_are_undoable() {
    let ctx = Context::default();
    let mut app = ShellApp::new(Project::new("InitialName"));

    app.set_theme(&ctx, ThemeChoice::SolarizedDark);
    // Persisted as the Solarized family in dark mode, so the picker can show it.
    assert_eq!(
        app.preferences.appearance.theme_family,
        ThemeFamilyPreference::Solarized
    );
    assert_eq!(app.preferences.appearance.theme, ThemePreference::Dark);

    app.execute_command(Box::new(RenameProjectCommand::new("UpdatedName")));
    app.execute_command(Box::new(UpdateProjectSettingsCommand::new(
        ProjectSettings {
            default_grid_size: glam::UVec2::new(32, 32),
        },
    )));
    app.process_commands_and_events();

    assert_eq!(app.project.name, "UpdatedName");
    assert_eq!(
        app.project.settings.default_grid_size,
        glam::UVec2::new(32, 32)
    );
    assert!(app.is_dirty);

    app.undo();
    assert_eq!(
        app.project.settings.default_grid_size,
        glam::UVec2::new(16, 16)
    );
    app.undo();
    assert_eq!(app.project.name, "InitialName");
}

#[test]
fn project_categories_are_grouped_under_current_project() {
    assert_eq!(SettingsCategory::APPLICATION.len(), 5);
    assert_eq!(SettingsCategory::PROJECT.len(), 4);
    assert_eq!(SettingsCategory::ALL.len(), 9);

    let project_labels: Vec<&str> = SettingsCategory::PROJECT
        .iter()
        .map(|category| category.label())
        .collect();
    assert_eq!(
        project_labels,
        ["General", "Defaults", "Content", "Advanced"]
    );
    assert!(SettingsCategory::PROJECT.iter().all(|c| c.is_project()));
    assert!(SettingsCategory::APPLICATION
        .iter()
        .all(|c| !c.is_project()));

    assert!(!SettingsCategory::ProjectGeneral.is_resettable());
    assert!(SettingsCategory::ProjectDefaults.is_resettable());
    assert!(!SettingsCategory::ProjectContent.is_resettable());
    assert!(!SettingsCategory::ProjectAdvanced.is_resettable());

    for project_category in SettingsCategory::PROJECT {
        assert!(project_category.matches_query("project"));
    }
    assert!(SettingsCategory::Appearance.matches_query("icon set"));
    assert!(SettingsCategory::ProjectAdvanced.matches_query("iid"));
}

#[test]
fn project_settings_document_redirects_to_settings_without_a_tab() {
    let mut app = ShellApp::new(Project::new("RedirectProject"));
    app.active_mode = AppMode::Enums;
    app.settings_view_state.selected_category = SettingsCategory::Appearance;

    app.open_document(DocKind::ProjectSettings);

    assert_eq!(app.active_mode, AppMode::Settings);
    assert_eq!(
        app.settings_view_state.selected_category,
        SettingsCategory::ProjectGeneral
    );
    assert!(app.open_documents.is_empty());
    assert_eq!(app.dock_state.iter_all_tabs().count(), 0);
    assert_eq!(app.session.active_document, None);

    // A project category already selected is preserved when redirecting again.
    app.settings_view_state.selected_category = SettingsCategory::ProjectDefaults;
    app.open_document(DocKind::ProjectSettings);
    assert_eq!(
        app.settings_view_state.selected_category,
        SettingsCategory::ProjectDefaults
    );
    assert!(app.open_documents.is_empty());
}

#[test]
fn project_commands_focus_current_project_settings_without_opening_a_tab() {
    let mut app = ShellApp::new(Project::new("CommandProject"));
    app.active_mode = AppMode::Editor;
    app.settings_view_state.selected_category = SettingsCategory::General;

    app.execute_command(Box::new(RenameProjectCommand::new("RenamedProject")));
    app.process_commands_and_events();

    assert_eq!(app.project.name, "RenamedProject");
    assert_eq!(app.active_mode, AppMode::Settings);
    assert_eq!(
        app.settings_view_state.selected_category,
        SettingsCategory::ProjectGeneral
    );
    assert!(app.open_documents.is_empty());
    assert_eq!(app.dock_state.iter_all_tabs().count(), 0);
    assert_eq!(app.session.active_document, None);

    app.settings_view_state.selected_category = SettingsCategory::ProjectDefaults;
    app.execute_command(Box::new(UpdateProjectSettingsCommand::new(
        ProjectSettings {
            default_grid_size: glam::UVec2::new(24, 24),
        },
    )));
    app.process_commands_and_events();

    assert_eq!(
        app.project.settings.default_grid_size,
        glam::UVec2::new(24, 24)
    );
    assert_eq!(
        app.settings_view_state.selected_category,
        SettingsCategory::ProjectDefaults
    );
    assert!(app.open_documents.is_empty());
}

#[test]
fn current_project_categories_render_with_project_footer() {
    let ctx = Context::default();
    theme::install_fonts(&ctx);
    theme::apply(&ctx, ThemeChoice::Dark);

    let mut app = ShellApp::new(Project::new("Render Project"));
    app.active_mode = AppMode::Settings;
    app.project_path = Some(std::path::PathBuf::from("/tmp/render-project.mvproj"));
    app.settings_view_state.selected_category = SettingsCategory::ProjectGeneral;

    let raw_input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0))),
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw_input, |ui| {
        app.ui(ui);
    });
    out.textures_delta.clear();

    let mut texts = Vec::new();
    fn walk(shape: &egui::Shape, texts: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(text) => texts.push(text.galley.text().to_string()),
            egui::Shape::Vec(children) => {
                for child in children {
                    walk(child, texts);
                }
            }
            _ => {}
        }
    }
    for clipped in &out.shapes {
        walk(&clipped.shape, &mut texts);
    }

    for expected in [
        "APPLICATION",
        "CURRENT PROJECT",
        "General",
        "Defaults",
        "Content",
        "Advanced",
    ] {
        assert!(
            texts.iter().any(|text| text == expected),
            "expected {expected:?} in Settings shapes, got {texts:?}"
        );
    }
    assert!(
        texts
            .iter()
            .any(|text| text.contains("Project changes are undoable")),
        "project footer status must render for CURRENT PROJECT categories: {texts:?}"
    );
}

#[test]
fn settings_rail_button_renders_inside_full_shell_app() {
    let ctx = Context::default();
    theme::install_fonts(&ctx);
    theme::apply(&ctx, ThemeChoice::Dark);
    let t = Tokens::get(&ctx);

    let mut app = ShellApp::new(Project::new("Settings Rail Visibility"));
    app.active_mode = AppMode::Settings;

    let raw_input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0))),
        ..Default::default()
    };
    let mut out = ctx.run_ui(raw_input, |ui| {
        app.ui(ui);
    });
    out.textures_delta.clear();

    let settings_btn_rect = out.shapes.iter().find_map(|clipped| {
        if let egui::Shape::Rect(r) = &clipped.shape {
            if r.fill == t.accent
                && r.rect.max.x <= 44.0
                && (r.rect.width() - 30.0).abs() < 1.0
                && (r.rect.height() - 30.0).abs() < 1.0
            {
                return Some(r.rect);
            }
        }
        None
    });

    let rect = settings_btn_rect.expect("Settings 30x30 button must render inside 44px left rail");
    assert!(
        rect.min.y >= 600.0 && rect.max.y <= 768.0,
        "Settings rail button should be pinned near bottom of 768px rail, got {:?}",
        rect
    );
}
