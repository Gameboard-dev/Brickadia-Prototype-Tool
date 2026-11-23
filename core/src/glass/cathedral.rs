//! The Cathedral subject: a great rose window's tracery, drawn by rule
//! (the user, 2026-11-23: "the clover-shapes around the rim, the central
//! shapes and the inner outline of the larger circular main window in a
//! Cathedral. This is a consistent outline"; the reference is a rose over
//! lancets, in brickloft-notes, never the repo).
//!
//! Three layers, each from the one before:
//!
//! 1. **A grammar** ([`Design`]): the seed chooses the rose's structure,
//!    not its noise: the spokes (6 to 16), the central medallion (a foil,
//!    a rosette of petals or a wheel), wheel or petal lights, their heads
//!    (round, pointed, trefoil, or twin lights with a roundel over them),
//!    a second ring (lights doubled, or roundels), what fills the
//!    spandrels (stone, glass or a roundel), the rim's band (roundels
//!    touching, roundels spaced on glass, or an arcade of small lights)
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
//!    a stone or a lead from each other are kept apart. Inside an opening
//!    the glass is cut along circles concentric with the rose and round a
//!    foil's centre, so its lead is symmetric with it. The same distances
//!    give the lead's own layer its smooth outline (`Picture::ridge`),
//!    laid in ramps and wedges in front of the glass.
//!
//! On an arched window the rose sits in the head; Window type says what
//! is below it (see [`Window`]): a row of lancets under a transom, as a
//! cathedral's west front has under its rose, or glazed ground.

use std::f64::consts::{PI, TAU};

use super::palette::Group;
use super::stained::{mix, Canvas, Drawn, Outline, Place, BLUE, DEEP, EMERALD, GOLD, OUTSIDE, RUBY, STONE, VIOLET};
use super::tracery::{between_spokes, disc, fold, foil, gap, lobe, springing, vesica, Folded};
use glam::DVec2;

pub use super::tracery::Head;

