//! L3: G-code output. Validates everything against the machine before writing a byte.

use doc::{Dialect, Dither, Document, Machine, Operation, OperationKind};
use std::fmt::Write;
use toolpath::Move;

#[derive(Debug, PartialEq)]
pub enum GcodeError {
    /// No operation to run.
    NothingToDo,
    OutsideWorkArea {
        x: f64,
        y: f64,
    },
    PowerOutOfRange(f64),
    FeedOutOfRange(f64),
    BadPasses(u32),
    NotFinite,
    NoImage,
    Unsupported(&'static str),
    Fill(toolpath::FillError),
}

impl std::fmt::Display for GcodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NothingToDo => write!(f, "there is no operation to export"),
            Self::OutsideWorkArea { x, y } => {
                write!(f, "point ({x:.3}, {y:.3}) is outside the machine work area")
            }
            Self::PowerOutOfRange(p) => write!(f, "power {p} % is outside 0..=100"),
            Self::FeedOutOfRange(v) => write!(f, "feed {v} mm/min is outside the machine's range"),
            Self::BadPasses(n) => write!(f, "passes {n} is outside 1..=1000"),
            Self::NotFinite => write!(f, "a value is not a finite number"),
            Self::NoImage => write!(f, "a raster operation needs an image"),
            Self::Unsupported(what) => write!(f, "not supported yet: {what}"),
            Self::Fill(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for GcodeError {}

pub fn validate_operation(op: &Operation, machine: &Machine) -> Result<(), GcodeError> {
    if !op.power_percent.is_finite() || !op.feed_mm_min.is_finite() {
        return Err(GcodeError::NotFinite);
    }
    if !(0.0..=100.0).contains(&op.power_percent) {
        return Err(GcodeError::PowerOutOfRange(op.power_percent));
    }
    if op.feed_mm_min <= 0.0 || op.feed_mm_min > machine.max_feed_mm_min {
        return Err(GcodeError::FeedOutOfRange(op.feed_mm_min));
    }
    if !(1..=1000).contains(&op.passes) {
        return Err(GcodeError::BadPasses(op.passes));
    }
    if op.kind != OperationKind::Cut {
        if !op.spacing_mm.is_finite() || op.spacing_mm <= 0.0 {
            return Err(GcodeError::Fill(toolpath::FillError::BadSpacing));
        }
        if !op.angle_deg.is_finite() {
            return Err(GcodeError::Fill(toolpath::FillError::BadAngle));
        }
        if !op.contrast.is_finite()
            || op.contrast.abs() > 100.0
            || !op.brightness.is_finite()
            || op.brightness.abs() > 100.0
        {
            return Err(GcodeError::Fill(toolpath::FillError::BadSize));
        }
        if !op.overscan_mm.is_finite() || op.overscan_mm < 0.0 {
            return Err(GcodeError::Fill(toolpath::FillError::BadSize));
        }
    }
    Ok(())
}

/// The most pixels a turned image may have.
const MAX_TURNED_PIXELS: usize = 40_000_000;

fn moves_for(op: &Operation, document: &Document) -> Result<Vec<Move>, GcodeError> {
    let objects = if op.items.is_empty() {
        document.paths_on_layer(op.layer)
    } else {
        document.paths_of(&op.items)
    };
    match op.kind {
        OperationKind::Cut => {
            let [x, y] = document.machine.start();
            Ok(toolpath::cut(&objects, op.passes, geom2d::Point::new(x, y)))
        }
        OperationKind::Fill => {
            let once = toolpath::fill(&objects, op.spacing_mm, op.angle_deg, op.bidirectional)
                .map_err(GcodeError::Fill)?;
            let mut all = Vec::with_capacity(once.len().saturating_mul(op.passes as usize));
            for _ in 0..op.passes {
                all.extend_from_slice(&once);
            }
            Ok(all)
        }
        OperationKind::Raster => {
            let images: Vec<_> = document
                .images
                .iter()
                .filter(|i| op.items.is_empty() || op.items.contains(&i.id))
                .collect();
            if images.is_empty() {
                return Err(GcodeError::NoImage);
            }
            let mut all = Vec::new();
            for image in images {
                let once = raster_once(op, image, document)?;
                for _ in 0..op.passes {
                    all.extend_from_slice(&once);
                }
            }
            Ok(all)
        }
    }
}

/// One pass over one image.
fn raster_once(
    op: &Operation,
    image: &doc::Image,
    document: &Document,
) -> Result<Vec<Move>, GcodeError> {
    // A turned image is resampled onto an upright canvas first; the lines stay horizontal.
    let (source, origin, width) = if image.rotation_deg.rem_euclid(360.0) < 1e-9 {
        (
            image.bitmap.as_ref().clone(),
            geom2d::Point::new(image.x_mm, image.y_mm),
            image.width_mm,
        )
    } else {
        let turned = toolpath::rotate_bitmap(&image.bitmap, image.rotation_deg, MAX_TURNED_PIXELS)
            .ok_or(GcodeError::Fill(toolpath::FillError::TooManyLines))?;
        let pitch = image.width_mm / image.bitmap.width().max(1) as f64;
        let (w, h) = (
            turned.width() as f64 * pitch,
            turned.height() as f64 * pitch,
        );
        let c = image.centre();
        (
            turned,
            geom2d::Point::new(c[0] - w / 2.0, c[1] - h / 2.0),
            w,
        )
    };
    let source = if op.contrast == 0.0 && op.brightness == 0.0 {
        source
    } else {
        toolpath::contrast(&source, op.contrast, op.brightness)
    };
    let (bits, levels) = match op.dither {
        Dither::Threshold(level) => (toolpath::threshold(&source, level), 1),
        Dither::FloydSteinberg => (toolpath::floyd_steinberg(&source), 1),
        Dither::Grayscale => (source, 16),
    };
    toolpath::raster(
        &bits,
        origin,
        width,
        op.spacing_mm,
        op.bidirectional,
        levels,
        Some(toolpath::Overscan {
            mm: op.overscan_mm,
            min_x: 0.0,
            max_x: document.machine.width_mm,
        }),
    )
    .map_err(GcodeError::Fill)
}

/// The moves of one operation, as the G-code would run them; the live preview draws these.
pub fn operation_toolpath(op: &Operation, document: &Document) -> Result<Vec<Move>, GcodeError> {
    validate_operation(op, &document.machine)?;
    moves_for(op, document)
}

/// The moves of every operation, in order, together with the operation's feed rate; the preview draws these.
pub fn toolpaths(document: &Document) -> Result<Vec<Vec<Move>>, GcodeError> {
    document
        .operations
        .iter()
        .map(|op| {
            validate_operation(op, &document.machine)?;
            moves_for(op, document)
        })
        .collect()
}

/// Estimated run time in seconds for all operations, from the same moves the G-code uses.
pub fn estimate_seconds(document: &Document) -> Result<f64, GcodeError> {
    let mut total = 0.0;
    for op in &document.operations {
        validate_operation(op, &document.machine)?;
        let moves = moves_for(op, document)?;
        let [x, y] = document.machine.start();
        let start = geom2d::Point::new(x, y);
        total += toolpath::estimate_seconds(
            &moves,
            op.feed_mm_min,
            document.machine.rapid_mm_min,
            start,
        );
    }
    Ok(total)
}

/// The controller's modal state while writing: motion mode, position and feed rate.
#[derive(Default)]
struct Modal {
    code: Option<&'static str>,
    x: Option<String>,
    y: Option<String>,
    feed: Option<String>,
}

impl Modal {
    /// One move. Compact output keeps only what changed; a move that changes nothing is dropped.
    fn motion(
        &mut self,
        out: &mut String,
        compact: bool,
        code: &'static str,
        p: geom2d::Point,
        feed: Option<(f64, &str)>,
    ) {
        let (x, y) = (n(p.x.max(0.0)), n(p.y.max(0.0)));
        let feed_text = feed.map(|(f, _)| n(f));
        let suffix = feed.map_or("", |(_, s)| s);
        if !compact {
            let _ = write!(out, "{code} X{x} Y{y}");
            if let Some(f) = &feed_text {
                let _ = write!(out, " F{f}");
            }
            out.push_str(suffix);
            out.push('\n');
        } else {
            let (dx, dy) = (self.x.as_ref() != Some(&x), self.y.as_ref() != Some(&y));
            let df = feed_text.is_some() && self.feed != feed_text;
            if !(dx || dy || df) {
                return;
            }
            let mut line = String::new();
            if self.code != Some(code) {
                line.push_str(code);
            }
            for (flag, axis, v) in [(dx, 'X', &x), (dy, 'Y', &y)] {
                if flag {
                    if !line.is_empty() {
                        line.push(' ');
                    }
                    let _ = write!(line, "{axis}{v}");
                }
            }
            if df {
                if let Some(f) = &feed_text {
                    if !line.is_empty() {
                        line.push(' ');
                    }
                    let _ = write!(line, "F{f}");
                }
            }
            line.push_str(suffix);
            let _ = writeln!(out, "{line}");
        }
        self.code = Some(code);
        self.x = Some(x);
        self.y = Some(y);
        if feed_text.is_some() {
            self.feed = feed_text;
        }
    }
}

fn n(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" || s.is_empty() {
        "0".to_string()
    } else {
        s.to_string()
    }
}

/// G-code in the machine's dialect for every operation of the document.
pub fn gcode(document: &Document) -> Result<String, GcodeError> {
    gcode_with_starts(document).map(|(code, _)| code)
}

/// G-code for a file run without LaserCraft (SD card, controller app): wherever the laser head
/// stands when the job starts becomes the user origin (`G92`), independent of homing or a stored
/// work offset. GRBL clears the temporary offset again at the end (`G92.1`).
pub fn gcode_from_here(document: &Document) -> Result<String, GcodeError> {
    program(document, true).map(|(code, _)| code)
}

/// The G-code, and for every operation the line index (from 0) where its lines begin.
pub fn gcode_with_starts(document: &Document) -> Result<(String, Vec<usize>), GcodeError> {
    program(document, false)
}

fn program(document: &Document, here: bool) -> Result<(String, Vec<usize>), GcodeError> {
    let m = &document.machine;
    if !m.width_mm.is_finite()
        || !m.height_mm.is_finite()
        || m.width_mm <= 0.0
        || m.height_mm <= 0.0
    {
        return Err(GcodeError::NotFinite);
    }
    if document.operations.is_empty() {
        return Err(GcodeError::NothingToDo);
    }
    let mut out = String::from("G21\nG90\nM5\n");
    let [sx, sy] = m.start();
    if here {
        let _ = writeln!(out, "G92 X{} Y{}", n(sx), n(sy));
    }
    let mut starts = Vec::with_capacity(document.operations.len());
    for op in &document.operations {
        starts.push(out.matches('\n').count());
        validate_operation(op, m)?;
        let s = (op.power_percent / 100.0 * f64::from(m.s_max)).round() as u32;
        let full = op.power_percent / 100.0;
        let moves = moves_for(op, document)?;
        let mut burning = false;
        let mut current_s = s;
        // What the controller already holds, for compact output.
        let mut last = Modal::default();
        for mv in &moves {
            let (Move::Rapid(p) | Move::Burn(p) | Move::Shade(p, _)) = mv;
            if let Move::Shade(_, f) = mv {
                if !f.is_finite() || !(0.0..=1.0).contains(f) {
                    return Err(GcodeError::NotFinite);
                }
            }
            if !p.x.is_finite() || !p.y.is_finite() {
                return Err(GcodeError::NotFinite);
            }
            // Tolerate float noise at the border, never more.
            let eps = 1e-6;
            if p.x < -eps || p.y < -eps || p.x > m.width_mm + eps || p.y > m.height_mm + eps {
                return Err(GcodeError::OutsideWorkArea { x: p.x, y: p.y });
            }
        }
        for mv in &moves {
            match mv {
                Move::Rapid(p) => {
                    if burning {
                        out.push_str("M5\n");
                        burning = false;
                    }
                    last.motion(&mut out, m.compact, "G0", *p, None);
                }
                Move::Burn(p) | Move::Shade(p, _) => {
                    let factor = if let Move::Shade(_, f) = mv { *f } else { 1.0 };
                    let s_now = (factor * f64::from(s)).round() as u32;
                    let suffix = match m.dialect {
                        Dialect::Smoothieware => format!(" S{}", n(full * factor)),
                        _ => String::new(),
                    };
                    if !burning || (s_now != current_s && m.dialect != Dialect::Smoothieware) {
                        let _ = match m.dialect {
                            Dialect::Grbl => writeln!(out, "M4 S{s_now}"),
                            Dialect::Marlin => writeln!(out, "M3 S{s_now}"),
                            Dialect::Smoothieware => writeln!(out, "M3"),
                        };
                        burning = true;
                        current_s = s_now;
                    }
                    last.motion(
                        &mut out,
                        m.compact,
                        "G1",
                        *p,
                        Some((op.feed_mm_min, &suffix)),
                    );
                }
            }
        }
        if burning {
            out.push_str("M5\n");
        }
    }
    // Back to the user origin, where the job started.
    let back = format!("G0 X{} Y{}", n(sx), n(sy));
    let reset = if here { "G92.1\n" } else { "" };
    let _ = match m.dialect {
        Dialect::Grbl => writeln!(out, "M5\nS0\n{back}\n{reset}M2"),
        // These firmwares have no reliable program-end code; laser off and back at the origin is the end.
        Dialect::Marlin | Dialect::Smoothieware => writeln!(out, "M5\n{back}"),
    };
    Ok((out, starts))
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom2d::{Path, Point};

    fn grbl(d: &Document) -> Result<String, GcodeError> {
        gcode(d)
    }

    fn with_dialect(dialect: Dialect) -> Document {
        let mut d = square_doc();
        d.machine.dialect = dialect;
        d
    }

    #[test]
    fn a_file_from_here_makes_the_head_position_the_origin() {
        let mut d = square_doc();
        d.machine.origin = doc::Origin::Centre;
        let [x, y] = d.machine.start();
        let plain = gcode(&d).unwrap_or_default();
        let here = gcode_from_here(&d).unwrap_or_default();
        let set = format!("G92 X{} Y{}", n(x), n(y));
        let lines: Vec<&str> = here.lines().collect();
        assert_eq!(lines.get(3), Some(&set.as_str()));
        assert!(here.ends_with(&format!("G0 X{} Y{}\nG92.1\nM2\n", n(x), n(y))));
        // Apart from those two lines, the same program.
        let rest: Vec<&str> = lines
            .iter()
            .copied()
            .filter(|l| *l != set && *l != "G92.1")
            .collect();
        assert_eq!(rest, plain.lines().collect::<Vec<_>>());
    }

    #[test]
    fn marlin_matches_golden_file() {
        let got = gcode(&with_dialect(Dialect::Marlin)).unwrap_or_default();
        assert_eq!(got, include_str!("../tests/golden/square_cut_marlin.gcode"));
    }

    #[test]
    fn smoothieware_matches_golden_file() {
        let got = gcode(&with_dialect(Dialect::Smoothieware)).unwrap_or_default();
        assert_eq!(
            got,
            include_str!("../tests/golden/square_cut_smoothieware.gcode")
        );
    }

    #[test]
    fn every_dialect_ends_with_laser_off() {
        for d in [Dialect::Grbl, Dialect::Marlin, Dialect::Smoothieware] {
            let g = gcode(&with_dialect(d)).unwrap_or_default();
            assert!(g.contains("M5\n"), "{d:?}");
            let lines: Vec<&str> = g.lines().collect();
            let last_on = lines
                .iter()
                .rposition(|l| l.starts_with("M3") || l.starts_with("M4"));
            let last_off = lines.iter().rposition(|l| *l == "M5");
            assert!(last_off > last_on, "{d:?}");
        }
    }

    fn item(paths: Vec<Path>) -> doc::Item {
        doc::Item {
            id: 1,
            paths,
            ..doc::Item::default()
        }
    }

    fn square_doc() -> Document {
        Document {
            images: Vec::new(),
            items: vec![item(vec![Path::closed(vec![
                Point::new(10.0, 10.0),
                Point::new(20.0, 10.0),
                Point::new(20.0, 20.0),
                Point::new(10.0, 20.0),
            ])])],
            palette: Vec::new(),
            operations: vec![Operation::default()],
            machine: Machine::default(),
            hidden: Default::default(),
        }
    }

    #[test]
    fn an_operation_burns_its_layer_where_the_item_is_placed() {
        let mut d = square_doc();
        let mut other = item(vec![Path::open(vec![
            Point::new(0.0, 0.0),
            Point::new(1.0, 0.0),
        ])]);
        other.id = 2;
        other.layer = 1;
        other.transform.x = 100.0;
        d.items.push(other);
        d.operations[0].layer = 1;
        let code = gcode(&d).unwrap_or_default();
        assert!(code.contains("X100"), "{code}");
        assert!(code.contains("X101"), "{code}");
        assert!(!code.contains("X20"), "{code}");
    }

    #[test]
    fn square_cut_matches_golden_file() {
        let got = grbl(&square_doc()).unwrap_or_default();
        assert_eq!(got, include_str!("../tests/golden/square_cut.gcode"));
    }

    #[test]
    fn output_is_deterministic() {
        assert_eq!(grbl(&square_doc()), grbl(&square_doc()));
    }

    #[test]
    fn output_always_ends_with_laser_off() {
        let got = grbl(&square_doc()).unwrap_or_default();
        let lines: Vec<&str> = got.lines().collect();
        assert!(lines.contains(&"M5"));
        let last_on = lines.iter().rposition(|l| l.starts_with("M4"));
        let last_off = lines.iter().rposition(|l| *l == "M5");
        assert!(last_off > last_on);
    }

    #[test]
    fn outside_work_area_is_refused() {
        let mut d = square_doc();
        d.machine.width_mm = 15.0;
        assert!(matches!(grbl(&d), Err(GcodeError::OutsideWorkArea { .. })));
    }

    #[test]
    fn unsafe_parameters_are_refused() {
        for mutate in [
            (|o: &mut Operation| o.power_percent = 101.0) as fn(&mut Operation),
            |o| o.power_percent = f64::NAN,
            |o| o.power_percent = -1.0,
            |o| o.feed_mm_min = 0.0,
            |o| o.feed_mm_min = 1e9,
            |o| o.feed_mm_min = f64::INFINITY,
            |o| o.passes = 0,
            |o| o.passes = 100_000,
        ] {
            let mut d = square_doc();
            mutate(&mut d.operations[0]);
            assert!(grbl(&d).is_err());
        }
    }

    #[test]
    fn no_operation_is_refused() {
        let mut d = square_doc();
        d.operations.clear();
        assert_eq!(grbl(&d), Err(GcodeError::NothingToDo));
    }

    #[test]
    fn fill_exports_hatch_lines_inside_the_area() {
        let mut d = square_doc();
        d.operations[0].kind = OperationKind::Fill;
        d.operations[0].spacing_mm = 5.0;
        let g = grbl(&d).unwrap_or_default();
        assert!(g.contains("G0 X10 Y12.5"));
        assert!(g.contains("G1 X20 Y12.5 F600") || g.contains("G1 X20 Y17.5 F600"));
    }

    #[test]
    fn fill_with_bad_spacing_is_refused() {
        let mut d = square_doc();
        d.operations[0].kind = OperationKind::Fill;
        d.operations[0].spacing_mm = 0.0;
        assert!(matches!(grbl(&d), Err(GcodeError::Fill(_))));
    }

    #[test]
    fn raster_without_image_is_refused() {
        let mut d = square_doc();
        d.operations[0].kind = OperationKind::Raster;
        assert_eq!(grbl(&d), Err(GcodeError::NoImage));
    }

    #[test]
    fn grayscale_changes_power_along_a_line() {
        let mut d = square_doc();
        d.items.clear();
        d.images = geom2d::Bitmap::new(2, 1, vec![0, 128])
            .map(|bitmap| doc::Image {
                id: 9,
                name: "image".to_owned(),
                source: String::new(),
                bitmap: std::sync::Arc::new(bitmap),
                x_mm: 10.0,
                y_mm: 10.0,
                width_mm: 2.0,
                rotation_deg: 0.0,
            })
            .into_iter()
            .collect();
        d.operations[0].kind = OperationKind::Raster;
        d.operations[0].dither = Dither::Grayscale;
        d.operations[0].spacing_mm = 1.0;
        let expect = [
            (
                Dialect::Grbl,
                "M4 S500\nG1 X11 Y10.5 F600\nM4 S250\nG1 X12 Y10.5 F600\n",
            ),
            (
                Dialect::Marlin,
                "M3 S500\nG1 X11 Y10.5 F600\nM3 S250\nG1 X12 Y10.5 F600\n",
            ),
            (
                Dialect::Smoothieware,
                "M3\nG1 X11 Y10.5 F600 S0.5\nG1 X12 Y10.5 F600 S0.25\n",
            ),
        ];
        for (dialect, want) in expect {
            d.machine.dialect = dialect;
            let g = gcode(&d).unwrap_or_default();
            assert!(g.contains(want), "{dialect:?}\n{g}");
        }
    }

    #[test]
    fn raster_burns_dark_pixels_and_stays_in_the_work_area() {
        let mut d = square_doc();
        d.items.clear();
        d.images = geom2d::Bitmap::new(2, 1, vec![0, 255])
            .map(|bitmap| doc::Image {
                id: 9,
                name: "image".to_owned(),
                source: String::new(),
                bitmap: std::sync::Arc::new(bitmap),
                x_mm: 10.0,
                y_mm: 10.0,
                width_mm: 4.0,
                rotation_deg: 0.0,
            })
            .into_iter()
            .collect();
        d.operations[0].kind = OperationKind::Raster;
        d.operations[0].spacing_mm = 1.0;
        let g = grbl(&d).unwrap_or_default();
        assert!(
            g.contains("G0 X10 Y11.5\nM4 S500\nG1 X12 Y11.5 F600\n"),
            "{g}"
        );
        d.machine.width_mm = 11.0;
        assert!(matches!(grbl(&d), Err(GcodeError::OutsideWorkArea { .. })));
    }

    /// Replay G-code: the (mode, x, y, feed) every motion line ends up with, modal words filled in.
    fn replay(gcode: &str) -> Vec<(String, String, String, String)> {
        let (mut mode, mut x, mut y, mut f) =
            (String::new(), String::new(), String::new(), String::new());
        let mut out = Vec::new();
        for line in gcode.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            let first = words.first().copied().unwrap_or("");
            let is_motion = first == "G0"
                || first == "G1"
                || first.starts_with('X')
                || first.starts_with('Y')
                || first.starts_with('F');
            if !is_motion {
                continue;
            }
            for w in words {
                match w.split_at(1) {
                    ("G", "0" | "1") => mode = w.to_string(),
                    ("X", v) => x = v.to_string(),
                    ("Y", v) => y = v.to_string(),
                    ("F", v) => f = v.to_string(),
                    _ => {}
                }
            }
            out.push((mode.clone(), x.clone(), y.clone(), f.clone()));
        }
        out
    }

