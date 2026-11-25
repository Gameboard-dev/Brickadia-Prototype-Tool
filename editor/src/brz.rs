//! The workspace as a Brickadia prefab file (.brz), and that file on the
//! clipboard, for the game to paste: the editor's one route into the game.
//!
//! Desktop only. A web page may put text and images on the clipboard and
//! nothing else, so there is no way for the browser editor to offer a file.
//! https://developer.mozilla.org/en-US/docs/Web/API/Clipboard/write
//!
//! The file is written with the `brdb` crate, which is the game community's
//! own reader and writer of the format.

use crate::state::{Painted, Placed, TurnedPainted};
use crate::store::{describe, forms_in};
use brickloft_core::orient::{Models, Solver};
use brickloft_core::shapes::Kind;
use brdb::{BString, Brick, BrickSize, BrickType, Collision, Color, Direction, Rotation, World};

mod pasted;
use pasted::placed_brick;
pub use pasted::{bricks_by_grid, bricks_of, foreign, seen, Pasted, Seen};

/// The game's brick asset for each shape: the catalogue's (see
/// `brickloft_core::bricks::CATALOGUE`), where every brick the editor
/// draws is named once.
fn asset(kind: Kind) -> &'static str {
    brickloft_core::bricks::micro_asset(kind).name
}

/// What a brick with no colour of its own gets in a file, which has no
/// player to take a colour from: the neutral one the editor draws it in.
use crate::paint::UNPAINTED;

/// The intensity water's glass is written with, of 10 (see `brick_for`).
const WATER_INTENSITY: u8 = 6;
const ICE_INTENSITY: u8 = 3;

/// Largest file a paste will read. A prefab of a million bricks is a few
/// megabytes; anything near this is not one of ours.
pub(crate) const MAX_FILE: u64 = 64 << 20;

/// The bricks as a prefab, with the forms they were built from in its
/// description. `Err` names the first brick that cannot be placed.
///
/// A chunk of more bricks than the game reads has those over it put on
/// grids of their own (see [`pieces`]).
pub fn prefab(bricks: &[Painted], forms: &[Placed]) -> Result<World, String> {
    prefab_with(bricks, forms, &[])
}

/// [`prefab`], with the forms' parts on grids of their own (a curved
/// wall's segments: see `State::turned_painted`), each on a grid of its own
/// in the prefab too.
pub fn prefab_with(bricks: &[Painted], forms: &[Placed], turned: &[TurnedPainted]) -> Result<World, String> {
    prefab_within(bricks, forms, turned, MOST_IN_A_CHUNK, 0)
}

/// Where a form's part on a grid of its own stands in the game: its grid's
/// turn, and where the grid's origin is, in game units, such that a brick
/// written on it as [`brick_for`] writes one at `[1, 1, 1]` stands where
/// the part's cell is. A point `p` of the form's cells is at `2 p - 1 +
/// place` units on its form's grid (cell 0 spans -1 to 1: see `lowest`),
/// and a cell `l` of the part is at `at + turn l` of the form's: so the
/// part's grid is the form's grid turned by `turn`, its origin at
/// `2 at - 1 + place` on the form's grid. The form's grid is the world's,
/// raised by `raise`, or its own at an angle (see `prefab_within`).
pub(crate) fn turned_grid(part: &TurnedPainted, spec: &brickloft_core::spec::Spec, place: [i32; 3], raise: i32) -> (brickloft_core::DQuat, brickloft_core::DVec3) {
    use brickloft_core::{DMat3, DQuat, DVec3};
    let turn = DQuat::from_mat3(&DMat3::from_cols(DVec3::from_array(part.turn[0]), DVec3::from_array(part.turn[1]), DVec3::from_array(part.turn[2])));
    let on_form = DVec3::from_array(part.at) * 2.0 - DVec3::ONE + DVec3::from_array(place.map(f64::from));
    if crate::state::on_own_grid(spec) {
        let [x, y, z, w] = if spec.grid == crate::state::APART { crate::state::LEVEL } else { spec.grid };
        let form = DQuat::from_xyzw(x, y, z, w).normalize();
        (form * turn, DVec3::from_array(spec.grid_at) * 2.0 + DVec3::new(0.0, 0.0, f64::from(raise)) + form * on_form)
    } else {
        (turn, on_form + DVec3::new(0.0, 0.0, f64::from(raise)))
    }
}

/// [`prefab`], with no chunk of more than `most` bricks (the game's
/// limit, or a small one in a test), and every brick `raise` game units
/// higher: a world's Z offset (see `world::save`). A prefab is never
/// raised, since the game sets it down by its own box wherever the
/// player puts it.
///
/// Raised here, before the chunks are counted, and not by moving the
/// bricks of the world made: bricks moved after [`pieces`] would fall
/// into other chunks, which could then hold more than `most`.
pub(crate) fn prefab_within(bricks: &[Painted], forms: &[Placed], turned: &[TurnedPainted], most: usize, raise: i32) -> Result<World, String> {
    let solver = Solver::new(&Models::default());
    let mut world = World::new();
    world.meta.bundle.description = describe(forms);
    // Forms whose grid is at an angle go on that grid, frozen where it
    // stands: one grid for all the forms that share it. (That the game takes
    // such a prefab from the clipboard was tried with a trial file, before
    // the editor turned forms freely.)
    // (asked once of each form, not once of each brick: a plant is grown again to answer)
    let stuffs: Vec<Box<dyn Fn(&brickloft_core::shapes::CellBrick) -> Stuff>> = forms.iter().map(|f| stuff_of(&f.0)).collect();
    let stuff = |form: usize, cell: &brickloft_core::shapes::CellBrick| stuffs.get(form).map_or(Stuff::Solid, |of| of(cell));
    // each grid at an angle, with the spec of a form on it, for where it is
    let mut own: std::collections::BTreeMap<u32, (Vec<Brick>, &brickloft_core::spec::Spec)> = std::collections::BTreeMap::new();
    for (cell, colour, form, place) in bricks {
        let placed = forms.get(*form).map(|f| &f.0);
        // (a Bricks form's bricks are written from the form itself, below: each as the asset, size and turn it was given)
        if placed.is_some_and(|spec| spec.form == brickloft_core::spec::Form::Bricks) {
            continue;
        }
        // (a brick on a grid of its own stands on that grid, which is raised whole, below)
        let own_grid = placed.filter(|spec| crate::state::on_own_grid(spec));
        let at = if own_grid.is_some() { *place } else { [place[0], place[1], place[2] + raise] };
        let brick = brick_for(&solver, cell, *colour, at, stuff(*form, cell))?;
        match own_grid {
            Some(spec) => own.entry(spec.on_grid).or_insert_with(|| (Vec::new(), spec)).0.push(brick),
            None => world.bricks.push(brick),
        }
    }
    for (spec, _, place) in forms.iter().filter(|f| f.0.form == brickloft_core::spec::Form::Bricks) {
        if crate::state::on_own_grid(spec) {
            own.entry(spec.on_grid).or_insert_with(|| (Vec::new(), spec)).0.extend(spec.bricks.iter().map(|b| placed_brick(b, *place)));
        } else {
            let at = [place[0], place[1], place[2] + raise];
            world.bricks.extend(spec.bricks.iter().map(|b| placed_brick(b, at)));
        }
    }
    for (on_grid, spec) in own.into_values() {
        // (a level grid of its own, kept turned by nothing in another way, is written as the game wrote it: see `state::APART`)
        let [x, y, z, w] = if spec.grid == crate::state::APART { crate::state::LEVEL } else { spec.grid }.map(|v| v as f32);
        // where the grid is, in units, of which there are two to a cell; raised as the world's bricks are
        let at = spec.grid_at.map(|v| (v * 2.0) as f32);
        let grid = brdb::Entity { frozen: true, location: (at[0], at[1], (spec.grid_at[2] * 2.0 + f64::from(raise)) as f32).into(), rotation: brdb::Quat4f { x, y, z, w }, ..Default::default() };
        for piece in pieces(on_grid, brdb::CHUNK_HALF, most) {
            world.add_brick_grid(grid.clone(), piece);
        }
    }
    // Each form's part on a grid of its own (a curved wall's segment) on a
    // grid of its own, frozen where it stands (see `turned_grid`), and cut
    // into pieces as any grid is where a chunk of it would hold too many.
    for part in turned {
        let Some((spec, _, place)) = forms.get(part.form) else { continue };
        let (turn, at) = turned_grid(part, spec, *place, raise);
        let laid = part.bricks.iter().map(|(cell, colour)| brick_for(&solver, cell, *colour, [1, 1, 1], stuff(part.form, cell))).collect::<Result<Vec<Brick>, String>>()?;
        let grid = brdb::Entity { frozen: true, location: (at.x as f32, at.y as f32, at.z as f32).into(), rotation: brdb::Quat4f { x: turn.x as f32, y: turn.y as f32, z: turn.z as f32, w: turn.w as f32 }, ..Default::default() };
        for piece in pieces(laid, brdb::CHUNK_HALF, most) {
            world.add_brick_grid(grid.clone(), piece);
        }
    }
    // (the prefab's pivot and bounds are those of the world's grid as built, before any of it goes on grids of its own)
    world.make_prefab();
    let mut main = pieces(std::mem::take(&mut world.bricks), 0, most).into_iter();
    world.bricks = main.next().unwrap_or_default();
    for piece in main {
        // (where the world's grid is, unturned: each brick stays where it was)
        world.add_brick_grid(brdb::Entity { frozen: true, ..Default::default() }, piece);
    }
    if !world.grids.is_empty() {
        world.register_all_components();
    }
    // (A brick with a light on it names a kind of component, which the file must declare. Only those used: the writer's own note is that its whole catalogue can make the game refuse the file.)
    if world.bricks.iter().chain(world.grids.iter().flat_map(|g| &g.1)).any(|b| !b.components.is_empty()) {
        world.register_used_components();
    }
    Ok(world)
}

/// The bottom of the lowest brick as [`prefab`] writes it, in game units
/// up from the world's 0, which is the game's ground (a brick written at
/// height 6 with the half-height of 6 that a 1x1 brick has rests on it in
/// the `brdb` crate's `write_brick` example). Of a brick on the world's
/// grid, the floor of its box; of one on a grid at an angle, the lowest
/// corner of its box, turned and moved as the grid is. `None` with no
/// bricks. What Save as World's "Sit on the ground" raises a world by
/// (see `world::on_ground`).
///
/// From the cells and the Bricks forms' bricks, whose boxes are already
/// along the world's axes, as [`brick_for`] and `placed_brick` place
/// them; not from the bricks written, whose boxes are their assets' sizes
/// still to be turned by their orientations.
pub fn lowest(bricks: &[Painted], forms: &[Placed], turned: &[TurnedPainted]) -> Option<f64> {
    use brickloft_core::{spec::Form, DVec3};
    // (a part on a grid of its own: the lowest corner of each of its bricks, its grid turned and placed as `prefab_within` writes it,
    // where a cell's corner `l` is at `2 l` units on its grid; see `turned_grid`)
    let parts = turned.iter().filter_map(|part| {
        let (spec, _, place) = forms.get(part.form)?;
        let (turn, at) = turned_grid(part, spec, *place, 0);
        part.bricks.iter().flat_map(|(b, _)| (0..8).map(move |c| DVec3::new(f64::from(b.min[0] + if c & 1 == 1 { b.ext[0] } else { 0 }), f64::from(b.min[1] + if c & 2 == 2 { b.ext[1] } else { 0 }), f64::from(b.min[2] + if c & 4 == 4 { b.ext[2] } else { 0 })))).map(|l| (at + turn * (l * 2.0)).z).reduce(f64::min)
    });
    // of each form on a grid of its own, how far up the world each of the grid's axes goes
    let ups: Vec<Option<[f64; 3]>> = forms
        .iter()
        .map(|(spec, ..)| {
            crate::state::on_own_grid(spec).then(|| {
                let turn = if spec.grid == crate::state::APART { crate::state::LEVEL } else { spec.grid };
                [DVec3::X, DVec3::Y, DVec3::Z].map(|axis| crate::state::turned_way(turn, axis, false).z)
            })
        })
        .collect();
    // The lowest of a box, `lo` to `hi` in units on its form's grid, in the
    // world: on the world's grid its floor; on a grid at an angle its
    // lowest corner, which, height being linear in a point, takes along
    // each axis whichever end the turn carries lower (one sum, not eight
    // corners turned).
    let low = |form: usize, lo: [i32; 3], hi: [i32; 3]| match (ups.get(form).copied().flatten(), forms.get(form)) {
        (Some(up), Some((spec, ..))) => spec.grid_at[2] * 2.0 + (0..3).map(|k| (up[k] * f64::from(lo[k])).min(up[k] * f64::from(hi[k]))).sum::<f64>(),
        _ => f64::from(lo[2]),
    };
    // (a Bricks form's bricks are those of the form itself, as `prefab_within` writes them)
    let cells = bricks.iter().filter(|b| forms.get(b.2).is_none_or(|f| f.0.form != Form::Bricks)).map(|(cell, _, form, place)| {
        // (cell 0 spans -1 to 1 units: see `brick_for`)
        low(*form, [0, 1, 2].map(|k| 2 * cell.min[k] - 1 + place[k]), [0, 1, 2].map(|k| 2 * (cell.min[k] + cell.ext[k]) - 1 + place[k]))
    });
    let placed = forms.iter().enumerate().filter(|(_, f)| f.0.form == Form::Bricks).flat_map(|(form, (spec, _, place))| {
        spec.bricks.iter().map(move |b| {
            // (its middle is its low corner and its half-extent, a unit down: see `placed_brick`)
            let high = b.high();
            low(form, [0, 1, 2].map(|k| b.low[k] - 1 + place[k]), [0, 1, 2].map(|k| high[k] - 1 + place[k]))
        })
    });
    cells.chain(placed).chain(parts).reduce(f64::min)
}

