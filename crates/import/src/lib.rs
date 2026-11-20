//! L1: file import. Input is hostile: sizes and counts are bounded and every
//! failure is an error. Results are in millimetres.

mod image;
mod pgm;

use geom2d::{bounds, Path, Point};

const MAX_INPUT_BYTES: usize = 10 * 1024 * 1024;
const MAX_POINTS: usize = 1_000_000;
const MAX_CURVE_SEGMENTS: usize = 10_000;
const MAX_DEPTH: usize = 256;

#[derive(Debug, PartialEq)]
pub enum ImportError {
    TooLarge,
    TooManyPoints,
    Malformed(String),
    Unsupported(String),
}

impl std::fmt::Display for ImportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge => write!(f, "the file is too large"),
            Self::TooManyPoints => write!(f, "the drawing has too many points"),
            Self::Malformed(m) => write!(f, "malformed SVG: {m}"),
            Self::Unsupported(m) => write!(f, "unsupported SVG feature: {m}"),
        }
    }
}

impl std::error::Error for ImportError {}

pub use image::decode_image;
pub use pgm::parse_pgm;

/// Settings that decide how SVG sizes become millimetres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ImportOptions {
    /// Pixels per inch for `px` and for lengths without a unit. 96 is the SVG
    /// standard (and what LaserWeb assumes); Illustrator exports 72, older
    /// Inkscape 90.
    pub dpi: f64,
    /// Largest distance between a curve and its flattened polyline, in mm.
    pub tolerance_mm: f64,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            dpi: 96.0,
            tolerance_mm: 0.005,
        }
    }
}

/// What an import made of the file's size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvgInfo {
    pub width_mm: f64,
    pub height_mm: f64,
    /// The size depends on `dpi`: the file gives pixels or no size at all, so the
    /// caller should confirm the resolution. Sizes in mm, cm, in, pt or pc are exact.
    pub needs_dpi: bool,
}

/// Parses with the default options; see `parse_svg_with`.
pub fn parse_svg(text: &str) -> Result<Vec<Path>, ImportError> {
    parse_svg_with(text, &ImportOptions::default()).map(|(paths, _)| paths)
}

/// Parses paths (all commands, arcs and curves flattened to the tolerance), rects,
/// lines, polylines, polygons, circles and ellipses, with `transform` attributes
/// on shapes and groups. The result is placed with its lower-left corner at the
/// origin and y pointing up. Sizes follow the root element's `width`, `height`
/// and `viewBox` (see `root_scale`); an SVG without a size has one user unit
/// per pixel. Rounded rects are rejected rather than silently changed; content in
/// `defs`, `clipPath`, `mask`, `symbol`, `pattern` and `marker` is not drawn.
pub fn parse_svg_with(
    text: &str,
    options: &ImportOptions,
) -> Result<(Vec<Path>, SvgInfo), ImportError> {
    let (paths, _, info) = parse_coloured(text, options)?;
    Ok((paths, info))
}

/// The paths of one colour and that colour's text.
pub type ColourGroup = (String, Vec<Path>);

/// Like `parse_svg_with`, but the paths come grouped by colour (the stroke, else the fill; `""` when
/// neither is set), in order of first appearance. Colours are the attribute text, lower-cased.
pub fn parse_svg_by_colour(
    text: &str,
    options: &ImportOptions,
) -> Result<(Vec<ColourGroup>, SvgInfo), ImportError> {
    let (paths, metas, info) = parse_coloured(text, options)?;
    let mut groups: Vec<ColourGroup> = Vec::new();
    for (path, meta) in paths.into_iter().zip(metas) {
        let colour = meta.colour;
        match groups.iter_mut().find(|(c, _)| *c == colour) {
            Some((_, list)) => list.push(path),
            None => groups.push((colour, vec![path])),
        }
    }
    Ok((groups, info))
}

/// One drawn SVG element (a path, rect, circle, ...) with the paths it produced.
#[derive(Clone, Debug, PartialEq)]
pub struct Element {
    /// The element's `id` attribute, `""` when it has none.
    pub id: String,
    /// The element's tag name (`path`, `rect`, ...).
    pub tag: String,
    /// The ids of the groups (`<g>`) around it, outermost first; groups without an id are left out.
    pub group: Vec<String>,
    /// The stroke, else the fill, as text (lower-cased); `""` when neither is set.
    pub colour: String,
    pub paths: Vec<Path>,
}

/// Like `parse_svg_with`, but one `Element` per drawn SVG element, in document order.
pub fn parse_svg_elements(
    text: &str,
    options: &ImportOptions,
) -> Result<(Vec<Element>, SvgInfo), ImportError> {
    let (paths, metas, info) = parse_coloured(text, options)?;
    let mut elements: Vec<Element> = Vec::new();
    let mut last = usize::MAX;
    for (path, meta) in paths.into_iter().zip(metas) {
        if meta.element != last {
            last = meta.element;
            elements.push(Element {
                id: meta.id,
                tag: meta.tag,
                group: meta.group,
                colour: meta.colour,
                paths: Vec::new(),
            });
        }
        if let Some(e) = elements.last_mut() {
            e.paths.push(path);
        }
    }
    Ok((elements, info))
}

/// What `parse_coloured` remembers about each path: where it came from.
struct Meta {
    colour: String,
    id: String,
    tag: String,
    group: Vec<String>,
    /// Counts the drawn elements, so paths of one element can be put back together.
    element: usize,
}

/// Inherited `stroke` and `fill` of an element.
#[derive(Clone, Default)]
struct Paint {
    stroke: Option<String>,
    fill: Option<String>,
}

impl Paint {
    fn colour(&self) -> String {
        let shown = |v: &Option<String>| v.clone().filter(|c| c != "none" && c != "transparent");
        shown(&self.stroke)
            .or_else(|| shown(&self.fill))
            .unwrap_or_default()
    }
}

/// A presentation property from the `style` attribute, else from the attribute of the same name.
fn property(attrs: &str, name: &str) -> Option<String> {
    let from_style = attr(attrs, "style").and_then(|style| {
        style.split(';').find_map(|decl| {
            let (key, value) = decl.split_once(':')?;
            (key.trim() == name).then(|| value.trim().to_lowercase())
        })
    });
    from_style.or_else(|| attr(attrs, name).map(|v| v.trim().to_lowercase()))
}

