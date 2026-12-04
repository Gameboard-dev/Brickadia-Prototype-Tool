//! Tests of the changes that leave every brick where it is: the Colours
//! and Transparency of stained glass, which recolour the bricks in hand (see
//! `State::recolour`), and a landscape's Climate, Frozen pond and
//! Passable and a plant's leaves walked through, which no brick depends
//! on (see `as_fitted`). None fits a brick or starts a build, and one
//! Ctrl + Z takes it back the same way.

use super::*;
use brickloft_core::glass::{Glass, Kind, Pattern, Subject};

/// What the game's file is given of the workspace, brick by brick: its
/// brick, place, colour, material and what it stops.
pub(crate) fn exported(state: &State) -> Vec<String> {
    let bricks = crate::brz::prefab(&state.painted_whole(), &state.forms()).unwrap().bricks;
    bricks.iter().map(|b| format!("{:?} {:?} {:?} {:?} {} {} {} {} {:?}", b.asset, b.position, b.direction, b.rotation, b.color.r, b.color.g, b.color.b, b.material_intensity, b.collision) + &b.material.to_string()).collect()
}

/// What is seen of the workspace: each brick's colour, and each form's water.
pub(crate) fn shown(state: &State) -> (Vec<Option<crate::paint::Rgba>>, Vec<Option<(crate::paint::Rgba, u8)>>) {
    (state.painted().iter().map(|b| b.1).collect(), state.waters())
}

/// What the form being edited was built as, to tell whether it has been
/// fitted again since: its bricks, and the hues its fitting kept (which a
/// recolour keeps and a build makes anew), or for a form that keeps none
/// the build itself.
pub(crate) struct Fitted {
    bricks: Vec<CellBrick>,
    by: Result<Arc<brickloft_core::glass::hue::Tints>, Arc<Built>>,
    shown: (Vec<Option<crate::paint::Rgba>>, Vec<Option<(crate::paint::Rgba, u8)>>),
    exported: Vec<String>,
}

impl Fitted {
    pub(crate) fn of(state: &State) -> Fitted {
        let by = state.built.tints.clone().ok_or_else(|| state.built.clone());
        Fitted { bricks: state.built.bricks.clone(), by, shown: shown(state), exported: exported(state) }
    }

    /// Whether `state`'s form is these bricks, not fitted again: the same
    /// bricks in the same order, by the same fitting.
    pub(crate) fn kept_by(&self, state: &State) -> bool {
        let same = match (&self.by, &state.built.tints) {
            (Ok(was), Some(now)) => Arc::ptr_eq(was, now),
            (Err(was), None) => Arc::ptr_eq(was, &state.built),
            _ => false,
        };
        same && state.built.bricks == self.bricks
    }

    /// That `state` is as these bricks were made for in every way, or else
    /// otherwise in what is seen (`shows`) and what the game's file is
    /// given (`writes`), as `what` says.
    pub(crate) fn told(&self, state: &State, shows: bool, writes: bool, what: &str) {
        assert_eq!(shown(state) != self.shown, shows, "{what}: what is seen");
        assert_eq!(exported(state) != self.exported, writes, "{what}: what the game's file is given");
    }
}

/// The frames after a change, as a form slow to build has them: a build
/// would be made behind the window, with a bar. None is made.
fn built_nothing(state: &mut State, fitted: &Fitted, what: &str) {
    state.build_ms = 1000.0;
    state.refresh_behind(|| 0.0);
    assert!(!state.fitting() && state.jobs().is_empty() && state.build_ms == 1000.0, "{what}: built again");
    assert!(state.built_as_asked() && fitted.kept_by(state), "{what}: fitted again");
}

