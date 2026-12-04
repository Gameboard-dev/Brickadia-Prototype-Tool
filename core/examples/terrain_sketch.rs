//! Height maps of Randomize's ground, as pictures: for looking at the
//! terrain a landscape is composed on without building its bricks.
//!
//!   cargo run --release -p brickloft-core --example terrain_sketch -- <folder> <tag> [long wide seed]...
//!
//! For each landscape given (by default 216 by 144, 500 by 400 and 1000 by
//! 800, each for seeds 1 to 3) it writes two pictures into `folder`, a cell
//! to a pixel: `{tag}-{long}x{wide}-s{seed}-grey.png`, the ground's height
//! from black (the lowest) to white (the highest), and `...-shade.png`, the
//! same ground lit from the north-west (hillshade) with its water blue and
//! its cliffs of rock brown, which is what shows slopes and valleys. The
//! lawn is a new one's settings (`Grass::usual`) with square corners. It
//! prints each ground's lowest and highest cells and how many of its cells
//! are under water.
//!
//! The PNG files are written by hand, uncompressed (stored deflate blocks,
//! <https://www.rfc-editor.org/rfc/rfc1951#section-3.2.4>), so that the core
//! needs no picture crate for an example.

use brickloft_core::grass::{land, Grass};
use brickloft_core::spec::{Form, Spec};
use brickloft_core::DVec3;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(folder), Some(tag)) = (args.first(), args.get(1)) else {
        eprintln!("usage: terrain_sketch <folder> <tag> [long wide seed]...");
        std::process::exit(2);
    };
    let (sets, rest): (Vec<&String>, Vec<&String>) = args[2..].iter().partition(|a| a.contains('='));
    let number = |key: &str| sets.iter().find_map(|a| a.strip_prefix(key)?.strip_prefix('=')?.parse::<i32>().ok());
    let given: Vec<f64> = rest.into_iter().map(|a| a.parse().expect("a number")).collect();
    let lawns: Vec<(f64, f64, u64)> = if given.len() >= 3 {
        given.chunks_exact(3).map(|c| (c[0], c[1], c[2] as u64)).collect()
    } else {
        [(216.0, 144.0), (500.0, 400.0), (1000.0, 800.0)].iter().flat_map(|&(l, w)| (1..=3u64).map(move |s| (l, w, s))).collect()
    };
    std::fs::create_dir_all(folder).expect("could not make the folder");
    for (long, wide, seed) in lawns {
        let corners = [(-long / 2.0, -wide / 2.0), (long / 2.0, -wide / 2.0), (long / 2.0, wide / 2.0), (-long / 2.0, wide / 2.0)];
        let lawn = Spec { form: Form::Landscape, points: corners.iter().map(|(x, y)| DVec3::new(x + 0.5, y + 0.5, 0.5)).collect(), closed: true, protrude: true, radius: 0.0, grass: Grass { facing: 0, river: number("river").unwrap_or(Grass::usual().river), relief: number("relief").unwrap_or(100), rough: number("rough").unwrap_or(Grass::usual().rough), ..Grass::usual() }, ..Spec::default() };
        let lawn = land::settings(&lawn);
        let made = land::compose(&lawn, seed, Some(0)).expect("no landscape");
        // (and the terrain alone, with nothing laid on it, where the landscape has one: `{tag}-bare-...`)
        let bare = made.pulls.first().filter(|(_, by)| brickloft_core::spec::is_terrain(*by)).map(|t| (format!("{tag}-bare"), vec![*t]));
        for (tag, pulls) in std::iter::once((tag.clone(), made.pulls.clone())).chain(bare) {
        let spec = Spec { pulls, ..lawn.clone() }.snapped();
        let ground = brickloft_core::spec::lawn_ground(&spec).expect("no ground");
        let (lo, hi) = ground.cells();
        let (w, h) = ((hi[0] - lo[0]) as usize, (hi[1] - lo[1]) as usize);
        // (the height as the bricks show it: the soil's top, or the water's over it)
        let (mut top, mut exact) = (vec![f64::NAN; w * h], vec![0.0; w * h]);
        let (mut wet, mut rock, mut least, mut most) = (vec![false; w * h], vec![false; w * h], f64::MAX, f64::MIN);
        for j in 0..h {
            for i in 0..w {
                let Some(place) = ground.at(lo[0] + i as i32, lo[1] + j as i32).filter(|p| p.covered) else { continue };
                let c = j * w + i;
                top[c] = place.water.map_or(place.top, |level| level.max(place.top)) as f64;
                wet[c] = place.water.is_some();
                rock[c] = place.cliff == 2;
                exact[c] = place.height;
                (least, most) = (least.min(top[c]), most.max(top[c]));
            }
        }
        let name = |what: &str| format!("{folder}/{tag}-{long}x{wide}-s{seed}-{what}.png");
        // (north up: the picture's rows go down the y axis from its highest)
        let grey: Vec<[u8; 3]> = (0..w * h).map(|k| { let (i, j) = (k % w, h - 1 - k / w); let t = top[j * w + i]; if t.is_nan() { [0, 0, 40] } else { let v = (255.0 * (t - least) / (most - least).max(1.0)) as u8; [v, v, v] } }).collect();
        write_png(&name("grey"), w, h, &grey);
        let at = |i: usize, j: usize| { let t = top[j.min(h - 1) * w + i.min(w - 1)]; if t.is_nan() { 0.0 } else { t } };
        let shade: Vec<[u8; 3]> = (0..w * h).map(|k| {
            let (i, j) = (k % w, h - 1 - k / w);
            let c = j * w + i;
            if top[c].is_nan() {
                return [0, 0, 40];
            }
            // (light from the north-west and 45 degrees up, on the slope worked out from the four neighbours)
            let (dx, dy) = ((at(i + 1, j) - at(i.saturating_sub(1), j)) / 2.0, (at(i, j + 1) - at(i, j.saturating_sub(1))) / 2.0);
            let n = DVec3::new(-dx, -dy, 1.0).normalize();
            let lit = n.dot(DVec3::new(-1.0, 1.0, 1.4142).normalize()).max(0.0);
            let base = if wet[c] { [70.0, 120.0, 220.0] } else if rock[c] { [150.0, 120.0, 95.0] } else { [140.0, 190.0, 110.0] };
            let high = (top[c] - least) / (most - least).max(1.0);
            base.map(|b| (b * (0.35 + 0.75 * lit) * (0.8 + 0.3 * high)).min(255.0) as u8)
        }).collect();
        write_png(&name("shade"), w, h, &shade);
        let water = wet.iter().filter(|w| **w).count();
        // (How much of it is level, a dry cell with its eight neighbours at its own height, and under water, as shares of the
        // landscape; and its mean height in five rings from its middle out to its edge, as shares of its highest, which a bowl,
        // high ground round a low middle, shows as rising outward: the two weak points of terrain88's sketches.)
        let (mut level, mut covered, mut rings, mut plantable) = (0usize, 0usize, [(0.0f64, 0usize); 5], 0usize);
        for j in 1..h.saturating_sub(1) {
            for i in 1..w.saturating_sub(1) {
                let c = j * w + i;
                if top[c].is_nan() {
                    continue;
                }
                covered += 1;
                // (by the ground's own height, before it is cut into whole cells: on a gentle slope most cells' tops are their neighbours')
                let round = [(0, 1), (2, 1), (1, 0), (1, 2), (0, 0), (2, 0), (0, 2), (2, 2)].map(|(a, b): (usize, usize)| exact[(j + b - 1) * w + i + a - 1]);
                level += (!wet[c] && round.iter().all(|r| (r - exact[c]).abs() < 0.02)) as usize;
                // (and where a plant may stand by its slope and skin, as `land::planting` asks: dry, no cliff, rising no more than 0.45 a cell)
                let (x, y) = (lo[0] + i as i32, lo[1] + j as i32);
                plantable += (!wet[c] && !rock[c] && ground.at(x, y).is_some_and(|p| p.cliff == 0 && !p.stream) && ground.slope(x, y).is_some_and(|s| s.length() <= 0.45)) as usize;
                let r = ((i as f64 + 0.5 - w as f64 / 2.0).abs() / (long / 2.0)).max((j as f64 + 0.5 - h as f64 / 2.0).abs() / (wide / 2.0));
                let ring = &mut rings[((r * 5.0) as usize).min(4)];
                *ring = (ring.0 + (top[c] - least) / (most - least).max(1.0), ring.1 + 1);
            }
        }
        let rings: Vec<String> = rings.iter().map(|(sum, n)| format!("{:.2}", sum / (*n).max(1) as f64)).collect();
        println!("{tag} {long}x{wide} seed {seed}: heights {least} to {most}, {water} cells of water ({:.0}%), {:.0}% level, {:.0}% plantable, rings {}, {} touches, fall {:?}", 100.0 * water as f64 / covered.max(1) as f64, 100.0 * level as f64 / covered.max(1) as f64, 100.0 * plantable as f64 / covered.max(1) as f64, rings.join(" "), spec.pulls.len(), made.fall);
        }
    }
}

