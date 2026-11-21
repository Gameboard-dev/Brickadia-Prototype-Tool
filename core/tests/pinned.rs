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

// (bricks, digest) of each, as the commit before the round bricks built them.
// Pinned anew on 2026-11-21, when alike neighbouring bricks came to be joined
// into one (`fit_volume::join`): the room each fills is unchanged, held by
// SHAPES below, in no more bricks (the oak 2128 to 2108, the maze 646 to 643).
const PINNED: [(usize, u64); 6] = [(1053, 2723702276574839288), (26, 18408398925394973458), (83, 11961348745855500945), (18, 1996745310549247550), (2108, 16228053947879929811), (643, 5523970571934281518)];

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
// smaller no longer fits.
// Pinned anew on 2026-11-21, when alike neighbouring bricks came to be joined
// into one (`fit_volume::join`): the room each fills is unchanged, held by
// PLANT_SHAPES below, in no more bricks (the 54 plants 114,900 to 113,604).
const PLANT_DIGESTS: [(usize, u64); 54] = [(7354, 546955251162430050), (7252, 6277612840933008832), (2991, 11395662295796384345), (2911, 64271342868243241), (1012, 2095696878482457940), (1039, 14213567905034569713), (540, 11596630469712932206), (542, 14056839613631215341), (764, 4235825895723866071), (708, 15706117371038332695), (871, 16935530707192359275), (840, 16033192725696490600), (2018, 6684727133978877553), (2128, 2678105915759346842), (1817, 16800522306073952159), (1629, 17081919324075768755), (6345, 14779989433428167790), (6643, 8792160193983309477), (892, 18223072040258860222), (880, 1468991958605380978), (1894, 3842210721617912368), (1842, 3920568986769355671), (1657, 9190604160670203686), (1553, 15052622343562619024), (2380, 4193249399845769499), (2157, 8258047960938939098), (1355, 7105672518979759834), (1427, 1593288134558690663), (4087, 17442943240467408355), (4022, 13890379580510883611), (536, 5773633011622712946), (499, 3160638709473269129), (6720, 688919425647668168), (6707, 16649122570229149282), (2011, 7056952359748332620), (2052, 11539968567781834658), (3386, 3520540958713029270), (3188, 6788131278561811985), (2514, 2126185864724372719), (2501, 14211841394600467317), (2321, 14909790950757225018), (2204, 12089222801992084041), (2074, 3027287081241871983), (2085, 9894260714223478485), (692, 6176358778090027750), (697, 1899755633564579285), (351, 3182447992741797173), (203, 11581673176105342022), (175, 9430297146256727803), (176, 16554136011282472056), (217, 15234414327601813804), (157, 11938203261887319673), (297, 5314949675629313315), (291, 13496525476308729957)];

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
