//! The comma settings of a save (`tree`, `bloom`, `pot`, `grass`, `furniture`, `maze`,
//! `mosaic`, `stones`, `glass`, `import`, `pillar`, `legs`), each listed once.
//!
//! A comma setting is a list of values by place: `tree = oak,7,80` is an
//! oak, the seventh of them, 80% full. Its writer and its reader were
//! written apart, one `format!` and a ladder of `parts.get(n)`, and nothing
//! tied place 9 of the one to place 9 of the other but a round trip, which
//! cannot see two values swapped in both; the field names were typed a
//! third time into the error message. Here each setting has one function,
//! [`Setting::values`], that visits its values in order, and it is run
//! three ways: by [`Write`] to write them, by [`Read`] to read them, and by
//! [`Names`] to name them in an error. A value is in one place, so the
//! three cannot disagree. (The test
//! `every_setting_is_read_from_its_place_in_a_version_3_line` pins each
//! place to what a version-3 save holds there.)
//!
//! A visitor is a trait with three plain structs and no trait objects: a
//! setting is read once a line, and generic calls cost nothing at that rate.
//!
//! Reading: the first value (a kind, a flower, a style, a mesh's name)
//! chooses what the rest start as ([`Setting::start`]); the values given
//! then replace those in order, and any left out keep what they started
//! as, which is what lets MCP send `oak` alone. Each number is held to
//! `i32` as it is read and then to its own range by [`Setting::finish`],
//! which for most is the setting's own `clamped`: one place for each
//! range, where the reader once clamped some values itself and then
//! `clamped` did it again.

use super::error::{ReadError, Value};
use super::text::{number, parse_number};
use crate::furniture::Furniture;
use crate::glass::{Glass, BARS, DIRECTIONS, KINDS, PATTERNS, SUBJECTS};
use crate::grass::Grass;
use crate::maze::Maze;
use crate::mesh::form::{FITTERS, UPS};
use crate::mesh::{Import, Up};
use crate::pattern::{Mosaic, Stones, STYLES};
use crate::pillar::{Pillar, ORDERS};
use crate::spec::Legs;
use crate::tree::{Bloom, Pot, Tree, FLOWERS};

