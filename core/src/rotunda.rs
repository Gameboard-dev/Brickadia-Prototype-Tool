//! A round form drawn out past round, and a round greenhouse: how a sphere
//! is elongated (scaled into an ellipsoid, or vaulted: kept round with a
//! straight part in its middle), and the roof a glazed circle deep enough
//! to be a greenhouse stands under (docs/plan/glass.md, A rotunda).
//!
//! The user asked for both on 2026-11-21: a dome "dragged up (taller than a
//! hemisphere)" gains upright walls under its domed roof, a rotunda, and
//! elongating it is a choice, Stretch (the dome scaled into an ellipsoid,
//! as it always was) or Vault (a straight section in the middle with
//! rounded ends). Raised or drawn out, a Vault sphere keeps a round part
//! as wide as it is across and adds whole cells of straight wall or
//! barrel between; Stretch stays the default, so that every sphere made
//! before is the same bricks. A filled circle with glass deeper than half
//! as deep again as a circle starts (2026-11-22) is a round greenhouse:
//! upright glass walls round the circle under a roof of a dome, a cone or
//! flat, the dome being the Vault sphere's own rotunda (see
//! `glass::rotunda`).

mod settings;
pub use settings::{Rotunda, RotundaTable};

use crate::spec::{Form, Spec};
use glam::DVec3;

/// How a sphere is drawn out along an axis it is stretched past round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Elongate {
    /// scaled: an ellipsoid, as a sphere always was
    Stretch,
    /// kept round, with a straight part between its two halves: upright
    /// walls under a dome where it is taller than it is wide, a barrel
    /// vault with domed ends where it is longer one way than the other
    Vault,
}

/// The save's word for each way.
pub const ELONGATES: [(Elongate, &str); 2] = [(Elongate::Stretch, "stretch"), (Elongate::Vault, "vault")];

/// A round greenhouse's roof (see [`round_house`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Roof {
    /// half an ellipsoid as tall as the circle's radius: the rotunda
    Dome,
    /// a cone as tall as the circle's radius, its sides at 45 degrees on a circle
    Cone,
    /// a flat lid on the walls, within their height
    Flat,
}

/// The save's word for each roof.
pub const ROOFS: [(Roof, &str); 3] = [(Roof::Dome, "dome"), (Roof::Cone, "cone"), (Roof::Flat, "flat")];

/// The depth a circle starts at (`Spec::default`'s), from which a glazed
/// circle's threshold of a greenhouse is reckoned: the user's "more than
/// 1.5 times the Circle's default depth" (2026-11-22). A test holds it to
/// `Spec::default().depth`.
pub const USUAL_CIRCLE_DEPTH: i32 = 2;

/// How many times [`USUAL_CIRCLE_DEPTH`] a glazed circle must be deeper
/// than to be a round greenhouse; at it or under, it is a round window.
pub const GREENHOUSE_PAST: f64 = 1.5;

/// Whether a circle is built as a round greenhouse: filled, glazed, flat
/// (no round tube), lying flat (facing Z) and deeper than
/// [`GREENHOUSE_PAST`] times the depth a circle starts at. Its walls are
/// then the Depth tall and its roof `spec.rotunda.roof`.
///
/// Never a Canvas, which lays its picture on the circle's face whatever
/// its depth (see `crate::canvas`).
///
/// Lying flat, because a greenhouse's walls stand up from the ground: a
/// circle facing X or Y stands upright, a round window in a wall, and a
/// deep one is a window in a thick wall, which stays a window (the glass
/// tests' deep windows facing Y are those).
pub fn round_house(spec: &Spec) -> bool {
    spec.form == Form::Circle && spec.plane.min(2) == 2 && spec.fill && !spec.tube && crate::glass::glazed(spec) && spec.canvas.is_none() && spec.depth as f64 > GREENHOUSE_PAST * USUAL_CIRCLE_DEPTH as f64
}

/// A sphere as it is built: the ellipsoid of radii `round` about its
/// middle, its two halves pulled apart along each axis by `straight` on
/// each side, in whole cells, and the gap between filled by the
/// ellipsoid's middle section pushed straight across it. Where `straight`
/// is nothing it is the ellipsoid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub round: DVec3,
    pub straight: DVec3,
}

