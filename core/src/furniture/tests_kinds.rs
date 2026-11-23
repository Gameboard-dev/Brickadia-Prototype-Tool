//! Tests of every kind of furniture but the bookcase, which has its own.

use super::*;
use crate::spec::{build, Form, Spec};
use std::collections::HashSet;

/// Seeds far enough apart to give pieces unlike each other: five, as many as there were once styles.
const SEEDS: [u64; 5] = [0, 101, 202, 303, 404];

fn made(f: &Furniture, [w, d, h]: [i32; 3]) -> Model {
    Model::new(f, [(0.0, w as f64), (0.0, d as f64), (0.0, h as f64)], 80).unwrap_or_else(|e| panic!("{f:?} at {w} by {d} by {h}: {e}"))
}

fn high(b: &CellBrick) -> [i32; 3] {
    [0, 1, 2].map(|k| b.min[k] + b.ext[k])
}

/// Every kind but the bookcase.
fn kinds() -> impl Iterator<Item = Kind> {
    KINDS.into_iter().map(|k| k.0).filter(|k| *k != Kind::Bookcase)
}

/// Whether a kind has a plant fitted into it (see `pots`): the three that are not exact all through, and are slow.
fn fitted(kind: Kind) -> bool {
    matches!(kind, Kind::Potted | Kind::Basket | Kind::WindowBox)
}

/// A kind at its usual size, at two thirds of it, at twice it, and at a size out of proportion.
fn sizes(kind: Kind) -> [[i32; 3]; 4] {
    let usual = Furniture::usual_size(kind).map(|v| v as i32);
    [usual, usual.map(|v| (v * 2 / 3).max(3)), usual.map(|v| v * 2), [usual[0] + 7, (usual[1] / 2).max(4), usual[2] + 5]]
}

/// Every piece worth looking at: each kind, at four sizes, from fifteen
/// seeds, with its settings as they start and with each turned on.
fn pieces() -> Vec<(Furniture, [i32; 3])> {
    let mut all = Vec::new();
    for kind in kinds() {
        for base in SEEDS {
            // (a fitted plant at two sizes and from one seed: each is half a second's work)
            for (n, size) in sizes(kind).into_iter().enumerate().take(if fitted(kind) { 2 } else { 4 }) {
                for seed in 1..if fitted(kind) { 2 } else { 4 } {
                    let f = Furniture { seed: base + seed + n as u64 * 10, ..Furniture::of(kind) };
                    all.push((f, size));
                    all.push((Furniture { extra: !f.extra, count: seed as i32, choice: (seed as i32 + n as i32) % 6, second: (seed as i32) % 4, ..f }, size));
                }
            }
        }
    }
    all
}

/// Whether two bricks' boxes meet face to face: touching along one axis, and overlapping along both of the others.
fn touch(a: &CellBrick, b: &CellBrick) -> bool {
    (0..3).any(|k| (high(a)[k] == b.min[k] || high(b)[k] == a.min[k]) && (0..3).filter(|j| *j != k).all(|j| a.min[j] < high(b)[j] && b.min[j] < high(a)[j]))
}

#[test]
fn no_two_bricks_of_any_piece_share_room_and_none_leaves_its_box() {
    for (f, size) in pieces() {
        fits(&f, size);
    }
}

/// That no two bricks of `f` at `size` share room and none leaves its box.
fn fits(f: &Furniture, size: [i32; 3]) {
    {
        let model = made(f, size);
        assert!(!model.bricks.is_empty() && model.bricks.len() == model.shades.len(), "{f:?} at {size:?}");
        let mut order: Vec<usize> = (0..model.bricks.len()).collect();
        order.sort_by_key(|i| model.bricks[*i].min[0]);
        for (n, i) in order.iter().enumerate() {
            let a = &model.bricks[*i];
            assert!((0..3).all(|k| a.ext[k] >= 1 && a.min[k] >= 0 && high(a)[k] <= size[k]), "{f:?} at {size:?}: {a:?} is outside the box");
            assert!(shape_info(a.mask).is_some() && model.shades[*i] < 32, "{f:?} at {size:?}: {a:?} is no brick, or has no colour");
            for j in order[n + 1..].iter().take_while(|j| model.bricks[**j].min[0] < high(a)[0]) {
                let b = &model.bricks[*j];
                assert!(!(0..3).all(|k| a.min[k] < high(b)[k] && b.min[k] < high(a)[k]), "{f:?} at {size:?}: {a:?} and {b:?} share room");
            }
        }
    }
}

#[test]
fn nothing_floats_every_part_is_joined_to_what_the_piece_stands_on_or_hangs_from() {
    for (f, size) in pieces() {
        held(&f, size);
    }
}

/// That every brick of `f` at `size` is joined face to face to what it stands on or hangs from.
fn held(f: &Furniture, size: [i32; 3]) {
    {
        let model = made(f, size);
        // what holds it: the floor, or for a chandelier the ceiling, and for a sconce the wall behind it
        let held = |b: &CellBrick| match f.kind {
            Kind::Chandelier | Kind::Basket => high(b)[2] == size[2],
            Kind::Sconce => high(b)[1] == size[1],
            _ => b.min[2] == 0,
        };
        // from the bricks that are held, to every brick that touches one reached already
        // (Of a fitted plant, its container alone: the pot, its rim and hanger, and the soil. The plant is a shape fitted as any plant is, and its leaves are not boards.)
        let kept: Vec<CellBrick> = model.bricks.iter().zip(&model.shades).filter(|(_, shade)| !fitted(f.kind) || **shade <= super::pots::SOIL).map(|(b, _)| *b).collect();
        let model = Model { bricks: kept, ..model };
        let mut reached: Vec<bool> = model.bricks.iter().map(held).collect();
        let mut front: Vec<usize> = (0..reached.len()).filter(|i| reached[*i]).collect();
        assert!(!front.is_empty(), "{f:?} at {size:?}: nothing of it is on the floor");
        while let Some(i) = front.pop() {
            for j in 0..reached.len() {
                if !reached[j] && touch(&model.bricks[i], &model.bricks[j]) {
                    reached[j] = true;
                    front.push(j);
                }
            }
        }
        let loose: Vec<&CellBrick> = model.bricks.iter().zip(&reached).filter(|(_, r)| !**r).map(|(b, _)| b).take(3).collect();
        assert!(loose.is_empty(), "{f:?} at {size:?}: {} bricks hang in the air, such as {loose:?}", reached.iter().filter(|r| !**r).count());
    }
}