/// What a comma setting's values are done with, one at a time, in order.
pub(super) trait Values {
    /// One of a list of words: a kind, a flower, a way up.
    fn word<T: Copy + PartialEq>(&mut self, field: &'static str, value: &mut T, words: &[(T, &'static str)]) -> Result<(), ReadError>;
    /// Which one of many: any whole number from 0 up.
    fn seed(&mut self, field: &'static str, value: &mut u64) -> Result<(), ReadError>;
    fn whole(&mut self, field: &'static str, value: &mut i32) -> Result<(), ReadError>;
    /// Yes or no, written 1 or 0, and read as anything but 0 for yes.
    fn flag(&mut self, field: &'static str, value: &mut bool) -> Result<(), ReadError>;
    /// A length or a share: a number, `inf` or `-inf`.
    fn number(&mut self, field: &'static str, value: &mut f64) -> Result<(), ReadError>;
    /// Text as it stands: a mesh's name. What it may be is the setting's to check.
    fn text(&mut self, field: &'static str, value: &mut String) -> Result<(), ReadError>;
}

/// A comma setting of a save.
pub(super) trait Setting: Clone {
    /// Its key.
    const KEY: &'static str;
    /// How many of its values must be given; the rest may be left out.
    const LEAST: usize;
    /// What it is before its values are read, chosen by the first of them.
    fn start(first: &str, line: usize) -> Result<Self, ReadError>;
    /// Its values, in the order a save writes them.
    fn values(&mut self, v: &mut impl Values) -> Result<(), ReadError>;
    /// Once read: each value brought within what it may be, or refused.
    fn finish(self, line: usize) -> Result<Self, ReadError>;
}

/// The setting as a save writes it: its values with commas between.
pub(super) fn write<S: Setting>(setting: &S) -> String {
    let mut out = Write(Vec::new());
    // (writing takes each value as it is, and cannot fail)
    let Ok(()) = setting.clone().values(&mut out) else { unreachable!() };
    out.0.join(",")
}

/// The setting from the values of a line, split at the commas.
pub(super) fn read<S: Setting>(value: &str, line: usize) -> Result<S, ReadError> {
    let parts: Vec<&str> = value.split(',').map(str::trim).collect();
    let mut start = S::start(parts[0], line)?;
    let mut names = Names(Vec::new());
    let Ok(()) = start.clone().values(&mut names) else { unreachable!() };
    if parts.len() < S::LEAST || parts.len() > names.0.len() {
        return Err(ReadError::WrongCount { line, setting: S::KEY, fields: names.0, least: S::LEAST, none: matches!(S::KEY, "mosaic" | "stones" | "glass") });
    }
    start.values(&mut Read { parts: &parts, at: 0, line, setting: S::KEY })?;
    start.finish(line)
}

/// Finds a word in a setting's list of them.
fn word_of<T: Copy>(words: &[(T, &'static str)], word: &str, line: usize, setting: &'static str, field: &'static str) -> Result<T, ReadError> {
    words.iter().find(|w| w.1 == word).map(|w| w.0).ok_or_else(|| ReadError::UnknownWord { line, setting, field, word: word.to_string(), words: words.iter().map(|w| w.1).collect() })
}

struct Write(Vec<String>);

impl Values for Write {
    fn word<T: Copy + PartialEq>(&mut self, _: &'static str, value: &mut T, words: &[(T, &'static str)]) -> Result<(), ReadError> {
        self.0.push(words.iter().find(|w| w.0 == *value).map_or("", |w| w.1).to_string());
        Ok(())
    }
    fn seed(&mut self, _: &'static str, value: &mut u64) -> Result<(), ReadError> {
        self.0.push(value.to_string());
        Ok(())
    }
    fn whole(&mut self, _: &'static str, value: &mut i32) -> Result<(), ReadError> {
        self.0.push(value.to_string());
        Ok(())
    }
    fn flag(&mut self, _: &'static str, value: &mut bool) -> Result<(), ReadError> {
        self.0.push((*value as u8).to_string());
        Ok(())
    }
    fn number(&mut self, _: &'static str, value: &mut f64) -> Result<(), ReadError> {
        self.0.push(number(*value));
        Ok(())
    }
    fn text(&mut self, _: &'static str, value: &mut String) -> Result<(), ReadError> {
        self.0.push(value.clone());
        Ok(())
    }
}

struct Read<'a> {
    parts: &'a [&'a str],
    at: usize,
    line: usize,
    setting: &'static str,
}

impl<'a> Read<'a> {
    /// The next value's text, if it was given, and the place moved on past it.
    fn next(&mut self) -> Option<&'a str> {
        self.at += 1;
        self.parts.get(self.at - 1).copied()
    }

    fn not_a(&self, field: &'static str, what: Value, text: &str) -> ReadError {
        ReadError::NotA { line: self.line, setting: self.setting, field, what, text: text.to_string() }
    }
}

impl Values for Read<'_> {
    fn word<T: Copy + PartialEq>(&mut self, field: &'static str, value: &mut T, words: &[(T, &'static str)]) -> Result<(), ReadError> {
        if let Some(text) = self.next() {
            *value = word_of(words, text, self.line, self.setting, field)?;
        }
        Ok(())
    }
    fn seed(&mut self, field: &'static str, value: &mut u64) -> Result<(), ReadError> {
        if let Some(text) = self.next() {
            *value = text.parse().map_err(|_| self.not_a(field, Value::Seed, text))?;
        }
        Ok(())
    }
    fn whole(&mut self, field: &'static str, value: &mut i32) -> Result<(), ReadError> {
        if let Some(text) = self.next() {
            // (held to what an i32 holds, and to the value's own range by `finish`)
            *value = text.parse::<i64>().map_err(|_| self.not_a(field, Value::Whole, text))?.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        }
        Ok(())
    }
    fn flag(&mut self, field: &'static str, value: &mut bool) -> Result<(), ReadError> {
        if let Some(text) = self.next() {
            *value = text.parse::<i64>().map_err(|_| self.not_a(field, Value::Whole, text))? != 0;
        }
        Ok(())
    }
    fn number(&mut self, field: &'static str, value: &mut f64) -> Result<(), ReadError> {
        if let Some(text) = self.next() {
            *value = parse_number(text).ok_or_else(|| self.not_a(field, Value::Number, text))?;
        }
        Ok(())
    }
    fn text(&mut self, _: &'static str, value: &mut String) -> Result<(), ReadError> {
        if let Some(text) = self.next() {
            *value = text.to_string();
        }
        Ok(())
    }
}

