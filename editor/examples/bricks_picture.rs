//! Pictures of placed bricks, and a prefab from the game pasted and copied
//! back, without a window.
//!
//!   cargo run --release -p brickloft-editor --example bricks_picture -- paste in.brz out.png [turn] [tilt]
//!   cargo run --release -p brickloft-editor --example bricks_picture -- palette out.png
//!   cargo run --release -p brickloft-editor --example bricks_picture -- arrangement out.png
//!   cargo run --release -p brickloft-editor --example bricks_picture -- sides <asset> <x,y,z> out.png
//!
//! `paste` reads the prefab as Ctrl+V does (`brz::read_any`), writes the
//! Bricks forms it becomes back out as Ctrl+C does, and compares the two
//! files brick by brick: asset, size, turn, colour, material, intensity,
//! what it stops, and its place (the whole moved by one shift). It prints
//! what was left out and whether every brick came back, then draws the
//! pasted forms. The prefab copied back is written beside the picture, with
//! `.brz` in place of `.png`, for another reader of the format to compare,
//! and the Bricks form's bricks as a save writes them with `.txt`, which
//! MCP's `add_form` takes as `bricks`. `palette` draws every brick the palette offers at the size
//! it is placed at, in rows; `arrangement` a few placed together; `sides`
//! one brick of `asset` at a size, with a dot on each side Resize mode
//! offers.

use brickloft_core::bricks::{find, Brick, CATALOGUE};
use brickloft_core::DVec3;
use brickloft_editor::state::Painted;

#[path = "support/canvas.rs"]
mod canvas;
use canvas::Canvas;

