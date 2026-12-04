//! The Bricks form: game bricks placed one at a time, each where it was put.
//!
//! Every other form is a description that a fitter turns into bricks. This
//! one is the bricks themselves: a list of [`Brick`]s, each one of the
//! game's assets at a size, a turn and a place, in a colour. The user asked
//! for a way to place single bricks in the editor (2026-11-18), "a placer
//! which brings up the brick icons in a grid, which you can drag on to the
//! scene", and for a pasted prefab to become one, edited brick by brick.
//!
//! # The rules
//!
//! - A Bricks form joins nothing by a smooth union and nothing joins it: a
//!   join cuts bricks against another form's solid, and these are the
//!   bricks someone chose.
//! - No two bricks on one grid overlap, in this form or another (the game
//!   refuses a brick whose box overlaps another's). Bricks on different
//!   grids may. The editor keeps to it on every placement, move, resize and
//!   turn; this module says whether two bricks overlap ([`Brick::overlaps`]).
//! - A brick is resized only as the game resizes its asset ([`Asset::sizes`]):
//!   a fixed (basic) brick not at all, a procedural one along the axes its
//!   generator allows, from its least size in its steps.
//! - A brick stands anywhere in units, half a cell apart, as the game places
//!   bricks; its size stays in whole cells. Placed bricks were held at whole
//!   cells, so a brick one microbrick wide could not be centred on one two
//!   wide, and the user asked for positions in units (2026-11-18). Fitted
//!   forms are not changed: their bricks and joins stay on whole cells.
//!
//! # The assets
//!
//! [`CATALOGUE`] is every brick the editor can draw: the nine microbrick
//! shapes, the pole, round and octagonal bricks and rounded microbricks of
//! [`crate::special`], the dining plates and thin lattice of
//! [`crate::plates`], the studded brick, ramp and ramp corner of
//! [`crate::studded`], and bricks whose shape is a box (the game's tiles
//! and a few basic bricks of box shape), which are drawn as boxes of their
//! size. More are added here as the renderer learns them.
//!
//! The size rules of the procedural assets are the game's own: every
//! microbrick shape takes any size from 1 to [`MOST`] along each of its
//! three axes in steps of 1, the slope of a wedge included; the pole
//! likewise, its two widths apart; the rounded half from 1, 2, 1. The
//! game's tiles say nothing of their own and take its usual rule for a
//! brick, which was not to hand: a stud (5) across and a plate (2) up,
//! from one stud by one plate, the rule the game's brick states for
//! itself. The square and round plates and the thin lattice the user
//! placed (2026-11-18) are "resized in 4 directions": across both ways,
//! never in thickness; their steps were not to hand either and are taken
//! as a stud. Those are inferred, each one entry of [`CATALOGUE`] to
//! change.
//!
//! The game's studded brick (`PB_DefaultBrick`) was left out at first, the
//! user then wanting every pattern of microbricks (2026-11-18). The user
//! asked for it on 2026-11-20, for pasting prefabs built of plates and for
//! placing ("1 stud is 2 microbricks tall and 5 wide"), and with it the
//! ramp and its inner corner. Its rule is the game's own, which the
//! game's generator states: a stud (5) across and a plate (2) up, from a
//! 1x1 plate; a ramp from two studs long and one wide, a corner from two
//! studs each way. The studded cube is still not here, and a paste lists
//! it as missing.
//!
//! # Saved
//!
//! In a save and on the clipboard a Bricks form's bricks are one line, see
//! [`text`]: the assets the form uses, named once, then each brick by the
//! number of its asset. A brick takes about 30 characters.

use crate::shapes::{transform_mask, CellBrick, Kind, Special, CUBE, ORIENT};
use crate::special::Piece;

/// The largest size along any axis, in cells: the game's longest brick,
/// 4000 microbricks, which the user tried in the game.
pub const MOST: i32 = 4000;

/// What a brick looks like, and so how it is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// one of the nine microbrick shapes, a corner mask
    Micro(Kind),
    /// a pole, round or octagonal brick or rounded microbrick
    Special(Piece),
    /// a box: drawn as a cube of its size
    Box,
}

/// The sizes an asset may be, in cells along its own x, y and z.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sizes {
    /// a basic brick: one size, the game's
    Fixed([i32; 3]),
    /// a procedural brick: from `least` to [`MOST`], in `step`s from
    /// `least`; a step of 0 is an axis it is not resized along
    Free { least: [i32; 3], step: [i32; 3] },
}

