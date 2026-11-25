//! Pictures in and out: the drawn picture as PNG for the editor, and the
//! editor's old picture (PNG) read for a picture to be extended.

use crate::jobs::Drawn;

/// The picture as an 8-bit RGB PNG.
pub fn png(d: &Drawn) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, d.width, d.height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().and_then(|mut w| w.write_image_data(&d.rgb)).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// The most pixels of a picture read: the editor keeps its pictures at
/// 640 along the longer side, so 2048 by 2048 is ample.
const MOST_PIXELS: u64 = 2048 * 2048;

/// A PNG's pixels as RGB, its width and height; `None` if it is not an
/// 8-bit PNG of at most [`MOST_PIXELS`].
pub fn rgb(bytes: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let (w, h) = (reader.info().width, reader.info().height);
    if w == 0 || h == 0 || w as u64 * h as u64 > MOST_PIXELS {
        return None;
    }
    let mut buf = vec![0; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut buf).ok()?;
    let data = &buf[..frame.buffer_size()];
    let rgb = match frame.color_type {
        png::ColorType::Rgb => data.to_vec(),
        png::ColorType::Rgba => data.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g]).collect(),
        png::ColorType::GrayscaleAlpha => data.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0]]).collect(),
        png::ColorType::Indexed => return None,
    };
    (rgb.len() == (w * h * 3) as usize).then_some((rgb, w, h))
}

/// The start of a picture extended to `w` by `h`: the old picture
/// (`old`, `ow` by `oh`) scaled to fill `keep` of each side, in the
/// middle, and each pixel round it the nearest of the old picture's edge,
/// so the model starts from the old colours; and the mask, 255 where the
/// model is to draw (round the old picture) and 0 where the old picture
/// stays. Both are rows from the top; the picture RGB, the mask one byte
/// a pixel.
pub fn extension(old: &[u8], ow: u32, oh: u32, w: u32, h: u32, keep: [f64; 2]) -> (Vec<u8>, Vec<u8>) {
    let (iw, ih) = ((w as f64 * keep[0].clamp(0.05, 1.0)).round().max(1.0), (h as f64 * keep[1].clamp(0.05, 1.0)).round().max(1.0));
    let (x0, y0) = ((w as f64 - iw) / 2.0, (h as f64 - ih) / 2.0);
    let mut rgb = Vec::with_capacity((w * h * 3) as usize);
    let mut mask = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = ((x as f64 + 0.5 - x0) / iw, (y as f64 + 0.5 - y0) / ih);
            let inside = (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v);
            let (sx, sy) = ((u.clamp(0.0, 0.9999) * ow as f64) as usize, (v.clamp(0.0, 0.9999) * oh as f64) as usize);
            let k = 3 * (sx + ow as usize * sy);
            rgb.extend_from_slice(&old[k..k + 3]);
            mask.push(if inside { 0 } else { 255 });
        }
    }
    (rgb, mask)
}

/// Standard base64 (RFC 4648, with padding) to bytes; `None` if it is not.
/// The editor's `brickloft_core::canvas::picture::base64` writes it.
pub fn unbase64(text: &str) -> Option<Vec<u8>> {
    let value = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let bytes = text.as_bytes();
    if bytes.len() % 4 != 0 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for (i, quad) in bytes.chunks_exact(4).enumerate() {
        let last = i == bytes.len() / 4 - 1;
        let pad = if last { quad.iter().rev().take_while(|&&c| c == b'=').count() } else { 0 };
        if pad > 2 {
            return None;
        }
        let mut n = 0u32;
        for &c in &quad[..4 - pad] {
            n = (n << 6) | value(c)?;
        }
        n <<= 6 * pad as u32;
        out.extend_from_slice(&[(n >> 16) as u8, (n >> 8) as u8, n as u8][..3 - pad]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_is_read_with_and_without_padding_and_refused_when_wrong() {
        assert_eq!(unbase64("TWFu").unwrap(), b"Man");
        assert_eq!(unbase64("TWE=").unwrap(), b"Ma");
        assert_eq!(unbase64("TQ==").unwrap(), b"M");
        assert_eq!(unbase64("").unwrap(), b"");
        assert!(unbase64("TQ=").is_none());
        assert!(unbase64("T!==").is_none());
        assert!(unbase64("TQ==TWFu").is_none());
    }

    #[test]
    fn a_picture_goes_to_png_and_back() {
        let d = Drawn { width: 3, height: 2, rgb: (0..18).collect() };
        let (rgb, w, h) = rgb(&png(&d).unwrap()).unwrap();
        assert_eq!((w, h), (3, 2));
        assert_eq!(rgb, d.rgb);
        assert!(super::rgb(b"not a png").is_none());
    }

    #[test]
    fn an_extension_keeps_the_old_picture_in_the_middle_and_masks_the_rest() {
        // (a 2 by 2 picture into 8 by 4, filling half of each side: columns 2 to 5, rows 1 to 2)
        let old = [10, 0, 0, 20, 0, 0, 30, 0, 0, 40, 0, 0];
        let (rgb, mask) = extension(&old, 2, 2, 8, 4, [0.5, 0.5]);
        let m = |x: usize, y: usize| mask[x + 8 * y];
        let r = |x: usize, y: usize| rgb[3 * (x + 8 * y)];
        assert_eq!((m(2, 1), m(5, 2), m(1, 1), m(6, 2), m(3, 0)), (0, 0, 255, 255, 255));
        assert_eq!((r(2, 1), r(5, 1), r(2, 2), r(5, 2)), (10, 20, 30, 40));
        // (round it, the nearest edge: left of the top-left is the top-left)
        assert_eq!((r(0, 0), r(7, 3)), (10, 40));
    }
}
