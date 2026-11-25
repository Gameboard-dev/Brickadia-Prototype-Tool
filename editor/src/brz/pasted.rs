//! A Bricks form's bricks to and from the game's file: each written as the
//! asset, size, turn, colour and material it holds, and a prefab made
//! anywhere read back as Bricks forms (docs/plan/furniture.md Part 7).
//!
//! Written from the form's own bricks, and not by finding a brick for each
//! box as fitted forms are (`brick_for`): a cube of a microbrick is the
//! same box at any of 24 turns, and a prefab pasted and copied back is to
//! be the same prefab, brick for brick.

use brdb::{BString, Brick, BrickSize, BrickType, Collision, Color, Direction, Rotation};
use brickloft_core::bricks::{self as placed, Material, Sizes, CATALOGUE, HIDDEN, MATERIALS};

/// The game's brick for a brick of a Bricks form standing at `place` (units).
pub(crate) fn placed_brick(b: &placed::Brick, place: [i32; 3]) -> Brick {
    let entry = b.asset();
    let ext = b.ext();
    let asset = match entry.sizes {
        Sizes::Fixed(_) => BrickType::str(entry.name),
        Sizes::Free { .. } => {
            let [x, y, z] = b.size.map(|s| s.clamp(1, placed::MOST) as u16);
            BrickType::Procedural { asset: BString::str(entry.name), size: BrickSize { x, y, z } }
        }
    };
    let o = b.orientation as usize % 24;
    let direction = [Direction::XPositive, Direction::XNegative, Direction::YPositive, Direction::YNegative, Direction::ZPositive, Direction::ZNegative][o / 4];
    let rotation = [Rotation::Deg0, Rotation::Deg90, Rotation::Deg180, Rotation::Deg270][o % 4];
    let [r, g, bl, alpha] = b.colour;
    // (a colour less than opaque is the game's glass, as for every brick: see `brick_for`)
    let (material, material_intensity) = if alpha < 255 {
        (brdb::assets::materials::GLASS, brickloft_core::glass::intensity(alpha))
    } else {
        (BString::str(MATERIALS.iter().find(|m| m.0 == b.material).map_or("BMC_Plastic", |m| m.1)), b.intensity)
    };
    let flag = |bit: u8| b.flags & bit != 0;
    Brick {
        asset,
        // (its middle, in units: see `foreign`)
        position: (b.low[0] + ext[0] - 1 + place[0], b.low[1] + ext[1] - 1 + place[1], b.low[2] + ext[2] - 1 + place[2]).into(),
        direction,
        rotation,
        color: Color::new(r, g, bl),
        collision: Collision { player: flag(1), weapon: flag(2), interact: flag(4), tool: flag(8), physics: flag(16), ..Collision::default() },
        visible: !flag(HIDDEN),
        material,
        material_intensity,
        ..Default::default()
    }
}

/// What a paste of a prefab made elsewhere came to, besides its forms.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pasted {
    pub bricks: usize,
    /// the bricks left out, by asset name, with how many of each, most first
    pub left_out: Vec<(String, usize)>,
    /// bricks with a light or other component on them, kept without it
    pub components: usize,
    /// the grids its bricks were on: the world's, and grids of their own (a
    /// vehicle's, a frozen grid, the part of a build at an angle)
    pub grids: usize,
    /// the forms those became: a form to a grid, but one for grids that
    /// stood as one (see [`join`])
    pub forms: usize,
    /// bricks on the grids inside microchips, not read: a chip's grid is
    /// its logic, which stands nowhere in the build
    pub in_chips: usize,
    /// chunks of the file's list of grids that could not be read
    pub unread: usize,
}

impl Pasted {
    /// The one message a paste gives: what was pasted and what was not.
    pub fn message(&self) -> String {
        let s = |n: usize| if n == 1 { "" } else { "s" };
        let mut said = format!("Pasted {} brick{}.", self.bricks, s(self.bricks));
        if self.grids > 1 && self.forms > 1 {
            said.push_str(&format!(" Its {} grids are {} forms in one group, which move together and keep their places.", self.grids, self.forms));
        } else if self.grids > 1 {
            said.push_str(&format!(" Its {} grids stood as one, and are one form.", self.grids));
        }
        if !self.left_out.is_empty() {
            let count: usize = self.left_out.iter().map(|l| l.1).sum();
            let mut names: Vec<String> = self.left_out.iter().take(12).map(|(name, n)| format!("{name} ({n})")).collect();
            if self.left_out.len() > 12 {
                names.push(format!("and {} more kinds", self.left_out.len() - 12));
            }
            said.push_str(&format!(" Left out {count} brick{} of {} kind{} the editor cannot draw: {}.", s(count), self.left_out.len(), s(self.left_out.len()), names.join(", ")));
        }
        if self.components > 0 {
            said.push_str(&format!(" {} brick{} lost a light or other component.", self.components, s(self.components)));
        }
        if self.in_chips > 0 {
            said.push_str(&format!(" {} brick{} inside microchips were not read.", self.in_chips, s(self.in_chips)));
        }
        if self.unread > 0 {
            said.push_str(&format!(" {} chunk{} of its list of grids could not be read, and their grids were left out.", self.unread, s(self.unread)));
        }
        said
    }

