//! Colouring a form's bricks.
//!
//! A brick is one colour, so a blend across a form is made brick by brick:
//! each takes the colour for where its centre lies. A smooth blend picks from
//! a few steps between the colours. A pattern's bricks are coloured by the
//! numbers the pattern gives them.
//!
//! A colour carries an alpha, how opaque it is (see [`Rgba`]). The game's
//! bricks are red, green and blue alone, and a colour less than opaque is
//! written as the game's glass (see `brz`), so the alpha is how
//! see-through the brick is.

use brickloft_core::shapes::CellBrick;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// one colour throughout
    Solid,
    /// a gradual change from the first colour to the last
    Blend,
    /// bands of each colour in turn
    Stripes,
    /// each brick the colour its pattern gives it: the tiles of a mosaic, the stones of a path
    Pattern,
}

pub const MODES: [(Mode, &str); 4] = [
    (Mode::Solid, "One colour"),
    (Mode::Blend, "Blend"),
    (Mode::Stripes, "Stripes"),
    (Mode::Pattern, "As the pattern has it"),
];

/// Steps between two neighbouring colours of a blend. More would be smoother
/// and would also be more distinct colours for the game to carry; past about
/// this many the eye stops seeing bands on a form a few dozen bricks long.
const STEPS: f64 = 6.0;

impl Mode {
    /// Every way of colouring, in the panel's order.
    pub const ALL: [Mode; 4] = [Mode::Solid, Mode::Blend, Mode::Stripes, Mode::Pattern];

    /// The word MCP's tools give and take for it (see `mcp_tools.json`).
    pub fn word(self) -> &'static str {
        match self {
            Mode::Solid => "one",
            Mode::Blend => "blend",
            Mode::Stripes => "stripes",
            Mode::Pattern => "pattern",
        }
    }
}

/// A colour: red, green and blue as sRGB bytes, then its alpha, how
/// opaque it is, of 255. The alpha is not multiplied into the rest, so a
/// pane keeps its tint however clear it is made; that is the form the
/// game takes the colour in, and the form egui's colour picker edits
/// (`Hsva::to_srgba_unmultiplied`).
///
/// The user asked for colours with alpha, so that a colour can be seen
/// through and a blend fades as well as changing hue (2026-11-18). The
/// alpha is the fourth byte of an array and not a field of a struct of
/// its own: an array of four is `Copy`, `Eq` and `Hash` as it stands, a
/// blend runs over its four parts by index as it ran over three, and
/// nothing about a colour needs guarding that a type would guard.
pub type Rgba = [u8; 4];

/// The alpha of a colour that is not seen through at all.
pub const OPAQUE: u8 = 255;

/// An opaque colour from its red, green and blue. The sets of colours
/// below are written as these three, being opaque but for one pane.
pub const fn opaque([r, g, b]: [u8; 3]) -> Rgba {
    [r, g, b, OPAQUE]
}

/// A set of colours written as red, green and blue, all opaque.
pub fn all_opaque(set: &[[u8; 3]]) -> Vec<Rgba> {
    set.iter().map(|c| opaque(*c)).collect()
}

/// The alpha a glazed form's panes start in: 51 of 255, eight tenths of
/// the way to clear, so that the game's glass is written at an intensity
/// of 8 (see `brickloft_core::glass::intensity`). It is the 80% the
/// Transparency slider of the Glass texture started at, before the slider
/// was taken away and the panes' colour given the alpha in its place (the
/// user, 2026-11-18).
pub const PANE_ALPHA: u8 = 51;

/// The alpha a Tiffany lamp's glass starts at: 102, which the game takes
/// as glass at an intensity of 6 (six tenths of the way to clear, see
/// `brickloft_core::glass::intensity`) and the editor draws at 105 of 255
/// (`drawn_alpha`). It was 128, the game's 5 and the editor's 125: half
/// solid, the glass over the far wall of the shade and the bronze inside
/// mixed every colour towards the brown the user saw ("the lack of
/// transparency makes it not aesthetically appealing"). One step clearer
/// shows the bulb and the far side through the near, as stained glass with
/// a light behind it does, and keeps each piece's own colour strong enough
/// to read; at a pane's 51 (intensity 8) the colours wash out to tints.
/// Each colour can be changed, its alpha with it.
pub const TIFFANY_ALPHA: u8 = 102;

/// The alpha stained glass starts at: the Tiffany lamp's, 102, glass at an
/// intensity of 6, and for its reason: at a plain pane's 51 the colours
/// wash out to tints and a picture cannot be read, and one step clearer
/// than half solid still shows the light through each piece.
pub const STAINED_ALPHA: u8 = TIFFANY_ALPHA;

/// The name a glazed form's colours go by: `stained glass` for the stained
/// kind, whose sets have a lead and eight colours of glass, and `glass`
/// for the plain kind's frame and pane.
pub fn glass_texture(spec: &brickloft_core::spec::Spec) -> &'static str {
    if spec.glass.is_some_and(|g| g.stained()) { "stained glass" } else { "glass" }
}

/// How solid the editor draws a brick of a colour of `alpha`, of 255: by
/// the game's step of glass for it (see
/// `brickloft_core::glass::tenths_clear`), from 225 for glass not seen
/// through down to 25 for clear. Never 0, at which the brick would not be
/// drawn at all.
///
/// It is the line the Glass texture's Transparency slider drew panes by,
/// 25 and 2 more for each percent short of clear, taken in the game's
/// tenths, so that a pane at the usual [`PANE_ALPHA`] looks as a pane at
/// the usual 80% did: 65, about a quarter, through which what is behind is
/// seen. The alpha itself, 51 there, would draw panes fainter than they
/// were; and drawn by the eleven steps, the editor shows what the game
/// will: a brick of alpha 250, which the game shows as glass not seen
/// through, is not drawn half clear.
pub fn drawn_alpha(alpha: u8) -> u8 {
    25 + 20 * (10 - brickloft_core::glass::tenths_clear(alpha))
}

/// The colour a brick left to the player's own colour is drawn in, and
/// written to the game in: the colour a form starts in. (Written out in
/// three places before.)
pub const UNPAINTED: Rgba = opaque([214, 208, 196]);

#[derive(Clone, PartialEq, Debug)]
pub struct Paint {
    pub mode: Mode,
    /// the colours, one to [`MOST_COLOURS`]
    pub colours: Vec<Rgba>,
    /// the direction a blend or stripes run in: 0, 1, 2 for x, y, z
    pub axis: usize,
    /// how wide a stripe is, in microbricks
    pub width: i32,
}

impl Default for Paint {
    fn default() -> Self {
        Paint { mode: Mode::Solid, colours: vec![UNPAINTED, opaque([70, 110, 190])], axis: 2, width: 2 }
    }
}

/// The colours a path of stones starts in: four browns and greys of
/// weathered stone.
pub const STONE: [[u8; 3]; 4] = [[168, 140, 120], [146, 122, 104], [190, 160, 130], [124, 110, 98]];

/// The colours a mosaic starts in: cream for the ground, then terracotta,
/// a deep blue and ochre, which the features of its pattern share (see
/// `brickloft_core::pattern::colour_of`). Four and not one for each of a
/// pattern's seven features: a floor reads as one design in a few colours,
/// and anyone who wants each feature picked out adds colours to the list.
pub const MOSAIC: [[u8; 3]; 4] = [[226, 214, 190], [176, 84, 60], [44, 74, 122], [204, 160, 72]];

/// The colours a rug starts in: a deep red ground, then old gold, a dark
/// blue, ivory, a warm red, leaf green, a dark green and saffron, one for
/// each feature of the rug (see `brickloft_core::pattern::rug_garden`):
/// its lines, its dark ground and its pale one, petals, leaves, the
/// shaded side of a leaf and the ground of the corners, and the hearts of
/// flowers. The gold is darker than the saffron, so that a heart shows
/// inside an outline, and the leaf green light enough to show on the red.
/// In every set the second colour must show on all the others, being the
/// outline of everything, and the third and fourth on each other and on
/// the first, being grounds that lie side by side.
pub const RUG: [[u8; 3]; 8] = [[112, 22, 30], [200, 150, 56], [24, 50, 92], [236, 220, 180], [198, 74, 44], [96, 140, 72], [24, 84, 66], [244, 204, 104]];

/// The colours a floor of planks starts in: eight browns a little apart,
/// one for each number a board may have.
pub const WOOD: [[u8; 3]; 8] = [[150, 104, 64], [133, 90, 54], [166, 118, 76], [120, 80, 48], [158, 110, 66], [140, 98, 62], [172, 126, 84], [128, 88, 56]];

/// The sets of colours a mosaic of a style may be given, the first being
/// the set it starts in. Asking for another seed takes the next set too,
/// so that a new pattern comes in new colours. They are sets chosen to go
/// together, and not colours drawn at random, which seldom do.
///
/// In every set the first colour is the ground and the rest are for the
/// pattern's features (see `brickloft_core::pattern::colour_of`).
///
/// Every colour is opaque but a glazed form's panes, which start at
/// [`PANE_ALPHA`]. The sets are written as red, green and blue in
/// [`opaque_palettes`] and given their alphas here: an alpha on each of
/// some two thousand colours, nearly all 255, would make the table harder
/// to read for the sake of one colour in it.
pub fn palettes(style: &str) -> Vec<Vec<Rgba>> {
    let mut sets: Vec<Vec<Rgba>> = opaque_palettes(style).iter().map(|set| all_opaque(set)).collect();
    if style == "glass" {
        for set in &mut sets {
            set[brickloft_core::glass::PANE as usize][3] = PANE_ALPHA;
        }
    }
    if style == "tiffany" {
        for set in &mut sets {
            for at in brickloft_core::furniture::TIFFANY_GLASS {
                set[at as usize][3] = TIFFANY_ALPHA;
            }
        }
    }
    // (stained glass: every colour but the lead, the first)
    if style == "stained glass" {
        for set in &mut sets {
            for colour in set.iter_mut().skip(1) {
                colour[3] = STAINED_ALPHA;
            }
        }
    }
    sets
}

