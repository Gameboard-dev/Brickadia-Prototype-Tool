//! Stained glass: the second kind of glass (see [`Kind`]), laid in the
//! same frame and the same cells as plain glass, with its glass in many
//! colours and lead round every piece.
//!
//! In real stained glass the lead runs round each piece of glass, wherever
//! two pieces meet, and is not a grid laid over the colours. So a stained
//! face is first a map of coloured pieces, a [`Picture`], and its lead is
//! then drawn along every edge between two pieces ([`Picture::lead`]). A
//! cell of the face is lead or glass by its middle alone, the Mode 1 rule
//! of plain glass, and a lead cell is laid as the frame is (the form's whole
//! wall) and a glass cell as the pane is (the sheet at the wall's middle).
//! The cells' shapes are fitted before any colour is chosen, by the same
//! code as plain glass, so no colour ever changes a cell's shape: a stained
//! form differs from the plain one only where a cell is lead in one and
//! glass in the other (the test `stained_glass_keeps_the_plain_forms_outline_and_shapes`).
//!
//! A [`Picture`] is the one interface a stained face is drawn through. The
//! subjects here ([`Subject`]) are drawn by rule from the seed. A picture
//! from a file, and later from a prompt (phase 9 of the plan), is to come
//! in the same way: its colours reduced to the stained set and given to
//! [`Picture::of`], which makes each patch of one colour a piece.
//!
//! What each form takes, and why (docs/plan/glass.md, Stained glass):
//!
//! - a flat face large enough, at least [`PICTURE_FROM`] across, takes a
//!   picture: a round window (a filled circle), an arched window (a filled
//!   arch), each face of a glass box, and a filled outline of a spline;
//! - a smaller flat face takes coloured pieces ([`Subject::Geometric`]): a
//!   round window's rings and spokes, a box's square quarries, a grid of
//!   quarries in an arched window;
//! - a curved face takes coloured pieces whose lead follows the curve: a
//!   greenhouse's roof and a spline's band have long pieces along the
//!   curve, so that colour changes come mostly where the surface is
//!   straight, along its depth. A picture there would cut across the curve
//!   at every angle and break the smooth line the sloped bricks make (the
//!   user, 2026-11-19: "textures shouldn't significantly alter form
//!   topology or shape");
//! - a sphere or a dome keeps its geodesic frame exactly, and each pane is
//!   one colour (the user, 2026-11-19: "it would just use the exact same
//!   algorithm as the glass but would be coloured").

use glam::DVec2;

/// Which kind of glass: plain, as it was built before, or stained.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Panes of one colour in a frame of bars (see `glass`).
    Plain,
    /// Pieces of many colours, lead round each (see the module's notes).
    Stained,
}

/// The save words of the kinds of glass.
pub const KINDS: [(Kind, &str); 2] = [(Kind::Plain, "plain"), (Kind::Stained, "stained")];

/// What a stained face shows. The subjects are of two families (see
/// [`Family`]): the abstract, drawn by rule, and the pictorial, pictures
/// of things (the user, 2026-11-23: "two families, clearly distinct").
///
/// A Figure and a Landscape were drawn as well, and taken out at the user's
/// request (2026-11-19): the figure was "too simple and doesn't look right
/// on a round window", and the landscape "too simple, and inconsistent
/// with real life stained glass depictions in churches, cathedrals".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    /// Chosen by the seed among those the face can show (see
    /// `glass::subject_for`): the cathedral rose or coloured pieces on a
    /// face with room for a picture, and pieces anywhere else. No fallback
    /// is said for it, since nothing in particular was asked for, and the
    /// panel names the one chosen.
    Any,
    /// A great rose window's tracery (see [`super::cathedral`]): a central
    /// medallion, radiating lights, a ring of foiled openings round the
    /// rim and the circle bounding them, every ring from one spoke count.
    Cathedral,
    /// Coloured pieces in a pattern of lead: rings and spokes in a round
    /// window, square quarries on a box, long pieces along a curve.
    Geometric,
    /// Pictorial: a rose window of compartments about a centre roundel
    /// (see [`super::rose`]), in a tall window at the head over a stem and
    /// leaves. Kept until generated pictures replace it (the user,
    /// 2026-11-23).
    Floral,
    /// Grisaille (see [`super::grisaille`]): white quarries with a scroll of
    /// foliage leaded over them and a little colour.
    Grisaille,
    /// The original rose (see [`super::flower`]): a flower of petals about
    /// a gold middle, drawn by rule, in its own colours and cut as it was
    /// before the measured roses; in a tall window the flower at the head
    /// over its stem and leaves. Kept beside them at the user's asking
    /// (2026-11-23: "I liked the original stained glass design with the
    /// rose flower. Can we keep it in addition to the new one?").
    Rose,
    /// Pictorial: a picture generated from a prompt by the local generator
    /// (see [`super::pictorial`]), turned into glass by the converter.
    Generated,
    /// Pictorial: a picture from an image file, turned into glass by the
    /// same converter.
    Image,
}

/// The save words of the subjects, in the panel's order: Any first, then
/// each family's alphabetical, the abstract before the pictorial.
pub const SUBJECTS: [(Subject, &str); 8] = [(Subject::Any, "any"), (Subject::Cathedral, "cathedral"), (Subject::Geometric, "geometric"), (Subject::Grisaille, "grisaille"), (Subject::Rose, "rose"), (Subject::Floral, "floral"), (Subject::Generated, "generated"), (Subject::Image, "image")];

/// The subjects that are pictures, drawn on a face large enough for one.
pub const PICTURES: [Subject; 4] = [Subject::Cathedral, Subject::Floral, Subject::Grisaille, Subject::Rose];

/// The two families of subjects. Abstract: drawn by rule from the seed,
/// tracery, ornament and pieces (Cathedral, Grisaille, Geometric, Rose).
/// Pictorial: pictures of things, drawn from a picture (Generated, from a
/// prompt; Image, from a file) and Floral until they replace it. Not a setting of its own: a subject
/// is of one family, so the family is read from it and cannot disagree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Abstract,
    Pictorial,
}

/// The families in the panel's order, with their names.
pub const FAMILIES: [(Family, &str); 2] = [(Family::Abstract, "Abstract"), (Family::Pictorial, "Pictorial")];

impl Subject {
    /// Whether the subject is drawn from a picture (see [`super::pictorial`]).
    pub fn from_picture(self) -> bool {
        matches!(self, Subject::Generated | Subject::Image)
    }

