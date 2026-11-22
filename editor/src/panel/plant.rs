//! The Plant form's controls in the side panel: its kind, its settings by kind, its size and its pot.

use super::*;

/// What a kind of plant is called in the panel's list.
///
/// A `match` on the kind and not a list in the order of
/// `brickloft_core::tree::Kind`, which it was: a kind put anywhere but at
/// the end of that enum moved every later name onto the wrong plant, and
/// nothing said so. Now a kind added there does not build until it has a
/// name here.
pub(super) fn plant_title(kind: brickloft_core::tree::Kind) -> &'static str {
    use brickloft_core::tree::Kind;
    match kind {
        Kind::Pine => "Pine tree",
        Kind::Palm => "Palm tree",
        Kind::Oak => "Oak tree",
        Kind::Beech => "Beech tree",
        Kind::Boxwood => "Boxwood bush",
        Kind::Hedge => "Hedge",
        Kind::Peony => "Peony",
        Kind::Sunflower => "Sunflower",
        Kind::Tulip => "Tulip",
        Kind::Hydrangea => "Hydrangea",
        Kind::Petunia => "Petunias",
        Kind::Reeds => "Reeds",
        Kind::Birch => "Birch tree",
        Kind::Willow => "Willow tree",
        Kind::DatePalm => "Date palm",
        Kind::ScotsPine => "Scots pine",
        Kind::Cypress => "Cypress",
        Kind::Yucca => "Yucca",
        Kind::Daisy => "Daisies",
        Kind::Daffodil => "Daffodils",
        Kind::Bed => "Bed of mixed flowers",
        Kind::Cherry => "Cherry blossom tree",
        Kind::Flower => "Single flower",
        Kind::Potted => "Potted plant",
        Kind::Basket => "Hanging basket",
        Kind::WindowBox => "Window box",
        Kind::Trellis => "Trellis",
        Kind::Saguaro => "Saguaro",
        Kind::OrganPipe => "Organ pipe cactus",
        Kind::Barrel => "Barrel cactus",
        Kind::Candelabra => "Candelabra euphorbia",
        Kind::PricklyPear => "Prickly pear",
        Kind::Agave => "Agave",
        Kind::Aloe => "Aloe",
        Kind::FlyAgaric => "Fly agaric",
        Kind::Porcini => "Porcini",
        Kind::Chanterelle => "Chanterelle",
        Kind::Bracket => "Bracket fungus",
        Kind::Vine => "Climbing vine",
        Kind::Kapok => "Kapok tree",
        Kind::Banana => "Banana",
        Kind::TreeFern => "Tree fern",
        Kind::Bamboo => "Bamboo",
        Kind::Monstera => "Monstera",
        Kind::ElephantEar => "Elephant ear",
        Kind::BirdOfParadise => "Bird of paradise",
        Kind::Heliconia => "Heliconia",
        Kind::Hibiscus => "Hibiscus",
        Kind::Orchid => "Orchid",
        Kind::Liana => "Liana",
    }
}

