//! L2: the project document: objects and the operation list.

use geom2d::{Bitmap, Path, Point};

#[derive(Clone, Debug, PartialEq)]
pub enum OperationKind {
    Cut,
    Fill,
    Raster,
}

/// How a grayscale image becomes burn / no burn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dither {
    /// Pixels darker than the level burn.
    Threshold(u8),
    FloydSteinberg,
    /// Power follows darkness, in 16 steps.
    Grayscale,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Operation {
    pub kind: OperationKind,
    /// Laser power in percent, 0..=100.
    pub power_percent: f64,
    /// Feed rate in mm/min.
    pub feed_mm_min: f64,
    pub passes: u32,
    /// Fill only: distance between hatch lines in mm.
    pub spacing_mm: f64,
    /// Fill only: hatch angle in degrees.
    pub angle_deg: f64,
    /// Fill only: alternate the direction of every second line.
    pub bidirectional: bool,
    /// Raster only.
    pub dither: Dither,
    /// Raster only: laser-off run-up beyond each line's ends, in mm (0 = none).
    pub overscan_mm: f64,
    /// Raster only: contrast of the image before it is burnt, -100..=100 percent (0 = as is).
    pub contrast: f64,
    /// Raster only: brightness shift before burning, -100..=100 percent (0 = as is).
    pub brightness: f64,
    /// Cut and fill burn the items on this layer, unless `items` names some.
    pub layer: u32,
    /// What the user calls it ("Draw", "Fill", "Cut").
    pub name: String,
    /// The saved preset its parameters came from; empty for the tool's defaults.
    pub preset: String,
    /// The items it burns; empty means every item on `layer`.
    pub items: Vec<u32>,
    /// How its shapes are shown while programming (RGB).
    pub colour: [u8; 3],
}

/// The colours new operations take in turn: distinct, and readable on light and dark.
pub const OPERATION_COLOURS: [[u8; 3]; 8] = [
    [0xe5, 0x48, 0x4d],
    [0x00, 0x89, 0xd7],
    [0x2f, 0xb3, 0x5a],
    [0xf5, 0x9e, 0x0b],
    [0x8b, 0x5c, 0xf6],
    [0xec, 0x48, 0x99],
    [0x14, 0xb8, 0xa6],
    [0xa1, 0x62, 0x07],
];