/// What a filled arch's cathedral window is, below its rose: the user
/// (2026-11-22) wanted cathedral windows as types on the filled Arch, and
/// not a form of their own. A round window or a box's face is a rose
/// alone, whatever this says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    /// The rose in the head over a row of pointed lancets under a stone
    /// transom, as in the reference of a rose over lancets.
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
    /// a boss ringed by pieces between spokes of lead
    Wheel,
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
    /// roundels apart, on glass
    Spaced,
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
            medallion: [Medallion::Foiled, Medallion::Rosette, Medallion::Wheel][pick(2, 3)],
            petals: pick(3, 10) < 3,
            head: [Head::Round, Head::Pointed, Head::Trefoil, Head::Twin][pick(4, 4)],
            second: [Second::None, Second::Lights, Second::Lights, Second::Roundels][pick(5, 4)],
            spandrel: [Spandrel::Glass, Spandrel::Roundel, Spandrel::Foiled][pick(6, 3)],
            rim: [Rim::Tangent, Rim::Spaced, Rim::Arcade][pick(7, 3)],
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
            let each = match ring.kind {
                Kind::Lights(Head::Twin) => 3,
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
            Rim::Spaced => {
                let band = 0.22 * edge;
                let at = edge - band / 2.0;
                let rho = (band / 2.0).min(at * h.sin()) * 0.86;
                Ring { inner: edge - band, outer: edge, count: (count / 2).max(design.spokes), kind: Kind::Roundels(design.foil), at, glass: rho - s / 2.0, spandrel: Spandrel::Glass, ground: true, ..blank }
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
            (ring.outer_roundel, ring.inner_roundel) = spandrel_roundels(&ring, s);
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
        Medallion::Wheel => (TAU * 0.7 * gm / k as f64 - 1.0 >= LEAST_OPENING && 0.65 * gm - s / 2.0 >= LEAST_OPENING).then_some((Medallion::Wheel, k)),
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
            if head == Head::Twin && w < LEAST_OPENING + s {
                ring.kind = Kind::Lights(Head::Pointed);
                missing.push("twin lights with roundels in their heads");
            }
            if head == Head::Trefoil && w < LEAST_OPENING {
                ring.kind = Kind::Lights(Head::Round);
                missing.push("trefoil heads");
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
    pub const MEDAL: u32 = 12;
    pub const CUSP: u32 = 13;
    pub const BORDER: u32 = 14;
    pub const COUNT: usize = 15;
}

/// The colours the parts prefer, by role, a scheme to a design, each led
/// by deep blue and violet with jewels (ruby, gold, emerald) for the
/// figures, as the user asked (2026-11-23) and the reference shows: deep
/// blue ground with cobalt lights, ruby heads and gold at the middle;
/// violet ground with blue lights and ruby roundels; deep blue with violet
/// heads and emerald and gold figures. Each is a family to prefer and its
/// colour in it; the period's shares for a rose have the last word
/// (`palette::rose_shares`), so a later century pales them. By role:
/// boss, medallion, ground, light, head, oculus, spandrel, roundel, lobe,
/// field, lancet, medal, cusp, border (0 for none).
const SCHEMES: [[u8; role::COUNT]; 3] = [
    [0, GOLD, RUBY, DEEP, BLUE, RUBY, GOLD, VIOLET, BLUE, RUBY, DEEP, DEEP, RUBY, VIOLET, RUBY],
    [0, RUBY, GOLD, VIOLET, BLUE, DEEP, RUBY, DEEP, RUBY, BLUE, VIOLET, VIOLET, GOLD, DEEP, GOLD],
    [0, GOLD, EMERALD, DEEP, BLUE, VIOLET, EMERALD, RUBY, BLUE, GOLD, DEEP, BLUE, RUBY, VIOLET, EMERALD],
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

/// The glass of an opening cut across along circles concentric with the
/// rose, from `from` to `to`, into pieces of about `piece` (none under
/// [`LEAST_OPENING`]): which piece a place `r` out is in, and how far it
/// is from the nearest cut.
fn rows(r: f64, from: f64, to: f64, piece: f64) -> (u32, f64) {
    let len = to - from;
    let n = (len / piece).round().max(1.0).min((len / LEAST_OPENING).floor().max(1.0));
    let step = len / n;
    let j = ((r - from) / step).floor().clamp(0.0, n - 1.0);
    let cut = |k: f64| (r - (from + k * step)).abs();
    let lead = if n > 1.0 { (if j > 0.0 { cut(j) } else { f64::INFINITY }).min(if j < n - 1.0 { cut(j + 1.0) } else { f64::INFINITY }) } else { f64::INFINITY };
    (j as u32, lead)
}

/// A foil's or a plain roundel's glass, at `local` from its middle, glass
/// radius `g`, `k` lobes (0 plain) the first pointing at `turn`: its hit
/// as a part of ring `ri`, its centre in the first of `roles` and its
/// lobes (or a plain roundel's ring round a jewel) in the second, its
/// pieces keyed from `base` in the roundel's copy `copy`. `local` may be
/// folded across the line through the first lobe: `right` says which
/// side the place was on, so that two lobes mirroring each other are
/// two pieces.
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

/// What a place `d` cells from the rose's middle is (see [`Hit`]).
fn rose_hit(plan: &Plan, d: DVec2, piece: f64) -> Hit {
    let s = plan.stone;
    let r = d.length();
    if r < plan.centre + s / 2.0 {
        return medallion_hit(plan, d, piece);
    }
    let Some((ri, ring)) = plan.rings.iter().enumerate().find(|(_, ring)| r < ring.outer + s / 2.0) else { return Hit::stone(r - plan.radius) };
    let f = fold(d, ring.count, ring.staggered);
    let q = f.q;
    let h = PI / ring.count as f64;
    let odd = ring.alternate && !ring.staggered && f.copy % 2 == 1;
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
                let (j, lead) = rows(r, ring.inner + s / 2.0, ring.outer - s / 2.0, piece);
                // (split down its middle where each half is 3 across)
                let wide = ((ring.inner + ring.outer) / 2.0 * h.sin() - s / 2.0) * 0.92 >= LEAST_OPENING + 0.5;
                let (lead, side) = if wide { (lead.min(q.y), f.right as u32) } else { (lead, 0) };
                Hit { open, lead, code: code(role::LIGHT, ri, j % 2, odd), piece: key(ri, role::LIGHT, j, f.copy, side) }
            }
            Kind::Lights(head) => {
                let (sp, w) = springing(ring.outer - s / 2.0, h, s, head);
                let foot = ring.inner + s / 2.0;
                // (a twin's two lights are mirror images, two pieces; its roundel a foil where it has room)
                let side = if head == Head::Twin {
                    let (_, roundel, c, g) = super::tracery::twin(q, sp, w, s);
                    if roundel < 0.0 {
                        let k = if shows(lobe(g, 4)) { 4 } else if shows(lobe(g, 3)) { 3 } else { 0 };
                        return roundel_hit(q - c, g, k, 0.0, ri, (role::OCULUS, role::HEAD), 0, f.copy, f.right, odd);
                    }
                    f.right as u32
                } else {
                    0
                };
                // (the head its own piece where both it and the shaft below are 3 long)
                let rise = if head == Head::Twin { 0.5 * Head::Pointed.rise() * w } else { head.rise() * w };
                let headed = rise >= LEAST_OPENING && sp - foot >= LEAST_OPENING;
                if headed && q.x >= sp {
                    return Hit { open, lead: q.x - sp, code: code(role::HEAD, ri, 0, odd), piece: key(ri, role::HEAD, 0, f.copy, side) };
                }
                let top = if headed { sp } else { ring.outer - s / 2.0 };
                let half = |u: f64| u * h.tan() - s / 2.0 / h.cos();
                let (j, mut lead) = rows(q.x, foot, top, piece);
                if headed {
                    lead = lead.min(sp - q.x);
                }
                // (a medallion leaded into a wide light a little above its middle, the light's figure)
                if side == 0 {
                    let at = foot + 0.55 * (top - foot);
                    let m = 0.7 * half(at);
                    if shows(m - 1.0) && top - foot >= 3.0 * m {
                        let e = (q - DVec2::new(at, 0.0)).length();
                        if e < m {
                            return Hit { open, lead: m - e, code: code(role::MEDAL, ri, 0, odd), piece: key(ri, role::MEDAL, 0, f.copy, 0) };
                        }
                        lead = lead.min(e - m);
                    }
                }
                // (split down its middle where each half is 3 across)
                let side = if side == 0 && half((foot + top) / 2.0) >= LEAST_OPENING + 0.5 {
                    lead = lead.min(q.y);
                    f.right as u32
                } else {
                    side
                };
                Hit { open, lead, code: code(role::LIGHT, ri, j % 2, odd), piece: key(ri, role::LIGHT, j, f.copy, side) }
            }
        };
    }
    // the glass of a twin head round its two lights and its roundel, a piece each side
    if let Kind::Lights(Head::Twin) = ring.kind {
        let (sp, w) = springing(ring.outer - s / 2.0, h, s, Head::Twin);
        let arch = between_spokes(q, h, s).max(super::tracery::head(q, sp, w, Head::Pointed)).max(band);
        let inside = (s - open).max(arch);
        if inside < 0.0 {
            return Hit { open: inside, lead: q.y, code: code(role::HEAD, ri, 1, odd), piece: key(ri, role::HEAD, 1, f.copy, f.right as u32) };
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
                return roundel_hit(turned, g, k, 0.0, ri, (role::SPANDREL, role::SPANDREL), 16 * n as u32, between, f.right, false);
            }
        }
    }
    if ring.ground {
        if ground < 0.0 {
            // (a band of roundels on glass has its glass cut along the roundels' circle, inside and out)
            let (lead, out) = if matches!(ring.kind, Kind::Roundels(_)) { ((r - ring.at).abs(), (r > ring.at) as u32) } else { (f64::INFINITY, 0) };
            return Hit { open: ground, lead, code: code(role::SPANDREL, ri, out, false), piece: key(ri, role::SPANDREL, out, between, 0) };
        }
        near = near.min(ground);
    }
    Hit::stone(near)
}

