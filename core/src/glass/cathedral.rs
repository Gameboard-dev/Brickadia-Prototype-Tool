//! The Cathedral subject: a great rose window's tracery, drawn by rule
//! (the user, 2026-11-23: "the clover-shapes around the rim, the central
//! shapes and the inner outline of the larger circular main window in a
//! Cathedral. This is a consistent outline"; the reference is a rose over
//! lancets, in brickloft-notes, never the repo).
//!
//! Three layers, each from the one before:
//!
//! 1. **A grammar** ([`Design`]): the seed chooses the rose's structure,
//!    not its noise: the spokes (8 to 24), the central medallion (a foil,
//!    a rosette of petals or a crown of roundels), wheel or petal lights, their heads
//!    (round, pointed, trefoil, or twin lights with a roundel over them),
//!    a second ring (lights doubled, or roundels), what fills the
//!    spandrels (stone, glass or a roundel), the rim's band (roundels
//!    touching, a chain of large and small roundels, or an arcade of small lights)
//!    and the foil in its roundels (none, or 3 to 6 lobes). Any two
//!    designs of a block of 16 seeds differ in at least two of these
//!    eight choices: a seed that would not is drawn again.
//! 2. **A plan at a size** ([`plan`]): the rings' radii in cells, from the
//!    rim inwards, and what of the design has room. Lead and stone are a
//!    cell each, so the glass leads; a piece of glass needs
//!    [`LEAST_OPENING`] cells across and a figure in it [`LEAST_FIGURE`]
//!    to come out of the bricks as its shape. A part with less room is left out, finest first (foils, then
//!    the roundels in spandrels, the twin lights, the doubled lights, the
//!    second ring, half the spokes), never drawn smaller; the plan lists
//!    what it left out, `glass::detail_more` lists it for a tooltip, and
//!    `glass::detail_note` says which control to set to what to have it all.
//! 3. **The drawing** ([`draw`]): every cell is given its piece from the
//!    tracery's distances ([`super::tracery`]), each ring folded into one
//!    copy so that the whole is exactly symmetric. Pieces in one symmetry
//!    orbit share a colour group (two in turn round a ring where the
//!    design alternates), so the colours are symmetric too and the
//!    period's shares are kept by `palette::colour_groups`; groups across
//!    a stone or a lead from each other are kept apart. Every opening is a
//!    rounded or pointed shape (the user, 2026-11-23: "The whole pattern
//!    should use rounded forms even in the middle"): a light nests a
//!    roundel in its head over a smaller lancet as it grows, glazed with a
//!    mosaic of roundels and curved diamonds ([`Nest`], [`mosaic`]), and
//!    nothing is cut across in rows. The same distances
//!    give the lead's own layer its smooth outline (`Picture::ridge`),
//!    laid in ramps and wedges in front of the glass.
//!
//! On a tall arched window (see [`Window`]) the window is recursive
//! Gothic tracery ([`Tracery`]): the arch split in two and again, a
//! roundel over each two, the rose in the first, lancets the last, each
//! lancet's interior a [`Slot`] a picture may fill; or the rose alone on
//! glazed ground. A thick window's stone is wider by its orders (see
//! `Canvas::orders`), laid stepping back to the glass.

use std::f64::consts::{PI, TAU};

use super::palette::Group;
use super::stained::{mix, Canvas, Drawn, Outline, Place, BLUE, DEEP, EMERALD, GOLD, OUTSIDE, PALE, RUBY, STONE, VIOLET};
use super::tracery::{between_spokes, disc, fold, foil, gap, lobe, springing, vesica, Folded};
use glam::DVec2;

pub use super::tracery::Head;

/// What a filled arch's cathedral window is, below its rose: the user
/// (2026-11-22) wanted cathedral windows as types on the filled Arch, and
/// not a form of their own. A round window or a box's face is a rose
/// alone, whatever this says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    /// Recursive Gothic tracery: the arch split into two arches and again,
    /// a roundel over each two, the rose in the first, pointed lancets the
    /// last, no transom (the user's reference of a real Gothic window).
    Lancets,
    /// The rose alone, as large as the face has room for, on glazed ground.
    Rose,
}

/// The save words of the window types.
pub const WINDOWS: [(Window, &str); 2] = [(Window::Lancets, "lancets"), (Window::Rose, "rose")];

/// The least glass across an opening or a piece, in cells: 4, where 3
/// (the first round's) was the least that reads as a piece in a drawing
/// but came out of the bricks as a blot, its outline a cell's step or a
/// wedge each side (the user's render of 2026-11-23).
pub const LEAST_OPENING: f64 = 4.0;
/// The least glass across a figure set into an opening (a foil's lobe, a
/// roundel between two openings, a jewel in a roundel, a medallion in a
/// light): 6, so that its round outline is a curve in the bricks and not
/// a cross of cells, as a circle of 3 to 5 cells across is.
pub const LEAST_FIGURE: f64 = 6.0;
/// The least depth of a ring of lights, in cells: a head and a little
/// shaft below it.
pub const LEAST_TIER: f64 = 7.0;

/// The rose's middle (see the module's notes).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Medallion {
    /// a foil of as many lobes as the spokes allow
    Foiled,
    /// a boss ringed by pointed petals
    Rosette,
    /// a boss ringed by roundels touching it and each other
    Crown,
}

/// A second ring between the lights and the rim.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Second {
    None,
    /// lights twice the spokes, each spoke running on and one between
    Lights,
    /// a ring of roundels, twice the spokes, touching each other
    Roundels,
}

/// What fills the spandrels, between two lights' heads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spandrel {
    /// stone: a ring's own, never chosen by a design (real spandrels are
    /// pierced)
    Stone,
    Glass,
    /// a roundel as large as the spandrel holds, in glass
    Roundel,
    /// a roundel holding a trefoil
    Foiled,
}

/// The rim's band, between the inner outline and the window's edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rim {
    /// roundels touching each other and both circles, a smaller roundel
    /// or a trefoil in each gap: the clover-shapes round the rim
    Tangent,
    /// roundels touching both circles, a smaller one between each two
    /// touching both: a chain of roundels large and small in turn
    Chain,
    /// a ring of small lights, their heads outward
    Arcade,
}

/// A rose's structure, chosen by the seed (see the module's notes).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Design {
    pub spokes: u32,
    pub medallion: Medallion,
    /// petal lights (pointed ovals) in place of lights between spokes
    pub petals: bool,
    pub head: Head,
    pub second: Second,
    pub spandrel: Spandrel,
    pub rim: Rim,
    /// the lobes of the rim's roundels' foils, 0 for plain roundels
    pub foil: u32,
    /// the medallion's radius, as a share of the inner outline's
    pub centre: f64,
    /// two colours in turn round a ring of lights
    pub alternate: bool,
    /// which of [`SCHEMES`] the parts prefer
    pub scheme: usize,
}

/// The spoke counts a rose may have: real roses are built on 6 to 16
/// (Lausanne 8, Chartres 12, Paris north 16, its outer ring 32); 24
/// needs a large window and is halved on a smaller one.
const SPOKES: [u32; 5] = [8, 10, 12, 16, 24];
/// How many seeds in a row are drawn distinct from each other.
pub const BLOCK: u64 = 16;

impl Design {
    /// The eight structural choices, to tell two designs apart: rings,
    /// spokes, foil, heads, wheel or petal, spandrels, rim, medallion.
    pub fn choices(&self) -> [u32; 8] {
        [self.second as u32, self.spokes, self.foil, self.head as u32, self.petals as u32, self.spandrel as u32, self.rim as u32, self.medallion as u32]
    }

    /// In how many of the eight choices two designs differ.
    pub fn differences(&self, other: &Design) -> usize {
        self.choices().iter().zip(other.choices()).filter(|(a, b)| **a != *b).count()
    }

    /// The `attempt`th design drawn for `seed`, each choice from the seed
    /// alone; a choice the design has no place for is set to one value,
    /// so that two designs differ only in what can be seen.
    fn drawn(seed: u64, attempt: u64) -> Design {
        let pick = |field: u64, n: usize| (mix(seed, attempt << 16 | field) % n as u64) as usize;
        let mut d = Design {
            spokes: SPOKES[pick(1, SPOKES.len())],
            medallion: [Medallion::Foiled, Medallion::Rosette, Medallion::Crown][pick(2, 3)],
            petals: pick(3, 10) < 3,
            head: [Head::Round, Head::Pointed, Head::Trefoil, Head::Twin][pick(4, 4)],
            second: [Second::None, Second::Lights, Second::Lights, Second::Roundels][pick(5, 4)],
            spandrel: [Spandrel::Glass, Spandrel::Roundel, Spandrel::Foiled][pick(6, 3)],
            rim: [Rim::Tangent, Rim::Chain, Rim::Arcade][pick(7, 3)],
            foil: [0, 3, 4, 4, 5, 6][pick(8, 6)],
            centre: [0.16, 0.2, 0.24][pick(9, 3)],
            alternate: pick(10, 2) == 0,
            scheme: pick(11, SCHEMES.len()),
        };
        // (petal lights have no heads: only a second ring of lights shows the head)
        if d.petals && d.second != Second::Lights {
            d.head = Head::Pointed;
        }
        // (an arcade's heads are round, or trefoils where the design has foils)
        if d.rim == Rim::Arcade {
            d.foil = d.foil.min(3);
        }
        d
    }

    /// The design of `seed`: drawn from the seed, and drawn again (up to
    /// 64 times) while it differs in fewer than two choices from any of
    /// the seeds before it in its block of [`BLOCK`], so that Another
    /// always shows a different window. Within a block every two differ.
    pub fn of(seed: u64) -> Design {
        let base = seed - seed % BLOCK;
        let mut made: Vec<Design> = Vec::with_capacity(BLOCK as usize);
        for s in base..=seed {
            let d = (0..64).map(|a| Design::drawn(s, a)).find(|d| made.iter().all(|m| m.differences(d) >= 2)).unwrap_or_else(|| Design::drawn(s, 0));
            made.push(d);
        }
        made[made.len() - 1]
    }
}

/// A ring's openings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// lights between spokes, with heads of this shape
    Lights(Head),
    /// pointed ovals
    Petals,
    /// roundels with a foil of this many lobes (0 none)
    Roundels(u32),
}

