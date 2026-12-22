//! Asynchronous native file dialogs for opening and saving projects.
//!
//! Dialogs run on a worker thread so the egui frame loop never blocks. Results are
//! delivered through a [`FileDialogHandle`] which the shell polls once per frame.
//!
//! Headless environments (no `DISPLAY`/`WAYLAND_DISPLAY` on Linux and BSDs) report
//! [`FileDialogOutcome::Unavailable`] immediately instead of trying to show a native
//! dialog. Set `MV_DISABLE_FILE_DIALOGS=1` to force that fallback on a desktop.

use mv_core::fields::FieldValue;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

/// Result produced by a file dialog request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileDialogOutcome {
    /// The user picked a path.
    Selected(PathBuf),
    /// The user dismissed the dialog without picking a path.
    Cancelled,
    /// No native dialog could be shown in this environment.
    Unavailable,
}

/// Handle to an in-flight file dialog request.
pub struct FileDialogHandle {
    receiver: Receiver<FileDialogOutcome>,
}

impl FileDialogHandle {
    fn from_receiver(receiver: Receiver<FileDialogOutcome>) -> Self {
        Self { receiver }
    }

    /// Creates a handle that reports `outcome` on the next poll.
    pub fn ready(outcome: FileDialogOutcome) -> Self {
        let (sender, receiver) = mpsc::channel();
        let _ = sender.send(outcome);
        Self::from_receiver(receiver)
    }

    /// Creates a handle together with the sender used to complete it later.
    pub fn channel() -> (Self, Sender<FileDialogOutcome>) {
        let (sender, receiver) = mpsc::channel();
        (Self::from_receiver(receiver), sender)
    }

    /// Returns the outcome once the dialog finishes, or `None` while it is pending.
    pub fn try_take(&self) -> Option<FileDialogOutcome> {
        match self.receiver.try_recv() {
            Ok(outcome) => Some(outcome),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                tracing::warn!("File dialog worker exited without a result");
                Some(FileDialogOutcome::Unavailable)
            }
        }
    }
}

/// Backend that can request native open and "Save As" dialogs.
pub trait FileDialogService: Send + Sync {
    /// Requests a project file to open.
    fn open_project(&self) -> FileDialogHandle;

    /// Requests a destination file for "Save As".
    fn save_project_as(&self) -> FileDialogHandle;
}

/// Native `rfd`-backed file dialog service.
pub struct NativeFileDialogService {
    available: bool,
}

impl NativeFileDialogService {
    /// Creates a service that uses native dialogs when a desktop session exists.
    pub fn new() -> Self {
        Self {
            available: desktop_available(),
        }
    }

    /// Creates a service with an explicit availability flag (used by tests).
    pub fn with_availability(available: bool) -> Self {
        Self { available }
    }

    fn spawn(&self, request: DialogRequest) -> FileDialogHandle {
        if !self.available {
            return FileDialogHandle::ready(FileDialogOutcome::Unavailable);
        }

        let (sender, receiver) = mpsc::channel();
        let spawn = std::thread::Builder::new()
            .name("lc-file-dialog".to_string())
            .spawn(move || {
                let outcome = run_dialog(request);
                if sender.send(outcome).is_err() {
                    tracing::warn!("File dialog result receiver was dropped");
                }
            });

        match spawn {
            Ok(_) => FileDialogHandle::from_receiver(receiver),
            Err(error) => {
                tracing::error!(%error, "Failed to spawn file dialog thread");
                FileDialogHandle::ready(FileDialogOutcome::Unavailable)
            }
        }
    }
}

impl Default for NativeFileDialogService {
    fn default() -> Self {
        Self::new()
    }
}

impl FileDialogService for NativeFileDialogService {
    fn open_project(&self) -> FileDialogHandle {
        self.spawn(DialogRequest::OpenProject)
    }

    fn save_project_as(&self) -> FileDialogHandle {
        self.spawn(DialogRequest::SaveProjectAs)
    }
}