/// `change` made as the panel makes it, and the frames after it: no
/// brick is fitted or moved and no build begins, and what is seen and
/// written is otherwise as `shows` and `writes` say. Then one Ctrl + Z,
/// which puts it all back, building nothing.
fn changes_no_brick(state: &mut State, change: impl FnOnce(&mut State), shows: bool, writes: bool, what: &str) {
    state.refresh(|| 0.0);
    state.record();
    let fitted = Fitted::of(state);
    let scene = state.scene;
    change(state);
    built_nothing(state, &fitted, what);
    fitted.told(state, shows, writes, what);
    // and the frame is told to draw it again, as it is told of nothing else
    // here: without, a Transparency moved in the panel was seen only once
    // something else was built (the user, 2026-11-24; see `State::note_look`)
    assert_eq!(state.scene != scene, shows, "{what}: whether the view is told to draw the bricks again");
    state.record();
    assert!(state.undo(), "{what}: no step to take back");
    built_nothing(state, &fitted, &format!("{what}, taken back"));
    fitted.told(state, false, false, &format!("{what}, taken back"));
}

/// A stained window of coloured pieces (no picture, so that its colours
/// follow the settings: see `brickloft_core::glass::hue`).
pub(crate) fn stained_window(pattern: Pattern) -> Spec {
    let glass = Glass { kind: Kind::Stained, subject: Subject::Geometric, pattern, ..Glass::DEFAULT };
    Spec { form: Form::Cube, points: vec![DVec3::new(0.5, 0.5, 20.5)], radius: 30.5, stretch: DVec3::new(1.0, 3.0 / 61.0, 41.0 / 61.0), fill: true, glass: Some(glass), ..Spec::default() }
}

/// The user, 2026-11-23: "When the edit is a colour change only it
/// should not require refitting the bricks or rerunning the algorithm,
/// only recolouring the existing bricks." A stained window's Colours and
/// Transparency, random pieces and stripes, recolour the bricks it has.
#[test]
fn a_stained_windows_colours_recolour_its_bricks() {
    for pattern in [Pattern::Random, Pattern::Striped] {
        let mut state = State::new();
        state.load_spec(stained_window(pattern));
        state.paint = Paint { mode: crate::paint::Mode::Pattern, colours: crate::paint::palette("stained glass"), ..Paint::default() };
        state.refresh(|| 0.0);
        assert!(state.built.tints.is_some(), "{pattern:?}: its hues were not kept");
        changes_no_brick(&mut state, |s| s.spec.glass = Some(Glass { colours: 4, ..s.spec.glass.unwrap() }), true, true, &format!("{pattern:?} Colours"));
        changes_no_brick(&mut state, |s| s.spec.glass = Some(Glass { transparency: 8, ..s.spec.glass.unwrap() }), true, true, &format!("{pattern:?} Transparency"));
    }
}

/// The user, 2026-11-23: "there should be a slider for transparency for
/// windows because they are too transparent for the game right now".
/// Every pane of plain and of stained glass is drawn and written in the
/// game's step of glass the Transparency says, whatever its colour's own
/// alpha, and the lead and the frame are solid; a change of it builds
/// nothing, and is taken back by one Ctrl + Z.
#[test]
fn a_windows_transparency_sets_every_pane_and_builds_nothing() {
    use brickloft_core::glass::{alpha_clear, intensity, FRAME, USUAL_TRANSPARENCY};
    for kind in [Kind::Plain, Kind::Stained] {
        let window = stained_window(Pattern::Random);
        let spec = Spec { glass: Some(Glass { kind, ..window.glass.unwrap() }), ..window };
        let mut state = State::new();
        let colours = crate::paint::palette(crate::paint::glass_texture(&spec));
        state.load_spec(spec);
        state.paint = Paint { mode: crate::paint::Mode::Pattern, colours, ..Paint::default() };
        state.refresh(|| 0.0);
        assert_eq!(state.spec.glass.unwrap().transparency, USUAL_TRANSPARENCY);
        for step in [USUAL_TRANSPARENCY, 0, 10] {
            state.spec.glass = Some(Glass { transparency: step, ..state.spec.glass.unwrap() });
            state.refresh(|| 0.0);
            let (painted, shades) = (state.painted(), state.built.shades.clone());
            let world = crate::brz::prefab(&painted, &state.forms()).unwrap();
            assert_eq!((painted.len(), world.bricks.len()), (shades.len(), shades.len()));
            for ((brick, written), shade) in painted.iter().zip(&world.bricks).zip(&shades) {
                let alpha = brick.1.unwrap()[3];
                if *shade == FRAME {
                    assert_eq!(alpha, 255, "{kind:?}: the frame or lead seen through");
                } else {
                    assert_eq!(alpha, alpha_clear(step), "{kind:?} at {step}: a pane of part {shade}");
                    assert!(written.material == brdb::assets::materials::GLASS && written.material_intensity == intensity(alpha), "{kind:?} at {step}");
                }
            }
            assert!(shades.iter().any(|s| *s != FRAME) && shades.contains(&FRAME));
        }
        changes_no_brick(&mut state, |s| s.spec.glass = Some(Glass { transparency: 2, ..s.spec.glass.unwrap() }), true, true, &format!("{kind:?} Transparency"));
    }
}