/// One brick of the game the editor can draw.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Asset {
    /// the game's name for it
    pub name: &'static str,
    /// what the palette calls it
    pub label: &'static str,
    pub shape: Shape,
    pub sizes: Sizes,
    /// The size it is placed at from the palette: its own for a basic
    /// brick, and for a procedural one a small size that shows its shape.
    pub usual: [i32; 3],
}

const fn micro(name: &'static str, label: &'static str, kind: Kind) -> Asset {
    Asset { name, label, shape: Shape::Micro(kind), sizes: Sizes::Free { least: [1, 1, 1], step: [1, 1, 1] }, usual: [2, 2, 2] }
}

const fn fixed(name: &'static str, label: &'static str, shape: Shape, size: [i32; 3]) -> Asset {
    Asset { name, label, shape, sizes: Sizes::Fixed(size), usual: size }
}

const fn free(name: &'static str, label: &'static str, shape: Shape, least: [i32; 3], step: [i32; 3], usual: [i32; 3]) -> Asset {
    Asset { name, label, shape, sizes: Sizes::Free { least, step }, usual }
}

/// Every brick the editor can draw, in the palette's order. A save names
/// them, so an entry may be added anywhere, and renamed never.
pub const CATALOGUE: [Asset; 39] = [
    micro("PB_DefaultMicroBrick", "Microbrick", Kind::Cube),
    micro("PB_DefaultMicroWedge", "Micro wedge", Kind::Ramp),
    micro("PB_DefaultMicroWedgeCorner", "Micro wedge corner", Kind::Hip),
    micro("PB_DefaultMicroWedgeInnerCorner", "Micro wedge inner corner", Kind::Inner),
    micro("PB_DefaultMicroWedgeOuterCorner", "Micro wedge outer corner", Kind::Cut),
    micro("PB_DefaultMicroWedgeTriangleCorner", "Micro wedge triangle corner", Kind::Tet),
    micro("PB_DefaultMicroWedgeHalfOuterCorner", "Micro wedge half outer corner", Kind::HalfOuter),
    micro("PB_DefaultMicroWedgeHalfInnerCorner", "Micro wedge half inner corner", Kind::HalfInner),
    micro("PB_DefaultMicroWedgeHalfInnerCornerInverted", "Micro wedge half inner corner, inverted", Kind::HalfInnerInv),
    // the pole's two widths are apart: the game's generator locks no axis to another
    free("PB_DefaultPole", "Pole", Shape::Special(Piece::Pole), [1, 1, 1], [1, 1, 1], [2, 2, 6]),
    free("PB_DefaultMicroRoundHalf", "Rounded half microbrick", Shape::Special(Piece::RoundHalf), [1, 2, 1], [1, 1, 1], [2, 4, 2]),
    free("PB_DefaultMicroRoundCorner", "Rounded corner microbrick", Shape::Special(Piece::RoundCorner), [1, 1, 1], [1, 1, 1], [2, 2, 2]),
    fixed("B_1x1_Round", "1x1 round brick", Shape::Special(Piece::Round), [5, 5, 6]),
    fixed("B_1x1F_Round", "1x1 round plate", Shape::Special(Piece::RoundPlate), [5, 5, 2]),
    fixed("B_2x2_Round", "2x2 round brick", Shape::Special(Piece::RoundWide), [10, 10, 6]),
    fixed("B_2x2F_Round", "2x2 round plate", Shape::Special(Piece::RoundWide), [10, 10, 2]),
    fixed("B_1x_Octo", "1x octagonal brick", Shape::Special(Piece::Octo), [5, 5, 5]),
    fixed("B_2x_Octo", "2x octagonal brick", Shape::Special(Piece::Octo), [10, 10, 10]),
    fixed("B_1x1F_Octo", "1x1 octagonal plate", Shape::Special(Piece::Octo), [5, 5, 2]),
    fixed("B_2x2F_Octo", "2x2 octagonal plate", Shape::Special(Piece::Octo), [10, 10, 2]),
    fixed("B_1x_Octo_90Deg", "1x octagonal elbow", Shape::Special(Piece::Elbow), [5, 5, 5]),
    fixed("B_2x_Octo_90Deg", "2x octagonal elbow", Shape::Special(Piece::Elbow), [10, 10, 10]),
    fixed("B_1x_Octo_T", "1x octagonal T", Shape::Special(Piece::Tee), [5, 5, 5]),
    fixed("B_2x_Octo_T", "2x octagonal T", Shape::Special(Piece::Tee), [10, 10, 10]),
    fixed("B_2x2F_Octo_Converter_Inv", "2x2 octagon to square", Shape::Special(Piece::Converter), [10, 10, 2]),
    // (resized across both ways only, a stud at a time: see the module's notes)
    // (drawn as the game composes them from parts: see `plates`)
    free("BP_SquarePlate", "Square plate", Shape::Special(Piece::DishSquare), [5, 5, 2], [5, 5, 0], [10, 10, 2]),
    free("BP_RoundPlate", "Round plate", Shape::Special(Piece::DishRound), [5, 5, 2], [5, 5, 0], [10, 10, 2]),
    free("BP_LatticeThin", "Thin lattice", Shape::Special(Piece::Lattice), [5, 5, 1], [5, 5, 0], [10, 10, 1]),
    // (the game's tiles take its usual steps: see the module's notes)
    free("PB_DefaultTile", "Tile", Shape::Box, [5, 5, 2], [5, 5, 2], [5, 5, 2]),
    free("PB_DefaultSmoothTile", "Smooth tile", Shape::Box, [5, 5, 2], [5, 5, 2], [5, 5, 2]),
    // (studs on top, inlets under; drawn as marks, see `studded`; the palette offers it as a 1x1 plate and a 1x1 brick)
    free("PB_DefaultBrick", "Studded plate", Shape::Special(Piece::Studded), [5, 5, 2], [5, 5, 2], [5, 5, 2]),
    free("PB_DefaultRamp", "Ramp", Shape::Special(Piece::Ramp), [10, 5, 2], [5, 5, 2], [10, 5, 2]),
    free("PB_DefaultRampInnerCorner", "Ramp inner corner", Shape::Special(Piece::RampCorner), [10, 10, 2], [5, 5, 2], [10, 10, 2]),
    fixed("B_1x1_Brick_Side", "1x1 brick, stud on the side", Shape::Box, [5, 5, 6]),
    fixed("B_1x4_Brick_Side", "1x4 brick, studs on the side", Shape::Box, [20, 5, 6]),
    fixed("B_1x2f_Plate_Center", "1x2 plate, one stud", Shape::Box, [10, 5, 2]),
    fixed("B_1x2f_Plate_Center_Inv", "1x2 plate, one stud under", Shape::Box, [10, 5, 2]),
    fixed("B_2x2f_Plate_Center", "2x2 plate, one stud", Shape::Box, [10, 10, 2]),
    fixed("B_2x2f_Plate_Center_Inv", "2x2 plate, one stud under", Shape::Box, [10, 10, 2]),
];