/// One ring of a planned rose, between two stone circles (radii to their
/// middles), `count` openings round, staggered half an opening where the
/// ring doubles the one inside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub inner: f64,
    pub outer: f64,
    pub count: u32,
    pub staggered: bool,
    pub kind: Kind,
    pub spandrel: Spandrel,
    /// two colours in turn round the ring
    pub alternate: bool,
    /// the rim's band, the last ring
    pub rim: bool,
    /// a roundel ring's roundels: their middles' radius and glass radius
    pub at: f64,
    pub glass: f64,
    /// the roundels in the spandrels, outer and inner: each its distance
    /// out along the line between two openings and its glass radius
    /// (under [`LEAST_OPENING`] / 2 for none)
    pub outer_roundel: (f64, f64),
    pub inner_roundel: (f64, f64),
    /// the lobes of the foils in a spandrel's roundels (0 none)
    pub spandrel_foil: u32,
    /// whether the spandrels are glass round their roundels, or stone (every
    /// ring's are glass: a rose of unpierced stone was more stone than
    /// glass at the sizes windows are built)
    pub ground: bool,
}

/// A design laid out at a size (see the module's notes).
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub radius: f64,
    pub stone: f64,
    pub spokes: u32,
    /// the medallion's stone circle, to its middle
    pub centre: f64,
    pub medallion: Option<(Medallion, u32)>,
    pub rings: Vec<Ring>,
    /// what the design has that this size leaves out, as phrases for a note
    pub missing: Vec<&'static str>,
}

impl Plan {
    /// The plan drawn `k` times as large, with what it has unchanged: a
    /// rose planned at the size the window is said to be and drawn in the
    /// room it has, a cell or two less.
    fn scaled(mut self, k: f64) -> Plan {
        self.radius *= k;
        self.centre *= k;
        for ring in &mut self.rings {
            for v in [&mut ring.inner, &mut ring.outer, &mut ring.at, &mut ring.glass, &mut ring.outer_roundel.0, &mut ring.outer_roundel.1, &mut ring.inner_roundel.0, &mut ring.inner_roundel.1] {
                *v *= k;
            }
        }
        self
    }

    /// How many openings the rose has, to compare two sizes.
    pub fn openings(&self) -> u32 {
        let foils = |k: u32| if k > 0 { k + 1 } else { 1 };
        let mut n = self.medallion.map_or(1, |(_, k)| 1 + k);
        for ring in &self.rings {
            // (a light with a roundel in its head is three pieces and the roundel's foil; a petal with one, three)
            let each = match ring.kind {
                // (two lights, the glass round them each side, and a roundel with its foil)
                Kind::Lights(Head::Twin) => 4 + foils(4),
                Kind::Lights(_) if nest(ring, self.stone).crown.1 > 0.0 => 3 + foils(4),
                Kind::Petals if petal_roundel(ring, self.stone) > 0.0 => 3,
                Kind::Lights(_) | Kind::Petals => 1,
                Kind::Roundels(k) => foils(k),
            };
            let spandrels = [ring.outer_roundel, ring.inner_roundel].iter().filter(|r| shows(r.1)).count() as u32 * foils(ring.spandrel_foil);
            n += ring.count * (each + spandrels);
        }
        n
    }
}

/// The glass radius a part of `glass` needs to read: half of
/// [`LEAST_OPENING`].
fn reads(glass: f64) -> bool {
    glass >= LEAST_OPENING / 2.0
}

/// Whether a figure of glass radius `glass` shows as its shape: half of
/// [`LEAST_FIGURE`].
fn shows(glass: f64) -> bool {
    glass >= LEAST_FIGURE / 2.0
}

/// How far a folded place `q` is outside the glass of a light (or a
/// petal) of `ring`: between its spokes, above its foot, under its head;
/// a twin head's two lights and roundel together.
fn light_open(ring: &Ring, q: DVec2, s: f64) -> f64 {
    let h = PI / ring.count as f64;
    let foot = ring.inner + s / 2.0 - q.length();
    let top = q.length() - (ring.outer - s / 2.0);
    match ring.kind {
        Kind::Petals => {
            let mid = (ring.inner + ring.outer) / 2.0;
            vesica(q, ring.inner + s / 2.0, ring.outer - s / 2.0, (mid * h.sin() - s / 2.0) * 0.92).max(foot).max(top)
        }
        Kind::Lights(head) => {
            let (sp, w) = springing(ring.outer - s / 2.0, h, s, head);
            let shaft = between_spokes(q, h, s).max(foot).max(top);
            if head == Head::Twin {
                let (light, roundel, _, _) = super::tracery::twin(q, sp, w, s);
                shaft.max(light).min(roundel)
            } else {
                shaft.max(super::tracery::head(q, sp, w, head))
            }
        }
        Kind::Roundels(_) => disc(q, DVec2::new(ring.at, 0.0), ring.glass),
    }
}

/// The glass half width at a ring's springing, for the checks of [`plan`].
fn light_width(inner: f64, outer: f64, count: u32, s: f64, head: Head) -> (f64, f64) {
    let (sp, w) = springing(outer - s / 2.0, PI / count as f64, s, head);
    (sp.max(inner), w)
}

/// The largest roundels in a ring's spandrels, outer and inner, clear of
/// its openings by a stone.
fn spandrel_roundels(ring: &Ring, s: f64) -> ((f64, f64), (f64, f64)) {
    let h = PI / ring.count as f64;
    let open = |q: DVec2| light_open(ring, q, s);
    let middle = match ring.kind {
        Kind::Roundels(_) => ring.at,
        Kind::Lights(head) => light_width(ring.inner, ring.outer, ring.count, s, head).0,
        Kind::Petals => (ring.inner + ring.outer) / 2.0,
    };
    let outer = super::tracery::spandrel(middle, ring.outer, h, s, open);
    let inner = super::tracery::spandrel(ring.inner, middle, h, s, open);
    (outer, if matches!(ring.kind, Kind::Roundels(_)) { inner } else { (0.0, 0.0) })
}

/// The lobes of the medallion's foil or rosette for `spokes`.
fn medallion_lobes(spokes: u32) -> u32 {
    match spokes {
        10 => 5,
        12 => 6,
        n => n.min(8),
    }
}

