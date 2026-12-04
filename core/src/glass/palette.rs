//! Colour shares: how much of a stained window's glass is each colour,
//! as measured on photographed church windows, and how a picture's parts
//! are given colours whose areas come out near them.
//!
//! The shares are the colour shares of lit glass measured by program in
//! brickloft-notes/windows-research/report.md, section 4.4 (each pixel of
//! glass put in a family by its hue and how grey it is). Six families, in
//! the report's order: blue, red, white, yellow, green and purple. Each
//! family is one or two colours of the stained set (see [`variant`]).
//!
//! There was a Period setting choosing among the 13th, 14th and 15th
//! centuries' shares; the user had it cut (2026-11-24), so every window is
//! in the shares below.

use super::stained::{mix, BLUE, DEEP, EMERALD, GOLD, LEAF, PALE, RUBY, VIOLET};

/// The families, in the report's order.
pub const BLUES: usize = 0;
pub const REDS: usize = 1;
pub const WHITES: usize = 2;
pub const YELLOWS: usize = 3;
pub const GREENS: usize = 4;
pub const PURPLES: usize = 5;

/// Each family's share of a window's glass, in thousandths: the six
/// church windows of every period measured on 2026-11-19 as
/// `stained::CHURCH_SHARES` holds them, blue and deep blue together,
/// emerald and leaf together, in thousandths of their sum.
pub const SHARES: [u32; 6] = [231, 48, 363, 289, 39, 30];

/// A Grisaille subject's shares: York's Five Sisters and the Met grisaille
/// panel measure 0.92 white and yellow together, red 0.06 and blue 0.02;
/// the report says their "yellow" is aged or tinted white, so the 0.92 is
/// kept and split 0.80 white to 0.12 yellow, the yellow being silver
/// stain's.
pub const GRISAILLE: [u32; 6] = [20, 60, 800, 120, 0, 0];

/// A Cathedral rose's shares: the user (2026-11-23) asked for the rose
/// "led by deep blues and violets with jewel accents (ruby, gold, emerald)
/// as in the reference, not primary red, yellow and cream": blue and violet
/// first, ruby as a jewel, with little white (the measured roses' white,
/// 0.26 to 0.30 of their lit glass, is left to the other subjects).
pub const ROSE: [u32; 6] = [480, 130, 40, 90, 60, 200];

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

/// A part of a picture to be coloured: how many cells it covers, the
/// parts it must not share a family with (those it lies beside, so that
/// it reads as a part of its own), and a family it is drawn in where the
/// shares have any of it (a leaf green, a boss gold).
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
/// picture's area comes out near [`SHARES`]: the parts taken largest
/// first, each given the family furthest below its share so far among
/// those no part beside it has, a little of the seed's choice mixed in so
/// that Another colours the picture anew. A part of no area is given a
/// colour all the same.
///
/// Greedy and not a search for the best fit: a picture has a few dozen
/// parts at most, and the largest first leaves the small ones to make up
/// what is short, which is what a glazier choosing colours does.
pub fn colour_groups(groups: &[Group], seed: u64) -> Vec<u8> {
    colour_groups_in(groups, SHARES, seed)
}

/// [`colour_groups`] to the families' `shares` (in thousandths): the
/// usual [`SHARES`], or a subject's own ([`GRISAILLE`], [`ROSE`]).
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
        // (a family it is drawn in where the shares have room for at least half of it still)
        let chosen = match group.prefer.filter(|f| free(*f) && target[*f] - got[*f] >= 0.5 * group.area) {
            Some(f) => f,
            None => {
                // (the seed's say: up to a twentieth of the part's own area either way, enough to choose between two families about as far below their shares, too little to give a large part a family far less used)
                let jitter = |f: usize| ((mix(seed, (g as u64) << 8 | f as u64) % 1000) as f64 / 1000.0 - 0.5) * 0.1 * group.area;
                let best = |pool: &dyn Fn(usize) -> bool| (0..6).filter(|f| pool(*f)).max_by(|a, b| (target[*a] - got[*a] + jitter(*a)).total_cmp(&(target[*b] - got[*b] + jitter(*b))));
                let any = best(&|f| shares[f] > 0).unwrap_or(WHITES);
                // (a family apart from the parts beside it, unless that family has room for less than three quarters of this part while another has room for that much: shares of mostly white glass, a grisaille's, have white beside white, its lead between)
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

    /// Each set of shares makes a thousand, and grisaille is nine tenths
    /// white and yellow.
    #[test]
    fn the_shares_make_a_thousand() {
        for shares in [SHARES, GRISAILLE, ROSE] {
            assert_eq!(shares.iter().sum::<u32>() / 10, 100, "{shares:?}");
        }
        assert!(GRISAILLE[WHITES] + GRISAILLE[YELLOWS] >= 900);
    }

    /// Parts beside each other are of different families, and the areas
    /// come out near the shares.
    #[test]
    fn a_pictures_parts_are_coloured_near_the_shares_and_apart() {
        let groups: Vec<Group> = (0..24).map(|k| Group { area: 10.0 + (k * 7 % 13) as f64, apart: if k % 4 == 1 { vec![k - 1] } else { vec![] }, prefer: None, shade: None }).collect();
        let colours = colour_groups(&groups, 3);
        for k in (1..24).filter(|k| k % 4 == 1) {
            assert_ne!(family(colours[k]), family(colours[k - 1]), "parts {k} and {} alike", k - 1);
        }
        let whole: f64 = groups.iter().map(|g| g.area).sum();
        for f in 0..6 {
            let got: f64 = groups.iter().zip(&colours).filter(|(_, c)| family(**c) == Some(f)).map(|(g, _)| g.area).sum::<f64>() / whole;
            assert!((got - SHARES[f] as f64 / 1000.0).abs() < 0.1, "family {f}: {got}");
        }
    }
}