    /// Which family the subject is of (Any is abstract: it chooses among
    /// the abstract subjects).
    pub fn family(self) -> Family {
        match self {
            Subject::Floral | Subject::Generated | Subject::Image => Family::Pictorial,
            Subject::Any | Subject::Cathedral | Subject::Geometric | Subject::Grisaille | Subject::Rose => Family::Abstract,
        }
    }
}

impl Family {
    /// The subject a family starts at when it is chosen in the panel.
    pub fn first(self) -> Subject {
        match self {
            Family::Abstract => Subject::Any,
            Family::Pictorial => Subject::Generated,
        }
    }
}

/// How coloured pieces ([`Subject::Geometric`]) are laid out. The user
/// asked for stripes beside the random pieces, as a choice under Geometric
/// and not a subject of its own (2026-11-19: "We should still maintain the
/// random variant as well. It looks good for spheres, particularly").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pattern {
    /// Pieces each of a colour drawn from the seed: a round window's rings
    /// and spokes, a box's square quarries, a grid of quarries in a window,
    /// long pieces along a curve, a dome's panes.
    Random,
    /// Stripes of colour with lead between them, running as [`Direction`]
    /// says, a piece wide, their colours in an order drawn from the seed
    /// (see [`stripe_colour`]). On a dome, its panes in rings by height. The
    /// user asked for it on seeing the stained greenhouse: "the
    /// 'greenhouse-stained' would look better striped (in either of two
    /// directions) than random".
    Striped,
}

/// The save words of the patterns.
pub const PATTERNS: [(Pattern, &str); 2] = [(Pattern::Random, "random"), (Pattern::Striped, "striped")];

/// Which way stripes run.
///
/// On a band (a greenhouse's roof, a spline's) the two the user asked for
/// are the band's own: along its curve, each stripe a band of one colour
/// following the curve as a rib does, or across it, each stripe running
/// straight along the depth with the colour changing round the curve. On a
/// flat window there is no curve to follow, and the two are upright and
/// level, the two directions a window's own frame runs (its jambs and its
/// sill), so a stripe never meets the frame at a slant and leaves a sliver:
/// Along is upright and Across level, upright stripes being the lancet's
/// usual direction. Diagonal, which the user asked for after (2026-11-19:
/// "Could stripes also work diagonally as well?"), is at 45 degrees, on a
/// flat window alone: the user decided against it on a curve (2026-11-19),
/// where a stripe at a slant would cross the run of every ramp on the
/// curve's gentle slopes, and a band asked for it is striped Along (see
/// `glass::settle`). Whether it slants to the left or the right is the
/// seed's, since neither reads better and Another then shows the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Along,
    Across,
    Diagonal,
}

/// The save words of the directions.
pub const DIRECTIONS: [(Direction, &str); 3] = [(Direction::Along, "along"), (Direction::Across, "across"), (Direction::Diagonal, "diagonal")];

/// The slant of diagonal stripes, 1 or -1, from the seed (see [`Direction`]).
pub fn slant(seed: u64) -> f64 {
    if mix(seed, 0x51a7) % 2 == 0 { 1.0 } else { -1.0 }
}

/// The colour of stripe `k` (any whole number, so that stripes may be
/// counted out from a middle both ways), one of the first `colours` of the
/// stained set (the user, 2026-11-19: "when we add more colours, the
/// stripes use them in a non-repeating sequence").
///
/// The stripes are taken in runs as long as the set, and each run is every
/// colour once, in an order shuffled from the seed and the run's number:
/// so every colour is used in every run, more colours give more variety,
/// and since each run is shuffled afresh there is no fixed cycle to see.
/// Where a run would begin with the colour the last ended on, its first two
/// are swapped, so no two stripes side by side are alike. With two colours
/// the only such order is the two in turn; with three or more it has no
/// period. A shuffle of at most eight, a few dozen operations a stripe, is
/// cheaper than keeping a table of every stripe's colour, and the same
/// stripe always comes out the same wherever it is asked for.
pub fn stripe_colour(seed: u64, k: i64, colours: i32) -> u8 {
    let n = colours.clamp(LEAST_COLOURS, MOST_COLOURS) as i64;
    if n == 2 {
        return 1 + ((k + (mix(seed, 0x2c01) % 2) as i64).rem_euclid(2)) as u8;
    }
    // (a run's own shuffle, before its first two are swapped)
    let shuffled = |run: i64| {
        let mut order: Vec<u8> = (0..n as u8).collect();
        for i in (1..n as usize).rev() {
            let j = (mix(seed ^ 0x5717_1ed0, (run as u64).wrapping_mul(16) + i as u64) % (i as u64 + 1)) as usize;
            order.swap(i, j);
        }
        order
    };
    let run = k.div_euclid(n);
    let mut order = shuffled(run);
    // (the last of the run before is its shuffle's own last, which the swap of a first two never moves when there are three or more)
    if order[0] == shuffled(run - 1)[n as usize - 1] {
        order.swap(0, 1);
    }
    1 + order[k.rem_euclid(n) as usize]
}

/// Which stripe a place in a flat window is in: `at` measured from the
/// middle of the window's width and from its bottom, the stripes `pitch`
/// apart measured across them, the upright ones counted out from the
/// middle so that a window is striped as its own mirror image.
pub fn stripe(at: DVec2, direction: Direction, pitch: f64, seed: u64) -> i64 {
    match direction {
        Direction::Along => (at.x / pitch + 0.5).floor() as i64,
        Direction::Across => (at.y / pitch).floor() as i64,
        // (across a line at 45 degrees, the distance is the sum over the square root of two)
        Direction::Diagonal => ((at.x + slant(seed) * at.y) / (pitch * std::f64::consts::SQRT_2)).floor() as i64,
    }
}

/// How many microbricks across, in its shorter direction, a face must be
/// to carry a picture. At 24 a rose has four to six petals of 4 or 5 cells
/// each round a gold middle of 6, about the least that still reads as a
/// flower once a lead of 1 has taken its share; at 12 a petal would be a
/// cell or two. The old plan's tiers
/// were one colour a pane under about 12 and a subject from about 24; here
/// everything under 24 is coloured pieces, which at 12 and under is a few
/// panes each one colour, the first tier. A round window of radius 12 is
/// just enough.
pub const PICTURE_FROM: i32 = 24;

