//! A Landscape form's own work: its outline, the touches of its brush, Randomize and the plants it sets, its climate and the notes it gives.

use super::*;

/// What a change of a landscape's own settings sets beyond itself: worked
/// out here once, for the panel ([`State::change_landscape`]) and MCP's
/// `add_form` and `update_form` alike (docs/plan/extending.md, rule 8).
/// Each had its own copy, and they drifted: MCP froze a Winter pond only
/// when no colours were given with the change.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Followed {
    /// The climate, and why the ground's colours of the player's own were replaced by its.
    pub climate_note: Option<(brickloft_core::grass::land::Climate, String)>,
    /// The River width built, and why it is more than was asked.
    pub river_note: Option<(i32, String)>,
    /// The Shore width built, and why it is not what was asked.
    pub shore_note: Option<(i32, String)>,
    /// The River depth and Pond depth built, and why one is not what was asked.
    pub water_depth_note: Option<([i32; 2], String)>,
    /// Whether the Leaves tick changed, so the plants Randomize set follow it ([`State::soften`]).
    pub soft: bool,
}

/// What follows when a landscape's settings change from `was` to `grass`
/// (the caller's to call for a landscape only):
/// - another climate: its ground in that climate's colours, unless
///   `colours_set` (colours given with the change, or chosen by the form's
///   start), and its pond frozen in Winter and thawed out of it (the
///   setting, not the colours, is what the game is told);
/// - a River width under what the plates build, `asked` being the
///   settings as asked, before they were held: set to that, and why said (the user's rule: a
///   setting that falls back says what was built and why, and its control
///   is set to it; the user, 2026-11-20: "To make shores and beds have
///   plates, the minimum river width may be increased");
/// - a Shore width that is not whole studs: set to the
///   nearest that is, and why said, as the River width's;
/// - a River depth or Pond depth deeper than Max depth less where the
///   water stands lets it be: set to that, and why said, as the River
///   width's (a change of Max depth or of the water may set them so);
/// - the Leaves tick: told, for the caller to change the plants it set.
pub fn follow_landscape(was: &brickloft_core::grass::Grass, asked: &brickloft_core::grass::Grass, grass: &mut brickloft_core::grass::Grass, paint: &mut Paint, colours_set: bool) -> Followed {
    use brickloft_core::grass::land::Climate;
    let mut followed = Followed::default();
    if grass.climate != was.climate {
        if let Some((ground, own)) = (!colours_set).then(|| crate::paint::climate_colours(paint, was.climate, grass.climate)).flatten() {
            *paint = ground;
            followed.climate_note = own.then(|| (grass.climate, format!("The ground was in colours of your own; it is now in the {} climate's.", grass.climate.title())));
        }
        grass.frozen = grass.climate == Climate::Winter;
    }
    grass.river = grass.river.max(grass.clamped().river);
    let least = brickloft_core::grass::PLATE_RIVER;
    followed.river_note = (asked.river < least).then(|| (grass.river, format!("{}% was asked; {least}% is built, the narrowest river of studded plates: a stream's water is then a stud (five cells) across, so that its bed is whole plates.", asked.river)));
    grass.shore = grass.clamped().shore;
    followed.shore_note = (asked.shore != grass.shore).then(|| (grass.shore, format!("{} was asked; {} is built: the sand is whole studs, five microbricks each, to the nearest, so that it is whole plates.", asked.shore, grass.shore)));
    let held = grass.clamped();
    [grass.river_depth, grass.pond_depth] = [held.river_depth, held.pond_depth];
    let built = [grass.river_depth, grass.pond_depth];
    followed.water_depth_note = (built != [asked.river_depth, asked.pond_depth]).then(|| {
        let said: Vec<String> = [("River", asked.river_depth, built[0]), ("Pond", asked.pond_depth, built[1])].into_iter().filter(|(_, asked, built)| asked != built).map(|(which, asked, built)| format!("{which} depth {asked} was asked; {built} is built")).collect();
        (built, format!("{}: the ground may be dug {} below the level (Max depth), and the water stands {} below it, so it is no deeper than {}. Raise Max depth for deeper water.", said.join(", "), grass.depth, grass.water, grass.depth - grass.water))
    });
    followed.soft = grass.soft != was.soft;
    followed
}

/// Where a form standing at `place` (in units) stands once a landscape,
/// of studded plates, is on the world's stud grid: its own cells' stud grid
/// (cell multiples of 5, see `brickloft_core::grass::plated`) at whole
/// studs from the world's origin, 10 units, and its plates at whole plates
/// up, 4, each to the nearest. Any other form where it was.
///
/// The form's place and not its plates is what moves: the plates are laid
/// on the form's own grid, so that moving a landscape is the same bricks
/// wherever it stands, as moving any form is; a grid taken from where it
/// stands would lay other blocks, and so other ramps, each time it moved.
pub fn on_studs(spec: &Spec, place: [i32; 3]) -> [i32; 3] {
    if spec.form != Form::Landscape {
        return place;
    }
    let step = [2 * brickloft_core::studded::STUD, 2 * brickloft_core::studded::STUD, 2 * brickloft_core::studded::PLATE];
    [0, 1, 2].map(|k| (place[k] as f64 / step[k] as f64).round() as i32 * step[k])
}

/// Give a lawn the line it starts on if it has none: three points in a row
/// along x, a patch half as long again as it is wide (144 by 96, wide
/// enough for a usual hill in its middle under the slope at its edge: see
/// `brickloft_core::grass::USUAL_SIZE`), or as long as its stretch says,
/// as MCP gives it.
///
/// Where a landscape's edge is from its point `i`, of `points`, on its
/// ground `g`: along the way out of its outline at that point (between
/// the two sides that meet there), at the last covered cell, from outside
/// all it can reach inwards to its middle, and at the ground's height
/// there. Nothing for an outline of
/// fewer than three points, or where no cell along the way is covered.
///
/// Found by stepping along the way a half cell at a time, from the grown
/// slope's foot and the most the edge wobbles past it, which is a few
/// hundred cells asked of a table at most, once a build. (Worked out from
/// the outline, the edge would be the rounding, the wobble and the slope
/// done again here, and a second rule for one edge to keep the same as
/// the first.)
pub(super) fn edge_from(points: &[DVec3], i: usize, g: &brickloft_core::grass::Ground) -> DVec3 {
    let p = points;
    if p.len() < 3 || i >= p.len() {
        return DVec3::ZERO;
    }
    // (the outline's turn: anticlockwise has its outside on the right of each side)
    let area: f64 = (0..p.len()).map(|k| { let (a, b) = (p[k], p[(k + 1) % p.len()]); a.x * b.y - b.x * a.y }).sum();
    let out = |a: DVec3, b: DVec3| { let d = (b - a).truncate().normalize_or_zero(); let n = brickloft_core::DVec2::new(d.y, -d.x); if area >= 0.0 { n } else { -n } };
    let (before, after) = (p[(i + p.len() - 1) % p.len()], p[(i + 1) % p.len()]);
    let way = (out(before, p[i]) + out(p[i], after)).normalize_or_zero().extend(0.0);
    let middle = p.iter().fold(DVec3::ZERO, |a, q| a + *q) / p.len() as f64;
    let (outmost, inmost) = (g.grown() + brickloft_core::grass::WOBBLE + 2.0, (p[i] - middle).truncate().length());
    let covered = |t: f64| { let at = p[i] + way * t; g.at(at.x.floor() as i32, at.y.floor() as i32).is_some_and(|place| place.covered) };
    // (in half cells, from outside in: the first covered is the edge)
    let steps = ((outmost + inmost) * 2.0).ceil() as i32;
    let Some(t) = (0..=steps).map(|k| outmost - k as f64 * 0.5).find(|t| covered(*t)) else { return DVec3::ZERO };
    // (On its point, or at the grown slope's foot, where the edge found is
    // within a cell of either: whether a cell is covered goes by its middle,
    // so the last covered step may be up to a cell off the line the edge
    // follows, and a dot a cell off its point on a landscape nobody changed
    // reads as moved.)
    let t = if covered(0.0) && t.abs() < 1.0 { 0.0 } else if (t - g.grown()).abs() < 1.0 { g.grown() } else { t };
    // (and as high as the ground is there: at the foot of the slope grown round a dug landscape, which is as deep as it was dug, drawn at the lawn's level it stood that far above its edge)
    let at = p[i] + way * t;
    let height = g.at(at.x.floor() as i32, at.y.floor() as i32).map_or(0.0, |place| place.height);
    way * t + DVec3::Z * height
}

