//! The app's state and everything it does besides drawing. Every change to the document goes
//! through an engine command, so undo/redo and failure handling are the engine's.

use engine::{Output, Session};
use toolpath::Move;
use viewport2d::Camera;

/// The longest side of the image preview texture, in pixels.
const PREVIEW_SIDE: usize = 2048;

/// An SVG waiting for the user to confirm its resolution.
pub struct PendingSvg {
    pub name: String,
    pub text: String,
    pub dpi: f64,
    pub width_mm: f64,
    pub height_mm: f64,
}

/// Playback of the toolpath preview: the head runs along the moves; `progress` is the share of the path length done.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sim {
    pub active: bool,
    pub playing: bool,
    pub progress: f64,
}

impl Sim {
    /// Seconds a full run takes on screen.
    pub const RUN_SECONDS: f64 = 15.0;

    pub fn advance(&mut self, dt: f64) {
        if self.active && self.playing {
            self.progress = (self.progress + dt / Self::RUN_SECONDS).min(1.0);
            if self.progress >= 1.0 {
                self.playing = false;
            }
        }
    }

    pub fn play(&mut self) {
        if self.progress >= 1.0 {
            self.progress = 0.0;
        }
        self.playing = true;
    }
}

/// A canvas handle being dragged: all numbers are from the moment the drag started.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grab {
    Scale {
        size: (f64, f64),
        distance: f64,
    },
    Rotate {
        rotation: f64,
        angle: f64,
    },
    /// A group changes step by step, so these hold the pointer's distance / angle of the last step.
    GroupScale {
        last: f64,
    },
    GroupRotate {
        last: f64,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Grabbed {
    /// The items being changed (one, or the whole selection).
    pub ids: Vec<u32>,
    pub centre: [f64; 2],
    pub grab: Grab,
}

impl Grabbed {
    /// Begin dragging at the world point `at`; None if the item cannot be scaled or rotated.
    pub fn start(item: &doc::Item, rotate: bool, at: [f64; 2]) -> Option<Self> {
        let c = item.center()?;
        let centre = [c.x, c.y];
        let (dx, dy) = (at[0] - centre[0], at[1] - centre[1]);
        let grab = if rotate {
            Grab::Rotate {
                rotation: item.transform.rotation_deg,
                angle: dy.atan2(dx).to_degrees(),
            }
        } else {
            let distance = dx.hypot(dy);
            if distance < 1e-9 {
                return None;
            }
            Grab::Scale {
                size: item.size()?,
                distance,
            }
        };
        Some(Self {
            ids: vec![item.id],
            centre,
            grab,
        })
    }

    /// Begin dragging a handle of the placed image.
    pub fn start_image(image: &doc::Image, rotate: bool, at: [f64; 2]) -> Option<Self> {
        let centre = image.centre();
        let (dx, dy) = (at[0] - centre[0], at[1] - centre[1]);
        let grab = if rotate {
            Grab::Rotate {
                rotation: image.rotation_deg,
                angle: dy.atan2(dx).to_degrees(),
            }
        } else {
            let distance = dx.hypot(dy);
            if distance < 1e-9 {
                return None;
            }
            Grab::Scale {
                size: (image.width_mm, image.height_mm()),
                distance,
            }
        };
        Some(Self {
            ids: vec![image.id],
            centre,
            grab,
        })
    }

    /// Begin dragging a handle of several items about `centre`, the middle of their box.
    pub fn start_group(
        ids: Vec<u32>,
        centre: [f64; 2],
        rotate: bool,
        at: [f64; 2],
    ) -> Option<Self> {
        let (dx, dy) = (at[0] - centre[0], at[1] - centre[1]);
        let distance = dx.hypot(dy);
        if ids.len() < 2 || distance < 1e-9 {
            return None;
        }
        let grab = if rotate {
            Grab::GroupRotate {
                last: dy.atan2(dx).to_degrees(),
            }
        } else {
            Grab::GroupScale { last: distance }
        };
        Some(Self { ids, centre, grab })
    }

    /// The engine command for the pointer now at the world point `at`.
    pub fn command(&mut self, at: [f64; 2]) -> (&'static str, String) {
        let (dx, dy) = (at[0] - self.centre[0], at[1] - self.centre[1]);
        let list = ids_arg(&self.ids);
        let id = self.ids.first().copied().unwrap_or(0);
        let [cx, cy] = self.centre;
        match &mut self.grab {
            Grab::Scale { size, distance } => {
                let f = (dx.hypot(dy) / *distance).max(0.01);
                let (w, h) = ((size.0 * f).min(100_000.0), (size.1 * f).min(100_000.0));
                ("item.size", format!("{id} {w} {h}"))
            }
            Grab::Rotate { rotation, angle } => {
                let turned = *rotation + dy.atan2(dx).to_degrees() - *angle;
                ("item.rotate", format!("{id} {}", turned % 360.0))
            }
            Grab::GroupScale { last } => {
                let now = dx.hypot(dy).max(1e-9);
                let f = (now / *last).clamp(0.01, 100.0);
                *last = now;
                ("group.scale", format!("{list} {cx} {cy} {f}"))
            }
            Grab::GroupRotate { last } => {
                let now = dy.atan2(dx).to_degrees();
                let mut step = now - *last;
                if step > 180.0 {
                    step -= 360.0;
                } else if step < -180.0 {
                    step += 360.0;
                }
                *last = now;
                ("group.rotate", format!("{list} {cx} {cy} {step}"))
            }
        }
    }
}

/// Item ids as the comma-separated list the `group.*` commands take.
/// Whether the bytes are a project file (JSON) rather than an SVG or a bitmap.
fn is_project(bytes: &[u8]) -> bool {
    std::str::from_utf8(bytes).is_ok_and(|t| t.trim_start().starts_with('{'))
}

pub fn ids_arg(ids: &[u32]) -> String {
    ids.iter().map(u32::to_string).collect::<Vec<_>>().join(",")
}

/// What belongs to one open document. The live tab's data sits in [`State`] itself; the others are
/// parked here until selected.
#[derive(Default)]
pub struct Tab {
    pub name: String,
    file: Option<std::path::PathBuf>,
    session: Session,
    camera: Camera,
    selected: Vec<u32>,
}

pub struct State {
    /// The name of the live document; empty while it has none.
    pub name: String,
    /// Where the live project is stored, once it has a place; "Save" writes there.
    pub file: Option<std::path::PathBuf>,
    /// All open documents; the slot of the live one is an empty placeholder.
    tabs: Vec<Tab>,
    active: usize,
    /// The handle the pointer is dragging on the selection.
    pub grab: Option<Grabbed>,
    /// A rubber band being dragged on empty canvas: its two corners in world coordinates.
    pub marquee: Option<([f64; 2], [f64; 2])>,
    pub link: crate::link::Link,
    pub panels: crate::layout::Panels,
    pub workspace: crate::layout::Workspace,
    /// Counts the times the Browser tree was folded (going from Design to Program); its nodes
    /// start closed after the first, all but the project itself.
    pub tree_fold: u32,
    /// The operation being set up in the Program workspace.
    pub draft: Option<crate::program::Draft>,
    /// The operation chosen in the Operations list.
    pub op_row: Option<usize>,
    pub library: crate::library::Library,
    pub sim: Sim,
    /// The tool of the Laser workspace whose card is open.
    pub device: Option<crate::device::Tool>,
    pub session: Session,
    pub camera: Camera,
    pub dark: bool,
    pub pending: Option<PendingSvg>,
    /// The items the panel edits and the canvas highlights; never part of the document.
    pub selected: Vec<u32>,
    /// The pointer is dragging the selection on the canvas.
    pub dragging: bool,
    pub status: String,
    pub failed: bool,
    pub fit_next_frame: bool,
    pub width_mm: f64,
    pub height_mm: f64,
    pub new_power: f64,
    pub new_feed: f64,
    pub new_passes: f64,
    pub revision: u64,
    cache: Option<(u64, Vec<Vec<Move>>)>,
    estimate: Option<(u64, Option<f64>)>,
    /// One preview texture per image, keyed by the image id and the bitmap it was made from.
    textures: std::collections::HashMap<u32, (usize, egui::TextureHandle)>,
}

impl Default for State {
    fn default() -> Self {
        let session = Session::default();
        let machine = &session.document.machine;
        Self {
            name: String::new(),
            file: None,
            tabs: vec![Tab::default()],
            active: 0,
            link: crate::link::Link::default(),
            panels: crate::layout::Panels::default(),
            workspace: crate::layout::Workspace::default(),
            tree_fold: 0,
            draft: None,
            op_row: None,
            library: crate::library::Library::default(),
            grab: None,
            marquee: None,
            width_mm: machine.width_mm,
            height_mm: machine.height_mm,
            session,
            camera: Camera::default(),
            dark: true,
            sim: Sim::default(),
            device: None,
            pending: None,
            selected: Vec::new(),
            dragging: false,
            status: String::new(),
            failed: false,
            fit_next_frame: true,
            new_power: 50.0,
            new_feed: 600.0,
            new_passes: 1.0,
            revision: 0,
            cache: None,
            estimate: None,
            textures: std::collections::HashMap::new(),
        }
    }
}

impl State {
    /// The tab names in order, the live one included; an unnamed document is `untitled`.
    pub fn tab_names(&self, untitled: &str) -> Vec<String> {
        let label = |n: &str| {
            if n.is_empty() {
                untitled.to_owned()
            } else {
                n.to_owned()
            }
        };
        (0..self.tabs.len())
            .map(|i| {
                label(if i == self.active {
                    &self.name
                } else {
                    &self.tabs[i].name
                })
            })
            .collect()
    }

    pub fn active_tab(&self) -> usize {
        self.active
    }

    /// True when nothing has been put into the live document yet.
    pub fn is_blank(&self) -> bool {
        let d = &self.session.document;
        d.items.is_empty() && d.images.is_empty() && !self.session.can_undo()
    }

    /// Exchange the live document with `tab` and drop everything that belonged to the old one.
    fn swap_live(&mut self, tab: &mut Tab) {
        std::mem::swap(&mut self.name, &mut tab.name);
        std::mem::swap(&mut self.file, &mut tab.file);
        std::mem::swap(&mut self.session, &mut tab.session);
        std::mem::swap(&mut self.camera, &mut tab.camera);
        std::mem::swap(&mut self.selected, &mut tab.selected);
        self.grab = None;
        self.marquee = None;
        self.dragging = false;
        self.pending = None;
        self.sim = Sim::default();
        self.revision += 1;
        self.sync_machine();
    }

    /// Show tab `i`, parking the live document.
    pub fn switch_to(&mut self, i: usize) {
        if i == self.active || i >= self.tabs.len() {
            return;
        }
        let mut target = std::mem::take(&mut self.tabs[i]);
        self.swap_live(&mut target);
        self.tabs[self.active] = target;
        self.active = i;
    }

    /// A new empty document in a tab of its own; it keeps the machine of the live one.
    pub fn new_tab(&mut self) {
        let mut fresh = Tab::default();
        fresh.session.document.machine = self.session.document.machine.clone();
        self.tabs.push(fresh);
        let last = self.tabs.len() - 1;
        self.switch_to(last);
        self.fit_next_frame = true;
    }

    /// Close tab `i`. The last tab is emptied instead.
    pub fn close_tab(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        if self.tabs.len() == 1 {
            let mut fresh = Tab::default();
            fresh.session.document.machine = self.session.document.machine.clone();
            self.swap_live(&mut fresh);
            self.fit_next_frame = true;
            return;
        }
        if i == self.active {
            let next = if i + 1 < self.tabs.len() {
                i + 1
            } else {
                i - 1
            };
            self.switch_to(next);
        }
        self.tabs.remove(i);
        if i < self.active {
            self.active -= 1;
        }
    }

    /// Run a command; the result goes to the status line. Returns its text output on success.
    pub fn run(&mut self, id: &str, arg: Option<&str>) -> Option<String> {
        match self.session.run(id, arg) {
            Ok(out) => {
                self.revision += 1;
                let doc = &self.session.document;
                self.selected.retain(|id| doc.has(*id));
                let mut hidden = std::mem::take(&mut self.session.document.hidden);
                hidden.retain(|id| self.session.document.has(*id));
                self.session.document.hidden = hidden;
                self.failed = false;
                self.sync_machine();
                match out {
                    Output::Text(t) => Some(t),
                    Output::None => Some(String::new()),
                }
            }
            Err(e) => {
                self.failed = true;
                self.status = e.to_string();
                None
            }
        }
    }

    fn sync_machine(&mut self) {
        let m = &self.session.document.machine;
        self.width_mm = m.width_mm;
        self.height_mm = m.height_mm;
    }

    /// The preview moves of every operation, recomputed only after a command ran.
    pub fn toolpaths(&mut self) -> Result<&[Vec<Move>], String> {
        let stale = self.cache.as_ref().is_none_or(|(r, _)| *r != self.revision);
        if stale {
            let moves = io::toolpaths(&self.session.document).map_err(|e| e.to_string())?;
            self.cache = Some((self.revision, moves));
        }
        Ok(self.cache.as_ref().map_or(&[][..], |(_, m)| m.as_slice()))
    }

    /// The preview texture of every image, uploaded again only when an image itself changes.
    pub fn image_textures(&mut self, ctx: &egui::Context) -> Vec<(u32, egui::TextureId)> {
        let ids: Vec<u32> = self.session.document.images.iter().map(|i| i.id).collect();
        self.textures.retain(|id, _| ids.contains(id));
        let mut out = Vec::with_capacity(ids.len());
        for image in &self.session.document.images {
            let key = std::sync::Arc::as_ptr(&image.bitmap) as usize;
            if self.textures.get(&image.id).is_none_or(|(k, _)| *k != key) {
                let bitmap = &image.bitmap;
                // Large bitmaps are sampled down; the preview does not need every pixel.
                let step = (bitmap.width().max(bitmap.height()) / PREVIEW_SIDE).max(1);
                let (w, h) = (
                    bitmap.width().div_ceil(step),
                    bitmap.height().div_ceil(step),
                );
                let mut pixels = Vec::with_capacity(w * h);
                for y in (0..bitmap.height()).step_by(step) {
                    let row = bitmap.row(y);
                    pixels.extend(row.iter().step_by(step));
                }
                let color = egui::ColorImage::from_gray([w, h], &pixels);
                let handle = ctx.load_texture(
                    format!("image-{}", image.id),
                    color,
                    egui::TextureOptions::LINEAR,
                );
                self.textures.insert(image.id, (key, handle));
            }
            if let Some((_, h)) = self.textures.get(&image.id) {
                out.push((image.id, h.id()));
            }
        }
        out
    }

    /// The program to send, with the first line and name of every operation in it; a failure
    /// goes to the status line.
    pub fn job_program(&mut self) -> Option<(String, Vec<(usize, String)>)> {
        let doc = &self.session.document;
        match io::gcode_with_starts(doc) {
            Ok((code, starts)) => {
                let names = doc.operations.iter().map(crate::program::op_name);
                Some((code, starts.into_iter().zip(names).collect()))
            }
            Err(e) => {
                self.failed = true;
                self.status = e.to_string();
                None
            }
        }
    }

    /// Estimated run time in seconds, recomputed only after a command ran.
    pub fn estimate_seconds(&mut self) -> Option<f64> {
        if self.estimate.is_none_or(|(r, _)| r != self.revision) {
            let secs = io::estimate_seconds(&self.session.document).ok();
            self.estimate = Some((self.revision, secs));
        }
        self.estimate.and_then(|(_, s)| s)
    }

    /// Open dropped or chosen data. A project file becomes a document of its own (a new tab
    /// unless this one is blank) and gives it its name. An SVG or a bitmap is imported into this
    /// document, next to what is already there; the document keeps its name (none until saved).
    pub fn open(&mut self, name: &str, bytes: &[u8]) {
        let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
        self.failed = false;
        if !is_project(bytes) {
            self.open_into_live(name, bytes);
            return;
        }
        let fresh_tab = !self.is_blank();
        if fresh_tab {
            self.new_tab();
        }
        self.name = stem.to_owned();
        self.open_into_live(name, bytes);
        if self.failed && self.is_blank() {
            self.name.clear();
            if fresh_tab {
                self.close_tab(self.active);
            }
        }
    }

    fn open_into_live(&mut self, name: &str, bytes: &[u8]) {
        let lower = name.to_ascii_lowercase();
        let text = std::str::from_utf8(bytes).ok();
        let is_svg = lower.ends_with(".svg")
            || text.is_some_and(|t| t.trim_start().starts_with('<') && t.contains("<svg"));
        if is_svg {
            match text {
                Some(t) => self.open_svg(name, t),
                None => self.fail("the SVG is not valid UTF-8"),
            }
        } else if is_project(bytes) {
            self.open_project(text.unwrap_or_default());
        } else {
            self.open_image(name, bytes);
        }
    }

    fn fail(&mut self, message: &str) {
        self.failed = true;
        self.status = message.to_owned();
    }

    fn open_svg(&mut self, name: &str, text: &str) {
        let info = match self.session.inspect_svg(text) {
            Ok(info) => info,
            Err(e) => return self.fail(&e.to_string()),
        };
        if info.needs_dpi {
            self.pending = Some(PendingSvg {
                name: name.to_owned(),
                text: text.to_owned(),
                dpi: self.session.import_options.dpi,
                width_mm: info.width_mm,
                height_mm: info.height_mm,
            });
        } else {
            self.import_svg(name, text);
        }
    }

    /// The size the pending SVG gets at `dpi`.
    pub fn set_pending_dpi(&mut self, dpi: f64) {
        let Some(p) = self.pending.as_mut() else {
            return;
        };
        p.dpi = dpi;
        let before = self.session.import_options.dpi;
        if self
            .session
            .run("import.dpi", Some(&dpi.to_string()))
            .is_ok()
        {
            if let Ok(info) = self.session.inspect_svg(&p.text) {
                p.width_mm = info.width_mm;
                p.height_mm = info.height_mm;
            }
        }
        self.session.import_options.dpi = before;
    }

    pub fn confirm_pending(&mut self) {
        let Some(p) = self.pending.take() else {
            return;
        };
        if self.run("import.dpi", Some(&p.dpi.to_string())).is_some() {
            self.import_svg(&p.name, &p.text);
        }
    }

    fn import_svg(&mut self, name: &str, text: &str) {
        self.session.import_name = name
            .rsplit_once('.')
            .map_or(name, |(stem, _)| stem)
            .to_owned();
        let before = self.session.document.items.len();
        if let Some(info) = self.run("svg.import", Some(text)) {
            self.selected = self.session.document.items
                [before.min(self.session.document.items.len())..]
                .iter()
                .map(|i| i.id)
                .collect();
            self.status = format!("{name}: {info}");
            self.fit_next_frame = true;
        }
    }

    fn open_project(&mut self, text: &str) {
        if self.run("project.import", Some(text)).is_some() {
            self.status.clear();
            self.fit_next_frame = true;
        }
    }

    /// Place a bitmap at the origin, as wide as the work area allows but at most 100 mm.
    fn open_image(&mut self, name: &str, bytes: &[u8]) {
        let width = self.session.document.machine.width_mm.min(100.0);
        let x = self.session.document.free_x();
        self.session.import_name = name
            .rsplit_once('.')
            .map_or(name, |(stem, _)| stem)
            .to_owned();
        match self.session.load_image(bytes, x, 0.0, width) {
            Ok(()) => {
                self.revision += 1;
                self.failed = false;
                self.fit_next_frame = true;
                self.selected = self
                    .session
                    .document
                    .images
                    .last()
                    .map(|i| i.id)
                    .into_iter()
                    .collect();
            }
            Err(e) => self.fail(&e.to_string()),
        }
    }

    /// The item whose panel is shown: the only one selected.
    pub fn single(&self) -> Option<u32> {
        match self.selected.as_slice() {
            [id] => Some(*id),
            _ => None,
        }
    }

    /// Select `id` alone, or add it to / remove it from the selection.
    pub fn select(&mut self, id: u32, toggle: bool) {
        if !toggle {
            self.selected = vec![id];
        } else if let Some(at) = self.selected.iter().position(|s| *s == id) {
            self.selected.remove(at);
        } else {
            self.selected.push(id);
        }
    }

    /// Select all of `ids`, or add them to the selection.
    pub fn select_many(&mut self, ids: &[u32], add: bool) {
        if !add {
            self.selected.clear();
        }
        for id in ids {
            if !self.selected.contains(id) {
                self.selected.push(*id);
            }
        }
    }

    pub fn select_all(&mut self) {
        let doc = &self.session.document;
        self.selected = doc
            .images
            .iter()
            .map(|i| i.id)
            .chain(doc.items.iter().map(|i| i.id))
            .filter(|id| !self.session.document.hidden.contains(id))
            .collect();
    }

    /// Show or hide these items in the view. A hidden item can no longer be selected.
    pub fn set_hidden(&mut self, ids: &[u32], hide: bool) {
        for id in ids {
            if hide {
                self.session.document.hidden.insert(*id);
            } else {
                self.session.document.hidden.remove(id);
            }
        }
        if hide {
            self.selected.retain(|id| !ids.contains(id));
        }
    }

    /// The box around the selection: a single item keeps its own turn, several are boxed upright.
    /// Lower left, lower right, upper right, upper left, in world coordinates.
    pub fn selection_frame(&self) -> Option<[[f64; 2]; 4]> {
        let doc = &self.session.document;
        if let Some(item) = self.single().and_then(|id| doc.item(id)) {
            return item.corners().map(|c| c.map(|p| [p.x, p.y]));
        }
        if let Some(image) = self.single().and_then(|id| doc.image(id)) {
            return Some(image.corners());
        }
        let (lo, hi) = self.selection_bounds()?;
        Some([lo, [hi[0], lo[1]], hi, [lo[0], hi[1]]])
    }

    /// The upright box around all selected items.
    pub fn selection_bounds(&self) -> Option<([f64; 2], [f64; 2])> {
        let doc = &self.session.document;
        let mut boxes: Vec<([f64; 2], [f64; 2])> = self
            .selected
            .iter()
            .filter_map(|id| doc.item(*id))
            .filter_map(doc::Item::bounds)
            .map(|(lo, hi)| ([lo.x, lo.y], [hi.x, hi.y]))
            .collect();
        boxes.extend(
            self.selected
                .iter()
                .filter_map(|id| doc.image(*id))
                .map(doc::Image::bounds),
        );
        let mut all = boxes.into_iter();
        let (mut min, mut max) = all.next()?;
        for (lo, hi) in all {
            min = [min[0].min(lo[0]), min[1].min(lo[1])];
            max = [max[0].max(hi[0]), max[1].max(hi[1])];
        }
        Some((min, max))
    }

    /// Select the items whose box touches the rectangle; `add` keeps what was selected.
    pub fn select_in(&mut self, a: [f64; 2], b: [f64; 2], add: bool) {
        let (lo, hi) = (
            [a[0].min(b[0]), a[1].min(b[1])],
            [a[0].max(b[0]), a[1].max(b[1])],
        );
        let doc = &self.session.document;
        let touches = |l: [f64; 2], h: [f64; 2]| {
            l[0] <= hi[0] && h[0] >= lo[0] && l[1] <= hi[1] && h[1] >= lo[1]
        };
        let mut hits: Vec<u32> = doc
            .images
            .iter()
            .filter(|i| {
                let (l, h) = i.bounds();
                touches(l, h) && !self.session.document.hidden.contains(&i.id)
            })
            .map(|i| i.id)
            .collect();
        hits.extend(
            doc.items
                .iter()
                .filter(|i| {
                    !self.session.document.hidden.contains(&i.id)
                        && i.bounds()
                            .is_some_and(|(l, h)| touches([l.x, l.y], [h.x, h.y]))
                })
                .map(|i| i.id),
        );
        if !add {
            self.selected.clear();
        }
        for id in hits {
            if !self.selected.contains(&id) {
                self.selected.push(id);
            }
        }
    }

    /// The topmost item whose bounding box contains `at`, give or take `tolerance` mm.
    pub fn item_at(&self, at: [f64; 2], tolerance: f64) -> Option<u32> {
        let doc = &self.session.document;
        let item = doc
            .items
            .iter()
            .rev()
            .filter(|i| !self.session.document.hidden.contains(&i.id))
            .find(|i| {
                i.bounds().is_some_and(|(lo, hi)| {
                    at[0] >= lo.x - tolerance
                        && at[0] <= hi.x + tolerance
                        && at[1] >= lo.y - tolerance
                        && at[1] <= hi.y + tolerance
                })
            })
            .map(|i| i.id);
        item.or_else(|| {
            doc.images
                .iter()
                .rev()
                .filter(|i| !self.session.document.hidden.contains(&i.id))
                .find(|image| {
                    let c = image.centre();
                    let (sin, cos) = image.rotation_deg.to_radians().sin_cos();
                    let (dx, dy) = (at[0] - c[0], at[1] - c[1]);
                    let (u, v) = (dx * cos + dy * sin, -dx * sin + dy * cos);
                    u.abs() <= image.width_mm / 2.0 + tolerance
                        && v.abs() <= image.height_mm() / 2.0 + tolerance
                })
                .map(|image| image.id)
        })
    }

    /// Add the operation of a library entry to the document.
    pub fn add_from(&mut self, op: &doc::Operation) {
        let (p, f, n) = (op.power_percent, op.feed_mm_min, op.passes);
        let (command, arg) = match op.kind {
            doc::OperationKind::Cut => ("op.cut", format!("{p} {f} {n}")),
            doc::OperationKind::Fill => (
                "op.fill",
                format!("{p} {f} {n} {} {}", op.spacing_mm, op.angle_deg),
            ),
            doc::OperationKind::Raster => ("op.raster", format!("{p} {f} {n} {}", op.spacing_mm)),
        };
        if self.run(command, Some(&arg)).is_none() {
            return;
        }
        let last = self.session.document.operations.len().saturating_sub(1);
        if op.kind == doc::OperationKind::Fill && !op.bidirectional {
            self.run("op.set", Some(&format!("{last} direction unidirectional")));
        }
    }

    pub fn add_operation(&mut self, command: &str) {
        let (p, f, n) = (self.new_power, self.new_feed, self.new_passes.round());
        let arg = match command {
            "op.fill" => format!("{p} {f} {n} 0.1 0"),
            "op.raster" => format!("{p} {f} {n} 0.1"),
            _ => format!("{p} {f} {n}"),
        };
        self.run(command, Some(&arg));
    }

    /// The box around all items, if there are any; what framing traces.
    pub fn item_bounds(&self) -> Option<([f64; 2], [f64; 2])> {
        let mut all = self
            .session
            .document
            .items
            .iter()
            .filter_map(doc::Item::bounds);
        let (lo, hi) = all.next()?;
        let (mut min, mut max) = ([lo.x, lo.y], [hi.x, hi.y]);
        for (lo, hi) in all {
            min = [min[0].min(lo.x), min[1].min(lo.y)];
            max = [max[0].max(hi.x), max[1].max(hi.y)];
        }
        Some((min, max))
    }

    /// Bounds of what the canvas should show: the work area and everything placed on it.
    pub fn bounds(&self) -> ([f64; 2], [f64; 2]) {
        let doc = &self.session.document;
        let mut max = [doc.machine.width_mm, doc.machine.height_mm];
        let mut min = [0.0_f64, 0.0];
        for (lo, hi) in doc.items.iter().filter_map(doc::Item::bounds) {
            min = [min[0].min(lo.x), min[1].min(lo.y)];
            max = [max[0].max(hi.x), max[1].max(hi.y)];
        }
        (min, max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PX_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96"><rect width="96" height="96"/></svg>"#;
    const MM_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10mm" height="10mm" viewBox="0 0 10 10"><rect width="10" height="10"/></svg>"#;

    #[test]
    fn pixel_svg_waits_for_the_dpi_and_shows_the_resulting_size() {
        let mut s = State::default();
        s.open("a.svg", PX_SVG.as_bytes());
        assert!(s.session.document.items.is_empty());
        assert!(s.pending.is_some());
        s.set_pending_dpi(72.0);
        let p = s.pending.as_ref().map(|p| p.width_mm).unwrap_or_default();
        assert!((p - 33.867).abs() < 1e-3);
        assert!((s.session.import_options.dpi - 96.0).abs() < 1e-9);
        s.confirm_pending();
        let (_, max) = s.bounds();
        assert!(max[0] >= 33.8 && !s.session.document.items.is_empty());
        assert!((s.session.import_options.dpi - 72.0).abs() < 1e-9);
    }

    #[test]
    fn physical_svg_imports_at_once_and_can_be_undone() {
        let mut s = State::default();
        s.open("a.svg", MM_SVG.as_bytes());
        assert!(s.pending.is_none());
        assert_eq!(s.session.document.items.len(), 1);
        assert!(s.run("edit.undo", None).is_some());
        assert!(s.session.document.items.is_empty());
    }

    #[test]
    fn the_imported_item_is_selected_hit_by_position_and_deselected_on_undo() {
        let mut s = State::default();
        s.open("part.svg", MM_SVG.as_bytes());
        let id = s.session.document.items.first().map(|i| i.id);
        assert!(id.is_some() && s.single() == id);
        assert_eq!(s.session.document.items[0].name, "rect");
        assert_eq!(s.item_at([5.0, 5.0], 0.0), id);
        assert_eq!(s.item_at([50.0, 50.0], 1.0), None);
        s.run("edit.undo", None);
        assert!(s.selected.is_empty());
    }

    #[test]
    fn handles_scale_about_the_centre_and_rotate_by_the_angle_moved() {
        let mut state = State::default();
        state.open("a.svg", br#"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="10mm" viewBox="0 0 20 10"><rect width="20" height="10"/></svg>"#);
        let item = state.session.document.items[0].clone();
        let c = item.center().unwrap_or(geom2d::Point::new(0.0, 0.0));
        let scale = Grabbed::start(&item, false, [c.x + 10.0, c.y])
            .map(|mut g| g.command([c.x + 20.0, c.y]));
        assert_eq!(scale, Some(("item.size", format!("{} 40 20", item.id))));
        let turn = Grabbed::start(&item, true, [c.x + 10.0, c.y])
            .map(|mut g| g.command([c.x, c.y + 10.0]));
        assert_eq!(turn, Some(("item.rotate", format!("{} 90", item.id))));
    }

    #[test]
    fn several_items_are_selected_by_toggle_or_rubber_band_and_boxed_together() {
        let mut s = State::default();
        s.open("a.svg", MM_SVG.as_bytes());
        s.run("svg.import", Some(MM_SVG));
        let ids: Vec<u32> = s.session.document.items.iter().map(|i| i.id).collect();
        assert_eq!(ids.len(), 2);
        s.select(ids[0], false);
        s.select(ids[1], true);
        assert_eq!(s.selected.len(), 2);
        s.select(ids[1], true);
        assert_eq!(s.single(), Some(ids[0]));
        s.select_in([-1000.0, -1000.0], [1000.0, 1000.0], false);
        assert_eq!(s.selected.len(), 2);
        let (lo, hi) = s.selection_bounds().unwrap_or(([1.0; 2], [0.0; 2]));
        assert!(lo[0] < hi[0] && lo[1] < hi[1]);
        s.select_in([-9000.0, -9000.0], [-8000.0, -8000.0], false);
        assert!(s.selected.is_empty());
        s.select_all();
        let mut g = Grabbed::start_group(s.selected.clone(), [0.0, 0.0], false, [10.0, 0.0]);
        let step = g.as_mut().map(|g| g.command([20.0, 0.0]));
        assert!(matches!(step, Some(("group.scale", a)) if a.ends_with(" 2")));
    }

    #[test]
    fn documents_live_in_tabs_that_keep_their_own_content() {
        let mut maker = State::default();
        maker.open("x.svg", MM_SVG.as_bytes());
        let project = maker.run("project.export", None).unwrap_or_default();
        let mut s = State::default();
        s.open("a.lcproj", project.as_bytes());
        assert_eq!(s.tab_names("new"), ["a"]);
        s.open("b.lcproj", project.as_bytes());
        assert_eq!(s.tab_names("new"), ["a", "b"]);
        assert_eq!(s.active_tab(), 1);
        s.run("item.delete", Some("1"));
        s.switch_to(0);
        assert_eq!(s.session.document.items.len(), 1);
        s.new_tab();
        assert!(s.is_blank());
        assert_eq!(s.tab_names("new"), ["a", "b", "new"]);
        s.close_tab(2);
        assert_eq!(s.active_tab(), 1);
        s.close_tab(0);
        assert_eq!(s.tab_names("new"), ["b"]);
        s.close_tab(0);
        assert!(s.is_blank());
        s.open("junk.lcproj", b"{");
        assert!(s.failed && s.is_blank());
        assert_eq!(s.tab_names("new"), ["new"]);
    }

    #[test]
    fn the_image_can_be_picked_framed_and_turned_with_its_handle() {
        let mut s = State::default();
        s.open_image("p.pgm", b"P2 2 1 255 0 255");
        let id = s.session.document.images[0].id;
        assert_eq!(s.single(), Some(id));
        assert_eq!(s.item_at([1.0, 1.0], 0.0), Some(id));
        assert!(s.selection_frame().is_some());
        let image = s.session.document.images.first().cloned();
        let c = image.as_ref().map(doc::Image::centre).unwrap_or([0.0; 2]);
        let turn = image
            .as_ref()
            .and_then(|i| Grabbed::start_image(i, true, [c[0] + 10.0, c[1]]))
            .map(|mut g| g.command([c[0], c[1] + 10.0]));
        assert_eq!(turn, Some(("item.rotate", format!("{id} 90"))));
        assert!(s.run("item.rotate", Some(&format!("{id} 90"))).is_some());
        assert_eq!(s.item_at([c[0], c[1] + 40.0], 0.0), Some(id));
        s.run("edit.undo", None);
        s.run("edit.undo", None);
        assert!(s.selected.is_empty());
    }

    #[test]
    fn playback_runs_to_the_end_and_restarts() {
        let mut sim = Sim {
            active: true,
            ..Sim::default()
        };
        sim.advance(1.0);
        assert!(sim.progress == 0.0, "paused does not advance");
        sim.play();
        sim.advance(Sim::RUN_SECONDS / 2.0);
        assert!((sim.progress - 0.5).abs() < 1e-9);
        sim.advance(Sim::RUN_SECONDS);
        assert!(sim.progress == 1.0 && !sim.playing);
        sim.play();
        assert!(sim.progress == 0.0 && sim.playing);
    }

    #[test]
    fn preview_is_cached_until_a_command_runs() {
        let mut s = State::default();
        s.open("a.svg", MM_SVG.as_bytes());
        s.add_operation("op.cut");
        let n = s.toolpaths().map(<[_]>::len).unwrap_or_default();
        assert_eq!(n, 1);
        s.add_operation("op.fill");
        assert_eq!(s.toolpaths().map(<[_]>::len).unwrap_or_default(), 2);
    }

    #[test]
    fn a_saved_project_opens_again_as_it_was() {
        let mut a = State::default();
        a.open("a.svg", MM_SVG.as_bytes());
        a.add_operation("op.cut");
        let saved = a.run("project.export", None).unwrap_or_default();
        let mut b = State::default();
        b.open("p.lcproj", saved.as_bytes());
        assert!(!b.failed, "{}", b.status);
        assert_eq!(a.session.document, b.session.document);
    }

    #[test]
    fn imports_pile_up_in_one_unnamed_document() {
        let mut s = State::default();
        s.open("a.svg", MM_SVG.as_bytes());
        s.open("photo.pgm", b"P2 2 1 255 0 255");
        s.open("b.svg", MM_SVG.as_bytes());
        assert_eq!(s.tab_names("new"), ["new"]);
        let d = &s.session.document;
        assert_eq!((d.items.len(), d.images.len()), (2, 1));
        let sources: Vec<_> = d.items.iter().map(|i| i.source.as_str()).collect();
        assert_eq!(sources, ["a", "b"]);
        assert_eq!(d.images[0].source, "photo");
    }

    #[test]
    fn a_hidden_item_cannot_be_picked_or_selected() {
        let mut s = State::default();
        s.open("a.svg", MM_SVG.as_bytes());
        let id = s.session.document.items[0].id;
        let mid = s.session.document.items[0]
            .bounds()
            .map_or([0.0; 2], |(lo, hi)| {
                [(lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0]
            });
        s.select(id, false);
        s.set_hidden(&[id], true);
        assert!(s.selected.is_empty());
        assert_eq!(s.item_at(mid, 0.0), None);
        s.select_all();
        assert!(s.selected.is_empty());
        s.set_hidden(&[id], false);
        assert_eq!(s.item_at(mid, 0.0), Some(id));
    }

    #[test]
    fn garbage_is_reported_not_imported() {
        let mut s = State::default();
        s.open("x.bin", b"not an image");
        assert!(s.failed && !s.status.is_empty());
    }
}
