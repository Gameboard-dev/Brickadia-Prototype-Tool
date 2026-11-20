//! Draw each of the jungle's plants (`brickloft_core::tree::jungle`) close
//! up, beside a post as tall as a player, and all of them on one sheet: to
//! judge their shapes and sizes without starting the editor.
//!
//!   cargo run --release -p brickloft-editor --example jungle_pictures -- out_folder [set] [seed]
//!
//! Each plant is drawn at the middle of the heights a Tropical landscape
//! gives its kind (`brickloft_core::grass::land::jungle_heights`), in its
//! colour set `set` (0 if not given), and of `seed` (1). The post is 25
//! microbricks tall, a player's height, in bands of 5, a stud's width. An
//! orchid and a liana are drawn against a length of grey bark, which is
//! what they grow on in a landscape. Writes `NAME.png` for each and
//! `sheet.png` with all of them.

use brickloft_core::shapes::{CellBrick, Special, CUBE};
use brickloft_core::spec::{Form, Spec};
use brickloft_core::tree::{Kind, Tree, KINDS, LIANA_WALL};
use brickloft_core::DVec3;

#[path = "support/canvas.rs"]
mod canvas;
use canvas::Canvas;

/// Pixels along a side of each close-up.
const SIZE: usize = 900;

/// The kinds drawn, in the order of the sheet.
const DRAWN: [Kind; 11] = [Kind::Kapok, Kind::Banana, Kind::TreeFern, Kind::Bamboo, Kind::Monstera, Kind::ElephantEar, Kind::BirdOfParadise, Kind::Heliconia, Kind::Hibiscus, Kind::Orchid, Kind::Liana];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(out) = args.first() else {
        eprintln!("usage: jungle_pictures <out folder> [set] [seed]");
        std::process::exit(2);
    };
    let set: usize = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(0);
    let seed: u64 = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(1);
    std::fs::create_dir_all(out).unwrap_or_else(|e| panic!("could not make {out}: {e}"));
    let mut tiles = Vec::new();
    for kind in DRAWN {
        let word = KINDS[kind as usize].1;
        let (least, most) = brickloft_core::grass::land::jungle_heights(kind).unwrap_or_else(|| (Tree::usual_size(kind).0, Tree::usual_size(kind).0));
        let height = ((least + most) / 2.0).round();
        let (tall, wide) = Tree::usual_size(kind);
        let spread = (wide * height / tall).round().max(3.0);
        let spec = Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.0)], radius: spread, rise: Some(height), grain: 0, tree: Tree { seed, ..Tree::of(kind) }, ..Spec::default() };
        let built = brickloft_core::spec::build(&spec).unwrap_or_else(|e| panic!("{word}: {e}"));
        let sets = brickloft_editor::paint::palettes(word);
        let colours = &sets[set.min(sets.len() - 1)];
        let mut bricks: Vec<(CellBrick, [f64; 3])> = built.bricks.iter().zip(&built.shades).map(|(b, s)| (*b, colours[*s as usize % colours.len()][..3].iter().map(|c| *c as f64).collect::<Vec<_>>().try_into().unwrap())).collect();
        let box_of = |bricks: &[(CellBrick, [f64; 3])]| bricks.iter().fold(([i32::MAX; 3], [i32::MIN; 3]), |(lo, hi), (b, _)| ([0, 1, 2].map(|k| lo[k].min(b.min[k])), [0, 1, 2].map(|k| hi[k].max(b.min[k] + b.ext[k]))));
        let (lo, hi) = box_of(&bricks);
        // the bark an orchid or a liana grows on: its face is the high y side of the orchid's box, and LIANA_WALL behind a liana's point
        let face = match kind {
            Kind::Orchid => Some((0.5 + spread).floor() as i32),
            Kind::Liana => Some((0.5 + LIANA_WALL).floor() as i32),
            _ => None,
        };
        if let Some(face) = face {
            let across = (hi[0] - lo[0]).max(12) / 2 + 2;
            bricks.push((CellBrick { mask: CUBE, special: Special::NONE, min: [-across, face, 0], ext: [2 * across, 8, hi[2] + 4] }, [120.0, 116.0, 106.0]));
        }
        // the post, as tall as a player, in bands a stud high, beside the plant on its left as it is seen
        // (left of the bark too, where there is some)
        let post_x = box_of(&bricks).0[0] - 4;
        for band in 0..5 {
            let colour = if band % 2 == 0 { [214.0, 48.0, 40.0] } else { [244.0, 240.0, 232.0] };
            bricks.push((CellBrick { mask: CUBE, special: Special::NONE, min: [post_x, -1, band * 5], ext: [2, 2, 5] }, colour));
        }
        let (lo, hi) = box_of(&bricks);
        let (lo, hi) = (DVec3::from_array(lo.map(f64::from)), DVec3::from_array(hi.map(f64::from)));
        // (seen from the low y side, where an orchid and a liana face, a little from the left and above)
        let (turn, tilt) = (250.0f64.to_radians(), 12.0f64.to_radians());
        let towards = DVec3::new(turn.cos() * tilt.cos(), turn.sin() * tilt.cos(), tilt.sin());
        let mut canvas = Canvas::new(SIZE, 2, (lo + hi) / 2.0, SIZE as f64 / (hi - lo).length() / 1.02, towards);
        for (brick, colour) in &bricks {
            canvas.brick = *colour;
            canvas.brick(brick, DVec3::from_array(brick.min.map(f64::from)));
        }
        let pixels = flatten(&canvas.pixels());
        write(&format!("{out}/{word}.png"), SIZE, SIZE, &pixels);
        println!("{word}: {height} tall, spread {spread}, {} bricks, box {:?}", built.bricks.len(), hi - lo);
        tiles.push(pixels);
    }
    // the sheet: four across
    let (across, rows) = (4, tiles.len().div_ceil(4));
    let (w, h) = (across * SIZE, rows * SIZE);
    let mut sheet = vec![255u8; w * h * 4];
    for (n, tile) in tiles.iter().enumerate() {
        let (tx, ty) = (n % across * SIZE, n / across * SIZE);
        for y in 0..SIZE {
            let row = ((ty + y) * w + tx) * 4;
            sheet[row..row + SIZE * 4].copy_from_slice(&tile[y * SIZE * 4..(y + 1) * SIZE * 4]);
        }
    }
    write(&format!("{out}/sheet.png"), w, h, &sheet);
}

/// The picture on a pale ground, where it is see-through.
fn flatten(pixels: &[u8]) -> Vec<u8> {
    pixels.chunks_exact(4).flat_map(|p| {
        let a = p[3] as f64 / 255.0;
        let on = |c: u8, ground: f64| (c as f64 * a + ground * (1.0 - a)).round() as u8;
        [on(p[0], 236.0), on(p[1], 240.0), on(p[2], 244.0), 255]
    }).collect()
}

fn write(to: &str, w: usize, h: usize, pixels: &[u8]) {
    let file = std::io::BufWriter::new(std::fs::File::create(to).unwrap_or_else(|e| panic!("could not make {to}: {e}")));
    let mut encoder = png::Encoder::new(file, w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("could not start the picture");
    writer.write_image_data(pixels).expect("could not write the picture");
}
