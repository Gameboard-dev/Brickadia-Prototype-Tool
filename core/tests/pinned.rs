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

/// Every plant kind there was before phase 8 brought the cacti, the
/// succulents, the fungi, the small flowers and the climbing vine, each at
/// a size under its usual one (so that the test is quick) and two seeds:
/// none of that work was to change a plant there already was. The sizes
/// are at least 24 cells tall, above where a flower is built small.
const PLANTS: [&str; 27] = ["pine", "palm", "oak", "beech", "boxwood", "hedge", "peony", "sunflower", "tulip", "hydrangea", "petunia", "reeds", "birch", "willow", "datepalm", "scotspine", "cypress", "yucca", "daisy", "daffodil", "bed", "cherry", "flower", "potted", "basket", "windowbox", "trellis"];

fn plant(word: &str, seed: u64) -> String {
    let (height, spread) = match word {
        "pine" | "beech" | "birch" | "scotspine" | "cypress" => (56.0, 16.0),
        "palm" | "datepalm" => (48.0, 18.0),
        "oak" | "willow" | "cherry" => (44.0, 24.0),
        "sunflower" => (36.0, 7.0),
        "potted" | "basket" => (30.0, 9.0),
        "trellis" => (40.0, 5.0),
        "windowbox" => (24.0, 6.0),
        _ => (26.0, 8.0),
    };
    format!("form = tree\ntree = {word},{seed}\npoints = 0.5,0.5,0\nradius = {spread}\nrise = {height}")
}

#[test]
#[ignore = "prints the plants' digests, to pin them anew"]
fn print_the_plant_digests() {
    let all: Vec<String> = PLANTS.iter().flat_map(|w| [1, 7].map(|s| format!("{:?}", digest(&plant(w, s))))).collect();
    println!("[{}]", all.join(", "));
}

#[test]
fn every_plant_kind_before_phase_8_is_as_it_was() {
    for (n, word) in PLANTS.iter().enumerate() {
        for (k, seed) in [1, 7].into_iter().enumerate() {
            assert_eq!(digest(&plant(word, seed)), PLANT_DIGESTS[2 * n + k], "{word}, seed {seed}");
        }
    }
}
// (bricks, digest) of each plant at seed 1 and seed 7, as edd7c4d built them,
// but the potted plant, the hanging basket and the window box, pinned anew
// on 2026-11-19: their plants are now sized to the pot, the bowl or the
// trough and not to the whole box, which the user asked for (flowers stood
// out past the pot; see `furniture::pots::grow`), with fewer flowers where
// smaller no longer fits
const PLANT_DIGESTS: [(usize, u64); 54] = [(7452, 3645618517088874029), (7341, 12662870482876215802), (3042, 2572669869837592376), (2944, 1470961614862610989), (1018, 9562858230988160715), (1043, 16625997952243770424), (544, 820629719824225213), (545, 9842393822335074266), (768, 14947892330960461877), (715, 7733009740461894653), (881, 16784261228039240853), (851, 10745990680084725435), (2039, 4146315254291155703), (2136, 5883808151596956932), (1837, 14082100352718455822), (1653, 14391005349119595377), (6399, 14453563857797336286), (6714, 11717480717790676799), (900, 14850455941843284173), (888, 16820229604693815869), (1910, 8058204437209500639), (1856, 16611338196063963055), (1670, 16069538248397976437), (1567, 14942866298950857990), (2395, 5583565291302297432), (2172, 4771125483913625910), (1360, 16933170760812028433), (1431, 5631569172931439539), (4151, 16234859204816273278), (4085, 13944560248271686293), (539, 6589605083244771061), (500, 17094719603055144052), (6820, 14170195525649317816), (6812, 4959641508789864558), (2021, 1133777923692039728), (2071, 17240514919470538977), (3424, 5774756001042089327), (3211, 3200351981018484770), (2538, 12869989686626586440), (2525, 11711356006283006651), (2365, 13198439011043055798), (2229, 13042595604655737183), (2116, 10863016270373093395), (2121, 13968924941849982295), (699, 17260028293757065941), (706, 14074214165141182680), (358, 3538685693124289596), (205, 11061728219156956274), (177, 5831439974460459808), (178, 15435476850931789441), (218, 9767382807342171056), (159, 3739955990150701724), (304, 14681895751020152014), (297, 868700268762820272)];
