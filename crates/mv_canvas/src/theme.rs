//! Mapveil visual design system.
//!
//! The visual language is adapted from ArtCraft Launcher: hard edges, 1 px
//! hairlines, Archivo display type, Inter body text, and Geist Mono HUD labels.
//! Widgets should read [`Tokens::get`] instead of hard-coding a colour.

use std::sync::Arc;

use egui::epaint::text::VariationCoords;
use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, FontTweak, Id, Stroke,
    TextStyle, Visuals,
};

/// Appearance preference selected by the user (PhotoCraft Studio/Pro/Soft palettes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeChoice {
    /// Follow the operating system (PhotoCraft Studio Dark / Light).
    #[default]
    System,
    /// PhotoCraft Studio Dark (near-black surfaces with soft violet accent).
    Dark,
    /// PhotoCraft Studio Light.
    Light,
    /// PhotoCraft Pro Dark (Photoshop-style flat charcoal).
    ProDark,
    /// PhotoCraft Pro Medium Gray (Photoshop default medium gray).
    ProMedium,
    /// PhotoCraft Pro Light.
    ProLight,
    /// PhotoCraft Soft Dark (muted violet-grey low-contrast dark).
    SoftDark,
    /// PhotoCraft Soft Light (pale violet-grey low-contrast light).
    SoftLight,
    /// PhotoCraft Solarized Dark.
    SolarizedDark,
}

impl ThemeChoice {
    /// All choices, including the legacy palettes kept for preference files.
    pub const ALL: [Self; 9] = [
        Self::System,
        Self::Dark,
        Self::Light,
        Self::ProDark,
        Self::ProMedium,
        Self::ProLight,
        Self::SoftDark,
        Self::SoftLight,
        Self::SolarizedDark,
    ];

    /// Short label for menus.
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System (Studio)",
            Self::Dark => "Studio (Dark)",
            Self::Light => "Studio (Light)",
            Self::ProDark => "Pro (Dark)",
            Self::ProMedium => "Pro (Medium Gray)",
            Self::ProLight => "Pro (Light)",
            Self::SoftDark => "Soft Dark",
            Self::SoftLight => "Soft Light",
            Self::SolarizedDark => "Solarized Dark",
        }
    }

    /// Resolves the [`Tokens`] palette for this choice given whether OS is dark.
    pub const fn tokens(self, system_is_dark: bool) -> Tokens {
        match self {
            Self::System => {
                if system_is_dark {
                    Tokens::DARK
                } else {
                    Tokens::LIGHT
                }
            }
            Self::Dark => Tokens::DARK,
            Self::Light => Tokens::LIGHT,
            Self::ProDark => Tokens::PRO_DARK,
            Self::ProMedium => Tokens::PRO_MEDIUM,
            Self::ProLight => Tokens::PRO_LIGHT,
            Self::SoftDark => Tokens::SOFT_DARK,
            Self::SoftLight => Tokens::SOFT_LIGHT,
            Self::SolarizedDark => Tokens::SOLARIZED_DARK,
        }
    }
}

impl From<ThemeChoice> for ThemeSelection {
    fn from(choice: ThemeChoice) -> Self {
        match choice {
            ThemeChoice::System => Self {
                family: ThemeFamily::Studio,
                mode: ThemeMode::System,
            },
            ThemeChoice::Dark | ThemeChoice::ProDark | ThemeChoice::ProMedium => Self {
                family: ThemeFamily::Studio,
                mode: ThemeMode::Dark,
            },
            ThemeChoice::Light | ThemeChoice::ProLight | ThemeChoice::SoftLight => Self {
                family: ThemeFamily::Studio,
                mode: ThemeMode::Light,
            },
            ThemeChoice::SoftDark => Self {
                family: ThemeFamily::Studio,
                mode: ThemeMode::Dark,
            },
            ThemeChoice::SolarizedDark => Self {
                family: ThemeFamily::Solarized,
                mode: ThemeMode::Dark,
            },
        }
    }
}

/// Dark/light/system mode applied to the selected [`ThemeFamily`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeMode {
    /// Follow the operating system's dark/light preference.
    #[default]
    System,
    /// Use the family's dark palette.
    Dark,
    /// Use the family's light palette.
    Light,
}

impl ThemeMode {
    /// All modes, in picker order.
    pub const ALL: [Self; 3] = [Self::System, Self::Dark, Self::Light];

    /// Label for the mode picker and tooltips.
    pub const fn label(self) -> &'static str {
        match self {
            Self::System => "Follow System",
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }

    /// Icon for the 1:1 mode buttons.
    pub const fn icon(self) -> crate::icons::Icon {
        match self {
            Self::System => crate::icons::Icon::Monitor,
            Self::Dark => crate::icons::Icon::Moon,
            Self::Light => crate::icons::Icon::Sun,
        }
    }
}

/// Bundled theme families. Each family ships a dark and a light palette.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeFamily {
    /// Mapveil's own Studio palette.
    #[default]
    Studio,
    /// Catppuccin (MIT).
    Catppuccin,
    /// Nord (MIT).
    Nord,
    /// Gruvbox (MIT).
    Gruvbox,
    /// Dracula (MIT).
    Dracula,
    /// Tokyo Night (MIT).
    TokyoNight,
    /// One Dark / One Light (MIT).
    OneDark,
    /// Solarized (MIT).
    Solarized,
    /// Rosé Pine (MIT).
    RosePine,
    /// Kanagawa (MIT).
    Kanagawa,
    /// Everforest (MIT).
    Everforest,
}

impl ThemeFamily {
    /// All families, in combo-box order.
    pub const ALL: [Self; 11] = [
        Self::Studio,
        Self::Catppuccin,
        Self::Nord,
        Self::Gruvbox,
        Self::Dracula,
        Self::TokyoNight,
        Self::OneDark,
        Self::Solarized,
        Self::RosePine,
        Self::Kanagawa,
        Self::Everforest,
    ];

    /// Display name in the theme picker.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Studio => "Studio",
            Self::Catppuccin => "Catppuccin",
            Self::Nord => "Nord",
            Self::Gruvbox => "Gruvbox",
            Self::Dracula => "Dracula",
            Self::TokyoNight => "Tokyo Night",
            Self::OneDark => "One Dark",
            Self::Solarized => "Solarized",
            Self::RosePine => "Rosé Pine",
            Self::Kanagawa => "Kanagawa",
            Self::Everforest => "Everforest",
        }
    }

    /// The family's dark palette.
    pub const fn dark_tokens(self) -> Tokens {
        match self {
            Self::Studio => Tokens::DARK,
            Self::Catppuccin => Tokens::CATPPUCCIN_MOCHA,
            Self::Nord => Tokens::NORD_DARK,
            Self::Gruvbox => Tokens::GRUVBOX_DARK,
            Self::Dracula => Tokens::DRACULA_DARK,
            Self::TokyoNight => Tokens::TOKYO_NIGHT_DARK,
            Self::OneDark => Tokens::ONE_DARK,
            Self::Solarized => Tokens::SOLARIZED_DARK,
            Self::RosePine => Tokens::ROSE_PINE_MAIN,
            Self::Kanagawa => Tokens::KANAGAWA_WAVE,
            Self::Everforest => Tokens::EVERFOREST_DARK,
        }
    }

    /// The family's light palette.
    pub const fn light_tokens(self) -> Tokens {
        match self {
            Self::Studio => Tokens::LIGHT,
            Self::Catppuccin => Tokens::CATPPUCCIN_LATTE,
            Self::Nord => Tokens::NORD_LIGHT,
            Self::Gruvbox => Tokens::GRUVBOX_LIGHT,
            Self::Dracula => Tokens::DRACULA_ALUCARD,
            Self::TokyoNight => Tokens::TOKYO_NIGHT_DAY,
            Self::OneDark => Tokens::ONE_LIGHT,
            Self::Solarized => Tokens::SOLARIZED_LIGHT,
            Self::RosePine => Tokens::ROSE_PINE_DAWN,
            Self::Kanagawa => Tokens::KANAGAWA_LOTUS,
            Self::Everforest => Tokens::EVERFOREST_LIGHT,
        }
    }
}

