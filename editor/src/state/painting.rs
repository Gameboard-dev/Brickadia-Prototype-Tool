//! Colouring the bricks of the workspace: each form by its paint, a join's
//! pieces by the forms they came from, and the form being edited a part
//! at a time (moved out of `state.rs` when its colouring grew, 2026-11-20).

use super::*;

/// How the bricks of a form are coloured where it is drawn apart from the
/// others and is not a Bricks form: each brick by itself and its shade,
/// and by nothing else of the build. So a part of the form is coloured as
/// it would be with the whole, which is what lets the view colour only
/// the tiles a touch changed (see [`State::own_painter`] and
/// `tiles::Parts`). Two painters equal colour every brick alike.
#[derive(Clone, PartialEq, Debug)]
pub struct Painter {
    paint: Paint,
    /// whether each brick is its shade's colour of the pattern
    patterned: bool,
    /// the form's box, which a blend or stripes run across; `None` for a
    /// pattern, which has no use for it, so that a touch that grows a lawn
    /// is not taken for a change of every brick's colour
    bounds: Option<Bounds>,
    /// the axis colour runs along, and whether from its high end
    along: (usize, bool),
    /// where the form stands
    pub place: [i32; 3],
    /// its pond's water, as [`State::waters`] has it
    water: Option<(crate::paint::Rgba, u8)>,
    /// for a blend or stripes, where each ramp joined from ramps that run
    /// on was joined, by its place, size and shape (see
    /// `brickloft_core::spec::Built::seams`): a painter is handed a brick
    /// and not its index. Few bricks have any, and none for other paints.
    seams: Vec<(([i32; 3], [i32; 3], u8), Vec<i32>)>,
    /// for a window drawn from a picture, each brick of its glass's own colour
    /// (see `brickloft_core::spec::Built::colours`), by its place, size and
    /// shape as `seams` are; empty for every other form
    tints: Vec<(([i32; 3], [i32; 3], u8), [u8; 3])>,
    /// for a glazed form, the alpha its panes are coloured in ([`pane_alpha`])
    panes: Option<u8>,
}

impl Painter {
    fn of(built: &Built, paint: &Paint, bounds: Option<Bounds>, place: [i32; 3], spec: &Spec, water: Option<(crate::paint::Rgba, u8)>) -> Painter {
        let patterned = paint.mode == crate::paint::Mode::Pattern && built.shades.len() == built.bricks.len();
        // (a plant's blend or stripes run up it, from its foot, however it has been turned)
        let along = grows_along(spec).unwrap_or((paint.axis.min(2), false));
        let layered = !patterned && matches!(paint.mode, crate::paint::Mode::Blend | crate::paint::Mode::Stripes);
        let mut seams: Vec<(([i32; 3], [i32; 3], u8), Vec<i32>)> = Vec::new();
        if layered {
            for &(i, x) in &built.seams {
                let b = &built.bricks[i as usize];
                match seams.last_mut() {
                    Some((key, at)) if *key == (b.min, b.ext, b.mask) => at.push(x),
                    _ => seams.push(((b.min, b.ext, b.mask), vec![x])),
                }
            }
            seams.sort_unstable_by_key(|s| s.0);
        }
        let mut tints: Vec<(([i32; 3], [i32; 3], u8), [u8; 3])> = if patterned { built.bricks.iter().zip(&built.colours).filter_map(|(b, t)| t.map(|t| ((b.min, b.ext, b.mask), t))).collect() } else { Vec::new() };
        tints.sort_unstable_by_key(|t| t.0);
        Painter { paint: paint.clone(), patterned, bounds: (!patterned).then(|| bounds.unwrap_or(([0; 3], [1; 3]))), along, place, water, seams, panes: pane_alpha(spec), tints }
    }

    /// Where `brick` was joined from ramps that run on: see [`Painter::seams`].
    fn seams_of(&self, brick: &CellBrick) -> &[i32] {
        match self.seams.binary_search_by_key(&(brick.min, brick.ext, brick.mask), |s| s.0) {
            Ok(n) => &self.seams[n].1,
            Err(_) => &[],
        }
    }

