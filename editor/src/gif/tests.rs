//! The recorder's tests: a reader of GIFs written apart from the
//! recorder, and the recordings it makes held to what that reader makes of
//! them. Apart from `gif.rs` so that each file stays short (extending.md,
//! rule 10).

use super::*;

// ------------------------------------------------------------ reading a GIF back
//
// Written apart from the code above, and sharing nothing with it but
// the constants of the format: what the recorder writes is held to
// what a reader of GIFs makes of it.

/// One picture of a file read back.
struct Shown {
    hundredths: u16,
    /// what is done with the picture when the next is drawn (1: it is left in place)
    after: u8,
    /// the colour number that means "leave what is there", if any does
    leaves: Option<u8>,
    /// left, top, width, height
    place: [usize; 4],
    own_colours: bool,
    colours: Vec<[u8; 3]>,
    numbers: Vec<u8>,
}

struct Read {
    wide: usize,
    tall: usize,
    /// how many times it plays, if the file says (0: for ever)
    plays: Option<u16>,
    pictures: Vec<Shown>,
    /// whether the file has its last byte
    ended: bool,
}

/// Undo GIF's compression: `data` is the blocks' contents joined up.
///
/// The data must end in the byte its end code ends in. A reader that
/// widens its codes when the writer did not reads the end code a bit
/// longer, and only sees it at all because the bits after it are zero;
/// here that is caught when the longer code runs past the data.
fn unlzw(bits: u8, data: &[u8]) -> Vec<u8> {
    let clear = 1usize << bits;
    let end = clear + 1;
    // each string is the string before it and one colour more
    let mut table: Vec<(usize, u8)> = vec![(0, 0); 4096];
    let mut out = Vec::new();
    let (mut width, mut next, mut before) = (bits as usize + 1, end + 1, None::<usize>);
    let mut at = 0usize;
    let string = |table: &[(usize, u8)], mut code: usize| {
        let mut backwards = Vec::new();
        while code >= clear {
            backwards.push(table[code].1);
            code = table[code].0;
        }
        backwards.push(code as u8);
        backwards.reverse();
        backwards
    };
    loop {
        assert!(at + width <= data.len() * 8, "the compressed picture stops without its end code");
        let code = (0..width).fold(0usize, |code, bit| code | ((data[(at + bit) / 8] >> ((at + bit) % 8) & 1) as usize) << bit);
        at += width;
        if code == clear {
            (width, next, before) = (bits as usize + 1, end + 1, None);
            continue;
        }
        if code == end {
            assert_eq!(data.len(), at.div_ceil(8), "bytes follow the end code");
            return out;
        }
        let said = match before {
            _ if code < next => string(&table, code),
            Some(before) if code == next => {
                let mut said = string(&table, before);
                said.push(said[0]);
                said
            }
            _ => panic!("code {code} is not in the table of {next}"),
        };
        if let Some(before) = before {
            if next < 4096 {
                table[next] = (before, said[0]);
                next += 1;
                if next == 1 << width && width < 12 {
                    width += 1;
                }
            }
        }
        out.extend_from_slice(&said);
        before = Some(code);
    }
}

/// Read a GIF file, panicking on anything a reader could not follow.
fn read(file: &[u8]) -> Read {
    assert_eq!(&file[..6], b"GIF89a");
    let two = |at: usize| file[at] as usize | (file[at + 1] as usize) << 8;
    let table = |at: usize, packed: u8| -> Vec<[u8; 3]> { file[at..at + 3 * (2 << (packed & 7))].chunks(3).map(|c| [c[0], c[1], c[2]]).collect() };
    let mut read = Read { wide: two(6), tall: two(8), plays: None, pictures: Vec::new(), ended: false };
    assert!(file[10] & 0x80 != 0, "the file has no table of colours of its own");
    let global = table(13, file[10]);
    let mut at = 13 + 3 * global.len();
    // how the next picture is shown, from the block before it
    let mut control: Option<(u16, u8, Option<u8>)> = None;
    // the contents of the blocks starting at `at`, and where they end
    let blocks = |mut at: usize| {
        let mut all = Vec::new();
        while file[at] != 0 {
            all.extend_from_slice(&file[at + 1..at + 1 + file[at] as usize]);
            at += 1 + file[at] as usize;
        }
        (all, at + 1)
    };
    while at < file.len() {
        assert!(!read.ended, "bytes follow the end of the file");
        match file[at] {
            0x3B => {
                read.ended = true;
                at += 1;
            }
            0x21 if file[at + 1] == 0xF9 => {
                assert_eq!(file[at + 2], 4);
                control = Some((two(at + 4) as u16, file[at + 3] >> 2 & 7, (file[at + 3] & 1 != 0).then_some(file[at + 6])));
                assert_eq!(file[at + 7], 0);
                at += 8;
            }
            0x21 if file[at + 1] == 0xFF => {
                assert_eq!(&file[at + 2..at + 14], b"\x0BNETSCAPE2.0");
                let (said, after) = blocks(at + 14);
                assert_eq!(said[0], 1);
                read.plays = Some(said[1] as u16 | (said[2] as u16) << 8);
                at = after;
            }
            0x2C => {
                let place = [two(at + 1), two(at + 3), two(at + 5), two(at + 7)];
                let packed = file[at + 9];
                assert_eq!(packed & 0x40, 0, "the picture is interlaced");
                at += 10;
                let own_colours = packed & 0x80 != 0;
                let colours = if own_colours { table(at, packed) } else { global.clone() };
                at += if own_colours { 3 * colours.len() } else { 0 };
                let bits = file[at];
                let (data, after) = blocks(at + 1);
                at = after;
                let numbers = unlzw(bits, &data);
                assert_eq!(numbers.len(), place[2] * place[3], "a picture does not fill its rectangle");
                assert!(place[0] + place[2] <= read.wide && place[1] + place[3] <= read.tall, "a picture reaches outside the file's own size");
                let (hundredths, after, leaves) = control.take().expect("a picture with nothing said of how it is shown");
                read.pictures.push(Shown { hundredths, after, leaves, place, own_colours, colours, numbers });
            }
            other => panic!("byte {other:#x} at {at} begins nothing"),
        }
    }
    read
}