/// `design` laid out on a rose of `radius` cells, its stone `stone`
/// wide (see the module's notes).
pub fn plan(design: &Design, radius: f64, stone: f64) -> Plan {
    let s = stone;
    let r = radius.max(8.0);
    let edge = r - s / 2.0;
    let mut missing: Vec<&'static str> = Vec::new();
    let mut rings: Vec<Ring> = Vec::new();
    let blank = Ring { inner: 0.0, outer: 0.0, count: 0, staggered: false, kind: Kind::Petals, spandrel: Spandrel::Stone, alternate: false, rim: true, at: 0.0, glass: 0.0, outer_roundel: (0.0, 0.0), inner_roundel: (0.0, 0.0), spandrel_foil: 0, ground: true };
    // the rim, from the window's edge in
    let mut outline = edge;
    let mut count = design.spokes;
    while count < 16 {
        count *= 2;
    }
    let full = count;
    let mut rim = None;
    while count >= design.spokes.min(8) {
        let h = PI / count as f64;
        let ring = match design.rim {
            Rim::Tangent => {
                let rho = edge * h.sin() / (1.0 + h.sin());
                Ring { inner: edge - 2.0 * rho, outer: edge, count, kind: Kind::Roundels(design.foil), at: edge - rho, glass: rho - s / 2.0, spandrel: Spandrel::Roundel, ..blank }
            }
            Rim::Chain => {
                // (the large roundels' lead radius `G` and the small's `S = 0.55 G`, touching: `G + S = 2 at sin(h / 2)`)
                let n = (count / 2).max(design.spokes);
                let sin = (PI / (2 * n) as f64).sin();
                let big = 2.0 * sin * edge / (1.55 + 2.0 * sin);
                let at = edge - big;
                let small = 2.0 * at * sin - big;
                Ring { inner: edge - 2.0 * big, outer: edge, count: n, kind: Kind::Roundels(design.foil), at, glass: big - s / 2.0, spandrel: Spandrel::Roundel, outer_roundel: (at, small - s / 2.0), ground: true, ..blank }
            }
            Rim::Arcade => {
                let band = (0.17 * edge).max(LEAST_TIER);
                let head = if design.foil > 0 { Head::Trefoil } else { Head::Round };
                Ring { inner: edge - band, outer: edge, count, kind: Kind::Lights(head), spandrel: Spandrel::Glass, ground: true, alternate: design.alternate, ..blank }
            }
        };
        let fits = match ring.kind {
            Kind::Roundels(_) => shows(ring.glass) && ring.inner > 0.45 * edge,
            Kind::Lights(head) => light_width(ring.inner, ring.outer, ring.count, s, head).1 >= LEAST_OPENING / 2.0 && ring.inner > 0.45 * edge,
            Kind::Petals => false,
        };
        if fits {
            // (a rim whose count was halved has no foils: more roundels are finer than foils in fewer)
            rim = Some(Ring { kind: if count < full && matches!(ring.kind, Kind::Roundels(_)) { Kind::Roundels(0) } else { ring.kind }, ..ring });
            break;
        }
        count /= 2;
        if !missing.contains(&"the full ring of openings round the rim") {
            missing.push("the full ring of openings round the rim");
        }
    }
    if let Some(mut ring) = rim {
        // (foils in the roundels where their lobes are 3 across)
        if let Kind::Roundels(k) = ring.kind {
            if k > 0 && !shows(lobe(ring.glass, k)) {
                ring.kind = Kind::Roundels(0);
                missing.push("the foils in the rim's roundels");
            }
        }
        if let Kind::Lights(Head::Trefoil) = ring.kind {
            if light_width(ring.inner, ring.outer, ring.count, s, Head::Trefoil).1 < LEAST_OPENING {
                ring.kind = Kind::Lights(Head::Round);
                missing.push("trefoil heads round the rim");
            }
        }
        if ring.spandrel == Spandrel::Roundel {
            if design.rim == Rim::Tangent {
                (ring.outer_roundel, ring.inner_roundel) = spandrel_roundels(&ring, s);
            }
            ring.spandrel_foil = if design.foil > 0 && shows(lobe(ring.outer_roundel.1, 3)) { 3 } else { 0 };
            if !shows(ring.outer_roundel.1) {
                missing.push("the roundels between the rim's roundels");
            } else if design.foil > 0 && ring.spandrel_foil == 0 {
                missing.push("trefoils between the rim's roundels");
            }
        }
        outline = ring.inner;
        rings.push(ring);
    } else {
        missing.push("the rim's band");
    }
    // the medallion
    let centre = (design.centre * outline).max(s + 2.5);
    let gm = centre - s / 2.0;
    let k = medallion_lobes(design.spokes);
    let medallion = match design.medallion {
        Medallion::Foiled => [k, 4].into_iter().find(|&k| shows(lobe(gm, k))).map(|k| (Medallion::Foiled, k)),
        Medallion::Rosette => {
            let (boss, mid) = (0.4 * gm, 0.7 * gm);
            (reads(mid * (PI / k as f64).sin() - s / 2.0) && gm - boss - s >= LEAST_OPENING).then_some((Medallion::Rosette, k))
        }
        // (as many roundels as the spokes allow, or six where those do not fit; never more as the rose grows)
        Medallion::Crown => [k, 6].into_iter().filter(|&n| n <= k).find(|&n| { let (r, b) = crown_of(gm, n); shows(r - 0.5) && shows(b - 0.5) }).map(|n| (Medallion::Crown, n)),
    };
    if medallion.is_none() {
        missing.push("the medallion's figure");
    }
    // the radiating rings, between the medallion and the outline
    let zone = outline - centre;
    let mut spokes = design.spokes;
    let inner_head = if design.second == Second::Lights { if design.head == Head::Trefoil { Head::Trefoil } else { Head::Round } } else { design.head };
    let mut second = None;
    let mut split = outline;
    if design.second != Second::None {
        let ring = match design.second {
            Second::Lights => {
                let at = centre + 0.45 * zone;
                let mut ring = Ring { inner: at, outer: outline, count: 2 * spokes, staggered: true, kind: Kind::Lights(design.head), spandrel: design.spandrel, ground: true, rim: false, ..blank };
                if light_width(ring.inner, ring.outer, ring.count, s, design.head).1 < LEAST_OPENING / 2.0 {
                    ring.count = spokes;
                    ring.staggered = false;
                    ring.alternate = design.alternate;
                    missing.push("twice the lights in the outer ring");
                }
                ring
            }
            _ => {
                let c = 2 * spokes;
                let h = PI / c as f64;
                let rho = (outline * h.sin() / (1.0 + h.sin())).min(0.3 * zone);
                Ring { inner: outline - 2.0 * rho, outer: outline, count: c, staggered: true, kind: Kind::Roundels(if design.foil > 0 { design.foil } else { 4 }), at: outline - rho, glass: rho - s / 2.0, spandrel: Spandrel::Stone, rim: false, ..blank }
            }
        };
        let fits = ring.inner - centre >= LEAST_TIER + s && ring.outer - ring.inner >= LEAST_TIER && match ring.kind {
            Kind::Roundels(_) => shows(ring.glass),
            Kind::Lights(head) => light_width(ring.inner, ring.outer, ring.count, s, head).1 >= LEAST_OPENING / 2.0,
            Kind::Petals => true,
        };
        if fits {
            split = ring.inner;
            second = Some(ring);
        } else {
            missing.push("a second ring");
        }
    }
    // the first ring of lights: as many spokes as keep its glass 3 across halfway out
    let wide = |n: u32| 2.0 * (centre + split) / 2.0 * (PI / n as f64).sin() - s >= LEAST_OPENING;
    while !wide(spokes) && spokes % 2 == 0 && spokes / 2 >= 4 {
        spokes /= 2;
        if !missing.contains(&"the full count of spokes") {
            missing.push("the full count of spokes");
        }
    }
    let mut first = Ring { inner: centre, outer: split, count: spokes, staggered: false, kind: if design.petals { Kind::Petals } else { Kind::Lights(inner_head) }, spandrel: design.spandrel, ground: true, alternate: design.alternate, rim: false, ..blank };
    // (the second ring follows the spokes kept)
    if let Some(ring) = &mut second {
        if ring.count > 2 * spokes {
            ring.count = 2 * spokes;
        }
    }
    let mut checked = vec![&mut first];
    if let Some(ring) = &mut second {
        checked.push(ring);
    }
    for ring in checked {
        if let Kind::Lights(head) = ring.kind {
            let w = light_width(ring.inner, ring.outer, ring.count, s, head).1;
            // (a twin's two lights are lights only where they are longer than wide: a short light, as a ring of
            // few spokes has, is a pointed light with a roundel in its head instead, at any size)
            let (sp0, w0) = light_width(ring.inner, ring.outer, ring.count, 0.0, head);
            if head == Head::Twin && sp0 - ring.inner < 2.0 * w0 {
                ring.kind = Kind::Lights(Head::Pointed);
            } else if head == Head::Twin && w < LEAST_OPENING + s {
                ring.kind = Kind::Lights(Head::Pointed);
                missing.push("twin lights with roundels in their heads");
            }
            if head == Head::Trefoil && w < LEAST_OPENING {
                ring.kind = Kind::Lights(Head::Round);
                if !missing.contains(&"trefoil heads") {
                    missing.push("trefoil heads");
                }
            }
        }
        if matches!(ring.spandrel, Spandrel::Roundel | Spandrel::Foiled) {
            (ring.outer_roundel, ring.inner_roundel) = spandrel_roundels(ring, s);
            if !shows(ring.outer_roundel.1) {
                ring.spandrel = Spandrel::Glass;
                if !missing.contains(&"roundels between the lights' heads") {
                    missing.push("roundels between the lights' heads");
                }
            } else if ring.spandrel == Spandrel::Foiled {
                ring.spandrel_foil = if shows(lobe(ring.outer_roundel.1, 3)) { 3 } else { 0 };
                if ring.spandrel_foil == 0 && !missing.contains(&"trefoils between the lights' heads") {
                    missing.push("trefoils between the lights' heads");
                }
            }
        }
    }
    let mut all = vec![first];
    all.extend(second);
    all.extend(rings);
    // (the roundels nested in the lights' heads and the petals' middles, where they have room)
    for ring in &all {
        let phrase = match ring.kind {
            Kind::Lights(head) if head != Head::Twin && nest(ring, s).room && nest(ring, s).crown.1 == 0.0 => "roundels in the lights' heads",
            Kind::Petals if petal_roundel(ring, s) == 0.0 => "roundels in the petals",
            _ => continue,
        };
        if !missing.contains(&phrase) {
            missing.push(phrase);
        }
    }
    Plan { radius: r, stone: s, spokes, centre, medallion, rings: all, missing }
}

/// The least radius, in whole cells, from which `design` has all it
/// has: none of [`Plan::missing`].
pub fn full_from(design: &Design, stone: f64) -> i32 {
    (8..2000).find(|&r| plan(design, r as f64, stone).missing.is_empty()).unwrap_or(2000)
}

/// How wide the tracery's stone is, in cells: a lead's width, so that the
/// tracery is drawn as lines and the glass leads the window, as it does
/// in the reference seen from below. A stone of a lead and a half (the
/// first round's) made a window of 80 cells across about half stone and
/// lead, its sketch and its bricks alike (measured with `glass::front`,
/// 2026-11-23); the lead's own layer lays a line of one cell exactly
/// where it runs along the grid, and in ramps where it slants.
pub fn stone(lead: i32) -> f64 {
    lead as f64
}

/// What a cell of the drawing is: how far it is outside the glass (stone
/// where not negative), how far from a lead inside the glass, its colour
/// group's code and its piece.
#[derive(Clone, Copy, Debug)]
struct Hit {
    open: f64,
    lead: f64,
    code: u32,
    piece: u64,
}

impl Hit {
    fn stone(open: f64) -> Hit {
        Hit { open: open.max(0.0), lead: f64::INFINITY, code: 0, piece: 0 }
    }
}

/// The parts of a cathedral drawing, which the colour groups are of.
mod role {
    pub const BOSS: u32 = 1;
    pub const MEDALLION: u32 = 2;
    pub const GROUND: u32 = 3;
    pub const LIGHT: u32 = 4;
    pub const HEAD: u32 = 5;
    pub const OCULUS: u32 = 6;
    pub const SPANDREL: u32 = 7;
    pub const ROUNDEL: u32 = 8;
    pub const LOBE: u32 = 9;
    pub const FIELD: u32 = 10;
    pub const LANCET: u32 = 11;
    pub const MOSAIC: u32 = 12;
    pub const CUSP: u32 = 13;
    pub const BORDER: u32 = 14;
    pub const COUNT: usize = 15;
}

/// The colours the parts prefer, by role, a scheme to a design, each led
/// by deep blue and violet with jewels (ruby, gold, emerald) for the
/// figures, as the user asked (2026-11-23) and the references show: deep
/// blue ground with cobalt lights, ruby heads and gold at the middle;
/// violet ground with blue lights and ruby roundels; deep blue with violet
/// heads and emerald and gold figures. A lancet's ground is deep blue in
/// each, its mosaic and border the accents (ruby, gold, pale), as in the
/// reference of a window of recursive tracery. Each is a family to prefer
/// and its colour in it; the period's shares for a rose have the last
/// word (`palette::rose_shares`), so a later century pales them. By role:
/// boss, medallion, ground, light, head, oculus, spandrel, roundel, lobe,
/// field, lancet, mosaic, cusp, border (0 for none).
const SCHEMES: [[u8; role::COUNT]; 3] = [
    [0, GOLD, RUBY, DEEP, BLUE, RUBY, GOLD, VIOLET, BLUE, RUBY, DEEP, DEEP, RUBY, VIOLET, RUBY],
    [0, RUBY, GOLD, VIOLET, BLUE, DEEP, RUBY, DEEP, RUBY, BLUE, VIOLET, DEEP, GOLD, DEEP, GOLD],
    [0, GOLD, EMERALD, DEEP, BLUE, VIOLET, EMERALD, RUBY, BLUE, GOLD, DEEP, BLUE, PALE, VIOLET, RUBY],
];

/// A part's colour group, preferring its role's colour in `scheme`.
fn preferred(scheme: usize, code: u32) -> Group {
    let colour = SCHEMES[scheme][(code >> 8) as usize % role::COUNT];
    Group { prefer: super::palette::family(colour), shade: (colour != 0).then_some(colour), ..Group::default() }
}

/// A colour group's code: its role, its ring, which of its parts (`sub`,
/// up to 7) and which of two in turn.
fn code(role: u32, ring: usize, sub: u32, odd: bool) -> u32 {
    role << 8 | (ring as u32) << 4 | sub.min(7) << 1 | odd as u32
}