/// A theme family plus the mode that selects its dark or light palette.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThemeSelection {
    /// Theme family to render.
    pub family: ThemeFamily,
    /// Which variant of the family to use.
    pub mode: ThemeMode,
}

impl ThemeSelection {
    /// Editor default: Studio in dark mode.
    pub const DEFAULT: Self = Self {
        family: ThemeFamily::Studio,
        mode: ThemeMode::Dark,
    };

    /// Resolves the palette for this selection given whether the OS is dark.
    pub const fn tokens(self, system_is_dark: bool) -> Tokens {
        let use_dark = match self.mode {
            ThemeMode::System => system_is_dark,
            ThemeMode::Dark => true,
            ThemeMode::Light => false,
        };
        if use_dark {
            self.family.dark_tokens()
        } else {
            self.family.light_tokens()
        }
    }
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied_const(r, g, b, a)
}

const fn color_dist(a: Color32, b: Color32) -> i32 {
    a.r().abs_diff(b.r()) as i32 + a.g().abs_diff(b.g()) as i32 + a.b().abs_diff(b.b()) as i32
}

const fn mix_const(a: Color32, b: Color32, num: u16, den: u16) -> Color32 {
    let inv = den - num;
    let r = (a.r() as u16 * inv + b.r() as u16 * num) / den;
    let g = (a.g() as u16 * inv + b.g() as u16 * num) / den;
    let bl = (a.b() as u16 * inv + b.b() as u16 * num) / den;
    Color32::from_rgb(r as u8, g as u8, bl as u8)
}

/// Builds a full token set from a palette's core colours.
///
/// Grid, axis and selection overlays are derived from those colours so new
/// open-source palettes only have to declare their surfaces and semantics.
#[allow(clippy::too_many_arguments)]
const fn palette(
    dark: bool,
    bg: Color32,
    panel: Color32,
    sunken: Color32,
    canvas: Color32,
    ink: Color32,
    ink_strong: Color32,
    muted: Color32,
    faint: Color32,
    line: Color32,
    line_strong: Color32,
    accent: Color32,
    accent_ink: Color32,
    invert_bg: Color32,
    invert_fg: Color32,
    good: Color32,
    warn: Color32,
    bad: Color32,
) -> Tokens {
    let (grid_minor_a, grid_major_a) = if dark { (14, 30) } else { (16, 34) };
    let axis_a = if dark { 90 } else { 80 };
    let selection_a = if dark { 46 } else { 36 };

    // Guarantee hairlines and control outlines stay visibly distinct from panel/sunken surfaces.
    let line = if color_dist(line, panel) < 28
        || color_dist(line, sunken) < 24
        || color_dist(line, bg) < 24
    {
        mix_const(sunken, ink, 16, 100)
    } else {
        line
    };
    let line_strong = if color_dist(line_strong, sunken) < 42 || color_dist(line_strong, panel) < 42
    {
        mix_const(sunken, ink, 28, 100)
    } else {
        line_strong
    };

    Tokens {
        dark,
        bg,
        panel,
        sunken,
        canvas,
        ink,
        ink_strong,
        muted,
        faint,
        line,
        line_strong,
        accent,
        accent_ink,
        invert_bg,
        invert_fg,
        good,
        warn,
        bad,
        grid_minor: rgba(ink.r(), ink.g(), ink.b(), grid_minor_a),
        grid_major: rgba(ink.r(), ink.g(), ink.b(), grid_major_a),
        axis_x: rgba(bad.r(), bad.g(), bad.b(), axis_a),
        axis_y: rgba(good.r(), good.g(), good.b(), axis_a),
        selection_fill: rgba(accent.r(), accent.g(), accent.b(), selection_a),
        selection_stroke: accent_ink,
    }
}

/// Colour tokens for one appearance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    /// Whether this is the dark appearance.
    pub dark: bool,
    /// Page and top-level surface.
    pub bg: Color32,
    /// Panels, tab strips and headers.
    pub panel: Color32,
    /// Wells, pressed states and row hovers.
    pub sunken: Color32,
    /// Canvas background.
    pub canvas: Color32,
    /// Body text.
    pub ink: Color32,
    /// Headings and active labels.
    pub ink_strong: Color32,
    /// Secondary text.
    pub muted: Color32,
    /// Tertiary text.
    pub faint: Color32,
    /// Hairlines.
    pub line: Color32,
    /// Outlined buttons and stronger rules.
    pub line_strong: Color32,
    /// Accent surfaces.
    pub accent: Color32,
    /// Accent text and icons.
    pub accent_ink: Color32,
    /// Primary button fill and inverted hover.
    pub invert_bg: Color32,
    /// Primary button text.
    pub invert_fg: Color32,
    pub good: Color32,
    pub warn: Color32,
    pub bad: Color32,
    /// Minor canvas grid lines.
    pub grid_minor: Color32,
    /// Major canvas grid lines.
    pub grid_major: Color32,
    /// Horizontal world axis.
    pub axis_x: Color32,
    /// Vertical world axis.
    pub axis_y: Color32,
    /// Selection fill.
    pub selection_fill: Color32,
    /// Selection outline.
    pub selection_stroke: Color32,
}

const ACTIVE_THEME_SELECTION: &str = "mv_active_theme_selection";

impl Tokens {
    /// PhotoCraft Studio (Dark) palette — default dark appearance.
    pub const DARK: Self = Self {
        dark: true,
        bg: rgb(17, 17, 18),
        panel: rgb(26, 26, 28),
        sunken: rgb(35, 35, 38),
        canvas: rgb(14, 14, 15),
        ink: rgb(236, 236, 240),
        ink_strong: rgb(255, 255, 255),
        muted: rgb(150, 150, 158),
        faint: rgb(96, 96, 104),
        line: rgb(40, 40, 44),
        line_strong: rgb(52, 52, 57),
        accent: rgb(139, 124, 246),
        accent_ink: rgb(214, 208, 255),
        invert_bg: rgb(246, 246, 248),
        invert_fg: rgb(12, 12, 14),
        good: rgb(61, 214, 184),
        warn: rgb(240, 190, 90),
        bad: rgb(240, 96, 96),
        grid_minor: rgba(255, 255, 255, 14),
        grid_major: rgba(255, 255, 255, 30),
        axis_x: rgba(240, 96, 96, 90),
        axis_y: rgba(61, 214, 184, 90),
        selection_fill: rgba(139, 124, 246, 46),
        selection_stroke: rgb(214, 208, 255),
    };