#[test]
fn the_same_seed_is_the_same_piece_and_other_seeds_other_pieces() {
    for kind in kinds() {
        let size = Furniture::usual_size(kind).map(|v| v as i32);
        let mut seen = HashSet::new();
        for seed in 0..if fitted(kind) { 4 } else { 60 } {
            let f = Furniture { seed, ..Furniture::of(kind) };
            let (a, b) = (made(&f, size), made(&f, size));
            assert_eq!((&a.bricks, &a.shades, &a.lamps), (&b.bricks, &b.shades, &b.lamps), "{f:?}");
            seen.insert(a.bricks.iter().map(|b| (b.mask, b.min, b.ext)).collect::<Vec<_>>());
        }
        // (sixty seeds: at least three different pieces of any kind, and of most many more)
        assert!(seen.len() >= if fitted(kind) { 2 } else { 3 }, "{kind:?}: only {} different pieces", seen.len());
    }
    // every choice the seed makes comes up over a hundred seeds, and a metal frame never has turned legs, planks or a cornice
    let sets: Vec<Set> = (0..100).map(Set::of).collect();
    let legs: HashSet<String> = sets.iter().map(|s| format!("{:?}", s.leg)).collect();
    assert_eq!(legs.len(), 4, "{legs:?}");
    assert!(sets.iter().any(|s| s.frame == METAL) && sets.iter().any(|s| s.frame == WOOD));
    assert!(sets.iter().filter(|s| s.frame == METAL).all(|s| s.leg == kinds::Leg::Square && !s.planks && !s.moulding && s.heavy == -1));
}

#[test]
fn pieces_of_one_seed_are_a_set() {
    // what a seed picks, it picks without knowing the kind: the legs, the weight, the frame's stuff and the handles are the same on every piece
    for seed in 0..150 {
        let set = Set::of(seed);
        for kind in kinds() {
            let piece = Set::for_piece(&Furniture { seed, ..Furniture::of(kind) });
            // (but a coffee table's legs, which are round whatever the seed: the user, 2026-11-18)
            let piece = if kind == Kind::Coffee {
                assert_eq!(piece.leg, kinds::Leg::Round);
                Set { leg: set.leg, ..piece }
            } else {
                piece
            };
            assert_eq!((piece.leg, piece.heavy, piece.frame, piece.handle, piece.planks, piece.moulding), (set.leg, set.heavy, set.frame, set.handle, set.planks, set.moulding), "{kind:?}, seed {seed}");
        }
        // and the colours a piece starts in are the seed's too
        assert!(kinds().all(|kind| Furniture { seed, ..Furniture::of(kind) }.colour_pick() == Furniture { seed, ..Furniture::of(Kind::Dining) }.colour_pick()));
    }
    // and it shows: a table with turned legs has chairs with turned legs. (A turned leg is the one with a block two cells narrower than the leg, which no other has.)
    let turned = |model: &Model, s: i32| model.bricks.iter().filter(|b| b.ext[0] == s - 2 && b.ext[1] == s - 2 && b.min[2] == 0).count();
    let seed = (0..50).find(|seed| Set::of(*seed).leg == kinds::Leg::Turned).unwrap();
    let f = Furniture { seed, ..Furniture::of(Kind::Dining) };
    assert_eq!((turned(&made(&f, [60, 36, 24]), 4), turned(&made(&Furniture { kind: Kind::Chair, ..f }, [24, 24, 46]), 3)), (4, 4));
    // a setting of the piece's own overrules the seed for that piece alone
    assert_eq!(turned(&made(&Furniture { choice: 1, ..f }, [60, 36, 24]), 4), 0);
}

#[test]
fn every_setting_of_every_kind_changes_the_piece() {
    for kind in kinds() {
        // (large, so that every part has room to be there; but a fitted plant at its usual size and from two seeds, for the time it takes)
        let size = Furniture::usual_size(kind).map(|v| v as i32 * if fitted(kind) { 1 } else { 2 });
        for setting in settings(kind).iter().filter(|s| !matches!(s.field, Field::Shine) && !(Furniture::of(kind).planted() && s.field == Field::Extra)) {
            let mut seen = HashSet::new();
            // (seeds whose own choices leave the setting something to change: no rails between the legs already, and four legs to put them between)
            let open: Vec<u64> = (0..).filter(|seed| { let set = Set::of(*seed); !set.stretcher && set.leg != kinds::Leg::Trestle }).take(5).collect();
            for (n, seed) in open.into_iter().enumerate().take(if fitted(kind) { 2 } else { 5 }) {
                // (a width is a slider of sizes and not of choices: three of them, each a different number of cushions on a bench twice the usual length)
                let values: Vec<i32> = if setting.field == Field::Span { vec![8, 16, 32] } else { (0..=setting.most).collect() };
                for value in values {
                    let mut f = Furniture { seed, extra: false, ..Furniture::of(kind) };
                    // (a bench's back is what its other settings are settings of)
                    f.extra = kind == Kind::Bench && setting.field != Field::Extra;
                    // (and its cushions what their width and bevel are of)
                    if matches!(setting.field, Field::Span | Field::Bevel) {
                        f.second = 2;
                    }
                    match setting.field {
                        Field::Count => f.count = value,
                        Field::Choice => f.choice = value,
                        Field::Second => f.second = value,
                        Field::Span => f.span = value,
                        Field::Bevel => f.bevel = value == 1,
                        _ => f.extra = value == 1,
                    }
                    seen.insert((n, made(&f, size).bricks.iter().map(|b| (b.mask, b.special, b.min, b.ext)).collect::<Vec<_>>()));
                }
            }
            // from some seed at least, every value but Random gives a piece of its own
            let most = (0..5).map(|n| seen.iter().filter(|s| s.0 == n).count()).max().unwrap();
            let want = if setting.field == Field::Span { 3 } else { setting.most.max(2).min(setting.most + 1) - (setting.field == Field::Count) as i32 };
            assert!(most as i32 >= want, "{kind:?}, {}: {most} different pieces from {} values", setting.label, setting.most + 1);
        }
    }
}

