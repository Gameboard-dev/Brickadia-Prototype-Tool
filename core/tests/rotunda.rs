//! A sphere drawn out as a vault, and a glazed circle as a round
//! greenhouse (`brickloft_core::rotunda`, the user's of 2026-11-21 and
//! 2026-11-22): every form made before is the same bricks, and the new
//! shapes are what was asked: upright walls that close round, a straight
//! middle the same section all along, the circle's threshold and each
//! roof, no cell held twice, and the mirror images the forms are.

use brickloft_core::occupied::{self, Part};
use brickloft_core::report::parse_spec;
use brickloft_core::rotunda::{round_house, Elongate, Plan};
use brickloft_core::spec::{build, Built, Spec};
use std::collections::{BTreeMap, BTreeSet, HashMap};

fn spec(text: &str) -> Spec {
    parse_spec(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// The forms whose bricks must not change, by name: the Stretch spheres
/// and domes, plain and glazed, and the circles that are no greenhouse.
fn kept_form(name: &str) -> Spec {
    match name {
        "ellipsoid filled" => spec("form = sphere\npoints = 0.5,0.5,0.5\nradius = 20\nstretch = 2,1,1.5\nfill = true"),
        "raised dome shell" => spec("form = sphere\npoints = 0.5,0.5,0.5\nradius = 24\nstretch = 1,1,2\ncut = 0,inf\nfill = false\nthick = 3"),
        "glass dome" => spec("form = sphere\npoints = 0.5,0.5,0.5\nradius = 30\ncut = 0,inf\nthick = 4\nglass = 16"),
        "glass dome raised" => spec("form = sphere\npoints = 0.5,0.5,0.5\nradius = 24\nstretch = 1,1,1.6\ncut = 0,inf\nthick = 4\nglass = 16"),
        "glass sphere stretched" => spec("form = sphere\npoints = 0.5,0.5,0.5\nradius = 20\nstretch = 1.5,1,1\nthick = 4\nglass = 16,16,2,1,8"),
        "round window" => spec("form = circle\npoints = 0.5,0.5,0.5\nradius = 20\nfill = true\ndepth = 3\nglass = 16"),
        "glass ring deep" => spec("form = circle\npoints = 0.5,0.5,0.5\nradius = 20\nthick = 4\ndepth = 6\nglass = 16"),
        "circle filled deep" => spec("form = circle\npoints = 0.5,0.5,0.5\nradius = 20\nfill = true\ndepth = 8"),
        _ => panic!("no form {name}"),
    }
}

/// Every brick, in order: where, how big, its shape and its part, hashed.
fn bricks_hash(built: &Built) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |v: i64| {
        for byte in v.to_le_bytes() {
            h = (h ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for (i, b) in built.bricks.iter().enumerate() {
        b.min.iter().chain(&b.ext).for_each(|v| eat(*v as i64));
        eat(b.mask as i64);
        eat(built.shades.get(i).copied().unwrap_or(0) as i64);
    }
    h
}

/// (name, bricks, a hash of them, the cells they fill, the shape's digest), taken at cb1722e, before Vault and the round greenhouse
const WERE: [(&str, usize, u64, usize, u64); 8] = [
    ("ellipsoid filled", 581, 15315033815589269689, 108957, 9946001898567508327),
    ("raised dome shell", 1660, 3420447857688465651, 25234, 12824072542011978078),
    ("glass dome", 2573, 16931100787320148976, 12580, 3800734308076944761),
    ("glass dome raised", 2004, 10112429684230310349, 12426, 6686897856380599354),
    ("glass sphere stretched", 3189, 14517355512918062435, 15946, 15797817354409528554),
    ("round window", 215, 3643564634481793728, 2755, 7425015212589381108),
    ("glass ring deep", 131, 245915008751364083, 3888, 15374962868009365925),
    ("circle filled deep", 31, 7032244515024296378, 10504, 7246460857426172466),
];

/// Every sphere and circle made before is the same bricks: Stretch is the
/// usual and builds what a sphere always built, a glazed circle no deeper
/// than 3 is the round window, and a ring or a plain circle is no
/// greenhouse at any depth. A Vault sphere that is round, or only
/// squashed, is the Stretch one's bricks too.
#[test]
fn the_forms_made_before_are_the_same_bricks() {
    let mut changed = Vec::new();
    for (name, bricks, hash, cells, digest) in WERE {
        let form = kept_form(name);
        let built = build(&form).unwrap_or_else(|e| panic!("{name}: {e}"));
        let (now_cells, now_digest) = occupied::digest(&built.bricks, &built.shades);
        let now = (built.bricks.len(), bricks_hash(&built), now_cells, now_digest);
        if now != (bricks, hash, cells, digest) {
            changed.push(format!("    ({name:?}, {}, {}, {}, {}),", now.0, now.1, now.2, now.3));
        }
    }
    assert!(changed.is_empty(), "changed; now:\n{}", changed.join("\n"));
    for text in ["form = sphere\npoints = 0.5,0.5,0.5\nradius = 20\nfill = true", "form = sphere\npoints = 0.5,0.5,0.5\nradius = 20\nstretch = 1,1,0.6\ncut = 0,inf\nthick = 3", "form = sphere\npoints = 0.5,0.5,0.5\nradius = 24\ncut = 0,inf\nthick = 4\nglass = 16", "form = sphere\npoints = 0.5,0.5,0.5\nradius = 20\nstretch = 2,2,1\nthick = 4\nglass = 16"] {
        let stretched = build(&spec(text)).unwrap();
        let vaulted = build(&spec(&format!("{text}\nrotunda = vault"))).unwrap();
        assert_eq!((&vaulted.bricks, &vaulted.shades), (&stretched.bricks, &stretched.shades), "{text}: a vault no longer than round is not the stretch");
    }
}

/// The cells the bricks fill, each with what of it is filled and its part (frame or glass).
fn filled(built: &Built) -> HashMap<[i32; 3], (Part, u8)> {
    let mut at = HashMap::new();
    for (c, shade, part) in occupied::cells(&built.bricks, &built.shades) {
        assert!(at.insert(c, (part, shade)).is_none(), "the cell {c:?} is held twice");
    }
    at
}

/// The layer at height `z` across x and y: each cell, what of it is filled, and its part where `parts`.
fn layer(at: &HashMap<[i32; 3], (Part, u8)>, k: usize, v: i32, parts: bool) -> BTreeMap<[i32; 2], (Part, u8)> {
    let (a, b) = ((k + 1) % 3, (k + 2) % 3);
    at.iter().filter(|(c, _)| c[k] == v).map(|(c, (p, s))| ([c[a], c[b]], (p.clone(), if parts { *s } else { 0 }))).collect()
}

/// Whether the cells are their own mirror image across axis `k` about
/// `middle` (twice the plane's place), with their parts where `parts`.
fn mirrored(at: &HashMap<[i32; 3], (Part, u8)>, k: usize, twice: i32, parts: bool) -> bool {
    let kept: BTreeSet<([i32; 3], u8)> = at.iter().map(|(c, (_, s))| (*c, if parts { *s } else { 0 })).collect();
    kept.iter().all(|(c, s)| {
        let mut m = *c;
        m[k] = twice - 1 - c[k];
        kept.contains(&(m, *s))
    })
}

/// Every layer across axis `k` in `range` is one of two, each the same
/// cells with the same parts wherever it comes: a bar's, all frame (a rail
/// up a wall, a rib across a barrel), and one with panes between the bars
/// that run along the axis; and both come. So the part is straight along
/// `k`, its frame standing proud of the glass on either face as the bars
/// cross it.
fn upright(at: &HashMap<[i32; 3], (Part, u8)>, k: usize, range: std::ops::Range<i32>, what: &str) {
    let frame = brickloft_core::glass::FRAME;
    let mut kinds: Vec<BTreeMap<[i32; 2], (Part, u8)>> = Vec::new();
    for v in range {
        let here = layer(at, k, v, true);
        assert!(!here.is_empty(), "{what}: nothing at {v}");
        if !kinds.contains(&here) {
            kinds.push(here);
        }
    }
    assert!(kinds.len() == 2, "{what}: {} kinds of layer, not a bar's and a pane's", kinds.len());
    assert!(kinds.iter().filter(|l| l.values().all(|v| v.1 == frame)).count() == 1, "{what}: no bar across it");
}

/// Whether a ring of cells closes round the vertical through (`x`, `y`)
/// at height `z`: a cell found out along every direction, a degree apart.
fn closed(at: &HashMap<[i32; 3], (Part, u8)>, (x, y): (f64, f64), z: i32, reach: f64) -> bool {
    (0..360).all(|d| {
        let t = (d as f64).to_radians();
        (0..(reach * 4.0) as i32).any(|s| {
            let r = s as f64 / 4.0;
            at.contains_key(&[(x + r * t.cos()).floor() as i32, (y + r * t.sin()).floor() as i32, z])
        })
    })
}

/// A dome raised to twice its height and vaulted is a rotunda: its walls,
/// from its foot up as far as it was raised, are the same layer of cells
/// every one, piece for piece, the plain dome's section at its foot
/// pushed straight up; the dome on them is the plain dome lifted; and it is its own mirror
/// image both ways across. Plain and filled, and plain and hollow.
#[test]
fn a_raised_vault_is_a_rotunda() {
    for (fill, thick) in [(true, 2.0), (false, 3.0)] {
        let text = format!("form = sphere\npoints = 0.5,0.5,0.5\nradius = 20\ncut = 0,inf\nfill = {fill}\nthick = {thick}");
        let dome = filled(&build(&spec(&text)).unwrap());
        let rotunda = filled(&build(&spec(&format!("{text}\nstretch = 1,1,2\nrotunda = vault"))).unwrap());
        let walls = Plan::of(20.0, brickloft_core::DVec3::new(1.0, 1.0, 2.0), Elongate::Vault).straight.z as i32;
        assert_eq!(walls, 20);
        // (the dome's flat cut is on the lattice plane above its middle: see `fit_round`)
        let base = dome.keys().map(|c| c[2]).min().unwrap();
        assert_eq!(rotunda.keys().map(|c| c[2]).min(), Some(base));
        let foot = layer(&rotunda, 2, base, false);
        for z in base..base + walls {
            assert_eq!(layer(&rotunda, 2, z, false), foot, "fill {fill}: the wall at {z} is not upright");
        }
        let top = dome.keys().map(|c| c[2]).max().unwrap();
        for z in base..=top {
            assert_eq!(layer(&rotunda, 2, z + walls, false), layer(&dome, 2, z, false), "fill {fill}: the roof at {z} is not the dome's");
        }
        assert_eq!(rotunda.keys().map(|c| c[2]).max(), Some(top + walls));
        assert!(mirrored(&rotunda, 0, 1, false) && mirrored(&rotunda, 1, 1, false), "fill {fill}: not its own mirror image");
    }
}

/// A dome stretched to twice its length along x and vaulted is a vault
/// with domed ends: every slice across x along its straight middle is the
/// same, the plain dome's middle slice, and its ends are the plain dome's
/// halves; and it is its own mirror image both ways across.
#[test]
fn a_long_vault_has_a_straight_middle() {
    let text = "form = sphere\npoints = 0.5,0.5,0.5\nradius = 16\ncut = 0,inf\nfill = false\nthick = 3";
    let dome = filled(&build(&spec(text)).unwrap());
    let vault = filled(&build(&spec(&format!("{text}\nstretch = 2.5,1,1\nrotunda = vault"))).unwrap());
    let straight = 24;
    let middle = layer(&dome, 0, 0, false);
    for x in -straight..=straight {
        assert_eq!(layer(&vault, 0, x, false), middle, "the slice at {x} is not the dome's middle");
    }
    let end = dome.keys().map(|c| c[0]).max().unwrap();
    for x in 1..=end {
        assert_eq!(layer(&vault, 0, x + straight, false), layer(&dome, 0, x, false), "the end at {x}");
    }
    assert!(mirrored(&vault, 0, 1, false) && mirrored(&vault, 1, 1, false), "not its own mirror image");
}

/// A glazed dome raised and vaulted is a glass rotunda: its walls upright
/// (see [`upright`]), closed
/// round, with panes and with posts and rails of frame; a rail round its
/// foot; and frame and glass alike its own mirror image across x (the
/// dome's tiling is), and its cells across y.
#[test]
fn a_glazed_raised_vault_is_a_glass_rotunda() {
    let text = "form = sphere\npoints = 0.5,0.5,0.5\nradius = 24\ncut = 0,inf\nthick = 4\nglass = 16,12,2,2\nstretch = 1,1,2\nrotunda = vault";
    let at = filled(&build(&spec(text)).unwrap());
    // (from the dome's flat cut, on the lattice plane above its middle, up to where the round part begins)
    let base = at.keys().map(|c| c[2]).min().unwrap();
    assert_eq!(base, 1);
    let walls = 24;
    upright(&at, 2, base..walls, "the walls");
    assert!(closed(&at, (0.5, 0.5), walls / 2, 30.0), "the wall does not close round");
    let pane = brickloft_core::glass::PANE;
    let frame = brickloft_core::glass::FRAME;
    let parts: Vec<BTreeSet<u8>> = (base..walls).map(|z| layer(&at, 2, z, true).values().map(|v| v.1).collect()).collect();
    assert!(parts[0] == BTreeSet::from([frame]), "no rail round the foot");
    assert!(parts.iter().any(|p| p.contains(&pane) && p.contains(&frame)), "no panes between posts");
    assert!(parts.iter().skip(2).any(|p| p == &BTreeSet::from([frame])), "no rail up the walls");
    assert!(at.keys().filter(|c| c[2] >= walls).count() > 0, "no dome on the walls");
    assert!(mirrored(&at, 0, 1, true), "not its own mirror image across x");
}

/// Stretch and Vault, glazed: the stretched dome is an ellipsoid, with
/// no two slices across x alike; the vault's straight middle is the same
/// cells slice after slice, with ribs of frame across it and panes between.
#[test]
fn a_glazed_long_vault_is_a_barrel_between_domed_ends() {
    let text = "form = sphere\npoints = 0.5,0.5,0.5\nradius = 16\ncut = 0,inf\nthick = 4\nglass = 12,12,2,2\nstretch = 3,1,1";
    let stretched = filled(&build(&spec(text)).unwrap());
    assert_ne!(layer(&stretched, 0, 0, false), layer(&stretched, 0, 10, false), "a stretched dome is no ellipsoid");
    let at = filled(&build(&spec(&format!("{text}\nrotunda = vault"))).unwrap());
    let straight = 32;
    upright(&at, 0, -straight + 1..straight, "the barrel");
    let (pane, frame) = (brickloft_core::glass::PANE, brickloft_core::glass::FRAME);
    let parts: Vec<BTreeSet<u8>> = (-straight..straight).map(|x| layer(&at, 0, x, true).values().map(|v| v.1).collect()).collect();
    assert!(parts.iter().any(|p| p == &BTreeSet::from([frame])), "no rib across the barrel");
    assert!(parts.iter().any(|p| p.contains(&pane)), "no panes in the barrel");
    assert!(mirrored(&at, 0, 1, true), "not its own mirror image across x");
}

/// A filled circle with glass is a round window up to 3 deep (1.5 times
/// the 2 a circle starts at) and a round greenhouse from 4: upright walls
/// the depth tall, closed round, glazed between posts and rails, under a
/// dome or a cone as tall as the radius, or a flat lid within the depth.
/// No cell is held twice, and each is its own mirror image across x and y.
#[test]
fn a_deep_glazed_circle_is_a_round_greenhouse() {
    let at = |depth: i32, roof: &str| format!("form = circle\npoints = 0.5,0.5,0.5\nradius = 20\nthick = 4\nfill = true\ndepth = {depth}\nglass = 16,10,2,2\nrotunda = stretch,{roof}");
    assert!(!round_house(&spec(&at(3, "dome"))) && round_house(&spec(&at(4, "dome"))));
    // (standing up, facing X or Y, a deep circle is a window in a thick wall)
    assert!(!round_house(&spec(&format!("{}{}plane = 1", at(16, "dome"), char::from(10)))));
    for roof in ["dome", "cone", "flat"] {
        let window = filled(&build(&spec(&at(3, roof))).unwrap());
        assert_eq!(window.keys().map(|c| c[2]).max().unwrap() - window.keys().map(|c| c[2]).min().unwrap(), 2, "{roof}: a window 3 deep");
        let depth = 16;
        let built = filled(&build(&spec(&at(depth, roof))).unwrap());
        // (the depth's cells, as the plain circle's: see `Solid::Flat`'s w0)
        let w0 = -(depth - 1) / 2;
        let (low, high) = (built.keys().map(|c| c[2]).min().unwrap(), built.keys().map(|c| c[2]).max().unwrap());
        assert_eq!(low, w0, "{roof}: the foot");
        let tall = match roof {
            "flat" => depth,
            _ => depth + 22,
        };
        assert!((high + 1 - w0 - tall).abs() <= 1, "{roof}: {} tall, not {tall}", high + 1 - w0);
        // (a flat lid lies within the walls' top 4, the wall's thickness, and a cone's inside meets the wall's below the eave)
        let walls = if roof == "dome" { depth } else { depth - 4 };
        upright(&built, 2, w0..w0 + walls, roof);
        assert!(closed(&built, (0.5, 0.5), w0 + walls / 2, 30.0), "{roof}: the wall does not close round");
        let parts: BTreeSet<u8> = built.values().map(|v| v.1).collect();
        assert!(parts.contains(&brickloft_core::glass::PANE) && parts.contains(&brickloft_core::glass::FRAME), "{roof}: not glass in a frame");
        // (glass over the middle of the plan, in the roof)
        let roof_glass = built.iter().filter(|(c, v)| c[2] >= w0 + depth - 3 && c[0].abs() < 14 && c[1].abs() < 14 && v.1 == brickloft_core::glass::PANE).count();
        assert!(roof_glass > 0, "{roof}: no glass in the roof");
        assert!(mirrored(&built, 0, 1, true), "{roof}: not its own mirror image across x");
        // (a dome's tiling is its own mirror image across x alone; the walls' posts and rails, a cone's and a flat roof's are across y too)
        let walled: HashMap<[i32; 3], (Part, u8)> = built.iter().filter(|(c, _)| roof != "dome" || c[2] < w0 + depth).map(|(c, v)| (*c, v.clone())).collect();
        assert!(mirrored(&walled, 1, 1, true), "{roof}: not its own mirror image across y");
    }
}

/// The rotunda's settings are read from their places, and a save of a
/// sphere or circle at the usual writes no line for them.
#[test]
fn the_rotunda_line_is_read_from_its_places() {
    let read = spec("form = sphere\npoints = 0.5,0.5,0.5\nrotunda = vault,cone");
    assert_eq!((read.rotunda.elongate, read.rotunda.roof), (Elongate::Vault, brickloft_core::rotunda::Roof::Cone));
    assert!(!brickloft_core::report::spec_text(&spec("form = sphere\npoints = 0.5,0.5,0.5")).contains("rotunda"));
    assert!(parse_spec("form = sphere\nrotunda = arched").is_err());
}
