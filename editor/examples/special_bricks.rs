//! Take a prefab of the game's poles, round and octagonal bricks and
//! rounded microbricks through the editor and back: read each brick, make
//! it one of the editor's own (`brickloft_core::special`), write the lot
//! out again with the editor's exporter, and draw them as the editor does.
//!
//!   cargo run --release -p brickloft-editor --example special_bricks -- in.brz out.brz picture.png [turn] [tilt]
//!
//! Given `every` in place of a file, it makes its own: every piece at its
//! sizes, along each axis and upside down, in rows. Given `row`, one of
//! each standing upright in a row, the resizable ones at a size to see.
//!
//! It prints each brick as it was read and as it was written: its asset,
//! its size in its own frame, its middle in game units and its
//! orientation (direction times four plus rotation). The two are the same
//! for every brick, or it stops and says which differs: a brick the
//! editor would place in the wrong spot or turned the wrong way is found
//! here, before the game is asked. The file written is for pasting into
//! the game beside the one read, to see that the editor's picture of each
//! brick is the game's. Bricks of any other kind in the file are left out,
//! and said so.

use brdb::{BrickType, Brz, IntoReader};
use brickloft_core::shapes::{CellBrick, ORIENT, CUBE};
use brickloft_core::special::{Special, ALONG, ASSETS};
use brickloft_core::DVec3;
use brickloft_editor::state::Painted;

#[path = "support/canvas.rs"]
mod canvas;
use canvas::Canvas;

/// Pixels along a side of the picture.
const SIZE: usize = 1400;

/// One brick as a file has it: asset, size in its own frame, middle in units, orientation.
type Seen = (String, [i32; 3], [i32; 3], u8);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(from), Some(to), Some(picture)) = (args.first(), args.get(1), args.get(2)) else {
        eprintln!("usage: special_bricks <in.brz | every> <out.brz> <picture.png> [turn] [tilt]");
        std::process::exit(2);
    };
    let numbers: Vec<f64> = args[3..].iter().filter_map(|a| a.parse().ok()).collect();
    let read: Vec<(Seen, [u8; 3])> = if from == "every" { every() } else if from == "row" { row() } else { bricks_in(&std::fs::read(from).unwrap_or_else(|e| panic!("{from}: {e}"))) };
    // each brick as the editor's: its box in cells, and how far its middle is off the cells' lattice, in units
    let mut ours: Vec<Painted> = Vec::new();
    for ((name, size, middle, orientation), colour) in &read {
        let asset = ASSETS.iter().find(|a| a.name == name).expect("only the special bricks are kept");
        let perm = ORIENT[*orientation as usize].perm;
        // world axis i is the brick's own axis perm[i]
        let ext = [0, 1, 2].map(|i| size[perm[i] as usize]);
        // a middle at 2 * min + ext - 1, and the rest of it where the brick stands off the lattice
        let place = [0, 1, 2].map(|i| (middle[i] - ext[i] + 1).rem_euclid(2));
        let min = [0, 1, 2].map(|i| (middle[i] - ext[i] + 1 - place[i]) / 2);
        let cell = CellBrick { mask: CUBE, special: Special::new(asset.piece, *orientation), min, ext };
        ours.push((cell, Some([colour[0], colour[1], colour[2], 255]), 0, place));
    }
    let world = brickloft_editor::brz::prefab(&ours, &[]).unwrap_or_else(|e| panic!("not written: {e}"));
    let bytes = world.to_brz_vec().expect("could not make the file");
    std::fs::write(to, &bytes).unwrap_or_else(|e| panic!("{to}: {e}"));
    let written = bricks_in(&bytes);
    assert_eq!(written.len(), read.len(), "bricks written");
    for ((was, _), (now, _)) in read.iter().zip(&written) {
        println!("read    {was:?}\nwritten {now:?}");
        assert_eq!(was, now, "a brick came back other than it went");
    }
    println!("{} bricks, each written as it was read, to {to}", written.len());
    draw(&ours, picture, numbers.first().copied().unwrap_or(235.0), numbers.get(1).copied().unwrap_or(32.0));
}

