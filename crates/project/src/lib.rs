//! L3: the project file. A versioned JSON document, decoupled from the in-memory types.
//! Input is hostile: sizes are bounded and every number must be finite.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use doc::{
    Dialect, Dither, Document, Image, Item, Machine, Operation, OperationKind, Origin, Transform,
};
use geom2d::{Bitmap, Path, Point};
use serde::{Deserialize, Serialize};

mod builtin;
mod profile;
pub use builtin::{builtin_machine, builtin_machine_ids, builtin_preset, builtin_preset_ids};
pub use profile::{machine_from_str, machine_to_string, preset_from_str, preset_to_string, Preset};

/// The newest format this build writes and reads.
pub const VERSION: u32 = 3;

const MAX_BYTES: usize = 200_000_000;
const MAX_POINTS: usize = 1_000_000;
const MAX_ITEMS: usize = 100_000;
const MAX_IMAGES: usize = 100;
const MAX_OPERATIONS: usize = 10_000;
const MAX_PIXELS: usize = 25_000_000;

#[derive(Debug, PartialEq)]
pub enum ProjectError {
    TooLarge,
    Malformed(String),
    /// Written by a newer version of the program.
    NewerVersion(u32),
    NotFinite,
    Io(String),
}

impl std::fmt::Display for ProjectError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge => write!(f, "the project is too large"),
            Self::Malformed(m) => write!(f, "malformed project: {m}"),
            Self::NewerVersion(v) => write!(
                f,
                "the project has format version {v}, this program reads up to {VERSION}"
            ),
            Self::NotFinite => write!(
                f,
                "the project contains a value that is not a finite number"
            ),
            Self::Io(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for ProjectError {}

fn malformed(e: impl std::fmt::Display) -> ProjectError {
    ProjectError::Malformed(e.to_string())
}

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    machine: MachineDto,
    /// Version 1 only: one unplaced list of paths. Read as a single item.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    objects: Vec<PathDto>,
    #[serde(default)]
    items: Vec<ItemDto>,
    /// Absent in files written before colour presets existed.
    #[serde(default)]
    palette: Vec<PaletteDto>,
    operations: Vec<OperationDto>,
    /// Version 2 only: the one placed image. Read as an image of its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    image: Option<ImageDto>,
    #[serde(default)]
    images: Vec<ImageDto>,
    /// Ids switched off in the view. Absent in older files.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    hidden: Vec<u32>,
}

#[derive(Serialize, Deserialize)]
struct MachineDto {
    width_mm: f64,
    height_mm: f64,
    s_max: u32,
    max_feed_mm_min: f64,
    rapid_mm_min: f64,
    dialect: String,
    /// Absent in files written before compact output existed.
    #[serde(default)]
    compact: bool,
    /// Absent in files written before the user origin existed.
    #[serde(default)]
    origin: String,
}

#[derive(Serialize, Deserialize)]
struct PaletteDto {
    colour: String,
    layer: u32,
}

#[derive(Serialize, Deserialize)]
struct ItemDto {
    id: u32,
    name: String,
    #[serde(default)]
    source: String,
    #[serde(default)]
    group: Vec<String>,
    layer: u32,
    x: f64,
    y: f64,
    rotation_deg: f64,
    scale_x: f64,
    scale_y: f64,
    paths: Vec<PathDto>,
}

