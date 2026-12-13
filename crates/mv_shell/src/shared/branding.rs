//! Branding assets: the window/taskbar icon and the header wordmark texture.
//!
//! The source art is a square illustration exported to a rounded PNG at
//! `assets/branding/app_icon.png`; both the OS icon and the in-app wordmark
//! read from that single file.

const APP_ICON_PNG: &[u8] = include_bytes!("../../../../assets/branding/app_icon.png");
const ICON_TEXTURE_NAME: &str = "mv_brand_app_icon";
const ICON_TEXTURE_ID: &str = "mv_brand_app_icon_handle";

const LAUNCHER_BANNER_PNG: &[u8] =
    include_bytes!("../../../../assets/branding/launcher_banner.png");
const LAUNCHER_BANNER_TEXTURE_NAME: &str = "lc_brand_launcher_banner";
const LAUNCHER_BANNER_TEXTURE_ID: &str = "lc_brand_launcher_banner_handle";

/// Decodes the bundled icon into RGBA data for the OS window/taskbar icon.
///
/// Falls back to a fully transparent pixel if the embedded asset cannot be
/// decoded, so a corrupt asset never prevents the app from starting.
pub fn app_icon() -> egui::IconData {
    match image::load_from_memory(APP_ICON_PNG) {
        Ok(img) => {
            let img = img.to_rgba8();
            let (width, height) = img.dimensions();
            egui::IconData {
                rgba: img.into_raw(),
                width,
                height,
            }
        }
        Err(_) => egui::IconData {
            rgba: vec![0, 0, 0, 0],
            width: 1,
            height: 1,
        },
    }
}

/// Loads the bundled icon once per context and returns its texture handle.
pub fn icon_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let id = egui::Id::new(ICON_TEXTURE_ID);
    if let Some(handle) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(handle);
    }
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    let color_image = egui::ColorImage::from_rgba_unmultiplied(
        [width as usize, height as usize],
        &img.into_raw(),
    );
    let handle = ctx.load_texture(ICON_TEXTURE_NAME, color_image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    Some(handle)
}

/// Loads the bundled launcher banner once per context and returns its texture.
///
/// The banner is painted full-bleed by the launcher; a decode failure returns
/// `None` so the launcher can fall back to a flat panel fill.
pub fn launcher_banner_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let id = egui::Id::new(LAUNCHER_BANNER_TEXTURE_ID);
    if let Some(handle) = ctx.data(|d| d.get_temp::<egui::TextureHandle>(id)) {
        return Some(handle);
    }
    let img = image::load_from_memory(LAUNCHER_BANNER_PNG)
        .ok()?
        .to_rgba8();
    let (width, height) = img.dimensions();
    let color_image = egui::ColorImage::from_rgba_unmultiplied(
        [width as usize, height as usize],
        &img.into_raw(),
    );
    let handle = ctx.load_texture(
        LAUNCHER_BANNER_TEXTURE_NAME,
        color_image,
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(id, handle.clone()));
    Some(handle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_icon_decodes_to_rgba() {
        let icon = app_icon();
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.rgba.len(), 256 * 256 * 4);
        assert!(
            icon.rgba.as_chunks::<4>().0.iter().any(|px| px[3] > 0),
            "icon must not be fully transparent"
        );
    }

    #[test]
    fn bundled_launcher_banner_decodes_to_a_wide_image() {
        let img = image::load_from_memory(LAUNCHER_BANNER_PNG).expect("banner must decode");
        assert!(
            img.width() > img.height(),
            "the launcher banner must be a wide image"
        );
    }
}