/// The medallion: a foil, a rosette or a wheel inside its stone circle,
/// or a plain roundel where it has no room for one.
fn medallion_hit(plan: &Plan, d: DVec2, piece: f64) -> Hit {
    let s = plan.stone;
    let r = d.length();
    let gm = plan.centre - s / 2.0;
    let ring = 15;
    let up = PI / 2.0;
    match plan.medallion {
        None => {
            let hit = roundel_hit(d, gm, 0, up, ring, (role::BOSS, role::MEDALLION), 0, 0, true, false);
            if hit.open >= 0.0 { Hit::stone(hit.open) } else { hit }
        }
        Some((Medallion::Foiled, k)) => {
            // (not folded: each lobe is found where it is)
            let hit = roundel_hit(d, gm, k, up, ring, (role::BOSS, role::MEDALLION), 0, 0, true, false);
            if hit.open >= 0.0 { Hit::stone(hit.open) } else { hit }
        }
        Some((kind, k)) => {
            let boss = if kind == Medallion::Rosette { 0.4 * gm } else { 0.35 * gm };
            if r < boss - s / 2.0 {
                return Hit { open: r - (boss - s / 2.0), lead: f64::INFINITY, code: code(role::BOSS, ring, 0, false), piece: key(ring, role::BOSS, 0, 0, 0) };
            }
            let band = (boss + s / 2.0 - r).max(r - gm);
            let f: Folded = fold(d, k, false);
            let q = f.q;
            let odd = k % 2 == 0 && f.copy % 2 == 1;
            if kind == Medallion::Rosette {
                let mid = (boss + gm) / 2.0;
                let petal = vesica(q, boss + s / 2.0, gm, (mid * (PI / k as f64).sin() - s / 2.0) * 0.9).max(band);
                if petal < 0.0 {
                    return Hit { open: petal, lead: f64::INFINITY, code: code(role::MEDALLION, ring, 1, odd), piece: key(ring, role::MEDALLION, 1, f.copy, 0) };
                }
                let ground = (s - petal).max(band);
                if ground < 0.0 {
                    return Hit { open: ground, lead: f64::INFINITY, code: code(role::GROUND, ring, 0, false), piece: key(ring, role::GROUND, 0, gap(&f, k), 0) };
                }
                return Hit::stone(petal.min(band.abs()));
            }
            // (a wheel: its pieces between spokes of lead, the copies' edges)
            if band < 0.0 {
                let h = PI / k as f64;
                let lead = q.x * h.sin() - q.y * h.cos();
                let (j, rlead) = rows(r, boss + s / 2.0, gm, piece);
                return Hit { open: band, lead: lead.min(rlead), code: code(role::MEDALLION, ring, j % 2, odd), piece: key(ring, role::MEDALLION, j, f.copy, 0) };
            }
            Hit::stone(band)
        }
    }
}

