//! The tile patterns drawn by rule: a tile from the colour at any place,
//! bricks and cobblestone ([`Masonry`]), planks, and [`drawn`], which
//! picks the rule of a style (moved out of `pattern.rs` by concern, 2026-11-20).

use super::*;

/// The tile at a place, from the colour at any place: the colour is taken
/// at four places in the tile, one in each of the quarters its two
/// diagonals cut it into. Where all four are one colour the tile is that
/// colour. Where the two quarters on one side of a diagonal are one
/// colour and the two on the other side another, the tile is cut along
/// that diagonal. Any other tile takes the colour at its middle.
///
/// So an edge between two colours that runs along the grid or on its
/// diagonals is drawn exactly, and one at any other angle as the nearest
/// run of whole and cut tiles.
pub(super) fn tile_at(colour: &impl Fn(f64, f64) -> u8, x: f64, y: f64) -> Tile {
    // the quarters towards the tile's top, right, bottom and left sides
    let [top, right, bottom, left] = [(0.5, 1.0 / 6.0), (5.0 / 6.0, 0.5), (0.5, 5.0 / 6.0), (1.0 / 6.0, 0.5)].map(|(dx, dy)| colour(x + dx, y + dy));
    if top == left && bottom == right && top != bottom {
        [top, ON_CUT, ON_CUT, bottom] // cut from bottom left to top right
    } else if top == right && bottom == left && top != bottom {
        [ON_CUT, top, bottom, ON_CUT] // cut from top left to bottom right
    } else if top == right && right == bottom && bottom == left {
        [top; 4]
    } else {
        [colour(x + 0.5, y + 0.5); 4]
    }
}

/// Masonry: a wall or a floor of bricks, or of cobblestones.
///
/// ## Two patterns
///
/// Bricks are rectangles in courses. Cobbles are stones of any shape,
/// each the ground nearer its own point than any other's, as a stepping
/// stone is (see the top of this file).
/// <https://en.wikipedia.org/wiki/Voronoi_diagram>
///
/// For a while the two were one pattern with one setting between them,
/// which moved the bricks' points about and bent the measure of nearness
/// from one that makes rectangles to the plain distance. Halfway along,
/// it gave neither: bricks with corners sheared off at a slant, whose
/// sides were at no angle a brick is cut at. The two are different
/// things to want, with different colours, and each is drawn its own way.
///
/// ## Uneven, two ways
///
/// A brick's course is as deep as the rest and its ends are a brick's
/// length apart, unless told otherwise. Uneven along moves every joint
/// between two bricks by an amount of its own, so that the bricks of a
/// course differ in length. Uneven across does the same to the line
/// between two courses, so that the courses differ in depth. Every line
/// stays on the grid and every brick stays a rectangle. For cobbles the
/// two say how far each stone's point is moved from its place in a grid
/// of points, along and across: at nothing both ways the stones are all
/// alike.
///
/// ## Mortar
///
/// How far inside its own outline a place is, is known for either kind:
/// for a brick, how far it is from the nearest of its four sides; for a
/// cobble, from the nearest of the lines halfway between its point and
/// its neighbours'. Within half a tile of the outline is mortar, if
/// there is to be any, which is the ground, 0. Every piece has a number
/// from 1 for whoever paints it to give a shade to (see [`colour_of`]).
/// Bricks' numbers go odd and even by turns along a course, so that two
/// side by side differ even with no mortar between them.
///
/// ## A brick's bevel
///
/// The same distance is used as a height for a bevel, which bricks may
/// have and cobbles may not. The top cell of a bevelled brick is not laid
/// full: at its outline the brick stands a cell short, and a cell in from
/// the outline it is whole, so that its top slopes down to its edge all
/// round (see `lay_tiles`, which lays the sloped bricks). A brick's sides
/// are on the grid, so that is one long sloped brick to each side and a
/// hipped one at each corner, exactly. The mortar lies at the foot of
/// the slope.
///
/// The bevel was once as many cells deep as asked, cobbles had it too,
/// and each piece could stand a cell or more short of the wall's face.
/// The player found all three ugly. A cobble's sides are at any angle,
/// and bricks cut at half a right angle made a heap of odd cells of its
/// slope. Deeper bevels and uneven heights read as clutter at a
/// microbrick to a tile. What is left is the one case that comes out
/// clean: a brick, one cell, on or off.
pub(super) struct Masonry {
    pub(super) cobbles: bool,
    /// how many tiles a brick is long and a course deep, each with its
    /// mortar; for cobbles, how far apart the points are each way
    pub(super) long: f64,
    pub(super) deep: f64,
    /// how many tiles of mortar lie between two pieces: 1 or 0
    pub(super) mortar: f64,
    /// 0 to 1: along and across
    pub(super) uneven: [f64; 2],
    pub(super) stagger: i32,
    pub(super) upright: bool,
    pub(super) seed: u64,
    /// Bricks with either stagger ticked, laid out one at a time over the
    /// floor (see [`Laid`]); `None` for bricks of one length in level
    /// courses, which are drawn by the rule here, and for cobbles.
    pub(super) laid: Option<Laid>,
}