/// The smallest piece of glass a setting may ask for, in microbricks. A
/// piece of 3 with a lead of 1 round it is two cells of glass, which reads
/// as a speck of colour and not as a piece.
pub const LEAST_PIECE: i32 = 4;
/// The largest. Past 32 a piece is a pane, and a stained form of such
/// pieces is plain glass in many colours.
pub const MOST_PIECE: i32 = 32;
/// The narrowest lead. One microbrick, which on a flat face still parts
/// every two pieces (see [`Picture::lead`]).
pub const LEAST_LEAD: i32 = 1;
/// The widest. Past 3 the lead is more than the glass in pieces of the
/// usual size.
pub const MOST_LEAD: i32 = 3;
/// The fewest colours of glass coloured pieces are drawn from: two, or the
/// pattern is one colour.
pub const LEAST_COLOURS: i32 = 2;
/// The most: every glass colour of the stained set ([`BLUE`] to [`LEAF`]).
pub const MOST_COLOURS: i32 = 8;
/// The widest border a picture may have. Wider, it takes a third of a
/// face of the least size for a picture.
pub const MOST_BORDER: i32 = 8;
/// How many times longer than wide a piece is laid along a curve: a
/// greenhouse's roof or a spline's band (see the module's notes). Three, so
/// that walking round the curve meets a third of the colour changes of
/// walking along the depth, and a piece is still a piece and not a band.
pub const ALONG_CURVE: i32 = 3;

/// The colour numbers of the stained set (see `spec::Built::shades`); the
/// lead is 0, the frame of plain glass. A picture's parts are drawn in
/// these by what they are, and coloured pieces from the first few of them,
/// so the order puts the jewel colours first: cobalt, ruby, emerald and
/// amber, then a pale glass, violet, a deep blue and a leaf green.
pub const BLUE: u8 = 1;
pub const RUBY: u8 = 2;
pub const EMERALD: u8 = 3;
pub const GOLD: u8 = 4;
pub const PALE: u8 = 5;
pub const VIOLET: u8 = 6;
pub const DEEP: u8 = 7;
pub const LEAF: u8 = 8;

/// A number from a seed and a key, the same every time: splitmix64's
/// finaliser, which spreads one changed bit over all of them. A table of
/// random numbers kept per form would do the same for more memory and a
/// state to carry.
pub fn mix(seed: u64, key: u64) -> u64 {
    let mut x = seed ^ key.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// How much of a church window's glass each colour of the stained set is,
/// in thousandths, by colour number ([`BLUE`] first): measured by program
/// on six photographed church windows (two rose windows and four lancets,
/// 2026-11-19), each pixel of glass put in a colour family by its hue and
/// how grey it is, and the shares averaged. Clear and pale glass is the
/// most, 37%; then gold and amber 29% and light blue 19%; red 5%, deep blue
/// 4% and violet 3%; greens under 2%, held here to 2% so that a set of every
/// colour still shows them now and then. Drawn evenly, the six colours
/// of the usual set gave a window a sixth of each, a toy's colours, where
/// a church window is mostly clear and gold glass with blue and a little
/// red.
const CHURCH_SHARES: [u32; 8] = [193, 49, 20, 294, 369, 30, 42, 20];

/// The colour of a coloured piece whose place is `key`: one of the first
/// `colours` of the stained set, each as often as it is in a church
/// window's glass ([`CHURCH_SHARES`]), shared out among the colours there
/// are. Stripes, which the user asked to use every colour, take them evenly
/// instead ([`stripe_colour`]).
pub fn piece_colour(seed: u64, key: u64, colours: i32) -> u8 {
    let n = colours.clamp(1, MOST_COLOURS) as usize;
    let total: u32 = CHURCH_SHARES[..n].iter().sum();
    let mut at = (mix(seed, key) % total as u64) as u32;
    for (k, share) in CHURCH_SHARES[..n].iter().enumerate() {
        if at < *share {
            return 1 + k as u8;
        }
        at -= share;
    }
    n as u8
}

/// The shape of a face's outline, which decides where a picture's parts go
/// and how its border is cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outline {
    /// A box's face: a square border of square corners and straight bands,
    /// pieces cut on a square grid.
    Square,
    /// A round window.
    Round,
    /// An arched window, a flower at its head.
    Arched,
    /// Any other outline: a spline's.
    Free,
}

/// A face to be drawn on: `w` by `h` cells, x fastest, each inside the part
/// the picture fills or not. The picture's up is +y.
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    pub inside: Vec<bool>,
    pub outline: Outline,
    /// How many microbricks across the face is, as `glass::across`
    /// measures it: what a rose's rings are chosen by (see [`rose_reach`]),
    /// so that the panel's note of them (`glass::detail_note`) is what is
    /// built.
    pub size: i32,
    /// How many orders the tracery steps back in towards the glass, one
    /// for each slice standing proud of it (see `forms::orders`): a
    /// Cathedral's stone is half a cell wider each side for each order
    /// past the first, so that each slice out holds half a cell less of
    /// it each side.
    pub orders: u32,
}

impl Canvas {
    /// How many cells across the canvas is in its shorter direction: the
    /// shorter side of the box of the cells inside it.
    pub fn across(&self) -> i32 {
        let Some((lo, hi)) = self.bounds() else { return 0 };
        (hi[0] - lo[0]).min(hi[1] - lo[1]) as i32
    }

    /// The box of the cells inside, low corner and high (exclusive).
    pub(super) fn bounds(&self) -> Option<([usize; 2], [usize; 2])> {
        let mut b: Option<([usize; 2], [usize; 2])> = None;
        for (i, _) in self.inside.iter().enumerate().filter(|(_, v)| **v) {
            let (x, y) = (i % self.w, i / self.w);
            b = Some(b.map_or(([x, y], [x + 1, y + 1]), |(lo, hi)| ([lo[0].min(x), lo[1].min(y)], [hi[0].max(x + 1), hi[1].max(y + 1)])));
        }
        b
    }
}

/// The value of a cell outside a picture's face.
pub const OUTSIDE: u32 = u32::MAX;