fn parse_coloured(
    text: &str,
    options: &ImportOptions,
) -> Result<(Vec<Path>, Vec<Meta>, SvgInfo), ImportError> {
    if text.len() > MAX_INPUT_BYTES {
        return Err(ImportError::TooLarge);
    }
    if !options.dpi.is_finite() || !(1.0..=10_000.0).contains(&options.dpi) {
        return Err(ImportError::Malformed(
            "dpi must be between 1 and 10000".into(),
        ));
    }
    if !options.tolerance_mm.is_finite() || !(1e-6..=10.0).contains(&options.tolerance_mm) {
        return Err(ImportError::Malformed(
            "tolerance must be between 0.000001 and 10 mm".into(),
        ));
    }
    let px_mm = 25.4 / options.dpi;
    let mut needs_dpi = true;
    let mut paths = Vec::new();
    let mut colours: Vec<Meta> = Vec::new();
    let mut elements = 0usize;
    let mut total = 0usize;
    let (mut unit_mm, mut root_seen) = (px_mm, false);
    // One entry per open element: its cumulative matrix and whether it is not drawn.
    let mut stack: Vec<(Matrix, bool, Paint)> = Vec::new();
    // Parallel to `stack`: the id of an open `<g>`, else "".
    let mut group_ids: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        let after = &rest[start + 1..];
        if let Some(comment) = after.strip_prefix("!--") {
            let end = comment
                .find("-->")
                .ok_or_else(|| ImportError::Malformed("unterminated comment".into()))?;
            rest = &comment[end + 3..];
            continue;
        }
        let end = after
            .find('>')
            .ok_or_else(|| ImportError::Malformed("unterminated tag".into()))?;
        let tag = &after[..end];
        rest = &after[end + 1..];
        if tag.starts_with('/') {
            stack.pop();
            group_ids.pop();
            continue;
        }
        if tag.starts_with('?') || tag.starts_with('!') {
            continue;
        }
        let self_closing = tag.ends_with('/');
        let tag = tag.trim_end_matches('/');
        let name_end = tag.find(|c: char| c.is_whitespace()).unwrap_or(tag.len());
        let (name, attrs) = tag.split_at(name_end);
        let (parent, parent_hidden, parent_paint) =
            stack
                .last()
                .cloned()
                .unwrap_or((Matrix::IDENTITY, false, Paint::default()));
        let paint = Paint {
            stroke: property(attrs, "stroke").or(parent_paint.stroke),
            fill: property(attrs, "fill").or(parent_paint.fill),
        };
        let own = match attr(attrs, "transform") {
            Some(t) => parse_transform(t)?,
            None => Matrix::IDENTITY,
        };
        let matrix = parent.then(own);
        let hidden = parent_hidden
            || matches!(
                name,
                "defs" | "clipPath" | "mask" | "symbol" | "pattern" | "marker"
            );
        if name == "svg" && stack.is_empty() && !root_seen {
            (unit_mm, needs_dpi) = root_scale(attrs, px_mm)?;
            root_seen = true;
        }
        if !hidden {
            // Flattening tolerance in user units, for the matrix' largest stretch.
            let stretch = matrix.stretch();
            let scale = Scale {
                user_mm: unit_mm,
                px_mm,
                tol: options.tolerance_mm / (unit_mm * stretch),
            };
            let drawn = shape(name, attrs, scale)?;
            if !drawn.is_empty() {
                elements += 1;
            }
            for mut p in drawn {
                for q in &mut p.points {
                    *q = matrix.apply(*q);
                    if !q.x.is_finite() || !q.y.is_finite() {
                        return Err(ImportError::Malformed("coordinate out of range".into()));
                    }
                }
                total += p.points.len();
                if total > MAX_POINTS {
                    return Err(ImportError::TooManyPoints);
                }
                paths.push(p);
                colours.push(Meta {
                    colour: paint.colour(),
                    id: attr(attrs, "id").unwrap_or_default().to_owned(),
                    tag: name.to_owned(),
                    group: group_ids
                        .iter()
                        .filter(|g| !g.is_empty())
                        .cloned()
                        .collect(),
                    element: elements,
                });
            }
        }
        if !self_closing {
            if stack.len() >= MAX_DEPTH {
                return Err(ImportError::Malformed("elements nested too deeply".into()));
            }
            stack.push((matrix, hidden, paint));
            group_ids.push(if name == "g" {
                attr(attrs, "id").unwrap_or_default().to_owned()
            } else {
                String::new()
            });
        }
    }
    let placed = place_at_origin(paths, unit_mm)?;
    let (width_mm, height_mm) = bounds(&placed).map_or((0.0, 0.0), |(_, hi)| (hi.x, hi.y));
    Ok((
        placed,
        colours,
        SvgInfo {
            width_mm,
            height_mm,
            needs_dpi,
        },
    ))
}

/// An affine transform `[a b c d e f]` as in SVG.
#[derive(Clone, Copy)]
struct Matrix([f64; 6]);

