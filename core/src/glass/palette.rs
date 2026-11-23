//! Period palettes: how much of a stained window's glass is each colour,
//! as measured on photographed church windows of each period, and the two
//! ways a stained face is coloured from them: a coloured piece drawn at
//! random in those shares, and a picture's parts given colours whose areas
//! come out near them.
//!
//! The shares are the colour shares of lit glass measured by program in
//! brickloft-notes/windows-research/report.md, section 4.4 (each pixel of
//! glass put in a family by its hue and how grey it is), averaged over the
//! windows of each period. Six families, in the report's order: blue, red,
//! white, yellow, green and purple. Each family is one or two colours of
//! the stained set (see [`variant`]).

use super::stained::{mix, BLUE, DEEP, EMERALD, GOLD, LEAF, PALE, RUBY, VIOLET};

/// Which period's colours a stained face is drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Period {
    /// The shares of six church windows of every period measured on
    /// 2026-11-19 (`stained::CHURCH_SHARES`), and the Colours setting's
    /// count of them: stained glass as it was before the periods, kept as
    /// the start so that a form saved before them is coloured as it was.
    Mixed,
    /// 12th and 13th centuries: deep blue and ruby first (report 4.3).
    Thirteenth,
    /// 14th century: paler, with silver stain's yellow (report 4.3).
    Fourteenth,
    /// 15th century: white predominates, touched with yellow (report 4.3).
    Fifteenth,
    /// Grisaille: white glass with a little colour (report 3.3).
    Grisaille,
}

/// The save words of the periods, in the panel's order: Mixed, the usual,
/// first, then the centuries in order and grisaille.
pub const PERIODS: [(Period, &str); 5] = [(Period::Mixed, "mixed"), (Period::Thirteenth, "thirteenth"), (Period::Fourteenth, "fourteenth"), (Period::Fifteenth, "fifteenth"), (Period::Grisaille, "grisaille")];

/// The families, in the report's order.
pub const BLUES: usize = 0;
pub const REDS: usize = 1;
pub const WHITES: usize = 2;
pub const YELLOWS: usize = 3;
pub const GREENS: usize = 4;
pub const PURPLES: usize = 5;

/// Each family's share of a period's glass, in thousandths (report 4.4,
/// colour shares of lit glass):
///
/// - Mixed: the six windows of 2026-11-19 as `stained::CHURCH_SHARES` holds
///   them, blue and deep blue together, emerald and leaf together, in
///   thousandths of their sum.
/// - 13th century: the four windows of 13th-century glass (the Chartres
///   and Paris north roses, Chartres bays 49 and 44), averaged: blue 0.36,
///   red 0.21, white 0.22, yellow 0.14, green 0.05, purple 0.03.
/// - 14th century: no window in the report is of 14th-century glass alone.
///   The two nearest, Strasbourg's west rose (c.1290 and later) and
///   Lincoln's Bishop's Eye (tracery c.1325 to 1350, glass reset from the
///   12th to the 14th), averaged: blue 0.27, red 0.10, white 0.32, yellow
///   0.25. It lies between the 13th and the 15th, as report 4.3 has the
///   century growing paler; a gap of the report's, said in the handoff.
/// - 15th century: York's Great East Window (1405 to 1408) and its rose
///   (c.1500), averaged, white held to make a thousand: blue 0.11, red
///   0.11, white 0.53, yellow 0.20, green 0.05. Sainte-Chapelle's west rose
///   (1485 to 1498), mostly red, is left out as the report's outlier.
/// - Grisaille: York's Five Sisters and the Met grisaille panel measure
///   0.92 white and yellow together, red 0.06 and blue 0.02; the report
///   says their "yellow" is aged or tinted white, so the 0.92 is kept and
///   split 0.80 white to 0.12 yellow, the yellow being silver stain's.
pub fn shares(period: Period) -> [u32; 6] {
    match period {
        Period::Mixed => [231, 48, 363, 289, 39, 30],
        Period::Thirteenth => [358, 215, 218, 137, 45, 27],
        Period::Fourteenth => [265, 100, 315, 250, 55, 15],
        Period::Fifteenth => [105, 105, 535, 200, 55, 0],
        Period::Grisaille => [20, 60, 800, 120, 0, 0],
    }
}