/// A face as pieces of coloured glass: which piece each cell is in
/// (`OUTSIDE` for none), and each piece's colour (a number of the stained
/// set). Every piece is one patch of cells joined side to side.
///
/// This is the one interface a stained face is drawn through: a subject
/// drawn by rule, coloured pieces, and later a picture from a file or a
/// prompt are each made into one, and the form takes its lead and its
/// colours from it alone.
#[derive(Clone)]
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub piece: Vec<u32>,
    pub colour: Vec<u8>,
    /// The lead's own layer, where the picture is drawn from distances
    /// (the Cathedral's tracery): how far each place is outside the stone
    /// and the lead (negative inside), on a lattice of half cells,
    /// `2w + 1` by `2h + 1`, read by [`Picture::dark`]. A window lays it in
    /// front of the glass as ramps and wedges, so that a curve of lead is
    /// a slope and not a staircase (the user, 2026-11-23). `None` for a
    /// picture of cells alone, whose lead is [`Picture::lead`]'s.
    pub ridge: Option<Vec<f32>>,
    /// With a lead's own layer, the colour of the glass nearest each cell
    /// of stone (0 for none): the layer draws a line of stone narrower
    /// than its cells at a slant, and a cell it leaves partly open shows
    /// that glass there, the glass laid under the line as a glazier lays
    /// it under the lead. Empty for a picture without a layer.
    pub behind: Vec<u8>,
    /// Each piece's hue, what its colour follows (see [`super::hue`]), so
    /// that a change of Period or Colours recolours the form's bricks
    /// without fitting them again. Empty where the picture does not say:
    /// the form is then built again for such a change.
    pub hue: Vec<super::hue::Hue>,
    /// The parts its [`super::hue::Hue::Group`]s are of, with the seed
    /// they were coloured with (see [`super::palette::colour_groups`]).
    pub groups: Option<(u64, Vec<super::palette::Group>)>,
}

impl Picture {
    /// [`Picture::of`], each piece of the hue `hue_of` its key, in the
    /// colour `colour` gives that hue.
    pub fn hued(w: usize, h: usize, key: &[Option<u64>], hue_of: impl Fn(u64) -> super::hue::Hue, colour: impl Fn(super::hue::Hue) -> u8) -> Picture {
        // (`of` asks for each piece's colour once, in the order of the pieces)
        let hues = std::cell::RefCell::new(Vec::new());
        let mut picture = Picture::of(w, h, key, |k| {
            let hue = hue_of(k);
            hues.borrow_mut().push(hue);
            colour(hue)
        });
        picture.hue = hues.into_inner();
        picture
    }

    /// The cell `(x, y)`'s colour and the hue it follows: the frame's
    /// outside the face, and [`super::hue::Hue::Unknown`] for glass of a
    /// picture that does not say.
    pub(super) fn tint_at(&self, x: usize, y: usize) -> (u8, super::hue::Hue) {
        use super::hue::Hue;
        match self.piece.get(x + self.w * y).copied().filter(|p| *p != OUTSIDE) {
            None => (super::FRAME, Hue::Fixed),
            Some(p) if self.colour[p as usize] == super::FRAME => (super::FRAME, Hue::Fixed),
            Some(p) => (self.colour[p as usize], self.hue.get(p as usize).copied().unwrap_or(Hue::Unknown)),
        }
    }

    /// A picture from a key for each cell (`None` outside the face): each
    /// patch of cells with one key, joined side to side, a piece, its
    /// colour `colour_of` its key. Two patches of one key apart from each
    /// other are two pieces, as two pieces of glass are.
    pub fn of(w: usize, h: usize, key: &[Option<u64>], colour_of: impl Fn(u64) -> u8) -> Picture {
        let mut piece = vec![OUTSIDE; w * h];
        let mut colour = Vec::new();
        let mut stack = Vec::new();
        for start in 0..w * h {
            let Some(k) = key[start].filter(|_| piece[start] == OUTSIDE) else { continue };
            let id = colour.len() as u32;
            colour.push(colour_of(k));
            piece[start] = id;
            stack.push(start);
            while let Some(i) = stack.pop() {
                let (x, y) = (i % w, i / w);
                for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
                    if nx < w && ny < h {
                        let n = nx + w * ny;
                        if piece[n] == OUTSIDE && key[n] == Some(k) {
                            piece[n] = id;
                            stack.push(n);
                        }
                    }
                }
            }
        }
        Picture { w, h, piece, colour, ridge: None, behind: Vec::new(), hue: Vec::new(), groups: None }
    }

    /// How far the place `(x, y)` (in cells from the picture's low
    /// corner) is outside the lead's own layer, negative inside: the
    /// [`Picture::ridge`] between its four nearest lattice points; `None`
    /// for a picture without one.
    pub fn dark(&self, x: f64, y: f64) -> Option<f64> {
        let ridge = self.ridge.as_ref()?;
        let (fw, fh) = (2 * self.w + 1, 2 * self.h + 1);
        let (u, v) = ((2.0 * x).clamp(0.0, (fw - 1) as f64), (2.0 * y).clamp(0.0, (fh - 1) as f64));
        let (i, j) = ((u as usize).min(fw - 2), (v as usize).min(fh - 2));
        let (a, b) = (u - i as f64, v - j as f64);
        let at = |i: usize, j: usize| ridge[i + fw * j] as f64;
        Some((at(i, j) * (1.0 - a) + at(i + 1, j) * a) * (1.0 - b) + (at(i, j + 1) * (1.0 - a) + at(i + 1, j + 1) * a) * b)
    }

    /// The colour of the cell `(x, y)`, `None` outside the face.
    pub fn colour_at(&self, x: usize, y: usize) -> Option<u8> {
        let p = *self.piece.get(x + self.w * y)?;
        (p != OUTSIDE).then(|| self.colour[p as usize])
    }

    /// Which cells are lead, `width` cells wide along every edge between
    /// two pieces. A cell is lead where a cell of another piece lies within
    /// `width / 2` of it on its low side, or within the rest of `width` on
    /// its high side, along x or along y: across each edge that is `width`
    /// cells, all whole cells, by the cells' middles alone (the Mode 1 rule
    /// of plain glass).
    ///
    /// At a width of 1 the lead lies on the low side of each edge, and no
    /// two cells of glass of different pieces are then side by side, at any
    /// angle the edge runs: of two such cells, the lower would have a cell
    /// of another piece on its high side and be lead. A band of cells whose
    /// middles lie within half a lead of the edge, as plain glass lays its
    /// bars, falls apart at 45 degrees into cells touching at their corners
    /// (`CURVED_FRAME`), so this is what lets a lead of 1 run round a
    /// picture's curves.
    ///
    /// The face's own edge has no lead here: it is the frame round it, the
    /// plain form's rim, band or wall.
    pub fn lead(&self, width: i32) -> Vec<bool> {
        let (low, high) = ((width / 2) as isize, (width - width / 2) as isize);
        let (w, h) = (self.w as isize, self.h as isize);
        let mut lead = vec![false; self.piece.len()];
        for y in 0..h {
            for x in 0..w {
                let i = (x + w * y) as usize;
                let p = self.piece[i];
                if p == OUTSIDE {
                    continue;
                }
                // (a piece of colour 0 is stone, frame already, and needs no lead beside it)
                if self.colour[p as usize] == 0 {
                    lead[i] = true;
                    continue;
                }
                let differs = |nx: isize, ny: isize| nx >= 0 && ny >= 0 && nx < w && ny < h && { let q = self.piece[(nx + w * ny) as usize]; q != OUTSIDE && q != p && self.colour[q as usize] != 0 };
                lead[i] = (-low..=high).filter(|d| *d != 0).any(|d| differs(x + d, y) || differs(x, y + d));
            }
        }
        lead
    }
}