impl Plan {
    /// A sphere of `radius` stretched by `stretch` and drawn out as
    /// `elongate` says.
    ///
    /// Vaulted, its round part is as wide as the sphere is across its
    /// narrower way (x or y): the longer way is straight for the rest, and
    /// up the round part is no taller than it is wide, the rest of the
    /// height straight walls; a sphere squashed shorter than that keeps the
    /// ellipsoid's squash. The straight lengths are whole cells, so that the
    /// two halves are moved along the lattice and are cut the same; a
    /// length that rounds to nothing leaves that axis as Stretch has it,
    /// so a Vault sphere that is round, or squashed, is the same bricks as
    /// a Stretch one.
    pub fn of(radius: f64, stretch: DVec3, elongate: Elongate) -> Plan {
        let whole = stretch.max(DVec3::splat(0.05)) * radius;
        if elongate == Elongate::Stretch {
            return Plan { round: whole, straight: DVec3::ZERO };
        }
        let wide = whole.x.min(whole.y);
        let mut round = DVec3::new(wide, wide, whole.z.min(wide));
        let straight = (whole - round).round().max(DVec3::ZERO);
        for k in 0..3 {
            if straight[k] == 0.0 {
                round[k] = whole[k];
            }
        }
        if straight == DVec3::ZERO {
            round = whole;
        }
        Plan { round, straight }
    }

    /// A sphere's plan (see [`Plan::of`]).
    pub fn of_sphere(spec: &Spec) -> Plan {
        Plan::of(spec.radius, spec.stretch, spec.rotunda.elongate)
    }

    /// How far it reaches from its middle along each axis.
    pub fn reach(&self) -> DVec3 {
        self.round + self.straight
    }

    /// A place `q`, measured from the middle, as measured from the nearest
    /// place of the straight core the round part is swept along: where the
    /// ellipsoid of `round` is asked about it, the vaulted solid is.
    pub fn rounded(&self, q: DVec3) -> DVec3 {
        q - q.clamp(-self.straight, self.straight)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A circle's threshold of a greenhouse is reckoned from the depth a
    /// circle starts at, which is `Spec`'s.
    #[test]
    fn the_usual_circle_depth_is_the_specs() {
        assert_eq!(USUAL_CIRCLE_DEPTH, Spec::default().depth);
    }

    /// Stretch is the ellipsoid; Vault is too where nothing is longer than
    /// the round part, and otherwise keeps the round part as wide as the
    /// sphere is across and straightens the rest, in whole cells.
    #[test]
    fn a_vault_keeps_the_round_part_and_straightens_the_rest() {
        let s = |x: f64, y: f64, z: f64| DVec3::new(x, y, z);
        for stretch in [s(1.0, 1.0, 1.0), s(2.0, 1.0, 1.0), s(1.0, 1.0, 3.0), s(0.5, 0.5, 1.0)] {
            assert_eq!(Plan::of(10.0, stretch, Elongate::Stretch), Plan { round: stretch * 10.0, straight: DVec3::ZERO });
        }
        for stretch in [s(1.0, 1.0, 1.0), s(1.0, 1.0, 0.5), s(2.0, 2.0, 1.0), s(1.02, 1.0, 1.0)] {
            assert_eq!(Plan::of(10.0, stretch, Elongate::Vault), Plan::of(10.0, stretch, Elongate::Stretch), "{stretch}");
        }
        assert_eq!(Plan::of(10.0, s(1.0, 1.0, 2.0), Elongate::Vault), Plan { round: s(10.0, 10.0, 10.0), straight: s(0.0, 0.0, 10.0) });
        assert_eq!(Plan::of(10.0, s(2.5, 1.0, 1.0), Elongate::Vault), Plan { round: s(10.0, 10.0, 10.0), straight: s(15.0, 0.0, 0.0) });
        assert_eq!(Plan::of(10.0, s(3.0, 1.0, 2.0), Elongate::Vault), Plan { round: s(10.0, 10.0, 10.0), straight: s(20.0, 0.0, 10.0) });
        assert_eq!(Plan::of(10.0, s(3.0, 1.0, 0.5), Elongate::Vault), Plan { round: s(10.0, 10.0, 5.0), straight: s(20.0, 0.0, 0.0) });
        let plan = Plan::of(10.0, s(1.0, 1.0, 2.0), Elongate::Vault);
        assert_eq!(plan.rounded(s(3.0, 0.0, 7.0)), s(3.0, 0.0, 0.0));
        assert_eq!(plan.rounded(s(3.0, 0.0, 14.0)), s(3.0, 0.0, 4.0));
    }
}