/// The special bricks in a prefab's bytes, with their colours; any other
/// brick is counted and said.
fn bricks_in(bytes: &[u8]) -> Vec<(Seen, [u8; 3])> {
    let file = Brz::read_slice(bytes).expect("not a .brz file").into_reader();
    let data = file.read_global_data().expect("its list of bricks cannot be read");
    let mut found = Vec::new();
    let mut other = 0;
    let Ok(chunks) = file.brick_chunk_index(1) else { return found };
    for chunk in chunks {
        for brick in file.brick_chunk_soa(1, chunk.index).expect("a chunk cannot be read").iter_bricks(chunk.index, data.clone()) {
            let brick = brick.expect("a brick cannot be read");
            let (name, size) = match &brick.asset {
                BrickType::Basic(name) => (name.to_string(), None),
                BrickType::Procedural { asset, size } => (asset.to_string(), Some([size.x, size.y, size.z].map(i32::from))),
            };
            let Some(asset) = ASSETS.iter().find(|a| a.name == name) else {
                other += 1;
                continue;
            };
            let size = size.or(asset.size).expect("a fixed brick has its size");
            let at = [brick.position.x, brick.position.y, brick.position.z];
            found.push(((name, size, at, brdb::orientation_to_byte(brick.direction, brick.rotation)), [brick.color.r, brick.color.g, brick.color.b]));
        }
    }
    if other > 0 {
        println!("({other} bricks of other kinds left out)");
    }
    found
}

/// One of each upright, side by side along x with a gap of 4: a pole 4
/// across and 12 long, a rounded half 4 by 8 by 6 and a rounded corner 6
/// by 6 by 6.
fn row() -> Vec<(Seen, [u8; 3])> {
    let mut x = 0;
    ASSETS
        .iter()
        .map(|asset| {
            let size = asset.size.unwrap_or(match asset.piece {
                brickloft_core::special::Piece::Pole => [4, 4, 12],
                brickloft_core::special::Piece::RoundHalf => [4, 8, 6],
                _ => [6, 6, 6],
            });
            let middle = [2 * x + size[0] - 1, size[1] - 1, size[2] - 1];
            x += size[0] + 4;
            ((asset.name.to_string(), size, middle, brickloft_core::shapes::UPRIGHT), [220, 220, 220])
        })
        .collect()
}

/// Every piece at its sizes (a resizable one at 3 by 4 by 7), along each
/// axis and turned upside down, in rows: one row a piece and size.
fn every() -> Vec<(Seen, [u8; 3])> {
    let mut all = Vec::new();
    for (n, asset) in ASSETS.iter().enumerate() {
        let size = asset.size.unwrap_or([3, 4, 7]);
        for (m, orientation) in ALONG.into_iter().chain([20, 13, 18]).enumerate() {
            let perm = ORIENT[orientation as usize].perm;
            let ext = [0, 1, 2].map(|i| size[perm[i] as usize]);
            let min = [m as i32 * 14, n as i32 * 14, 0];
            all.push(((asset.name.to_string(), size, [0, 1, 2].map(|i| 2 * min[i] + ext[i] - 1), orientation), [220, 220, 220]));
        }
    }
    all
}

/// The bricks as the editor draws them, seen from `turn` degrees round and `tilt` up.
fn draw(bricks: &[Painted], to: &str, turn: f64, tilt: f64) {
    let at = |b: &Painted| DVec3::from_array([0, 1, 2].map(|k| b.0.min[k] as f64 + b.3[k] as f64 / 2.0));
    let ext = |b: &Painted| DVec3::from_array(b.0.ext.map(|v| v as f64));
    let (lo, hi) = bricks.iter().fold((DVec3::MAX, DVec3::MIN), |(lo, hi), b| (lo.min(at(b)), hi.max(at(b) + ext(b))));
    let (turn, tilt) = (turn.to_radians(), tilt.to_radians());
    let towards = DVec3::new(turn.cos() * tilt.cos(), turn.sin() * tilt.cos(), tilt.sin());
    let mut canvas = Canvas::new(SIZE, 2, (lo + hi) / 2.0, SIZE as f64 / (hi - lo).length() / 1.02, towards);
    for b in bricks {
        let [r, g, blue, _] = b.1.unwrap_or([200, 200, 200, 255]);
        // (white is drawn a little darker, so that a white brick's lit faces still show against the white page)
        canvas.brick = [r, g, blue].map(|c| c as f64 * 0.85);
        canvas.shape(brickloft_core::special::look(&b.0), at(b), ext(b));
    }
    let file = std::io::BufWriter::new(std::fs::File::create(to).unwrap_or_else(|e| panic!("could not make {to}: {e}")));
    let mut encoder = png::Encoder::new(file, SIZE as u32, SIZE as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("could not start the picture");
    writer.write_image_data(&canvas.pixels()).expect("could not write the picture");
    println!("drawn to {to}");
}