/// Collects the names of a setting's values, for [`ReadError::WrongCount`].
struct Names(Vec<&'static str>);

impl Values for Names {
    fn word<T: Copy + PartialEq>(&mut self, field: &'static str, _: &mut T, _: &[(T, &'static str)]) -> Result<(), ReadError> {
        self.0.push(field);
        Ok(())
    }
    fn seed(&mut self, field: &'static str, _: &mut u64) -> Result<(), ReadError> {
        self.0.push(field);
        Ok(())
    }
    fn whole(&mut self, field: &'static str, _: &mut i32) -> Result<(), ReadError> {
        self.0.push(field);
        Ok(())
    }
    fn flag(&mut self, field: &'static str, _: &mut bool) -> Result<(), ReadError> {
        self.0.push(field);
        Ok(())
    }
    fn number(&mut self, field: &'static str, _: &mut f64) -> Result<(), ReadError> {
        self.0.push(field);
        Ok(())
    }
    fn text(&mut self, field: &'static str, _: &mut String) -> Result<(), ReadError> {
        self.0.push(field);
        Ok(())
    }
}

/// A tree: which kind, which one of it, how full, how many (tiers, fronds
/// or limbs), how bent, whether it has its extras, how thick its trunk is
/// (a percentage of the usual), and a pine's decorations: how many baubles,
/// whether tinsel, which lights, whether they shine in the game, and how
/// far out the tinsel hangs.
impl Setting for Tree {
    const KEY: &'static str = "tree";
    const LEAST: usize = 1;
    fn start(first: &str, line: usize) -> Result<Tree, ReadError> {
        // (grass is a form of its own, with settings of its own: told so, and not that there is no such plant)
        if first == "grass" {
            return Err(ReadError::Moved { line, setting: "tree", word: first.to_string(), now: "a lawn is the Landscape form: `form = landscape`, with its settings in `grass`" });
        }
        // (a kind taken out reads as the kept kind nearest it: see `tree::RETIRED`)
        if let Some((kind, _)) = crate::tree::RETIRED.iter().find(|r| r.1 == first) {
            return Ok(Tree::of(*kind));
        }
        Ok(Tree::of(word_of(&crate::tree::KINDS, first, line, Self::KEY, "kind")?))
    }
    fn values(&mut self, v: &mut impl Values) -> Result<(), ReadError> {
        // (a u8, read as any whole number and held to what lights there are by `clamped`)
        let mut lights = self.lights as i32;
        // (read by its own word or a retired one, written by its own: see `tree::READ_KINDS`)
        v.word("kind", &mut self.kind, &crate::tree::READ_KINDS)?;
        v.seed("seed", &mut self.seed)?;
        v.whole("fullness", &mut self.fullness)?;
        v.whole("count", &mut self.count)?;
        v.whole("bend", &mut self.bend)?;
        v.flag("extras", &mut self.extras)?;
        v.whole("girth", &mut self.girth)?;
        v.whole("baubles", &mut self.baubles)?;
        v.flag("tinsel", &mut self.tinsel)?;
        v.whole("lights", &mut lights)?;
        v.flag("shine", &mut self.shine)?;
        v.whole("hang", &mut self.hang)?;
        self.lights = lights.clamp(0, u8::MAX as i32) as u8;
        Ok(())
    }
    fn finish(self, _: usize) -> Result<Tree, ReadError> {
        Ok(self.clamped())
    }
}

/// A plant in a pot (see [`Pot`]): the pot's shape, the plant in it (-1
/// for none), the pot's height in tenths, and a trellis's lattice,
/// microbricks between slats, climber and how much the climber covers.
impl Setting for Pot {
    const KEY: &'static str = "pot";
    const LEAST: usize = 1;
    fn start(_: &str, _: usize) -> Result<Pot, ReadError> {
        Ok(Pot::default())
    }
    fn values(&mut self, v: &mut impl Values) -> Result<(), ReadError> {
        v.whole("shape", &mut self.shape)?;
        v.whole("plant", &mut self.plant)?;
        v.whole("height", &mut self.height)?;
        v.whole("lattice", &mut self.lattice)?;
        v.whole("slats", &mut self.slats)?;
        v.whole("climber", &mut self.climber)?;
        v.whole("cover", &mut self.cover)
    }
    fn finish(self, _: usize) -> Result<Pot, ReadError> {
        Ok(self.clamped())
    }
}