/// A change of Colours on a stained window joined to a pillar standing through its
/// middle, which cuts its glass:the window's bricks are recoloured, the join of the two is kept
/// (it goes by the bricks), and the window is drawn in its new colours,
/// its cut bricks among them, as a join made afresh draws it. Its drawing
/// and its cut bricks coloured on the join's thread were kept with the
/// join, in the old colours, until they were told by its glass (see
/// `drawing::DrawnBy`).
#[test]
fn a_stained_window_joined_to_a_pillar_keeps_the_join_and_is_drawn_in_its_new_colours() {
    let mut state = State::new();
    state.load_spec(Spec { form: Form::Cube, points: vec![DVec3::new(0.5, 0.5, 20.5)], radius: 8.0, ..Spec::default() });
    state.refresh(|| 0.0);
    state.add_form_at(stained_window(Pattern::Random), Some([0; 3]));
    state.paint = Paint { mode: crate::paint::Mode::Pattern, colours: crate::paint::palette("stained glass"), ..Paint::default() };
    state.spec.blend = Some(0.0);
    state.refresh(|| 0.0);
    assert!(state.built.tints.is_some(), "its hues were not kept");
    let before = state.painted();
    let parts = state.joins.borrow().as_ref().unwrap().1.clone();
    assert!(parts[0].pieces.iter().any(|p| p.loose) && state.painted_of(&|_| true).1[0].is_some(), "the window was not cut, or not drawn on its join's thread");
    state.spec.glass = Some(Glass { colours: 3, ..state.spec.glass.unwrap() });
    state.build_ms = 1000.0;
    state.refresh_behind(|| 0.0);
    assert!(!state.fitting() && state.built_as_asked());
    let drawings = state.painted_of(&|_| true).1;
    let now = state.joins.borrow().as_ref().unwrap().1.clone();
    assert!(parts.iter().zip(&now).all(|(a, b)| Arc::ptr_eq(a, b)), "the join was put together again for a change of colour");
    assert!(drawings[0].is_none(), "drawn as it was drawn in its old colours");
    let painted = state.painted();
    assert!(painted != before, "not recoloured");
    *state.joins.borrow_mut() = None;
    assert!(state.painted() == painted, "not drawn as a join made afresh draws it");
}

/// A landscape's Climate (its ground's colours, on a lawn with no plants
/// to plant again) and its Frozen pond (the water drawn and written as
/// ice) change no brick of it, and are not built.
#[test]
fn a_landscapes_climate_and_frozen_pond_build_nothing() {
    use brickloft_core::grass::land::Climate;
    let mut state = State::new();
    state.form = Menu::Landscape;
    state.preset();
    // (a hollow dug, which water stands in)
    state.spec.pulls.push((DVec3::new(4.5, 0.5, 0.5), DVec3::new(10.0, 0.0, -8.0)));
    state.refresh(|| 0.0);
    assert!(state.built.shades.contains(&brickloft_core::tree::WATER) && state.waters()[0].is_some(), "no pond");
    changes_no_brick(&mut state, |s| s.set_climate(Climate::Desert), true, true, "Climate");
    changes_no_brick(&mut state, |s| s.spec.grass.frozen = true, true, true, "Frozen pond");
    // what is walked through is written to the game's file, and not seen
    state.spec.grass.coverage = 100;
    changes_no_brick(&mut state, |s| s.spec.grass.passable = !s.spec.grass.passable, false, true, "Passable");
}