/// The number in [`CATALOGUE`] of the asset called `name`.
pub fn find(name: &str) -> Option<u16> {
    CATALOGUE.iter().position(|a| a.name == name).map(|n| n as u16)
}

/// The asset a microbrick shape is written as.
pub fn micro_asset(kind: Kind) -> &'static Asset {
    CATALOGUE.iter().find(|a| a.shape == Shape::Micro(kind)).expect("every shape is in the catalogue")
}

/// Why a size is not one the game makes of an asset.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SizeError {
    /// a basic brick, which has one size
    Fixed { name: &'static str, size: [i32; 3] },
    /// a size other than its one along an axis it is not resized along
    Kept { name: &'static str, axis: usize, size: i32 },
    /// below the least along an axis of its own
    Small { name: &'static str, axis: usize, least: i32 },
    /// beyond [`MOST`]
    Large { name: &'static str, axis: usize },
    /// not a whole number of steps from the least
    OffStep { name: &'static str, axis: usize, least: i32, step: i32 },
}

impl std::fmt::Display for SizeError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let axis = |a: usize| ["x", "y", "z"][a.min(2)];
        match *self {
            SizeError::Fixed { name, size } => write!(f, "{name} is a basic brick of one size, {}x{}x{}, and cannot be resized", size[0], size[1], size[2]),
            SizeError::Kept { name, axis: a, size } => write!(f, "{name} is always {size} along its own {} and is not resized along it", axis(a)),
            SizeError::Small { name, axis: a, least } => write!(f, "{name} is at least {least} along its own {}", axis(a)),
            SizeError::Large { name, axis: a } => write!(f, "{name} is at most {MOST} along its own {}", axis(a)),
            SizeError::OffStep { name, axis: a, least, step } => write!(f, "{name} is {least} along its own {}, or more by steps of {step}", axis(a)),
        }
    }
}

impl Asset {
    /// Whether the game makes it at `size` (in its own frame), and if not why.
    pub fn check(&self, size: [i32; 3]) -> Result<(), SizeError> {
        match self.sizes {
            Sizes::Fixed(own) if own == size => Ok(()),
            Sizes::Fixed(own) => Err(SizeError::Fixed { name: self.name, size: own }),
            Sizes::Free { least, step } => {
                for axis in 0..3 {
                    if size[axis] < least[axis] {
                        return Err(SizeError::Small { name: self.name, axis, least: least[axis] });
                    }
                    if size[axis] > MOST {
                        return Err(SizeError::Large { name: self.name, axis });
                    }
                    if step[axis] == 0 && size[axis] != least[axis] {
                        return Err(SizeError::Kept { name: self.name, axis, size: least[axis] });
                    }
                    if step[axis] != 0 && (size[axis] - least[axis]) % step[axis] != 0 {
                        return Err(SizeError::OffStep { name: self.name, axis, least: least[axis], step: step[axis] });
                    }
                }
                Ok(())
            }
        }
    }

    /// The step it is resized by along its own `axis`; `None` if it is not
    /// resized along it at all.
    pub fn step(&self, axis: usize) -> Option<i32> {
        match self.sizes {
            Sizes::Fixed(_) => None,
            Sizes::Free { step, .. } => Some(step[axis.min(2)]).filter(|s| *s > 0),
        }
    }

    /// Whether it is a basic brick of one size.
    pub fn fixed(&self) -> bool {
        matches!(self.sizes, Sizes::Fixed(_))
    }
}

/// What a brick is made of, beyond its colour. Glass is not here: a colour
/// less than opaque is the game's glass (see `glass::intensity`), so a
/// pasted pane comes in as a colour with alpha and goes out as glass again.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
#[repr(u8)]
pub enum Material {
    #[default]
    Plastic,
    Metallic,
    Glow,
    Translucent,
    Hologram,
}

/// Each material, the game's name for it and the word a save gives it.
pub const MATERIALS: [(Material, &str, &str); 5] = [
    (Material::Plastic, "BMC_Plastic", "plastic"),
    (Material::Metallic, "BMC_Metallic", "metallic"),
    (Material::Glow, "BMC_Glow", "glow"),
    (Material::Translucent, "BMC_TranslucentPlastic", "translucent"),
    (Material::Hologram, "BMC_Hologram", "hologram"),
];

/// The intensity a brick's material has if nothing says otherwise.
pub const USUAL_INTENSITY: u8 = 5;

/// The flags of a brick that stops everything and is seen: what the game
/// gives a brick placed by hand. Bits: player, weapon, interaction, tool,
/// physics, and the sixth set for a brick that is not seen.
pub const SOLID: u8 = 0b01_1111;
pub const HIDDEN: u8 = 0b10_0000;

/// One brick of a Bricks form.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Brick {
    /// its number in [`CATALOGUE`]
    pub asset: u16,
    /// which of the game's 24 orientations it is turned to (`shapes::ORIENT`)
    pub orientation: u8,
    /// its size in its own frame, in cells: the game's half-extents
    pub size: [i32; 3],
    /// The low corner of its box, in units of the form: half cells, two to
    /// a microbrick, the game's own step for where a brick stands. Its size
    /// is in cells, as the game resizes it.
    pub low: [i32; 3],
    /// red, green, blue and alpha; an alpha below 255 is the game's glass
    pub colour: [u8; 4],
    pub material: Material,
    pub intensity: u8,
    /// what it stops, and whether it is seen (see [`SOLID`])
    pub flags: u8,
}

impl Brick {
    /// A brick of `asset` at its usual size, upright, with its low corner at
    /// `low` (units).
    pub fn new(asset: u16, low: [i32; 3], colour: [u8; 4]) -> Brick {
        let usual = CATALOGUE.get(asset as usize).map_or([1; 3], |a| a.usual);
        Brick { asset, orientation: crate::shapes::UPRIGHT, size: usual, low, colour, material: Material::Plastic, intensity: USUAL_INTENSITY, flags: SOLID }
    }

    pub fn asset(&self) -> &'static Asset {
        &CATALOGUE[(self.asset as usize).min(CATALOGUE.len() - 1)]
    }

    /// Its size along the world's x, y and z: its own size turned.
    pub fn ext(&self) -> [i32; 3] {
        let perm = ORIENT[self.orientation as usize % 24].perm;
        [0, 1, 2].map(|i| self.size[perm[i] as usize])
    }

    /// The world axis its own `axis` lies along.
    pub fn world_axis(&self, axis: usize) -> usize {
        let perm = ORIENT[self.orientation as usize % 24].perm;
        (0..3).find(|&i| perm[i] as usize == axis).unwrap_or(axis)
    }

    /// One past its high corner, in units.
    pub fn high(&self) -> [i32; 3] {
        let ext = self.ext();
        [0, 1, 2].map(|i| self.low[i] + 2 * ext[i])
    }

    /// Along each axis, how many units (0 or 1) it stands past the cell its
    /// low corner is in: what [`Brick::cell`] leaves out.
    pub fn odd(&self) -> [i32; 3] {
        self.low.map(|u| u.rem_euclid(2))
    }

    /// As the rest of the editor has a brick: its box and how it is drawn,
    /// on whole cells, as every fitted brick is. A brick that stands a unit
    /// off the cells along an axis ([`Brick::odd`]) is given the cell
    /// below, and whatever draws it or tests it against others adds that
    /// unit back.
    pub fn cell(&self) -> CellBrick {
        let (min, ext) = (self.low.map(|u| u.div_euclid(2)), self.ext());
        match self.asset().shape {
            Shape::Micro(kind) => CellBrick { mask: transform_mask(crate::orient::Models::default().local_mask[kind as usize], self.orientation as usize % 24), special: Special::NONE, min, ext },
            Shape::Special(piece) => CellBrick { mask: CUBE, special: Special::new(piece, self.orientation), min, ext },
            Shape::Box => CellBrick { mask: CUBE, special: Special::NONE, min, ext },
        }
    }

    /// Whether the two boxes share any room, compared in units. Touching
    /// faces do not.
    pub fn overlaps(&self, other: &Brick) -> bool {
        boxes_meet((self.low, self.high()), (other.low, other.high()))
    }

    /// The brick turned by orientation `turn` about the point `about`, in
    /// units. Its middle is on a whole unit (its extent in units is even),
    /// so the turned box lands on whole units about any whole unit.
    pub fn turned(&self, turn: u8, about: [i32; 3]) -> Brick {
        let t = ORIENT[turn as usize % 24];
        let ext = self.ext();
        let middle = [0, 1, 2].map(|i| self.low[i] + ext[i]);
        let from = [0, 1, 2].map(|i| middle[i] - about[i]);
        let to = [0, 1, 2].map(|i| about[i] + if t.neg >> i & 1 == 1 { -from[t.perm[i] as usize] } else { from[t.perm[i] as usize] });
        let orientation = crate::shapes::compose(self.orientation, turn);
        let turned = Brick { orientation, ..*self };
        let ext = turned.ext();
        Brick { low: [0, 1, 2].map(|i| to[i] - ext[i]), ..turned }
    }
}