/// The most bricks the game reads in one chunk of a grid. A chunk is a
/// cube of 2048 units (`brdb::CHUNK_SIZE`), fixed by the format, and
/// holds its bricks as arrays one entry to a brick (`BrickTypeIndices`
/// and the rest). The game refuses an array longer than its setting
/// `br.Msgpack.Default.MaxContainerSize`, whose default is 1,000,000,
/// with "While reading field BrickTypeIndices: While reading array
/// length: mpack_error_too_big", and does not load the world at all; a
/// prefab of 1,986,208 bricks in a chunk would not paste either. (Read
/// from the game's program, the build that writes CL16507: the
/// setting's default where it is made, and the reader comparing an
/// array's length with it. The largest chunk of the worlds the game
/// wrote here holds 258,498 bricks; the world it refused, 1,727,173.)
pub(crate) const MOST_IN_A_CHUNK: usize = 1_000_000;

/// The bricks of one grid in pieces, the first to stay on the grid and
/// each other to go on a grid of its own at the same place and turn, so
/// that no chunk holds more than `most` bricks. A chunk with more is cut
/// into as few pieces as will do, of even size, in layers from the bottom
/// up (so that each grid is one block of the build, not bricks strewn
/// through it); a piece of `most` bricks or fewer can be in no chunk of
/// more. Bricks keep their places on the grid, so nothing moves in the
/// game. `shift` is what the writer takes off a brick's place on a grid
/// other than the world's (`brdb::World::add_brick_grid`), so that the
/// chunks counted are those it writes.
///
/// A build under the limit, which is every build but the densest, is
/// given back as it is, after one count of its chunks.
fn pieces(bricks: Vec<Brick>, shift: i32, most: usize) -> Vec<Vec<Brick>> {
    use std::collections::HashMap;
    let most = most.max(1);
    let chunk = |b: &Brick| {
        let c = (b.position - brdb::Position::new(shift, shift, shift)).to_relative().0;
        (c.x, c.y, c.z)
    };
    let mut count: HashMap<(i16, i16, i16), usize> = HashMap::new();
    for b in &bricks {
        *count.entry(chunk(b)).or_default() += 1;
    }
    if count.values().all(|&n| n <= most) {
        return vec![bricks];
    }
    // each chunk of too many, with its bricks, in an order that does not depend on the hash
    let mut full: HashMap<(i16, i16, i16), Vec<u32>> = count.into_iter().filter(|&(_, n)| n > most).map(|(c, n)| (c, Vec::with_capacity(n))).collect();
    for (i, b) in bricks.iter().enumerate() {
        if let Some(of) = full.get_mut(&chunk(b)) {
            of.push(i as u32);
        }
    }
    let mut full: Vec<_> = full.into_iter().collect();
    full.sort_unstable_by_key(|f| f.0);
    // which piece each brick goes in: 0 stays, and the pieces after it are numbered across the chunks
    let mut piece = vec![0u32; bricks.len()];
    let mut next = 1;
    for (_, mut of) in full {
        of.sort_unstable_by_key(|&i| {
            let p = bricks[i as usize].position;
            (p.z, p.y, p.x, i)
        });
        let (n, k) = (of.len(), of.len().div_ceil(most));
        for (rank, &i) in of.iter().enumerate() {
            // (rank * k / n: k pieces of n / k bricks, rounded up, the first of them staying)
            let cut = (rank * k / n) as u32;
            piece[i as usize] = if cut == 0 { 0 } else { next + cut - 1 };
        }
        next += k as u32 - 1;
    }
    let mut out: Vec<Vec<Brick>> = (0..next).map(|_| Vec::new()).collect();
    for (b, p) in bricks.into_iter().zip(piece) {
        out[p as usize].push(b);
    }
    out
}

/// What a brick of a form is to the game, beyond its shape and colour.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Stuff {
    /// stops everything, as a brick does
    Solid,
    /// a blade of grass, or a four-poster's curtains: a player walks through it
    Blade,
    /// the water of a pond
    Water,
    /// the same water frozen: a player stands on it
    Ice,
    /// a bauble, tinsel or the star of a dressed pine: the game's metal
    Metal,
    /// a light or a candle's flame on a dressed pine: it glows, and has a light on it
    Lamp,
    /// the same with no light on it, for a tree whose lights are not to shine in the game
    Glow,
    /// a pane of a glazed form: the game's glass, solid, at the intensity
    /// its colour's alpha gives (see `brickloft_core::glass::intensity`)
    Pane,
    /// a chandelier's drops, beads and glass: the game's glass, which a
    /// player walks through as through a blade (a chandelier hangs at head
    /// height, and a string of beads one cell thick that stopped a player
    /// would be one to snag on: decided 2026-11-18, the user having left it
    /// open)
    Crystal,
}

/// The light on a lamp of a dressed pine: a point light of a warm white,
/// weak and short, since there may be forty of them on a tree and the
/// game draws each. The fields are those the writer's own example of a
/// point light gives (`brdb`, `examples/write_fixtures.rs`), and the
/// component is the one its catalogue calls `Component_PointLight`. Its
/// defaults are a brightness of 20 and a radius of 150.
/// https://docs.rs/brdb
fn lamp_light() -> brdb::assets::LiteralComponent {
    use brdb::schema::as_brdb::AsBrdbValue;
    brdb::assets::LiteralComponent::new("Component_PointLight").with_data([
        ("bMatchBrickShape", Box::new(false) as Box<dyn AsBrdbValue>),
        ("bEnabled", Box::new(true)),
        ("Brightness", Box::new(LAMP_BRIGHTNESS)),
        ("Radius", Box::new(LAMP_RADIUS)),
        ("Color", Box::new(brdb::SavedBrickColor { r: 255, g: 196, b: 120, a: 255 })),
        ("bUseBrickColor", Box::new(false)),
        ("bCastShadows", Box::new(false)),
    ])
}
const LAMP_BRIGHTNESS: f32 = 25.0;
const LAMP_RADIUS: f32 = 120.0;

/// What each brick of a patch of grass is: its blades are walked through
/// (unless the form says they are solid) and its water is water.
///
/// A brick in the game's file has a flag for each thing it may stop: the
/// player, weapons, interaction and physics (`brdb::Collision`, which
/// writes them as the file's `CollisionFlags_Player`, `_Weapon`,
/// `_Interaction` and `_Physics`). A lawn of blades a few microbricks
/// high that stopped the player would be a lawn to trip over, and a pond
/// that did would be a pane of glass.
///
/// Which part a brick is, is asked of the plant itself, grown again from
/// the form (see `brickloft_core::spec::plant`): the part its middle is
/// in, as its colour was decided. It was first worked out from how high
/// the brick stood over the ground, which told blades from soil and
/// could not tell water from a stone lying in it.
///
/// A lawn is laid out and not grown (`brickloft_core::grass`), so it is
/// asked which of its own bricks holds the place
/// (`brickloft_core::spec::lawn`). By the place and not by the brick's
/// number in the build, because a brick of a join is a piece cut from one
/// of the form's bricks and has no number there.
///
/// Any other plant's greenery is walked through too if the form says so,
/// and its wood is not: a crown to walk through, limbs to stand on.
///
/// Only a plant as it was grown: turned or flipped, its bricks are no
/// longer where the plant is, and all are solid. So are those of a plant
/// too large for single microbricks, which is built at a larger size.
fn stuff_of(spec: &brickloft_core::spec::Spec) -> Box<dyn Fn(&brickloft_core::shapes::CellBrick) -> Stuff> {
    use brickloft_core::{spec::Form, tree, tree::Kind, DVec3};
    if spec.form == Form::Furniture {
        return furniture_stuff(spec);
    }
    // A plant in a pot is laid out as the piece of furniture it was, in the
    // same box (see `brickloft_core::tree::Pot`), and its leaves are walked
    // through as that piece's were.
    if let (Form::Tree, Some(piece), Some(foot)) = (spec.form, spec.tree.pot.furniture(spec.tree.kind, spec.tree.seed, spec.tube), spec.points.first()) {
        let height = spec.rise.unwrap_or(tree::Tree::usual_size(spec.tree.kind).0).round().max(1.0);
        let middle = DVec3::new(foot.x, foot.y, foot.z.floor() + height / 2.0);
        let radius = spec.radius.max(0.5);
        return furniture_stuff(&brickloft_core::spec::Spec { form: Form::Furniture, points: vec![middle], radius, stretch: DVec3::new(spec.stretch.x, 1.0, height / (2.0 * radius)), furniture: piece, ..spec.clone() });
    }
    if brickloft_core::glass::glazed(spec) {
        return glass_stuff(spec);
    }
    let grass = spec.form == Form::Landscape;
    let as_grown = (spec.form == Form::Tree || grass) && spec.turned == brickloft_core::shapes::UPRIGHT && !spec.flip.contains(&true);
    let kind = spec.tree.kind;
    // A lawn's blades are walked through and its pond frozen as its own
    // settings say; a plant's greenery is solid unless it says it is
    // walked through (`tube`, which a plant has no other use for).
    let (soft, frozen) = if grass { (spec.grass.passable, spec.grass.frozen) } else { (spec.tube, false) };
    // (a pine with anything hung on it: its decorations are metal and its lights lit)
    let dressed = kind == Kind::Pine && (spec.tree.extras || spec.tree.baubles > 0 || spec.tree.tinsel || spec.tree.lights > 0);
    let shine = spec.tree.shine;
    // (how many lights have been written: never more than the bound, though a bulb cut in two by a bough is two bricks)
    let lit = std::sync::atomic::AtomicUsize::new(0);
    if !as_grown || !(grass || soft || dressed) {
        return Box::new(|_| Stuff::Solid);
    }
    // (asked where its colour was: at the middle of a sloped brick, and of a box at the middle of one of its cells, all of which are one part)
    let middle_of = |cell: &brickloft_core::shapes::CellBrick| {
        let ext = if cell.mask == brickloft_core::shapes::CUBE { [1; 3] } else { cell.ext };
        DVec3::new(cell.min[0] as f64 + ext[0] as f64 / 2.0, cell.min[1] as f64 + ext[1] as f64 / 2.0, cell.min[2] as f64 + ext[2] as f64 / 2.0)
    };
    if grass {
        let Some(lawn) = brickloft_core::spec::lawn(spec) else { return Box::new(|_| Stuff::Solid) };
        // Soil, sand, stones and the bed of a pond are solid; so is whatever is no brick of the lawn's own (the fillet of a join).
        return Box::new(move |cell| match lawn.part(middle_of(cell)) {
            // (the white water under a fall is water as the fall is: walked through, and ice with it)
            Some(tree::WATER | brickloft_core::grass::FOAM) => if frozen { Stuff::Ice } else { Stuff::Water },
            // (a reed's leaf as a blade is; its brown head, the pond bed's part, stays solid as it was)
            Some(tree::LEAF | tree::LEAF_DARK | tree::LEAF_LIGHT | brickloft_core::grass::REED_LEAF | brickloft_core::grass::REED_FOOT) if soft => Stuff::Blade,
            _ => Stuff::Solid,
        });
    }
    let Some(plant) = brickloft_core::spec::plant(spec) else { return Box::new(|_| Stuff::Solid) };
    Box::new(move |cell| {
        let middle = middle_of(cell);
        // What is wood, by the part and not by its colour, which a
        // player may change: the trunk and the limbs of anything; the
        // marks on a birch's bark; the fibre under a palm's crown; and in
        // grass its soil, sand, stones and the bed of its pond. The rest
        // is greenery: leaves, needles, fronds, petals, berries, baubles.
        // A brick is of one part all through (see `tree::Model::colour`),
        // so none is half wood and half leaf.
        match (kind, plant.shade(middle)) {
            // A mushroom walked through is its cap, gills, warts and wool;
            // its stem stays solid, ring and volva too, as a tree's trunk
            // does (the user, 2026-11-19: "Mushroom stems remain
            // collidable", where until then a mushroom was walked through
            // whole). A bracket's stump is its trunk, and solid as ever.
            // A chanterelle's stem is its pale part, running up into the
            // funnel (see `tree::fungus::chanterelle`).
            (Kind::FlyAgaric | Kind::Porcini | Kind::Chanterelle, tree::STAR) | (Kind::Chanterelle, tree::LEAF_LIGHT) => Stuff::Solid,
            // (and the woody stems of ivy and vines; their leaves are greenery)
            (_, tree::TRUNK | tree::LIMB | tree::IVY_STEM) => Stuff::Solid,
            // A dressed pine's decorations, by the part and not the colour. They are solid whether or not its needles are walked through: a bauble is a thing to bump into.
            (Kind::Pine, tree::STAR | tree::EXTRA | tree::BAUBLE_GOLD | tree::BAUBLE_PALE | tree::TINSEL) => Stuff::Metal,
            (Kind::Pine, tree::FLAME) => if shine && lit.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < tree::MOST_LIGHTS { Stuff::Lamp } else { Stuff::Glow },
            (Kind::Pine, tree::WAX) => Stuff::Solid,
            _ if !soft => Stuff::Solid,
            // (and the bands on a cherry's bark)
            (Kind::Birch, tree::EXTRA) | (Kind::Palm | Kind::DatePalm | Kind::Cherry, tree::STAR) => Stuff::Solid,
            _ => Stuff::Blade,
        }
    })
}