/// The sets of colours of [`palettes`], as red, green and blue.
fn opaque_palettes(style: &str) -> &'static [&'static [[u8; 3]]] {
    match style {
        // a deep red ground; dark blue; teal; ivory; black and gold
        "rug" => &[
            &RUG,
            &[[20, 36, 72], [200, 150, 56], [140, 28, 34], [236, 220, 180], [198, 74, 44], [96, 140, 72], [30, 96, 80], [244, 204, 104]],
            &[[16, 70, 78], [226, 200, 140], [170, 44, 36], [244, 228, 190], [214, 120, 60], [200, 160, 70], [120, 24, 30], [250, 210, 120]],
            &[[236, 222, 186], [120, 24, 30], [24, 50, 92], [206, 160, 70], [170, 44, 36], [62, 110, 62], [20, 60, 60], [226, 132, 52]],
            &[[26, 18, 20], [212, 165, 70], [112, 22, 30], [236, 220, 180], [176, 60, 40], [90, 110, 60], [70, 14, 24], [240, 196, 96]],
        ],
        // browns; pale ash; ebony; painted blue; weathered grey; mahogany
        "planks" => &[
            &WOOD,
            &[[226, 214, 196], [214, 200, 180], [234, 224, 208], [204, 190, 170], [220, 208, 190], [210, 196, 176], [238, 230, 216], [198, 184, 164]],
            &[[44, 40, 38], [36, 32, 30], [54, 50, 46], [30, 27, 25], [48, 44, 40], [40, 36, 34], [58, 54, 50], [34, 30, 28]],
            &[[70, 98, 128], [58, 84, 112], [84, 112, 142], [50, 74, 100], [76, 104, 134], [64, 90, 120], [92, 120, 150], [54, 80, 106]],
            &[[140, 138, 132], [124, 122, 116], [154, 152, 146], [112, 110, 104], [146, 144, 138], [132, 130, 124], [162, 160, 154], [118, 116, 110]],
            &[[120, 52, 36], [104, 44, 30], [134, 62, 42], [92, 38, 26], [126, 56, 38], [112, 48, 32], [142, 68, 46], [98, 42, 28]],
        ],
        // red brick in pale mortar; yellow stock brick; dark engineering brick; whitewash
        "bricks" => &[
            &[[196, 190, 178], [150, 62, 44], [136, 54, 40], [162, 72, 50], [124, 48, 36], [156, 66, 46], [142, 58, 42], [170, 78, 54]],
            &[[160, 154, 140], [196, 168, 104], [182, 152, 92], [206, 180, 118], [170, 140, 84], [200, 172, 110], [188, 160, 98], [212, 186, 126]],
            &[[150, 148, 144], [72, 70, 80], [62, 60, 70], [82, 80, 90], [56, 54, 62], [76, 74, 84], [66, 64, 74], [88, 86, 96]],
            &[[176, 172, 164], [236, 232, 224], [226, 222, 212], [242, 238, 230], [218, 214, 204], [232, 228, 218], [222, 218, 208], [246, 242, 236]],
        ],
        // grey stone in dark mortar; sandstone; slate
        "cobblestone" => &[
            &[[70, 68, 64], [150, 146, 138], [132, 128, 120], [164, 160, 150], [120, 116, 108], [156, 150, 140], [140, 136, 126], [172, 166, 154]],
            &[[96, 82, 64], [204, 176, 130], [190, 160, 116], [214, 188, 144], [178, 148, 106], [208, 180, 136], [196, 166, 122], [220, 196, 152]],
            &[[40, 44, 52], [96, 108, 124], [84, 96, 112], [108, 120, 136], [74, 86, 100], [100, 112, 128], [90, 102, 118], [114, 126, 142]],
        ],
        // Glass: the frame, then the panes. The first is the user's own
        // greenhouse, a dark grey frame and a warm white glass; then white
        // paint with a green tint to the glass, black iron, a Victorian
        // conservatory's green, and bronze.
        "glass" => &[
            &[[61, 61, 64], [234, 224, 214]],
            &[[236, 236, 232], [200, 224, 222]],
            &[[28, 28, 30], [222, 232, 238]],
            &[[44, 84, 58], [228, 234, 224]],
            &[[132, 96, 54], [238, 228, 204]],
        ],
        // A Canvas: the frame, then the face where the picture gives a
        // brick no colour of its own (each brick of a picture is its own
        // colour: see `state::picture_colours`), a primed canvas's
        // off-white, `brickloft_core::canvas::BLANK`. A dark walnut frame,
        // then black, gilt and white ones.
        "canvas" => &[
            &[[70, 50, 36], brickloft_core::canvas::BLANK],
            &[[28, 28, 30], brickloft_core::canvas::BLANK],
            &[[176, 140, 64], brickloft_core::canvas::BLANK],
            &[[236, 236, 232], brickloft_core::canvas::BLANK],
        ],
        // Stained glass: the lead, then the eight colours of glass in the
        // order of `brickloft_core::glass::stained`'s numbers (a blue, a
        // red, a green, a gold, a pale glass, a violet, a deep blue and a
        // leaf green), which a picture draws its parts in by what they are
        // and coloured pieces take the first few of. The first set is the
        // jewel colours of the plan: cobalt, ruby, emerald and amber in a
        // dark grey lead. Then a medieval set, darker and deeper, in black
        // lead; a paler set of Art Nouveau glass in a warm grey; and a warm
        // set in a bronze lead, as a Tiffany lamp's.
        "stained glass" => &[
            &[[52, 52, 56], [40, 80, 200], [190, 30, 50], [30, 150, 80], [240, 170, 40], [242, 232, 200], [120, 50, 160], [28, 40, 120], [120, 190, 70]],
            &[[34, 32, 30], [30, 60, 160], [160, 20, 30], [20, 110, 60], [220, 160, 30], [236, 226, 196], [90, 30, 120], [20, 28, 80], [110, 150, 50]],
            &[[86, 80, 72], [120, 170, 230], [230, 110, 140], [130, 190, 140], [245, 200, 100], [250, 240, 215], [180, 140, 220], [70, 100, 170], [170, 215, 110]],
            &[[96, 74, 46], [40, 140, 160], [200, 40, 40], [110, 150, 40], [245, 140, 30], [245, 235, 205], [130, 50, 110], [40, 50, 130], [160, 210, 60]],
        ],
        // A tree's colours are for its parts, in the order of
        // `brickloft_core::tree`'s numbers: the trunk, leaves, leaves in
        // shade, new growth, limbs, the top of a pine's boughs or the rib
        // of a frond, and two for its extras (baubles and a star,
        // coconuts and the fibre under a palm's crown). A kind that may
        // carry ivy or vines (`brickloft_core::tree::climber_fits`) has
        // four more, for them: their stems and their leaves in three tones
        // (`IVY_STEM` to `IVY_LIGHT`). Ivy is evergreen, a glossy dark
        // green in every season and on an oak in its autumn gold, with
        // lighter new growth in spring; a kapok's vines are a liana's.
        // spruce green; under snow; a blue spruce; a fir in frost
        "pine" => &[
            &[[86, 60, 42], [36, 90, 54], [22, 62, 42], [72, 126, 66], [104, 76, 52], [52, 108, 60], [190, 38, 44], [238, 196, 70]],
            &[[80, 58, 44], [30, 78, 54], [20, 56, 42], [48, 100, 62], [98, 74, 54], [240, 244, 248], [190, 38, 44], [238, 196, 70]],
            &[[90, 70, 56], [70, 112, 108], [48, 84, 86], [112, 150, 140], [108, 86, 68], [92, 132, 124], [200, 200, 210], [70, 110, 190]],
            &[[70, 52, 42], [34, 70, 56], [22, 50, 44], [150, 184, 170], [88, 68, 54], [214, 228, 228], [176, 30, 40], [240, 240, 244]],
        ],
        // a coconut palm; a paler, dustier one; at sunset
        "palm" => &[
            &[[150, 126, 98], [58, 126, 56], [42, 98, 48], [112, 162, 64], [112, 92, 70], [146, 158, 72], [92, 64, 38], [124, 96, 62]],
            &[[168, 150, 124], [96, 136, 78], [72, 110, 66], [150, 172, 96], [132, 114, 92], [170, 170, 104], [70, 110, 50], [140, 112, 78]],
            &[[112, 84, 66], [44, 96, 60], [30, 70, 52], [150, 150, 60], [84, 62, 50], [176, 140, 64], [70, 48, 32], [100, 72, 50]],
        ],
        // an oak in summer; in early autumn; in late autumn; in spring
        "oak" => &[
            &[[82, 64, 48], [70, 116, 46], [46, 88, 38], [112, 152, 60], [100, 80, 60], [112, 152, 60], [120, 90, 50], [150, 120, 70], [92, 74, 56], [46, 86, 46], [30, 62, 36], [78, 118, 60]],
            &[[80, 62, 48], [204, 142, 40], [168, 92, 32], [226, 186, 64], [98, 78, 60], [226, 186, 64], [120, 90, 50], [150, 120, 70], [92, 74, 56], [46, 86, 46], [30, 62, 36], [78, 118, 60]],
            &[[70, 54, 44], [170, 62, 32], [120, 40, 30], [214, 120, 40], [88, 68, 54], [214, 120, 40], [120, 90, 50], [150, 120, 70], [92, 74, 56], [46, 86, 46], [30, 62, 36], [78, 118, 60]],
            &[[90, 72, 54], [130, 174, 70], [86, 136, 58], [176, 204, 96], [108, 88, 66], [176, 204, 96], [120, 90, 50], [150, 120, 70], [96, 80, 60], [60, 104, 52], [40, 78, 40], [110, 150, 70]],
        ],
        // A bush and a flower use the same eight numbers: stems, three
        // greens, canes or the green back of a flower's head, petals, a
        // second colour of petal or the outer seeds, and the heart.
        // box green; a dark yew; golden privet
        "boxwood" => &[
            &[[92, 74, 54], [58, 110, 52], [38, 82, 42], [96, 142, 62], [106, 88, 64], [96, 142, 62], [200, 40, 44], [240, 210, 90]],
            &[[70, 56, 46], [36, 80, 50], [24, 58, 40], [60, 108, 62], [84, 68, 54], [60, 108, 62], [206, 44, 40], [240, 210, 90]],
            &[[100, 80, 56], [150, 164, 60], [108, 130, 50], [198, 196, 84], [112, 92, 66], [198, 196, 84], [232, 128, 36], [240, 210, 90]],
        ],
        // a beech in summer; in its copper autumn; in fresh spring green; a copper beech
        "beech" => &[
            &[[150, 152, 148], [60, 112, 50], [40, 84, 42], [104, 150, 64], [126, 128, 122], [104, 150, 64], [120, 90, 50], [150, 120, 70], [92, 74, 56], [46, 86, 46], [30, 62, 36], [78, 118, 60]],
            &[[146, 148, 144], [190, 112, 40], [150, 78, 30], [222, 160, 56], [122, 124, 118], [222, 160, 56], [120, 90, 50], [150, 120, 70], [92, 74, 56], [46, 86, 46], [30, 62, 36], [78, 118, 60]],
            &[[156, 158, 152], [136, 184, 70], [96, 148, 60], [186, 214, 100], [132, 134, 128], [186, 214, 100], [120, 90, 50], [150, 120, 70], [96, 80, 60], [60, 104, 52], [40, 78, 40], [110, 150, 70]],
            &[[140, 140, 138], [108, 44, 56], [76, 30, 44], [150, 66, 70], [118, 118, 114], [150, 66, 70], [120, 90, 50], [150, 120, 70], [92, 74, 56], [46, 86, 46], [30, 62, 36], [78, 118, 60]],
        ],
        // a box hedge with red berries; a dark yew; golden privet with orange berries
        "hedge" => &[
            &[[92, 74, 54], [58, 110, 52], [38, 82, 42], [96, 142, 62], [106, 88, 64], [96, 142, 62], [200, 40, 44], [240, 210, 90]],
            &[[70, 56, 46], [36, 80, 50], [24, 58, 40], [60, 108, 62], [84, 68, 54], [60, 108, 62], [206, 44, 40], [240, 210, 90]],
            &[[100, 80, 56], [150, 164, 60], [108, 130, 50], [198, 196, 84], [112, 92, 66], [198, 196, 84], [232, 128, 36], [240, 210, 90]],
        ],
        // A cherry: dark bark; blossom in a middle tone, a deep one and a
        // pale one; dark limbs; a bronze young leaf; dark buds; and the
        // pale bands on its trunk. Pale pink; deep pink; white; mixed
        // pinks and white; and out of blossom, in summer leaf and in
        // autumn, where the same parts are leaves.
        "cherry" => &[
            &[[62, 44, 42], [246, 196, 212], [232, 150, 178], [252, 236, 240], [52, 38, 38], [150, 110, 70], [176, 60, 100], [124, 96, 88]],
            &[[62, 44, 42], [236, 130, 170], [208, 84, 136], [248, 190, 210], [52, 38, 38], [146, 100, 66], [150, 40, 86], [124, 96, 88]],
            &[[62, 44, 42], [250, 244, 244], [238, 214, 222], [255, 252, 250], [52, 38, 38], [156, 126, 80], [214, 150, 170], [124, 96, 88]],
            &[[62, 44, 42], [244, 170, 196], [214, 96, 146], [254, 246, 246], [52, 38, 38], [150, 110, 70], [168, 50, 94], [124, 96, 88]],
            &[[66, 48, 44], [78, 130, 58], [54, 100, 48], [116, 162, 72], [56, 42, 40], [140, 170, 80], [60, 90, 44], [128, 100, 90]],
            &[[66, 48, 44], [214, 120, 44], [176, 60, 36], [236, 176, 60], [56, 42, 40], [200, 150, 50], [140, 40, 30], [128, 100, 90]],
        ],
        // a birch: white bark, its marks the seventh colour; autumn gold; spring
        "birch" => &[
            &[[232, 230, 222], [92, 142, 60], [66, 112, 50], [136, 176, 76], [70, 62, 56], [136, 176, 76], [44, 40, 38], [150, 120, 70], [92, 74, 56], [46, 86, 46], [30, 62, 36], [78, 118, 60]],
            &[[232, 230, 222], [222, 178, 50], [190, 140, 40], [240, 208, 84], [70, 62, 56], [240, 208, 84], [44, 40, 38], [150, 120, 70], [92, 74, 56], [46, 86, 46], [30, 62, 36], [78, 118, 60]],
            &[[236, 234, 226], [140, 186, 80], [104, 152, 66], [184, 214, 108], [74, 66, 60], [184, 214, 108], [48, 44, 42], [150, 120, 70], [96, 80, 60], [60, 104, 52], [40, 78, 40], [110, 150, 70]],
        ],
        // a willow: grey-green; the gold of its shoots in spring; autumn
        "willow" => &[
            &[[96, 84, 66], [108, 146, 70], [78, 116, 58], [156, 184, 96], [110, 96, 74], [156, 184, 96], [120, 90, 50], [150, 120, 70]],
            &[[96, 84, 66], [150, 172, 70], [112, 140, 58], [204, 204, 96], [112, 98, 74], [204, 204, 96], [120, 90, 50], [150, 120, 70]],
            &[[92, 80, 64], [196, 170, 60], [160, 130, 48], [224, 204, 96], [106, 92, 72], [224, 204, 96], [120, 90, 50], [150, 120, 70]],
        ],
        // a date palm: grey-green fronds and orange dates; a dustier one
        "datepalm" => &[
            &[[128, 104, 78], [86, 122, 84], [62, 96, 68], [124, 152, 100], [98, 78, 58], [150, 150, 96], [214, 130, 40], [120, 92, 60]],
            &[[150, 130, 104], [110, 136, 100], [84, 110, 84], [146, 164, 120], [118, 100, 80], [166, 162, 116], [196, 112, 44], [136, 110, 78]],
        ],
        // a Scots pine: grey bark below, orange limbs above, blue-green needles; under snow
        "scotspine" => &[
            &[[104, 88, 76], [50, 100, 76], [34, 76, 60], [84, 132, 94], [192, 112, 62], [84, 132, 94], [120, 90, 50], [150, 120, 70], [92, 74, 56], [46, 86, 46], [30, 62, 36], [78, 118, 60]],
            &[[100, 86, 76], [44, 88, 72], [30, 66, 56], [236, 240, 244], [184, 108, 62], [236, 240, 244], [120, 90, 50], [150, 120, 70], [92, 74, 56], [46, 86, 46], [30, 62, 36], [78, 118, 60]],
        ],
        // a cypress: dark green; a blue juniper; golden
        "cypress" => &[
            &[[96, 76, 58], [38, 84, 54], [24, 60, 42], [62, 110, 64], [96, 76, 58], [62, 110, 64], [120, 90, 50], [150, 120, 70]],
            &[[100, 84, 70], [78, 116, 118], [54, 88, 94], [118, 152, 150], [100, 84, 70], [118, 152, 150], [120, 90, 50], [150, 120, 70]],
            &[[100, 80, 58], [150, 160, 56], [110, 126, 48], [200, 196, 80], [100, 80, 58], [200, 196, 80], [120, 90, 50], [150, 120, 70]],
        ],
        // a yucca: green blades and cream bells; a blue agave; yellow-edged
        "yucca" => &[
            &[[112, 96, 72], [78, 128, 76], [56, 100, 62], [118, 160, 96], [128, 150, 96], [244, 238, 214], [200, 80, 90], [240, 210, 90]],
            &[[112, 100, 84], [92, 132, 136], [66, 104, 112], [132, 166, 166], [120, 150, 140], [244, 238, 214], [200, 80, 90], [240, 210, 90]],
            &[[112, 96, 72], [86, 136, 70], [60, 104, 56], [222, 212, 110], [128, 150, 96], [244, 238, 214], [200, 80, 90], [240, 210, 90]],
        ],
        // Phase 8's plants. The cacti and succulents: their crests, grooves,
        // lit parts, fruit, areoles' wool, spines or teeth, and flowers.
        // A saguaro: grey-green with white flowers and red fruit; dusty
        "saguaro" => &[
            &[[112, 98, 76], [78, 122, 72], [54, 92, 58], [110, 150, 92], [196, 44, 62], [236, 230, 210], [214, 196, 150], [250, 248, 236]],
            &[[112, 98, 76], [104, 132, 96], [76, 104, 76], [138, 162, 120], [176, 52, 64], [230, 226, 212], [200, 186, 150], [250, 246, 230]],
        ],
        // an organ pipe: darker green, pale flowers; a hedgehog's magenta ones
        "organpipe" => &[
            &[[112, 98, 76], [70, 112, 74], [46, 82, 56], [100, 140, 96], [188, 60, 70], [230, 224, 204], [206, 190, 150], [240, 222, 226]],
            &[[112, 98, 76], [80, 120, 78], [54, 90, 58], [110, 148, 96], [200, 60, 120], [232, 226, 206], [210, 196, 160], [214, 52, 150]],
        ],
        // a barrel: the fishhook's red spines and orange flowers; the golden barrel's yellow
        "barrel" => &[
            &[[112, 98, 76], [82, 124, 74], [56, 92, 56], [112, 150, 90], [220, 170, 40], [226, 214, 180], [176, 52, 46], [236, 120, 40]],
            &[[112, 98, 76], [96, 138, 76], [66, 104, 58], [128, 164, 92], [220, 190, 60], [246, 234, 200], [236, 206, 70], [248, 214, 60]],
        ],
        // a candelabra: bark and green branches, dark thorns, yellow-green flowers, red capsules; blue-green
        "candelabra" => &[
            &[[106, 96, 80], [74, 118, 70], [48, 84, 52], [104, 146, 90], [180, 50, 46], [200, 200, 160], [52, 44, 38], [196, 198, 92]],
            &[[110, 102, 90], [86, 126, 112], [58, 94, 84], [118, 154, 140], [180, 50, 46], [200, 200, 170], [52, 44, 38], [196, 198, 92]],
        ],
        // a prickly pear: green pads, yellow flowers and purple fruit; the purple-padded kind
        "pricklypear" => &[
            &[[110, 100, 74], [104, 142, 74], [76, 112, 58], [136, 170, 94], [150, 34, 84], [230, 220, 160], [210, 196, 140], [246, 214, 70]],
            &[[110, 100, 74], [122, 112, 136], [92, 82, 112], [150, 140, 160], [150, 34, 84], [236, 226, 170], [210, 196, 140], [246, 214, 70]],
        ],
        // an agave: blue-grey; with yellow edges
        "agave" => &[
            &[[96, 104, 90], [112, 146, 150], [84, 116, 124], [146, 176, 176], [120, 120, 80], [200, 210, 200], [70, 56, 46], [236, 210, 70]],
            &[[96, 104, 90], [96, 136, 92], [70, 108, 72], [214, 204, 104], [120, 120, 80], [200, 210, 190], [70, 56, 46], [236, 210, 70]],
        ],
        // an aloe: green flecked white, yellow flowers; coral; a zebra haworthia, dark with white bands
        "aloe" => &[
            &[[110, 100, 80], [104, 146, 94], [78, 118, 76], [136, 172, 118], [140, 120, 80], [226, 232, 214], [230, 236, 220], [246, 206, 64]],
            &[[110, 100, 80], [134, 140, 96], [108, 112, 76], [168, 168, 120], [140, 120, 80], [230, 226, 206], [232, 230, 214], [236, 96, 60]],
            &[[90, 84, 70], [50, 80, 58], [34, 60, 44], [70, 104, 76], [120, 110, 80], [236, 238, 230], [236, 238, 230], [230, 220, 200]],
        ],
        // The fungi: stem, cap, scales or the cap's middle, a lit or pale
        // part, ink or spores, warts, gills or pores, the ring and volva.
        // A fly agaric: red with white warts; the orange one
        "flyagaric" => &[
            &[[244, 240, 228], [206, 36, 30], [150, 24, 24], [232, 80, 50], [40, 34, 34], [250, 248, 238], [246, 242, 230], [240, 236, 222]],
            &[[244, 240, 228], [236, 150, 40], [190, 104, 30], [246, 186, 70], [40, 34, 34], [250, 246, 226], [246, 240, 220], [240, 234, 214]],
        ],
        // a porcini: brown bun, pale stem, olive pores; the dark bay
        "porcini" => &[
            &[[226, 214, 186], [150, 96, 54], [110, 66, 36], [176, 122, 74], [60, 44, 30], [246, 240, 226], [210, 200, 120], [226, 214, 186]],
            &[[214, 196, 166], [96, 56, 34], [70, 40, 26], [124, 78, 48], [60, 44, 30], [240, 232, 216], [200, 190, 110], [214, 196, 166]],
        ],
        // a chanterelle: egg yolk yellow; pale
        "chanterelle" => &[
            &[[232, 170, 50], [240, 178, 48], [214, 146, 40], [248, 204, 90], [120, 80, 30], [244, 196, 80], [226, 160, 50], [240, 178, 48]],
            &[[238, 214, 160], [244, 222, 168], [222, 196, 140], [250, 236, 196], [120, 96, 60], [246, 226, 180], [232, 206, 150], [244, 222, 168]],
        ],
        // brackets: the artist's conk, brown banded with a white face; chicken of the woods; the oyster
        "bracket" => &[
            &[[104, 84, 64], [120, 84, 52], [80, 56, 38], [168, 130, 90], [60, 44, 30], [230, 220, 200], [236, 230, 216], [236, 230, 216]],
            &[[104, 84, 64], [238, 150, 40], [200, 110, 30], [246, 206, 70], [60, 44, 30], [246, 220, 120], [244, 214, 100], [244, 214, 100]],
            &[[104, 84, 64], [176, 170, 160], [130, 124, 116], [210, 204, 194], [60, 44, 30], [230, 226, 216], [236, 232, 222], [236, 232, 222]],
        ],
        // the climbing vine: one green, as the user's prefab (38, 92, 38), with white flowers; purple flowers; autumn
        "vine" => &[
            &[[70, 84, 44], [38, 92, 38], [30, 72, 32], [58, 116, 52], [126, 98, 70], [244, 240, 232], [38, 92, 38], [240, 210, 80]],
            &[[70, 84, 44], [52, 104, 46], [36, 80, 36], [76, 128, 60], [126, 98, 70], [150, 80, 180], [52, 104, 46], [240, 220, 120]],
            &[[90, 70, 46], [200, 90, 40], [160, 50, 30], [226, 150, 50], [126, 98, 70], [240, 230, 200], [200, 90, 40], [240, 210, 80]],
        ],
        // The jungle's (2026-11-20), in the same eight numbers: trunk or
        // stalks, three greens, limbs or joints, a rib or vein or the tips
        // of bracts, and two of flower or fruit. Every green of theirs is
        // bluer than a lawn's and lighter than the tropical ground's, so
        // that each stands clear of the blades of every one of grass's
        // sets, whichever the landscape is in (see
        // `every_jungle_plant_stands_clear_of_every_ground`): a lawn's
        // greens are the middle of the yellow-greens, and a jungle green
        // of the same hue was lost in them.
        // a kapok: grey bark; a deeper green
        "kapok" => &[
            &[[150, 148, 136], [52, 112, 84], [34, 84, 64], [86, 146, 96], [128, 124, 112], [86, 146, 96], [120, 90, 50], [150, 120, 70], [100, 78, 56], [50, 114, 94], [34, 88, 72], [88, 148, 118]],
            &[[136, 134, 124], [40, 100, 84], [26, 76, 62], [72, 134, 108], [116, 112, 102], [72, 134, 108], [120, 90, 50], [150, 120, 70], [100, 78, 56], [50, 114, 94], [34, 88, 72], [88, 148, 118]],
        ],
        // a banana: a pale green trunk, green fruit and a purple bell; ripe yellow fruit
        "banana" => &[
            &[[128, 136, 84], [96, 164, 112], [66, 128, 88], [140, 196, 132], [112, 140, 80], [176, 200, 140], [176, 196, 70], [112, 40, 72]],
            &[[136, 132, 88], [96, 164, 112], [66, 128, 88], [140, 196, 132], [118, 136, 82], [176, 200, 140], [240, 208, 60], [112, 40, 72]],
        ],
        // a tree fern: a dark fibrous trunk; a darker, bluer one
        "treefern" => &[
            &[[74, 54, 40], [70, 132, 96], [46, 104, 80], [106, 164, 112], [96, 72, 50], [96, 120, 64], [120, 90, 50], [150, 120, 70]],
            &[[58, 44, 36], [46, 110, 92], [30, 84, 72], [80, 140, 116], [80, 60, 46], [84, 110, 70], [120, 90, 50], [150, 120, 70]],
        ],
        // bamboo: green canes; golden canes; black canes
        "bamboo" => &[
            &[[126, 156, 72], [84, 150, 104], [58, 122, 92], [124, 178, 124], [92, 112, 56], [124, 178, 124], [120, 90, 50], [150, 120, 70]],
            &[[214, 190, 90], [84, 150, 104], [58, 122, 92], [124, 178, 124], [150, 140, 70], [124, 178, 124], [120, 90, 50], [150, 120, 70]],
            &[[52, 46, 42], [84, 150, 104], [58, 122, 92], [124, 178, 124], [96, 88, 72], [124, 178, 124], [120, 90, 50], [150, 120, 70]],
        ],
        // a monstera: deep glossy green; variegated, its young leaf and its ribs cream
        "monstera" => &[
            &[[70, 110, 70], [30, 96, 74], [18, 74, 60], [56, 126, 96], [70, 110, 70], [56, 126, 96], [120, 90, 50], [150, 120, 70]],
            &[[80, 118, 76], [36, 104, 80], [22, 80, 64], [220, 226, 200], [80, 118, 76], [220, 226, 200], [120, 90, 50], [150, 120, 70]],
        ],
        // an elephant ear: green with pale veins on green stalks; dark with purple stalks
        "elephantear" => &[
            &[[104, 128, 92], [60, 132, 108], [40, 102, 84], [98, 164, 134], [104, 128, 92], [206, 226, 196], [120, 90, 50], [150, 120, 70]],
            &[[96, 58, 86], [40, 90, 80], [28, 70, 64], [70, 120, 104], [96, 58, 86], [190, 210, 186], [120, 90, 50], [150, 120, 70]],
        ],
        // a bird of paradise: grey-green leaves, orange sepals, a blue arrow and a blue-grey beak; Mandela's gold, yellow
        "birdofparadise" => &[
            &[[92, 120, 88], [96, 132, 120], [70, 104, 96], [132, 162, 148], [92, 120, 88], [56, 76, 196], [246, 140, 30], [84, 92, 116]],
            &[[92, 120, 88], [90, 126, 112], [66, 100, 92], [126, 156, 140], [92, 120, 88], [70, 90, 200], [250, 204, 44], [96, 110, 104]],
        ],
        // a heliconia: red bracts with yellow tips; yellow with green tips; the hanging kind's red with yellow-green
        "heliconia" => &[
            &[[96, 128, 76], [64, 138, 96], [44, 110, 84], [102, 168, 120], [96, 128, 76], [244, 204, 60], [208, 36, 44], [236, 220, 120]],
            &[[96, 128, 76], [64, 138, 96], [44, 110, 84], [102, 168, 120], [96, 128, 76], [126, 176, 72], [244, 198, 40], [240, 236, 180]],
            &[[96, 128, 76], [64, 138, 96], [44, 110, 84], [102, 168, 120], [96, 128, 76], [190, 210, 80], [226, 40, 48], [246, 220, 90]],
        ],
        // a hibiscus: red with a dark eye; pink; yellow
        "hibiscus" => &[
            &[[96, 80, 58], [34, 100, 72], [22, 78, 60], [62, 130, 92], [96, 80, 58], [244, 210, 60], [214, 30, 46], [110, 14, 30]],
            &[[96, 80, 58], [34, 100, 72], [22, 78, 60], [62, 130, 92], [96, 80, 58], [246, 222, 90], [238, 110, 160], [150, 30, 80]],
            &[[96, 80, 58], [34, 100, 72], [22, 78, 60], [62, 130, 92], [96, 80, 58], [250, 236, 150], [248, 200, 50], [170, 40, 40]],
        ],
        // an orchid: grey roots and a green spray; pink with a magenta lip; white with a yellow one; purple; yellow
        "orchid" => &[
            &[[84, 112, 70], [58, 118, 100], [40, 92, 76], [92, 150, 126], [168, 172, 160], [92, 150, 126], [240, 176, 214], [190, 30, 120]],
            &[[84, 112, 70], [58, 118, 100], [40, 92, 76], [92, 150, 126], [168, 172, 160], [92, 150, 126], [248, 246, 242], [240, 200, 60]],
            &[[84, 112, 70], [58, 118, 100], [40, 92, 76], [92, 150, 126], [168, 172, 160], [92, 150, 126], [150, 70, 180], [96, 30, 120]],
            &[[84, 112, 70], [58, 118, 100], [40, 92, 76], [92, 150, 126], [168, 172, 160], [92, 150, 126], [246, 214, 70], [200, 70, 40]],
        ],
        // a liana: brown woody stems, green leaves
        "liana" => &[
            &[[100, 78, 56], [50, 114, 94], [34, 88, 72], [88, 148, 118], [114, 92, 66], [88, 148, 118], [120, 90, 50], [150, 120, 70]],
        ],
        // daisies: white rays round yellow; pink; yellow
        "daisy" => &[
            &[[96, 138, 64], [72, 126, 62], [52, 100, 50], [112, 158, 78], [88, 128, 60], [248, 248, 244], [244, 200, 40], [200, 150, 30]],
            &[[96, 138, 64], [72, 126, 62], [52, 100, 50], [112, 158, 78], [88, 128, 60], [240, 150, 180], [244, 200, 40], [200, 150, 30]],
            &[[96, 138, 64], [72, 126, 62], [52, 100, 50], [112, 158, 78], [88, 128, 60], [250, 220, 60], [150, 100, 40], [110, 70, 30]],
        ],
        // daffodils: all yellow; white with a yellow trumpet; white with an orange one
        "daffodil" => &[
            &[[98, 140, 70], [74, 128, 72], [54, 102, 60], [114, 160, 90], [110, 150, 70], [250, 220, 50], [244, 178, 24], [200, 130, 20]],
            &[[98, 140, 70], [74, 128, 72], [54, 102, 60], [114, 160, 90], [110, 150, 70], [250, 248, 238], [248, 210, 50], [220, 150, 20]],
            &[[98, 140, 70], [74, 128, 72], [54, 102, 60], [114, 160, 90], [110, 150, 70], [250, 248, 238], [240, 120, 30], [200, 80, 20]],
        ],
        // a bed: petals, a second colour (trumpets, inner petals, discs) and hearts
        "bed" => &[
            &[[98, 140, 70], [74, 128, 72], [54, 102, 60], [114, 160, 90], [100, 140, 66], [240, 96, 110], [250, 214, 60], [250, 244, 230]],
            &[[98, 140, 70], [74, 128, 72], [54, 102, 60], [114, 160, 90], [100, 140, 66], [250, 246, 240], [240, 150, 180], [248, 210, 80]],
            &[[98, 140, 70], [74, 128, 72], [54, 102, 60], [114, 160, 90], [100, 140, 66], [230, 60, 40], [250, 170, 30], [250, 226, 80]],
            // the user's Smaller Flowers, as measured: two greens, a paler one for the sepals, magenta and mauve heads
            &[[92, 130, 38], [92, 130, 38], [83, 108, 50], [124, 164, 64], [92, 130, 38], [136, 46, 113], [113, 69, 102], [124, 164, 64]],
        ],
        // Grass: its soil first, then three greens, then its pond: the bed
        // (and the heads of reeds), the water, sand and stones. Then its
        // cliffs (`brickloft_core::grass::CLIFF` and on): the darker tone
        // of bare soil, three greys of rock, the ledges on top of the
        // rock, and the white water under a fall. Last a reed's leaf and
        // the darker foot of it (`brickloft_core::grass::REED_LEAF`): the
        // blades' own greens in the first five sets, as reeds were before
        // they had colours of their own, and a reed's green by water in the
        // climates'. A lawn; a meadow; dry, with rock the colour of sandstone
        "grass" => &[
            &[[92, 70, 46], [76, 150, 58], [54, 122, 48], [112, 176, 72], [70, 54, 40], [70, 130, 190], [214, 196, 150], [132, 130, 124], [68, 50, 34], [126, 124, 120], [96, 95, 94], [154, 151, 144], [140, 146, 126], [236, 244, 248], [76, 150, 58], [54, 122, 48]],
            &[[100, 78, 50], [96, 148, 62], [70, 118, 54], [150, 176, 86], [74, 58, 42], [64, 120, 170], [206, 190, 146], [126, 124, 118], [74, 56, 38], [122, 120, 114], [94, 92, 88], [148, 146, 138], [138, 146, 118], [236, 244, 248], [96, 148, 62], [70, 118, 54]],
            &[[132, 106, 70], [176, 164, 96], [146, 132, 78], [204, 192, 124], [96, 76, 52], [84, 130, 160], [222, 204, 160], [140, 136, 128], [102, 80, 52], [160, 146, 124], [128, 114, 96], [186, 172, 148], [178, 166, 130], [240, 244, 244], [176, 164, 96], [146, 132, 78]],
            // autumn: tawny and russet with some green left, and the reeds' heads dark; winter: frosted blades, pale sand and stones, the pond ice, and snow on the ledges
            &[[96, 72, 46], [176, 140, 62], [150, 96, 44], [134, 150, 72], [84, 58, 36], [72, 112, 150], [204, 184, 140], [128, 122, 114], [70, 52, 34], [122, 118, 112], [94, 90, 86], [148, 144, 136], [152, 134, 98], [236, 244, 248], [176, 140, 62], [150, 96, 44]],
            &[[120, 104, 88], [214, 226, 222], [168, 186, 180], [240, 246, 248], [150, 130, 96], [206, 228, 240], [226, 222, 208], [176, 178, 182], [94, 82, 70], [138, 142, 150], [106, 110, 120], [168, 172, 180], [244, 248, 250], [250, 252, 255], [214, 226, 222], [168, 186, 180]],
            // The climates' own grounds (the user, 2026-11-19: "The grass is
            // the same colour on every climate ... desert should be sand.
            // Tropical should have darker grass."), each chosen against the
            // plants that climate grows (`paint` sets of the kinds in
            // `brickloft_core::grass::land::Climate`), so that none of them
            // is lost in its ground:
            // - Mediterranean: an olive, sun-yellowed green over a pale
            //   brown soil, and limestone. Its yucca's leaves are a cooler
            //   green (78, 128, 76), its agave's a grey-blue (112, 146,
            //   150) and its cypress near black-green (38, 84, 54), all
            //   bluer or darker than this yellow-olive (138, 146, 72).
            // - Desert: sand, the blades as wind-blown sand in three tones
            //   over sand-toned soil, and red-brown sandstone. Every cactus
            //   is a green (saguaro 78, 122, 72; barrel 82, 124, 74; prickly
            //   pear 104, 142, 74), which stands clear of tan (214, 184,
            //   128) in hue as well as in lightness.
            // - Tropical: a deep, dark green (28, 92, 32) over dark soil, a
            //   teal pond and dark wet rock with moss on its ledges. Its
            //   palms' fronds are lighter (58, 126, 56 to 112, 162, 64) and
            //   stand above it; its aloe a pale grey-green (104, 146, 94).
            //   Its lightest blade is held darker than the palms' darkest
            //   frond, which a brighter tropical green was the same as.
            &[[140, 108, 72], [138, 146, 72], [110, 118, 56], [170, 170, 96], [100, 80, 56], [60, 120, 170], [222, 204, 160], [150, 144, 132], [118, 90, 60], [184, 178, 164], [152, 146, 134], [208, 202, 188], [176, 170, 130], [236, 244, 248], [96, 132, 62], [68, 104, 50]],
            &[[196, 160, 108], [214, 184, 128], [190, 156, 100], [230, 206, 150], [150, 118, 78], [70, 130, 170], [232, 212, 160], [160, 140, 110], [170, 128, 84], [176, 120, 80], [150, 96, 62], [198, 146, 100], [210, 170, 120], [240, 244, 244], [92, 132, 60], [62, 102, 48]],
            &[[70, 50, 34], [28, 92, 32], [18, 70, 26], [34, 108, 30], [60, 46, 34], [40, 140, 160], [226, 210, 160], [110, 106, 98], [56, 40, 28], [104, 102, 96], [78, 78, 74], [130, 128, 120], [92, 120, 70], [236, 244, 248], [60, 128, 50], [38, 96, 38]],
        ],
        // hydrangeas: blue; pink; white; blue running to pink, as on middling ground
        "hydrangea" => &[
            &[[96, 78, 56], [58, 112, 56], [38, 82, 44], [98, 146, 66], [106, 88, 64], [92, 130, 214], [120, 110, 206], [236, 236, 246]],
            &[[96, 78, 56], [58, 112, 56], [38, 82, 44], [98, 146, 66], [106, 88, 64], [232, 130, 172], [214, 100, 150], [250, 232, 238]],
            &[[96, 78, 56], [58, 112, 56], [38, 82, 44], [98, 146, 66], [106, 88, 64], [246, 246, 240], [226, 236, 214], [200, 214, 150]],
            &[[96, 78, 56], [58, 112, 56], [38, 82, 44], [98, 146, 66], [106, 88, 64], [98, 132, 216], [226, 124, 176], [240, 236, 246]],
        ],
        // petunias: purple with a dark throat; pink; white with a yellow throat; red; a striped blue and white
        "petunia" => &[
            &[[84, 116, 58], [62, 118, 58], [42, 90, 46], [100, 148, 70], [96, 136, 72], [150, 60, 180], [70, 20, 96], [240, 220, 120]],
            &[[84, 116, 58], [62, 118, 58], [42, 90, 46], [100, 148, 70], [96, 136, 72], [240, 120, 170], [170, 40, 100], [240, 220, 120]],
            &[[84, 116, 58], [62, 118, 58], [42, 90, 46], [100, 148, 70], [96, 136, 72], [248, 246, 240], [232, 206, 80], [240, 220, 120]],
            &[[84, 116, 58], [62, 118, 58], [42, 90, 46], [100, 148, 70], [96, 136, 72], [206, 30, 44], [110, 14, 28], [240, 220, 120]],
            &[[84, 116, 58], [62, 118, 58], [42, 90, 46], [100, 148, 70], [96, 136, 72], [80, 90, 200], [244, 244, 250], [240, 220, 120]],
        ],
        // bulrushes in summer; in autumn straw; common reed with purple plumes
        "reeds" => &[
            &[[96, 130, 62], [84, 132, 60], [58, 104, 50], [124, 160, 76], [96, 130, 62], [150, 110, 130], [96, 60, 36], [176, 150, 90]],
            &[[176, 156, 100], [186, 166, 104], [150, 130, 80], [206, 190, 126], [176, 156, 100], [200, 186, 150], [84, 52, 32], [150, 126, 80]],
            &[[104, 136, 70], [90, 136, 66], [62, 108, 54], [130, 164, 82], [104, 136, 70], [124, 84, 124], [96, 60, 36], [176, 150, 90]],
        ],
        // peonies: pink; deep red; white; coral; a pale blush
        "peony" => &[
            &[[92, 124, 60], [62, 116, 60], [42, 88, 48], [100, 146, 72], [84, 110, 56], [236, 150, 178], [222, 108, 150], [246, 210, 90]],
            &[[86, 116, 58], [58, 108, 58], [40, 82, 46], [94, 138, 70], [80, 104, 54], [176, 28, 60], [140, 20, 50], [244, 200, 80]],
            &[[94, 126, 62], [64, 118, 62], [44, 90, 50], [102, 148, 74], [86, 112, 58], [250, 246, 238], [240, 228, 214], [240, 206, 90]],
            &[[92, 124, 60], [62, 116, 60], [42, 88, 48], [100, 146, 72], [84, 110, 56], [250, 128, 100], [236, 96, 84], [248, 214, 100]],
            &[[92, 124, 60], [62, 116, 60], [42, 88, 48], [100, 146, 72], [84, 110, 56], [250, 220, 222], [244, 190, 202], [246, 214, 110]],
        ],
        // A single flower head's colours are for its parts, in the order
        // of `brickloft_core::tree::bloom`'s numbers: stem, sepals, the
        // throat of a petal, its lip, the swelling under the bloom, the
        // outer petals, the inner petals, and the stamens or disc. The
        // four tones of petal run from dark in the throat to light on the
        // lip in every set but the last, so that each petal's edge shows
        // against the one behind it.
        // red; pink; white; yellow; cream edged with red
        "flower" => &[
            &[[74, 110, 54], [70, 124, 60], [92, 6, 22], [228, 56, 70], [84, 118, 56], [178, 18, 38], [140, 10, 30], [244, 200, 80]],
            &[[74, 110, 54], [70, 124, 60], [196, 84, 124], [250, 200, 214], [84, 118, 56], [240, 150, 178], [222, 112, 150], [246, 210, 90]],
            &[[74, 110, 54], [70, 124, 60], [226, 214, 190], [255, 253, 248], [84, 118, 56], [246, 242, 232], [238, 228, 206], [244, 200, 70]],
            &[[74, 110, 54], [70, 124, 60], [214, 150, 30], [252, 232, 130], [84, 118, 56], [246, 208, 60], [236, 180, 40], [176, 104, 30]],
            &[[74, 110, 54], [70, 124, 60], [240, 214, 150], [206, 36, 60], [84, 118, 56], [250, 236, 200], [246, 226, 170], [244, 200, 80]],
        ],
        // a yellow sunflower; a red-bronze one; a pale lemon one
        "sunflower" => &[
            &[[92, 132, 56], [70, 124, 52], [48, 96, 44], [112, 156, 66], [84, 118, 50], [246, 196, 30], [150, 100, 40], [70, 46, 28]],
            &[[86, 122, 54], [66, 116, 52], [46, 90, 44], [104, 146, 64], [80, 110, 50], [176, 70, 30], [230, 160, 40], [50, 32, 24]],
            &[[100, 138, 62], [78, 130, 58], [54, 100, 48], [120, 162, 72], [92, 124, 56], [250, 232, 130], [170, 130, 60], [90, 64, 36]],
            // the user's Smaller Sunflowers, as measured: one green, orange petals with paler tips, a brown middle
            &[[83, 108, 50], [83, 108, 50], [83, 108, 50], [104, 132, 64], [83, 108, 50], [246, 166, 56], [251, 191, 85], [124, 85, 53]],
        ],
        // red tulips; yellow; pink; purple; white; orange flamed with red
        "tulip" => &[
            &[[104, 146, 70], [72, 128, 76], [52, 104, 64], [116, 160, 96], [90, 130, 70], [204, 34, 40], [176, 24, 34], [40, 30, 30]],
            &[[104, 146, 70], [72, 128, 76], [52, 104, 64], [116, 160, 96], [90, 130, 70], [248, 208, 40], [238, 180, 30], [60, 50, 30]],
            &[[104, 146, 70], [72, 128, 76], [52, 104, 64], [116, 160, 96], [90, 130, 70], [240, 150, 180], [226, 110, 150], [60, 40, 50]],
            &[[100, 140, 70], [70, 124, 76], [50, 100, 64], [112, 156, 96], [88, 126, 70], [110, 50, 140], [84, 36, 112], [30, 24, 40]],
            &[[104, 146, 70], [72, 128, 76], [52, 104, 64], [116, 160, 96], [90, 130, 70], [246, 244, 236], [232, 228, 214], [200, 180, 60]],
            &[[104, 146, 70], [72, 128, 76], [52, 104, 64], [116, 160, 96], [90, 130, 70], [240, 130, 30], [206, 50, 30], [50, 34, 26]],
        ],
        // Furniture's colours are for what its pieces are made of, in the
        // order of `brickloft_core::furniture`'s numbers: the wood, a second
        // wood or the paint of its doors, metal, upholstery, a second cloth
        // for loose cushions, the light of a lamp, pale linen (a shade, a
        // mattress, a candle), a top of another stuff, and glass. Every set does for
        // every kind, so that pieces of one seed start in one set and a room
        // of them is in one set of colours (see `furniture_paint`).
        "furniture" => &[
            &[[206, 178, 136], [232, 230, 224], [60, 62, 66], [120, 128, 134], [222, 196, 92], [255, 232, 160], [240, 238, 230], [224, 222, 216], [196, 222, 226]],
            &[[112, 76, 52], [96, 66, 46], [196, 160, 84], [44, 104, 110], [226, 220, 206], [255, 232, 160], [238, 232, 218], [58, 58, 62], [196, 222, 226]],
            &[[238, 236, 232], [226, 224, 220], [34, 34, 38], [52, 54, 60], [200, 60, 50], [255, 232, 160], [244, 242, 238], [40, 40, 44], [196, 222, 226]],
            &[[196, 152, 98], [236, 228, 206], [70, 62, 56], [150, 170, 150], [228, 214, 180], [255, 232, 160], [244, 238, 222], [170, 126, 78], [196, 222, 226]],
            &[[176, 134, 88], [120, 150, 170], [60, 56, 54], [200, 180, 150], [236, 230, 214], [255, 232, 160], [244, 238, 222], [150, 110, 72], [196, 222, 226]],
            &[[170, 130, 84], [150, 166, 140], [196, 160, 84], [214, 190, 150], [176, 84, 70], [255, 232, 160], [244, 238, 222], [140, 104, 68], [196, 222, 226]],
            &[[110, 54, 38], [96, 46, 32], [200, 164, 84], [40, 84, 60], [200, 170, 100], [255, 232, 160], [240, 232, 210], [120, 60, 42], [196, 222, 226]],
            &[[92, 62, 44], [78, 52, 38], [204, 170, 90], [120, 34, 44], [214, 196, 150], [255, 232, 160], [240, 232, 210], [100, 70, 50], [196, 222, 226]],
            &[[232, 224, 204], [240, 234, 218], [206, 170, 88], [150, 170, 196], [226, 200, 150], [255, 232, 160], [244, 240, 228], [214, 204, 180], [196, 222, 226]],
            &[[136, 104, 74], [118, 90, 64], [58, 54, 52], [150, 110, 80], [190, 170, 140], [255, 232, 160], [232, 224, 204], [156, 122, 88], [196, 222, 226]],
            &[[128, 96, 68], [140, 52, 44], [50, 48, 46], [96, 110, 90], [214, 200, 170], [255, 232, 160], [232, 224, 204], [150, 116, 84], [196, 222, 226]],
            &[[150, 144, 134], [128, 122, 112], [60, 58, 56], [110, 120, 130], [220, 214, 200], [255, 232, 160], [232, 228, 216], [168, 162, 150], [196, 222, 226]],
            &[[150, 110, 70], [126, 92, 60], [38, 38, 42], [90, 70, 56], [176, 160, 140], [255, 232, 160], [226, 220, 206], [176, 132, 84], [196, 222, 226]],
            &[[104, 74, 52], [88, 62, 44], [110, 114, 120], [60, 62, 66], [196, 120, 60], [255, 232, 160], [226, 220, 206], [120, 86, 60], [196, 222, 226]],
            &[[140, 120, 100], [120, 104, 88], [44, 44, 48], [70, 80, 90], [200, 196, 188], [255, 232, 160], [226, 222, 212], [176, 176, 172], [196, 222, 226]],
        ],
        // A Tiffany lamp's colours, in the order of its own numbers
        // (`brickloft_core::furniture`'s `tiffany`): bronze, foil, four
        // tones of the ground from the crown to the rim, the bulb's light,
        // a band or the sky, a dark (a dragonfly's body), a bright (its
        // eyes) and a third (its wings, or wisteria's flowers). The glass
        // is given its alpha in `palettes`. The sets after the first are the
        // plan's for each glazing (docs/plan/furniture.md 6.2), and a lamp
        // starts in its glazing's (`furniture_paint`).
        // Bright stained glass of many hues (the user, 2026-11-19: the lamp read
        // "all brown"; it was dark ambers, olives and browns): ruby, cobalt,
        // emerald and amber with gold, amethyst, pink and turquoise; greens to
        // amber and yellow rows with a red band, blue, orange and sky; blues
        // to teal and green with an amber band under purple dragonflies with
        // red eyes and gold wings; leaf greens and pale sky under three
        // lavenders of wisteria. The bronze a little brighter, the foil a dark
        // bronze, so the lines read as metal and not as more brown glass.
        "tiffany" => &[
            &[[150, 110, 60], [80, 64, 44], [200, 30, 60], [40, 90, 210], [30, 170, 90], [255, 232, 160], [250, 175, 40], [250, 220, 90], [110, 40, 150], [255, 90, 110], [60, 200, 210]],
            &[[150, 110, 60], [80, 64, 44], [40, 140, 70], [90, 185, 80], [245, 170, 40], [255, 232, 160], [255, 215, 90], [220, 50, 40], [40, 70, 170], [255, 120, 60], [110, 180, 240]],
            &[[140, 104, 58], [76, 60, 42], [35, 70, 180], [60, 120, 220], [40, 170, 150], [255, 232, 160], [170, 200, 70], [245, 165, 40], [90, 50, 120], [240, 40, 50], [250, 210, 90]],
            &[[140, 104, 58], [76, 60, 42], [50, 140, 60], [110, 185, 70], [150, 200, 240], [255, 232, 160], [200, 225, 250], [120, 180, 240], [100, 70, 200], [150, 110, 230], [200, 170, 250]],
        ],
        // A plant in a pot's colours, in the order of its own numbers
        // (`brickloft_core::furniture`'s `pots`): the pot, its rim or the
        // band of its glaze, the soil, stems, two greens, and two colours
        // of flower. On a trellis the second is the lattice. (The Plant
        // form's Potted kinds, which were furniture, go by their own words.)
        // white glaze with a dark band and pink flowers; a dark planter with white flowers
        "pots" | "potted" | "basket" | "windowbox" | "trellis" => &[
            &[[236, 234, 228], [60, 62, 66], [70, 52, 40], [110, 84, 56], [78, 140, 70], [52, 104, 56], [236, 130, 170], [250, 214, 90]],
            &[[52, 54, 58], [110, 114, 120], [66, 50, 38], [108, 84, 58], [92, 146, 84], [60, 108, 64], [246, 244, 236], [240, 200, 70]],
            &[[190, 104, 70], [170, 88, 58], [72, 54, 40], [112, 86, 58], [86, 146, 66], [56, 110, 54], [224, 60, 70], [250, 210, 80]],
            &[[232, 224, 200], [120, 150, 170], [72, 54, 40], [112, 86, 58], [90, 150, 72], [58, 112, 58], [250, 220, 70], [244, 244, 236]],
            &[[184, 100, 68], [160, 84, 56], [66, 50, 38], [104, 80, 56], [70, 128, 66], [44, 94, 52], [246, 240, 230], [236, 150, 180]],
            &[[236, 236, 232], [44, 74, 140], [66, 50, 38], [104, 80, 56], [76, 134, 70], [48, 98, 54], [200, 60, 90], [250, 214, 90]],
            &[[136, 104, 74], [104, 78, 56], [70, 54, 42], [110, 86, 60], [96, 140, 70], [64, 104, 54], [240, 170, 60], [200, 70, 60]],
            &[[150, 146, 138], [120, 116, 108], [70, 54, 42], [110, 86, 60], [90, 138, 72], [60, 102, 56], [190, 120, 200], [250, 220, 90]],
            &[[56, 58, 62], [110, 114, 120], [62, 48, 38], [104, 82, 58], [84, 134, 80], [54, 98, 60], [240, 236, 220], [230, 180, 60]],
            &[[168, 168, 164], [60, 62, 66], [62, 48, 38], [104, 82, 58], [92, 142, 76], [60, 104, 56], [236, 90, 60], [250, 214, 90]],
        ],
        // A picture's colours: its frame, the liner inside a moulded
        // frame, its mount, and then the picture's own, which each
        // subject numbers its own way (`brickloft_core::furniture`'s
        // `pictures`). A sunset: eight bands of sky from its top down to
        // the horizon, the sun, its glow, water dark and light, and the
        // far hills. A landscape: four bands of sky, cloud, four ranges of
        // hills from the furthest, the firs and their trunks, water, snow.
        // An abstract: its lines, six hues and the pale ground. A portrait:
        // two of background, four skins and their four shades, five colours
        // of hair, the white of an eye, a pupil, a mouth, four colours of
        // clothes, a collar, glasses, a blush and a hat.
        // a warm sunset in a dark frame with a gilt liner; a cool dawn in a pale one
        "sunset painting" => &[
            &[[70, 48, 36], [200, 164, 84], [236, 228, 206], [44, 36, 84], [84, 48, 110], [140, 60, 112], [196, 78, 96], [232, 110, 76], [244, 150, 70], [250, 190, 90], [252, 224, 140], [255, 244, 200], [255, 214, 120], [60, 50, 90], [150, 90, 100], [30, 24, 40]],
            &[[230, 228, 222], [180, 184, 190], [244, 244, 240], [40, 60, 110], [60, 90, 140], [90, 124, 170], [130, 160, 196], [176, 190, 212], [214, 206, 214], [240, 214, 204], [250, 226, 200], [255, 250, 230], [252, 234, 206], [50, 80, 120], [150, 180, 206], [36, 48, 70]],
        ],
        // summer; autumn; winter
        "landscape painting" => &[
            &[[96, 66, 44], [204, 170, 90], [238, 232, 214], [90, 150, 214], [126, 176, 226], [166, 202, 236], [204, 226, 244], [250, 250, 248], [140, 170, 180], [110, 160, 120], [80, 140, 80], [56, 112, 60], [34, 84, 50], [84, 60, 40], [80, 140, 200], [244, 246, 250]],
            &[[60, 44, 36], [190, 150, 80], [236, 228, 210], [120, 150, 190], [150, 174, 204], [186, 198, 214], [220, 220, 220], [246, 242, 236], [150, 150, 160], [176, 140, 90], [190, 110, 50], [150, 80, 40], [200, 70, 40], [70, 50, 36], [90, 120, 160], [240, 240, 244]],
            &[[230, 230, 228], [150, 160, 170], [250, 250, 250], [150, 170, 200], [176, 192, 214], [204, 214, 228], [228, 232, 238], [250, 250, 252], [190, 200, 214], [214, 222, 232], [232, 236, 242], [246, 248, 250], [50, 80, 70], [70, 56, 46], [150, 180, 204], [255, 255, 255]],
        ],
        // warm hues on cream in a black frame; cool hues in a white one
        "abstract painting" => &[
            &[[30, 30, 34], [60, 60, 66], [244, 242, 236], [36, 34, 40], [200, 60, 50], [236, 130, 50], [244, 190, 70], [150, 60, 80], [90, 50, 90], [250, 230, 170], [240, 236, 226]],
            &[[240, 240, 238], [200, 200, 204], [250, 250, 250], [30, 36, 50], [40, 90, 160], [60, 150, 190], [120, 200, 200], [60, 70, 130], [90, 60, 140], [220, 236, 230], [244, 244, 240]],
        ],
        // on slate blue in a wooden frame; on rose in a pale one
        "portrait" => &[
            &[[84, 58, 40], [204, 170, 90], [238, 232, 214], [120, 150, 170], [96, 124, 146], [250, 222, 196], [230, 184, 150], [190, 134, 96], [122, 80, 56], [232, 196, 170], [206, 156, 124], [160, 106, 74], [96, 60, 42], [34, 28, 26], [96, 62, 40], [226, 190, 110], [178, 74, 40], [190, 190, 194], [250, 250, 248], [40, 36, 40], [176, 60, 66], [60, 90, 150], [160, 60, 70], [70, 120, 90], [230, 226, 216], [246, 244, 238], [30, 30, 34], [240, 170, 160], [60, 60, 70]],
            &[[236, 232, 224], [206, 170, 88], [250, 248, 240], [214, 170, 170], [196, 146, 150], [250, 222, 196], [230, 184, 150], [190, 134, 96], [122, 80, 56], [232, 196, 170], [206, 156, 124], [160, 106, 74], [96, 60, 42], [34, 28, 26], [96, 62, 40], [226, 190, 110], [178, 74, 40], [190, 190, 194], [250, 250, 248], [40, 36, 40], [176, 60, 66], [60, 90, 150], [160, 60, 70], [70, 120, 90], [230, 226, 216], [246, 244, 238], [30, 30, 34], [240, 170, 160], [60, 60, 70]],
        ],
        // A bookcase's colours are for its parts, in the order of
        // `brickloft_core::furniture`'s numbers: the wood of the carcass,
        // a second tone of it for the back panel, and six the books and
        // ornaments share. The back is the darker of the two woods in
        // every set but the black one, as the inside of a bookcase is in
        // shadow; and no book is close to either wood, or it would be
        // lost against the back.
        // oak with mixed cloth spines; dark walnut with leather; white with pastels; black with brights
        "bookcase" => &[
            &[[178, 138, 90], [146, 110, 70], [140, 40, 42], [38, 72, 112], [44, 98, 68], [204, 166, 72], [230, 220, 198], [66, 48, 44]],
            &[[78, 52, 38], [56, 38, 28], [124, 30, 34], [34, 74, 52], [150, 104, 60], [196, 160, 84], [36, 44, 78], [112, 64, 40]],
            &[[240, 238, 232], [214, 212, 204], [244, 182, 194], [170, 206, 232], [184, 224, 192], [250, 230, 160], [206, 186, 228], [250, 200, 162]],
            &[[36, 36, 40], [58, 58, 64], [228, 52, 52], [250, 200, 36], [40, 150, 230], [52, 190, 104], [240, 122, 32], [240, 240, 240]],
        ],
        // Light browns and greys of weathered stone, mixed; then the browns
        // alone; then the greys alone. Eight tones to a set, so that the
        // stones of a path differ as real ones do. (A sandstone yellow
        // and a slate blue were tried and were no colours for a path.)
        "stepping stones" => &[
            &[[168, 140, 120], [150, 148, 144], [190, 160, 130], [128, 126, 122], [146, 122, 104], [170, 168, 162], [178, 150, 124], [112, 110, 106]],
            &[[168, 140, 120], [146, 122, 104], [190, 160, 130], [124, 110, 98], [178, 150, 124], [156, 132, 110], [200, 172, 142], [136, 118, 102]],
            &[[150, 148, 144], [128, 126, 122], [170, 168, 162], [112, 110, 106], [160, 158, 152], [138, 136, 132], [180, 178, 172], [120, 118, 114]],
        ],
        // A pillar's parts, by `brickloft_core::pillar::SHAFT` and the
        // rest: shaft, base, capital, pedestal, entablature, the capital's
        // detail. White marble, each part a shade off the next so that the
        // parts read without looking painted; then a warm sandstone, and a
        // grey granite.
        "pillar" => &[
            &[[236, 232, 222], [214, 208, 196], [228, 223, 212], [204, 198, 186], [222, 216, 204], [246, 243, 234]],
            &[[214, 188, 146], [192, 166, 126], [206, 180, 138], [180, 156, 118], [200, 174, 134], [226, 202, 162]],
            &[[150, 150, 152], [128, 128, 132], [142, 142, 146], [118, 118, 122], [138, 138, 142], [166, 166, 170]],
        ],
        // cream with terracotta, blue and ochre; blue and green tiles; black, grey and gold; night blue; terracotta; greens
        _ => &[
            &MOSAIC,
            &[[240, 236, 224], [22, 82, 120], [30, 120, 90], [220, 160, 40]],
            &[[236, 232, 224], [30, 30, 34], [150, 150, 150], [190, 150, 60]],
            &[[28, 40, 60], [230, 224, 206], [190, 150, 70], [120, 160, 180]],
            &[[176, 84, 60], [236, 220, 190], [44, 74, 122], [40, 40, 44]],
            &[[226, 232, 214], [40, 92, 70], [150, 180, 90], [196, 120, 50]],
        ],
    }
}