/// `#rrggbb` (the `#` may be left out); anything else is `None`.
pub fn parse_hex_colour(text: &str) -> Option<[u8; 3]> {
    let hex = text.trim();
    let hex = hex.strip_prefix('#').unwrap_or(hex);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// The colour as `#rrggbb`.
pub fn hex_colour(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

impl Document {
    /// The colour for a new operation: the first of [`OPERATION_COLOURS`] no operation uses yet,
    /// or, when all are taken, the next in turn.
    pub fn next_operation_colour(&self) -> [u8; 3] {
        OPERATION_COLOURS
            .iter()
            .find(|c| !self.operations.iter().any(|o| o.colour == **c))
            .copied()
            .unwrap_or(OPERATION_COLOURS[self.operations.len() % OPERATION_COLOURS.len()])
    }

    /// The layer of a colour; a colour seen for the first time gets the next free layer.
    /// Past `MAX_LAYER` new colours share the last layer.
    pub fn layer_for_colour(&mut self, colour: &str) -> u32 {
        if let Some(e) = self.palette.iter().find(|e| e.colour == colour) {
            return e.layer;
        }
        let used = self
            .palette
            .iter()
            .map(|e| e.layer)
            .chain(self.items.iter().map(|i| i.layer))
            .max();
        let layer = used.map_or(0, |m| (m + 1).min(MAX_LAYER));
        self.palette.push(PaletteEntry {
            colour: colour.to_owned(),
            layer,
        });
        layer
    }

    pub fn item(&self, id: u32) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }

    pub fn item_mut(&mut self, id: u32) -> Option<&mut Item> {
        self.items.iter_mut().find(|i| i.id == id)
    }

    /// Whether an item or an image has this id.
    pub fn has(&self, id: u32) -> bool {
        self.item(id).is_some() || self.image(id).is_some()
    }

    pub fn image(&self, id: u32) -> Option<&Image> {
        self.images.iter().find(|i| i.id == id)
    }

    pub fn image_mut(&mut self, id: u32) -> Option<&mut Image> {
        self.images.iter_mut().find(|i| i.id == id)
    }

    /// An id no item or image has.
    pub fn next_id(&self) -> u32 {
        self.items
            .iter()
            .map(|i| i.id)
            .chain(self.images.iter().map(|i| i.id))
            .max()
            .map_or(1, |m| m.saturating_add(1))
    }

    /// Add geometry as a new item at the origin; returns its id.
    pub fn add_item(&mut self, name: &str, paths: Vec<Path>) -> u32 {
        let id = self.next_id();
        self.items.push(Item {
            id,
            name: name.to_owned(),
            source: String::new(),
            group: Vec::new(),
            layer: 0,
            paths,
            transform: Transform::default(),
        });
        id
    }

    /// The geometry of the items named in `ids`, as it lies on the work area, in item order.
    pub fn paths_of(&self, ids: &[u32]) -> Vec<Path> {
        self.items
            .iter()
            .filter(|i| ids.contains(&i.id))
            .flat_map(Item::world_paths)
            .collect()
    }

    /// The geometry of all items on `layer`, as it lies on the work area, in item order.
    pub fn paths_on_layer(&self, layer: u32) -> Vec<Path> {
        self.items
            .iter()
            .filter(|i| i.layer == layer)
            .flat_map(Item::world_paths)
            .collect()
    }

    /// Bounding box of all items and images.
    pub fn bounds(&self) -> Option<(Point, Point)> {
        let mut all: Vec<Path> = self.items.iter().flat_map(Item::world_paths).collect();
        all.extend(
            self.images.iter().map(|i| {
                Path::closed(i.corners().iter().map(|c| Point::new(c[0], c[1])).collect())
            }),
        );
        geom2d::bounds(&all)
    }

    /// Where the next import goes: right of everything that is there, or the origin.
    pub fn free_x(&self) -> f64 {
        self.bounds().map_or(0.0, |(_, hi)| (hi.x + 10.0).max(0.0))
    }

    /// `base` as the name of a new import: numbered when another import already has it.
    pub fn unique_source(&self, base: &str) -> String {
        let base = if base.is_empty() { "import" } else { base };
        let taken = |n: &str| {
            self.items.iter().any(|i| i.source == n) || self.images.iter().any(|i| i.source == n)
        };
        let mut name = base.to_owned();
        let mut n = 1;
        while taken(&name) {
            n += 1;
            name = format!("{base} {n}");
        }
        name
    }
}

impl Default for Operation {
    fn default() -> Self {
        Self {
            kind: OperationKind::Cut,
            power_percent: 50.0,
            feed_mm_min: 600.0,
            passes: 1,
            spacing_mm: 0.1,
            angle_deg: 0.0,
            bidirectional: true,
            dither: Dither::Threshold(128),
            overscan_mm: 0.0,
            contrast: 0.0,
            brightness: 0.0,
            layer: 0,
            name: String::new(),
            preset: String::new(),
            items: Vec::new(),
            colour: OPERATION_COLOURS[0],
        }
    }
}

/// The G-code flavour a controller understands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dialect {
    /// GRBL laser mode: `M4 S<n>`, power scaled to `s_max`.
    #[default]
    Grbl,
    /// Marlin: `M3 S<n>` / `M5`, power scaled to `s_max`.
    Marlin,
    /// Smoothieware laser module: `M3`, per-move `S0..1`.
    Smoothieware,
}

