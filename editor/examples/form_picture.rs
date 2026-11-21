//! Draw the bricks of a form from a report or spec file as a picture, to
//! look at a fit without starting the editor:
//!
//!   cargo run --release -p brickloft-editor --example form_picture -- report.txt out.png [turn] [tilt] [zoom] [x y z] [colours:N] [palette:STYLE[:N]] [paint:MODE:COLOURS[:AXIS]] [key=value ...]
//!
//! `turn` is the side it is seen from, in degrees about z (default 35), and
//! `tilt` how far above, in degrees (default 35). `zoom` enlarges the
//! picture about the cell `x y z` (the middle of the form if not given).
//! `palette:rug` paints a pattern in the colours the editor starts that
//! style in, and `palette:rug:2` in the third of its sets (see
//! `brickloft_editor::paint::palettes`), to judge a pattern as a player
//! first sees it and not in this example's own colours. `palette:maze`
//! paints a maze in the colours its walls' texture starts in.
//! `paint:blend:#ff0000ff,#0000ff00` colours the form as the editor does
//! with a paint of that mode (`blend`, `stripes`, `pattern` or `one`) and
//! those colours, the alpha last, and a third part `:x`, `:y` or `:z` the
//! way a blend or stripes run (up, if not given). A brick less than opaque
//! is drawn seen through as the editor draws it. Extra `key=value`
//! arguments override the file's settings, as with the `inspect` example.
//!
//! A form of a mesh (`form = imported`) is drawn from the mesh its `import`
//! line names in the editor's imports folder, in the mesh's own colours.
//! `mesh=PATH` opens a mesh file as the editor does (copying it into that
//! folder) and draws it, whatever form the spec file says: the spec file
//! may then be an empty one, and `radius=48 thick=4` and the like set it up.

use brickloft_core::report::parse_spec;
use brickloft_core::DVec3;
use brickloft_editor::paint::{Mode, Paint, Rgba};

#[path = "support/canvas.rs"]
mod canvas;
use canvas::Canvas;

