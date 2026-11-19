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

/// What a stained face shows.
///
/// A Figure and a Landscape were drawn as well, and taken out at the user's
/// request (2026-11-19): the figure was "too simple and doesn't look right
/// on a round window", and the landscape "too simple, and inconsistent
/// with real life stained glass depictions in churches, cathedrals".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    /// Chosen by the seed among those the face can show (see
    /// `glass::subject_for`): the rose or coloured pieces on a face with
    /// room for a picture, and pieces anywhere else. No fallback is said
    /// for it, since nothing in particular was asked for, and the panel
    /// names the one chosen.
    Any,
    /// Coloured pieces in a pattern of lead: rings and spokes in a round
    /// window, square quarries on a box, long pieces along a curve.
    Geometric,
    /// A rose window: a flower of petals about a gold middle; in a tall
    /// window the flower at the head and its stem and leaves below.
    Floral,
}

/// The save words of the subjects, in the panel's order: Any first, the
/// rest alphabetical.
pub const SUBJECTS: [(Subject, &str); 3] = [(Subject::Any, "any"), (Subject::Floral, "floral"), (Subject::Geometric, "geometric")];

/// The subjects that are pictures, drawn on a face large enough for one.
pub const PICTURES: [Subject; 1] = [Subject::Floral];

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
}

impl Canvas {
    /// How many cells across the canvas is in its shorter direction: the
    /// shorter side of the box of the cells inside it.
    pub fn across(&self) -> i32 {
        let Some((lo, hi)) = self.bounds() else { return 0 };
        (hi[0] - lo[0]).min(hi[1] - lo[1]) as i32
    }

    /// The box of the cells inside, low corner and high (exclusive).
    fn bounds(&self) -> Option<([usize; 2], [usize; 2])> {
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
pub struct Picture {
    pub w: usize,
    pub h: usize,
    pub piece: Vec<u32>,
    pub colour: Vec<u8>,
}

impl Picture {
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
        Picture { w, h, piece, colour }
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
                let differs = |nx: isize, ny: isize| nx >= 0 && ny >= 0 && nx < w && ny < h && { let q = self.piece[(nx + w * ny) as usize]; q != OUTSIDE && q != p };
                lead[i] = (-low..=high).filter(|d| *d != 0).any(|d| differs(x + d, y) || differs(x, y + d));
            }
        }
        lead
    }
}