/// A plant's leaves walked through are written to the game's file, and
/// change none of its bricks.
#[test]
fn a_plants_leaves_walked_through_build_nothing() {
    let mut state = State::new();
    state.form = Menu::Plant;
    state.preset();
    state.usual_tree(brickloft_core::tree::Kind::Banana);
    changes_no_brick(&mut state, |s| s.spec.tube = true, false, true, "Leaves walked through");
}

/// The settings `as_fitted` leaves out change no brick of the form, built
/// afresh with each: so a form kept under the key without them is the
/// form with them. A plant in a pot is built by its furniture's code,
/// which is given the leaves walked through (`tree::Pot::furniture`).
#[test]
fn what_no_brick_depends_on_changes_no_brick() {
    use brickloft_core::grass::land::Climate;
    use brickloft_core::tree::{Kind, Tree};
    let mut lawn = State::new();
    lawn.form = Menu::Landscape;
    lawn.preset();
    let lawn = lawn.full_spec();
    let grass = |climate, frozen, passable| Spec { grass: brickloft_core::grass::Grass { climate, frozen, passable, ..lawn.grass }, ..lawn.clone() };
    let plants = [Kind::Banana, Kind::FlyAgaric, Kind::Potted, Kind::Basket, Kind::WindowBox, Kind::Trellis].map(|kind| {
        let (tall, wide) = Tree::usual_size(kind);
        let spec = Spec { form: Form::Tree, points: vec![DVec3::new(0.5, 0.5, 0.0)], radius: wide.round(), rise: Some(tall), tree: Tree::of(kind), ..Spec::default() };
        (spec.clone(), Spec { tube: true, ..spec })
    });
    for (one, other) in [(grass(Climate::Temperate, false, true), grass(Climate::Winter, true, false))].into_iter().chain(plants) {
        assert_eq!(as_fitted(&one), as_fitted(&other));
        let (a, b) = (build(&one).unwrap(), build(&other).unwrap());
        assert!(a.bricks == b.bricks && a.shades == b.shades, "{:?} {:?}", one.form, one.tree.kind);
    }
}

/// The user, 2026-11-23: "The transparency of the canvas can then be
/// adjusted from opaque to fully transparent." A Canvas's picture is drawn
/// and written in the alpha its Transparency gives: at 0 plain bricks, the
/// game's plastic, and from 1 to 10 the game's glass at that step, the
/// frame solid throughout. A change of it builds nothing, and is taken
/// back by one Ctrl + Z.
#[test]
fn a_canvass_transparency_colours_its_picture_and_builds_nothing() {
    use brickloft_core::glass::{intensity, FRAME};
    let mut state = a_canvas();
    for step in [0, 5, 10] {
        state.spec.canvas = Some(brickloft_core::canvas::Canvas { transparency: step, ..state.spec.canvas.unwrap() });
        state.refresh(|| 0.0);
        let (painted, shades) = (state.painted(), state.built.shades.clone());
        let world = crate::brz::prefab(&painted, &state.forms()).unwrap();
        assert_eq!((painted.len(), world.bricks.len()), (shades.len(), shades.len()));
        for ((brick, written), shade) in painted.iter().zip(&world.bricks).zip(&shades) {
            let alpha = brick.1.unwrap()[3];
            if *shade == FRAME {
                assert_eq!(alpha, 255, "at {step}: the frame seen through");
            } else {
                assert_eq!(alpha, brickloft_core::canvas::alpha(step), "at {step}: a brick of the picture");
                let glass = written.material == brdb::assets::materials::GLASS;
                assert!(if step == 0 { !glass } else { glass && written.material_intensity == intensity(alpha) }, "at {step}: written as {}", written.material);
            }
        }
        assert!(shades.iter().any(|s| *s != FRAME) && shades.contains(&FRAME));
        assert!(painted.iter().filter_map(|b| b.1).map(|c| [c[0], c[1], c[2]]).collect::<std::collections::HashSet<_>>().len() >= 3, "at {step}: the picture's colours are not drawn");
    }
    changes_no_brick(&mut state, |s| s.spec.canvas = Some(brickloft_core::canvas::Canvas { transparency: 7, ..s.spec.canvas.unwrap() }), true, true, "Canvas Transparency");
    changes_no_brick(&mut state, |s| s.spec.canvas = Some(brickloft_core::canvas::Canvas { transparency: 0, ..s.spec.canvas.unwrap() }), true, true, "Canvas Transparency to opaque");
}

