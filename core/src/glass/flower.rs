//! The Rose subject: the original rose of stained glass, a flower of
//! petals about a gold middle, drawn by rule, coloured and cut as it was
//! before the measured roses (commit 43a60bb), kept beside them as a
//! subject of its own (the user, 2026-11-23: "I liked the original stained
//! glass design with the rose flower. Can we keep it in addition to the
//! new one?").
//!
//! It is the old code, recovered from git and changed only where the code
//! round it has moved: the border's pieces come from the shared
//! [`bordered`], whose groups are coloured here as the old border was
//! (ruby and blue in turn, gold at a box's corners). It keeps its own cut
//! and its own colours, so it takes neither Rose, Tracery nor Period
//! (the panel shows them only for Floral), and a test pins it brick for
//! brick to what 43a60bb built (`tests_stained::the_rose_is_built_as_before`).

use super::stained::{bordered, from_edge, mix, Canvas, Outline, Picture, Place, BLUE, DEEP, EMERALD, GOLD, LEAF, LEAST_PIECE, OUTSIDE, PALE, RUBY, VIOLET};
use glam::DVec2;

/// The choices the seed makes for a picture, so that Another gives another
/// rose.
struct Choices {
    seed: u64,
}

impl Choices {
    /// One of `n`, for the choice named `what`.
    fn one(&self, what: u64, n: u64) -> u64 {
        mix(self.seed, what) % n
    }
}

/// A rose window's flower about `(0, cy)` of radius `r`, or `None` outside
/// it. Measured from straight up, so the flower is its own mirror image
/// left to right.
///
/// Laid out as a real rose window is divided. Measured by program on two
/// photographed rose windows (2026-11-19), the lead runs all the way round
/// at about a quarter and a half of the radius, and its pattern round the
/// window grows finer outward: 6 then 8 then 24 about one, 4 then 8 then 16
/// about the other. And most of a church window's glass is clear or pale
/// (see [`CHURCH_SHARES`]). So the flower is a blue boss in a gold middle
/// to a quarter of the radius; a ring of petals out to a half, on clear
/// glass; a second ring of petals between them out to 0.84, on clear glass
/// again; and outside that a band of medallions three to a petal, the
/// finest division, alternately ruby and gold on deep blue. The first rose
/// had a coloured ground and a green wreath, and read as a flower on a
/// plate more than as a window.
///
/// The seed chooses 4, 6 or 8 petals, of those that leave a petal at least
/// 6 cells across half way out (`cells` is the flower's radius in cells):
/// narrower, a petal is a strip of lead with a cell of glass in it. Twelve,
/// once offered, is in neither window measured.
fn rose(p: DVec2, cy: f64, r: f64, cells: f64, c: &Choices) -> Option<u8> {
    let d = (p - DVec2::new(0.0, cy)) / r;
    let at = d.length();
    if at > 1.0 {
        return None;
    }
    let fits: Vec<f64> = [4.0, 6.0, 8.0].into_iter().filter(|n| std::f64::consts::PI * cells * 0.55 / n >= 6.0).collect();
    let petals = if fits.is_empty() { 4.0 } else { fits[c.one(1, fits.len() as u64) as usize] };
    let angle = d.x.atan2(d.y);
    let (petal, second) = [(RUBY, BLUE), (BLUE, RUBY), (BLUE, GOLD), (RUBY, VIOLET)][c.one(2, 4) as usize];
    // (the medallions: three to a petal where a medallion is still 4 cells round, as few as one to a petal on a small window)
    let band = [3.0, 2.0, 1.0].into_iter().find(|k| std::f64::consts::TAU * 0.92 * cells / (k * petals) >= 4.0).unwrap_or(1.0) * petals;
    Some(if at < 0.09 && cells * 0.09 >= 1.5 {
        BLUE
    } else if at < 0.25 {
        GOLD
    } else if at < 0.5 {
        if at < 0.25 + 0.27 * (petals * angle / 2.0).cos().abs().sqrt() { petal } else { PALE }
    } else if at < 0.84 {
        if at < 0.42 + 0.4 * (petals * angle / 2.0).sin().abs().sqrt() { second } else { PALE }
    } else if at < 0.88 {
        DEEP
    } else {
        // (a medallion in each of `band` sectors, round about the middle of the band)
        let sector = std::f64::consts::TAU / band;
        let k = ((angle + std::f64::consts::PI) / sector).floor();
        let middle = -std::f64::consts::PI + (k + 0.5) * sector;
        let centre = DVec2::new(middle.sin(), middle.cos()) * 0.94;
        if (d - centre).length() < (0.94 * sector * 0.32).max(0.055_f64) {
            if (k as i64).rem_euclid(2) == 0 { RUBY } else { GOLD }
        } else {
            DEEP
        }
    })
}

