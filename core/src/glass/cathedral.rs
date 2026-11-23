//! The Cathedral subject: a great rose window's tracery, drawn by rule
//! (the user, 2026-11-23: "the clover-shapes around the rim, the central
//! shapes and the inner outline of the larger circular main window in a
//! Cathedral. This is a consistent outline").
//!
//! From the middle out, as the great roses of Paris, Chartres and Reims
//! are built (brickloft-notes/windows-research/report.md, 1.4 and 2):
//!
//! 1. a central medallion: a stone ring round a boss, with a rosette of
//!    foils between them once it has room;
//! 2. one or two tiers of radiating lights, each opening framed in stone,
//!    the inner tier with rounded heads, the outer with pointed ones,
//!    their spandrels glazed, and the outer tier doubling the spokes once
//!    the lights have room;
//! 3. the inner outline: a stone circle bounding the radiating zone;
//! 4. a ring of clover openings (trefoils, then quatrefoils) in stone
//!    roundels between that circle and the rim.
//!
//! One spoke count `n` drives every ring: the inner lights are `n`, the
//! outer `n` or `2n`, the roundels `n` or `2n`, so every opening lies on
//! a spoke or halfway between two and the whole is `n` copies of one
//! sector, each its own mirror image. Every opening is framed by stone
//! [`super::stained::stone`] wide, the tracery, which is laid as the lead
//! is (the frame). Detail grows with the window's absolute size: more
//! spokes, a second tier, the clover ring, then foils in it, the rosette
//! and medallions in the lights, each from the least size it reads at
//! (see [`layout`]); below them the window has less, and
//! `glass::detail_note` says what and from what size it has it all.
//!
//! On an arched window the rose sits in the head; Window type says what
//! is below it (see [`Window`]): a row of lancets under a transom, as a
//! cathedral's west front has under its rose, or glazed ground.

use std::f64::consts::{PI, TAU};

use super::palette::{BLUES, REDS, YELLOWS};
use super::stained::{Canvas, Drawn, Outline, Place, STONE};
use glam::DVec2;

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

/// The spoke counts a rose may have, fewest first: each a count real
/// roses are built on (report 2: 8, 12, 16 and 24 are measured; 6 is the
/// least that still reads as radiating).
const SPOKES: [u32; 5] = [6, 8, 12, 16, 24];
/// The least glass across an opening, in cells: a piece of 3 and its lead
/// either side makes the stone's opening readable at brick scale.
pub const LEAST_OPENING: f64 = 3.0;
/// The least radius of a roundel's opening that is foiled, in cells: under
/// it a clover's lobes would be single cells.
pub const LEAST_TREFOIL: f64 = 4.0;
/// The least for a quatrefoil, the clover of four.
pub const LEAST_QUATREFOIL: f64 = 6.0;
/// The least depth of a tier of lights, in cells: a head and a little
/// shaft below it.
pub const LEAST_TIER: f64 = 7.0;
/// The least radius of the centre's opening for a rosette of foils.
pub const LEAST_ROSETTE: f64 = 8.0;

/// A tier of radiating lights: from `inner` to `outer` cells, `lights`
/// round, their heads pointed or round, with a medallion in each light
/// where `medallion`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tier {
    pub inner: f64,
    pub outer: f64,
    pub lights: u32,
    pub pointed: bool,
    pub medallion: bool,
}

/// A rose's tracery at a radius (see the module's notes).
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub radius: f64,
    /// how wide the stone is
    pub stone: f64,
    /// the spoke count every ring is drawn from
    pub spokes: u32,
    /// the central medallion's radius, to the middle of its stone ring
    pub centre: f64,
    /// foils of the medallion's rosette, 0 for none
    pub rosette: u32,
    pub tiers: Vec<Tier>,
    /// the middle of the inner outline's stone circle
    pub outline: f64,
    /// how many roundels round the rim (0 for none), their radius, and the
    /// lobes of the clover in each (0 for a plain round opening)
    pub clovers: u32,
    pub roundel: f64,
    pub foils: u32,
}