    /// Colour `brick`, of shade `shade` (any, where the form has no
    /// pattern), and `put` each piece: a brick of a blend or stripes is
    /// cut where the colour changes along it (see `Paint::cut_along`), and
    /// any other is put whole.
    pub fn paint(&self, brick: &CellBrick, shade: u8, mut put: impl FnMut(CellBrick, Option<crate::paint::Rgba>)) {
        // (a glazed form's panes in its Transparency's alpha: see `glazed`)
        let mut put = |piece: CellBrick, colour| put(piece, glazed(self.panes, Some(shade), colour));
        if self.patterned {
            let tint = self.tints.binary_search_by_key(&(brick.min, brick.ext, brick.mask), |t| t.0).ok().map(|n| self.tints[n].1);
            return put(*brick, tinted(self.paint.shade(shade), tint));
        }
        let ((lo, hi), (axis, back)) = (self.bounds.unwrap_or(([0; 3], [1; 3])), self.along);
        if matches!(self.paint.mode, crate::paint::Mode::Blend | crate::paint::Mode::Stripes) {
            for (piece, colour) in self.paint.cut_along(brick, lo, hi, axis, back, self.seams_of(brick)) {
                put(piece, colour);
            }
        } else {
            put(*brick, self.paint.colour_along(brick, lo, hi, axis, back));
        }
    }

    /// [`seen_through`] for a brick of this form in `colour`.
    pub fn through(&self, colour: Option<crate::paint::Rgba>) -> Option<crate::paint::Rgba> {
        seen_through(&[self.water], colour, 0)
    }
}

/// How a brick of form `form` in `colour` is drawn if it is drawn seen
/// through: its colour, with how solid it is drawn (of 255) in place of
/// its alpha. `None` for a brick drawn solid. `waters` is
/// [`State::waters`].
///
/// A brick whose colour is less than opaque is seen through, whatever its
/// form, as solid as its alpha's step of the game's glass is drawn (see
/// `paint::drawn_alpha`). The user asked for colours with alpha
/// (2026-11-18), and a glazed form's panes, which were seen through by the
/// form's Transparency, are now seen through by their colour's alpha, as
/// any brick is. A brick of opaque colour is seen through only if it is a
/// pond's water.
pub fn seen_through(waters: &[Option<(crate::paint::Rgba, u8)>], colour: Option<crate::paint::Rgba>, form: usize) -> Option<crate::paint::Rgba> {
    if let Some([r, g, b, alpha]) = colour.filter(|c| c[3] < crate::paint::OPAQUE) {
        return Some([r, g, b, crate::paint::drawn_alpha(alpha)]);
    }
    waters.get(form).copied().flatten().filter(|water| Some(water.0) == colour).map(|([r, g, b, _], solid)| [r, g, b, solid])
}

/// A form's entry in [`State::waters`]: its pond's water, if it has one.
pub(super) fn water_of(paint: &Paint, spec: &Spec) -> Option<(crate::paint::Rgba, u8)> {
    let pond = spec.form == Form::Landscape && paint.mode == crate::paint::Mode::Pattern;
    paint.shade(brickloft_core::tree::WATER).filter(|_| pond).map(|colour| (colour, if spec.grass.frozen { 190 } else { 105 }))
}

/// A form as [`State::painted`] colours it: its build, its paint, its
/// box, where it stands and its spec.
pub(super) type Shown<'a> = (&'a Built, &'a Paint, Option<Bounds>, [i32; 3], &'a Spec);

/// What a form is drawn by that builds nothing and is not its paint (see
/// [`State::note_look`]): its panes' alpha ([`pane_alpha`]) and its pond's
/// water ([`water_of`]).
pub(crate) type Look = (Option<u8>, Option<(crate::paint::Rgba, u8)>);

/// What is left of a form's bricks that a join cut, joined up again and
/// coloured (see [`loose_joined`]), with the paint, the box, the glass and
/// the panes' alpha it was coloured by (see `drawing::DrawnBy`).
pub(super) type Loose = ((Paint, Option<Bounds>, Option<brickloft_core::glass::Glass>, Option<u8>), Vec<(CellBrick, Option<crate::paint::Rgba>)>);