/// Write rows of pixels (`w` by `h`, from the top) to a PNG file, uncompressed.
fn write_png(path: &str, w: usize, h: usize, pixels: &[[u8; 3]]) {
    let mut raw = Vec::with_capacity(h * (1 + 3 * w));
    for row in pixels.chunks_exact(w) {
        raw.push(0);
        row.iter().for_each(|p| raw.extend_from_slice(p));
    }
    // zlib: a header, stored blocks of at most 65,535 bytes, and the Adler-32 of the data
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (k, block) in blocks.iter().enumerate() {
        z.push((k + 1 == blocks.len()) as u8);
        let n = block.len() as u16;
        z.extend_from_slice(&n.to_le_bytes());
        z.extend_from_slice(&(!n).to_le_bytes());
        z.extend_from_slice(block);
    }
    let (a, b) = raw.iter().fold((1u32, 0u32), |(a, b), &x| ((a + x as u32) % 65_521, (b + (a + x as u32) % 65_521) % 65_521));
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut file = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::new();
    header.extend_from_slice(&(w as u32).to_be_bytes());
    header.extend_from_slice(&(h as u32).to_be_bytes());
    header.extend_from_slice(&[8, 2, 0, 0, 0]);
    for (kind, data) in [(b"IHDR", header), (b"IDAT", z), (b"IEND", Vec::new())] {
        file.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut crc_of = kind.to_vec();
        crc_of.extend_from_slice(&data);
        file.extend_from_slice(&crc_of);
        file.extend_from_slice(&crc32(&crc_of).to_be_bytes());
    }
    std::fs::write(path, file).unwrap_or_else(|e| panic!("could not write {path}: {e}"));
}

/// The CRC-32 a PNG chunk ends with (<https://www.w3.org/TR/png/#5CRC-algorithm>).
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if crc & 1 != 0 { 0xEDB8_8320 ^ (crc >> 1) } else { crc >> 1 };
        }
    }
    !crc
}
