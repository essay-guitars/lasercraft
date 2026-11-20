//! Raster engraving: binarise a bitmap and turn dark pixels into scanline runs.

use crate::{FillError, Move};
use geom2d::{Bitmap, Point};

const MAX_RASTER_LINES: f64 = 200_000.0;
const MAX_RASTER_MOVES: usize = 5_000_000;

/// The image turned counter-clockwise by `degrees` about its centre, onto a canvas just large enough
/// for the turned image, with the same pixel size; what is outside the image is white. `None` if the
/// result would exceed `max_pixels`.
pub fn rotate_bitmap(bitmap: &Bitmap, degrees: f64, max_pixels: usize) -> Option<Bitmap> {
    let (w, h) = (bitmap.width() as f64, bitmap.height() as f64);
    let (sin, cos) = degrees.to_radians().sin_cos();
    let ow = (w * cos.abs() + h * sin.abs() - 1e-6).ceil().max(1.0);
    let oh = (w * sin.abs() + h * cos.abs() - 1e-6).ceil().max(1.0);
    if ow * oh > max_pixels as f64 || ow.is_nan() || oh.is_nan() {
        return None;
    }
    let (ow, oh) = (ow as usize, oh as usize);
    let mut pixels = vec![255u8; ow * oh];
    for j in 0..oh {
        let dy = oh as f64 / 2.0 - (j as f64 + 0.5);
        for i in 0..ow {
            let dx = (i as f64 + 0.5) - ow as f64 / 2.0;
            let u = dx * cos + dy * sin;
            let v = -dx * sin + dy * cos;
            let (col, row) = (u + w / 2.0, h / 2.0 - v);
            if col >= 0.0 && row >= 0.0 && col < w && row < h {
                if let (Some(src), Some(out)) = (
                    bitmap.row(row as usize).get(col as usize),
                    pixels.get_mut(j * ow + i),
                ) {
                    *out = *src;
                }
            }
        }
    }
    Bitmap::new(ow, oh, pixels)
}

/// Pixels darker than `level` become black (0), the rest white (255).
pub fn threshold(bitmap: &Bitmap, level: u8) -> Bitmap {
    let pixels = bitmap
        .pixels()
        .iter()
        .map(|&v| if v < level { 0 } else { 255 })
        .collect();
    Bitmap::new(bitmap.width(), bitmap.height(), pixels).unwrap_or_else(|| bitmap.clone())
}

/// Stretches (positive) or flattens (negative) the tones around mid-grey, then lightens (positive)
/// or darkens (negative) them; both are -100..=100 percent.
pub fn contrast(bitmap: &Bitmap, percent: f64, brightness: f64) -> Bitmap {
    let shift = brightness.clamp(-100.0, 100.0) * 2.55;
    let c = (percent.clamp(-100.0, 100.0) * 2.55).min(254.0);
    let factor = 259.0 * (c + 255.0) / (255.0 * (259.0 - c));
    let pixels = bitmap
        .pixels()
        .iter()
        .map(|&v| {
            (factor * (f64::from(v) - 128.0) + 128.0 + shift)
                .round()
                .clamp(0.0, 255.0) as u8
        })
        .collect();
    Bitmap::new(bitmap.width(), bitmap.height(), pixels).unwrap_or_else(|| bitmap.clone())
}

/// Error-diffusion dithering to black and white (Floyd-Steinberg, left to right).
pub fn floyd_steinberg(bitmap: &Bitmap) -> Bitmap {
    let (w, h) = (bitmap.width(), bitmap.height());
    let mut work: Vec<i32> = bitmap.pixels().iter().map(|&v| i32::from(v)).collect();
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let old = work.get(i).copied().unwrap_or(255);
            let new = if old < 128 { 0 } else { 255 };
            let err = old - new;
            if let Some(v) = work.get_mut(i) {
                *v = new;
            }
            let mut spread = |dx: isize, dy: usize, num: i32| {
                let nx = x.checked_add_signed(dx);
                if let (Some(nx), true) = (nx, y + dy < h) {
                    if nx < w {
                        if let Some(v) = work.get_mut((y + dy) * w + nx) {
                            *v += err * num / 16;
                        }
                    }
                }
            };
            spread(1, 0, 7);
            spread(-1, 1, 3);
            spread(0, 1, 5);
            spread(1, 1, 1);
        }
    }
    let pixels = work
        .iter()
        .map(|&v| if v < 128 { 0 } else { 255 })
        .collect();
    Bitmap::new(w, h, pixels).unwrap_or_else(|| bitmap.clone())
}

/// Laser-off lead-in and lead-out beyond each line's first and last burn, so the
/// head is at full speed while it burns. Leads stop at `min_x`/`max_x`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overscan {
    pub mm: f64,
    pub min_x: f64,
    pub max_x: f64,
}