/// What is on show after each picture of a file: every picture drawn
/// over the ones before, as a program showing the file does.
fn shown(read: &Read) -> Vec<Vec<[u8; 3]>> {
    let mut canvas = vec![[0u8; 3]; read.wide * read.tall];
    let mut all = Vec::new();
    for picture in &read.pictures {
        assert_eq!(picture.after, 1, "only pictures left in place can be drawn over one another");
        let [left, top, wide, tall] = picture.place;
        for y in 0..tall {
            for x in 0..wide {
                let number = picture.numbers[y * wide + x];
                if Some(number) != picture.leaves {
                    canvas[(top + y) * read.wide + left + x] = picture.colours[number as usize];
                }
            }
        }
        all.push(canvas.clone());
    }
    all
}

/// Somewhere to write that can be read afterwards, and made to fail.
#[derive(Clone, Default)]
struct Tape {
    bytes: Arc<Mutex<Vec<u8>>>,
    /// refuse everything past this many bytes, as a full disk does
    room: Option<usize>,
    /// wait, on every write, until this is set
    held_until: Option<Arc<(Mutex<bool>, std::sync::Condvar)>>,
    /// set once a write is waiting
    held: Arc<std::sync::atomic::AtomicBool>,
}

impl Write for Tape {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if let Some(gate) = &self.held_until {
            self.held.store(true, Ordering::Relaxed);
            let mut open = gate.0.lock().unwrap();
            while !*open {
                open = gate.1.wait(open).unwrap();
            }
        }
        let mut held = self.bytes.lock().unwrap();
        if self.room.is_some_and(|room| held.len() + bytes.len() > room) {
            // https://doc.rust-lang.org/std/io/enum.ErrorKind.html#variant.StorageFull
            return Err(std::io::Error::new(std::io::ErrorKind::StorageFull, "no space left on the disk"));
        }
        held.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Tape {
    fn bytes(&self) -> Vec<u8> {
        self.bytes.lock().unwrap().clone()
    }
}

/// A picture `wide` by `tall` whose pixel at (x, y) is `colour(x, y)`.
fn picture(wide: usize, tall: usize, mut colour: impl FnMut(usize, usize) -> [u8; 3]) -> Vec<[u8; 4]> {
    (0..wide * tall).map(|at| colour(at % wide, at / wide)).map(|[r, g, b]| [r, g, b, 255]).collect()
}

fn solid(pixels: &[[u8; 4]]) -> Vec<[u8; 3]> {
    pixels.iter().map(|p| [p[0], p[1], p[2]]).collect()
}

/// Numbers that look random and are the same every time.
/// https://en.wikipedia.org/wiki/Linear_congruential_generator
fn noise(seed: &mut u64) -> u32 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    (*seed >> 33) as u32
}

// ------------------------------------------------------------ compression

#[test]
fn the_formats_own_sample_picture_compresses_to_its_known_bytes() {
    // The 10 by 10 picture of four colours that explanations of the
    // format use, and the bytes it is known to compress to:
    // https://www.matthewflickinger.com/lab/whatsinagif/bits_and_bytes.asp
    let row = |a: [u8; 2], middle: bool| -> Vec<u8> { (0..10).map(|x| if middle && (3..7).contains(&x) { 0 } else if x < 5 { a[0] } else { a[1] }).collect() };
    let pixels: Vec<u8> = (0..10).flat_map(|y| row(if y < 5 { [1, 2] } else { [2, 1] }, (3..7).contains(&y))).collect();
    let mut out = Vec::new();
    lzw(2, &pixels, &mut out);
    let known: [u8; 25] = [0x02, 0x16, 0x8C, 0x2D, 0x99, 0x87, 0x2A, 0x1C, 0xDC, 0x33, 0xA0, 0x02, 0x75, 0xEC, 0x95, 0xFA, 0xA8, 0xDE, 0x60, 0x8C, 0x04, 0x91, 0x4C, 0x01, 0x00];
    assert_eq!(out, known);
}

