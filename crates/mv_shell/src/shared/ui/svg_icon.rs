//! Helpers for rendering tintable SVG icon assets from `assets/Icons/`.

use std::borrow::Cow;
use std::sync::{Arc, OnceLock};

use egui::load::Bytes;
use egui::ImageSource;

/// Returns a cached, tintable [`ImageSource`] for an embedded SVG asset.
///
/// Black fills in the source SVG are normalized to white so `egui::Image::tint`
/// applies theme tokens cleanly without altering the asset file.
pub fn normalized_svg_source(
    uri: &'static str,
    raw_svg: &'static str,
    slot: &'static OnceLock<Arc<[u8]>>,
) -> ImageSource<'static> {
    let bytes = slot.get_or_init(|| normalize_svg_for_tint(raw_svg));
    ImageSource::Bytes {
        uri: Cow::Borrowed(uri),
        bytes: Bytes::Shared(Arc::clone(bytes)),
    }
}

/// Converts black `#000000` fills in source SVGs to `#ffffff` for theme tinting.
fn normalize_svg_for_tint(raw_svg: &str) -> Arc<[u8]> {
    let normalized = raw_svg
        .replace("#000000", "#ffffff")
        .replace("#000;", "#fff;")
        .replace("#000}", "#fff}");
    Arc::from(normalized.into_bytes().into_boxed_slice())
}
