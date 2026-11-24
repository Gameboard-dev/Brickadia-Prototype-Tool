//! A change of colour alone recolours a glazed form's bricks without
//! fitting them again (`Built::recoloured`, `glass::hue`): the bricks
//! recoloured are the bricks in the same places, in the same order, and
//! the very bricks and colours a build of the new colours gives. The
//! Cathedral, whose glass under its lead's layer lies part to part, keeps
//! no hues and is built again.

use brickloft_core::curves::ArchType;
use brickloft_core::glass::{Glass, Kind, Pattern, Period, Subject, PERIODS};
use brickloft_core::spec::{build, Built, Form, Spec};
use brickloft_core::DVec3;

/// A glazed form of each way glass is laid: a dome, a greenhouse, a glass
/// room, a box glazed as one window, a round window, a ring, an arched
/// window and a spline's outline.
fn forms() -> Vec<(&'static str, Spec)> {
    let g = Some(Glass::DEFAULT);
    vec![
        ("dome", Spec { form: Form::Sphere, points: vec![DVec3::splat(0.5)], radius: 30.0, thick: 4.0, cut: Some((0.0, f64::INFINITY)), glass: g, ..Spec::default() }),
        ("greenhouse", Spec { form: Form::Arch(ArchType::Round), points: vec![DVec3::new(-20.5, 0.5, 0.5), DVec3::new(20.5, 0.5, 0.5)], thick: 4.0, depth: 60, glass: g, ..Spec::default() }),
        ("room", Spec { form: Form::Cube, points: vec![DVec3::new(0.0, 0.0, 12.0)], radius: 40.0, stretch: DVec3::new(1.0, 0.375, 0.3), thick: 3.0, glass: g, ..Spec::default() }),
        ("window", Spec { form: Form::Cube, points: vec![DVec3::new(0.5, 0.5, 20.5)], radius: 30.5, stretch: DVec3::new(1.0, 3.0 / 61.0, 41.0 / 61.0), fill: true, glass: g, ..Spec::default() }),
        ("round window", Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, 40.5)], radius: 40.0, depth: 3, fill: true, plane: 1, glass: g, ..Spec::default() }),
        ("ring", Spec { form: Form::Circle, points: vec![DVec3::new(0.5, 0.5, 40.5)], radius: 30.0, thick: 8.0, depth: 3, plane: 1, glass: g, ..Spec::default() }),
        ("arched", Spec { form: Form::Arch(ArchType::Round), points: vec![DVec3::new(-29.5, 0.5, 30.5), DVec3::new(30.5, 0.5, 30.5)], rise: Some(90.0), thick: 4.0, depth: 3, fill: true, glass: g, ..Spec::default() }),
        ("outline", Spec { form: Form::Spline, points: vec![DVec3::new(0.5, 0.5, 0.5), DVec3::new(40.5, 0.5, 30.5), DVec3::new(80.5, 0.5, 0.5), DVec3::new(40.5, 0.5, -30.5)], closed: true, fill: true, depth: 3, glass: g, ..Spec::default() }),
    ]
}

/// Each brick with its colour number, sorted: a build's bricks whatever their order.
fn listed(b: &Built) -> Vec<([i32; 3], [i32; 3], u8, String, u8)> {
    let mut l: Vec<_> = b.bricks.iter().zip(&b.shades).map(|(b, s)| (b.min, b.ext, b.mask, format!("{:?}", b.special), *s)).collect();
    l.sort();
    l
}

#[test]
fn a_change_of_colour_alone_recolours_the_bricks_as_a_build_would_colour_them() {
    let subjects = [(Subject::Geometric, Pattern::Random), (Subject::Geometric, Pattern::Striped), (Subject::Floral, Pattern::Random), (Subject::Grisaille, Pattern::Random), (Subject::Rose, Pattern::Random), (Subject::Cathedral, Pattern::Random)];
    for (name, base) in forms() {
        for (subject, pattern) in subjects {
            let at = |period: Period, colours: i32| Spec { glass: Some(Glass { kind: Kind::Stained, subject, pattern, period, colours, ..Glass::DEFAULT }), ..base.clone() };
            let from = at(Period::Mixed, 6);
            let first = build(&from).unwrap();
            // (a cathedral's picture, where the form has room for one: a dome, a greenhouse and a ring have none, and are coloured pieces)
            let cathedral = subject == Subject::Cathedral && !matches!(name, "dome" | "greenhouse" | "ring");
            assert_eq!(first.tints.is_none(), cathedral, "{name} {subject:?}: hues kept");
            if cathedral {
                assert!(first.recoloured(&from, &at(Period::Thirteenth, 6)).is_none(), "{name}: a cathedral is built again");
                continue;
            }
            let mut changed = false;
            for (period, _) in PERIODS {
                for colours in [2, 4, 8] {
                    let to = at(period, colours);
                    let recoloured = first.recoloured(&from, &to).unwrap_or_else(|| panic!("{name} {subject:?} {period:?} {colours}: not recoloured"));
                    assert_eq!(recoloured.bricks, first.bricks, "{name} {subject:?}: the same bricks in the same order");
                    assert_eq!(listed(&recoloured), listed(&build(&to).unwrap()), "{name} {subject:?} {period:?} {colours}: as a build colours them");
                    changed |= recoloured.shades != first.shades;
                }
            }
            // (coloured pieces take other colours; a picture of Grisaille or the Rose keeps its own)
            assert!(changed || subject != Subject::Geometric, "{name} {subject:?}: recoloured");
        }
    }
}

#[test]
fn a_change_of_more_than_colour_is_built_again() {
    let (_, base) = forms().swap_remove(4);
    let from = Spec { glass: Some(Glass { kind: Kind::Stained, ..Glass::DEFAULT }), ..base };
    let first = build(&from).unwrap();
    for to in [Spec { glass: Some(Glass { seed: 2, ..from.glass.unwrap() }), ..from.clone() }, Spec { glass: Some(Glass { lead: 2, ..from.glass.unwrap() }), ..from.clone() }, Spec { radius: 41.0, ..from.clone() }] {
        assert!(first.recoloured(&from, &to).is_none());
    }
}
