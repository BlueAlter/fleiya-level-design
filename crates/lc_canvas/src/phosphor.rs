//! Embedded Phosphor Regular icon font & codepoints (adapted from egui-phosphor 0.14.0, MIT OR Apache-2.0).

use egui::{FontData, FontDefinitions, FontFamily};

const PHOSPHOR_TTF: &[u8] = include_bytes!("../../../assets/fonts/Phosphor.ttf");

/// Registers the Phosphor Regular font under the `"phosphor"` family and as a fallback for `Proportional`.
pub fn add_to_fonts(fonts: &mut FontDefinitions) {
    let name = "phosphor";
    fonts
        .font_data
        .insert(name.into(), FontData::from_static(PHOSPHOR_TTF).into());
    if let Some(font_keys) = fonts.families.get_mut(&FontFamily::Proportional) {
        let at = font_keys.len().min(1);
        font_keys.insert(at, name.into());
    }
    let mut keys = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if !keys.iter().any(|k| k == name) {
        keys.insert(keys.len().min(1), name.into());
    }
    fonts.families.insert(FontFamily::Name(name.into()), keys);
}

/// Regular-weight Phosphor icon codepoints used by [`crate::icons::Icon`].
pub mod regular {
    pub const APP_WINDOW: &str = "\u{E5DA}";
    pub const ARROW_CLOCKWISE: &str = "\u{E036}";
    pub const ARROW_COUNTER_CLOCKWISE: &str = "\u{E038}";
    pub const ARROW_SQUARE_IN: &str = "\u{E5DC}";
    pub const ARROWS_IN_LINE_VERTICAL: &str = "\u{E532}";
    pub const ARROWS_OUT_CARDINAL: &str = "\u{E0A4}";
    pub const ARROWS_OUT_LINE_VERTICAL: &str = "\u{E536}";
    pub const BROOM: &str = "\u{EC54}";
    pub const BUG: &str = "\u{E5F4}";
    pub const CARET_DOWN: &str = "\u{E136}";
    pub const CARET_LEFT: &str = "\u{E138}";
    pub const CARET_RIGHT: &str = "\u{E13A}";
    pub const CARET_UP: &str = "\u{E13C}";
    pub const CHECK: &str = "\u{E182}";
    pub const CHECK_CIRCLE: &str = "\u{E184}";
    pub const CLIPBOARD: &str = "\u{E196}";
    pub const CODE: &str = "\u{E1BC}";
    pub const COMPASS: &str = "\u{E1C8}";
    pub const COPY: &str = "\u{E1CA}";
    pub const CORNERS_OUT: &str = "\u{E1D0}";
    pub const CUBE: &str = "\u{E1DA}";
    pub const CURSOR: &str = "\u{E1DC}";
    pub const DOTS_SIX_VERTICAL: &str = "\u{EAE2}";
    pub const DOTS_THREE: &str = "\u{E1FE}";
    pub const DOTS_THREE_VERTICAL: &str = "\u{E208}";
    pub const ERASER: &str = "\u{E21E}";
    pub const EXPORT: &str = "\u{EAF0}";
    pub const EYE: &str = "\u{E220}";
    pub const EYE_SLASH: &str = "\u{E224}";
    pub const EYEDROPPER: &str = "\u{E568}";
    pub const FILE: &str = "\u{E230}";
    pub const FILE_PLUS: &str = "\u{E236}";
    pub const FLOPPY_DISK: &str = "\u{E248}";
    pub const FOLDER: &str = "\u{E24A}";
    pub const FOLDER_OPEN: &str = "\u{E256}";
    pub const FOLDER_SIMPLE: &str = "\u{E25A}";
    pub const GEAR: &str = "\u{E270}";
    pub const GLOBE: &str = "\u{E288}";
    pub const GRID_FOUR: &str = "\u{E296}";
    pub const GRID_NINE: &str = "\u{EC8C}";
    pub const HAND: &str = "\u{E298}";
    pub const HOUSE: &str = "\u{E2C2}";
    pub const IMAGE: &str = "\u{E2CA}";
    pub const IMAGE_SQUARE: &str = "\u{E2CC}";
    pub const INFO: &str = "\u{E2CE}";
    pub const LINK: &str = "\u{E2E2}";
    pub const LINK_BREAK: &str = "\u{E2E4}";
    pub const LIST_BULLETS: &str = "\u{E2F2}";
    pub const LIST_PLUS: &str = "\u{E2F8}";
    pub const LOCK: &str = "\u{E2FA}";
    pub const LOCK_OPEN: &str = "\u{E306}";
    pub const MAGIC_WAND: &str = "\u{E6B6}";
    pub const MAGNET: &str = "\u{E680}";
    pub const MAGNIFYING_GLASS: &str = "\u{E30C}";
    pub const MAGNIFYING_GLASS_MINUS: &str = "\u{E30E}";
    pub const MAGNIFYING_GLASS_PLUS: &str = "\u{E310}";
    pub const MAP_PIN: &str = "\u{E316}";
    pub const MAP_TRIFOLD: &str = "\u{E31A}";
    pub const MINUS: &str = "\u{E32A}";
    pub const MINUS_CIRCLE: &str = "\u{E32C}";
    pub const PAINT_BRUSH: &str = "\u{E6F0}";
    pub const PAINT_BUCKET: &str = "\u{E392}";
    pub const PALETTE: &str = "\u{E6C8}";
    pub const PAUSE: &str = "\u{E39E}";
    pub const PENCIL: &str = "\u{E3AE}";
    pub const PLAY: &str = "\u{E3D0}";
    pub const PLUS: &str = "\u{E3D4}";
    pub const PLUS_CIRCLE: &str = "\u{E3D6}";
    pub const QUESTION: &str = "\u{E3E8}";
    pub const RECTANGLE: &str = "\u{E3F0}";
    pub const SELECTION: &str = "\u{E69A}";
    pub const SHAPES: &str = "\u{EC5E}";
    pub const SLIDERS_HORIZONTAL: &str = "\u{E434}";
    pub const SPARKLE: &str = "\u{E6A2}";
    pub const SQUARE_SPLIT_HORIZONTAL: &str = "\u{E870}";
    pub const SQUARE_SPLIT_VERTICAL: &str = "\u{E874}";
    pub const SQUARES_FOUR: &str = "\u{E464}";
    pub const STACK: &str = "\u{E466}";
    pub const STAR: &str = "\u{E46A}";
    pub const SWATCHES: &str = "\u{E5B8}";
    pub const TAG: &str = "\u{E478}";
    pub const TRASH: &str = "\u{E4A6}";
    pub const TREE_STRUCTURE: &str = "\u{E67C}";
    pub const WARNING: &str = "\u{E4E0}";
    pub const X: &str = "\u{E4F6}";
    pub const X_CIRCLE: &str = "\u{E4F8}";
}
