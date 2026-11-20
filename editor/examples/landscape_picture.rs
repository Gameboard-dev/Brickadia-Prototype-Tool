//! Draw a lawn made a landscape by Randomize, with its plants, as a
//! picture: the bricks the editor would show, without starting it. Seed 0
//! draws the lawn plain, with no Randomize: for the edge alone.
//!
//!   cargo run --release -p brickloft-editor --example landscape_picture -- long wide seed foliage out.png [turn] [tilt] [zoom] [set] [facing] [slope] [x y z]
//!
//! `long` and `wide` are the lawn's sides in microbricks, `seed` which
//! landscape, `foliage` how thickly it is planted (0 to 100). `turn` and
//! `tilt` are as the `form_picture` example has them, `zoom` enlarges
//! about the middle, and `set` is which of grass's sets of colours the
//! lawn is in (0 Lawn to 4 Winter), which the plants' colours follow.
//! `facing` is the way the fall faces, in degrees round from x; if it is
//! not given it faces the picture's own view, as Randomize faces the
//! editor's. `slope` is how steeply the ground slopes down at the lawn's
//! edge, as the Edge slope slider has it (25 to 1000), and 0 for no slope;
//! 50 if not given, as a new lawn has. Given as two, `50/0`, the landscape
//! is composed for the first and drawn with the second, as when the tick
//! or the slider is changed after Randomize: the same touches either way. `x y z` is the place the picture
//! is centred on, for a close view of one part of the lawn with `zoom`;
//! the middle of the lawn's box if not given.
//!
//! Words `key=value` among them set the lawn's own settings before
//! Randomize: `rough=60`, `river=250`, `pond=250`, `climate=desert`,
//! `bushes=80`, `flowers=80`, `fungi=80`, `island=1`, `protrude=80`,
//! `curvy=50`, `depth=24`, `shore=10` (under a plated style, to the
//! nearest whole stud, as the editor builds it), `style=plates` (one of
//! `brickloft_core::grass::style::STYLES`) (see `settings`). `foliage` is the trees'
//! density; the others are 50 unless given, but Curviness, 0 (square
//! corners, as the four dots are laid), and Max depth, 80. `dip=16` digs a
//! hollow that deep in the middle of the lawn, 30 microbricks across,
//! after Randomize, as the brush does: to see the landscape grow outward
//! by its slope when the ground is lowered. `span=300` draws the picture
//! as if the bricks spanned 300 microbricks corner to corner, in place of
//! their own span, so that pictures of one lawn at several settings are
//! at one scale and a lawn that grew is drawn larger.
//!
//! It goes through the editor's own state (`State::randomize_lawn`), so
//! what is drawn is what one press of the button makes: the lawn's bricks
//! with the plants joined into it, each brick in the colour the editor
//! gives it.

use brickloft_core::spec::{Form, Spec};
use brickloft_core::grass::Grass;
use brickloft_core::DVec3;
use brickloft_editor::state::{Menu, State};

#[path = "support/canvas.rs"]
mod canvas;
use canvas::Canvas;

/// Pixels along a side of the picture.
const SIZE: usize = 1400;