/// One form's share of a join: its pieces; what is left of its cut bricks,
/// joined up and coloured on the join's own thread (none where it was put
/// together here); a print of the pieces, which the view compares to
/// tell whether this form's bricks need colouring and giving to the card
/// again (see [`State::prints`]); and the pieces coloured and sorted into
/// tiles on the join's thread, for the view (see `drawing`; none where
/// the join was put together here, or the form is not one it fitted).
///
/// Kept a form apiece, where it was one list of every form's: a plant
/// arriving on a lawn of 770 then had every brick of the workspace
/// sorted, coloured and given to the card again (0.4 to 1.4 s a frame,
/// plants34), where only the lawn and the plant had changed.
#[derive(Default)]
pub(super) struct Part {
    pub(super) pieces: Vec<Piece>,
    pub(super) loose: Option<Loose>,
    pub(super) print: u64,
    pub(super) drawing: Option<Arc<super::drawing::Drawing>>,
}

impl Part {
    /// Form `n`'s own bricks, uncut, as its share.
    pub(super) fn own(form: &Shown, n: usize) -> Part {
        let pieces: Vec<Piece> = form.0.bricks.iter().enumerate().map(|(k, brick)| Piece { brick: *brick, member: n, from: Some(k), loose: false }).collect();
        Part { print: print_of(&pieces), pieces, loose: None, drawing: None }
    }

    /// A form, `form`, as its own share drawn as the view would draw it
    /// apart ([`State::stand_in`]), dimmed as `dim` says (see
    /// `drawing::DrawnBy`: `Some(false)` for a form not being edited and
    /// not picked, `None` for the one being edited): made on the thread
    /// that built it (see `owed`, and `randomize` for a landscape's lawn),
    /// which knows not which form of the workspace it is (`member` 0,
    /// which nothing reads of a form's own share).
    pub(super) fn drawn_apart(form: Shown, dim: Option<bool>) -> Part {
        let mut part = Part::own(&form, 0);
        let by = super::drawing::DrawnBy { paint: form.1.clone(), bounds: form.2, water: water_of(form.1, form.4), dim, glass: form.4.glass, panes: pane_alpha(form.4) };
        part.drawing = Some(Arc::new(super::drawing::draw(form, &part, by, None)));
        part
    }
}

/// How long [`State::painted_whole`] waits for a join: an hour, since
/// `Duration` holds no endless wait. A wait as long as this is a caller
/// that must have the join itself and not what stands in for it.
pub(super) const WHOLE_MS: f64 = 3_600_000.0;

/// A join as its own thread sends it: each joined form's [`Part`], by its
/// number among the forms joined. (Desktop only, as
/// `State::union_elsewhere` is.)
#[cfg(not(target_arch = "wasm32"))]
pub(super) type Joined = Vec<Part>;

/// A print of a form's pieces of a join, for telling one join's from the
/// next: the multiply-and-rotate of rustc's own hasher (FxHash) over each
/// piece's numbers, a few nanoseconds a piece where std's SipHash, which
/// guards against chosen keys no one here chooses, is several times that.
/// A clash would only leave a form's old colours on screen until its next
/// change; what is saved or copied never looks at it.
/// <https://github.com/rust-lang/rustc-hash>
pub(super) fn print_of(pieces: &[Piece]) -> u64 {
    struct Fx(u64);
    impl std::hash::Hasher for Fx {
        fn write(&mut self, bytes: &[u8]) {
            bytes.iter().for_each(|&b| self.write_u64(b as u64));
        }
        fn write_u64(&mut self, n: u64) {
            self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
        }
        fn finish(&self) -> u64 {
            self.0
        }
    }
    use std::hash::{Hash, Hasher};
    let mut h = Fx(pieces.len() as u64);
    for p in pieces {
        let b = &p.brick;
        h.write_u64(b.mask as u64 | (p.loose as u64) << 8 | (p.from.map_or(0, |n| n as u64 + 1)) << 9);
        b.special.hash(&mut h);
        h.write_u64((b.min[0] as u32 as u64) << 32 | b.min[1] as u32 as u64);
        h.write_u64((b.min[2] as u32 as u64) << 32 | b.ext[0] as u32 as u64);
        h.write_u64((b.ext[1] as u32 as u64) << 32 | b.ext[2] as u32 as u64);
    }
    h.finish()
}