/// The glass round a rose, on an arched window's ground or a box's face:
/// rings about the rose a piece and a half apart, cut by twice the rose's
/// spokes, two colours ring by ring.
fn field_hit(plan: &Plan, d: DVec2, piece: f64) -> Hit {
    let r = d.length();
    let pitch = 1.5 * piece;
    let j = ((r - plan.radius) / pitch).floor().max(0.0);
    let ring_lead = { let x = (r - plan.radius) - j * pitch; x.min(pitch - x) };
    let count = 2 * plan.spokes;
    let f = fold(d, count, false);
    let h = PI / count as f64;
    let spoke = f.q.x * h.sin() - f.q.y * h.cos();
    Hit { open: -(r - plan.radius).max(0.01), lead: ring_lead.min(spoke.abs()), code: code(role::FIELD, 14, 0, j as u32 % 2 == 1), piece: key(14, role::FIELD, j as u32, f.copy, 0) }
}

/// A place `(x, y)` cells across the lancets from their middle and up from
/// the window's bottom: `count` lancets side by side, a mullion of two
/// stones between (the structure, wide enough to read as stone beside the
/// lead's lines), each with an equilateral pointed head reaching `top`.
/// A lancet wide enough is glazed as a 13th-century light is: a border
/// round it, a foil in its head, and a column of medallions down it, a
/// roundel with a jewel and a quatrefoil in turn, on a ground cut between
/// them; a narrow one in rows a piece and a half apart.
fn lancet_hit(x: f64, y: f64, half: f64, count: u32, s: f64, top: f64, piece: f64) -> Hit {
    const RING: usize = 13;
    if count == 0 {
        return Hit { open: -1.0, lead: f64::INFINITY, code: code(role::FIELD, 14, 0, false), piece: key(14, role::FIELD, 0, 0, 0) };
    }
    let pitch = 2.0 * half / count as f64;
    let mullion = 2.0 * s;
    // (from the place's mirror image on the right, so that a place and its mirror image are found alike to the last bit)
    let k = (((x.abs() + half) / pitch).floor().max(0.0) as u32).min(count - 1);
    let lx = x.abs() + half - (k as f64 + 0.5) * pitch;
    let u = lx.abs();
    let hw = pitch / 2.0 - mullion / 2.0;
    let spring = top - s / 2.0 - 3f64.sqrt() * hw;
    let head = if y > spring { DVec2::new(u + hw, y - spring).length() - 2.0 * hw } else { f64::NEG_INFINITY };
    let open = (u - hw).max(head).max(s / 2.0 - y);
    if open >= 0.0 {
        return Hit::stone(open);
    }
    // (two colours in turn from the middle out, so that the row is its own mirror image)
    let k = k.min(count - 1 - k);
    let (odd, side) = (k % 2 == 1, (x > 0.0) as u32);
    // the border, a band of glass round the light inside a lead, cut a piece and a half long up its sides
    let border = if hw >= 7.0 { (0.25 * hw).clamp(3.0, 5.0) } else { 0.0 };
    if border > 0.0 && open > -border {
        let (j, cut) = if y > spring { (63, f64::INFINITY) } else { rows(y, s / 2.0, spring, 1.5 * piece) };
        return Hit { open, lead: (open + border).min(cut), code: code(role::BORDER, RING, 0, odd), piece: key(RING, role::BORDER, j, k, side) };
    }
    if border == 0.0 {
        let (j, lead) = rows(y, s / 2.0, top, 1.5 * piece);
        return Hit { open, lead, code: code(role::LANCET, RING, 0, odd), piece: key(RING, role::LANCET, j, k, side) };
    }
    let inner = hw - border;
    // a foil in the head, its lobes 6 across, else a roundel, else none: inside the head's border, above the springing
    let (hc, hg) = (spring + 0.8 * hw, 0.72 * hw - border - s);
    let mut lead = f64::INFINITY;
    if shows(hg) {
        let e = DVec2::new(lx, y - hc);
        if e.length() < hg {
            let k3 = if shows(lobe(hg, 3)) { 3 } else { 0 };
            let found = roundel_hit(e, hg, k3, PI / 2.0, RING, (role::OCULUS, role::LOBE), 0, k, true, odd);
            return Hit { open, lead: found.lead.min(hg - e.length()), ..found };
        }
        lead = e.length() - hg;
    }
    // the medallions, touching the border's lead either side, a roundel with a jewel and a quatrefoil in turn, two
    // colours in turn up the light; the ground between, a piece to a gap
    let bottom = s / 2.0 + border;
    let gap = (0.5 * inner).max(LEAST_OPENING);
    let n = ((spring - bottom) / (2.0 * inner + gap)).floor();
    let mut j = 0;
    if shows(inner) && n >= 1.0 {
        let step = (spring - bottom) / n;
        let i = ((y - bottom) / step).floor().clamp(0.0, n - 1.0);
        let e = DVec2::new(lx, y - (bottom + step * (i + 0.5)));
        let parity = (i as u32 + k) % 2 == 1;
        if e.length() < inner {
            let foil = if i as u32 % 2 == 1 && shows(lobe(inner, 4)) { 4 } else { 0 };
            let found = roundel_hit(e, inner, foil, PI / 2.0, RING, (role::MEDAL, role::OCULUS), 32 * i as u32, k, true, parity);
            return Hit { open, lead: found.lead.min(inner - e.length()), ..found };
        }
        lead = lead.min(e.length() - inner);
        j = ((y - bottom) / step + 0.5).floor() as u32;
    }
    Hit { open, lead: lead.min(-open - border), code: code(role::LANCET, RING, 0, odd), piece: key(RING, role::LANCET, j, k, side) }
}

