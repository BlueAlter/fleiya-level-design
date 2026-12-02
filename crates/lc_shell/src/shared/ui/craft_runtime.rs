//! Runtime bootstrap and theme synchronization for `storytold/craft-libs` UI crates.

use std::sync::Arc;

use craft_host::target::ShellInfo;
use craft_theme::ModeChoice;
use craft_ui_contract::runtime::env::RootEnv;
use craft_ui_contract::runtime::frame::{self, FrameInput};
use craft_ui_contract::InstallSpec;
use craft_window::system::NoWindows;
use egui::{Context, Id};

/// Installs the `craft-ui-contract` runtime plugin on `ctx` once.
///
/// Safe to call repeatedly across frames or test setups; does nothing if already
/// installed or if `ctx` is already mid-pass with the plugin active.
pub fn ensure_craft_ui_installed(ctx: &Context) {
    let installed_key = Id::unique("craft_ui_runtime_installed");
    let already_flagged = ctx.data(|d| d.get_temp::<bool>(installed_key).unwrap_or(false));
    if already_flagged {
        return;
    }

    let spec = InstallSpec::new(ShellInfo::default(), Arc::new(NoWindows));
    match craft_ui_contract::install(ctx, spec) {
        Ok(()) | Err(craft_ui_contract::InstallError::AlreadyInstalled) => {
            ctx.data_mut(|d| d.insert_temp(installed_key, true));
        }
        Err(craft_ui_contract::InstallError::DuringPass) => {
            // Wait until outside an active pass, or skip silently if already inside one.
        }
        Err(err) => {
            tracing::warn!("Failed to install craft-ui runtime: {err}");
        }
    }
}

/// Synchronizes `craft-ui` root environment mode (Dark / Light) for upcoming frames.
pub fn sync_craft_theme(ctx: &Context, dark_mode: bool) {
    let mode = if dark_mode {
        ModeChoice::Dark
    } else {
        ModeChoice::Light
    };
    let root = RootEnv::default().mode(mode);
    frame::set_input(ctx, FrameInput::new(root));
}
