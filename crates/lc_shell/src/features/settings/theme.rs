//! Editor appearance settings: theme family/mode pickers and preference helpers.

use egui::{RichText, Ui};
use lc_canvas::theme::{self, ThemeFamily, ThemeMode, ThemeSelection};
use lc_io::{ThemeFamilyPreference, ThemePreference};

use crate::features::editor::shell_app::ShellApp;

/// Converts a serialized [`ThemeFamilyPreference`] into a [`ThemeFamily`].
pub const fn theme_family_from_pref(pref: ThemeFamilyPreference) -> ThemeFamily {
    match pref {
        ThemeFamilyPreference::Studio => ThemeFamily::Studio,
        ThemeFamilyPreference::Catppuccin => ThemeFamily::Catppuccin,
        ThemeFamilyPreference::Nord => ThemeFamily::Nord,
        ThemeFamilyPreference::Gruvbox => ThemeFamily::Gruvbox,
        ThemeFamilyPreference::Dracula => ThemeFamily::Dracula,
        ThemeFamilyPreference::TokyoNight => ThemeFamily::TokyoNight,
        ThemeFamilyPreference::OneDark => ThemeFamily::OneDark,
        ThemeFamilyPreference::Solarized => ThemeFamily::Solarized,
        ThemeFamilyPreference::RosePine => ThemeFamily::RosePine,
        ThemeFamilyPreference::Kanagawa => ThemeFamily::Kanagawa,
        ThemeFamilyPreference::Everforest => ThemeFamily::Everforest,
    }
}

/// Converts a [`ThemeFamily`] into its serialized preference.
pub const fn theme_family_pref(family: ThemeFamily) -> ThemeFamilyPreference {
    match family {
        ThemeFamily::Studio => ThemeFamilyPreference::Studio,
        ThemeFamily::Catppuccin => ThemeFamilyPreference::Catppuccin,
        ThemeFamily::Nord => ThemeFamilyPreference::Nord,
        ThemeFamily::Gruvbox => ThemeFamilyPreference::Gruvbox,
        ThemeFamily::Dracula => ThemeFamilyPreference::Dracula,
        ThemeFamily::TokyoNight => ThemeFamilyPreference::TokyoNight,
        ThemeFamily::OneDark => ThemeFamilyPreference::OneDark,
        ThemeFamily::Solarized => ThemeFamilyPreference::Solarized,
        ThemeFamily::RosePine => ThemeFamilyPreference::RosePine,
        ThemeFamily::Kanagawa => ThemeFamilyPreference::Kanagawa,
        ThemeFamily::Everforest => ThemeFamilyPreference::Everforest,
    }
}

/// Converts the persisted theme field into a [`ThemeMode`].
///
/// Older preference files stored a palette here. Those values are folded into
/// the matching dark or light mode, keeping the picker in a state it can show.
pub const fn theme_mode_from_pref(pref: ThemePreference) -> ThemeMode {
    match pref {
        ThemePreference::System => ThemeMode::System,
        ThemePreference::Dark
        | ThemePreference::ProDark
        | ThemePreference::ProMedium
        | ThemePreference::SoftDark
        | ThemePreference::SolarizedDark => ThemeMode::Dark,
        ThemePreference::Light | ThemePreference::ProLight | ThemePreference::SoftLight => {
            ThemeMode::Light
        }
    }
}

/// Converts a [`ThemeMode`] into the persisted theme field.
pub const fn theme_pref_from_mode(mode: ThemeMode) -> ThemePreference {
    match mode {
        ThemeMode::System => ThemePreference::System,
        ThemeMode::Dark => ThemePreference::Dark,
        ThemeMode::Light => ThemePreference::Light,
    }
}

/// Resolves a serialized family and legacy theme value into a selection.
///
/// A pre-family preference file that still points at `SolarizedDark` opens the
/// Solarized family instead of silently losing its palette.
pub fn theme_selection_from_prefs(
    family: ThemeFamilyPreference,
    pref: ThemePreference,
) -> ThemeSelection {
    let family = match (family, pref) {
        (ThemeFamilyPreference::Studio, ThemePreference::SolarizedDark) => ThemeFamily::Solarized,
        _ => theme_family_from_pref(family),
    };
    ThemeSelection {
        family,
        mode: theme_mode_from_pref(pref),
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
        for mode in ThemeMode::ALL {
            if ui
                .selectable_label(app.theme_selection.mode == mode, mode.label())
                .clicked()
            {
                let mut selection = app.theme_selection;
                selection.mode = mode;
                app.set_theme(ui.ctx(), selection);
                ui.close();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_palettes_fold_into_modes() {
        assert_eq!(
            theme_mode_from_pref(ThemePreference::ProDark),
            ThemeMode::Dark
        );
        assert_eq!(
            theme_mode_from_pref(ThemePreference::ProMedium),
            ThemeMode::Dark
        );
        assert_eq!(
            theme_mode_from_pref(ThemePreference::SoftDark),
            ThemeMode::Dark
        );
        assert_eq!(
            theme_mode_from_pref(ThemePreference::SolarizedDark),
            ThemeMode::Dark
        );
        assert_eq!(
            theme_mode_from_pref(ThemePreference::ProLight),
            ThemeMode::Light
        );
        assert_eq!(
            theme_mode_from_pref(ThemePreference::SoftLight),
            ThemeMode::Light
        );
        assert_eq!(
            theme_mode_from_pref(ThemePreference::System),
            ThemeMode::System
        );
    }

    #[test]
    fn legacy_solarized_pref_keeps_its_family() {
        let selection = theme_selection_from_prefs(
            ThemeFamilyPreference::Studio,
            ThemePreference::SolarizedDark,
        );
        assert_eq!(selection.family, ThemeFamily::Solarized);
        assert_eq!(selection.mode, ThemeMode::Dark);

        let selection =
            theme_selection_from_prefs(ThemeFamilyPreference::Nord, ThemePreference::Light);
        assert_eq!(selection.family, ThemeFamily::Nord);
        assert_eq!(selection.mode, ThemeMode::Light);
    }

    #[test]
    fn every_family_round_trips_through_preferences() {
        for family in ThemeFamily::ALL {
            assert_eq!(
                theme_family_from_pref(theme_family_pref(family)),
                family,
                "{} must survive preference round-trip",
                family.label()
            );
        }
        for mode in ThemeMode::ALL {
            assert_eq!(theme_mode_from_pref(theme_pref_from_mode(mode)), mode);
        }
    }
}