/// The contents of the blocks `lzw` made, joined up.
fn joined(blocks: &[u8]) -> (u8, Vec<u8>) {
    let (mut at, mut all) = (1, Vec::new());
    while blocks[at] != 0 {
        all.extend_from_slice(&blocks[at + 1..at + 1 + blocks[at] as usize]);
        at += 1 + blocks[at] as usize;
    }
    assert_eq!(at + 1, blocks.len());
    (blocks[0], all)
}

#[test]
fn what_is_compressed_reads_back_as_it_was() {
    let mut seed = 7;
    // every length up to where the codes first grow wider, so that a
    // picture ending exactly there is among them; then long ones, plain
    // and noisy, that fill the table of strings and start it again
    let mut tried: Vec<Vec<u8>> = (0..600).map(|length| (0..length).map(|_| (noise(&mut seed) % 256) as u8).collect()).collect();
    tried.push(vec![9; 100_000]);
    tried.push((0..100_000).map(|_| (noise(&mut seed) % 256) as u8).collect());
    tried.push((0..100_000).map(|at| if at / 50 % 2 == 0 { 255 } else { (noise(&mut seed) % 7) as u8 }).collect());
    for pixels in tried {
        let mut out = Vec::new();
        lzw(8, &pixels, &mut out);
        let (bits, data) = joined(&out);
        assert_eq!(unlzw(bits, &data), pixels, "a picture of {} pixels", pixels.len());
    }
    // And of fewer colours, where the codes start narrower, at every
    // short length several times over. A picture that ends just as the
    // codes are due to widen has its end code written wider, and a
    // reader notices one written too narrow only when it then falls at
    // the very end of a byte. Noise of 256 colours reaches that point
    // at one length, with the end code always at the same place in its
    // byte; these reach it at many lengths and places.
    for bits in 2..8u8 {
        let lengths = (0..400).flat_map(|length| [length; 5]).chain([20_000]);
        for length in lengths {
            let pixels: Vec<u8> = (0..length).map(|_| (noise(&mut seed) % (1 << bits)) as u8).collect();
            let mut out = Vec::new();
            lzw(bits, &pixels, &mut out);
            let (bits, data) = joined(&out);
            assert_eq!(unlzw(bits, &data), pixels, "a picture of {length} pixels of {bits} bits");
        }
    }
}

// ------------------------------------------------------------ the file

/// Four pictures of a window 12 by 8, of few colours: the second
/// changes two pixels some way apart, the third is the second again,
/// the fourth changes one corner.
fn four() -> Vec<Vec<[u8; 4]>> {
    let first = picture(12, 8, |x, y| [(x * 20) as u8, (y * 30) as u8, 90]);
    let mut second = first.clone();
    second[2 * 12 + 3] = [255, 0, 0, 255];
    second[3 * 12 + 5] = [0, 255, 0, 255];
    let mut fourth = second.clone();
    fourth[7 * 12 + 11] = [0, 0, 255, 255];
    vec![first, second.clone(), second, fourth]
}

#[test]
fn a_recording_reads_back_as_the_pictures_given_with_their_times_and_only_what_changed() {
    let tape = Tape::default();
    let mut film = Film::new(tape.clone(), 1, 5);
    let pictures = four();
    // taken at uneven times, as frames come
    for (pixels, at_ms) in pictures.iter().zip([1000.0, 1050.0, 1100.0, 1250.0]) {
        film.add(12, 8, pixels, at_ms).unwrap();
    }
    let totals = film.finish(1400.0).unwrap();
    let file = tape.bytes();
    let read = read(&file);
    assert!(read.ended, "the file has no last byte");
    assert_eq!((read.wide, read.tall), (12, 8));
    assert_eq!(read.plays, Some(0), "the file does not say to play for ever");
    // the third picture, the same as the second, is not in the file:
    // the second is shown through its time as well
    assert_eq!(read.pictures.iter().map(|p| p.hundredths).collect::<Vec<_>>(), [5, 20, 15]);
    // (the colours were fitted to the first picture, and again for each that brought a colour it had not)
    assert_eq!(totals, Totals { pictures: 3, hundredths: 40, bytes: file.len() as u64, fitted: 3 });
    // only the rectangle that changed, and in it only the pixels that did
    assert_eq!(read.pictures.iter().map(|p| p.place).collect::<Vec<_>>(), [[0, 0, 12, 8], [3, 2, 3, 2], [11, 7, 1, 1]]);
    assert_eq!(read.pictures[0].leaves, None);
    let second = &read.pictures[1];
    assert_eq!(second.numbers.iter().filter(|&&n| Some(n) != second.leaves).count(), 2);
    // and shown one over another they are the pictures given, to the colour
    let shown = shown(&read);
    for (shown, given) in shown.iter().zip([&pictures[0], &pictures[1], &pictures[3]]) {
        assert_eq!(shown, &solid(given));
    }
}

