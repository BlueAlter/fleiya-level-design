//! Shared visual identity for layer kinds (asset icons and badge colors).
//!
//! Both the Layers workspace and the editor's Layers panel use these helpers so
//! a layer kind always renders with the same icon regardless of where it is shown.

use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

use egui::load::Bytes;
use egui::{Color32, ImageSource};
use lc_core::layer::LayerKind;

fn normalize_layer_svg(raw: &str) -> Arc<[u8]> {
    let normalized = raw
        .replace("#000000", "#ffffff")
        .replace("#000;", "#fff;")
        .replace("#000}", "#fff}");
    Arc::from(normalized.into_bytes().into_boxed_slice())
}

/// Returns the SVG asset icon for a [`LayerKind`] from `assets/Icons/`.
pub fn layer_kind_svg(kind: LayerKind) -> ImageSource<'static> {
    match kind {
        LayerKind::IntGrid => {
            static BYTES: OnceLock<Arc<[u8]>> = OnceLock::new();
            let b = BYTES.get_or_init(|| {
                normalize_layer_svg(include_str!("../../../assets/Icons/IntGrid.svg"))
            });
            ImageSource::Bytes {
                uri: Cow::Borrowed("bytes://layers/IntGrid.svg"),
                bytes: Bytes::Shared(Arc::clone(b)),
            }
        }
        LayerKind::Tiles => {
            static BYTES: OnceLock<Arc<[u8]>> = OnceLock::new();
            let b = BYTES.get_or_init(|| {
                normalize_layer_svg(include_str!("../../../assets/Icons/Tilemap-Layers.svg"))
            });
            ImageSource::Bytes {
                uri: Cow::Borrowed("bytes://layers/Tilemap-Layers.svg"),
                bytes: Bytes::Shared(Arc::clone(b)),
            }
        }
        LayerKind::Entities => {
            static BYTES: OnceLock<Arc<[u8]>> = OnceLock::new();
            let b = BYTES.get_or_init(|| {
                normalize_layer_svg(include_str!("../../../assets/Icons/Entity.svg"))
            });
            ImageSource::Bytes {
                uri: Cow::Borrowed("bytes://layers/Entity.svg"),
                bytes: Bytes::Shared(Arc::clone(b)),
            }
        }
        LayerKind::Auto => {
            static BYTES: OnceLock<Arc<[u8]>> = OnceLock::new();
            let b = BYTES.get_or_init(|| {
                normalize_layer_svg(include_str!("../../../assets/Icons/Auto-Rules-Layer.svg"))
            });
            ImageSource::Bytes {
                uri: Cow::Borrowed("bytes://layers/Auto-Rules-Layer.svg"),
                bytes: Bytes::Shared(Arc::clone(b)),
            }
        }
    }
}

/// Returns the semantic badge color for a [`LayerKind`].
pub const fn layer_kind_color(kind: LayerKind) -> Color32 {
    match kind {
        LayerKind::IntGrid => Color32::from_rgb(240, 160, 60),
        LayerKind::Tiles => Color32::from_rgb(96, 165, 250),
        LayerKind::Entities => Color32::from_rgb(148, 200, 120),
        LayerKind::Auto => Color32::from_rgb(192, 132, 252),
    }
}