/// How far each cell of a canvas is from its edge, side to side: 1 for a
/// cell beside a cell outside it or beside the canvas's own edge, and
/// `u32::MAX` outside. One pass outward from the edge, as a flood is.
pub(super) fn from_edge(canvas: &Canvas) -> Vec<u32> {
    let (w, h) = (canvas.w, canvas.h);
    let mut d = vec![u32::MAX; w * h];
    let mut queue = std::collections::VecDeque::new();
    for i in 0..w * h {
        if !canvas.inside[i] {
            continue;
        }
        let (x, y) = (i % w, i / w);
        let edge = x == 0 || y == 0 || x + 1 == w || y + 1 == h || !canvas.inside[i - 1] || !canvas.inside[i + 1] || !canvas.inside[i - w] || !canvas.inside[i + w];
        if edge {
            d[i] = 1;
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        let (x, y) = (i % w, i / w);
        for (nx, ny) in [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)] {
            if nx < w && ny < h {
                let n = nx + w * ny;
                if canvas.inside[n] && d[n] == u32::MAX {
                    d[n] = d[i] + 1;
                    queue.push_back(n);
                }
            }
        }
    }
    d
}

/// Where a picture lies on its canvas, in units of half its width so that
/// a picture's parts keep their proportions on any face: `x` from -1 at
/// the left to 1 at the right, `y` from 0 at the bottom up to `tall`.
pub(super) struct Place {
    pub centre: f64,
    pub bottom: f64,
    pub half: f64,
    pub tall: f64,
}

impl Place {
    pub(super) fn of(canvas: &Canvas) -> Option<Place> {
        let (lo, hi) = canvas.bounds()?;
        let half = ((hi[0] - lo[0]) as f64 / 2.0).max(1.0);
        Some(Place { centre: (lo[0] + hi[0]) as f64 / 2.0, bottom: lo[1] as f64, half, tall: (hi[1] - lo[1]) as f64 / half })
    }

    /// The middle of cell `(x, y)` in the picture's units.
    pub(super) fn at(&self, x: usize, y: usize) -> DVec2 {
        DVec2::new((x as f64 + 0.5 - self.centre) / self.half, (y as f64 + 0.5 - self.bottom) / self.half)
    }
}

/// A cell's colour group of a [`Drawn`] that is stone: frame, colour 0.
pub const STONE: u32 = u32::MAX - 1;

/// A picture drawn by rule, before it is coloured and cut: each cell's
/// colour group ([`OUTSIDE`] outside the face, [`STONE`] for stone), the
/// groups (each coloured by `palette::colour_groups`), and each cell's
/// piece: given whole (`piece`, a quarry or a leaf), or to be cut by the
/// real-glass cut (`cells`, see [`super::cut`]). A cell to be cut whose
/// drawing has no direction of its own (`along` zero) is laid along the
/// edge of its group nearest it.
pub struct Drawn {
    pub group: Vec<u32>,
    pub cells: Vec<super::cut::Cell>,
    pub piece: Vec<u64>,
    pub groups: Vec<super::palette::Group>,
    /// the lead's own layer, for a picture drawn from distances (see
    /// [`Picture::ridge`])
    pub ridge: Option<Vec<f32>>,
    /// with it, each cell of stone's nearest glass's group ([`OUTSIDE`]
    /// for none; see [`Picture::behind`])
    pub behind: Vec<u32>,
}

impl Drawn {
    /// A blank drawing of `w` by `h` cells, every cell outside, with
    /// `groups` groups.
    pub fn new(w: usize, h: usize, groups: usize) -> Drawn {
        let cell = super::cut::Cell { part: OUTSIDE, at: DVec2::ZERO, along: DVec2::ZERO, copy: 0, canon: false };
        Drawn { group: vec![OUTSIDE; w * h], cells: vec![cell; w * h], piece: vec![u64::MAX; w * h], groups: vec![super::palette::Group::default(); groups], ridge: None, behind: vec![OUTSIDE; w * h] }
    }
}

/// How wide a rose's stone is, its rings and spokes: two cells, a bar at
/// every angle (`glass::CURVED_FRAME`), or the lead where that is wider,
/// so that the stone is never thinner than the lead it holds (report 5.2a:
/// "a 2-cell stone circle", spokes of "1- to 2-cell stone colonnettes").
pub fn stone(lead: i32) -> f64 {
    lead.max(2) as f64
}

/// The radius, in cells, a rose is laid out for on a face `size`
/// microbricks across (as `glass::across` measures it) of `outline`: in a
/// round window the disc inside its rim, the rim a lead and at least 2; in
/// an arched window the head, 0.92 of the opening's half width; on a box's
/// face or a free outline 0.96 of half; each less the border. The rose is
/// drawn at this radius where the face has room, and its rings are always
/// chosen at it, so that what the panel says of them is what is built.
pub fn rose_reach(outline: Outline, size: i32, lead: i32, border: i32) -> f64 {
    let half = size as f64 / 2.0;
    let reach = match outline {
        Outline::Round => half - lead.max(2) as f64,
        Outline::Arched => 0.92 * (half - 2.0),
        Outline::Square | Outline::Free => 0.96 * half,
    };
    (reach - border as f64).max(super::rose::LEAST_CENTRE + 1.0)
}