    /// PhotoCraft Studio (Light) palette — default light appearance.
    pub const LIGHT: Self = Self {
        dark: false,
        bg: rgb(240, 240, 243),
        panel: rgb(252, 252, 253),
        sunken: rgb(242, 242, 245),
        canvas: rgb(226, 226, 230),
        ink: rgb(24, 24, 28),
        ink_strong: rgb(9, 9, 12),
        muted: rgb(96, 96, 106),
        faint: rgb(150, 150, 160),
        line: rgb(222, 222, 228),
        line_strong: rgb(214, 214, 220),
        accent: rgb(108, 92, 231),
        accent_ink: rgb(80, 64, 200),
        invert_bg: rgb(20, 20, 24),
        invert_fg: rgb(250, 250, 252),
        good: rgb(10, 117, 99),
        warn: rgb(190, 130, 20),
        bad: rgb(210, 60, 60),
        grid_minor: rgba(24, 24, 28, 16),
        grid_major: rgba(24, 24, 28, 34),
        axis_x: rgba(210, 60, 60, 80),
        axis_y: rgba(10, 117, 99, 80),
        selection_fill: rgba(108, 92, 231, 36),
        selection_stroke: rgb(80, 64, 200),
    };

    /// PhotoCraft Pro (Dark) palette — Photoshop-style flat charcoal.
    pub const PRO_DARK: Self = Self {
        dark: true,
        bg: rgb(30, 30, 30),
        panel: rgb(50, 50, 50),
        sunken: rgb(36, 36, 36),
        canvas: rgb(40, 40, 40),
        ink: rgb(222, 222, 222),
        ink_strong: rgb(255, 255, 255),
        muted: rgb(178, 178, 178),
        faint: rgb(128, 128, 128),
        line: rgb(30, 30, 30),
        line_strong: rgb(74, 74, 74),
        accent: rgb(55, 142, 240),
        accent_ink: rgb(255, 255, 255),
        invert_bg: rgb(55, 142, 240),
        invert_fg: rgb(255, 255, 255),
        good: rgb(61, 214, 184),
        warn: rgb(232, 176, 70),
        bad: rgb(236, 91, 98),
        grid_minor: rgba(255, 255, 255, 14),
        grid_major: rgba(255, 255, 255, 30),
        axis_x: rgba(236, 91, 98, 90),
        axis_y: rgba(61, 214, 184, 90),
        selection_fill: rgba(55, 142, 240, 46),
        selection_stroke: rgb(55, 142, 240),
    };

    /// PhotoCraft Pro (Medium Gray) palette — PhotoCraft suite default.
    pub const PRO_MEDIUM: Self = Self {
        dark: true,
        bg: rgb(66, 66, 66),
        panel: rgb(83, 83, 83),
        sunken: rgb(69, 69, 69),
        canvas: rgb(40, 40, 40),
        ink: rgb(238, 238, 238),
        ink_strong: rgb(255, 255, 255),
        muted: rgb(212, 212, 212),
        faint: rgb(160, 160, 160),
        line: rgb(62, 62, 62),
        line_strong: rgb(104, 104, 104),
        accent: rgb(55, 142, 240),
        accent_ink: rgb(255, 255, 255),
        invert_bg: rgb(55, 142, 240),
        invert_fg: rgb(255, 255, 255),
        good: rgb(61, 214, 184),
        warn: rgb(232, 176, 70),
        bad: rgb(236, 91, 98),
        grid_minor: rgba(255, 255, 255, 14),
        grid_major: rgba(255, 255, 255, 30),
        axis_x: rgba(236, 91, 98, 90),
        axis_y: rgba(61, 214, 184, 90),
        selection_fill: rgba(55, 142, 240, 46),
        selection_stroke: rgb(55, 142, 240),
    };

    /// PhotoCraft Pro (Light) palette.
    pub const PRO_LIGHT: Self = Self {
        dark: false,
        bg: rgb(226, 226, 226),
        panel: rgb(240, 240, 240),
        sunken: rgb(255, 255, 255),
        canvas: rgb(214, 214, 214),
        ink: rgb(20, 20, 20),
        ink_strong: rgb(0, 0, 0),
        muted: rgb(64, 64, 64),
        faint: rgb(120, 120, 120),
        line: rgb(214, 214, 214),
        line_strong: rgb(186, 186, 186),
        accent: rgb(55, 142, 240),
        accent_ink: rgb(16, 98, 196),
        invert_bg: rgb(55, 142, 240),
        invert_fg: rgb(255, 255, 255),
        good: rgb(10, 117, 99),
        warn: rgb(190, 130, 20),
        bad: rgb(210, 60, 60),
        grid_minor: rgba(20, 20, 20, 16),
        grid_major: rgba(20, 20, 20, 34),
        axis_x: rgba(210, 60, 60, 80),
        axis_y: rgba(10, 117, 99, 80),
        selection_fill: rgba(55, 142, 240, 40),
        selection_stroke: rgb(16, 98, 196),
    };

    /// PhotoCraft Soft Dark palette (muted violet-grey low-contrast dark).
    pub const SOFT_DARK: Self = Self {
        dark: true,
        bg: rgb(47, 47, 56),
        panel: rgb(54, 54, 64),
        sunken: rgb(64, 64, 75),
        canvas: rgb(40, 40, 48),
        ink: rgb(238, 238, 246),
        ink_strong: rgb(255, 255, 255),
        muted: rgb(212, 212, 224),
        faint: rgb(190, 190, 206),
        line: rgb(70, 70, 82),
        line_strong: rgb(84, 84, 98),
        accent: rgb(138, 154, 232),
        accent_ink: rgb(190, 200, 252),
        invert_bg: rgb(86, 104, 196),
        invert_fg: rgb(255, 255, 255),
        good: rgb(61, 214, 184),
        warn: rgb(240, 200, 130),
        bad: rgb(250, 160, 172),
        grid_minor: rgba(238, 238, 246, 14),
        grid_major: rgba(238, 238, 246, 30),
        axis_x: rgba(250, 160, 172, 90),
        axis_y: rgba(61, 214, 184, 90),
        selection_fill: rgba(138, 154, 232, 48),
        selection_stroke: rgb(190, 200, 252),
    };

    /// PhotoCraft Soft Light palette.
    pub const SOFT_LIGHT: Self = Self {
        dark: false,
        bg: rgb(226, 224, 231),
        panel: rgb(240, 238, 243),
        sunken: rgb(250, 249, 252),
        canvas: rgb(218, 216, 224),
        ink: rgb(44, 42, 56),
        ink_strong: rgb(24, 22, 34),
        muted: rgb(62, 60, 76),
        faint: rgb(80, 78, 96),
        line: rgb(208, 205, 215),
        line_strong: rgb(190, 187, 201),
        accent: rgb(110, 128, 216),
        accent_ink: rgb(46, 58, 146),
        invert_bg: rgb(80, 98, 190),
        invert_fg: rgb(255, 255, 255),
        good: rgb(10, 117, 99),
        warn: rgb(140, 72, 0),
        bad: rgb(166, 44, 62),
        grid_minor: rgba(44, 42, 56, 16),
        grid_major: rgba(44, 42, 56, 34),
        axis_x: rgba(166, 44, 62, 80),
        axis_y: rgba(10, 117, 99, 80),
        selection_fill: rgba(110, 128, 216, 44),
        selection_stroke: rgb(46, 58, 146),
    };

