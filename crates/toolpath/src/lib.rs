//! L1: toolpaths. Turns paths into ordered rapid and burn moves.

mod raster;
pub use raster::{contrast, floyd_steinberg, raster, rotate_bitmap, threshold, Overscan};

use geom2d::{Path, Point};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    /// Travel with the laser off.
    Rapid(Point),
    /// Move with the laser on.
    Burn(Point),
    /// Move with the laser on at a fraction (0..=1) of the operation's power.
    Shade(Point, f64),
}

/// Cut moves for `passes` passes over every path. Path order and direction are
/// chosen to shorten travel (nearest neighbour; a closed path may start at any
/// vertex, an open one may be reversed), starting from where the laser stands, `start`; what is
/// burned does not change.
pub fn cut(paths: &[Path], passes: u32, start: Point) -> Vec<Move> {
    let mut remaining: Vec<Path> = paths
        .iter()
        .filter(|p| p.points.len() > 1)
        .cloned()
        .collect();
    let mut moves = Vec::new();
    let mut pen = start;
    while !remaining.is_empty() {
        let mut best = (f64::INFINITY, 0usize, 0usize, false);
        for (i, p) in remaining.iter().enumerate() {
            if p.closed {
                for (j, q) in p.points.iter().enumerate() {
                    let d = pen.distance(*q);
                    if d < best.0 {
                        best = (d, i, j, false);
                    }
                }
            } else if let (Some(first), Some(last)) = (p.points.first(), p.points.last()) {
                let (df, dl) = (pen.distance(*first), pen.distance(*last));
                if df < best.0 {
                    best = (df, i, 0, false);
                }
                if dl < best.0 {
                    best = (dl, i, 0, true);
                }
            }
        }
        let (_, i, start, reverse) = best;
        let mut path = remaining.swap_remove(i);
        if path.closed {
            path.points.rotate_left(start);
        } else if reverse {
            path.points.reverse();
        }
        let pts = path.drawn_points();
        let Some(first) = pts.first().copied() else {
            continue;
        };
        for _ in 0..passes {
            moves.push(Move::Rapid(first));
            moves.extend(pts.iter().skip(1).map(|p| Move::Burn(*p)));
        }
        pen = pts.last().copied().unwrap_or(first);
    }
    moves
}

/// Why a fill could not be built.
#[derive(Debug, PartialEq)]
pub enum FillError {
    BadSpacing,
    BadAngle,
    TooManyLines,
    BadSize,
}

impl std::fmt::Display for FillError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadSpacing => write!(f, "line spacing must be a positive number"),
            Self::BadAngle => write!(f, "hatch angle must be a finite number"),
            Self::BadSize => write!(f, "image width and position must be finite, width positive"),
            Self::TooManyLines => write!(
                f,
                "the fill would need too many lines; increase the spacing"
            ),
        }
    }
}

impl std::error::Error for FillError {}

const MAX_FILL_LINES: f64 = 200_000.0;