/// The controls of a tree: its kind, its size, the three settings each
/// kind has under its own names, and which tree of the kind it is.
pub(super) fn tree(ui: &mut Ui, state: &mut State, largest: f64) {
    use brickloft_core::tree::{Category, Kind, Tree, KINDS, LEAST_HEIGHT, LEAST_SPREAD};
    // (each setting's label, range and help: see `brickloft_core::tree::settings`)
    const T: brickloft_core::tree::TreeTable = Tree::TABLE;
    let before = state.spec.tree.kind;
    let mut kind = before;
    // Two lists: the category, then the kinds in it, each alphabetical
    // (the user, 2026-11-18). A category with no kinds yet is left out of
    // the first, as Fungi was until phase 8 brought them: an empty list to
    // choose from would offer nothing. A change of category takes the
    // kind last used in it, or the first of its list.
    let was = before.plant().category;
    let mut category = was;
    let categories: Vec<Category> = Category::ALL.into_iter().filter(|c| c.kinds().next().is_some()).collect();
    helped(ui, help("tree_category"), |ui| {
        ComboBox::from_label("Category").selected_text(was.title()).show_ui(ui, |ui| {
            for n in in_order(&categories.iter().map(|c| c.title()).collect::<Vec<_>>(), 0) {
                ui.selectable_value(&mut category, categories[n], categories[n].title());
            }
        })
        .response
    });
    let kinds: Vec<Kind> = category.kinds().collect();
    let titles: Vec<&str> = kinds.iter().map(|k| plant_title(*k)).collect();
    if category != was {
        kind = kind_in(&state.last_plants, category);
    }
    helped(ui, help("tree_kind"), |ui| {
        ComboBox::from_label("Kind").selected_text(plant_title(kind)).show_ui(ui, |ui| {
            for n in in_order(&titles, 0) {
                ui.selectable_value(&mut kind, kinds[n], titles[n]);
            }
        })
        .response
    });
    if kind != before {
        state.last_plants.retain(|k| *k != before);
        state.last_plants.push(before);
        state.usual_tree(kind);
    }
    let named = KINDS[kind as usize].1;
    if kind == Kind::Flower {
        // which flower, before its colours: a flower still in the colours the last one starts in takes those this one starts in
        use brickloft_core::tree::FLOWERS;
        let titled = |flower: brickloft_core::tree::Flower| match flower {
            brickloft_core::tree::Flower::Rose => "Rose",
            brickloft_core::tree::Flower::WaterLily => "Water lily",
            brickloft_core::tree::Flower::Gerbera => "Gerbera",
        };
        let was = state.spec.tree.bloom.flower;
        let mut flower = was;
        helped(ui, help("bloom_flower"), |ui| {
            ComboBox::from_label("Flower").selected_text(titled(flower)).show_ui(ui, |ui| {
                for n in in_order(&FLOWERS.map(|(f, _)| titled(f)), 0) {
                    ui.selectable_value(&mut flower, FLOWERS[n].0, titled(FLOWERS[n].0));
                }
            })
            .response
        });
        if flower != was {
            state.spec.tree.bloom.flower = flower;
            let sets = crate::paint::palettes(named);
            if state.paint.mode == Mode::Pattern && state.paint.colours == sets[crate::paint::flower_set(was)] {
                state.paint.colours = sets[crate::paint::flower_set(flower)].to_vec();
                state.scene += 1;
            }
        }
    }
    // which of the kind's sets of colours, if it is in one of them
    let (sets, names) = (crate::paint::palettes(named), crate::paint::tree_palette_names(named));
    if named_sets(ui, &mut state.paint, &sets, names, help("tree_colours")).is_some() {
        // (the view is drawn again: the colour controls further down look
        // for a change made in them, and this one was made before they
        // looked, so a tree stayed in its old colours until something
        // else changed)
        state.scene += 1;
    }
    // (said under the Ivy box's place, where a tick could not be grown: see `State::ivy_note`)
    let ivy_note = state.ivy_note().map(str::to_string);
    let s = &mut state.spec;
    // (first of the plant's own settings, since it moves the ones under it)
    plant_size(ui, s, largest);
    let mut height = s.rise.unwrap_or(Tree::usual_size(kind).0);
    if helped(ui, help("tree_height"), |ui| ui.add(Slider::new(&mut height, Tree::least_height(kind)..=largest.max(LEAST_HEIGHT)).logarithmic(true).step_by(1.0).clamping(egui::SliderClamping::Never).text("Height"))).changed() {
        s.rise = Some(height);
    }
    // (the climbing vine is in Potted beside the trellis, and is grown as a plant is, with a plant's controls)
    if kind.plant().category == Category::Potted && kind != Kind::Vine {
        return pot(ui, state, largest);
    }
    let spread = match kind {
        Kind::Palm => "Frond length",
        Kind::Sunflower => "Half the head's width",
        Kind::Peony | Kind::Flower => "Half the bloom's width",
        Kind::Hedge | Kind::Reeds => "Half its thickness",
        Kind::DatePalm => "Frond length",
        Kind::Daisy | Kind::Daffodil => "Half the flower's width",
        Kind::Bed => "How far the bed reaches",
        Kind::Tulip => "Half the cup's width",
        Kind::Pine | Kind::Oak | Kind::Beech | Kind::Boxwood | Kind::Hydrangea | Kind::Petunia | Kind::Birch | Kind::Willow | Kind::ScotsPine | Kind::Cypress | Kind::Yucca | Kind::Cherry => "Spread",
        Kind::Saguaro => "How far its arms reach",
        Kind::OrganPipe | Kind::Candelabra | Kind::PricklyPear | Kind::Vine => "Spread",
        Kind::Barrel | Kind::Agave | Kind::Aloe => "Half its width",
        Kind::FlyAgaric | Kind::Porcini | Kind::Chanterelle => "How widely they spread",
        Kind::Bracket => "How far a shelf reaches",
        Kind::Kapok | Kind::Banana | Kind::TreeFern | Kind::Bamboo | Kind::Monstera | Kind::ElephantEar | Kind::BirdOfParadise | Kind::Heliconia | Kind::Hibiscus => "Spread",
        Kind::Orchid => "How far it stands out from its trunk",
        Kind::Liana => "How far its stems hang out",
        Kind::Potted | Kind::Basket | Kind::WindowBox | Kind::Trellis => unreachable!("a plant in a pot has its own controls: see `pot`"),
    };
    helped(ui, for_kind(help("tree_spread"), kind), |ui| ui.add(Slider::new(&mut s.radius, Tree::least_spread(kind)..=largest.max(LEAST_SPREAD)).logarithmic(true).step_by(0.5).clamping(egui::SliderClamping::Never).text(spread)));
    // (see `brz::stuff_of`)
    // (a mushroom has no leaves: its tick says what it makes passable, the user, 2026-11-19)
    let fungus = kind.plant().category == Category::Fungi;
    if fungus && kind != Kind::Bracket {
        // the troop takes the room its caps need, so the dot is how widely they scatter and not a box they must fit
        ui.label("The dot sets how widely they spread; a troop too many for it spreads wider.");
    }
    if fungus {
        helped(ui, help("mushrooms_passable"), |ui| ui.checkbox(&mut s.tube, "Mushroom caps can be walked through"));
    } else {
        helped(ui, help("leaves_passable"), |ui| ui.checkbox(&mut s.tube, "Leaves can be walked through in the game"));
    }
    if Tree::lies_along(kind) {
        // (its length is its line's: there is no slider for it, which once tied it to the thickness)
        ui.label("Drag its dots to lengthen or bend it.");
        if s.points.len() > 2 {
            helped(ui, help("closed_loop"), |ui| ui.checkbox(&mut s.closed, "Closed loop"));
        }
        // (straight from dot to dot, with a corner at each: for a hedge round a square bed)
        helped(ui, help("sharp_corners"), |ui| ui.checkbox(&mut s.protrude, "Sharp corners at its dots"));
    }
    let (fullness, count, bend) = match kind {
        Kind::Pine => ("Fullness", "Tiers of boughs", "Droop"),
        Kind::Palm => ("Leaflet length", "Fronds", "Lean"),
        Kind::Oak => ("Foliage", "Main limbs", "Gnarl"),
        Kind::Boxwood => ("Density", "Stems", "Looseness"),
        Kind::Beech => ("Foliage", "Main limbs", "Crookedness"),
        Kind::Hedge => ("Density", "Plants along it", "Looseness"),
        Kind::Peony => ("Petals and leaves", "Stems in the clump", "How open the bloom is"),
        Kind::Hydrangea => ("Leaves", "Flower heads", "Looseness"),
        Kind::Petunia => ("Leaves", "Flowers", "How far it trails"),
        Kind::Reeds => ("Leaves", "Stems", "Sway"),
        Kind::Birch => ("Foliage", "Main limbs", "Crookedness"),
        Kind::Cherry => ("Blossom", "Main limbs", "Crookedness"),
        Kind::Willow => ("Foliage and curtains", "Main limbs", "Crookedness"),
        Kind::DatePalm => ("Leaflet length", "Fronds", "Lean"),
        Kind::ScotsPine => ("Needles", "Main limbs", "Crookedness"),
        Kind::Cypress => ("Density", "", "Looseness"),
        Kind::Yucca => ("Blade width", "Blades", "Bend of the blades"),
        Kind::Daisy | Kind::Daffodil => ("Leaves", "Flowers in the clump", "Unused"),
        Kind::Bed => ("Leaves", "Flowers", "Unevenness"),
        Kind::Sunflower => ("Petal and leaf size", "Flowers in the clump", "Nod of the head"),
        Kind::Tulip => ("Leaf size", "Flowers in the clump", "How open the cup is"),
        Kind::Flower => ("Petals", "", "How open it is"),
        Kind::Saguaro => ("Spines", "Arms", "Droop of the arms"),
        Kind::OrganPipe => ("Spines", "Stems", "Splay"),
        Kind::Barrel => ("Spine length", "Ribs", "Lean"),
        Kind::Candelabra => ("Crown density", "Branches", "How far the branches run out"),
        Kind::PricklyPear => ("Pad size", "Pads", "Sprawl"),
        Kind::Agave => ("Leaf width", "Leaves", "Recurve of the leaves"),
        Kind::Aloe => ("Leaf width", "Leaves", "Spread of the leaves"),
        // (no stage: each mushroom of a troop has its own, see `tree::fungus`; and the porcini's net is gone, too fine to see)
        Kind::FlyAgaric => ("Warts", "How many", ""),
        Kind::Porcini => ("", "How many", ""),
        Kind::Chanterelle => ("Depth of the false gills", "How many", "Waviness of the margin"),
        Kind::Bracket => ("Thickness", "Tiers", "Wavy edges"),
        Kind::Vine => ("Leaves", "Stems from its foot", "How far its stems wander"),
        Kind::Kapok => ("Foliage", "Main limbs", "Crookedness"),
        Kind::Banana => ("Leaf width", "Leaves", "How torn the leaves are"),
        Kind::TreeFern => ("Leaflet length", "Fronds", "How far the fronds arch over"),
        Kind::Bamboo => ("Leaves", "Canes", "Lean of the canes"),
        Kind::Monstera => ("Leaf size", "Leaves", "How deeply the leaves are split"),
        Kind::ElephantEar => ("Leaf size", "Leaves", "How far the leaves hang"),
        Kind::BirdOfParadise => ("Leaf width", "Leaves", "How far the fan opens"),
        Kind::Heliconia => ("Leaf width", "Shoots", "Hanging flowers (over half)"),
        Kind::Hibiscus => ("Leaves", "Flowers", "Looseness"),
        Kind::Orchid => ("Leaf length", "Flowers", "How far the spray arches over"),
        Kind::Liana => ("Leaves", "Hanging stems", "How far the stems hang"),
        Kind::Potted | Kind::Basket | Kind::WindowBox | Kind::Trellis => unreachable!("a plant in a pot has its own controls: see `pot`"),
    };
    let (least, most) = Tree::count_range(kind);
    // (a cypress or a single flower has nothing to count)
    if least < most {
        helped(ui, for_kind(T.count.help, kind), |ui| ui.add(Slider::new(&mut s.tree.count, least..=most).text(count)));
    }
    // (a kind with nothing for one to do has no slider for it: a fly agaric's and a porcini's stage, a porcini's fullness)
    if !fullness.is_empty() {
        helped(ui, for_kind(T.fullness.help, kind), |ui| ui.add(Slider::new(&mut s.tree.fullness, 0..=100).suffix("%").text(fullness)));
    }
    if !bend.is_empty() {
        helped(ui, for_kind(T.bend.help, kind), |ui| ui.add(Slider::new(&mut s.tree.bend, 0..=100).suffix("%").text(bend)));
    }
    // (the trees alone: see `Tree::has_trunk`)
    if Tree::has_trunk(kind) {
        slider(ui, &mut s.tree.girth, &T.girth);
    }
    // (what each kind may have or not, under its own name)
    let extra_help = for_kind(T.extras.help, kind);
    match kind {
        Kind::Palm => {
            helped(ui, extra_help, |ui| ui.checkbox(&mut s.tree.extras, "Coconuts"));
        }
        Kind::Pine => {
            // a Christmas tree's decorations
            helped(ui, extra_help, |ui| ui.checkbox(&mut s.tree.extras, "Star"));
            slider(ui, &mut s.tree.baubles, &T.baubles);
            tick(ui, &mut s.tree.tinsel, &T.tinsel);
            if s.tree.tinsel {
                slider(ui, &mut s.tree.hang, &T.hang);
            }
            helped(ui, T.lights.help, |ui| {
                ui.label(T.lights.label);
                for (n, name) in ["None", "Lights", "Candles"].into_iter().enumerate() {
                    ui.selectable_value(&mut s.tree.lights, n as i32, name);
                }
            });
            if s.tree.lights > 0 {
                tick(ui, &mut s.tree.shine, &T.shine);
            }
        }
        Kind::Cherry => {
            helped(ui, extra_help, |ui| ui.checkbox(&mut s.tree.extras, "Bare (no blossom)"));
            helped(ui, help("cherry_petals"), |ui| ui.checkbox(&mut s.closed, "Fallen petals on the ground"));
        }
        Kind::Oak | Kind::Beech | Kind::Birch | Kind::Willow | Kind::ScotsPine | Kind::Kapok => {
            helped(ui, extra_help, |ui| ui.checkbox(&mut s.tree.extras, "Bare (no leaves)"));
        }
        Kind::Banana => {
            helped(ui, extra_help, |ui| ui.checkbox(&mut s.tree.extras, "A bunch of bananas"));
        }
        // (the rest of the jungle's have nothing to tick: a bird of paradise and a heliconia always flower, and a heliconia's bend is how its flowers hang)
        Kind::TreeFern | Kind::Bamboo | Kind::Monstera | Kind::ElephantEar | Kind::BirdOfParadise | Kind::Heliconia | Kind::Hibiscus | Kind::Orchid | Kind::Liana => {}
        Kind::Boxwood | Kind::Hedge => {
            helped(ui, extra_help, |ui| ui.checkbox(&mut s.tree.extras, "Berries"));
        }
        Kind::Reeds => {
            helped(ui, extra_help, |ui| ui.checkbox(&mut s.tree.extras, "Feathery plumes (common reed)"));
        }
        Kind::DatePalm => {
            helped(ui, extra_help, |ui| ui.checkbox(&mut s.tree.extras, "Dates"));
        }
        Kind::Yucca | Kind::Aloe => {
            helped(ui, extra_help, |ui| ui.checkbox(&mut s.tree.extras, "In flower"));
            // the user's Trunk setting (2026-11-18): a Joshua tree or a quiver tree
            helped(ui, for_kind(help("tree_trunk"), kind), |ui| ui.add(Slider::new(&mut s.tree.trunk, 0..=100).suffix("%").text("Trunk")));
        }
        Kind::Saguaro | Kind::PricklyPear => {
            helped(ui, extra_help, |ui| ui.checkbox(&mut s.tree.extras, "Flowers and fruit"));
        }
        Kind::OrganPipe | Kind::Barrel => {
            helped(ui, extra_help, |ui| ui.checkbox(&mut s.tree.extras, "In flower"));
        }
        Kind::Candelabra => {
            helped(ui, extra_help, |ui| ui.checkbox(&mut s.tree.extras, "Flowers and capsules"));
        }
        Kind::Agave => {
            helped(ui, extra_help, |ui| ui.checkbox(&mut s.tree.extras, "In flower, on its mast"));
        }
        Kind::FlyAgaric | Kind::Porcini | Kind::Chanterelle => {}
        Kind::Bracket => {
            helped(ui, extra_help, |ui| ui.checkbox(&mut s.tree.extras, "On a stump of its own"));
        }
        Kind::Vine => {
            helped(ui, extra_help, |ui| ui.checkbox(&mut s.tree.extras, "Small flowers"));
            use brickloft_core::tree::{Climb, CLIMBS};
            let titled = |climb: Climb| match climb {
                Climb::Wall => "A wall",
                Climb::Post => "A post",
            };
            let names = CLIMBS.map(|c| titled(c.0));
            let mut climb = s.tree.climb;
            helped(ui, help("vine_climb"), |ui| {
                ComboBox::from_label("Climbs").selected_text(titled(climb)).show_ui(ui, |ui| {
                    for n in in_order(&names, 0) {
                        ui.selectable_value(&mut climb, CLIMBS[n].0, names[n]);
                    }
                })
                .response
            });
            s.tree.climb = climb;
        }
        Kind::Flower => {
            use brickloft_core::tree::Flower;
            let bloom = &mut s.tree.bloom;
            // (grown into the bloom itself: the form's quarter turns cannot lay it at a slant, and turning its grid turns the grid's other forms)
            helped(ui, help("bloom_tilt"), |ui| ui.add(Slider::new(&mut bloom.tilt, 0..=brickloft_core::tree::MOST_TILT).suffix("°").text("Tilt")));
            helped(ui, help("bloom_turn"), |ui| ui.add(Slider::new(&mut bloom.turn, 0..=359).suffix("°").text("Turn")));
            let cup = match bloom.flower {
                Flower::Rose | Flower::WaterLily => "Sepals under it",
                Flower::Gerbera => "Green bracts under it",
            };
            helped(ui, extra_help, |ui| ui.checkbox(&mut s.tree.extras, cup));
            helped(ui, help("bloom_stem"), |ui| ui.checkbox(&mut bloom.stem, "A short length of stem"));
            helped(ui, help("bloom_fallen"), |ui| ui.checkbox(&mut bloom.fallen, "Fallen petals beside it"));
        }
        Kind::Peony | Kind::Sunflower | Kind::Tulip | Kind::Hydrangea | Kind::Petunia | Kind::Cypress | Kind::Daisy | Kind::Daffodil | Kind::Bed | Kind::Potted | Kind::Basket | Kind::WindowBox | Kind::Trellis => {}
    }
    // Ivy, or Vines on a kapok: shown only on a kind that carries them and
    // a tree big enough for them (the user, 2026-11-22: "If the tree is too
    // small or isn't seen with Ivy/Vines in real life then it doesn't
    // appear"). One ticked on a tree that then grows too small is taken off
    // as it is built, and said why here (`State::settle_orders`).
    let height = s.rise.unwrap_or(Tree::usual_size(kind).0);
    if let Ok(climber) = brickloft_core::tree::climber_fits(&s.tree, height) {
        helped(ui, for_kind(T.ivy.help, kind), |ui| ui.checkbox(&mut s.tree.ivy, climber.title()));
        // (and with it ticked, how far the ivy has grown or how long the vines are, named for each: the user, 2026-11-22, "a slider that determines its length (vines) of extent of growth (ivy)")
        if s.tree.ivy {
            let (least, most, _) = brickloft_core::tree::GROWTH;
            helped(ui, for_kind(T.growth.help, kind), |ui| ui.add(Slider::new(&mut s.tree.growth, least..=most).suffix("%").text(climber.growth_label())));
        }
    }
    if let Some(note) = &ivy_note {
        note_line(ui, note, for_kind(T.ivy.help, kind));
    }
    seed_row(ui, &mut s.tree.seed, T.seed.help);
}