/// A lawn (the Landscape form): which lawn, how thickly its blades grow
/// and how far they lean (0 to 100), how far below it water stands, how
/// readily steep ground is a cliff, whether it has raised ponds, how
/// thickly reeds stand round its water (0 to 10), whether its water is
/// ice, whether its blades are walked through, what Randomize last made
/// of it (how thickly it planted, the landscape's number, and the way its
/// fall faces in degrees, -1 for none yet), and whether its ground slopes
/// down to the floor at its outline and how steeply, as a grade of 25 to
/// 100. The last two were added on 2026-11-18, after the rest: a line
/// written before them reads as sloping at the usual grade. Then how rough
/// its ground is, 0 to 100 (2026-11-19), which a line written before it
/// reads as 0, the smooth ground it had. Then how wide its rivers and
/// streams are and how large Randomize's ponds, as percentages of what
/// they were before there were settings (2026-11-19), 100 for a line
/// written before them. Then whether the plants Randomize sets on it have
/// leaves to walk through, on for a line written before it. Then its
/// climate, by word, and how thickly it plants bushes, flowers and fungi:
/// a line written before them is temperate and plants each group as
/// thickly as its one density, which is now the trees'. Then whether it is
/// a floating island, and how far its underside hangs as a percentage of
/// its narrower width: no island for a line written before them.
/// Then how deep its ground may be dug, in cells, and how curvy its edge
/// is, 0 to 100 (2026-11-19): 80 and 0 for a line written before them,
/// which cut no pond it had and keep its edge as it was. Then how its
/// ground is dressed, by word (2026-11-20): blades for a line written
/// before it, which is the ground it had.
impl Setting for Grass {
    const KEY: &'static str = "grass";
    const LEAST: usize = 1;
    fn start(_: &str, _: usize) -> Result<Grass, ReadError> {
        // (the three densities added after Foliage density as not given, so that `finish` can give them its value)
        Ok(Grass { bushes: -1, flowers: -1, fungi: -1, ..Grass::default() })
    }
    fn values(&mut self, v: &mut impl Values) -> Result<(), ReadError> {
        v.seed("seed", &mut self.seed)?;
        v.whole("thick", &mut self.thick)?;
        v.whole("lean", &mut self.lean)?;
        v.whole("water", &mut self.water)?;
        v.whole("cliffs", &mut self.cliffs)?;
        v.flag("raised", &mut self.raised)?;
        v.whole("reeds", &mut self.reeds)?;
        v.flag("frozen", &mut self.frozen)?;
        v.flag("passable", &mut self.passable)?;
        v.whole("foliage", &mut self.foliage)?;
        v.seed("landscape", &mut self.landscape)?;
        v.whole("facing", &mut self.facing)?;
        v.flag("edge", &mut self.edge)?;
        v.whole("slope", &mut self.slope)?;
        v.whole("rough", &mut self.rough)?;
        v.whole("river", &mut self.river)?;
        v.whole("pond", &mut self.pond)?;
        v.flag("soft", &mut self.soft)?;
        v.word("climate", &mut self.climate, &crate::grass::land::CLIMATE_WORDS)?;
        v.whole("bushes", &mut self.bushes)?;
        v.whole("flowers", &mut self.flowers)?;
        v.whole("fungi", &mut self.fungi)?;
        v.flag("island", &mut self.island)?;
        v.whole("protrude", &mut self.protrude)?;
        v.whole("depth", &mut self.depth)?;
        v.whole("curvy", &mut self.curvy)?;
        v.word("style", &mut self.style, &crate::grass::style::STYLES)
    }
    fn finish(self, _: usize) -> Result<Grass, ReadError> {
        // (a line written with one density for all its plants gives it to each group)
        let given = |d: i32| if d < 0 { self.foliage } else { d };
        Ok(Grass { bushes: given(self.bushes), flowers: given(self.flowers), fungi: given(self.fungi), ..self }.clamped())
    }
}

