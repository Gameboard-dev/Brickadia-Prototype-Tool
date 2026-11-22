//! Grisaille: white glass in a lattice of lozenge quarries, with a scroll
//! of foliage leaded over it and a little colour (brickloft-notes/
//! windows-research/report.md, 3.3 and 5.2f). The grey paint of a real
//! grisaille does not survive at a cell a microbrick (report 5.1), so its
//! foliage is drawn as glass: stems and leaves of their own pieces, each
//! outlined in lead, as the lead outlines a drawing.
//!
//! - The quarries: upright lozenges, each one piece. The report gives a
//!   period of 6 to 8 cells and a dark share of about 0.15 (5.2f); at a
//!   lead of one cell, a lattice of 6 to 8 is a quarter to a third lead, so
//!   the two disagree at brick scale. The dark share is kept: lozenges
//!   [`WIDE`] times the Piece size across (12 at the usual 8) and half as
//!   tall again, whose lead is about a sixth of the glass.
//! - The scroll: two stems that wind up the window as each other's mirror
//!   image, crossing on its middle line once a wave (the whole-light vine
//!   of 5.2d, an ogee net), a leaf on the outer side of each crest and a
//!   boss where the stems cross; round a round window, two stems winding
//!   round a ring of it, and a boss at the middle. Its waves are a fixed
//!   number of cells long, so a larger window has more of them.
//! - The colour: white quarries and stems, leaves yellow with silver stain
//!   where the palette has any, red bosses and a coloured fillet (the
//!   picture's border, 5.2f: "a 1-cell coloured fillet").

use super::cut::Cell;
use super::palette::{Group, BLUES, REDS, WHITES, YELLOWS};
use super::stained::{Canvas, Drawn, Outline, Place};
use glam::DVec2;
use std::f64::consts::{PI, TAU};

/// How many times the Piece size a quarry is across: see the module's
/// notes.
pub const WIDE: f64 = 1.5;

/// The colour groups of a grisaille, in order.
const QUARRY: u32 = 0;
const STEM: u32 = 1;
const LEAF: u32 = 2;
const BOSS: u32 = 3;
const MIDDLE: u32 = 4;

/// A scroll's measures on a face `reach` cells from its middle to its edge
/// (a round window's radius, half a tall window's width), with quarries
/// `wide` across: the boss at a round window's middle, the band the scroll
/// winds in (a round window's ring between the boss and the rim, a tall
/// window's width) and the line it winds about, a leaf's length, and how
/// far the stems swing.
struct Scroll {
    boss: f64,
    ring: f64,
    leaf: f64,
    amplitude: f64,
}

impl Scroll {
    fn of(round: bool, reach: f64, wide: f64) -> Scroll {
        let boss = if round { (0.15 * reach).max(2.5) } else { 0.0 };
        let band = if round { (reach - boss) / 2.0 } else { reach };
        // (a leaf three tenths of the band long, 6 to six tenths of a quarry: at 6 by 3.6 it keeps a piece of glass inside its lead; the stems swing as far as leaves on their outer side leave room for, inside the band)
        let leaf = (0.3 * band).clamp(6.0, (0.6 * wide).max(6.0));
        let amplitude = (band - 1.1 * leaf - 1.0).min(0.3 * reach).min(wide);
        Scroll { boss, ring: boss + band, leaf, amplitude }
    }

    /// Whether it has room to swing: 3 cells, a stem's width and a cell
    /// of quarry beside it each way.
    fn drawn(&self) -> bool {
        self.amplitude >= 3.0
    }
}

/// How far from its middle to its edge a face `size` microbricks across
/// (as `glass::across` measures it) of `outline` reaches inside its frame:
/// a round window's rim a lead and at least 2, an arched window's band
/// about 2. Whether a scroll is drawn is chosen by it, so that the note of
/// it (`glass::detail_note`) is what is built.
pub fn reach_of(outline: Outline, size: i32, lead: i32) -> f64 {
    size as f64 / 2.0 - if outline == Outline::Round { lead.max(2) as f64 } else { 2.0 }
}

/// Whether a grisaille on such a face has its scroll of foliage, or only
/// its quarries, boss and fillet.
pub fn has_scroll(outline: Outline, size: i32, lead: i32, piece: i32) -> bool {
    Scroll::of(outline == Outline::Round, reach_of(outline, size, lead), quarry(piece)).drawn()
}

/// How wide a quarry is for a Piece size (see [`WIDE`]).
fn quarry(piece: i32) -> f64 {
    (WIDE * piece as f64).round().max(6.0)
}

