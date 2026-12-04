//! A built window seen straight on, as the bricks show it: for each of a
//! grid of points across its face, the shade of the first brick a ray
//! from the front meets. The Cathedral's tests compare how much of it is
//! lead and stone with the sketch drawn from its geometry, and the sketch
//! example draws it beside the sketch, so that the bricks are judged and
//! not only the drawing they were laid from.

use crate::shapes::{inside_shape, shape_info};
use crate::spec::Built;

/// A window seen from the front: `per` points to a cell each way, `w` by
/// `h` points from the low corner `low` (in cells, across and up), each
/// the shade of the brick seen there or `None` where no brick is.
pub struct Front {
    pub w: usize,
    pub h: usize,
    pub per: usize,
    pub low: [i32; 2],
    pub shade: Vec<Option<u8>>,
    /// each point's brick's own colour, for a window drawn from a picture
    /// (see `spec::Built::tints`); `None` where it has none
    pub tint: Vec<Option<[u8; 3]>>,
}

impl Front {
    /// `built` seen from the low side of `axis` (the depth), its face
    /// across the other two axes in order, `per` points to a cell each way.
    /// Each point is looked at down the depth at `per` places in every
    /// cell, so that the open half of a wedge shows what is behind it.
    pub fn of(built: &Built, axis: usize, per: usize) -> Front {
        let (u, v) = match axis {
            0 => (1, 2),
            1 => (0, 2),
            _ => (0, 1),
        };
        let mut low = [i32::MAX; 2];
        let mut high = [i32::MIN; 2];
        for b in &built.bricks {
            low = [low[0].min(b.min[u]), low[1].min(b.min[v])];
            high = [high[0].max(b.min[u] + b.ext[u]), high[1].max(b.min[v] + b.ext[v])];
        }
        if built.bricks.is_empty() {
            return Front { w: 0, h: 0, per, low: [0, 0], shade: Vec::new(), tint: Vec::new() };
        }
        let (w, h) = (((high[0] - low[0]) as usize) * per, ((high[1] - low[1]) as usize) * per);
        // (the nearest depth seen at each point so far, in steps of 1 / per of a cell)
        let mut near = vec![i64::MAX; w * h];
        let mut shade = vec![None; w * h];
        let mut tint = vec![None; w * h];
        for (i, b) in built.bricks.iter().enumerate() {
            let Some(info) = shape_info(b.mask) else { continue };
            let colour = built.shades.get(i).copied().unwrap_or(0);
            let own = built.colours.get(i).copied().flatten();
            let (eu, ev, ed) = (b.ext[u] as usize * per, b.ext[v] as usize * per, b.ext[axis] as usize * per);
            for a in 0..eu {
                for c in 0..ev {
                    // (the first place down the depth the brick holds this point)
                    let Some(d) = (0..ed).find(|&d| {
                        let mut t = [0.0; 3];
                        t[u] = (a as f64 + 0.5) / eu as f64;
                        t[v] = (c as f64 + 0.5) / ev as f64;
                        t[axis] = (d as f64 + 0.5) / ed as f64;
                        !b.special.is_none() || inside_shape(info, t[0], t[1], t[2])
                    }) else {
                        continue;
                    };
                    let x = (b.min[u] - low[0]) as usize * per + a;
                    let y = (b.min[v] - low[1]) as usize * per + c;
                    let depth = b.min[axis] as i64 * per as i64 + d as i64;
                    let at = x + w * y;
                    if depth < near[at] {
                        near[at] = depth;
                        shade[at] = Some(colour);
                        tint[at] = own;
                    }
                }
            }
        }
        Front { w, h, per, low, shade, tint }
    }

    /// The share of the points seen whose shade is `dark` (lead and stone,
    /// [`super::FRAME`]) among those with a brick, within `within` of the
    /// middle (in cells, or everywhere for `None`).
    pub fn dark_share(&self, dark: u8, within: Option<([f64; 2], f64)>) -> f64 {
        let (mut seen, mut black) = (0usize, 0usize);
        for y in 0..self.h {
            for x in 0..self.w {
                let Some(s) = self.shade[x + self.w * y] else { continue };
                if let Some((c, r)) = within {
                    let p = [self.low[0] as f64 + (x as f64 + 0.5) / self.per as f64, self.low[1] as f64 + (y as f64 + 0.5) / self.per as f64];
                    if (p[0] - c[0]).hypot(p[1] - c[1]) > r {
                        continue;
                    }
                }
                seen += 1;
                black += (s == dark) as usize;
            }
        }
        black as f64 / seen.max(1) as f64
    }
}
