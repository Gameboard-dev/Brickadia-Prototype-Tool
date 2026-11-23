//! Pictures read from and written as files, for stained glass drawn from
//! a picture (`brickloft_core::glass::pictorial`): a PNG or JPG file the
//! player gives, a generated picture the generator sends, and the PNG a
//! picture is saved as inside a save.
//!
//! The core reads no image format (it has no dependencies but `glam`), so
//! the editor decodes a picture into pixels and gives the core both.

use brickloft_core::glass::convert::Image;
use brickloft_core::glass::pictorial::{Source, KEPT};

/// The largest picture file read, in bytes: a photograph of 3000 by 3000
/// pixels is 12 MB as a PNG; past 64 MB it is not a picture of a window.
pub const MOST_FILE: u64 = 64 << 20;

/// The most pixels a decoded picture may have: 8000 by 8000. A file that
/// says it is larger is refused before its pixels are made.
const MOST_PIXELS: u64 = 64_000_000;

/// The kinds of picture file taken, by their endings.
pub const TAKEN: [&str; 3] = ["png", "jpg", "jpeg"];

/// The pixels of a PNG or JPG file's bytes (told apart by their first
/// bytes, not the name), or why not.
pub fn decode(bytes: &[u8]) -> Result<Image, String> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        decode_png(bytes)
    } else if bytes.starts_with(&[0xff, 0xd8]) {
        decode_jpeg(bytes)
    } else {
        Err("it is not a PNG or JPG picture".into())
    }
}

fn decode_png(bytes: &[u8]) -> Result<Image, String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| format!("its PNG cannot be read: {e}"))?;
    let (w, h) = (reader.info().width as u64, reader.info().height as u64);
    if w * h > MOST_PIXELS || w == 0 || h == 0 {
        return Err(format!("it is {w} by {h} pixels, more than a picture is read at (8000 by 8000)"));
    }
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| format!("its PNG cannot be read: {e}"))?;
    let step = match info.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => return Err("its PNG's colours cannot be read".into()),
    };
    Ok(pixels(info.width as usize, info.height as usize, &buf[..info.buffer_size()], step))
}

fn decode_jpeg(bytes: &[u8]) -> Result<Image, String> {
    let mut decoder = jpeg_decoder::Decoder::new(std::io::Cursor::new(bytes));
    decoder.read_info().map_err(|e| format!("its JPG cannot be read: {e}"))?;
    let info = decoder.info().ok_or("its JPG cannot be read")?;
    if info.width as u64 * info.height as u64 > MOST_PIXELS {
        return Err(format!("it is {} by {} pixels, more than a picture is read at (8000 by 8000)", info.width, info.height));
    }
    let data = decoder.decode().map_err(|e| format!("its JPG cannot be read: {e}"))?;
    let step = match info.pixel_format {
        jpeg_decoder::PixelFormat::L8 => 1,
        jpeg_decoder::PixelFormat::RGB24 => 3,
        _ => return Err("its JPG's colours (CMYK or 16-bit) cannot be read".into()),
    };
    Ok(pixels(info.width as usize, info.height as usize, &data, step))
}

/// An [`Image`] from rows of pixels `step` bytes each (grey, grey and
/// alpha, RGB or RGBA); alpha is laid over white, as a picture with a
/// clear ground is seen on a page.
fn pixels(w: usize, h: usize, data: &[u8], step: usize) -> Image {
    let mut rgb = Vec::with_capacity(3 * w * h);
    for p in data.chunks_exact(step).take(w * h) {
        let (c, a) = match step {
            1 => ([p[0]; 3], 255),
            2 => ([p[0]; 3], p[1]),
            3 => ([p[0], p[1], p[2]], 255),
            _ => ([p[0], p[1], p[2]], p[3]),
        };
        for v in c {
            rgb.push(((v as u32 * a as u32 + 255 * (255 - a as u32)) / 255) as u8);
        }
    }
    Image { w, h, rgb }
}

/// `image` as the bytes of a PNG file.
pub fn encode_png(image: &Image) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, image.w as u32, image.h as u32);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Best);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&image.rgb).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// A picture for a window of `design` cells (its face, across and up),
/// from a file's or the generator's bytes: decoded, shrunk to [`KEPT`]
/// along its longer side, kept as a PNG of that, and laid over the window
/// as `span` says (a generated picture's margin). A file's picture is
/// first cut to the glass in it (a photograph of a window in its frame, a
/// wall or a room: see `glass::crop`) and fits inside the window, none of
/// it cut off ([`Source::fitting`]).
pub fn source(bytes: &[u8], design: [i32; 2], span: Option<[i32; 2]>, made_from: Option<(String, u32)>) -> Result<Source, String> {
    let image = if span.is_none() { glass_of(bytes)? } else { decode(bytes)?.shrunk(KEPT) };
    let png = encode_png(&image)?;
    let span = span.unwrap_or_else(|| Source::fitting(image.w, image.h, design));
    Ok(Source::new(png, image, design, span, made_from))
}

/// The glass in a picture file, shrunk to [`KEPT`]: found on the picture
/// shrunk, and cut from it at its full size, so that a small window of a
/// large photograph keeps its detail.
pub fn glass_of(bytes: &[u8]) -> Result<Image, String> {
    let full = decode(bytes)?;
    let small = full.shrunk(KEPT);
    Ok(match brickloft_core::glass::crop::glass_box(&small) {
        Some(share) => brickloft_core::glass::crop::cut(&full, share).shrunk(KEPT),
        None => small,
    })
}

/// A form's picture as read from a save: its pixels read from its PNG.
/// A picture whose PNG cannot be read is left without pixels, and the
/// window is then coloured pieces with the panel saying so.
pub fn attach(spec: &mut brickloft_core::spec::Spec) {
    let Some(source) = spec.picture.source.as_ref().filter(|s| !s.drawable() && !s.png.is_empty()) else { return };
    if let Ok(image) = decode(&source.png) {
        spec.picture.source = Some(std::sync::Arc::new(source.with_image(image)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture written as a PNG and read back is the same pixels; a save's
    /// picture without its pixels is given them.
    #[test]
    fn a_picture_saved_as_png_reads_back_the_same_and_a_save_gets_its_pixels() {
        let image = Image { w: 7, h: 5, rgb: (0..7 * 5 * 3).map(|k| (k * 13 % 256) as u8).collect() };
        let png = encode_png(&image).unwrap();
        assert_eq!(decode(&png).unwrap(), image);
        let mut spec = brickloft_core::spec::Spec::default();
        spec.picture.source = Some(std::sync::Arc::new(Source::new(png, Image::default(), [20, 20], [28, 28], None)));
        let text = brickloft_core::report::spec_text(&spec);
        let mut read = brickloft_core::report::parse_spec(&text).unwrap();
        assert!(!read.picture.source.as_ref().unwrap().drawable());
        attach(&mut read);
        assert_eq!(read.picture.source.as_ref().unwrap().image, image);
        assert!(decode(b"GIF89a").is_err());
    }

    /// A large picture is kept at most [`KEPT`] pixels along its longer side.
    #[test]
    fn a_large_picture_is_kept_shrunk() {
        let image = Image { w: 1000, h: 500, rgb: vec![90; 1000 * 500 * 3] };
        let source = source(&encode_png(&image).unwrap(), [40, 20], None, None).unwrap();
        assert_eq!((source.image.w, source.image.h), (KEPT, KEPT / 2));
        assert_eq!(source.span, [40, 20]);
    }
}