#[derive(Debug, Clone, Copy)]
enum DialogRequest {
    OpenProject,
    SaveProjectAs,
}

fn run_dialog(request: DialogRequest) -> FileDialogOutcome {
    let dialog = match request {
        DialogRequest::OpenProject => rfd::FileDialog::new()
            .add_filter(
                "Mapveil Files",
                &[
                    "mvproj", "mvw", "mvlevel", "mvl", "mvt", "mve", "mvn", "lcproj",
                ],
            )
            .set_title("Open Mapveil Level Design"),
        DialogRequest::SaveProjectAs => rfd::FileDialog::new()
            .add_filter("Mapveil Level Design", &["mvproj", "lcproj"])
            .set_title("Save Mapveil Level Design As")
            .set_file_name("project.mvproj"),
    };
    let picked = match request {
        DialogRequest::OpenProject => dialog.pick_file(),
        DialogRequest::SaveProjectAs => dialog.save_file(),
    };

    match picked {
        Some(path) => FileDialogOutcome::Selected(path),
        None => FileDialogOutcome::Cancelled,
    }
}

/// Adds the `.mvproj` extension when the user omits it in the save dialog.
pub(crate) fn normalize_project_path(path: PathBuf) -> PathBuf {
    if path.extension().is_some() {
        path
    } else {
        path.with_extension("mvproj")
    }
}

/// Opens a native file picker for importing a `.mvlevel` file.
// pub(crate) fn pick_level_file(initial_dir: Option<&Path>) -> Option<PathBuf> {
//     let mut dialog = rfd::FileDialog::new()
//         .add_filter("Mapveil Level", &["mvlevel"])
//         .set_title("Import Level");
//     if let Some(dir) = initial_dir {
//         dialog = dialog.set_directory(dir);
//     }
//     dialog.pick_file()
// }

/// Opens a native file picker allowing several `.mvlevel` files to be selected.
pub(crate) fn pick_level_files(initial_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut dialog = rfd::FileDialog::new()
        .add_filter("Mapveil Level", &["mvlevel"])
        .set_title("Import Levels");
    if let Some(dir) = initial_dir {
        dialog = dialog.set_directory(dir);
    }
    dialog.pick_files().unwrap_or_default()
}

/// Opens a native file picker and returns the picked path relative to `root`
/// when it lives inside the project, using forward slashes for storage.
pub(crate) fn pick_file_relative_to(
    root: Option<&Path>,
    accept_extensions: &[String],
) -> Option<String> {
    let mut dialog = rfd::FileDialog::new();
    if let Some(root) = root {
        dialog = dialog.set_directory(root);
    }
    if !accept_extensions.is_empty() {
        let exts: Vec<&str> = accept_extensions.iter().map(String::as_str).collect();
        dialog = dialog.add_filter("Allowed files", &exts);
    }
    let picked = dialog.pick_file()?;
    Some(format_picked_path(root, &picked))
}

fn format_picked_path(root: Option<&Path>, picked: &Path) -> String {
    let path = root
        .and_then(|root| picked.strip_prefix(root).ok())
        .unwrap_or(picked);
    path.to_string_lossy().replace('\\', "/")
}

/// Opens a file picker for a `FilePath` value or array element and updates it in place.
pub(crate) fn browse_file_value(
    browse_request: Option<Option<usize>>,
    accept_extensions: &[String],
    root: Option<&Path>,
    value: &mut FieldValue,
) -> bool {
    let Some(array_index) = browse_request else {
        return false;
    };
    let Some(picked) = pick_file_relative_to(root, accept_extensions) else {
        return false;
    };
    apply_picked_file_value(value, array_index, picked)
}

fn apply_picked_file_value(
    value: &mut FieldValue,
    array_index: Option<usize>,
    picked: String,
) -> bool {
    match array_index {
        None => {
            *value = FieldValue::FilePath(picked);
            true
        }
        Some(index) => match value {
            FieldValue::Array(items) => {
                let Some(slot) = items.get_mut(index) else {
                    return false;
                };
                *slot = FieldValue::FilePath(picked);
                true
            }
            _ => false,
        },
    }
}