/// How far each cell of a canvas is from its edge, side to side: 1 for a
/// cell beside a cell outside it or beside the canvas's own edge, and
/// `u32::MAX` outside. One pass outward from the edge, as a flood is.
fn from_edge(canvas: &Canvas) -> Vec<u32> {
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
struct Place {
    centre: f64,
    bottom: f64,
    half: f64,
    tall: f64,
}

impl Place {
    fn of(canvas: &Canvas) -> Option<Place> {
        let (lo, hi) = canvas.bounds()?;
        let half = ((hi[0] - lo[0]) as f64 / 2.0).max(1.0);
        Some(Place { centre: (lo[0] + hi[0]) as f64 / 2.0, bottom: lo[1] as f64, half, tall: (hi[1] - lo[1]) as f64 / half })
    }

    /// The middle of cell `(x, y)` in the picture's units.
    fn at(&self, x: usize, y: usize) -> DVec2 {
        DVec2::new((x as f64 + 0.5 - self.centre) / self.half, (y as f64 + 0.5 - self.bottom) / self.half)
    }
}

/// The choices the seed makes for a picture, so that Another gives another
/// rose.
struct Choices {
    seed: u64,
}

impl Choices {
    /// One of `n`, for the choice named `what`.
    fn one(&self, what: u64, n: u64) -> u64 {
        mix(self.seed, what) % n
    }
}

/// A rose window's flower about `(0, cy)` of radius `r`, or `None` outside
/// it. Measured from straight up, so the flower is its own mirror image
/// left to right.
///
/// Laid out as a real rose window is divided. Measured by program on two
/// photographed rose windows (2026-11-19), the lead runs all the way round
/// at about a quarter and a half of the radius, and its pattern round the
/// window grows finer outward: 6 then 8 then 24 about one, 4 then 8 then 16
/// about the other. And most of a church window's glass is clear or pale
/// (see [`CHURCH_SHARES`]). So the flower is a blue boss in a gold middle
/// to a quarter of the radius; a ring of petals out to a half, on clear
/// glass; a second ring of petals between them out to 0.84, on clear glass
/// again; and outside that a band of medallions three to a petal, the
/// finest division, alternately ruby and gold on deep blue. The first rose
/// had a coloured ground and a green wreath, and read as a flower on a
/// plate more than as a window.
///
/// The seed chooses 4, 6 or 8 petals, of those that leave a petal at least
/// 6 cells across half way out (`cells` is the flower's radius in cells):
/// narrower, a petal is a strip of lead with a cell of glass in it. Twelve,
/// once offered, is in neither window measured.
fn rose(p: DVec2, cy: f64, r: f64, cells: f64, c: &Choices) -> Option<u8> {
    let d = (p - DVec2::new(0.0, cy)) / r;
    let at = d.length();
    if at > 1.0 {
        return None;
    }
    let fits: Vec<f64> = [4.0, 6.0, 8.0].into_iter().filter(|n| std::f64::consts::PI * cells * 0.55 / n >= 6.0).collect();
    let petals = if fits.is_empty() { 4.0 } else { fits[c.one(1, fits.len() as u64) as usize] };
    let angle = d.x.atan2(d.y);
    let (petal, second) = [(RUBY, BLUE), (BLUE, RUBY), (BLUE, GOLD), (RUBY, VIOLET)][c.one(2, 4) as usize];
    // (the medallions: three to a petal where a medallion is still 4 cells round, as few as one to a petal on a small window)
    let band = [3.0, 2.0, 1.0].into_iter().find(|k| std::f64::consts::TAU * 0.92 * cells / (k * petals) >= 4.0).unwrap_or(1.0) * petals;
    Some(if at < 0.09 && cells * 0.09 >= 1.5 {
        BLUE
    } else if at < 0.25 {
        GOLD
    } else if at < 0.5 {
        if at < 0.25 + 0.27 * (petals * angle / 2.0).cos().abs().sqrt() { petal } else { PALE }
    } else if at < 0.84 {
        if at < 0.42 + 0.4 * (petals * angle / 2.0).sin().abs().sqrt() { second } else { PALE }
    } else if at < 0.88 {
        DEEP
    } else {
        // (a medallion in each of `band` sectors, round about the middle of the band)
        let sector = std::f64::consts::TAU / band;
        let k = ((angle + std::f64::consts::PI) / sector).floor();
        let middle = -std::f64::consts::PI + (k + 0.5) * sector;
        let centre = DVec2::new(middle.sin(), middle.cos()) * 0.94;
        if (d - centre).length() < (0.94 * sector * 0.32).max(0.055_f64) {
            if (k as i64).rem_euclid(2) == 0 { RUBY } else { GOLD }
        } else {
            DEEP
        }
    })
}

/// The Floral subject: a rose window (see [`rose`]) at the middle of a
/// face, or at the head of a tall one with its stem and leaves below, on a
/// ground of deep blue or blue.
fn floral(p: DVec2, place: &Place, outline: Outline, c: &Choices) -> u8 {
    let tall = outline != Outline::Round && place.tall > 2.2;
    let (cy, r) = if tall { (place.tall - 1.0, 0.92) } else { (place.tall / 2.0, (place.tall / 2.0).min(1.0) * 0.96) };
    if let Some(colour) = rose(p, cy, r, r * place.half, c) {
        return colour;
    }
    let ground = if c.one(2, 4) % 2 == 0 { DEEP } else { BLUE };
    if tall && p.y < cy - r {
        // a stem up the middle, with leaves on alternate sides, each a narrow ellipse tilted up
        if p.x.abs() < 0.08 {
            return EMERALD;
        }
        let step = 0.7;
        let k = (p.y / step).floor();
        let side = if k as i64 % 2 == 0 { 1.0 } else { -1.0 };
        let base = DVec2::new(side * 0.36, k * step + step / 2.0);
        let q = p - base;
        let (u, v) = ((q.x * 0.8 + q.y * 0.6 * side) / 0.3, (q.y * 0.8 - q.x * 0.6 * side) / 0.12);
        if u * u + v * v < 1.0 {
            return LEAF;
        }
    }
    // (on a square face, a small flower in each corner of the field)
    if outline == Outline::Square {
        let corner = DVec2::new(0.78, place.tall - 0.22);
        let q = DVec2::new(p.x.abs(), if p.y > place.tall / 2.0 { p.y } else { place.tall - p.y });
        if (q - corner).length() < 0.13 {
            return GOLD;
        }
    }
    ground
}

/// A picture of `subject` on `canvas`, from `seed`: its parts drawn by
/// rule, any speck of fewer than three cells joined to the part round it,
/// a border `border` cells wide round it cut into pieces, and every part
/// larger than two pieces of `piece` cut into pieces of about that size,
/// since glass comes in sheets of a limited size and a wide sky in one
/// piece is a pane and not stained glass.
///
/// The one picture is Floral; the caller asks for a picture only of
/// [`PICTURES`].
pub fn paint(subject: Subject, canvas: &Canvas, seed: u64, piece: i32, border: i32) -> Picture {
    let (w, h) = (canvas.w, canvas.h);
    let Some(place) = Place::of(canvas) else { return Picture::of(w, h, &vec![None; w * h], |_| 0) };
    let c = Choices { seed };
    let mut part = vec![0u8; w * h];
    for i in (0..w * h).filter(|&i| canvas.inside[i]) {
        let p = place.at(i % w, i / w);
        let _ = subject;
        part[i] = floral(p, &place, canvas.outline, &c);
    }
    // (specks: a patch of one or two cells, where an edge drawn by rule passes between cells, is lead and nothing else)
    let key: Vec<Option<u64>> = (0..w * h).map(|i| canvas.inside[i].then_some(part[i] as u64)).collect();
    let rough = Picture::of(w, h, &key, |k| k as u8);
    let mut size = vec![0u32; rough.colour.len()];
    for &p in rough.piece.iter().filter(|p| **p != OUTSIDE) {
        size[p as usize] += 1;
    }
    for i in 0..w * h {
        let p = rough.piece[i];
        if p == OUTSIDE || size[p as usize] >= 3 {
            continue;
        }
        let (x, y) = (i % w, i / w);
        let round: Vec<u8> = [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)].into_iter().filter(|(nx, ny)| *nx < w && *ny < h).map(|(nx, ny)| nx + w * ny).filter(|&n| rough.piece[n] != OUTSIDE && size[rough.piece[n] as usize] >= 3).map(|n| part[n]).collect();
        if let Some(most) = round.iter().copied().max_by_key(|c| round.iter().filter(|o| *o == c).count()) {
            part[i] = most;
        }
    }
    // the parts as they are now, to measure each and cut the large ones
    let key: Vec<Option<u64>> = (0..w * h).map(|i| canvas.inside[i].then_some(part[i] as u64)).collect();
    let parts = Picture::of(w, h, &key, |k| k as u8);
    let mut size = vec![0u32; parts.colour.len()];
    for &p in parts.piece.iter().filter(|p| **p != OUTSIDE) {
        size[p as usize] += 1;
    }
    let edge = from_edge(canvas);
    let piece = piece.max(LEAST_PIECE) as f64;
    let large = (3.0 * piece * piece) as u32;
    let mut keys = vec![None; w * h];
    for i in (0..w * h).filter(|&i| canvas.inside[i]) {
        let (x, y) = (i % w, i / w);
        let colour = part[i] as u64;
        keys[i] = Some(if (edge[i] as i32) <= border {
            // the border: its own pieces, whatever the picture under it
            let (k, colour) = bordered(canvas, &place, x, y, border, piece);
            1 << 62 | (colour as u64) << 48 | k
        } else if size[parts.piece[i] as usize] > large {
            colour << 48 | (parts.piece[i] as u64) << 24 | cut(canvas.outline, &place, x, y, piece, seed)
        } else {
            colour << 48 | (parts.piece[i] as u64) << 24
        });
    }
    Picture::of(w, h, &keys, |k| (k >> 48 & 0xff) as u8)
}