    /// Whether anything was left out, for an alert and not a passing note.
    pub fn short(&self) -> bool {
        !self.left_out.is_empty() || self.components > 0 || self.in_chips > 0 || self.unread > 0
    }
}

/// The most bricks a paste reads.
const MOST: usize = placed::MOST_BRICKS;

/// Where a grid of a prefab stands: its turn (x, y, z, w) and its place in
/// units, as the file has them; `None` for the world's grid.
type Standing = Option<([f32; 4], [f32; 3])>;

/// A prefab made anywhere as Bricks forms: each brick the editor can draw
/// as it is, and the rest left out and named.
///
/// Every grid is read: the world's, and each grid of its own (an entity of
/// the file: a frozen grid, a vehicle's, the part of a build at an angle;
/// not the grid inside a microchip). Each becomes a form on a grid of the
/// same turn and place, and the forms of a prefab of several grids are put
/// in one group (`Spec::group`), which the editor moves as one, so that
/// they keep their places with each other. Grids that stand as one are
/// one form (see [`join`]).
///
/// A brick's middle in the file is `low + ext - 1` units from its form's
/// place, `low` its low corner in units and `ext` its extent in cells (see
/// `Solver::place`), so its low corner is `pos - ext + 1`, exactly. A
/// placed brick stands on whole units, so every brick of a grid goes into
/// its form however it stands. (While placed bricks stood on whole cells,
/// a brick a unit off the others' cells went into a form of its own, a
/// unit off the first: up to eight forms, and the user's Smaller
/// Sunflowers came in as eight.) The whole is moved so that its low corner
/// is near the origin, by an even number of units, so that a brick on its
/// form's cells stays on them: the bricks on the world's grid by that, and
/// each grid of its own by as far.
pub fn foreign(bytes: &[u8]) -> Result<(Vec<crate::state::Placed>, Pasted), String> {
    use brdb::{Brz, IntoReader};
    let file = Brz::read_slice(bytes).map_err(|e| format!("it is not a .brz file the editor can read ({e})"))?.into_reader();
    let data = file.read_global_data().map_err(|e| format!("its list of bricks cannot be read ({e})"))?;
    let mut outcome = Pasted::default();
    let mut left: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    // every grid, the world's first, with where it stands
    let count = |id: usize| file.brick_chunk_index(id).map(|c| c.iter().map(|c| c.num_bricks as usize).sum::<usize>()).unwrap_or(0);
    let mut grids: Vec<(usize, Standing)> = vec![(1, None)];
    // (a prefab with no grid of its own has no list of them)
    for chunk in file.entity_chunk_index().unwrap_or_default() {
        let Ok(entities) = file.entity_chunk(chunk) else {
            outcome.unread += 1;
            continue;
        };
        for entity in entities {
            let Some(id) = entity.id else { continue };
            if entity.is_microchip_grid() {
                outcome.in_chips += count(id);
            } else if entity.is_dynamic_grid() {
                let (r, l) = (entity.rotation, entity.location);
                grids.push((id, Some(([r.x, r.y, r.z, r.w], [l.x, l.y, l.z]))));
            }
        }
    }
    let mut indexes = Vec::with_capacity(grids.len());
    for (id, at) in grids {
        let chunks = match file.brick_chunk_index(id) {
            Ok(chunks) => chunks,
            // (a prefab all on grids of its own may have nothing of the world's grid in it)
            Err(brdb::BrError::Fs(brdb::BrFsError::NotFound(_))) if id == 1 => Vec::new(),
            Err(e) => return Err(format!("its bricks cannot be read ({e})")),
        };
        indexes.push((id, at, chunks));
    }
    if indexes.iter().flat_map(|g| &g.2).map(|c| c.num_bricks as usize).sum::<usize>() > MOST {
        return Err(format!("it holds more than {MOST} bricks, more than a paste reads"));
    }
    let mut parts: Vec<(Standing, Vec<placed::Brick>)> = Vec::new();
    for (id, at, chunks) in indexes {
        // A grid of its own has its bricks written half a chunk off its
        // place in the file, which `brdb::World::add_brick_grid` takes off
        // as it writes and the reader does not put back: put back here.
        let shift = if at.is_some() { brdb::CHUNK_HALF } else { 0 };
        let mut bricks: Vec<placed::Brick> = Vec::new();
        outcome.grids += usize::from(chunks.iter().any(|c| c.num_bricks > 0));
        for chunk in chunks {
            let soa = file.brick_chunk_soa(id, chunk.index).map_err(|e| format!("its bricks cannot be read ({e})"))?;
            for brick in soa.iter_bricks(chunk.index, data.clone()) {
                let brick = brick.map_err(|e| format!("a brick cannot be read ({e})"))?;
                let (name, size) = match &brick.asset {
                    BrickType::Basic(name) => (name.to_string(), None),
                    BrickType::Procedural { asset, size } => (asset.to_string(), Some([size.x, size.y, size.z].map(i32::from))),
                };
                let Some(asset) = placed::find(&name) else {
                    *left.entry(name).or_default() += 1;
                    continue;
                };
                let size = match (CATALOGUE[asset as usize].sizes, size) {
                    (Sizes::Fixed(own), _) => own,
                    (Sizes::Free { .. }, Some(size)) if size.iter().all(|s| *s >= 1) => size,
                    _ => {
                        *left.entry(name).or_default() += 1;
                        continue;
                    }
                };
                outcome.components += usize::from(!brick.components.is_empty());
                let orientation = brdb::orientation_to_byte(brick.direction, brick.rotation) % 24;
                let mut b = placed::Brick { orientation, size, ..placed::Brick::new(asset, [0; 3], [brick.color.r, brick.color.g, brick.color.b, 255]) };
                let ext = b.ext();
                let pos = [brick.position.x, brick.position.y, brick.position.z];
                b.low = [0, 1, 2].map(|k| pos[k] + shift - ext[k] + 1);
                // glass comes in as a colour with alpha, and goes out as the same glass (see `glass::alpha_for`)
                let material = brick.material.to_string();
                if material == "BMC_Glass" {
                    b.colour[3] = brickloft_core::glass::alpha_for(brick.material_intensity);
                } else {
                    b.material = MATERIALS.iter().find(|m| m.1 == material).map_or(Material::Plastic, |m| m.0);
                    b.intensity = brick.material_intensity.min(10);
                }
                let c = &brick.collision;
                b.flags = [c.player, c.weapon, c.interact, c.tool, c.physics, !brick.visible].iter().enumerate().fold(0, |f, (bit, on)| f | (u8::from(*on) << bit));
                bricks.push(b);
                outcome.bricks += 1;
            }
        }
        if !bricks.is_empty() {
            // (a grid at the origin, unturned, stands where the world's does)
            let at = at.filter(|&(turn, place)| turn != [0.0, 0.0, 0.0, 1.0] || place != [0.0; 3]);
            join(&mut parts, at, bricks);
        }
    }
    outcome.forms = parts.len();
    outcome.left_out = left.into_iter().collect();
    outcome.left_out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    if parts.is_empty() {
        return Ok((Vec::new(), outcome));
    }
    // The world's grid first: a paste sets down the first form beside what
    // is there, and the rest of its group by as far (`State::paste`).
    parts.sort_by_key(|p| p.0.is_some());
    // the low corner of the whole in the world, in units, to the even unit at or below it: x and y to the origin, z to the floor
    let low = parts.iter().map(|(at, bricks)| lowest(*at, bricks)).reduce(|a, b| [0, 1, 2].map(|k| a[k].min(b[k]))).unwrap_or([0.0; 3]);
    let low = low.map(|v| (v / 2.0).floor() as i32 * 2);
    let group = u32::from(parts.len() > 1);
    let forms = parts.into_iter().enumerate().map(|(n, (at, mut bricks))| {
        let mut spec = brickloft_core::spec::Spec { form: brickloft_core::spec::Form::Bricks, points: crate::state::usual_points(crate::state::Menu::Bricks, 0.0).0, group, ..brickloft_core::spec::Spec::default() };
        match at {
            None => bricks.iter_mut().for_each(|b| b.low = [0, 1, 2].map(|k| b.low[k] - low[k])),
            Some((turn, place)) => {
                // (its turn exactly as the file has it, so that it is written back so; and a level grid of its own kept one, see `APART`)
                spec.grid = if turn == [0.0, 0.0, 0.0, 1.0] { crate::state::APART } else { turn.map(f64::from) };
                // (in cells, two units to a cell: exact, as a single-precision place halved is in double precision)
                spec.grid_at = [0, 1, 2].map(|k| (f64::from(place[k]) - f64::from(low[k])) / 2.0);
                spec.on_grid = n as u32 + 1;
            }
        }
        spec.bricks = std::sync::Arc::new(bricks);
        (spec, crate::paint::Paint::default(), [0; 3])
    });
    Ok((forms.collect(), outcome))
}