/// Each family's share of a Cathedral rose's glass in `period`, in
/// thousandths: the user (2026-11-23) asked for the rose "led by deep
/// blues and violets with jewel accents (ruby, gold, emerald) as in the
/// reference, not primary red, yellow and cream", and for the periods to
/// hold: so the 13th century is blue and violet first, ruby as a jewel, with
/// little white (the measured roses' white, 0.26 to 0.30 of their lit
/// glass, is left to the other subjects); the 14th paler, with yellow;
/// the 15th white and yellow first, as [`shares`] has it; grisaille as
/// [`shares`]. Mixed, which a Cathedral did not exist before, is the
/// 13th century's.
pub fn rose_shares(period: Period) -> [u32; 6] {
    match period {
        Period::Mixed | Period::Thirteenth => [480, 130, 40, 90, 60, 200],
        Period::Fourteenth => [360, 120, 140, 180, 60, 140],
        Period::Fifteenth => [200, 120, 340, 220, 60, 60],
        Period::Grisaille => shares(Period::Grisaille),
    }
}

/// The family a colour of the stained set is in.
pub fn family(colour: u8) -> Option<usize> {
    match colour {
        BLUE | DEEP => Some(BLUES),
        RUBY => Some(REDS),
        PALE => Some(WHITES),
        GOLD => Some(YELLOWS),
        EMERALD | LEAF => Some(GREENS),
        VIOLET => Some(PURPLES),
        _ => None,
    }
}

/// A colour of `family`, the variant chosen by `key`: a blue is cobalt
/// three times in four and deep blue the fourth, a green emerald or leaf
/// green in turn, so that every colour of the set is used without a
/// family of its own.
pub fn variant(family: usize, key: u64) -> u8 {
    match family {
        BLUES => if key % 4 == 3 { DEEP } else { BLUE },
        REDS => RUBY,
        WHITES => PALE,
        YELLOWS => GOLD,
        GREENS => if key % 2 == 1 { LEAF } else { EMERALD },
        _ => VIOLET,
    }
}

/// The colour of a coloured piece whose place is `key`, in `period`'s
/// shares: Mixed as before the periods (see `stained::piece_colour`, of
/// the first `colours` of the set), any other a family drawn in its shares
/// and then its variant.
pub fn piece_colour(period: Period, seed: u64, key: u64, colours: i32) -> u8 {
    if period == Period::Mixed {
        return super::stained::piece_colour(seed, key, colours);
    }
    let shares = shares(period);
    let total: u32 = shares.iter().sum();
    let mut at = (mix(seed, key) % total as u64) as u32;
    for (f, share) in shares.iter().enumerate() {
        if at < *share {
            return variant(f, mix(seed ^ 0x7a71, key));
        }
        at -= share;
    }
    PALE
}

/// A part of a picture to be coloured: how many cells it covers, the
/// parts it must not share a family with (those it lies beside, so that
/// it reads as a part of its own), and a family it is drawn in where the
/// period has any of it (a leaf green, a boss gold).
#[derive(Clone, Debug, Default)]
pub struct Group {
    pub area: f64,
    pub apart: Vec<usize>,
    pub prefer: Option<usize>,
    /// the colour of its family it is drawn in where its family is that
    /// one's (a cathedral's ground deep blue, its lights cobalt), else the
    /// family's own choice ([`variant`])
    pub shade: Option<u8>,
}

/// Colours for a picture's parts, so that each family's share of the
/// picture's area comes out near `period`'s: the parts taken largest
/// first, each given the family furthest below its share so far among
/// those no part beside it has, a little of the seed's choice mixed in so
/// that Another colours the picture anew. A part of no area is given a
/// colour all the same.
///
/// Greedy and not a search for the best fit: a picture has a few dozen
/// parts at most, and the largest first leaves the small ones to make up
/// what is short, which is what a glazier choosing colours does.
pub fn colour_groups(groups: &[Group], period: Period, seed: u64) -> Vec<u8> {
    colour_groups_in(groups, shares(period), seed)
}