/// A piece's key from what tells it apart: its ring, role, which piece of
/// the opening, and which copy (and side, for a piece off the copy's
/// middle line).
fn key(ring: usize, role: u32, sub: u32, copy: u32, side: u32) -> u64 {
    mix(0xca7e, (ring as u64) << 48 | (role as u64) << 40 | (sub as u64) << 20 | (copy as u64) << 2 | side as u64) & ((1 << 50) - 1)
}

/// A foil's or a plain roundel's glass, at `local` from its middle, glass
/// radius `g`, `k` lobes (0 plain) the first pointing at `turn`: its hit
/// as a part of ring `ri`, its centre in the first of `roles` and its
/// lobes (or a plain roundel's ring round a jewel) in the second, its
/// pieces keyed from `base` in the roundel's copy `copy`. `local` may be
/// folded across the line through the first lobe: `right` says which
/// side the place was on, so that two lobes mirroring each other are
/// two pieces.
#[allow(clippy::too_many_arguments)]
fn roundel_hit(local: DVec2, g: f64, k: u32, turn: f64, ri: usize, roles: (u32, u32), base: u32, copy: u32, right: bool, odd: bool) -> Hit {
    if k == 0 {
        let open = local.length() - g;
        // (a jewel at the middle of a plain roundel where both it and the ring round it are 3 across)
        let jewel = g * 0.45;
        if shows(jewel - 0.5) && g - jewel >= LEAST_OPENING + 0.5 {
            let inside = local.length() < jewel;
            let role = if inside { roles.0 } else { roles.1 };
            return Hit { open, lead: (local.length() - jewel).abs(), code: code(role, ri, 0, odd), piece: key(ri, roles.0, base + inside as u32, copy, 0) };
        }
        return Hit { open, lead: f64::INFINITY, code: code(roles.0, ri, 0, odd), piece: key(ri, roles.0, base, copy, 0) };
    }
    let (foiled, lead, sub) = foil(local, g, k, turn);
    let open = local.length() - g;
    // (a cusp, between two lobes inside the roundel: glass of its own, the foil's outline a lead round it, where
    // stone there made each roundel a blot of dark at the sizes a window is built; cusp `j` lies between lobes
    // `j` and `j + 1`, and its mirror image is cusp `k - 1 - j`)
    if foiled >= 0.0 {
        let j = (((local.y.atan2(local.x) - turn).rem_euclid(TAU) / (TAU / k as f64)).floor() as u32).min(k - 1);
        let cusp = if right { j } else { k - 1 - j };
        return Hit { open, lead: foiled, code: code(role::CUSP, ri, 2, odd), piece: key(ri, role::CUSP, base + cusp, copy, 0) };
    }
    // (a lobe off the copy's middle line is the mirror image of its partner)
    let lobe = if sub == 0 { 0 } else { let i = sub - 1; 1 + if right { i } else { (k - i) % k } };
    Hit { open, lead: lead.min(-foiled), code: if sub == 0 { code(roles.0, ri, 0, odd) } else { code(roles.1, ri, 1, odd) }, piece: key(ri, roles.1, base + lobe, copy, 0) }
}

/// The ornament a light's slot is glazed with until a picture fills it
/// (see [`Slot`]): small roundels on a lattice of diamonds `a` apart, the
/// ground between leaded into concave diamonds along the lines between
/// the roundels' middles, as a lancet's mosaic ground is; never rows of
/// squares, nor a column of like circles (the user, 2026-11-23: real
/// lights hold scenes). `local` is the place from the lattice's origin, on
/// the slot's middle line; `inside` how far a place is inside the slot's
/// glass (negative outside), so that only whole roundels are drawn, and
/// only whole diamonds (their four corners whole roundels): the ground
/// left round them, at the slot's edge, is one piece. Gives the lead's
/// distance, which part the place is in (0 that ground, 1 a roundel, 2 a
/// diamond) and the part's lattice point (its second number signed across
/// the middle line).
fn mosaic(local: DVec2, a: f64, inside: impl Fn(DVec2) -> f64) -> (f64, u32, (i64, i64)) {
    let g = 0.42 * a;
    let at = |i: i64, j: i64| DVec2::new(i as f64 * a, j as f64 * a);
    let (i0, j0) = ((local.x / a).round() as i64, (local.y / a).round() as i64);
    // (the whole roundels round the place, at the lattice points whose numbers add to an even number: each
    // found once, as `inside` may cost a tracery's distances)
    // (whether a lattice point's roundel is whole in the slot)
    let mut whole = [[0i8; 7]; 7];
    let mut lead = f64::INFINITY;
    for (x, row) in whole.iter_mut().enumerate() {
        for (y, w) in row.iter_mut().enumerate() {
            let (i, j) = (i0 + x as i64 - 3, j0 + y as i64 - 3);
            let room = if (i + j) % 2 == 0 { inside(at(i, j)) } else { -1.0 };
            *w = (room >= g + 0.5) as i8;
            if *w == 1 {
                let e = (local - at(i, j)).length();
                if e < g {
                    return (g - e, 1, (i, j));
                }
                lead = lead.min(e - g);
            }
        }
    }
    // (the diamonds round it, about the odd lattice points, where two corners or more are whole roundels, as
    // in a slot one roundel wide; the lead along their edges, the lines between the corners' middles, out to
    // the slot's edge)
    let (u, v) = (local.x / a, local.y / a);
    let mut found = None;
    for x in 1..6i64 {
        for y in 1..6i64 {
            let (i, j) = (i0 + x - 3, j0 + y - 3);
            let (xs, ys) = (x as usize, y as usize);
            let corners = [whole[xs + 1][ys], whole[xs - 1][ys], whole[xs][ys + 1], whole[xs][ys - 1]];
            if (i + j) % 2 != 0 && corners.iter().filter(|c| **c == 1).count() >= 2 {
                let d = (1.0 - ((u - i as f64).abs() + (v - j as f64).abs())) * a / 2f64.sqrt();
                if d > 0.0 {
                    found = Some((i, j));
                }
                lead = lead.min(d.abs());
            }
        }
    }
    match found {
        Some(p) => (lead, 2, p),
        None => (lead, 0, (0, 0)),
    }
}

/// A light's glass nested as it grows, never cut across in rows (the
/// user, 2026-11-23: "I don't like the equal-size squares in the
/// cathedral window. The whole pattern should use rounded forms even in
/// the middle"): a roundel in its head over a smaller lancet, as
/// geometric tracery fills a light; the smaller lancet (or the light,
/// without the roundel) is a slot glazed with [`mosaic`].
#[derive(Clone, Copy, Debug)]
struct Nest {
    /// the roundel in the head: its middle along the light and its lead's radius (0 for none)
    crown: (f64, f64),
    /// the smaller lancet's head under the roundel: its springing, half width and shape
    arch: (f64, f64, Head),
    /// whether the light is long enough for a roundel over a smaller lancet at some size: the smaller
    /// lancet's shaft at least its half width, a share that changes little with size
    room: bool,
}

/// The nest of a light of `ring` (see [`Nest`]); none for a twin, whose
/// two lights and roundel are its own tracery.
fn nest(ring: &Ring, s: f64) -> Nest {
    let h = PI / ring.count as f64;
    let head = if let Kind::Lights(head) = ring.kind { head } else { Head::Twin };
    let (sp, w) = springing(ring.outer - s / 2.0, h, s, head);
    let foot = ring.inner + s / 2.0;
    let none = Nest { crown: (0.0, 0.0), arch: (sp, w, head), room: false };
    if head == Head::Twin {
        return none;
    }
    // (the roundel touches the head's arcs inside: an equilateral arch's rests on its springing line, 3/4 of the
    // half width; a semicircle's 0.6; a trefoil's is its top lobe)
    let (c, rho, inner) = match head {
        Head::Pointed => (0.75 * w, 0.75 * w, Head::Pointed),
        Head::Round => (0.4 * w, 0.6 * w, Head::Round),
        _ => (0.8 * w, 0.5 * w, Head::Round),
    };
    let (u0, w0) = springing(sp + c - rho, h, s, inner);
    // (the shape alone, without the stone, so that a light has room at every size or at none)
    let (sp1, w1) = springing(ring.outer, h, 0.0, head);
    let (c1, rho1) = (c / w * w1, rho / w * w1);
    let (u1, wi) = springing(sp1 + c1 - rho1, h, 0.0, inner);
    let room = u1 - ring.inner >= wi;
    if room && shows(rho - 0.5) && u0 - foot >= LEAST_TIER {
        Nest { crown: (sp + c, rho), arch: (u0, w0, inner), room }
    } else {
        Nest { room, ..none }
    }
}

/// The lattice pitch of a slot's [`mosaic`] at a Piece size of `piece`:
/// its roundels about a piece and a half across with their lead.
fn pitch(piece: f64) -> f64 {
    (0.75 * piece).max(LEAST_OPENING + 2.0)
}

/// The roundel's lead radius in the middle of a ring's petals, touching
/// both its sides where both its tips are an opening long (0 for none).
fn petal_roundel(ring: &Ring, s: f64) -> f64 {
    let half = ((ring.inner + ring.outer) / 2.0 * (PI / ring.count as f64).sin() - s / 2.0) * 0.92;
    let tips = (ring.outer - ring.inner - s) / 2.0 - half;
    if shows(half - 0.5) && tips >= LEAST_OPENING { half } else { 0.0 }
}

/// A crown of `k` roundels round a boss in a round opening of glass
/// radius `g`: the roundels' lead radius, touching each other and the
/// opening, and the boss's, touching them.
fn crown_of(g: f64, k: u32) -> (f64, f64) {
    let sin = (PI / k as f64).sin();
    let rho = g * sin / (1.0 + sin);
    (rho, g - 2.0 * rho)
}

/// The foil a roundel of lead radius `g` has room for: `k` lobes where
/// they show, else 4, else none.
fn foil_for(g: f64, k: u32) -> u32 {
    [k, 4].into_iter().find(|&k| shows(lobe(g - 0.5, k))).unwrap_or(0)
}