/// Whether two boxes, each a low corner and one past its high corner,
/// share any room.
pub fn boxes_meet((a_lo, a_hi): ([i32; 3], [i32; 3]), (b_lo, b_hi): ([i32; 3], [i32; 3])) -> bool {
    (0..3).all(|k| a_lo[k] < b_hi[k] && b_lo[k] < a_hi[k])
}

/// The first two bricks of `bricks` that overlap, if any. Sorted along x
/// first and swept, so that a pasted prefab of thousands is checked in
/// about the time it takes to sort it: every pair would be millions of
/// tests. https://en.wikipedia.org/wiki/Sweep_and_prune
pub fn first_overlap(bricks: &[Brick]) -> Option<(usize, usize)> {
    let mut order: Vec<usize> = (0..bricks.len()).collect();
    order.sort_by_key(|&n| bricks[n].low[0]);
    for (k, &a) in order.iter().enumerate() {
        let end = bricks[a].high()[0];
        for &b in order[k + 1..].iter().take_while(|&&b| bricks[b].low[0] < end) {
            if bricks[a].overlaps(&bricks[b]) {
                return Some((a.min(b), a.max(b)));
            }
        }
    }
    None
}

/// The bricks of a Bricks form as the rest of the editor builds with them,
/// in the same order, each on the cell its low corner is in (see
/// [`Brick::cell`]).
pub fn cells(bricks: &[Brick]) -> Vec<CellBrick> {
    bricks.iter().map(Brick::cell).collect()
}