impl Dialect {
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "grbl" => Some(Self::Grbl),
            "marlin" => Some(Self::Marlin),
            "smoothieware" => Some(Self::Smoothieware),
            _ => None,
        }
    }
}

/// Where the user's 0,0 lies on the work area. Only rulers and the X/Y fields use it; G-code always
/// uses the machine frame, whose zero is the lower-left corner. From the origin, X grows into the
/// work area and so does Y (down from an upper corner, up from the lower ones and the centre).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Origin {
    #[default]
    LowerLeft,
    LowerRight,
    UpperLeft,
    UpperRight,
    Centre,
}

impl Origin {
    pub const ALL: [Self; 5] = [
        Self::LowerLeft,
        Self::LowerRight,
        Self::UpperLeft,
        Self::UpperRight,
        Self::Centre,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::LowerLeft => "lower-left",
            Self::LowerRight => "lower-right",
            Self::UpperLeft => "upper-left",
            Self::UpperRight => "upper-right",
            Self::Centre => "centre",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|o| o.name() == name)
    }

    fn right(self) -> bool {
        matches!(self, Self::LowerRight | Self::UpperRight)
    }

    fn upper(self) -> bool {
        matches!(self, Self::UpperLeft | Self::UpperRight)
    }

    /// The user's X for a machine X on a work area `w` wide.
    pub fn user_x(self, x: f64, w: f64) -> f64 {
        match self {
            Self::Centre => x - w / 2.0,
            _ if self.right() => w - x,
            _ => x,
        }
    }

    /// The machine X for a user X; the inverse of [`Origin::user_x`].
    pub fn machine_x(self, u: f64, w: f64) -> f64 {
        match self {
            Self::Centre => u + w / 2.0,
            _ if self.right() => w - u,
            _ => u,
        }
    }

    pub fn user_y(self, y: f64, h: f64) -> f64 {
        match self {
            Self::Centre => y - h / 2.0,
            _ if self.upper() => h - y,
            _ => y,
        }
    }

    pub fn machine_y(self, u: f64, h: f64) -> f64 {
        match self {
            Self::Centre => u + h / 2.0,
            _ if self.upper() => h - u,
            _ => u,
        }
    }

    /// The user position of a box given by its machine corners `lo` and `hi`: the corner nearest
    /// the origin, so that X/Y fields read as the distance from the origin.
    pub fn user_of_box(self, lo: [f64; 2], hi: [f64; 2], w: f64, h: f64) -> [f64; 2] {
        let x = if self.right() { hi[0] } else { lo[0] };
        let y = if self.upper() { hi[1] } else { lo[1] };
        [self.user_x(x, w), self.user_y(y, h)]
    }

    /// The machine lower-left corner of a box of `size` whose user position is `user`.
    pub fn box_lower_left(self, user: [f64; 2], size: [f64; 2], w: f64, h: f64) -> [f64; 2] {
        let x = self.machine_x(user[0], w);
        let y = self.machine_y(user[1], h);
        [
            if self.right() { x - size[0] } else { x },
            if self.upper() { y - size[1] } else { y },
        ]
    }
}

/// The machine's limits. The machine frame's origin is the lower-left corner of the work area.
#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    /// Where the user's 0,0 is. Programs start from it and return to it, so a job can be placed
    /// by moving the laser there and making that spot the work origin.
    pub origin: Origin,
    pub width_mm: f64,
    pub height_mm: f64,
    /// Spindle value that means 100 % power.
    pub s_max: u32,
    pub max_feed_mm_min: f64,
    pub rapid_mm_min: f64,
    pub dialect: Dialect,
    /// Leave out what the controller already knows: the repeated `G0`/`G1`, unchanged axes and feed rate.
    pub compact: bool,
}

impl Machine {
    /// The user's 0,0 in the machine frame: where the laser stands when a program starts and
    /// where it goes back to at the end.
    pub fn start(&self) -> [f64; 2] {
        [
            self.origin.machine_x(0.0, self.width_mm),
            self.origin.machine_y(0.0, self.height_mm),
        ]
    }
}