/// A Canvas on a filled circle of radius 16, three deep, at Transparency 0,
/// with a picture of two colours a side, so that the face is not one colour.
fn a_canvas() -> State {
    let mut state = State::new();
    state.form = Menu::Circle;
    state.preset();
    (state.spec.radius, state.spec.depth, state.spec.fill, state.spec.plane) = (16.0, 3, true, 1);
    state.set_texture(crate::state::Texture::Canvas);
    let image = brickloft_core::canvas::pixels::Image { w: 64, h: 64, rgb: (0..64 * 64).flat_map(|i| if i % 64 < 32 { [200, 40, 40] } else { [40, 60, 200] }).collect() };
    let png = crate::image_file::encode_png(&image).unwrap();
    let face = brickloft_core::canvas::face_box(&state.full_spec()).expect("a circle's face");
    state.give_picture(crate::image_file::source(&png, face, None, None).unwrap());
    state.refresh(|| 0.0);
    state
}

/// What the card has of the form being edited, given it as the frame loop
/// gives a form coloured a tile at a time (`lib.rs`, with `own_painter`):
/// its solid bricks by tile, every tile again where its colouring changed,
/// and its bricks seen through by their alpha as a layer, told whether the
/// form's bricks are those of the last frame (`state::same_bricks`).
#[derive(Default)]
struct Card {
    shown: crate::shown::Shown,
    parts: crate::tiles::Parts,
    painter: Option<Painter>,
    from: Option<DrawnFrom>,
    through: std::collections::BTreeMap<crate::tiles::Key, Vec<(CellBrick, Option<crate::paint::Rgba>)>>,
    tiles: std::collections::BTreeMap<crate::tiles::Key, Arc<Vec<crate::tiles::Drawn>>>,
    clear: Vec<crate::render::Seen>,
}

impl Card {
    /// One frame: `state`'s form given over where it changed, and what is
    /// ready taken, as the frame loop takes it before it draws.
    fn frame(&mut self, state: &State) {
        let painter = state.own_painter().expect("coloured a tile at a time");
        let now = state.drawn_from().0;
        let recoloured = self.from.as_ref().is_some_and(|was| same_bricks(was, &now));
        self.from = Some(now);
        let fresh = self.painter.as_ref() != Some(&painter);
        let changed = self.parts.take(&state.built.bricks, &state.built.shades, fresh);
        self.painter = Some(painter.clone());
        for key in &changed.gone {
            self.shown.tile(0, *key, Vec::new());
            self.through.remove(key);
        }
        for key in &changed.now {
            let (mut drawn, mut through) = (Vec::new(), Vec::new());
            for (b, shade) in self.parts.of(key) {
                painter.paint(b, *shade, |piece, colour| match painter.through(colour) {
                    Some(_) => through.push((piece, colour)),
                    None => drawn.push((piece, drawn_colour(colour, None), [false; 3])),
                });
            }
            self.shown.tile(0, *key, drawn);
            self.through.insert(*key, through);
        }
        // (each brick seen through with its box and the key of its colour, as the frame loop lays it; its place kept in its matrix, to be found again)
        let (mut clear, mut boxes) = (Vec::new(), Vec::new());
        for (b, colour) in self.through.values().flatten() {
            let [r, g, blue, solid] = seen_through(&state.waters(), *colour, 0).expect("seen through");
            clear.push(crate::render::Seen { look: 0, at: three_d::Mat4::from_translation(three_d::vec3(b.min[0] as f32, b.min[1] as f32, b.min[2] as f32)), colour: [r, g, blue, solid], form: 0, bits: crate::faces::ALL });
            let low = b.min.map(|v| 2 * v);
            boxes.push(((low, [0, 1, 2].map(|k| low[k] + 2 * b.ext[k]), crate::faces::fills(b)), u32::from_le_bytes([r, g, blue, solid]) as u64));
        }
        self.shown.seen(crate::render::Layer::WaterOwn, Vec::new(), Vec::new(), recoloured);
        self.shown.seen(crate::render::Layer::ClearOwn, clear, boxes, recoloured);
        self.take();
    }