/// The Size slider at the top of a plant's settings: the whole plant
/// made larger or smaller at once, every length it has rewritten in step
/// (Height, Spread or Width and Depth, a hedge's line, a trellis's slats),
/// so the sliders under it show the new values. Ratios and counts are
/// left alone. See `brickloft_core::tree::size` for why it is no hidden
/// multiplier, as the user decided (2026-11-19).
///
/// It reads as a percentage of the height the kind starts at: 100% is
/// the plant as it was first made, 200% twice that, whatever Width or
/// Spread has been set to beside it. Two other designs were weighed. A
/// slider that sat at 100% and sprang back after each drag shows a number
/// that means nothing once it is let go. The plant's height in
/// microbricks is what the Height slider under it shows already, and two
/// sliders of one number would read as one setting twice.
///
/// A drag scales from the plant as it was when the drag began, kept in
/// egui's memory for the drag's length, so the values do not creep by
/// rounding frame on frame, and one held at its limit comes back as the
/// drag returns. A setting held at its limit is said under it, for as
/// long as the plant is as that change left it: the slider itself shows
/// the size built, since it is read from the height.
fn plant_size(ui: &mut Ui, s: &mut brickloft_core::spec::Spec, largest: f64) {
    use brickloft_core::tree::{resized, size_of, Held};
    let id = ui.make_persistent_id("plant_size");
    let mut size = size_of(s);
    let response = helped(ui, help("tree_size"), |ui| ui.add(Slider::new(&mut size, 5.0..=1000.0).logarithmic(true).max_decimals(0).suffix("%").clamping(egui::SliderClamping::Never).text("Size")));
    let began: Option<brickloft_core::spec::Spec> = ui.data(|d| d.get_temp(id));
    if !response.dragged() && began.is_some() {
        ui.data_mut(|d| d.remove::<brickloft_core::spec::Spec>(id));
    }
    if response.changed() && size.is_finite() && size > 0.0 {
        // (from the plant as the drag found it, or as it is for a number typed)
        let from = match began.filter(|b| response.dragged() && b.tree.kind == s.tree.kind) {
            Some(from) => from,
            None => {
                if response.dragged() {
                    ui.data_mut(|d| d.insert_temp(id, s.clone()));
                }
                s.clone()
            }
        };
        let (made, held) = resized(&from, size / size_of(&from), largest);
        (s.rise, s.radius, s.stretch, s.tree.pot.slats) = (made.rise, made.radius, made.stretch, made.tree.pot.slats);
        s.points = made.points;
        ui.data_mut(|d| d.insert_temp(id.with("held"), (held, s.rise, s.radius)));
    }
    // what the last change of Size held at a limit, said while the plant is as it left it
    let held: Option<(Vec<Held>, Option<f64>, f64)> = ui.data(|d| d.get_temp(id.with("held")));
    for h in held.filter(|(_, rise, radius)| (*rise, *radius) == (s.rise, s.radius)).map_or(Vec::new(), |h| h.0) {
        told(ui.label(size_held(&h)), help("tree_size"));
    }
}