/// [`colour_groups`] to the families' `shares` (in thousandths): a
/// period's own, or a subject's in it ([`rose_shares`]).
pub fn colour_groups_in(groups: &[Group], shares: [u32; 6], seed: u64) -> Vec<u8> {
    let whole: f64 = groups.iter().map(|g| g.area).sum::<f64>().max(1.0);
    let target: Vec<f64> = shares.iter().map(|s| *s as f64 / 1000.0 * whole).collect();
    let mut got = [0.0f64; 6];
    let mut family_of: Vec<Option<usize>> = vec![None; groups.len()];
    let mut order: Vec<usize> = (0..groups.len()).collect();
    order.sort_by(|a, b| groups[*b].area.total_cmp(&groups[*a].area).then(a.cmp(b)));
    for g in order {
        let group = &groups[g];
        // (the families of the parts beside it, either way round, that already have one)
        let taken: Vec<usize> = (0..groups.len()).filter(|&o| group.apart.contains(&o) || groups[o].apart.contains(&g)).filter_map(|o| family_of[o]).collect();
        let free = |f: usize| shares[f] > 0 && !taken.contains(&f);
        // (a family it is drawn in where the period has room for at least half of it still)
        let chosen = match group.prefer.filter(|f| free(*f) && target[*f] - got[*f] >= 0.5 * group.area) {
            Some(f) => f,
            None => {
                // (the seed's say: up to a twentieth of the part's own area either way, enough to choose between two families about as far below their shares, too little to give a large part a family far less used)
                let jitter = |f: usize| ((mix(seed, (g as u64) << 8 | f as u64) % 1000) as f64 / 1000.0 - 0.5) * 0.1 * group.area;
                let best = |pool: &dyn Fn(usize) -> bool| (0..6).filter(|f| pool(*f)).max_by(|a, b| (target[*a] - got[*a] + jitter(*a)).total_cmp(&(target[*b] - got[*b] + jitter(*b))));
                let any = best(&|f| shares[f] > 0).unwrap_or(WHITES);
                // (a family apart from the parts beside it, unless that family has room for less than three quarters of this part while another has room for that much: a period of mostly white glass, a grisaille or the 15th century, has white beside white, its lead between)
                match best(&free) {
                    Some(f) if target[f] - got[f] >= 0.75 * group.area || target[any] - got[any] < 0.75 * group.area => f,
                    _ => any,
                }
            }
        };
        family_of[g] = Some(chosen);
        got[chosen] += group.area;
    }
    family_of.iter().enumerate().map(|(g, f)| {
        let f = f.unwrap_or(WHITES);
        groups[g].shade.filter(|c| family(*c) == Some(f)).unwrap_or_else(|| variant(f, mix(seed ^ 0x0c01, g as u64)))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each period's shares make a thousand, and the report's ordering of
    /// the periods holds: the 13th century more than half blue and red, the
    /// 15th more than half white and yellow, grisaille nine tenths.
    #[test]
    fn each_periods_shares_are_the_reports() {
        for (period, _) in PERIODS {
            assert_eq!(shares(period).iter().sum::<u32>() / 10, 100, "{period:?}");
        }
        let s = |p| shares(p);
        assert!(s(Period::Thirteenth)[BLUES] + s(Period::Thirteenth)[REDS] >= 550);
        assert!(s(Period::Fifteenth)[WHITES] + s(Period::Fifteenth)[YELLOWS] >= 630);
        assert!(s(Period::Grisaille)[WHITES] + s(Period::Grisaille)[YELLOWS] >= 900);
    }

    /// Random pieces of a period come out in its shares: within 0.02 of
    /// each family's over ten thousand pieces.
    #[test]
    fn random_pieces_come_in_the_periods_shares() {
        for (period, _) in PERIODS.into_iter().skip(1) {
            let mut count = [0u32; 6];
            for key in 0..10_000u64 {
                count[family(piece_colour(period, 7, key, 6)).unwrap()] += 1;
            }
            for f in 0..6 {
                let (got, want) = (count[f] as f64 / 10_000.0, shares(period)[f] as f64 / 1000.0);
                assert!((got - want).abs() < 0.02, "{period:?} family {f}: {got} against {want}");
            }
        }
    }

    /// Parts beside each other are of different families where the period
    /// has enough of them (the 13th and 14th centuries and Mixed, none more
    /// than about a third of one family), and the areas come out near the
    /// shares.
    #[test]
    fn a_pictures_parts_are_coloured_near_the_shares_and_apart() {
        let groups: Vec<Group> = (0..24).map(|k| Group { area: 10.0 + (k * 7 % 13) as f64, apart: if k % 4 == 1 { vec![k - 1] } else { vec![] }, prefer: None, shade: None }).collect();
        for (period, _) in PERIODS {
            let colours = colour_groups(&groups, period, 3);
            for k in (1..24).filter(|k| k % 4 == 1 && matches!(period, Period::Mixed | Period::Thirteenth | Period::Fourteenth)) {
                assert_ne!(family(colours[k]), family(colours[k - 1]), "{period:?}: parts {k} and {} alike", k - 1);
            }
            let whole: f64 = groups.iter().map(|g| g.area).sum();
            for f in 0..6 {
                let got: f64 = groups.iter().zip(&colours).filter(|(_, c)| family(**c) == Some(f)).map(|(g, _)| g.area).sum::<f64>() / whole;
                assert!((got - shares(period)[f] as f64 / 1000.0).abs() < 0.1, "{period:?} family {f}: {got}");
            }
        }
    }
}
