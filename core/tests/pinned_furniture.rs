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
//! why.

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
#[ignore = "prints the furniture's digests, to pin them anew"]
fn print_the_furniture_digests() {
    let all: Vec<String> = all().into_iter().map(|(_, d)| format!("{d:?}")).collect();
    println!("[{}]", all.join(", "));
}

#[test]
fn every_furniture_kind_before_phase_8_is_as_it_was() {
    assert_eq!(pinned().len(), 16);
    for ((name, got), want) in all().into_iter().zip(FURNITURE_DIGESTS) {
        assert_eq!(got, want, "{name}");
    }
}

// (bricks, digest) of each kind at seed 1, seed 7, and seed 1 with its tick the other way, as 66f613a built them
const FURNITURE_DIGESTS: [(usize, u64); 48] = [(87, 8137002463786698781), (74, 12595065635959573121), (87, 8137002463786698781), (7, 2919704448088616176), (15, 3199840172300722576), (9, 13318311084664457591), (11, 4619484070372517169), (27, 916165034098435946), (13, 3187801323463976145), (11, 6323224731921553053), (12, 10285040907506157387), (14, 18378619344930212866), (9, 5601540798936227130), (16, 2774627311068278098), (10, 1597701169749247509), (10, 13056357957553014218), (13, 17084202251892392071), (5, 12072631692334465969), (12, 16991689218042297771), (17, 663979028466417037), (15, 5328458974129787436), (11, 11796699496606763149), (17, 13736162331400753731), (15, 7592133045870448349), (6, 3258225491550434373), (9, 15777940025412113641), (9, 2282050765576866035), (17, 13916565670100140515), (16, 14271946503457828291), (19, 14388724536635627997), (10, 3136429698137502467), (10, 3136429698137502467), (10, 3136429698137502467), (12, 17869403179838205454), (6, 8964540080178228648), (12, 17869403179838205454), (11, 6729350411848447104), (5, 13759719664548041977), (11, 6729350411848447104), (13, 11875306655440563731), (18, 5984017501433873837), (16, 14689023778451801580), (149, 11476818004377302686), (18, 10568283969575803044), (151, 10641676289925281936), (96, 8214189774003286265), (90, 1046469921825710491), (108, 5555356845232455895)];
