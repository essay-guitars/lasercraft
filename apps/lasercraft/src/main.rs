//! The host: a native window (files named on the command line are opened) or, built for
//! `wasm32` with `trunk`, a canvas in the page around `ui_egui::App`.

// A release build on Windows is a window app: no console window opens beside it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

struct Host(ui_egui::App);

impl eframe::App for Host {
    fn ui(&mut self, ui: &mut eframe::egui::Ui, _frame: &mut eframe::Frame) {
        self.0.ui(ui);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(texts) = self.0.take_changed_operations() {
            store::save(&texts);
        }
    }
}

/// The user's own operations, one preset file each in the user's config folder. The web build keeps
/// them for the session only.
#[cfg(not(target_arch = "wasm32"))]
mod store {
    use std::path::PathBuf;

    fn folder() -> Option<PathBuf> {
        let base = if cfg!(target_os = "macos") {
            PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support")
        } else if cfg!(windows) {
            PathBuf::from(std::env::var_os("APPDATA")?)
        } else {
            std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".config")))?
        };
        Some(base.join("lasercraft").join("operations"))
    }

    pub fn load() -> Vec<String> {
        let Some(dir) = folder() else {
            return Vec::new();
        };
        let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "json"))
            .collect();
        files.sort();
        files
            .iter()
            .filter_map(|p| std::fs::read_to_string(p).ok())
            .collect()
    }

    pub fn save(texts: &[String]) {
        let Some(dir) = folder() else {
            return;
        };
        if std::fs::create_dir_all(&dir).is_err() {
            return;
        }
        for old in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            if old.path().extension().is_some_and(|x| x == "json") {
                let _ = std::fs::remove_file(old.path());
            }
        }
        for (i, text) in texts.iter().enumerate() {
            if let Err(e) = std::fs::write(dir.join(format!("{i:03}.json")), text) {
                eprintln!("operations: {e}");
            }
        }
    }
}

/// The user's language tag: the system setting on macOS (a Finder launch has no `LANG`), else the
/// environment.
#[cfg(not(target_arch = "wasm32"))]
fn locale() -> String {
    if cfg!(target_os = "macos") {
        let first = std::process::Command::new("defaults")
            .args(["read", "-g", "AppleLanguages"])
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .and_then(|t| t.split('"').nth(1).map(str::to_owned));
        if let Some(tag) = first {
            return tag;
        }
    }
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
        .unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result {
    ui_text::set_language(ui_text::language_of(&locale()));
    let mut app = ui_egui::App::default();
    app.load_operations(&store::load());
    for path in std::env::args().skip(1) {
        let name = std::path::Path::new(&path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match std::fs::read(&path) {
            Ok(bytes) => app.open(&name, &bytes),
            Err(e) => eprintln!("{path}: {e}"),
        }
    }
    let icon = ui_kit::app_icon().map(|(rgba, width, height)| eframe::egui::IconData {
        rgba,
        width,
        height,
    });
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(ui_text::t("app.title"))
            .with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };
    let options = match icon {
        Some(icon) => eframe::NativeOptions {
            viewport: options.viewport.with_icon(icon),
            ..options
        },
        None => options,
    };
    eframe::run_native(
        ui_text::t("app.title"),
        options,
        Box::new(|_| Ok(Box::new(Host(app)))),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use eframe::wasm_bindgen::JsCast;
    if let Some(tag) = eframe::web_sys::window().and_then(|w| w.navigator().language()) {
        ui_text::set_language(ui_text::language_of(&tag));
    }
    wasm_bindgen_futures::spawn_local(async {
        let canvas = eframe::web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id("lasercraft"))
            .and_then(|e| e.dyn_into::<eframe::web_sys::HtmlCanvasElement>().ok());
        let Some(canvas) = canvas else {
            return;
        };
        let _ = eframe::WebRunner::new()
            .start(
                canvas,
                eframe::WebOptions::default(),
                Box::new(|_| Ok(Box::new(Host(ui_egui::App::default())))),
            )
            .await;
    });
}