/// How far past the size a new landscape is to be its starting dots are
/// spread, where its edge is rounded: see [`lay_lawn`].
pub(super) const LAWN_SPREAD: f64 = 1.1;

/// The Curviness from which a landscape's corners are wholly rounded (see
/// `brickloft_core::grass::Grass::curvy`): below it they round off by
/// degrees, and the dots are spread by as much less.
pub(super) const ROUNDED_FROM: f64 = 30.0;

/// A landscape is the area inside its dots (the user, 2026-11-19: never a
/// strip along a line): given one point, four dots round it, 238 by 158
/// apart where its edge is rounded, so that its edge, rounded inside them,
/// makes it 216 by 144, the size a new lawn is to be ([`LAWN_START`] times
/// `brickloft_core::grass::USUAL_SIZE`'s); 216 by 144 where it is square.
/// One given a reach, as MCP may give one, is the strip or the outline it
/// describes, made an area by its dots
/// (`brickloft_core::spec::landscape_area`).
/// How many times the lawn of `brickloft_core::grass::USUAL_SIZE` a new
/// landscape is each way: 144 by 96 was the start until 2026-11-22, when
/// the user asked for "a bigger starting lawn". Area Size grows it from
/// there (see [`scale_area`]).
pub const LAWN_START: f64 = 1.5;

pub(crate) fn lay_lawn(spec: &mut Spec) {
    if spec.points.len() < 2 {
        let at = spec.points.first().copied().unwrap_or(cell(0.0, 0.0, 0.0));
        if spec.radius > 0.0 {
            let long = if spec.stretch.x > 1.0 { spec.radius * spec.stretch.x } else { brickloft_core::grass::USUAL_LINE };
            spec.points = vec![at - DVec3::X * long.round(), at, at + DVec3::X * long.round()];
            spec.closed = false;
        } else {
            // (spread a tenth past the size it is to be, 144 by 96: the edge is rounded inside the four dots, and with them that far apart it was 131 by 87, a tenth short each way; the user asked for it "slightly wider", 2026-11-20. By less where the edge is less rounded, and not at all where it is square, as MCP's lawn starts: a square edge runs through the dots.)
            let spread = 1.0 + (LAWN_SPREAD - 1.0) * (spec.grass.curvy as f64 / ROUNDED_FROM).clamp(0.0, 1.0);
            // (and half as large again each way as it was, the user, 2026-11-22: "a bigger starting lawn")
            let (wide, deep) = (((brickloft_core::grass::USUAL_LINE + brickloft_core::grass::USUAL_SIZE.1) * spread * LAWN_START).round(), (brickloft_core::grass::USUAL_SIZE.1 * spread * LAWN_START).round());
            spec.points = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].iter().map(|(x, y)| at + DVec3::new(x * wide, y * deep, 0.0)).collect();
            (spec.closed, spec.protrude) = (true, true);
        }
    }
    spec.stretch = DVec3::ONE;
    brickloft_core::spec::landscape_area(spec);
}