impl Default for Machine {
    fn default() -> Self {
        Self {
            origin: Origin::default(),
            width_mm: 400.0,
            height_mm: 400.0,
            s_max: 1000,
            max_feed_mm_min: 6000.0,
            rapid_mm_min: 6000.0,
            dialect: Dialect::Grbl,
            compact: false,
        }
    }
}

/// An image placed on the work area; it shares the id space of the items; `x_mm`/`y_mm` is the lower-left corner of the unrotated image and
/// the height follows from the width (square pixels). `rotation_deg` turns it counter-clockwise about
/// its centre.
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    pub id: u32,
    pub name: String,
    /// The import it came from: the root node it hangs under in the browser.
    pub source: String,
    /// Shared, so history snapshots and moves do not copy the pixels.
    pub bitmap: std::sync::Arc<Bitmap>,
    pub x_mm: f64,
    pub y_mm: f64,
    pub width_mm: f64,
    pub rotation_deg: f64,
}

impl Image {
    pub fn height_mm(&self) -> f64 {
        self.width_mm * self.bitmap.height() as f64 / self.bitmap.width().max(1) as f64
    }

    pub fn centre(&self) -> [f64; 2] {
        [
            self.x_mm + self.width_mm / 2.0,
            self.y_mm + self.height_mm() / 2.0,
        ]
    }

    pub fn set_centre(&mut self, c: [f64; 2]) {
        self.x_mm = c[0] - self.width_mm / 2.0;
        self.y_mm = c[1] - self.height_mm() / 2.0;
    }

    /// Lower left, lower right, upper right, upper left of the image as it lies on the work area.
    pub fn corners(&self) -> [[f64; 2]; 4] {
        let (c, h) = (self.centre(), self.height_mm() / 2.0);
        let w = self.width_mm / 2.0;
        let (sin, cos) = self.rotation_deg.to_radians().sin_cos();
        [(-w, -h), (w, -h), (w, h), (-w, h)]
            .map(|(x, y)| [c[0] + x * cos - y * sin, c[1] + x * sin + y * cos])
    }

    /// Bounding box on the work area: (min, max).
    pub fn bounds(&self) -> ([f64; 2], [f64; 2]) {
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for p in self.corners() {
            min = [min[0].min(p[0]), min[1].min(p[1])];
            max = [max[0].max(p[0]), max[1].max(p[1])];
        }
        (min, max)
    }

    /// Move so the bounding box starts at (`x`, `y`).
    pub fn place(&mut self, x: f64, y: f64) {
        let (lo, _) = self.bounds();
        self.x_mm += x - lo[0];
        self.y_mm += y - lo[1];
    }

    /// Set the width in mm; the centre stays. False if not a usable width.
    pub fn set_width(&mut self, width: f64) -> bool {
        if !width.is_finite() || width <= 0.0 {
            return false;
        }
        let c = self.centre();
        self.width_mm = width;
        self.set_centre(c);
        true
    }

    pub fn scale_about(&mut self, pivot: [f64; 2], factor: f64) {
        let c = self.centre();
        self.width_mm *= factor;
        self.set_centre([
            pivot[0] + (c[0] - pivot[0]) * factor,
            pivot[1] + (c[1] - pivot[1]) * factor,
        ]);
    }

    pub fn rotate_about(&mut self, pivot: [f64; 2], degrees: f64) {
        let c = self.centre();
        let (sin, cos) = degrees.to_radians().sin_cos();
        let (dx, dy) = (c[0] - pivot[0], c[1] - pivot[1]);
        self.set_centre([
            pivot[0] + dx * cos - dy * sin,
            pivot[1] + dx * sin + dy * cos,
        ]);
        self.rotation_deg += degrees;
    }
}

