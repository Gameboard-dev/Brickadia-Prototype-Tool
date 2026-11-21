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

/// The solid each build fills, cell by cell (`occupied::digest`): the cells
/// and their digest. The brick digests above change whenever bricks are
/// joined differently; these change only if a surface moves. Taken on
/// 465de9a, before the Longest brick setting went and bricks came to be as
/// long as the game allows (2026-11-21), and held since.
fn shape(text: &str) -> (usize, u64) {
    let spec = parse_spec(text).unwrap_or_else(|e| panic!("{text}: {e}"));
    let built = build(&spec).unwrap_or_else(|e| panic!("{text}: {e}"));
    brickloft_core::occupied::digest(&built.bricks, &built.shades)
}

fn forms() -> [(&'static str, &'static str); 6] {
    [("sphere", SPHERE), ("arch", ARCH), ("bookcase", BOOKCASE), ("chair", CHAIR), ("oak", OAK), ("maze", MAZE)]
}

#[test]
#[ignore = "prints the shapes, to pin them anew"]
fn print_the_shapes() {
    let forms: Vec<String> = forms().iter().map(|(_, text)| format!("{:?}", shape(text))).collect();
    println!("const SHAPES: [(usize, u64); 6] = [{}];", forms.join(", "));
    let plants: Vec<String> = PLANTS.iter().flat_map(|w| [1, 7].map(|s| format!("{:?}", shape(&plant(w, s))))).collect();
    println!("const PLANT_SHAPES: [(usize, u64); 54] = [{}];", plants.join(", "));
}

#[test]
fn every_pinned_build_fills_the_room_it_did() {
    for ((name, text), want) in forms().into_iter().zip(SHAPES) {
        assert_eq!(shape(text), want, "{name}");
    }
    for (n, word) in PLANTS.iter().enumerate() {
        for (k, seed) in [1, 7].into_iter().enumerate() {
            assert_eq!(shape(&plant(word, seed)), PLANT_SHAPES[2 * n + k], "{word}, seed {seed}");
        }
    }
}

const SHAPES: [(usize, u64); 6] = [(7132, 7421363407050047239), (556, 8128643243250743030), (12118, 942614153550896186), (348, 5005910340351978679), (8588, 16858917451022722772), (95550, 11466989096216758084)];
const PLANT_SHAPES: [(usize, u64); 54] = [(10453, 15589008950363069636), (10408, 751300046062190654), (4472, 8436053512618381189), (4420, 15335444451964517364), (1691, 7572122651043428115), (1663, 5665367365469809809), (929, 12595510902638062385), (989, 7872322808559304660), (1065, 18047217235304314799), (1035, 8181859099310680112), (2833, 906354561438238378), (2804, 10306953379012027686), (3661, 11756071395985768334), (3769, 15238191368885091013), (3109, 16070188629917024131), (2842, 5871917296296832521), (12499, 5492964012003930234), (13114, 3115477754711638480), (1342, 2888916492116752228), (1321, 2544888744036257083), (2781, 2090617172865424488), (2720, 16118658304103381262), (3813, 12076504300770009622), (3722, 7475237246121818927), (3565, 1363586650157386285), (3360, 777901419672836166), (3254, 18395451603467049890), (3360, 4438314530651225132), (6771, 12142349074373442457), (6604, 2239883115761392990), (1325, 7930802090625474446), (1281, 16297150533808845766), (36488, 13281651908089661527), (36763, 8102949201873201579), (3383, 6769455828801654404), (3345, 14664642178508906232), (6241, 15035911889461457560), (5720, 7550796625710134607), (4925, 14576581901661281056), (4825, 4930882976121167370), (4625, 11562453070074494568), (4561, 2711048308221734755), (3728, 1663564384192382633), (3838, 9597350732398610206), (1682, 14873210590708218772), (1699, 9765637607830647764), (1355, 1749926887889627387), (1444, 3712715393928821511), (665, 1310533767336953690), (669, 3693108286871368069), (599, 5036705383745274023), (577, 17508419083887287103), (1132, 10080671631062322463), (1129, 14598958969449883878)];