fn main() {
    // (a word `key=value` sets one of the lawn's own settings, wherever it is among the others: see `settings`)
    let (sets_of, args): (Vec<String>, Vec<String>) = std::env::args().skip(1).partition(|a| a.contains('='));
    // (the hollow `dip=` digs, which is a touch of the brush and no setting of the lawn's)
    let (dips, sets_of): (Vec<String>, Vec<String>) = sets_of.into_iter().partition(|a| a.starts_with("dip="));
    let dip = dips.last().map_or(0.0, |d| d["dip=".len()..].parse::<f64>().expect("dip is a number"));
    // (and the span the picture is drawn at, which is no setting either)
    let (spans, sets_of): (Vec<String>, Vec<String>) = sets_of.into_iter().partition(|a| a.starts_with("span="));
    let span = spans.last().map(|d| d["span=".len()..].parse::<f64>().expect("span is a number"));
    let number = |n: usize, usual: f64| args.get(n).and_then(|a| a.parse::<f64>().ok()).unwrap_or(usual);
    let (Some(to), true) = (args.get(4), args.len() >= 5) else {
        eprintln!("usage: landscape_picture <long> <wide> <seed> <foliage> <picture.png> [turn] [tilt] [zoom] [set] [facing] [slope] [x y z]");
        std::process::exit(2);
    };
    let (long, wide, seed, foliage) = (number(0, 180.0), number(1, 120.0), number(2, 1.0) as u64, number(3, 50.0) as i32);
    let (turn, tilt, zoom, set) = (number(5, 35.0).to_radians(), number(6, 35.0).to_radians(), number(7, 1.0), number(8, 0.0) as usize);
    // (the picture looks back along `turn`, so its view's heading is half a turn round from it, which the fall faces unless told otherwise)
    let facing = (number(9, number(5, 35.0) + 180.0) / 5.0).round() as i32 * 5 % 360;
    let slopes: Vec<i32> = args.get(10).map_or(vec![brickloft_core::grass::USUAL_SLOPE], |a| a.split('/').map(|n| n.parse().expect("a slope is a whole number")).collect());
    let (slope, drawn) = (slopes[0], *slopes.last().unwrap());
    // a lawn with square corners, as one laid out in the editor by its four dots
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    let corner = |x: f64, y: f64| DVec3::new(x + 0.5, y + 0.5, 0.5);
    let lawn = Spec { form: Form::Landscape, points: vec![corner(-long / 2.0, -wide / 2.0), corner(long / 2.0, -wide / 2.0), corner(long / 2.0, wide / 2.0), corner(-long / 2.0, wide / 2.0)], closed: true, protrude: true, radius: 0.0, grass: Grass { seed: 1, cliffs: 2, reeds: 3, frozen: set == 4, facing, edge: slope > 0, slope: slope.max(brickloft_core::grass::LEAST_SLOPE), ..Grass::default() }, ..state.full_spec() };
    let mut lawn = lawn;
    for word in &sets_of {
        settings(&mut lawn.grass, word);
    }
    // (the Shore width as it is built: whole studs under a plated style, see `brickloft_editor::state::follow_landscape`)
    lawn.grass.shore = lawn.grass.clamped().shore;
    state.load_spec(lawn);
    let sets = brickloft_editor::paint::palettes("grass");
    // (a climate other than the temperate in its own ground's colours, as the panel puts it, unless a set is given)
    let set = if set == 0 { brickloft_editor::paint::grass_set_of(state.spec.grass.climate) } else { set };
    state.paint.colours = sets[set.min(sets.len() - 1)].to_vec();
    state.refresh(|| 0.0);
    let made = (seed > 0).then(|| state.randomize_lawn(seed, foliage).unwrap_or_else(|why| panic!("no landscape: {why}")));
    state.build_owed_now();
    if dip > 0.0 {
        let middle = state.spec.points.iter().fold(DVec3::ZERO, |a, p| a + *p) / state.spec.points.len() as f64;
        state.spec.pulls.push((middle, DVec3::new(15.0, 0.0, -dip)));
    }
    (state.spec.grass.edge, state.spec.grass.slope) = (drawn > 0, drawn.max(brickloft_core::grass::LEAST_SLOPE));
    state.refresh(|| 0.0);
    let bricks = state.painted();
    // where each brick is in the workspace: its own cells, and where its form stands (in half cells)
    let at = |brick: &brickloft_core::shapes::CellBrick, place: [i32; 3]| DVec3::from_array([0, 1, 2].map(|k| brick.min[k] as f64 + place[k] as f64 / 2.0));
    let (lo, hi) = bricks.iter().fold((DVec3::MAX, DVec3::MIN), |(lo, hi), (brick, _, _, place)| (lo.min(at(brick, *place)), hi.max(at(brick, *place) + DVec3::from_array(brick.ext.map(|e| e as f64)))));
    let towards = DVec3::new(turn.cos() * tilt.cos(), turn.sin() * tilt.cos(), tilt.sin());
    let middle = if args.len() >= 14 { DVec3::new(number(11, 0.0), number(12, 0.0), number(13, 0.0)) } else { (lo + hi) / 2.0 };
    let mut canvas = Canvas::new(SIZE, 2, middle, zoom * SIZE as f64 / span.unwrap_or((hi - lo).length()) / 1.02, towards);
    // the water last and seen through, as the editor draws it (ice more solid), and any brick of a colour less than opaque with it
    let waters = state.waters();
    let water = |colour: &Option<brickloft_editor::paint::Rgba>, form: usize| brickloft_editor::state::seen_through(&waters, *colour, form);
    for wet in [false, true] {
        for (brick, colour, form, place) in bricks.iter().filter(|(_, colour, form, _)| water(colour, *form).is_some() == wet) {
            canvas.solid = water(colour, *form).map_or(1.0, |w| w[3] as f64 / 255.0);
            let [r, g, b, _] = colour.unwrap_or([200, 200, 200, 255]);
            canvas.brick = [r, g, b].map(f64::from);
            canvas.brick(brick, at(brick, *place));
        }
    }
    let file = std::io::BufWriter::new(std::fs::File::create(to).unwrap_or_else(|e| panic!("could not make {to}: {e}")));
    let mut encoder = png::Encoder::new(file, SIZE as u32, SIZE as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("could not start the picture");
    writer.write_image_data(&canvas.pixels()).expect("could not write the picture");
    // (how far the landscape grew past its dots, by lowering its ground: see `brickloft_core::grass::banked`)
    let ground = brickloft_core::spec::lawn_ground(&state.full_spec()).expect("no lawn");
    println!("grown {:.1} past its dots, its foot at {:?}, {} bricks", ground.grown(), ground.foot(), bricks.len());
    let Some(made) = made else { return };
    // (where each fungus stands, in cells, to centre a close view on with `x y z`)
    for (kind, place, _, _) in made.plants.iter().filter(|plant| plant.0.plant().category == brickloft_core::tree::Category::Fungi) {
        println!("{} at {:?}", brickloft_core::tree::KINDS[*kind as usize].1, place.map(|u| u as f64 / 2.0));
    }
    let names = brickloft_core::tree::KINDS;
    let kinds: Vec<&str> = made.plants.iter().map(|plant| names[plant.0 as usize].1).collect();
    println!("landscape {seed} on {long} by {wide}: {} touches, {} ponds, fall {:?} (try {}), {} plants [{}], {} bricks in all", made.touches, made.ponds, made.fall, made.tries, made.plants.len(), kinds.join(" "), bricks.len());
}

/// One of the lawn's own settings from a word `key=value`: what Randomize
/// is given besides its seed, so that one setting can be drawn at several
/// values from the same landscape.
fn settings(grass: &mut Grass, word: &str) {
    let (key, value) = word.split_once('=').unwrap();
    let number = || value.parse::<i32>().unwrap_or_else(|_| panic!("{key} is a whole number"));
    match key {
        "rough" => grass.rough = number(),
        "river" => grass.river = number(),
        "pond" => grass.pond = number(),
        "bushes" => grass.bushes = number(),
        "flowers" => grass.flowers = number(),
        "fungi" => grass.fungi = number(),
        "island" => grass.island = number() != 0,
        "protrude" => grass.protrude = number(),
        "curvy" => grass.curvy = number(),
        "depth" => grass.depth = number(),
        "shore" => grass.shore = number(),
        "style" => grass.style = value.parse().unwrap_or_else(|why| panic!("{why}")),
        "climate" => grass.climate = brickloft_core::grass::land::CLIMATES.iter().find(|c| c.1 == value).unwrap_or_else(|| panic!("no climate {value}")).0,
        _ => panic!("no setting {key}: rough, river, pond, bushes, flowers, fungi, climate, island, protrude, curvy, depth, shore or style"),
    }
}