impl Masonry {
    /// The masonry of `settings`, for a floor of `area` tiles across and
    /// down (which bricks laid out by the staggers are laid over).
    pub(super) fn new(settings: &Mosaic, cobbles: bool, area: [usize; 2]) -> Masonry {
        let size = settings.size.clamp(1, 16) as f64;
        let mortar = if settings.mortar { 1.0 } else { 0.0 };
        let (long, deep) = if cobbles { (2.0 * size + 3.0 + mortar, 2.0 * size + 3.0 + mortar) } else { (4.0 * size + mortar, (1.5 * size).round() + mortar) };
        // (bricks are uneven by the two staggers alone: see `Mosaic::uneven`)
        let uneven = if cobbles { settings.uneven.map(|u| u.clamp(0, 100) as f64 / 100.0) } else { [0.0; 2] };
        // The staggers are said of the floor as it is seen, a course's top
        // and bottom (Horizontal) and its sides (Vertical); laid out in the
        // wall's own measures, which upright courses turn over.
        let (across, up) = if settings.upright { (settings.vertical_stagger, settings.horizontal_stagger) } else { (settings.horizontal_stagger, settings.vertical_stagger) };
        let own_area = if settings.upright { [area[1], area[0]] } else { area };
        let laid = (!cobbles && (across || up)).then(|| Laid::new([0, 0], [own_area[0] as i32, own_area[1] as i32], long as i32, deep as i32, mortar as i32, across, up, settings.seed));
        Masonry { cobbles, long, deep, mortar, uneven, stagger: settings.stagger.clamp(0, 100), upright: settings.upright, seed: settings.seed, laid }
    }