/// Where an item sits on the work area: its geometry is scaled, then rotated by `rotation_deg`
/// (counter-clockwise), then moved by (`x`, `y`). All in mm; a negative scale mirrors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub x: f64,
    pub y: f64,
    pub rotation_deg: f64,
    pub scale_x: f64,
    pub scale_y: f64,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            rotation_deg: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
        }
    }
}

impl Transform {
    pub fn apply(&self, p: Point) -> Point {
        let (sx, sy) = (p.x * self.scale_x, p.y * self.scale_y);
        let (sin, cos) = self.rotation_deg.to_radians().sin_cos();
        Point::new(sx * cos - sy * sin + self.x, sx * sin + sy * cos + self.y)
    }
}

/// Something imported (one SVG, or one colour of it): its geometry as imported plus a placement.
/// The geometry never changes, so scaling and rotating lose nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    pub id: u32,
    pub name: String,
    /// The import it came from: the root node it hangs under in the browser.
    pub source: String,
    /// The names of the SVG groups the item sat in, outermost first.
    pub group: Vec<String>,
    /// Operations on the same layer burn this item.
    pub layer: u32,
    pub paths: Vec<Path>,
    pub transform: Transform,
}

impl Item {
    /// The geometry as it lies on the work area.
    pub fn world_paths(&self) -> Vec<Path> {
        self.paths
            .iter()
            .map(|p| Path {
                points: p.points.iter().map(|q| self.transform.apply(*q)).collect(),
                closed: p.closed,
            })
            .collect()
    }

    /// Bounding box of the geometry on the work area.
    pub fn bounds(&self) -> Option<(Point, Point)> {
        geom2d::bounds(&self.world_paths())
    }