#[derive(Serialize, Deserialize)]
struct PathDto {
    closed: bool,
    points: Vec<[f64; 2]>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
enum DitherDto {
    Threshold { level: u8 },
    FloydSteinberg,
    Grayscale,
}

#[derive(Serialize, Deserialize)]
struct OperationDto {
    kind: String,
    power_percent: f64,
    feed_mm_min: f64,
    passes: u32,
    spacing_mm: f64,
    angle_deg: f64,
    bidirectional: bool,
    dither: DitherDto,
    /// Absent in files written before overscan existed.
    #[serde(default)]
    overscan_mm: f64,
    /// Absent in files written before contrast existed.
    #[serde(default)]
    contrast: f64,
    /// Absent in files written before brightness existed.
    #[serde(default)]
    brightness: f64,
    /// Absent in files written before layers existed.
    #[serde(default)]
    layer: u32,
    /// Absent in files written before operations named their shapes.
    #[serde(default)]
    name: String,
    /// Absent in files written before presets were named.
    #[serde(default)]
    preset: String,
    #[serde(default)]
    items: Vec<u32>,
    /// `#rrggbb`; absent in files written before operations had colours, which then get one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    colour: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct ImageDto {
    #[serde(default)]
    id: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    source: String,
    x_mm: f64,
    y_mm: f64,
    width_mm: f64,
    /// Absent in files written before images could turn.
    #[serde(default)]
    rotation_deg: f64,
    pixel_width: usize,
    pixel_height: usize,
    /// Grayscale bytes, row by row from the top, base64.
    pixels: String,
}

fn kind_name(k: &OperationKind) -> &'static str {
    match k {
        OperationKind::Cut => "cut",
        OperationKind::Fill => "fill",
        OperationKind::Raster => "raster",
    }
}

fn dialect_name(d: Dialect) -> &'static str {
    match d {
        Dialect::Grbl => "grbl",
        Dialect::Marlin => "marlin",
        Dialect::Smoothieware => "smoothieware",
    }
}

fn machine_dto(m: &Machine) -> MachineDto {
    MachineDto {
        width_mm: m.width_mm,
        height_mm: m.height_mm,
        s_max: m.s_max,
        max_feed_mm_min: m.max_feed_mm_min,
        rapid_mm_min: m.rapid_mm_min,
        dialect: dialect_name(m.dialect).to_string(),
        compact: m.compact,
        origin: m.origin.name().to_string(),
    }
}

fn machine_from(m: MachineDto) -> Result<Machine, ProjectError> {
    finite(&[m.width_mm, m.height_mm, m.max_feed_mm_min, m.rapid_mm_min])?;
    if m.width_mm <= 0.0 || m.height_mm <= 0.0 {
        return Err(malformed("the work area must have a positive size"));
    }
    let origin = if m.origin.is_empty() {
        Origin::default()
    } else {
        Origin::from_name(&m.origin)
            .ok_or_else(|| malformed(format!("unknown origin '{}'", m.origin)))?
    };
    Ok(Machine {
        origin,
        width_mm: m.width_mm,
        height_mm: m.height_mm,
        s_max: m.s_max,
        max_feed_mm_min: m.max_feed_mm_min,
        rapid_mm_min: m.rapid_mm_min,
        dialect: Dialect::from_name(&m.dialect)
            .ok_or_else(|| malformed(format!("unknown dialect '{}'", m.dialect)))?,
        compact: m.compact,
    })
}

fn operation_dto(o: &Operation) -> OperationDto {
    OperationDto {
        kind: kind_name(&o.kind).to_string(),
        power_percent: o.power_percent,
        feed_mm_min: o.feed_mm_min,
        passes: o.passes,
        spacing_mm: o.spacing_mm,
        angle_deg: o.angle_deg,
        bidirectional: o.bidirectional,
        dither: match o.dither {
            Dither::Threshold(level) => DitherDto::Threshold { level },
            Dither::FloydSteinberg => DitherDto::FloydSteinberg,
            Dither::Grayscale => DitherDto::Grayscale,
        },
        overscan_mm: o.overscan_mm,
        contrast: o.contrast,
        brightness: o.brightness,
        layer: o.layer,
        name: o.name.clone(),
        preset: o.preset.clone(),
        items: o.items.clone(),
        colour: Some(doc::hex_colour(o.colour)),
    }
}