impl Matrix {
    const IDENTITY: Matrix = Matrix([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    /// `self` applied after `inner` (`self × inner`).
    fn then(self, inner: Matrix) -> Matrix {
        let [a1, b1, c1, d1, e1, f1] = self.0;
        let [a2, b2, c2, d2, e2, f2] = inner.0;
        Matrix([
            a1 * a2 + c1 * b2,
            b1 * a2 + d1 * b2,
            a1 * c2 + c1 * d2,
            b1 * c2 + d1 * d2,
            a1 * e2 + c1 * f2 + e1,
            b1 * e2 + d1 * f2 + f1,
        ])
    }

    /// The largest factor by which the matrix can stretch a length.
    fn stretch(self) -> f64 {
        let [a, b, c, d, ..] = self.0;
        a.hypot(b).max(c.hypot(d)).max(1e-9)
    }

    fn apply(self, p: Point) -> Point {
        let [a, b, c, d, e, f] = self.0;
        Point::new(a * p.x + c * p.y + e, b * p.x + d * p.y + f)
    }
}

fn parse_transform(s: &str) -> Result<Matrix, ImportError> {
    let bad = |m: &str| ImportError::Malformed(format!("bad transform: {m}"));
    let mut m = Matrix::IDENTITY;
    let mut rest = s.trim();
    while !rest.is_empty() {
        let open = rest.find('(').ok_or_else(|| bad("missing '('"))?;
        let close = rest.find(')').ok_or_else(|| bad("missing ')'"))?;
        if close < open {
            return Err(bad("misplaced ')'"));
        }
        let name = rest[..open].trim();
        let a = numbers(&rest[open + 1..close])?;
        let t = match (name, a.as_slice()) {
            ("matrix", [a, b, c, d, e, f]) => Matrix([*a, *b, *c, *d, *e, *f]),
            ("translate", [x]) => Matrix([1.0, 0.0, 0.0, 1.0, *x, 0.0]),
            ("translate", [x, y]) => Matrix([1.0, 0.0, 0.0, 1.0, *x, *y]),
            ("scale", [s]) => Matrix([*s, 0.0, 0.0, *s, 0.0, 0.0]),
            ("scale", [x, y]) => Matrix([*x, 0.0, 0.0, *y, 0.0, 0.0]),
            ("rotate", [deg]) => rotation(*deg),
            ("rotate", [deg, cx, cy]) => Matrix([1.0, 0.0, 0.0, 1.0, *cx, *cy])
                .then(rotation(*deg))
                .then(Matrix([1.0, 0.0, 0.0, 1.0, -cx, -cy])),
            ("skewX", [deg]) => Matrix([1.0, 0.0, deg.to_radians().tan(), 1.0, 0.0, 0.0]),
            ("skewY", [deg]) => Matrix([1.0, deg.to_radians().tan(), 0.0, 1.0, 0.0, 0.0]),
            _ => return Err(bad(name)),
        };
        if t.0.iter().any(|v| !v.is_finite()) {
            return Err(bad("not finite"));
        }
        m = m.then(t);
        rest = rest[close + 1..].trim_start_matches([',', ' ', '\t', '\n', '\r']);
    }
    Ok(m)
}

fn rotation(deg: f64) -> Matrix {
    let (s, c) = deg.to_radians().sin_cos();
    Matrix([c, s, -s, c, 0.0, 0.0])
}

fn place_at_origin(paths: Vec<Path>, unit_mm: f64) -> Result<Vec<Path>, ImportError> {
    let Some((lo, hi)) = bounds(&paths) else {
        return Ok(paths);
    };
    let placed: Vec<Path> = paths
        .into_iter()
        .map(|p| Path {
            points: p
                .points
                .iter()
                .map(|q| Point::new((q.x - lo.x) * unit_mm, (hi.y - q.y) * unit_mm))
                .collect(),
            closed: p.closed,
        })
        .collect();
    if placed
        .iter()
        .flat_map(|p| &p.points)
        .any(|q| !q.x.is_finite() || !q.y.is_finite())
    {
        return Err(ImportError::Malformed("coordinate out of range".into()));
    }
    Ok(placed)
}

fn attr<'a>(attrs: &'a str, key: &str) -> Option<&'a str> {
    let mut rest = attrs;
    while let Some(i) = rest.find(key) {
        let before_ok = rest[..i]
            .chars()
            .next_back()
            .is_none_or(|c| c.is_whitespace());
        let tail = rest[i + key.len()..].trim_start();
        rest = &rest[i + key.len()..];
        if !before_ok {
            continue;
        }
        let Some(tail) = tail.strip_prefix('=') else {
            continue;
        };
        let tail = tail.trim_start();
        let quote = tail.chars().next()?;
        if quote != '"' && quote != '\'' {
            continue;
        }
        let body = &tail[1..];
        let end = body.find(quote)?;
        return Some(&body[..end]);
    }
    None
}

/// What one user unit is worth, and how finely curves are flattened.
#[derive(Clone, Copy)]
struct Scale {
    /// Millimetres per user unit.
    user_mm: f64,
    /// Millimetres per `px`.
    px_mm: f64,
    /// Flattening tolerance in user units.
    tol: f64,
}

/// A length as (value, millimetres per unit, exact); `None` for the unit means
/// user units. Only `px` is not exact: it depends on the chosen dpi.
fn split_length(s: &str, px_mm: f64) -> Option<(f64, Option<f64>, bool)> {
    let s = s.trim();
    let units = [
        ("mm", 1.0, true),
        ("cm", 10.0, true),
        ("in", 25.4, true),
        ("px", px_mm, false),
        ("pt", 25.4 / 72.0, true),
        ("pc", 25.4 / 6.0, true),
    ];
    let (num, mm, exact) = units
        .iter()
        .find_map(|(u, f, e)| s.strip_suffix(u).map(|n| (n, Some(*f), *e)))
        .unwrap_or((s, None, false));
    let v = num.trim().parse::<f64>().ok().filter(|v| v.is_finite())?;
    Some((v, mm, exact))
}

/// A shape attribute in user units.
fn num_attr(attrs: &str, sc: Scale, key: &str) -> Result<f64, ImportError> {
    match attr(attrs, key) {
        None => Ok(0.0),
        Some(v) => match split_length(v, sc.px_mm) {
            Some((n, None, _)) => Ok(n),
            Some((n, Some(mm), _)) => Ok(n * mm / sc.user_mm),
            None => Err(ImportError::Malformed(format!("bad length in {key}"))),
        },
    }
}