/// What each brick of a piece of furniture is: its metal the game's
/// metal, and its lights glowing, with a real light on each that the
/// furniture says carries one (`brickloft_core::furniture::Model::lamps`:
/// one to a lamp, one to each flame of a chandelier, eight at most) if
/// the piece says its lights shine.
///
/// By the colour number the furniture gave each brick, which is a number
/// for what the brick is made of and not for the colour a player has
/// painted it. The piece is built again here as the workspace built it,
/// turned and flipped as it stands, and each brick of it looked up by
/// where it is; so a turned lamp is still lit, where a turned plant's
/// parts are lost. A brick that a join has cut is no longer one of
/// those, and is written as plain plastic.
///
/// Not a bookcase, whose numbers above the two woods are its books.
fn furniture_stuff(spec: &brickloft_core::spec::Spec) -> Box<dyn Fn(&brickloft_core::shapes::CellBrick) -> Stuff> {
    use brickloft_core::furniture::{Kind, Model, GLASS, LEAF, LIGHT, METAL, TIFFANY_BRONZE, TIFFANY_FOIL};
    let snapped = spec.snapped();
    let lone = brickloft_core::spec::Spec { blend: None, ..spec.clone() };
    // (nor a picture, whose numbers are its picture's colours)
    let (false, Ok(built), Some(middle)) = (spec.furniture.kind == Kind::Bookcase || spec.furniture.pictured(), brickloft_core::spec::build(&lone), snapped.points.first()) else { return Box::new(|_| Stuff::Solid) };
    // (which bricks carry a light: the model's, where the build put them; the
    // join made each built brick a union of whole such bricks, so a lamp is
    // the light whose box holds one, wherever the join moved it in the list)
    let model = Model::new(&snapped.furniture, brickloft_core::spec::cube_sides(&snapped, *middle), snapped.max_ext).ok();
    let lamps: Vec<brickloft_core::shapes::CellBrick> = model.as_ref().map(|model| model.lamps.iter().map(|n| brickloft_core::spec::placed(&lone, &model.bricks[*n])).collect()).unwrap_or_default();
    let holds = |b: &brickloft_core::shapes::CellBrick, lamp: &brickloft_core::shapes::CellBrick| (0..3).all(|k| b.min[k] <= lamp.min[k] && lamp.min[k] + lamp.ext[k] <= b.min[k] + b.ext[k]);
    // (A four-poster's hanging cloth, found as its lamps are. It is of the
    // colours of the bed's blanket, sheet and pillows, so the join may have
    // made one brick of a curtain and the blanket beside it; such a brick
    // stays solid, so that nothing of the bed is walked through. Only the
    // bricks of the bed in those colours are kept to check against, a few
    // dozen, not every brick of the piece.)
    let (drapes, cloth): (Vec<(u8, brickloft_core::shapes::CellBrick)>, Vec<(u8, brickloft_core::shapes::CellBrick)>) = model.as_ref().filter(|model| !model.drapes.is_empty()).map(|model| {
        let hung: std::collections::HashSet<usize> = model.drapes.iter().copied().collect();
        let shades: std::collections::HashSet<u8> = model.drapes.iter().map(|n| model.shades[*n]).collect();
        let of = |n: usize| (model.shades[n], brickloft_core::spec::placed(&lone, &model.bricks[n]));
        (model.drapes.iter().map(|n| of(*n)).collect(), (0..model.bricks.len()).filter(|n| !hung.contains(n) && shades.contains(&model.shades[*n])).map(of).collect())
    }).unwrap_or_default();
    let hung = |b: &brickloft_core::shapes::CellBrick, shade: u8| drapes.iter().any(|(s, d)| *s == shade && holds(b, d)) && !cloth.iter().any(|(s, c)| *s == shade && holds(b, c));
    let shine = spec.furniture.shine;
    let mut made: std::collections::HashMap<(u8, [i32; 3], [i32; 3]), Stuff> = std::collections::HashMap::new();
    for (brick, shade) in built.bricks.iter().zip(&built.shades) {
        // (A plant in a pot has other numbers, and nothing of metal or light: its greenery and flowers are walked through if the piece says so, as a plant's are, and its pot, soil and stems never.)
        let stuff = match *shade {
            green if spec.furniture.planted() => if spec.furniture.extra && green >= LEAF { Stuff::Blade } else { continue },
            // (a Tiffany lamp's numbers are its own: bronze and foil are metal, the bulb a light, and its glass is glass by its colour's alpha)
            TIFFANY_BRONZE | TIFFANY_FOIL if spec.furniture.kind == Kind::Tiffany => Stuff::Metal,
            other if spec.furniture.kind == Kind::Tiffany && other != LIGHT => continue,
            GLASS if spec.furniture.kind == Kind::Chandelier => Stuff::Crystal,
            METAL => Stuff::Metal,
            // (a pane is written as ice is: the game's glass, solid, at the intensity that reads as clear)
            GLASS => Stuff::Ice,
            LIGHT if shine && lamps.iter().any(|lamp| holds(brick, lamp)) => Stuff::Lamp,
            LIGHT => Stuff::Glow,
            // (a four-poster's curtains and valance: walked through, of plastic in their own colour, as a blade is)
            cloth if hung(brick, cloth) => Stuff::Blade,
            _ => continue,
        };
        made.insert((brick.mask, brick.min, brick.ext), stuff);
    }
    Box::new(move |cell| made.get(&(cell.mask, cell.min, cell.ext)).copied().unwrap_or(Stuff::Solid))
}

/// What each brick of a glazed form is: its panes the game's glass, at the
/// intensity its colour's alpha gives, and its frame plain and solid.
///
/// By the part the build gave each brick, and not by its colour, which a
/// player may change: the form is built again here as the workspace built
/// it, and each brick looked up by where it is, as furniture's are (see
/// `furniture_stuff`). A brick a join has cut is no longer one of those,
/// and is written as plain plastic.
fn glass_stuff(spec: &brickloft_core::spec::Spec) -> Box<dyn Fn(&brickloft_core::shapes::CellBrick) -> Stuff> {
    let lone = brickloft_core::spec::Spec { blend: None, ..spec.clone() };
    let (Some(_), Ok(built)) = (spec.glass, brickloft_core::spec::build(&lone)) else { return Box::new(|_| Stuff::Solid) };
    let panes: std::collections::HashSet<(u8, [i32; 3], [i32; 3])> = built.bricks.iter().zip(&built.shades).filter(|(_, s)| **s == brickloft_core::glass::PANE).map(|(b, _)| (b.mask, b.min, b.ext)).collect();
    Box::new(move |cell| if panes.contains(&(cell.mask, cell.min, cell.ext)) { Stuff::Pane } else { Stuff::Solid })
}

/// One of the editor's bricks as the file has it.
///
/// A brick whose colour is less than opaque is the game's glass, at the
/// intensity its alpha gives (`brickloft_core::glass::intensity`: the
/// nearest of eleven steps, an alpha of 243 or more being glass not seen
/// through), whatever else it is. A brick of the game is red, green and
/// blue, and only its material makes it see-through. Glass is the
/// material chosen for that (2026-11-18): the user has seen in the game
/// how its intensity runs, and the writer's other see-through material,
/// translucent plastic, has an intensity nobody here has tried. What the
/// brick stops and any light on it are still its kind's, so water of a colour
/// with an alpha is still walked through, and a lamp still carries its
/// light. An opaque brick is written as it was before colours had an
/// alpha, except a glazed form's pane, which is glass whatever its colour:
/// glass not seen through when its colour is opaque.
fn brick_for(solver: &Solver, cell: &brickloft_core::shapes::CellBrick, colour: Option<crate::paint::Rgba>, place: [i32; 3], stuff: Stuff) -> Result<Brick, String> {
    // a brick's size in the file is its half-extent in game units, which
    // for a microbrick is its size in cells
    let sized = |size: [i32; 3]| match size.map(|s| u16::try_from(s).ok().filter(|s| *s >= 1)) {
        [Some(x), Some(y), Some(z)] => Ok(BrickSize { x, y, z }),
        _ => Err(format!("the piece at {:?} is too large for one brick", cell.min)),
    };
    // (where a brick's cells' middle is, in units: cell 0 spans -1 to 1)
    let middle = [0, 1, 2].map(|i| 2 * cell.min[i] + cell.ext[i] - 1);
    let (asset, orientation, pos) = match cell.special.piece() {
        // A pole, a round or octagonal brick or a rounded microbrick: the
        // asset is the one the piece is at this size (a fixed brick only
        // at its own size, see `brickloft_core::special::ASSETS`), turned as
        // the piece says, its size given in its own frame. A fixed brick
        // carries no size in the file: the game knows it.
        Some(piece) => {
            let found = cell.special.asset(cell.ext).ok_or_else(|| format!("no {} of the game is {:?} microbricks, as the piece at {:?} is", piece.name(), cell.special.local_size(cell.ext), cell.min))?;
            let asset = match found.size {
                Some(_) => BrickType::str(found.name),
                None => BrickType::Procedural { asset: BString::str(found.name), size: sized(cell.special.local_size(cell.ext))? },
            };
            (asset, cell.special.orientation(), middle)
        }
        None => {
            let placed = solver.place(cell).ok_or_else(|| format!("no brick fits the piece at {:?}", cell.min))?;
            (BrickType::Procedural { asset: BString::str(asset(placed.kind)), size: sized(placed.size)? }, placed.orientation, placed.pos)
        }
    };
    let [r, g, b, alpha] = colour.unwrap_or(UNPAINTED);
    let see_through = alpha < crate::paint::OPAQUE;
    // the game numbers orientations as direction * 4 + rotation
    let direction = [Direction::XPositive, Direction::XNegative, Direction::YPositive, Direction::YNegative, Direction::ZPositive, Direction::ZNegative][orientation as usize / 4];
    let rotation = [Rotation::Deg0, Rotation::Deg90, Rotation::Deg180, Rotation::Deg270][orientation as usize % 4];
    let brick = Brick {
        asset,
        // a brick's centre in units: its cells', and where its form stands
        position: (pos[0] + place[0], pos[1] + place[1], pos[2] + place[2]).into(),
        direction,
        rotation,
        color: Color::new(r, g, b),
        // A blade stops nothing of the player's, no weapon and no
        // physics object, and can still be pointed at. Water stops
        // nothing at all, pointing included, so that what lies in a
        // pond can be reached through it.
        collision: match stuff {
            Stuff::Solid | Stuff::Ice | Stuff::Metal | Stuff::Lamp | Stuff::Glow | Stuff::Pane => Collision::default(),
            Stuff::Blade | Stuff::Crystal => Collision { player: false, weapon: false, physics: false, ..Collision::default() },
            Stuff::Water => Collision { player: false, weapon: false, physics: false, interact: false, ..Collision::default() },
        },
        // Water is the game's glass. No brick or material of the
        // game's is water that this file's writer knows of (its
        // materials are plastic, glass, translucent plastic, glow,
        // metallic and hologram). A material has an intensity from 0
        // to 10, kept in the fourth byte of the brick's colour, 5
        // unless said; 6 is the 0.6 asked for. Whether more is more
        // see-through or less on glass is not something the writer's
        // source says; the user, who has looked in the game, says 0 is
        // opaque and 10 fully clear (2026-11-18), the reading this was
        // chosen by. A colour's alpha, and with it a glazed form's panes,
        // is written by it too (see `brickloft_core::glass::intensity`).
        // Ice is the same glass at 3: by the reading that makes water's
        // 6 a transparency of 0.6, half as see-through.
        // A dressed pine's baubles, tinsel and star are the game's metallic material, and its lights the glowing one.
        material: match stuff {
            // (and a glazed form's panes, and any brick seen through by its alpha)
            _ if see_through => brdb::assets::materials::GLASS,
            Stuff::Water | Stuff::Ice | Stuff::Pane | Stuff::Crystal => brdb::assets::materials::GLASS,
            Stuff::Metal => brdb::assets::materials::METALLIC,
            Stuff::Lamp | Stuff::Glow => brdb::assets::materials::GLOW,
            _ => brdb::assets::materials::PLASTIC,
        },
        material_intensity: match stuff {
            _ if see_through => brickloft_core::glass::intensity(alpha),
            Stuff::Water => WATER_INTENSITY,
            Stuff::Ice | Stuff::Crystal => ICE_INTENSITY,
            Stuff::Pane => brickloft_core::glass::intensity(alpha),
            // (as bright as a glowing brick goes)
            Stuff::Lamp | Stuff::Glow => 10,
            _ => 5,
        },
        ..Default::default()
    };
    Ok(if stuff == Stuff::Lamp { brick.with_component(lamp_light()) } else { brick })
}

