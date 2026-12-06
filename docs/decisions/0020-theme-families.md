# ADR-0020 — Multiple open-source theme families with shared modes

## Context

ADR-0019 reduced the editor to a single Studio palette with System / Dark /
Light modes. The settings picker then only showed `Studio` in its combo box,
which left no way to choose another palette even though the token model already
had room for it. Users asked for a larger set of well-known open-source themes
while keeping the mode buttons that select dark, light, or system.

## Decision

Split appearance into two orthogonal choices:

- **Theme family** — the palette: Studio, Catppuccin, Nord, Gruvbox, Dracula,
  Tokyo Night, One Dark, Solarized, Rosé Pine, Kanagawa, Everforest.
- **Theme mode** — Follow System, Dark, or Light.

Each family ships a dark and a light token set, so every mode works for every
family. The settings Appearance section keeps the theme combo box (now listing
all families) and the three 1:1 icon buttons (monitor, moon, sun), which are not
stretched across the card. The top-bar `THEME` menu lists the modes.

`lc_canvas::theme` owns `ThemeFamily`, `ThemeMode`, and `ThemeSelection`.
`ThemeSelection::tokens(system_is_dark)` resolves the concrete palette.
`theme::apply` accepts anything that converts into a `ThemeSelection`, so
existing call sites that pass a legacy `ThemeChoice` keep working.

Preferences stay backward compatible: `appearance.theme` still stores the
legacy `ThemePreference` value and is now interpreted as the mode, while the new
`appearance.theme_family` field stores the family. Missing fields default to
Studio. A file that still says `theme = "SolarizedDark"` opens the Solarized
family in dark mode instead of losing its palette.

Palette colours come from the upstream projects (MIT licensed) and are stored as
derived token sets: grid, axis, and selection overlays are computed from the
core surface/accent colours so each family only declares semantic colours.

## Consequences

- Eleven families x two modes are available without changing component code,
  because components already read semantic `Tokens`.
- New families are cheap to add: declare a dark and a light palette with
  `palette(...)` and add the family to `ThemeFamily::ALL` plus the preference
  mapping.
- Component tests only exercise Studio and a few explicit palettes; manual
  checks must cover each family at least once (`docs/MANUAL_CHECKS.md`).
- `ThemeFamilyPreference` in `lc_io` mirrors `ThemeFamily`; adding a family
  requires updating both enums and the two mapping functions in
  `settings::theme`.

## Supersedes

This ADR supersedes ADR-0019's single-palette restriction. The System / Dark /
Light mode buttons and the unified Studio palette introduced there remain.
