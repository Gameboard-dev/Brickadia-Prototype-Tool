//! A form's settings as one table, each setting written once.
//!
//! A setting's facts (its name, its range, the value it has when not
//! given and, where it differs, the value a new form starts with in the
//! editor, its label and help in the panel and its sentence for MCP) were typed by hand in eleven places
//! across eight files (docs/plan/consolidation.md, step 1). [`settings!`]
//! takes them from one entry and writes the struct, its `Default`, its
//! `usual` (a new form's), its `clamped`, its save line's values in order,
//! and a [`Field`] for each setting, from which the editor draws the
//! control and its help and writes the setting's MCP text.
//!
//! A macro and not a trait or a list walked at run time: each setting
//! keeps its own field and type, so reading a save, clamping and drawing
//! cost what the hand-written code cost, and `macro_rules!` adds nothing
//! to the build that a procedural macro crate would (no dependency, no
//! second compiler pass). What a setting does beyond its control (a note
//! when it falls back, a control shown only in some cases, a change that
//! sets other things) stays hand-written beside the control in the panel,
//! named by the setting's [`Field`].
//!
//! The tables: the Landscape's, [`crate::grass::Grass`], the Maze's, [`crate::maze::Maze`], the Pillar's, [`crate::pillar::Pillar`], the Mosaic's, [`crate::pattern::Mosaic`], and Glass's, [`crate::glass::Glass`].
//! The tables whose start is the kind's (`by`, see [`settings!`]): the
//! Furniture's, [`crate::furniture::Furniture`], and the Plant's,
//! [`crate::tree::Tree`].

/// What a setting is: how it is written in a save and drawn in the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// a whole number in a range, drawn as a slider
    Whole,
    /// a decimal number in a range, drawn as a slider in steps of its `step`
    Number,
    /// yes or no, written 1 or 0, drawn as a tick
    Flag,
    /// which one of many: any whole number from 0, drawn as a seed row
    Seed,
    /// one of a list of words, drawn as a drop-down
    Word,
    /// two whole numbers in one range, `[along, across]`: two values of the
    /// save line, `{name}_along` and `{name}_across`, and two sliders
    Pair,
    /// the least and the most of something drawn between them, `[least,
    /// most]`, in one range: two values of the save line, `{name}_min` and
    /// `{name}_max`, the least never over the most; drawn as a row of a
    /// table with a Min and a Max column (the Landscape's Randomization
    /// Settings, the user, 2026-11-23)
    Range,
}

impl Kind {
    /// Whether it is two values of the save line.
    pub fn two(self) -> bool {
        matches!(self, Kind::Pair | Kind::Range)
    }
}

/// One setting of a table: what the panel, its help and MCP need of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    /// its name: the field's own, and its name in MCP's list of values
    pub name: &'static str,
    pub kind: Kind,
    /// the ends of a number's range (a whole number's are whole); 0 for the other kinds
    pub low: f64,
    pub high: f64,
    /// what a decimal number's slider moves by, or 0 for any value
    pub step: f64,
    /// its label in the panel, or "" for a setting with no control (one Randomize sets)
    pub label: &'static str,
    /// what a slider shows after its number: "%" or ""
    pub unit: &'static str,
    /// whether a slider runs on a logarithmic scale
    pub log: bool,
    /// its explanation in the panel, when the pointer rests on it
    pub help: &'static str,
    /// its sentence in MCP's description of the setting, after its name, range and defaults
    pub mcp: &'static str,
}

impl Field {
    /// A field with nothing said, for an entry to fill in with `..Field::BLANK`.
    pub const BLANK: Field = Field { name: "", kind: Kind::Whole, low: 0.0, high: 0.0, step: 0.0, label: "", unit: "", log: false, help: "", mcp: "" };
}

