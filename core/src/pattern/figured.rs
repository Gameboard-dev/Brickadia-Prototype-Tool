//! The medallions and the rug: figures set out about the middle of a
//! rectangle, each place's number counted in tiles from it
//! (moved out of `pattern.rs` by concern, 2026-11-20).

use super::*;

/// A rug in the Persian manner, as the colour at each place of one
/// quarter of it (so many tiles out from its middle each way; the other
/// three quarters are this one's mirror images).
///
/// ## What is on it
///
/// It is set out as a medallion carpet of Tabriz or Kashan is, each part
/// on a ground of its own colour. From the edge inwards:
///
/// - A guard: a line, a chain of small lozenges, a line. The lozenges are
///   two tiles across, every one four tiles cut on the diagonal, so the
///   chain is exact on the grid and meets itself at a corner.
/// - The main border, on the dark ground: one stem swinging from side to
///   side of it, a flower in every hollow of the stem, on one side and
///   the other by turns, and a small knot wherever the stem crosses the
///   middle.
/// - A second guard, and then the field.
/// - At the middle of the field the medallion: two to four layers one
///   inside the next, each with a ring of pointed lobes and round ones
///   between them, each outlined, each on another ground with a bud in
///   every pointed lobe, and a flower at the heart. A pointed pendant
///   and two lozenges hang from it at each end of the rug's longer way.
/// - In each corner of the field a quarter of such a figure.
/// - Over the rest of the field, scrolls: a stem coiling in to a flower,
///   with leaves along it, each scroll branching from the one it touches
///   and coiling the other way. Small flowers fill what is left.
///
/// ## The features
///
/// A feature here is a tone and not a part, since every part is made of
/// several tones and the same few come back all over the rug, which is
/// what makes it one design: 1 the lines (every outline, guard line and
/// stem), 2 the dark ground (the border's, and by turns the medallion's
/// layers'), 3 the pale one, 4 the petals, 5 leaves, 6 the shaded half
/// of a leaf and the ground of the corners, 7 the hearts of flowers. A
/// flower is three of them, petals, a smaller flower within and a heart;
/// that is all the shading eight flat colours allow. (The first rug gave
/// each part one number, and each part came out one flat colour.)
///
/// ## How a layered figure is drawn
///
/// A layer is the places within a round body, or within one of the
/// lobes that stand out from it. A round lobe is a disc. A pointed lobe
/// is what two equal discs have in common, a little to each side of the
/// lobe's axis: two bows meeting in a point, the shape of a pointed arch
/// (<https://en.wikipedia.org/wiki/Vesica_piscis>). The lobes are all
/// alike, so a place is turned into the one lobe's slice of the figure
/// and asked about once. How far inside the outline the place is gives
/// the outline itself (the first tile in) and a second line further in
/// where there is room, both following every lobe; this is banding a
/// distance function, as [`drawn`] does for the other styles
/// (<https://iquilezles.org/articles/distfunctions2d/>). The first rug's
/// medallion was a rose curve, one wavy outline, and its layers were the
/// same flower smaller: it read as a child's flower. Lobes of two kinds
/// by turns, each layer turned half a lobe from the last, are what a
/// woven medallion has.
///
/// ## How the field is filled
///
/// By the loop of Wong, Zongker and Salesin, "Computer-generated floral
/// ornament" (SIGGRAPH 1998, <https://doi.org/10.1145/280814.280948>):
/// find the largest empty circle left in the field, put a motif in it,
/// and go on until what is left is too small. The room at every tile is
/// kept in a grid, how far it is from the border, the medallion, the
/// corners and every circle so far, and each new circle only lowers it.
/// A circle found this way touches something, and most often an earlier
/// circle; its stem then starts from that one's stem and coils the
/// opposite way, so that the two run together where they meet like two
/// gears, which is how Hamekasi and Samavati join the scrolls of such
/// patterns ("Designing Persian floral patterns using circle packing",
/// GRAPP 2012, <https://doi.org/10.5220/0003850101350142>). A stem is a
/// spiral that closes in evenly as it turns
/// (<https://en.wikipedia.org/wiki/Archimedean_spiral>).
///
/// The first rug threw darts for its flowers and joined each to its
/// nearest neighbour with a straight stem. Darts leave holes and
/// crowds, and straight stems make a net, not a vine.
///
/// ## Small things are drawn on the grid
///
/// A flower under five tiles is a lozenge and a square on one middle,
/// which is an eight-pointed star whose edges are the grid's lines and
/// diagonals: whole tiles and tiles cut in two, exactly. A round outline
/// that small comes out as a blot of steps. Larger flowers are the rose
/// curve the first rug used
/// (<https://en.wikipedia.org/wiki/Rose_(mathematics)>). A middle is put
/// on a corner of the grid or on the middle of a tile to suit its size.
///
/// ## Why not pictures of flowers
///
/// A rug's flowers could be small pictures, drawn by hand and stamped
/// over the field. A picture is one size, and a flower drawn in tiles
/// for a rug forty tiles across is a blot on one two hundred across.
/// A figure given as a rule is drawn afresh at whatever size the rug is:
/// a small rug has a medallion of two layers and a border of lozenges,
/// a large one four layers and flowers with petals. And every seed is
/// another rug: the size and number of lobes of the medallion, which
/// grounds its layers take, the size of the corners, and where every
/// scroll falls.
///
/// ## A small rug
///
/// A rug under 48 tiles across its shorter way has no room for the parts
/// above at their own sizes. Drawn by the same rules, they came out cut
/// short: a corner piece that was three tiles of a lobe, pendants that
/// were blots, a border whose knots fell at uneven steps because its
/// swing did not divide the side. A small rug is set out as a small
/// woven rug is, with the same parts made simpler and each of them
/// whole:
///
/// - The guards are single lines.
/// - The border is lozenges four tiles across, set out from the middle
///   of each side, and a square with a star in it at each corner. (Under
///   24 tiles across it is a chain of lozenges two tiles across, which
///   divides any side.)
/// - The medallion has one layer or two, as its size allows, and no
///   pendants.
/// - Each corner of the field is cut off on the diagonal behind a line,
///   with one lozenge in it where there is room.
/// - The field has scrolls where they fit and small flowers elsewhere,
///   as on a large rug.
///
/// Nothing is changed for a rug of 48 tiles or more: every sum above is
/// the same sum, and the numbers drawn from the seed are drawn in the
/// same order, so a large rug is tile for tile what it was.
///
/// ## Cost
///
/// A place asks about the frame or the two figures by a few sums each,
/// and about the scrolls only of its own square of four tiles by four,
/// which are two or three; so a rug 250 tiles square is drawn in about
/// thirty thousandths of a second. Asking every scroll at every place
/// would be hundreds of them.
pub(super) fn rug_garden(half_wide: f64, half_deep: f64, pick: &mut dyn FnMut(f64, f64) -> f64) -> Box<dyn Fn(f64, f64) -> u8 + Send + Sync> {
    use std::f64::consts::{PI, TAU};
    // the features (see The features above)
    const LINE: u8 = 1;
    const DEEP: u8 = 2;
    const PALE: u8 = 3;
    const PETAL: u8 = 4;
    const LEAF: u8 = 5;
    const SHADE: u8 = 6;
    const HEART: u8 = 7;

    // A flower about a middle, in three tones: its petals, a smaller
    // flower within them, and its heart. `None` outside it. Under
    // two and a half tiles it is a lozenge, under five a lozenge and a
    // square together, and above that a rose curve with a line round it.
    // The size of one of the first two is a whole number where its
    // middle is a corner of the grid, and a whole number and a half
    // where it is the middle of a tile, so that its edges fall on tiles'
    // edges and diagonals.
    fn bloom(dx: f64, dy: f64, size: f64, petals: f64, [petal, inner, heart]: [u8; 3]) -> Option<u8> {
        if size < 2.4 {
            let far = dx.abs() + dy.abs();
            return (far < size).then(|| if far < size - 1.0 { heart } else { petal });
        }
        if size < 5.0 {
            let (sum, most) = (dx.abs() + dy.abs(), dx.abs().max(dy.abs()));
            let square = size - if size < 4.0 { 1.0 } else { 2.0 };
            return (sum < size || most < square).then(|| if most < 1.0 - size.fract() { heart } else if sum < size - 1.0 && most < square { inner } else { petal });
        }
        let far = dx.hypot(dy);
        if far >= size {
            return None;
        }
        let round = petals * dy.atan2(dx) / 2.0;
        let edge = size * (0.58 + 0.42 * round.cos().abs().powf(0.6));
        if far >= edge {
            None
        } else if far < (size * 0.22).max(0.6) {
            Some(heart)
        } else if far < size * 0.62 * (0.58 + 0.42 * round.sin().abs().powf(0.6)) {
            Some(inner)
        } else if edge - far < 0.7 {
            Some(LINE)
        } else {
            Some(petal)
        }
    }

    // One layer of a medallion or a corner piece.
    #[derive(Clone, Copy)]
    struct Layer {
        /// how far its points stand from the middle
        reach: f64,
        /// how many pointed lobes, with as many round ones between
        lobes: f64,
        /// the angle its first pointed lobe is at
        turned: f64,
        /// the size of its round body
        core: f64,
        /// a pointed lobe: where the two discs it is the overlap of have their middles (along its axis, and to each side), and their size
        point: [f64; 3],
        /// a round lobe: its middle and its size
        bulge: [f64; 3],
        ground: u8,
        /// a second line inside the outline, of this colour, where the layer is broad enough
        lined: Option<u8>,
        /// the bud in each pointed lobe: how far out, half its length, half its breadth, its two tones
        bud: Option<([f64; 3], [u8; 2])>,
    }
    #[derive(Clone)]
    struct Figure {
        x: f64,
        y: f64,
        layers: Vec<Layer>,
        /// the flower at its middle: its size, petals and tones
        rose: (f64, f64, [u8; 3]),
    }
    // how far inside a layer's outline a place is (under nothing, outside it), and the place as its lobe sees it: out along the lobe's axis, and to the side
    fn depth(layer: &Layer, far: f64, angle: f64) -> (f64, f64, f64) {
        let turn = TAU / layer.lobes;
        let a = angle - layer.turned;
        let b = (a - turn * (a / turn).round()).abs();
        let (px, py) = (far * b.cos(), far * b.sin());
        let [vc, vs, vr] = layer.point;
        let [rx, ry, rr] = layer.bulge;
        ((layer.core - far).max(vr - (px - vc).hypot(py + vs)).max(rr - (px - rx).hypot(py - ry)), px, py)
    }
    fn figure_at(figure: &Figure, u: f64, v: f64) -> Option<u8> {
        let (dx, dy) = (u - figure.x, v - figure.y);
        let far = dx.hypot(dy);
        if far >= figure.layers.first()?.reach {
            return None;
        }
        if let Some(colour) = bloom(dx, dy, figure.rose.0, figure.rose.1, figure.rose.2) {
            return Some(colour);
        }
        let angle = dy.atan2(dx);
        // (the innermost layer the place is in is the one seen)
        for layer in figure.layers.iter().rev().filter(|layer| far < layer.reach) {
            let (deep, px, py) = depth(layer, far, angle);
            if deep <= 0.0 {
                continue;
            }
            if deep < 1.0 {
                return Some(LINE);
            }
            if let Some(([at, long, broad], [petal, heart])) = layer.bud {
                let (a, b) = ((px - at) / long, py / broad);
                let within = if a > 0.0 { a + b } else { a.hypot(b) };
                if within < 1.0 {
                    return Some(if within < 0.45 { heart } else { petal });
                }
            }
            if let Some(line) = layer.lined.filter(|_| (2.0..3.0).contains(&deep)) {
                return Some(line);
            }
            return Some(layer.ground);
        }
        None
    }
    // A figure of layers about a place: `reach` is how far its points
    // stand from its middle, and `star` how much of that is its round
    // body. The larger it is the more layers it has (`most` at most),
    // since a layer under five or six tiles broad is all outline. Each
    // layer is turned half a lobe from the last, so that the points of
    // one show between the points of the next.
    fn figure(x: f64, y: f64, reach: f64, lobes: f64, star: f64, grounds: [u8; 4], most: usize) -> Figure {
        let shares: &[f64] = if reach >= 34.0 { &[1.0, 0.74, 0.5, 0.3] } else if reach >= 22.0 { &[1.0, 0.68, 0.4] } else if reach >= 10.0 { &[1.0, 0.58] } else { &[1.0] };
        let shares = &shares[..shares.len().min(most)];
        let turn = TAU / lobes;
        let mut layers: Vec<Layer> = shares
            .iter()
            .enumerate()
            .map(|(k, share)| {
                let reach = reach * share;
                let core = reach * star;
                let vc = core * 0.92;
                let long = reach - vc;
                let half = (vc * (turn / 2.0).tan() * 0.95).min(long * 0.9);
                let vr = (long * long + half * half) / (2.0 * half);
                let rc = core * 0.97;
                let rr = rc * (turn / 2.0).sin() * 0.72;
                Layer { reach, lobes, turned: if k % 2 == 1 { turn / 2.0 } else { 0.0 }, core, point: [vc, vr - half, vr], bulge: [rc * (turn / 2.0).cos(), rc * (turn / 2.0).sin(), rr], ground: grounds[k], lined: None, bud: None }
            })
            .collect();
        let rose = (layers.last().map_or(1.0, |last| last.core * 0.6)).max(1.0);
        let rose = if rose < 5.0 { rose.round() } else { rose };
        for k in 0..layers.len() {
            // what is on this layer's axis inside it: the next layer's round lobe, or the flower at the middle
            let inner = layers.get(k + 1).map_or(rose, |next| next.bulge[0].hypot(next.bulge[1]) + next.bulge[2]);
            let outer = layers[k].reach - 1.6;
            let long = ((outer - inner) / 2.0 - 0.5).min(4.0);
            let ground = layers[k].ground;
            let tones = if ground == PALE { [PETAL, DEEP] } else if ground == PETAL { [PALE, DEEP] } else { [PETAL, HEART] };
            if long >= 1.0 {
                let breadth = (layers[k].point[2] - layers[k].point[1] - 1.3).clamp(0.9, (long * 0.75).max(0.9));
                layers[k].bud = Some(([(outer + inner) / 2.0, long, breadth], tones));
            }
            if layers[k].reach - layers.get(k + 1).map_or(rose, |next| next.reach) >= 11.0 {
                layers[k].lined = Some(tones[0]);
            }
        }
        let last = layers.last().map_or(0, |last| last.ground);
        Figure { x, y, layers, rose: (rose, 8.0, if last == PALE { [PETAL, HEART, DEEP] } else { [PALE, HEART, PETAL] }) }
    }

    // a number from `low` to `high`, not a whole one
    let mut roll = |low: f64, high: f64| low + (high - low) * pick(0.0, 9999.0) / 9999.0;
    let least = half_wide.min(half_deep);
    // The frame, from the edge inwards: a guard, the main border, a
    // guard. The main border is an even number of tiles, so that its
    // middle line is a line of the grid. The frame is about a third of
    // the way in to the middle on a rug of the usual size, as on a
    // woven one; a small rug keeps a line each side for its guards and
    // lozenges for its border.
    let main = if least < 12.0 { 2.0 } else { (2.0 * (least * 0.09).round()).clamp(4.0, 14.0) };
    let guard = if least >= 24.0 { 4.0 } else { 1.0 };
    let frame = 2.0 * guard + main;
    // A small rug: under 48 tiles across its shorter way, where the guards
    // are single lines. It has the same parts as a large one, fewer of
    // them, and each of them whole (see "A small rug", above). Nothing
    // about a rug of 48 tiles or more turns on this.
    let small = least < 24.0;
    let (wide, deep) = (half_wide - frame, half_deep - frame);
    let field = wide.min(deep);
    let along_wide = wide >= deep;
    let long = wide.max(deep);

    // the medallion: eight lobes, or twelve where there are tiles enough to show them
    let reach = (field * roll(0.7, 0.82)).min(long * 0.55).max(2.0);
    let lobes = if reach < 24.0 { 8.0 } else { [8.0, 12.0][roll(0.0, 1.999) as usize] };
    let star = roll(0.7, 0.8);
    let grounds = [[DEEP, PALE, PETAL, DEEP], [PALE, DEEP, PETAL, PALE], [DEEP, PETAL, PALE, DEEP]][roll(0.0, 2.999) as usize];
    let medallion = figure(0.0, 0.0, reach, lobes, star, grounds, 4);
    // what hangs from it at each end of the rug's longer way: a pointed leaf shape and two lozenges beyond it
    let hung = (reach * 0.22).round().max(3.0);
    let pendant = (long - reach >= 2.0 * hung + 8.0 && !small).then(|| {
        let half = hung * 0.6;
        let size = (hung * hung + half * half) / (2.0 * half);
        // (its middle along the rug, the two discs' middles to the side and their size, half its length)
        [reach.floor() + hung, size - half, size, hung]
    });
    // the corner pieces: a quarter of such a figure about each corner of the field
    let corner_reach = (field * roll(0.6, 0.75)).min(wide.hypot(deep) - reach - 4.0).max(0.0);
    let mut corner = figure(wide, deep, corner_reach, lobes, star, [if roll(0.0, 1.0) < 0.6 { SHADE } else { grounds[0] }, grounds[1], grounds[2], grounds[3]], if corner_reach < 16.0 { 1 } else if corner_reach < 34.0 { 2 } else { 3 });
    // A small rug's corners: the corner of the field cut off on the
    // diagonal, a line along the cut and a ground of its own behind it,
    // so many tiles along each side of the field (nothing, where the
    // medallion leaves no room). The diagonal is whole tiles and tiles
    // cut in two, exactly.
    let spandrel = if small { (field * 0.5).floor().min(((wide + deep - reach * 1.5) / 1.0).floor() - 2.0) } else { 0.0 };
    let spandrel = if spandrel >= 3.0 { spandrel } else { 0.0 };
    let behind = corner.layers.first().map_or(SHADE, |layer| layer.ground);
    if small {
        corner.layers.clear();
    }

    // The scrolls of the field, and the small flowers between them
    // (which are scrolls with no stem).
    #[derive(Clone, Copy)]
    struct Scroll {
        x: f64,
        y: f64,
        /// the stem: how far out it starts and ends, the angle it starts at, how far round it goes, and which way
        stem: [f64; 5],
        leaves: f64,
        /// the flower at its middle
        size: f64,
        petals: f64,
        tones: [u8; 3],
    }
    let pendant_room = |x: f64, y: f64| {
        let (a, b) = if along_wide { (x, y) } else { (y, x) };
        pendant.map_or(f64::INFINITY, |[at, _, _, hung]| (a - a.clamp(at - hung, at + hung + 6.0)).hypot(b) - hung * 0.6)
    };
    // The room at the middle of every tile of the field: how large a
    // circle about it would touch the nearest thing. A tile is kept
    // clear round the figures and the frame; the rug's two middle lines
    // may be touched, where a scroll meets its mirror image.
    let (cols, rows) = (wide.max(0.0) as usize, deep.max(0.0) as usize);
    let mut room: Vec<f64> = (0..cols * rows)
        .map(|k| {
            let (x, y) = ((k % cols) as f64 + 0.5, (k / cols) as f64 + 0.5);
            let about = |figure: &Figure| figure.layers.first().map_or(f64::INFINITY, |outer| -depth(outer, (x - figure.x).hypot(y - figure.y), (y - figure.y).atan2(x - figure.x)).0);
            let cut_off = if spandrel > 0.0 { ((wide - x) + (deep - y) - spandrel) / std::f64::consts::SQRT_2 - 1.0 } else { f64::INFINITY };
            (wide - x - 1.0).min(deep - y - 1.0).min(x).min(y).min(about(&medallion) - 1.0).min(about(&corner) - 1.0).min(pendant_room(x, y) - 1.0).min(cut_off)
        })
        .collect();
    // The largest circle is not always taken, but the largest after each
    // tile's room is lessened by its own share, up to a fifth: taken
    // strictly, every seed fills a field the same way.
    let sway: Vec<f64> = (0..cols * rows).map(|_| roll(0.8, 1.0)).collect();
    // (the largest a scroll may be: without a limit the first fills the whole of the field beside the medallion)
    let most = (field * roll(0.2, 0.26)).clamp(4.5, 10.0);
    let mut scrolls: Vec<Scroll> = Vec::new();
    for _ in 0..600 {
        let Some(best) = (0..cols * rows).max_by(|a, b| (room[*a] * sway[*a]).total_cmp(&(room[*b] * sway[*b]))) else { break };
        let size = room[best].min(most);
        if size < 1.5 {
            break;
        }
        let (x, y) = ((best % cols) as f64 + 0.5, (best / cols) as f64 + 0.5);
        let tones = [[PALE, PETAL, HEART], [HEART, PETAL, DEEP], [PETAL, HEART, PALE]][roll(0.0, 2.999) as usize];
        let scroll = if size < 3.0 {
            Scroll { x, y, stem: [0.0; 5], leaves: 0.0, size: 1.5, petals: 4.0, tones }
        } else {
            let flower = if size < 5.0 { 1.5 } else if size < 9.0 { (size * 0.45).floor() + 0.5 } else { size * 0.5 };
            // the scroll it touches, if any: it branches from that one's stem, and turns the other way
            let parent = scrolls.iter().filter(|other| other.stem[3] > 0.0).map(|other| (((x - other.x).hypot(y - other.y) - other.stem[0].min(most) - size).abs(), other)).filter(|(gap, _)| *gap < 0.8).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, other)| *other);
            let (start, from, hand) = match parent {
                Some(other) => {
                    let towards = (other.y - y).atan2(other.x - x);
                    let [out, end, at, round, hand] = other.stem;
                    let on = (hand * (towards + PI - at)).rem_euclid(TAU);
                    let stem_there = if on <= round { out + (end - out) * on / round } else { out };
                    (((x - other.x).hypot(y - other.y) - stem_there).clamp(size, size + 2.5), towards, -hand)
                }
                None => (size, roll(0.0, TAU), if roll(0.0, 1.0) < 0.5 { 1.0 } else { -1.0 }),
            };
            let end = flower + 0.9;
            let round = ((start - end) / 2.6).clamp(0.75, 1.4) * TAU;
            Scroll { x, y, stem: [start, end, from, round, hand], leaves: (round * (start + end) / 2.0 / 4.5).round().max(1.0), size: flower, petals: [5.0, 6.0, 8.0][roll(0.0, 2.999) as usize], tones }
        };
        // (a small flower keeps a tile clear about it; a scroll touches the next)
        let keep = if size < 3.0 { 1.5 + 1.0 } else { size };
        for (k, room) in room.iter_mut().enumerate() {
            *room = room.min(((k % cols) as f64 + 0.5 - x).hypot((k / cols) as f64 + 0.5 - y) - keep);
        }
        scrolls.push(scroll);
    }
    // which scrolls may show in each square of four tiles by four, so that a place asks only those (see Cost above)
    const SQUARE: f64 = 4.0;
    let squares = ((wide / SQUARE) as usize + 1, (deep / SQUARE) as usize + 1);
    let mut near: Vec<Vec<u16>> = vec![Vec::new(); squares.0 * squares.1];
    for (n, scroll) in scrolls.iter().enumerate() {
        let out = scroll.stem[0].max(scroll.size) + 2.0;
        for j in ((scroll.y - out) / SQUARE).floor().max(0.0) as usize..=(((scroll.y + out) / SQUARE) as usize).min(squares.1 - 1) {
            for i in ((scroll.x - out) / SQUARE).floor().max(0.0) as usize..=(((scroll.x + out) / SQUARE) as usize).min(squares.0 - 1) {
                near[j * squares.0 + i].push(n as u16);
            }
        }
    }

    Box::new(move |u, v| {
        // A tile is asked about at sixths of a tile (see `tile_at`), and
        // a place and its mirror image come here by different sums, a
        // hair apart. Both are put on the same sixth, so that every sum
        // below is the same sum for the two, and the rug is its own
        // mirror image exactly, with no tie to settle anywhere. (The
        // hair is real, in three of the first two hundred columns, but
        // an edge has to fall on it to show, and no rug tried without
        // this line differed from its mirror image: it is a guard
        // against a fault not yet seen.)
        let (u, v) = ((u * 6.0).round() / 6.0, (v * 6.0).round() / 6.0);
        let (from_wide, from_deep) = (half_wide - u, half_deep - v);
        let inward = from_wide.min(from_deep);
        if inward < frame {
            // How far along the side, from the rug's corner: the same
            // for a place and its mirror image in the corner's
            // diagonal, so each band turns the corner as its own
            // mirror image. Counted from the rug's middle, the two
            // sides of a rug longer than it is broad would meet at a
            // corner out of step.
            let along = from_wide.max(from_deep);
            let chain = |t: f64, [links, ground]: [u8; 2]| if (t - 1.0).abs() + (along.rem_euclid(2.0) - 1.0).abs() < 1.0 { links } else { ground };
            if inward < guard || inward >= guard + main {
                let t = if inward < guard { inward } else { inward - guard - main };
                return if guard < 4.0 || !(1.0..3.0).contains(&t) { LINE } else { chain(t - 1.0, [PETAL, PALE]) };
            }
            // the main border: across it from its middle line, and along it from the middle of the corner
            let (t, s) = (inward - guard - main / 2.0, along - guard - main / 2.0);
            if main < 4.0 {
                return chain(t + 1.0, [HEART, DEEP]);
            }
            if small {
                // A small rug's border: lozenges four tiles across,
                // one at the middle of each side and one every four
                // tiles from it, and a square with a star in it at each
                // corner. Counted from the middle, a side of any length
                // is its own mirror image with a whole lozenge at its
                // middle. What does not divide is taken up beside the
                // corner squares, where a lozenge that would run into
                // one is left out and not cut short.
                let from_middle = (if from_deep < from_wide { half_wide } else { half_deep }) - along;
                if along < guard + main {
                    return bloom(along - guard - 2.0, t, 2.0, 4.0, [PETAL, PETAL, PALE]).unwrap_or(DEEP);
                }
                let nearest = 4.0 * (from_middle / 4.0).round();
                let clear = (if from_deep < from_wide { half_wide } else { half_deep }) - guard - main - nearest >= 3.0;
                return if clear { bloom(from_middle - nearest, t, 2.0, 4.0, [PALE, PALE, HEART]).unwrap_or(DEEP) } else { DEEP };
            }
            // The stem crosses the middle line at the corner, at the
            // middle of the side and a whole number of times between,
            // so a side is a whole number of swings and no flower is
            // cut by the rug's middle line. Each side has its own
            // length of swing, the nearest to the border's breadth
            // that divides it.
            let side = (if from_deep < from_wide { half_wide } else { half_deep }) - guard - main / 2.0;
            let step = side / (side / main).round().max(1.0);
            let knot = if main >= 12.0 { 2.0 } else { 1.0 };
            let at = (s / step).round();
            if let Some(colour) = bloom(s - (at * step).round(), t, knot, 4.0, [PALE, PALE, HEART]) {
                return colour;
            }
            let size = main / 4.0 + if main >= 10.0 { 0.5 } else { 0.0 };
            let snap = |x: f64| if size.fract() != 0.0 { (x - 0.5).round() + 0.5 } else { x.round() };
            if s > 0.0 && main >= 6.0 {
                let crest = (s / step).floor();
                let sign = if crest % 2.0 == 0.0 { 1.0 } else { -1.0 };
                let tones = if crest % 2.0 == 0.0 { [PETAL, HEART, PALE] } else { [PALE, PETAL, HEART] };
                if let Some(colour) = bloom(s - snap((crest + 0.5) * step), t + sign * (main / 2.0 - 1.0 - size), size, 6.0, tones) {
                    return colour;
                }
                let swing = main / 2.0 - 1.0;
                let slope = swing * PI / step * (PI * s / step).cos();
                if (t - swing * (PI * s / step).sin()).abs() < 0.5 * (1.0 + slope * slope).sqrt() {
                    return LINE;
                }
            }
            return DEEP;
        }
        if let Some(colour) = figure_at(&medallion, u, v) {
            return colour;
        }
        if let Some([at, aside, size, hung]) = pendant {
            let (a, b) = if along_wide { (u - at, v) } else { (v - at, u) };
            let deep = size - a.hypot(b + aside);
            if deep > 0.0 {
                return if deep < 1.0 { LINE } else if a.abs() + b < hung * 0.4 { HEART } else { PALE };
            }
            if let Some(colour) = bloom(a - hung - 2.0, b, 2.0, 4.0, [PETAL, PETAL, HEART]).or_else(|| bloom(a - hung - 5.0, b, 1.0, 4.0, [LINE; 3])) {
                return colour;
            }
        }
        if let Some(colour) = figure_at(&corner, u, v) {
            return colour;
        }
        if spandrel > 0.0 {
            let (dx, dy) = (wide - u, deep - v);
            if dx + dy < spandrel {
                // (a lozenge in it where it is large enough to hold one clear of its line)
                let at = ((spandrel - 4.0) / 2.0).floor();
                return if dx + dy >= spandrel - 1.0 { LINE } else if at >= 1.0 { bloom(dx - at, dy - at, 1.0, 4.0, [PALE; 3]).unwrap_or(behind) } else { behind };
            }
        }
        let here = &near[((v / SQUARE) as usize).min(squares.1 - 1) * squares.0 + ((u / SQUARE) as usize).min(squares.0 - 1)];
        let mut leaf = 0;
        for scroll in here.iter().map(|n| &scrolls[*n as usize]) {
            let (dx, dy) = (u - scroll.x, v - scroll.y);
            let far = dx.hypot(dy);
            let [out, end, from, round, hand] = scroll.stem;
            if far >= out.max(scroll.size) + 2.0 {
                continue;
            }
            if let Some(colour) = bloom(dx, dy, scroll.size, scroll.petals, scroll.tones) {
                return colour;
            }
            if round == 0.0 {
                continue;
            }
            let first = (hand * (dy.atan2(dx) - from)).rem_euclid(TAU);
            let stem_at = |on: f64| out + (end - out) * on / round;
            let pitch = (out - end) * TAU / round;
            for coil in 0..3 {
                let on = first + TAU * coil as f64;
                if on > round {
                    break;
                }
                let off = far - stem_at(on);
                if off.abs() < 0.5 {
                    return LINE;
                }
                // the leaf nearest along the stem, on the outer side and the inner by turns (the inner only where the coils are far enough apart), and in two greens, one each side of its middle
                let nth = (on * scroll.leaves / round).floor();
                let outer = nth % 2.0 == 0.0;
                let leaf_on = (nth + 0.5) * round / scroll.leaves;
                if if outer { leaf_on < TAU } else { pitch >= 3.4 } {
                    let run = (on - leaf_on) * stem_at(leaf_on) / 2.0;
                    let rise = if outer { off } else { -off };
                    if run.abs() < 1.0 && rise > 0.0 && rise < 0.5 + 1.6 * (1.0 - run * run) {
                        leaf = if run * hand < 0.0 { LEAF } else { SHADE };
                    }
                }
            }
        }
        leaf
    })
}