/// What a place `d` cells from the rose's middle is (see [`Hit`]).
fn rose_hit(plan: &Plan, d: DVec2, piece: f64) -> Hit {
    let s = plan.stone;
    let r = d.length();
    if r < plan.centre + s / 2.0 {
        return medallion_hit(plan.centre - s / 2.0, plan.medallion, 15, 0, d);
    }
    let Some((ri, ring)) = plan.rings.iter().enumerate().find(|(_, ring)| r < ring.outer + s / 2.0) else { return Hit::stone(r - plan.radius) };
    let f = fold(d, ring.count, ring.staggered);
    let q = f.q;
    let h = PI / ring.count as f64;
    // (two colours in turn only round an even count, whose copies' mirror images keep their turn)
    let odd = ring.alternate && !ring.staggered && ring.count % 2 == 0 && f.copy % 2 == 1;
    let band = (ring.inner + s / 2.0 - r).max(r - (ring.outer - s / 2.0));
    let edge = DVec2::new(h.cos(), h.sin());
    // the opening itself
    let open = light_open(ring, q, s);
    if open < 0.0 && band < 0.0 {
        return match ring.kind {
            Kind::Roundels(k) => {
                let roles = if ring.rim { (role::ROUNDEL, role::LOBE) } else { (role::LOBE, role::ROUNDEL) };
                roundel_hit(q - DVec2::new(ring.at, 0.0), ring.glass, k, 0.0, ri, roles, 0, f.copy, f.right, odd)
            }
            Kind::Petals => {
                // (a roundel at its widest, each tip a piece)
                let mid = (ring.inner + ring.outer) / 2.0;
                let g = petal_roundel(ring, s);
                let e = q - DVec2::new(mid, 0.0);
                if g > 0.0 && e.length() < g {
                    let found = roundel_hit(e, g, foil_for(g, 4), 0.0, ri, (role::OCULUS, role::HEAD), 8, f.copy, f.right, odd);
                    return Hit { open, lead: found.lead.min(g - e.length()), ..found };
                }
                let tip = (g > 0.0 && q.x > mid) as u32;
                Hit { open, lead: if g > 0.0 { e.length() - g } else { f64::INFINITY }, code: code(role::LIGHT, ri, tip, odd), piece: key(ri, role::LIGHT, tip, f.copy, 0) }
            }
            Kind::Lights(Head::Twin) => {
                // (a twin's two lights are mirror images, two pieces; its roundel a foil where it has room)
                let (sp, w) = springing(ring.outer - s / 2.0, h, s, Head::Twin);
                let (_, roundel, c, g) = super::tracery::twin(q, sp, w, s);
                if roundel < 0.0 {
                    let k = if shows(lobe(g, 4)) { 4 } else if shows(lobe(g, 3)) { 3 } else { 0 };
                    return roundel_hit(q - c, g, k, 0.0, ri, (role::OCULUS, role::HEAD), 0, f.copy, f.right, odd);
                }
                Hit { open, lead: f64::INFINITY, code: code(role::LIGHT, ri, 0, odd), piece: key(ri, role::LIGHT, 0, f.copy, f.right as u32) }
            }
            Kind::Lights(head) => {
                // (the roundel in the head, the pieces beside it, and the smaller lancet under it, its mosaic)
                let nest = nest(ring, s);
                let (c, rho) = nest.crown;
                let e = q - DVec2::new(c, 0.0);
                let (u0, w0, inner) = nest.arch;
                let arch = if rho > 0.0 { super::tracery::head(q, u0, w0, inner) } else { f64::NEG_INFINITY };
                if rho > 0.0 && e.length() < rho {
                    let found = roundel_hit(e, rho, foil_for(rho, if head == Head::Trefoil { 3 } else { 4 }), 0.0, ri, (role::OCULUS, role::HEAD), 0, f.copy, f.right, odd);
                    return Hit { open, lead: found.lead.min(rho - e.length()), ..found };
                }
                if arch > 0.0 {
                    return Hit { open, lead: arch.min(e.length() - rho), code: code(role::HEAD, ri, 1, odd), piece: key(ri, role::HEAD, 100, f.copy, f.right as u32) };
                }
                let lead = -arch;
                // (the lattice from the light's foot, on its middle line; whole roundels inside the smaller lancet)
                let foot = ring.inner + s / 2.0;
                let slot = |l: DVec2| { let p = DVec2::new(l.x + foot, l.y.abs()); -light_open(ring, p, s).max(foot - p.length()).max(if rho > 0.0 { super::tracery::head(p, u0, w0, inner) } else { f64::NEG_INFINITY }) };
                let (m, part, (i, j)) = mosaic(q - DVec2::new(foot, 0.0), pitch(piece), slot);
                let role = if part == 1 { role::MOSAIC } else { role::LIGHT };
                let side = if j == 0 { 0 } else { f.right as u32 };
                Hit { open, lead: lead.min(m), code: code(role, ri, part, odd), piece: key(ri, role, part + 4 * (i + 8).max(0) as u32, f.copy * 64 + j.unsigned_abs() as u32, side) }
            }
        };
    }
    // the glass of a twin head round its two lights and its roundel, a piece each side
    if let Kind::Lights(Head::Twin) = ring.kind {
        let (sp, w) = springing(ring.outer - s / 2.0, h, s, Head::Twin);
        let arch = between_spokes(q, h, s).max(super::tracery::head(q, sp, w, Head::Pointed)).max(band);
        let inside = (s - open).max(arch);
        if inside < 0.0 {
            return Hit { open: inside, lead: q.y, code: code(role::HEAD, ri, 1, odd), piece: key(ri, role::HEAD, 100, f.copy, f.right as u32) };
        }
    }
    // a spandrel, between two openings: a roundel, glass or stone
    let between = gap(&f, ring.count);
    // (how far to the nearest glass, for the lead's layer where this is stone)
    let mut near = open.max(0.0);
    let mut ground = (s - open).max(band);
    if matches!(ring.spandrel, Spandrel::Roundel | Spandrel::Foiled) {
        for (n, (t, g)) in [ring.outer_roundel, ring.inner_roundel].into_iter().enumerate().filter(|(_, (_, g))| shows(*g)) {
            let local = q - edge * t;
            near = near.min(local.length() - g);
            ground = ground.max(s - (local.length() - g));
            if local.length() < g {
                // (a trefoil pointing outward on the line between the copies, folded across it)
                let turned = DVec2::new(local.dot(edge), local.perp_dot(edge).abs());
                let k = if n == 0 { ring.spandrel_foil } else { 0 };
                return roundel_hit(turned, g, k, 0.0, ri, (role::SPANDREL, role::SPANDREL), 16 + 16 * n as u32, between, f.right, false);
            }
        }
    }
    if ring.ground {
        if ground < 0.0 {
            // (a band of roundels on glass: the glass inside and outside their circle are pieces apart)
            let (lead, out) = if matches!(ring.kind, Kind::Roundels(_)) { ((r - ring.at).abs(), (r > ring.at) as u32) } else { (f64::INFINITY, 0) };
            return Hit { open: ground, lead, code: code(role::SPANDREL, ri, 2 + out, false), piece: key(ri, role::SPANDREL, out, between, 0) };
        }
        near = near.min(ground);
    }
    Hit::stone(near)
}

/// A round opening's figure: a foil, a rosette or a crown inside a stone
/// circle of glass radius `gm`, or a plain roundel where it has no room
/// for one (with a jewel where it has); its parts coloured as ring
/// `ring`'s and keyed apart by `node`. The rose's medallion, and the
/// roundels of an arch's tracery.
fn medallion_hit(gm: f64, medallion: Option<(Medallion, u32)>, ring: usize, node: u32, d: DVec2) -> Hit {
    let r = d.length();
    let up = PI / 2.0;
    let base = 64 * node;
    let within = |hit: Hit| if hit.open >= 0.0 { Hit::stone(hit.open) } else { hit };
    match medallion {
        None => within(roundel_hit(d, gm, 0, up, ring, (role::BOSS, role::MEDALLION), 0, base, true, false)),
        // (not folded: each lobe is found where it is)
        Some((Medallion::Foiled, k)) => within(roundel_hit(d, gm, k, up, ring, (role::BOSS, role::MEDALLION), 0, base, true, false)),
        Some((Medallion::Rosette, k)) => {
            let (s, boss) = (1.0, 0.4 * gm);
            if r < boss - s / 2.0 {
                return Hit { open: r - (boss - s / 2.0), lead: f64::INFINITY, code: code(role::BOSS, ring, 0, false), piece: key(ring, role::BOSS, 0, base, 0) };
            }
            let band = (boss + s / 2.0 - r).max(r - gm);
            let f: Folded = fold(d, k, false);
            let q = f.q;
            let odd = k % 2 == 0 && f.copy % 2 == 1;
            let mid = (boss + gm) / 2.0;
            let petal = vesica(q, boss + s / 2.0, gm, (mid * (PI / k as f64).sin() - s / 2.0) * 0.9).max(band);
            if petal < 0.0 {
                return Hit { open: petal, lead: f64::INFINITY, code: code(role::MEDALLION, ring, 1, odd), piece: key(ring, role::MEDALLION, 1, base + f.copy, 0) };
            }
            let ground = (s - petal).max(band);
            if ground < 0.0 {
                return Hit { open: ground, lead: f64::INFINITY, code: code(role::GROUND, ring, 0, false), piece: key(ring, role::GROUND, 0, base + gap(&f, k), 0) };
            }
            Hit::stone(petal.min(band.abs()))
        }
        Some((Medallion::Crown, k)) => {
            // (a boss, a foil where it has room, ringed by roundels touching it, each other and the stone round them)
            let (rho, boss) = crown_of(gm, k);
            if r >= gm {
                return Hit::stone(r - gm);
            }
            if r < boss {
                let found = roundel_hit(d, boss, foil_for(boss, 4), up, ring, (role::BOSS, role::MEDALLION), 0, base, true, false);
                return Hit { open: r - gm, lead: found.lead.min(boss - r), ..found };
            }
            let f: Folded = fold(d, k, false);
            let odd = k % 2 == 0 && f.copy % 2 == 1;
            let e = f.q - DVec2::new(gm - rho, 0.0);
            if e.length() < rho {
                let found = roundel_hit(e, rho, foil_for(rho, 4), 0.0, ring, (role::MEDALLION, role::LOBE), 8, base + f.copy, f.right, odd);
                return Hit { open: r - gm, lead: found.lead.min(rho - e.length()), ..found };
            }
            let out = (r > gm - rho) as u32;
            Hit { open: r - gm, lead: (e.length() - rho).min(r - boss), code: code(role::GROUND, ring, out, false), piece: key(ring, role::GROUND, out, base + gap(&f, k), 0) }
        }
    }
}