/// MCP's sentences for a table's values, one to a value in the order a
/// save writes them: its name, its range, the value it has if not given
/// (`old`, the values of the table's `Default` as a save writes them) and,
/// where it differs, the value a new form starts with (`new`, its
/// `usual`, "for {`new_is`}"), then its own sentence.
pub fn mcp_lines(fields: &[&Field], old: &str, new: &str, new_is: &str) -> Vec<String> {
    let old: Vec<&str> = old.split(',').collect();
    let new: Vec<&str> = new.split(',').collect();
    let words = |w: &str, kind: Kind| if kind == Kind::Word { format!("`{w}`") } else { w.to_string() };
    let mut out = Vec::with_capacity(fields.len());
    // (where each setting's values are in the line: a pair has two)
    let mut k = 0;
    for f in fields {
        let range = match f.kind {
            Kind::Whole | Kind::Number => format!(", {} to {}", f.low, f.high),
            Kind::Pair | Kind::Range => format!(", {} to {} each", f.low, f.high),
            Kind::Flag => ", 1 or 0".to_string(),
            Kind::Seed | Kind::Word => String::new(),
        };
        let (name, unset, asked) = if f.kind.two() { (names(&[f]).replace(',', " and "), format!("{} and {}", old[k], old[k + 1]), format!("{} and {}", new[k], new[k + 1])) } else { (f.name.to_string(), words(old[k], f.kind), words(new[k], f.kind)) };
        let started = if asked == unset { String::new() } else { format!(", {asked} {new_is}") };
        out.push(format!("{name}{range} ({unset} if not given{started}): {}.", f.mcp));
        k += if f.kind.two() { 2 } else { 1 };
    }
    out
}

/// [`mcp_lines`] for a table whose start is its kind's (`settings!`'s `by`):
/// a value not given is the kind's start, from `kinds`, each kind's word
/// and its line as it starts out. Where a quarter of the kinds or fewer
/// start otherwise than `old` the sentence names them by value
/// ("0 if not given, 1 for `side` and `painting`"); where more do, it says
/// the value is the kind's own, which the panel shows (a plant's count of
/// fifty kinds would be a list longer than the sentence). The kind itself,
/// a word each kind's line has as its own, is always given.
pub fn mcp_lines_by_kind(fields: &[&Field], old: &str, kinds: &[(&str, String)]) -> Vec<String> {
    let old: Vec<&str> = old.split(',').collect();
    let lines: Vec<(&str, Vec<&str>)> = kinds.iter().map(|(word, line)| (*word, line.split(',').collect())).collect();
    let words = |w: &str, kind: Kind| if kind == Kind::Word { format!("`{w}`") } else { w.to_string() };
    let named = |kinds: &[&str]| {
        let quoted: Vec<String> = kinds.iter().map(|k| format!("`{k}`")).collect();
        match quoted.split_last() {
            Some((last, [])) => last.clone(),
            Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
            None => String::new(),
        }
    };
    let mut out = Vec::with_capacity(fields.len());
    for (k, f) in fields.iter().enumerate() {
        if lines.iter().all(|(word, line)| line[k] == *word) {
            out.push(format!("{}: {}.", f.name, f.mcp));
            continue;
        }
        // (a table by kind has no pair, so a field's place in the line is its place in the table)
        let range = match f.kind {
            Kind::Whole | Kind::Number => format!(", {} to {}", f.low, f.high),
            Kind::Pair | Kind::Range => format!(", {} to {} each", f.low, f.high),
            Kind::Flag => ", 1 or 0".to_string(),
            Kind::Seed | Kind::Word => String::new(),
        };
        // (the values other than `old`, in the order of the kinds, each with the kinds that start at it)
        let mut others: Vec<(&str, Vec<&str>)> = Vec::new();
        for (word, line) in lines.iter().filter(|(_, line)| line[k] != old[k]) {
            match others.iter_mut().find(|(value, _)| *value == line[k]) {
                Some((_, kinds)) => kinds.push(word),
                None => others.push((line[k], vec![word])),
            }
        }
        let differ: usize = others.iter().map(|(_, kinds)| kinds.len()).sum();
        let unset = if differ == 0 {
            format!("{} if not given", words(old[k], f.kind))
        } else if differ * 4 <= lines.len() {
            let each: Vec<String> = others.iter().map(|(value, kinds)| format!("{} for {}", words(value, f.kind), named(kinds))).collect();
            format!("{} if not given, {}", words(old[k], f.kind), each.join(", "))
        } else {
            "its kind's own if not given".to_string()
        };
        out.push(format!("{}{range} ({unset}): {}.", f.name, f.mcp));
    }
    out
}

/// A table's names in its save line's order, with commas between: each
/// setting's own, and a pair's two (`{name}_along,{name}_across`), or a range's (`{name}_min,{name}_max`).
pub fn names(fields: &[&Field]) -> String {
    fields.iter().map(|f| if f.kind == Kind::Pair { format!("{0}_along,{0}_across", f.name) } else if f.kind == Kind::Range { format!("{0}_min,{0}_max", f.name) } else { f.name.to_string() }).collect::<Vec<_>>().join(",")
}