    /// A number from 0 to 1 that belongs to a pair of whole numbers.
    pub(super) fn number(&self, a: i64, b: i64, which: u64) -> f64 {
        Numbers(self.seed ^ (a as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (b as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ which.wrapping_mul(0x1656_67B1_9E37_79F9)).unit()
    }

    /// How far a course is moved along. (Every other row of cobbles is
    /// moved by half a stone, so that four never meet at one corner.)
    pub(super) fn moved(&self, row: i64) -> f64 {
        if self.cobbles {
            if row.rem_euclid(2) == 1 { (self.long / 2.0).floor() } else { 0.0 }
        } else {
            (row as f64 * self.long * self.stagger as f64 / 100.0).round()
        }
    }

    /// A place as the wall's own sums have it: turned over for upright
    /// courses, and moved by half a tile where there is mortar, so that
    /// the tile of mortar between two bricks is a whole tile of the grid
    /// and not half of one and half of the next.
    pub(super) fn own(&self, p: DVec2) -> DVec2 {
        let p = if self.upright { DVec2::new(p.y, p.x) } else { p };
        p - DVec2::splat(self.mortar / 2.0)
    }

    /// Where course `row` of bricks begins: its place in even courses,
    /// moved by a whole number of tiles of its own. (By less than half of
    /// what a course has to spare over one tile of brick, so that no
    /// course is squeezed to nothing.)
    pub(super) fn course(&self, row: i64) -> f64 {
        let spare = (self.deep - self.mortar - 1.0).max(0.0);
        row as f64 * self.deep + ((self.number(row, 0, 7) - 0.5) * 0.9 * self.uneven[1] * spare).round()
    }

    /// Where brick `nth` of course `row` begins.
    pub(super) fn joint(&self, row: i64, nth: i64) -> f64 {
        let spare = (self.long - self.mortar - 1.0).max(0.0);
        nth as f64 * self.long - self.moved(row) + ((self.number(row, nth, 1) - 0.5) * 0.9 * self.uneven[0] * spare).round()
    }

    /// The point of a cobble: the middle of its square of the grid, moved
    /// by up to four tenths of the square each way at the most uneven.
    pub(super) fn point(&self, (row, nth): (i64, i64)) -> DVec2 {
        let moved = DVec2::new((self.number(row, nth, 1) - 0.5) * 0.8 * self.uneven[0], (self.number(row, nth, 2) - 0.5) * 0.8 * self.uneven[1]);
        DVec2::new((nth as f64 + 0.5 + moved.x) * self.long - self.moved(row), (row as f64 + 0.5 + moved.y) * self.deep)
    }

    /// The cobbles whose points can be the nearest to a place or have a
    /// side of the nearest one: those of its own row and two either side,
    /// two along each way.
    pub(super) fn near(&self, q: DVec2) -> impl Iterator<Item = (i64, i64)> + '_ {
        let row = (q.y / self.deep).floor() as i64;
        (row - 2..=row + 2).flat_map(move |row| {
            let nth = ((q.x + self.moved(row)) / self.long).floor() as i64;
            (nth - 2..=nth + 2).map(move |nth| (row, nth))
        })
    }

    /// The course of bricks a height is in, the height being the wall's
    /// own (see [`Masonry::own`]): the one whose two lines it is between.
    pub(super) fn course_at(&self, height: f64) -> i64 {
        let about = (height / self.deep).floor() as i64;
        (about - 1..=about + 1).rev().find(|row| self.course(*row) <= height).unwrap_or(about - 2)
    }

    /// The piece a place is part of.
    pub(super) fn piece(&self, p: DVec2) -> (i64, i64) {
        let q = self.own(p);
        if self.cobbles {
            // (of two as near as each other, the first met, so that one place has one answer however it is asked)
            return self.near(q).map(|piece| (q.distance_squared(self.point(piece)), piece)).fold((f64::INFINITY, (0, 0)), |best, next| if next.0 < best.0 - 1e-9 { next } else { best }).1;
        }
        // (a brick laid out by the staggers: its number in the list, as the piece's)
        if let Some(laid) = &self.laid {
            return (laid.piece(q) as i64, 0);
        }
        // the course the place is in, and in it the brick whose two joints it is between
        let row = self.course_at(q.y);
        let about = ((q.x + self.moved(row)) / self.long).floor() as i64;
        let nth = (about - 1..=about + 1).rev().find(|nth| self.joint(row, *nth) <= q.x).unwrap_or(about - 2);
        (row, nth)
    }

    /// How far inside the outline of `piece` a place is, in tiles: nothing
    /// on the outline, below nothing in the mortar and beyond.
    pub(super) fn inside(&self, piece: (i64, i64), p: DVec2) -> f64 {
        let q = self.own(p);
        let from_edge = if self.cobbles {
            // from the nearest of the lines halfway between its point and each neighbour's
            let own = self.point(piece);
            self.near(own).filter(|other| *other != piece).map(|other| {
                let other = self.point(other);
                (q.distance_squared(other) - q.distance_squared(own)) / (2.0 * own.distance(other)).max(1e-9)
            }).fold(f64::INFINITY, f64::min)
        } else if let Some(laid) = &self.laid {
            let [x0, y0, x1, y1] = laid.bricks[piece.0 as usize].map(|v| v as f64);
            (q.x - x0).min(x1 - q.x).min(q.y - y0).min(y1 - q.y)
        } else {
            let (row, nth) = piece;
            (q.x - self.joint(row, nth)).min(self.joint(row, nth + 1) - q.x).min(q.y - self.course(row)).min(self.course(row + 1) - q.y)
        };
        from_edge - self.mortar / 2.0
    }

    /// A piece's number, 1 to 6: for a brick of level courses odd for every
    /// other brick of its course, and for one laid out by the staggers
    /// unlike every brick it touches (see [`Laid`]).
    ///
    /// For a cobble, never that of a cobble beside it. The points are a
    /// grid whose every other row is moved along by half a stone, so
    /// counted in half stones along a row, a point's neighbours are two
    /// either way in its own row and one either way in the rows above and
    /// below; the count taken in threes (0, 1, 2) differs between any two,
    /// which colours the grid in three as a honeycomb is coloured. Each
    /// three is then one of two numbers, by the seed. The numbers were
    /// once the seed's alone, one of seven, so each of a cobble's six or
    /// so neighbours had its number one time in seven, and more than half
    /// of all cobbles touched one of their own number: with no mortar the
    /// two read as one long stone of odd shape.
    /// <https://en.wikipedia.org/wiki/Graph_coloring>
    pub(super) fn shade(&self, (row, nth): (i64, i64)) -> u8 {
        if self.cobbles {
            let along = 2 * nth + (row.rem_euclid(2) == 0) as i64;
            1 + along.rem_euclid(3) as u8 + 3 * (self.number(row, nth, 3) < 0.5) as u8
        } else if let Some(laid) = &self.laid {
            laid.shade(row as usize)
        } else {
            1 + 2 * ((self.number(row, nth, 3) * 3.0) as u8 % 3) + nth.rem_euclid(2) as u8
        }
    }

    /// The colour at a place: its piece's number, or the mortar's, 0.
    pub(super) fn colour(&self, p: DVec2) -> u8 {
        let piece = self.piece(p);
        if self.inside(piece, p) > 1e-9 || self.mortar == 0.0 {
            self.shade(piece)
        } else {
            0
        }
    }
}

/// A floor of boards, as a grid of tiles: boards laid end to end in rows,
/// with the joins of one row falling where they will against the next,
/// as a carpenter lays them. At the usual size, 2, a board is two tiles
/// broad and eight to twenty-four long; other sizes are in proportion.
/// Every board has one of eight numbers, never the number of the board
/// before it in its row, and whoever paints the bricks gives each number
/// a brown (see [`colour_of`]).
///
/// Wave function collapse lays this floor too, from a sample of boards.
/// But a board's length is then whatever the sample's windows allow, a
/// few fixed lengths, and the lengths are the whole look of the thing.
pub(super) fn planks([across, down]: [usize; 2], seed: u64, size: i32) -> Vec<Tile> {
    let broad = size.clamp(1, 16) as usize;
    let mut tiles: Vec<Tile> = vec![[0; 4]; across * down];
    for row in 0..down {
        // (a row of boards' own numbers, the same for every row of tiles it is, and so that one row does not follow from the last)
        let mut numbers = Numbers(seed ^ ((row / broad) as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        let (mut at, mut last) = (0, u8::MAX);
        while at < across {
            // (the first board of a row is the offcut of the row before, of any length)
            let long = if at == 0 { 1 + (numbers.unit() * 12.0 * broad as f64) as usize } else { 4 * broad + (numbers.unit() * (8 * broad + 1) as f64) as usize };
            let mut shade = (numbers.unit() * 8.0) as u8 % 8;
            if shade == last {
                shade = (shade + 1) % 8;
            }
            for tile in &mut tiles[row * across + at..row * across + (at + long).min(across)] {
                *tile = [shade; 4];
            }
            (at, last) = (at + long, shade);
        }
    }
    tiles
}

/// A style drawn by its rule, as a grid of tiles `across` by `down`.
///
/// Every style is a rule that gives a number for any place on the floor:
/// 0 for the ground or the mortar, and 1 to 7 for the parts of the
/// pattern. Three styles have a rule of their own elsewhere and are only
/// handed on from here: boards by [`planks`], and bricks and cobblestone
/// by [`Masonry`], which are set out on the grid's own lines. The rug's
/// rule is [`rug_garden`]. The rest of this function is the medallions,
/// and the setting out that the medallions and the rug share.
///
/// ## Medallions
///
/// Medallions are a dense pattern of outlined lozenges, squares and
/// octagons, ring within ring, whose outlines run into one another where
/// the figures meet, and which is its own mirror image from side to side
/// and from end to end.
///
/// Every figure is a way of measuring how far a place is from the figure:
/// across plus along for a lozenge, the greater of the two for a square,
/// and both limits together for an octagon. The measure is nothing on the
/// figure's outline, below nothing inside it, and grows steadily away from
/// it. One number is worked out for every place: the least of all the
/// figures' measures there. The floor is coloured by that number in bands
/// a tile wide.
///
/// The bands are turned on and off by a short repeating run, so each
/// figure is ringed inside and out by bands of its own shape, and where
/// the bands of two figures meet they join into one outline round both,
/// which is what gives the crowded, interlocked look. It is how a
/// distance function joins two solids into one (see `sdf`), used flat.
///
/// A band that is on takes the number of the figure nearest it, 1 to 4:
/// the figure at the middle of a repeat, the one at its corners, the one
/// at the middle of its sides, and one between. A band that is off is the
/// ground, 0. Whoever paints the bricks shares the numbers out among
/// however many colours there are (see [`colour_of`]): with two colours
/// the whole pattern is one colour on the other, and each colour added
/// picks another figure out.
///
/// ## Why not wave function collapse
///
/// The patterns were asked for under that name, and the first styles used
/// it (see [`Style`]). It was tried for a rug's field and gave a rug its
/// scattered small motifs, which is a plain rug. What makes a rug look
/// like one is a few large figures that govern the whole of it, and wave
/// function collapse knows only what may sit beside what, a few tiles
/// across.
///
/// ## The tiles
///
/// The number is taken at four places in every tile, one in each of the
/// quarters its two diagonals cut it into (see [`tile_at`]). Where all
/// four are one colour the tile is that colour. Where the two quarters on
/// one side of a diagonal are one colour and the two on the other side
/// another, the tile is cut along that diagonal. The medallions' measures
/// change by whole tiles along the grid's lines and its diagonals, so
/// those are the only two cases but for a few tiles where several
/// figures' bands meet, which take the colour at their middle.
///
/// `unbroken` says which tiles are whole tiles of the floor. The
/// medallions and the rug are set out about the middle of the rectangle
/// of tiles that takes them all in, and the tiles outside that rectangle
/// stay plain. The other three styles take no notice of `unbroken`: they
/// fill the whole grid, and [`lay_tiles`] makes plain what is not whole.
///
/// The tiles are drawn on `threads`: a tile's colours are asked of the
/// pattern at its own place and depend on no other tile. (Not the boards
/// of `planks`, which are laid end to end along a row, each from where the
/// last stopped, and take a third of a millisecond for a whole floor.)
pub(super) fn drawn(kind: Drawn, [across, down]: [usize; 2], unbroken: &[bool], settings: &Mosaic, threads: Threads) -> Vec<Tile> {
    let seed = settings.seed;
    match kind {
        Drawn::Planks => return planks([across, down], seed, settings.size),
        Drawn::Bricks | Drawn::Cobbles => {
            let wall = Masonry::new(settings, kind == Drawn::Cobbles, [across, down]);
            return threads.map(across * down, if kind == Drawn::Cobbles { COBBLE_TILES_A_THREAD } else { BRICK_TILES_A_THREAD }, |k| tile_at(&|x, y| wall.colour(DVec2::new(x, y)), (k % across) as f64, (k / across) as f64));
        }
        _ => {}
    }
    let mut tiles: Vec<Tile> = vec![[0; 4]; across * down];
    let whole = |k: usize| unbroken[k];
    let (Some(i0), Some(i1)) = ((0..across).find(|i| (0..down).any(|j| whole(j * across + i))), (0..across).rfind(|i| (0..down).any(|j| whole(j * across + i)))) else { return tiles };
    let (Some(j0), Some(j1)) = ((0..down).find(|j| (0..across).any(|i| whole(j * across + i))), (0..down).rfind(|j| (0..across).any(|i| whole(j * across + i)))) else { return tiles };
    // Half the rectangle, in whole tiles, so that its middle is a corner of
    // the grid: a figure about a corner is made of whole and half tiles,
    // and about the middle of a tile it is not. (A floor an odd number of
    // tiles across has one row left over, which stays plain.)
    let (half_wide, half_deep) = (((i1 + 1 - i0) / 2) as f64, ((j1 + 1 - j0) / 2) as f64);
    if half_wide < 2.0 || half_deep < 2.0 {
        return tiles;
    }
    let middle = (i0 as f64 + half_wide, j0 as f64 + half_deep);
    let (colour, _) = figured(kind, half_wide, half_deep, seed);
    // (the rectangle of whole tiles, row by row; the tiles round it stay plain)
    let (wide, deep) = (2 * half_wide as usize, 2 * half_deep as usize);
    let figured = threads.map(wide * deep, FIGURED_TILES_A_THREAD, |k| tile_at(&colour, (i0 + k % wide) as f64 - middle.0, (j0 + k / wide) as f64 - middle.1));
    for (k, tile) in figured.into_iter().enumerate() {
        tiles[(j0 + k / wide) * across + i0 + k % wide] = tile;
    }
    tiles
}