/// A single flower head: which flower, how far it is tipped over and which
/// way round (degrees), and whether it has a stem and fallen petals. A line
/// of its own and not more values on the tree's, where it would stand after
/// six of a pine's decorations: a rose tipped over is then `rose,30` and
/// not a count to twelve.
impl Setting for Bloom {
    const KEY: &'static str = "bloom";
    const LEAST: usize = 1;
    fn start(first: &str, line: usize) -> Result<Bloom, ReadError> {
        Ok(Bloom { flower: word_of(&FLOWERS, first, line, Self::KEY, "flower")?, ..Bloom::default() })
    }
    fn values(&mut self, v: &mut impl Values) -> Result<(), ReadError> {
        v.word("flower", &mut self.flower, &FLOWERS)?;
        v.whole("tilt", &mut self.tilt)?;
        v.whole("turn", &mut self.turn)?;
        v.flag("stem", &mut self.stem)?;
        v.flag("fallen", &mut self.fallen)
    }
    fn finish(self, _: usize) -> Result<Bloom, ReadError> {
        Ok(self.clamped())
    }
}

/// Furniture: which kind, which arrangement of books, how thick its boards
/// are, how many shelves (0 for as many as fit at the spacing), the
/// spacing, the widest a bay may be (0 for no uprights), how tall its
/// plinth is, whether it has a back and mouldings, and how full of books it
/// is, 0 to 100: a bookcase's. Then a number and two choices of the kind's
/// own, something it may have or not, whether its lights shine, a width of
/// its parts (a bench's cushions), and whether they are bevelled.
impl Setting for Furniture {
    const KEY: &'static str = "furniture";
    const LEAST: usize = 1;
    fn start(first: &str, line: usize) -> Result<Furniture, ReadError> {
        // (the plants in pots are the Plant form's now: told so, and not that there is no such piece)
        if ["potted", "basket", "windowbox", "trellis"].contains(&first) {
            return Err(ReadError::Moved { line, setting: "furniture", word: first.to_string(), now: "plants in pots are the Plant form's Potted category: `form = tree` with `tree = potted` (or basket, windowbox, trellis) and the pot in `pot`" });
        }
        Ok(Furniture::of(word_of(&crate::furniture::KINDS, first, line, Self::KEY, "kind")?))
    }
    fn values(&mut self, v: &mut impl Values) -> Result<(), ReadError> {
        v.word("kind", &mut self.kind, &crate::furniture::KINDS)?;
        v.seed("seed", &mut self.seed)?;
        v.whole("board", &mut self.board)?;
        v.whole("shelves", &mut self.shelves)?;
        v.whole("spacing", &mut self.spacing)?;
        v.whole("bay", &mut self.bay)?;
        v.whole("plinth", &mut self.plinth)?;
        v.flag("back", &mut self.back)?;
        v.flag("moulding", &mut self.moulding)?;
        v.whole("books", &mut self.books)?;
        v.whole("count", &mut self.count)?;
        v.whole("choice", &mut self.choice)?;
        v.whole("second", &mut self.second)?;
        v.flag("extra", &mut self.extra)?;
        v.flag("shine", &mut self.shine)?;
        // (a bench's cushion width and bevel, added after shine in 2026-11-19: a line without them keeps `Furniture::of`'s)
        v.whole("span", &mut self.span)?;
        v.flag("bevel", &mut self.bevel)
    }
    fn finish(self, _: usize) -> Result<Furniture, ReadError> {
        Ok(self.clamped())
    }
}

/// A maze: which kind, how many rings, the cells of its first ring, how
/// they grow outwards, which maze, where its way in is (degrees), how thick
/// its floor is, whether its way through is marked, whether its walls are
/// hedge, and whether a footpath fills its corridors.
impl Setting for Maze {
    const KEY: &'static str = "maze";
    const LEAST: usize = 1;
    fn start(first: &str, line: usize) -> Result<Maze, ReadError> {
        Ok(Maze { kind: word_of(&crate::maze::KINDS, first, line, Self::KEY, "kind")?, ..Maze::default() })
    }
    fn values(&mut self, v: &mut impl Values) -> Result<(), ReadError> {
        v.word("kind", &mut self.kind, &crate::maze::KINDS)?;
        v.whole("rings", &mut self.rings)?;
        v.whole("divisions", &mut self.divisions)?;
        v.whole("grow", &mut self.grow)?;
        v.seed("seed", &mut self.seed)?;
        v.whole("entrance", &mut self.entrance)?;
        v.whole("floor", &mut self.floor)?;
        v.flag("solution", &mut self.solution)?;
        v.flag("hedge", &mut self.hedge)?;
        v.flag("path", &mut self.path)
    }
    fn finish(self, _: usize) -> Result<Maze, ReadError> {
        Ok(self.clamped())
    }
}

