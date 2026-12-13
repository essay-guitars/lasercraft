//! Open and save dialogs. They run asynchronously so no host's event loop blocks, and report back
//! through a channel that `App` polls once per frame.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

/// Each kind of dialog remembers its own last folder (desktop only; the web has no paths).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Folder {
    Open,
    Project,
    Gcode,
    SdCard,
}

impl Folder {
    const ALL: [Self; 4] = [Self::Open, Self::Project, Self::Gcode, Self::SdCard];

    fn key(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Project => "project",
            Self::Gcode => "gcode",
            Self::SdCard => "sd-card",
        }
    }
}

/// The remembered folders as the file stores them: one `key<TAB>path` per line.
fn parse_folders(text: &str) -> BTreeMap<Folder, PathBuf> {
    text.lines()
        .filter_map(|line| {
            let (key, path) = line.split_once('\t')?;
            let folder = Folder::ALL.into_iter().find(|f| f.key() == key)?;
            (!path.is_empty()).then(|| (folder, PathBuf::from(path)))
        })
        .collect()
}

fn format_folders(folders: &BTreeMap<Folder, PathBuf>) -> String {
    folders
        .iter()
        .filter_map(|(f, p)| {
            let p = p.to_str()?;
            // A path with a line break or tab could not be read back.
            (!p.contains(['\n', '\r', '\t'])).then(|| format!("{}\t{p}\n", f.key()))
        })
        .collect()
}

/// How many recent projects the File menu lists.
pub const RECENT: usize = 10;

/// The recent projects as the file stores them: one path per line, newest first.
fn parse_recent(text: &str) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for line in text.lines().filter(|l| !l.is_empty()) {
        let path = PathBuf::from(line);
        if !out.contains(&path) && out.len() < RECENT {
            out.push(path);
        }
    }
    out
}

fn format_recent(recent: &[PathBuf]) -> String {
    recent
        .iter()
        .filter_map(|p| {
            let p = p.to_str()?;
            (!p.contains(['\n', '\r'])).then(|| format!("{p}\n"))
        })
        .collect()
}

/// `path` first, then the others it was not, at most `RECENT`.
fn push_recent(recent: &mut Vec<PathBuf>, path: &Path) {
    recent.retain(|p| p != path);
    recent.insert(0, path.to_path_buf());
    recent.truncate(RECENT);
}

/// A file of LaserCraft's own in the platform's per-user settings folder.
fn settings_file(name: &str) -> Option<PathBuf> {
    folders_file().map(|f| f.with_file_name(name))
}

