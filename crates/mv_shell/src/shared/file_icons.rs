//! Colored SVG icons for Mapveil file formats (`.mvproj`, `.mvw`, `.mvlevel`,
//! `.mvl`, `.mvt`, `.mve`, `.mvn`), derived from `assets/Icons/`.
//!
//! Each icon renders as a dark rounded badge with a distinct vibrant accent
//! color so file formats are immediately distinguishable and never plain white.

use std::borrow::Cow;
use std::sync::Arc;

use egui::load::Bytes;
use egui::{Color32, ImageSource};

/// Metadata and icon source for one Mapveil file format.
#[derive(Debug, Clone, Copy)]
pub struct FileFormatIconInfo {
    /// Lowercase extension without leading dot (e.g. `"mvw"`).
    pub ext: &'static str,
    /// Human-readable description (e.g. `"Mapveil World"`).
    pub label: &'static str,
    /// Distinct accent color for this format.
    pub color: Color32,
}

/// Ordered list of all Mapveil file formats.
pub const ALL_FILE_FORMATS: &[FileFormatIconInfo] = &[
    FileFormatIconInfo {
        ext: "mvproj",
        label: "Mapveil Project",
        color: Color32::from_rgb(0xF5, 0xB7, 0x42),
    },
    FileFormatIconInfo {
        ext: "mvw",
        label: "Mapveil World",
        color: Color32::from_rgb(0x4D, 0xA6, 0xFF),
    },
    FileFormatIconInfo {
        ext: "mvlevel",
        label: "Mapveil Level",
        color: Color32::from_rgb(0x4A, 0xDE, 0x80),
    },
    FileFormatIconInfo {
        ext: "mvl",
        label: "Mapveil Layer",
        color: Color32::from_rgb(0xC0, 0x84, 0xFC),
    },
    FileFormatIconInfo {
        ext: "mvt",
        label: "Mapveil Tileset",
        color: Color32::from_rgb(0xFB, 0x92, 0x3C),
    },
    FileFormatIconInfo {
        ext: "mve",
        label: "Mapveil Entity",
        color: Color32::from_rgb(0x94, 0xC8, 0x78),
    },
    FileFormatIconInfo {
        ext: "mvn",
        label: "Mapveil Enum",
        color: Color32::from_rgb(0xF4, 0x72, 0xB6),
    },
];

/// Returns the colored SVG [`ImageSource`] for a Mapveil file extension
/// (with or without a leading `.`).
pub fn file_format_svg(ext: &str) -> Option<ImageSource<'static>> {
    let clean = ext.trim_start_matches('.').to_ascii_lowercase();
    let (uri, raw): (&'static str, &'static [u8]) = match clean.as_str() {
        "mvproj" | "lcproj" => (
            "bytes://file_icons/mvproj.svg",
            include_bytes!("../../../../assets/file_icons/mvproj.svg"),
        ),
        "mvw" => (
            "bytes://file_icons/mvw.svg",
            include_bytes!("../../../../assets/file_icons/mvw.svg"),
        ),
        "mvlevel" => (
            "bytes://file_icons/mvlevel.svg",
            include_bytes!("../../../../assets/file_icons/mvlevel.svg"),
        ),
        "mvl" => (
            "bytes://file_icons/mvl.svg",
            include_bytes!("../../../../assets/file_icons/mvl.svg"),
        ),
        "mvt" => (
            "bytes://file_icons/mvt.svg",
            include_bytes!("../../../../assets/file_icons/mvt.svg"),
        ),
        "mve" => (
            "bytes://file_icons/mve.svg",
            include_bytes!("../../../../assets/file_icons/mve.svg"),
        ),
        "mvn" => (
            "bytes://file_icons/mvn.svg",
            include_bytes!("../../../../assets/file_icons/mvn.svg"),
        ),
        _ => return None,
    };
    Some(ImageSource::Bytes {
        uri: Cow::Borrowed(uri),
        bytes: Bytes::Shared(Arc::from(raw)),
    })
}

/// Returns the accent color associated with a Mapveil file extension.
pub fn file_format_color(ext: &str) -> Option<Color32> {
    let clean = ext.trim_start_matches('.').to_ascii_lowercase();
    let key = if clean == "lcproj" {
        "mvproj"
    } else {
        clean.as_str()
    };
    ALL_FILE_FORMATS
        .iter()
        .find(|f| f.ext == key)
        .map(|f| f.color)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_format_has_svg_and_color() {
        for info in ALL_FILE_FORMATS {
            assert!(
                file_format_svg(info.ext).is_some(),
                "missing svg for {}",
                info.ext
            );
            assert!(
                file_format_color(info.ext).is_some(),
                "missing color for {}",
                info.ext
            );
        }
        assert!(file_format_svg(".mvw").is_some());
        assert!(file_format_svg("unknown").is_none());
    }
}