#[test]
fn a_lamp_has_its_light_and_a_chandelier_one_to_a_candle() {
    for (f, size) in pieces() {
        let model = made(&f, size);
        // (a plant in a pot has other numbers: its fifth is a green)
        if f.planted() || f.pictured() {
            assert!(model.lamps.is_empty());
            continue;
        }
        let lit = matches!(f.kind, Kind::Lamp | Kind::Chandelier | Kind::Sconce | Kind::Tiffany);
        assert_eq!(model.shades.contains(&LIGHT), lit, "{f:?} at {size:?}");
        assert_eq!(!model.lamps.is_empty(), lit, "{f:?} at {size:?}");
        assert!(model.lamps.len() <= MOST_LIGHTS && model.lamps.iter().all(|n| model.shades[*n] == LIGHT), "{f:?} at {size:?}: {:?}", model.lamps);
        // no two of its lights are the same brick, and but for a chandelier it has one
        let own: HashSet<&usize> = model.lamps.iter().collect();
        assert_eq!(own.len(), model.lamps.len());
        if matches!(f.kind, Kind::Lamp | Kind::Sconce) {
            assert_eq!(model.lamps.len(), 1, "{f:?} at {size:?}");
        }
    }
}

#[test]
fn a_build_of_each_kind_is_exact_turned_and_flipped_too() {
    for (n, (f, [w, d, h])) in pieces().into_iter().enumerate().filter(|(n, _)| n % 7 == 0) {
        let middle = DVec3::new(3.5, -7.0, 20.0 + (n % 2) as f64 * 0.5);
        let spec = Spec { form: Form::Furniture, points: vec![middle], radius: d as f64 / 2.0, stretch: DVec3::new(w as f64 / d as f64, 1.0, h as f64 / d as f64), furniture: f, ..Spec::default() };
        let built = build(&spec).unwrap_or_else(|e| panic!("{f:?}: {e}"));
        let what = format!("{f:?} at {w} by {d} by {h}");
        if fitted(f.kind) {
            // a plant in a pot is exact in its pot and fitted in its plant: it says how far off it is, as any plant does, and it is the same turned
            assert!(built.error > 0.0 && built.error < 0.5 * built.solid && !built.unmeasured && built.shades.len() == built.bricks.len(), "{what}: {} of {}", built.error, built.solid);
            let turned = build(&Spec { turned: 3, flip: [true, false, true], ..spec.clone() }).unwrap();
            assert_eq!((turned.bricks.len(), turned.shades), (built.bricks.len(), built.shades), "{what}");
            continue;
        }
        assert_eq!((built.error, built.unmeasured, built.grain, built.shades.len()), (0.0, false, 1, built.bricks.len()), "{what}");
        // (to a hair: alike bricks are joined after the volume is summed, and a pole's or a round brick's volume added in another order differs in the last bits)
        let summed = built.bricks.iter().map(CellBrick::volume).sum::<f64>();
        assert!((built.solid - summed).abs() < 1e-9 * summed.max(1.0), "{what}: {} built, {summed} in its bricks", built.solid);
        for k in 0..3 {
            let (low, top) = (built.bricks.iter().map(|b| b.min[k]).min().unwrap(), built.bricks.iter().map(|b| high(b)[k]).max().unwrap());
            assert!(top - low <= [w, d, h][k], "{what}, axis {k}: {} across", top - low);
        }
        // measured sample by sample against the form, knowing nothing of how it was laid: no cell differs
        if w * d * h < 30_000 {
            let probe = crate::spec::Probe::new(&spec, 1).unwrap();
            let (volume, wrong) = crate::report::measure(&probe, &built, crate::par::Threads::available()).unwrap();
            // (a curved face is counted at four samples a cell across, so a pole two cells across is a disc of eight samples, which holds about 4% more than the circle)
            let curved = built.bricks.iter().filter(|b| b.is_special()).map(CellBrick::volume).sum::<f64>();
            assert!(wrong == 0.0 && (volume - built.solid).abs() < 2.0 + 0.06 * curved, "{what}: measured {volume} with {wrong} wrong, built {}", built.solid);
        }
        let turned = build(&Spec { turned: 3, flip: [true, false, true], ..spec.clone() }).unwrap();
        assert_eq!((turned.bricks.len(), turned.error, turned.shades), (built.bricks.len(), 0.0, built.shades), "{what}");
        assert!(turned.bricks.iter().all(|b| shape_info(b.mask).is_some()), "{what}");
    }
}

#[test]
fn hostile_sizes_and_settings_of_every_kind_are_built_or_refused_at_once() {
    let started = std::time::Instant::now();
    for kind in kinds() {
        for extreme in if fitted(kind) { vec![-1, 5, i32::MAX] } else { vec![i32::MIN, -1, 0, 1, 5, i32::MAX] } {
            let f = Furniture { seed: u64::MAX, count: extreme, choice: extreme, second: extreme, board: extreme, extra: extreme > 0, ..Furniture::of(kind) };
            // every small size, and sizes far out of proportion: something is built, inside the box
            for size in (1..9).flat_map(|w| (1..7).flat_map(move |d| [1, 2, 3, 5, 8, 13].map(move |h| [w, d, h]))).chain([[3, 300, 4], [400, 3, 9], [5, 5, 600], [900, 700, 30]]) {
                let model = made(&f, size);
                assert!(!model.bricks.is_empty() && model.bricks.iter().all(|b| (0..3).all(|k| b.min[k] >= 0 && high(b)[k] <= size[k])), "{f:?} at {size:?}");
                assert_eq!(model.bricks, made(&f.clamped(), size).bricks);
            }
        }
        // as large as a form may be, in bricks one cell long: refused, and at once, where it would be millions of bricks
        let huge = Model::new(&Furniture::of(kind), [(0.0, 2000.0), (0.0, 2000.0), (0.0, 2000.0)], 1);
        assert!(huge.err().is_some_and(|e| e.contains("too large")), "{kind:?}: built two thousand each way in single cells");
        // in bricks no longer than one cell at a sensible size it is built, of cells
        let cells = Model::new(&Furniture::of(kind), [(0.0, 12.0), (0.0, 9.0), (0.0, 14.0)], 1).unwrap();
        assert!(cells.bricks.iter().all(|b| b.ext == [1, 1, 1]), "{kind:?}");
    }
    assert!(started.elapsed().as_secs() < 60, "it took {:?}", started.elapsed());
}