/// A pillar: its order, then whether it is square (a pilaster), fluted,
/// on a base (Doric), Composite (Corinthian), on a pedestal and under an
/// entablature (1 or 0 each), the shafts of a clustered pier, how many
/// stand in a row and the clear space between them in diameters.
impl Setting for Pillar {
    const KEY: &'static str = "pillar";
    const LEAST: usize = 1;
    fn start(first: &str, line: usize) -> Result<Pillar, ReadError> {
        Ok(Pillar { order: word_of(&ORDERS, first, line, Self::KEY, "order")?, ..Pillar::default() })
    }
    fn values(&mut self, v: &mut impl Values) -> Result<(), ReadError> {
        v.word("order", &mut self.order, &ORDERS)?;
        v.flag("square", &mut self.square)?;
        v.flag("fluted", &mut self.fluted)?;
        v.flag("base", &mut self.base)?;
        v.flag("composite", &mut self.composite)?;
        v.flag("pedestal", &mut self.pedestal)?;
        v.flag("entablature", &mut self.entablature)?;
        v.whole("shafts", &mut self.shafts)?;
        v.whole("count", &mut self.count)?;
        v.number("spacing", &mut self.spacing)
    }
    fn finish(self, _: usize) -> Result<Pillar, ReadError> {
        Ok(self.clamped())
    }
}

/// An arch's legs: the height of the ground they stand on, whether each
/// has an impost (1 or 0), how tall its plinth is (0 for none), and its
/// column's order, or `none` for a plain pier. Numbers first, so the first
/// chooses nothing: `legs = 0` is plain piers down to 0.
impl Setting for Legs {
    const KEY: &'static str = "legs";
    const LEAST: usize = 1;
    fn start(_: &str, _: usize) -> Result<Legs, ReadError> {
        Ok(Legs::default())
    }
    fn values(&mut self, v: &mut impl Values) -> Result<(), ReadError> {
        v.number("ground", &mut self.ground)?;
        v.flag("impost", &mut self.impost)?;
        v.whole("plinth", &mut self.plinth)?;
        v.word("column", &mut self.column, &COLUMNS)
    }
    fn finish(self, _: usize) -> Result<Legs, ReadError> {
        Ok(self.clamped())
    }
}

/// A leg's column, as a save words it: `none`, or an order's word.
const COLUMNS: [(Option<crate::pillar::Order>, &str); 8] = [
    (None, "none"),
    (Some(crate::pillar::Order::Pier), "pier"),
    (Some(crate::pillar::Order::Tuscan), "tuscan"),
    (Some(crate::pillar::Order::Doric), "doric"),
    (Some(crate::pillar::Order::Ionic), "ionic"),
    (Some(crate::pillar::Order::Corinthian), "corinthian"),
    (Some(crate::pillar::Order::Clustered), "clustered"),
    (Some(crate::pillar::Order::Cushion), "cushion"),
];