/// A grisaille on `canvas`, its quarries about the Piece size (see
/// [`WIDE`]), its scroll where the face has room for one.
pub(super) fn draw(canvas: &Canvas, place: &Place, piece: i32, lead: i32) -> Drawn {
    let (w, h) = (canvas.w, canvas.h);
    let wide = quarry(piece);
    let tall = (1.5 * wide).round();
    let half = place.half;
    let round = canvas.outline == Outline::Round;
    // (the middle, in cells from the canvas's corner)
    let middle = DVec2::new(place.centre, place.bottom + if round { place.tall * half / 2.0 } else { 0.0 });
    // the scroll's wave, laid out on the face as it is, and drawn where the face as it is said to be has room
    let wave = 2.0 * tall;
    // (a strap: two cells of glass between its leads, a cell and a half either side of its line)
    let stem = 1.5;
    let reach = if round { (place.tall / 2.0).min(1.0) * half } else { half };
    let Scroll { boss, ring, leaf, amplitude } = Scroll::of(round, reach, wide);
    let scrolled = has_scroll(canvas.outline, canvas.size, lead, piece);
    let amplitude = if scrolled { amplitude.max(3.0) } else { 0.0 };
    let mut drawn = Drawn::new(w, h, 5);
    for i in (0..w * h).filter(|&i| canvas.inside[i]) {
        let p = DVec2::new((i % w) as f64 + 0.5, (i / w) as f64 + 0.5) - middle;
        // (the scroll in its own frame: `s` along it and `t` across, so that one formula draws the upright vine and the round wreath)
        let (s, t) = if round { (p.x.atan2(p.y) * ring, p.length() - ring) } else { (p.y, p.x) };
        let waves = if round { ((TAU * ring / wave).round().max(3.0)) / (TAU * ring) } else { 1.0 / wave };
        let phase = TAU * s * waves;
        let offset = amplitude * phase.sin();
        // (a stem's width measured square to it, where it runs steeply across the scroll's line as much as along it)
        let slope = (amplitude * TAU * waves * phase.cos()).hypot(1.0);
        let part = if round && p.length() < boss {
            Some(MIDDLE)
        } else if amplitude >= 3.0 && {
            // a boss where the stems cross, on the middle line
            let cross = (phase / PI).round();
            let at = cross * PI / (TAU * waves);
            DVec2::new(s - at, t).length() < (0.4 * leaf).max(2.5)
        } {
            Some(BOSS)
        } else if amplitude >= 3.0 && ((t - offset).abs() < stem * slope || (t + offset).abs() < stem * slope) {
            Some(STEM)
        } else if amplitude >= 3.0 && {
            // a leaf on the outer side of each crest of each stem, as a narrow ellipse along the stem
            // (both stems crest at once, one each side, so a leaf on each side at every crest)
            let crest = (phase / PI - 0.5).round();
            let at = (crest + 0.5) * PI / (TAU * waves);
            let d = DVec2::new(s - at, t.abs() - (amplitude + leaf * 0.55));
            (d.x / (leaf * 0.5)).powi(2) + (d.y / (leaf * 0.3)).powi(2) < 1.0
        } {
            Some(LEAF)
        } else {
            None
        };
        match part {
            Some(group) => {
                drawn.group[i] = group;
                // (a stem cut along itself; a leaf, a boss and the middle each whole)
                if group == STEM {
                    let along = if round { DVec2::new(p.y, -p.x).normalize_or(DVec2::Y) } else { DVec2::Y };
                    drawn.cells[i] = Cell { part: STEM, at: p, along, copy: 0, canon: true };
                } else {
                    // (the piece of a leaf, a boss or the middle: which half wave of the scroll it is in, a leaf lying across the middle of one and a boss across the end, and a leaf's side)
                    let halves = s * 2.0 * waves;
                    let (k, side) = match group {
                        LEAF => (halves.floor(), t > 0.0),
                        BOSS => (halves.round(), false),
                        _ => (0.0, false),
                    };
                    drawn.piece[i] = (group as u64) << 32 | (k as i64 + 4096) as u64 * 2 + side as u64;
                }
            }
            None => {
                drawn.group[i] = QUARRY;
                // an upright lozenge, counted from the middle so that the lattice is its own mirror image
                let (u, v) = (p.x / wide + p.y / tall, -p.x / wide + p.y / tall);
                drawn.piece[i] = ((u.floor() as i64 + 4096) as u64) << 16 | (v.floor() as i64 + 4096) as u64;
            }
        }
    }
    // the colours: white quarries and stems, yellow leaves, red bosses, a blue middle, where the palette has them
    drawn.groups = vec![
        Group { prefer: Some(WHITES), ..Group::default() },
        Group { prefer: Some(WHITES), ..Group::default() },
        Group { prefer: Some(YELLOWS), apart: vec![STEM as usize], ..Group::default() },
        Group { prefer: Some(REDS), apart: vec![STEM as usize, LEAF as usize], ..Group::default() },
        Group { prefer: Some(BLUES), apart: vec![QUARRY as usize], ..Group::default() },
    ];
    drawn
}