/// A table of settings: see the module's comment, and [`crate::grass::Grass`]
/// for one written out. Each entry is
///
/// ```text
/// /// its doc comment, kept on the field
/// name: kind = default [, new editor's default] [, clamp function] => { Field's other facts }
/// ```
///
/// where `kind` is `whole(low, high)`, `number(low, high)` (a decimal,
/// which `clamped` holds to its range and sets to its default if it is not
/// a number), `flag`, `seed`, `word(Type, WORDS)` or `pair(low, high)` (two
/// whole numbers `[along, across]`, saved as `{name}_along` and
/// `{name}_across`, each held to the range), `range(low, high)` (two whole
/// numbers `[least, most]`, saved as `{name}_min` and `{name}_max`, each held
/// to the range and the least to no more than the most), and the facts in
/// braces are [`Field`]'s (`label`, `unit`, `log`, `step`, `help`, `mcp`);
/// any left out are blank. The default is what a setting not given
/// is, in a save line or from MCP; `new` is written only where a form the
/// editor starts differs, for a reason the entry's doc gives. The entries' order is the
/// order of the save line, which must not change: add a setting at the end.
/// A `clamp` function takes the whole table, as it was read, and returns
/// the value, for a range that is not two constants.
macro_rules! settings {
    (
        $(#[$meta:meta])*
        pub struct $name:ident, table $table:ident, new is $new_is:literal {
            $(
                $(#[$fmeta:meta])*
                $field:ident: $kind:ident $(($($arg:tt)*))? = $old:expr $(, new $new:expr)? $(, clamp $clamp:path)? => { $($key:ident: $value:expr),* $(,)? }
            )*
        }
    ) => {
        $(#[$meta])*
        pub struct $name {
            $( $(#[$fmeta])* pub $field: $crate::settings::settings!(@ty $kind ($($($arg)*)?)), )*
        }

        impl Default for $name {
            /// Each setting's value when it is not given: in a save line, or by MCP.
            fn default() -> $name {
                $name { $($field: $old,)* }
            }
        }

        /// Each setting's [`Field`](crate::settings::Field), by name.
        pub struct $table {
            $(pub $field: $crate::settings::Field,)*
        }

        impl $name {
            /// What a new one is in the editor: each setting's `new` value, or its default.
            pub fn usual() -> $name {
                $name { $($field: $crate::settings::settings!(@new $old $(, $new)?),)* }
            }

            /// The same settings, each within what it may be: one read from a
            /// file or sent by another program may say anything.
            pub fn clamped(self) -> $name {
                let read = self;
                $name { $($field: $crate::settings::settings!(@clamp read, read.$field, [$($clamp)?], $old, $kind ($($($arg)*)?)),)* }
            }

            /// Its values in the order a save writes them (see `report::fields`).
            pub(crate) fn visit(&mut self, v: &mut impl $crate::report::fields::Values) -> Result<(), $crate::report::ReadError> {
                $( $crate::settings::settings!(@visit v, stringify!($field), &mut self.$field, $kind ($($($arg)*)?))?; )*
                Ok(())
            }

            /// Its values as a save line writes them, with commas between.
            pub fn line(&self) -> String {
                $crate::report::fields::write(self)
            }

            /// Each setting's value when it is not given, as a constant (the
            /// same as `Default`), for a start written where a function cannot be called.
            pub const DEFAULT: $name = $name { $($field: $old,)* };

            /// Each setting's facts, by name.
            pub const TABLE: $table = $table {
                $($field: $crate::settings::Field {
                    name: stringify!($field),
                    kind: $crate::settings::settings!(@kind $kind),
                    low: $crate::settings::settings!(@low $kind ($($($arg)*)?)),
                    high: $crate::settings::settings!(@high $kind ($($($arg)*)?)),
                    $($key: $value,)*
                    ..$crate::settings::Field::BLANK
                },)*
            };

            /// Each setting's facts, in the order a save writes them.
            pub const FIELDS: &'static [&'static $crate::settings::Field] = &[$(&Self::TABLE.$field),*];

            /// MCP's sentences for its values, one to a value (see
            /// [`crate::settings::mcp_lines`]); docs/mcp.md's rows are made of them.
            pub fn mcp_lines() -> Vec<String> {
                $crate::settings::mcp_lines(Self::FIELDS, &$name::default().line(), &$name::usual().line(), $new_is)
            }

            /// The same as one paragraph, for MCP's tools list.
            pub fn mcp_text() -> String {
                Self::mcp_lines().join(" ")
            }
        }
    };
    // A table whose start is its kind's: `by Kind in KINDS` in place of
    // `new is`, for the Furniture and the Plant, where a chair and a table
    // start with other values and a range may hang on the kind. An entry
    // may give its start for each kind after `of`, a function of the kind
    // (`of |k| ...`), and its clamp as a function of the whole table read
    // (`clamp |t| ...`, a closure or a path). `also { ... }` adds fields the
    // save line does not write (they have lines or words of their own),
    // each `name: Type = default [, clamp function];`. It writes `of(kind)`
    // in place of `usual()`, and `mcp_text` says which kinds start
    // otherwise (see [`mcp_lines_by_kind`]). The table's facts are the
    // `@facts` arm's, which the arm above may share once it is free to
    // change.
    (
        $(#[$meta:meta])*
        pub struct $name:ident, table $table:ident, by $kty:ident in $kinds:path {
            $(
                $(#[$fmeta:meta])*
                $field:ident: $kind:ident $(($($arg:tt)*))? = $old:expr $(, of $of:expr)? $(, clamp $clamp:expr)? => { $($key:ident: $value:expr),* $(,)? }
            )*
        }
        $(also {
            $(
                $(#[$ameta:meta])*
                $afield:ident: $aty:ty = $aold:expr $(, clamp $aclamp:expr)?;
            )*
        })?
    ) => {
        $(#[$meta])*
        pub struct $name {
            $( $(#[$fmeta])* pub $field: $crate::settings::settings!(@ty $kind ($($($arg)*)?)), )*
            $($( $(#[$ameta])* pub $afield: $aty, )*)?
        }

        impl Default for $name {
            /// Each setting's value when it is not given, for the kind its own default names.
            fn default() -> $name {
                $name { $($field: $old,)* $($($afield: $aold,)*)? }
            }
        }

        impl $name {
            /// One of a kind as it starts out, in the editor and where a save
            /// line or MCP gives only the kind: each setting's start for the
            /// kind (its `of`), or its default.
            pub fn of(kind: $kty) -> $name {
                $name { $($field: $crate::settings::settings!(@of kind, $kty, $old $(, $of)?),)* $($($afield: $aold,)*)? }
            }

            /// The same settings, each within what it may be: one read from a
            /// file or sent by another program may say anything.
            pub fn clamped(self) -> $name {
                let read = self;
                $name {
                    $($field: $crate::settings::settings!(@kept read, $name, read.$field, [$($clamp)?], $old, $kind ($($($arg)*)?)),)*
                    $($($afield: $crate::settings::settings!(@kept read, $name, read.$afield, [$($aclamp)?], $aold, other ()),)*)?
                }
            }

            /// MCP's sentences for its values, one to a value (see [`crate::settings::mcp_lines_by_kind`]).
            pub fn mcp_lines() -> Vec<String> {
                let kinds: Vec<(&str, String)> = $kinds.iter().map(|(kind, word)| (*word, $name::of(*kind).line())).collect();
                $crate::settings::mcp_lines_by_kind(Self::FIELDS, &$name::default().line(), &kinds)
            }

            /// The same as one paragraph, for MCP's tools list.
            pub fn mcp_text() -> String {
                Self::mcp_lines().join(" ")
            }
        }

        $crate::settings::settings!(@facts $name, $table, [$( $field: $kind ($($($arg)*)?) { $($key: $value),* } )*]);
    };
    // The facts of a table: its `Field`s by name and in order, and its save
    // line's values.
    (@facts $name:ident, $table:ident, [$( $field:ident: $kind:ident ($($arg:tt)*) { $($key:ident: $value:expr),* } )*]) => {
        /// Each setting's [`Field`](crate::settings::Field), by name.
        pub struct $table {
            $(pub $field: $crate::settings::Field,)*
        }

        impl $name {
            /// Its values in the order a save writes them (see `report::fields`).
            pub(crate) fn visit(&mut self, v: &mut impl $crate::report::fields::Values) -> Result<(), $crate::report::ReadError> {
                $( $crate::settings::settings!(@visit v, stringify!($field), &mut self.$field, $kind ($($arg)*))?; )*
                Ok(())
            }

            /// Its values as a save line writes them, with commas between.
            pub fn line(&self) -> String {
                $crate::report::fields::write(self)
            }

            /// Each setting's facts, by name.
            pub const TABLE: $table = $table {
                $($field: $crate::settings::Field {
                    name: stringify!($field),
                    kind: $crate::settings::settings!(@kind $kind),
                    low: $crate::settings::settings!(@low $kind ($($arg)*)),
                    high: $crate::settings::settings!(@high $kind ($($arg)*)),
                    $($key: $value,)*
                    ..$crate::settings::Field::BLANK
                },)*
            };

            /// Each setting's facts, in the order a save writes them.
            pub const FIELDS: &'static [&'static $crate::settings::Field] = &[$(&Self::TABLE.$field),*];
        }
    };
    // (a start for each kind, and a clamp, called through a function
    // pointer so that a closure's argument has its type; a constant the
    // optimiser sees through)
    (@of $k:ident, $kty:ident, $old:expr) => { $old };
    (@of $k:ident, $kty:ident, $old:expr, $of:expr) => { { let of: fn($kty) -> _ = $of; of($k) } };
    (@kept $read:ident, $name:ident, $value:expr, [$clamp:expr], $old:expr, $($rest:tt)*) => { { let kept: fn(&$name) -> _ = $clamp; kept(&$read) } };
    (@kept $read:ident, $name:ident, $value:expr, [], $old:expr, $($rest:tt)*) => { $crate::settings::settings!(@clamp $read, $value, [], $old, $($rest)*) };
    (@new $old:expr) => { $old };
    (@new $old:expr, $new:expr) => { $new };
    (@ty whole ($low:expr, $high:expr)) => { i32 };
    (@ty number ($low:expr, $high:expr)) => { f64 };
    (@ty flag ()) => { bool };
    (@ty seed ()) => { u64 };
    (@ty word ($t:ty, $words:expr)) => { $t };
    (@ty pair ($low:expr, $high:expr)) => { [i32; 2] };
    (@ty range ($low:expr, $high:expr)) => { [i32; 2] };
    (@kind whole) => { $crate::settings::Kind::Whole };
    (@kind number) => { $crate::settings::Kind::Number };
    (@kind flag) => { $crate::settings::Kind::Flag };
    (@kind seed) => { $crate::settings::Kind::Seed };
    (@kind word) => { $crate::settings::Kind::Word };
    (@kind pair) => { $crate::settings::Kind::Pair };
    (@kind range) => { $crate::settings::Kind::Range };
    (@low whole ($low:expr, $high:expr)) => { $low as f64 };
    (@low number ($low:expr, $high:expr)) => { $low };
    (@low pair ($low:expr, $high:expr)) => { $low as f64 };
    (@low range ($low:expr, $high:expr)) => { $low as f64 };
    (@low $kind:ident ($($arg:tt)*)) => { 0.0 };
    (@high whole ($low:expr, $high:expr)) => { $high as f64 };
    (@high number ($low:expr, $high:expr)) => { $high };
    (@high pair ($low:expr, $high:expr)) => { $high as f64 };
    (@high range ($low:expr, $high:expr)) => { $high as f64 };
    (@high $kind:ident ($($arg:tt)*)) => { 0.0 };
    (@clamp $read:ident, $value:expr, [$clamp:path], $old:expr, $($rest:tt)*) => { $clamp(&$read) };
    (@clamp $read:ident, $value:expr, [], $old:expr, whole ($low:expr, $high:expr)) => { $value.clamp($low, $high) };
    (@clamp $read:ident, $value:expr, [], $old:expr, number ($low:expr, $high:expr)) => { if $value.is_finite() { $value.clamp($low, $high) } else { $old } };
    (@clamp $read:ident, $value:expr, [], $old:expr, pair ($low:expr, $high:expr)) => { $value.map(|v: i32| v.clamp($low, $high)) };
    // (the least no more than the most: two given the wrong way round are taken as the range between them)
    (@clamp $read:ident, $value:expr, [], $old:expr, range ($low:expr, $high:expr)) => { { let [a, b] = $value.map(|v: i32| v.clamp($low, $high)); [a.min(b), a.max(b)] } };
    (@clamp $read:ident, $value:expr, [], $old:expr, $kind:ident ($($arg:tt)*)) => { $value };
    (@visit $v:ident, $name:expr, $place:expr, whole ($low:expr, $high:expr)) => { $v.whole($name, $place) };
    (@visit $v:ident, $name:expr, $place:expr, number ($low:expr, $high:expr)) => { $v.number($name, $place) };
    (@visit $v:ident, $name:expr, $place:expr, flag ()) => { $v.flag($name, $place) };
    (@visit $v:ident, $name:expr, $place:expr, seed ()) => { $v.seed($name, $place) };
    (@visit $v:ident, $name:expr, $place:expr, word ($t:ty, $words:expr)) => { $v.word($name, $place, &$words) };
    (@visit $v:ident, $name:expr, $place:expr, pair ($low:expr, $high:expr)) => { $v.whole(concat!($name, "_along"), &mut $place[0]).and_then(|_| $v.whole(concat!($name, "_across"), &mut $place[1])) };
    (@visit $v:ident, $name:expr, $place:expr, range ($low:expr, $high:expr)) => { $v.whole(concat!($name, "_min"), &mut $place[0]).and_then(|_| $v.whole(concat!($name, "_max"), &mut $place[1])) };
}
pub(crate) use settings;

#[cfg(test)]
mod tests {
    use crate::glass::Glass;
    use crate::grass::Grass;
    use crate::maze::Maze;
    use crate::pattern::Mosaic;
    use crate::pillar::Pillar;
    use crate::rotunda::Rotunda;

    /// Every setting of every table can be told apart and explained: a
    /// name of its own (its save word), help where it has a control, and
    /// a sentence for MCP. A setting added to a table without them fails
    /// here, not in front of a player (docs/plan/extending.md).
    #[test]
    fn every_setting_of_a_table_has_a_name_of_its_own_help_and_mcp_text() {
        for fields in [Grass::FIELDS, Maze::FIELDS, Pillar::FIELDS, Mosaic::FIELDS, Glass::FIELDS, Rotunda::FIELDS] {
            let mut names: Vec<&str> = fields.iter().map(|f| f.name).collect();
            names.sort();
            names.dedup();
            assert_eq!(names.len(), fields.len(), "two settings share a name");
            for f in fields {
                assert!(!f.mcp.trim().is_empty(), "{} has no MCP text", f.name);
                assert!(f.label.is_empty() || !f.help.trim().is_empty(), "{} has a control and no help", f.name);
                assert!(!matches!(f.kind, crate::settings::Kind::Whole | crate::settings::Kind::Number) || f.low < f.high, "{}'s range is empty", f.name);
                assert!(!f.mcp.ends_with('.'), "{}'s MCP text ends in a full stop, which mcp_text adds", f.name);
            }
        }
    }

    /// The table's two sets of defaults are within its ranges, so that a
    /// new form and a setting not given are what `clamped` keeps.
    #[test]
    fn a_tables_defaults_are_within_its_ranges() {
        assert_eq!(Grass::default().clamped(), Grass::default());
        assert_eq!(Grass::usual().clamped(), Grass::usual());
        assert_eq!(Maze::default().clamped(), Maze::default());
        assert_eq!(Pillar::default().clamped(), Pillar::default());
        assert_eq!(Mosaic::default().clamped(), Mosaic::default());
        assert_eq!(Mosaic::usual().clamped(), Mosaic::usual());
        assert_eq!(Glass::default().clamped(), Glass::default());
    }

    /// The tables whose start is the kind's (`settings!`'s `by`): each
    /// setting explained as every table's are (see the test above), each
    /// kind's start within the ranges, and the default the start of the
    /// default's kind.
    #[test]
    fn a_table_by_kind_explains_its_settings_and_starts_within_its_ranges() {
        use crate::furniture::{Furniture, KINDS as FURNITURE};
        use crate::tree::{Tree, ANY_COUNT, KINDS as PLANTS};
        for f in Furniture::FIELDS.iter().chain(Tree::FIELDS) {
            assert!(!f.mcp.trim().is_empty() && !f.mcp.ends_with('.'), "{} has no MCP text, or ends in a full stop", f.name);
            assert!(f.label.is_empty() || !f.help.trim().is_empty(), "{} has a control and no help", f.name);
            assert!(!matches!(f.kind, crate::settings::Kind::Whole | crate::settings::Kind::Number) || f.low < f.high, "{}'s range is empty", f.name);
        }
        assert_eq!(Furniture::of(Furniture::default().kind), Furniture::default());
        for (kind, _) in FURNITURE {
            assert_eq!(Furniture::of(kind).clamped(), Furniture::of(kind));
        }
        assert_eq!(Tree::of(Tree::default().kind), Tree::default());
        for (kind, _) in PLANTS {
            assert_eq!(Tree::of(kind).clamped(), Tree::of(kind));
            // (each kind's count within the one range MCP is told)
            let (least, most) = Tree::count_range(kind);
            assert!(ANY_COUNT.0 <= least && most <= ANY_COUNT.1, "{kind:?}'s count is outside ANY_COUNT");
        }
    }
}