/// The Floral subject: a rose window ([`super::rose::Rose`]) at the middle
/// of a face, or at the head of a tall one with a stem and leaves below,
/// on a ground; on a box's face a small flower in each corner of the field.
fn floral(canvas: &Canvas, place: &Place, glass: &super::Glass) -> Drawn {
    use super::palette::{BLUES, GREENS, REDS, YELLOWS};
    use super::rose::{Part, Rose};
    let (w, h) = (canvas.w, canvas.h);
    let outline = canvas.outline;
    let tall = outline != Outline::Round && place.tall > 2.2;
    let (cy, r) = match outline {
        _ if tall => (place.tall - 1.0, 0.92),
        Outline::Round => (place.tall / 2.0, (place.tall / 2.0).min(1.0)),
        _ => (place.tall / 2.0, (place.tall / 2.0).min(1.0) * 0.96),
    };
    let nominal = rose_reach(outline, canvas.size, glass.lead, glass.border);
    let room = r * place.half - glass.border as f64;
    let reach = nominal.min(room).max(2.0);
    let rose = Rose::new(nominal, reach, stone(glass.lead));
    let parts = rose.parts();
    // the rose's parts, then the ground, the stem, the leaves and the corner flowers
    let (ground, stem, leaf, corner) = (parts.len() as u32, parts.len() as u32 + 1, parts.len() as u32 + 2, parts.len() as u32 + 3);
    let mut drawn = Drawn::new(w, h, parts.len() + 4);
    for (a, b) in rose.apart() {
        drawn.groups[a].apart.push(b);
    }
    // (a gold boss on a blue ground inside a red band, the report's centre roundel; green stems and leaves)
    let at = |part: Part| Rose::index(part).unwrap_or(0);
    drawn.groups[at(Part::Boss)].prefer = Some(YELLOWS);
    drawn.groups[at(Part::Ground)].prefer = Some(BLUES);
    drawn.groups[at(Part::Band)].prefer = Some(REDS);
    drawn.groups[stem as usize].prefer = Some(GREENS);
    drawn.groups[leaf as usize].prefer = Some(GREENS);
    let outermost = parts.len() - 4;
    drawn.groups[ground as usize].apart.extend([outermost, outermost + 1]);
    drawn.groups[corner as usize].apart.push(ground as usize);
    drawn.groups[leaf as usize].apart.push(ground as usize);
    drawn.groups[stem as usize].apart.push(ground as usize);
    for i in (0..w * h).filter(|&i| canvas.inside[i]) {
        let (x, y) = (i % w, i / w);
        let p = place.at(x, y);
        if let Some(cell) = rose.at((p - DVec2::new(0.0, cy)) * place.half) {
            match Rose::index(cell.part) {
                None => drawn.group[i] = STONE,
                Some(g) => {
                    drawn.group[i] = g as u32;
                    drawn.cells[i] = super::cut::Cell { part: g as u32, at: cell.at, along: cell.along, copy: cell.copy, canon: cell.canon };
                }
            }
            continue;
        }
        let mut group = ground;
        // (up to the rose as drawn, `reach`, which is inside the room `r` by the border and more: from `r` the stem stopped short of the head, the user, 2026-11-23: "the head is separated by a gap from the stem")
        if tall && p.y < cy - reach / place.half {
            // a stem up the middle, with leaves on alternate sides, each a narrow ellipse tilted up
            let step = 0.7;
            let k = (p.y / step).floor();
            let side = if k as i64 % 2 == 0 { 1.0 } else { -1.0 };
            let q = p - DVec2::new(side * 0.36, k * step + step / 2.0);
            let (u, v) = ((q.x * 0.8 + q.y * 0.6 * side) / 0.3, (q.y * 0.8 - q.x * 0.6 * side) / 0.12);
            if p.x.abs() < 0.08 {
                group = stem;
            } else if u * u + v * v < 1.0 {
                group = leaf;
            }
        }
        // (on a square face, a small flower in each corner of the field)
        if outline == Outline::Square {
            let q = DVec2::new(p.x.abs(), if p.y > place.tall / 2.0 { p.y } else { place.tall - p.y });
            if (q - DVec2::new(0.78, place.tall - 0.22)).length() < 0.13 {
                group = corner;
            }
        }
        drawn.group[i] = group;
        drawn.cells[i] = super::cut::Cell { part: group, at: DVec2::new(x as f64, y as f64), along: DVec2::ZERO, copy: 0, canon: true };
    }
    drawn
}

/// A picture of `subject` on `canvas` from `glass`'s settings and `seed`:
/// its parts drawn by rule (Floral or Grisaille), any speck of fewer than
/// three cells joined to the part round it, a border of pieces round it,
/// its parts coloured in the period's shares (see
/// [`super::palette::colour_groups`]), and every part cut into pieces as
/// real glass is (see [`super::cut`]), lead between every two.
///
/// A Rose is the original rose, drawn, coloured and cut as before the
/// measured roses (see [`super::flower`]).
///
/// The caller asks for a picture only of [`PICTURES`].
pub fn paint(subject: Subject, canvas: &Canvas, glass: &super::Glass, seed: u64) -> Picture {
    use super::cut;
    use super::palette::{self, Group, Period};
    if subject == Subject::Rose {
        // (in its own colours, whatever Period and Colours say)
        let mut picture = super::flower::paint(canvas, seed, glass.piece, glass.border);
        picture.hue = vec![super::hue::Hue::Fixed; picture.colour.len()];
        return picture;
    }
    let (w, h) = (canvas.w, canvas.h);
    let Some(place) = Place::of(canvas) else { return Picture::of(w, h, &vec![None; w * h], |_| 0) };
    let mut drawn = match subject {
        Subject::Grisaille => super::grisaille::draw(canvas, &place, glass.piece, glass.lead),
        Subject::Cathedral => super::cathedral::draw(canvas, &place, glass),
        _ => floral(canvas, &place, glass),
    };
    // (a cathedral's slivers are made stone after it is cut, by its own rule: see `cathedral::stone_slivers`)
    if subject != Subject::Cathedral {
        despeck(w, h, &mut drawn);
    }
    // the border: its own pieces, whatever the picture under it, in two colours in turn and a third at a box's corners
    // (none round a cathedral rose: its rim of roundels is its border, as a real rose has no band of glass round it)
    let border = if subject == Subject::Cathedral { 0 } else { glass.border };
    let first = drawn.groups.len();
    drawn.groups.extend([Group { apart: vec![first + 1], ..Group::default() }, Group { apart: vec![first], ..Group::default() }, Group { apart: vec![first, first + 1], prefer: Some(palette::YELLOWS), ..Group::default() }]);
    if border > 0 {
        let edge = from_edge(canvas);
        for i in (0..w * h).filter(|&i| canvas.inside[i] && edge[i] as i32 <= border) {
            let (k, which) = bordered(canvas, &place, i % w, i / w, border, glass.piece.max(LEAST_PIECE) as f64);
            drawn.group[i] = (first + which) as u32;
            drawn.piece[i] = k;
        }
    }
    for &g in drawn.group.iter().filter(|g| **g != OUTSIDE && **g != STONE) {
        drawn.groups[g as usize].area += 1.0;
    }
    let period = if subject == Subject::Grisaille { Period::Grisaille } else { glass.period };
    // (a cathedral rose in a rose's shares of the period, deep blue and violet first: see `palette::rose_shares`)
    let colours = palette::colour_groups_in(&drawn.groups, if subject == Subject::Cathedral { palette::rose_shares(period) } else { palette::shares(period) }, seed);
    // the cut, each cell's piece key with its group in the top 12 bits
    if drawn.cells.iter().any(|c| c.part != OUTSIDE && c.along == DVec2::ZERO) {
        let edges = cut::along_edges(w, h, &drawn.group);
        for (cell, along) in drawn.cells.iter_mut().zip(edges) {
            if cell.along == DVec2::ZERO {
                cell.along = along;
            }
        }
    }
    let wide = cut::across(glass.piece);
    let cut_keys = cut::cut(&drawn.cells, wide, seed);
    const LOW: u64 = (1 << 52) - 1;
    let mut key: Vec<u64> = (0..w * h)
        .map(|i| match drawn.group[i] {
            OUTSIDE => u64::MAX,
            STONE => (0xfff << 52) | 1,
            g if drawn.piece[i] != u64::MAX => (g as u64) << 52 | 1 << 51 | (drawn.piece[i] & ((1 << 51) - 1)),
            g => (g as u64) << 52 | (cut_keys[i] & LOW),
        })
        .collect();
    // (a cathedral's pieces are drawn whole by its tracery, none under 3 across, and joining one to its neighbour by the raster would break its symmetry)
    if subject != Subject::Cathedral {
        cut::join_slivers(w, h, &mut key, &drawn.group, (wide * wide / 3.0) as usize);
    }
    let keys: Vec<Option<u64>> = key.iter().map(|k| (*k != u64::MAX).then_some(*k)).collect();
    // Each part's hue (see `super::hue`): a Floral picture's its group's,
    // which a period recolours as `palette::colour_groups` colours it here;
    // a Grisaille's fixed, in grisaille's colours whatever the period; and a
    // Cathedral's not said, since the glass under its lead's own layer is
    // laid part to part, and a period that makes two parts beside each
    // other one colour joins their bricks.
    use super::hue::Hue;
    let colour = |k: u64| if k >> 52 == 0xfff { 0 } else { colours[(k >> 52) as usize] };
    let mut picture = match subject {
        Subject::Floral => {
            let mut picture = Picture::hued(w, h, &keys, |k| if k >> 52 == 0xfff { Hue::Fixed } else { Hue::Group { seed, g: (k >> 52) as u32 } }, |hue| if let Hue::Group { g, .. } = hue { colours[g as usize] } else { 0 });
            picture.groups = Some((seed, drawn.groups.clone()));
            picture
        }
        Subject::Grisaille => {
            let mut picture = Picture::of(w, h, &keys, colour);
            picture.hue = vec![Hue::Fixed; picture.colour.len()];
            picture
        }
        _ => Picture::of(w, h, &keys, colour),
    };
    picture.ridge = drawn.ridge.take();
    if picture.ridge.is_some() {
        picture.behind = drawn.behind.iter().map(|&g| if g == OUTSIDE || g == STONE { 0 } else { colours[g as usize] }).collect();
    }
    if subject == Subject::Cathedral {
        super::cathedral::stone_slivers(&mut picture);
    }
    picture
}