/// Which piece of the border a cell is in, and its colour. On a box's face
/// the border is square: a gold square in each corner and the bands
/// between cut into pieces of about `piece`, ruby and blue in turn. On any
/// other outline it is cut by the angle about the middle, as a rose
/// window's outer ring is, counted from straight down both ways so that it
/// is its own mirror image.
fn bordered(canvas: &Canvas, place: &Place, x: usize, y: usize, border: i32, piece: f64) -> (u64, u8) {
    let alternate = |n: u64| if n % 2 == 0 { RUBY } else { BLUE };
    if canvas.outline == Outline::Square {
        let Some((lo, hi)) = canvas.bounds() else { return (0, GOLD) };
        let b = border.max(1) as usize;
        let near = |v: usize, lo: usize, hi: usize| v < lo + b || v + b >= hi;
        let (side_x, side_y) = (near(x, lo[0], hi[0]), near(y, lo[1], hi[1]));
        if side_x && side_y {
            return ((x >= (lo[0] + hi[0]) / 2) as u64 | ((y >= (lo[1] + hi[1]) / 2) as u64) << 1, GOLD);
        }
        // (along the band: pieces counted out from its middle, so the band is its own mirror image)
        let (along, mid, side) = if side_y { (x as f64 + 0.5, (lo[0] + hi[0]) as f64 / 2.0, 4 + (y >= (lo[1] + hi[1]) / 2) as u64) } else { (y as f64 + 0.5, (lo[1] + hi[1]) as f64 / 2.0, 6 + (x >= (lo[0] + hi[0]) / 2) as u64) };
        let n = ((along - mid) / piece + 0.5).floor();
        return (side << 32 | (n as i64 + 1024) as u64, alternate(n.abs() as u64));
    }
    let p = place.at(x, y) - DVec2::new(0.0, place.tall / 2.0);
    let round = std::f64::consts::PI * place.half * (1.0 + place.tall / 2.0);
    let n = ((round / piece).round() as u64).max(8) / 2 * 2;
    // (0 straight down, rising to n / 2 straight up, on each side alike)
    let from_down = (-p.y).atan2(p.x.abs()).abs();
    let k = ((from_down / std::f64::consts::PI) * (n / 2) as f64).floor().min((n / 2 - 1) as f64) as u64;
    ((k << 1) | (p.x >= 0.0) as u64, alternate(k))
}