    /// PhotoCraft Solarized Dark palette.
    pub const SOLARIZED_DARK: Self = Self {
        dark: true,
        bg: rgb(0, 37, 47),
        panel: rgb(7, 54, 66),
        sunken: rgb(0, 37, 47),
        canvas: rgb(0, 43, 54),
        ink: rgb(131, 148, 150),
        ink_strong: rgb(253, 246, 227),
        muted: rgb(101, 123, 131),
        faint: rgb(88, 110, 117),
        line: rgb(14, 67, 80),
        line_strong: rgb(21, 80, 95),
        accent: rgb(38, 139, 210),
        accent_ink: rgb(253, 246, 227),
        invert_bg: rgb(38, 139, 210),
        invert_fg: rgb(253, 246, 227),
        good: rgb(42, 161, 152),
        warn: rgb(181, 137, 0),
        bad: rgb(220, 50, 47),
        grid_minor: rgba(131, 148, 150, 16),
        grid_major: rgba(131, 148, 150, 34),
        axis_x: rgba(220, 50, 47, 90),
        axis_y: rgba(42, 161, 152, 90),
        selection_fill: rgba(38, 139, 210, 46),
        selection_stroke: rgb(253, 246, 227),
    };

    // --- Open-source theme families -------------------------------------

    /// Catppuccin Mocha (dark).
    pub const CATPPUCCIN_MOCHA: Self = palette(
        true,
        rgb(30, 30, 46),
        rgb(24, 24, 37),
        rgb(49, 50, 68),
        rgb(17, 17, 27),
        rgb(205, 214, 244),
        rgb(245, 224, 220),
        rgb(166, 173, 200),
        rgb(108, 112, 134),
        rgb(49, 50, 68),
        rgb(69, 71, 90),
        rgb(180, 190, 254),
        rgb(203, 166, 247),
        rgb(205, 214, 244),
        rgb(30, 30, 46),
        rgb(166, 227, 161),
        rgb(249, 226, 175),
        rgb(243, 139, 168),
    );

    /// Catppuccin Latte (light).
    pub const CATPPUCCIN_LATTE: Self = palette(
        false,
        rgb(239, 241, 245),
        rgb(230, 233, 239),
        rgb(204, 208, 218),
        rgb(220, 224, 232),
        rgb(76, 79, 105),
        rgb(30, 32, 48),
        rgb(108, 111, 133),
        rgb(140, 143, 161),
        rgb(204, 208, 218),
        rgb(188, 192, 204),
        rgb(30, 102, 245),
        rgb(136, 57, 239),
        rgb(76, 79, 105),
        rgb(239, 241, 245),
        rgb(64, 160, 43),
        rgb(223, 142, 29),
        rgb(210, 15, 57),
    );

    /// Nord dark.
    pub const NORD_DARK: Self = palette(
        true,
        rgb(46, 52, 64),
        rgb(59, 66, 82),
        rgb(67, 76, 94),
        rgb(39, 44, 54),
        rgb(216, 222, 233),
        rgb(236, 239, 244),
        rgb(163, 171, 184),
        rgb(124, 132, 148),
        rgb(59, 66, 82),
        rgb(76, 86, 106),
        rgb(136, 192, 208),
        rgb(143, 188, 187),
        rgb(216, 222, 233),
        rgb(46, 52, 64),
        rgb(163, 190, 140),
        rgb(235, 203, 139),
        rgb(191, 97, 106),
    );

    /// Nord light.
    pub const NORD_LIGHT: Self = palette(
        false,
        rgb(236, 239, 244),
        rgb(229, 233, 240),
        rgb(216, 222, 233),
        rgb(229, 233, 240),
        rgb(46, 52, 64),
        rgb(30, 36, 48),
        rgb(94, 102, 116),
        rgb(124, 132, 148),
        rgb(216, 222, 233),
        rgb(200, 207, 219),
        rgb(94, 129, 172),
        rgb(79, 116, 160),
        rgb(46, 52, 64),
        rgb(236, 239, 244),
        rgb(111, 137, 91),
        rgb(180, 142, 62),
        rgb(176, 74, 83),
    );

    /// Gruvbox dark.
    pub const GRUVBOX_DARK: Self = palette(
        true,
        rgb(40, 40, 40),
        rgb(60, 56, 54),
        rgb(80, 73, 69),
        rgb(29, 32, 33),
        rgb(235, 219, 178),
        rgb(251, 241, 199),
        rgb(168, 153, 132),
        rgb(146, 131, 116),
        rgb(60, 56, 54),
        rgb(80, 73, 69),
        rgb(250, 189, 47),
        rgb(131, 165, 152),
        rgb(235, 219, 178),
        rgb(40, 40, 40),
        rgb(184, 187, 38),
        rgb(250, 189, 47),
        rgb(251, 73, 52),
    );

    /// Gruvbox light.
    pub const GRUVBOX_LIGHT: Self = palette(
        false,
        rgb(251, 241, 199),
        rgb(242, 229, 188),
        rgb(235, 219, 178),
        rgb(249, 245, 215),
        rgb(60, 56, 54),
        rgb(40, 40, 40),
        rgb(124, 111, 100),
        rgb(146, 131, 116),
        rgb(235, 219, 178),
        rgb(213, 196, 161),
        rgb(215, 153, 33),
        rgb(181, 118, 20),
        rgb(60, 56, 54),
        rgb(251, 241, 199),
        rgb(121, 116, 14),
        rgb(181, 118, 20),
        rgb(157, 0, 6),
    );

    /// Dracula dark.
    pub const DRACULA_DARK: Self = palette(
        true,
        rgb(40, 42, 54),
        rgb(33, 34, 44),
        rgb(68, 71, 90),
        rgb(30, 31, 41),
        rgb(248, 248, 242),
        rgb(255, 255, 255),
        rgb(189, 192, 204),
        rgb(98, 114, 164),
        rgb(68, 71, 90),
        rgb(98, 114, 164),
        rgb(189, 147, 249),
        rgb(255, 121, 198),
        rgb(248, 248, 242),
        rgb(40, 42, 54),
        rgb(80, 250, 123),
        rgb(241, 250, 140),
        rgb(255, 85, 85),
    );

    /// Dracula Alucard (light).
    pub const DRACULA_ALUCARD: Self = palette(
        false,
        rgb(255, 251, 235),
        rgb(245, 240, 225),
        rgb(236, 230, 212),
        rgb(250, 245, 230),
        rgb(31, 31, 31),
        rgb(16, 16, 16),
        rgb(108, 102, 75),
        rgb(140, 134, 106),
        rgb(236, 230, 212),
        rgb(214, 206, 184),
        rgb(100, 74, 201),
        rgb(163, 20, 77),
        rgb(31, 31, 31),
        rgb(255, 251, 235),
        rgb(20, 113, 10),
        rgb(132, 110, 21),
        rgb(203, 58, 42),
    );