/// The millimetres one user unit is worth, from the root element's `width`,
/// `height` and `viewBox`, and whether that depends on the dpi. Without a size,
/// or with a size but no viewBox, one user unit is one CSS pixel. Percentages
/// count as no size. The viewBox is fitted uniformly (like "meet").
fn root_scale(attrs: &str, px_mm: f64) -> Result<(f64, bool), ImportError> {
    let bad = |m: &str| ImportError::Malformed(format!("bad viewBox or size: {m}"));
    let mut needs_dpi = false;
    let mut size = |key: &str| -> Result<Option<f64>, ImportError> {
        match attr(attrs, key) {
            None => Ok(None),
            Some(v) if v.trim().ends_with('%') => Ok(None),
            Some(v) => match split_length(v, px_mm) {
                Some((n, mm, exact)) if n > 0.0 => {
                    needs_dpi |= !exact;
                    Ok(Some(n * mm.unwrap_or(px_mm)))
                }
                _ => Err(bad(key)),
            },
        }
    };
    let (w, h) = (size("width")?, size("height")?);
    needs_dpi |= w.is_none() && h.is_none();
    let view_box = match attr(attrs, "viewBox") {
        None => None,
        Some(v) => match numbers(v)?.as_slice() {
            [_, _, vw, vh] if *vw > 0.0 && *vh > 0.0 => Some((*vw, *vh)),
            _ => return Err(bad("viewBox")),
        },
    };
    // Without a viewBox the content is in pixels whatever the declared size.
    needs_dpi |= view_box.is_none();
    let scale = match (view_box, w, h) {
        (Some((vw, vh)), Some(w), Some(h)) => (w / vw).min(h / vh),
        (Some((vw, _)), Some(w), None) => w / vw,
        (Some((_, vh)), None, Some(h)) => h / vh,
        (None, Some(_), _) | (None, _, Some(_)) => px_mm,
        (_, None, None) => px_mm,
    };
    if scale.is_finite() && scale > 0.0 {
        Ok((scale, needs_dpi))
    } else {
        Err(bad("scale"))
    }
}

fn shape(name: &str, attrs: &str, sc: Scale) -> Result<Vec<Path>, ImportError> {
    let n = |key: &str| num_attr(attrs, sc, key);
    match name {
        "path" => match attr(attrs, "d") {
            Some(d) => parse_path_data(d, sc.tol),
            None => Ok(vec![]),
        },
        "rect" => {
            let (x, y) = (n("x")?, n("y")?);
            let (w, h) = (n("width")?, n("height")?);
            let radius = |key: &str| {
                if attr(attrs, key).is_some() {
                    n(key).map(Some)
                } else {
                    Ok(None)
                }
            };
            let (rx, ry) = match (radius("rx")?, radius("ry")?) {
                (None, None) => (0.0, 0.0),
                (Some(r), None) | (None, Some(r)) => (r, r),
                (Some(a), Some(b)) => (a, b),
            };
            if rx < 0.0 || ry < 0.0 {
                return Err(ImportError::Malformed("negative radius".into()));
            }
            let (rx, ry) = (rx.min(w.abs() / 2.0), ry.min(h.abs() / 2.0));
            if rx > 0.0 && ry > 0.0 && w > 0.0 && h > 0.0 {
                let mut pts = vec![Point::new(x + rx, y)];
                let corners = [
                    (Point::new(x + w - rx, y), Point::new(x + w, y + ry)),
                    (Point::new(x + w, y + h - ry), Point::new(x + w - rx, y + h)),
                    (Point::new(x + rx, y + h), Point::new(x, y + h - ry)),
                    (Point::new(x, y + ry), Point::new(x + rx, y)),
                ];
                for (line_end, arc_end) in corners {
                    pts.push(line_end);
                    let from = line_end;
                    arc(
                        &mut pts,
                        from,
                        (rx, ry),
                        0.0,
                        (false, true),
                        arc_end,
                        sc.tol,
                    );
                }
                pts.pop();
                return Ok(vec![Path::closed(pts)]);
            }
            Ok(vec![Path::closed(vec![
                Point::new(x, y),
                Point::new(x + w, y),
                Point::new(x + w, y + h),
                Point::new(x, y + h),
            ])])
        }
        "line" => Ok(vec![Path::open(vec![
            Point::new(n("x1")?, n("y1")?),
            Point::new(n("x2")?, n("y2")?),
        ])]),
        "polyline" | "polygon" => {
            let Some(list) = attr(attrs, "points") else {
                return Ok(vec![]);
            };
            let nums = numbers(list)?;
            if nums.len() % 2 != 0 {
                return Err(ImportError::Malformed("odd number of coordinates".into()));
            }
            let pts = nums.chunks(2).map(|c| Point::new(c[0], c[1])).collect();
            Ok(vec![Path {
                points: pts,
                closed: name == "polygon",
            }])
        }
        "circle" | "ellipse" => {
            let (cx, cy) = (n("cx")?, n("cy")?);
            let (rx, ry) = if name == "circle" {
                let r = n("r")?;
                (r, r)
            } else {
                (n("rx")?, n("ry")?)
            };
            if rx < 0.0 || ry < 0.0 {
                return Err(ImportError::Malformed("negative radius".into()));
            }
            // A multiple of 4 puts points on all four extremes, so the bounds are exact.
            let count = arc_segments(std::f64::consts::TAU, rx.max(ry), sc.tol)
                .max(8)
                .div_ceil(4)
                * 4;
            let pts = (0..count)
                .map(|i| {
                    let a = std::f64::consts::TAU * i as f64 / count as f64;
                    Point::new(cx + rx * a.cos(), cy + ry * a.sin())
                })
                .collect();
            Ok(vec![Path::closed(pts)])
        }
        _ => Ok(vec![]),
    }
}

fn numbers(s: &str) -> Result<Vec<f64>, ImportError> {
    let mut sc = Scanner::new(s);
    let mut out = Vec::new();
    while let Some(v) = sc.number()? {
        out.push(v);
    }
    Ok(out)
}

struct Scanner<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Scanner<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            b: s.as_bytes(),
            i: 0,
        }
    }

    fn skip_sep(&mut self) {
        while self
            .b
            .get(self.i)
            .is_some_and(|c| c.is_ascii_whitespace() || *c == b',')
        {
            self.i += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_sep();
        self.b.get(self.i).copied()
    }

    /// The next number, or `None` at the end or before a command letter.
    fn number(&mut self) -> Result<Option<f64>, ImportError> {
        let Some(c) = self.peek() else {
            return Ok(None);
        };
        if !(c.is_ascii_digit() || c == b'-' || c == b'+' || c == b'.') {
            return Ok(None);
        }
        let start = self.i;
        if matches!(self.b.get(self.i), Some(b'-' | b'+')) {
            self.i += 1;
        }
        let mut seen_dot = false;
        while let Some(&c) = self.b.get(self.i) {
            if c.is_ascii_digit() {
                self.i += 1;
            } else if c == b'.' && !seen_dot {
                seen_dot = true;
                self.i += 1;
            } else {
                break;
            }
        }
        if matches!(self.b.get(self.i), Some(b'e' | b'E')) {
            self.i += 1;
            if matches!(self.b.get(self.i), Some(b'-' | b'+')) {
                self.i += 1;
            }
            while self.b.get(self.i).is_some_and(u8::is_ascii_digit) {
                self.i += 1;
            }
        }
        let text = std::str::from_utf8(&self.b[start..self.i])
            .map_err(|_| ImportError::Malformed("bad number".into()))?;
        text.parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map(Some)
            .ok_or_else(|| ImportError::Malformed(format!("bad number '{text}'")))
    }

    fn need(&mut self) -> Result<f64, ImportError> {
        self.number()?
            .ok_or_else(|| ImportError::Malformed("missing coordinate".into()))
    }

    /// An arc flag: a single `0` or `1`, which may be written without a separator.
    fn flag(&mut self) -> Result<bool, ImportError> {
        match self.peek() {
            Some(b'0') => {
                self.i += 1;
                Ok(false)
            }
            Some(b'1') => {
                self.i += 1;
                Ok(true)
            }
            _ => Err(ImportError::Malformed("bad arc flag".into())),
        }
    }
}