/// Pixels along a side of the picture.
const SIZE: usize = 1400;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(from), Some(to)) = (args.first(), args.get(1)) else {
        eprintln!("usage: form_picture <report or spec file> <picture.png> [turn] [tilt] [zoom] [x y z] [key=value ...]");
        std::process::exit(2);
    };
    let numbers: Vec<f64> = args[2..].iter().filter_map(|a| a.parse().ok()).collect();
    let (turn, tilt) = (numbers.first().copied().unwrap_or(35.0).to_radians(), numbers.get(1).copied().unwrap_or(35.0).to_radians());
    // (a mesh file to open: taken in first, so that the spec can name it)
    let mesh: Option<String> = args[2..].iter().find_map(|a| a.strip_prefix("mesh=")).map(|path| {
        let (name, up, _) = brickloft_editor::import::adopt(std::path::Path::new(path)).unwrap_or_else(|e| panic!("{path}: {e}"));
        let up = brickloft_core::mesh::form::UPS.iter().find(|u| u.0 == up).map_or("y", |u| u.1);
        format!("form = imported\nfill = true\npoints = 0.5,0.5,0.5\nimport = {name},{up}")
    });
    let overrides: Vec<String> = mesh.into_iter().chain(args[2..].iter().filter(|a| a.contains('=') && !a.starts_with("mesh=")).map(|a| a.replacen('=', " = ", 1))).collect();
    let text = std::fs::read_to_string(from).unwrap_or_else(|e| panic!("could not read {from}: {e}"));
    // overrides go in a second [spec] section at the end, where a later line wins
    let mut spec = parse_spec(&format!("{text}\n[spec]\n{}\n", overrides.join("\n"))).unwrap_or_else(|e| panic!("{from}: {e}"));
    brickloft_editor::import::attach(&mut spec);
    let built = brickloft_core::spec::build(&spec).unwrap_or_else(|e| panic!("not built: {e}"));
    let corner = |pick: fn(i32, i32) -> i32, far: bool| {
        DVec3::from_array([0, 1, 2].map(|k| built.bricks.iter().map(|b| b.min[k] + if far { b.ext[k] } else { 0 }).reduce(pick).unwrap_or(0) as f64))
    };
    let (lo, hi) = (corner(i32::min, false), corner(i32::max, true));
    let towards = DVec3::new(turn.cos() * tilt.cos(), turn.sin() * tilt.cos(), tilt.sin());
    // a closer look: `zoom` times as large, about the cell `x y z`
    let zoom = numbers.get(2).copied().unwrap_or(1.0);
    let middle = match numbers.get(3..6) {
        Some(at) => DVec3::new(at[0], at[1], at[2]),
        None => (lo + hi) / 2.0,
    };
    let mut canvas = Canvas::new(SIZE, 2, middle, zoom * SIZE as f64 / (hi - lo).length() / 1.02, towards);
    // A pattern's colours, if the form has one: a mosaic's ground, then the
    // colours its features share. `colours:N` uses the first N of them.
    const SHADES: [[u8; 3]; 8] = [[226, 214, 190], [176, 84, 60], [44, 74, 122], [204, 160, 72], [70, 120, 90], [120, 60, 100], [40, 40, 48], [150, 170, 190]];
    let colours = args.iter().find_map(|a| a.strip_prefix("colours:")?.parse::<usize>().ok()).unwrap_or(4).clamp(1, SHADES.len());
    // a style's own colours instead, all of them: `palette:STYLE` or `palette:STYLE:N`
    let own: Option<Vec<Rgba>> = args.iter().find_map(|a| {
        let mut parts = a.strip_prefix("palette:")?.split(':');
        let style = parts.next()?;
        // (a maze's sets go by what its walls are, and have the floor and the way through among them)
        let sets: Vec<Vec<Rgba>> = if style == "maze" { brickloft_editor::paint::maze_palettes(brickloft_editor::paint::maze_texture(&spec)) } else { brickloft_editor::paint::palettes(style) };
        Some(sets[parts.next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(0).min(sets.len() - 1)].clone())
    });
    // (a mesh's own colours, where it has them; a glazed form's, its kind of glass's own, plain or stained, so that its panes are seen through)
    let glazed = brickloft_core::glass::glazed(&spec);
    let own = own.or_else(|| brickloft_editor::import::paint_of(&spec).map(|paint| paint.colours)).or_else(|| glazed.then(|| brickloft_editor::paint::palette(brickloft_editor::paint::glass_texture(&spec))));
    let shades = own.unwrap_or_else(|| brickloft_editor::paint::all_opaque(&SHADES[..colours]));
    // `paint:MODE:#rrggbbaa,#rrggbbaa[:x|y|z]`: the form coloured as the
    // editor colours it, `blend`, `stripes` or `pattern`, in the colours
    // given, with their alphas
    let paint: Option<Paint> = args.iter().find_map(|a| {
        let mut parts = a.strip_prefix("paint:")?.split(':');
        let word = parts.next()?;
        let mode = Mode::ALL.into_iter().find(|m| m.word() == word)?;
        let hex = |text: &str| -> Rgba {
            let digits = text.trim_start_matches('#');
            let at = |k: usize| u8::from_str_radix(digits.get(2 * k..2 * k + 2).unwrap_or("ff"), 16).unwrap_or_else(|e| panic!("{text}: {e}"));
            [at(0), at(1), at(2), at(3)]
        };
        let colours = parts.next()?.split(',').map(hex).collect();
        let axis = parts.next().and_then(|a| ["x", "y", "z"].iter().position(|n| *n == a)).unwrap_or(2);
        Some(Paint { mode, colours, axis, width: 3 })
    });
    let paint = paint.unwrap_or(Paint { mode: Mode::Pattern, colours: shades, ..Paint::default() });
    // every brick with its colour, a blend or stripes cut where they change along it as the editor cuts them (`Paint::cut_along`)
    let (cells_lo, cells_hi) = (lo.to_array().map(|v| v as i32), hi.to_array().map(|v| v as i32));
    let mut pieces: Vec<(usize, brickloft_core::shapes::CellBrick, Rgba)> = Vec::new();
    // (a form whose build numbers no parts is drawn in the canvas's own colour, as it always was)
    let plain = brickloft_editor::paint::opaque(canvas::BRICK.map(|c| c as u8));
    for (n, brick) in built.bricks.iter().enumerate() {
        match paint.mode {
            Mode::Pattern => pieces.push((n, *brick, built.shades.get(n).and_then(|shade| paint.shade(*shade)).unwrap_or(plain))),
            _ => pieces.extend(paint.cut_along(brick, cells_lo, cells_hi, paint.axis, false, &built.seams_of(n)).into_iter().map(|(piece, colour)| (n, piece, colour.unwrap_or(brickloft_editor::paint::UNPAINTED)))),
        }
    }
    // A pond's water last and seen through, as the editor draws it (ice
    // more solid); and a brick of a colour less than opaque the same, a
    // glazed form's panes among them, as solid as the editor draws it
    // (`paint::drawn_alpha`).
    let pond = spec.form == brickloft_core::spec::Form::Landscape;
    let solid = |n: usize, colour: Rgba| if colour[3] < brickloft_editor::paint::OPAQUE { brickloft_editor::paint::drawn_alpha(colour[3]) as f64 / 255.0 } else if pond && built.shades.get(n) == Some(&brickloft_core::tree::WATER) { if spec.grass.frozen { 0.75 } else { 0.41 } } else { 1.0 };
    pieces.sort_by_key(|(n, _, colour)| solid(*n, *colour) < 1.0);
    for (n, brick, colour) in &pieces {
        canvas.solid = solid(*n, *colour);
        // (seen-through faces turned away are not drawn, as the editor draws them)
        canvas.cull = canvas.solid < 1.0;
        canvas.brick = [colour[0], colour[1], colour[2]].map(f64::from);
        canvas.shape(brickloft_core::special::look(brick), DVec3::from_array(brick.min.map(|v| v as f64)), DVec3::from_array(brick.ext.map(|v| v as f64)));
    }
    let file = std::io::BufWriter::new(std::fs::File::create(to).unwrap_or_else(|e| panic!("could not make {to}: {e}")));
    let mut encoder = png::Encoder::new(file, SIZE as u32, SIZE as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().expect("could not start the picture");
    writer.write_image_data(&canvas.pixels()).expect("could not write the picture");
    println!("{} bricks, discrepancy {:.1}%, drawn to {to}", built.bricks.len(), 100.0 * built.error / built.solid.max(1e-9));
}
