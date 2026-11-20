//! Image decoding to grayscale: PNG, JPEG and PGM, chosen by the file's magic bytes.

use crate::ImportError;
use geom2d::Bitmap;
use std::io::Cursor;

const MAX_BYTES: usize = 100_000_000;
const MAX_PIXELS: usize = 25_000_000;

fn gray(r: u8, g: u8, b: u8) -> u8 {
    ((299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b)) / 1000) as u8
}

/// Transparent pixels count as white: nothing is burned there.
fn over_white(value: u8, alpha: u8) -> u8 {
    let (v, a) = (u32::from(value), u32::from(alpha));
    ((v * a + 255 * (255 - a)) / 255) as u8
}

fn check_size(w: usize, h: usize) -> Result<(), ImportError> {
    if w == 0 || h == 0 {
        return Err(ImportError::Malformed("the image has no pixels".into()));
    }
    if w.checked_mul(h).is_none_or(|n| n > MAX_PIXELS) {
        return Err(ImportError::TooLarge);
    }
    Ok(())
}

fn bad(e: impl std::fmt::Display) -> ImportError {
    ImportError::Malformed(e.to_string())
}

fn decode_png(data: &[u8]) -> Result<Bitmap, ImportError> {
    let mut decoder = png::Decoder::new(Cursor::new(data));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(bad)?;
    let (w, h) = (reader.info().width as usize, reader.info().height as usize);
    check_size(w, h)?;
    let size = reader.output_buffer_size().ok_or(ImportError::TooLarge)?;
    let mut buf = vec![0; size];
    let frame = reader.next_frame(&mut buf).map_err(bad)?;
    let raw = buf.get(..frame.buffer_size()).unwrap_or_default();
    let pixels: Vec<u8> = match frame.color_type {
        png::ColorType::Grayscale => raw.to_vec(),
        png::ColorType::GrayscaleAlpha => raw
            .chunks(2)
            .map(|c| {
                over_white(
                    c.first().copied().unwrap_or(255),
                    c.get(1).copied().unwrap_or(255),
                )
            })
            .collect(),
        png::ColorType::Rgb => raw
            .as_chunks::<3>()
            .0
            .iter()
            .map(|c| gray(c[0], c[1], c[2]))
            .collect(),
        png::ColorType::Rgba => raw
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| over_white(gray(c[0], c[1], c[2]), c[3]))
            .collect(),
        png::ColorType::Indexed => {
            return Err(ImportError::Unsupported("unexpanded palette".into()));
        }
    };
    Bitmap::new(w, h, pixels).ok_or_else(|| ImportError::Malformed("bad image size".into()))
}

fn decode_jpeg(data: &[u8]) -> Result<Bitmap, ImportError> {
    let mut decoder = jpeg_decoder::Decoder::new(Cursor::new(data));
    decoder.read_info().map_err(bad)?;
    let info = decoder
        .info()
        .ok_or_else(|| ImportError::Malformed("missing JPEG header".into()))?;
    let (w, h) = (usize::from(info.width), usize::from(info.height));
    check_size(w, h)?;
    let raw = decoder.decode().map_err(bad)?;
    let pixels: Vec<u8> = match info.pixel_format {
        jpeg_decoder::PixelFormat::L8 => raw,
        jpeg_decoder::PixelFormat::RGB24 => raw
            .as_chunks::<3>()
            .0
            .iter()
            .map(|c| gray(c[0], c[1], c[2]))
            .collect(),
        _ => return Err(ImportError::Unsupported("this JPEG colour format".into())),
    };
    Bitmap::new(w, h, pixels).ok_or_else(|| ImportError::Malformed("bad image size".into()))
}

pub fn decode_image(data: &[u8]) -> Result<Bitmap, ImportError> {
    if data.len() > MAX_BYTES {
        return Err(ImportError::TooLarge);
    }
    if data.starts_with(b"\x89PNG") {
        decode_png(data)
    } else if data.starts_with(&[0xFF, 0xD8]) {
        decode_jpeg(data)
    } else {
        crate::parse_pgm(data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_bytes(color: png::ColorType, w: u32, h: u32, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(color);
        enc.set_depth(png::BitDepth::Eight);
        if let Ok(mut writer) = enc.write_header() {
            let _ = writer.write_image_data(data);
        }
        out
    }

    #[test]
    fn png_gray_and_rgb_become_gray() {
        let g = decode_image(&png_bytes(png::ColorType::Grayscale, 2, 1, &[0, 200]))
            .unwrap_or_default();
        assert_eq!(g.pixels(), &[0, 200]);
        let rgb = png_bytes(png::ColorType::Rgb, 2, 1, &[255, 255, 255, 255, 0, 0]);
        let c = decode_image(&rgb).unwrap_or_default();
        assert_eq!(c.pixels(), &[255, 76]);
    }

    #[test]
    fn transparent_png_pixels_are_white() {
        let rgba = png_bytes(png::ColorType::Rgba, 2, 1, &[0, 0, 0, 0, 0, 0, 0, 255]);
        let c = decode_image(&rgba).unwrap_or_default();
        assert_eq!(c.pixels(), &[255, 0]);
    }

    #[test]
    fn pgm_is_still_recognised() {
        assert!(decode_image(b"P2 1 1 255 0").is_ok());
    }

    #[test]
    fn hostile_input_is_an_error() {
        let mut truncated = png_bytes(png::ColorType::Grayscale, 4, 4, &[0; 16]);
        truncated.truncate(30);
        for bad in [
            &b""[..],
            b"\x89PNG\r\n\x1a\n",
            b"\xff\xd8\xff",
            b"GIF89a",
            &truncated,
        ] {
            assert!(decode_image(bad).is_err(), "{bad:?}");
        }
    }
}