impl Layout {
    /// How much there is to see, to compare two sizes: every opening.
    pub fn openings(&self) -> u32 {
        1 + self.rosette + self.tiers.iter().map(|t| t.lights * (1 + t.medallion as u32)).sum::<u32>() + self.clovers * (1 + self.foils)
    }

    /// What the layout leaves out that a large window has, as phrases, for
    /// the note under the Subject; empty when it has it all.
    pub fn missing(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.clovers == 0 {
            out.push("the ring of clover openings round the rim");
        } else if self.foils < 4 {
            out.push("quatrefoils in the rim's roundels");
        }
        if self.tiers.len() < 2 {
            out.push("a second tier of lights");
        } else if self.tiers[1].lights < 2 * self.spokes {
            out.push("twice the lights in the outer tier");
        }
        if self.rosette == 0 {
            out.push("the rosette in the central medallion");
        }
        if !self.tiers.iter().any(|t| t.medallion) {
            out.push("medallions in the lights");
        }
        if self.spokes < SPOKES[SPOKES.len() - 1] {
            out.push("more spokes");
        }
        out
    }
}

/// The tracery of a rose `radius` cells across its glass, its stone
/// `stone` wide: the most spokes whose inner lights keep
/// [`LEAST_OPENING`] of glass at their narrow end, then each ring as far
/// as it has room, in the order of the module's notes.
pub fn layout(radius: f64, stone: f64) -> Layout {
    let s = stone;
    let r = radius.max(4.0);
    let centre = (0.2 * r).max(3.0 + s);
    // (each inner light at least an opening wide where it meets the medallion)
    let spokes = SPOKES.iter().copied().filter(|&n| TAU * centre / n as f64 - s >= LEAST_OPENING).max().unwrap_or(SPOKES[0]);
    let n = spokes as f64;
    // the roundels: as many as the spokes or twice them, whichever gives the
    // richer clover (more foils), the more roundels where both are alike;
    // each roundel as large as touching its neighbours allows, and at most
    // 0.13 of the radius, about the share of the rim's band in the
    // reference (a rose over lancets)
    let fits = |k: f64| {
        let sin = (PI / k).sin();
        (r * sin / (1.0 + sin)).min(0.13 * r)
    };
    let foils_of = |rho: f64| if rho - s >= LEAST_QUATREFOIL { 4 } else if rho - s >= LEAST_TREFOIL { 3 } else { 0 };
    let mut clovers = 0;
    let mut roundel = 0.0;
    let mut foils = 0;
    for k in [2.0 * n, n] {
        let rho = fits(k);
        // (the lights' zone keeps a tier inside the roundels)
        if rho - s >= LEAST_OPENING && r - 2.0 * rho - s - centre >= LEAST_TIER && (clovers == 0 || foils_of(rho) > foils) {
            clovers = k as u32;
            roundel = rho;
            foils = foils_of(rho);
        }
    }
    let outline = if clovers > 0 { r - 2.0 * roundel - s / 2.0 } else { r };
    // the lights: two tiers where each has room, the outer doubled where its lights do
    let zone = outline - centre;
    let mut tiers = Vec::new();
    let width = |at: f64, k: f64| TAU * at / k - s;
    if zone >= 2.0 * LEAST_TIER + s {
        let split = centre + 0.42 * zone;
        tiers.push(Tier { inner: centre, outer: split, lights: spokes, pointed: false, medallion: false });
        let outer = if width(split, 2.0 * n) >= LEAST_OPENING + 1.0 { 2 * spokes } else { spokes };
        tiers.push(Tier { inner: split, outer: outline, lights: outer, pointed: true, medallion: false });
    } else {
        tiers.push(Tier { inner: centre, outer: outline, lights: spokes, pointed: true, medallion: false });
    }
    // (a medallion where a light's glass is wide enough for a roundel of 2 inside a piece of glass round it)
    for t in &mut tiers {
        let mid = (t.inner + t.outer) / 2.0;
        t.medallion = width(mid, t.lights as f64) >= 10.0 && t.outer - t.inner >= 16.0;
    }
    let rosette = if centre - s >= LEAST_ROSETTE { if spokes % 6 == 0 { 6 } else { 8 } } else { 0 };
    Layout { radius: r, stone: s, spokes, centre, rosette, tiers, outline, clovers, roundel, foils }
}

