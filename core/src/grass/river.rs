//! A river kept as its control points (the user, 2026-11-24: "Why not just
//! use the same algorithm as the spline for a river?", and "'select' a
//! river and pull out its meander or 'bend' like you can with the spline
//! already"). A landscape keeps each river as a few added points
//! (`crate::spec::RIVER`): where each is, how far the river reaches to each
//! side there, and the height its bed is brought to there. Randomize sets
//! them; the build lays the bed from them here, as touches of the brush
//! along the Spline form's own curve through the points
//! (`crate::curves::catmull_rom`, centripetal Catmull-Rom), the reach and
//! the bed's height going evenly from each point to the next. The water,
//! the banks and the fall at the edge then come of that bed as they come of
//! any ground the brush digs (`super::water::spill`).
//!
//! So a river is bent by moving a point, as a Spline is, and made wider or
//! deeper at a point by its range and amount; and the river runs on from
//! the points that are left as it did.

use glam::DVec2;

use crate::tree::Sculpt;

/// The touches that lay a river's bed, from its control points in order:
/// each place, how far the river reaches to each side there, and the
/// height its bed is brought to. Touches that flatten with a sharp edge, so
/// the bed is level across with steep sides; half their reach apart, so
/// that they overlap into one bed; the first on the first point and the
/// last on the last.
pub(crate) fn bed(points: &[(DVec2, f64, f64)]) -> Vec<Sculpt> {
    let touch = |at: DVec2, range: f64, amount: f64| Sculpt { at: at.extend(0.0), range, amount, flatten: true, sharp: true, tufts: false, outline: None };
    match points.len() {
        0 => return Vec::new(),
        1 => return vec![touch(points[0].0, points[0].1, points[0].2)],
        _ => {}
    }
    let line: Vec<DVec2> = crate::curves::catmull_rom(&points.iter().map(|p| p.0.extend(0.0)).collect::<Vec<_>>(), false).map_or_else(|_| points.iter().map(|p| p.0).collect(), |line| line.iter().map(|p| p.truncate()).collect());
    // how far along the line each of its places is, and each control point (the curve goes through every one of them, in order)
    let mut gone = vec![0.0];
    for w in line.windows(2) {
        gone.push(gone[gone.len() - 1] + w[0].distance(w[1]));
    }
    let mut marks = Vec::with_capacity(points.len());
    let mut v = 0;
    for (p, _, _) in points {
        while v + 1 < line.len() && line[v].distance(*p) > 1e-6 {
            v += 1;
        }
        marks.push(gone[v]);
    }
    let long = gone[gone.len() - 1];
    // (the reach and the bed's height at `s` along: evenly from the point before to the point after)
    let at_s = |s: f64| {
        let k = marks.partition_point(|m| *m <= s).clamp(1, points.len() - 1);
        let t = ((s - marks[k - 1]) / (marks[k] - marks[k - 1]).max(1e-9)).clamp(0.0, 1.0);
        (points[k - 1].1 + (points[k].1 - points[k - 1].1) * t, points[k - 1].2 + (points[k].2 - points[k - 1].2) * t)
    };
    let (mut out, mut s, mut leg) = (Vec::new(), 0.0, 0);
    loop {
        while leg + 2 < line.len() && gone[leg + 1] < s {
            leg += 1;
        }
        let piece = (gone[leg + 1] - gone[leg]).max(1e-9);
        let place = line[leg].lerp(line[leg + 1], ((s - gone[leg]) / piece).clamp(0.0, 1.0));
        let (reach, amount) = at_s(s);
        out.push(touch(place, reach, amount));
        if s >= long {
            return out;
        }
        s = (s + 0.5 * reach.max(2.0)).min(long);
    }
}