#[test]
fn a_pixel_that_did_not_change_keeps_its_colour_when_the_colours_are_fitted_again() {
    // a picture of more colours than a table holds (4096), so that each pixel is near its colour and not at it
    let first = picture(64, 64, |x, y| [(x * 4) as u8, (y * 4) as u8, 90]);
    // then two blocks of strong colours it has none of, in opposite corners
    let mut second = first.clone();
    for y in 0..64 {
        for x in 0..64 {
            if (x < 12 && y < 12) || (x >= 52 && y >= 52) {
                second[y * 64 + x] = [255, (x * 4) as u8, 255 - (y * 4) as u8, 255];
            }
        }
    }
    let tape = Tape::default();
    let mut film = Film::new(tape.clone(), 1, 5);
    film.add(64, 64, &first, 0.0).unwrap();
    film.add(64, 64, &second, 50.0).unwrap();
    film.finish(100.0).unwrap();
    let read = read(&tape.bytes());
    assert!(read.pictures[1].own_colours, "the table was not fitted again for colours it had none of");
    assert_eq!(read.pictures[1].place, [0, 0, 64, 64]);
    let shown = shown(&read);
    let (mut same, mut worst) = (0, 0);
    for at in 0..64 * 64 {
        if first[at] == second[at] {
            assert_eq!(shown[0][at], shown[1][at], "pixel {at} did not change and is shown in another colour");
            same += 1;
        } else {
            worst = worst.max((0..3).map(|part| (shown[1][at][part] as i32 - second[at][part] as i32).abs()).max().unwrap());
        }
    }
    assert_eq!(same, 64 * 64 - 2 * 144);
    assert!(worst <= 16, "a changed pixel is {worst} levels from its colour");
}

#[test]
fn only_the_pixels_that_changed_are_written_when_the_colours_are_kept() {
    // a picture of more colours than a table holds, and a second that
    // moves two of its own colours to pixels some way apart: nothing
    // the table does not serve already, so it is kept
    let first = picture(64, 64, |x, y| [(x * 4) as u8, (y * 4) as u8, 90]);
    let mut second = first.clone();
    second[10 * 64 + 10] = first[40 * 64 + 50];
    second[30 * 64 + 20] = first[5 * 64 + 60];
    let tape = Tape::default();
    let mut film = Film::new(tape.clone(), 1, 5);
    film.add(64, 64, &first, 0.0).unwrap();
    film.add(64, 64, &second, 50.0).unwrap();
    assert_eq!(film.finish(100.0).unwrap().fitted, 1);
    let read = read(&tape.bytes());
    let changed = &read.pictures[1];
    assert!(!changed.own_colours);
    assert_eq!(changed.place, [10, 10, 11, 21]);
    // of the 231 pixels of the rectangle, the two that changed and no other
    assert_eq!(changed.numbers.iter().filter(|&&n| Some(n) != changed.leaves).count(), 2);
    let shown = shown(&read);
    assert_eq!((0..64 * 64).filter(|&at| shown[0][at] != shown[1][at]).collect::<Vec<_>>(), [10 * 64 + 10, 30 * 64 + 20]);
}

#[test]
fn a_few_pixels_of_strong_colours_keep_them_beside_a_floor_of_many_shades() {
    // a floor of 2000 shades, 50 pixels of each, and eight strong colours of 20 pixels each, as dots and arrows are
    let mut picture: Vec<Rgb> = Vec::new();
    for shade in 0..2000u32 {
        let colour = (shade % 20 * 8 + 4) << 16 | (shade / 20 % 20 * 8 + 4) << 8 | (shade / 400 * 8 + 4);
        picture.extend(std::iter::repeat(colour).take(50));
    }
    let strong: [Rgb; 8] = [0xFF2020, 0x20FF20, 0x2020FF, 0xFFDC3C, 0x46E6F0, 0xFF8C28, 0xFAFAFA, 0xE040E0];
    for colour in strong {
        picture.extend(std::iter::repeat(colour).take(20));
    }
    let mut palette = fit(&picture);
    for colour in strong {
        assert_eq!(palette.colours[palette.nearest(colour) as u8 as usize], parts(colour).map(|part| part as u8), "{colour:#08x} is shown as another colour");
    }
}

