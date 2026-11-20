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
    /// bricks on grids of their own (a vehicle, a frozen grid), not read
    pub other_grids: usize,
}

impl Pasted {
    /// The one message a paste gives: what was pasted and what was not.
    pub fn message(&self) -> String {
        let mut said = format!("Pasted {} brick{}.", self.bricks, if self.bricks == 1 { "" } else { "s" });
        if !self.left_out.is_empty() {
            let count: usize = self.left_out.iter().map(|l| l.1).sum();
            let mut names: Vec<String> = self.left_out.iter().take(12).map(|(name, n)| format!("{name} ({n})")).collect();
            if self.left_out.len() > 12 {
                names.push(format!("and {} more kinds", self.left_out.len() - 12));
            }
            said.push_str(&format!(" Left out {count} brick{} of {} kind{} the editor cannot draw: {}.", if count == 1 { "" } else { "s" }, self.left_out.len(), if self.left_out.len() == 1 { "" } else { "s" }, names.join(", ")));
        }
        if self.components > 0 {
            said.push_str(&format!(" {} brick{} lost a light or other component.", self.components, if self.components == 1 { "" } else { "s" }));
        }
        if self.other_grids > 0 {
            said.push_str(&format!(" {} brick{} on grids of their own were not read.", self.other_grids, if self.other_grids == 1 { "" } else { "s" }));
        }
        said
    }
}

/// The most bricks a paste reads.
const MOST: usize = placed::MOST_BRICKS;

/// A prefab made anywhere as one Bricks form on the world's grid: each
/// brick the editor can draw as it is, and the rest left out and named.
///
/// A brick's middle in the file is `low + ext - 1` units from its form's
/// place, `low` its low corner in units and `ext` its extent in cells (see
/// `Solver::place`), so its low corner is `pos - ext + 1`, exactly. A
/// placed brick stands on whole units, so every brick of the prefab goes
/// into the one form however it stands. (While placed bricks stood on
/// whole cells, a brick a unit off the others' cells went into a form of
/// its own, a unit off the first: up to eight forms, and the user's
/// Smaller Sunflowers came in as eight.) The whole is moved so that its
/// low corner is near the origin, by an even number of units, so that a
/// brick on its form's cells stays on them.
pub fn foreign(bytes: &[u8]) -> Result<(Vec<crate::state::Placed>, Pasted), String> {
    use brdb::{Brz, IntoReader};
    let file = Brz::read_slice(bytes).map_err(|e| format!("it is not a .brz file the editor can read ({e})"))?.into_reader();
    let data = file.read_global_data().map_err(|e| format!("its list of bricks cannot be read ({e})"))?;
    let mut outcome = Pasted::default();
    let mut left: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let mut bricks: Vec<placed::Brick> = Vec::new();
    let chunks = file.brick_chunk_index(1).map_err(|e| format!("its bricks cannot be read ({e})"))?;
    if chunks.iter().map(|c| c.num_bricks as usize).sum::<usize>() > MOST {
        return Err(format!("it holds more than {MOST} bricks, more than a paste reads"));
    }
    for chunk in chunks {
        let soa = file.brick_chunk_soa(1, chunk.index).map_err(|e| format!("its bricks cannot be read ({e})"))?;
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
            b.low = [0, 1, 2].map(|k| pos[k] - ext[k] + 1);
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
    // (bricks of grids other than the world's: vehicles, frozen grids; counted from their chunk indexes, not read)
    if let Ok(entities) = file.entity_chunk_index() {
        for chunk in entities {
            for entity in file.entity_chunk(chunk).unwrap_or_default() {
                if let Some(id) = entity.id {
                    outcome.other_grids += file.brick_chunk_index(id).map(|c| c.iter().map(|c| c.num_bricks as usize).sum()).unwrap_or(0);
                }
            }
        }
    }
    outcome.left_out = left.into_iter().collect();
    outcome.left_out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    if bricks.is_empty() {
        return Ok((Vec::new(), outcome));
    }
    // the low corner of the whole, in units, to the even unit at or below it: x and y to the origin, z to the floor
    let low = [0, 1, 2].map(|k| bricks.iter().map(|b| b.low[k]).min().unwrap_or(0).div_euclid(2) * 2);
    for b in &mut bricks {
        b.low = [0, 1, 2].map(|k| b.low[k] - low[k]);
    }
    let spec = brickloft_core::spec::Spec { form: brickloft_core::spec::Form::Bricks, points: crate::state::usual_points(crate::state::Menu::Bricks, 0.0).0, bricks: std::sync::Arc::new(bricks), ..brickloft_core::spec::Spec::default() };
    Ok((vec![(spec, crate::paint::Paint::default(), [0; 3])], outcome))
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
}