    /// Where the middle of the geometry is on the work area; scaling and rotating keep it there.
    pub fn center(&self) -> Option<Point> {
        let (lo, hi) = geom2d::bounds(&self.paths)?;
        Some(
            self.transform
                .apply(Point::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0)),
        )
    }

    /// The corners of the box around the geometry as it lies on the work area, turned with the
    /// item: lower left, lower right, upper right, upper left (in the item's own orientation).
    pub fn corners(&self) -> Option<[Point; 4]> {
        let (lo, hi) = geom2d::bounds(&self.paths)?;
        Some([
            self.transform.apply(Point::new(lo.x, lo.y)),
            self.transform.apply(Point::new(hi.x, lo.y)),
            self.transform.apply(Point::new(hi.x, hi.y)),
            self.transform.apply(Point::new(lo.x, hi.y)),
        ])
    }

    /// Scale everything uniformly by `factor` about the work-area point `pivot`.
    pub fn scale_about(&mut self, pivot: [f64; 2], factor: f64) {
        let t = &mut self.transform;
        t.scale_x *= factor;
        t.scale_y *= factor;
        t.x = pivot[0] + (t.x - pivot[0]) * factor;
        t.y = pivot[1] + (t.y - pivot[1]) * factor;
    }

    /// Turn counter-clockwise by `degrees` about the work-area point `pivot`.
    pub fn rotate_about(&mut self, pivot: [f64; 2], degrees: f64) {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let t = &mut self.transform;
        let (dx, dy) = (t.x - pivot[0], t.y - pivot[1]);
        t.x = pivot[0] + dx * cos - dy * sin;
        t.y = pivot[1] + dx * sin + dy * cos;
        t.rotation_deg += degrees;
    }

    /// Size before rotation, with the scale applied.
    pub fn size(&self) -> Option<(f64, f64)> {
        let (lo, hi) = geom2d::bounds(&self.paths)?;
        Some((
            (hi.x - lo.x) * self.transform.scale_x.abs(),
            (hi.y - lo.y) * self.transform.scale_y.abs(),
        ))
    }

    /// Change the transform while the centre of the geometry stays where it is.
    fn about_center(&mut self, change: impl FnOnce(&mut Transform)) {
        let Some((lo, hi)) = geom2d::bounds(&self.paths) else {
            change(&mut self.transform);
            return;
        };
        let c = Point::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
        let before = self.transform.apply(c);
        change(&mut self.transform);
        let after = self.transform.apply(c);
        self.transform.x += before.x - after.x;
        self.transform.y += before.y - after.y;
    }

    pub fn set_rotation(&mut self, degrees: f64) {
        self.about_center(|t| t.rotation_deg = degrees);
    }

    /// Scale to `width` × `height` mm before rotation. False if the geometry has no extent to scale.
    pub fn set_size(&mut self, width: f64, height: f64) -> bool {
        let Some((lo, hi)) = geom2d::bounds(&self.paths) else {
            return false;
        };
        let (w, h) = (hi.x - lo.x, hi.y - lo.y);
        if w < 1e-9 || h < 1e-9 {
            return false;
        }
        self.about_center(|t| {
            t.scale_x = width / w * if t.scale_x < 0.0 { -1.0 } else { 1.0 };
            t.scale_y = height / h * if t.scale_y < 0.0 { -1.0 } else { 1.0 };
        });
        true
    }

    /// Mirror left to right (`horizontal`) or top to bottom, around the centre.
    pub fn flip(&mut self, horizontal: bool) {
        self.about_center(|t| {
            if horizontal {
                t.scale_x = -t.scale_x;
            } else {
                t.scale_y = -t.scale_y;
            }
        });
    }

    /// Move so the lower-left corner of the bounding box is at (`x`, `y`).
    pub fn place(&mut self, x: f64, y: f64) {
        if let Some((lo, _)) = self.bounds() {
            self.transform.x += x - lo.x;
            self.transform.y += y - lo.y;
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Document {
    pub images: Vec<Image>,
    pub items: Vec<Item>,
    /// Which layer an imported colour belongs to; operations on that layer are the colour's preset.
    pub palette: Vec<PaletteEntry>,
    pub operations: Vec<Operation>,
    pub machine: Machine,
    /// Items and images switched off in the view; the job still burns them.
    pub hidden: std::collections::BTreeSet<u32>,
}

/// A colour text from an import (lower-cased, `""` for none) and the layer it maps to.
#[derive(Clone, Debug, PartialEq)]
pub struct PaletteEntry {
    pub colour: String,
    pub layer: u32,
}

/// Highest layer number.
pub const MAX_LAYER: u32 = 999;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_colours_round_trip_and_bad_text_is_refused() {
        assert_eq!(parse_hex_colour("#1F2021"), Some([0x1f, 0x20, 0x21]));
        assert_eq!(parse_hex_colour(" 0089d7 "), Some([0x00, 0x89, 0xd7]));
        for bad in ["", "#12345", "#1234567", "#12345g", "rgb(1,2,3)", "#ééé"] {
            assert_eq!(parse_hex_colour(bad), None, "{bad}");
        }
        assert_eq!(hex_colour([0x1f, 0x20, 0x21]), "#1f2021");
    }

    #[test]
    fn new_operations_take_a_colour_no_other_uses() {
        let mut d = Document::default();
        assert_eq!(d.next_operation_colour(), OPERATION_COLOURS[0]);
        d.operations.push(Operation::default());
        assert_eq!(d.next_operation_colour(), OPERATION_COLOURS[1]);
        d.operations[0].colour = OPERATION_COLOURS[1];
        assert_eq!(d.next_operation_colour(), OPERATION_COLOURS[0]);
    }

    #[test]
    fn a_box_keeps_its_place_through_every_origin() {
        let (w, h) = (300.0, 200.0);
        let (lo, hi) = ([10.0, 20.0], [40.0, 50.0]);
        for o in Origin::ALL {
            let user = o.user_of_box(lo, hi, w, h);
            assert_eq!(o.box_lower_left(user, [30.0, 30.0], w, h), lo, "{o:?}");
            assert_eq!(o.machine_x(o.user_x(12.5, w), w), 12.5);
            assert_eq!(o.machine_y(o.user_y(12.5, h), h), 12.5);
        }
        assert_eq!(Origin::UpperRight.user_of_box(lo, hi, w, h), [260.0, 150.0]);
        assert_eq!(Origin::Centre.user_x(150.0, w), 0.0);
    }

    fn square() -> Item {
        let mut d = Document::default();
        d.add_item(
            "sq",
            vec![Path::closed(vec![
                Point::new(0.0, 0.0),
                Point::new(10.0, 0.0),
                Point::new(10.0, 10.0),
                Point::new(0.0, 10.0),
            ])],
        );
        d.items.remove(0)
    }

    #[test]
    fn group_transforms_about_a_pivot_move_the_geometry_exactly() {
        let mut a = square();
        a.scale_about([0.0, 0.0], 2.0);
        let (lo, hi) = a
            .bounds()
            .unwrap_or((Point::new(9.0, 9.0), Point::new(9.0, 9.0)));
        assert!(near(lo.x, 0.0) && near(hi.x, 20.0) && near(hi.y, 20.0));
        let mut b = square();
        b.rotate_about([0.0, 0.0], 90.0);
        let (lo, hi) = b
            .bounds()
            .unwrap_or((Point::new(9.0, 9.0), Point::new(9.0, 9.0)));
        assert!(near(lo.x, -10.0) && near(hi.x, 0.0) && near(lo.y, 0.0) && near(hi.y, 10.0));
        let c = b.corners().unwrap_or([Point::new(0.0, 0.0); 4]);
        assert!(
            near(c[1].x, 0.0) && near(c[1].y, 10.0),
            "the lower right corner turned with it"
        );
    }

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn placing_moves_the_bounding_box_to_the_point() {
        let mut i = square();
        i.place(5.0, 7.0);
        let b = i.bounds();
        assert!(b.is_some_and(|(lo, hi)| near(lo.x, 5.0) && near(lo.y, 7.0) && near(hi.x, 15.0)));
    }

    #[test]
    fn rotation_and_size_keep_the_centre() {
        let mut i = square();
        i.place(10.0, 10.0);
        i.set_rotation(90.0);
        let b = i.bounds();
        assert!(b.is_some_and(|(lo, hi)| near(lo.x, 10.0) && near(hi.y, 20.0)));
        assert!(i.set_size(20.0, 10.0));
        // Before rotation 20 × 10, rotated 90° it is 10 wide and 20 high around (15, 15).
        let b = i.bounds();
        assert!(b.is_some_and(|(lo, hi)| {
            near(lo.x, 10.0) && near(hi.x, 20.0) && near(lo.y, 5.0) && near(hi.y, 25.0)
        }));
        assert_eq!(
            i.size().map(|(w, h)| (w.round(), h.round())),
            Some((20.0, 10.0))
        );
    }

    #[test]
    fn a_point_has_no_size_to_scale() {
        let mut d = Document::default();
        d.add_item("dot", vec![Path::open(vec![Point::new(1.0, 1.0)])]);
        assert!(!d.items[0].set_size(5.0, 5.0));
    }

    #[test]
    fn layers_select_items_and_ids_stay_unique() {
        let mut d = Document::default();
        let a = d.add_item(
            "a",
            vec![Path::open(vec![Point::new(0.0, 0.0), Point::new(1.0, 0.0)])],
        );
        let b = d.add_item(
            "b",
            vec![Path::open(vec![Point::new(0.0, 1.0), Point::new(1.0, 1.0)])],
        );
        assert_ne!(a, b);
        if let Some(i) = d.item_mut(b) {
            i.layer = 2;
        }
        assert_eq!(d.paths_on_layer(0).len(), 1);
        assert_eq!(d.paths_on_layer(2).len(), 1);
        d.items.retain(|i| i.id != a);
        assert_eq!(d.add_item("c", Vec::new()), b + 1);
    }
}