/// The colour the strip that marks a maze's way through starts in: a
/// yellow that shows on brick red, stone grey, wood brown and hedge green
/// alike.
pub const WAY: Rgba = opaque([246, 204, 46]);

/// The sets of colours a maze may be given, by the texture of its walls:
/// `none` for plain walls, `hedge`, or a pattern's name.
///
/// Plain walls have three colours: the floor, the walls and the strip
/// that marks the way through. Every other texture has its own sets
/// (see [`palettes`]), spread over eight colours as its features share
/// them, with the first for the floor too (it is the mortar's, or a
/// hedge's stems') and the last given to the strip.
///
/// A hedge's sets have eight more after those: the stepping stones of its
/// footpath, numbered from `walls::PATH` (see [`path_colours`]). They are
/// there whether the path is or not, so that ticking it brings no change
/// of colours.
pub fn maze_palettes(texture: &str) -> Vec<Vec<Rgba>> {
    if texture == "none" {
        // pale stone on grey; sandstone; dark stone
        return [[[128, 124, 116], [214, 208, 196]], [[150, 126, 98], [214, 188, 144]], [[96, 98, 104], [62, 64, 72]]].iter().map(|set| all_opaque(set).into_iter().chain([WAY]).collect()).collect();
    }
    palettes(texture)
        .iter()
        .map(|set| {
            let mut colours: Vec<Rgba> = (0..USUAL_COLOURS as u8).map(|shade| set[brickloft_core::pattern::colour_of(shade, set.len())]).collect();
            colours[USUAL_COLOURS - 1] = WAY;
            if texture == "hedge" {
                colours.extend(path_colours());
            }
            colours
        })
        .collect()
}