/// Join every patch of one colour group of fewer than three cells, where
/// an edge drawn by rule passes between cells, to the group round it that
/// most of its neighbours are in, taking a neighbour's piece: a patch of
/// one or two cells is lead and nothing else.
fn despeck(w: usize, h: usize, drawn: &mut Drawn) {
    let keys: Vec<Option<u64>> = drawn.group.iter().map(|g| (*g != OUTSIDE).then_some(*g as u64)).collect();
    let patches = Picture::of(w, h, &keys, |_| 1);
    let mut size = vec![0u32; patches.colour.len()];
    for &p in patches.piece.iter().filter(|p| **p != OUTSIDE) {
        size[p as usize] += 1;
    }
    for i in 0..w * h {
        let p = patches.piece[i];
        if p == OUTSIDE || size[p as usize] >= 3 {
            continue;
        }
        let (x, y) = (i % w, i / w);
        let round: Vec<usize> = [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)].into_iter().filter(|(nx, ny)| *nx < w && *ny < h).map(|(nx, ny)| nx + w * ny).filter(|&n| patches.piece[n] != OUTSIDE && size[patches.piece[n] as usize] >= 3).collect();
        if let Some(&most) = round.iter().max_by_key(|&&n| (round.iter().filter(|&&o| drawn.group[o] == drawn.group[n]).count(), std::cmp::Reverse(n))) {
            drawn.group[i] = drawn.group[most];
            drawn.cells[i] = drawn.cells[most];
            drawn.piece[i] = drawn.piece[most];
        }
    }
}

