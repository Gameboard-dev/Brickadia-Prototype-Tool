//! Every form's parts on grids of their own (a curved wall's segments, see
//! `brickloft_core::curved`), each drawn as a set after the forms' own sets,
//! and the form a click on one of them lands on.
//!
//! A part is drawn from its form's build and paint like the form's own
//! bricks, and moved where its form stands and turned with the form's grid,
//! then by its own turn. Its sets are numbered after the forms' (`others +
//! 1 + k` for the `k`th part), so they are made again whenever the forms
//! become more or fewer, and when a form with parts is built again, painted
//! or picked; at any other frame only their grids are set.

use crate::{paint, render, shown, state, tiles};
use state::State;
use three_d::{vec3, Mat4, SquareMatrix};

/// What the parts were made from: each form with any, by its number, its
/// build (by pointer), its paint and whether it is picked.
type From = Vec<(usize, usize, paint::Paint, bool)>;

/// The parts as last made, and what they were made from.
#[derive(Default)]
pub struct Turned {
    /// what they were made from, and how many forms' sets came before them
    from: Option<(From, usize)>,
    /// each part's form, its grid in its form's, and its tiles
    sets: Vec<(usize, Mat4, tiles::Tiles)>,
}

impl Turned {
    /// The form of set `set`: a form's own set is its number, and a part on
    /// a grid of its own is its form's, with `others` forms' sets before it.
    pub fn owner_of(&self, set: usize, others: usize) -> usize {
        if set <= others {
            set
        } else {
            self.sets.get(set - others - 1).map_or(0, |t| t.0)
        }
    }

    /// Makes the parts again if what they are made from has changed, first
    /// taking back from `visible` what the last made gave, by the numbers
    /// its sets had, so that it is done before the forms' own sets change.
    /// Whether they were made again, for [`Turned::give`].
    pub fn refresh(&mut self, state: &State, visible: &mut shown::Shown) -> bool {
        let now: From = std::iter::once((&state.built, &state.paint, true))
            .chain(state.others.iter().map(|o| (&o.built, &o.paint, o.picked)))
            .enumerate()
            .filter(|(_, f)| !f.0.turned.is_empty())
            .map(|(n, (built, paint, picked))| (n, std::sync::Arc::as_ptr(built) as usize, paint.clone(), picked))
            .collect();
        let fresh = self.from.as_ref().is_none_or(|(from, before)| *from != now || *before != state.others.len());
        if !fresh {
            return false;
        }
        if let Some((_, before)) = &self.from {
            for (k, (_, _, tiles)) in self.sets.iter().enumerate() {
                for key in tiles.keys() {
                    visible.tile(before + 1 + k, *key, Vec::new());
                }
            }
        }
        let picked = state.picked();
        self.sets = state
            .turned_painted()
            .into_iter()
            .map(|part| {
                // (coloured as the form's own bricks are: see `state::drawn_colour`)
                let dim = (part.form != 0).then(|| picked.get(part.form).copied().unwrap_or(false));
                let drawn: Vec<tiles::Drawn> = part.bricks.iter().map(|(b, colour)| (*b, state::drawn_colour(*colour, dim), [false; 3])).collect();
                let mut tiles = tiles::Tiles::default();
                tiles.take(drawn.into_iter());
                let [x, y, z] = part.turn.map(|c| vec3(c[0] as f32, c[1] as f32, c[2] as f32));
                let at = vec3(part.at[0] as f32, part.at[1] as f32, part.at[2] as f32);
                (part.form, Mat4::from_cols(x.extend(0.0), y.extend(0.0), z.extend(0.0), at.extend(1.0)), tiles)
            })
            .collect();
        self.from = Some((now, state.others.len()));
        true
    }

    /// Gives the parts to the card and to `visible`: their tiles where they
    /// were made again (`fresh`), and every frame their grids, each its
    /// form's `grids` entry, moved where the form stands, then its own.
    pub fn give(&self, fresh: bool, state: &State, grids: &[Option<Mat4>], renderer: &mut dyn render::Renderer, visible: &mut shown::Shown) {
        let others = state.others.len();
        if fresh {
            renderer.sets(others + self.sets.len());
            visible.sets(others + self.sets.len());
            for (k, (_, _, tiles)) in self.sets.iter().enumerate() {
                for key in tiles.keys() {
                    visible.tile(others + 1 + k, *key, tiles.shared(key));
                }
            }
        }
        for (k, (form, part, _)) in self.sets.iter().enumerate() {
            let place = if *form == 0 { state.place } else { state.others[*form - 1].place };
            let stands = vec3(place[0] as f32 / 2.0, place[1] as f32 / 2.0, place[2] as f32 / 2.0);
            let grid = grids.get(*form).copied().flatten().unwrap_or(Mat4::identity()) * Mat4::from_translation(stands) * *part;
            renderer.set_grid(others + 1 + k, grid);
            visible.grid(others + 1 + k, grid);
        }
    }

    /// How many parts there are, each a set after the forms' own.
    pub fn len(&self) -> usize {
        self.sets.len()
    }
}