/// Move a landscape's dots and the touches of its brush out from their
/// middle, or in, by its Area Size over `was` (see
/// `brickloft_core::grass::Grass::area`), each touch's range with them, so
/// that the whole landscape is that much larger or smaller and keeps its
/// shape; heights are left alone. Not rounded to the cells: a slider
/// dragged moves them a little at every frame, and rounding each time
/// would drift them off the shape. Shared by the panel
/// ([`State::change_landscape`]) and MCP's `add_form` and `update_form`.
pub fn scale_area(spec: &mut Spec, was: i32) {
    let now = spec.grass.area;
    if now == was || was <= 0 || spec.points.is_empty() {
        return;
    }
    let by = now as f64 / was as f64;
    let (lo, hi) = spec.points.iter().fold((DVec3::MAX, DVec3::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
    let middle = 0.5 * (lo + hi);
    let out = |p: DVec3| DVec3::new(middle.x + (p.x - middle.x) * by, middle.y + (p.y - middle.y) * by, p.z);
    for p in &mut spec.points {
        *p = out(*p);
    }
    for (at, pull) in &mut spec.pulls {
        *at = out(*at);
        pull.x *= by;
    }
}

/// The least time between two waves of forms built behind the window
/// given their bricks (see [`State::build_owed`]). Each wave of a
/// landscape's plants is its lawn coloured and given to the card again,
/// which is a frame of a few hundred milliseconds on a lawn of 1000 by
/// 800; a wave a second keeps those few, and a plant is seen at most a
/// second or so after it was built.
#[cfg(not(target_arch = "wasm32"))]
pub const WAVE_MS: f64 = 1000.0;

impl State {
    /// The mark Randomize puts on a plant it sets down, in the plant's
    /// `weights`: [`MADE`], and two numbers worked out from everything
    /// about the plant as it was set down (its settings, its colours, and
    /// where it stands from the lawn's place).
    ///
    /// This is how the next Randomize knows which plants to take away:
    /// those whose mark still agrees with what they are. A plant the user
    /// has moved, resized, recoloured or changed in any way no longer
    /// agrees and is the user's, as one added by hand is, which has no
    /// mark at all. Moving the lawn and its plants together changes none
    /// of them. The other way was a list of the plants made, kept by the
    /// editor: a list is forgotten by a save, a copy and a paste, and has
    /// to be kept in step with every undo, where a mark is part of the
    /// form and goes wherever the form goes.
    ///
    /// After the two numbers, where it stands from the lawn's place, in
    /// units, written out: what says which lawn it is of once it has been
    /// changed and the two numbers no longer agree (see
    /// [`State::set_by_randomize`]). A mark of the first three alone, set
    /// before 2026-11-22, is no mark ([`State::marked_at`]).
    pub(super) fn mark_of(spec: &Spec, paint: &Paint, from_lawn: [i32; 3]) -> Vec<f64> {
        let plain = Spec { weights: Vec::new(), grid: LEVEL, grid_at: [0.0; 3], on_grid: 0, group: 0, ..spec.clone() };
        let text = format!("{}|{:?}|{:?}|{:?}", brickloft_core::report::spec_text(&plain), paint.mode, paint.colours, from_lawn);
        // (FNV-1a, 64 bits: http://www.isthe.com/chongo/tech/comp/fnv/ ; in two halves, each a whole number a save writes exactly)
        let hash = text.bytes().fold(0xcbf29ce484222325u64, |hash, byte| (hash ^ byte as u64).wrapping_mul(0x100000001b3));
        vec![MADE, (hash >> 32) as f64, (hash & 0xffff_ffff) as f64, from_lawn[0] as f64, from_lawn[1] as f64, from_lawn[2] as f64]
    }

    /// Give every plant Randomize set on the lawn being edited, and that has
    /// not been changed since, leaves walked through or not as the lawn's
    /// **Leaves can be walked through in the game** says
    /// (`brickloft_core::grass::Grass::soft`), each still marked as made,
    /// so that the next Randomize still takes it away. A plant the user has
    /// changed is the user's, and keeps its own tick. Returns how many were
    /// changed. Nothing is built again: the tick changes what the game's
    /// file says of a brick, not where any is.
    pub fn soften_plants(&mut self) -> usize {
        let (lawn, soft) = (self.place, self.spec.grass.soft);
        let mut forms: Vec<(Spec, Paint, [i32; 3])> = self.others.iter().map(|other| (other.spec.clone(), other.paint.clone(), other.place)).collect();
        let changed = State::soften(&mut forms, lawn, soft);
        for (other, (spec, _, _)) in self.others.iter_mut().zip(forms) {
            other.spec = spec;
        }
        if changed > 0 {
            self.scene += 1;
        }
        changed
    }

    /// [`State::soften_plants`] over a list of forms as MCP has them: the
    /// plants made for the lawn standing at `lawn` are given leaves walked
    /// through if `soft`, and marked again.
    pub fn soften(forms: &mut [(Spec, Paint, [i32; 3])], lawn: [i32; 3], soft: bool) -> usize {
        let mut changed = 0;
        for (spec, paint, place) in forms.iter_mut().filter(|(spec, paint, place)| spec.tube != soft && State::is_made(spec, paint, *place, lawn)) {
            spec.tube = soft;
            spec.weights = State::mark_of(spec, paint, [0, 1, 2].map(|k| place[k] - lawn[k]));
            changed += 1;
        }
        changed
    }

    /// Whether a form is a plant Randomize set down that has not been changed since (see [`State::mark_of`]).
    pub(super) fn is_made(spec: &Spec, paint: &Paint, place: [i32; 3], lawn: [i32; 3]) -> bool {
        State::marked_at(spec).is_some() && spec.weights == State::mark_of(spec, paint, [0, 1, 2].map(|k| place[k] - lawn[k]))
    }

    /// Where a plant bearing Randomize's mark was set from its lawn's
    /// place, as the mark says ([`State::mark_of`]); `None` for any other
    /// form or plant. A mark of three numbers, from a save of before
    /// 2026-11-22 when the mark did not yet say where the plant stands, is
    /// none: that plant is the user's, as one added by hand is. The editor
    /// knew it by the box of the lawn's bricks until 2026-11-22; the user
    /// asked that old save formats cost the code nothing ("don't sacrifice
    /// cleaning up the codebase for the sake of compatibility with older
    /// save formats", docs/plan/extending.md, rule 15), and no release
    /// has written one.
    fn marked_at(spec: &Spec) -> Option<[i32; 3]> {
        match spec.weights[..] {
            [made, _, _, x, y, z] if made == MADE && spec.form == Form::Tree => Some([x as i32, y as i32, z as i32]),
            _ => None,
        }
    }

    /// A plant as the editor starts one of its kind, at a size and seed
    /// of its own, in the set of its kind's colours that goes with the
    /// lawn's `season` (the number of the lawn's own set: Lawn, Meadow,
    /// Dry, Autumn, Winter).
    ///
    /// (It made a whole `State` for each plant, to have its usual settings:
    /// a landscape of 48 plants made 48 editors. It is the same plant made
    /// from what `State::usual_tree` is made of: see the test
    /// `a_plant_randomize_sets_down_is_the_plant_a_whole_editor_made`.)
    pub(super) fn plant_form(kind: brickloft_core::tree::Kind, height: f64, spread: f64, seed: u64, season: usize) -> (Spec, Paint) {
        use brickloft_core::tree::{Kind, KINDS};
        let mut spec = Spec { form: Form::Tree, points: usual_points(Menu::Plant, 0.0).0, ..Spec::default() };
        usual_plant(&mut spec, kind);
        (spec.tree.seed, spec.rise, spec.radius) = (seed, Some(height), spread);
        let sets = crate::paint::palettes(KINDS[kind as usize].1);
        // which of the kind's sets: one of those its season has (see `season_sets`), by its seed
        let set = match season_sets(kind, season) {
            [] => seed as usize % sets.len(),
            some => some[(seed / 7) as usize % some.len()],
        };
        // (as full of leaf as they come: in scale with a lawn a tree is half its usual size or less, and its leaves are fewer for it)
        // (and a kapok, the jungle's canopy, whose crown closes over it)
        if matches!(kind, Kind::Oak | Kind::Beech | Kind::Willow | Kind::Kapok) {
            spec.tree.fullness = 100;
        }
        // (in winter the broadleaf trees are bare)
        if season == 4 && matches!(kind, Kind::Oak | Kind::Beech | Kind::Birch | Kind::Willow) {
            spec.tree.extras = true;
        }
        (spec, Paint { mode: crate::paint::Mode::Pattern, colours: sets[set.min(sets.len() - 1)].to_vec(), ..Paint::default() })
    }

    /// Set down the plants that belong on the lawn being edited as its
    /// ground now is, from `seed`, in its climate's flora and colours:
    /// Randomize's second half, and all of what a change of climate does
    /// to a landscape's plants ([`State::replant`]). The plants the last
    /// Randomize made, and has not seen changed, are taken away first
    /// ([`State::is_made`]). Returns each plant set down, and how many
    /// were taken away. The new plants have no bricks, and are built
    /// behind the window ([`State::build_owed`]).
    fn plant_lawn(&mut self, seed: u64) -> Result<(Vec<(brickloft_core::tree::Kind, [i32; 3], f64, f64)>, usize), String> {
        let planting = self.planting_now(seed).map(|planting| {
            let plants = sown(&self.spec, &planting);
            (planting, plants)
        });
        self.set_plants(seed, planting)
    }

    /// [`State::plant_lawn`] with the plants found already, `planting`
    /// (from `seed`) and each made a form by [`sown`], or why none could
    /// be: found and made behind the window by a Randomize (see
    /// `randomize`).
    pub(super) fn set_plants(&mut self, seed: u64, planting: Result<(brickloft_core::grass::land::Planting, Vec<Sown>), String>) -> Result<(Vec<(brickloft_core::tree::Kind, [i32; 3], f64, f64)>, usize), String> {
        // the plants the last Randomize made, and has not seen changed, go
        let lawn = self.place;
        let before = self.others.len();
        self.others.retain(|other| !State::is_made(&other.spec, &other.paint, other.place, lawn));
        let replaced = before - self.others.len();
        // (and the builds of the last plants still under way stop: see `owed`)
        self.owed = None;
        // and those that belong on this ground are set down
        let (planting, sown) = planting?;
        // (planted on the ground the settings now lay: nothing for `settle_ground` to follow, and no ground worked out again to find so)
        self.ground_for = Some((self.spec.grass, self.spec.pulls.clone()));
        // (a bound that left plants out says so, and how many: the user, 2026-11-21, "The user should also be warned if bricks are not placed because of a cap")
        self.planting_note = held_note(&planting, &self.most_plant_bricks.1).map(|note| (seed, note));
        let mut plants = Vec::with_capacity(sown.len());
        for Sown { spec, paint, from_lawn, kind, height, spread } in sown {
            let place = [0, 1, 2].map(|k| lawn[k] + from_lawn[k]);
            plants.push((kind, place, height, spread));
            self.others.push(Item { spec, paint, place, built: Default::default(), bounds: None, picked: false, owed: true });
        }
        Ok((plants, replaced))
    }
}

/// Which of a kind's sets of colours ([`crate::paint::palettes`]) a
/// landscape in `season` (the number of the lawn's set: Lawn, Meadow, Dry,
/// Autumn, Winter, ...) chooses among for each plant, by its seed: the
/// climate's own colours for that kind, and none from another season
/// (the user, 2026-11-22: "Colour coordination follows the Climate setting
/// value"). Empty for a kind whose sets are colours of flower or of a
/// variety, any of which suits any climate it grows in.
///
/// A pine under snow or in frost in winter, and in the green of a spruce
/// or, one in four, a blue spruce otherwise; a Scots pine in its own or
/// under snow; an oak in early or late autumn gold, a beech in its
/// copper, a birch in its gold and a willow in its yellow in autumn, and
/// in summer green otherwise, a beech one in eight a copper beech, the
/// purple-leaved beech of parks and old estates; a cherry in any of its
/// four blossoms, but in its autumn leaf in autumn and white under snow
/// (in its summer leaf a cherry 45 tall is dark branches with a few
/// leaves on them, which among birches read as a dead tree); a hydrangea
/// white under snow.
pub(super) fn season_sets(kind: brickloft_core::tree::Kind, season: usize) -> &'static [usize] {
    use brickloft_core::tree::Kind;
    match (kind, season) {
        (Kind::Pine, 4) => &[1, 3],
        (Kind::Pine, _) => &[0, 0, 0, 2],
        (Kind::ScotsPine, 4) => &[1],
        (Kind::ScotsPine, _) => &[0],
        (Kind::Oak, 3) => &[1, 2],
        (Kind::Beech | Kind::Birch, 3) => &[1],
        (Kind::Willow, 3) => &[2],
        (Kind::Beech, _) => &[0, 0, 0, 0, 0, 0, 0, 3],
        (Kind::Oak | Kind::Birch | Kind::Willow, _) => &[0],
        (Kind::Cherry, 3) => &[5],
        (Kind::Cherry, 4) => &[2],
        (Kind::Cherry, _) => &[0, 1, 2, 3],
        (Kind::Hydrangea, 4) => &[2],
        _ => &[],
    }
}

/// A plant as Randomize sets it down on a lawn, made by [`sown`]: its
/// settings, marked as made ([`State::mark_of`]), its colours, where it
/// stands from the lawn's place, in units, and what Randomize says of it.
pub(super) struct Sown {
    pub(super) spec: Spec,
    pub(super) paint: Paint,
    pub(super) from_lawn: [i32; 3],
    pub(super) kind: brickloft_core::tree::Kind,
    height: f64,
    spread: f64,
}

/// The plants of `planting` made forms for the lawn whose spec is `lawn`:
/// on its grid, in its climate's season, leaves walked through as it says,
/// each marked. A pure function of the two, so that a Randomize makes
/// them on its thread with the rest of the landscape (`randomize::compose`):
/// made in the frame the landscape came, the 769 plants' marks (each its
/// settings written out and hashed) were some 30 ms of it (finish42).
pub(super) fn sown(lawn: &Spec, planting: &brickloft_core::grass::land::Planting) -> Vec<Sown> {
    // (the season its plants are in: its climate's, an autumn's trees in their autumn colours where a kind has them, a winter's pines under snow; it was the ground's colours' set, which was chosen apart from the climate)
    let season = crate::paint::grass_set_of(lawn.grass.climate);
    let mut sown = Vec::with_capacity(planting.plants.len());
    for planted in &planting.plants {
        // (no flowers or fungi under snow)
        use brickloft_core::tree::Category;
        if season == 4 && matches!(planted.kind.plant().category, Category::Flower | Category::Fungi) {
            continue;
        }
        let (mut spec, paint) = State::plant_form(planted.kind, planted.height, planted.spread, planted.seed, season);
        // (its own fullness, count and bend, drawn within its kind's by `land::planting` (an oak, a beech, a willow and a kapok 85 to 100, nearly as full of leaf as they come, see `land::limits`), a Joshua tree's trunk, its trunk's width, its extras, and its ivy and how far that has grown)
        (spec.tree.fullness, spec.tree.count, spec.tree.bend, spec.tree.trunk) = (planted.fullness, planted.count, planted.bend, planted.trunk);
        (spec.tree.girth, spec.tree.ivy, spec.tree.growth, spec.tree.stems) = (planted.girth, planted.ivy, planted.growth, planted.stems);
        // (in winter the broadleaf trees are bare whatever was drawn: see `plant_form`)
        spec.tree.extras |= planted.extras;
        // on the lawn's grid, joined into the lawn with a sharp crease, its foot a cell into the soil where it stands
        (spec.grid, spec.grid_at, spec.on_grid, spec.blend) = (lawn.grid, lawn.grid_at, lawn.on_grid, Some(0.0));
        // (its leaves walked through or not as the landscape says, see `Grass::soft`)
        spec.tube = lawn.grass.soft;
        let from_lawn = [2 * planted.cell[0], 2 * planted.cell[1], 2 * (planted.top - 1 + planted.lift)];
        spec.weights = State::mark_of(&spec, &paint, from_lawn);
        sown.push(Sown { spec, paint, from_lawn, kind: planted.kind, height: planted.height, spread: planted.spread });
    }
    sown
}

impl State {
    /// Plant the landscape being edited again for the climate it now has,
    /// on its ground as it is, from the seed of its last Randomize: what a
    /// change of climate does (the user, 2026-11-21, "Changing the Climate
    /// should also update all plants colours to follow ... Just trigger
    /// randomization on a new Climate"). Only a landscape that has plants
    /// Randomize set and nobody has changed is planted again: those are
    /// replaced, and plants the user changed or added stay. A bare lawn
    /// takes the climate's colours and nothing more. The ground is not
    /// composed again, so its hills, ponds and river stay where they are.
    ///
    /// Not a step of its own: it belongs to the change of climate that
    /// asked for it, and one Ctrl + Z takes both back. Returns how many
    /// plants were set down, or `None` if there was nothing to replant.
    pub fn replant(&mut self) -> Option<usize> {
        let (lawn, seed) = (self.place, self.spec.grass.landscape);
        if !self.is_grass() || seed == 0 || !self.others.iter().any(|other| State::is_made(&other.spec, &other.paint, other.place, lawn)) {
            return None;
        }
        let (plants, _) = self.plant_lawn(seed).ok()?;
        self.scene += 1;
        self.randomized = Some(self.snapshot());
        Some(plants.len())
    }

    /// Plant the landscape being edited again ([`State::replant`]) if a
    /// change of its settings has moved or taken away ground that a plant
    /// Randomize set stands on (the user, 2026-11-22: a Floating island
    /// "leaves some plants hovering in thin air around the land. This
    /// could easily be fixed by triggering a re-randomization on/after
    /// floating island change"). Plants the user changed or added stay,
    /// wherever they are. The ground is not composed again.
    ///
    /// Asked of the ground and not of which setting changed: Floating
    /// island and Sloped edge take away or add the slope at the edge;
    /// its steepness, Curviness, Roughness, the seed (the edge's wobble)
    /// and Style move cells of the ground up or down; and a setting that
    /// moves no ground a plant stands on (Protrusion, which only hangs
    /// the underside lower) replants nothing, and the plants being built
    /// go on. A list of settings would be kept in step with every rule of
    /// the ground by hand. The cost is the ground worked out once (as a
    /// planting works it out) when a change is let go of (see
    /// [`State::settle_ground`]), and only on a lawn Randomize planted.
    ///
    /// `was` is where the lawn stood before the change: another style
    /// puts it on the world's studs ([`follow_landscape`]), and the plants
    /// Randomize set on it go with it, so that each still stands where its
    /// mark says and is still known.
    ///
    /// Not a step of its own, as with a climate: one Ctrl + Z takes back
    /// the change and the planting. Returns how many plants were set
    /// down, or `None` if none needed to be.
    pub fn follow_ground(&mut self, was: [i32; 3]) -> Option<usize> {
        if !self.is_grass() {
            return None;
        }
        let by = [0, 1, 2].map(|k| self.place[k] - was[k]);
        if by != [0; 3] {
            for other in self.others.iter_mut().filter(|other| State::marked_from(&other.spec, other.place, was)) {
                other.place = [0, 1, 2].map(|k| other.place[k] + by[k]);
            }
            self.scene += 1;
        }
        if self.plants_stand() {
            return None;
        }
        self.replant()
    }

    /// [`State::follow_ground`] once the landscape's settings or its
    /// touches have changed and the change is let go of (`settled`: no
    /// button of the mouse held, so that a slider dragged, or a stroke of
    /// the brush, is followed once, at its end, and is one step to undo
    /// with the planting). Called by the panel each frame; costs a
    /// comparison unless the settings or the touches changed.
    /// (The touches too since quick54: a stroke that left a plant
    /// Randomize set off the ground, or under water, left it there until
    /// the next change of a setting.)
    pub fn settle_ground(&mut self, settled: bool) {
        if !settled || self.ground_for.as_ref().is_some_and(|(grass, pulls)| *grass == self.spec.grass && *pulls == self.spec.pulls) {
            return;
        }
        // (the first since the form was loaded only notes them: see `load_spec`)
        if self.ground_for.replace((self.spec.grass, self.spec.pulls.clone())).is_some() {
            self.follow_ground(self.place);
        }
    }

    /// Whether every plant Randomize set on the lawn being edited, and
    /// nobody has changed, stands on the lawn's ground as its settings now
    /// lay it: its foot in the soil a cell under the top of a covered cell
    /// with no water on it, where [`sown`] sets it (a bracket fungus, up a
    /// trunk, over it).
    fn plants_stand(&self) -> bool {
        let lawn = self.place;
        let mut made = self.others.iter().filter(|other| State::is_made(&other.spec, &other.paint, other.place, lawn)).peekable();
        if made.peek().is_none() {
            return true;
        }
        // (the ground the planting is found on: see `planting_now`; the one the lawn's last build kept, where it is of this lawn as it is now, so that the end of a stroke of the brush does not lay the lawn out again)
        let lawn_spec = fitted(self.most_cells, &self.full_spec());
        let Some(ground) = brickloft_core::spec::kept_lawn_ground(&lawn_spec).or_else(|| brickloft_core::spec::lawn_ground(&lawn_spec).map(std::sync::Arc::new)) else { return true };
        made.all(|other| {
            let at = [0, 1, 2].map(|k| other.place[k] - lawn[k]);
            ground.at(at[0].div_euclid(2), at[1].div_euclid(2)).is_some_and(|place| {
                let foot = 2 * (place.top - 1);
                place.covered && place.water.is_none() && if other.spec.tree.kind == brickloft_core::tree::Kind::Bracket { at[2] >= foot } else { at[2] == foot }
            })
        })
    }

    /// Whether `spec` at `place` is a plant Randomize set on a lawn
    /// standing at `lawn`, where it set it: its mark says so, changed
    /// since or not ([`State::mark_of`]).
    pub fn marked_from(spec: &Spec, place: [i32; 3], lawn: [i32; 3]) -> bool {
        State::marked_at(spec).is_some_and(|from| (0..3).all(|k| place[k] - from[k] == lawn[k]))
    }

    /// Whether `other` is a plant Randomize set on the lawn being edited,
    /// changed since or not: it bears Randomize's mark ([`MADE`] first in
    /// its `weights`, which no control of a plant changes, and where it
    /// stands from the lawn's place last: [`State::marked_at`]), and stands
    /// where Randomize set it from this lawn's place, as its mark says
    /// ([`State::mark_of`]). The rest of the mark says whether it is as it
    /// was set down ([`State::is_made`]). A plant added by hand has no mark. One copied
    /// and pasted keeps it, as it keeps everything else of the plant it
    /// was copied from, and is not where the mark says.
    ///
    /// The plant's own mark says which lawn, and not the lawn's bricks.
    /// It was "within the box of the lawn's bricks", and a Floating
    /// island, which takes away the slope at the lawn's edge, shrank the
    /// box: the plants that had stood on the slope were left out of it,
    /// and Clear plants left them hanging in the air (the user,
    /// 2026-11-22). The other way weighed, the cells of the lawn's ground
    /// as its settings lay them, shrink with the island too. A plant moved by
    /// hand, whose place no longer agrees with its mark, is still the
    /// lawn's where it stands within the box of its bricks.
    fn set_by_randomize(&self, other: &Item) -> bool {
        if State::marked_at(&other.spec).is_none() {
            return false;
        }
        State::marked_from(&other.spec, other.place, self.place) || self.bounds.is_some_and(|(lo, hi)| (0..2).all(|k| (2 * lo[k]..=2 * hi[k]).contains(&(other.place[k] - self.place[k]))))
    }

    /// How many plants Randomize set on the lawn being edited, changed or not.
    pub fn randomized_plants(&self) -> usize {
        if !self.is_grass() {
            return 0;
        }
        self.others.iter().filter(|other| self.set_by_randomize(other)).count()
    }

    /// Take away every plant Randomize set on the lawn being edited, those
    /// the user has changed since among them, and leave the plants added
    /// by hand (the user, 2026-11-21: "There should also be a 'Clear
    /// Plants' button for Landscape"). Those still being built stop. One
    /// step to undo. Returns how many went.
    pub fn clear_plants(&mut self) -> usize {
        if !self.is_grass() {
            return 0;
        }
        self.catch_up();
        self.record();
        let before = self.others.len();
        let others = std::mem::take(&mut self.others);
        self.others = others.into_iter().filter(|other| !self.set_by_randomize(other)).collect();
        let gone = before - self.others.len();
        // (what was being built for them stops; any other form still owed its bricks is begun again at the next frame)
        (self.owed, self.planting, self.randomized, self.planting_note) = (None, None, None, None);
        self.scene += 1;
        gone
    }

    /// Build the forms that were set down without bricks, many at once on
    /// threads of their own, and put each one's bricks in place when they
    /// are ready. Returns whether any were this time. Called once a frame:
    /// it waits for nothing, and takes whatever has come since the last.
    ///
    /// Many at once, a thread a core, with each plant's own build on one
    /// thread until fewer are left than cores (see `owed`): most plants
    /// are small, and a small build gains little from sharing its work
    /// out, where sixteen of them side by side gain sixteen times.
    ///
    /// The builds are one job with one progress bar ([`State::jobs`]):
    /// how many of the forms are built, and how far those under way have
    /// got, out of how many there were when the first was begun.
    ///
    /// Forms built while a join is being put together behind the window
    /// are held until it has come, and then given their bricks together
    /// (see `owed::Owed::arrived`). A landscape's plants are joined to its
    /// lawn, and each arrival began the join of the lawn and every plant
    /// again, stopping the one under way: on a lawn of 770 plants the join
    /// came only once the last had arrived. Held, the plants come in
    /// waves a join apart, and at least [`WAVE_MS`] apart, and each join
    /// is finished.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn build_owed(&mut self) -> bool {
        self.settle_owed_now(false)
    }

    /// [`State::build_owed`], giving the forms held their bricks, join or
    /// none, if `all`.
    #[cfg(not(target_arch = "wasm32"))]
    fn settle_owed_now(&mut self, all: bool) -> bool {
        let mut arrived = false;
        // (a join that has come is told of first, here, and taken as the workspace's, so that what was held for it is settled now and drawn on it: see `stand_in`)
        if self.poll_join() {
            self.prints();
        }
        let joining = self.joining.borrow().as_ref().is_some_and(|j| j.ready.is_none());
        // (the plants drawn apart forgotten once a join covers them: one has come and is the workspace's, and none is under way)
        if !joining && !self.apart.is_empty() && !self.joins.borrow().as_ref().is_some_and(|(.., stand_in)| *stand_in) {
            self.apart.clear();
        }
        if let Some(mut owed) = self.owed.take() {
            // (and a wave at most a second: each is the lawn's bricks coloured and given to the card again, a few hundred milliseconds of one frame)
            let due = all || (!joining && crate::now_ms() - owed.settled_ms >= WAVE_MS);
            for (asked, result) in owed.arrived(due) {
                arrived |= Self::settle_owed(&mut self.others, &mut self.apart, asked, result);
            }
            // (forms set down since it began, which it is not building, begin it again with them: what it has built is kept)
            let left = self.owed();
            if !owed.finished() && left > 0 && left <= owed.unanswered() {
                if let Some(planting) = &self.planting {
                    // (those held are built)
                    let done = planting.total.saturating_sub(left) as f64 + owed.held() as f64 + owed.under_way();
                    planting.progress.reach(done / planting.total.max(1) as f64);
                }
                self.owed = Some(owed);
            }
        }
        if arrived {
            self.scene += 1;
        }
        if self.owed.is_none() {
            if self.others.iter().any(|item| item.owed) {
                self.owed = Some(owed::Owed::start(self.owed_in_order()));
                if self.planting.is_none() {
                    self.planting = Some(Planting { progress: Progress::new(), began_ms: crate::now_ms(), total: self.owed() });
                }
            } else {
                (self.planting, self.randomized) = (None, None);
            }
        }
        arrived
    }

    /// The forms set down without bricks, as the workspace holds each and
    /// as it is built, the largest first: the last to begin are then the
    /// quickest, and the cores are not left idle at the end while one
    /// large tree is built on one of them. By height times spread, which
    /// orders plants as their surface does; a form that is no plant last.
    #[cfg(not(target_arch = "wasm32"))]
    fn owed_in_order(&self) -> Vec<(Spec, Spec, Paint)> {
        let size = |spec: &Spec| if spec.form == Form::Tree { spec.rise.unwrap_or(0.0) * spec.radius } else { 0.0 };
        let mut forms: Vec<(Spec, Spec, Paint)> = self.others.iter().filter(|item| item.owed).map(|item| (item.spec.clone(), fitted(self.most_cells, &item.spec), item.paint.clone())).collect();
        forms.sort_by(|a, b| size(&b.0).total_cmp(&size(&a.0)));
        forms.dedup_by(|a, b| a.0 == b.0);
        forms
    }

    /// Give the bricks of a build of `asked` to every form waiting for
    /// them that is still `asked`, and keep them as drawn apart in `apart`
    /// (see [`State::stand_in`]). Returns whether any was.
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn settle_owed(others: &mut [Item], apart: &mut std::collections::HashMap<usize, (Arc<Built>, Arc<Part>)>, asked: &Spec, result: Result<(Built, Part), BuildError>) -> bool {
        // (a plant that could not be built has no bricks, and says why when it is chosen and built as the form being edited)
        let (built, part) = result.map_or((Built::default(), None), |(built, part)| (built, Some(part)));
        let built = Arc::new(built);
        let mut any = false;
        for item in others.iter_mut().filter(|item| item.owed && item.spec == *asked) {
            (item.bounds, item.built, item.owed) = (bounds_of(&built), built.clone(), false);
            any = true;
        }
        if let Some(part) = part.filter(|_| any) {
            apart.insert(Arc::as_ptr(&built) as usize, (built, Arc::new(part)));
        }
        any
    }

    /// [`State::build_owed`] where there are no threads: one form a frame, here.
    #[cfg(target_arch = "wasm32")]
    pub fn build_owed(&mut self) -> bool {
        let most = self.most_cells;
        let Some(item) = self.others.iter_mut().find(|item| item.owed) else { return false };
        let built = build(&fitted(most, &item.spec)).unwrap_or_default();
        (item.bounds, item.built, item.owed) = (bounds_of(&built), std::sync::Arc::new(built), false);
        self.scene += 1;
        true
    }

    /// Build every form that was set down without bricks, here and now:
    /// before the workspace is saved or copied, which need every brick.
    /// Returns whether any were built. As [`State::build_owed`] builds
    /// them, many at once, and waiting for them here.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn build_owed_now(&mut self) -> bool {
        let mut any = false;
        while self.owed() > 0 {
            any |= self.settle_owed_now(true);
            if let Some(owed) = self.owed.as_mut() {
                if let Some((asked, result)) = owed.next(std::time::Duration::from_millis(20)) {
                    any |= Self::settle_owed(&mut self.others, &mut self.apart, asked, result);
                }
            }
        }
        self.owed = None;
        (self.planting, self.randomized) = (None, None);
        if any {
            self.scene += 1;
        }
        any
    }

    /// [`State::build_owed_now`] where there are no threads.
    #[cfg(target_arch = "wasm32")]
    pub fn build_owed_now(&mut self) -> bool {
        let mut any = false;
        while self.build_owed() {
            any = true;
        }
        (self.planting, self.randomized) = (None, None);
        any
    }

    /// Stop building the plants a Randomize set down, at once, and take
    /// nothing back (the user, 2026-11-23: "When pressing 'cancel' for the
    /// landscape randomization, can you make it just stop and not try to
    /// revert anything (true cancel)"; Cancel took the whole Randomize back
    /// until then). The ground and the plants built so far stay; those
    /// built and held for the next wave (see `owed::Owed::arrived`) are
    /// given their bricks; those still waiting are taken away, so no more
    /// arrive. A form waiting for bricks that is no plant of a Randomize (a
    /// form an undo brought back) is still built. Not a step of its own:
    /// it belongs to the Randomize, and one Ctrl + Z takes the Randomize
    /// back with the plants it kept. Returns what was done.
    pub(super) fn stop_planting(&mut self) -> String {
        // (the workspace as last noted for undoing is the Randomize's own: what is left of it is noted in its place, below)
        let noted = self.is_as(&self.noted);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(mut owed) = self.owed.take() {
            owed.cancel();
            // (a build stopped part way answers with no bricks, and is no plant built)
            for (asked, result) in owed.arrived(true).into_iter().filter(|(_, result)| result.is_ok()) {
                Self::settle_owed(&mut self.others, &mut self.apart, asked, result);
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.owed = None;
        }
        let before = self.others.len();
        self.others.retain(|item| !(item.owed && State::marked_at(&item.spec).is_some()));
        let left_out = before - self.others.len();
        let kept = self.others.iter().filter(|item| State::marked_at(&item.spec).is_some()).count();
        (self.planting, self.randomized) = (None, None);
        if noted {
            self.noted = self.snapshot();
        }
        self.scene += 1;
        format!("Stopped building the plants: the {kept} built are kept, and the {left_out} not yet built were left out")
    }

    /// How many forms are still waiting for their bricks.
    pub fn owed(&self) -> usize {
        self.others.iter().filter(|item| item.owed).count()
    }

    /// Give the landscape being edited a climate, as the Climate list does:
    /// what Randomize plants, its ground's colours and its pond, in one
    /// list (the user, 2026-11-20). See [`follow_landscape`].
    pub fn set_climate(&mut self, climate: brickloft_core::grass::land::Climate) {
        self.change_landscape(brickloft_core::grass::Grass { climate, ..self.spec.grass });
        // (and its plants follow it, if Randomize set them: see `replant`)
        self.replant();
    }

    /// Give the landscape being edited the settings `grass`, with what the
    /// change sets beyond itself ([`follow_landscape`]): what the panel
    /// does when a setting with a hook changes.
    pub fn change_landscape(&mut self, grass: brickloft_core::grass::Grass) {
        let (was, place) = (self.spec.grass, self.place);
        self.spec.grass = grass;
        self.landscape_followed(&was, &grass, false);
        scale_area(&mut self.spec, was.area);
        // (a style that put the lawn on the studs takes the plants Randomize set with it, now, while where it stood is known: see `follow_ground`)
        if self.place != place {
            self.follow_ground(place);
        }
        self.scene += 1;
    }

    /// [`follow_landscape`] for the form being edited, from `was`, its
    /// notes kept to be shown under their controls and told to MCP, and
    /// the plants Randomize set given the Leaves tick if it changed.
    pub fn landscape_followed(&mut self, was: &brickloft_core::grass::Grass, asked: &brickloft_core::grass::Grass, colours_set: bool) {
        // (by the menu, which says what the form is now; its spec says so only once it is built, see `State::full_spec`)
        if self.form != Menu::Landscape {
            return;
        }
        let followed = follow_landscape(was, asked, &mut self.spec.grass, &mut self.paint, colours_set);
        self.keep_notes(was, &followed);
        if followed.soft {
            self.soften_plants();
        }
    }

    /// Keep the notes a change of the landscape being edited gave
    /// ([`Followed`]): its climate's whenever the climate changed (none if
    /// its colours were not the player's), its river's when there is one.
    pub fn keep_notes(&mut self, was: &brickloft_core::grass::Grass, followed: &Followed) {
        if self.spec.grass.climate != was.climate {
            self.climate_note = followed.climate_note.clone();
        }
        if followed.river_note.is_some() {
            self.river_note = followed.river_note.clone();
        }
        if followed.shore_note.is_some() {
            self.shore_note = followed.shore_note.clone();
        }
        if followed.water_depth_note.is_some() {
            self.water_depth_note = followed.water_depth_note.clone();
        }
    }

    /// Make the form a lawn as it starts out: its settings and its usual
    /// size, laid on its line, in grass's colours. The seed is kept, as a
    /// tree's is.
    ///
    /// A new lawn has cliffs where its ground is made steep, at the middle
    /// setting, and a few reeds round any water, until asked for more.
    /// MCP's lawn has neither unless asked: see `mcp_tools.json`.
    pub fn usual_landscape(&mut self) {
        let s = &mut self.spec;
        s.grass = brickloft_core::grass::Grass { seed: s.grass.seed, ..brickloft_core::grass::Grass::usual() };
        usual_sizes(Menu::Landscape, s, |_| false);
        // (the range a lawn's touch saved without one is given: what every form starts with)
        s.pull_reach = Spec::default().pull_reach;
        lay_lawn(s);
        // (its dots stay on the ground)
        self.lock = Lock::Axis(2);
        self.paint = usual_paint(Menu::Landscape, &self.spec).unwrap_or_default();
    }

    /// [`on_studs`] for the form being edited, whose spec says what it is
    /// only once it is built (`State::full_spec`): the menu says now.
    pub fn on_studs(&self, place: [i32; 3]) -> [i32; 3] {
        on_studs(&Spec { form: self.form_for(self.form), grass: self.spec.grass, ..Spec::default() }, place)
    }

    /// Why the ground's colours are not the player's own any more, while
    /// the climate is still the one that replaced them (see [`follow_landscape`]).
    pub fn colours_note(&self) -> Option<&str> {
        self.climate_note.as_ref().filter(|(said, _)| *said == self.spec.grass.climate && self.form == Menu::Landscape).map(|(_, note)| note.as_str())
    }

    /// Sets **Most plant bricks**, the most bricks a landscape's plants may
    /// be (`State::most_plant_bricks`): any whole number over 0, however
    /// large, for the next Randomize or planting; the plants already set
    /// stay as they are.
    pub fn set_most_plant_bricks(&mut self, most: f64) {
        self.most_plant_bricks = (most.floor().max(1.0), super::SET_IN_PANEL.into());
    }

    /// Why Randomize planted fewer than it found room for, while the lawn is
    /// still the landscape it was said of (see [`held_note`]).
    pub fn planting_note(&self) -> Option<&str> {
        self.planting_note.as_ref().filter(|(seed, _)| *seed == self.spec.grass.landscape && self.form == Menu::Landscape).map(|(_, note)| note.as_str())
    }

    /// Why the River width is not what was asked, while it is still the
    /// width it was set to (see [`follow_landscape`]).
    pub fn river_note(&self) -> Option<&str> {
        let grass = &self.spec.grass;
        self.river_note.as_ref().filter(|(at, _)| *at == grass.river && self.form == Menu::Landscape).map(|(_, note)| note.as_str())
    }

    /// Why the River depth or Pond depth is not what was asked, while they
    /// are still the depths they were set to (see [`follow_landscape`]).
    pub fn water_depth_note(&self) -> Option<&str> {
        let grass = &self.spec.grass;
        self.water_depth_note.as_ref().filter(|(at, _)| *at == [grass.river_depth, grass.pond_depth] && self.form == Menu::Landscape).map(|(_, note)| note.as_str())
    }

    /// Why the Shore width is not what was asked, while it is still the
    /// width it was set to (see [`follow_landscape`]).
    pub fn shore_note(&self) -> Option<&str> {
        let grass = &self.spec.grass;
        self.shore_note.as_ref().filter(|(at, _)| *at == grass.shore && self.form == Menu::Landscape).map(|(_, note)| note.as_str())
    }

    /// Why a landscape, of studded plates, is off the world's stud grid, if
    /// it is: one put a few units off by hand in a save. Said at the top
    /// of its panel (the user's rule, 2026-11-19: a setting that is not as
    /// asked says so), and a move puts it right.
    pub fn studs_note(&self) -> Option<String> {
        let at = self.on_studs(self.place);
        (at != self.place).then(|| format!("Its plates are on its own grid, {} off the world's studs (each stud 10 units across, each plate 4 up), so they do not line up with studded bricks laid beside it. Move it a little and it goes onto the studs.", describe_off(self.place, at)))
    }

    /// Why a landscape's ground is not as deep as the brush dug it: dug
    /// deeper than its **Max depth**, it stands at that depth, and the
    /// landscape grows no further than that depth over the slope (the
    /// user's rule, 2026-11-19: a setting that holds back what was asked
    /// says what was built and why). `None` while nothing is held back.
    pub fn depth_note(&self) -> Option<String> {
        let (grown, dug, _) = self.reach.as_ref().filter(|_| self.form == Menu::Landscape)?;
        let (grown, dug) = (*grown, *dug);
        let most = self.spec.grass.clamped().depth;
        let grows = if grown > 0.0 { format!(", and the landscape grows no further than {grown:.0} past its dots") } else { String::new() };
        (dug > most as f64).then(|| format!("The brush digs {dug:.0} below the level; Max depth is {most}, so the ground stops at {most}{grows}. Raise Max depth to dig deeper."))
    }

    /// Whether Alt + click adds a point to the form: on grass, a touch of
    /// the brush on its ground. No other form takes one.
    ///
    /// Every curve, a sphere, a pyramid, a cube, a revolve, a hedge and
    /// reeds once took points added with Alt + click and dragged to pull
    /// the form out of shape. That was removed at the user's word, because
    /// it gave bad results on the sphere and every other form; the lawn's
    /// terrain is the one place it shapes well, as touches of a brush.
    pub fn can_pull(&self) -> bool {
        self.is_grass()
    }

    /// Touch grass's ground with the brush where `at`, a place in the view
    /// (where a brick was clicked), is over it, to be dragged from there.
    /// Returns its handle, or `None` if the form is not grass (see
    /// [`State::can_pull`]) or has as many touches as it may.
    pub fn add_pull(&mut self, at: DVec3) -> Option<Handle> {
        if !self.can_pull() {
            return None;
        }
        // (the Foliage Brush paints instead, see `foliage`)
        if self.foliage.on {
            return self.foliage_press(at);
        }
        if self.spec.pulls.len() >= brickloft_core::spec::MOST_TOUCHES {
            return None;
        }
        // (where it was clicked, as it is in the form's own grid: on the ground, under the click)
        let at = into_grid(&self.spec, at) - self.standing();
        let on = DVec3::new(at.x.round(), at.y.round(), self.spec.points.first().map_or(0.0, |p| p.z));
        // (kept as it is in the form before any turn, as all the form's points are, and the click with it)
        let turn = brickloft_core::spec::Turn::of(&self.spec.snapped());
        let (on, clicked) = (turn.back(on), turn.back(at));
        // A touch of the brush as the panel has it. Flattening is to the
        // height the ground has where it was touched, as it is in the
        // games that have such a tool: touch a hilltop to make a terrace
        // at its height, or the flat beside a hill to level the hill's foot.
        let level = if self.brush.action == Action::Flatten { snap(brickloft_core::spec::grass_ground(&self.spec.snapped(), on)) } else { 0.0 };
        self.spec.pulls.push((on, self.brush.touch(level)));
        // Elevation's touch starts at 0 and is dragged from where the
        // grass was clicked, up to raise the ground or down to lower it.
        // (A flattening touch is dragged by its dot, as it always was: it
        // starts on the ground, where its dot is.)
        self.held_touch = (self.brush.action == Action::Elevation).then_some((self.spec.pulls.len() - 1, clicked.z - on.z));
        self.touch_anchor = None;
        // The brush stays the brush: the panel's sliders set what the next
        // touch will be, and change no touch already made. A touch just
        // made, or one dragged, used to become the one the sliders changed,
        // so widening the range for the next stroke widened the last one,
        // which is not what a brush does. A touch is changed by the panel
        // only when asked (see `panel::brush`).
        self.touched = None;
        Some(Handle::Pull(self.spec.pulls.len() - 1))
    }

    /// How far from a landscape's point `i` its dot is shown: on its edge
    /// as last built, along the way out of the outline at that point.
    /// Nothing for any other form.
    ///
    /// The user, 2026-11-19: the dots should follow the landscape's extent,
    /// "what you see and drag is the landscape's real edge". The edge moves
    /// off the points two ways: out, by the slope that lowering the ground
    /// grows round the landscape (see `brickloft_core::grass::banked`), and
    /// in or out, where Curviness rounds a corner or wobbles the edge. The
    /// points themselves stay where the outline is, and the dots are drawn
    /// and dragged at the edge; the other way, keeping the points at the
    /// grown edge, would move the outline in as the landscape grew, and
    /// the bank with it, so that the ground the user sculpted inside it
    /// jumped whenever a touch dug deeper (the bank goes through the lawn's
    /// level at the outline however far it grows).
    pub fn grown_out(&self, i: usize) -> DVec3 {
        if self.form != Menu::Landscape {
            return DVec3::ZERO;
        }
        // (the lawn as last built: see `State::reach`)
        self.reach.as_ref().and_then(|(_, _, out)| out.get(i).copied()).unwrap_or(DVec3::ZERO)
    }

    /// A landscape's edge as last built, for MCP: how far it grew past its
    /// points, and where each point's dot is (see [`State::grown_out`]).
    pub fn landscape_edge(&self) -> Option<(f64, Vec<DVec3>)> {
        let (grown, _, _) = self.reach.as_ref().filter(|_| self.form == Menu::Landscape)?;
        Some((*grown, (0..self.spec.points.len()).map(|i| self.spec.points[i] + self.grown_out(i)).collect()))
    }

    /// Whether the form being edited is a lawn.
    pub fn is_grass(&self) -> bool {
        self.form == Menu::Landscape
    }

    /// Take off one touch of a lawn's brush, by its number: Alt + right
    /// click on its dot. (No other form has added points to take off.)
    pub fn remove_pull_at(&mut self, which: usize) {
        if which < self.spec.pulls.len() {
            self.spec.pulls.remove(which);
            // (a held touch's number would now name another)
            self.held_touch = None;
        }
    }
}

