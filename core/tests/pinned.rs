//! Builds pinned by a digest of their bricks, so that a change meant to
//! leave the corner-mask bricks alone can be seen to have done so.
//!
//! Added with the round and octagonal bricks (2026-11-18), which put a new
//! field on every brick. The digests were taken on the commit before that
//! work, 3457433, by this same file, and these builds came out the same
//! after it: brick for brick, in the same order. The digest reads only a
//! brick's mask, corner and size, which every version has.
//!
//! A change that is meant to alter one of these builds changes its digest
//! here too, with a word in the commit on why.

use brickloft_core::report::parse_spec;
use brickloft_core::spec::build;

/// FNV-1a over each brick's mask, corner and size, in the build's order.
fn digest(text: &str) -> (usize, u64) {
    let spec = parse_spec(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    let built = build(&spec).unwrap_or_else(|e| panic!("{text}: {e}"));
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut eat = |v: i64| {
        for byte in v.to_le_bytes() {
            h = (h ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for b in &built.bricks {
        eat(b.mask as i64);
        b.min.iter().chain(&b.ext).for_each(|v| eat(*v as i64));
    }
    (built.bricks.len(), h)
}

const SPHERE: &str = "form = sphere\npoints = 0.5,0.5,0.5\nradius = 14";
const ARCH: &str = "form = arch round\npoints = -10.5,0.5,0.5;11.5,0.5,0.5\nthick = 3\ndepth = 4";
const BOOKCASE: &str = "form = furniture\nfurniture = bookcase,3\npoints = 18,5,30\nradius = 5\nstretch = 3.6,1,6";
const CHAIR: &str = "form = furniture\nfurniture = chair,4\npoints = 5.5,5.5,11.5\nradius = 5.5\nstretch = 1,1,2.0909";
const OAK: &str = "form = tree\ntree = oak,2\npoints = 0.5,0.5,0";
const MAZE: &str = "form = maze\npoints = 0.5,0.5,0.5\nradius = 60";

#[test]
#[ignore = "prints the digests, to pin them anew"]
fn print_the_digests() {
    for (name, text) in [("sphere", SPHERE), ("arch", ARCH), ("bookcase", BOOKCASE), ("chair", CHAIR), ("oak", OAK), ("maze", MAZE)] {
        println!("{name}: {:?}", digest(text));
    }
}

#[test]
fn corner_mask_builds_are_as_they_were() {
    assert_eq!(digest(SPHERE), PINNED[0], "sphere");
    assert_eq!(digest(ARCH), PINNED[1], "arch");
    assert_eq!(digest(BOOKCASE), PINNED[2], "bookcase");
    assert_eq!(digest(CHAIR), PINNED[3], "chair");
    assert_eq!(digest(OAK), PINNED[4], "oak");
    assert_eq!(digest(MAZE), PINNED[5], "maze");
}

// (bricks, digest) of each, as the commit before the round bricks built them
const PINNED: [(usize, u64); 6] = [(1053, 2723702276574839288), (26, 18408398925394973458), (83, 11961348745855500945), (18, 1996745310549247550), (2128, 3466493067801179085), (646, 10221556485803106111)];
