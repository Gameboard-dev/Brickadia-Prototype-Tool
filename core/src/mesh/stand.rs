//! A mesh stood in the lattice at a size ([`Stand`]), and the clock the
//! mesh code times its stages by.

use super::Mesh;
use glam::DVec3;

/// A mesh stood in the lattice: `size` microbricks along its longest side,
/// its box's low corner `PAD` cells in from the corner of the cells fitted.
pub struct Stand<'a> {
    pub mesh: &'a Mesh,
    pub size: f64,
}

pub(super) const PAD: f64 = 2.0;

impl Stand<'_> {
    /// How many cells are fitted along each axis, from 0.
    pub fn cells(&self) -> [i32; 3] {
        (self.mesh.half * 2.0 * self.size + 2.0 * PAD).ceil().to_array().map(|v| v as i32)
    }

    pub(super) fn to_mesh(&self, p: DVec3) -> DVec3 {
        (p - PAD) / self.size - self.mesh.half
    }

    pub(super) fn from_mesh(&self, p: DVec3) -> DVec3 {
        (p + self.mesh.half) * self.size + PAD
    }

    /// Distance from the mesh's surface at `p`, in cells, negative inside:
    /// to the nearest triangle, signed by the winding number.
    pub fn distance(&self, p: DVec3) -> f64 {
        self.mesh.signed(self.to_mesh(p)).0 * self.size
    }

}

pub(super) fn clock() -> impl FnMut() -> f64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut last = std::time::Instant::now();
        move || {
            let ms = last.elapsed().as_secs_f64() * 1000.0;
            last = std::time::Instant::now();
            ms
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        || 0.0
    }
}