/// The glass round a rose, on an arched window's ground or a box's face:
/// roundels on a lattice of triangles (each row half a pitch along from
/// the next), a little apart, the ground between them leaded into curved
/// triangles along the lines between their middles; two colours row by
/// row, a roundel's glass about a piece and a half across.
fn field_hit(radius: f64, d: DVec2, piece: f64) -> Hit {
    let p = (1.5 * piece).max(LEAST_FIGURE + 4.0);
    let rise = p * 3f64.sqrt() / 2.0;
    let g = 0.4 * p;
    let open = -(d.length() - radius).max(0.01);
    // (from the place's mirror image on the right: the lattice is its own mirror image, a column on the middle line)
    let at = DVec2::new(d.x.abs(), d.y);
    let centre = |i: i64, j: i64| DVec2::new((i as f64 + if j % 2 != 0 { 0.5 } else { 0.0 }) * p, j as f64 * rise);
    let (i0, j0) = ((at.x / p).floor() as i64, (at.y / rise).floor() as i64);
    let mut near: Vec<(f64, i64, i64)> = Vec::with_capacity(20);
    for j in j0 - 1..=j0 + 2 {
        for i in i0 - 2..=i0 + 2 {
            near.push(((at - centre(i, j)).length(), i, j));
        }
    }
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    // (a middle's place across in half pitches, signed, to tell a shape on the middle line from one beside it)
    let across = |i: i64, j: i64| 2 * i + (j % 2 != 0) as i64;
    let side = (d.x > 0.0) as u32;
    let (e, i, j) = near[0];
    if e < g {
        let id = ((j + 4096) as u32) << 8 | across(i, j).unsigned_abs() as u32;
        return Hit { open, lead: g - e, code: code(role::FIELD, 14, 0, j.rem_euclid(2) == 1), piece: key(14, role::FIELD, 0, id, if across(i, j) == 0 { 0 } else { side }) };
    }
    // (the curved triangle of the three nearest middles, its lead along their sides where they cross the ground)
    let mut lead = e - g;
    for (a, b) in [(0, 1), (1, 2), (0, 2)] {
        let (pa, pb) = (centre(near[a].1, near[a].2), centre(near[b].1, near[b].2));
        lead = lead.min((at - pa).perp_dot((pb - pa).normalize()).abs());
    }
    let mut ids: Vec<(i64, i64)> = near[..3].iter().map(|t| (t.2, across(t.1, t.2))).collect();
    ids.sort_unstable();
    let mut mirrored: Vec<(i64, i64)> = ids.iter().map(|&(j, a)| (j, -a)).collect();
    mirrored.sort_unstable();
    let id = ids.iter().fold(0u64, |h, &(j, a)| mix(h, ((j + 4096) as u64) << 16 | a.unsigned_abs())) as u32 & 0x3ffff;
    Hit { open, lead, code: code(role::FIELD, 14, 1, false), piece: key(14, role::FIELD, 1, id, if ids == mirrored { 0 } else { side }) }
}

/// An arch of a window's tracery, in cells: its middle `x`, half width
/// `w`, springing `y`, its head two arcs of radius `r` struck from the
/// springing line (`r = w` a semicircle, `r = 2w` equilateral), its shaft
/// straight down from the springing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arch {
    pub x: f64,
    pub w: f64,
    pub y: f64,
    pub r: f64,
}

impl Arch {
    /// How far `p` is outside the arch: its shaft's sides below the
    /// springing, the two arcs above.
    pub fn outside(&self, p: DVec2) -> f64 {
        let u = p.x - self.x;
        if p.y <= self.y {
            return u.abs() - self.w;
        }
        let k = self.r - self.w;
        DVec2::new(u + k, p.y - self.y).length().max(DVec2::new(u - k, p.y - self.y).length()) - self.r
    }

    /// The arch's two halves, each a like arch half as wide on the same
    /// springing, touching at its middle (geometric tracery: Havemann and
    /// Fellner, "Generative parametric design of Gothic window tracery",
    /// 2004).
    fn halves(&self) -> [Arch; 2] {
        let w = self.w / 2.0;
        [Arch { x: self.x - w, w, y: self.y, r: self.r / 2.0 }, Arch { x: self.x + w, w, y: self.y, r: self.r / 2.0 }]
    }

    /// The roundel over the two halves: touching both their heads outside
    /// and the arch's inside, its middle on the arch's middle line. Its
    /// height above the springing and its radius, from the two tangencies
    /// `|c - a| = R - rho` and `|c - b| = R / 2 + rho` with `a` and `b`
    /// the arcs' centres.
    fn roundel(&self) -> (f64, f64) {
        let (big, small) = (self.r, self.r / 2.0);
        let a = big - self.w;
        let rho = (big * big - small * small - a * a + small * small) / (2.0 * (big + small));
        (((big - rho).powi(2) - a * a).max(0.0).sqrt(), rho)
    }
}

/// A light's interior that a picture may fill: the user (2026-11-23)
/// wants real lights' scenes, drawn by the Pictorial family, in the
/// tracery this subject draws by rule. Its glass is inside `arch` (in the
/// canvas's cells, y up from its bottom row), `border` in from its
/// outline and above `sill`. Until a picture fills it, it is glazed with
/// [`mosaic`] inside a border. The lights of one window can take one
/// scene across all of them behind the mullions (each slot shows the part
/// of the scene behind it) or a picture each: `index` counts them from
/// the left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    pub index: u32,
    pub arch: Arch,
    pub border: f64,
    pub sill: f64,
}

impl Slot {
    /// Whether the middle of cell `(x, y)` of the canvas is in the slot's
    /// glass, inside its border.
    pub fn contains(&self, x: usize, y: usize) -> bool {
        let p = DVec2::new(x as f64 + 0.5, y as f64 + 0.5);
        self.arch.outside(p) + self.border < 0.0 && p.y > self.sill + self.border
    }
}

/// A tall arched window's tracery (see [`Window::Lancets`]): its arch
/// split in two again and again, a roundel over each two halves, the rose
/// in the first, the lancets the last halves.
struct Tracery {
    main: Arch,
    depth: u32,
    stone: f64,
    /// the rose in the first roundel
    rose: Plan,
    /// what each later level's roundels hold
    figures: [Option<(Medallion, u32)>; 4],
    piece: f64,
}

/// The stone round a tracery's halves and roundels at `level`: two
/// stones where the arch first splits, one below.
fn bar(level: u32, s: f64) -> f64 {
    if level == 0 { 2.0 * s } else { s }
}

impl Tracery {
    /// The tracery of a tall arch whose own arch is `main`, its rose of
    /// `design` (see [`Window::Lancets`]): as many splits as keep each
    /// lancet 13 cells across or more, up to three (eight lancets).
    fn of(main: Arch, design: &Design, s: f64, piece: f64) -> Tracery {
        let depth = (0..=3u32).rev().find(|&d| main.w / f64::from(1 << d) >= 6.5).unwrap_or(0);
        let rho = main.roundel().1;
        let rose = plan(design, rho, s);
        let mut figures = [None; 4];
        let mut arch = main;
        for (level, figure) in figures.iter_mut().enumerate() {
            arch = arch.halves()[0];
            let g = arch.roundel().1 - bar(level as u32 + 1, s) / 2.0;
            *figure = [6, 4].into_iter().find(|&k| { let (r, b) = crown_of(g, k); shows(r - 0.5) && shows(b - 0.5) }).map(|k| (Medallion::Crown, k)).or_else(|| shows(lobe(g, 4)).then_some((Medallion::Foiled, 4)));
        }
        Tracery { main, depth, stone: s, rose, figures, piece }
    }

    /// The lancets' slots, from the left, in the canvas's cells about
    /// its middle `centre`.
    fn slots(&self, centre: f64, bottom: f64) -> Vec<Slot> {
        let n = 1u32 << self.depth;
        let w = self.main.w / f64::from(n);
        let b = if self.depth == 0 { 0.0 } else { bar(self.depth - 1, self.stone) };
        (0..n).map(|i| {
            let arch = Arch { x: centre + self.main.x - self.main.w + w * (2 * i + 1) as f64, w, y: self.main.y + bottom, r: self.main.r / f64::from(n) };
            Slot { index: i, arch, border: b / 2.0 + border(w - b / 2.0), sill: bottom + self.stone / 2.0 }
        }).collect()
    }

    /// What a place `p` is, its `x` from the window's middle line
    /// (never negative: the place's mirror image on the right) and `y`
    /// up from its bottom, `side` 1 where the place was right of the
    /// middle.
    fn hit(&self, p: DVec2, side: u32) -> Hit {
        let s = self.stone;
        let mut arch = self.main;
        let mut open = (s / 2.0 - p.y).max(arch.outside(p));
        let mut node = 1u32;
        for level in 0..self.depth {
            let b = bar(level, s);
            let half = arch.halves()[(p.x >= arch.x) as usize];
            let into = half.outside(p);
            if into < 0.0 {
                open = open.max(into + b / 2.0);
                node = 2 * node + (p.x >= arch.x) as u32;
                arch = half;
                continue;
            }
            let (c, rho) = arch.roundel();
            let e = p - DVec2::new(arch.x, arch.y + c);
            let ring = 9 + level as usize;
            if e.length() < rho {
                let found = if level == 0 {
                    // (the rose is its own mirror image: drawn from the place, not its image on the right)
                    rose_hit(&self.rose, DVec2::new(if side == 1 { e.x } else { -e.x }, e.y), self.piece)
                } else {
                    medallion_hit(rho - b / 2.0, self.figures[level as usize - 1], ring, 2 * node + side, e)
                };
                let open = open.max(found.open);
                return if open >= 0.0 { Hit::stone(open) } else { Hit { open, ..found } };
            }
            // the spandrels: above the roundel, beside it each side, and under it between the halves' heads
            let spandrel = open.max(b / 2.0 - into).max(b / 2.0 - (e.length() - rho));
            if spandrel >= 0.0 {
                return Hit::stone(spandrel);
            }
            let (top, low) = (c.atan2(arch.r - arch.w), (-c).atan2(arch.r / 2.0));
            let a = e.y.atan2(e.x.abs());
            let region = if a > top { 0 } else if a < low { 2 } else { 1 };
            let beside = if region == 1 { 1 + (e.x > 0.0) as u32 } else { 0 };
            let side = if level == 0 && region != 1 { 0 } else { side };
            return Hit { open: spandrel, lead: f64::INFINITY, code: code(role::SPANDREL, ring, region, false), piece: key(ring, role::SPANDREL, 4 * region + beside, node, side) };
        }
        // a lancet: its border, a piece each side, and its slot inside, glazed with the mosaic until a picture fills it
        if open >= 0.0 {
            return Hit::stone(open);
        }
        const RING: usize = 13;
        let b = if self.depth == 0 { 0.0 } else { bar(self.depth - 1, s) };
        let edge = border(arch.w - b / 2.0);
        let odd = node % 2 == 1;
        let lside = (p.x > arch.x) as u32;
        if open > -edge {
            return Hit { open, lead: open + edge, code: code(role::BORDER, RING, 0, odd), piece: key(RING, role::BORDER, lside, node, side) };
        }
        let slot = |l: DVec2| { let q = DVec2::new(arch.x + l.y, l.x + s / 2.0 + edge); -(arch.outside(q) + b / 2.0 + edge).max(s / 2.0 + edge - q.y) };
        let (m, part, (i, j)) = mosaic(DVec2::new(p.y - s / 2.0 - edge, p.x - arch.x), pitch(self.piece), slot);
        // (the diamonds on the middle line one colour, those beside it another, the roundels a third: a pattern)
        let (role, sub) = match part { 1 => (role::MOSAIC, (i / 2).rem_euclid(2) as u32), 2 => (role::LANCET, 1 + (j != 0) as u32), _ => (role::LANCET, 0) };
        Hit { open, lead: m.min(-open - edge), code: code(role, RING, sub, odd), piece: key(RING, role, part + 4 * (i + 8).max(0) as u32, node * 64 + (j + 32).max(0) as u32, side) }
    }
}