#[test]
fn colours_are_fitted_exactly_where_there_are_few_and_flat_ones_stay_flat() {
    // a wall of one colour beside a gradient of many: the wall keeps its own colour
    let wall: Rgb = 43 << 16 | 48 << 8 | 59;
    let mut seed = 11;
    let picture: Vec<Rgb> = (0..40_000u32).map(|at| if at % 200 < 120 { wall } else { noise(&mut seed) & 0xFF_FFFF }).collect();
    let mut palette = fit(&picture);
    assert_eq!(palette.used, 255);
    assert_eq!(palette.colours[palette.nearest(wall) as u8 as usize], [43, 48, 59]);
    // and a picture of 200 colours has every one of them
    let few: Vec<Rgb> = (0..200u32).map(|n| (n % 6 * 50) << 16 | (n / 6 % 6 * 50) << 8 | (n / 36 * 40)).collect();
    let mut palette = fit(&few);
    assert_eq!(palette.used, 200);
    for colour in few {
        assert_eq!(palette.colours[palette.nearest(colour) as u8 as usize], parts(colour).map(|part| part as u8));
    }
}

#[test]
fn a_smaller_picture_is_the_rounded_average_of_whole_squares() {
    // 5 by 4, halved: the fifth column is dropped
    let pixels = picture(5, 4, |x, y| [(x + 10 * y) as u8, 255, if (x + y) % 2 == 0 { 0 } else { 3 }]);
    let mut small = Vec::new();
    assert_eq!(shrink(5, 4, &pixels, 2, &mut small), (2, 2));
    // red: (0 + 1 + 10 + 11) / 4 = 5.5, rounded up; blue: 6 / 4 = 1.5, rounded up
    assert_eq!(small, [6 << 16 | 255 << 8 | 2, 8 << 16 | 255 << 8 | 2, 26 << 16 | 255 << 8 | 2, 28 << 16 | 255 << 8 | 2]);
    // by three: one pixel, the average of nine
    let pixels = picture(3, 3, |x, y| [(x + 3 * y) as u8 * 10, 0, 7]);
    assert_eq!(shrink(3, 3, &pixels, 3, &mut small), (1, 1));
    assert_eq!(small, [40 << 16 | 7]);
    // and at full size nothing is averaged
    assert_eq!(shrink(3, 3, &pixels, 1, &mut small), (3, 3));
    assert_eq!(small[4], 40 << 16 | 7);
}

// ------------------------------------------------------------ time

#[test]
fn pictures_are_taken_by_the_clock_whatever_the_rate_of_frames() {
    // 20 a second, for one second of frames at each of three rates
    let taken = |frame_ms: f64| -> Vec<f64> {
        let mut pace = Pace::new(50.0, 0.0);
        (0..).map(|frame| frame as f64 * frame_ms).take_while(|at| *at < 999.0).filter(|at| pace.due(*at)).collect()
    };
    assert_eq!(taken(1000.0 / 60.0).len(), 20, "at 60 frames a second");
    assert_eq!(taken(1000.0 / 144.0).len(), 20, "at 144 frames a second");
    // frames slower than the rate: each is taken, and none twice to make up
    assert_eq!(taken(180.0), [0.0, 180.0, 360.0, 540.0, 720.0, 900.0]);
    // one slow frame among quick ones costs the pictures it covered and moves no other
    let mut pace = Pace::new(50.0, 0.0);
    let frames = [0.0, 16.0, 33.0, 50.0, 400.0, 416.0, 433.0, 450.0, 466.0, 483.0, 500.0];
    assert_eq!(frames.into_iter().filter(|at| pace.due(*at)).collect::<Vec<_>>(), [0.0, 50.0, 400.0, 450.0, 500.0]);
}

#[test]
fn a_recording_plays_for_as_long_as_it_took_however_late_its_pictures_came() {
    // pictures that all differ, taken when slow frames let them be
    let tape = Tape::default();
    let mut film = Film::new(tape.clone(), 1, 5);
    let times = [0.0, 52.0, 97.0, 431.0, 449.0, 1003.0];
    for (n, at_ms) in times.into_iter().enumerate() {
        film.add(4, 4, &picture(4, 4, |x, y| [(n * 40) as u8, x as u8, y as u8]), at_ms).unwrap();
    }
    let totals = film.finish(1100.0).unwrap();
    let read = read(&tape.bytes());
    let shown: Vec<u16> = read.pictures.iter().map(|p| p.hundredths).collect();
    // each for the time until the next, to the hundredth, with no rounding carried over
    assert_eq!(shown, [5, 5, 33, 2, 55, 10]);
    assert_eq!(shown.iter().map(|&h| h as u64).sum::<u64>(), 110);
    assert_eq!(totals.hundredths, 110);
}

#[test]
fn a_recording_is_named_by_the_date_and_time() {
    assert_eq!(name_at(1_700_000_000), "brickloft-2023-11-14-221320.gif");
    // the last day of February in a leap year, and the first second of a year
    assert_eq!(name_at(1_709_164_800 + 86_399), "brickloft-2024-02-29-235959.gif");
    assert_eq!(name_at(1_767_225_600), "brickloft-2026-01-01-000000.gif");
    assert_eq!(name_at(0), "brickloft-1970-01-01-000000.gif");
}

// ------------------------------------------------------------ bounds, and what goes wrong