/// What a landscape's bounds left out of its planting, and which bound:
/// `None` where nothing was. `why` is why the ceiling is what it is on
/// this computer (`State::most_plant_bricks`).
pub fn held_note(planting: &brickloft_core::grass::land::Planting, why: &str) -> Option<String> {
    let held = planting.held()?;
    let (left, bricks) = planting.left_out();
    let millions = |n: f64| if n >= 1e6 { format!("{:.1} million", n / 1e6) } else { brickloft_core::spec::grouped(n.round() as i64) };
    let kept: Vec<String> = planting.kept.iter().zip(brickloft_core::grass::land::GROUPS).filter(|(n, _)| **n > 0).map(|(n, group)| format!("{n} {group}")).collect();
    let cap = match held {
        brickloft_core::grass::land::Held::Ceiling => format!("the setting Most plant bricks, {} ({why})", millions(planting.ceiling)),
        brickloft_core::grass::land::Held::Share => format!("this lawn's share of bricks, {} ({} for every {} cells of lawn, so that a large lawn is planted as thickly as the usual one)", millions(planting.share), millions(brickloft_core::grass::land::MOST_BRICKS), millions(brickloft_core::grass::land::BASE_CELLS)),
    };
    Some(format!("{left} of the {} plants found room for were left out, about {} bricks, by {cap}. Every group was thinned alike; planted: {}, about {} bricks.", planting.found.iter().sum::<usize>(), millions(bricks), kept.join(", "), millions(planting.bricks)))
}