/// A join's pieces a form apiece (`members` of them), each with its print:
/// one pass to count and one to file (a counting sort), where each form's
/// were found by a pass over all of them (a lawn joined with its 770
/// plants is 3.4 million pieces, and 770 passes over them were 7 to 18 s).
/// <https://en.wikipedia.org/wiki/Counting_sort>
pub(super) fn parts(pieces: Vec<Piece>, members: usize) -> Vec<Part> {
    let mut count = vec![0usize; members];
    for piece in &pieces {
        count[piece.member] += 1;
    }
    let mut parts: Vec<Vec<Piece>> = count.iter().map(|&n| Vec::with_capacity(n)).collect();
    for piece in pieces {
        parts[piece.member].push(piece);
    }
    parts.into_iter().map(|pieces| Part { print: print_of(&pieces), pieces, loose: None, drawing: None }).collect()
}

/// The colour of a brick of `form`: of its build's brick `from`, or of
/// one the form had no brick for (a join's fillet), coloured as a brick
/// of the form standing there would be.
pub(super) fn colour_of(form: Shown, from: Option<usize>, brick: &CellBrick) -> Option<crate::paint::Rgba> {
    let (built, paint, bounds, _, spec) = form;
    // (each placed brick is its own colour, and in the order it was built: see `brickloft_core::bricks::cells`)
    if spec.form == Form::Bricks {
        return from.and_then(|n| spec.bricks.get(n)).map(|b| b.colour);
    }
    let patterned = paint.mode == crate::paint::Mode::Pattern && built.shades.len() == built.bricks.len();
    let (lo, hi) = bounds.unwrap_or(([0; 3], [1; 3]));
    // (a plant's blend or stripes run up it, from its foot, however it has been turned)
    let (axis, back) = grows_along(spec).unwrap_or((paint.axis.min(2), false));
    let colour = match from {
        Some(n) if patterned => tinted(paint.shade(built.shades[n]), built.colours.get(n).copied().flatten()),
        Some(n) => paint.colour_along(&built.bricks[n], lo, hi, axis, back),
        None => paint.colour_along(brick, lo, hi, axis, back),
    };
    glazed(pane_alpha(spec), from.and_then(|n| built.shades.get(n).copied()), colour)
}

/// The alpha a glazed form's panes are coloured in, by its glass's
/// Transparency (see `brickloft_core::glass::Glass::transparency`), or a
/// Canvas's picture by the Canvas's (opaque at 0: see
/// `brickloft_core::canvas::alpha`); `None` for a form with neither. The
/// Canvas first, as the build lays it in place of any glass.
pub(super) fn pane_alpha(spec: &Spec) -> Option<u8> {
    match spec.canvas.filter(|_| brickloft_core::canvas::laid(spec)) {
        Some(canvas) => Some(brickloft_core::canvas::alpha(canvas.transparency)),
        None => spec.glass.map(|glass| brickloft_core::glass::alpha_clear(glass.transparency)),
    }
}

/// `colour`, for a brick of part `shade` of a form whose panes are in
/// `alpha` ([`pane_alpha`]): a pane (any part but the frame or lead,
/// `brickloft_core::glass::FRAME`) in that alpha whatever its colour's own,
/// so that one slider sets how clear a whole window is (the user,
/// 2026-11-23). Only here, where a brick is coloured, and not in the build:
/// a change of it fits no brick (see `state::unbuilt`).
pub(super) fn glazed(alpha: Option<u8>, shade: Option<u8>, colour: Option<crate::paint::Rgba>) -> Option<crate::paint::Rgba> {
    match (alpha, shade) {
        (Some(alpha), Some(shade)) if shade != brickloft_core::glass::FRAME => colour.map(|[r, g, b, _]| [r, g, b, alpha]),
        _ => colour,
    }
}

