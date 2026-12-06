# ADR-0019 — One theme palette with System / Dark / Light modes

> **Superseded by [ADR-0020](0020-theme-families.md).** The System / Dark /
> Light mode buttons remain, but the combo box now lists multiple open-source
> theme families instead of a single Studio palette.

## Context

Appearance preferences used to expose nine palettes (Studio, Pro, Soft,
Solarized). The editor design language and component tests are now built around
the Studio palette, so keeping nine choices made the UI inconsistent and left
new components untested in the other palettes.

## Decision

The editor ships one palette (Studio) and exposes only three modes:

- **Follow System** — resolves Studio Dark or Studio Light from the OS theme.
- **Dark** — Studio Dark.
- **Light** — Studio Light.

The settings Appearance section keeps a theme combo box showing the single
`Studio` theme, and renders the three modes as 1:1 icon buttons next to it
(system monitor, moon, sun). The buttons are not stretched across the card.
The top-bar theme menu lists the same modes. Legacy palette preferences from
older preference files are folded into the matching mode (dark palettes become
Dark, light palettes become Light) when preferences are loaded, so a file can
never put the picker into a state it cannot display.

The legacy `ThemeChoice` variants and palette constants remain available for
compatibility tests and older preference data; they are no longer reachable
from the UI.

## Consequences

- Only one palette has to be maintained and manually checked.
- Existing preference files keep loading, but their palette choice is reduced
  to a mode on the next load.
- `lc_canvas::theme::ThemeChoice::MODES` and `mode_label()` are the public
  source of truth for the picker.