#[test]
fn a_plant_stands_in_its_pot_and_keeps_out_of_it_and_a_trellis_shows_through_its_climber() {
    use super::pots::{PLANTS, SOIL, STEM};
    for (n, (plant, name)) in PLANTS.into_iter().enumerate() {
        let f = Furniture { second: n as i32 + 1, choice: n as i32 % 4 + 1, ..Furniture::of(Kind::Potted) };
        let model = made(&f, [26, 26, 46]);
        let (pot, grown): (Vec<_>, Vec<_>) = model.bricks.iter().zip(&model.shades).partition(|(_, shade)| **shade <= SOIL);
        // a pot of a few bricks, every one a box or a sloped piece laid by rule, with soil on top; and a plant of dozens or hundreds, small enough to stay a pot plant
        // (dozens since 2026-11-19: a plant is sized to its pot, which is narrower than the box, and a clump grown with fewer flowers where smaller no longer fits)
        assert!((4..40).contains(&pot.len()) && pot.iter().any(|(_, s)| **s == SOIL), "{name}: a pot of {} bricks", pot.len());
        assert!((30..4000).contains(&grown.len()), "{name}: a plant of {} bricks", grown.len());
        // the plant is above the floor of the pot's soil, and stands up out of it (petunias, a mound three times as wide as it is high, the least: a hand above the soil of a pot six tenths of the box's width); it has green in it, and is not all one colour
        let soil = pot.iter().filter(|(_, s)| **s == SOIL).map(|(b, _)| b.min[2]).min().unwrap();
        let (low, top) = (grown.iter().map(|(b, _)| b.min[2]).min().unwrap(), grown.iter().map(|(b, _)| high(b)[2]).max().unwrap());
        assert!(top >= soil + if plant == crate::tree::Kind::Petunia { 4 } else { 8 } && low <= soil + 2, "{name} ({plant:?}): from {low} to {top}, soil at {soil}");
        let colours: HashSet<u8> = grown.iter().map(|(_, s)| **s).collect();
        assert!(colours.len() >= 2 && colours.iter().all(|s| *s >= STEM) && (colours.contains(&LEAF) || colours.contains(&LEAF_DARK)), "{name}: {colours:?}");
        // the same plant from the same seed, and another from another
        assert_eq!(made(&f, [26, 26, 46]).bricks, model.bricks, "{name}");
        assert!(made(&Furniture { seed: 9, ..f }, [26, 26, 46]).bricks != model.bricks, "{name}");
    }
    // a trellis: exact, its lattice the same whatever grows on it, and more of it covered the more coverage is asked for, but never all of it
    let trellis = |books: i32, choice: i32, second: i32| made(&Furniture { books, choice, second, seed: 4, ..Furniture::of(Kind::Trellis) }, [36, 10, 56]);
    for shape in 1..=3 {
        let bare = trellis(0, shape, 2);
        assert!(bare.shades.iter().all(|s| *s <= SOIL) && bare.error == 0.0, "lattice {shape}");
        let covered: Vec<usize> = [20, 60, 100].iter().map(|books| {
            let grown = trellis(*books, shape, 2);
            assert_eq!(grown.bricks[..bare.bricks.len()], bare.bricks[..], "lattice {shape}: the climber moved a slat");
            // (how many cells of the lattice's face have a leaf, a stem or a flower in front of them)
            grown.bricks.iter().zip(&grown.shades).filter(|(_, s)| **s >= STEM).flat_map(|(b, _)| (b.min[0]..high(b)[0]).flat_map(move |x| (b.min[2]..high(b)[2]).map(move |z| (x, z)))).collect::<HashSet<_>>().len()
        }).collect();
        // (the face is 34 across and some 45 up: 1,500 cells)
        assert!(covered[0] > 20 && covered[0] * 2 < covered[1] && covered[1] < covered[2] && covered[2] < 900, "lattice {shape}: {covered:?} cells covered");
    }
    // ivy has no flowers, a clematis one colour of them, a rose two; and a bare trellis is asked for by name
    let flowers = |second: i32| trellis(90, 1, second).shades.iter().filter(|s| **s >= FLOWER).collect::<HashSet<_>>().len();
    assert_eq!([flowers(1), flowers(2), flowers(3), flowers(5)], [0, 1, 2, 0]);
    assert_eq!(trellis(90, 1, 5).bricks, trellis(0, 1, 1).bricks);
}

/// The picture of a framed piece as its pixels: the colour number of each cell of its canvas, row by row from the foot, and where the canvas begins.
fn pixels(model: &Model, [w, d, h]: [i32; 3]) -> Vec<Vec<u8>> {
    let mut grid = vec![vec![255u8; w as usize]; h as usize];
    for (b, shade) in model.bricks.iter().zip(&model.shades).filter(|(b, s)| **s >= pictures::MOUNT && b.min[1] == d - 1 && b.ext[1] == 1) {
        for x in b.min[0]..high(b)[0] {
            for z in b.min[2]..high(b)[2] {
                assert_eq!(grid[z as usize][x as usize], 255, "two bricks of the picture at {x}, {z}");
                grid[z as usize][x as usize] = *shade;
            }
        }
    }
    // (cut down to the canvas: the rows and columns that have any of it)
    grid.into_iter().filter(|row| row.iter().any(|s| *s != 255)).map(|row| row.into_iter().filter(|s| *s != 255).collect()).collect()
}