/// Pictures of a window 32 by 32 that are all different, and noisy
/// enough not to compress to nothing.
fn busy(n: usize) -> Vec<[u8; 4]> {
    let mut seed = n as u64 + 1;
    picture(32, 32, |_, _| [(noise(&mut seed) % 256) as u8, (noise(&mut seed) % 256) as u8, 0])
}

/// Run the second thread's work on pictures taken at the times given.
fn worked(tape: &Tape, limits: Limits, times: &[f64], stopped_ms: Option<f64>) -> Done {
    let (pictures, taken) = sync_channel(times.len());
    let shared = Shared::default();
    for (n, at_ms) in times.iter().enumerate() {
        shared.waiting.fetch_add(1, Ordering::Relaxed);
        pictures.send(Taken { wide: 32, tall: 32, pixels: busy(n), at_ms: *at_ms }).unwrap();
    }
    *shared.stopped_ms.lock().unwrap() = stopped_ms;
    drop(pictures);
    work(Film::new(tape.clone(), 1, 5), taken, &shared, limits)
}

#[test]
fn a_recording_stops_by_itself_at_its_longest() {
    let tape = Tape::default();
    let done = worked(&tape, Limits { ms: 1000.0, bytes: u64::MAX }, &[5000.0, 5400.0, 5800.0, 6200.0, 6600.0], None);
    assert_eq!(done.ended, Ended::Time);
    // the pictures taken within the second, played for the second exactly
    assert_eq!((done.totals.pictures, done.totals.hundredths), (3, 100));
    let read = read(&tape.bytes());
    assert!(read.ended);
    assert_eq!(read.pictures.iter().map(|p| p.hundredths).collect::<Vec<_>>(), [40, 40, 20]);
    // stopped by hand a moment past its longest, it is no longer than that either
    let done = worked(&Tape::default(), Limits { ms: 1000.0, bytes: u64::MAX }, &[0.0, 400.0], Some(1016.0));
    assert_eq!((done.ended, done.totals.hundredths), (Ended::Time, 100));
    // and stopped before, it ends when it was stopped
    let done = worked(&Tape::default(), Limits { ms: 1000.0, bytes: u64::MAX }, &[0.0, 400.0], Some(700.0));
    assert_eq!((done.ended, done.totals.hundredths), (Ended::Asked, 70));
}

#[test]
fn a_recording_that_is_sent_nothing_more_still_ends_at_its_longest() {
    // the frame loop goes quiet without stopping the recording: the sender is kept, and nothing sent
    let tape = Tape::default();
    let (pictures, taken) = sync_channel(1);
    let shared = Arc::new(Shared::default());
    shared.waiting.fetch_add(1, Ordering::Relaxed);
    pictures.send(Taken { wide: 32, tall: 32, pixels: busy(0), at_ms: 0.0 }).unwrap();
    let (theirs, into) = (shared.clone(), tape.clone());
    let worker = std::thread::spawn(move || work(Film::new(into, 1, 5), taken, &theirs, Limits { ms: 200.0, bytes: u64::MAX }));
    let done = worker.join().unwrap();
    assert_eq!((done.ended, done.totals.pictures, done.totals.hundredths), (Ended::Time, 1, 20));
    assert!(read(&tape.bytes()).ended);
    drop(pictures);
}

#[test]
fn a_recording_stops_by_itself_at_its_largest() {
    let tape = Tape::default();
    let times: Vec<f64> = (0..40).map(|n| n as f64 * 50.0).collect();
    let done = worked(&tape, Limits { ms: f64::MAX, bytes: 6000 }, &times, None);
    assert_eq!(done.ended, Ended::Size);
    let file = tape.bytes();
    // (a picture of 32 by 32 of noise is about 1300 bytes, and 800 more with colours of its own: it stops within one picture of the bound)
    assert!(done.totals.pictures < 10 && (6000..8200).contains(&file.len()), "{} pictures, {} bytes", done.totals.pictures, file.len());
    let read = read(&file);
    assert!(read.ended && read.pictures.len() == done.totals.pictures as usize);
}

#[test]
fn a_disk_that_fills_ends_the_recording_with_the_reason_and_no_panic() {
    let tape = Tape { room: Some(3000), ..Tape::default() };
    let times: Vec<f64> = (0..10).map(|n| n as f64 * 50.0).collect();
    let done = worked(&tape, Limits::default(), &times, None);
    assert_eq!(done.ended, Ended::Failed("no space left on the disk".into()));
    // and through the editor's own hold on a recording it is said in words
    let mut controls = Controls::default();
    controls.start_into(Tape { room: Some(3000), ..Tape::default() }, PathBuf::from("the-recording.gif"), true, 0.0);
    for n in 0..10 {
        controls.give(32, 32, || busy(n), n as f64 * 50.0);
        // (given no faster than they are worked on, so that none is skipped)
        while controls.running.as_ref().is_some_and(|r| r.shared.waiting.load(Ordering::Relaxed) > 0 && !r.worker.is_finished()) {
            std::thread::yield_now();
        }
    }
    let Some(Said::Failed(said)) = controls.wait(500.0) else { panic!("a recording that could not be written was not said to have failed") };
    assert!(said.contains("no space left on the disk") && said.contains("the-recording.gif"), "{said}");
}

