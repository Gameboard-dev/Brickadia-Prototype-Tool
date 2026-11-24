//! The Texture list's choice for the form being edited: which texture it
//! is built in, and making it another, with what the last one changed put
//! back (see [`Raised`]). In a file of its own, as a concern of the state's.

use super::*;

impl State {
    /// The texture the form being edited is built in, as the Texture list
    /// has it: glass only on a form that is glazed, a Canvas only on a form
    /// with a flat face (see `brickloft_core::canvas::offered`), and hedge
    /// only on an arch or a maze.
    pub fn texture(&self) -> Texture {
        let s = &self.spec;
        let glazes = matches!(self.form, Menu::Arch | Menu::Cube | Menu::Sphere | Menu::Circle | Menu::Spline);
        let canvas = s.canvas.is_some() && matches!(self.form, Menu::Arch | Menu::Cube | Menu::Circle | Menu::Spline);
        let hedged = (self.form == Menu::Maze && s.maze.hedge) || (self.form == Menu::Arch && s.hedge);
        match (s.glass, s.stones, s.mosaic) {
            _ if canvas => Texture::Canvas,
            (Some(_), ..) if glazes => Texture::Glass,
            _ if hedged => Texture::Hedge,
            (_, Some(_), _) => Texture::Stones,
            (_, _, Some(laid)) => Texture::Mosaic(laid.style.min(brickloft_core::pattern::STYLES.len() - 1)),
            _ => Texture::None,
        }
    }

    /// Make the form being edited of the texture `to`, as the Texture list
    /// does: the form first goes back to how it was before the texture it
    /// leaves (see [`Raised`]), then takes the new texture as it starts out,
    /// and its colours become the new texture's (see [`own_paint`]).
    ///
    /// The user, 2026-11-20: "Switching from 'Hedge' Texture ... to another
    /// (different) Texture (including None) fails to revert the differences
    /// to the form that 'Hedge' makes": an arch made hedge and then brick
    /// stayed 6 by 6, the least a hedge can be. And the colours: "switching
    /// from 'Stained Glass' to 'Medallions' doesn't reset the colour palette
    /// so the medallions get stained glass semi-transparent colours". The
    /// list kept the colours whenever they were in none of the last
    /// texture's sets, and a stained arch's are in none of plain glass's.
    pub fn set_texture(&mut self, to: Texture) {
        use brickloft_core::tree::{Kind, Tree};
        let from = self.texture();
        if from == to {
            return;
        }
        let was = self.full_spec();
        if let Some(raised) = self.raised.take().filter(|r| r.texture == from) {
            raised.put_back(&mut self.spec);
        }
        let before = (self.spec.thick, self.spec.depth, self.spec.fill, self.spec.tree);
        let walls = self.form == Menu::Maze;
        let form = self.form;
        let s = &mut self.spec;
        // (cobbles start uneven: all alike, they are a grid of squares)
        let mosaic = |style: usize| brickloft_core::pattern::Mosaic { style, uneven: if brickloft_core::pattern::STYLES[style].name == "cobblestone" { [60, 60] } else { [0; 2] }, ..brickloft_core::pattern::Mosaic::usual() };
        // (a hedge is grown as the Plant form's hedge starts out, not as whatever plant the form last was)
        let hedge_plant = Tree { seed: s.tree.seed, ..Tree::of(Kind::Hedge) };
        if walls {
            // a maze's walls: hedge or not, and a pattern or none (its bricks staggered by half in level courses, as they were before the two staggers)
            s.maze.hedge = to == Texture::Hedge;
            s.stones = None;
            s.mosaic = if let Texture::Mosaic(style) = to { Some(brickloft_core::pattern::Mosaic { horizontal_stagger: false, ..mosaic(style) }) } else { None };
            // (a hedge is thicker than a wall need be, and no thinner than a hedge can be)
            if s.maze.hedge {
                s.thick = s.thick.max(brickloft_core::maze::USUAL_HEDGE);
                s.tree = hedge_plant;
            }
        } else {
            // An arch built as hedge: no thinner or less deep than a hedge
            // can be. (The solid is thickened to that when it is built in
            // any case; the sliders are moved so that they say what is
            // built.)
            s.hedge = to == Texture::Hedge;
            if s.hedge {
                let (thick, deep) = brickloft_core::spec::hedge_size(s);
                (s.thick, s.depth) = (thick, deep as i32);
                s.tree = hedge_plant;
            }
            // Glass, as it starts out. Its frame is the form's wall and its
            // panes a sheet at the middle of it, so a wall no thicker than
            // the pane leaves the frame flush with the glass: the slider is
            // moved up to the least that stands the frame proud on both
            // faces (4 on a sphere or an arch, whose panes are 2 thick; 3
            // on a box's, which are 1; and a circle's depth to 3, its pane
            // being 1 of them, which is also the least a round window is
            // built at).
            s.glass = (to == Texture::Glass).then_some(brickloft_core::glass::Glass::DEFAULT);
            if s.glass.is_some() {
                match form {
                    Menu::Cube => s.thick = s.thick.max(3.0),
                    Menu::Circle => s.depth = s.depth.max(brickloft_core::glass::LEAST_WINDOW),
                    _ => s.thick = s.thick.max(4.0),
                }
            }
            // A Canvas, as it starts out: Pixels at Detail 20, opaque, its picture
            // the one the form had when it was last a Canvas, if any (see
            // `brickloft_core::spec::Spec::picture`). It is laid on a flat
            // face, so an arch, a circle or a spline is filled, as a ring
            // given glass is; and it is laid as a window is, at least 3
            // through (see `brickloft_core::canvas::glazed`), so the slider
            // says so. Both are put back when the Canvas is left.
            s.canvas = (to == Texture::Canvas).then_some(brickloft_core::canvas::Canvas::DEFAULT);
            if s.canvas.is_some() {
                match form {
                    Menu::Cube => s.thick = s.thick.max(brickloft_core::glass::LEAST_WINDOW as f64),
                    _ => (s.fill, s.depth) = (true, s.depth.max(brickloft_core::glass::LEAST_WINDOW)),
                }
            }
            s.stones = (to == Texture::Stones).then_some(brickloft_core::pattern::Stones { size: 10.0, gap: 1.5, uneven: 0.5, seed: 1 });
            s.mosaic = if let Texture::Mosaic(style) = to { Some(mosaic(style)) } else { None };
        }
        // (glass's or the Canvas's own fallbacks, such as a ring's Fill ticked, made now, so that what they change is put back with the rest when the texture is left)
        if matches!(to, Texture::Glass | Texture::Canvas) {
            self.settle_orders();
        }
        let s = &self.spec;
        let raised = Raised { thick: changed_from(before.0, s.thick), depth: changed_from(before.1, s.depth), fill: changed_from(before.2, s.fill), tree: changed_from(before.3, s.tree), ..Raised::new(to) };
        self.raised = (!raised.nothing()).then_some(raised);
        // A texture comes in its own colours, alpha and all: see `own_paint`.
        if let Some(paint) = own_paint(Some(&was), &self.full_spec(), &self.paint) {
            self.paint = paint;
        }
    }
}