fn operation_from(o: OperationDto) -> Result<Operation, ProjectError> {
    finite(&[
        o.power_percent,
        o.feed_mm_min,
        o.spacing_mm,
        o.angle_deg,
        o.overscan_mm,
        o.contrast,
        o.brightness,
    ])?;
    Ok(Operation {
        kind: match o.kind.as_str() {
            "cut" => OperationKind::Cut,
            "fill" => OperationKind::Fill,
            "raster" => OperationKind::Raster,
            other => return Err(malformed(format!("unknown operation '{other}'"))),
        },
        power_percent: o.power_percent,
        feed_mm_min: o.feed_mm_min,
        passes: o.passes,
        spacing_mm: o.spacing_mm,
        angle_deg: o.angle_deg,
        bidirectional: o.bidirectional,
        dither: match o.dither {
            DitherDto::Threshold { level } => Dither::Threshold(level),
            DitherDto::FloydSteinberg => Dither::FloydSteinberg,
            DitherDto::Grayscale => Dither::Grayscale,
        },
        overscan_mm: o.overscan_mm,
        contrast: o.contrast,
        brightness: o.brightness,
        layer: o.layer,
        name: o.name,
        preset: o.preset,
        items: o.items,
        colour: match o.colour {
            None => doc::OPERATION_COLOURS[0],
            Some(text) => doc::parse_hex_colour(&text)
                .ok_or_else(|| malformed(format!("'{text}' is not a #rrggbb colour")))?,
        },
    })
}

pub fn to_string(document: &Document) -> Result<String, ProjectError> {
    let m = &document.machine;
    // serde_json would write NaN and infinity as null, which could not be read back.
    finite(&[m.width_mm, m.height_mm, m.max_feed_mm_min, m.rapid_mm_min])?;
    for o in &document.operations {
        finite(&[
            o.power_percent,
            o.feed_mm_min,
            o.spacing_mm,
            o.angle_deg,
            o.contrast,
            o.brightness,
        ])?;
    }
    for i in &document.images {
        finite(&[i.x_mm, i.y_mm, i.width_mm, i.rotation_deg])?;
    }
    for item in &document.items {
        let t = &item.transform;
        finite(&[t.x, t.y, t.rotation_deg, t.scale_x, t.scale_y])?;
        for q in item.paths.iter().flat_map(|p| &p.points) {
            finite(&[q.x, q.y])?;
        }
    }
    let file = File {
        version: VERSION,
        machine: machine_dto(m),
        objects: Vec::new(),
        items: document
            .items
            .iter()
            .map(|i| ItemDto {
                id: i.id,
                name: i.name.clone(),
                source: i.source.clone(),
                group: i.group.clone(),
                layer: i.layer,
                x: i.transform.x,
                y: i.transform.y,
                rotation_deg: i.transform.rotation_deg,
                scale_x: i.transform.scale_x,
                scale_y: i.transform.scale_y,
                paths: i.paths.iter().map(path_dto).collect(),
            })
            .collect(),
        palette: document
            .palette
            .iter()
            .map(|e| PaletteDto {
                colour: e.colour.clone(),
                layer: e.layer,
            })
            .collect(),
        operations: document.operations.iter().map(operation_dto).collect(),
        image: None,
        images: document
            .images
            .iter()
            .map(|i| ImageDto {
                id: i.id,
                name: i.name.clone(),
                source: i.source.clone(),
                x_mm: i.x_mm,
                y_mm: i.y_mm,
                width_mm: i.width_mm,
                rotation_deg: i.rotation_deg,
                pixel_width: i.bitmap.width(),
                pixel_height: i.bitmap.height(),
                pixels: STANDARD.encode(i.bitmap.pixels()),
            })
            .collect(),
        hidden: document.hidden.iter().copied().collect(),
    };
    serde_json::to_string_pretty(&file).map_err(malformed)
}

fn path_dto(p: &Path) -> PathDto {
    PathDto {
        closed: p.closed,
        points: p.points.iter().map(|q| [q.x, q.y]).collect(),
    }
}

/// Counts points against the file-wide limit while converting.
fn path_from(p: PathDto, points: &mut usize) -> Result<Path, ProjectError> {
    *points = points.saturating_add(p.points.len());
    if *points > MAX_POINTS {
        return Err(ProjectError::TooLarge);
    }
    let mut pts = Vec::with_capacity(p.points.len());
    for [x, y] in p.points {
        finite(&[x, y])?;
        pts.push(Point::new(x, y));
    }
    Ok(Path {
        points: pts,
        closed: p.closed,
    })
}