    /// Tokyo Night (dark).
    pub const TOKYO_NIGHT_DARK: Self = palette(
        true,
        rgb(26, 27, 38),
        rgb(22, 22, 30),
        rgb(41, 46, 66),
        rgb(22, 22, 30),
        rgb(192, 202, 245),
        rgb(255, 255, 255),
        rgb(120, 124, 153),
        rgb(86, 95, 137),
        rgb(41, 46, 66),
        rgb(59, 66, 97),
        rgb(122, 162, 247),
        rgb(187, 154, 247),
        rgb(192, 202, 245),
        rgb(26, 27, 38),
        rgb(158, 206, 106),
        rgb(224, 175, 104),
        rgb(247, 118, 142),
    );

    /// Tokyo Night Day (light).
    pub const TOKYO_NIGHT_DAY: Self = palette(
        false,
        rgb(225, 226, 231),
        rgb(213, 214, 219),
        rgb(196, 200, 218),
        rgb(232, 233, 237),
        rgb(52, 59, 88),
        rgb(26, 27, 38),
        rgb(97, 104, 136),
        rgb(132, 139, 168),
        rgb(196, 200, 218),
        rgb(178, 182, 200),
        rgb(46, 125, 233),
        rgb(98, 86, 201),
        rgb(52, 59, 88),
        rgb(225, 226, 231),
        rgb(88, 117, 57),
        rgb(177, 92, 0),
        rgb(245, 42, 101),
    );

    /// One Dark.
    pub const ONE_DARK: Self = palette(
        true,
        rgb(40, 44, 52),
        rgb(33, 37, 43),
        rgb(44, 49, 58),
        rgb(30, 34, 39),
        rgb(171, 178, 191),
        rgb(215, 218, 224),
        rgb(127, 132, 142),
        rgb(92, 99, 112),
        rgb(58, 63, 75),
        rgb(75, 82, 99),
        rgb(97, 175, 239),
        rgb(198, 120, 221),
        rgb(171, 178, 191),
        rgb(40, 44, 52),
        rgb(152, 195, 121),
        rgb(229, 192, 123),
        rgb(224, 108, 117),
    );

    /// One Light.
    pub const ONE_LIGHT: Self = palette(
        false,
        rgb(250, 250, 250),
        rgb(240, 240, 240),
        rgb(229, 229, 230),
        rgb(250, 250, 250),
        rgb(56, 58, 66),
        rgb(32, 34, 39),
        rgb(105, 108, 119),
        rgb(160, 161, 167),
        rgb(229, 229, 230),
        rgb(208, 208, 208),
        rgb(64, 120, 242),
        rgb(166, 38, 164),
        rgb(56, 58, 66),
        rgb(250, 250, 250),
        rgb(80, 161, 79),
        rgb(193, 132, 1),
        rgb(228, 86, 73),
    );

    /// Solarized Light.
    pub const SOLARIZED_LIGHT: Self = palette(
        false,
        rgb(253, 246, 227),
        rgb(238, 232, 213),
        rgb(230, 223, 200),
        rgb(253, 246, 227),
        rgb(88, 110, 117),
        rgb(7, 54, 66),
        rgb(101, 123, 131),
        rgb(147, 161, 161),
        rgb(238, 232, 213),
        rgb(213, 205, 182),
        rgb(38, 139, 210),
        rgb(42, 161, 152),
        rgb(7, 54, 66),
        rgb(253, 246, 227),
        rgb(133, 153, 0),
        rgb(181, 137, 0),
        rgb(220, 50, 47),
    );

    /// Rosé Pine Main (dark).
    pub const ROSE_PINE_MAIN: Self = palette(
        true,
        rgb(25, 23, 36),
        rgb(31, 29, 46),
        rgb(38, 35, 58),
        rgb(20, 18, 30),
        rgb(224, 222, 244),
        rgb(242, 240, 255),
        rgb(110, 106, 134),
        rgb(144, 140, 170),
        rgb(38, 35, 58),
        rgb(64, 61, 82),
        rgb(196, 167, 231),
        rgb(156, 207, 216),
        rgb(224, 222, 244),
        rgb(25, 23, 36),
        rgb(49, 116, 143),
        rgb(246, 193, 119),
        rgb(235, 111, 146),
    );

    /// Rosé Pine Dawn (light).
    pub const ROSE_PINE_DAWN: Self = palette(
        false,
        rgb(250, 244, 237),
        rgb(255, 250, 243),
        rgb(242, 233, 225),
        rgb(250, 244, 237),
        rgb(87, 82, 121),
        rgb(38, 35, 58),
        rgb(152, 147, 165),
        rgb(121, 117, 147),
        rgb(242, 233, 225),
        rgb(224, 213, 201),
        rgb(144, 122, 169),
        rgb(86, 148, 159),
        rgb(87, 82, 121),
        rgb(250, 244, 237),
        rgb(40, 105, 131),
        rgb(234, 157, 52),
        rgb(180, 99, 122),
    );

    /// Kanagawa Wave (dark).
    pub const KANAGAWA_WAVE: Self = palette(
        true,
        rgb(31, 31, 40),
        rgb(42, 42, 55),
        rgb(54, 54, 70),
        rgb(22, 22, 29),
        rgb(220, 215, 186),
        rgb(230, 226, 216),
        rgb(154, 154, 148),
        rgb(114, 113, 105),
        rgb(42, 42, 55),
        rgb(84, 84, 109),
        rgb(126, 156, 216),
        rgb(149, 127, 184),
        rgb(220, 215, 186),
        rgb(31, 31, 40),
        rgb(118, 148, 106),
        rgb(192, 163, 110),
        rgb(232, 36, 36),
    );

    /// Kanagawa Lotus (light).
    pub const KANAGAWA_LOTUS: Self = palette(
        false,
        rgb(242, 236, 188),
        rgb(231, 219, 160),
        rgb(220, 213, 172),
        rgb(242, 236, 188),
        rgb(84, 84, 100),
        rgb(31, 31, 40),
        rgb(138, 137, 128),
        rgb(160, 159, 148),
        rgb(220, 213, 172),
        rgb(199, 192, 152),
        rgb(77, 105, 155),
        rgb(98, 79, 132),
        rgb(84, 84, 100),
        rgb(242, 236, 188),
        rgb(111, 137, 78),
        rgb(119, 113, 63),
        rgb(200, 64, 83),
    );

    /// Everforest dark.
    pub const EVERFOREST_DARK: Self = palette(
        true,
        rgb(45, 53, 59),
        rgb(52, 63, 68),
        rgb(61, 72, 77),
        rgb(39, 46, 51),
        rgb(211, 198, 170),
        rgb(232, 226, 200),
        rgb(133, 146, 137),
        rgb(109, 122, 114),
        rgb(61, 72, 77),
        rgb(79, 88, 94),
        rgb(167, 192, 128),
        rgb(219, 188, 127),
        rgb(211, 198, 170),
        rgb(45, 53, 59),
        rgb(167, 192, 128),
        rgb(219, 188, 127),
        rgb(230, 126, 128),
    );

    /// Everforest light.
    pub const EVERFOREST_LIGHT: Self = palette(
        false,
        rgb(247, 242, 222),
        rgb(239, 234, 214),
        rgb(232, 227, 208),
        rgb(247, 242, 222),
        rgb(92, 106, 114),
        rgb(45, 53, 59),
        rgb(130, 145, 129),
        rgb(160, 173, 155),
        rgb(239, 235, 212),
        rgb(214, 208, 184),
        rgb(141, 161, 1),
        rgb(53, 167, 124),
        rgb(92, 106, 114),
        rgb(253, 246, 227),
        rgb(141, 161, 1),
        rgb(223, 160, 0),
        rgb(248, 85, 82),
    );