#[test]
fn a_painting_has_its_subject_and_a_portrait_a_face() {
    let size = [48, 3, 36];
    let painting = |seed: u64, choice: i32, extra: bool| made(&Furniture { seed, choice, extra, ..Furniture::of(Kind::Painting) }, size);
    for seed in 0..40 {
        // a sunset: sky at its top and water at its foot in every column, a sun, and a horizon that is one level line across the picture
        let sunset = pixels(&painting(seed, 1, false), size);
        let (wide, tall) = (sunset[0].len(), sunset.len());
        // (inside a frame a twelfth of the picture's shorter side, three cells, and a cell of liner more where the seed moulds the frame)
        let inside = if Set::of(seed).moulding { (40, 28) } else { (42, 30) };
        assert!((wide, tall) == inside && sunset.iter().all(|row| row.len() == wide), "seed {seed}: {wide} by {tall}");
        assert!(sunset[tall - 1].iter().all(|s| (3..=10).contains(s)) && sunset[0].iter().all(|s| (12..=14).contains(s)), "seed {seed}");
        let horizon = (0..tall).find(|j| sunset[*j].iter().any(|s| !(12..=14).contains(s))).unwrap();
        assert!((8..20).contains(&horizon) && sunset[horizon..].iter().all(|row| row.iter().all(|s| *s != 13 && *s != 14)), "seed {seed}: the horizon at {horizon}");
        assert!(sunset.iter().flatten().filter(|s| **s == 11).count() >= 12 && sunset[horizon].contains(&11), "seed {seed}: no sun on the horizon");
        // a landscape: sky at its top, land or water at its foot, hills of all four ranges, and firs standing on the land
        let land = pixels(&painting(seed, 2, false), size);
        assert!(land[tall - 1].iter().all(|s| (3..=7).contains(s)) && land[0].iter().all(|s| (8..=14).contains(s)), "seed {seed}");
        assert!((8..=11).all(|range| land.iter().flatten().any(|s| *s == range)) && land.iter().flatten().any(|s| *s == 12) && land.iter().flatten().any(|s| *s == 13), "seed {seed}");
        // an abstract: its hues and its ground and nothing else, and no one colour all over it
        let hues = pixels(&painting(seed, 3, false), size);
        let used: HashSet<u8> = hues.iter().flatten().copied().collect();
        assert!(used.len() >= 3 && used.iter().all(|s| (3..=10).contains(s)), "seed {seed}: {used:?}");
        // the same seed is the same picture, the next another, and a subject left to the seed is one of the three
        assert_eq!(pixels(&painting(seed, 1, false), size), sunset);
        assert!(pixels(&painting(seed + 1, 1, false), size) != sunset && land != sunset && hues != land, "seed {seed}");
        let left = pixels(&painting(seed, 0, false), size);
        assert!(left == [&sunset, &land, &hues][subject(&Furniture { seed, ..Furniture::of(Kind::Painting) })][..], "seed {seed}");
    }
    assert_eq!((0..40).map(|seed| subject(&Furniture { seed, ..Furniture::of(Kind::Painting) })).collect::<HashSet<_>>().len(), 3);
    // a mount is a border of its own colour all round the picture, which is smaller by it; and a moulded frame has a sloped liner, in the liner's colour
    let mounted = pixels(&painting(3, 1, true), size);
    assert!(mounted[0].iter().all(|s| *s == pictures::MOUNT) && mounted.iter().all(|row| row[0] == pictures::MOUNT && row[row.len() - 1] == pictures::MOUNT) && mounted[mounted.len() / 2][mounted[0].len() / 2] != pictures::MOUNT);
    let grand = painting((0..100).find(|seed| Set::of(*seed).moulding).unwrap(), 1, true);
    assert!(grand.bricks.iter().zip(&grand.shades).filter(|(b, s)| b.mask != CUBE && **s == pictures::LINER).count() == 8 && grand.shades.iter().filter(|s| **s == pictures::FRAME).count() == 4);
    // few bricks: a sunset 46 by 34 is 1,564 pixels
    assert!(painting(3, 1, false).bricks.len() < 260, "{} bricks", painting(3, 1, false).bricks.len());

    // A portrait: two pupils on one row, as far to each side of the middle as each other; a mouth under them, about the middle; skin round all three; and the whole face its own mirror image. At its usual size and at half of it.
    let mut sitters = HashSet::new();
    for size in [[34, 3, 44], [20, 3, 26]] {
        for seed in 0..60 {
            for wears in [0, 2, 4] {
                let face = pixels(&made(&Furniture { seed, choice: wears, extra: false, ..Furniture::of(Kind::Portrait) }, size), size);
                let wide = face[0].len();
                let what = format!("seed {seed}, wearing {wears}, {wide} wide");
                assert!(face.iter().all(|row| row.iter().rev().eq(row.iter()) || row.iter().any(|s| (13..=17).contains(s))), "{what}: not its own mirror image where it has no parting");
                let pupils: Vec<(usize, usize)> = (0..face.len()).flat_map(|j| (0..wide).map(move |i| (i, j))).filter(|(i, j)| face[*j][*i] == 19).collect();
                assert!(pupils.len() == 2 && pupils[0].1 == pupils[1].1 && pupils[0].0 + pupils[1].0 == wide - 1 && pupils[1].0 - pupils[0].0 >= 2, "{what}: pupils at {pupils:?}");
                let lips: Vec<(usize, usize)> = (0..face.len()).flat_map(|j| (0..wide).map(move |i| (i, j))).filter(|(i, j)| face[*j][*i] == 20).collect();
                assert!(lips.len() >= 2 && lips.iter().all(|(i, j)| *j < pupils[0].1 && *i > pupils[0].0.saturating_sub(2) && *i < pupils[1].0 + 2), "{what}: a mouth at {lips:?}");
                // (the ends of the mouth are its highest cells: it smiles)
                let ends = (lips.iter().map(|l| l.0).min().unwrap(), lips.iter().map(|l| l.1).max().unwrap());
                assert!(lips.contains(&ends), "{what}: the mouth does not turn up: {lips:?}");
                let skin = |s: u8| (5..=12).contains(&s);
                assert!(skin(face[pupils[0].1][wide / 2]) || face[pupils[0].1][wide / 2] == 26, "{what}: no face between the eyes");
                assert!(face[0].iter().any(|s| (21..=25).contains(s)) && face[face.len() - 1].iter().all(|s| *s == 3 || (13..=17).contains(s) || *s == 28), "{what}: no shoulders at the foot, or no ground at the top");
                sitters.insert(face);
            }
        }
    }
    // (sixty seeds, three ways of dressing, two sizes: nearly every one a different sitter)
    assert!(sitters.len() > 300, "only {} different sitters", sitters.len());
}

