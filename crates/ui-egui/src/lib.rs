//! The egui front end. [`App`] draws into an `egui::Ui`, so any host (eframe on desktop and web,
//! a test harness) can run it.

mod canvas;
mod device;
mod files;
mod layout;
mod library;
mod link;
mod machine;
mod panels;
mod program;
mod ruler;
mod state;

use files::Folder;
use panels::Action;
use theme::Tokens;
use ui_kit::Dock;
use ui_text::t;

pub use state::State;

#[derive(Default)]
pub struct App {
    pub state: State,
    themed: Option<bool>,
    files: files::Files,
}

impl App {
    /// Open a file the host got from the user (dialog, command line, drop).
    pub fn open(&mut self, name: &str, bytes: &[u8]) {
        self.state.open(name, bytes);
    }

    /// The user's own operations, once after each change, as preset files for the host to store.
    pub fn take_changed_operations(&mut self) -> Option<Vec<String>> {
        self.state.library.take_changed()
    }

    /// The user's own operations the host stored earlier.
    pub fn load_operations(&mut self, texts: &[String]) {
        self.state.library.load(texts);
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let tokens = tokens(self.state.dark);
        if self.themed != Some(self.state.dark) {
            if self.themed.is_none() {
                ui_kit::install_fonts(&ctx);
            }
            theme::apply(&ctx, &tokens);
            self.themed = Some(self.state.dark);
        }

        self.state.link.update(&ctx);
        let laser = self.state.workspace == layout::Workspace::Laser;
        self.state.sim.active = laser && self.state.device == Some(device::Tool::Simulate);
        if !self.state.sim.active {
            self.state.sim.playing = false;
        }
        if !laser || self.state.device != Some(device::Tool::Run) {
            self.state.link.armed = false;
        }
        self.handle_drops(&ctx);
        self.handle_shortcuts(&ctx);

        let mut action = None;
        ui_kit::top_bar(ui, "toolbar", &tokens, |ui, bar| {
            action = panels::toolbar(ui, &mut self.state, self.files.recent(), bar);
        });
        ui_kit::dock(ui, "status", Dock::Bottom, &tokens, |ui| {
            panels::status(ui, &self.state, &tokens);
        });
        let stage = ui.available_rect_before_wrap();
        ui_kit::centre(ui, &tokens, |ui| canvas::show(ui, &mut self.state, &tokens));
        // The cards float over the canvas, clear of its rulers.
        let cards = stage
            .with_min_x(stage.min.x + ruler::THICKNESS)
            .with_min_y(stage.min.y + ruler::THICKNESS);
        self.workspace_switcher(&ctx, cards, &tokens);
        match self.state.workspace {
            layout::Workspace::Program => program::ribbon(&ctx, cards, &mut self.state, &tokens),
            layout::Workspace::Laser => device::ribbon(&ctx, cards, &mut self.state, &tokens),
            layout::Workspace::Design | layout::Workspace::Machine => {}
        }
        if self.state.workspace != layout::Workspace::Program {
            self.state.draft = None;
        }
        self.panels(&ctx, cards, &tokens);

        match panels::dpi_dialog(&ctx, &mut self.state, &tokens) {
            Some(true) => self.state.confirm_pending(),
            Some(false) => self.state.pending = None,
            None => {}
        }
        self.handle_files();
        if let Some(action) = action {
            self.perform(&ctx, action);
        }
    }

    fn workspace_switcher(&mut self, ctx: &egui::Context, bounds: egui::Rect, tokens: &Tokens) {
        use layout::Workspace;
        let entries: Vec<ui_kit::WorkspaceEntry> = Workspace::ALL
            .iter()
            .map(|w| ui_kit::WorkspaceEntry {
                title: w.title(),
                detail: w.detail(),
            })
            .collect();
        let current = Workspace::ALL
            .iter()
            .position(|w| *w == self.state.workspace)
            .unwrap_or(0);
        let label = t("workspace.label");
        if let Some(n) =
            ui_kit::workspace_switcher(ctx, bounds, label, label, current, &entries, tokens)
        {
            let next = Workspace::ALL[n];
            if self.state.workspace == Workspace::Design && next == Workspace::Program {
                self.state.tree_fold = self.state.tree_fold.wrapping_add(1).max(1);
            }
            self.state.workspace = next;
        }
    }

