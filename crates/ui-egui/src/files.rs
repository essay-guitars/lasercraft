//! Open and save dialogs. They run asynchronously so no host's event loop blocks, and report back
//! through a channel that `App` polls once per frame.

use std::sync::mpsc::{channel, Receiver, Sender};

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
}

impl Default for Files {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self { tx, rx }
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
    pub fn poll(&self) -> Vec<Event> {
        self.rx.try_iter().collect()
    }

    /// Ask for a file to open. It reaches `poll` as `Opened`; cancelling sends nothing.
    pub fn open(&self, ctx: &egui::Context) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        spawn(async move {
            let picked = rfd::AsyncFileDialog::new()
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
                let _ = tx.send(Event::Opened { name, bytes, path });
                ctx.request_repaint();
            }
        });
    }

    /// Write to a known path without asking; reports `Saved` or `Failed`.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn save_to(&self, path: std::path::PathBuf, bytes: Vec<u8>) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let event = match std::fs::write(&path, bytes) {
            Ok(()) => Event::Saved {
                name,
                path: Some(path),
            },
            Err(e) => Event::Failed(format!("{name}: {e}")),
        };
        let _ = self.tx.send(event);
    }

    /// Ask where to save `bytes`; reports `Saved(name)` or `Failed`.
    pub fn save(&self, ctx: &egui::Context, file_name: &str, extension: &str, bytes: Vec<u8>) {
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        let (file_name, extension) = (file_name.to_owned(), extension.to_owned());
        spawn(async move {
            let picked = rfd::AsyncFileDialog::new()
                .set_file_name(&file_name)
                .add_filter(&extension, &[extension.as_str()])
                .save_file()
                .await;
            if let Some(file) = picked {
                let event = match file.write(&bytes).await {
                    Ok(()) => Event::Saved {
                        name: file.file_name(),
                        path: file_path(&file),
                    },
                    Err(e) => Event::Failed(format!("{}: {e}", file.file_name())),
                };
                let _ = tx.send(event);
                ctx.request_repaint();
            }
        });
    }
}