#[test]
fn a_coffee_table_has_a_pane_of_glass_in_a_wooden_frame() {
    for seed in 0..20 {
        let size = [28, 16, 10];
        let model = made(&Furniture { seed, ..Furniture::of(Kind::Coffee) }, size);
        let glass: Vec<&CellBrick> = model.bricks.iter().zip(&model.shades).filter(|(_, s)| **s == GLASS).map(|(b, _)| b).collect();
        // one pane, at the top, with wood on every side of it at that height
        assert!(glass.len() == 1 && high(glass[0])[2] == size[2], "seed {seed}: {glass:?}");
        let pane = glass[0];
        assert!(pane.min[0] >= 2 && pane.min[1] >= 2 && high(pane)[0] <= size[0] - 2 && high(pane)[1] <= size[1] - 2, "seed {seed}: {pane:?}");
        let rim = model.bricks.iter().zip(&model.shades).filter(|(b, s)| **s == WOOD && high(b)[2] == size[2] && b.min[2] < size[2]).count();
        assert!(rim >= 4, "seed {seed}: a rim of {rim} pieces");
    }
    // too small for a pane, it is a plain top
    assert!(!made(&Furniture::of(Kind::Coffee), [6, 6, 5]).shades.contains(&GLASS));
}

/// The bar stool as docs/plan/furniture.md Part 3 has it, at its usual 10
/// by 10 by 19: the seat's top at 19 and the seat the game's 2x2 round
/// plate; the foot ring at two fifths of the height; the column a pole in
/// the middle; every brick in the box. Its pedestal and its legs are
/// plainly different below the seat, and with a back the seat is lower.
#[test]
fn a_bar_stool_is_a_round_seat_on_a_pole_or_legs() {
    use crate::special::{Piece, ASSETS};
    let asset = |b: &CellBrick| b.special.asset(b.ext).map(|a| a.name);
    let stool = |choice: i32, extra: bool| made(&Furniture { choice, extra, second: 1, ..Furniture::of(Kind::BarStool) }, [10, 10, 19]);
    let pedestal = stool(1, false);
    assert!(pedestal.bricks.iter().all(|b| (0..3).all(|k| b.min[k] >= 0 && high(b)[k] <= [10, 10, 19][k])));
    let seat = pedestal.bricks.iter().find(|b| high(b)[2] == 19).expect("a seat at the top");
    assert_eq!((asset(seat), seat.min, seat.ext), (Some("B_2x2F_Round"), [0, 0, 17], [10, 10, 2]));
    let column = pedestal.bricks.iter().find(|b| b.special.piece() == Some(Piece::Pole) && b.ext[2] > 5).expect("a column");
    assert_eq!((column.min[0] * 2 + column.ext[0], column.min[1] * 2 + column.ext[1]), (10, 10), "the column is in the middle");
    // the ring: four rounded corners and the bars between them, at 8 up (two fifths of 19, rounded)
    let corners: Vec<&CellBrick> = pedestal.bricks.iter().filter(|b| b.special.piece() == Some(Piece::RoundCorner)).collect();
    assert!(corners.len() == 4 && corners.iter().all(|b| b.min[2] == 8), "{corners:?}");
    // every special brick is one the game has at its size
    assert!(pedestal.bricks.iter().filter(|b| b.is_special()).all(|b| asset(b).is_some_and(|name| ASSETS.iter().any(|a| a.name == name))));
    let legs = stool(2, false);
    let below = |m: &Model| m.bricks.iter().filter(|b| high(b)[2] <= 17).map(|b| (b.special, b.min, b.ext)).collect::<HashSet<_>>();
    assert!(below(&pedestal).is_disjoint(&below(&legs)));
    assert_eq!(legs.bricks.iter().filter(|b| b.special.piece() == Some(Piece::Pole) && b.min[2] == 0).count(), 4, "four round legs");
    let backed = stool(1, true);
    assert!(backed.bricks.iter().filter(|b| matches!(b.special.piece(), Some(Piece::Round | Piece::RoundPlate | Piece::RoundWide))).all(|b| high(b)[2] < 19) && backed.bricks.iter().any(|b| high(b)[2] == 19));
}

/// Where a piece is round it is the game's round brick: a coffee table's
/// legs and any table's chosen as Round are poles as thick as its square
/// legs would be, and a lamp's stem is a pole; a pedestal's column is too.
#[test]
fn round_parts_are_poles_and_square_ones_are_not() {
    use crate::special::Piece;
    let poles = |m: &Model| m.bricks.iter().filter(|b| b.special.piece() == Some(Piece::Pole)).count();
    let coffee = made(&Furniture::of(Kind::Coffee), [28, 16, 10]);
    assert_eq!(coffee.bricks.iter().filter(|b| b.special.piece() == Some(Piece::Pole) && b.min[2] == 0).count(), 4);
    assert_eq!(poles(&made(&Furniture { choice: 1, ..Furniture::of(Kind::Coffee) }, [28, 16, 10])), 0, "square legs asked for");
    let square = made(&Furniture { choice: 1, ..Furniture::of(Kind::Dining) }, [44, 24, 19]);
    let round = made(&Furniture { choice: 6, ..Furniture::of(Kind::Dining) }, [44, 24, 19]);
    let feet = |m: &Model| m.bricks.iter().filter(|b| b.min[2] == 0).map(|b| (b.min, b.ext)).collect::<Vec<_>>();
    assert_eq!((feet(&square), poles(&square), poles(&round)), (feet(&round), 0, 4));
    assert!(poles(&made(&Furniture { choice: 5, ..Furniture::of(Kind::Side) }, [12, 12, 14])) >= 1, "a pedestal's column");
    assert!(poles(&made(&Furniture::of(Kind::Lamp), [9, 9, 15])) >= 1, "a lamp's stem");
}

