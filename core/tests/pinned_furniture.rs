//! Every kind of furniture there was before phase 8's new furniture,
//! pinned by a digest of its bricks, so that adding the grand
//! chandeliers, the four-poster bed, the Tiffany lamp and the staircase
//! can be seen to have changed no other piece.
//!
//! The chandelier is not pinned: the user removed its plain brass design
//! on 2026-11-18, and its small size is now the smallest of the new
//! designs. Each other kind is pinned at its usual size, at two seeds, and
//! with its tick turned the other way, as 66f613a built them.
//!
//! The digest reads each brick's mask, special piece, corner, size and
//! colour number, in the build's order. A change meant to alter one of
//! these builds changes its digest here too, with a word in the commit on
//! why: the failing test prints the list as it now is, to paste in (see
//! `pins`).

mod pins;

use brickloft_core::furniture::{Furniture, Kind, KINDS};
use brickloft_core::report::parse_spec;
use brickloft_core::spec::build;

/// FNV-1a over each brick's mask, piece, corner, size and colour number.
fn digest(text: &str) -> (usize, u64) {
    let spec = parse_spec(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    let built = build(&spec).unwrap_or_else(|e| panic!("{text}: {e}"));
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |v: i64| {
        for byte in v.to_le_bytes() {
            h = (h ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for (b, shade) in built.bricks.iter().zip(&built.shades) {
        eat(b.mask as i64);
        eat(b.special.piece().map_or(-1, |p| p as i64));
        eat(b.special.orientation() as i64);
        b.min.iter().chain(&b.ext).for_each(|v| eat(*v as i64));
        eat(*shade as i64);
    }
    (built.bricks.len(), h)
}

/// The kinds pinned: all there were but the chandelier.
fn pinned() -> Vec<(Kind, &'static str)> {
    KINDS.into_iter().filter(|(kind, _)| *kind != Kind::Chandelier).take(16).collect()
}

/// A kind at its usual size from `seed`, its tick the other way if `flip`.
fn piece(kind: Kind, word: &str, seed: u64, flip: bool) -> String {
    let [w, d, h] = Furniture::usual_size(kind);
    let f = Furniture::of(kind);
    let extra = f.extra != flip;
    // (the setting as a save writes it: kind, seed, the bookcase's eight, then count, choice, second, extra, shine)
    format!("form = furniture\nfurniture = {word},{seed},{},{},{},{},{},{},{},{},0,0,0,{},1\nradius = {}\nstretch = {},1,{}\npoints = {},{},{}\n", f.board, f.shelves, f.spacing, f.bay, f.plinth, f.back as i32, f.moulding as i32, f.books, extra as i32, d / 2.0, w / d, h / d, w / 2.0, d / 2.0, h / 2.0)
}

fn all() -> Vec<(String, (usize, u64))> {
    pinned().into_iter().flat_map(|(kind, word)| [(1, false), (7, false), (1, true)].map(|(seed, flip)| (format!("{word} {seed} {flip}"), digest(&piece(kind, word, seed, flip))))).collect()
}

#[test]
fn every_furniture_kind_before_phase_8_is_as_it_was() {
    assert_eq!(pinned().len(), 16);
    let (names, got): (Vec<String>, Vec<(usize, u64)>) = all().into_iter().unzip();
    let said = pins::changed("FURNITURE_DIGESTS", &names, &got, &FURNITURE_DIGESTS);
    assert!(said.is_empty(), "{said}");
}

// (bricks, digest) of each kind at seed 1, seed 7, and seed 1 with its tick the other way, as 66f613a built them.
// Pinned anew on 2026-11-21, when alike neighbouring bricks came to be joined
// into one (`fit_volume::join`): the room each fills is unchanged, held by
// the shapes below, in no more bricks (five of the 48 changed, 1,339 bricks to 1,325).
// The bed's three pinned anew on 2026-11-23, here and in the shapes below, when
// the seed came to pick among all seven designs of bed (the user: "the seed should
// include the new designs"): seed 1's is now a platform, which has no footboard
// for the tick to add, and seed 7's a classic bed with rails, the bed seed 1's was.
const FURNITURE_DIGESTS: [(usize, u64); 48] = [(87, 8137002463786698781), (74, 12595065635959573121), (87, 8137002463786698781), (7, 2919704448088616176), (14, 13761510129376315241), (9, 13318311084664457591), (11, 4619484070372517169), (26, 8051373105046593583), (13, 3187801323463976145), (11, 6323224731921553053), (12, 10285040907506157387), (14, 18378619344930212866), (9, 5601540798936227130), (16, 2774627311068278098), (10, 1597701169749247509), (10, 13056357957553014218), (13, 17084202251892392071), (5, 12072631692334465969), (12, 16991689218042297771), (17, 663979028466417037), (15, 5328458974129787436), (11, 11796699496606763149), (17, 13736162331400753731), (15, 7592133045870448349), (6, 3258225491550434373), (9, 15777940025412113641), (9, 2282050765576866035), (17, 13916565670100140515), (16, 14271946503457828291), (19, 14388724536635627997), (6, 14536169014248114595), (6, 14536169014248114595), (6, 14536169014248114595), (12, 17869403179838205454), (6, 8964540080178228648), (12, 17869403179838205454), (11, 6729350411848447104), (5, 13759719664548041977), (11, 6729350411848447104), (7, 6480327779210198115), (13, 11875306655440563731), (7, 6480327779210198115), (149, 11476818004377302686), (18, 10568283969575803044), (151, 10641676289925281936), (96, 8214189774003286265), (90, 1046469921825710491), (108, 5555356845232455895)];

/// The solid each piece fills, cell by cell, in its colours
/// (`occupied::digest`): the cells and their digest. Taken on 465de9a,
/// before bricks came to be as long as the game allows (2026-11-21); they
/// change only if a surface or a colour moves, where the digests above
/// change whenever bricks are joined differently.
fn shape(text: &str) -> (usize, u64) {
    let spec = parse_spec(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    let built = build(&spec).unwrap_or_else(|e| panic!("{text}: {e}"));
    brickloft_core::occupied::digest(&built.bricks, &built.shades)
}

fn shapes() -> Vec<(String, (usize, u64))> {
    pinned().into_iter().flat_map(|(kind, word)| [(1, false), (7, false), (1, true)].map(|(seed, flip)| (format!("{word} {seed} {flip}"), shape(&piece(kind, word, seed, flip))))).collect()
}

#[test]
fn every_furniture_kind_fills_the_room_it_did() {
    let (names, got): (Vec<String>, Vec<(usize, u64)>) = shapes().into_iter().unzip();
    let said = pins::changed("FURNITURE_SHAPES", &names, &got, &FURNITURE_SHAPES);
    assert!(said.is_empty(), "{said}");
}

const FURNITURE_SHAPES: [(usize, u64); 48] = [(11679, 4284133807801234044), (11267, 18412433194990759370), (11679, 4284133807801234044), (19235, 698568630855774706), (17211, 2552154504966360811), (19223, 3991273071992231482), (6712, 11244413938683075365), (5874, 1685746085542970802), (6710, 5649777929380336360), (2216, 5301725957402742181), (3204, 15261192321624356069), (2328, 4983637706733443493), (484, 943433987501134309), (740, 7367617790007686373), (900, 1219465639583452645), (296, 1744290631335334373), (360, 3138191143250087589), (196, 2658321588808892837), (4710, 15613694992767284202), (4058, 18264239467819878702), (7784, 4902227559527641509), (293, 12917030358607489273), (281, 14963436785274879919), (321, 7823798170026257785), (632, 8265394116699378853), (460, 5368980428352035941), (656, 14824583679436774661), (444, 18107100559942957733), (384, 12127695094674637093), (444, 12257521588436909669), (13104, 13621533532261814245), (13104, 13621533532261814245), (13104, 13621533532261814245), (487, 17606399296337431673), (519, 6869455461670244409), (487, 17606399296337431673), (96, 15630534355527661), (72, 16698369879806387117), (96, 15630534355527661), (14560, 10892228714391407013), (13224, 13206991558715792063), (14560, 10892228714391407013), (2664, 9844908391870435364), (2664, 3120174877691956965), (2664, 4281349286698121897), (2360, 17014747871029990309), (2360, 14108089981419532581), (2360, 16584714958264908581)];