    /// The four panels: docked into the left or right column, or floating.
    fn panels(&mut self, ctx: &egui::Context, bounds: egui::Rect, tokens: &Tokens) {
        use layout::PanelId;
        use ui_kit::Place;
        let text = layout::text();
        for (n, (side, place, id)) in [
            (Dock::Left, Place::Left, "column-left"),
            (Dock::Right, Place::Right, "column-right"),
        ]
        .into_iter()
        .enumerate()
        {
            let docked: Vec<PanelId> = PanelId::ALL
                .into_iter()
                .filter(|p| {
                    let s = self.state.panels.get(*p);
                    self.shown(*p) && s.place == place
                })
                .collect();
            let dialog = n == 1 && self.state.draft.is_some();
            let device = n == 0
                && self.state.workspace == layout::Workspace::Laser
                && self.state.device.is_some();
            let machine = n == 0 && self.state.workspace == layout::Workspace::Machine;
            if docked.is_empty() && !dialog && !device && !machine {
                continue;
            }
            let mut width = self.state.panels.columns[n];
            // The switcher sits at the top left; the left column starts below it.
            let below = if n == 0 {
                bounds.with_min_y(bounds.min.y + ui_kit::SWITCHER_HEIGHT + ui_kit::TOP_GAP)
            } else if matches!(
                self.state.workspace,
                layout::Workspace::Program | layout::Workspace::Laser
            ) {
                // The ribbon card spans the width above the right column.
                bounds.with_min_y(bounds.min.y + ui_kit::RIBBON_HEIGHT + ui_kit::TOP_GAP)
            } else {
                bounds
            };
            ui_kit::column(
                ctx,
                id,
                below,
                side,
                &mut width,
                tokens,
                text.resize,
                |ui| {
                    for p in docked {
                        self.panel(ui, p, &text, tokens);
                    }
                    if dialog {
                        program::dialog(ui, &mut self.state, tokens);
                    }
                    if device {
                        device::panel(ui, &mut self.state, tokens);
                    }
                    if machine {
                        machine::panel(ui, &mut self.state, tokens);
                    }
                },
            );
            self.state.panels.columns[n] = width;
        }
        for p in PanelId::ALL {
            let s = self.state.panels.get(p);
            if self.shown(p) && s.place == Place::Floating {
                let mut width = s.width;
                ui_kit::float(
                    ctx,
                    p.key(),
                    bounds,
                    &mut width,
                    s.maximized,
                    tokens,
                    text.resize,
                    |ui| self.panel(ui, p, &text, tokens),
                );
                let mut now = self.state.panels.get(p);
                now.width = width;
                self.state.panels.set(p, now);
            }
        }
    }

    /// Whether a panel is on screen: open, in this workspace, for the attributes with something
    /// selected, and for the terminal with a device connected.
    fn shown(&self, p: layout::PanelId) -> bool {
        self.state.panels.get(p).open
            && self.state.workspace.shows(p)
            && (p != layout::PanelId::Attributes || !self.state.selected.is_empty())
            && (p != layout::PanelId::Terminal || self.state.link.connected())
    }

    fn panel(
        &mut self,
        ui: &mut egui::Ui,
        p: layout::PanelId,
        text: &ui_kit::PanelText,
        tokens: &Tokens,
    ) {
        let mut st = self.state.panels.get(p);
        let state = &mut self.state;
        ui_kit::panel(ui, p.title(), &mut st, text, tokens, |ui, part| {
            use layout::PanelId::{Attributes, Browser, Operations, Terminal};
            use ui_kit::Part::{Content, Footer};
            match (p, part) {
                (Browser, Content) => panels::browser(ui, state, tokens),
                (Attributes, Content) => panels::items(ui, state),
                (Operations, Content) => program::operations(ui, state, tokens),
                (Operations, Footer) => program::operations_footer(ui, state, tokens),
                (Terminal, Content) => device::terminal(ui, state, tokens),
                (Terminal, Footer) => device::terminal_footer(ui, state, tokens),
                (Browser | Attributes, Footer) => {}
            }
        });
        // Keep a width the float call just changed.
        st.width = self.state.panels.get(p).width;
        self.state.panels.set(p, st);
    }

    fn perform(&mut self, ctx: &egui::Context, action: Action) {
        match action {
            Action::SetDark(d) => self.state.dark = d,
            Action::ToggleLanguage => ui_text::set_language(match ui_text::language() {
                ui_text::Language::English => ui_text::Language::German,
                ui_text::Language::German => ui_text::Language::English,
            }),
            Action::New => self.state.new_tab(),
            Action::Open => self.files.open(ctx),
            Action::OpenRecent(path) => self.files.open_path(&path),
            Action::ClearRecent => self.files.clear_recent(),
            Action::SaveProject => self.save_project(ctx, false),
            Action::SaveProjectAs => self.save_project(ctx, true),
            Action::ExportGcode => {
                self.save(ctx, Folder::Gcode, "gcode.export", "job.gcode", "gcode");
            }
            Action::ExportGcodeHere => {
                let name = "job-sd.gcode";
                self.save(ctx, Folder::SdCard, "gcode.export_here", name, "gcode");
            }
        }
    }

