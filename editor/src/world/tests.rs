//! Tests of Save as World: the world holds the prefab's bricks one for
//! one, a world there is not written over unasked, and names are made
//! safe for Windows. Every world is written in a folder of the system's
//! temporary folder, never the game's.

use super::*;
use crate::brz::{prefab, prefab_within, seen};
use crate::paint::Paint;
use brdb::{BrFsReader, BrReader, Brdb, Brz, IntoReader};
use brickloft_core::shapes::{all_masks, CellBrick, Special};
use brickloft_core::spec::Spec;

/// A folder of its own for a test, empty.
fn scratch(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("brickloft-test-world-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

type Seen = (String, Option<[u16; 3]>, u8, [u8; 3], String, u8, [bool; 6], [i32; 3]);

/// Every brick of a file, grid by grid: the world's grid first, then each
/// other grid with where it stands and how it is turned, each grid's
/// bricks sorted (the two containers need not keep chunks in one order).
fn every_brick<T: BrFsReader>(file: &BrReader<T>) -> Vec<(String, Vec<Seen>)> {
    let data = file.read_global_data().expect("its bricks");
    let grid = |id: usize| {
        let mut all: Vec<Seen> = Vec::new();
        for chunk in file.brick_chunk_index(id).unwrap_or_default() {
            all.extend(file.brick_chunk_soa(id, chunk.index).unwrap().iter_bricks(chunk.index, data.clone()).map(|b| seen(&b.unwrap())));
        }
        all.sort();
        all
    };
    let mut grids = vec![("world".to_string(), grid(1))];
    for chunk in file.entity_chunk_index().unwrap_or_default() {
        for entity in file.entity_chunk(chunk).unwrap() {
            let id = entity.id.expect("a grid's id");
            let (l, r) = (entity.location, entity.rotation);
            grids.push((format!("grid at {:?} turned {:?}, frozen {}", [l.x, l.y, l.z], [r.x, r.y, r.z, r.w], entity.frozen), grid(id)));
        }
    }
    grids
}

/// The names of the files inside a world or prefab.
fn files_in<T: BrFsReader>(file: &BrReader<T>) -> Vec<String> {
    let mut names = Vec::new();
    file.get_fs().unwrap().for_each(&mut |f| {
        if f.is_file() {
            names.push(f.name().to_string());
        }
    });
    names
}

/// A ball of `radius` cells filled with one-cell bricks, as close
/// together as bricks can be, each of a shape and colour of its own so
/// that none could be merged: 113,000 of them at a radius of 30. With
/// an arch on a grid at an angle beside it, twice.
fn large_build(radius: i32) -> (Vec<Painted>, Vec<Placed>) {
    let masks = all_masks();
    let mut bricks = Vec::new();
    for x in -radius..=radius {
        for y in -radius..=radius {
            for z in 0..=2 * radius {
                let (dx, dy, dz) = (x, y, z - radius);
                if dx * dx + dy * dy + dz * dz > radius * radius {
                    continue;
                }
                let n = bricks.len();
                let mask = if n % 3 == 0 { brickloft_core::shapes::CUBE } else { masks[n % masks.len()] };
                // (unpainted, painted, and glass by its alpha)
                let colour = match n % 5 {
                    0 => None,
                    4 => Some([(x * 4 + 128) as u8, 90, (z * 4) as u8, 120]),
                    _ => Some([(x * 4 + 128) as u8, (y * 4 + 128) as u8, (z * 4) as u8, 255]),
                };
                bricks.push((CellBrick { special: Special::NONE, mask, min: [x, y, z], ext: [1, 1, 1] }, colour, 0, [0, 0, 0]));
            }
        }
    }
    use brickloft_core::DVec3;
    let arch = Spec { points: vec![DVec3::new(-7.5, 0.5, 0.5), DVec3::new(8.5, 0.5, 0.5)], thick: 3.0, ..Spec::default() };
    let tilted = Spec { grid: [0.0, 0.6, 0.0, 0.8], grid_at: [3.0, 0.0, 10.5], on_grid: 1, ..arch.clone() };
    let cells = brickloft_core::spec::build(&arch).unwrap().bricks;
    for form in 1..3 {
        bricks.extend(cells.iter().map(|c| (*c, Some([200, 40 * form as u8, 10, 255]), form, [0, 8 * form as i32 + 40, 0])));
    }
    let forms = vec![(Spec::default(), Paint::default(), [0; 3]), (tilted.clone(), Paint::default(), [0, 48, 0]), (tilted, Paint::default(), [0, 56, 0])];
    (bricks, forms)
}

#[test]
fn a_large_build_is_saved_as_a_world_brick_for_brick_as_its_prefab() {
    let (bricks, forms) = large_build(30);
    assert!(bricks.len() > 100_000, "{} bricks", bricks.len());
    let folder = scratch("large");
    let began = std::time::Instant::now();
    let saved = save(&bricks, &forms, &folder, "Large ball", false).unwrap();
    let took = began.elapsed();
    println!("{} bricks saved as a world of {} bytes in {took:?}", saved.bricks, saved.bytes);
    assert_eq!(saved.path, folder.join("Large ball.brdb"));
    assert_eq!(saved.bricks, bricks.len());
    // (the part it was written as has been moved, not left beside it)
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);

    let prefab_bytes = prefab(&bricks, &forms).unwrap().to_brz_vec().unwrap();
    let from_prefab = every_brick(&Brz::read_slice(&prefab_bytes).unwrap().into_reader());
    let file = Brdb::open(&saved.path).unwrap().into_reader();
    let from_world = every_brick(&file);
    // the same grids, each with the same bricks: asset, size, turn, colour, material, what it stops, place
    assert_eq!(from_world.len(), 2, "the world's grid and the one at an angle");
    assert_eq!(from_world.iter().map(|g| &g.0).collect::<Vec<_>>(), from_prefab.iter().map(|g| &g.0).collect::<Vec<_>>());
    assert_eq!(from_world.iter().map(|g| g.1.len()).sum::<usize>(), bricks.len(), "every brick is in the world");
    for ((grid, world), (_, prefab)) in from_world.iter().zip(&from_prefab) {
        assert_eq!(world.len(), prefab.len(), "{grid}");
        if let Some(k) = (0..world.len()).find(|&k| world[k] != prefab[k]) {
            panic!("{grid}: brick {k} of the world is {:?}, of the prefab {:?}", world[k], prefab[k]);
        }
    }

    // a world's bundle, named, with the forms the prefab carries; World.json and no Prefab.json
    let bundle = file.bundle_json().unwrap();
    assert_eq!((bundle.level_type.as_str(), bundle.name.as_str()), ("World", "Large ball"));
    assert_eq!(bundle.description, Brz::read_slice(&prefab_bytes).unwrap().into_reader().bundle_json().unwrap().description);
    assert!(bundle.created_at.starts_with("20") && bundle.created_at == bundle.updated_at, "{}", bundle.created_at);
    let names = files_in(&file);
    assert!(names.iter().any(|n| n == "World.json") && !names.iter().any(|n| n == "Prefab.json"), "{names:?}");
    // and the editor reads its forms back from it, as from a prefab
    assert_eq!(crate::store::forms_in(&bundle.description).unwrap().len(), forms.len());
    drop(file);
    let _ = std::fs::remove_dir_all(&folder);
}

/// Every brick of a file where it stands, by the place and turn of the
/// grid it is on: the world's grid, and a grid at the world's origin
/// unturned, are one; a brick on a grid other than the world's is put
/// back where `World::add_brick_grid` had it (half a chunk on). Also the
/// most bricks in a chunk of any grid, from the bricks themselves.
fn bricks_by_place<T: BrFsReader>(file: &BrReader<T>) -> (std::collections::BTreeMap<String, Vec<Seen>>, usize, usize) {
    let data = file.read_global_data().expect("its bricks");
    let mut out: std::collections::BTreeMap<String, Vec<Seen>> = std::collections::BTreeMap::new();
    let (mut most, mut grids) = (0, 1);
    let mut grid = |id: usize, key: String, shift: i32| {
        let all = out.entry(key).or_default();
        for chunk in file.brick_chunk_index(id).unwrap_or_default() {
            let soa = file.brick_chunk_soa(id, chunk.index).unwrap();
            // (the length of each array the game reads, against the bricks the chunk's index says it holds)
            assert_eq!(soa.brick_type_indices.len(), chunk.num_bricks as usize);
            assert_eq!(soa.relative_positions.len(), chunk.num_bricks as usize);
            most = most.max(soa.brick_type_indices.len()).max(soa.owner_indices.len()).max(soa.colors_and_alphas.len());
            all.extend(soa.iter_bricks(chunk.index, data.clone()).map(|b| {
                let mut s = seen(&b.unwrap());
                s.7 = s.7.map(|v| v + shift);
                s
            }));
        }
    };
    let origin = format!("at {:?} turned {:?}", [0.0f32; 3], [0.0f32, 0.0, 0.0, 1.0]);
    grid(1, origin, 0);
    for chunk in file.entity_chunk_index().unwrap_or_default() {
        for entity in file.entity_chunk(chunk).unwrap() {
            let (l, r) = (entity.location, entity.rotation);
            assert!(entity.frozen);
            grid(entity.id.expect("a grid's id"), format!("at {:?} turned {:?}", [l.x, l.y, l.z], [r.x, r.y, r.z, r.w]), brdb::CHUNK_HALF);
            grids += 1;
        }
    }
    for all in out.values_mut() {
        all.sort();
    }
    (out, most, grids)
}

/// The same bricks in the same places, said by the first that differs.
fn same_bricks(got: &std::collections::BTreeMap<String, Vec<Seen>>, meant: &std::collections::BTreeMap<String, Vec<Seen>>) {
    assert_eq!(got.keys().collect::<Vec<_>>(), meant.keys().collect::<Vec<_>>());
    for ((grid, got), meant) in got.iter().zip(meant.values()) {
        assert_eq!(got.len(), meant.len(), "{grid}");
        if let Some(k) = (0..got.len()).find(|&k| got[k] != meant[k]) {
            panic!("{grid}: brick {k} is {:?}, meant {:?}", got[k], meant[k]);
        }
    }
}

/// The bricks of a world in memory, as [`bricks_by_place`] reads a file.
fn bricks_in(world: &brdb::World) -> std::collections::BTreeMap<String, Vec<Seen>> {
    let mut out: std::collections::BTreeMap<String, Vec<Seen>> = std::collections::BTreeMap::new();
    let origin = format!("at {:?} turned {:?}", [0.0f32; 3], [0.0f32, 0.0, 0.0, 1.0]);
    out.entry(origin).or_default().extend(world.bricks.iter().map(seen));
    for (entity, bricks) in &world.grids {
        let (l, r) = (entity.location, entity.rotation);
        // (`add_brick_grid` has taken half a chunk off each)
        let key = format!("at {:?} turned {:?}", [l.x, l.y, l.z], [r.x, r.y, r.z, r.w]);
        out.entry(key).or_default().extend(bricks.iter().map(|b| {
            let mut s = seen(b);
            s.7 = s.7.map(|v| v + brdb::CHUNK_HALF);
            s
        }));
    }
    for all in out.values_mut() {
        all.sort();
    }
    out
}

/// A block of one-cell bricks `side` cells each way, from the origin up,
/// so close together that it all lies in one chunk of the game's: shapes
/// and colours of every kind among them, as in [`large_build`].
fn dense_block(side: i32) -> Vec<Painted> {
    let masks = all_masks();
    let mut bricks = Vec::with_capacity((side * side * side) as usize);
    for x in 0..side {
        for y in 0..side {
            for z in 0..side {
                let n = bricks.len();
                let mask = if n % 3 == 0 { brickloft_core::shapes::CUBE } else { masks[n % masks.len()] };
                let colour = match n % 5 {
                    0 => None,
                    4 => Some([(x % 256) as u8, 90, (z % 256) as u8, 120]),
                    _ => Some([(x % 256) as u8, (y % 256) as u8, (z % 256) as u8, 255]),
                };
                bricks.push((CellBrick { special: Special::NONE, mask, min: [x, y, z], ext: [1, 1, 1] }, colour, 0, [0, 0, 0]));
            }
        }
    }
    bricks
}

#[test]
fn bricks_over_a_chunks_limit_go_on_grids_of_their_own_each_where_it_was() {
    let (bricks, forms) = large_build(30);
    // the ball, whose chunks of the world's grid hold tens of thousands each, at a limit of 500; and the arches
    // alone, whose grid at an angle holds a few dozen, at a limit of a third of them
    let arches: Vec<Painted> = bricks.iter().filter(|b| b.2 > 0).copied().collect();
    let on_arches = prefab_within(&arches, &forms, usize::MAX).unwrap().grids[0].1.len();
    assert!(on_arches > 30, "{on_arches}");
    let folder = scratch("split");
    std::fs::create_dir_all(&folder).unwrap();
    for (bricks, most) in [(&bricks, 500), (&arches, on_arches / 3)] {
        let whole = prefab_within(bricks, &forms, usize::MAX).unwrap();
        let split = prefab_within(bricks, &forms, most).unwrap();
        assert!(split.grids.len() >= whole.grids.len() + 2, "{} grids", split.grids.len());
        // the bricks of the world in memory are those of the whole one, each where it was, each grid frozen
        let meant = bricks_in(&whole);
        same_bricks(&bricks_in(&split), &meant);
        // and so are those written, as a prefab and as a world, with no chunk over the limit
        let prefab_bytes = split.to_brz_vec().unwrap();
        let (from_prefab, most_in_prefab, grids) = bricks_by_place(&Brz::read_slice(&prefab_bytes).unwrap().into_reader());
        assert!(most_in_prefab <= most && grids == split.grids.len() + 1, "{most_in_prefab} in a chunk, {grids} grids");
        same_bricks(&from_prefab, &meant);
        let path = folder.join(format!("Split {most}.brdb"));
        Brdb::create(&path).unwrap().save("test", &split).unwrap();
        let (from_world, most_in_world, _) = bricks_by_place(&Brdb::open(&path).unwrap().into_reader());
        assert!(most_in_world <= most, "{most_in_world} in a chunk");
        same_bricks(&from_world, &meant);
        // the prefab is placed by the world's grid as built, not the part left on it
        let bounds = |w: &brdb::World| w.meta.prefab.as_ref().map(|p| format!("{p:?}"));
        assert_eq!(bounds(&split), bounds(&whole));
    }
    // a build under the limit is written as it was
    let few = prefab_within(&bricks[..500], &forms[..1], 500).unwrap();
    assert!(few.grids.is_empty() && few.bricks.len() == 500);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_world_of_over_a_million_bricks_in_one_chunk_is_saved_with_no_chunk_over_the_games_limit() {
    // 104 cells each way: 1,124,864 bricks in 208 units each way, a tenth of a chunk
    let bricks = dense_block(104);
    let forms = vec![(Spec::default(), Paint::default(), [0; 3])];
    assert!(bricks.len() > crate::brz::MOST_IN_A_CHUNK, "{}", bricks.len());
    let folder = scratch("dense");
    let began = std::time::Instant::now();
    let saved = save(&bricks, &forms, &folder, "Dense", false).unwrap();
    println!("{} bricks saved as a world of {} bytes in {:?}", saved.bricks, saved.bytes, began.elapsed());
    let (got, most, grids) = bricks_by_place(&Brdb::open(&saved.path).unwrap().into_reader());
    // two grids: the world's, and one at its origin, of about half each
    assert_eq!(grids, 2);
    assert!(most <= crate::brz::MOST_IN_A_CHUNK && most < bricks.len() * 6 / 10, "{most} in a chunk");
    same_bricks(&got, &bricks_in(&prefab_within(&bricks, &forms, usize::MAX).unwrap()));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_world_already_there_is_replaced_only_when_asked_and_the_old_is_kept_otherwise() {
    let (bricks, forms) = large_build(3);
    let folder = scratch("taken");
    let first = save(&bricks, &forms, &folder, "Taken", false).unwrap();
    let before = std::fs::read(&first.path).unwrap();
    // a second of the same name is refused, naming the file, and the first is untouched
    let fewer = &bricks[..10];
    assert_eq!(save(fewer, &forms, &folder, "Taken", false).unwrap_err(), NotSaved::Taken(first.path.clone()));
    // (as is one whose name cleans to the same file)
    assert_eq!(save(fewer, &forms, &folder, "  Ta:ken. ", false).unwrap_err(), NotSaved::Taken(first.path.clone()));
    assert_eq!(std::fs::read(&first.path).unwrap(), before);
    // asked to, it is replaced: the new world alone, not a revision added to the old
    let replaced = save(fewer, &forms, &folder, "Taken", true).unwrap();
    assert_eq!(replaced.path, first.path);
    let file = Brdb::open(&replaced.path).unwrap().into_reader();
    assert_eq!(every_brick(&file).iter().map(|g| g.1.len()).sum::<usize>(), 10);
    drop(file);
    // another name is another world beside it
    assert_eq!(save(fewer, &forms, &folder, "Taken 2", false).unwrap().path, folder.join("Taken 2.brdb"));
    let mut names: Vec<String> = std::fs::read_dir(&folder).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    assert_eq!(names, ["Taken 2.brdb", "Taken.brdb"], "nothing else is left in the folder");
    // nothing to save is said, and writes nothing
    assert!(matches!(save(&[], &forms, &folder, "Empty", false), Err(NotSaved::Failed(_))));
    assert!(!folder.join("Empty.brdb").exists());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_save_cancelled_while_it_is_written_leaves_nothing_in_the_folder() {
    let (bricks, forms) = large_build(3);
    let folder = scratch("cancelled");
    let progress = brickloft_core::progress::Progress::new();
    progress.cancel();
    assert!(brickloft_core::progress::run(&progress, || save(&bricks, &forms, &folder, "Cancelled", false)).is_err());
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0, "neither the world nor its part is left");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_name_is_made_a_windows_file_name() {
    for (name, stem) in [
        ("Brick Vista", "Brick Vista"),
        ("  Gothic arch 2 ", "Gothic arch 2"),
        ("a/b\\c:d*e?f\"g<h>i|j", "abcdefghij"),
        ("tab\tand\nline", "tabandline"),
        ("ends in dots...", "ends in dots"),
        ("..", NAMELESS),
        ("", NAMELESS),
        ("???", NAMELESS),
        ("con", "_con"),
        ("NUL.x", "_NUL.x"),
        ("com1", "_com1"),
        ("LPT9", "_LPT9"),
        ("console", "console"),
        ("com10", "com10"),
        ("Château d'eau", "Château d'eau"),
    ] {
        assert_eq!(file_stem(name), stem, "{name:?}");
    }
    // long names are cut, and the cut leaves no space at the end
    let long = format!("{} tail", "x".repeat(LONGEST - 1));
    assert_eq!(file_stem(&long), "x".repeat(LONGEST - 1));
    assert_eq!(file_stem(&"é".repeat(300)).chars().count(), LONGEST);
    assert_eq!(path_in(Path::new("w"), "a:b"), Path::new("w").join("ab.brdb"));
    assert_eq!(usual_name("  ", "Landscape"), "Brickloft Landscape");
    assert_eq!(usual_name(" My hill ", "Landscape"), "My hill");
}

#[test]
fn times_are_written_as_the_game_writes_them() {
    assert_eq!(stamp(0), "1970.01.01-00.00.00");
    // the leap day of 2000, and a second before the next day
    assert_eq!(stamp(951_782_400), "2000.02.29-00.00.00");
    assert_eq!(stamp(951_868_799), "2000.02.29-23.59.59");
    assert_eq!(stamp(1_795_305_600 + 3_600 + 61), "2026.11.22-01.01.01");
}

#[test]
fn the_folder_is_the_one_asked_for_else_the_games_else_the_editors_with_why() {
    let game = scratch("game-worlds");
    let ours = || Ok(PathBuf::from("ours"));
    // asked for: used, whether or not the game's is there
    assert_eq!(choose(Some(PathBuf::from("given")), Some(game.clone()), ours()).unwrap(), Folder { path: "given".into(), fallback: None });
    // the game's, not there: the editor's own, saying which was looked for and what to do
    let fallen = choose(None, Some(game.clone()), ours()).unwrap();
    assert_eq!(fallen.path, PathBuf::from("ours"));
    assert!(fallen.fallback.as_ref().unwrap().contains(&game.display().to_string()), "{fallen:?}");
    let said = told(&Saved { path: PathBuf::from("ours").join("A.brdb"), bricks: 1, bytes: 2 }, &fallen);
    assert!(said.starts_with("Saved the world") && said.contains("was not found, so it was saved here instead") && said.contains(FOLDER_VARIABLE), "{said}");
    assert!(choose(None, None, ours()).unwrap().fallback.unwrap().contains("not known"));
    // the game's, there: used
    std::fs::create_dir_all(&game).unwrap();
    assert_eq!(choose(None, Some(game.clone()), ours()).unwrap(), Folder { path: game.clone(), fallback: None });
    // nowhere at all: said, with what to do
    assert!(choose(None, None, Err("no home".into())).unwrap_err().contains(FOLDER_VARIABLE));
    // and under a test, never the game's
    assert!(folder().unwrap().path.starts_with(std::env::temp_dir()));
    let _ = std::fs::remove_dir_all(&game);
}