/// Hatch fill of every closed path with the even-odd rule. Lines are `spacing_mm`
/// apart at `angle_deg`; with `bidirectional` every second line runs backwards.
/// Open paths are not areas and are skipped.
pub fn fill(
    paths: &[Path],
    spacing_mm: f64,
    angle_deg: f64,
    bidirectional: bool,
) -> Result<Vec<Move>, FillError> {
    if !spacing_mm.is_finite() || spacing_mm <= 0.0 {
        return Err(FillError::BadSpacing);
    }
    if !angle_deg.is_finite() {
        return Err(FillError::BadAngle);
    }
    let (sin, cos) = angle_deg.to_radians().sin_cos();
    // Rotate by -angle so hatch lines become horizontal.
    let rot = |p: Point| Point::new(p.x * cos + p.y * sin, -p.x * sin + p.y * cos);
    let unrot = |p: Point| Point::new(p.x * cos - p.y * sin, p.x * sin + p.y * cos);
    let polys: Vec<Vec<Point>> = paths
        .iter()
        .filter(|p| p.closed && p.points.len() > 2)
        .map(|p| p.points.iter().copied().map(rot).collect())
        .collect();
    let Some((lo, hi)) = bounds_of(&polys) else {
        return Ok(Vec::new());
    };
    if (hi.y - lo.y) / spacing_mm > MAX_FILL_LINES {
        return Err(FillError::TooManyLines);
    }
    let mut moves = Vec::new();
    let mut k = 0usize;
    let mut y = lo.y + spacing_mm / 2.0;
    while y < hi.y {
        let mut xs = Vec::new();
        for poly in &polys {
            for (i, a) in poly.iter().enumerate() {
                let b = poly[(i + 1) % poly.len()];
                // Half-open rule: a vertex on the line counts for exactly one edge.
                if (a.y <= y) != (b.y <= y) {
                    xs.push(a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x));
                }
            }
        }
        xs.sort_by(f64::total_cmp);
        let backwards = bidirectional && k % 2 == 1;
        let mut segs: Vec<(f64, f64)> = Vec::new();
        let mut it = xs.into_iter();
        while let (Some(a), Some(b)) = (it.next(), it.next()) {
            segs.push((a, b));
        }
        if backwards {
            segs.reverse();
        }
        for (x0, x1) in segs {
            let (from, to) = if backwards { (x1, x0) } else { (x0, x1) };
            moves.push(Move::Rapid(unrot(Point::new(from, y))));
            moves.push(Move::Burn(unrot(Point::new(to, y))));
        }
        k += 1;
        y = lo.y + spacing_mm / 2.0 + k as f64 * spacing_mm;
    }
    Ok(moves)
}