/// Where the remembered folders are kept: the platform's per-user settings folder.
#[cfg(not(target_arch = "wasm32"))]
fn folders_file() -> Option<PathBuf> {
    let env = |k: &str| {
        std::env::var_os(k)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let base = if cfg!(target_os = "macos") {
        env("HOME")?.join("Library/Application Support")
    } else if cfg!(windows) {
        env("APPDATA")?
    } else {
        env("XDG_CONFIG_HOME").or_else(|| env("HOME").map(|h| h.join(".config")))?
    };
    Some(base.join("LaserCraft").join("folders.txt"))
}

#[cfg(target_arch = "wasm32")]
fn folders_file() -> Option<PathBuf> {
    None
}

pub enum Event {
    Opened {
        name: String,
        bytes: Vec<u8>,
        path: Option<std::path::PathBuf>,
    },
    Saved {
        name: String,
        path: Option<std::path::PathBuf>,
    },
    Failed(String),
}

pub struct Files {
    tx: Sender<Event>,
    rx: Receiver<Event>,
    /// Folders the dialogs picked from, reported by the background tasks.
    picked_tx: Sender<(Folder, PathBuf)>,
    picked_rx: Receiver<(Folder, PathBuf)>,
    folders: BTreeMap<Folder, PathBuf>,
    /// The projects opened or saved last, newest first (desktop only).
    recent: Vec<PathBuf>,
}

impl Default for Files {
    fn default() -> Self {
        let (tx, rx) = channel();
        let (picked_tx, picked_rx) = channel();
        let folders = folders_file()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .map(|t| parse_folders(&t))
            .unwrap_or_default();
        let recent = settings_file("recent.txt")
            .and_then(|f| std::fs::read_to_string(f).ok())
            .map(|t| parse_recent(&t))
            .unwrap_or_default();
        Self {
            tx,
            rx,
            picked_tx,
            picked_rx,
            folders,
            recent,
        }
    }
}

/// Start a dialog in the folder last used for this kind, if it still exists.
fn start_in(dialog: rfd::AsyncFileDialog, folder: Option<&Path>) -> rfd::AsyncFileDialog {
    match folder {
        Some(dir) if dir.is_dir() => dialog.set_directory(dir),
        _ => dialog,
    }
}

/// Where a picked file lives; the web has no paths.
#[cfg(not(target_arch = "wasm32"))]
fn file_path(file: &rfd::FileHandle) -> Option<std::path::PathBuf> {
    Some(file.path().to_path_buf())
}

#[cfg(target_arch = "wasm32")]
fn file_path(_: &rfd::FileHandle) -> Option<std::path::PathBuf> {
    None
}

/// Run a future to the end without blocking the UI thread.
#[cfg(not(target_arch = "wasm32"))]
fn spawn(fut: impl std::future::Future<Output = ()> + Send + 'static) {
    std::thread::spawn(move || pollster::block_on(fut));
}

/// Run a future on the browser's event loop; it need not be `Send` there.
#[cfg(target_arch = "wasm32")]
fn spawn(fut: impl std::future::Future<Output = ()> + 'static) {
    wasm_bindgen_futures::spawn_local(fut);
}

impl Files {
    /// Read a dropped file in the background; it reaches `poll` as `Opened`.
    #[cfg(target_arch = "wasm32")]
    pub fn read_dropped(&self, ctx: &egui::Context, file: egui::DroppedFileHandle) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        spawn(async move {
            let name = file
                .path()
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let event = match file.bytes_async().await {
                Ok(bytes) => Event::Opened {
                    name,
                    bytes,
                    path: None,
                },
                Err(e) => Event::Failed(format!("{name}: {e}")),
            };
            let _ = tx.send(event);
            ctx.request_repaint();
        });
    }

    /// Everything that finished since the last call.
    pub fn poll(&mut self) -> Vec<Event> {
        let picked: Vec<_> = self.picked_rx.try_iter().collect();
        for (folder, file) in picked {
            self.remember(folder, &file);
        }
        self.rx.try_iter().collect()
    }

    /// Note the folder of `file` for this kind of dialog and keep it for the next start.
    fn remember(&mut self, folder: Folder, file: &Path) {
        let Some(dir) = file.parent().filter(|d| !d.as_os_str().is_empty()) else {
            return;
        };
        if self.folders.get(&folder).map(PathBuf::as_path) == Some(dir) {
            return;
        }
        self.folders.insert(folder, dir.to_path_buf());
        // Not being able to remember is no reason to bother anyone.
        if let Some(path) = folders_file() {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, format_folders(&self.folders));
        }
    }

    /// The projects opened or saved last, newest first.
    pub fn recent(&self) -> &[PathBuf] {
        &self.recent
    }

    /// Put a project at the top of the recent list and keep the list for the next start.
    pub fn add_recent(&mut self, path: &Path) {
        push_recent(&mut self.recent, path);
        self.store_recent();
    }

    pub fn clear_recent(&mut self) {
        self.recent.clear();
        self.store_recent();
    }

    fn store_recent(&self) {
        // Not being able to remember is no reason to bother anyone.
        if let Some(path) = settings_file("recent.txt") {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, format_recent(&self.recent));
        }
    }

    /// Open a file by its path, without asking. It reaches `poll` as `Opened`, or as `Failed`
    /// (and leaves the recent list) when it cannot be read.
    pub fn open_path(&mut self, path: &Path) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let event = match std::fs::read(path) {
            Ok(bytes) => Event::Opened {
                name,
                bytes,
                path: Some(path.to_path_buf()),
            },
            Err(e) => {
                self.recent.retain(|p| p != path);
                self.store_recent();
                let reason = if e.kind() == std::io::ErrorKind::NotFound {
                    ui_text::t("file.recent_gone").to_owned()
                } else {
                    e.to_string()
                };
                Event::Failed(format!("{name}: {reason}"))
            }
        };
        let _ = self.tx.send(event);
    }

    /// Ask for a file to open. It reaches `poll` as `Opened`; cancelling sends nothing.
    pub fn open(&self, ctx: &egui::Context) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        let picked_tx = self.picked_tx.clone();
        let dir = self.folders.get(&Folder::Open).cloned();
        spawn(async move {
            let picked = start_in(rfd::AsyncFileDialog::new(), dir.as_deref())
                .add_filter(
                    "LaserCraft",
                    &["svg", "lcproj", "json", "png", "jpg", "jpeg", "pgm"],
                )
                .pick_file()
                .await;
            if let Some(file) = picked {
                let name = file.file_name();
                let bytes = file.read().await;
                let path = file_path(&file);
                if let Some(p) = &path {
                    let _ = picked_tx.send((Folder::Open, p.clone()));
                }
                let _ = tx.send(Event::Opened { name, bytes, path });
                ctx.request_repaint();
            }
        });
    }

    /// Write to a known path without asking; reports `Saved` or `Failed`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn save_to(&mut self, path: PathBuf, bytes: Vec<u8>) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let event = match std::fs::write(&path, bytes) {
            Ok(()) => {
                self.remember(Folder::Project, &path);
                Event::Saved {
                    name,
                    path: Some(path),
                }
            }
            Err(e) => Event::Failed(format!("{name}: {e}")),
        };
        let _ = self.tx.send(event);
    }

    /// Ask where to save `bytes`; reports `Saved(name)` or `Failed`.
    pub fn save(
        &self,
        ctx: &egui::Context,
        folder: Folder,
        file_name: &str,
        extension: &str,
        bytes: Vec<u8>,
    ) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        let picked_tx = self.picked_tx.clone();
        let dir = self.folders.get(&folder).cloned();
        let (file_name, extension) = (file_name.to_owned(), extension.to_owned());
        spawn(async move {
            let picked = start_in(rfd::AsyncFileDialog::new(), dir.as_deref())
                .set_file_name(&file_name)
                .add_filter(&extension, &[extension.as_str()])
                .save_file()
                .await;
            if let Some(file) = picked {
                let event = match file.write(&bytes).await {
                    Ok(()) => {
                        if let Some(p) = file_path(&file) {
                            let _ = picked_tx.send((folder, p));
                        }
                        Event::Saved {
                            name: file.file_name(),
                            path: file_path(&file),
                        }
                    }
                    Err(e) => Event::Failed(format!("{}: {e}", file.file_name())),
                };
                let _ = tx.send(event);
                ctx.request_repaint();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remembered_folders_survive_a_round_trip_and_bad_lines_are_skipped() {
        let mut folders = BTreeMap::new();
        folders.insert(Folder::Open, PathBuf::from("/a/designs"));
        folders.insert(Folder::SdCard, PathBuf::from("/Volumes/SD"));
        folders.insert(Folder::Gcode, PathBuf::from("/bad\npath"));
        let text = format_folders(&folders);
        let back = parse_folders(&format!("{text}nonsense\nunknown\t/x\nproject\t\n"));
        assert_eq!(back.len(), 2);
        assert_eq!(back.get(&Folder::Open), Some(&PathBuf::from("/a/designs")));
        assert_eq!(
            back.get(&Folder::SdCard),
            Some(&PathBuf::from("/Volumes/SD"))
        );
    }

    #[test]
    fn recent_projects_keep_the_newest_ten_once_each() {
        let mut recent = Vec::new();
        for n in 0..12 {
            push_recent(&mut recent, Path::new(&format!("/p/{n}.lcproj")));
        }
        push_recent(&mut recent, Path::new("/p/5.lcproj"));
        assert_eq!(recent.len(), RECENT);
        assert_eq!(recent[0], PathBuf::from("/p/5.lcproj"));
        assert_eq!(recent[1], PathBuf::from("/p/11.lcproj"));
        assert_eq!(recent.iter().filter(|p| p.ends_with("5.lcproj")).count(), 1);
        let back = parse_recent(&format_recent(&recent));
        assert_eq!(back, recent);
    }
}