/// Put a grid's bricks into a form already made of a grid that stands
/// exactly where it does, at exactly its turn, if none of the bricks of the
/// two overlap; or else make a form of them. Such grids are one grid in
/// all but name: the pieces worldfix58 cuts a chunk of over a million
/// bricks into, each on a frozen grid at the same place and turn as the
/// rest (`brz::pieces`), or a grid the game saved at the origin, unturned,
/// beside the world's. One form of them is the same bricks in the same
/// places, and is cut again as it is copied if it must be. Bricks that
/// overlap are kept on grids apart, as the game had them: on one grid the
/// game refuses a brick that overlaps another.
fn join(parts: &mut Vec<(Standing, Vec<placed::Brick>)>, at: Standing, bricks: Vec<placed::Brick>) {
    match parts.iter().position(|part| part.0 == at && !overlap(&part.1, &bricks)) {
        Some(n) => parts[n].1.extend(bricks),
        // (one that stands where the world's does, but overlaps it: a level grid of its own at the origin)
        None if at.is_none() && parts.iter().any(|part| part.0.is_none()) => parts.push((Some(([0.0, 0.0, 0.0, 1.0], [0.0; 3])), bricks)),
        None => parts.push((at, bricks)),
    }
}

/// Whether a brick of `a` overlaps one of `b`, box against box. Each
/// brick of `a` is filed under the blocks of 64 units its box reaches, and
/// each of `b` is tried only against those filed under its own: a few
/// tenths of a second for the million bricks a side of a cut chunk.
fn overlap(a: &[placed::Brick], b: &[placed::Brick]) -> bool {
    use std::collections::HashMap;
    const BLOCK: i32 = 64;
    let meets = |p: &placed::Brick, q: &placed::Brick| {
        let (pl, ph, ql, qh) = (p.low, p.high(), q.low, q.high());
        (0..3).all(|k| pl[k] < qh[k] && ql[k] < ph[k])
    };
    let blocks = |br: &placed::Brick| {
        let (lo, hi) = (br.low, br.high());
        [0, 1, 2].map(|k| lo[k].div_euclid(BLOCK)..=(hi[k] - 1).div_euclid(BLOCK))
    };
    let mut filed: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
    for (i, br) in a.iter().enumerate() {
        let [xs, ys, zs] = blocks(br);
        for x in xs {
            for y in ys.clone() {
                for z in zs.clone() {
                    filed.entry([x, y, z]).or_default().push(i as u32);
                }
            }
        }
    }
    b.iter().any(|q| {
        let [xs, ys, zs] = blocks(q);
        xs.into_iter().any(|x| ys.clone().any(|y| zs.clone().any(|z| filed.get(&[x, y, z]).is_some_and(|f| f.iter().any(|&i| meets(&a[i as usize], q))))))
    })
}