/// A mesh from a file: its name in the imports folder (or `none`), which
/// way is up in the file, the fitter, the size under which loose pieces are
/// dropped (0 keeps all), how many colours its own are reduced to (0 for
/// none), and how many times over its surface is smoothed before it is
/// fitted. The mesh itself is found by whoever holds the files, by this
/// name (see [`Import`]).
impl Setting for Import {
    const KEY: &'static str = "import";
    const LEAST: usize = 1;
    fn start(first: &str, line: usize) -> Result<Import, ReadError> {
        let import = Import { colours: crate::mesh::form::USUAL_COLOURS, ..Import::default() };
        if first == "none" {
            return Ok(import);
        }
        // (a name of anything but the imports folder's own shape is refused here, a path most of all)
        Import::named(first).map_err(|error| ReadError::Mesh { line, error })?;
        // (which way up is what it is opened with in the editor, where nothing else is said)
        Ok(Import { up: Up::usual_for(first), ..import })
    }
    fn values(&mut self, v: &mut impl Values) -> Result<(), ReadError> {
        let mut name = if self.name.is_empty() { "none".to_string() } else { self.name.clone() };
        v.text("name", &mut name)?;
        self.name = if name == "none" { String::new() } else { name };
        v.word("up", &mut self.up, &UPS)?;
        v.word("fitter", &mut self.fitter, &FITTERS)?;
        v.whole("loose", &mut self.loose)?;
        v.whole("colours", &mut self.colours)?;
        v.whole("smooth", &mut self.smooth)
    }
    fn finish(self, _: usize) -> Result<Import, ReadError> {
        Ok(self.clamped())
    }
}

