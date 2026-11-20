//! PGM (P2 text, P5 binary) grayscale images.

use crate::ImportError;
use geom2d::Bitmap;

const MAX_BYTES: usize = 100_000_000;
const MAX_PIXELS: usize = 25_000_000;

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn skip_blank(&mut self) {
        while let Some(&b) = self.data.get(self.pos) {
            if b == b'#' {
                while self.data.get(self.pos).is_some_and(|&c| c != b'\n') {
                    self.pos += 1;
                }
            } else if b.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn token(&mut self) -> Option<&[u8]> {
        self.skip_blank();
        let start = self.pos;
        while self
            .data
            .get(self.pos)
            .is_some_and(|b| !b.is_ascii_whitespace())
        {
            self.pos += 1;
        }
        self.data.get(start..self.pos).filter(|t| !t.is_empty())
    }

    fn number(&mut self) -> Result<usize, ImportError> {
        self.token()
            .and_then(|t| std::str::from_utf8(t).ok())
            .and_then(|t| t.parse().ok())
            .ok_or_else(|| ImportError::Malformed("expected a number in the PGM header".into()))
    }
}

pub fn parse_pgm(data: &[u8]) -> Result<Bitmap, ImportError> {
    if data.len() > MAX_BYTES {
        return Err(ImportError::TooLarge);
    }
    let mut r = Reader { data, pos: 0 };
    let binary = match r.token() {
        Some(b"P5") => true,
        Some(b"P2") => false,
        _ => return Err(ImportError::Unsupported("only PGM (P2/P5) images".into())),
    };
    let (w, h, max) = (r.number()?, r.number()?, r.number()?);
    if w == 0 || h == 0 {
        return Err(ImportError::Malformed("the image has no pixels".into()));
    }
    if w.checked_mul(h).is_none_or(|n| n > MAX_PIXELS) {
        return Err(ImportError::TooLarge);
    }
    if !(1..=255).contains(&max) {
        return Err(ImportError::Unsupported("only 8-bit PGM images".into()));
    }
    let count = w * h;
    let scale = |v: usize| (v.min(max) * 255 / max) as u8;
    let pixels: Vec<u8> = if binary {
        // Exactly one whitespace byte separates the header from the pixels.
        let start = r.pos + 1;
        let body = data
            .get(start..start.saturating_add(count))
            .ok_or_else(|| ImportError::Malformed("the pixel data is truncated".into()))?;
        body.iter().map(|&v| scale(usize::from(v))).collect()
    } else {
        let mut v = Vec::with_capacity(count);
        for _ in 0..count {
            v.push(scale(r.number()?));
        }
        v
    };
    Bitmap::new(w, h, pixels).ok_or_else(|| ImportError::Malformed("bad image size".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_binary_agree() {
        let a = parse_pgm(b"P2\n# c\n2 2\n255\n0 255\n255 0\n").unwrap_or_default();
        let b = parse_pgm(b"P5\n2 2\n255\n\x00\xff\xff\x00").unwrap_or_default();
        assert_eq!(a.pixels(), &[0, 255, 255, 0]);
        assert_eq!(a, b);
    }

    #[test]
    fn max_value_is_scaled_to_255() {
        let a = parse_pgm(b"P2 2 1 15 0 15").unwrap_or_default();
        assert_eq!(a.pixels(), &[0, 255]);
    }

    #[test]
    fn hostile_input_is_an_error() {
        for bad in [
            &b""[..],
            b"P6 1 1 255 abc",
            b"P5 2 2 255 \x00",
            b"P2 0 1 255",
            b"P2 100000 100000 255",
            b"P2 1 1 65535 0",
            b"P2 1 1 255 x",
            b"P2 18446744073709551615 2 255",
        ] {
            assert!(parse_pgm(bad).is_err(), "{bad:?}");
        }
    }
}