/// The low corner, in the world, in units, of the boxes of a grid's bricks:
/// on the world's grid their own, and on a grid of its own the low corner
/// of the box about the corners of theirs, turned and moved as the grid is.
fn lowest(at: Standing, bricks: &[placed::Brick]) -> [f64; 3] {
    let lo = [0, 1, 2].map(|k| bricks.iter().map(|b| b.low[k]).min().unwrap_or(0) as f64);
    let Some((turn, place)) = at else { return lo };
    let hi = [0, 1, 2].map(|k| bricks.iter().map(|b| b.high()[k]).max().unwrap_or(0) as f64);
    let (turn, place) = (turn.map(f64::from), brickloft_core::DVec3::from_array(place.map(f64::from)));
    (0..8)
        .map(|c: usize| place + crate::state::turned_way(turn, brickloft_core::DVec3::new([lo[0], hi[0]][c & 1], [lo[1], hi[1]][c >> 1 & 1], [lo[2], hi[2]][c >> 2 & 1]), false))
        .fold([f64::MAX; 3], |m, p| [m[0].min(p.x), m[1].min(p.y), m[2].min(p.z)])
}

/// What a test or the round-trip example compares of a brick: asset, size,
/// orientation, colour, material, intensity, what it stops and whether it is
/// seen; and its middle, in units.
pub fn seen(brick: &Brick) -> (String, Option<[u16; 3]>, u8, [u8; 3], String, u8, [bool; 6], [i32; 3]) {
    let (name, size) = match &brick.asset {
        BrickType::Basic(name) => (name.to_string(), None),
        BrickType::Procedural { asset, size } => (asset.to_string(), Some([size.x, size.y, size.z])),
    };
    let c = &brick.collision;
    (name, size, brdb::orientation_to_byte(brick.direction, brick.rotation), [brick.color.r, brick.color.g, brick.color.b], brick.material.to_string(), brick.material_intensity, [c.player, c.weapon, c.interact, c.tool, c.physics, brick.visible], [brick.position.x, brick.position.y, brick.position.z])
}

/// Every brick of the world's grid of a prefab's bytes, as [`seen`].
pub fn bricks_of(bytes: &[u8]) -> Vec<(String, Option<[u16; 3]>, u8, [u8; 3], String, u8, [bool; 6], [i32; 3])> {
    use brdb::{Brz, IntoReader};
    let file = Brz::read_slice(bytes).expect("a .brz").into_reader();
    let data = file.read_global_data().expect("its bricks");
    let mut all = Vec::new();
    for chunk in file.brick_chunk_index(1).unwrap_or_default() {
        all.extend(file.brick_chunk_soa(1, chunk.index).unwrap().iter_bricks(chunk.index, data.clone()).map(|b| seen(&b.unwrap())));
    }
    all
}

/// What [`seen`] gives of a brick.
pub type Seen = (String, Option<[u16; 3]>, u8, [u8; 3], String, u8, [bool; 6], [i32; 3]);