/// A bench's cushions (the user, 2026-11-19): as many of **Cushion width**
/// as its seat holds, so one on the usual bench and more on a longer one;
/// a seam of one cell between each two; the leftover shared between the
/// ends; and bevelled, ramps and corner pieces round each top, or flat
/// with no sloped brick at all.
#[test]
fn a_bench_has_a_cushion_for_each_width_of_its_seat_with_seams_between() {
    use crate::shapes::{shape_info, Kind as Shape};
    // (the cushions are the fabric at the top of a backless bench with a cushioned seat)
    let bench = |w: i32, bevel: bool| made(&Furniture { second: 2, bevel, ..Furniture::of(Kind::Bench) }, [w, 10, 11]);
    let runs = |m: &Model, w: i32| {
        // the cells along the middle of the seat's top layer that are cushion, and where each run of them starts and ends
        let top: HashSet<i32> = m.bricks.iter().zip(&m.shades).filter(|(b, s)| **s == FABRIC && b.min[2] == 10 && b.min[1] <= 5 && high(b)[1] > 5).flat_map(|(b, _)| b.min[0]..high(b)[0]).collect();
        let mut out: Vec<(i32, i32)> = Vec::new();
        for x in 0..w {
            if top.contains(&x) {
                match out.last_mut() {
                    Some(run) if run.1 == x => run.1 = x + 1,
                    _ => out.push((x, x + 1)),
                }
            }
        }
        out
    };
    for bevel in [false, true] {
        for (w, n) in [(34, 1), (68, 2), (102, 3), (200, 6)] {
            let m = bench(w, bevel);
            let r = runs(&m, w);
            assert_eq!(r.len(), n, "a bench {w} long, bevelled {bevel}: {r:?}");
            // each a cushion width (32), a seam of one cell between each two, and the ends within a cell of each other
            assert!(r.iter().all(|(a, b)| b - a == 32), "{w}: {r:?}");
            assert!(r.windows(2).all(|p| p[1].0 - p[0].1 == 1), "{w}: seams {r:?}");
            assert!(((r[0].0 - 1) - (w - 1 - r[n - 1].1)).abs() <= 1, "{w}: ends {r:?}");
            let sloped = m.bricks.iter().zip(&m.shades).filter(|(b, s)| **s == FABRIC && b.mask != crate::shapes::CUBE).map(|(b, _)| shape_info(b.mask).unwrap().kind).collect::<Vec<_>>();
            if bevel {
                // a ramp along each of four sides and a corner piece at each of four corners, to every cushion
                assert_eq!(sloped.iter().filter(|k| **k == Shape::Ramp).count(), 4 * n, "{w}");
                assert_eq!(sloped.iter().filter(|k| **k == Shape::Hip).count(), 4 * n, "{w}");
            } else {
                assert!(sloped.is_empty(), "{w}: flat cushions have no sloped brick");
            }
        }
    }
    // a narrower cushion: as many as fit; wider than the seat, one the seat's length
    assert_eq!(runs(&made(&Furniture { second: 2, span: 10, ..Furniture::of(Kind::Bench) }, [34, 10, 11]), 34), vec![(1, 11), (12, 22), (23, 33)]);
    assert_eq!(runs(&made(&Furniture { second: 2, span: 60, ..Furniture::of(Kind::Bench) }, [34, 10, 11]), 34), vec![(1, 33)]);
    assert_eq!(seating::cushions(32, 32), vec![(0, 32)]);
    assert_eq!(seating::cushions(66, 32), vec![(0, 32), (33, 32)]);
    assert_eq!(seating::cushions(70, 32), vec![(2, 32), (35, 32)]);
}

/// The modern beds (the user, 2026-11-23: "add more variations to the
/// bed i.e., more modern variations"): the platform, upholstered, sleigh
/// and metal-frame beds and the modern four-poster, with and without its
/// curtains. Each, at four sizes and from three seeds, fits its box with
/// no two bricks sharing room and stands joined to the floor; at the usual size each is unlike every
/// other design, the classic ones included; and each keeps its mattress,
/// blanket and pillows. Every design is its own mirror image: see
/// `every_bed_is_its_own_mirror_image_at_odd_and_even_widths`.
#[test]
fn each_modern_bed_fits_its_box_stands_and_is_its_own() {
    let modern: Vec<Furniture> = (4..=7).map(|choice| Furniture { choice, ..Furniture::of(Kind::Bed) }).chain([true, false].map(|extra| Furniture { choice: 5, extra, ..Furniture::of(Kind::FourPoster) })).collect();
    for f in &modern {
        for (n, size) in sizes(f.kind).into_iter().enumerate() {
            for seed in [1, 2, 3 + n as u64] {
                let f = Furniture { seed, ..*f };
                fits(&f, size);
                held(&f, size);
                let own = cells(&made(&f, size));
                for shade in [LINEN, FABRIC, ACCENT] {
                    assert!(own.iter().any(|(_, s)| *s == shade), "{f:?} at {size:?}: no bricks of colour {shade}");
                }
            }
        }
    }
    // at the usual size, unlike every other design of its kind
    let usual = |f: &Furniture| cells(&made(f, Furniture::usual_size(f.kind).map(|v| v as i32)));
    let all: Vec<Furniture> = (1..=7).map(|choice| Furniture { choice, ..Furniture::of(Kind::Bed) }).chain((1..=5).map(|choice| Furniture { choice, extra: false, ..Furniture::of(Kind::FourPoster) })).collect();
    for (i, a) in all.iter().enumerate() {
        for b in &all[i + 1..] {
            assert!(a.kind != b.kind || usual(a) != usual(b), "{a:?} and {b:?} are the same bed");
        }
    }
}

