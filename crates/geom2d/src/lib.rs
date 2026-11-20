//! L0: 2D points, paths and their measures.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn distance(self, other: Point) -> f64 {
        (self.x - other.x).hypot(self.y - other.y)
    }
}

/// A polyline; `closed` means the last point connects back to the first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    pub points: Vec<Point>,
    pub closed: bool,
}

impl Path {
    pub fn open(points: Vec<Point>) -> Self {
        Self {
            points,
            closed: false,
        }
    }

    pub fn closed(points: Vec<Point>) -> Self {
        Self {
            points,
            closed: true,
        }
    }

    /// The points in drawing order, repeating the first point at the end of a closed path.
    pub fn drawn_points(&self) -> Vec<Point> {
        let mut pts = self.points.clone();
        if self.closed {
            if let Some(first) = self.points.first() {
                pts.push(*first);
            }
        }
        pts
    }

    pub fn length(&self) -> f64 {
        self.drawn_points()
            .windows(2)
            .map(|w| w[0].distance(w[1]))
            .sum()
    }
}

/// A grayscale image, row by row from the top; 0 is black, 255 is white.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bitmap {
    width: usize,
    height: usize,
    pixels: Vec<u8>,
}

impl Bitmap {
    /// `None` if a side is zero or the pixel count does not match.
    pub fn new(width: usize, height: usize, pixels: Vec<u8>) -> Option<Self> {
        let count = width.checked_mul(height)?;
        (count > 0 && pixels.len() == count).then_some(Self {
            width,
            height,
            pixels,
        })
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    /// One row; empty if `y` is out of range.
    pub fn row(&self, y: usize) -> &[u8] {
        self.pixels
            .get(y * self.width..(y + 1) * self.width)
            .unwrap_or_default()
    }
}

/// Axis-aligned bounds of all points: (min, max).
pub fn bounds(paths: &[Path]) -> Option<(Point, Point)> {
    let mut it = paths.iter().flat_map(|p| p.points.iter());
    let first = *it.next()?;
    let (mut lo, mut hi) = (first, first);
    for p in it {
        lo = Point::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Point::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    Some((lo, hi))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bitmap_rejects_wrong_sizes() {
        assert!(Bitmap::new(2, 2, vec![0; 4]).is_some());
        assert!(Bitmap::new(2, 2, vec![0; 3]).is_none());
        assert!(Bitmap::new(0, 2, vec![]).is_none());
        assert!(Bitmap::new(usize::MAX, 2, vec![]).is_none());
    }

    #[test]
    fn length_of_a_single_segment() {
        let p = Path::open(vec![Point::new(0.0, 0.0), Point::new(3.0, 4.0)]);
        assert!((p.length() - 5.0).abs() < 1e-12);
    }

    #[test]
    fn closed_path_includes_the_closing_segment() {
        let p = Path::closed(vec![
            Point::new(0.0, 0.0),
            Point::new(2.0, 0.0),
            Point::new(2.0, 2.0),
        ]);
        assert!((p.length() - (4.0 + 8f64.sqrt())).abs() < 1e-12);
    }

    #[test]
    fn bounds_of_nothing_is_none() {
        assert!(bounds(&[]).is_none());
        assert!(bounds(&[Path::default()]).is_none());
    }
}
