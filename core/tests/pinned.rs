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
//! here too, with a word in the commit on why: the failing test prints
//! each list as it now is, to paste in (see `pins`).

mod pins;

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
fn corner_mask_builds_are_as_they_were() {
    let got: Vec<(usize, u64)> = forms().iter().map(|(_, text)| digest(text)).collect();
    let said = pins::changed("PINNED", &forms().map(|(name, _)| name.to_string()), &got, &PINNED);
    assert!(said.is_empty(), "{said}");
}

// (bricks, digest) of each, as the commit before the round bricks built them.
// Pinned anew on 2026-11-21, when alike neighbouring bricks came to be joined
// into one (`fit_volume::join`): the room each fills is unchanged, held by
// SHAPES below, in no more bricks (the oak 2128 to 2108, the maze 646 to 643).
// And again later that day, when ramps that run on came to be joined into
// one: the sphere 1053 to 981, the oak 2108 to 2107, the maze 643 to 633.
const PINNED: [(usize, u64); 6] = [(981, 8294245928793767239), (26, 18408398925394973458), (83, 11961348745855500945), (18, 1996745310549247550), (2107, 5792928487263464435), (633, 8400645126874695515)];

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

/// Each plant at seed 1 and seed 7, by name, as the lists below hold them.
fn plants() -> Vec<(String, String)> {
    PLANTS.iter().flat_map(|word| [1, 7].map(|seed| (format!("{word}, seed {seed}"), plant(word, seed)))).collect()
}