/// Which piece of a large part a cell is in, about `piece` across: on a
/// box's face a square grid about the middle, as quarries are; in a round
/// window rings about the middle cut into pieces round each, as a rose
/// window's glass is cut, so that the cuts follow its curve; on any other a
/// division about scattered points (a Voronoi division, as the stepping
/// stones divide the ground), since there square pieces meet a curved edge
/// at slivers.
fn cut(outline: Outline, place: &Place, x: usize, y: usize, piece: f64, seed: u64) -> u64 {
    let p = DVec2::new(x as f64 + 0.5 - place.centre, y as f64 + 0.5 - place.bottom);
    if outline == Outline::Round {
        let q = p - DVec2::new(0.0, place.tall * place.half / 2.0);
        let ring = (q.length() / piece).floor();
        let round = (std::f64::consts::TAU * (ring + 0.5) * piece / piece).round().max(1.0);
        let k = ((q.y.atan2(q.x) / std::f64::consts::TAU + 0.5) * round).floor();
        return (ring as u64) << 24 | k as u64;
    }
    let cell = (p / piece + 0.5).floor();
    let key = |c: DVec2| ((c.x as i64 + 2048) as u64) << 12 | (c.y as i64 + 2048) as u64 & 0xfff;
    if outline == Outline::Square {
        return key(cell);
    }
    let point = |c: DVec2| {
        let k = key(c);
        c * piece + (DVec2::new((mix(seed, k) >> 11) as f64, (mix(seed ^ 1, k) >> 11) as f64) / (1u64 << 53) as f64 - 0.5) * piece * 0.8
    };
    let mut best = (f64::INFINITY, 0);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let c = cell + DVec2::new(dx as f64, dy as f64);
            let d = (point(c) - p).length_squared();
            if d < best.0 {
                best = (d, key(c));
            }
        }
    }
    best.1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disc(r: usize) -> Canvas {
        let w = 2 * r;
        let inside = (0..w * w).map(|i| { let (x, y) = ((i % w) as f64 + 0.5 - r as f64, (i / w) as f64 + 0.5 - r as f64); x * x + y * y < (r * r) as f64 }).collect();
        Canvas { w, h: w, inside, outline: Outline::Round }
    }

    /// Lead round every piece: no two cells of glass side by side are of
    /// two pieces, at every lead width, for every subject; and at a width
    /// of 1 the lead is a fifth of the face or less, so the picture shows.
    #[test]
    fn no_two_pieces_meet_without_lead() {
        for subject in PICTURES {
            for width in LEAST_LEAD..=MOST_LEAD {
                let canvas = disc(20);
                let picture = paint(subject, &canvas, 3, 8, 2);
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
                let leaded = lead.iter().filter(|v| **v).count();
                if width == 1 {
                    // (no more lead than the heaviest of six church windows measured, 41% of the window; the lightest was 24%)
                    assert!(leaded * 100 <= inside * 42, "{subject:?}: {leaded} of {inside} cells are lead");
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
        let canvas = disc(20);
        for subject in PICTURES {
            let a = paint(subject, &canvas, 1, 8, 0);
            let colours: std::collections::HashSet<u8> = a.colour.iter().copied().collect();
            assert!(colours.len() >= 4, "{subject:?}: {colours:?}");
            let differs = (2..8).any(|seed| paint(subject, &canvas, seed, 8, 0).piece != a.piece || paint(subject, &canvas, seed, 8, 0).colour != a.colour);
            assert!(differs, "{subject:?}: every seed draws the same");
        }
    }
}