/// The single cells left of `form`'s bricks that a join cut (its loose
/// `pieces`), coloured and joined into the largest blocks of one colour.
/// (Left as the rows they were found in, a cube moved into a cube was a
/// stack of single rows.)
///
/// It is most of the colouring of a large join: 2.1 million cells of a
/// sphere of radius 150 in an oak three times its size, 50 ms to colour
/// and 210 to join up, so it is done on the join's own thread (see
/// `State::union_elsewhere`), and here only when the form's paint has
/// changed since.
pub(super) fn loose_joined<'p>(form: Shown, pieces: impl Iterator<Item = &'p Piece>) -> Vec<(CellBrick, Option<crate::paint::Rgba>)> {
    let cells: Vec<(CellBrick, Option<crate::paint::Rgba>)> = pieces.filter(|piece| piece.loose).map(|piece| (piece.brick, colour_of(form, piece.from, &piece.brick))).collect();
    // each with the number of its colour, which `joined` keeps blocks of one of
    let mut tones: Vec<Option<crate::paint::Rgba>> = Vec::new();
    let mut numbered = Vec::with_capacity(cells.len());
    for (cell, colour) in &cells {
        let tone = tones.iter().position(|known| known == colour).unwrap_or_else(|| {
            tones.push(*colour);
            tones.len() - 1
        });
        // (A form of more colours than a byte can number is not joined:
        // two colours would share a number. Numbered modulo 256 as they
        // were, a cell of the 257th colour was drawn in the first.)
        if tones.len() > 256 {
            return cells;
        }
        numbered.push((*cell, tone as u8));
    }
    brickloft_core::pattern::joined(numbered, form.4.max_ext.max(1)).into_iter().map(|(cell, tone)| (cell, tones[tone as usize])).collect()
}

impl State {
    /// Every brick in the workspace, with its colour and its form.
    ///
    /// Forms joined (see `join_where_touching`) overlap, and the game refuses
    /// a brick whose box overlaps another's. They are made one build by
    /// `brickloft_core::blend::union`: fitted afresh where their surfaces
    /// meet, as a smooth union with the joined form's blend, and cut back
    /// to whole cells where blocks of them overlap. That is done there and
    /// not here because it needs the forms' distance functions, and tests
    /// and tools want it with no editor. What is left to do here is colour.
    ///
    /// A brick of a join takes the colour of the brick of its form that it
    /// is, was cut from or stands in place of. One the form had no brick
    /// for (the fillet itself) is coloured as a brick of the form standing
    /// there would be.
    /// For each form (the one being edited, then the others), the colour
    /// of its pond's water, which is drawn seen through, and how solid it
    /// is drawn, of 255; more solid if it is ice. `None` for a form with no
    /// pond. Told by colour and not by brick, since a brick of a join is
    /// not a brick of its form's build; a patch whose water has been given
    /// the very colour of its sand would have its sand seen through as
    /// well. It depends on a form's spec and paint alone, which are both in
    /// [`DrawnFrom`].
    ///
    /// Water is seen through by the form's rule and not by its colour's
    /// alpha, being written to the game as glass whatever its colour (see
    /// `brz`). Every other brick seen through, a glazed form's panes among
    /// them, is seen through by its alpha (see [`seen_through`]), which a
    /// water's colour given an alpha is too.
    /// Count a change of how the form being edited is drawn that builds
    /// nothing and is not a change of its paint (its glass's or Canvas's
    /// Transparency, a pond frozen) as a change of what is in view
    /// ([`State::scene`]), which the frame draws the bricks again by.
    ///
    /// The user, 2026-11-24: "I cannot see any change in the editor/renderer
    /// to the transparency of glass when I increase or decrease the
    /// transparency slider. It suddenly changes transparency when the
    /// geometry changes". Such a change was left out of what a build is
    /// made from (`unbuilt`), as it should be, and so there was no build;
    /// a change of colours counts itself in `scene` where the panel makes
    /// it, and this one counted nowhere, so the frame never coloured the
    /// bricks again until something else did. MCP's `update_form` counts
    /// every change it makes, which is why the same change made there was
    /// seen at once. Asked once a frame, of the form being edited alone:
    /// the others are not changed by the panel.
    pub(super) fn note_look(&mut self) {
        let spec = self.full_spec();
        let look = (pane_alpha(&spec), water_of(&self.paint, &spec));
        if self.look != Some(look) {
            self.look = Some(look);
            self.scene += 1;
        }
    }