    /// Tokens for the active theme selection.
    pub fn get(ctx: &egui::Context) -> Self {
        let system_is_dark = ctx.theme() == egui::Theme::Dark;
        let selection = ctx
            .data(|d| d.get_temp::<ThemeSelection>(Id::new(ACTIVE_THEME_SELECTION)))
            .unwrap_or_default();
        selection.tokens(system_is_dark)
    }

    /// A 1 px hairline stroke.
    pub fn hairline(&self) -> Stroke {
        Stroke::new(1.0, self.line)
    }

    /// A stronger 1 px stroke for focused or outlined controls.
    pub fn outline(&self) -> Stroke {
        Stroke::new(1.0, self.line_strong)
    }
}

/// Mixes `c` into the background at `alpha` (0-1).
/// Linearly interpolates between `a` and `b` by `t` in `0.0..=1.0`.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |u: u8, v: u8| -> u8 { ((u as f32) + ((v as f32) - (u as f32)) * t).round() as u8 };
    Color32::from_rgba_unmultiplied(
        lerp(a.r(), b.r()),
        lerp(a.g(), b.g()),
        lerp(a.b(), b.b()),
        lerp(a.a(), b.a()),
    )
}

pub fn tint(c: Color32, alpha: f32) -> Color32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Shadow used under menus, dialogs and toasts.
pub fn shadow(t: &Tokens) -> egui::epaint::Shadow {
    egui::epaint::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(if t.dark { 140 } else { 36 }),
    }
}

/// Scrim behind a drawer or modal; `amount` runs from 0 (none) to 1.
pub fn scrim(t: &Tokens, amount: f32) -> Color32 {
    let alpha = if t.dark { 170.0 } else { 105.0 } * amount.clamp(0.0, 1.0);
    Color32::from_black_alpha(alpha.round() as u8)
}

/// Builds the egui visuals for one appearance.
fn visuals(t: &Tokens) -> Visuals {
    let mut v = if t.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    v.panel_fill = t.bg;
    v.window_fill = t.bg;
    v.extreme_bg_color = t.sunken;
    v.text_edit_bg_color = Some(t.sunken);
    v.faint_bg_color = t.sunken;
    v.code_bg_color = t.sunken;
    v.window_stroke = Stroke::new(1.0, t.line_strong);
    v.window_corner_radius = CornerRadius::ZERO;
    v.menu_corner_radius = CornerRadius::ZERO;
    v.window_shadow = shadow(t);
    v.popup_shadow = shadow(t);
    v.override_text_color = Some(t.ink);
    v.hyperlink_color = t.accent_ink;
    v.selection.bg_fill = t.accent;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
    v.warn_fg_color = t.warn;
    v.error_fg_color = t.bad;
    v.button_frame = true;
    v.collapsing_header_frame = false;
    v.indent_has_left_vline = true;
    v.striped = false;

    for (w, fill, stroke, fg) in [
        (&mut v.widgets.noninteractive, t.bg, t.line, t.muted),
        (&mut v.widgets.inactive, t.panel, t.line_strong, t.ink),
        (
            &mut v.widgets.hovered,
            t.sunken,
            t.line_strong,
            t.ink_strong,
        ),
        (&mut v.widgets.active, t.sunken, t.line_strong, t.ink_strong),
        (&mut v.widgets.open, t.sunken, t.line_strong, t.ink_strong),
    ] {
        w.bg_fill = fill;
        w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0, stroke);
        w.corner_radius = CornerRadius::ZERO;
        w.fg_stroke = Stroke::new(1.0, fg);
        w.expansion = 0.0;
    }

    v
}

/// Standard height for form, inspector, and modal input controls (`32.0 px`).
pub const FORM_CONTROL_H: f32 = 32.0;

/// Applies the 32 px rounded-3px form field style (`TextEdit`, `DragValue`,
/// `ComboBox`, `Button`, `Checkbox`) to `ui` using the active [`Tokens`].
pub fn apply_form_style(ui: &mut egui::Ui, t: &Tokens) {
    let style = ui.style_mut();
    style.spacing.interact_size.y = FORM_CONTROL_H;
    style.spacing.button_padding = egui::vec2(8.0, 4.0);
    let corner = CornerRadius::same(3);
    let visuals = &mut style.visuals;
    visuals.extreme_bg_color = t.sunken;
    visuals.widgets.noninteractive.bg_fill = t.sunken;
    visuals.widgets.noninteractive.bg_stroke = t.hairline();
    visuals.widgets.noninteractive.corner_radius = corner;
    visuals.widgets.inactive.bg_fill = t.sunken;
    visuals.widgets.inactive.weak_bg_fill = t.sunken;
    visuals.widgets.inactive.bg_stroke = t.outline();
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, t.ink);
    visuals.widgets.inactive.corner_radius = corner;
    let hover_stroke = Stroke::new(1.0, mix(t.line_strong, t.ink, 0.25));
    visuals.widgets.hovered.bg_fill = t.sunken;
    visuals.widgets.hovered.weak_bg_fill = t.panel;
    visuals.widgets.hovered.bg_stroke = hover_stroke;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, t.ink_strong);
    visuals.widgets.hovered.corner_radius = corner;
    visuals.widgets.active.bg_fill = t.sunken;
    visuals.widgets.active.weak_bg_fill = t.panel;
    visuals.widgets.active.bg_stroke = Stroke::new(1.5, t.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, t.ink_strong);
    visuals.widgets.active.corner_radius = corner;
    visuals.widgets.open.bg_fill = t.sunken;
    visuals.widgets.open.weak_bg_fill = t.panel;
    visuals.widgets.open.bg_stroke = hover_stroke;
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, t.ink_strong);
    visuals.widgets.open.corner_radius = corner;
}

/// Single-line text edit locked to [`FORM_CONTROL_H`] (`32 px`) with vertical
/// centering, standard horizontal padding, and text clipping.
pub fn form_text_edit(buf: &mut String) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(buf)
        .min_size(egui::vec2(0.0, FORM_CONTROL_H))
        .vertical_align(egui::Align::Center)
        .margin(egui::Margin::symmetric(8, 6))
        .clip_text(true)
}