/// Write the workspace to `brickloft-build.brz` in the program's temporary
/// folder (see `places`), and put that file on the clipboard. Returns what to tell the
/// player.
pub fn copy(bricks: &[Painted], forms: &[Placed], turned: &[TurnedPainted]) -> String {
    if bricks.is_empty() && turned.iter().all(|part| part.bricks.is_empty()) {
        return "There are no bricks to copy.".into();
    }
    let bytes = match prefab_with(bricks, forms, turned).and_then(|world| world.to_brz_vec().map_err(|e| e.to_string())) {
        Ok(bytes) => bytes,
        Err(e) => return format!("Could not make the file: {e}"),
    };
    // One fixed name, replaced each time: what is on the clipboard is a
    // reference to the file, so it has to exist somewhere, and a fresh name
    // for every copy would leave a pile of them.
    let path = match crate::places::passing() {
        Ok(folder) => folder.join("brickloft-build.brz"),
        Err(e) => return format!("Could not make the file: {e}"),
    };
    if let Err(e) = std::fs::write(&path, &bytes) {
        return format!("Could not write {}: {e}", path.display());
    }
    let size = format!("{} bricks, {} bytes", bricks.len(), bytes.len());
    // (a copy cancelled while the file was written stops here, and leaves the clipboard as it was: see `State::chore`)
    brickloft_core::progress::check();
    // (as a reference to the file, the way a file manager's Copy puts one, which the game's paste then reads)
    match crate::send::file_on_clipboard(&path) {
        Ok(()) => format!("Copied {} to the clipboard as a file ({size}).", path.display()),
        Err(e) => format!("Saved {} ({size}), but could not put it on the clipboard: {e}", path.display()),
    }
}

/// The forms in a .brz file's bytes, to add to the workspace.
///
/// A file holding any brick that is not one the editor writes (the
/// microbricks, and the pole, round and octagonal bricks of
/// `brickloft_core::special`) is refused, naming them: the editor has no
/// such bricks to show. One that
/// holds only microbricks but was not copied from this editor is refused
/// too, since it carries no forms.
pub fn read(bytes: &[u8]) -> Result<Vec<Placed>, String> {
    use brdb::{Brz, IntoReader};
    let file = Brz::read_slice(bytes).map_err(|e| format!("it is not a .brz file the editor can read ({e})"))?.into_reader();
    let data = file.global_data().map_err(|e| format!("its list of bricks cannot be read ({e})"))?;
    // (every brick the editor draws: a Bricks form may hold any of them)
    let ours: Vec<&str> = brickloft_core::bricks::CATALOGUE.iter().map(|a| a.name).collect();
    let mut foreign: Vec<&str> = data.basic_brick_asset_names.iter().chain(&data.procedural_brick_asset_names).map(String::as_str).filter(|name| !ours.contains(name)).collect();
    if !foreign.is_empty() {
        let more = foreign.len().saturating_sub(6);
        foreign.truncate(6);
        let more = if more > 0 { format!(" and {more} more") } else { String::new() };
        return Err(format!("it holds bricks this editor does not have: {}{more}. Only the bricks this editor builds with can be shown.", foreign.join(", ")));
    }
    let bundle = file.bundle_json().map_err(|e| format!("its description cannot be read ({e})"))?;
    let forms = forms_in(&bundle.description)?;
    if forms.is_empty() {
        return Err("it was not copied from this editor. Its bricks are all microbricks, but it carries no forms, and bricks alone cannot be turned back into a form to edit.".into());
    }
    Ok(forms)
}

/// The forms in a .brz file's bytes: this editor's forms if it was copied
/// from the editor, or else its bricks as Bricks forms, with what was left
/// out (see [`foreign`]). The paste of a prefab made in the game.
pub fn read_any(bytes: &[u8]) -> Result<(Vec<Placed>, Option<Pasted>), String> {
    use brdb::{Brz, IntoReader};
    let file = Brz::read_slice(bytes).map_err(|e| format!("it is not a .brz file the editor can read ({e})"))?.into_reader();
    let ours = file.bundle_json().ok().and_then(|bundle| forms_in(&bundle.description).ok()).is_some_and(|forms| !forms.is_empty());
    if ours {
        return read(bytes).map(|forms| (forms, None));
    }
    let (forms, pasted) = foreign(bytes)?;
    if forms.is_empty() {
        return Err(pasted.message().replacen("Pasted 0 bricks.", "there is no brick in it the editor can draw.", 1));
    }
    Ok((forms, Some(pasted)))
}

/// [`read_any`], of a file on disk.
pub fn read_any_file(path: &std::path::Path) -> Result<(Vec<Placed>, Option<Pasted>), String> {
    let name = path.display();
    let size = std::fs::metadata(path).map_err(|e| format!("{name} cannot be read: {e}"))?.len();
    if size > MAX_FILE {
        return Err(format!("{name} is {size} bytes, more than a paste will read"));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("{name} cannot be read: {e}"))?;
    read_any(&bytes).map_err(|e| format!("{name} cannot be pasted: {e}"))
}

/// The forms in a .brz file on disk, to paste.
pub fn read_file(path: &std::path::Path) -> Result<Vec<Placed>, String> {
    let name = path.display();
    let size = std::fs::metadata(path).map_err(|e| format!("{name} cannot be read: {e}"))?.len();
    if size > MAX_FILE {
        return Err(format!("{name} is {size} bytes, more than a paste will read"));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("{name} cannot be read: {e}"))?;
    read(&bytes).map_err(|e| format!("{name} cannot be pasted: {e}"))
}

/// The kinds of file the editor takes, dropped or pasted: a prefab, a
/// mesh, or a picture for a Canvas. A prefab or a mesh is taken whichever form is being edited; a
/// picture only by a Canvas, and any other form says how to make it one (see `State::take_file`).
pub const TAKEN: [&str; 7] = ["brz", "glb", "obj", "ply", "png", "jpg", "jpeg"];

/// The first file among the files on the clipboard that is one of [`TAKEN`].
#[cfg(windows)]
pub fn file_on_clipboard() -> Option<std::path::PathBuf> {
    use clipboard_win::{formats, Clipboard, Getter};
    let _open = Clipboard::new_attempts(10).ok()?;
    let mut files: Vec<String> = Vec::new();
    formats::FileList.read_clipboard(&mut files).ok()?;
    files.into_iter().map(std::path::PathBuf::from).find(|f| f.extension().is_some_and(|e| TAKEN.iter().any(|t| e.eq_ignore_ascii_case(t))))
}