/// The least radius, in whole cells, from which a rose has all a large
/// rose has: none of [`Layout::missing`].
pub fn full_from(stone: f64) -> i32 {
    (8..2000).find(|&r| layout(r as f64, stone).missing().is_empty()).unwrap_or(2000)
}

/// The colour groups of a cathedral drawing.
mod group {
    pub const BOSS: u32 = 0;
    pub const GROUND: u32 = 1;
    pub const LOBE: u32 = 2;
    /// the lights: tier `t`'s, `p` the light's parity round, at `LIGHT + 2t + p`
    pub const LIGHT: u32 = 3;
    pub const EYE: u32 = 7;
    pub const SPANDREL: u32 = 8;
    pub const CLOVER: u32 = 9;
    pub const JEWEL: u32 = 10;
    pub const RIM: u32 = 11;
    /// the lancets below a rose in an arched window, two in turn
    pub const LANCET: u32 = 12;
    /// the glass round the rose in an arched window or on a box's face
    pub const FIELD: u32 = 14;
    /// the medallions stacked up a lancet
    pub const MEDAL: u32 = 15;
    pub const COUNT: usize = 16;
}

/// A place `d` cells from the rose's middle (y up), folded into the right
/// half of the first of `n` sectors round, counted from straight up: its
/// place there (x along the sector's middle line), which copy it is in
/// (two to a sector), and whether it is the first, where pieces are laid
/// out. Every copy is cut alike, as a glazier cuts every sector of a rose
/// from one cartoon.
fn folded(d: DVec2, n: u32) -> (DVec2, u32, bool) {
    let step = TAU / n as f64;
    let theta = d.x.atan2(d.y).rem_euclid(TAU);
    let k = ((theta / step).floor() as u32).min(n - 1);
    let a = theta - (k as f64 + 0.5) * step;
    let r = d.length();
    (DVec2::new(r * a.cos(), r * a.abs().sin()), 2 * k + (a < 0.0) as u32, k == 0 && a >= 0.0)
}

/// How far a place `(u, v)` (u along a light's middle line, from the
/// rose's middle) is outside the glass of a light of half angle `alpha`
/// from `inner` to `outer` cells, negative inside: within its two spokes'
/// stone, outside the stone ring at its foot, under its head. The head
/// springs where an arch of the light's width meets `outer`: a semicircle,
/// or an equilateral pointed arch.
fn light(u: f64, v: f64, alpha: f64, inner: f64, outer: f64, pointed: bool, s: f64) -> f64 {
    let v = v.abs();
    let side = v * alpha.cos() - u * alpha.sin() + s / 2.0;
    let foot = inner + s / 2.0 - DVec2::new(u, v).length();
    let top = outer - s / 2.0;
    // (the half width at the springing, solved for the apex to reach the top)
    let rise = if pointed { 3f64.sqrt() } else { 1.0 };
    let w_at = |h: f64| (h * alpha.sin() - s / 2.0) / alpha.cos();
    // apex at h + rise * w(h) = top: w is linear in h, so solve directly
    let (a, b) = (alpha.sin() / alpha.cos(), s / 2.0 / alpha.cos());
    let spring = (top + rise * b) / (1.0 + rise * a);
    let w = w_at(spring).max(0.5);
    let head = if u <= spring {
        f64::NEG_INFINITY
    } else if pointed {
        DVec2::new(u - spring, v + w).length() - 2.0 * w
    } else {
        DVec2::new(u - spring, v).length() - w
    };
    side.max(foot).max(head)
}