/// The Floral subject: a rose window (see [`rose`]) at the middle of a
/// face, or at the head of a tall one with its stem and leaves below, on a
/// ground of deep blue or blue.
fn floral(p: DVec2, place: &Place, outline: Outline, c: &Choices) -> u8 {
    let tall = outline != Outline::Round && place.tall > 2.2;
    let (cy, r) = if tall { (place.tall - 1.0, 0.92) } else { (place.tall / 2.0, (place.tall / 2.0).min(1.0) * 0.96) };
    if let Some(colour) = rose(p, cy, r, r * place.half, c) {
        return colour;
    }
    let ground = if c.one(2, 4) % 2 == 0 { DEEP } else { BLUE };
    if tall && p.y < cy - r {
        // a stem up the middle, with leaves on alternate sides, each a narrow ellipse tilted up
        if p.x.abs() < 0.08 {
            return EMERALD;
        }
        let step = 0.7;
        let k = (p.y / step).floor();
        let side = if k as i64 % 2 == 0 { 1.0 } else { -1.0 };
        let base = DVec2::new(side * 0.36, k * step + step / 2.0);
        let q = p - base;
        let (u, v) = ((q.x * 0.8 + q.y * 0.6 * side) / 0.3, (q.y * 0.8 - q.x * 0.6 * side) / 0.12);
        if u * u + v * v < 1.0 {
            return LEAF;
        }
    }
    // (on a square face, a small flower in each corner of the field)
    if outline == Outline::Square {
        let corner = DVec2::new(0.78, place.tall - 0.22);
        let q = DVec2::new(p.x.abs(), if p.y > place.tall / 2.0 { p.y } else { place.tall - p.y });
        if (q - corner).length() < 0.13 {
            return GOLD;
        }
    }
    ground
}