/// The colours of a hedge maze's footpath: the stepping stones' first set,
/// a stone's colour to each of its eight numbers.
pub fn path_colours() -> [Rgba; 8] {
    let stones = palette("stepping stones");
    std::array::from_fn(|n| stones[n % stones.len()])
}

/// What a maze's walls are, as the name its colours go by (see
/// [`maze_palettes`]): `hedge`, the name of the pattern wrapped along
/// them, or `none` for plain walls.
pub fn maze_texture(spec: &brickloft_core::spec::Spec) -> &'static str {
    match spec.mosaic {
        _ if spec.maze.hedge => "hedge",
        Some(laid) if brickloft_core::maze::walls::wrapped(&laid) => brickloft_core::pattern::STYLES[laid.style].name,
        _ => "none",
    }
}

/// What each of a tree's sets of colours is called, in the order
/// [`palettes`] has them, for the list they are chosen from.
pub fn tree_palette_names(kind: &str) -> &'static [&'static str] {
    match kind {
        "potted" | "basket" | "windowbox" | "trellis" => furniture_palette_names("pots"),
        "pine" => &["Spruce green", "Under snow", "Blue spruce", "In frost"],
        "palm" => &["Coconut palm", "Dusty", "At sunset"],
        "boxwood" => &["Box green", "Dark yew", "Golden privet"],
        "beech" => &["Summer", "Autumn copper", "Spring", "Copper beech"],
        "hedge" => &["Box with red berries", "Dark yew", "Golden privet"],
        "peony" => &["Pink", "Deep red", "White", "Coral", "Blush"],
        "hydrangea" => &["Blue", "Pink", "White", "Blue to pink"],
        "grass" => &["Lawn", "Meadow", "Dry", "Autumn", "Winter", "Mediterranean", "Desert", "Tropical"],
        "birch" => &["Summer", "Autumn gold", "Spring"],
        "willow" => &["Summer", "Spring gold", "Autumn"],
        "datepalm" => &["Date palm", "Dusty"],
        "scotspine" => &["Scots pine", "Under snow"],
        "cypress" => &["Cypress", "Blue juniper", "Golden"],
        "yucca" => &["Yucca", "Blue agave", "Variegated"],
        "saguaro" => &["Saguaro", "Dusty"],
        "organpipe" => &["Organ pipe", "Hedgehog"],
        "barrel" => &["Fishhook barrel", "Golden barrel"],
        "candelabra" => &["Candelabra", "Blue-green"],
        "pricklypear" => &["Prickly pear", "Purple pads"],
        "agave" => &["Blue agave", "Yellow-edged"],
        "aloe" => &["Aloe vera", "Coral aloe", "Zebra haworthia"],
        "flyagaric" => &["Fly agaric", "Orange"],
        "porcini" => &["Porcini", "Dark bay"],
        "chanterelle" => &["Chanterelle", "Pale"],
        "bracket" => &["Artist's conk", "Chicken of the woods", "Oyster"],
        "vine" => &["Green, as the user's vine", "Purple flowers", "Autumn"],
        "kapok" => &["Kapok", "Deeper green"],
        "banana" => &["Green bananas", "Ripe bananas"],
        "treefern" => &["Tree fern", "Dark"],
        "bamboo" => &["Green canes", "Golden canes", "Black canes"],
        "monstera" => &["Monstera", "Variegated"],
        "elephantear" => &["Green with pale veins", "Dark with purple stalks"],
        "birdofparadise" => &["Orange and blue", "Mandela's gold"],
        "heliconia" => &["Red with yellow tips", "Yellow with green tips", "Red with yellow-green tips"],
        "hibiscus" => &["Red", "Pink", "Yellow"],
        "orchid" => &["Pink", "White", "Purple", "Yellow"],
        "liana" => &["Liana"],
        "daisy" => &["White", "Pink", "Yellow"],
        "daffodil" => &["Yellow", "White with a yellow trumpet", "White with an orange trumpet"],
        "bed" => &["Spring mix", "Pink and white", "Hot colours", "Magenta and mauve, as the user's small ones"],
        "cherry" => &["Pale pink", "Deep pink", "White", "Mixed", "Summer leaf", "Autumn"],
        "petunia" => &["Purple", "Pink", "White", "Red", "Blue and white"],
        "reeds" => &["Summer", "Autumn straw", "Purple plumes"],
        "sunflower" => &["Yellow", "Red-bronze", "Lemon", "Orange, as the user's small ones"],
        "flower" => &["Red", "Pink", "White", "Yellow", "Cream edged with red"],
        "tulip" => &["Red", "Yellow", "Pink", "Purple", "White", "Orange flamed"],
        _ => &["Summer", "Early autumn", "Late autumn", "Spring"],
    }
}