/// Scanline raster. Darkness is quantised to `levels` steps (1 = burn black only);
/// neighbouring pixels of the same step form one run, burned at that step's share
/// of the power. The image is `width_mm` wide with its lower-left corner at
/// `origin`; lines run along x, `spacing_mm` apart. With `bidirectional` every
/// second line runs backwards. `overscan` adds the lead-in/out described there.
pub fn raster(
    bitmap: &Bitmap,
    origin: Point,
    width_mm: f64,
    spacing_mm: f64,
    bidirectional: bool,
    levels: u32,
    overscan: Option<Overscan>,
) -> Result<Vec<Move>, FillError> {
    if !spacing_mm.is_finite() || spacing_mm <= 0.0 {
        return Err(FillError::BadSpacing);
    }
    if !width_mm.is_finite() || width_mm <= 0.0 || !origin.x.is_finite() || !origin.y.is_finite() {
        return Err(FillError::BadSize);
    }
    if !(1..=255).contains(&levels) {
        return Err(FillError::BadSize);
    }
    if overscan.is_some_and(|o| !o.mm.is_finite() || o.mm < 0.0 || o.min_x > o.max_x) {
        return Err(FillError::BadSize);
    }
    let (w, h) = (bitmap.width(), bitmap.height());
    let pixel = width_mm / w as f64;
    let height_mm = pixel * h as f64;
    let lines = (height_mm / spacing_mm).ceil();
    if !lines.is_finite() || lines > MAX_RASTER_LINES {
        return Err(FillError::TooManyLines);
    }
    let mut moves = Vec::new();
    for j in 0..lines as usize {
        let t = ((j as f64 + 0.5) * spacing_mm).min(height_mm);
        let row = bitmap.row(((t / pixel) as usize).min(h - 1));
        let y = origin.y + height_mm - t;
        // (from x, to x, level) with level in 1..=levels
        let mut runs: Vec<(f64, f64, u32)> = Vec::new();
        let mut start: Option<(usize, u32)> = None;
        for (x, &v) in row.iter().chain(std::iter::once(&255)).enumerate() {
            let q = (u32::from(255 - v) * levels + 127) / 255;
            if start.is_some_and(|(_, level)| level != q) {
                if let Some((a, level)) = start.take() {
                    runs.push((
                        origin.x + a as f64 * pixel,
                        origin.x + x as f64 * pixel,
                        level,
                    ));
                }
            }
            if q > 0 && start.is_none() {
                start = Some((x, q));
            }
        }
        if bidirectional && j % 2 == 1 {
            runs.reverse();
            for r in &mut runs {
                *r = (r.1, r.0, r.2);
            }
        }
        let mut pen: Option<f64> = None;
        let (first, last) = (runs.first().copied(), runs.last().copied());
        for (a, b, level) in runs {
            if pen != Some(a) {
                let lead = match (overscan, first) {
                    (Some(o), Some(f)) if f.0 == a && o.mm > 0.0 => {
                        let dir = if f.1 >= f.0 { 1.0 } else { -1.0 };
                        Some((a - dir * o.mm).clamp(o.min_x, o.max_x))
                    }
                    _ => None,
                };
                match lead {
                    Some(x) if x != a => {
                        moves.push(Move::Rapid(Point::new(x, y)));
                        moves.push(Move::Shade(Point::new(a, y), 0.0));
                    }
                    _ => moves.push(Move::Rapid(Point::new(a, y))),
                }
            }
            let to = Point::new(b, y);
            moves.push(if level == levels {
                Move::Burn(to)
            } else {
                Move::Shade(to, f64::from(level) / f64::from(levels))
            });
            pen = Some(b);
        }
        if let (Some(o), Some(l), Some(end)) = (overscan, last, pen) {
            let dir = if l.1 >= l.0 { 1.0 } else { -1.0 };
            let x = (end + dir * o.mm).clamp(o.min_x, o.max_x);
            if o.mm > 0.0 && x != end {
                moves.push(Move::Shade(Point::new(x, y), 0.0));
            }
        }
        if moves.len() > MAX_RASTER_MOVES {
            return Err(FillError::TooManyLines);
        }
    }
    Ok(moves)
}

#[cfg(test)]
mod tests {
    #[test]
    fn contrast_stretches_around_mid_grey() {
        let Some(b) = Bitmap::new(3, 1, vec![64, 128, 192]) else {
            return;
        };
        assert_eq!(contrast(&b, 0.0, 0.0).pixels(), b.pixels());
        let hard = contrast(&b, 50.0, 0.0);
        assert!(hard.pixels()[0] < 64 && hard.pixels()[2] > 192 && hard.pixels()[1] == 128);
        let light = contrast(&b, 0.0, 50.0);
        assert!(light.pixels().iter().zip(b.pixels()).all(|(l, o)| l > o));
        let soft = contrast(&b, -50.0, 0.0);
        assert!(soft.pixels()[0] > 64 && soft.pixels()[2] < 192);
    }