/// What a piece is: the cells of each colour (a brick's box, whatever its shape).
fn cells(model: &Model) -> HashSet<([i32; 3], u8)> {
    model.bricks.iter().zip(&model.shades).flat_map(|(b, s)| (0..b.ext[2]).flat_map(move |z| (0..b.ext[1]).flat_map(move |y| (0..b.ext[0]).map(move |x| ([b.min[0] + x, b.min[1] + y, b.min[2] + z], *s))))).collect()
}

/// The seed picks among every design (the user, 2026-11-23: "the seed
/// should include the new designs"): a plain bed's seven, the classic
/// three by their headboards, and a four-poster's five.
#[test]
fn the_seed_picks_every_design_of_bed() {
    let (mut beds, mut backs, mut posters) = (HashSet::new(), HashSet::new(), HashSet::new());
    for seed in 0..200 {
        let f = Furniture { seed, ..Furniture::of(Kind::Bed) };
        beds.insert(bed::chosen(&f));
        if bed::design(&f) == bed::Design::Classic {
            backs.insert(format!("{:?}", Set::for_piece(&f).back));
        }
        posters.insert(format!("{:?}", four_poster::design(&Furniture { seed, ..Furniture::of(Kind::FourPoster) })));
    }
    assert_eq!(beds, (1..=7).collect(), "the seed's designs of bed");
    assert_eq!(backs.len(), 3, "the seed's classic headboards: {backs:?}");
    assert_eq!(posters.len(), 5, "the seed's four-posters: {posters:?}");
}

/// Every design of bed and four-poster, at four sizes and at each a cell
/// wider, so at odd widths and even, from three seeds, with and without a
/// footboard or curtains, and at each width from 7 to 13, is its own mirror image from side to side; but
/// for the pillows, the accent colour, of which two share a width that
/// may be odd, one a cell wider. A classic bed's slatted headboard laid
/// its slats from one side at an odd width until the user asked
/// (2026-11-23) that it be fixed.
#[test]
fn every_bed_is_its_own_mirror_image_at_odd_and_even_widths() {
    let all = (1..=7).map(|choice| (Kind::Bed, choice)).chain((1..=5).map(|choice| (Kind::FourPoster, choice)));
    for (kind, choice) in all {
        // (and narrow ones, where a headboard has room for few slats)
        let usual = Furniture::usual_size(kind).map(|v| v as i32);
        for size in sizes(kind).into_iter().flat_map(|s| [s, [s[0] + 1, s[1], s[2]]]).chain((7..=13).map(|w| [w, usual[1], usual[2]])) {
            for (seed, extra) in [(1, false), (2, true), (3, true)] {
                let f = Furniture { seed, extra, choice, ..Furniture::of(kind) };
                let plain: HashSet<([i32; 3], u8)> = cells(&made(&f, size)).into_iter().filter(|(_, s)| *s != ACCENT).collect();
                let mirrored: HashSet<([i32; 3], u8)> = plain.iter().map(|(p, s)| ([size[0] - 1 - p[0], p[1], p[2]], *s)).collect();
                assert!(plain == mirrored, "{f:?} at {size:?}: not its own mirror image, {} cells differ, such as {:?}", plain.symmetric_difference(&mirrored).count(), plain.difference(&mirrored).take(6).collect::<Vec<_>>());
            }
        }
    }
}

/// A sleigh bed's head- and footboards curve out in ramps, not in rows
/// stepped a cell at a time (the user, 2026-11-23: "fix the sleigh with
/// ramps"), and keep to the outline: each sloped brick lies between the
/// board's upright face and the end of the bed's box, above the floor,
/// within the box's height, and its board stands on the floor.
#[test]
fn a_sleigh_beds_boards_curve_in_ramps_within_its_outline() {
    use crate::shapes::{shape_info, Kind as Shape};
    for size in sizes(Kind::Bed).into_iter().flat_map(|s| [s, [s[0] + 1, s[1], s[2]]]) {
        let m = made(&Furniture { choice: 6, ..Furniture::of(Kind::Bed) }, size);
        let d = size[1];
        let (thick, lean) = (2.min(d / 8).max(1), parts::share(d, 0.1, 2.min(d / 8).max(1), 8));
        let sloped: Vec<&CellBrick> = m.bricks.iter().zip(&m.shades).filter(|(b, s)| **s == WOOD && b.mask != crate::shapes::CUBE).map(|(b, _)| b).collect();
        if thick < 2 {
            assert!(sloped.is_empty(), "{size:?}: a board a cell thick stands upright");
            continue;
        }
        let (head, foot): (Vec<&&CellBrick>, Vec<&&CellBrick>) = sloped.iter().partition(|b| b.min[1] >= d / 2);
        assert!(head.len() >= 4 && foot.len() >= 2, "{size:?}: {} sloped bricks at the head and {} at the foot", head.len(), foot.len());
        for b in &sloped {
            assert_eq!(shape_info(b.mask).unwrap().kind, Shape::Ramp, "{size:?}: {b:?}");
            assert!(b.ext[1] == 1 && b.min[2] > 0 && high(b)[2] <= size[2], "{size:?}: {b:?}");
            let inside = if b.min[1] >= d / 2 { b.min[1] >= d - lean - thick && high(b)[1] <= d } else { b.min[1] >= 0 && high(b)[1] <= lean + thick };
            assert!(inside, "{size:?}: {b:?} is outside its board's room");
        }
        held(&Furniture { choice: 6, ..Furniture::of(Kind::Bed) }, size);
        fits(&Furniture { choice: 6, ..Furniture::of(Kind::Bed) }, size);
    }
}