/// Which of the single flower's sets of colours a flower starts in: a red
/// rose, a white water lily and a yellow gerbera.
pub fn flower_set(flower: brickloft_core::tree::Flower) -> usize {
    use brickloft_core::tree::Flower;
    match flower {
        Flower::Rose => 0,
        Flower::WaterLily => 2,
        Flower::Gerbera => 3,
    }
}

/// What each of a kind of furniture's sets of colours is called, in the
/// order [`palettes`] has them.
pub fn furniture_palette_names(kind: &str) -> &'static [&'static str] {
    match kind {
        "pots" => &["White glaze and pink", "Dark planter and white", "Terracotta and red", "Cream enamel and yellow", "Terracotta and white", "Blue and white glaze", "Weathered wood and orange", "Stone and mauve", "Dark steel and cream", "Concrete and orange"],
        "sunset painting" => &["Warm sunset", "Cool dawn"],
        "landscape painting" => &["Summer", "Autumn", "Winter"],
        "abstract painting" => &["Warm hues", "Cool hues"],
        "portrait" => &["On slate blue", "On rose"],
        "tiffany" => &["Jewel", "Geometric", "Dragonfly", "Wisteria"],
        "furniture" => &["Pale oak, white and grey", "Walnut and teal", "White and black", "Pine and cream", "Painted blue", "Sage and oak", "Mahogany and green", "Walnut and burgundy", "Ivory and gilt", "Weathered oak", "Barn red", "Grey driftwood", "Black steel and oak", "Raw steel and walnut", "Steel and concrete"],
        _ => &["Oak with mixed spines", "Dark walnut with leather", "White with pastels", "Black with brights"],
    }
}