/// Every brick of every grid of a prefab's bytes, as [`seen`], sorted, by
/// where its grid stands: `at [x, y, z] turned [x, y, z, w]`, the file's
/// own numbers, the world's grid at the origin unturned. A brick of a grid
/// of its own is at its place on that grid, with the half chunk the file
/// has it off by put back (see [`foreign`]). Grids that stand at the same
/// place and turn are one list. The grids inside microchips are left out.
pub fn bricks_by_grid(bytes: &[u8]) -> std::collections::BTreeMap<String, Vec<Seen>> {
    use brdb::{Brz, IntoReader};
    let file = Brz::read_slice(bytes).expect("a .brz").into_reader();
    let data = file.read_global_data().expect("its bricks");
    let mut grids = vec![(1, [0.0f32; 4], [0.0f32; 3], 0)];
    grids[0].1[3] = 1.0;
    for chunk in file.entity_chunk_index().unwrap_or_default() {
        for e in file.entity_chunk(chunk).expect("its grids").into_iter().filter(|e| e.is_dynamic_grid()) {
            let (r, l) = (e.rotation, e.location);
            grids.push((e.id.expect("a grid's number"), [r.x, r.y, r.z, r.w], [l.x, l.y, l.z], brdb::CHUNK_HALF));
        }
    }
    let mut all: std::collections::BTreeMap<String, Vec<Seen>> = std::collections::BTreeMap::new();
    for (id, turn, place, shift) in grids {
        let of = all.entry(format!("at {place:?} turned {turn:?}")).or_default();
        for chunk in file.brick_chunk_index(id).unwrap_or_default() {
            of.extend(file.brick_chunk_soa(id, chunk.index).unwrap().iter_bricks(chunk.index, data.clone()).map(|b| {
                let mut b = seen(&b.unwrap());
                b.7 = b.7.map(|v| v + shift);
                b
            }));
        }
    }
    all.retain(|_, of| !of.is_empty());
    all.values_mut().for_each(|of| of.sort());
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use brdb::World;

    /// A prefab of every drawable kind (microbricks turned every way, a
    /// pole, round bricks, the plates, the studded plate, brick, ramp and
    /// ramp corner, glass, metal, a brick walked through, bricks a unit off
    /// the others) and two kinds the editor cannot draw, pasted and copied
    /// back: every drawable brick comes back as it
    /// went, moved as a whole by an even number of units, all in one Bricks
    /// form, and the two are named, most first.
    #[test]
    fn a_pasted_prefab_is_copied_back_brick_for_brick() {
        let mut world = World::new();
        let mut add = |asset: BrickType, pos: (i32, i32, i32), o: u8, material: BString, intensity: u8, colour: (u8, u8, u8)| {
            let direction = [Direction::XPositive, Direction::XNegative, Direction::YPositive, Direction::YNegative, Direction::ZPositive, Direction::ZNegative][o as usize / 4];
            let rotation = [Rotation::Deg0, Rotation::Deg90, Rotation::Deg180, Rotation::Deg270][o as usize % 4];
            world.bricks.push(Brick { asset, position: pos.into(), direction, rotation, color: Color::new(colour.0, colour.1, colour.2), material, material_intensity: intensity, ..Default::default() });
        };
        let proc = |name: &'static str, s: [u16; 3]| BrickType::Procedural { asset: BString::str(name), size: BrickSize { x: s[0], y: s[1], z: s[2] } };
        let plastic = || brdb::assets::materials::PLASTIC;
        for o in 0..24u8 {
            // (each a unit off its neighbours' cells or not, by its size and place)
            add(proc("PB_DefaultMicroWedge", [1, 2, 3]), (100 + 10 * o as i32, 40, 3 + o as i32 % 2), o, plastic(), 5, (o, 2, 3));
        }
        add(proc("PB_DefaultPole", [4, 4, 1]), (4156 - 3000, 217, 456), 3, plastic(), 5, (255, 255, 255));
        add(BrickType::str("B_1x1_Round"), (-151, 122, 6), 16, brdb::assets::materials::GLASS, 7, (200, 220, 255));
        add(BrickType::str("B_2x2F_Round"), (-121, 122, 2), 16, brdb::assets::materials::METALLIC, 10, (250, 200, 80));
        add(proc("BP_SquarePlate", [10, 10, 2]), (-160, 110, 2), 16, plastic(), 5, (1, 1, 1));
        add(proc("BP_RoundPlate", [10, 10, 2]), (-160, 140, 2), 16, brdb::assets::materials::GLOW, 10, (9, 9, 9));
        add(proc("BP_LatticeThin", [10, 10, 1]), (-160, 170, 1), 16, plastic(), 5, (4, 5, 6));
        add(BrickType::str("B_Flower"), (0, 0, 0), 16, plastic(), 5, (0, 0, 0));
        add(BrickType::str("B_Flower"), (40, 0, 0), 16, plastic(), 5, (0, 0, 0));
        add(proc("PB_DefaultStudded", [5, 5, 5]), (80, 0, 5), 16, plastic(), 5, (0, 0, 0));
        // the studded plate and brick, the ramp and its corner, at the least and larger, turned
        add(proc("PB_DefaultBrick", [5, 5, 2]), (505, 5, 2), 16, plastic(), 5, (198, 132, 79));
        add(proc("PB_DefaultBrick", [40, 15, 10]), (640, 15, 10), 17, plastic(), 5, (85, 85, 86));
        add(proc("PB_DefaultRamp", [10, 5, 2]), (505, 45, 2), 19, plastic(), 5, (158, 38, 52));
        add(proc("PB_DefaultRamp", [25, 10, 8]), (545, 70, 8), 22, plastic(), 5, (158, 38, 52));
        add(proc("PB_DefaultRampInnerCorner", [10, 10, 2]), (520, 45, 2), 18, brdb::assets::materials::METALLIC, 7, (158, 38, 52));
        world.bricks[0].collision = Collision { player: false, weapon: false, physics: false, ..Collision::default() };
        world.bricks[1].visible = false;
        let bytes = world.to_brz_vec().unwrap();
        let (forms, pasted) = super::super::read_any(&bytes).unwrap();
        let pasted = pasted.expect("not one of the editor's");
        assert_eq!(pasted.left_out, vec![("B_Flower".to_string(), 2), ("PB_DefaultStudded".to_string(), 1)]);
        assert_eq!(pasted.bricks, 35);
        assert_eq!(forms.len(), 1, "bricks a unit off the others are a form of their own");
        let ways: std::collections::BTreeSet<[i32; 3]> = forms[0].0.bricks.iter().map(|b| b.odd()).collect();
        assert!(ways.len() > 1, "no bricks a unit off the others to test");
        let copied = super::super::prefab(&[], &forms).unwrap();
        let mut back = bricks_of(&copied.to_brz_vec().unwrap());
        let mut went: Vec<_> = bricks_of(&bytes).into_iter().filter(|b| b.0 != "B_Flower" && b.0 != "PB_DefaultStudded").collect();
        assert_eq!(back.len(), went.len());
        // the whole moved by one even shift
        let low = |all: &[(String, Option<[u16; 3]>, u8, [u8; 3], String, u8, [bool; 6], [i32; 3])]| [0, 1, 2].map(|k| all.iter().map(|b| b.7[k]).min().unwrap());
        let shift = [0, 1, 2].map(|k| low(&went)[k] - low(&back)[k]);
        assert!(shift.iter().all(|s| s % 2 == 0), "{shift:?}");
        for b in &mut back {
            b.7 = [0, 1, 2].map(|k| b.7[k] + shift[k]);
        }
        back.sort();
        went.sort();
        assert_eq!(back, went);
    }

    /// A brick as the game writes one, `o` its orientation (0 to 23).
    fn brick(asset: BrickType, pos: [i32; 3], o: u8, colour: [u8; 3]) -> Brick {
        let direction = [Direction::XPositive, Direction::XNegative, Direction::YPositive, Direction::YNegative, Direction::ZPositive, Direction::ZNegative][o as usize / 4];
        let rotation = [Rotation::Deg0, Rotation::Deg90, Rotation::Deg180, Rotation::Deg270][o as usize % 4];
        Brick { asset, position: (pos[0], pos[1], pos[2]).into(), direction, rotation, color: Color::new(colour[0], colour[1], colour[2]), ..Default::default() }
    }

    fn micro(s: [u16; 3]) -> BrickType {
        BrickType::Procedural { asset: BString::str("PB_DefaultMicroBrick"), size: BrickSize { x: s[0], y: s[1], z: s[2] } }
    }

    /// A grid of its own: where it stands, in units, at a turn, frozen or not.
    fn grid(turn: [f32; 4], at: [f32; 3], frozen: bool) -> brdb::Entity {
        brdb::Entity { frozen, location: (at[0], at[1], at[2]).into(), rotation: brdb::Quat4f { x: turn[0], y: turn[1], z: turn[2], w: turn[3] }, ..Default::default() }
    }

    /// [`bricks_by_grid`]'s name for a grid.
    fn key(at: [f32; 3], turn: [f32; 4]) -> String {
        format!("at {at:?} turned {turn:?}")
    }

    /// A row of `n` bricks of every turn and colour, along x from `from`.
    fn row(from: [i32; 3], n: i32, colour: u8) -> Vec<Brick> {
        (0..n).map(|i| brick(micro([1 + (i % 3) as u16, 2, 1]), [from[0] + 12 * i, from[1], from[2]], (i % 24) as u8, [colour, i as u8, 7])).collect()
    }

    /// A prefab made in the game on seven grids, and a microchip's: the
    /// world's; two frozen grids at the same angle and place (as worldfix58
    /// cuts a dense chunk, or the game saves); a moving grid at another
    /// angle, with a brick the editor cannot draw; a level grid standing
    /// apart, at a place a fraction of a unit off; and two level grids at
    /// the origin, one of whose bricks overlaps a brick of the world's.
    /// Pasted, it is five forms in one group: the grids at one place and
    /// turn whose bricks overlap nothing are one form, and the overlapping
    /// one stays a grid of its own. Copied back, every brick of every grid
    /// is as it was (asset, size, turn, colour, material, collision, place
    /// on its grid), every grid at its turn, and the whole moved by one
    /// even shift (each grid's place by it in single precision, as the file
    /// keeps a place). Copied back again from the editor's own copy (its
    /// description), the same file.
    #[test]
    fn a_prefab_of_several_grids_is_pasted_whole_and_copied_back_brick_for_brick() {
        let mut world = World::new();
        let main = row([-300, 40, 3], 30, 1);
        world.bricks.extend(main.clone());
        let w = (1.0f32 - 0.01 - 0.04 - 0.09).sqrt();
        let (turned, other) = ([0.1f32, 0.2, 0.3, w], [-0.436f32, -0.254, 0.717, -0.480]);
        let (a, b) = (row([-20, 0, 0], 10, 2), row([-20, 6, 0], 10, 3));
        let mut c = row([0, 0, 0], 5, 4);
        c.push(brick(BrickType::str("B_Flower"), [40, 40, 40], 16, [0, 0, 0]));
        let d = row([0, 0, 0], 4, 5);
        let (e, f) = (row([-300, 100, 3], 6, 6), vec![brick(micro([1, 1, 1]), [-300, 40, 3], 0, [9, 9, 9])]);
        let (at_a, at_c, at_d) = ([47.4f32, 67.8, -58.7], [-81.1f32, 35.0, 24.1], [100.5f32, -20.25, 7.0]);
        let level = [0.0f32, 0.0, 0.0, 1.0];
        let (normalised, _) = (other.map(|v| v / other.iter().map(|v| v * v).sum::<f32>().sqrt()), ());
        world.add_brick_grid(grid(turned, at_a, true), a.clone());
        world.add_brick_grid(grid(turned, at_a, true), b.clone());
        world.add_brick_grid(grid(normalised, at_c, false), c.clone());
        world.add_brick_grid(grid(level, at_d, true), d.clone());
        world.add_brick_grid(grid(level, [0.0; 3], true), e.clone());
        world.add_brick_grid(grid(level, [0.0; 3], true), f.clone());
        let chip = brdb::Entity { asset: brdb::assets::entities::MICROCHIP_GRID, frozen: true, data: brdb::assets::entities::microchip_grid_entity(false, brdb::IntVector { x: 0, y: 0, z: 0 }, brdb::IntVector { x: 14, y: 14, z: 2 }), ..Default::default() };
        world.add_brick_grid(chip, row([0, 0, 0], 3, 8));
        world.make_prefab();
        world.register_all_components();
        let bytes = world.to_brz_vec().unwrap();

        let (forms, pasted) = foreign(&bytes).unwrap();
        assert_eq!(pasted.left_out, vec![("B_Flower".to_string(), 1)]);
        assert_eq!((pasted.grids, pasted.forms, pasted.in_chips, pasted.unread), (7, 5, 3, 0));
        assert_eq!(pasted.bricks, 30 + 10 + 10 + 5 + 4 + 6 + 1);
        assert!(pasted.message().contains("7 grids are 5 forms in one group") && pasted.message().contains("3 bricks inside microchips"), "{}", pasted.message());
        assert!(forms.iter().all(|f| f.0.group == 1 && f.0.form == brickloft_core::spec::Form::Bricks));
        assert!(!crate::state::on_own_grid(&forms[0].0), "the world's grid is not first");
        let grids: std::collections::BTreeSet<u32> = forms.iter().map(|f| f.0.on_grid).collect();
        assert_eq!(grids.len(), 5, "two forms share a grid number");
        assert_eq!(forms.iter().map(|f| f.0.bricks.len()).collect::<Vec<_>>(), vec![36, 20, 5, 4, 1]);
        assert_eq!(forms.iter().filter(|f| f.0.grid == crate::state::APART).count(), 2);
        // the shift the whole was moved by, from the grid standing apart, a fraction of a unit off
        let apart = forms.iter().find(|f| f.0.bricks.len() == 4).unwrap();
        let low = [0, 1, 2].map(|k| at_d[k] as f64 - 2.0 * apart.0.grid_at[k]);
        assert!(low.iter().all(|v| v.fract() == 0.0 && *v as i64 % 2 == 0), "{low:?}");

        let copied = super::super::prefab(&[], &forms).unwrap().to_brz_vec().unwrap();
        let moved = |at: [f32; 3]| [0, 1, 2].map(|k| (at[k] as f64 - low[k]) as f32);
        let seen_all = |bricks: &[Brick], by: [i32; 3]| -> Vec<Seen> {
            let mut all: Vec<Seen> = bricks.iter().filter(|b| !matches!(&b.asset, BrickType::Basic(n) if n.to_string() == "B_Flower")).map(|b| {
                let mut s = seen(b);
                s.7 = [0, 1, 2].map(|k| s.7[k] + by[k]);
                s
            }).collect();
            all.sort();
            all
        };
        let back = low.map(|v| -v as i32);
        let mut meant = std::collections::BTreeMap::new();
        meant.insert(key([0.0; 3], level), seen_all(&[main.clone(), e.clone()].concat(), back));
        meant.insert(key(moved(at_a), turned), seen_all(&[a.clone(), b.clone()].concat(), [0; 3]));
        meant.insert(key(moved(at_c), normalised), seen_all(&c, [0; 3]));
        meant.insert(key(moved(at_d), level), seen_all(&d, [0; 3]));
        meant.insert(key(moved([0.0; 3]), level), seen_all(&f, [0; 3]));
        let got = bricks_by_grid(&copied);
        assert_eq!(got.keys().collect::<Vec<_>>(), meant.keys().collect::<Vec<_>>());
        for (grid, bricks) in &meant {
            assert_eq!(&got[grid], bricks, "{grid}");
        }

        // and pasted from the editor's own copy, by its forms, the same again
        let (again, none) = super::super::read_any(&copied).unwrap();
        assert!(none.is_none(), "the editor's copy was read as the game's");
        assert_eq!(bricks_by_grid(&super::super::prefab(&[], &again).unwrap().to_brz_vec().unwrap()), got);
    }

    /// A dense build the editor cut onto extra grids (worldfix58: a chunk
    /// of more bricks than the game reads goes in pieces, each on a frozen
    /// grid at the same place and turn as its own), on the world's grid
    /// and on a grid at an angle, pasted as the game would have it, with no
    /// forms in its description: the pieces of each grid are one form
    /// again, and the copy is cut the same and is brick for brick the same.
    #[test]
    fn a_build_cut_onto_extra_grids_is_pasted_as_its_forms_and_copied_back_the_same() {
        let asset = brickloft_core::bricks::find("PB_DefaultMicroBrick").unwrap();
        let block = |n: i32, colour: u8| -> Vec<brickloft_core::bricks::Brick> {
            (0..n * n * n).map(|i| brickloft_core::bricks::Brick { size: [1; 3], ..brickloft_core::bricks::Brick::new(asset, [2 * (i % n), 2 * (i / n % n), 2 * (i / n / n)], [colour, (i % 251) as u8, 3, 255]) }).collect()
        };
        let form = |bricks: Vec<brickloft_core::bricks::Brick>, grid: [f64; 4], grid_at: [f64; 3], on_grid: u32| {
            let spec = brickloft_core::spec::Spec { form: brickloft_core::spec::Form::Bricks, points: crate::state::usual_points(crate::state::Menu::Bricks, 0.0).0, bricks: std::sync::Arc::new(bricks), grid, grid_at, on_grid, ..brickloft_core::spec::Spec::default() };
            (spec, crate::paint::Paint::default(), [0; 3])
        };
        // (the grid at an angle well up and out from the world's bricks, so that the whole needs no shift to stand at the origin)
        let forms = vec![form(block(12, 1), crate::state::LEVEL, [0.0; 3], 0), form(block(10, 2), [0.0, 0.0, 0.38268343236508984, 0.9238795325112867], [300.0, 300.0, 300.0], 1)];
        let cut = super::super::prefab_within(&[], &forms, &[], 300, 0).unwrap();
        assert!(cut.grids.len() > 4, "nothing was cut: {} grids", cut.grids.len());
        let mut cut = cut;
        cut.meta.bundle.description = String::new();
        let bytes = cut.to_brz_vec().unwrap();
        let (pasted, said) = foreign(&bytes).unwrap();
        assert_eq!(said.forms, 2, "the pieces were not put back together: {said:?}");
        assert!(said.grids > 4);
        assert_eq!(pasted.iter().map(|f| f.0.bricks.len()).collect::<Vec<_>>(), vec![1728, 1000]);
        let again = super::super::prefab_within(&[], &pasted, &[], 300, 0).unwrap().to_brz_vec().unwrap();
        assert_eq!(bricks_by_grid(&again), bricks_by_grid(&bytes));
    }

    /// Two grids at one place and turn are one form only where no brick of
    /// one overlaps a brick of the other, box against box.
    #[test]
    fn bricks_overlap_only_where_their_boxes_do() {
        let asset = brickloft_core::bricks::find("PB_DefaultMicroBrick").unwrap();
        let at = |low: [i32; 3], size: [i32; 3]| brickloft_core::bricks::Brick { size, ..brickloft_core::bricks::Brick::new(asset, low, [0; 4]) };
        let big = [at([0, 0, 0], [40, 40, 1])];
        assert!(overlap(&big, &[at([78, 78, 0], [1, 1, 1])]), "a brick in the far corner of a big one");
        assert!(!overlap(&big, &[at([80, 0, 0], [1, 1, 1])]), "a brick against its side");
        assert!(!overlap(&big, &[at([0, 0, 2], [1, 1, 1])]), "a brick on top");
        assert!(overlap(&[at([-64, -64, -64], [1, 1, 1])], &[at([-65, -65, -65], [1, 1, 1])]), "across a block's edge below the origin");
    }
}