/// A lancet's border, inside its stone, for glass `hw` cells either side
/// of its middle: a band of glass a quarter of that, 3 to 5 cells, where
/// the lancet is 15 across or more; else none.
fn border(hw: f64) -> f64 {
    if hw >= 7.5 { (0.25 * hw).clamp(3.0, 5.0) } else { 0.0 }
}

/// The arch of an arched canvas, in its cells from its middle and bottom:
/// its half width the canvas's, its arcs fitted through its top and the
/// row where it is half as wide (a pointed head narrows slowly at first,
/// so its springing is not where the rows first narrow): with `d` the
/// height of the top above the springing and `e` that of the half-width
/// row, `d^2 = 2Rw - w^2` and `e^2 = Rw - w^2/4`, the arcs' radius `R`
/// found by halving from `d - e`, the gap measured, which grows with `R`;
/// a semicircle where the head is that round or rounder.
fn arch_of(canvas: &Canvas, place: &Place) -> Arch {
    let (cw, ch) = (canvas.w, canvas.h);
    let w = place.half;
    let width = |y: usize| (0..cw).filter(|&x| canvas.inside[x + cw * y]).count() as f64;
    let bottom = place.bottom as usize;
    let top = place.tall * w;
    let half_row = (bottom..ch).find(|&y| width(y) > 0.0 && width(y) <= w).map_or(top, |y| (y - bottom) as f64 + 0.5);
    let gap = |r: f64| (2.0 * r * w - w * w).sqrt() - (r * w - w * w / 4.0).sqrt();
    let target = top - half_row;
    let r = if target <= gap(w) {
        w
    } else {
        let (mut lo, mut hi) = (w, 40.0 * w);
        for _ in 0..60 {
            let mid = (lo + hi) / 2.0;
            if gap(mid) < target { lo = mid } else { hi = mid }
        }
        lo
    };
    Arch { x: 0.0, w, y: top - (2.0 * r * w - w * w).sqrt(), r }
}

/// The radius, in cells, a cathedral rose is laid out at on a face `size`
/// microbricks across: as a Floral rose is (see
/// [`super::stained::rose_reach`]), without a border, since tracery has
/// none.
pub fn reach(outline: Outline, size: i32, lead: i32) -> f64 {
    super::stained::rose_reach(outline, size, lead, 0)
}

/// The slots of a cathedral window's lights (see [`Slot`]), in the
/// canvas's cells: a tall arched window's lancets; none for a rose alone.
pub fn slots(canvas: &Canvas, glass: &super::Glass) -> Vec<Slot> {
    let Some(place) = Place::of(canvas) else { return Vec::new() };
    if canvas.outline != Outline::Arched || place.tall <= 2.2 || glass.window != Window::Lancets {
        return Vec::new();
    }
    let s = stone(glass.lead) + (canvas.orders.max(1) - 1) as f64;
    Tracery::of(arch_of(canvas, &place), &Design::of(glass.seed), s, glass.piece.max(4) as f64).slots(place.centre, place.bottom)
}

/// The Cathedral subject on `canvas` (see the module's notes): the rose at
/// the middle of a round window or a box's face; on a tall arched window
/// the arch's own tracery with the rose in its head, or the rose on
/// glazed ground, as `window` says.
pub(super) fn draw(canvas: &Canvas, place: &Place, glass: &super::Glass) -> Drawn {
    let (w, h) = (canvas.w, canvas.h);
    // (half a cell more stone each side for each order past the first: see `Canvas::orders`)
    let s = stone(glass.lead) + (canvas.orders.max(1) - 1) as f64;
    let piece = glass.piece.max(4) as f64;
    let design = Design::of(glass.seed);
    let nominal = reach(canvas.outline, canvas.size, glass.lead);
    let tall = canvas.outline == Outline::Arched && place.tall > 2.2;
    let tracery = (tall && glass.window == Window::Lancets).then(|| Tracery::of(arch_of(canvas, place), &design, s, piece));
    // (the rose's middle and the room it has, in the picture's units: at the head of a tall window, else at the middle)
    let (cy, room) = if tall { (place.tall - 1.0, 0.92) } else { (place.tall / 2.0, (place.tall / 2.0).min(1.0) * if canvas.outline == Outline::Round { 1.0 } else { 0.96 }) };
    // (a round window's rim is the rose's outer circle of stone, so the rose reaches it with its glass: a circle of
    // its own inside the rim was a second band of dark round the window)
    let radius = nominal.min(room * place.half).max(8.0) + if canvas.outline == Outline::Round { s } else { 0.0 };
    // (planned at the size the window is said to be, drawn in the room it has: the two differ by a cell or two)
    let first = plan(&design, nominal, s);
    let k = radius / first.radius;
    let plan = first.scaled(k);
    let hit = |at: DVec2| -> Hit {
        if let Some(t) = &tracery {
            let x = at.x - place.centre;
            return t.hit(DVec2::new(x.abs(), at.y - place.bottom), (x > 0.0) as u32);
        }
        // (`at` in the canvas's cells; the picture's units and the rose's cells from it)
        let p = DVec2::new((at.x - place.centre) / place.half, (at.y - place.bottom) / place.half);
        let d = (p - DVec2::new(0.0, cy)) * place.half;
        if d.length() < radius { rose_hit(&plan, d, piece) } else { field_hit(plan.radius, d, piece) }
    };
    let mut drawn = Drawn::new(w, h, 0);
    let mut codes: Vec<u32> = Vec::new();
    let mut group_of = |code: u32| match codes.iter().position(|c| *c == code) {
        Some(g) => g as u32,
        None => {
            codes.push(code);
            codes.len() as u32 - 1
        }
    };
    for i in (0..w * h).filter(|&i| canvas.inside[i]) {
        let at = DVec2::new((i % w) as f64 + 0.5, (i / w) as f64 + 0.5);
        let found = hit(at);
        if found.open >= 0.0 {
            drawn.group[i] = STONE;
            // (a cell of a line of stone: the glass nearest its middle, a little way past the stone's edge straight
            // away from it, which shows where the lead's layer leaves part of the cell open; either side's
            // where the middle is midway, as on the mirror line, whose two sides are of one colour group)
            if found.open < s {
                let e = 1e-3;
                let open = |d: DVec2| hit(at + d).open;
                let (x, y) = (DVec2::new(e, 0.0), DVec2::new(0.0, e));
                let mut g = DVec2::new(open(x) - open(-x), open(y) - open(-y)) / (2.0 * e);
                if g.length() < 0.5 {
                    g = DVec2::new(open(x) - found.open, open(y) - found.open) / e;
                }
                if g.length() > 0.5 {
                    let near = hit(at - g.normalize() * (found.open + 0.25));
                    if near.open < 0.0 {
                        drawn.behind[i] = group_of(near.code);
                    }
                }
            }
            continue;
        }
        drawn.group[i] = group_of(found.code);
        drawn.piece[i] = found.piece;
    }
    // the groups: each a symmetry orbit, preferring its role's family, apart from those across a stone or a lead from it
    drawn.groups = codes.iter().map(|c| preferred(design.scheme, *c)).collect();
    for y in 0..h {
        for x in 0..w {
            let a = drawn.group[x + w * y];
            if a == OUTSIDE || a == STONE {
                continue;
            }
            for (dx, dy) in [(1, 0), (0, 1)] {
                // (the next glass along, past at most four cells of stone)
                for step in 1..=5 {
                    let (nx, ny) = (x + dx * step, y + dy * step);
                    if nx >= w || ny >= h {
                        break;
                    }
                    let b = drawn.group[nx + w * ny];
                    if b == OUTSIDE {
                        break;
                    }
                    if b != STONE {
                        if b != a && !drawn.groups[a as usize].apart.contains(&(b as usize)) {
                            drawn.groups[a as usize].apart.push(b as usize);
                        }
                        break;
                    }
                }
            }
        }
    }
    // the lead's own layer: how far each place is outside the stone and the lead, on a lattice of half cells.
    // Each line of it, lead or stone, is a cell wide along the axis nearer its normal and not across it, a
    // band |n.p - c| < w max(|nx|, |ny|) / 2: so every cell it crosses is cut by one of its edges and not
    // both, and is laid as one wedge or ramp with the glass beside it (a band a cell wide across at 45
    // degrees is 1.41 along each axis, cut both sides in most cells, and was laid as a staircase of cubes
    // and gaps); and two cells side by side with their middles either side of it have the middle of the
    // edge between them inside it, so the lead still covers every change of colour.
    let half_lead = glass.lead as f64 / 2.0;
    let (fw, fh) = (2 * w + 1, 2 * h + 1);
    let mut ridge = vec![0f32; fw * fh];
    // (how much narrower a line is across than along the axis nearer its normal: the normal's largest part, from
    // the slopes of `f` each way, a side's slope where the other crosses a kink; a whole number of 256ths, so that
    // a place and its mirror image, whose slopes may differ in the last bit, agree)
    const EPS: f64 = 1e-3;
    let axial = |f: &dyn Fn(&Hit) -> f64, at: DVec2, here: &Hit| -> f64 {
        let v = f(here);
        let slope = |d: DVec2| { let (a, b) = (f(&hit(at + d)), f(&hit(at - d))); (a - v).abs().max((v - b).abs()) / EPS };
        let (gx, gy) = (slope(DVec2::new(EPS, 0.0)), slope(DVec2::new(0.0, EPS)));
        let n = gx.hypot(gy);
        if !n.is_finite() || !(0.5..=1.5).contains(&n) { 1.0 } else { (gx.max(gy) / n * 256.0).round() / 256.0 }
    };
    for j in 0..fh {
        for i in 0..fw {
            let at = DVec2::new(i as f64 / 2.0, j as f64 / 2.0);
            // (a point on a cell's edge is in the face where either cell beside it is, so that the layer is its own mirror image)
            let cells = |k: usize, n: usize| if k % 2 == 1 { k / 2..k / 2 + 1 } else { k / 2 - (k > 0) as usize..(k / 2 + 1).min(n) };
            let inside = cells(j, h).any(|y| cells(i, w).any(|x| canvas.inside[x + w * y]));
            ridge[i + fw * j] = if !inside {
                -1.0
            } else {
                let found = hit(at);
                // (the stone's edges drawn in by as much as its lines are narrower along the axis than across)
                let shrink = if found.open.abs() < s { s / 2.0 * (1.0 - axial(&|h: &Hit| h.open, at, &found)) } else { 0.0 };
                if found.open >= 0.0 {
                    (shrink - found.open) as f32
                } else {
                    let lead = if found.lead - half_lead < -found.open + shrink { found.lead - half_lead * axial(&|h: &Hit| h.lead, at, &found) } else { f64::INFINITY };
                    (-found.open + shrink).min(lead) as f32
                }
            };
        }
    }
    drawn.ridge = Some(ridge);
    drawn
}