    use super::*;

    #[test]
    fn a_quarter_turn_moves_the_left_pixel_to_the_bottom() {
        let turned = rotate_bitmap(&bmp(2, 1, &[0, 255]), 90.0, 100);
        let pixels = turned
            .as_ref()
            .map(|b| (b.width(), b.height(), b.pixels().to_vec()));
        assert_eq!(pixels, Some((1, 2, vec![255, 0])));
        assert!(rotate_bitmap(&bmp(2, 1, &[0, 255]), 90.0, 1).is_none());
    }

    fn bmp(w: usize, h: usize, px: &[u8]) -> Bitmap {
        Bitmap::new(w, h, px.to_vec()).unwrap_or_default()
    }

    #[test]
    fn threshold_splits_at_the_level() {
        let b = threshold(&bmp(3, 1, &[10, 127, 128]), 128);
        assert_eq!(b.pixels(), &[0, 0, 255]);
    }

    #[test]
    fn dithering_keeps_the_average_darkness() {
        let b = floyd_steinberg(&bmp(8, 8, &[128; 64]));
        let black = b.pixels().iter().filter(|&&v| v == 0).count();
        assert!((28..=36).contains(&black), "{black}");
        assert!(b.pixels().iter().all(|&v| v == 0 || v == 255));
    }

    #[test]
    fn runs_follow_dark_pixels_and_flip_y() {
        // 4x2 px, 4 mm wide: 1 mm pixels, rows top-down. Top row dark at x=1..3.
        let b = bmp(4, 2, &[255, 0, 0, 255, 255, 255, 255, 255]);
        let m = raster(&b, Point::new(10.0, 20.0), 4.0, 1.0, false, 1, None).unwrap_or_default();
        assert_eq!(
            m,
            vec![
                Move::Rapid(Point::new(11.0, 21.5)),
                Move::Burn(Point::new(13.0, 21.5)),
            ]
        );
    }

    #[test]
    fn every_second_line_runs_backwards() {
        let b = bmp(2, 2, &[0, 0, 0, 0]);
        let m = raster(&b, Point::new(0.0, 0.0), 2.0, 1.0, true, 1, None).unwrap_or_default();
        assert_eq!(m.first(), Some(&Move::Rapid(Point::new(0.0, 1.5))));
        assert_eq!(m.get(2), Some(&Move::Rapid(Point::new(2.0, 0.5))));
        assert_eq!(m.get(3), Some(&Move::Burn(Point::new(0.0, 0.5))));
    }

    #[test]
    fn grayscale_runs_carry_their_power_share() {
        // 4 levels: 255 -> none, 0 -> full, 128 -> 2/4; touching runs share no rapid.
        let b = bmp(3, 1, &[255, 0, 128]);
        let m = raster(&b, Point::new(0.0, 0.0), 3.0, 1.0, false, 4, None).unwrap_or_default();
        assert_eq!(
            m,
            vec![
                Move::Rapid(Point::new(1.0, 0.5)),
                Move::Burn(Point::new(2.0, 0.5)),
                Move::Shade(Point::new(3.0, 0.5), 0.5),
            ]
        );
    }

    #[test]
    fn bad_parameters_are_errors() {
        let b = bmp(2, 2, &[0; 4]);
        let o = Point::new(0.0, 0.0);
        assert_eq!(
            raster(&b, o, 2.0, 0.0, false, 1, None),
            Err(FillError::BadSpacing)
        );
        assert_eq!(
            raster(&b, o, f64::NAN, 1.0, false, 1, None),
            Err(FillError::BadSize)
        );
        assert_eq!(
            raster(&b, o, 2.0, 1e-9, false, 1, None),
            Err(FillError::TooManyLines)
        );
    }

    #[test]
    fn overscan_adds_laser_off_leads_and_stops_at_the_limits() {
        let b = Bitmap::new(2, 1, vec![255, 0]).unwrap_or_default();
        let o = Overscan {
            mm: 5.0,
            min_x: 0.0,
            max_x: 12.0,
        };
        let m = raster(&b, Point::new(10.0, 0.0), 2.0, 1.0, false, 1, Some(o)).unwrap_or_default();
        // The only dark pixel spans x 11..12; the run-up starts at 6 and the run-out is cut at 12.
        assert_eq!(
            m,
            vec![
                Move::Rapid(Point::new(6.0, 0.5)),
                Move::Shade(Point::new(11.0, 0.5), 0.0),
                Move::Burn(Point::new(12.0, 0.5)),
            ]
        );
    }
}