/// The radius, in cells, a cathedral rose is laid out at on a face `size`
/// microbricks across: as a Floral rose is (see
/// [`super::stained::rose_reach`]), without a border, since tracery has
/// none.
pub fn reach(outline: Outline, size: i32, lead: i32) -> f64 {
    super::stained::rose_reach(outline, size, lead, 0)
}

/// The Cathedral subject on `canvas` (see the module's notes): the rose at
/// the middle of a round window or a box's face; in an arched window at
/// its head, with lancets or ground below as `window` says.
pub(super) fn draw(canvas: &Canvas, place: &Place, glass: &super::Glass) -> Drawn {
    let (w, h) = (canvas.w, canvas.h);
    let s = stone(glass.lead);
    let piece = glass.piece.max(4) as f64;
    let design = Design::of(glass.seed);
    let nominal = reach(canvas.outline, canvas.size, glass.lead);
    let tall = canvas.outline == Outline::Arched && place.tall > 2.2;
    let lancets = tall && glass.window == Window::Lancets;
    // (the rose's middle and the room it has, in the picture's units: at the head of a tall window, else at the middle)
    let (cy, room) = if tall { (place.tall - 1.0, 0.92) } else { (place.tall / 2.0, (place.tall / 2.0).min(1.0) * if canvas.outline == Outline::Round { 1.0 } else { 0.96 }) };
    // (a round window's rim is the rose's outer circle of stone, so the rose reaches it with its glass: a circle of
    // its own inside the rim was a second band of dark round the window)
    let radius = nominal.min(room * place.half).max(8.0) + if canvas.outline == Outline::Round { s } else { 0.0 };
    // (planned at the size the window is said to be, drawn in the room it has: the two differ by a cell or two)
    let first = plan(&design, nominal, s);
    let k = radius / first.radius;
    let plan = first.scaled(k);
    let foot = cy - radius / place.half;
    let transom = foot - s / place.half;
    // (as many lancets as the rose's spokes divide into where each is 20 across, room for its border, a foil in its head
    // and quatrefoils among its medallions;
    // else as many as are 2 openings across)
    let count = {
        let pick = |most: u32| [plan.spokes / 2, plan.spokes / 3, 4, 3, 2].into_iter().filter(|&c| c >= 2 && c <= most).max();
        let fit = ((2.0 * place.half - s) / (2.0 * LEAST_OPENING + 2.0 + s)).floor() as u32;
        pick((2.0 * place.half / 20.0).floor() as u32).or(pick(fit)).unwrap_or(0)
    };
    let hit = |at: DVec2| -> Hit {
        // (`at` in the canvas's cells; the picture's units and the rose's cells from it)
        let p = DVec2::new((at.x - place.centre) / place.half, (at.y - place.bottom) / place.half);
        let d = (p - DVec2::new(0.0, cy)) * place.half;
        if d.length() < radius {
            rose_hit(&plan, d, piece)
        } else if lancets && p.y < transom {
            lancet_hit(p.x * place.half, p.y * place.half, place.half, count, s, transom * place.half, piece)
        } else if lancets && p.y < foot {
            Hit::stone((p.y - transom).min(foot - p.y) * place.half)
        } else {
            field_hit(&plan, d, piece)
        }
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
}