    /// What is ready for the card, taken as the frame loop takes it.
    fn take(&mut self) {
        while let Some(group) = self.shown.next() {
            for ready in group.into_iter().filter(|ready| ready.set == 0 && ready.key != crate::given::NEAR_KEY) {
                if ready.bricks.is_empty() {
                    self.tiles.remove(&ready.key);
                } else {
                    self.tiles.insert(ready.key, ready.bricks);
                }
            }
        }
        for (layer, bricks) in self.shown.take_seen() {
            if layer == crate::render::Layer::ClearOwn {
                self.clear = bricks;
            }
        }
    }

    /// The frames after, until every bit has come.
    fn settle(&mut self) {
        let start = std::time::Instant::now();
        while !self.shown.idle() {
            assert!(start.elapsed().as_secs() < 60, "the thread answered nothing");
            self.take();
        }
        self.take();
    }

    /// That the card has each brick of `state`'s form once, solid where it
    /// is drawn solid and seen through where it is, as `what` says.
    fn holds_each_once(&self, state: &State, what: &str) {
        let waters = state.waters();
        let painted = state.painted();
        let mut solid: Vec<[i32; 3]> = painted.iter().filter(|b| seen_through(&waters, b.1, 0).is_none()).map(|b| b.0.min).collect();
        let mut seen: Vec<[i32; 3]> = painted.iter().filter(|b| seen_through(&waters, b.1, 0).is_some()).map(|b| b.0.min).collect();
        let mut card_solid: Vec<[i32; 3]> = self.tiles.values().flat_map(|tile| tile.iter().map(|d| d.0.min)).collect();
        let mut card_seen: Vec<[i32; 3]> = self.clear.iter().map(|s| [s.at.w.x as i32, s.at.w.y as i32, s.at.w.z as i32]).collect();
        for list in [&mut solid, &mut seen, &mut card_solid, &mut card_seen] {
            list.sort_unstable();
        }
        let (mut all, mut card) = ([solid.clone(), seen.clone()].concat(), [card_solid.clone(), card_seen.clone()].concat());
        all.sort_unstable();
        card.sort_unstable();
        let missing = all.iter().filter(|b| card.binary_search(b).is_err()).count();
        let doubled = card.len() + missing - all.len();
        assert!(missing == 0 && doubled == 0, "{what}: of {} bricks, {missing} missing and {doubled} drawn twice ({} solid and {} seen through on the card, {} and {} drawn)", all.len(), card_solid.len(), card_seen.len(), solid.len(), seen.len());
        assert!(card_solid == solid && card_seen == seen, "{what}: a brick drawn solid that is seen through, or the other way");
    }
}

