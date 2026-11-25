//! Each representative form fills exactly the room it filled at 465de9a, in
//! no more bricks.
//!
//! Written when the Longest brick setting went (2026-11-21): every brick may
//! now be as long as the game allows, and alike neighbours are joined, so
//! the brick lists change and the pinned digests of them with it. The user's
//! rule was that no shape may change for it, "the same occupied shape, cell
//! for cell and piece for piece, made of fewer bricks". So each form's shape
//! is held here by [`occupied::digest`], which reads the solid the bricks
//! fill, cell by cell and exactly, and not the bricks: a ramp five cells
//! long and the five one-cell ramps it replaces are the same to it, and a
//! surface moved by any amount is not.
//!
//! The numbers were taken on 465de9a's fitters, before any of that work,
//! with the bricks each form was then. One shape has changed since, by the
//! user's choice and towards its form: see "gentle spline" below. A form
//! that changes shape prints its line of [`WERE`] as it now is, to paste
//! in when the change is meant.


use brickloft_core::occupied;
use brickloft_core::report::parse_spec;
use brickloft_core::spec::{build, Spec};

fn spec(text: &str) -> Spec {
    parse_spec(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// A lawn with a hill and a hollow dug below its level, and so a pond.
const LAND: &str = "form = landscape\npoints = 0.5,0.5,0.5\npulls = -30,10,0 > 34,0,12; 30,-10,0 > 22,0,-7";

/// Every form held, by name.
fn form(name: &str) -> Spec {
    match name {
        "sphere r30 filled" => spec("form = sphere\npoints = 0.5,0.5,0.5\nradius = 30\nfill = true"),
        "sphere r30 shell" => spec("form = sphere\npoints = 0.5,0.5,0.5\nradius = 30\nfill = false\nthick = 3"),
        "sphere r80 filled" => spec("form = sphere\npoints = 0.5,0.5,0.5\nradius = 80\nfill = true"),
        "sphere r80 shell" => spec("form = sphere\npoints = 0.5,0.5,0.5\nradius = 80\nfill = false\nthick = 4"),
        "dome" => spec("form = sphere\npoints = 0.5,0.5,0.5\nradius = 40\ncut = 0,inf\nfill = false\nthick = 3"),
        "arch span 120" => spec("form = arch round\npoints = -59.5,0.5,0.5;60.5,0.5,0.5\nthick = 6\ndepth = 6"),
        "arch span 240" => spec("form = arch round\npoints = -119.5,0.5,0.5;120.5,0.5,0.5\nthick = 8\ndepth = 8"),
        "revolve bell" => spec("form = revolve\npoints = 0.5,0.5,40;9,0.5,39;13,0.5,33;15,0.5,22;18,0.5,10;24,0.5,3;26,0.5,0\nfill = true"),
        "spline band" => spec("form = spline\npoints = 0.5,0.5,0.5;40.5,30.5,0.5;80.5,0.5,0.5;120.5,20.5,0.5\nthick = 4\ndepth = 3"),
        "cube with a texture" => spec("form = cube\npoints = 0.5,0.5,0.5\nradius = 30\nstretch = 1,0.7,0.1\nfill = true\nmosaic = bricks,3,1,2,41,0,50,1,40,30,0"),
        "oak six times" => spec("form = tree\ntree = oak,2\npoints = 0.5,0.5,0\nradius = 186\nrise = 660"),
        "landscape tufts" => spec(LAND),
        "landscape plates" => {
            let mut s = spec(LAND);
            s.grass.coverage = 0;
            s
        }
        "maze" => spec("form = maze\npoints = 0.5,0.5,0.5\nradius = 144"),
        "pyramid 240" => spec("form = pyramid\npoints = 0.5,0.5,0.5\nradius = 120\nrise = 90\nfill = true"),
        "gentle spline" => spec("form = spline\npoints = 0.5,0.5,0.5;150.5,2.5,0.5;300.5,3.5,0.5\nthick = 4\ndepth = 2"),
        "pillar" => spec("form = pillar\npoints = 0.5,0.5,0\nradius = 10\npillar = corinthian"),
        "pyramid odd" => spec("form = pyramid\npoints = 0.5,0.5,0.5\nradius = 37\nrise = 29\nfill = true"),
        "pyramid hollow" => spec("form = pyramid\npoints = 0.5,0.5,0.5\nradius = 60\nrise = 45\nfill = false\nthick = 3"),
        "pyramid odd hollow" => spec("form = pyramid\npoints = 0.5,0.5,0.5\nradius = 37\nrise = 29\nfill = false\nthick = 2"),
        "pyramid steep odd" => spec("form = pyramid\npoints = 0.5,0.5,0.5\nradius = 21\nrise = 63\nfill = true"),
        _ => panic!("no form {name}"),
    }
}

/// Its bricks, then the cells they fill and the digest of those.
fn measured(name: &str) -> (usize, usize, u64) {
    let built = build(&form(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    let (cells, digest) = occupied::digest(&built.bricks, &built.shades);
    (built.bricks.len(), cells, digest)
}

/// (name, bricks at 465de9a, cells, shape digest)
const WERE: [(&str, usize, usize, u64); 21] = [
    ("sphere r30 filled", 937, 121769, 10558889540330026267),
    ("sphere r30 shell", 1637, 46996, 12153082209812576899),
    ("sphere r80 filled", 3067, 2191233, 7012399268602076917),
    ("sphere r80 shell", 8553, 381328, 12005509454432267353),
    ("dome", 1304, 42758, 4296099842037903236),
    ("arch span 120", 108, 7956, 9715665362608893029),
    ("arch span 240", 166, 27136, 3159173389442004261),
    ("revolve bell", 1778, 35908, 3658290117218525125),
    ("spline band", 97, 2220, 17955497838716974551),
    // Taken anew on 2026-11-24 (fixes102): its bricks are bevelled, and the
    // bevel is now cut into all six faces of a box, not the top alone (the
    // user: "the 'bevelled' setting only applies to the top face of a
    // cube"), each brick's slopes and corners its own bricks. Another
    // shape and more bricks on purpose. It was 519 bricks, 14920 cells,
    // 7946111306454582181.
    // Taken anew on 2026-11-24 (fixes108), for fixes104's bricks laid
    // course by course (`pattern/laid.rs`, the user's pillars with Vertical
    // Stagger): the cube's bricks are upright with the staggers, so not
    // wrapped round it (`wrap_box` leaves upright courses), but laid out
    // anew, and each brick's bevel follows its outline. The same cells,
    // another bevel; 1931 bricks then, 13801855976516840036. (Seen to be
    // so with fixes104's own wrapped.rs: not this round's cobblestone.)
    ("cube with a texture", 1207, 14704, 7704114651683927013),
    ("oak six times", 325266, 10936626, 1452968049520532701),
    // A landscape of blades until 2026-11-22, when the ground became plates
    // under tufts of grass, one style (the user): the blades' microbrick soil
    // is gone, so this is another shape on purpose, taken then.
    // Taken anew on 2026-11-24 (terrain95), for terrain88's "no roughness
    // under the lawn's water" (`calm` in `Ground::after`), which smooths the
    // pond's bed: with it taken out these are the shapes they were (16705
    // and 16141 cells). The pond's bed is another shape on purpose; the rest
    // is as it was.
    ("landscape tufts", 591, 14105, 3910226537625407884),
    ("landscape plates", 269, 13663, 14839737536014148544),
    ("maze", 1361, 229620, 5267922475844494373),
    ("pyramid 240", 29, 1793370, 16807877322513774436),
    // Re-pinned when the reach of a sloped piece was lifted from 80 to the
    // game's 4,000 (the user, 2026-11-21, for a closer fit of gentle slopes):
    // laid as long ramps, the band is 24.2 cells cubed off its form where it
    // was 112.7, and 132 cells disagree with it where 430 did
    // (`core/tests/reach.rs`). It was 2794 cells, 14822932018877810032.
    ("gentle spline", 17, 2984, 11467353351224968681),
    ("pillar", 1160, 58476, 10789422350285419970),
    // (pyramids of odd size and hollow ones, added later and taken on
    // 465de9a's fitters all the same, with `occupied` beside them)
    ("pyramid odd", 9, 60077, 4077760606711775481),
    ("pyramid hollow", 1758, 95998, 13517228807412674606),
    ("pyramid odd hollow", 6614, 15714, 14895724218106943874),
    ("pyramid steep odd", 9, 42567, 4153622767812110106),
];

/// The form keeps its shape exactly, in no more bricks than it was.
fn kept(name: &str) {
    let (_, were, cells, digest) = WERE.iter().copied().find(|w| w.0 == name).unwrap();
    let (bricks, now_cells, now_digest) = measured(name);
    println!("{name}: {were} bricks then, {bricks} now");
    assert_eq!((now_cells, now_digest), (cells, digest), "{name} changed shape; it is now\n    ({name:?}, {bricks}, {now_cells}, {now_digest}),");
    assert!(bricks <= were, "{name} is {bricks} bricks, more than the {were} it was");
}

macro_rules! held {
    ($($test:ident: $name:literal,)*) => {
        $(
            #[test]
            fn $test() {
                kept($name);
            }
        )*
    };
}

held! {
    a_sphere_r30_filled_keeps_its_shape: "sphere r30 filled",
    a_sphere_r30_shell_keeps_its_shape: "sphere r30 shell",
    a_sphere_r80_filled_keeps_its_shape: "sphere r80 filled",
    a_sphere_r80_shell_keeps_its_shape: "sphere r80 shell",
    a_dome_keeps_its_shape: "dome",
    an_arch_of_span_120_keeps_its_shape: "arch span 120",
    an_arch_of_span_240_keeps_its_shape: "arch span 240",
    a_revolved_bell_keeps_its_shape: "revolve bell",
    a_spline_band_keeps_its_shape: "spline band",
    a_cube_with_a_texture_keeps_its_shape: "cube with a texture",
    an_oak_six_times_its_size_keeps_its_shape: "oak six times",
    a_landscape_of_tufts_keeps_its_shape: "landscape tufts",
    a_landscape_of_plates_keeps_its_shape: "landscape plates",
    a_maze_keeps_its_shape: "maze",
    a_pillar_keeps_its_shape: "pillar",
    a_large_pyramid_keeps_its_shape: "pyramid 240",
    a_gently_sloping_spline_keeps_its_shape: "gentle spline",
    an_odd_sized_pyramid_keeps_its_shape: "pyramid odd",
    a_hollow_pyramid_keeps_its_shape: "pyramid hollow",
    an_odd_sized_hollow_pyramid_keeps_its_shape: "pyramid odd hollow",
    a_steep_odd_sized_pyramid_keeps_its_shape: "pyramid steep odd",
}