fn finite(values: &[f64]) -> Result<(), ProjectError> {
    if values.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(ProjectError::NotFinite)
    }
}

pub fn from_str(text: &str) -> Result<Document, ProjectError> {
    if text.len() > MAX_BYTES {
        return Err(ProjectError::TooLarge);
    }
    let file: File = serde_json::from_str(text).map_err(malformed)?;
    if file.version == 0 || file.version > VERSION {
        return Err(ProjectError::NewerVersion(file.version));
    }
    if file.objects.len() > MAX_ITEMS
        || file.items.len() > MAX_ITEMS
        || file.operations.len() > MAX_OPERATIONS
    {
        return Err(ProjectError::TooLarge);
    }
    let machine = machine_from(file.machine)?;

    let mut points = 0usize;
    let mut items = Vec::with_capacity(file.items.len() + 1);
    if !file.objects.is_empty() {
        let paths = file
            .objects
            .into_iter()
            .map(|p| path_from(p, &mut points))
            .collect::<Result<Vec<_>, _>>()?;
        items.push(Item {
            id: 1,
            name: "Imported".to_owned(),
            source: String::new(),
            group: Vec::new(),
            layer: 0,
            paths,
            transform: Transform::default(),
        });
    }
    for i in file.items {
        finite(&[i.x, i.y, i.rotation_deg, i.scale_x, i.scale_y])?;
        if i.scale_x == 0.0 || i.scale_y == 0.0 {
            return Err(malformed("an item cannot have a scale of zero"));
        }
        if items.iter().any(|o| o.id == i.id) {
            return Err(malformed(format!("item id {} is used twice", i.id)));
        }
        let paths = i
            .paths
            .into_iter()
            .map(|p| path_from(p, &mut points))
            .collect::<Result<Vec<_>, _>>()?;
        items.push(Item {
            id: i.id,
            name: i.name,
            source: i.source,
            group: i.group,
            layer: i.layer,
            paths,
            transform: Transform {
                x: i.x,
                y: i.y,
                rotation_deg: i.rotation_deg,
                scale_x: i.scale_x,
                scale_y: i.scale_y,
            },
        });
    }

    let uncoloured: Vec<bool> = file.operations.iter().map(|o| o.colour.is_none()).collect();
    let mut operations = file
        .operations
        .into_iter()
        .map(operation_from)
        .collect::<Result<Vec<_>, _>>()?;
    // Files from before operations had colours: each gets its own, as if added one by one.
    for (n, none) in uncoloured.into_iter().enumerate() {
        if none {
            let earlier = Document {
                operations: operations.get(..n).unwrap_or_default().to_vec(),
                ..Document::default()
            };
            if let Some(op) = operations.get_mut(n) {
                op.colour = earlier.next_operation_colour();
            }
        }
    }

    let mut images: Vec<Image> = Vec::with_capacity(file.images.len() + 1);
    let mut pixels_total = 0usize;
    let legacy = file.image.into_iter().map(|mut i| {
        i.id = 0;
        i
    });
    for i in file.images.into_iter().chain(legacy) {
        finite(&[i.x_mm, i.y_mm, i.width_mm, i.rotation_deg])?;
        if i.width_mm <= 0.0 {
            return Err(malformed("the image width must be positive"));
        }
        let count = i
            .pixel_width
            .checked_mul(i.pixel_height)
            .filter(|n| *n <= MAX_PIXELS)
            .ok_or(ProjectError::TooLarge)?;
        pixels_total = pixels_total.saturating_add(count);
        if pixels_total > MAX_PIXELS || images.len() >= MAX_IMAGES {
            return Err(ProjectError::TooLarge);
        }
        let pixels = STANDARD.decode(&i.pixels).map_err(malformed)?;
        let bitmap = Bitmap::new(i.pixel_width, i.pixel_height, pixels)
            .ok_or_else(|| malformed("the image data does not match its size"))?;
        // An image of an older file has no id yet: it takes the next free one.
        let id = if i.id == 0 {
            items
                .iter()
                .map(|o| o.id)
                .chain(images.iter().map(|o| o.id))
                .max()
                .map_or(1, |m| m.saturating_add(1))
        } else {
            i.id
        };
        if items.iter().any(|o| o.id == id) || images.iter().any(|o| o.id == id) {
            return Err(malformed(format!("id {id} is used twice")));
        }
        images.push(Image {
            id,
            name: if i.name.is_empty() {
                "image".to_owned()
            } else {
                i.name
            },
            source: i.source,
            bitmap: std::sync::Arc::new(bitmap),
            x_mm: i.x_mm,
            y_mm: i.y_mm,
            width_mm: i.width_mm,
            rotation_deg: i.rotation_deg,
        });
    }
    if file.palette.len() > 1000
        || file
            .palette
            .iter()
            .any(|e| e.layer > doc::MAX_LAYER || e.colour.len() > 64)
    {
        return Err(malformed("the colour table is invalid"));
    }
    let palette = file
        .palette
        .into_iter()
        .map(|e| doc::PaletteEntry {
            colour: e.colour,
            layer: e.layer,
        })
        .collect();
    let hidden = file
        .hidden
        .into_iter()
        .filter(|id| items.iter().any(|i| i.id == *id) || images.iter().any(|i| i.id == *id))
        .collect();
    Ok(Document {
        images,
        items,
        palette,
        operations,
        machine,
        hidden,
    })
}