#[cfg(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "dragonfly",
    target_os = "netbsd",
    target_os = "openbsd"
))]
fn desktop_available() -> bool {
    if std::env::var_os("MV_DISABLE_FILE_DIALOGS").is_some() {
        return false;
    }
    std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some()
}

#[cfg(not(any(
    target_os = "linux",
    target_os = "freebsd",
    target_os = "dragonfly",
    target_os = "netbsd",
    target_os = "openbsd"
)))]
fn desktop_available() -> bool {
    std::env::var_os("MV_DISABLE_FILE_DIALOGS").is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handle_reports_pending_then_outcome() {
        let (handle, sender) = FileDialogHandle::channel();
        assert_eq!(handle.try_take(), None);

        let path = PathBuf::from("/tmp/example.lcproj");
        sender
            .send(FileDialogOutcome::Selected(path.clone()))
            .expect("result channel must accept one outcome");

        assert_eq!(handle.try_take(), Some(FileDialogOutcome::Selected(path)));
        assert_eq!(handle.try_take(), None);
    }

    #[test]
    fn dropped_worker_reports_unavailable() {
        let (handle, sender) = FileDialogHandle::channel();
        drop(sender);

        assert_eq!(handle.try_take(), Some(FileDialogOutcome::Unavailable));
    }

    #[test]
    fn unavailable_service_returns_immediately() {
        let service = NativeFileDialogService::with_availability(false);

        assert_eq!(
            service.open_project().try_take(),
            Some(FileDialogOutcome::Unavailable)
        );
        assert_eq!(
            service.save_project_as().try_take(),
            Some(FileDialogOutcome::Unavailable)
        );
    }

    #[test]
    fn normalize_project_path_adds_missing_extension() {
        assert_eq!(
            normalize_project_path(PathBuf::from("/tmp/my_game")),
            PathBuf::from("/tmp/my_game.mvproj")
        );
        assert_eq!(
            normalize_project_path(PathBuf::from("/tmp/my_game.mvproj")),
            PathBuf::from("/tmp/my_game.mvproj")
        );
        assert_eq!(
            normalize_project_path(PathBuf::from("/tmp/archive.backup")),
            PathBuf::from("/tmp/archive.backup")
        );
    }

    #[test]
    fn picked_path_is_relativized_to_project_root() {
        let root = Path::new("game");
        let inside = root.join("assets").join("hero.png");
        assert_eq!(format_picked_path(Some(root), &inside), "assets/hero.png");
        let outside = Path::new("other").join("hero.png");
        assert_eq!(format_picked_path(Some(root), &outside), "other/hero.png");
        assert_eq!(format_picked_path(None, &inside), "game/assets/hero.png");
    }

    #[test]
    fn picked_file_value_updates_single_and_array_entries() {
        let mut single = FieldValue::FilePath(String::new());
        assert!(apply_picked_file_value(&mut single, None, "a.lua".into()));
        assert_eq!(single, FieldValue::FilePath("a.lua".into()));

        let mut array = FieldValue::Array(vec![
            FieldValue::FilePath("old.lua".into()),
            FieldValue::FilePath("keep.lua".into()),
        ]);
        assert!(apply_picked_file_value(
            &mut array,
            Some(0),
            "new.lua".into()
        ));
        assert_eq!(
            array,
            FieldValue::Array(vec![
                FieldValue::FilePath("new.lua".into()),
                FieldValue::FilePath("keep.lua".into()),
            ])
        );
        assert!(!apply_picked_file_value(
            &mut array,
            Some(5),
            "missing.lua".into()
        ));
        let mut not_array = FieldValue::FilePath(String::new());
        assert!(!apply_picked_file_value(
            &mut not_array,
            Some(0),
            "x.lua".into()
        ));
    }
}