/// What the panel says of a setting the Size slider held at its limit.
fn size_held(h: &brickloft_core::tree::Held) -> String {
    let (limit, why) = if h.least { ("least", "") } else if h.sliders { ("most", ", as far as Sliders go up to") } else { ("most", "") };
    format!("{} stayed at its {limit}, {}{why}, so the plant is no longer in its own proportions.", h.setting, h.at)
}

/// The kind a change to `category` chooses: the one last used in it
/// (`last` holds the kinds chosen, the latest last), or the first of its
/// list, which is alphabetical.
pub(super) fn kind_in(last: &[brickloft_core::tree::Kind], category: brickloft_core::tree::Category) -> brickloft_core::tree::Kind {
    let kinds: Vec<brickloft_core::tree::Kind> = category.kinds().collect();
    let titles: Vec<&str> = kinds.iter().map(|k| plant_title(*k)).collect();
    last.iter().rev().copied().find(|k| k.plant().category == category).unwrap_or(kinds[in_order(&titles, 0)[0]])
}

/// The controls of a plant in a pot (the Potted category): its box, the
/// pot and the plant in it, or a trellis's lattice and climber. They were
/// a piece of furniture's settings until 2026-11-18, and read as they did
/// there; the plant may now be None, for a bare pot.
fn pot(ui: &mut Ui, state: &mut State, largest: f64) {
    use brickloft_core::furniture::{CLIMBERS, PLANTS};
    use brickloft_core::tree::{Kind, BARE, MOST_POT_HEIGHT, MOST_SLATS};
    let s = &mut state.spec;
    let kind = s.tree.kind;
    // (its height is the slider `tree` draws above this, which every plant
    // has: a second one here, also called Height and setting the same
    // thing, was shown twice for every plant in a pot until 2026-11-19)
    // (its depth is the form's radius, as a hedge's thickness is, and its
    // width a stretch of it; a hanging basket's are its two widths, its bowl
    // as wide each way as its box, so they are called so)
    let basket = kind == Kind::Basket;
    let (across, front) = if basket { ("Width, side to side", "Width, front to back") } else { ("Width", "Depth") };
    let mut deep = 2.0 * s.radius;
    if helped(ui, help("pot_depth"), |ui| ui.add(Slider::new(&mut deep, 2.0..=largest.max(2.0)).logarithmic(true).step_by(1.0).clamping(egui::SliderClamping::Never).text(front))).changed() {
        let wide = 2.0 * s.radius * s.stretch.x;
        s.radius = (deep / 2.0).max(1.0);
        s.stretch.x = wide / (2.0 * s.radius);
    }
    let mut wide = (2.0 * s.radius * s.stretch.x).round();
    if helped(ui, help("pot_width"), |ui| ui.add(Slider::new(&mut wide, 2.0..=largest.max(2.0)).logarithmic(true).step_by(1.0).clamping(egui::SliderClamping::Never).text(across))).changed() {
        s.stretch.x = wide / (2.0 * s.radius);
    }
    // (a box too small for its kind is built as something plainer, which is said: see `brickloft_core::tree::too_small`)
    let sides = [(2.0 * s.radius * s.stretch.x).round(), (2.0 * s.radius).round(), s.rise.unwrap_or(brickloft_core::tree::Tree::usual_size(kind).0).round()];
    if let Some(why) = brickloft_core::tree::too_small(kind, sides) {
        told(ui.label(why), help("pot_width"));
    }
    // (what is built: each setting left to the seed as the seed picks it, shown beside Random)
    let built = s.tree.pot.picked(kind, s.tree.seed);
    let p = &mut s.tree.pot;
    // A drop-down of `names`, the first the seed's pick, setting `value`
    // to its place. Random shows what the seed picked beside it ("Random:
    // Diamond"), so the list says what was built: it said Random alone,
    // and Another, which changes the pick, seemed to change nothing in it.
    // A choice that is built as another (a diamond lattice with sloped
    // bricks off) shows the one built, and a line under it says why.
    let listed = |ui: &mut Ui, label: &str, about: &str, names: &[&str], value: &mut i32, built: i32| {
        let mut at = (*value).clamp(0, names.len() as i32 - 1) as usize;
        let built = (1..names.len() as i32).contains(&built).then_some(built as usize);
        let shown = match built {
            Some(b) if at == 0 => format!("{}: {}", names[0], names[b]),
            Some(b) => names[b].to_string(),
            None => names[at].to_string(),
        };
        helped(ui, about, |ui| {
            ComboBox::from_label(label).selected_text(shown).show_ui(ui, |ui| {
                for n in in_order(names, 0) {
                    ui.selectable_value(&mut at, n, names[n]);
                }
            })
            .response
        });
        *value = at as i32;
    };
    if kind == Kind::Trellis {
        listed(ui, "Lattice", help("pot_lattice"), &["Random", "Square", "Diamond", "Arched"], &mut p.lattice, built.lattice);
        // (a diamond lattice is laid in sloped bricks: with them off it is built square, which the list shows, and this says why; the choice is kept for when they are on)
        if p.lattice == 2 && built.lattice == 1 {
            told(ui.label("A diamond lattice is laid in sloped bricks, and Use ramps and corner pieces is off: it is built square."), help("pot_lattice"));
        }
        helped(ui, help("pot_slats"), |ui| ui.add(Slider::new(&mut p.slats, 0..=MOST_SLATS).custom_formatter(|n, _| if n == 0.0 { "as its width has it".into() } else { format!("{n}") }).text("Microbricks between slats")));
        let climbers: Vec<&str> = std::iter::once("Random").chain(CLIMBERS).collect();
        listed(ui, "Climber", help("pot_climber"), &climbers, &mut p.climber, built.climber);
        helped(ui, help("pot_cover"), |ui| ui.add(Slider::new(&mut p.cover, 0..=100).suffix("%").text("Coverage")));
    } else {
        if kind == Kind::Potted {
            listed(ui, "Pot", help("pot_shape"), &["Random", "Terracotta", "Glazed", "Square planter", "Tall planter"], &mut p.shape, built.shape);
        }
        // (None, a bare pot, is kept as `BARE` and listed after Random: one place past the plants)
        let plants: Vec<&str> = ["Random"].into_iter().chain(PLANTS.iter().map(|p| p.1)).chain(["None"]).collect();
        let mut at = if p.plant == BARE { plants.len() as i32 - 1 } else { p.plant };
        listed(ui, "Plant", help("pot_plant"), &plants, &mut at, built.plant);
        p.plant = if at == plants.len() as i32 - 1 { BARE } else { at };
        if kind != Kind::Basket {
            helped(ui, help("pot_height"), |ui| ui.add(Slider::new(&mut p.height, 0..=MOST_POT_HEIGHT).text("Pot height, in tenths of the whole")));
        }
    }
    // (see `brz::stuff_of`)
    helped(ui, help("leaves_passable"), |ui| ui.checkbox(&mut s.tube, "Leaves can be walked through in the game"));
    let seed_before = s.tree.seed;
    seed_row(ui, &mut s.tree.seed, brickloft_core::tree::Tree::TABLE.seed.help);
    if kind == Kind::Trellis && s.tree.seed != seed_before {
        another_trellis(state);
    }
}

/// A trellis of the seed it has just been given, by Another or typed:
/// its own settings as the seed gives them (see
/// `brickloft_core::tree::Pot::another_trellis`), and its colours too,
/// unless they are the player's own, as furniture's go with its seed.
/// The lists and sliders read the settings each frame, so they show the
/// new trellis at once. Its colours are any of the pots' named sets, and
/// not only the one the last seed picked as furniture's are, because a
/// trellis starts in the first set and not in its seed's.
fn another_trellis(state: &mut State) {
    let s = &mut state.spec;
    s.tree.pot = s.tree.pot.another_trellis(s.tree.seed);
    let sets = crate::paint::palettes("trellis");
    let named = state.paint.mode == Mode::Pattern && sets.iter().any(|set| state.paint.colours == *set);
    if let (true, Some(piece)) = (named, s.tree.pot.furniture(s.tree.kind, s.tree.seed, s.tube)) {
        state.paint.colours = crate::paint::furniture_paint(&piece);
        state.scene += 1;
    }
}
