//! How symmetric the Cathedral's round windows are as built: for seeds 1
//! to 8 at radii 24, 40 and 64, the shares of the lead's front slice and
//! of the glass slice's colours that match their mirror image and their
//! image turned a quarter (see `glass::jags::symmetry`), and whether the
//! seed's rose repeats a whole number of times a quarter turn round.
//!
//!   cargo run --release -p brickloft-editor --example cathedral_symmetry

use brickloft_core::glass::cathedral::{self, Window};
use brickloft_core::glass::jags::{symmetry, Bricks};
use brickloft_core::glass::stained::{Outline, Subject};
use brickloft_core::glass::{Glass, Kind};
use brickloft_core::par::Threads;
use brickloft_core::spec::{build_with, Form, Spec};
use brickloft_core::DVec3;

fn main() {
    let mut all = [0.0f64; 4];
    let mut count = 0.0;
    for r in [24.0, 40.0, 64.0] {
        for seed in 1..=8u64 {
            let glass = Glass { kind: Kind::Stained, subject: Subject::Cathedral, piece: 8, lead: 1, seed, window: Window::Lancets, ..Glass::DEFAULT };
            let spec = Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, r + 0.5)], radius: r, depth: 3, fill: true, plane: 1, glass: Some(glass), ..Spec::default() };
            let bricks = Bricks::of(&build_with(&spec, false, Threads::ONE).unwrap());
            let low = bricks.low[1];
            // (the middle of the window's box: a circle is laid about a cell's middle or a lattice point, whichever
            // it is its own mirror image about; see `glass::circle`)
            let centre = [bricks.low[0] as f64 + bricks.n[0] as f64 / 2.0, bricks.low[2] as f64 + bricks.n[2] as f64 / 2.0];
            if std::env::var("SYM_BOX").is_ok() {
                let face = brickloft_core::glass::face_layer(&spec).unwrap();
                let p = &face.picture;
                let cells: Vec<(usize, usize)> = (0..p.w * p.h).filter(|i| p.colour_at(i % p.w, i / p.w).is_some()).map(|i| (i % p.w, i / p.w)).collect();
                let (x0, x1) = (cells.iter().map(|c| c.0).min().unwrap(), cells.iter().map(|c| c.0).max().unwrap());
                let (y0, y1) = (cells.iter().map(|c| c.1).min().unwrap(), cells.iter().map(|c| c.1).max().unwrap());
                println!("bricks from {:?} over {:?}; picture from {:?} over {}x{}; face x {x0}..={x1} y {y0}..={y1}", bricks.low, bricks.n, face.low, p.w, p.h);
            }
            if std::env::var("SYM_DIFF").is_ok_and(|s| s == format!("{seed}-{r}")) {
                let face = brickloft_core::glass::face_layer(&spec).unwrap();
                let (p, face_low) = (face.picture, face.low);
                let off = (0..p.w * p.h).filter(|i| p.colour_at(i % p.w, i / p.w) != p.colour_at(p.w - 1 - i % p.w, i / p.w)).count();
                println!("picture cells not their mirror image's colour: {off}");
                // (the cells of the glass slice whose colour is not their mirror image's, from the middle out)
                let at = |x: f64, y: f64| bricks.at([x, (low + 1) as f64 + 0.5, y]);
                for y in 0..bricks.n[2] {
                    for x in 0..bricks.n[0] {
                        let (px, py) = (bricks.low[0] as f64 + x as f64 + 0.5, bricks.low[2] as f64 + y as f64 + 0.5);
                        if at(px, py) != at(2.0 * centre[0] - px, py) && px > centre[0] {
                            let (cx, cy) = ((px - 0.5) as i64 - face_low[0] as i64, (py - 0.5) as i64 - face_low[1] as i64);
                            println!("differs at {px},{py}: {:?} and {:?}; drawn {:?} and {:?}", at(px, py), at(2.0 * centre[0] - px, py), p.colour_at(cx as usize, cy as usize), p.colour_at(p.w - 1 - cx as usize, cy as usize));
                        }
                    }
                }
            }
            let lead = symmetry(&bricks, 1, low, centre, r - 1.0, 4, false);
            let glass = symmetry(&bricks, 1, low + 1, centre, r - 1.0, 1, true);
            let plan = cathedral::plan(&cathedral::Design::of(seed), cathedral::reach(Outline::Round, 2 * r as i32 + 4, 1), cathedral::stone(1));
            let quarters = plan.rings.iter().all(|r| r.count % 4 == 0) && plan.medallion.is_none_or(|m| m.1 % 4 == 0);
            println!("r{r} seed {seed}{}: lead mirror {:.4} turned {:.4}; glass mirror {:.4} turned {:.4}", if quarters { " (turns a quarter)" } else { "" }, lead.0, lead.1, glass.0, glass.1);
            for (k, v) in [lead.0, lead.1, glass.0, glass.1].into_iter().enumerate() {
                all[k] += v;
            }
            count += 1.0;
        }
    }
    println!("mean: lead mirror {:.4} turned {:.4}; glass mirror {:.4} turned {:.4}", all[0] / count, all[1] / count, all[2] / count, all[3] / count);
}