const SIZE: usize = 1400;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let numbers = |from: usize| -> (f64, f64) {
        let n: Vec<f64> = args.iter().skip(from).filter_map(|a| a.parse().ok()).collect();
        (n.first().copied().unwrap_or(235.0), n.get(1).copied().unwrap_or(32.0))
    };
    match args.first().map(String::as_str) {
        Some("paste") => {
            let (from, to) = (&args[1], &args[2]);
            let bytes = std::fs::read(from).unwrap_or_else(|e| panic!("{from}: {e}"));
            let (forms, pasted) = brickloft_editor::brz::read_any(&bytes).unwrap_or_else(|e| panic!("{from}: {e}"));
            let pasted = pasted.expect("a prefab of the editor's own: nothing to paste as bricks");
            println!("{} ({} Bricks form{})", pasted.message(), forms.len(), if forms.len() == 1 { "" } else { "s" });
            let copied = brickloft_editor::brz::prefab(&[], &forms).expect("could not write it back").to_brz_vec().unwrap();
            let beside = std::path::Path::new(to).with_extension("brz");
            std::fs::write(&beside, &copied).unwrap_or_else(|e| panic!("could not write {}: {e}", beside.display()));
            let text: Vec<String> = forms.iter().map(|f| brickloft_core::bricks::text(&f.0.bricks)).collect();
            let beside = beside.with_extension("txt");
            std::fs::write(&beside, text.join("
")).unwrap_or_else(|e| panic!("could not write {}: {e}", beside.display()));
            let left: Vec<&str> = pasted.left_out.iter().map(|l| l.0.as_str()).collect();
            let mut went: Vec<_> = brickloft_editor::brz::bricks_of(&bytes).into_iter().filter(|b| !left.contains(&b.0.as_str())).collect();
            let mut back = brickloft_editor::brz::bricks_of(&copied);
            let low = |all: &[(String, Option<[u16; 3]>, u8, [u8; 3], String, u8, [bool; 6], [i32; 3])]| [0, 1, 2].map(|k| all.iter().map(|b| b.7[k]).min().unwrap_or(0));
            let shift = [0, 1, 2].map(|k| low(&went)[k] - low(&back)[k]);
            back.iter_mut().for_each(|b| b.7 = [0, 1, 2].map(|k| b.7[k] + shift[k]));
            went.sort();
            back.sort();
            let same = went.iter().zip(&back).filter(|(a, b)| a == b).count();
            println!("{} drawable bricks read, {} written back, {same} the same in every respect (moved as a whole by {shift:?} units)", went.len(), back.len());
            assert_eq!(went, back, "a brick came back other than it went");
            let painted: Vec<Painted> = forms.iter().enumerate().flat_map(|(n, (spec, _, place))| spec.bricks.iter().map(move |b| (b.cell(), Some(b.colour), n, [0, 1, 2].map(|k| place[k] + b.odd()[k])))).collect();
            let (turn, tilt) = numbers(3);
            draw(&painted, &[], to, turn, tilt);
        }
        Some("palette") => {
            // in rows of eight, a little apart, each at the size it is placed at (cells; a brick stands in units, two to a cell)
            let mut placed = Vec::new();
            let mut x = 0;
            let mut y = 0;
            let mut tallest = 0;
            for n in 0..CATALOGUE.len() {
                let b = Brick::new(n as u16, [2 * x, 2 * y, 0], [214, 208, 196, 255]);
                tallest = tallest.max(b.ext()[1]);
                placed.push(b);
                x += b.ext()[0] + 4;
                if (n + 1) % 8 == 0 {
                    (x, y, tallest) = (0, y - tallest - 4, 0);
                }
            }
            let painted: Vec<Painted> = placed.iter().map(|b| (b.cell(), Some(b.colour), 0, [0; 3])).collect();
            draw(&painted, &[], &args[1], 270.0, 55.0);
        }
        Some("arrangement") => {
            // (each at its low corner in cells, as it was drawn when bricks stood on cells)
            let at = |name: &str, min: [i32; 3], size: Option<[i32; 3]>, o: u8, colour: [u8; 4]| {
                let mut b = Brick::new(find(name).unwrap(), min.map(|v| 2 * v), colour);
                b.orientation = o;
                if let Some(s) = size {
                    b.size = s;
                }
                b
            };
            let bricks = [
                at("BP_SquarePlate", [0, 0, 0], Some([20, 10, 2]), 16, [120, 120, 130, 255]),
                at("PB_DefaultPole", [2, 2, 2], Some([2, 2, 10]), 16, [150, 100, 60, 255]),
                at("PB_DefaultPole", [16, 2, 2], Some([2, 2, 10]), 16, [150, 100, 60, 255]),
                at("B_2x2F_Round", [5, 0, 2], None, 16, [200, 60, 50, 255]),
                at("PB_DefaultMicroWedge", [0, 6, 2], Some([4, 4, 3]), 16, [70, 110, 190, 255]),
                at("B_1x_Octo_90Deg", [16, 5, 2], None, 16, [90, 160, 90, 255]),
                at("PB_DefaultMicroRoundHalf", [2, 2, 12], Some([2, 4, 2]), 16, [230, 200, 80, 255]),
                at("B_1x1_Round", [9, 5, 4], None, 16, [200, 220, 255, 120]),
            ];
            assert_eq!(brickloft_core::bricks::first_overlap(&bricks), None, "the arrangement overlaps");
            let painted: Vec<Painted> = bricks.iter().map(|b| (b.cell(), Some(b.colour), 0, [0; 3])).collect();
            draw(&painted, &[], &args[1], 235.0, 32.0);
        }
        Some("sides") => {
            let asset = find(&args[1]).unwrap_or_else(|| panic!("{} is not in the catalogue", args[1]));
            let size: Vec<i32> = args[2].split(',').map(|v| v.parse().unwrap()).collect();
            let b = Brick { size: [size[0], size[1], size[2]], ..Brick::new(asset, [0, 0, 0], [214, 208, 196, 255]) };
            b.asset().check(b.size).unwrap_or_else(|e| panic!("{e}"));
            // a dot on each side it is resized along, as Resize mode shows them
            let mut dots = Vec::new();
            let (lo, hi) = (b.cell().min, b.high().map(|v| v / 2));
            let perm = brickloft_core::shapes::ORIENT[b.orientation as usize].perm;
            for axis in 0..3 {
                if b.asset().step(perm[axis] as usize).is_none() {
                    continue;
                }
                for at in [lo[axis], hi[axis]] {
                    let mut p = DVec3::from_array([0, 1, 2].map(|k| (lo[k] + hi[k]) as f64 / 2.0));
                    p[axis] = at as f64;
                    dots.push(p);
                }
            }
            println!("{}: {} dots", b.asset().name, dots.len());
            draw(&[(b.cell(), Some(b.colour), 0, [0; 3])], &dots, &args[3], 235.0, 32.0);
        }
        _ => {
            eprintln!("usage: bricks_picture paste <in.brz> <out.png> [turn] [tilt] | palette <out.png> | arrangement <out.png> | sides <asset> <x,y,z> <out.png>");
            std::process::exit(2);
        }
    }
}

/// Draw the bricks, and a small cyan cube at each of `dots`.
fn draw(bricks: &[Painted], dots: &[DVec3], to: &str, turn: f64, tilt: f64) {
    let at = |b: &Painted| DVec3::from_array([0, 1, 2].map(|k| b.0.min[k] as f64 + b.3[k] as f64 / 2.0));
    let ext = |b: &Painted| DVec3::from_array(b.0.ext.map(|v| v as f64));
    let (mut lo, mut hi) = bricks.iter().fold((DVec3::MAX, DVec3::MIN), |(lo, hi), b| (lo.min(at(b)), hi.max(at(b) + ext(b))));
    for d in dots {
        (lo, hi) = (lo.min(*d - 1.0), hi.max(*d + 1.0));
    }
    let (turn, tilt) = (turn.to_radians(), tilt.to_radians());
    let towards = DVec3::new(turn.cos() * tilt.cos(), turn.sin() * tilt.cos(), tilt.sin());
    let mut canvas = Canvas::new(SIZE, 2, (lo + hi) / 2.0, SIZE as f64 / (hi - lo).length() / 1.02, towards);
    for b in bricks {
        let [r, g, blue, _] = b.1.unwrap_or([200, 200, 200, 255]);
        canvas.brick = [r, g, blue].map(|c| c as f64 * 0.85);
        canvas.shape(brickloft_core::special::look(&b.0), at(b), ext(b));
    }
    let dot = (hi - lo).length() / 60.0;
    canvas.brick = [70.0, 230.0, 240.0];
    for d in dots {
        canvas.shape(brickloft_core::shapes::CUBE as u16, *d - dot / 2.0, DVec3::splat(dot));
    }
    let file = std::io::BufWriter::new(std::fs::File::create(to).unwrap_or_else(|e| panic!("could not make {to}: {e}")));
    let mut encoder = png::Encoder::new(file, SIZE as u32, SIZE as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("could not start the picture");
    writer.write_image_data(&canvas.pixels()).expect("could not write the picture");
    println!("drawn to {to}");
}