#[test]
fn a_folder_that_cannot_be_written_to_is_said_and_nothing_is_started() {
    let nowhere = std::env::temp_dir().join(format!("brickloft-gif-test-{}", std::process::id())).join("not").join("made");
    let mut controls = Controls::default();
    let said = controls.start_in(&nowhere, true, 0.0).expect_err("a recording was started in a folder that is not there");
    assert!(said.starts_with("No recording: could not make") && said.contains("brickloft-") && !controls.recording(), "{said}");
}

#[test]
fn pictures_are_skipped_and_never_waited_for_when_the_second_thread_falls_behind() {
    // the second thread is held at its first write, as by a disk that has stopped answering
    let gate = Arc::new((Mutex::new(false), std::sync::Condvar::new()));
    let tape = Tape { held_until: Some(gate.clone()), ..Tape::default() };
    let mut controls = Controls::default();
    controls.start_into(tape.clone(), PathBuf::from("held.gif"), true, 0.0);
    let mut read_back = 0;
    controls.give(32, 32, || { read_back += 1; busy(0) }, 0.0);
    while !tape.held.load(Ordering::Relaxed) {
        std::thread::yield_now();
    }
    let began = Instant::now();
    for n in 1..50 {
        controls.give(32, 32, || { read_back += 1; busy(n) }, n as f64 * 50.0);
    }
    let took = began.elapsed();
    let running = controls.running.as_ref().unwrap();
    let counted = (running.given, running.skipped, read_back);
    // (let go before anything is held to, so that a failure here does not leave the thread waiting for ever)
    *gate.0.lock().unwrap() = true;
    gate.1.notify_all();
    assert!(took < Duration::from_secs(2), "handing pictures over waited for the second thread");
    // one being worked on and the queue full: everything after is skipped, without being read
    assert_eq!(counted, (QUEUE as u32 + 1, 50 - QUEUE as u32 - 1, QUEUE + 1));
    let Some(Said::Done(said)) = controls.wait(2500.0) else { panic!("the recording was not finished") };
    // the last picture written is shown for all the time of those skipped after it
    let read = read(&tape.bytes());
    assert!(read.ended, "{said}");
    assert_eq!(read.pictures.iter().map(|p| p.hundredths).collect::<Vec<_>>(), [5, 5, 240]);
}