    /// Save over the file the project came from or was saved to; ask only when it has none
    /// (or for "save as", and always on the web, where there are no paths).
    fn save_project(&mut self, ctx: &egui::Context, ask: bool) {
        #[cfg(target_arch = "wasm32")]
        let _ = ask;
        #[cfg(not(target_arch = "wasm32"))]
        if let (false, Some(path)) = (ask, self.state.file.clone()) {
            if let Some(text) = self.state.run("project.export", None) {
                self.files.save_to(path, text.into_bytes());
            }
            return;
        }
        let name = if self.state.name.is_empty() {
            "project".to_owned()
        } else {
            self.state.name.clone()
        };
        let name = format!("{name}.lcproj");
        self.save(ctx, Folder::Project, "project.export", &name, "lcproj");
    }

    /// Run the export command now, so the file holds what is on screen at the click.
    fn save(
        &mut self,
        ctx: &egui::Context,
        folder: Folder,
        command: &str,
        name: &str,
        extension: &str,
    ) {
        if let Some(text) = self.state.run(command, None) {
            self.files
                .save(ctx, folder, name, extension, text.into_bytes());
        }
    }

    fn handle_files(&mut self) {
        for event in self.files.poll() {
            match event {
                files::Event::Opened { name, bytes, path } => {
                    self.state.open(&name, &bytes);
                    if name.ends_with(".lcproj") && !self.state.failed {
                        if let Some(p) = &path {
                            self.files.add_recent(p);
                        }
                        self.state.file = path;
                    }
                }
                files::Event::Saved { name, path } => {
                    if let Some(stem) = name.strip_suffix(".lcproj") {
                        self.state.name = stem.to_owned();
                        if let Some(p) = &path {
                            self.files.add_recent(p);
                        }
                        self.state.file = path;
                    }
                    self.state.failed = false;
                    self.state.status = format!("{}: {name}", t("status.saved"));
                }
                files::Event::Failed(message) => {
                    self.state.failed = true;
                    self.state.status = message;
                }
            }
        }
    }

    /// Native: the bytes are at hand. The web reads them asynchronously (see below).
    #[cfg(not(target_arch = "wasm32"))]
    fn handle_drops(&mut self, ctx: &egui::Context) {
        let files = ctx.input(|i| i.raw.dropped_files.clone());
        for file in files {
            let name = file
                .path()
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            match file.bytes() {
                Ok(bytes) => {
                    self.state.open(&name, &bytes);
                    if name.ends_with(".lcproj") && !self.state.failed {
                        self.state.file = Some(file.path().to_path_buf());
                    }
                }
                Err(e) => {
                    self.state.failed = true;
                    self.state.status = format!("{name}: {e}");
                }
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn handle_drops(&mut self, ctx: &egui::Context) {
        for file in ctx.input(|i| i.raw.dropped_files.clone()) {
            self.files.read_dropped(ctx, file);
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let (undo, redo) = ctx.input_mut(|i| {
            let redo = i.consume_key(
                egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
                egui::Key::Z,
            );
            (i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z), redo)
        });
        if redo {
            self.state.run("edit.redo", None);
        } else if undo {
            self.state.run("edit.undo", None);
        }
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let (all, delete) = ctx.input_mut(|i| {
            let delete = i.consume_key(egui::Modifiers::NONE, egui::Key::Delete)
                || i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace);
            (
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::A),
                delete,
            )
        });
        if all {
            self.state.select_all();
        }
        if delete
            && self.state.workspace == layout::Workspace::Design
            && !self.state.selected.is_empty()
        {
            let ids = state::ids_arg(&self.state.selected);
            self.state.run("group.delete", Some(&ids));
        }
    }
}

fn tokens(dark: bool) -> Tokens {
    if dark {
        Tokens::dark()
    } else {
        Tokens::light()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frames(app: &mut App, n: usize) {
        let ctx = egui::Context::default();
        for _ in 0..n {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1280.0, 800.0),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| app.ui(ui));
            output.textures_delta.clear();
        }
    }

    #[test]
    fn every_screen_draws_without_panicking() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="50" height="50"><rect width="50" height="50"/></svg>"#;
        let mut app = App::default();
        frames(&mut app, 3);
        app.open("a.svg", svg.as_bytes());
        assert!(app.state.pending.is_some());
        frames(&mut app, 3);
        app.state.confirm_pending();
        app.state.add_operation("op.cut");
        app.state.add_operation("op.fill");
        app.state.add_operation("op.raster");
        app.state.run("op.set", Some("0 power 60"));
        app.open("p.pgm", b"P2 2 2 255 0 255 255 0");
        frames(&mut app, 2);
        app.state.workspace = layout::Workspace::Program;
        app.state.open_tool(program::Tool::Raster);
        frames(&mut app, 2);
        app.state.draft = None;
        app.state.workspace = layout::Workspace::Laser;
        for tool in device::Tool::ALL {
            app.state.device = Some(tool);
            frames(&mut app, 2);
        }
        app.state.workspace = layout::Workspace::Machine;
        frames(&mut app, 2);
        app.state.dark = false;
        frames(&mut app, 3);
        assert!(!app.state.failed, "{}", app.state.status);
    }
}