/// Write through a temporary file and rename, so a crash never leaves half a project.
pub fn save(path: &std::path::Path, document: &Document) -> Result<(), ProjectError> {
    let text = to_string(document)?;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = std::path::PathBuf::from(tmp);
    std::fs::write(&tmp, text)
        .and_then(|()| std::fs::rename(&tmp, path))
        .map_err(|e| ProjectError::Io(format!("{}: {e}", path.display())))
}

pub fn load(path: &std::path::Path) -> Result<Document, ProjectError> {
    let meta = std::fs::metadata(path)
        .map_err(|e| ProjectError::Io(format!("{}: {e}", path.display())))?;
    if meta.len() > MAX_BYTES as u64 {
        return Err(ProjectError::TooLarge);
    }
    let text = std::fs::read_to_string(path)
        .map_err(|e| ProjectError::Io(format!("{}: {e}", path.display())))?;
    from_str(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full_document() -> Document {
        Document {
            images: Bitmap::new(2, 2, vec![0, 64, 128, 255])
                .map(|bitmap| Image {
                    id: 9,
                    name: "image".to_owned(),
                    source: "photo".to_owned(),
                    bitmap: std::sync::Arc::new(bitmap),
                    x_mm: 1.5,
                    y_mm: 2.25,
                    width_mm: 10.0,
                    rotation_deg: 33.0,
                })
                .into_iter()
                .collect(),
            items: vec![
                Item {
                    id: 3,
                    name: "triangle".to_owned(),
                    source: "drawing".to_owned(),
                    group: vec!["outer".to_owned(), "inner".to_owned()],
                    layer: 2,
                    paths: vec![
                        Path::closed(vec![
                            Point::new(0.1, 0.2),
                            Point::new(10.0 / 3.0, 0.0),
                            Point::new(5.0, 5.0),
                        ]),
                        Path::open(vec![Point::new(1.0, 1.0), Point::new(2.0, 2.0)]),
                    ],
                    transform: Transform {
                        x: 12.5,
                        y: -3.25,
                        rotation_deg: 33.0,
                        scale_x: 1.5,
                        scale_y: -0.5,
                    },
                },
                Item {
                    id: 7,
                    ..Item::default()
                },
            ],
            palette: vec![doc::PaletteEntry {
                colour: "#f00".to_owned(),
                layer: 2,
            }],
            operations: vec![
                Operation::default(),
                Operation {
                    kind: OperationKind::Raster,
                    dither: Dither::Threshold(99),
                    ..Operation::default()
                },
                Operation {
                    kind: OperationKind::Raster,
                    dither: Dither::Grayscale,
                    ..Operation::default()
                },
            ],
            machine: Machine {
                origin: Origin::UpperRight,
                dialect: Dialect::Smoothieware,
                ..Machine::default()
            },
            hidden: [3, 9].into_iter().collect(),
        }
    }

    #[test]
    fn round_trip_is_exact() {
        let d = full_document();
        let text = to_string(&d).unwrap_or_default();
        assert_eq!(from_str(&text), Ok(d));
    }

    #[test]
    fn operations_from_before_colours_each_get_their_own() {
        let text = to_string(&full_document()).unwrap_or_default();
        let mut v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        if let Some(ops) = v["operations"].as_array_mut() {
            for op in ops {
                op.as_object_mut().map(|o| o.remove("colour"));
            }
        }
        let loaded = from_str(&v.to_string()).unwrap_or_default();
        let colours: Vec<_> = loaded.operations.iter().map(|o| o.colour).collect();
        assert_eq!(colours, doc::OPERATION_COLOURS[..3].to_vec());
        v["operations"][0]["colour"] = "#nope".into();
        assert!(from_str(&v.to_string()).is_err());
    }

    #[test]
    fn version_1_files_load_their_objects_as_one_item() {
        let mut d = full_document();
        d.items.clear();
        let text = to_string(&d).unwrap_or_default();
        let mut v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        v["version"] = 1.into();
        v["objects"] = serde_json::json!([{"closed": false, "points": [[1.0, 2.0], [3.0, 4.0]]}]);
        v.as_object_mut().map(|o| o.remove("items"));
        let loaded = from_str(&v.to_string()).unwrap_or_default();
        assert_eq!(loaded.items.len(), 1);
        assert_eq!(loaded.items[0].paths[0].points.len(), 2);
        assert_eq!(loaded.items[0].transform, doc::Transform::default());
    }

    #[test]
    fn output_is_deterministic() {
        let d = full_document();
        assert_eq!(to_string(&d), to_string(&d));
    }

    #[test]
    fn newer_versions_are_refused() {
        let text = to_string(&Document::default()).unwrap_or_default();
        let newer = text.replacen("\"version\": 3", "\"version\": 4", 1);
        assert_eq!(from_str(&newer), Err(ProjectError::NewerVersion(4)));
    }

    #[test]
    fn non_finite_values_are_never_written() {
        let mut d = full_document();
        d.machine.width_mm = f64::NAN;
        assert_eq!(to_string(&d), Err(ProjectError::NotFinite));
    }

    #[test]
    fn hostile_files_are_errors() {
        let good = to_string(&full_document()).unwrap_or_default();
        for bad in [
            String::new(),
            "null".into(),
            "{}".into(),
            good.replace("\"smoothieware\"", "\"nope\""),
            good.replace("\"cut\"", "\"burn\""),
            good.replace("\"width_mm\": 400.0", "\"width_mm\": -1.0"),
            good.replace("\"width_mm\": 400.0", "\"width_mm\": 1e999"),
            good.replace("\"pixel_width\": 2", "\"pixel_width\": 3"),
            good.replace(
                "\"pixel_width\": 2",
                "\"pixel_width\": 18446744073709551615",
            ),
            good.replace("\"pixels\": \"", "\"pixels\": \"!!"),
            good[..good.len() / 2].to_string(),
        ] {
            assert!(from_str(&bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn save_and_load_use_a_file() {
        let dir = std::env::temp_dir().join(format!("lasercraft-project-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("a.lcproj");
        let d = full_document();
        assert_eq!(save(&path, &d), Ok(()));
        assert_eq!(load(&path), Ok(d));
        assert!(!dir.join("a.lcproj.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
        assert!(load(&path).is_err());
    }
}