#[cfg(not(windows))]
pub fn file_on_clipboard() -> Option<std::path::PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use brickloft_core::spec::Spec;
    use crate::paint::Paint;
    use brickloft_core::shapes::{all_masks, CellBrick, Special};
    use brdb::{BrFsReader, Brz, IntoReader};

    /// Glass: every pane brick of a glazed dome, greenhouse and box is the
    /// game's glass at the intensity the pane colour's alpha gives, and
    /// every frame brick is plain plastic; turned on its side, a dome is
    /// glazed the same.
    #[test]
    fn a_glazed_forms_panes_are_glass_and_its_frame_is_not() {
        use brickloft_core::glass::{intensity, Glass, FRAME, PANE};
        use brickloft_core::spec::{build, Form};
        use brickloft_core::DVec3;
        let glass = Glass::DEFAULT;
        // the glass's own colours, the panes at the alpha they start at, and then at others: 0 is clear, 166 a little over a third, and opaque glass not seen through
        let colours = crate::paint::palette("glass");
        assert_eq!(colours[PANE as usize][3], crate::paint::PANE_ALPHA);
        let dome = Spec { form: Form::Sphere, points: vec![DVec3::splat(0.5)], radius: 20.0, thick: 4.0, cut: Some((0.0, f64::INFINITY)), glass: Some(glass), ..Spec::default() };
        let greenhouse = Spec { form: Form::Arch(brickloft_core::curves::ArchType::Round), points: vec![DVec3::new(-15.5, 0.5, 0.5), DVec3::new(15.5, 0.5, 0.5)], thick: 4.0, depth: 30, glass: Some(glass), ..Spec::default() };
        let room = Spec { form: Form::Cube, points: vec![DVec3::new(0.0, 0.0, 10.0)], radius: 20.0, stretch: DVec3::new(1.0, 0.5, 0.5), thick: 3.0, glass: Some(glass), ..Spec::default() };
        for (spec, alpha) in [(dome.clone(), crate::paint::PANE_ALPHA), (Spec { turned: 3, ..dome }, 0), (greenhouse, 166), (room, 255)] {
            let built = build(&spec).unwrap();
            let paint = Paint { mode: crate::paint::Mode::Pattern, colours: vec![colours[0], [colours[1][0], colours[1][1], colours[1][2], alpha]], ..Paint::default() };
            let bricks: Vec<Painted> = built.bricks.iter().zip(&built.shades).map(|(c, s)| (*c, paint.shade(*s), 0, [0; 3])).collect();
            let world = prefab(&bricks, &[(spec.clone(), paint, [0; 3])]).unwrap();
            let mut seen = [0; 2];
            let written = if brickloft_core::glass::CLEARER_AT_HIGHER { [(crate::paint::PANE_ALPHA, 8), (0, 10), (166, 3), (255, 0)] } else { [(crate::paint::PANE_ALPHA, 2), (0, 0), (166, 7), (255, 10)] };
            assert_eq!(written.iter().find(|w| w.0 == alpha).unwrap().1, intensity(alpha));
            for (brick, shade) in world.bricks.iter().zip(&built.shades) {
                match *shade {
                    PANE => assert!(brick.material == brdb::assets::materials::GLASS && brick.material_intensity == intensity(alpha) && brick.collision.player, "{:?}", spec.form),
                    FRAME => assert!(brick.material == brdb::assets::materials::PLASTIC && brick.material_intensity == 5, "{:?}", spec.form),
                    other => panic!("a brick of part {other}"),
                }
                seen[*shade as usize] += 1;
            }
            assert!(seen[0] > 0 && seen[1] > 0, "{:?}: {seen:?}", spec.form);
        }
    }

    /// Any brick whose colour is less than opaque is the game's glass, at
    /// the intensity its alpha gives, and keeps what it stops; one that is
    /// opaque is plastic at 5 as before. Read back out of the file.
    #[test]
    fn a_colour_less_than_opaque_is_written_as_glass_at_its_alphas_intensity() {
        use brickloft_core::glass::intensity;
        use brickloft_core::shapes::CUBE;
        let alphas = [255u8, 254, 243, 242, 200, 128, crate::paint::PANE_ALPHA, 0];
        let bricks: Vec<Painted> = alphas.iter().enumerate().map(|(n, alpha)| (CellBrick { special: Special::NONE, mask: CUBE, min: [3 * n as i32, 0, 0], ext: [2, 2, 2] }, Some([200, 40, 30, *alpha]), 0, [0; 3])).collect();
        let world = prefab(&bricks, &[(Spec::default(), Paint::default(), [0; 3])]).unwrap();
        let archive = Brz::read_slice(&world.to_brz_vec().unwrap()).unwrap().into_reader();
        let data = archive.read_global_data().unwrap();
        let mut read: Vec<Brick> = archive.brick_chunk_index(1).unwrap().into_iter().flat_map(|chunk| archive.brick_chunk_soa(1, chunk.index).unwrap().iter_bricks(chunk.index, data.clone()).map(|b| b.unwrap()).collect::<Vec<_>>()).collect();
        read.sort_by_key(|b| b.position.x);
        assert_eq!(read.len(), alphas.len());
        for (brick, alpha) in read.iter().zip(alphas) {
            // the colour is the same whatever its alpha, and the brick still stops the player
            assert_eq!((brick.color.r, brick.color.g, brick.color.b, brick.collision.player), (200, 40, 30, true), "alpha {alpha}");
            if alpha == 255 {
                assert!(brick.material == brdb::assets::materials::PLASTIC && brick.material_intensity == 5, "alpha {alpha}");
            } else {
                assert!(brick.material == brdb::assets::materials::GLASS && brick.material_intensity == intensity(alpha), "alpha {alpha}: {} at {}", brick.material, brick.material_intensity);
            }
        }
        // as the user has it, 0 opaque and 10 clear: just under opaque is glass at 0, and no alpha at all is 10
        if brickloft_core::glass::CLEARER_AT_HIGHER {
            assert_eq!(read.iter().map(|b| b.material_intensity).collect::<Vec<_>>(), vec![5, 0, 0, 1, 2, 5, 8, 10]);
        }
    }

    /// Read back out of the file itself, chunk by chunk: what the game is given.
    #[test]
    fn a_waterfall_is_written_as_the_ponds_water_and_as_ice_when_frozen_and_its_rock_is_solid() {
        use brickloft_core::grass::{FOAM, LEDGE, ROCK, ROCK_DARK, ROCK_LIGHT};
        use brickloft_core::spec::{build, Form, Spec, SHARP};
        use brickloft_core::grass::Grass;
        use brickloft_core::tree::WATER;
        use brickloft_core::DVec3;
        // a table 16 high cut with a sharp edge, a hollow on it, and a hollow in the low ground beside it: raised ponds on, and cliffs
        let touch = |x: f64, y: f64, range: f64, amount: f64, how: f64| (DVec3::new(x + 0.5, y + 0.5, 0.5), DVec3::new(range, how, amount));
        let corners = [(-60.0, -40.0), (60.0, -40.0), (60.0, 40.0), (-60.0, 40.0)];
        let lawn = Spec { form: Form::Landscape, points: corners.iter().map(|(x, y)| DVec3::new(x + 0.5, y + 0.5, 0.5)).collect(), closed: true, radius: 4.0, rise: Some(5.0), grass: Grass { seed: 3, raised: true, reeds: 3, cliffs: 2, ..Grass::default() }, pulls: vec![touch(-31.0, 0.0, 30.0, 16.0, SHARP), touch(-18.0, 0.0, 9.0, -8.0, 0.0), touch(22.0, 2.0, 17.0, -9.0, 0.0)], ..Spec::default() };
        let built = build(&lawn).unwrap();
        // the fall: the bricks of water that stand well above the lower pond (at -3) and below the upper (at 13)
        let falling: Vec<&brickloft_core::shapes::CellBrick> = built.bricks.iter().zip(&built.shades).filter(|(b, s)| **s == WATER && b.min[2] >= 0 && b.min[2] + b.ext[2] <= 12).map(|(b, _)| b).collect();
        let white: Vec<&brickloft_core::shapes::CellBrick> = built.bricks.iter().zip(&built.shades).filter(|(_, s)| **s == FOAM).map(|(b, _)| b).collect();
        let rock: Vec<&brickloft_core::shapes::CellBrick> = built.bricks.iter().zip(&built.shades).filter(|(_, s)| matches!(**s, ROCK | ROCK_DARK | ROCK_LIGHT | LEDGE)).map(|(b, _)| b).collect();
        assert!(falling.len() >= 2 && !white.is_empty() && rock.len() > 100, "{} bricks of falling water, {} of white water, {} of rock", falling.len(), white.len(), rock.len());
        let of = stuff_of(&lawn);
        assert!(falling.iter().chain(&white).all(|b| of(b) == Stuff::Water), "falling water that is not written as water");
        assert!(rock.iter().all(|b| of(b) == Stuff::Solid), "rock that is not solid");
        // frozen: the fall and the white water under it are ice, to stand on and climb
        let of = stuff_of(&Spec { grass: Grass { frozen: true, ..lawn.grass }, ..lawn.clone() });
        assert!(falling.iter().chain(&white).all(|b| of(b) == Stuff::Ice), "a frozen fall that is not all ice");
        // and in the file: glass with its collision off, and on when frozen
        let bricks: Vec<Painted> = built.bricks.iter().map(|c| (*c, None, 0, [0; 3])).collect();
        for (frozen, solid) in [(false, false), (true, true)] {
            let world = prefab(&bricks, &[(Spec { grass: Grass { frozen, ..lawn.grass }, ..lawn.clone() }, Paint::default(), [0; 3])]).unwrap();
            let fall: Vec<&Brick> = world.bricks.iter().zip(&built.bricks).zip(&built.shades).filter(|((_, c), s)| (**s == WATER && c.min[2] >= 0 && c.min[2] + c.ext[2] <= 12) || **s == FOAM).map(|((b, _), _)| b).collect();
            assert!(fall.len() >= 3 && fall.iter().all(|b| b.material == brdb::assets::materials::GLASS && b.collision.player == solid && b.collision.physics == solid), "frozen {frozen}");
        }
    }

    #[test]
    fn blades_of_grass_are_written_to_be_walked_through_and_the_soil_is_not() {
        use brickloft_core::spec::{build, Form};
        use brickloft_core::tree::{Kind, Tree, LEAF, LEAF_DARK, LEAF_LIGHT, TRUNK};
        use brickloft_core::DVec3;
        let grass = Spec { form: Form::Landscape, points: vec![DVec3::new(-15.5, 0.5, 0.5), DVec3::new(0.5, 0.5, 0.5), DVec3::new(15.5, 0.5, 0.5)], radius: 10.0, rise: Some(8.0), pulls: vec![(DVec3::new(4.5, 0.5, 0.5), DVec3::new(14.0, 0.0, 9.0))], ..Spec::default() };
        let built = build(&grass).unwrap();
        let written = |spec: &Spec| {
            let bricks: Vec<Painted> = built.bricks.iter().map(|c| (*c, None, 0, [0; 3])).collect();
            let world = prefab(&bricks, &[(spec.clone(), Paint::default(), [0; 3])]).unwrap();
            let archive = Brz::read_slice(&world.to_brz_vec().unwrap()).unwrap().into_reader();
            let data = archive.read_global_data().unwrap();
            let mut all = Vec::new();
            for chunk in archive.brick_chunk_index(1).unwrap() {
                let soa = archive.brick_chunk_soa(1, chunk.index).unwrap();
                all.extend(soa.iter_bricks(chunk.index, data.clone()).map(|b| b.unwrap()));
            }
            assert_eq!(all.len(), built.bricks.len());
            all
        };
        let file = written(&grass);
        let (soft, solid) = (file.iter().filter(|b| !b.collision.player).count(), file.iter().filter(|b| b.collision.player).count());
        let (blades, soil) = (built.shades.iter().filter(|s| matches!(**s, LEAF | LEAF_DARK | LEAF_LIGHT)).count(), built.shades.iter().filter(|s| **s == TRUNK).count());
        // every brick of a blade is walked through, and every brick of soil is solid, on the mound as on the flat
        assert!(soft == blades && solid >= soil, "{soft} walked through of {blades} of blade; {solid} solid for {soil} of soil");
        let of = stuff_of(&grass);
        for (cell, shade) in built.bricks.iter().zip(&built.shades) {
            assert_eq!(of(cell) == Stuff::Blade, matches!(*shade, LEAF | LEAF_DARK | LEAF_LIGHT), "a brick of colour {shade} at {:?}", cell.min);
        }

        // A pond: dug below the water's level, its water is written as glass that stops nothing, in few large bricks; sand, bed and stones are solid plastic.
        let pond = Spec { pulls: vec![(DVec3::new(0.5, 0.5, 0.5), DVec3::new(16.0, 0.0, -9.0))], radius: 16.0, ..grass.clone() };
        let dug = build(&pond).unwrap();
        let bricks: Vec<Painted> = dug.bricks.iter().map(|c| (*c, None, 0, [0; 3])).collect();
        let world = prefab(&bricks, &[(pond.clone(), Paint::default(), [0; 3])]).unwrap();
        let water: Vec<(&Brick, &brickloft_core::shapes::CellBrick)> = world.bricks.iter().zip(&dug.bricks).zip(&dug.shades).filter(|(_, s)| **s == brickloft_core::tree::WATER).map(|(b, _)| b).collect();
        assert!(!water.is_empty() && water.len() < 60, "{} bricks of water", water.len());
        let cells: i32 = water.iter().map(|(_, c)| c.ext[0] * c.ext[1] * c.ext[2]).sum();
        // (over 200 cells: the pond reaches the strip's edges, where the ground slopes up to the floor, and was over 300 before it did)
        assert!(cells > 200 && cells / water.len() as i32 >= 8, "{cells} cells of water in {} bricks", water.len());
        for (brick, _) in &water {
            assert_eq!(brick.material, brdb::assets::materials::GLASS);
            assert_eq!(brick.material_intensity, 6);
            assert!(!brick.collision.player && !brick.collision.weapon && !brick.collision.physics && !brick.collision.interact);
        }
        // frozen, the same bricks are ice: glass still, less see-through, and they stop the player
        let frozen = prefab(&bricks, &[(Spec { grass: brickloft_core::grass::Grass { frozen: true, ..pond.grass }, ..pond.clone() }, Paint::default(), [0; 3])]).unwrap();
        let ice: Vec<&Brick> = frozen.bricks.iter().zip(&dug.shades).filter(|(_, s)| **s == brickloft_core::tree::WATER).map(|(b, _)| b).collect();
        assert_eq!(ice.len(), water.len());
        assert!(ice.iter().all(|b| b.collision.player && b.collision.physics && b.collision.weapon && b.material == brdb::assets::materials::GLASS && b.material_intensity == 3));

        {
        // A dressed pine: its baubles, tinsel and star are metal, each of its lights glows and carries a light, and unticked they glow without one. Read back out of the file.
        let pine = Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: 20.0, rise: Some(70.0), tree: Tree { extras: true, baubles: 60, tinsel: true, lights: 1, ..Tree::of(Kind::Pine) }, ..Spec::default() };
        let tree = build(&pine).unwrap();
        let bricks: Vec<Painted> = tree.bricks.iter().map(|c| (*c, None, 0, [0; 3])).collect();
        let world = prefab(&bricks, &[(pine.clone(), Paint::default(), [0; 3])]).unwrap();
        let of = |shade: u8| -> Vec<&Brick> { world.bricks.iter().zip(&tree.shades).filter(|(_, s)| **s == shade).map(|(b, _)| b).collect() };
        for shade in [brickloft_core::tree::STAR, brickloft_core::tree::EXTRA, brickloft_core::tree::BAUBLE_GOLD, brickloft_core::tree::TINSEL] {
            // (All but a few in a hundred. What a sloped brick is, is asked at its middle here and where it is deepest in the tree when it is coloured, and at the edge of a part the two may differ.)
            let metal = of(shade).iter().filter(|b| b.material == brdb::assets::materials::METALLIC && b.components.is_empty() && b.collision.player).count();
            assert!(of(shade).len() > 3 && metal * 100 >= of(shade).len() * 94, "part {shade}: {} bricks, {metal} of them metal", of(shade).len());
        }
        let lamps = of(brickloft_core::tree::FLAME);
        assert!((3..=brickloft_core::tree::MOST_LIGHTS).contains(&lamps.len()) && lamps.iter().all(|b| b.material == brdb::assets::materials::GLOW && b.components.len() == 1), "{} lamps", lamps.len());
        assert!(of(LEAF).iter().all(|b| b.material == brdb::assets::materials::PLASTIC && b.components.is_empty()));
        let archive = Brz::read_slice(&world.to_brz_vec().unwrap()).unwrap().into_reader();
        let mut lights = Vec::new();
        for chunk in archive.brick_chunk_index(1).unwrap() {
            if chunk.num_components > 0 {
                lights.extend(archive.component_chunk_soa(1, chunk.index).unwrap().1.into_iter().map(|c| c.to_string()));
            }
        }
        assert!(lights.len() >= lamps.len() && lights.len() <= brickloft_core::tree::MOST_LIGHTS && lights.iter().all(|c| c.contains("PointLight") && c.contains("Brightness: 25f32")), "{} lights in the file for {} lamps: {:?}", lights.len(), lamps.len(), lights.first());
        let dark = prefab(&bricks, &[(Spec { tree: Tree { shine: false, ..pine.tree }, ..pine.clone() }, Paint::default(), [0; 3])]).unwrap();
        assert!(dark.bricks.iter().all(|b| b.components.is_empty()) && dark.bricks.iter().filter(|b| b.material == brdb::assets::materials::GLOW).count() >= lamps.len());
        }

        // Two levels: a stream's water is water like a pond's, and ice with it when frozen.
        let touch = |x: f64, range: f64, amount: f64| (DVec3::new(x + 0.5, 0.5, 0.5), DVec3::new(range, 0.0, amount));
        let hilly = Spec { points: vec![DVec3::new(-55.5, 0.5, 0.5), DVec3::new(55.5, 0.5, 0.5)], radius: 30.0, grass: brickloft_core::grass::Grass { raised: true, ..grass.grass }, pulls: vec![touch(-25.0, 34.0, 16.0), touch(-25.0, 16.0, -14.0), touch(30.0, 20.0, -10.0)], ..grass.clone() };
        let stepped = build(&hilly).unwrap();
        let bricks: Vec<Painted> = stepped.bricks.iter().map(|c| (*c, None, 0, [0; 3])).collect();
        let of = |spec: Spec| -> Vec<Brick> { prefab(&bricks, &[(spec, Paint::default(), [0; 3])]).unwrap().bricks.into_iter().zip(&stepped.bricks).zip(&stepped.shades).filter(|((_, c), s)| **s == brickloft_core::tree::WATER && c.min[0] > -10 && c.min[0] + c.ext[0] < 8).map(|((b, _), _)| b).collect() };
        let (running, still) = (of(hilly.clone()), of(Spec { grass: brickloft_core::grass::Grass { frozen: true, ..hilly.grass }, ..hilly.clone() }));
        assert!(running.len() > 5 && running.iter().all(|b| !b.collision.player && b.material == brdb::assets::materials::GLASS && b.material_intensity == 6), "{} bricks of stream", running.len());
        assert!(still.len() == running.len() && still.iter().all(|b| b.collision.player && b.material_intensity == 3));
        let back = Brz::read_slice(&frozen.to_brz_vec().unwrap()).unwrap().into_reader();
        let data = back.read_global_data().unwrap();
        let read: Vec<Brick> = back.brick_chunk_index(1).unwrap().into_iter().flat_map(|chunk| back.brick_chunk_soa(1, chunk.index).unwrap().iter_bricks(chunk.index, data.clone()).map(|b| b.unwrap()).collect::<Vec<_>>()).collect();
        assert_eq!(read.iter().filter(|b| b.material == brdb::assets::materials::GLASS && b.collision.player && b.material_intensity == 3).count(), ice.len(), "the ice as the file has it");

        // A troop of mushrooms walked through: caps and gills stop nothing of the player's, and every brick of stem (its trunk, or a chanterelle's pale part), ring and volva does; solid all through unless asked
        for kind in [Kind::FlyAgaric, Kind::Porcini, Kind::Chanterelle] {
            let troop = Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: 5.0, rise: Some(8.0), tree: Tree { count: 5, ..Tree::of(kind) }, ..Spec::default() };
            let grown = build(&troop).unwrap();
            let bricks: Vec<Painted> = grown.bricks.iter().map(|c| (*c, None, 0, [0; 3])).collect();
            assert!(prefab(&bricks, &[(troop.clone(), Paint::default(), [0; 3])]).unwrap().bricks.iter().all(|b| b.collision.player), "{kind:?} not solid unticked");
            let soft = prefab(&bricks, &[(Spec { tube: true, ..troop.clone() }, Paint::default(), [0; 3])]).unwrap();
            let stem = |shade: u8| matches!(shade, TRUNK | brickloft_core::tree::STAR) || (kind == Kind::Chanterelle && shade == LEAF_LIGHT);
            let stems = grown.shades.iter().filter(|s| stem(**s)).count();
            assert!(stems > 0 && grown.shades.iter().any(|s| *s == LEAF), "{kind:?}: {stems} bricks of stem");
            for (brick, shade) in soft.bricks.iter().zip(&grown.shades) {
                assert_eq!(brick.collision.player, stem(*shade), "{kind:?}: a brick of colour {shade}");
            }
        }
        // A tree whose greenery is walked through: every brick of leaf stops nothing of the player's and every brick of trunk and limb does; solid all through unless asked.
        let oak = Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.5)], radius: 30.0, rise: Some(56.0), tree: Tree::of(Kind::Oak), ..Spec::default() };
        let grown = build(&oak).unwrap();
        let bricks: Vec<Painted> = grown.bricks.iter().map(|c| (*c, None, 0, [0; 3])).collect();
        let solid = prefab(&bricks, &[(oak.clone(), Paint::default(), [0; 3])]).unwrap();
        assert!(solid.bricks.iter().all(|b| b.collision.player));
        let soft = prefab(&bricks, &[(Spec { tube: true, ..oak.clone() }, Paint::default(), [0; 3])]).unwrap();
        let back = Brz::read_slice(&soft.to_brz_vec().unwrap()).unwrap().into_reader();
        let data = back.read_global_data().unwrap();
        let read: Vec<Brick> = back.brick_chunk_index(1).unwrap().into_iter().flat_map(|chunk| back.brick_chunk_soa(1, chunk.index).unwrap().iter_bricks(chunk.index, data.clone()).map(|b| b.unwrap()).collect::<Vec<_>>()).collect();
        let (leaf, wood) = (grown.shades.iter().filter(|s| matches!(**s, LEAF | LEAF_DARK | LEAF_LIGHT)).count(), grown.shades.iter().filter(|s| matches!(**s, TRUNK | brickloft_core::tree::LIMB)).count());
        assert!(leaf > 300 && wood > 20, "{leaf} of leaf, {wood} of wood");
        assert_eq!((read.iter().filter(|b| !b.collision.player).count(), read.iter().filter(|b| b.collision.player).count()), (leaf, wood), "an oak's leaves and wood in the file");
        for (brick, shade) in soft.bricks.iter().zip(&grown.shades) {
            assert_eq!(brick.collision.player, matches!(*shade, TRUNK | brickloft_core::tree::LIMB), "a brick of colour {shade}");
        }
        for ((brick, _), shade) in world.bricks.iter().zip(&dug.bricks).zip(&dug.shades).filter(|(_, s)| matches!(**s, brickloft_core::tree::SAND | brickloft_core::tree::STONE | brickloft_core::tree::BED | TRUNK)) {
            // (the heads of the reeds are the bed's colour and solid too)
            assert!(brick.collision.player && brick.material == brdb::assets::materials::PLASTIC && brick.material_intensity == 5, "a brick of colour {shade}");
        }
        // a brick walked through stops no weapon and no physics object either, and can still be pointed at
        assert!(file.iter().filter(|b| !b.collision.player).all(|b| !b.collision.weapon && !b.collision.physics && b.collision.interact));
        assert!(file.iter().filter(|b| b.collision.player).all(|b| b.collision.weapon && b.collision.physics && b.collision.interact));
        // asked to be solid, turned, or not grass at all: every brick stops the player
        for other in [Spec { grass: brickloft_core::grass::Grass { passable: false, ..grass.grass }, ..grass.clone() }, Spec { turned: 3, ..grass.clone() }, Spec { form: Form::Tree, tree: Tree::of(Kind::Reeds), ..grass.clone() }] {
            assert!(written(&other).iter().all(|b| b.collision.player));
        }
    }

    #[test]
    fn a_form_at_an_angle_is_copied_on_a_grid_of_its_own() {
        use brickloft_core::spec::build;
        use brickloft_core::DVec3;
        let arch = Spec { points: vec![DVec3::new(-7.5, 0.5, 0.5), DVec3::new(8.5, 0.5, 0.5)], thick: 3.0, ..Spec::default() };
        let tilted = Spec { grid: [0.0, 0.6, 0.0, 0.8], grid_at: [3.0, 0.0, 10.5], on_grid: 1, ..arch.clone() };
        let cells = build(&arch).unwrap().bricks;
        // the same arch three times: level, and twice more on one grid at an angle
        let bricks: Vec<Painted> = (0..3).flat_map(|form| cells.iter().map(move |c| (*c, None, form, [0, 8 * form as i32, 0]))).collect();
        let forms = vec![(arch, Paint::default(), [0; 3]), (tilted.clone(), Paint::default(), [0, 8, 0]), (tilted, Paint::default(), [0, 16, 0])];
        let world = prefab(&bricks, &forms).unwrap();
        assert_eq!(world.bricks.len(), cells.len(), "the level arch is on the world's grid");
        assert_eq!(world.grids.len(), 1, "the two tilted arches share one grid");
        let (grid, on_it) = &world.grids[0];
        assert_eq!(on_it.len(), 2 * cells.len());
        assert!(grid.frozen && (grid.rotation.y - 0.6).abs() < 1e-6 && (grid.rotation.w - 0.8).abs() < 1e-6);
        // where the grid is, in units; and its bricks where they are on it
        assert_eq!([grid.location.x, grid.location.y, grid.location.z], [6.0, 0.0, 21.0]);
        // (the file's library keeps a grid's bricks half a chunk, 1024 units, from where they are)
        let level: Vec<i32> = world.bricks.iter().map(|b| b.position.y).collect();
        let first: Vec<i32> = on_it[..cells.len()].iter().map(|b| b.position.y + 1024 - 8).collect();
        assert_eq!(first, level);
        // and it comes back from the file as the form it was, angle and all
        let back = read(&world.to_brz_vec().unwrap()).unwrap();
        assert_eq!(back.len(), 3);
        assert_eq!((back[2].0.on_grid, back[2].0.grid_at), (1, [3.0, 0.0, 10.5]));
        assert_eq!(back[1].0.grid, [0.0, 0.6, 0.0, 0.8]);
    }

    /// A curved wall's segments (a theta maze's, in bricks) are written each
    /// on a frozen grid of its own at its turn, and come back from the file
    /// with every grid and every brick; a chunk of more bricks than the game
    /// reads is cut into pieces on a grid apiece there too; and the lowest
    /// corner of a turned brick is what Save as World lifts onto the ground.
    #[test]
    fn a_curved_walls_segments_are_written_each_on_a_grid() {
        use brickloft_core::spec::{build, Form};
        use brickloft_core::DVec3;
        let bricks_style = brickloft_core::pattern::STYLES.iter().position(|s| s.name == "bricks").unwrap();
        let spec = Spec { form: Form::Maze, points: vec![DVec3::new(0.5, 0.5, 0.0)], radius: 72.0, thick: 4.0, rise: Some(12.0), mosaic: Some(brickloft_core::pattern::Mosaic { style: bricks_style, ..Default::default() }), maze: brickloft_core::maze::Maze { rings: 3, ..Default::default() }, ..Spec::default() };
        let built = build(&spec).unwrap();
        assert!(built.bricks.is_empty() && built.turned.len() > 10, "{} grids", built.turned.len());
        let place = [3, -5, 8];
        let turned: Vec<TurnedPainted> = built
            .turned
            .iter()
            .map(|p| TurnedPainted { form: 0, turn: [p.turn.x_axis.to_array(), p.turn.y_axis.to_array(), p.turn.z_axis.to_array()], at: p.at.to_array(), bricks: p.bricks.iter().map(|b| (*b, Some([200, 80, 60, 255]))).collect() })
            .collect();
        let forms = vec![(spec, Paint::default(), place)];
        let world = prefab_with(&[], &forms, &turned).unwrap();
        assert_eq!(world.grids.len(), turned.len(), "a grid to each segment");
        for ((grid, on_it), part) in world.grids.iter().zip(&turned) {
            assert!(grid.frozen);
            assert_eq!(on_it.len(), part.bricks.len());
        }
        // and back from the file: every grid, at its own place and turn, with all its bricks
        let back = bricks_by_grid(&world.to_brz_vec().unwrap());
        let counts: Vec<usize> = back.values().map(|of| of.len()).collect();
        let mut wanted: Vec<usize> = turned.iter().map(|p| p.bricks.len()).collect();
        let mut got = counts.clone();
        (wanted.sort(), got.sort());
        assert_eq!(got, wanted);
        // a chunk of more than the most is cut, a piece to a grid, on each segment's grid as on any other
        let most = turned.iter().map(|p| p.bricks.len()).max().unwrap() / 2;
        let cut = prefab_within(&[], &forms, &turned, most, 0).unwrap();
        assert!(cut.grids.len() > turned.len());
        assert!(cut.grids.iter().all(|(_, on_it)| on_it.len() <= most));
        assert_eq!(cut.grids.iter().map(|g| g.1.len()).sum::<usize>(), turned.iter().map(|p| p.bricks.len()).sum::<usize>());
        // The lowest corner: the walls stand on the form's floor, at the
        // cell its point is in, which is `place` units up: cell 0 spans -1
        // to 1 (see `lowest`), so the walls' foot is at 8 - 1 units.
        let low = lowest(&[], &forms, &turned).unwrap();
        assert!((low - 7.0).abs() < 1e-6, "the lowest corner is at {low}");
    }

    #[test]
    fn every_shape_is_written_and_read_back() {
        // one brick of each pose, each a different size and place, two painted
        let bricks: Vec<Painted> = all_masks()
            .into_iter()
            .enumerate()
            .map(|(i, mask)| {
                let i = i as i32;
                (CellBrick { special: Special::NONE, mask, min: [i * 7, -3, i % 4], ext: [1 + i % 3, 2, 1 + i % 2] }, (i % 2 == 0).then_some([200, 10, i as u8, 255]), 0, [i % 3, 0, -(i % 2)])
            })
            .collect();
        let arch = Spec { points: vec![brickloft_core::DVec3::new(-7.5, 0.5, 0.5), brickloft_core::DVec3::new(8.5, 0.5, 0.5)], thick: 3.0, flip: [false, true, false], ..Spec::default() };
        let blend = Paint { mode: crate::paint::Mode::Stripes, colours: vec![[1, 2, 3, 255], [250, 0, 9, 40]], axis: 0, width: 3 };
        let forms = vec![(arch, blend, [3, 0, -1]), (Spec { form: brickloft_core::spec::Form::Sphere, points: vec![brickloft_core::DVec3::splat(0.5)], ..Spec::default() }, Paint::default(), [0; 3])];
        let world = prefab(&bricks, &forms).unwrap();
        assert_eq!(world.bricks.len(), 125);
        assert_eq!(world.meta.bundle.level_type, "Prefab");
        let solver = Solver::new(&Models::default());
        for (brick, (cell, colour, _, place)) in world.bricks.iter().zip(&bricks) {
            let placed = solver.place(cell).unwrap();
            assert_eq!(brdb::orientation_to_byte(brick.direction, brick.rotation), placed.orientation, "{cell:?}");
            // its cells' middle in units, and where its form stands
            assert_eq!((brick.position.x, brick.position.y, brick.position.z), (placed.pos[0] + place[0], placed.pos[1] + place[1], placed.pos[2] + place[2]));
            let [r, g, b, _] = colour.unwrap_or(UNPAINTED);
            assert_eq!((brick.color.r, brick.color.g, brick.color.b), (r, g, b));
            let BrickType::Procedural { asset: name, size } = &brick.asset else { panic!("{cell:?} is not a sized brick") };
            assert_eq!(name.to_string(), asset(placed.kind));
            assert_eq!([size.x, size.y, size.z].map(i32::from), placed.size);
        }
        // the bytes are a .brz the format's own reader accepts, with the bricks in it
        let bytes = world.to_brz_vec().unwrap();
        let archive = Brz::read_slice(&bytes).unwrap().into_reader();
        let listing = archive.get_fs().unwrap().render();
        assert!(listing.contains("Bricks"), "{listing}");
        // and pasted back, the forms are the ones copied, to the last setting
        assert_eq!(read(&bytes).unwrap(), forms);
        // a file with any other brick in it is refused by name
        let mut other = World::new();
        other.bricks.push(Brick { asset: BrickType::Procedural { asset: BString::str("PB_Spike"), size: BrickSize { x: 5, y: 5, z: 2 } }, ..Default::default() });
        other.bricks.push(Brick { asset: BrickType::str("B_4x4_Round"), ..Default::default() });
        other.meta.bundle.description = describe(&forms);
        let refused = read(&other.to_brz_vec().unwrap()).unwrap_err();
        assert!(refused.contains("PB_Spike") && refused.contains("B_4x4_Round"), "{refused}");
        // microbricks from somewhere else carry no forms
        let mut bare = prefab(&bricks, &[]).unwrap();
        bare.meta.bundle.description = "a build".into();
        assert!(read(&bare.to_brz_vec().unwrap()).unwrap_err().contains("not copied from this editor"));
        assert!(read(b"not a brz").is_err());
        // a piece no single brick can be is refused, not written wrong
        {
        // Furniture: a chandelier's flames glow and each carries a light, eight of them; its arms and hub are metal, its drops glass a player walks through; with its lights not to shine they glow and carry none; and turned on its side it is lit all the same.
        use brickloft_core::furniture::{Furniture, Kind as Piece, GLASS, LIGHT, METAL};
        use brickloft_core::spec::{build, Form, Spec};
        use brickloft_core::DVec3;
        let painted = |furniture: Furniture, turned: u8, colours: Option<Vec<crate::paint::Rgba>>| {
            let [w, d, h] = Furniture::usual_size(furniture.kind);
            let spec = Spec { form: Form::Furniture, points: vec![DVec3::new(0.5, 0.5, h / 2.0)], radius: d / 2.0, stretch: DVec3::new(w / d, 1.0, h / d), furniture, turned, ..Spec::default() };
            let built = build(&spec).unwrap();
            let bricks: Vec<Painted> = built.bricks.iter().zip(&built.shades).map(|(c, s)| (*c, colours.as_ref().map(|all| all[brickloft_core::pattern::colour_of(*s, all.len())]), 0, [0; 3])).collect();
            (prefab(&bricks, &[(spec, Paint::default(), [0; 3])]).unwrap(), built.shades)
        };
        let piece = |furniture: Furniture, turned: u8| painted(furniture, turned, None);
        // (the Georgian at its usual size: eight arms, eight candles, drops)
        let chandelier = Furniture { choice: 1, ..Furniture::of(Piece::Chandelier) };
        for turned in [brickloft_core::shapes::UPRIGHT, 3] {
            let (world, shades) = piece(chandelier, turned);
            let of = |shade: u8| -> Vec<&Brick> { world.bricks.iter().zip(&shades).filter(|(_, s)| **s == shade).map(|(b, _)| b).collect() };
            assert!(of(LIGHT).len() == 8 && of(LIGHT).iter().all(|b| b.material == brdb::assets::materials::GLOW && b.material_intensity == 10 && b.components.len() == 1), "turned {turned}: {} flames", of(LIGHT).len());
            assert!(of(METAL).len() >= 6 && of(METAL).iter().all(|b| b.material == brdb::assets::materials::METALLIC && b.components.is_empty()), "turned {turned}");
            assert!(of(GLASS).len() >= 8 && of(GLASS).iter().all(|b| b.material == brdb::assets::materials::GLASS && !b.collision.player && b.components.is_empty()), "turned {turned}");
            assert!(world.bricks.iter().zip(&shades).filter(|(_, s)| ![LIGHT, METAL, GLASS].contains(*s)).all(|(b, _)| b.material == brdb::assets::materials::PLASTIC && b.collision.player && b.components.is_empty()), "turned {turned}");
        }
        // a Tiffany lamp: bronze and foil metal, its glass the game's glass by its colours' alpha, solid, and its bulb a light
        let tiffany = Furniture::of(Piece::Tiffany);
        let (world, shades) = painted(tiffany, brickloft_core::shapes::UPRIGHT, Some(crate::paint::furniture_paint(&tiffany)));
        for (b, s) in world.bricks.iter().zip(&shades) {
            let want = match *s {
                brickloft_core::furniture::TIFFANY_BRONZE | brickloft_core::furniture::TIFFANY_FOIL => brdb::assets::materials::METALLIC,
                LIGHT => brdb::assets::materials::GLOW,
                _ => brdb::assets::materials::GLASS,
            };
            assert!(b.material == want && b.collision.player, "colour {s}");
        }
        assert!(shades.iter().filter(|s| brickloft_core::furniture::TIFFANY_GLASS.contains(s)).count() > 20 && world.bricks.iter().filter(|b| !b.components.is_empty()).count() == 1);
        let (dark, shades) = piece(Furniture { shine: false, ..chandelier }, brickloft_core::shapes::UPRIGHT);
        assert!(dark.bricks.iter().all(|b| b.components.is_empty()) && dark.bricks.iter().zip(&shades).filter(|(b, s)| **s == LIGHT && b.material == brdb::assets::materials::GLOW).count() == 8);
        // every lamp has its one light, however many bricks of it glow: a globe is three glowing bricks and one light
        for kind in [Piece::Lamp, Piece::Sconce] {
            for choice in 1..=3 {
                let (world, shades) = piece(Furniture { choice, ..Furniture::of(kind) }, brickloft_core::shapes::UPRIGHT);
                assert_eq!(world.bricks.iter().filter(|b| !b.components.is_empty()).count(), 1, "{kind:?}, shade {choice}");
                assert!(world.bricks.iter().zip(&shades).all(|(b, s)| (b.material == brdb::assets::materials::GLOW) == (*s == LIGHT)), "{kind:?}, shade {choice}");
            }
        }
        // a cupboard's handles are metal and nothing of it glows; a bookcase, whose numbers are its books, is plastic all through
        let (cupboard, shades) = piece(Furniture { choice: 2, ..Furniture::of(Piece::Cupboard) }, brickloft_core::shapes::UPRIGHT);
        assert!(shades.contains(&METAL) && cupboard.bricks.iter().zip(&shades).all(|(b, s)| (b.material == brdb::assets::materials::METALLIC) == (*s == METAL) && b.components.is_empty()));
        let (bookcase, _) = piece(Furniture::of(Piece::Bookcase), brickloft_core::shapes::UPRIGHT);
        assert!(bookcase.bricks.iter().all(|b| b.material == brdb::assets::materials::PLASTIC && b.components.is_empty()));
        // a potted plant's leaves are walked through if it says so and its pot, soil and stems never; unticked, all of it is solid
        let (soft, shades) = piece(Furniture { extra: true, ..Furniture::of(Piece::Potted) }, brickloft_core::shapes::UPRIGHT);
        assert!(shades.iter().filter(|s| **s >= brickloft_core::furniture::LEAF).count() > 100);
        assert!(soft.bricks.iter().zip(&shades).all(|(b, s)| b.collision.player == (*s < brickloft_core::furniture::LEAF) && b.material == brdb::assets::materials::PLASTIC));
        let (firm, _) = piece(Furniture::of(Piece::Potted), brickloft_core::shapes::UPRIGHT);
        assert!(firm.bricks.iter().all(|b| b.collision.player));
        }
        let odd = (CellBrick { special: Special::NONE, mask: 0b0000_1001, min: [0; 3], ext: [1; 3] }, None, 0, [0; 3]);
        assert!(prefab(&[odd], &[]).err().unwrap().contains("no brick fits"));
    }

    /// Every pole, round and octagonal brick, at its sizes and at turns
    /// along each axis and upside down, is written as its asset, its size in
    /// its own frame, the orientation it was laid at and the middle of its
    /// box; a fixed brick's size is the game's own; and pasted back, the
    /// prefab's forms come back as they went.
    #[test]
    fn every_special_brick_is_written_as_its_asset_size_and_turn() {
        use brickloft_core::special::{Piece, ALONG, ASSETS};
        let mut bricks: Vec<Painted> = Vec::new();
        let mut wanted = Vec::new();
        for (n, asset) in ASSETS.iter().enumerate() {
            // (a fixed brick at its size; a resizable one at a size of its own each way)
            let size = asset.size.unwrap_or([3, 4, 7]);
            for (m, orientation) in ALONG.into_iter().chain([20, 13, 18]).enumerate() {
                let special = Special::new(asset.piece, orientation);
                // the world box: each world axis is as long as the local axis turned onto it
                let perm = brickloft_core::shapes::ORIENT[orientation as usize].perm;
                let ext = [0, 1, 2].map(|i| size[perm[i] as usize]);
                let min = [n as i32 * 12, m as i32 * 12, (n % 3) as i32];
                bricks.push((CellBrick { mask: brickloft_core::shapes::CUBE, special, min, ext }, None, 0, [1, 0, -1]));
                wanted.push((asset.name, size, orientation, [0, 1, 2].map(|i| 2 * min[i] + ext[i] - 1 + [1, 0, -1][i])));
            }
        }
        let arch = Spec { points: vec![brickloft_core::DVec3::new(-7.5, 0.5, 0.5), brickloft_core::DVec3::new(8.5, 0.5, 0.5)], thick: 3.0, ..Spec::default() };
        let forms = vec![(arch, Paint::default(), [0; 3])];
        let world = prefab(&bricks, &forms).unwrap();
        for (brick, (name, size, orientation, at)) in world.bricks.iter().zip(&wanted) {
            match &brick.asset {
                BrickType::Procedural { asset, size: written } => {
                    assert_eq!((asset.to_string().as_str(), [written.x, written.y, written.z].map(i32::from)), (*name, *size));
                }
                BrickType::Basic(asset) => {
                    assert_eq!(asset.to_string(), *name);
                    assert_eq!(brdb::assets::brick_sizes::brick_half_extent(name), Some(*size), "{name}: the game's half-extents");
                }
            }
            assert_eq!(brdb::orientation_to_byte(brick.direction, brick.rotation), *orientation, "{name}");
            assert_eq!([brick.position.x, brick.position.y, brick.position.z], *at, "{name}");
        }
        assert_eq!(world.bricks.len(), wanted.len());
        assert_eq!(read(&world.to_brz_vec().unwrap()).unwrap(), forms);
        // a fixed brick asked for at a size the game has none of is refused, not written wrong
        let wrong = (CellBrick { mask: brickloft_core::shapes::CUBE, special: Special::new(Piece::Round, brickloft_core::shapes::UPRIGHT), min: [0; 3], ext: [6, 6, 2] }, None, 0, [0; 3]);
        assert!(prefab(&[wrong], &[]).err().unwrap().contains("no round brick of the game is [6, 6, 2]"));
    }

    /// A four-poster's hanging cloth (the user, 2026-11-23: "make the
    /// curtains of the bed furniture item have collision = off"): in each
    /// design, every brick of the curtains, the valance, its tassels and the
    /// half tester's cloth is written with collision off and in plastic,
    /// and every other brick (the blanket, the sheet, the pillows, the
    /// posts, the tester, the frame) stops a player. Which bricks are cloth
    /// is found without the model's list: those of the two cloth colours
    /// with no cell where the bed's own cloth is, the cloth colours' cells
    /// in the lower half of the same piece without curtains (its valance is
    /// higher, and its curtains not there). Unticked, a full tester's
    /// valance is still cloth and still walked through, and its bed is
    /// solid; a four-poster too small for curtains or a valance is solid
    /// all through, but for a half tester's cloth overhead.
    #[test]
    fn a_four_posters_curtains_are_walked_through_and_its_bed_is_not() {
        use brickloft_core::furniture::{Furniture, Kind as Piece, ACCENT, FABRIC};
        use brickloft_core::spec::{build, Form, Spec};
        use brickloft_core::DVec3;
        use std::collections::HashSet;
        let written = |furniture: Furniture, [w, d, h]: [f64; 3]| {
            let spec = Spec { form: Form::Furniture, points: vec![DVec3::new(0.5, 0.5, h / 2.0)], radius: d / 2.0, stretch: DVec3::new(w / d, 1.0, h / d), furniture, ..Spec::default() };
            let built = build(&spec).unwrap();
            let bricks: Vec<Painted> = built.bricks.iter().map(|c| (*c, None, 0, [0; 3])).collect();
            let world = prefab(&bricks, &[(spec, Paint::default(), [0; 3])]).unwrap();
            (world, built.bricks, built.shades)
        };
        let cells = |b: &CellBrick| -> Vec<[i32; 3]> { (0..b.ext[2]).flat_map(|z| (0..b.ext[1]).flat_map(move |y| (0..b.ext[0]).map(move |x| [b.min[0] + x, b.min[1] + y, b.min[2] + z]))).collect() };
        let usual = Furniture::usual_size(Piece::FourPoster);
        let small = [10.0, 30.0, 18.0];
        for choice in 1..=5 {
            let curtained = Furniture { choice, extra: true, ..Furniture::of(Piece::FourPoster) };
            let bare = Furniture { extra: false, ..curtained };
            for size in [usual, small] {
                let (_, plain, plain_shades) = written(bare, size);
                let floor = plain.iter().map(|b| b.min[2]).min().unwrap();
                let bed_cloth: HashSet<[i32; 3]> = plain.iter().zip(&plain_shades).filter(|(_, s)| matches!(**s, FABRIC | ACCENT)).flat_map(|(b, _)| cells(b)).filter(|p| p[2] < floor + size[2] as i32 / 2).collect();
                for furniture in [curtained, bare] {
                    let (world, bricks, shades) = written(furniture, size);
                    let (mut hung, mut bed) = (0, 0);
                    for ((brick, cell), shade) in world.bricks.iter().zip(&bricks).zip(&shades) {
                        let at = format!("design {choice} at {size:?}, curtains {}: colour {shade} at {:?}", furniture.extra, cell.min);
                        assert_eq!(brick.material, brdb::assets::materials::PLASTIC, "{at}");
                        let cloth = matches!(*shade, FABRIC | ACCENT) && cells(cell).iter().all(|p| !bed_cloth.contains(p));
                        assert_eq!((brick.collision.player, brick.collision.weapon, brick.collision.physics), (!cloth, !cloth, !cloth), "{at}");
                        if cloth {
                            hung += 1;
                        } else if matches!(*shade, FABRIC | ACCENT) {
                            bed += 1;
                        }
                    }
                    // (curtains on a bed large enough for them; a valance on any but the Elizabethan as large; and on a small one only a half tester's cloth overhead)
                    let (least, most) = match (size == small, furniture.extra, choice) {
                        (false, true, _) => (20, usize::MAX),
                        (false, false, 1 | 5) | (true, _, 1 | 2 | 4 | 5) => (0, 0),
                        _ => (1, usize::MAX),
                    };
                    assert!((least..=most).contains(&hung) && bed >= 3, "design {choice} at {size:?}, curtains {}: {hung} bricks of hanging cloth, {bed} of the bed's", furniture.extra);
                }
            }
        }
    }

    /// The jungle's plants (2026-11-20): with their leaves walked
    /// through, every brick of a trunk, a cane, a stalk, a root or a
    /// liana's stems (the trunk's and the limbs' parts) stops a player and
    /// every brick of a leaf, a frond, a bract or a flower does not; with
    /// their leaves not walked through, every brick stops a player. Each
    /// has bricks of both.
    #[test]
    fn a_jungle_plants_stems_stop_a_player_and_its_leaves_do_not() {
        use brickloft_core::spec::{build, Form, Spec};
        use brickloft_core::tree::{Kind, Tree, LIMB, TRUNK};
        use brickloft_core::DVec3;
        for kind in [Kind::Kapok, Kind::Banana, Kind::TreeFern, Kind::Bamboo, Kind::Monstera, Kind::ElephantEar, Kind::BirdOfParadise, Kind::Heliconia, Kind::Hibiscus, Kind::Orchid, Kind::Liana] {
            let (tall, wide) = Tree::usual_size(kind);
            let height = if tall > 100.0 { 90.0 } else { tall };
            let spec = Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.0)], radius: (wide * height / tall).round(), rise: Some(height), tube: true, tree: Tree { extras: kind == Kind::Banana, ..Tree::of(kind) }, ..Spec::default() };
            let built = build(&spec).unwrap();
            let of = stuff_of(&spec);
            let (mut solid, mut soft) = (0, 0);
            for (cell, shade) in built.bricks.iter().zip(&built.shades) {
                let wood = matches!(*shade, TRUNK | LIMB);
                assert_eq!(of(cell), if wood { Stuff::Solid } else { Stuff::Blade }, "{kind:?}: a brick of colour {shade} at {:?}", cell.min);
                if wood { solid += 1 } else { soft += 1 }
            }
            assert!(solid > 0 && soft > 0, "{kind:?}: {solid} solid and {soft} walked through");
            let hard = stuff_of(&Spec { tube: false, ..spec.clone() });
            assert!(built.bricks.iter().all(|cell| hard(cell) == Stuff::Solid), "{kind:?}: leaves walked through when they are not to be");
        }
    }

    /// Every brick a form is written as is within the game's longest,
    /// 4,000 microbricks along each side, now that alike bricks are joined
    /// up to it and a slope may reach as far (2026-11-21): a beam longer
    /// than that is two bricks, and every form comes back from the file
    /// as it was written.
    #[test]
    fn no_brick_written_is_longer_than_the_game_allows_and_the_forms_come_back() {
        use brickloft_core::report::parse_spec;
        use brickloft_core::spec::build;
        let forms: Vec<Placed> = [
            // a beam 4,200 microbricks long
            "form = cube
points = 0.5,0.5,0.5
radius = 2100
stretch = 1,0.002,0.002
fill = true",
            "form = pyramid
points = 0.5,0.5,0.5
radius = 120
rise = 90
fill = true",
            "form = spline
points = 0.5,0.5,0.5;150.5,2.5,0.5;300.5,3.5,0.5
thick = 4
depth = 2",
            "form = pillar
points = 0.5,0.5,0
radius = 10
pillar = corinthian",
        ]
        .into_iter()
        .enumerate()
        .map(|(n, text)| (parse_spec(text).unwrap(), Paint::default(), [0, 0, 200 * n as i32]))
        .collect();
        let bricks: Vec<Painted> = forms.iter().enumerate().flat_map(|(n, (spec, _, place))| build(spec).unwrap().bricks.into_iter().map(move |c| (c, None, n, *place))).collect();
        let longest = bricks.iter().map(|b| b.0.ext.into_iter().max().unwrap()).max().unwrap();
        assert!(longest == brickloft_core::bricks::MOST, "the longest brick is {longest} microbricks: the beam should be one of the game's longest and a piece");
        let world = prefab(&bricks, &forms).unwrap();
        for brick in &world.bricks {
            if let BrickType::Procedural { size, .. } = &brick.asset {
                assert!([size.x, size.y, size.z].into_iter().all(|s| i32::from(s) <= brickloft_core::bricks::MOST), "{size:?}");
            }
        }
        assert_eq!(read(&world.to_brz_vec().unwrap()).unwrap(), forms);
    }
}