/// The colours a piece of furniture starts in: of its sets, the one its
/// seed picks (see `brickloft_core::furniture::Furniture::colour_pick`).
/// A bookcase and a picture start in their first, as they always have,
/// and a Tiffany lamp in its glazing's.
pub fn furniture_paint(f: &brickloft_core::furniture::Furniture) -> Vec<Rgba> {
    let mut sets = palettes(f.colours());
    let picked = match f.colours() {
        "furniture" | "pots" => ((f.colour_pick() * sets.len() as f64) as usize).min(sets.len() - 1),
        "tiffany" => 1 + brickloft_core::furniture::glazing(f) as usize,
        _ => 0,
    };
    sets.swap_remove(picked)
}

/// Which of grass's sets of colours ([`palettes`]) a landscape's ground is
/// in for its climate: the Lawn for the temperate, and each other climate's
/// own.
pub fn grass_set_of(climate: brickloft_core::grass::land::Climate) -> usize {
    use brickloft_core::grass::land::Climate;
    match climate {
        Climate::Temperate => 0,
        Climate::Meadow => 1,
        Climate::Dry => 2,
        Climate::Autumn => 3,
        Climate::Winter => 4,
        Climate::Mediterranean => 5,
        Climate::Desert => 6,
        Climate::Tropical => 7,
    }
}