    pub fn waters(&self) -> Vec<Option<(crate::paint::Rgba, u8)>> {
        let spec = self.full_spec();
        std::iter::once((&self.paint, &spec)).chain(self.others.iter().map(|i| (&i.paint, &i.spec))).map(|(paint, spec)| water_of(paint, spec)).collect()
    }

    pub fn painted(&self) -> Vec<Painted> {
        self.painted_waiting(self.patience_ms, &|_| true, false).0
    }

    /// [`State::painted`] for the forms `want` says yes to (0 is the one
    /// being edited, then the others in order), and none of the others'
    /// bricks. The view makes its two sets again apart (see `lib.rs`): a
    /// touch of the brush on the form being edited coloured every brick of
    /// the others as well, to be thrown away.
    ///
    /// A form whose share of a join was coloured and sorted into tiles on
    /// the join's thread by what it is coloured by now is not coloured
    /// here: its drawing is given in its place, by the form's number (see
    /// `drawing`), and none of its bricks is in the list.
    pub fn painted_of(&self, want: &dyn Fn(usize) -> bool) -> (Vec<Painted>, Vec<Option<Arc<Drawing>>>) {
        self.painted_waiting(self.patience_ms, want, true)
    }

    /// [`State::painted`] with every join put together, however long that
    /// takes: for bricks that are copied or saved, which must be the
    /// joined ones and not the forms drawn apart while a join is put
    /// together behind the window (see `union_elsewhere`).
    pub fn painted_whole(&self) -> Vec<Painted> {
        self.painted_waiting(WHOLE_MS, &|_| true, false).0
    }

    /// Whether the forms are drawn joined (see [`State::painted`]): some
    /// form has a blend, and no form is being dragged, unless one is cut
    /// out of another, which is nothing without its cut.
    fn drawn_joined(&self, own: &Spec) -> bool {
        let specs = || std::iter::once(own).chain(self.others.iter().map(|o| &o.spec));
        !(specs().all(|spec| spec.blend.is_none()) || (self.moving && !specs().any(|spec| spec.carve)))
    }

    /// For each form (the one being edited, then the others), a print of
    /// the bricks a join gives it where the forms are drawn joined, and 0
    /// where each is drawn as its own: with [`State::drawn_from`], what the
    /// view compares to colour and give to the card again only the forms
    /// whose bricks changed. While forms are joined, every change to the
    /// workspace made every form's bricks again (`drawn_from` held the
    /// number of the change), and a plant arriving on a lawn of 770 was
    /// 4.7 million bricks coloured and taken in a frame. Asks for the join
    /// (see `pieces`), which [`State::painted`] then finds made.
    pub fn prints(&self) -> Vec<u64> {
        let spec = self.full_spec();
        if !self.drawn_joined(&spec) {
            return vec![0; 1 + self.others.len()];
        }
        let forms: Vec<Shown> = std::iter::once((&*self.built, &self.paint, self.bounds, self.place, &spec)).chain(self.others.iter().map(|i| (&*i.built, &i.paint, i.bounds, i.place, &i.spec))).collect();
        self.pieces(&forms, self.patience_ms).iter().map(|part| part.print).collect()
    }

