//! Editor appearance settings: theme picker and preference conversion helpers.

use egui::{RichText, Ui};
use lc_canvas::theme::{self, ThemeChoice};
use lc_io::ThemePreference;

use crate::features::editor::shell_app::ShellApp;

/// Name of the single bundled editor theme.
pub const THEME_LABEL: &str = "Studio";

/// Converts a serialized [`ThemePreference`] into a [`ThemeChoice`].
///
/// The editor exposes one palette with three modes. Legacy palette preferences
/// from older preference files are folded into the matching Studio mode so a
/// project never starts with a palette the picker cannot show.
pub const fn theme_choice_from_pref(pref: ThemePreference) -> ThemeChoice {
    match pref {
        ThemePreference::System => ThemeChoice::System,
        ThemePreference::Dark
        | ThemePreference::ProDark
        | ThemePreference::ProMedium
        | ThemePreference::SoftDark
        | ThemePreference::SolarizedDark => ThemeChoice::Dark,
        ThemePreference::Light | ThemePreference::ProLight | ThemePreference::SoftLight => {
            ThemeChoice::Light
        }
    }
}

/// Converts a [`ThemeChoice`] into a serializable [`ThemePreference`].
pub const fn theme_pref_from_choice(choice: ThemeChoice) -> ThemePreference {
    match choice {
        ThemeChoice::System => ThemePreference::System,
        ThemeChoice::Dark => ThemePreference::Dark,
        ThemeChoice::Light => ThemePreference::Light,
        ThemeChoice::ProDark => ThemePreference::ProDark,
        ThemeChoice::ProMedium => ThemePreference::ProMedium,
        ThemeChoice::ProLight => ThemePreference::ProLight,
        ThemeChoice::SoftDark => ThemePreference::SoftDark,
        ThemeChoice::SoftLight => ThemePreference::SoftLight,
        ThemeChoice::SolarizedDark => ThemePreference::SolarizedDark,
    }
}

/// The top-bar appearance picker menu.
pub fn theme_menu(ui: &mut Ui, app: &mut ShellApp) {
    let t = theme::Tokens::get(ui.ctx());
    let label = RichText::new("THEME")
        .font(egui::FontId::new(
            theme::HUD_SIZE,
            theme::mono_for(ui.ctx()),
        ))
        .color(t.muted);
    ui.menu_button(label, |ui| {
        for choice in ThemeChoice::MODES {
            if ui
                .selectable_label(app.theme_choice == choice, choice.mode_label())
                .clicked()
            {
                app.set_theme(ui.ctx(), choice);
                ui.close();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use lc_io::ThemePreference;

    #[test]
    fn legacy_palettes_fold_into_studio_modes() {
        assert_eq!(
            theme_choice_from_pref(ThemePreference::ProDark),
            ThemeChoice::Dark
        );
        assert_eq!(
            theme_choice_from_pref(ThemePreference::ProMedium),
            ThemeChoice::Dark
        );
        assert_eq!(
            theme_choice_from_pref(ThemePreference::SoftDark),
            ThemeChoice::Dark
        );
        assert_eq!(
            theme_choice_from_pref(ThemePreference::SolarizedDark),
            ThemeChoice::Dark
        );
        assert_eq!(
            theme_choice_from_pref(ThemePreference::ProLight),
            ThemeChoice::Light
        );
        assert_eq!(
            theme_choice_from_pref(ThemePreference::SoftLight),
            ThemeChoice::Light
        );
        assert_eq!(
            theme_choice_from_pref(ThemePreference::System),
            ThemeChoice::System
        );
    }
}