#[test]
fn a_recording_is_made_in_a_folder_and_closed_when_the_editor_is() {
    let folder = std::env::temp_dir().join(format!("brickloft-gif-test-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut controls = Controls::default();
    (controls.size, controls.rate) = (1, 1);
    let said = controls.start_in(&folder, false, 100.0).unwrap();
    let path = PathBuf::from(said.strip_prefix("Recording to ").expect(&said));
    assert_eq!(path.parent(), Some(folder.as_path()));
    // one recording at a time
    assert!(controls.start_in(&folder, false, 100.0).is_err_and(|e| e.contains("already")));
    // pictures are taken for the view alone, as asked, when they are due
    assert!(!controls.wants(true, 100.0) && controls.wants(false, 100.0));
    controls.give(32, 32, || busy(0), 100.0);
    assert!(!controls.wants(false, 120.0) && controls.wants(false, 150.0));
    controls.give(32, 32, || busy(1), 150.0);
    assert_eq!(controls.status(1100.0).map(|s| (s.seconds, s.pictures)), Some((1.0, 2)));
    // the window minimised has no size: nothing is taken, and the recording goes on
    assert!(controls.wants(false, 200.0));
    controls.give(0, 0, || panic!("a window of no size was read back"), 200.0);
    assert!(controls.recording());
    // the window made larger: a GIF is one size, so the recording ends
    assert!(controls.wants(false, 250.0));
    controls.give(40, 32, || busy(2), 250.0);
    assert!(!controls.recording() && controls.status(250.0).is_none());
    let Some(Said::Done(said)) = controls.wait(250.0) else { panic!("nothing was said of the recording") };
    assert!(said.starts_with("Recording stopped because the window changed size") && said.contains(&path.display().to_string()), "{said}");
    let read_back = read(&std::fs::read(&path).unwrap());
    // at half size, and for as long as it ran
    assert_eq!((read_back.wide, read_back.tall, read_back.pictures.len(), read_back.ended), (16, 16, 2, true));
    assert_eq!(read_back.pictures.iter().map(|p| p.hundredths).collect::<Vec<_>>(), [5, 10]);

    // a recording still running when the editor closes is finished as it closes
    let said = controls.start_in(&folder, true, 0.0).unwrap();
    let path = PathBuf::from(said.strip_prefix("Recording to ").unwrap());
    controls.give(32, 32, || busy(0), 0.0);
    controls.give(32, 32, || busy(1), 50.0);
    drop(controls);
    let read_back = read(&std::fs::read(&path).unwrap());
    assert!(read_back.ended && read_back.pictures.len() == 2);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn a_recording_ends_itself_in_the_frame_loop_at_its_longest_and_one_with_no_pictures_leaves_no_file() {
    let folder = std::env::temp_dir().join(format!("brickloft-gif-test-b-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut controls = Controls::bounded(Limits { ms: 300.0, bytes: u64::MAX });
    controls.start_in(&folder, true, 0.0).unwrap();
    controls.give(32, 32, || busy(0), 0.0);
    controls.give(32, 32, || busy(1), 150.0);
    assert_eq!(controls.poll(200.0), None);
    // past its longest: stopped, and said once the file is finished
    let mut said = controls.poll(310.0);
    assert!(!controls.recording());
    while said.is_none() {
        std::thread::yield_now();
        said = controls.poll(320.0);
    }
    let Some(Said::Done(said)) = said else { panic!() };
    assert!(said.starts_with("Recording stopped at 0 seconds, the longest it may be, and saved to") && said.contains("(0.3 seconds, 2 pictures"), "{said}");
    // started and stopped with nothing drawn between
    let said = controls.start_in(&folder, true, 1000.0).unwrap();
    let path = PathBuf::from(said.strip_prefix("Recording to ").unwrap());
    assert_eq!(controls.wait(1500.0), Some(Said::Done("Nothing was recorded: the window was not drawn while the recording ran".into())));
    assert!(!path.exists());
    // a recording under way keeps the bounds it began with, whatever the slider is moved to
    controls.start_in(&folder, true, 2000.0).unwrap();
    controls.give(32, 32, || busy(0), 2000.0);
    controls.set_longest(10.0);
    let mut said = controls.poll(2310.0);
    while said.is_none() {
        std::thread::yield_now();
        said = controls.poll(2320.0);
    }
    assert!(matches!(&said, Some(Said::Done(said)) if said.starts_with("Recording stopped at 0 seconds")), "{said:?}");
    std::fs::remove_dir_all(&folder).unwrap();
}

/// **Longest recording** (the user, 2026-11-20: "maximum length in
/// minutes configurable with a slider"): held to half a minute to ten,
/// with the largest file scaled with it and said.
#[test]
fn the_longest_recording_is_held_to_its_range_and_the_largest_file_grows_with_it() {
    let mut controls = Controls::default();
    assert_eq!((controls.longest(), controls.limits()), (1.0, Limits { ms: 60_000.0, bytes: 64 << 20 }));
    assert_eq!(controls.limits().said(), "1 minute or 64.0 MB");
    controls.set_longest(5.0);
    assert_eq!((controls.longest(), controls.limits()), (5.0, Limits { ms: 300_000.0, bytes: 320 << 20 }));
    assert_eq!(controls.limits().said(), "5 minutes or 320.0 MB");
    controls.set_longest(2.5);
    assert_eq!(controls.limits().said(), "2.5 minutes or 160.0 MB");
    controls.set_longest(0.1);
    assert_eq!((controls.longest(), controls.limits().said()), (0.5, "30 seconds or 32.0 MB".to_string()));
    controls.set_longest(60.0);
    assert_eq!(controls.longest(), 10.0);
    controls.set_longest(f64::NAN);
    assert_eq!(controls.longest(), USUAL_LONGEST_MINUTES);
}

/// A saved recording is put on the clipboard as a file, and what is
/// said of it says so (the user, 2026-11-20: "when I finish recording
/// a GIF ... clipboard automatically?"). (The clipboard is kept and
/// put back: see `send`'s tests.)
#[cfg(windows)]
#[test]
fn a_saved_recording_is_copied_to_the_clipboard_as_a_file() {
    use clipboard_win::{formats, Getter};
    let _kept = crate::send::tests::Kept::take();
    let folder = std::env::temp_dir().join(format!("brickloft-gif-test-c-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut controls = Controls::default();
    controls.clipboard = true;
    let said = controls.start_in(&folder, true, 0.0).unwrap();
    let path = PathBuf::from(said.strip_prefix("Recording to ").unwrap());
    controls.give(32, 32, || busy(0), 0.0);
    controls.give(32, 32, || busy(1), 50.0);
    let Some(Said::Done(said)) = controls.wait(500.0) else { panic!("nothing was said of the recording") };
    assert!(said.starts_with("Recording saved to") && said.ends_with("and copied to the clipboard as a file"), "{said}");
    let mut files: Vec<String> = Vec::new();
    {
        let _open = clipboard_win::Clipboard::new_attempts(10).unwrap();
        formats::FileList.read_clipboard(&mut files).expect("no file list is on the clipboard");
    }
    assert_eq!(files, [path.display().to_string()]);
    std::fs::remove_dir_all(&folder).unwrap();
}