    /// How the form being edited is coloured, for colouring it a part at a
    /// time (see `tiles::Parts`): brick by brick what [`State::painted`]
    /// gives for it. `None` where a brick's colour depends on more than
    /// the brick and its shade: forms drawn joined, whose bricks are the
    /// join's, and a Bricks form, each of whose bricks has its own colour
    /// and may stand a unit off its cells. (Neither is large: a join is
    /// made again whole at any change, and placed bricks are placed by
    /// hand.)
    pub fn own_painter(&self) -> Option<Painter> {
        let spec = self.full_spec();
        if spec.form == Form::Bricks || self.drawn_joined(&spec) {
            return None;
        }
        Some(Painter::of(&self.built, &self.paint, self.bounds, self.place, &spec, self.waters()[0]))
    }

    /// [`State::painted`], waiting `patience_ms` for a join, for the forms
    /// `want` says yes to; with `drawn`, a form's drawing in place of its
    /// bricks where it has one (see [`State::painted_of`]).
    fn painted_waiting(&self, patience_ms: f64, want: &dyn Fn(usize) -> bool, drawn: bool) -> (Vec<Painted>, Vec<Option<Arc<Drawing>>>) {
        let spec = self.full_spec();
        let forms: Vec<Shown> = std::iter::once((&*self.built, &self.paint, self.bounds, self.place, &spec)).chain(self.others.iter().map(|i| (&*i.built, &i.paint, i.bounds, i.place, &i.spec))).collect();
        // (room for them all at the start: grown as they came, a lawn's 1.5 million were copied over and over as the list doubled)
        let mut all = Vec::with_capacity(forms.iter().enumerate().filter(|(n, _)| want(*n)).map(|(_, form)| form.0.bricks.len()).sum());
        let colour_of = |form: usize, from: Option<usize>, brick: &CellBrick| colour_of(forms[form], from, brick);
        // Where a brick is drawn from, in units: its form's place, and for
        // a placed brick the unit it stands off the cells it is built on
        // (see `brickloft_core::bricks::Brick::odd`).
        let stands = |form: usize, from: Option<usize>| -> [i32; 3] {
            let (.., place, spec) = forms[form];
            let odd = from.filter(|_| spec.form == Form::Bricks).and_then(|n| spec.bricks.get(n)).map_or([0; 3], |b| b.odd());
            [0, 1, 2].map(|k| place[k] + odd[k])
        };
        // A brick of a blend or stripes cut where the colour changes along
        // it (see `drawing::cut`). (Each put straight into `all`: returned
        // as a list of its own, a lawn of 1.5 million bricks was as many
        // lists made and thrown away.)
        let cut = |form: usize, brick: &CellBrick, from: Option<usize>, colour: Option<crate::paint::Rgba>, at: [i32; 3], all: &mut Vec<Painted>| super::drawing::cut(forms[form], brick, from, colour, |piece, colour| all.push((piece, colour, form, at)));
        let mut drawings = vec![None; forms.len()];
        // (nothing joined: every form's bricks are its own, and there is nothing to put together)
        //
        // Nor while a form is being dragged, unless one is cut out of
        // another, which is nothing without its cut. Putting joined forms
        // together is done for the whole of each, and every brick of both
        // was then given to the graphics card again: with a tree in a lawn,
        // a hundred thousand bricks for every step of the drag, and the
        // tree followed the hand in jerks. The forms overlap on screen
        // while they move, which is where they are, and are one build
        // again the moment the drag ends.
        if !self.drawn_joined(&spec) {
            for (form, &(built, paint, bounds, place, spec)) in forms.iter().enumerate().filter(|(n, _)| want(*n)) {
                // (any form but placed bricks as the view colours the form being edited a part at a time, so that the two are one: see `own_painter`)
                if spec.form != Form::Bricks {
                    let painter = Painter::of(built, paint, bounds, place, spec, None);
                    for (n, brick) in built.bricks.iter().enumerate() {
                        painter.paint(brick, built.shades.get(n).copied().unwrap_or(0), |piece, colour| all.push((piece, colour, form, place)));
                    }
                    continue;
                }
                for (n, brick) in built.bricks.iter().enumerate() {
                    cut(form, brick, Some(n), colour_of(form, Some(n), brick), stands(form, Some(n)), &mut all);
                }
            }
            return (all, drawings);
        }
        let parts = self.pieces(&forms, patience_ms);
        // (what each form is coloured by now, which a drawing is used only if it was made by)
        let (waters, picked) = if drawn { (self.waters(), self.picked()) } else { Default::default() };
        for (form, &shown) in forms.iter().enumerate().filter(|(n, _)| want(*n)) {
            let part = &parts[form];
            if let Some(drawing) = part.drawing.as_ref().filter(|d| drawn && d.by == State::drawn_by(shown, form, &waters, &picked)) {
                drawings[form] = Some(drawing.clone());
                continue;
            }
            // (the pieces, then what is left of the cut bricks: as the join's thread coloured it, if by this paint)
            super::drawing::each_coloured(shown, part, |brick, colour, from| all.push((brick, colour, form, stands(form, from))));
        }
        (all, drawings)
    }