/// A landscape's colours when its climate goes from `was` to `now`: the new
/// climate's ground, always, and whether the colours it replaces were the
/// player's own (in none of the ground's sets), for the panel to say so;
/// `None` where the climate is the same.
///
/// Always, since the user's word (2026-11-20): "there should just be one
/// climate dropdown". The ground's colours and the plants were two lists,
/// and a ground in Tropical's colours grew Temperate's cherry trees.
/// Keeping colours of the player's own on a change of climate was the
/// other way: it would leave a ground of one climate under the plants of
/// another with nothing said, where replacing them leaves the two always
/// of one climate, and the note says what was replaced. The colours are
/// still the player's to change by hand after.
pub fn climate_colours(paint: &Paint, was: brickloft_core::grass::land::Climate, now: brickloft_core::grass::land::Climate) -> Option<(Paint, bool)> {
    let sets = palettes("grass");
    let own = paint.mode != Mode::Pattern || !sets.contains(&paint.colours);
    (was != now).then(|| (Paint { mode: Mode::Pattern, colours: sets[grass_set_of(now)].clone(), ..paint.clone() }, own))
}

/// The colours a mosaic of a style starts in.
pub fn palette(style: &str) -> Vec<Rgba> {
    palettes(style).swap_remove(0)
}

/// The most colours a paint may have: one for each number a form may
/// give a brick (`brickloft_core::spec::Built::shades`).
///
/// It was eight, which is as many as a rug has features, and every form
/// since was made to fit: a dressed pine's tinsel, star and flames share
/// one gold, and a model with a palette of its own (a mesh, a program of
/// rules) had its colours merged down to eight. Nothing but this number
/// held it there: a brick's colour number is a byte, and a paint with
/// more colours than a form has numbers leaves the rest unused (see
/// `brickloft_core::pattern::colour_of`). Thirty-two is as many as fit in
/// the panel in a few rows and are still told apart by eye.
pub const MOST_COLOURS: usize = 32;

/// How many colour numbers the forms made before that limit was raised
/// use: the sets of colours written for them have one colour for each.
pub const USUAL_COLOURS: usize = 8;

impl Paint {
    /// The colour of a brick whose pattern gives it colour number `shade`
    /// (see `brickloft_core::spec::Built::shades`): the first colour for
    /// the pattern's ground, and the rest shared among its features (see
    /// `brickloft_core::pattern::colour_of`). `None` for a paint with no
    /// colours.
    pub fn shade(&self, shade: u8) -> Option<Rgba> {
        (!self.colours.is_empty()).then(|| self.colours[brickloft_core::pattern::colour_of(shade, self.colours.len())])
    }

    /// The colour of `brick`, in a form occupying cells `lo..hi`. `None` only
    /// for a paint with no colours at all, which is then left to whatever
    /// colour the player has selected in the game.
    pub fn colour(&self, brick: &CellBrick, lo: [i32; 3], hi: [i32; 3]) -> Option<Rgba> {
        self.colour_along(brick, lo, hi, self.axis.min(2), false)
    }

    /// [`Paint::colour`], with the way a blend or stripes run given and
    /// not taken from the paint: along `axis`, from the form's low end,
    /// or if `back` from its high end. A plant's run up it, from its foot,
    /// whichever way the plant has been turned or flipped (see
    /// `State::grows_along`).
    ///
    /// A blend fades the alpha along with the rest, so that a form can run
    /// from solid to clear (the user, 2026-11-18). Stripes and a pattern
    /// give each brick one of the colours, with that colour's own alpha.
    pub fn colour_along(&self, brick: &CellBrick, lo: [i32; 3], hi: [i32; 3], axis: usize, back: bool) -> Option<Rgba> {
        let colours = &self.colours;
        let count = colours.len();
        if count == 0 {
            return None;
        }
        if self.mode == Mode::Solid || count == 1 {
            return Some(colours[0]);
        }
        let centre = brick.min[axis] as f64 + brick.ext[axis] as f64 / 2.0;
        // how far the brick is from the end the colours start at
        let far = if back { hi[axis] as f64 - centre } else { centre - lo[axis] as f64 };
        // 0 at that end of the form, 1 at the other
        let span = (hi[axis] - lo[axis]).max(1) as f64;
        let along = (far / span).clamp(0.0, 1.0);
        // where that falls among the colours: 0 is the first, count - 1 the last
        let place = along * (count - 1) as f64;
        Some(match self.mode {
            Mode::Stripes => {
                let band = (far / self.width.max(1) as f64).floor().max(0.0) as usize;
                colours[band % count]
            }
            _ => {
                let below = (place.floor() as usize).min(count - 2);
                let part = ((place - below as f64) * STEPS).round() / STEPS;
                let (a, b) = (colours[below], colours[below + 1]);
                [0, 1, 2, 3].map(|k| (a[k] as f64 + (b[k] as f64 - a[k] as f64) * part).round() as u8)
            }
        })
    }
}

impl Paint {
    /// `brick` cut across `axis` wherever a blend or stripes change colour
    /// along it, each piece with its colour (see [`Paint::colour_along`]).
    /// A change of alpha alone is a change of colour: the pieces on either
    /// side of it are glass of different steps in the game.
    ///
    /// A brick is one colour, taken where its middle is. A form is fitted
    /// in the fewest bricks that fit it, and a plain box of a usual size is
    /// one brick or a few, so a blend across it was one colour, the middle
    /// one, and was seen only on a box long enough to be cut by the longest
    /// brick (the user, 2026-11-18: three colours blended over a cube of a
    /// usual size showed none of them). Cut at each change, a blend has a
    /// step for every cell along the way up to its [`STEPS`] between two
    /// colours, whatever the size of the form, at the cost of the bricks
    /// the cuts make.
    ///
    /// A brick is cut only if its shape is the same in every layer along
    /// `axis` (a box, or a slope that lies across it), so that each piece
    /// is the same shape cut shorter; one sloped along the way keeps its one
    /// colour. Any other way of colouring leaves the brick whole.
    ///
    /// But for a ramp joined from ramps that run on, sloped along `axis`:
    /// `seams` are where they met (`brickloft_core::spec::Built::seams`),
    /// and it is cut again there wherever the ramps it was joined from
    /// would not all have been its one colour (see [`Paint::run_on`]).
    pub fn cut_along(&self, brick: &CellBrick, lo: [i32; 3], hi: [i32; 3], axis: usize, back: bool, seams: &[i32]) -> Vec<(CellBrick, Option<Rgba>)> {
        if !seams.is_empty() && matches!(self.mode, Mode::Blend | Mode::Stripes) && self.colours.len() >= 2 {
            if let Some(pieces) = self.run_on(brick, lo, hi, axis, back, seams) {
                return pieces;
            }
        }
        let whole = || vec![(*brick, self.colour_along(brick, lo, hi, axis, back))];
        let even = (0..8u8).all(|c| (brick.mask >> c & 1) == (brick.mask >> (c ^ (1 << axis)) & 1));
        // (and never a pole, a round or octagonal brick or a rounded microbrick, which keeps its one colour: a fixed one cut shorter is no brick of the game's, and the user asked that they stay whole, 2026-11-18)
        if !matches!(self.mode, Mode::Blend | Mode::Stripes) || self.colours.len() < 2 || brick.ext[axis] < 2 || !even || brick.is_special() {
            return whole();
        }
        let mut pieces: Vec<(CellBrick, Option<Rgba>)> = Vec::new();
        for layer in brick.min[axis]..brick.min[axis] + brick.ext[axis] {
            let mut slice = *brick;
            (slice.min[axis], slice.ext[axis]) = (layer, 1);
            let colour = self.colour_along(&slice, lo, hi, axis, back);
            match pieces.last_mut() {
                Some((piece, was)) if *was == colour => piece.ext[axis] += 1,
                _ => pieces.push((slice, colour)),
            }
        }
        pieces
    }