fn reflect(control: Option<Point>, pos: Point) -> Point {
    match control {
        Some(c) => Point::new(2.0 * pos.x - c.x, 2.0 * pos.y - c.y),
        None => pos,
    }
}

fn segments(x: f64) -> usize {
    if x.is_finite() {
        (x.ceil() as usize).clamp(1, MAX_CURVE_SEGMENTS)
    } else {
        MAX_CURVE_SEGMENTS
    }
}

/// Segments so that a circle of `radius` swept by `angle` stays within `tol`.
fn arc_segments(angle: f64, radius: f64, tol: f64) -> usize {
    if radius <= tol {
        return 1;
    }
    let step = 2.0 * (1.0 - tol / radius).acos();
    segments(angle.abs() / step)
}

fn cubic(cur: &mut Vec<Point>, p0: Point, c1: Point, c2: Point, end: Point, tol: f64) {
    let dev = |a: Point, b: Point, c: Point| (a.x - 2.0 * b.x + c.x).hypot(a.y - 2.0 * b.y + c.y);
    let l = dev(p0, c1, c2).max(dev(c1, c2, end));
    let count = segments((0.75 * l / tol).sqrt());
    for i in 1..=count {
        let t = i as f64 / count as f64;
        let u = 1.0 - t;
        let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
        cur.push(Point::new(
            w[0] * p0.x + w[1] * c1.x + w[2] * c2.x + w[3] * end.x,
            w[0] * p0.y + w[1] * c1.y + w[2] * c2.y + w[3] * end.y,
        ));
    }
}

fn quad(cur: &mut Vec<Point>, p0: Point, c: Point, end: Point, tol: f64) {
    let d = (p0.x - 2.0 * c.x + end.x).hypot(p0.y - 2.0 * c.y + end.y);
    let count = segments((d / (4.0 * tol)).sqrt());
    for i in 1..=count {
        let t = i as f64 / count as f64;
        let u = 1.0 - t;
        let w = [u * u, 2.0 * u * t, t * t];
        cur.push(Point::new(
            w[0] * p0.x + w[1] * c.x + w[2] * end.x,
            w[0] * p0.y + w[1] * c.y + w[2] * end.y,
        ));
    }
}

/// An elliptical arc from `p0` to `p1`, flattened (centre parameterisation as
/// in the SVG specification's implementation notes).
fn arc(
    cur: &mut Vec<Point>,
    p0: Point,
    (rx, ry): (f64, f64),
    phi_deg: f64,
    (large, sweep): (bool, bool),
    p1: Point,
    tol: f64,
) {
    if p0 == p1 {
        return;
    }
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx == 0.0 || ry == 0.0 {
        cur.push(p1);
        return;
    }
    let (s, c) = phi_deg.to_radians().sin_cos();
    let (dx, dy) = ((p0.x - p1.x) / 2.0, (p0.y - p1.y) / 2.0);
    let (x1p, y1p) = (c * dx + s * dy, -s * dx + c * dy);
    let lambda = x1p * x1p / (rx * rx) + y1p * y1p / (ry * ry);
    if lambda > 1.0 {
        let k = lambda.sqrt();
        rx *= k;
        ry *= k;
    }
    let num = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
    let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let sign = if large == sweep { -1.0 } else { 1.0 };
    let coef = if den == 0.0 {
        0.0
    } else {
        sign * (num / den).max(0.0).sqrt()
    };
    let (cxp, cyp) = (coef * rx * y1p / ry, -coef * ry * x1p / rx);
    let cx = c * cxp - s * cyp + (p0.x + p1.x) / 2.0;
    let cy = s * cxp + c * cyp + (p0.y + p1.y) / 2.0;
    let theta1 = ((y1p - cyp) / ry).atan2((x1p - cxp) / rx);
    let theta2 = ((-y1p - cyp) / ry).atan2((-x1p - cxp) / rx);
    let mut dtheta = theta2 - theta1;
    if !sweep && dtheta > 0.0 {
        dtheta -= std::f64::consts::TAU;
    } else if sweep && dtheta < 0.0 {
        dtheta += std::f64::consts::TAU;
    }
    let n = arc_segments(dtheta, rx.max(ry), tol);
    for i in 1..n {
        let t = theta1 + dtheta * i as f64 / n as f64;
        let (st, ct) = t.sin_cos();
        cur.push(Point::new(
            cx + rx * ct * c - ry * st * s,
            cy + rx * ct * s + ry * st * c,
        ));
    }
    cur.push(p1);
}

