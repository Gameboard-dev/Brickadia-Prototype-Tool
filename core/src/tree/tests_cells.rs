//! `Model::cell_bits` against `Model::eval`: the samples the fitter is
//! given a cell at a time are those it would find one by one.

use super::*;

/// `Model::cell_bits`, which the fitter asks of a tree's cells in place
/// of `eval` at each sample, finds exactly the samples `eval` does, bit
/// for bit: on every kind grown (kept under 30 tall, for the time), a
/// hedge grown over a solid (`within`), and the plants cut off at a side
/// (`cut`). Every cell within a cell and a half of the surface is asked,
/// which is every cell the fitter asks about and more.
#[test]
fn a_trees_samples_are_found_exactly_as_eval_finds_them() {
    let base = DVec3::new(0.5, 0.5, 0.5);
    let mut models: Vec<(String, Model)> = KINDS.iter().filter(|(kind, _)| !matches!(kind.plant().grow, Grow::Pot)).map(|&(kind, name)| {
        let (height, spread) = Tree::usual_size(kind);
        let tall = height.min(30.0);
        (name.to_string(), Model::new(&Tree { seed: 3, ..Tree::of(kind) }, base, tall, spread * tall / height))
    }).collect();
    let ball = Over { solid: std::sync::Arc::new(|p: DVec3| p.distance(DVec3::new(0.0, 0.0, 10.0)) - 12.0), lo: DVec3::new(-12.0, -12.0, -2.0), hi: DVec3::new(12.0, 12.0, 22.0), half: 12.0 };
    models.push(("hedge over a ball".into(), Model::over(&Tree::of(Kind::Hedge), base, &ball)));
    models.push(("bracket without extras".into(), Model::new(&Tree { extras: false, ..Tree::of(Kind::Bracket) }, base, 20.0, 12.0)));
    let n = models.len();
    assert!(models[n - 2].1.within.is_some() && models[n - 1].1.cut.is_some());
    let (mut asked, mut inside) = (0usize, 0usize);
    for (name, model) in &models {
        let (lo, hi) = model.bounds();
        let (lo, hi) = (lo.floor() - 2.0, hi.ceil() + 2.0);
        for z in lo.z as i32..hi.z as i32 {
            for y in lo.y as i32..hi.y as i32 {
                for x in lo.x as i32..hi.x as i32 {
                    let cell = DVec3::new(x as f64, y as f64, z as f64);
                    if model.eval(cell + 0.5).abs() > 1.5 {
                        continue;
                    }
                    let want = crate::fit_volume::cell_bits(&|p| model.eval(p), cell);
                    assert_eq!(model.cell_bits(cell), want, "{name}, the cell at {cell}");
                    asked += 1;
                    inside += want.count_ones() as usize;
                }
            }
        }
    }
    // (and asked of enough: some samples in and some out, and cells by the thousand)
    assert!(asked > 100_000 && inside > asked * 2 && inside < asked * 62, "{asked} cells, {inside} samples inside");
}