fn bounds_of(polys: &[Vec<Point>]) -> Option<(Point, Point)> {
    let mut it = polys.iter().flatten();
    let first = *it.next()?;
    let (mut lo, mut hi) = (first, first);
    for p in it {
        lo = Point::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Point::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    Some((lo, hi))
}

/// Time in seconds for the moves at `feed_mm_min` (burn) and `rapid_mm_min` (travel), starting
/// at `start`.
pub fn estimate_seconds(moves: &[Move], feed_mm_min: f64, rapid_mm_min: f64, start: Point) -> f64 {
    let mut pen = start;
    let mut secs = 0.0;
    for m in moves {
        let (to, speed) = match m {
            Move::Rapid(p) => (*p, rapid_mm_min),
            Move::Burn(p) | Move::Shade(p, _) => (*p, feed_mm_min),
        };
        if speed > 0.0 {
            secs += pen.distance(to) / speed * 60.0;
        }
        pen = to;
    }
    secs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(a: (f64, f64), b: (f64, f64)) -> Path {
        Path::open(vec![Point::new(a.0, a.1), Point::new(b.0, b.1)])
    }

    #[test]
    fn nearest_path_goes_first_and_may_be_reversed() {
        let m = cut(
            &[line((50.0, 0.0), (60.0, 0.0)), line((5.0, 0.0), (1.0, 0.0))],
            1,
            O,
        );
        assert_eq!(m[0], Move::Rapid(Point::new(1.0, 0.0)));
        assert_eq!(m[1], Move::Burn(Point::new(5.0, 0.0)));
    }

    #[test]
    fn the_path_nearest_the_start_goes_first() {
        let paths = [
            line((0.0, 0.0), (1.0, 0.0)),
            line((99.0, 50.0), (100.0, 50.0)),
        ];
        let m = cut(&paths, 1, Point::new(100.0, 50.0));
        assert_eq!(m[0], Move::Rapid(Point::new(100.0, 50.0)));
        assert_eq!(m[2], Move::Rapid(Point::new(1.0, 0.0)));
    }

    const O: Point = Point { x: 0.0, y: 0.0 };

    #[test]
    fn every_pass_repeats_the_path() {
        let m = cut(&[line((0.0, 0.0), (1.0, 0.0))], 3, O);
        assert_eq!(m.len(), 6);
    }

    #[test]
    fn closed_path_ends_where_it_started() {
        let sq = Path::closed(vec![
            Point::new(0.0, 0.0),
            Point::new(1.0, 0.0),
            Point::new(1.0, 1.0),
            Point::new(0.0, 1.0),
        ]);
        let m = cut(&[sq], 1, O);
        assert_eq!(m.len(), 5);
        assert_eq!(m.last(), Some(&Move::Burn(Point::new(0.0, 0.0))));
    }

    #[test]
    fn degenerate_paths_are_skipped() {
        assert!(cut(
            &[Path::default(), Path::open(vec![Point::new(1.0, 1.0)])],
            1,
            O
        )
        .is_empty());
    }

    #[test]
    fn square_fill_covers_every_line() {
        let sq = Path::closed(vec![
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(10.0, 10.0),
            Point::new(0.0, 10.0),
        ]);
        let m = fill(&[sq], 1.0, 0.0, false).unwrap_or_default();
        assert_eq!(m.len(), 20);
        assert_eq!(m[0], Move::Rapid(Point::new(0.0, 0.5)));
        assert_eq!(m[1], Move::Burn(Point::new(10.0, 0.5)));
    }

    #[test]
    fn bidirectional_alternates_direction() {
        let sq = Path::closed(vec![
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(10.0, 10.0),
            Point::new(0.0, 10.0),
        ]);
        let m = fill(&[sq], 5.0, 0.0, true).unwrap_or_default();
        assert_eq!(m[2], Move::Rapid(Point::new(10.0, 7.5)));
        assert_eq!(m[3], Move::Burn(Point::new(0.0, 7.5)));
    }

    #[test]
    fn hole_is_left_unburnt_by_even_odd() {
        let outer = Path::closed(vec![
            Point::new(0.0, 0.0),
            Point::new(10.0, 0.0),
            Point::new(10.0, 10.0),
            Point::new(0.0, 10.0),
        ]);
        let hole = Path::closed(vec![
            Point::new(4.0, 4.0),
            Point::new(6.0, 4.0),
            Point::new(6.0, 6.0),
            Point::new(4.0, 6.0),
        ]);
        let m = fill(&[outer, hole], 1.0, 0.0, false).unwrap_or_default();
        // The two middle lines (y 4.5 and 5.5) are split in two segments each.
        assert_eq!(m.len(), 20 + 4);
    }

    #[test]
    fn bad_fill_parameters_are_errors() {
        let sq = Path::closed(vec![
            Point::new(0.0, 0.0),
            Point::new(1.0, 0.0),
            Point::new(1.0, 1.0),
        ]);
        assert_eq!(
            fill(std::slice::from_ref(&sq), 0.0, 0.0, false),
            Err(FillError::BadSpacing)
        );
        assert_eq!(
            fill(std::slice::from_ref(&sq), f64::NAN, 0.0, false),
            Err(FillError::BadSpacing)
        );
        assert_eq!(
            fill(std::slice::from_ref(&sq), 1.0, f64::NAN, false),
            Err(FillError::BadAngle)
        );
        let big = Path::closed(vec![
            Point::new(0.0, 0.0),
            Point::new(1e9, 0.0),
            Point::new(1e9, 1e9),
        ]);
        assert_eq!(
            fill(&[big], 0.001, 0.0, false),
            Err(FillError::TooManyLines)
        );
    }

    #[test]
    fn open_paths_are_not_filled() {
        let open = Path::open(vec![
            Point::new(0.0, 0.0),
            Point::new(5.0, 5.0),
            Point::new(0.0, 5.0),
        ]);
        assert_eq!(fill(&[open], 1.0, 0.0, false), Ok(vec![]));
    }

    #[test]
    fn estimate_burn_time() {
        let m = [Move::Burn(Point::new(60.0, 0.0))];
        assert!((estimate_seconds(&m, 60.0, 1000.0, O) - 60.0).abs() < 1e-9);
        let back = estimate_seconds(&m, 60.0, 1000.0, Point::new(60.0, 0.0));
        assert!(back.abs() < 1e-9, "no way to go from the start: {back}");
    }
}