/// The bricks as a save writes them: the assets used, then `|`, then each
/// brick, `; ` apart. A brick is the number of its asset in that list, its
/// orientation, its low corner in units, its size in its own frame (left out for a
/// basic brick, which has one) and its colour as hex (`rrggbb`, with `aa`
/// after if it is less than opaque); then, only where they are not the
/// usual, its material and intensity (`metallic/10`) and its flags (`f`
/// and two hex digits). For example
/// `PB_DefaultMicroBrick B_1x1_Round | 0 16 3,0,-2 2,2,1 d6d0c4; 1 16 5,0,-2 ff0000 glow/10`.
pub fn text(bricks: &[Brick]) -> String {
    let mut used: Vec<u16> = Vec::new();
    for b in bricks {
        if !used.contains(&b.asset) {
            used.push(b.asset);
        }
    }
    let mut out = used.iter().map(|&a| CATALOGUE[a as usize].name).collect::<Vec<_>>().join(" ");
    out.push_str(" |");
    for (n, b) in bricks.iter().enumerate() {
        use std::fmt::Write;
        let [r, g, bl, a] = b.colour;
        let at = used.iter().position(|&u| u == b.asset).unwrap_or(0);
        write!(out, "{} {at} {} {},{},{}", if n == 0 { "" } else { ";" }, b.orientation, b.low[0], b.low[1], b.low[2]).unwrap();
        if !b.asset().fixed() {
            write!(out, " {},{},{}", b.size[0], b.size[1], b.size[2]).unwrap();
        }
        write!(out, " {r:02x}{g:02x}{bl:02x}").unwrap();
        if a != 255 {
            write!(out, "{a:02x}").unwrap();
        }
        if (b.material, b.intensity) != (Material::Plastic, USUAL_INTENSITY) {
            let word = MATERIALS.iter().find(|m| m.0 == b.material).map_or("plastic", |m| m.2);
            write!(out, " {word}/{}", b.intensity).unwrap();
        }
        if b.flags != SOLID {
            write!(out, " f{:02x}", b.flags).unwrap();
        }
    }
    out
}