/// The Rose subject on `canvas`, from `seed`: its parts drawn by
/// rule, any speck of fewer than three cells joined to the part round it,
/// a border `border` cells wide round it cut into pieces, and every part
/// larger than two pieces of `piece` cut into pieces of about that size,
/// since glass comes in sheets of a limited size and a wide sky in one
/// piece is a pane and not stained glass.
///
/// Called by `stained::paint` for [`super::Subject::Rose`].
pub fn paint(canvas: &Canvas, seed: u64, piece: i32, border: i32) -> Picture {
    let (w, h) = (canvas.w, canvas.h);
    let Some(place) = Place::of(canvas) else { return Picture::of(w, h, &vec![None; w * h], |_| 0) };
    let c = Choices { seed };
    let mut part = vec![0u8; w * h];
    for i in (0..w * h).filter(|&i| canvas.inside[i]) {
        let p = place.at(i % w, i / w);
        part[i] = floral(p, &place, canvas.outline, &c);
    }
    // (specks: a patch of one or two cells, where an edge drawn by rule passes between cells, is lead and nothing else)
    let key: Vec<Option<u64>> = (0..w * h).map(|i| canvas.inside[i].then_some(part[i] as u64)).collect();
    let rough = Picture::of(w, h, &key, |k| k as u8);
    let mut size = vec![0u32; rough.colour.len()];
    for &p in rough.piece.iter().filter(|p| **p != OUTSIDE) {
        size[p as usize] += 1;
    }
    for i in 0..w * h {
        let p = rough.piece[i];
        if p == OUTSIDE || size[p as usize] >= 3 {
            continue;
        }
        let (x, y) = (i % w, i / w);
        let round: Vec<u8> = [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)].into_iter().filter(|(nx, ny)| *nx < w && *ny < h).map(|(nx, ny)| nx + w * ny).filter(|&n| rough.piece[n] != OUTSIDE && size[rough.piece[n] as usize] >= 3).map(|n| part[n]).collect();
        if let Some(most) = round.iter().copied().max_by_key(|c| round.iter().filter(|o| *o == c).count()) {
            part[i] = most;
        }
    }
    // the parts as they are now, to measure each and cut the large ones
    let key: Vec<Option<u64>> = (0..w * h).map(|i| canvas.inside[i].then_some(part[i] as u64)).collect();
    let parts = Picture::of(w, h, &key, |k| k as u8);
    let mut size = vec![0u32; parts.colour.len()];
    for &p in parts.piece.iter().filter(|p| **p != OUTSIDE) {
        size[p as usize] += 1;
    }
    let edge = from_edge(canvas);
    let piece = piece.max(LEAST_PIECE) as f64;
    let large = (3.0 * piece * piece) as u32;
    let mut keys = vec![None; w * h];
    for i in (0..w * h).filter(|&i| canvas.inside[i]) {
        let (x, y) = (i % w, i / w);
        let colour = part[i] as u64;
        keys[i] = Some(if (edge[i] as i32) <= border {
            // the border: its own pieces, whatever the picture under it
            let (k, which) = bordered(canvas, &place, x, y, border, piece);
            let colour = [RUBY, BLUE, GOLD][which];
            1 << 62 | (colour as u64) << 48 | k
        } else if size[parts.piece[i] as usize] > large {
            colour << 48 | (parts.piece[i] as u64) << 24 | cut(canvas.outline, &place, x, y, piece, seed)
        } else {
            colour << 48 | (parts.piece[i] as u64) << 24
        });
    }
    Picture::of(w, h, &keys, |k| (k >> 48 & 0xff) as u8)
}

/// Which piece of a large part a cell is in, about `piece` across: on a
/// box's face a square grid about the middle, as quarries are; in a round
/// window rings about the middle cut into pieces round each, as a rose
/// window's glass is cut, so that the cuts follow its curve; on any other a
/// division about scattered points (a Voronoi division, as the stepping
/// stones divide the ground), since there square pieces meet a curved edge
/// at slivers.
fn cut(outline: Outline, place: &Place, x: usize, y: usize, piece: f64, seed: u64) -> u64 {
    let p = DVec2::new(x as f64 + 0.5 - place.centre, y as f64 + 0.5 - place.bottom);
    if outline == Outline::Round {
        let q = p - DVec2::new(0.0, place.tall * place.half / 2.0);
        let ring = (q.length() / piece).floor();
        let round = (std::f64::consts::TAU * (ring + 0.5) * piece / piece).round().max(1.0);
        let k = ((q.y.atan2(q.x) / std::f64::consts::TAU + 0.5) * round).floor();
        return (ring as u64) << 24 | k as u64;
    }
    let cell = (p / piece + 0.5).floor();
    let key = |c: DVec2| ((c.x as i64 + 2048) as u64) << 12 | (c.y as i64 + 2048) as u64 & 0xfff;
    if outline == Outline::Square {
        return key(cell);
    }
    let point = |c: DVec2| {
        let k = key(c);
        c * piece + (DVec2::new((mix(seed, k) >> 11) as f64, (mix(seed ^ 1, k) >> 11) as f64) / (1u64 << 53) as f64 - 0.5) * piece * 0.8
    };
    let mut best = (f64::INFINITY, 0);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let c = cell + DVec2::new(dx as f64, dy as f64);
            let d = (point(c) - p).length_squared();
            if d < best.0 {
                best = (d, key(c));
            }
        }
    }
    best.1
}