    #[test]
    fn compact_output_is_shorter_and_moves_the_same() {
        for dialect in [Dialect::Grbl, Dialect::Marlin] {
            let mut d = with_dialect(dialect);
            d.items = vec![item(vec![Path::closed(vec![
                Point::new(0.0, 0.0),
                Point::new(10.0, 0.0),
                Point::new(10.0, 10.0),
                Point::new(0.0, 10.0),
            ])])];
            d.operations[0].passes = 2;
            let full = gcode(&d).unwrap_or_default();
            d.machine.compact = true;
            let compact = gcode(&d).unwrap_or_default();
            assert!(compact.len() < full.len(), "{dialect:?}");
            let (a, b) = (replay(&full), replay(&compact));
            // Only zero-length moves may be missing.
            let mut dedup = a.clone();
            dedup.dedup_by(|next, prev| next.1 == prev.1 && next.2 == prev.2);
            let mut b = b;
            b.dedup_by(|next, prev| next.1 == prev.1 && next.2 == prev.2);
            assert_eq!(dedup, b, "{dialect:?}");
            assert!(compact.ends_with("M5\nG0 X0 Y0\n") || compact.ends_with("M2\n"));
        }
    }

    #[test]
    fn compact_output_does_not_change_the_default() {
        let d = square_doc();
        assert!(!d.machine.compact);
        assert_eq!(
            gcode(&d).unwrap_or_default(),
            include_str!("../tests/golden/square_cut.gcode")
        );
    }