/// Every piece of `picture` with fewer than 3 cells clear of every other
/// piece made stone: a sliver where a curve of the tracery grazes a cut,
/// too small to read, and all lead once the lead is laid. Measured by the
/// cells beside no other piece, which a piece and its mirror image have
/// alike (the lead itself lies on the low side of each edge, and would
/// not keep the window its own mirror image).
pub(super) fn stone_slivers(picture: &mut super::stained::Picture) {
    let (w, h) = (picture.w, picture.h);
    let mut clear = vec![0u32; picture.colour.len()];
    for y in 0..h {
        for x in 0..w {
            let p = picture.piece[x + w * y];
            if p == OUTSIDE || picture.colour[p as usize] == 0 {
                continue;
            }
            let other = |nx: usize, ny: usize| nx < w && ny < h && { let q = picture.piece[nx + w * ny]; q != OUTSIDE && q != p && picture.colour[q as usize] != 0 };
            if !(other(x.wrapping_sub(1), y) || other(x + 1, y) || other(x, y.wrapping_sub(1)) || other(x, y + 1)) {
                clear[p as usize] += 1;
            }
        }
    }
    let stoned: Vec<bool> = clear.iter().zip(&picture.colour).map(|(n, c)| *n < 3 && *c != 0).collect();
    for (p, _) in stoned.iter().enumerate().filter(|(_, s)| **s) {
        picture.colour[p] = 0;
    }
    // (and lead in the lead's own layer over the whole of each of their cells, so that the glass behind is covered)
    let fw = 2 * w + 1;
    if let Some(ridge) = picture.ridge.as_mut() {
        for i in (0..w * h).filter(|&i| picture.piece[i] != OUTSIDE && stoned[picture.piece[i] as usize]) {
            let (x, y) = (i % w, i / w);
            for j in 2 * y..=2 * y + 2 {
                for k in 2 * x..=2 * x + 2 {
                    ridge[k + fw * j] = ridge[k + fw * j].min(-0.6);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Any two of the first seeds' designs differ in at least two of the
    /// eight structural choices, block by block.
    #[test]
    fn every_two_seeds_of_a_block_differ_in_two_choices() {
        for block in 0..3 {
            let designs: Vec<Design> = (block * BLOCK..(block + 1) * BLOCK).map(Design::of).collect();
            for (i, a) in designs.iter().enumerate() {
                for (j, b) in designs.iter().enumerate().skip(i + 1) {
                    assert!(a.differences(b) >= 2, "seeds {} and {}: {a:?} {b:?}", block * BLOCK + i as u64, block * BLOCK + j as u64);
                }
            }
        }
    }

    /// A rose never has less at twice the size (at one size more rings
    /// may be traded for richer foils, or the rim for a second ring, but
    /// not as it doubles), from some size has all its design has, and has
    /// three times the openings at 200 cells that it has at 14.
    #[test]
    fn a_rose_gains_detail_as_it_grows() {
        for seed in 0..32 {
            let design = Design::of(seed);
            let openings = |r: i32| plan(&design, r as f64, stone(1)).openings();
            for radius in 10..120 {
                assert!(openings(2 * radius) >= openings(radius), "seed {seed}: {} at {} after {} at {radius}", openings(2 * radius), 2 * radius, openings(radius));
            }
            // (a figure 6 across, a trefoil's lobe in a roundel between two heads among them, needs a large rose)
            let full = full_from(&design, stone(1));
            assert!(full < 400, "seed {seed}: full only from {full}: {:?}", plan(&design, 399.0, stone(1)).missing);
            assert!(openings(200) >= 3 * openings(14), "seed {seed}");
        }
    }

    /// The pieces of glass a drawing `hit` makes of the square `half`
    /// cells either side of its middle, sampled four to a cell's side
    /// (the tracery's own shapes, not the cells': a circle 8 cells
    /// across is a near-square of cells, its corners cut), the lead
    /// half a cell either side of its line left out; and which of them
    /// reach within a cell of the window's edge (`edge`, how far a place
    /// is inside it).
    fn sampled(hit: impl Fn(DVec2) -> Hit, half: f64, edge: impl Fn(DVec2) -> f64) -> (std::collections::HashMap<u64, Vec<DVec2>>, std::collections::HashMap<u64, u32>) {
        let n = (8.0 * half) as i32;
        let (mut pieces, mut rim) = (std::collections::HashMap::<u64, Vec<DVec2>>::new(), std::collections::HashMap::new());
        for j in 0..n {
            for i in 0..n {
                let p = DVec2::new(i as f64 + 0.5, j as f64 + 0.5) / 4.0 - DVec2::splat(half);
                let found = hit(p);
                if found.open < 0.0 && found.lead > 0.5 && edge(p) > 0.0 {
                    pieces.entry(found.piece).or_default().push(p);
                    // (the piece's code, or none where it reaches the window's edge)
                    let code = rim.entry(found.piece).or_insert(found.code);
                    if edge(p) < 1.0 {
                        *code = u32::MAX;
                    }
                }
            }
        }
        (pieces, rim)
    }

    /// Whether the samples `p` (each a quarter cell square) of a piece
    /// make a near-rectangle: filling 85 per cent or more of the least
    /// rectangle round them at any angle, and reaching all four of its
    /// corners within a tenth of its shorter side. A rectangle fills its
    /// rectangle to the corners; a round or pointed head leaves two
    /// corners empty, a roundel, a foil or a petal all four, a curved
    /// triangle at least one.
    fn near_rectangle(p: &[DVec2]) -> bool {
        let corners: Vec<DVec2> = p.iter().flat_map(|c| [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)].map(|(a, b)| *c + DVec2::new(a, b) / 8.0)).collect();
        let mut best = (f64::INFINITY, DVec2::X, [0.0; 4]);
        for deg in 0..180 {
            let u = DVec2::from_angle((deg as f64 / 2.0).to_radians());
            let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
            for c in &corners {
                let (a, b) = (c.dot(u), c.perp_dot(u));
                lo = [lo[0].min(a), lo[1].min(b)];
                hi = [hi[0].max(a), hi[1].max(b)];
            }
            let area = (hi[0] - lo[0]) * (hi[1] - lo[1]);
            if area < best.0 {
                best = (area, u, [lo[0], lo[1], hi[0], hi[1]]);
            }
        }
        let (area, u, [a0, b0, a1, b1]) = best;
        let reach = 0.1 * (a1 - a0).min(b1 - b0);
        let v = DVec2::new(u.y, -u.x);
        let fill = p.len() as f64 / 16.0 / area;
        fill >= 0.85 && [(a0, b0), (a1, b0), (a0, b1), (a1, b1)].iter().all(|&(a, b)| corners.iter().any(|c| (*c - (u * a + v * b)).length() <= reach))
    }

    /// No glass piece of a cathedral window is a near-rectangle (the
    /// user, 2026-11-23: "I don't like the equal-size squares in the
    /// cathedral window. The whole pattern should use rounded forms even
    /// in the middle"): not in the rose of eight seeds at four sizes, nor
    /// in the tracery of an arched window of lancets, but where the
    /// window's own edge cuts a piece (see [`near_rectangle`]). Pieces of
    /// under 4 cells are left out: the drawing makes them stone.
    #[test]
    fn no_piece_of_a_cathedral_window_is_a_near_rectangle() {
        let mut bad = Vec::new();
        let mut check = |name: String, (pieces, codes): (std::collections::HashMap<u64, Vec<DVec2>>, std::collections::HashMap<u64, u32>)| {
            let found: Vec<(u32, DVec2)> = pieces.iter().filter(|(k, p)| p.len() >= 64 && codes[k] != u32::MAX && near_rectangle(p)).map(|(k, p)| (codes[k] >> 4, p.iter().sum::<DVec2>() / p.len() as f64)).collect();
            if !found.is_empty() {
                bad.push(format!("{name}: {} near-rectangles (role and ring, middle) {:?}", found.len(), &found[..found.len().min(3)]));
            }
        };
        for seed in 1..=8 {
            for r in [16.0, 28.0, 40.0, 60.0, 90.0] {
                let plan = plan(&Design::of(seed), r, stone(1));
                check(format!("seed {seed} radius {r}"), sampled(|d| rose_hit(&plan, d, 8.0), r, |d| r - 1.0 - d.length()));
            }
        }
        for seed in 1..=4 {
            for w in [30.0, 60.0] {
                let main = Arch { x: 0.0, w, y: 2.2 * w, r: 1.6 * w };
                let tracery = Tracery::of(main, &Design::of(seed), stone(1), 8.0);
                let hit = |p: DVec2| { let at = p + DVec2::new(0.0, 2.0 * w); tracery.hit(DVec2::new(at.x.abs(), at.y), (at.x > 0.0) as u32) };
                check(format!("seed {seed} arch {w}"), sampled(hit, 2.0 * w, |p| -main.outside(p + DVec2::new(0.0, 2.0 * w)).min(p.y + 2.0 * w)));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