    /// A ramp joined from ramps that run on (`brickloft_core::fit_volume`),
    /// sloped along `axis`, cut where they met (`seams`, places along its
    /// slope) into as few ramps as keep every colour what it was before
    /// they were joined, and the boxes between; each piece coloured as
    /// [`Paint::cut_along`] colours it. `None` for any other brick, or one
    /// that lies across `axis`, which is cut layer by layer as it is.
    ///
    /// The user's rule (2026-11-21): no ramp that runs on across a change
    /// of a blend's or stripes' colour, so that colours stay exact. The
    /// ramps of a run are taken from its lower end, as many at a time as
    /// are one colour in every layer along `axis` they span, which is the
    /// colour of the ramp they make; a ramp of its own is as it was before
    /// it was joined, coloured where its middle is. What was a box between
    /// them is a box again, cut layer by layer. The ramps are joined in the
    /// build, which a change of paint does not build again, and only cut
    /// apart here, where the paint is known.
    fn run_on(&self, brick: &CellBrick, lo: [i32; 3], hi: [i32; 3], axis: usize, back: bool, seams: &[i32]) -> Option<Vec<(CellBrick, Option<Rgba>)>> {
        use brickloft_core::fit_volume::{ramp_between, ramp_slope, split_ramp};
        let (prism, from, to) = ramp_slope(brick)?;
        if prism == axis {
            return None;
        }
        // where its ramps start and end, from the lower end of the slope up
        let up = (to[0] - from[0]).signum();
        let mut at: Vec<i32> = seams.iter().copied().filter(|&x| (x - from[0]) * up > 0 && (to[0] - x) * up > 0).collect();
        at.sort_unstable_by_key(|&x| (x - from[0]) * up);
        at.dedup();
        let ends: Vec<i32> = std::iter::once(from[0]).chain(at).chain(std::iter::once(to[0])).collect();
        // one colour in every layer along `axis` it spans, and that its own
        let one_colour = |piece: &CellBrick| {
            let colour = self.colour_along(piece, lo, hi, axis, back);
            (piece.min[axis]..piece.min[axis] + piece.ext[axis]).all(|layer| {
                let mut slice = *piece;
                (slice.min[axis], slice.ext[axis]) = (layer, 1);
                self.colour_along(&slice, lo, hi, axis, back) == colour
            })
        };
        let mut cuts = Vec::new();
        let mut start = 0;
        while start + 1 < ends.len() {
            let mut end = start + 1;
            while end + 1 < ends.len() && ramp_between(brick, ends[start], ends[end + 1]).is_some_and(|piece| one_colour(&piece)) {
                end += 1;
            }
            if end + 1 < ends.len() {
                cuts.push(ends[end]);
            }
            start = end;
        }
        let mut out = Vec::new();
        for piece in split_ramp(brick, &cuts)? {
            match piece.mask == brick.mask {
                true => out.push((piece, self.colour_along(&piece, lo, hi, axis, back))),
                false => out.extend(self.cut_along(&piece, lo, hi, axis, back, &[])),
            }
        }
        Some(out)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_pattern_on_the_list_has_colours_of_its_own() {
        // (medallions are the ones that start in the colours every other name falls back to)
        let fallback = palettes("no such pattern");
        for name in std::iter::once("stepping stones").chain(brickloft_core::pattern::STYLES.iter().map(|style| style.name)).filter(|name| *name != "medallions") {
            assert!(palettes(name) != fallback, "{name} has no colours of its own");
            assert!(palettes(name).iter().all(|set| set.len() >= 4 && set.len() <= MOST_COLOURS), "{name}: a set of too few colours or too many");
        }
        // stepping stones are light browns and greys: no colour of theirs is far from grey, or dark, or bright
        for colour in palettes("stepping stones").iter().flat_map(|set| set.iter()) {
            let (most, least) = (*colour[..3].iter().max().unwrap() as i32, *colour[..3].iter().min().unwrap() as i32);
            assert!(most - least <= 70 && (100..=205).contains(&most) && colour[0] >= colour[2], "{colour:?} is no light brown or grey");
        }
    }

    use super::*;
    use brickloft_core::shapes::Special;

    fn brick(z: i32) -> CellBrick {
        CellBrick { special: Special::NONE, mask: 0xff, min: [z * 7 % 5, 0, z], ext: [1, 1, 1] }
    }

    const RED: Rgba = [200, 0, 0, 255];
    const BLUE: Rgba = [0, 0, 200, 255];
    const GREEN: Rgba = [0, 200, 0, 255];

    fn paint(mode: Mode) -> Paint {
        Paint { mode, colours: vec![RED, BLUE], axis: 2, width: 3 }
    }

    /// Reeds are green by the water in every climate, a desert's sand
    /// included: the user found them sand-coloured with the desert's blades
    /// (2026-11-19) and called it a bug. In the first five sets they keep
    /// the blades' greens.
    #[test]
    fn reeds_are_green_in_every_climate() {
        use brickloft_core::grass::{REED_FOOT, REED_LEAF};
        use brickloft_core::grass::land::CLIMATES;
        use brickloft_core::tree::{LEAF, LEAF_DARK};
        let sets = palettes("grass");
        let of = |colours: &Vec<Rgba>, shade: u8| Paint { mode: Mode::Pattern, colours: colours.clone(), axis: 2, width: 2 }.shade(shade).unwrap();
        // (in the climates of their own ground: the temperate's seasons keep reeds in the season's leaves, as below)
        for (climate, _) in CLIMATES.into_iter().filter(|(c, _)| grass_set_of(*c) == 0 || grass_set_of(*c) >= 5) {
            let set = &sets[grass_set_of(climate)];
            for shade in [REED_LEAF, REED_FOOT] {
                let [r, g, b, _] = of(set, shade);
                assert!(g as i32 > r as i32 + 20 && g > b, "{climate:?}: a reed is {:?}, no green", [r, g, b]);
            }
        }
        for set in &sets[..5] {
            assert_eq!((of(set, REED_LEAF), of(set, REED_FOOT)), (of(set, LEAF), of(set, LEAF_DARK)));
        }
    }

    /// Each of the jungle's plants (2026-11-20), in every set of its
    /// colours, stands clear of the blades of every one of grass's sets:
    /// its leaves' middle green is 35 or more from each blade colour (the
    /// distance between the colours' red, green and blue), and its shade
    /// and light greens 20 or more. A landscape's plants take a set of
    /// their own by their seed (`State::plant_form`), whichever set its
    /// ground is in, so every pair is held to it.
    #[test]
    fn every_jungle_plant_stands_clear_of_every_ground() {
        use brickloft_core::tree::{LEAF, LEAF_DARK, LEAF_LIGHT};
        let grass = palettes("grass");
        let far = |a: Rgba, b: Rgba| (0..3).map(|k| (a[k] as f64 - b[k] as f64).powi(2)).sum::<f64>().sqrt();
        let jungle = ["kapok", "banana", "treefern", "bamboo", "monstera", "elephantear", "birdofparadise", "heliconia", "hibiscus", "orchid", "liana"];
        for word in jungle {
            assert!(brickloft_core::tree::KINDS.iter().any(|k| k.1 == word), "{word} is no kind");
            for (n, set) in palettes(word).iter().enumerate() {
                for (g, ground) in grass.iter().enumerate() {
                    for (shade, least) in [(LEAF, 35.0), (LEAF_DARK, 20.0), (LEAF_LIGHT, 20.0)] {
                        let nearest = [LEAF, LEAF_DARK, LEAF_LIGHT].iter().map(|blade| far(set[shade as usize], ground[*blade as usize])).fold(f64::MAX, f64::min);
                        assert!(nearest >= least, "{word}'s set {n}, its colour {shade}, is {nearest:.0} from a blade of grass's set {g}");
                    }
                }
            }
        }
    }

    #[test]
    fn every_set_of_colours_chosen_by_name_has_a_name_and_every_name_a_set() {
        // The names are kept apart from the colours (`tree_palette_names`,
        // `furniture_palette_names`), each list in the other's order: a set
        // added to one and not the other shifts the names onto other sets.
        for (_, kind) in brickloft_core::tree::KINDS {
            assert_eq!(palettes(kind).len(), tree_palette_names(kind).len(), "{kind}");
        }
        use brickloft_core::furniture::{Furniture, KINDS};
        let mut keys: Vec<&str> = KINDS.iter().flat_map(|(kind, _)| (0..6).flat_map(move |choice| (0..8).map(move |seed| Furniture { choice, seed, ..Furniture::of(*kind) }.colours()))).collect();
        keys.sort();
        keys.dedup();
        // (six since the plants in pots, with their own sets, became the Plant form's)
        assert!(keys.len() >= 6, "{keys:?}");
        for key in keys {
            assert_eq!(palettes(key).len(), furniture_palette_names(key).len(), "{key}");
        }
    }

    #[test]
    fn game_and_solid() {
        assert_eq!(Paint { colours: Vec::new(), ..paint(Mode::Solid) }.colour(&brick(4), [0; 3], [1, 1, 20]), None);
        assert_eq!(paint(Mode::Solid).colour(&brick(4), [0; 3], [1, 1, 20]), Some(RED));
        // one colour is one colour, whatever the mode
        let single = Paint { colours: vec![BLUE], ..paint(Mode::Blend) };
        assert_eq!(single.colour(&brick(4), [0; 3], [1, 1, 20]), Some(BLUE));
    }

    #[test]
    fn a_brick_is_cut_where_a_blend_or_stripes_change_colour_along_it() {
        // a cube of 20 cells laid as one brick, blended up it through three colours
        let cube = CellBrick { special: Special::NONE, mask: 0xff, min: [0, 0, 0], ext: [20, 20, 20] };
        let three = Paint { colours: vec![RED, GREEN, BLUE], ..paint(Mode::Blend) };
        let pieces = three.cut_along(&cube, [0; 3], [20; 3], 2, false, &[]);
        // every colour of the three is there, in order from the foot, and the pieces fill the brick exactly
        let colours: Vec<Rgba> = pieces.iter().map(|p| p.1.unwrap()).collect();
        assert!(colours.len() > 6 && colours[0] == RED && colours.contains(&GREEN) && *colours.last().unwrap() == BLUE, "{colours:?}");
        assert_eq!(pieces.iter().map(|p| p.0.ext[2]).sum::<i32>(), 20);
        assert!(pieces.windows(2).all(|w| w[0].0.min[2] + w[0].0.ext[2] == w[1].0.min[2] && w[0].1 != w[1].1));
        // stripes 3 wide: cut every 3 cells
        let stripes = paint(Mode::Stripes);
        assert_eq!(stripes.cut_along(&cube, [0; 3], [20; 3], 2, false, &[]).len(), 7);
        // one colour, or a slope that runs along the way: left whole
        assert_eq!(paint(Mode::Solid).cut_along(&cube, [0; 3], [20; 3], 2, false, &[]).len(), 1);
        let ramp = CellBrick { special: Special::NONE, mask: 0b0011_1111, ..cube };
        assert_eq!(three.cut_along(&ramp, [0; 3], [20; 3], 2, false, &[]).len(), 1);
        // a pole up the blend is left whole, in the colour at its middle, as every brick that is not a corner mask is
        let pole = CellBrick { special: Special::new(brickloft_core::special::Piece::Pole, brickloft_core::shapes::UPRIGHT), ..cube };
        assert_eq!(three.cut_along(&pole, [0; 3], [20; 3], 2, false, &[]), vec![(pole, three.colour_along(&pole, [0; 3], [20; 3], 2, false))]);
    }

    #[test]
    fn a_blend_runs_from_the_first_colour_to_the_last_in_a_few_steps() {
        let p = paint(Mode::Blend);
        let all: Vec<Rgba> = (0..40).map(|z| p.colour(&brick(z), [0; 3], [1, 1, 40]).unwrap()).collect();
        assert_eq!(all[0], RED);
        assert_eq!(all[39], BLUE);
        // red only ever falls and blue only ever rises
        assert!(all.windows(2).all(|w| w[1][0] <= w[0][0] && w[1][2] >= w[0][2]));
        let distinct: std::collections::HashSet<Rgba> = all.iter().copied().collect();
        assert_eq!(distinct.len(), STEPS as usize + 1);
        // three colours: the middle one is reached half way
        let three = Paint { colours: vec![RED, GREEN, BLUE], ..p };
        assert_eq!(three.colour(&brick(20), [0; 3], [1, 1, 41]), Some(GREEN));
    }

    #[test]
    fn a_blend_fades_the_alpha_and_a_brick_is_cut_where_only_the_alpha_changes() {
        // opaque red to clear blue: the alpha runs from 255 to 0 as the red falls and the blue rises
        let fading = Paint { colours: vec![RED, [0, 0, 200, 0]], ..paint(Mode::Blend) };
        let all: Vec<Rgba> = (0..40).map(|z| fading.colour(&brick(z), [0; 3], [1, 1, 40]).unwrap()).collect();
        assert_eq!((all[0], all[39]), (RED, [0, 0, 200, 0]));
        assert!(all.windows(2).all(|w| w[1][3] <= w[0][3]) && all.iter().any(|c| c[3] > 0 && c[3] < 255), "{all:?}");
        // one hue, solid to clear: the brick is cut wherever the alpha changes, and nowhere else
        let cube = CellBrick { special: Special::NONE, mask: 0xff, min: [0, 0, 0], ext: [20, 20, 20] };
        let clearing = Paint { colours: vec![BLUE, [0, 0, 200, 0]], ..paint(Mode::Blend) };
        let pieces = clearing.cut_along(&cube, [0; 3], [20; 3], 2, false, &[]);
        assert!(pieces.len() == STEPS as usize + 1 && pieces.iter().all(|p| p.1.unwrap()[..3] == BLUE[..3]), "{pieces:?}");
        assert!(pieces.windows(2).all(|w| w[0].1.unwrap()[3] > w[1].1.unwrap()[3]));
        // stripes and a pattern give each colour its own alpha
        let half = [0, 0, 200, 128];
        let stripes = Paint { colours: vec![RED, half], ..paint(Mode::Stripes) };
        assert_eq!([0, 3].map(|z| stripes.colour(&brick(z), [0; 3], [1, 1, 40]).unwrap()), [RED, half]);
        assert_eq!(Paint { colours: vec![RED, half], ..paint(Mode::Pattern) }.shade(1), Some(half));
    }

    /// A Tiffany lamp's glass starts see-through and bright (the user,
    /// 2026-11-19: "all brown", "the lack of transparency"): glass at the
    /// game's intensity 6, drawn about two fifths solid, and in every set
    /// the glass of at least five clearly different hues, none of them the
    /// bronze's.
    #[test]
    fn a_tiffany_lamps_glass_is_clear_and_of_many_bright_colours() {
        use brickloft_core::furniture::{TIFFANY_BRONZE, TIFFANY_GLASS};
        assert_eq!((brickloft_core::glass::intensity(TIFFANY_ALPHA), drawn_alpha(TIFFANY_ALPHA)), (6, 105));
        // the hue of a colour, in sixths of a turn, by the largest of red, green and blue and the next
        let hue = |[r, g, b, _]: Rgba| -> i32 {
            let (r, g, b) = (r as i32, g as i32, b as i32);
            let (most, least) = (r.max(g).max(b), r.min(g).min(b));
            let span = (most - least).max(1) as f64;
            let h = if most == r { (g - b) as f64 / span } else if most == g { 2.0 + (b - r) as f64 / span } else { 4.0 + (r - g) as f64 / span };
            ((h.rem_euclid(6.0) * 2.0).round() as i32) % 12
        };
        for set in palettes("tiffany") {
            let glass: Vec<Rgba> = TIFFANY_GLASS.iter().map(|n| set[*n as usize]).collect();
            assert!(glass.iter().all(|c| c[3] == TIFFANY_ALPHA));
            // bright: the strongest of red, green and blue at least 130 in every glass but the dark (a dragonfly's body)
            assert!(glass.iter().all(|c| c[0].max(c[1]).max(c[2]) >= 130 || c == &set[TIFFANY_GLASS[5] as usize]), "{glass:?}");
            let mut hues: Vec<i32> = glass.iter().map(|c| hue(*c)).collect();
            hues.sort();
            hues.dedup();
            assert!(hues.len() >= 5, "{glass:?}: hues {hues:?}");
            assert!(glass.iter().all(|c| c[..3] != set[TIFFANY_BRONZE as usize][..3]));
        }
    }

    #[test]
    fn only_a_glazed_forms_panes_start_less_than_opaque() {
        // every colour of every set is opaque, but the panes of glass, which start eight tenths clear
        for style in brickloft_core::pattern::STYLES.iter().map(|s| s.name).chain(["glass", "furniture", "pots", "bookcase", "oak", "grass", "stepping stones"]) {
            for set in palettes(style) {
                for (n, colour) in set.iter().enumerate() {
                    let pane = style == "glass" && n == brickloft_core::glass::PANE as usize;
                    assert_eq!(colour[3], if pane { PANE_ALPHA } else { OPAQUE }, "{style}, colour {n}");
                }
            }
        }
        assert_eq!(brickloft_core::glass::intensity(PANE_ALPHA), if brickloft_core::glass::CLEARER_AT_HIGHER { 8 } else { 2 });
        // drawn as the Transparency slider drew a pane at 80%, and never not at all
        assert_eq!((drawn_alpha(PANE_ALPHA), drawn_alpha(0), drawn_alpha(254)), (65, 25, 225));
    }

    /// A ramp joined from eight ramps that run on, sloped up through
    /// stripes three layers wide: cut again where they met, into ramps
    /// that each lie in one stripe and boxes cut layer by layer, so that
    /// every layer of every piece is the colour it was before the eight
    /// were joined; the same solid; and whole where the paint is one
    /// colour, or the stripes run along its prism axis.
    #[test]
    fn a_ramp_that_runs_on_is_cut_again_where_stripes_change() {
        use brickloft_core::fit_volume::ramp_slope;
        use brickloft_core::shapes::{all_masks, shape_info, Kind};
        let mask = all_masks().into_iter().find(|m| shape_info(*m).is_some_and(|s| s.kind == Kind::Ramp && s.axis == 1)).unwrap();
        let ramp = CellBrick { special: Special::NONE, mask, min: [0, 0, 0], ext: [8, 4, 8] };
        let (_, from, to) = ramp_slope(&ramp).unwrap();
        // (where each of the eight one-cell ramps started along x, but the lowest)
        let seams: Vec<i32> = (1..8).map(|k| from[0] + k * (to[0] - from[0]).signum()).collect();
        let stripes = paint(Mode::Stripes);
        let pieces = stripes.cut_along(&ramp, [0; 3], [8; 3], 2, false, &seams);
        assert_eq!(brickloft_core::occupied::digest(&pieces.iter().map(|p| p.0).collect::<Vec<_>>(), &[]), brickloft_core::occupied::digest(&[ramp], &[]));
        let ramps: Vec<_> = pieces.iter().filter(|p| p.0.mask == mask).collect();
        assert!(ramps.len() > 1 && ramps.len() < 8, "{pieces:?}");
        for (piece, colour) in &pieces {
            for z in piece.min[2]..piece.min[2] + piece.ext[2] {
                let layer = CellBrick { min: [0, 0, z], ext: [1, 1, 1], ..*piece };
                assert_eq!(stripes.colour_along(&layer, [0; 3], [8; 3], 2, false), *colour, "{piece:?} at layer {z}");
            }
        }
        assert_eq!(paint(Mode::Solid).cut_along(&ramp, [0; 3], [8; 3], 2, false, &seams).len(), 1);
        assert_eq!(stripes.cut_along(&ramp, [0; 3], [8; 3], 1, false, &seams).len(), 2);
    }

    #[test]
    fn stripes_take_each_colour_in_turn() {
        let p = paint(Mode::Stripes);
        let at = |z| p.colour(&brick(z), [0; 3], [1, 1, 40]).unwrap();
        assert_eq!([at(0), at(1), at(2), at(3), at(5), at(6)], [RED, RED, RED, BLUE, BLUE, RED]);
    }
}