/// The most bricks one form may hold: a prefab of a million bricks is the
/// largest a paste reads (docs/plan/furniture.md Part 7), and a save may be
/// anyone's.
pub const MOST_BRICKS: usize = 1_000_000;

/// The reverse of [`text`]. Says what is wrong with the first brick that
/// cannot be read, by its number from 1.
pub fn read(text: &str) -> Result<Vec<Brick>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let (names, rest) = text.split_once('|').ok_or("the list of assets is not followed by `|`")?;
    let used: Vec<u16> = names.split_whitespace().map(|n| find(n).ok_or_else(|| format!("{n} is not a brick this editor can draw"))).collect::<Result<_, _>>()?;
    let mut bricks = Vec::new();
    for (n, item) in rest.split(';').map(str::trim).filter(|i| !i.is_empty()).enumerate() {
        if n >= MOST_BRICKS {
            return Err(format!("more than {MOST_BRICKS} bricks"));
        }
        let wrong = |why: &str| format!("brick {}, `{item}`: {why}", n + 1);
        let mut words = item.split_whitespace();
        let mut next = |what: &str| words.next().ok_or_else(|| wrong(&format!("no {what}")));
        let asset = *used.get(next("asset")?.parse::<usize>().map_err(|_| wrong("its asset is not a number"))?).ok_or_else(|| wrong("its asset is not in the list"))?;
        let orientation: u8 = next("orientation")?.parse().ok().filter(|o| *o < 24).ok_or_else(|| wrong("its orientation is not 0 to 23"))?;
        let three = |w: &str| -> Option<[i32; 3]> { <[i32; 3]>::try_from(w.split(',').map(|v| v.parse::<i32>().ok()).collect::<Option<Vec<_>>>()?).ok() };
        let low = three(next("place")?).ok_or_else(|| wrong("its place is not three whole numbers"))?;
        let entry = &CATALOGUE[asset as usize];
        let size = match entry.sizes {
            Sizes::Fixed(size) => size,
            Sizes::Free { .. } => three(next("size")?).filter(|s| s.iter().all(|v| (1..=MOST).contains(v))).ok_or_else(|| wrong(&format!("its size is not three whole numbers from 1 to {MOST}")))?,
        };
        // (a million cells, in units)
        if low.iter().any(|v| v.abs() > 2_000_000) {
            return Err(wrong("it is too far away"));
        }
        let hex = next("colour")?;
        let byte = |k: usize| hex.get(2 * k..2 * k + 2).and_then(|h| u8::from_str_radix(h, 16).ok());
        let colour = match hex.len() {
            6 => [byte(0), byte(1), byte(2), Some(255)],
            8 => [byte(0), byte(1), byte(2), byte(3)],
            _ => [None; 4],
        };
        let colour = colour.iter().copied().collect::<Option<Vec<u8>>>().and_then(|c| <[u8; 4]>::try_from(c).ok()).ok_or_else(|| wrong("its colour is not six or eight hex digits"))?;
        let mut brick = Brick { asset, orientation, size, low, colour, material: Material::Plastic, intensity: USUAL_INTENSITY, flags: SOLID };
        for word in words {
            if let Some(flags) = word.strip_prefix('f') {
                brick.flags = u8::from_str_radix(flags, 16).ok().filter(|f| *f < 64).ok_or_else(|| wrong("its flags are not two hex digits"))?;
            } else if let Some((material, intensity)) = word.split_once('/') {
                brick.material = MATERIALS.iter().find(|m| m.2 == material).ok_or_else(|| wrong(&format!("{material} is not a material")))?.0;
                brick.intensity = intensity.parse().ok().filter(|i| *i <= 10).ok_or_else(|| wrong("its intensity is not 0 to 10"))?;
            } else {
                return Err(wrong(&format!("`{word}` is not a material or flags")));
            }
        }
        bricks.push(brick);
    }
    Ok(bricks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shapes::{quarter, UPRIGHT};

    #[test]
    fn every_asset_is_named_once_and_its_usual_size_is_one_it_may_be() {
        for (n, a) in CATALOGUE.iter().enumerate() {
            assert_eq!(find(a.name), Some(n as u16));
            assert_eq!(a.check(a.usual), Ok(()), "{}", a.name);
        }
        // the special bricks are those `special` writes, by name and size
        for s in crate::special::ASSETS {
            let a = &CATALOGUE[find(s.name).unwrap() as usize];
            assert_eq!(a.shape, Shape::Special(s.piece));
            assert_eq!(s.size.map(Sizes::Fixed), a.fixed().then_some(a.sizes), "{}", s.name);
        }
        for kind in crate::shapes::KINDS {
            assert_eq!(micro_asset(kind).shape, Shape::Micro(kind));
        }
    }

    /// The game's rules for each kind of asset: a basic brick is not
    /// resized; a wedge is resized along all three axes, its slope too; the
    /// rounded half is two across at least; the studded cube goes by fives.
    #[test]
    fn illegal_sizes_are_refused_by_asset() {
        let of = |name| &CATALOGUE[find(name).unwrap() as usize];
        assert!(matches!(of("B_1x1_Round").check([5, 5, 7]), Err(SizeError::Fixed { .. })));
        assert_eq!(of("B_1x1_Round").step(2), None);
        assert_eq!(of("PB_DefaultMicroWedge").check([1, 7, 30]), Ok(()));
        assert!(matches!(of("PB_DefaultMicroWedge").check([0, 1, 1]), Err(SizeError::Small { axis: 0, .. })));
        assert!(matches!(of("PB_DefaultMicroWedge").check([1, 1, MOST + 1]), Err(SizeError::Large { axis: 2, .. })));
        assert!(matches!(of("PB_DefaultMicroRoundHalf").check([3, 1, 3]), Err(SizeError::Small { axis: 1, least: 2, .. })));
        assert_eq!(of("PB_DefaultPole").check([1, 3, 40]), Ok(()));
        assert!(matches!(of("PB_DefaultTile").check([5, 5, 3]), Err(SizeError::OffStep { axis: 2, step: 2, .. })));
        assert_eq!(of("PB_DefaultTile").check([10, 5, 6]), Ok(()));
        // the plates and the lattice across both ways, never in thickness
        assert_eq!(of("BP_RoundPlate").check([15, 10, 2]), Ok(()));
        assert!(of("BP_LatticeThin").check([10, 10, 2]).is_err() && of("BP_SquarePlate").step(2).is_none() && of("BP_SquarePlate").step(0) == Some(5));
        // the studded brick, ramp and corner in studs across and plates up, from the least the game makes
        assert_eq!(of("PB_DefaultBrick").check([15, 40, 6]), Ok(()));
        assert!(matches!(of("PB_DefaultBrick").check([5, 5, 3]), Err(SizeError::OffStep { axis: 2, step: 2, .. })) && matches!(of("PB_DefaultBrick").check([7, 5, 2]), Err(SizeError::OffStep { axis: 0, step: 5, .. })));
        assert!(matches!(of("PB_DefaultRamp").check([5, 5, 2]), Err(SizeError::Small { axis: 0, least: 10, .. })) && of("PB_DefaultRamp").check([25, 5, 8]) == Ok(()));
        assert!(matches!(of("PB_DefaultRampInnerCorner").check([10, 5, 2]), Err(SizeError::Small { axis: 1, least: 10, .. })) && of("PB_DefaultRampInnerCorner").check([15, 20, 4]) == Ok(()));
        assert!(find("PB_DefaultStudded").is_none());
    }

    /// Compared in units: a microbrick cube 2 cells (4 units) wide meets one
    /// a unit or three units along, and not one four units along, which it
    /// touches. A brick a unit off another's cells is held exactly, and
    /// drawn on the cell below with the unit left over.
    #[test]
    fn touching_bricks_do_not_overlap_and_sharing_room_does() {
        let a = Brick::new(0, [0, 0, 0], [255; 4]);
        let beside = Brick { low: [4, 0, 0], ..a };
        let into = Brick { low: [1, 1, 1], ..a };
        let half_into = Brick { low: [3, 0, 0], ..a };
        assert!(!a.overlaps(&beside) && a.overlaps(&into) && into.overlaps(&a) && a.overlaps(&half_into) && half_into.overlaps(&beside));
        let all = [a, beside, Brick { low: [0, 10, 0], ..a }, into];
        assert_eq!(first_overlap(&all), Some((0, 3)));
        assert_eq!(first_overlap(&all[..3]), None);
        assert_eq!(first_overlap(&[a, Brick { low: [4, 1, 0], ..a }, half_into]), Some((0, 2)));
        assert_eq!((half_into.cell().min, half_into.odd(), half_into.high()), ([1, 0, 0], [1, 0, 0], [7, 4, 4]));
        assert_eq!((Brick { low: [-1, 0, 0], ..a }.cell().min, Brick { low: [-1, 0, 0], ..a }.odd()), ([-1, 0, 0], [1, 0, 0]));
    }

    /// A brick turned a quarter turn four times about any axis is where it
    /// started, its box is the turned box, and a microbrick's mask is the
    /// mask turned.
    #[test]
    fn a_turned_brick_is_its_box_turned() {
        let wedge = Brick { size: [1, 2, 3], ..Brick::new(1, [4, -2, 7], [255; 4]) };
        for axis in 0..3 {
            let about = [8, -4, 14];
            let mut b = wedge;
            for _ in 0..4 {
                let was = b;
                b = b.turned(quarter(axis), about);
                let mut ext = was.ext();
                ext.swap((axis + 1) % 3, (axis + 2) % 3);
                assert_eq!(b.ext(), ext);
                assert_eq!(b.cell().mask, crate::shapes::transform_mask(was.cell().mask, quarter(axis) as usize));
            }
            assert_eq!(b, wedge, "about {axis}");
        }
        assert_eq!(wedge.orientation, UPRIGHT);
    }

    #[test]
    fn the_text_is_read_back_as_written() {
        let bricks = vec![
            Brick { size: [3, 1, 2], ..Brick::new(1, [3, 0, -2], [214, 208, 196, 255]) },
            Brick { orientation: 3, ..Brick::new(find("B_1x1_Round").unwrap(), [5, 0, -2], [255, 0, 0, 51]) },
            Brick { material: Material::Glow, intensity: 10, flags: SOLID & !1, ..Brick::new(find("PB_DefaultPole").unwrap(), [-9, 1, 0], [1, 2, 3, 255]) },
        ];
        let written = text(&bricks);
        assert!(written.starts_with("PB_DefaultMicroWedge B_1x1_Round PB_DefaultPole |"), "{written}");
        assert!(written.contains("ff000033") && written.contains("glow/10 f1e"), "{written}");
        assert_eq!(read(&written).unwrap(), bricks);
        assert_eq!(read("").unwrap(), Vec::new());
        for bad in ["PB_Nothing | 0 16 0,0,0 1,1,1 ffffff", "PB_DefaultMicroBrick | 0 24 0,0,0 1,1,1 ffffff", "PB_DefaultMicroBrick | 0 16 0,0,0 0,1,1 ffffff", "PB_DefaultMicroBrick | 0 16 0,0 1,1,1 ffffff", "PB_DefaultMicroBrick | 1 16 0,0,0 1,1,1 ffffff", "PB_DefaultMicroBrick | 0 16 0,0,0 1,1,1 fffff", "PB_DefaultMicroBrick | 0 16 0,0,0 1,1,1 ffffff gold/3"] {
            assert!(read(bad).is_err(), "{bad}");
        }
    }
}