    #[test]
    fn operation_starts_point_at_their_first_line() {
        let mut d = square_doc();
        d.operations.push(Operation {
            power_percent: 20.0,
            ..Operation::default()
        });
        let (code, starts) = gcode_with_starts(&d).unwrap_or_default();
        let lines: Vec<&str> = code.lines().collect();
        assert_eq!(starts.len(), 2);
        assert_eq!(starts[0], 3);
        assert!(starts[1] > starts[0]);
        let second: Vec<&str> = lines[starts[1]..].to_vec();
        assert!(
            second.iter().any(|l| l.starts_with("M4 S200")),
            "{second:?}"
        );
        assert!(!lines[starts[0]..starts[1]]
            .iter()
            .any(|l| l.starts_with("M4 S200")));
    }

    #[test]
    fn a_job_starts_and_ends_at_the_user_origin() {
        let mut d = square_doc();
        d.machine.origin = doc::Origin::Centre;
        let (w, h) = (d.machine.width_mm, d.machine.height_mm);
        assert_eq!(d.machine.start(), [w / 2.0, h / 2.0]);
        let code = gcode(&d).unwrap_or_default();
        let end = format!("G0 X{} Y{}\nM2\n", n(w / 2.0), n(h / 2.0));
        assert!(code.ends_with(&end), "{code}");
        // The square's corner nearest the centre is cut first.
        let moves = operation_toolpath(&d.operations[0], &d).unwrap_or_default();
        let near = moves.first().map(|m| {
            let (Move::Rapid(p) | Move::Burn(p) | Move::Shade(p, _)) = m;
            (p.x, p.y)
        });
        assert_eq!(near, Some((20.0, 20.0)), "{moves:?}");
    }

    #[test]
    fn estimate_matches_geometry() {
        // 40 mm of burn at 600 mm/min = 4 s, plus travel from the origin to (10, 10).
        let secs = estimate_seconds(&square_doc()).unwrap_or(0.0);
        let travel = (200f64).sqrt() / 6000.0 * 60.0;
        assert!((secs - (4.0 + travel)).abs() < 1e-9);
    }
}