/// Which piece of the border a cell is in (its key, under 2 to the 51),
/// and which of the border's three groups: 0 and 1 in turn, 2 a box's
/// corners. On a box's face the border is square: a square in each corner
/// and the bands between cut into pieces of about `piece`. On any other
/// outline it is cut by the angle about the middle, as a rose window's
/// outer ring is, counted from straight down both ways so that it is its
/// own mirror image.
pub(super) fn bordered(canvas: &Canvas, place: &Place, x: usize, y: usize, border: i32, piece: f64) -> (u64, usize) {
    if canvas.outline == Outline::Square {
        let Some((lo, hi)) = canvas.bounds() else { return (0, 2) };
        let b = border.max(1) as usize;
        let near = |v: usize, lo: usize, hi: usize| v < lo + b || v + b >= hi;
        let (side_x, side_y) = (near(x, lo[0], hi[0]), near(y, lo[1], hi[1]));
        if side_x && side_y {
            return ((x >= (lo[0] + hi[0]) / 2) as u64 | ((y >= (lo[1] + hi[1]) / 2) as u64) << 1, 2);
        }
        // (along the band: pieces counted out from its middle, so the band is its own mirror image)
        let (along, mid, side) = if side_y { (x as f64 + 0.5, (lo[0] + hi[0]) as f64 / 2.0, 4 + (y >= (lo[1] + hi[1]) / 2) as u64) } else { (y as f64 + 0.5, (lo[1] + hi[1]) as f64 / 2.0, 6 + (x >= (lo[0] + hi[0]) / 2) as u64) };
        let n = ((along - mid) / piece + 0.5).floor();
        return (side << 32 | (n as i64 + 1024) as u64, (n.abs() as u64 % 2) as usize);
    }
    let p = place.at(x, y) - DVec2::new(0.0, place.tall / 2.0);
    let round = std::f64::consts::PI * place.half * (1.0 + place.tall / 2.0);
    let n = ((round / piece).round() as u64).max(8) / 2 * 2;
    // (0 straight down, rising to n / 2 straight up, on each side alike)
    let from_down = (-p.y).atan2(p.x.abs()).abs();
    let k = ((from_down / std::f64::consts::PI) * (n / 2) as f64).floor().min((n / 2 - 1) as f64) as u64;
    ((k << 1) | (p.x >= 0.0) as u64, (k % 2) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disc(r: usize) -> Canvas {
        let w = 2 * r;
        let inside = (0..w * w).map(|i| { let (x, y) = ((i % w) as f64 + 0.5 - r as f64, (i / w) as f64 + 0.5 - r as f64); x * x + y * y < (r * r) as f64 }).collect();
        Canvas { w, h: w, inside, outline: Outline::Round, size: w as i32 + 4, orders: 1 }
    }

    /// Lead round every piece: no two cells of glass side by side are of
    /// two pieces, at every lead width, for every subject; and at a width
    /// of 1 the lead is a fifth of the face or less, so the picture shows.
    #[test]
    fn no_two_pieces_meet_without_lead() {
        for subject in PICTURES {
            for width in LEAST_LEAD..=MOST_LEAD {
                let canvas = disc(40);
                let picture = paint(subject, &canvas, &super::super::Glass { piece: 8, border: 2, ..super::super::Glass::DEFAULT }, 3);
                let lead = picture.lead(width);
                let (w, h) = (picture.w, picture.h);
                for y in 0..h {
                    for x in 0..w {
                        let i = x + w * y;
                        if picture.piece[i] == OUTSIDE || lead[i] {
                            continue;
                        }
                        for n in [i + 1, i + w].into_iter().filter(|&n| n < w * h && (n % w != 0 || n == i + w)) {
                            assert!(picture.piece[n] == OUTSIDE || lead[n] || picture.piece[n] == picture.piece[i], "{subject:?} lead {width}: pieces meet at {x},{y}");
                        }
                    }
                }
                let inside = canvas.inside.iter().filter(|v| **v).count();
                let stone = (0..picture.piece.len()).filter(|&i| picture.piece[i] != OUTSIDE && picture.colour[picture.piece[i] as usize] == 0).count();
                let leaded = lead.iter().filter(|v| **v).count() - stone;
                if width == 1 {
                    // (no more lead than the heaviest of six church windows measured, 41% of the window, the lightest 24%; and a rose no darker with its stone than the report's measured roses, 0.48 to 0.73, its recipe 0.55)
                    assert!(leaded * 100 <= inside * 42, "{subject:?}: {leaded} of {inside} cells are lead");
                    assert!((leaded + stone) * 100 <= inside * 65, "{subject:?}: {leaded} lead and {stone} stone of {inside}");
                }
            }
        }
    }

    /// Stripes never put one colour on two neighbouring stripes, use every
    /// colour of the set once there are as many stripes as colours, and,
    /// with three colours or more, repeat with no period (the user,
    /// 2026-11-19: "a non-repeating sequence"); another seed is another
    /// order.
    #[test]
    fn stripes_use_every_colour_in_no_fixed_order() {
        for colours in LEAST_COLOURS..=MOST_COLOURS {
            for seed in 1..6u64 {
                let order: Vec<u8> = (-40..200).map(|k| stripe_colour(seed, k, colours)).collect();
                assert!(order.windows(2).all(|w| w[0] != w[1]), "{colours} colours, seed {seed}: two stripes alike side by side: {order:?}");
                assert!(order.iter().all(|c| (1..=colours as u8).contains(c)));
                for start in [0, 40, 77] {
                    let seen: std::collections::HashSet<u8> = order[start..start + 2 * colours as usize].iter().copied().collect();
                    assert_eq!(seen.len(), colours as usize, "{colours} colours, seed {seed}: not every colour in {} stripes", 2 * colours);
                }
                if colours >= 3 {
                    for period in 1..=3 * colours as usize {
                        assert!((0..order.len() - period).any(|k| order[k] != order[k + period]), "{colours} colours, seed {seed}: the stripes repeat every {period}");
                    }
                }
            }
            let orders: std::collections::HashSet<Vec<u8>> = (1..6u64).map(|seed| (0..24).map(|k| stripe_colour(seed, k, colours)).collect()).collect();
            assert!(orders.len() > 1, "{colours} colours: every seed the same order");
        }
    }

    /// Each subject draws several colours, and another seed another picture.
    #[test]
    fn each_subject_is_drawn_in_several_colours_and_the_seed_changes_it() {
        let canvas = disc(40);
        for subject in PICTURES {
            let glass = super::super::Glass { piece: 8, border: 0, ..super::super::Glass::DEFAULT };
            let a = paint(subject, &canvas, &glass, 1);
            let colours: std::collections::HashSet<u8> = a.colour.iter().copied().filter(|c| *c != 0).collect();
            // (grisaille is white with a little colour: white, yellow and red at the least)
            assert!(colours.len() >= if subject == Subject::Grisaille { 3 } else { 4 }, "{subject:?}: {colours:?}");
            let differs = (2..8).any(|seed| { let b = paint(subject, &canvas, &glass, seed); b.piece != a.piece || b.colour != a.colour });
            assert!(differs, "{subject:?}: every seed draws the same");
        }
    }

    /// In a tall window the Floral stem runs up into the rose's head, with
    /// no ground between them, at every border (the user, 2026-11-23: "the
    /// head is separated by a gap from the stem").
    #[test]
    fn a_floral_stem_meets_its_head() {
        let (w, h) = (40usize, 110usize);
        let (r, spring) = (w as f64 / 2.0, (h - w / 2) as f64);
        let inside = (0..w * h).map(|i| { let (x, y) = ((i % w) as f64 + 0.5 - r, (i / w) as f64 + 0.5); y < spring || x * x + (y - spring).powi(2) < r * r }).collect();
        let canvas = Canvas { w, h, inside, outline: Outline::Arched, size: w as i32 + 4, orders: 1 };
        let place = Place::of(&canvas).unwrap();
        for border in [0, 2, 4] {
            let drawn = floral(&canvas, &place, &super::super::Glass { kind: Kind::Stained, border, ..super::super::Glass::DEFAULT });
            // (the groups: the rose's parts, then the ground, the stem, the leaves and the corner flowers)
            let ground = (drawn.groups.len() - 4) as u32;
            let x = w / 2;
            let top = (0..h).filter(|&y| drawn.group[x + w * y] == ground + 1).max().unwrap();
            let above = drawn.group[x + w * (top + 1)];
            assert!(above != ground, "border {border}: ground above the stem's top at {top}");
        }
    }
}