/// The user, 2026-11-25: "Setting transparency to anything other than 0
/// for Canvas results in a fully transparent (invisible) Canvas with the
/// exception of the border. ... there is a significant delay between
/// setting a new transparency value and seeing it render." A Canvas's
/// picture is solid at Transparency 0 and seen through above it, so a
/// change between the two moves it between the solid tiles and the layer
/// seen through: in the next frame the card has each of its bricks once,
/// in one or the other. So does a plain and a stained window, whose panes
/// are glass at every step. None is built again.
#[test]
fn a_transparency_changed_is_drawn_whole_in_the_next_frame() {
    use brickloft_core::canvas::Canvas;
    let canvas = |s: &mut State, step: i32| s.spec.canvas = Some(Canvas { transparency: step, ..s.spec.canvas.unwrap() });
    let pane = |s: &mut State, step: i32| s.spec.glass = Some(Glass { transparency: step, ..s.spec.glass.unwrap() });
    let window = |kind: Kind| {
        let window = stained_window(Pattern::Random);
        let spec = Spec { glass: Some(Glass { kind, ..window.glass.unwrap() }), ..window };
        let mut state = State::new();
        let colours = crate::paint::palette(crate::paint::glass_texture(&spec));
        state.load_spec(spec);
        state.paint = Paint { mode: crate::paint::Mode::Pattern, colours, ..Paint::default() };
        state
    };
    let forms: [(&str, State, &dyn Fn(&mut State, i32)); 3] = [("Canvas", a_canvas(), &canvas), ("Plain window", window(Kind::Plain), &pane), ("Stained window", window(Kind::Stained), &pane)];
    for (what, mut state, set) in forms {
        set(&mut state, 0);
        state.refresh(|| 0.0);
        let mut card = Card::default();
        card.frame(&state);
        card.settle();
        card.holds_each_once(&state, &format!("{what} at 0"));
        let built = state.built.clone();
        let mut was = 0;
        for step in [5, 0, 10, 0] {
            set(&mut state, step);
            state.refresh(|| 0.0);
            card.frame(&state);
            card.holds_each_once(&state, &format!("{what} from {was} to {step}, the next frame"));
            card.settle();
            card.holds_each_once(&state, &format!("{what} from {was} to {step}, its bits come"));
            was = step;
        }
        assert!(Arc::ptr_eq(&built, &state.built), "{what}: built again");
    }
}

/// A Canvas joined to a pillar standing through its middle, made
/// see-through: the join is kept (it goes by the bricks), and the Canvas
/// is drawn in its new Transparency, its cut bricks among them, as a join
/// made afresh draws it, and not by the drawing made on the join's thread
/// in the old one (see `drawing::DrawnBy`).
#[test]
fn a_canvas_joined_to_a_pillar_keeps_the_join_and_is_drawn_in_its_new_transparency() {
    use brickloft_core::canvas::Canvas;
    let canvas = a_canvas();
    let (lo, hi) = canvas.bounds.expect("the Canvas's box");
    // (through its frame, at its edge along x)
    let middle = [0, 1, 2].map(|k| if k == 0 { hi[0] as f64 - 1.5 } else { ((lo[k] + hi[k]) / 2) as f64 + 0.5 });
    let mut state = State::new();
    state.load_spec(Spec { form: Form::Cube, points: vec![DVec3::from_array(middle)], radius: 3.0, fill: true, ..Spec::default() });
    state.refresh(|| 0.0);
    state.add_form_at(canvas.full_spec(), Some(canvas.place));
    state.paint = canvas.paint.clone();
    state.spec.blend = Some(0.0);
    state.refresh(|| 0.0);
    state.painted_whole();
    let parts = state.joins.borrow().as_ref().unwrap().1.clone();
    assert!(state.painted_of(&|_| true).1[0].is_some(), "the Canvas was not drawn on its join's thread");
    let before = state.painted();
    state.spec.canvas = Some(Canvas { transparency: 5, ..state.spec.canvas.unwrap() });
    state.build_ms = 1000.0;
    state.refresh_behind(|| 0.0);
    assert!(!state.fitting() && state.built_as_asked());
    let drawings = state.painted_of(&|_| true).1;
    let now = state.joins.borrow().as_ref().unwrap().1.clone();
    assert!(parts.iter().zip(&now).all(|(a, b)| Arc::ptr_eq(a, b)), "the join was put together again for a change of Transparency");
    assert!(drawings[0].is_none(), "drawn as it was drawn in its old Transparency");
    let painted = state.painted();
    assert!(painted != before, "not recoloured");
    assert!(painted.iter().filter(|b| b.2 == 0).any(|b| b.1.is_some_and(|c| c[3] == brickloft_core::canvas::alpha(5))), "its picture not seen through");
    *state.joins.borrow_mut() = None;
    assert!(state.painted() == painted, "not drawn as a join made afresh draws it");
}