fn parse_path_data(d: &str, tol: f64) -> Result<Vec<Path>, ImportError> {
    let mut sc = Scanner::new(d);
    let mut paths: Vec<Path> = Vec::new();
    let mut cur: Vec<Point> = Vec::new();
    let (mut pos, mut start) = (Point::new(0.0, 0.0), Point::new(0.0, 0.0));
    let mut total = 0usize;
    let mut cmd = 0u8;
    let (mut last_cubic, mut last_quad): (Option<Point>, Option<Point>) = (None, None);

    fn flush(paths: &mut Vec<Path>, cur: &mut Vec<Point>, closed: bool) {
        if cur.len() > 1 || (closed && !cur.is_empty()) {
            paths.push(Path {
                points: std::mem::take(cur),
                closed,
            });
        } else {
            cur.clear();
        }
    }

    while let Some(c) = sc.peek() {
        if c.is_ascii_alphabetic() {
            if cmd == 0 && !matches!(c, b'M' | b'm') {
                return Err(ImportError::Malformed(
                    "path data must start with a moveto".into(),
                ));
            }
            cmd = c;
            sc.i += 1;
        } else if cmd == 0 {
            return Err(ImportError::Malformed(
                "path data must start with a command".into(),
            ));
        } else if cmd == b'M' {
            cmd = b'L';
        } else if cmd == b'm' {
            cmd = b'l';
        } else if matches!(cmd, b'Z' | b'z') {
            return Err(ImportError::Malformed("number after closepath".into()));
        }
        let rel = cmd.is_ascii_lowercase();
        let base = if rel { pos } else { Point::new(0.0, 0.0) };
        let (prev_cubic, prev_quad) = (last_cubic.take(), last_quad.take());
        match cmd.to_ascii_uppercase() {
            b'M' | b'L' => {
                let p = Point::new(base.x + sc.need()?, base.y + sc.need()?);
                if cmd.eq_ignore_ascii_case(&b'M') {
                    flush(&mut paths, &mut cur, false);
                    start = p;
                }
                cur.push(p);
                pos = p;
            }
            b'H' => {
                pos = Point::new(base.x + sc.need()?, pos.y);
                cur.push(pos);
            }
            b'V' => {
                pos = Point::new(pos.x, base.y + sc.need()?);
                cur.push(pos);
            }
            b'C' => {
                let c1 = Point::new(base.x + sc.need()?, base.y + sc.need()?);
                let c2 = Point::new(base.x + sc.need()?, base.y + sc.need()?);
                let end = Point::new(base.x + sc.need()?, base.y + sc.need()?);
                cubic(&mut cur, pos, c1, c2, end, tol);
                last_cubic = Some(c2);
                pos = end;
            }
            b'S' => {
                let c1 = reflect(prev_cubic, pos);
                let c2 = Point::new(base.x + sc.need()?, base.y + sc.need()?);
                let end = Point::new(base.x + sc.need()?, base.y + sc.need()?);
                cubic(&mut cur, pos, c1, c2, end, tol);
                last_cubic = Some(c2);
                pos = end;
            }
            b'Q' => {
                let c = Point::new(base.x + sc.need()?, base.y + sc.need()?);
                let end = Point::new(base.x + sc.need()?, base.y + sc.need()?);
                quad(&mut cur, pos, c, end, tol);
                last_quad = Some(c);
                pos = end;
            }
            b'T' => {
                let c = reflect(prev_quad, pos);
                let end = Point::new(base.x + sc.need()?, base.y + sc.need()?);
                quad(&mut cur, pos, c, end, tol);
                last_quad = Some(c);
                pos = end;
            }
            b'A' => {
                let (rx, ry, phi) = (sc.need()?, sc.need()?, sc.need()?);
                let (large, sweep) = (sc.flag()?, sc.flag()?);
                let end = Point::new(base.x + sc.need()?, base.y + sc.need()?);
                arc(&mut cur, pos, (rx, ry), phi, (large, sweep), end, tol);
                pos = end;
            }
            b'Z' => {
                flush(&mut paths, &mut cur, true);
                pos = start;
                cur.push(start);
            }
            other => {
                return Err(ImportError::Unsupported(format!(
                    "path command '{}'",
                    other as char
                )))
            }
        }
        total += 1;
        if total > MAX_POINTS {
            return Err(ImportError::TooManyPoints);
        }
        if paths.iter().map(|p| p.points.len()).sum::<usize>() + cur.len() > MAX_POINTS {
            return Err(ImportError::TooManyPoints);
        }
    }
    // After a closepath the pen sits on the start point alone; that is not a path.
    if cur.len() > 1 {
        flush(&mut paths, &mut cur, false);
    }
    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_is_placed_at_origin_y_up() {
        let p =
            mm(r#"<svg><rect x="10" y="20" width="30" height="40"/></svg>"#).unwrap_or_default();
        assert_eq!(p.len(), 1);
        assert!(p[0].closed);
        assert_eq!(p[0].points[0], Point::new(0.0, 40.0));
        assert_eq!(p[0].points[2], Point::new(30.0, 0.0));
    }

    #[test]
    fn path_commands_and_closepath() {
        let p = mm(r#"<path d="M0 0 L10 0 v10 h-10 z"/>"#).unwrap_or_default();
        assert_eq!(p.len(), 1);
        assert!(p[0].closed);
        assert_eq!(p[0].points.len(), 4);
    }

    #[test]
    fn two_subpaths() {
        let p = mm(r#"<path d="M0,0 5,0 M10,10 15,10"/>"#).unwrap_or_default();
        assert_eq!(p.len(), 2);
    }

    #[test]
    fn hostile_input_is_an_error() {
        for bad in [
            r#"<path d="M0 0 A5 5 0 2 1 10 10"/>"#,
            r#"<path d="M0 0 A5 5 0 1"/>"#,
            r#"<path d="M1e999 0 L1 1"/>"#,
            r#"<path d="L1 1"/>"#,
            r#"<path d="M0 0 L5"/>"#,
            r#"<rect width="NaN" height="1"/>"#,
            r#"<rect transform="rotate(" width="1" height="1"/>"#,
            r#"<rect transform="bogus(1)" width="1" height="1"/>"#,
            r#"<rect transform="scale(1e308) scale(1e308)" width="1" height="1"/>"#,
            r#"<rect rx="-2" width="1" height="1"/>"#,
            "<path d=\"M0 0",
            "<!-- open",
        ] {
            assert!(mm(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn rounded_rect_keeps_its_bounds_and_clamps_radii() {
        let p = mm(r#"<rect x="1" y="2" width="20" height="10" rx="3"/>"#).unwrap_or_default();
        let b = geom2d::bounds(&p);
        assert!(p.len() == 1 && p[0].closed && p[0].points.len() > 8);
        assert!(b.is_some_and(
            |(lo, hi)| (hi.x - lo.x - 20.0).abs() < 1e-9 && (hi.y - lo.y - 10.0).abs() < 1e-9
        ));
        // Radii larger than half the side are clamped, not rejected.
        assert!(mm(r#"<rect width="4" height="2" rx="50"/>"#).is_ok());
    }

    #[test]
    fn viewbox_and_size_give_millimetres() {
        // A4 in Inkscape style: 1 user unit = 1 mm.
        let a = mm(
            r#"<svg width="210mm" height="297mm" viewBox="0 0 210 297"><rect width="10" height="20"/></svg>"#,
        )
        .unwrap_or_default();
        assert!(close(a[0].points[2], Point::new(10.0, 0.0)));
        // 96 user units across 1 inch = 25.4 mm.
        let b = mm(
            r#"<svg width="1in" height="1in" viewBox="0 0 96 96"><rect width="96" height="48"/></svg>"#,
        )
        .unwrap_or_default();
        assert!(close(b[0].points[2], Point::new(25.4, 0.0)));
    }

    #[test]
    fn size_without_viewbox_means_pixels() {
        let p = parse_svg(r#"<svg width="100" height="100"><rect width="96" height="96"/></svg>"#)
            .unwrap_or_default();
        assert!(close(p[0].points[2], Point::new(25.4, 0.0)));
    }

    fn info(svg: &str, dpi: f64) -> SvgInfo {
        let options = ImportOptions {
            dpi,
            ..ImportOptions::default()
        };
        parse_svg_with(svg, &options)
            .map(|(_, i)| i)
            .unwrap_or(SvgInfo {
                width_mm: f64::NAN,
                height_mm: f64::NAN,
                needs_dpi: false,
            })
    }

    #[test]
    fn pixels_and_missing_sizes_follow_the_dpi() {
        // Physical size but no viewBox: the content is still in pixels.
        let no_box = r#"<svg width="210mm" height="297mm"><rect width="96" height="96"/></svg>"#;
        assert!(info(no_box, 96.0).needs_dpi);
        let svg = r#"<svg><rect width="96" height="48"/></svg>"#;
        let at96 = info(svg, 96.0);
        assert!((at96.width_mm - 25.4).abs() < 1e-9 && at96.needs_dpi);
        // The same file at 72 dpi (Illustrator) is a third larger.
        let at72 = info(svg, 72.0);
        assert!((at72.width_mm - 96.0 * 25.4 / 72.0).abs() < 1e-9);
        assert!((at72.height_mm - 48.0 * 25.4 / 72.0).abs() < 1e-9);
        let px = r#"<svg width="100px" height="50px" viewBox="0 0 100 50"><rect width="100" height="50"/></svg>"#;
        assert!(info(px, 96.0).needs_dpi);
    }

    #[test]
    fn physical_sizes_are_exact_and_ignore_the_dpi() {
        let svg = r#"<svg width="210mm" height="297mm" viewBox="0 0 210 297"><rect width="210" height="297"/></svg>"#;
        for dpi in [72.0, 96.0, 300.0] {
            let i = info(svg, dpi);
            assert!(!i.needs_dpi);
            assert!((i.width_mm - 210.0).abs() < 1e-9 && (i.height_mm - 297.0).abs() < 1e-9);
        }
        let pt = r#"<svg width="72pt" height="36pt" viewBox="0 0 72 36"><rect width="72" height="36"/></svg>"#;
        assert!((info(pt, 96.0).width_mm - 25.4).abs() < 1e-9 && !info(pt, 96.0).needs_dpi);
    }

    #[test]
    fn bad_options_are_errors() {
        for dpi in [0.0, -96.0, f64::NAN, 1e9] {
            let o = ImportOptions {
                dpi,
                ..ImportOptions::default()
            };
            assert!(parse_svg_with("<svg/>", &o).is_err());
        }
        let o = ImportOptions {
            tolerance_mm: 0.0,
            ..ImportOptions::default()
        };
        assert!(parse_svg_with("<svg/>", &o).is_err());
    }

    /// Largest distance of a flattened circle's points from the true radius.
    fn circle_error(radius_mm: f64, tolerance_mm: f64) -> f64 {
        let svg = format!(
            r#"<svg width="1000mm" height="1000mm" viewBox="0 0 1000 1000"><circle cx="500" cy="500" r="{radius_mm}"/></svg>"#
        );
        let o = ImportOptions {
            tolerance_mm,
            ..ImportOptions::default()
        };
        let Ok((paths, _)) = parse_svg_with(&svg, &o) else {
            return f64::INFINITY;
        };
        let pts = &paths[0].points;
        let c = Point::new(radius_mm, radius_mm);
        // Chord midpoints are the worst places.
        pts.iter()
            .zip(pts.iter().cycle().skip(1))
            .map(|(a, b)| {
                let mid = Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
                (radius_mm - mid.distance(c)).abs()
            })
            .fold(0.0, f64::max)
    }

    #[test]
    fn curves_stay_within_the_tolerance() {
        for (r, tol) in [(1.0, 0.005), (100.0, 0.005), (400.0, 0.001), (50.0, 0.1)] {
            let err = circle_error(r, tol);
            assert!(err <= tol * 1.001, "r={r} tol={tol} err={err}");
        }
    }

    #[test]
    fn bezier_stays_within_the_tolerance() {
        // Compare against a very fine flattening of the same curve.
        let d = r#"<svg width="200mm" height="200mm" viewBox="0 0 200 200"><path d="M0 0 C0 150 200 150 200 0"/></svg>"#;
        let at = |tolerance_mm| {
            let o = ImportOptions {
                tolerance_mm,
                ..ImportOptions::default()
            };
            parse_svg_with(d, &o).map(|(p, _)| p).unwrap_or_default()
        };
        let (coarse, fine) = (at(0.005), at(0.00001));
        let dist = |p: Point| {
            fine[0]
                .points
                .windows(2)
                .map(|w| {
                    let (a, b) = (w[0], w[1]);
                    let (dx, dy) = (b.x - a.x, b.y - a.y);
                    let l2 = dx * dx + dy * dy;
                    let t = if l2 == 0.0 {
                        0.0
                    } else {
                        (((p.x - a.x) * dx + (p.y - a.y) * dy) / l2).clamp(0.0, 1.0)
                    };
                    p.distance(Point::new(a.x + t * dx, a.y + t * dy))
                })
                .fold(f64::INFINITY, f64::min)
        };
        let worst = coarse[0]
            .points
            .windows(2)
            .map(|w| dist(Point::new((w[0].x + w[1].x) / 2.0, (w[0].y + w[1].y) / 2.0)))
            .fold(0.0, f64::max);
        assert!(worst <= 0.0051, "{worst}");
    }

    #[test]
    fn scaled_groups_flatten_finer() {
        let big = r#"<svg width="10mm" height="10mm" viewBox="0 0 10 10"><g transform="scale(10)"><circle cx="0.5" cy="0.5" r="0.4"/></g></svg>"#;
        let small = r#"<svg width="10mm" height="10mm" viewBox="0 0 10 10"><circle cx="5" cy="5" r="4"/></svg>"#;
        let n = |s: &str| parse_svg(s).map(|p| p[0].points.len()).unwrap_or(0);
        assert!(n(big) <= n(small) + 1 && n(small) <= n(big) + 1);
    }

    #[test]
    fn no_size_means_pixels_and_percent_is_no_size() {
        let p =
            parse_svg(r#"<svg width="100%" height="100%"><rect width="96" height="96"/></svg>"#)
                .unwrap_or_default();
        assert!(close(p[0].points[2], Point::new(25.4, 0.0)));
    }

    #[test]
    fn unit_lengths_on_shapes() {
        let p = mm(r#"<svg><line x1="0" y1="0" x2="2cm" y2="0"/></svg>"#).unwrap_or_default();
        assert!((p[0].length() - 20.0).abs() < 1e-9);
    }

    #[test]
    fn bad_sizes_are_errors() {
        for bad in [
            r#"<svg width="-5mm" height="5mm"/>"#,
            r#"<svg width="10furlong"/>"#,
            r#"<svg viewBox="0 0 0 10"/>"#,
            r#"<svg viewBox="0 0 10"/>"#,
            r#"<svg width="1e-300mm" viewBox="0 0 1e300 1"/>"#,
            r#"<svg><rect width="1em" height="1"/></svg>"#,
        ] {
            assert!(mm(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn deep_nesting_is_rejected() {
        let deep = "<g>".repeat(MAX_DEPTH + 1);
        assert!(mm(&deep).is_err());
    }

    /// One user unit is one millimetre (25.4 dpi), so the numbers in a test are mm.
    fn mm(text: &str) -> Result<Vec<Path>, ImportError> {
        let options = ImportOptions {
            dpi: 25.4,
            ..ImportOptions::default()
        };
        parse_svg_with(text, &options).map(|(paths, _)| paths)
    }

    fn close(a: Point, b: Point) -> bool {
        a.distance(b) < 1e-6
    }

    #[test]
    fn group_transforms_compose() {
        let svg = r#"<g transform="translate(10 0)"><g transform="scale(2)">
            <line x1="0" y1="0" x2="5" y2="0"/></g></g>"#;
        let p = mm(svg).unwrap_or_default();
        assert_eq!(p.len(), 1);
        let len = p[0].length();
        assert!((len - 10.0).abs() < 1e-9);
    }

    #[test]
    fn transform_after_a_closed_group_no_longer_applies() {
        let svg = r#"<g transform="translate(100 0)"><line x1="0" y1="0" x2="1" y2="0"/></g>
            <line x1="0" y1="0" x2="1" y2="0"/>"#;
        let p = mm(svg).unwrap_or_default();
        let (lo, hi) = bounds(&p).unwrap_or((Point::new(0.0, 0.0), Point::new(0.0, 0.0)));
        assert!((hi.x - lo.x - 101.0).abs() < 1e-9);
    }

    #[test]
    fn rotate_about_a_centre() {
        let svg = r#"<line transform="rotate(90 5 5)" x1="0" y1="5" x2="10" y2="5"/>"#;
        let p = mm(svg).unwrap_or_default();
        let (lo, hi) = bounds(&p).unwrap_or((Point::new(0.0, 0.0), Point::new(0.0, 0.0)));
        assert!(close(
            Point::new(hi.x - lo.x, hi.y - lo.y),
            Point::new(0.0, 10.0)
        ));
    }

    #[test]
    fn defs_are_not_drawn() {
        let svg = r#"<defs><rect width="5" height="5"/></defs><rect width="1" height="1"/>"#;
        let p = mm(svg).unwrap_or_default();
        assert_eq!(p.len(), 1);
    }

    #[test]
    fn half_circle_arc_has_the_right_extent() {
        let p = mm(r#"<path d="M0 0 A5 5 0 0 1 10 0"/>"#).unwrap_or_default();
        let (lo, hi) = bounds(&p).unwrap_or((Point::new(0.0, 0.0), Point::new(0.0, 0.0)));
        assert!((hi.x - lo.x - 10.0).abs() < 1e-6);
        assert!((hi.y - lo.y - 5.0).abs() < 1e-6);
    }

    #[test]
    fn compact_arc_flags_and_too_small_radius() {
        // Flags written without separators; radius is scaled up to reach the end point.
        let p = mm(r#"<path d="M0 0a1 1 0 00 10 0"/>"#).unwrap_or_default();
        assert_eq!(p.len(), 1);
        let last = p[0].points.last().copied().unwrap_or(Point::new(0.0, 0.0));
        let first = p[0].points.first().copied().unwrap_or(Point::new(0.0, 0.0));
        assert!(((last.x - first.x).abs() - 10.0).abs() < 1e-6);
    }

    #[test]
    fn quadratic_and_smooth_curves() {
        let p = mm(r#"<path d="M0 0 Q5 10 10 0 T20 0 M0 0 C1 1 2 1 3 0 S5 -1 6 0"/>"#)
            .unwrap_or_default();
        assert_eq!(p.len(), 2);
        // Two mirrored quadratics flatten into the same number of segments.
        assert!(p[0].points.len() > 3 && p[0].points.len() % 2 == 1);
    }

    #[test]
    fn oversized_input_is_rejected() {
        let big = " ".repeat(MAX_INPUT_BYTES + 1);
        assert_eq!(mm(&big), Err(ImportError::TooLarge));
    }

    #[test]
    fn empty_input_is_empty() {
        assert_eq!(mm(""), Ok(vec![]));
    }
}