/// The rule of medallions or of a rug set out over a rectangle `half_wide`
/// tiles to each side of its middle and `half_deep` to each end: the
/// number at any place, counted in tiles from the middle. With it, how
/// many tiles a repeat of the medallions is (nothing for a rug, which
/// does not repeat).
///
/// Apart from [`drawn`], which asks it at each tile of a floor: the rule
/// is of places, and knows nothing of the grid it is asked at.
pub(super) fn figured(kind: Drawn, half_wide: f64, half_deep: f64, seed: u64) -> (Box<dyn Fn(f64, f64) -> u8 + Send + Sync>, f64) {
    let least = half_wide.min(half_deep);
    let mut numbers = Numbers(seed ^ 0x6A09_E667_F3BC_C908);
    // a whole number from `low` to `high`
    let mut pick = |low: f64, high: f64| (low + numbers.unit() * (high - low + 1.0)).floor().clamp(low, high.max(low));
    // A measure: how far a folded place is from a figure. Boxed, since the
    // figures of one pattern are of several kinds in one list, and there
    // are a few dozen at most.
    type Measure = Box<dyn Fn(f64, f64) -> f64 + Send + Sync>;
    const NONE: f64 = f64::INFINITY;
    // A figure about a middle: within `across` of it one way and `along`
    // the other, and within `both` of it by the two added together. Left
    // out (`NONE`), a limit is no limit: the third alone is a lozenge, the
    // first two a rectangle, all three an octagon or a pointed bar.
    let shape = |cx: f64, cy: f64, across: f64, along: f64, both: f64| -> Measure {
        Box::new(move |u, v| {
            let (a, b) = ((u - cx).abs(), (v - cy).abs());
            (a - across).max(b - along).max(a + b - both)
        })
    };
    // a lozenge, a square or an octagon, as the seed has it
    let any = |which: f64, cx: f64, cy: f64, size: f64, cut: f64| match which as i32 {
        0 => shape(cx, cy, NONE, NONE, size),
        1 => shape(cx, cy, size, size, NONE),
        _ => shape(cx, cy, size, size, size + cut.min(size)),
    };
    // the figures of the part everything is folded onto, each with the number of the feature it is
    let mut figures: Vec<(u8, Measure)> = Vec::new();
    // how many tiles a repeat is, for a pattern that repeats
    let mut period = 2.0;
    match kind {
        Drawn::Rug | Drawn::Planks | Drawn::Bricks | Drawn::Cobbles => {}
        Drawn::Medallions => {
            let half = pick(4.0, 8.0).min(least.max(2.0));
            period = half * 2.0;
            // at the middle of a repeat, at its corners, at the middle of its sides, and one between
            figures.push((1, any(pick(0.0, 2.0), 0.0, 0.0, pick(1.0, (half / 2.0).floor().max(1.0)), pick(1.0, 2.0))));
            figures.push((2, any(pick(0.0, 2.0), half, half, pick(1.0, (half / 2.0).floor().max(1.0)), pick(1.0, 2.0))));
            figures.push((3, any(pick(0.0, 2.0), half, 0.0, pick(0.0, (half / 3.0).floor()), 1.0)));
            let out = pick(2.0, (half - 1.0).max(2.0));
            figures.push((4, shape(out, pick(1.0, (out - 1.0).max(1.0)), NONE, NONE, pick(0.0, 1.0))));
        }
    }
    let garden = (kind == Drawn::Rug).then(|| rug_garden(half_wide, half_deep, &mut pick));
    // The bands, outwards from a figure's outline: on and off by turns, one
    // or two bands of each. The first is on, so that every figure has its
    // outline.
    let mut run: Vec<bool> = Vec::new();
    for turn in 0..pick(1.0, 3.0) as usize * 2 {
        for _ in 0..pick(1.0, 2.0) as usize {
            run.push(turn % 2 == 0);
        }
    }
    // a place folded onto the part the figures are in
    let fold = move |x: f64, y: f64| {
        let ordered = |u: f64, v: f64| (u.max(v), u.min(v));
        match kind {
            Drawn::Rug | Drawn::Planks | Drawn::Bricks | Drawn::Cobbles => (x.abs(), y.abs()),
            Drawn::Medallions => ordered((x - period * (x / period).round()).abs(), (y - period * (y / period).round()).abs()),
        }
    };
    // the colour at a place, in tiles from the middle
    let colour = move |x: f64, y: f64| {
        let (u, v) = fold(x, y);
        if let Some(garden) = &garden {
            return garden(u, v);
        }
        let (mut level, mut feature) = (f64::INFINITY, 0u8);
        for (number, far) in &figures {
            let here = far(u, v);
            // Nearer by more than rounding: a place just as far from two
            // figures goes to the first of them, and so does its mirror
            // image, which is worked out by other sums and may come out
            // a hair nearer the second.
            if here < level - 1e-9 {
                (level, feature) = (here, *number);
            }
        }
        // the band the place is in, counted out from the figure's outline, is on or off as the run has it
        if run[(level.floor() as i64).rem_euclid(run.len() as i64) as usize] {
            feature
        } else {
            0
        }
    };
    (Box::new(colour), if kind == Drawn::Medallions { period } else { 0.0 })
}