/// A mosaic: which style, the size of its boards or bricks, whether bricks
/// are bevelled, the border's width, which filling, whether there is
/// mortar, the stagger, whether the courses are upright, and how uneven
/// they are along and across; then a 0, and whether planks are grooved or
/// cobblestone's mortar is sunk.
///
/// Those two are what a version-2 save holds and so stay as they are until
/// the format's version next changes (docs/plan/audit-core.md, finding 12):
/// the eleventh held an unevenness in depth, which is gone, and is read and
/// left unused; and the bevel is split between the third value (bricks)
/// and the twelfth (planks and cobblestone), because the third was once a
/// bevel that cobblestone had too and was taken from it.
impl Setting for Mosaic {
    const KEY: &'static str = "mosaic";
    const LEAST: usize = 5;
    fn start(_: &str, _: usize) -> Result<Mosaic, ReadError> {
        // (the first five are always given; left out, the rest are as MCP documents them: mortar, every course moved by its own amount, level courses, pieces all alike)
        Ok(Mosaic { style: 0, size: 2, bevel: false, border: 0, seed: 0, mortar: true, sunk: false, stagger: -1, upright: false, uneven: [0; 2] })
    }
    fn values(&mut self, v: &mut impl Values) -> Result<(), ReadError> {
        let styles: Vec<(usize, &'static str)> = STYLES.iter().enumerate().map(|(i, s)| (i, s.name)).collect();
        let name = |style: usize| STYLES.get(style).map_or("", |s| s.name);
        // (the twelfth value is the one depth planks, cobblestone and bricks have past a bevel: planks' grooves, the others' sunk mortar)
        let (mut bricks, mut others) = (self.bevel && name(self.style) == "bricks", (self.bevel && name(self.style) == "planks") || self.sunk);
        v.word("style", &mut self.style, &styles)?;
        v.whole("size", &mut self.size)?;
        v.flag("bevel", &mut bricks)?;
        v.whole("border", &mut self.border)?;
        v.seed("seed", &mut self.seed)?;
        v.flag("mortar", &mut self.mortar)?;
        v.whole("stagger", &mut self.stagger)?;
        v.flag("upright", &mut self.upright)?;
        v.whole("uneven_along", &mut self.uneven[0])?;
        v.whole("uneven_across", &mut self.uneven[1])?;
        v.whole("0", &mut 0)?;
        v.flag("depth", &mut others)?;
        // (only bricks are bevelled by the third, planks grooved by the twelfth, and cobblestone and bricks given sunk mortar by it, whatever a save says; a brick sunk is not bevelled)
        let masonry = matches!(name(self.style), "bricks" | "cobblestone");
        self.sunk = others && masonry;
        self.bevel = (bricks && name(self.style) == "bricks" && !self.sunk) || (others && name(self.style) == "planks");
        Ok(())
    }
    fn finish(self, _: usize) -> Result<Mosaic, ReadError> {
        // (sizes from a save, which may be anyone's: kept to what the sliders allow)
        Ok(Mosaic { size: self.size.clamp(1, 16), border: self.border.clamp(0, 8), stagger: self.stagger.clamp(-1, 100), uneven: self.uneven.map(|u| u.clamp(0, 100)), ..self })
    }
}

/// Stepping stones: how far apart, the gap, how uneven, and which scattering.
impl Setting for Stones {
    const KEY: &'static str = "stones";
    const LEAST: usize = 4;
    fn start(_: &str, _: usize) -> Result<Stones, ReadError> {
        Ok(Stones { size: 0.0, gap: 0.0, uneven: 0.0, seed: 0 })
    }
    fn values(&mut self, v: &mut impl Values) -> Result<(), ReadError> {
        v.number("size", &mut self.size)?;
        v.number("gap", &mut self.gap)?;
        v.number("uneven", &mut self.uneven)?;
        v.seed("seed", &mut self.seed)
    }
    fn finish(self, line: usize) -> Result<Stones, ReadError> {
        // (sizes from a save, which may be anyone's: a size no stone can be is refused, and the rest kept to what a stone can be)
        let span = crate::spec::MAX_SPAN;
        for (field, value, high) in [("size", self.size, span), ("gap", self.gap, span), ("uneven", self.uneven, 1.0)] {
            if !value.is_finite() || value > span {
                return Err(ReadError::OutOfRange { line, setting: Self::KEY, field, text: number(value), low: 0.0, high });
            }
        }
        Ok(Stones { size: self.size.max(crate::pattern::LEAST_STONE), gap: self.gap.max(crate::pattern::LEAST_GAP), uneven: self.uneven.clamp(0.0, 1.0), ..self })
    }
}

/// Glass: how wide and how tall its panes are, how wide its posts and its
/// rails, how many corners a dome's panes have at most, how its frame is
/// built (`blocks` or `poles`), and whether a glass box has a solid floor
/// (1 or 0); then the stained kind's: the kind (`plain` or `stained`),
/// the subject, the piece size, the lead's width, how many colours, the
/// border's width, the seed, the pattern (`random` or `striped`) and the
/// stripes' direction (`along`, `across` or `diagonal`). A save made before stained glass ends at
/// the floor, and its glass is plain, as it was built (the user,
/// 2026-11-19). How see-through the panes are is the alpha of their colour,
/// kept with the colours (the user, 2026-11-18). A save made while it was
/// a sixth value here is refused: that value is read as the frame, which
/// no number is, and the format is unreleased, so no rule is kept for it. Numbers only, so the first chooses nothing: what is left out
/// is as glass starts out ([`Glass::USUAL`]), and `glass = 24` is panes 24
/// wide and as tall as usual, in the usual frame. Corners of 4 or 7, which
/// the slider once offered, are refused (see [`crate::glass::CORNERS`]);
/// any other value out of range is held to it, as every setting's is.
impl Setting for Glass {
    const KEY: &'static str = "glass";
    const LEAST: usize = 1;
    fn start(_: &str, _: usize) -> Result<Glass, ReadError> {
        Ok(Glass::USUAL)
    }
    fn values(&mut self, v: &mut impl Values) -> Result<(), ReadError> {
        v.whole("width", &mut self.width)?;
        v.whole("height", &mut self.height)?;
        v.whole("post", &mut self.post)?;
        v.whole("rail", &mut self.rail)?;
        v.whole("corners", &mut self.corners)?;
        v.word("frame", &mut self.bars, &BARS)?;
        v.flag("floor", &mut self.floor)?;
        // (the stained kind's, added after the rest so that a save made before it reads as plain glass, as it was built)
        v.word("kind", &mut self.kind, &KINDS)?;
        v.word("subject", &mut self.subject, &SUBJECTS)?;
        v.whole("piece", &mut self.piece)?;
        v.whole("lead", &mut self.lead)?;
        v.whole("colours", &mut self.colours)?;
        v.whole("border", &mut self.border)?;
        v.seed("seed", &mut self.seed)?;
        v.word("pattern", &mut self.pattern, &PATTERNS)?;
        v.word("direction", &mut self.direction, &DIRECTIONS)
    }
    fn finish(self, line: usize) -> Result<Glass, ReadError> {
        let offered = crate::glass::CORNERS;
        if (offered[0]..=offered[offered.len() - 1]).contains(&self.corners) && !offered.contains(&self.corners) {
            return Err(ReadError::NotOneOf { line, setting: Self::KEY, field: "corners", text: self.corners.to_string(), values: &crate::glass::CORNERS });
        }
        // (from a save, which may be anyone's: kept to what the sliders allow)
        Ok(self.clamped())
    }
}