/// Applies both appearances and the editor's typography/spacing.
///
/// `ctx.set_fonts` (called by [`install_fonts`]) only takes effect on the next
/// frame. Call this once during startup, before the first frame is drawn.
pub fn apply(ctx: &egui::Context, selection: impl Into<ThemeSelection>) {
    let selection = selection.into();
    ctx.data_mut(|d| d.insert_temp(Id::new(ACTIVE_THEME_SELECTION), selection));
    match selection.mode {
        ThemeMode::System => {
            ctx.set_visuals_of(egui::Theme::Dark, visuals(&selection.family.dark_tokens()));
            ctx.set_visuals_of(
                egui::Theme::Light,
                visuals(&selection.family.light_tokens()),
            );
            ctx.set_theme(egui::ThemePreference::System);
        }
        ThemeMode::Dark => {
            ctx.set_visuals_of(egui::Theme::Dark, visuals(&selection.family.dark_tokens()));
            ctx.set_theme(egui::ThemePreference::Dark);
        }
        ThemeMode::Light => {
            ctx.set_visuals_of(
                egui::Theme::Light,
                visuals(&selection.family.light_tokens()),
            );
            ctx.set_theme(egui::ThemePreference::Light);
        }
    }

    // Resolve families before taking the style lock: `all_styles_mut` holds the
    // context write lock, and the `*_for` helpers read context data.
    let heading_family = display_for(ctx);
    let button_family = medium_for(ctx);
    let mono_family = mono_for(ctx);

    ctx.all_styles_mut(|style| {
        style.interaction.selectable_labels = false;
        style.interaction.multi_widget_text_select = false;
        style.spacing.item_spacing = egui::vec2(6.0, 4.0);
        style.spacing.icon_spacing = 8.0;
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
        style.spacing.interact_size.y = CONTROL_H;
        style.spacing.indent = 14.0;
        style.spacing.menu_margin = egui::Margin::same(4);
        style.spacing.window_margin = egui::Margin::same(4);
        style.spacing.scroll.bar_width = 8.0;
        style.spacing.scroll.floating = true;
        style.spacing.scroll.foreground_color = true;
        style.spacing.scroll.bar_inner_margin = 2.0;
        style.spacing.scroll.bar_outer_margin = 2.0;
        style.spacing.scroll.handle_min_length = 24.0;
        style.text_styles = [
            (
                TextStyle::Heading,
                FontId::new(20.0, heading_family.clone()),
            ),
            (TextStyle::Body, FontId::new(13.0, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(12.0, button_family.clone())),
            (
                TextStyle::Small,
                FontId::new(11.0, FontFamily::Proportional),
            ),
            (TextStyle::Monospace, FontId::new(12.0, mono_family.clone())),
        ]
        .into();
    });
}

/// Height of buttons, inputs and filter cells.
pub const CONTROL_H: f32 = 28.0;
/// Height of the top chrome strip.
pub const TOP_BAR_H: f32 = 40.0;
/// Height of the bottom status strip.
pub const STATUS_H: f32 = 24.0;
/// Height of dock and document tabs.
pub const TAB_H: f32 = 28.0;
/// Height of a tree row.
pub const ROW_H: f32 = 24.0;
/// Inner padding for a side panel.
pub const PANEL_PAD: i8 = 10;
/// Inner padding for a page or dialog.
pub const PAGE_PAD: i8 = 16;
/// The site's HUD label: 10 px Geist Mono 500, upper case, widely spaced.
pub const HUD_SIZE: f32 = 10.0;
pub const HUD_SPACING: f32 = HUD_SIZE * 0.15;
/// Button labels: 10 px Geist Mono 700, upper case.
pub const BUTTON_SPACING: f32 = HUD_SIZE * 0.12;

/// Inter 500.
pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}

/// Inter 600.
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

/// Archivo 620 at 118 % width.
pub fn display() -> FontFamily {
    FontFamily::Name("display".into())
}

/// Geist Mono 500.
pub fn mono() -> FontFamily {
    FontFamily::Name("mono".into())
}

/// Geist Mono 700.
pub fn mono_bold() -> FontFamily {
    FontFamily::Name("mono-bold".into())
}

/// Marcellus SC, the wordmark face.
pub fn brand() -> FontFamily {
    FontFamily::Name("brand".into())
}

const FONTS_INSTALLED: &str = "mv_canvas_fonts_installed";

fn has_custom_fonts(ctx: &egui::Context) -> bool {
    ctx.data(|d| {
        d.get_temp::<bool>(Id::new(FONTS_INSTALLED))
            .unwrap_or(false)
    })
}

/// Returns a named family when [`install_fonts`] has run, otherwise `fallback`.
///
/// Headless tests render the shell without installing the bundled fonts; the
/// fallback keeps those tests from panicking on an unbound font family.
pub fn family_for(ctx: &egui::Context, name: &str, fallback: FontFamily) -> FontFamily {
    if has_custom_fonts(ctx) {
        FontFamily::Name(name.into())
    } else {
        fallback
    }
}

/// Inter 500, or egui's proportional font in headless contexts.
pub fn medium_for(ctx: &egui::Context) -> FontFamily {
    family_for(ctx, "medium", FontFamily::Proportional)
}

/// Inter 600, or egui's proportional font in headless contexts.
pub fn semibold_for(ctx: &egui::Context) -> FontFamily {
    family_for(ctx, "semibold", FontFamily::Proportional)
}

/// Archivo 620, or egui's proportional font in headless contexts.
pub fn display_for(ctx: &egui::Context) -> FontFamily {
    family_for(ctx, "display", FontFamily::Proportional)
}

/// Geist Mono 500, or egui's monospace font in headless contexts.
pub fn mono_for(ctx: &egui::Context) -> FontFamily {
    family_for(ctx, "mono", FontFamily::Monospace)
}

/// Marcellus SC, or egui's proportional font in headless contexts.
pub fn brand_for(ctx: &egui::Context) -> FontFamily {
    family_for(ctx, "brand", FontFamily::Proportional)
}

/// Geist Mono 700, or egui's monospace font in headless contexts.
pub fn mono_bold_for(ctx: &egui::Context) -> FontFamily {
    family_for(ctx, "mono-bold", FontFamily::Monospace)
}

type Face<'a> = (&'a str, &'static [u8], &'a [([u8; 4], f32)], FontFamily);