#[test]
fn every_plant_kind_before_phase_8_is_as_it_was() {
    let (names, got): (Vec<String>, Vec<(usize, u64)>) = plants().into_iter().map(|(name, text)| (name, digest(&text))).unzip();
    let said = pins::changed("PLANT_DIGESTS", &names, &got, &PLANT_DIGESTS);
    assert!(said.is_empty(), "{said}");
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
// And again later that day, when ramps that run on came to be joined into
// one: 47 of the 54 changed, 113,604 bricks to 112,851, the shapes the same.
const PLANT_DIGESTS: [(usize, u64); 54] = [(7316, 4420877688896393143), (7219, 14836144903680469043), (3009, 17057186102775390395), (2963, 10967877409774673522), (999, 15917849925756972808), (1023, 1984759551676644208), (539, 2479168043859512427), (542, 14056839613631215341), (763, 8434478967876060643), (706, 6970723123666594630), (871, 16935530707192359275), (840, 16033192725696490600), (2007, 6395682940971082776), (2108, 6691387133847573640), (1799, 18088499259439862946), (1622, 12338676910782736750), (6288, 12921791322922136932), (6598, 1060647452282668470), (891, 6556774206862879320), (880, 1468991958605380978), (1887, 13667515545286751666), (1832, 17056687940212861360), (1653, 11596383040156872022), (1544, 15830377610675998414), (2366, 11513180756688505067), (2151, 1076742598103848851), (1350, 18130068369172622752), (1422, 17013623605202573188), (4025, 16740360333674729040), (3985, 4362964784001757235), (532, 13154357640113273420), (496, 10348529579769572309), (6683, 11182140547062640743), (6669, 9815996625575079725), (1978, 17244163880565448918), (2019, 2115019158837714770), (3363, 10647300808892365999), (3165, 11800152524235165292), (2504, 18071369949077917923), (2490, 18073248723909158836), (2311, 12101953505506911493), (2188, 7195872365182028064), (2053, 15127724080899437721), (2068, 7020690089154784839), (689, 15555729340155879566), (690, 12046804607129453229), (350, 7749600596059622456), (201, 711636978684673385), (175, 9430297146256727803), (175, 11158789011738404053), (216, 15925040605420328116), (156, 16178309959850256206), (297, 5314949675629313315), (291, 13496525476308729957)];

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
fn every_pinned_build_fills_the_room_it_did() {
    let got: Vec<(usize, u64)> = forms().iter().map(|(_, text)| shape(text)).collect();
    let mut said = pins::changed("SHAPES", &forms().map(|(name, _)| name.to_string()), &got, &SHAPES);
    let (names, got): (Vec<String>, Vec<(usize, u64)>) = plants().into_iter().map(|(name, text)| (name, shape(&text))).unzip();
    said += &pins::changed("PLANT_SHAPES", &names, &got, &PLANT_SHAPES);
    assert!(said.is_empty(), "{said}");
}

const SHAPES: [(usize, u64); 6] = [(7132, 7421363407050047239), (556, 8128643243250743030), (12118, 942614153550896186), (348, 5005910340351978679), (8588, 16858917451022722772), (95550, 11466989096216758084)];
const PLANT_SHAPES: [(usize, u64); 54] = [(10453, 15589008950363069636), (10408, 751300046062190654), (4458, 12835110629655201790), (4470, 14826779208179135502), (1691, 7572122651043428115), (1663, 5665367365469809809), (929, 12595510902638062385), (989, 7872322808559304660), (1065, 18047217235304314799), (1035, 8181859099310680112), (2833, 906354561438238378), (2804, 10306953379012027686), (3661, 11756071395985768334), (3769, 15238191368885091013), (3109, 16070188629917024131), (2842, 5871917296296832521), (12499, 5492964012003930234), (13114, 3115477754711638480), (1342, 2888916492116752228), (1321, 2544888744036257083), (2781, 2090617172865424488), (2720, 16118658304103381262), (3813, 12076504300770009622), (3722, 7475237246121818927), (3565, 1363586650157386285), (3360, 777901419672836166), (3254, 18395451603467049890), (3360, 4438314530651225132), (6772, 7655180720955719321), (6609, 10410969744492107338), (1325, 7930802090625474446), (1281, 16297150533808845766), (36488, 13281651908089661527), (36763, 8102949201873201579), (3383, 6769455828801654404), (3345, 14664642178508906232), (6241, 15035911889461457560), (5720, 7550796625710134607), (4925, 14576581901661281056), (4825, 4930882976121167370), (4625, 11562453070074494568), (4561, 2711048308221734755), (3728, 1663564384192382633), (3838, 9597350732398610206), (1682, 14873210590708218772), (1699, 9765637607830647764), (1355, 1749926887889627387), (1444, 3712715393928821511), (665, 1310533767336953690), (669, 3693108286871368069), (599, 5036705383745274023), (577, 17508419083887287103), (1132, 10080671631062322463), (1129, 14598958969449883878)];

/// Trees with their Ivy (or Vines) box ticked, as b826669 built them, before
/// the ivy's Growth setting (`tree::GROWTH`) was added: a tree whose line
/// does not give it, at its start of 50, is the tree it was, brick for brick
/// and cell for cell (the user, 2026-11-22: a slider for how far ivy has
/// grown and how long vines are; its start is the look it had). Pinned
/// anew since, when its cells came to be held to the wood (see below).
const CLAD: [&str; 6] = [
    "form = tree\ntree = oak,1,60,5,50,0,100,0,0,0,1,80,1\npoints = 0.5,0.5,0\nradius = 30\nrise = 60",
    "form = tree\ntree = oak,7,60,5,50,0,100,0,0,0,1,80,1\npoints = 0.5,0.5,0\nradius = 30\nrise = 60",
    "form = tree\ntree = beech,1,65,6,30,0,100,0,0,0,1,80,1\npoints = 0.5,0.5,0\nradius = 24\nrise = 70",
    "form = tree\ntree = scotspine,3,60,5,55,0,140,0,0,0,1,80,1\npoints = 0.5,0.5,0\nradius = 24\nrise = 70",
    "form = tree\ntree = kapok,1,90,5,40,0,100,0,0,0,1,80,1\npoints = 0.5,0.5,0\nradius = 40\nrise = 90",
    "form = tree\ntree = kapok,7,90,5,40,0,100,0,0,0,1,80,1\npoints = 0.5,0.5,0\nradius = 40\nrise = 90",
];

#[test]
fn trees_with_ivy_or_vines_at_their_start_are_as_they_were() {
    let names: Vec<String> = CLAD.iter().map(|text| text.lines().nth(1).unwrap().to_string()).collect();
    for text in CLAD {
        let built = build(&parse_spec(text).unwrap()).unwrap();
        assert!(built.shades.contains(&brickloft_core::tree::IVY), "{text}: no ivy or vines grown, so nothing of them is pinned");
    }
    let bricks: Vec<(usize, u64)> = CLAD.iter().map(|text| digest(text)).collect();
    let cells: Vec<(usize, u64)> = CLAD.iter().map(|text| shape(text)).collect();
    let said = pins::changed("CLAD_DIGESTS", &names, &bricks, &CLAD_DIGESTS) + &pins::changed("CLAD_SHAPES", &names, &cells, &CLAD_SHAPES);
    assert!(said.is_empty(), "{said}");
}

// Pinned anew on 2026-11-22 (climbfix51), when the climber came to be held
// to the wood and the surface (`tree::climber`: no cell of it floating, none
// buried): patches no further than 1.75 off the bark and square to it, no
// ivy in a closed crotch or among the crown's leaves, sprays 5 apart, vines
// hanging clear of the tree and 0.85 thick. Bricks 2520 to 2285, 2208 to
// 2091, 1400 to 1304, 2109 to 1860, 2693 to 2229 and 2683 to 2361; the
// trees' own parts are as they were (every pin of a tree without ivy holds).
const CLAD_DIGESTS: [(usize, u64); 6] = [(2285, 12572543121058566801), (2091, 13627809321549677108), (1304, 13338564172513135858), (1860, 9762209007028022568), (2229, 5161716688658209023), (2361, 3818578073419239975)];
const CLAD_SHAPES: [(usize, u64); 6] = [(4013, 15706850410682830612), (3767, 12666745082585854070), (2361, 16260352494027829545), (4664, 8066531167081236778), (5518, 2186269899442941505), (5680, 4151366775070359430)];