    /// Every form's parts on grids of their own, turned to follow a curved
    /// wall (see `brickloft_core::curved`), each with its bricks coloured
    /// as the form's others are, by their shades. Apart from
    /// [`State::painted`]'s bricks, which are all on their forms' grids:
    /// they are drawn as sets of their own (`lib.rs`) and written as grids
    /// of their own (`brz::prefab_with`). A join of forms takes no notice
    /// of them, as it takes none of a form on another grid.
    pub fn turned_painted(&self) -> Vec<TurnedPainted> {
        let spec = self.full_spec();
        let forms = std::iter::once((&*self.built, &self.paint, self.bounds, self.place, &spec)).chain(self.others.iter().map(|i| (&*i.built, &i.paint, i.bounds, i.place, &i.spec)));
        let mut all = Vec::new();
        for (form, (built, paint, bounds, place, spec)) in forms.enumerate().filter(|(_, f)| !f.0.turned.is_empty()) {
            let painter = Painter::of(built, paint, bounds, place, spec, None);
            for part in &built.turned {
                let mut bricks = Vec::with_capacity(part.bricks.len());
                for (b, shade) in part.bricks.iter().zip(&part.shades) {
                    painter.paint(b, *shade, |piece, colour| bricks.push((piece, colour)));
                }
                all.push(TurnedPainted { form, turn: [part.turn.x_axis.to_array(), part.turn.y_axis.to_array(), part.turn.z_axis.to_array()], at: part.at.to_array(), bricks });
            }
        }
        all
    }

    /// The parts on grids of their own of the forms Ctrl + C copies (see
    /// [`State::copied`]), each with its form numbered among them as there.
    pub fn turned_copied(&self) -> Vec<TurnedPainted> {
        let picked = self.picked();
        let numbers: Vec<Option<usize>> = picked.iter().scan(0, |next, p| Some(p.then(|| std::mem::replace(next, *next + 1)))).collect();
        self.turned_painted()
            .into_iter()
            .filter_map(|mut part| {
                part.form = numbers.get(part.form).copied().flatten()?;
                Some(part)
            })
            .collect()
    }
}

/// A form's part on a grid of its own, coloured (see
/// [`State::turned_painted`]): which form it is of, its grid's axes (x, y
/// and z, in the form's cells) and where its origin is in the form's
/// cells, and its bricks in its grid's cells with their colours.
#[derive(Clone, Debug)]
pub struct TurnedPainted {
    pub form: usize,
    pub turn: [[f64; 3]; 3],
    pub at: [f64; 3],
    pub bricks: Vec<(CellBrick, Option<crate::paint::Rgba>)>,
}

/// A brick's colour by its shade (`colour`), in its own colour `tint`
/// where it has one (glass drawn from a picture: see
/// `brickloft_core::glass::TINTED`), the shade's colour then giving only
/// how clear it is.
fn tinted(colour: Option<crate::paint::Rgba>, tint: Option<[u8; 3]>) -> Option<crate::paint::Rgba> {
    match (colour, tint) {
        (Some([.., alpha]), Some([r, g, b])) => Some([r, g, b, alpha]),
        (None, Some([r, g, b])) => Some([r, g, b, crate::paint::STAINED_ALPHA]),
        (colour, None) => colour,
    }
}