/// Registers the editor's variable fonts and their named families.
pub fn install_fonts(ctx: &egui::Context) {
    const INTER: &[u8] = include_bytes!("../../../assets/fonts/Inter-Variable.ttf");
    const ARCHIVO: &[u8] = include_bytes!("../../../assets/fonts/Archivo-Variable.ttf");
    const GEIST_MONO: &[u8] = include_bytes!("../../../assets/fonts/GeistMono-Variable.ttf");
    const MARCELLUS_SC: &[u8] = include_bytes!("../../../assets/fonts/MarcellusSC-Regular.ttf");

    let mut fonts = FontDefinitions::default();
    // Keep egui's own fonts behind ours for symbols and emoji ours don't have.
    let fallback: Vec<String> = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    // Phosphor supplies editor icons. `add_to_fonts` registers the "phosphor"
    // family and makes it a proportional fallback; the loop below also appends
    // it to every text family so inline icons resolve in HUD/mono labels.
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);

    let faces: [Face<'_>; 8] = [
        (
            "Inter",
            INTER,
            &[(*b"wght", 400.0), (*b"opsz", 14.0)],
            FontFamily::Proportional,
        ),
        (
            "Inter-Medium",
            INTER,
            &[(*b"wght", 500.0), (*b"opsz", 14.0)],
            medium(),
        ),
        (
            "Inter-SemiBold",
            INTER,
            &[(*b"wght", 600.0), (*b"opsz", 14.0)],
            semibold(),
        ),
        (
            "Archivo-Display",
            ARCHIVO,
            &[(*b"wght", 620.0), (*b"wdth", 118.0)],
            display(),
        ),
        (
            "GeistMono",
            GEIST_MONO,
            &[(*b"wght", 400.0)],
            FontFamily::Monospace,
        ),
        ("GeistMono-Medium", GEIST_MONO, &[(*b"wght", 500.0)], mono()),
        (
            "GeistMono-Bold",
            GEIST_MONO,
            &[(*b"wght", 700.0)],
            mono_bold(),
        ),
        ("MarcellusSC", MARCELLUS_SC, &[], brand()),
    ];

    for (name, bytes, coords, family) in faces {
        // These fonts carry no hinting instructions, so subpixel binning smears
        // stems across two pixels at fractional positions.
        let tweak = FontTweak {
            coords: VariationCoords::new(coords.iter().copied()),
            subpixel_binning: Some(false),
            ..Default::default()
        };
        fonts.font_data.insert(
            name.to_owned(),
            Arc::new(FontData::from_static(bytes).tweak(tweak)),
        );
        let mut stack = vec![name.to_owned(), crate::icons::FONT_FAMILY.to_owned()];
        stack.extend(fallback.iter().cloned());
        fonts.families.insert(family, stack);
    }

    ctx.set_fonts(fonts);
    ctx.data_mut(|d| d.insert_temp(Id::new(FONTS_INSTALLED), true));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palettes_are_distinct() {
        assert_ne!(Tokens::DARK.bg, Tokens::LIGHT.bg);
        assert_ne!(Tokens::DARK.ink, Tokens::LIGHT.ink);
        assert_ne!(Tokens::DARK.canvas, Tokens::LIGHT.canvas);
        assert_ne!(Tokens::DARK.bg, Tokens::PRO_DARK.bg);
        assert_ne!(Tokens::PRO_DARK.panel, Tokens::PRO_MEDIUM.panel);
        assert_ne!(Tokens::SOFT_DARK.bg, Tokens::SOLARIZED_DARK.bg);
    }

    #[test]
    fn theme_modes_have_labels_and_icons() {
        assert_eq!(
            ThemeMode::ALL,
            [ThemeMode::System, ThemeMode::Dark, ThemeMode::Light]
        );
        assert_eq!(ThemeMode::System.icon(), crate::icons::Icon::Monitor);
        assert_eq!(ThemeMode::Dark.icon(), crate::icons::Icon::Moon);
        assert_eq!(ThemeMode::Light.icon(), crate::icons::Icon::Sun);
        assert_eq!(ThemeMode::System.label(), "Follow System");
        assert_eq!(ThemeMode::Dark.label(), "Dark");
        assert_eq!(ThemeMode::Light.label(), "Light");
    }

    #[test]
    fn every_theme_family_has_distinct_dark_and_light_palettes() {
        for family in ThemeFamily::ALL {
            let dark = family.dark_tokens();
            let light = family.light_tokens();
            assert!(dark.dark, "{} dark palette must be dark", family.label());
            assert!(
                !light.dark,
                "{} light palette must be light",
                family.label()
            );
            assert_ne!(
                dark.bg,
                light.bg,
                "{} needs distinct dark/light backgrounds",
                family.label()
            );
            assert_ne!(
                dark.ink,
                light.ink,
                "{} needs distinct dark/light foregrounds",
                family.label()
            );
        }

        // Families must be visually distinguishable from one another.
        for (i, a) in ThemeFamily::ALL.iter().enumerate() {
            for b in ThemeFamily::ALL.iter().skip(i + 1) {
                assert_ne!(
                    a.dark_tokens().bg,
                    b.dark_tokens().bg,
                    "{} and {} share a dark background",
                    a.label(),
                    b.label()
                );
                assert_ne!(
                    a.light_tokens().bg,
                    b.light_tokens().bg,
                    "{} and {} share a light background",
                    a.label(),
                    b.label()
                );
            }
        }
    }

    #[test]
    fn theme_selection_resolves_family_and_mode() {
        let dark = ThemeSelection {
            family: ThemeFamily::Catppuccin,
            mode: ThemeMode::Dark,
        };
        let light = ThemeSelection {
            family: ThemeFamily::Catppuccin,
            mode: ThemeMode::Light,
        };
        let system_dark = ThemeSelection {
            family: ThemeFamily::Nord,
            mode: ThemeMode::System,
        };
        assert_eq!(dark.tokens(false), Tokens::CATPPUCCIN_MOCHA);
        assert_eq!(light.tokens(true), Tokens::CATPPUCCIN_LATTE);
        assert_eq!(system_dark.tokens(true), Tokens::NORD_DARK);
        assert_eq!(system_dark.tokens(false), Tokens::NORD_LIGHT);
        assert_eq!(
            ThemeSelection::default(),
            ThemeSelection {
                family: ThemeFamily::Studio,
                mode: ThemeMode::System
            }
        );
    }

    #[test]
    fn legacy_choices_map_to_families() {
        assert_eq!(
            ThemeSelection::from(ThemeChoice::Dark),
            ThemeSelection {
                family: ThemeFamily::Studio,
                mode: ThemeMode::Dark
            }
        );
        assert_eq!(
            ThemeSelection::from(ThemeChoice::Light),
            ThemeSelection {
                family: ThemeFamily::Studio,
                mode: ThemeMode::Light
            }
        );
        assert_eq!(
            ThemeSelection::from(ThemeChoice::SolarizedDark),
            ThemeSelection {
                family: ThemeFamily::Solarized,
                mode: ThemeMode::Dark
            }
        );
    }

    #[test]
    fn apply_sets_square_hairline_visuals() {
        let ctx = egui::Context::default();
        apply(&ctx, ThemeChoice::Dark);

        let visuals = ctx.style_of(egui::Theme::Dark).visuals.clone();
        assert_eq!(visuals.widgets.inactive.corner_radius, CornerRadius::ZERO);
        assert_eq!(visuals.widgets.hovered.expansion, 0.0);
        assert_eq!(visuals.panel_fill, Tokens::DARK.bg);
        assert_eq!(visuals.selection.bg_fill, Tokens::DARK.accent);
    }

    #[test]
    fn install_fonts_does_not_panic() {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let mut output = ctx.run_ui(Default::default(), |ui| {
            ui.label(
                egui::RichText::new("LEVEL CRAFT")
                    .font(FontId::new(18.0, display()))
                    .size(18.0),
            );
            ui.label(
                egui::RichText::new("HUD 100%")
                    .font(FontId::new(10.0, mono()))
                    .size(10.0),
            );
            ui.label(
                egui::RichText::new("Mapveil LEVEL DESIGN")
                    .font(FontId::new(17.0, brand()))
                    .size(17.0),
            );
            ui.label(crate::icons::Icon::Layer.rich(&ctx, 14.0, Color32::WHITE));
        });
        assert_eq!(
            crate::icons::family(&ctx),
            FontFamily::Name(crate::icons::FONT_FAMILY.into())
        );
        output.textures_delta.clear();
    }

    #[test]
    fn all_palettes_have_visible_outlines() {
        for family in ThemeFamily::ALL {
            for dark in [true, false] {
                let t = if dark {
                    family.dark_tokens()
                } else {
                    family.light_tokens()
                };
                assert!(
                    color_dist(t.line, t.panel) > 0 && color_dist(t.line, t.sunken) > 0,
                    "{family:?} (dark={dark}) line {:?} must differ from panel {:?} and sunken {:?}",
                    t.line,
                    t.panel,
                    t.sunken
                );
                assert!(
                    color_dist(t.line_strong, t.panel) > 0
                        && color_dist(t.line_strong, t.sunken) > 0,
                    "{family:?} (dark={dark}) line_strong {:?} must differ from panel {:?} and sunken {:?}",
                    t.line_strong,
                    t.panel,
                    t.sunken
                );
            }
        }
    }
}