/// What a cell of the rose is: a group, or stone (`None`). `p` is the cell
/// from the rose's middle, `at` its folded place.
fn rose_group(lay: &Layout, p: DVec2, at: DVec2) -> Option<u32> {
    use group::*;
    let s = lay.stone;
    let r = p.length();
    let n = lay.spokes as f64;
    // the central medallion: boss, rosette, ground, inside its stone ring
    if r < lay.centre + s / 2.0 {
        if r > lay.centre - s / 2.0 {
            return None;
        }
        let inner = lay.centre - s / 2.0;
        let boss = (inner * 0.38).max(1.5);
        if r < boss {
            return Some(BOSS);
        }
        if lay.rosette > 0 {
            // foils between the boss and the ring, each a disc framed in stone
            let f = lay.rosette as f64;
            let mid = (boss + inner) / 2.0;
            let lobe = ((inner - boss) / 2.0).min(mid * (PI / f).sin()) - s / 2.0;
            let (q, _, _) = folded(p, lay.rosette);
            let d = (q - DVec2::new(mid, 0.0)).length();
            if d < lobe {
                return Some(LOBE);
            }
            if d < lobe + s {
                return None;
            }
            if r < boss + s / 2.0 {
                return None;
            }
        }
        return Some(GROUND);
    }
    // the inner outline: a stone circle bounding the radiating zone
    if (r - lay.outline).abs() < s / 2.0 {
        return None;
    }
    if r < lay.outline {
        let alpha_n = PI / n;
        for (t, tier) in lay.tiers.iter().enumerate() {
            if r >= tier.outer + s / 2.0 {
                continue;
            }
            // (a tier's stone ring at its foot, the outline's or the tier below's)
            if (r - tier.inner).abs() < s / 2.0 {
                return None;
            }
            // the light this place is in, in its own frame: on the sector's middle line, or a quarter sector either side
            let (q, alpha) = if tier.lights == lay.spokes { (at, alpha_n) } else { (DVec2::from_angle(-alpha_n / 2.0).rotate(at), alpha_n / 2.0) };
            // (lights in two colours in turn round the tier, counted from straight up)
            let parity = (p.x.atan2(p.y).rem_euclid(TAU) / (TAU / tier.lights as f64)).floor() as u32 % 2;
            let d = light(q.x, q.y, alpha, tier.inner, tier.outer, tier.pointed, s);
            if d < 0.0 {
                // a medallion in the light: a roundel framed in stone a third of the way down from its head
                if tier.medallion {
                    let w = ((tier.inner + tier.outer) / 2.0 * alpha.sin() - s / 2.0) * 0.55;
                    let c = DVec2::new(tier.inner + 0.55 * (tier.outer - tier.inner), 0.0);
                    let e = (q - c).length();
                    if e < w - s {
                        return Some(EYE);
                    }
                    if e < w {
                        return None;
                    }
                }
                return Some(LIGHT + 2 * t as u32 + parity);
            }
            if d < s {
                return None;
            }
            return Some(SPANDREL);
        }
        return Some(SPANDREL);
    }
    // the rim: roundels with a clover each, the glass between them the rim's ground
    if lay.clovers == 0 {
        return Some(RIM);
    }
    let rho = lay.roundel;
    let mid = lay.radius - rho;
    let q = if lay.clovers == lay.spokes { at } else { DVec2::from_angle(-PI / (2.0 * n)).rotate(at) };
    let local = q - DVec2::new(mid, 0.0);
    let e = local.length();
    if e >= rho {
        return Some(RIM);
    }
    if e >= rho - s {
        return None;
    }
    let open = rho - s;
    if lay.foils == 0 {
        return Some(CLOVER);
    }
    // a clover: lobes about the middle, pointing out, each a disc touching its neighbours and the roundel's opening
    let f = lay.foils as f64;
    let sin = (PI / f).sin();
    let lobe = open * sin / (1.0 + sin);
    let reach = open - lobe;
    // (lobes from straight out, turned so that a trefoil points one lobe outward and a quatrefoil sits square to the radius)
    let turn = if lay.foils == 4 { PI / 4.0 } else { 0.0 };
    let in_lobe = (0..lay.foils).any(|k| (local - DVec2::from_angle(turn + TAU * k as f64 / f) * reach).length() < lobe);
    let core = e < reach * 0.9;
    if !(in_lobe || core) {
        return None;
    }
    // (a jewel at the clover's heart where it has room for one of 2 and stone round it)
    let jewel = reach * 0.5;
    if lay.foils == 4 && jewel >= 2.0 && e < jewel {
        return Some(JEWEL);
    }
    Some(CLOVER)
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
pub(super) fn draw(canvas: &Canvas, place: &Place, lead: i32, window: Window) -> Drawn {
    use group::*;
    let (w, h) = (canvas.w, canvas.h);
    let s = super::stained::stone(lead);
    let nominal = reach(canvas.outline, canvas.size, lead);
    let tall = canvas.outline == Outline::Arched && place.tall > 2.2;
    let lancets = tall && window == Window::Lancets;
    // (the rose's middle and the room it has, in the picture's units: at the head of a tall window, else at the middle)
    let (cy, room) = if tall { (place.tall - 1.0, 0.92) } else { (place.tall / 2.0, (place.tall / 2.0).min(1.0) * if canvas.outline == Outline::Round { 1.0 } else { 0.96 }) };
    let radius = nominal.min(room * place.half).max(4.0);
    let mut lay = layout(nominal, s);
    // (chosen at the size the window is said to be, drawn at the room it has: the two differ by a cell or two)
    let k = radius / lay.radius;
    lay.radius = radius;
    lay.centre *= k;
    lay.outline *= k;
    lay.roundel *= k;
    for t in &mut lay.tiers {
        t.inner *= k;
        t.outer *= k;
    }
    let mut drawn = Drawn::new(w, h, COUNT);
    let prefer = [(BOSS, YELLOWS), (GROUND, BLUES), (LOBE, REDS), (SPANDREL, BLUES), (RIM, BLUES), (JEWEL, YELLOWS), (FIELD, BLUES), (MEDAL, REDS)];
    for (g, family) in prefer {
        drawn.groups[g as usize].prefer = Some(family);
    }
    let apart = [(BOSS, GROUND), (LOBE, GROUND), (LIGHT, LIGHT + 1), (LIGHT + 2, LIGHT + 3), (LIGHT, SPANDREL), (LIGHT + 1, SPANDREL), (LIGHT + 2, SPANDREL), (LIGHT + 3, SPANDREL), (EYE, LIGHT), (EYE, LIGHT + 2), (CLOVER, RIM), (JEWEL, CLOVER), (LANCET, LANCET + 1), (LANCET, FIELD), (LANCET + 1, FIELD), (LIGHT, LIGHT + 2), (CLOVER, SPANDREL), (MEDAL, LANCET), (MEDAL, LANCET + 1)];
    for (a, b) in apart {
        drawn.groups[a as usize].apart.push(b as usize);
        drawn.groups[b as usize].apart.push(a as usize);
    }
    // the lancets: as many as the rose's spokes allow, each at least an opening and a piece wide
    let foot = cy - radius / place.half;
    let transom = foot - s / place.half;
    let count = {
        let across = 2.0 * place.half;
        let fit = ((across - s) / (2.0 * LEAST_OPENING + 2.0 + s)).floor() as u32;
        [lay.spokes / 2, lay.spokes / 3, 4, 3, 2].into_iter().filter(|&c| c >= 2 && c <= fit).max().unwrap_or(0)
    };
    for i in (0..w * h).filter(|&i| canvas.inside[i]) {
        let (x, y) = (i % w, i / w);
        let p = place.at(x, y);
        let d = (p - DVec2::new(0.0, cy)) * place.half;
        let (at, copy, canon) = folded(d, lay.spokes);
        let found = if d.length() < radius {
            // (the rose's own edge is a stone circle where it does not meet the window's frame)
            if d.length() > radius - s && canvas.outline != Outline::Round {
                None
            } else {
                rose_group(&lay, d, at)
            }
        } else if lancets && p.y < transom {
            lancet(p, place, count, s, transom)
        } else if lancets && p.y < foot {
            None
        } else {
            Some(FIELD)
        };
        match found {
            None => drawn.group[i] = STONE,
            Some(g) => {
                drawn.group[i] = g;
                let inside_rose = d.length() < radius && g != FIELD;
                // (the rose is cut sector by sector from one cartoon, radially; the field and the lancets along their edges)
                // (a tier's lights are one part to the cut, whichever of the two colours each is, so that every copy has the first copy's pieces)
                let part = if (LIGHT..LIGHT + 4).contains(&g) { LIGHT + (g - LIGHT) / 2 * 2 } else { g };
                drawn.cells[i] = if inside_rose && g > LOBE {
                    super::cut::Cell { part, at, along: at.normalize_or(DVec2::X), copy, canon }
                } else {
                    super::cut::Cell { part: g, at: DVec2::new(x as f64, y as f64), along: DVec2::ZERO, copy: 0, canon: true }
                };
            }
        }
    }
    drawn
}

/// A cell of the lancets under a rose: which lancet's glass, or stone
/// (`None`), at `p` in the picture's units. `count` lancets side by side,
/// stone mullions `s` cells wide between them, each with a pointed head
/// reaching to the transom.
fn lancet(p: DVec2, place: &Place, count: u32, s: f64, transom: f64) -> Option<u32> {
    if count == 0 {
        return Some(group::FIELD);
    }
    let cells = (p.x + 1.0) * place.half;
    let pitch = 2.0 * place.half / count as f64;
    let k = ((cells / pitch).floor() as u32).min(count - 1);
    let u = cells - (k as f64 + 0.5) * pitch;
    let half = pitch / 2.0 - s / 2.0;
    if u.abs() >= half {
        return None;
    }
    // (an equilateral pointed head reaching the transom, its stone `s` thick)
    let top = transom * place.half - s / 2.0;
    let spring = top - 3f64.sqrt() * half;
    let y = p.y * place.half;
    if y > spring {
        let d = DVec2::new(u.abs() + half, y - spring).length() - 2.0 * half;
        if d > -s / 2.0 {
            return if d < s / 2.0 { None } else { Some(group::FIELD) };
        }
    }
    // (medallions stacked up the light, as in a cathedral's lancets: a roundel every two and a half widths, leaded in)
    let pitch = 2.5 * half;
    let centre = ((y - pitch * 0.6) / pitch).round() * pitch + pitch * 0.6;
    if half >= 4.0 && centre + 0.8 * half < spring && centre > 0.8 * half && DVec2::new(u, y - centre).length() < 0.72 * half {
        return Some(group::MEDAL);
    }
    Some(group::LANCET + k % 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every ring is drawn from one spoke count: the lights and roundels
    /// are the spokes or twice them; detail never falls as the rose grows,
    /// and a large one has it all.
    #[test]
    fn a_roses_rings_follow_its_spokes_and_grow_with_it() {
        let (mut was, mut spokes) = (0, 0);
        for radius in 10..240 {
            let lay = layout(radius as f64, 2.0);
            for t in &lay.tiers {
                assert!(t.lights == lay.spokes || t.lights == 2 * lay.spokes, "{radius}: {lay:?}");
                assert!(t.inner < t.outer, "{radius}: {lay:?}");
            }
            assert!(lay.clovers == 0 || lay.clovers == lay.spokes || lay.clovers == 2 * lay.spokes, "{radius}: {lay:?}");
            // (never fewer spokes, and never much less to see: where the spokes step up the outer tier may stop doubling them, and where the roundels grow to quatrefoils they halve, each trading up to three tenths of the openings for larger, richer ones)
            assert!(lay.spokes >= spokes && lay.openings() * 10 >= was * 7, "{radius}: {} openings after {was}, {lay:?}", lay.openings());
            (was, spokes) = (was.max(lay.openings()), lay.spokes);
        }
        let full = full_from(2.0);
        assert!(full < 240, "full only from {full}");
        assert!(layout(full as f64, 2.0).missing().is_empty());
        assert!(!layout(20.0, 2.0).missing().is_empty());
        assert!(layout(200.0, 2.0).openings() >= 4 * layout(20.0, 2.0).openings());
    }
}
