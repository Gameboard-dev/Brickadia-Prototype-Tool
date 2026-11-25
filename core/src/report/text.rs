//! A form's save text: [`spec_text`] writes a [`Spec`] as `key = value`
//! lines and [`parse_spec`] reads them back.
//!
//! This is the save format, apart from the fit analysis that the rest of
//! `report` is. The comma settings (a tree, a mosaic and the like) are
//! listed once each in [`super::fields`], and every failure to read is a
//! [`ReadError`] (see [`super::error`]).
//!
//! A save of another format version never reaches this reader: the editor
//! refuses it whole. So nothing here reads what [`spec_text`] does not
//! write, except short lines, which MCP sends: a key left out keeps its
//! default, and a comma setting given only its first few values keeps the
//! rest as its kind starts out.

use super::error::{ReadError, Value};
use super::fields;
use crate::curves::ArchType;
use crate::spec::{Form, Spec, FORMS};
use glam::DVec3;
use std::fmt::Write;

/// The save word of each arch type, after `arch`. Written out and not
/// taken from the type's name in the code, so that renaming a type cannot
/// rename its save word.
const ARCH_WORDS: [(ArchType, &str); 6] = [(ArchType::Round, "round"), (ArchType::Pointed, "pointed"), (ArchType::Triangular, "triangular"), (ArchType::Elliptical, "elliptical"), (ArchType::Catenary, "catenary"), (ArchType::Conic, "conic")];

/// The word after `spline` for its Bézier mode (see [`Form::Bezier`]). Not
/// `bezier`, which was a form's word until 2026-11-18 and is refused, with
/// where it went (see [`moved`]): a save that says `bezier` is from before,
/// and is not read as if it were not.
const PULLED: &str = "pulled";

/// A form's save word (see [`crate::spec::FormFacts`]), with an arch's type
/// after it, or `pulled` after a spline in its Bézier mode.
fn form_name(form: Form) -> String {
    match form {
        Form::Arch(kind) => format!("{} {}", form.facts().word, ARCH_WORDS.iter().find(|w| w.0 == kind).map_or("", |w| w.1)),
        Form::Bezier => format!("{} {PULLED}", form.facts().word),
        form => form.facts().word.to_string(),
    }
}


/// A number as a save writes it: as Rust does, and `inf` and `-inf` for the endless.
pub(super) fn number(v: f64) -> String {
    if v == f64::INFINITY {
        "inf".into()
    } else if v == f64::NEG_INFINITY {
        "-inf".into()
    } else {
        format!("{v}")
    }
}

/// The reverse of [`number`].
pub(super) fn parse_number(text: &str) -> Option<f64> {
    match text.trim() {
        "inf" => Some(f64::INFINITY),
        "-inf" => Some(f64::NEG_INFINITY),
        text => text.parse().ok(),
    }
}

/// A text on one line: its line breaks spaces, for a save's line.
fn one_line(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// The spec as `key = value` lines.
pub fn spec_text(spec: &Spec) -> String {
    written(spec, false)
}

/// [`spec_text`], with each comma setting's values also given one a line
/// by name, as `#` lines under it, which [`parse_spec`] passes over: what
/// a settings-only report holds (see [`crate::report::settings_report`]).
/// `maze = theta,3,4` is read without the table beside it; with
/// `#   kind = theta` under it, it is read as it is.
pub fn settings_text(spec: &Spec) -> String {
    written(spec, true)
}

/// A comma setting as a save writes it, and if `named`, each of its values
/// on a `#` line of its own after it.
fn comma<S: fields::Setting>(setting: &S, named: bool) -> String {
    let mut out = fields::write(setting);
    if named {
        for (field, value) in fields::named(setting) {
            write!(out, "\n#   {field} = {value}").unwrap();
        }
    }
    out
}

fn written(spec: &Spec, named: bool) -> String {
    let vec3 = |p: &DVec3| format!("{},{},{}", number(p.x), number(p.y), number(p.z));
    let list = |items: Vec<String>| items.join("; ");
    let mut s = String::new();
    let mut line = |key: &str, value: String| writeln!(s, "{key} = {value}").unwrap();
    line("form", form_name(spec.form));
    line("points", list(spec.points.iter().map(vec3).collect()));
    line("weights", list(spec.weights.iter().map(|w| number(*w)).collect()));
    line("radius", number(spec.radius));
    line("stretch", vec3(&spec.stretch));
    line("rise", spec.rise.map_or("natural".into(), number));
    line("thick", number(spec.thick));
    line("depth", spec.depth.to_string());
    line("fill", spec.fill.to_string());
    line("closed", spec.closed.to_string());
    line("tube", spec.tube.to_string());
    line("protrude", spec.protrude.to_string());
    line("plane", spec.plane.to_string());
    line("cut", spec.cut.map_or("none".into(), |(lo, hi)| format!("{},{}", number(lo), number(hi))));
    line("flip", spec.flip.map(|f| f.to_string()).join(","));
    line("symmetric", spec.symmetric.to_string());
    line("mirror", spec.mirror.map(|f| f.to_string()).join(","));
    line("turned", spec.turned.to_string());
    line("grid", spec.grid.map(number).join(","));
    line("grid_at", spec.grid_at.map(number).join(","));
    line("on_grid", spec.on_grid.to_string());
    // (only when in one: a form in none is written as it was before groups,
    // and a plant's mark, a hash of its text, stays what it was: see the
    // editor's `landscape::mark_of`)
    if spec.group != 0 {
        line("group", spec.group.to_string());
    }
    // each pull as where it takes hold, then how far it moves
    line("pulls", list(spec.pulls.iter().map(|(at, by)| format!("{} > {}", vec3(at), vec3(by))).collect()));
    line("pull_reach", number(spec.pull_reach));
    // whether it is joined to the forms it stands in, and how far the fillet between them reaches
    line("blend", spec.blend.map_or("none".into(), number));
    // whether a joined form is taken away from the forms it joins
    line("carve", spec.carve.to_string());
    // whether the form is built as clipped hedge (an arch is)
    line("hedge", spec.hedge.to_string());
    // (the comma settings, each listed in `fields`)
    line("mosaic", spec.mosaic.as_ref().map_or("none".into(), |m| comma(m, named)));
    line("tree", comma(&spec.tree, named));
    line("bloom", comma(&spec.tree.bloom, named));
    line("pot", comma(&spec.tree.pot, named));
    // Phase 8's settings of a few kinds, each written only for a kind that
    // has it, so that a save of any other plant is the text it was before
    // them: how far a yucca or an aloe stands on a trunk, and what a vine
    // climbs. (How fungi stood was written too, as `fungus`, until it was
    // taken out on 2026-11-19: see `tree::OLD_GROUPS`.)
    use crate::tree::Kind;
    if matches!(spec.tree.kind, Kind::Yucca | Kind::Aloe) {
        line("trunk", spec.tree.trunk.to_string());
    }
    if spec.tree.kind == Kind::Vine {
        line("vine", crate::tree::CLIMBS.iter().find(|c| c.0 == spec.tree.climb).map_or("wall", |c| c.1).to_string());
    }
    line("grass", comma(&spec.grass, named));
    line("furniture", comma(&spec.furniture, named));
    line("maze", comma(&spec.maze, named));
    line("import", comma(&spec.import, named));
    line("stones", spec.stones.as_ref().map_or("none".into(), |m| comma(m, named)));
    // Written only for a glazed form, so that a save of any other form is
    // the same text it was before glass was added, and still opens in an
    // editor of that time. A key left out keeps its default when read,
    // which for glass is none.
    if let Some(glass) = &spec.glass {
        line("glass", comma(glass, named));
    }
    // (a Canvas, and its prompt and picture: each written only where there is one, as glass is; the picture as its PNG in base64, so that a save opens without the generator)
    if let Some(canvas) = &spec.canvas {
        line("canvas", comma(canvas, named));
    }
    if !spec.picture.prompt.is_empty() || spec.picture.seed != 0 {
        line("prompt", format!("{} {}", spec.picture.seed, one_line(&spec.picture.prompt)));
    }
    if let Some(source) = &spec.picture.source {
        if let Some((made, _)) = &source.made_from {
            line("made", one_line(made));
        }
        line("picture", crate::canvas::picture::line(source));
    }
    // (each face's own picture, kept whether or not the face has a canvas now, and whether or not the Canvas has
    // one a face: named by its face, the prompt it was made from first, as the form's is)
    for (face, picture) in &spec.face_pictures {
        let Some(source) = &picture.source else { continue };
        if let Some((made, _)) = &source.made_from {
            line("face_made", format!("{} {}", face.name(), one_line(made)));
        }
        line("face_picture", format!("{} {}", face.name(), crate::canvas::picture::line(source)));
    }
    // (an arch's legs: written only where it has them, as glass is)
    if let Some(legs) = &spec.legs {
        line("legs", comma(legs, named));
    }
    // (a pillar's settings: written only for a pillar, as glass is, so that a save of any other form is the text it was)
    if spec.form == Form::Pillar {
        line("pillar", comma(&spec.pillar, named));
    }
    // (how a sphere is drawn out and a round greenhouse's roof: written only for a sphere or a circle, and only off their defaults, so that a save of any other form, and of every sphere and circle made before them, is the text it was)
    if matches!(spec.form, Form::Sphere | Form::Circle) && spec.rotunda != crate::rotunda::Rotunda::default() {
        line("rotunda", comma(&spec.rotunda, named));
    }
    // (a Bricks form's bricks, on one line: written only for one, as glass is)
    if spec.form == Form::Bricks {
        line("bricks", crate::bricks::text(&spec.bricks));
    }
    s
}

/// Read a spec from `key = value` lines: the output of [`spec_text`], or a
/// whole report, of which only the `[spec]` section is read. Keys left out
/// keep their defaults, and lines starting with `#` are ignored. A form is
/// held to [`crate::spec::MOST_POINTS`] points, and grass to
/// [`crate::spec::MOST_TOUCHES`] touches, as a tool call over MCP is: a save
/// may be anyone's. Any other form with added points is refused (see
/// [`ReadError::PullsOffGrass`]).
pub fn parse_spec(text: &str) -> Result<Spec, ReadError> {
    let mut spec = Spec::default();
    let mut section = "spec";
    // the line the added points were read from, for a refusal that names it
    let mut pulls_line = 0;
    // (a picture's line and the prompt it was made from, which may come in either order: read once all is read)
    let mut made = String::new();
    let mut picture: Option<(String, usize)> = None;
    // (each face's picture and prompt likewise, by the face's name)
    let mut face_made: Vec<(crate::canvas::faces::Face, String)> = Vec::new();
    let mut face_pictures: Vec<(crate::canvas::faces::Face, String, usize)> = Vec::new();
    let face_named = |value: &str, line: usize| {
        let (name, rest) = value.split_once(' ').unwrap_or((value, ""));
        crate::canvas::faces::Face::named(name).map(|f| (f, rest.to_string())).ok_or(ReadError::Picture { line })
    };
    for (n, raw) in text.lines().enumerate() {
        let line = n + 1;
        let raw = raw.trim();
        if raw.is_empty() || raw.starts_with('#') {
            continue;
        }
        if let Some(name) = raw.strip_prefix('[') {
            section = name.trim_end_matches(']');
            continue;
        }
        if section != "spec" {
            continue;
        }
        let (key, value) = raw.split_once('=').ok_or_else(|| ReadError::NotKeyValue { line, text: raw.to_string() })?;
        let (key, value) = (key.trim(), value.trim());
        let not_a = |setting: &'static str, what: Value, text: &str| ReadError::NotA { line, setting, field: "", what, text: text.trim().to_string() };
        let num = |setting: &'static str, v: &str| parse_number(v).ok_or_else(|| not_a(setting, Value::Number, v));
        let flag = |setting: &'static str, v: &str| v.trim().parse::<bool>().map_err(|_| not_a(setting, Value::Flag, v));
        let whole = |setting: &'static str, v: &str| v.trim().parse::<i64>().map_err(|_| not_a(setting, Value::Whole, v));
        // so many values, or the line is refused naming each
        let exactly = |setting: &'static str, fields: &[&'static str], none: bool| ReadError::WrongCount { line, setting, fields: fields.to_vec(), least: fields.len(), none };
        let numbers = |setting: &'static str, v: &str| v.split(',').map(|x| num(setting, x)).collect::<Result<Vec<f64>, _>>();
        let flags = |setting: &'static str, v: &str| v.split(',').map(|x| flag(setting, x)).collect::<Result<Vec<bool>, _>>();
        let vec3 = |setting: &'static str, v: &str| <[f64; 3]>::try_from(numbers(setting, v)?).map(DVec3::from_array).map_err(|_| exactly(setting, &["x", "y", "z"], false));
        let items = |v: &'_ str| v.split(';').map(str::trim).filter(|i| !i.is_empty()).map(str::to_string).collect::<Vec<_>>();
        match key {
            "form" => {
                let mut words = value.split_whitespace();
                let (word, kind) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
                let unknown = |field: &'static str, word: &str, words: Vec<&'static str>| ReadError::UnknownWord { line, setting: "form", field, word: word.to_string(), words };

                spec.form = match FORMS.into_iter().find(|f| f.facts().word == word) {
                    Some(Form::Arch(_)) => Form::Arch(ARCH_WORDS.iter().find(|w| w.1 == kind).ok_or_else(|| unknown("arch type", kind, ARCH_WORDS.map(|w| w.1).to_vec()))?.0),
                    Some(Form::Spline) if kind == PULLED => Form::Bezier,
                    Some(Form::Spline) if !kind.is_empty() => return Err(unknown("spline mode", kind, vec![PULLED])),
                    Some(form) => form,
                    None => return Err(unknown("form", word, FORMS.map(|f| f.facts().word).to_vec())),
                };
            }
            "points" => spec.points = items(value).iter().map(|p| vec3("points", p)).collect::<Result<_, _>>()?,
            // (a save writes them `; ` apart, as it does points; MCP sends a list, which comes as `,`: either is read, since no number has a comma in it)
            "weights" => spec.weights = value.split([';', ',']).map(str::trim).filter(|w| !w.is_empty()).map(|w| num("weights", w)).collect::<Result<_, _>>()?,
            "radius" => spec.radius = num("radius", value)?,
            "stretch" => spec.stretch = vec3("stretch", value)?,
            "rise" => spec.rise = if value == "natural" { None } else { Some(num("rise", value)?) },
            "thick" => spec.thick = num("thick", value)?,
            "depth" => spec.depth = whole("depth", value)? as i32,
            "fill" => spec.fill = flag("fill", value)?,
            "closed" => spec.closed = flag("closed", value)?,
            "tube" => spec.tube = flag("tube", value)?,
            "protrude" => spec.protrude = flag("protrude", value)?,
            "plane" => spec.plane = whole("plane", value)?.clamp(0, 2) as usize,
            "cut" => {
                spec.cut = if value == "none" {
                    None
                } else {
                    let [lo, hi] = <[f64; 2]>::try_from(numbers("cut", value)?).map_err(|_| exactly("cut", &["low", "high"], true))?;
                    Some((lo, hi))
                }
            }
            "symmetric" => spec.symmetric = flag("symmetric", value)?,
            "turned" => spec.turned = (whole("turned", value)?.rem_euclid(24)) as u8,
            "grid_at" => {
                let at = <[f64; 3]>::try_from(numbers("grid_at", value)?).map_err(|_| exactly("grid_at", &["x", "y", "z"], false))?;
                spec.grid_at = at.map(|v| if v.is_finite() { v.clamp(-10_000.0, 10_000.0) } else { 0.0 });
            }
            "on_grid" => spec.on_grid = whole("on_grid", value)?.clamp(0, 10_000) as u32,
            "group" => spec.group = whole("group", value)?.clamp(0, 10_000) as u32,
            "grid" => {
                let q = <[f64; 4]>::try_from(numbers("grid", value)?).map_err(|_| exactly("grid", &["x", "y", "z", "w"], false))?;
                // A quaternion of length one, whatever was written. One within a
                // millionth of one is kept as it is: a grid's turn read from a
                // game's file is in single precision, a hair off one, and is to be
                // written back to the game as it was read (`brz::foreign`).
                let length = q.iter().map(|v| v * v).sum::<f64>().sqrt();
                spec.grid = if (length - 1.0).abs() < 1e-6 { q } else if length.is_finite() && length > 1e-9 { q.map(|v| v / length) } else { [0.0, 0.0, 0.0, 1.0] };
            }
            "mirror" => spec.mirror = <[bool; 3]>::try_from(flags("mirror", value)?).map_err(|_| exactly("mirror", &["x", "y", "z"], false))?,
            "flip" => spec.flip = <[bool; 3]>::try_from(flags("flip", value)?).map_err(|_| exactly("flip", &["x", "y", "z"], false))?,
            "pulls" => {
                spec.pulls = items(value)
                    .iter()
                    .map(|pull| {
                        let (at, by) = pull.split_once('>').ok_or_else(|| ReadError::NotAPull { line, text: pull.clone() })?;
                        Ok((vec3("pulls", at)?, vec3("pulls", by)?))
                    })
                    .collect::<Result<_, ReadError>>()?;
                pulls_line = line;
            }
            "pull_reach" => spec.pull_reach = num("pull_reach", value)?,
            "blend" => {
                spec.blend = if value == "none" {
                    None
                } else {
                    let reach = num("blend", value)?;
                    if !(0.0..=crate::blend::MAX_BLEND).contains(&reach) {
                        return Err(ReadError::OutOfRange { line, setting: "blend", field: "", text: value.to_string(), low: 0.0, high: crate::blend::MAX_BLEND });
                    }
                    Some(reach)
                }
            }
            "carve" => spec.carve = flag("carve", value)?,
            "hedge" => spec.hedge = flag("hedge", value)?,
            "mosaic" => spec.mosaic = if value == "none" { None } else { Some(fields::read(value, line)?) },
            "tree" => {
                // (which flower a single flower is, the pot a plant is in, a trunk, a group of fungi and what a vine climbs have lines of their own, which may have been read already)
                let crate::tree::Tree { bloom, pot, trunk, climb, .. } = spec.tree;
                spec.tree = crate::tree::Tree { bloom, pot, trunk, climb, ..fields::read(value, line)? };
            }
            "trunk" => spec.tree.trunk = whole("trunk", value)?.clamp(0, 100) as i32,

            "vine" => spec.tree.climb = crate::tree::CLIMBS.iter().find(|c| c.1 == value).map(|c| c.0).ok_or_else(|| ReadError::UnknownWord { line, setting: "vine", field: "climb", word: value.to_string(), words: crate::tree::CLIMBS.map(|c| c.1).to_vec() })?,
            "bloom" => spec.tree.bloom = fields::read(value, line)?,
            "pot" => spec.tree.pot = fields::read(value, line)?,
            "grass" => spec.grass = fields::read(value, line)?,
            "furniture" => spec.furniture = fields::read(value, line)?,
            "maze" => spec.maze = fields::read(value, line)?,
            "pillar" => spec.pillar = fields::read(value, line)?,
            "rotunda" => spec.rotunda = fields::read(value, line)?,
            "legs" => spec.legs = if value == "none" { None } else { Some(fields::read(value, line)?) },
            // (the mesh itself is found by whoever holds the files, by this name: see `mesh::Import`)
            "import" => spec.import = fields::read(value, line)?,
            "bricks" => spec.bricks = std::sync::Arc::new(crate::bricks::read(value).map_err(|why| ReadError::Bricks { line, why })?),
            "stones" => spec.stones = if value == "none" { None } else { Some(fields::read(value, line)?) },
            "glass" => spec.glass = if value == "none" { None } else { Some(fields::read(value, line)?) },
            "canvas" => spec.canvas = if value == "none" { None } else { Some(fields::read(value, line)?) },
            "prompt" => {
                let (seed, text) = value.split_once(' ').unwrap_or((value, ""));
                spec.picture.seed = whole("prompt", seed)?.clamp(0, u32::MAX as i64) as u32;
                spec.picture.prompt = text.chars().take(crate::canvas::picture::MOST_PROMPT).collect();
            }
            "made" => made = value.to_string(),
            "picture" => picture = Some((value.to_string(), line)),
            "face_made" => face_made.push(face_named(value, line)?),
            "face_picture" => {
                let (face, rest) = face_named(value, line)?;
                face_pictures.retain(|f| f.0 != face);
                face_pictures.push((face, rest, line));
            }
            // (a removed setting is named as one: see `super::error::REMOVED`)
            _ => return Err(super::error::REMOVED.iter().position(|r| r.0 == key).map_or_else(|| ReadError::UnknownKey { line, key: key.to_string() }, |removed| ReadError::Removed { line, removed })),
        }
    }
    // (checked once all is read: whether a form may have added points depends on its form and kind, which may come after them)
    if spec.points.len() > crate::spec::MOST_POINTS {
        return Err(ReadError::TooMany { what: "points", found: spec.points.len(), most: crate::spec::MOST_POINTS });
    }
    // Only grass's are read, as the touches of a brush on its ground. They
    // were removed from every other form, which they pulled out of shape,
    // because they gave bad results there; refused whole and not dropped,
    // so that no form opens quietly other than it was saved (and with no
    // reading of old saves, as with every setting that is gone). An empty
    // list is what every save of another form writes.
    if !spec.pulls.is_empty() && !spec.is_grass() {
        return Err(ReadError::PullsOffGrass { line: pulls_line });
    }
    if spec.pulls.len() > crate::spec::MOST_TOUCHES {
        return Err(ReadError::TooMany { what: "touches", found: spec.pulls.len(), most: crate::spec::MOST_TOUCHES });
    }
    if let Some((value, line)) = picture {
        let source = crate::canvas::picture::read_line(&value, &made).ok_or(ReadError::Picture { line })?;
        spec.picture.source = Some(std::sync::Arc::new(source));
    }
    for (face, value, line) in face_pictures {
        let made = face_made.iter().rev().find(|m| m.0 == face).map_or("", |m| m.1.as_str());
        let source = crate::canvas::picture::read_line(&value, made).ok_or(ReadError::Picture { line })?;
        spec.face_pictures.push((face, crate::canvas::picture::Picture { source: Some(std::sync::Arc::new(source)), ..Default::default() }));
    }
    // (a landscape saved as a strip, or reaching past its dots, opens as the area it covered)
    crate::spec::landscape_area(&mut spec);
    Ok(spec)
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::curves::ArchType;

    fn at(x: f64, y: f64, z: f64) -> DVec3 {
        DVec3::new(x + 0.5, y + 0.5, z + 0.5)
    }

    #[test]
    fn a_mosaic_is_read_in_every_form_mcp_sends() {
        let read = |values: &str| parse_spec(&format!("[spec]
form = circle
points = 0.5,0.5,0.5
mosaic = {values}
")).map(|spec| spec.mosaic);
        // five values: mortar, the half-brick bond, level, all alike, and bricks of many lengths whose joints never line up (Horizontal Stagger) in level courses
        let short = read("bricks,2,1,0,7").unwrap().unwrap();
        assert_eq!((crate::pattern::STYLES[short.style].name, short.size, short.bevel, short.seed, short.mortar, short.stagger, short.upright, short.uneven), ("bricks", 2, true, 7, true, 50, false, [0, 0]));
        assert!(short.horizontal_stagger && !short.vertical_stagger);
        // thirteen: the two staggers last
        let all = read("bricks,2,1,0,7,1,30,0,0,0,0,0,1").unwrap().unwrap();
        assert_eq!((all.stagger, all.horizontal_stagger, all.vertical_stagger), (30, false, true));
        // ten
        let ten = read("bricks,3,1,0,7,0,50,1,40,30").unwrap().unwrap();
        assert_eq!((ten.bevel, ten.mortar, ten.stagger, ten.upright, ten.uneven), (true, false, 50, true, [40, 30]));
        // only bricks are bevelled, whatever a file says
        assert!(!read("cobblestone,2,1,0,7").unwrap().unwrap().bevel);
        // planks are grooved by the third value, as bricks are bevelled, and cobblestone's and bricks' mortar sunk by the eleventh, and are written and read back as them
        assert!(read("cobblestone,2,0,0,7,1,50,0,60,60,1").unwrap().unwrap().sunk && read("planks,2,1,0,7").unwrap().unwrap().bevel);
        assert!(!read("cobblestone,2,1,0,7,1,50,0,60,60,0").unwrap().unwrap().sunk && !read("rug,2,1,0,7,1,50,0,0,0,1").unwrap().unwrap().bevel && !read("planks,2,0,0,7,1,50,0,0,0,1").unwrap().unwrap().sunk);
        // bricks' sunk mortar takes the place of a bevel
        let sunk = read("bricks,2,1,0,7,1,50,0,0,0,1").unwrap().unwrap();
        assert!(sunk.sunk && !sunk.bevel);
        for (style, bevel, sunk) in [("planks", true, false), ("cobblestone", false, true), ("bricks", true, false), ("bricks", false, true)] {
            let depth = crate::pattern::Mosaic { style: crate::pattern::STYLES.iter().position(|s| s.name == style).unwrap(), bevel, sunk, ..ten };
            assert_eq!(parse_spec(&spec_text(&Spec { mosaic: Some(depth), ..Spec::default() })).unwrap().mosaic, Some(depth), "{style}");
        }
        assert_eq!(read("none").unwrap(), None);
        // what is written is read back the same
        let text = spec_text(&Spec { mosaic: Some(ten), ..Spec::default() });
        assert_eq!(parse_spec(&text).unwrap().mosaic, Some(ten));
        // between five values and thirteen, any number is the first so many of the thirteen, as every comma setting's are
        let eight = read("bricks,2,0,0,7,0,50,1").unwrap().unwrap();
        assert_eq!((eight.mortar, eight.stagger, eight.upright, eight.uneven), (false, 50, true, [0, 0]));
        // and what is no mosaic is refused, the styles of earlier versions with it: masonry, slabs and a snowflake
        for wrong in ["bricks,2,0,0", "bricks,2,0,0,7,1,50,0,1,2,3,1,0,4", "tartan,2,0,0,7", "bricks,2,x,0,7", "masonry,2,1,0,7", "slabs,2,2,0,7", "snowflake,2,1,0,7"] {
            assert!(read(wrong).is_err(), "{wrong} was read");
        }
    }

    #[test]
    fn a_spec_survives_being_written_and_read() {
        let specs = [
            Spec::default(),
            Spec {
                form: Form::Arch(ArchType::Catenary),
                points: vec![at(-8.0, 0.0, 0.0), at(8.0, 0.0, 2.5)],
                weights: vec![1.0, 2.5],
                rise: Some(6.5),
                stretch: DVec3::new(1.0, 0.5, 2.0),
                cut: Some((-0.5, f64::INFINITY)),
                fill: true,
                closed: true,
                tube: true,
                protrude: true,
                plane: 0,
                flip: [true, false, true],
                symmetric: true,
                mirror: [false, true, false],
                turned: 7,
                grid: [0.0, 0.6, 0.0, 0.8],
                grid_at: [3.0, -1.5, 20.0],
                on_grid: 2,
                group: 3,
                pulls: Vec::new(),
                pull_reach: 6.5,
                thick: 3.5,
                depth: 7,
                radius: 12.5,
                max_ext: crate::bricks::MOST,
            reach: crate::spec::REACH,
                stones: Some(crate::pattern::Stones { size: 6.5, gap: 1.5, uneven: 0.25, seed: 99 }),
                mosaic: Some(crate::pattern::Mosaic { style: 1, size: 3, bevel: false, border: 2, seed: 41, mortar: true, sunk: false, stagger: 50, upright: false, horizontal_stagger: false, vertical_stagger: false, uneven: [0; 2] }),
                glass: Some(crate::glass::Glass { width: 23, height: 11, post: 3, rail: 1, corners: 5, frame: crate::glass::Bars::Poles, floor: true, kind: crate::glass::Kind::Stained, subject: crate::glass::Subject::Grisaille, piece: 9, lead: 2, colours: 5, border: 4, seed: 77, pattern: crate::glass::Pattern::Striped, direction: crate::glass::Direction::Diagonal, window: crate::glass::Window::Rose, lower_arches: 25, transparency: 7 }),
                canvas: Some(crate::canvas::Canvas { detail: 7, transparency: 3, per_face: true, style: crate::canvas::Style::Geometrize, shapes: crate::canvas::Shapes::Circles, block: 6 }),
                picture: crate::canvas::picture::Picture { prompt: "a peacock, its tail spread".into(), seed: 41, source: Some(std::sync::Arc::new(crate::canvas::picture::Source::new(vec![137, 80, 78, 71, 1, 2, 3], Default::default(), [40, 60], [56, 84], Some(("a peacock".into(), 40))))) },
                // (a face's picture made from a prompt, and one from a file, kept for a face the form may not have now)
                face_pictures: vec![
                    (crate::canvas::faces::Face::Left, crate::canvas::picture::Picture { source: Some(std::sync::Arc::new(crate::canvas::picture::Source::new(vec![137, 80, 78, 71, 9], Default::default(), [24, 30], [24, 30], Some(("a lily pond".into(), 7))))), ..Default::default() }),
                    (crate::canvas::faces::Face::Top, crate::canvas::picture::Picture { source: Some(std::sync::Arc::new(crate::canvas::picture::Source::new(vec![137, 80, 78, 71, 4, 4], Default::default(), [12, 12], [16, 12], None))), ..Default::default() }),
                ],
                blend: Some(2.5),
                carve: true,
                hedge: true,
                tree: crate::tree::Tree { kind: crate::tree::Kind::Palm, seed: 12345678901234567890, fullness: 35, count: 23, bend: 80, extras: true, girth: 165, baubles: 70, tinsel: true, hang: 55, lights: 2, shine: false, bloom: crate::tree::Bloom { flower: crate::tree::Flower::Gerbera, tilt: 35, turn: 250, stem: true, fallen: true }, pot: crate::tree::Pot { shape: 2, plant: 7, height: 3, lattice: 1, slats: 6, climber: 2, cover: 70 }, trunk: 0, climb: crate::tree::Climb::Wall, ivy: true, growth: 83, stems: 3 },
                grass: crate::grass::Grass { seed: 31, water: 6, cliffs: 2, raised: true, reeds: 7, frozen: true, passable: false, foliage: 44, landscape: 5, facing: 135, edge: false, slope: 30, rough: 70, river: 160, pond: 260, soft: false, climate: crate::grass::land::Climate::Tropical, bushes: 20, flowers: 0, fungi: 90, island: true, protrude: 120, depth: 50, curvy: 0, shore: 10, river_depth: 12, pond_depth: 30, coverage: 65, cover: 80, separation: 70, tips: 5, area: 160, fall: 70, relief: 150, tree_height: [45, 160], trunk: [80, 140], lean: [20, 90], ivy: [30, 70], vines: [40, 60] },
                furniture: crate::furniture::Furniture { kind: crate::furniture::Kind::Bookcase, seed: 9, board: 1, shelves: 0, spacing: 8, bay: 0, plinth: 0, back: true, moulding: false, books: 100, ..crate::furniture::Furniture::of(crate::furniture::Kind::Bookcase) },
                maze: crate::maze::Maze { kind: crate::maze::Kind::Grid, rings: 11, divisions: 9, grow: 3, seed: 9876543210987654321, entrance: 200, floor: 2, solution: true, hedge: true, path: false },
                import: crate::mesh::Import { name: "0123456789abcdef.glb".into(), mesh: None, up: crate::mesh::Up::X, fitter: crate::mesh::Fitter::Blocks, loose: 9, colours: 21, smooth: 14 },
                pillar: crate::pillar::Pillar::default(),
                rotunda: crate::rotunda::Rotunda::default(),
                legs: Some(crate::spec::Legs { ground: -3.5, impost: true, plinth: 4, column: Some(crate::pillar::Order::Ionic) }),
                bricks: Default::default(),
                // (not saved: a setting of the computer, not of the form; see the test below)
                most_cells: crate::spec::USUAL_MOST_CELLS,
            },
            // a pillar, every setting off its default
            Spec { form: Form::Pillar, points: vec![at(0.5, 0.5, 0.0)], radius: 12.0, rise: Some(200.0), pillar: crate::pillar::Pillar { order: crate::pillar::Order::Corinthian, square: true, fluted: false, base: true, composite: true, pedestal: true, entablature: true, shafts: 8, count: 4, spacing: 1.75 }, ..Spec::default() },
            // a sphere vaulted and a circle with a cone for a roof, the rotunda's settings off their defaults
            Spec { form: Form::Sphere, points: vec![at(0.5, 0.5, 0.5)], stretch: glam::DVec3::new(2.0, 1.0, 1.5), cut: Some((0.0, f64::INFINITY)), rotunda: crate::rotunda::Rotunda { elongate: crate::rotunda::Elongate::Vault, roof: crate::rotunda::Roof::Flat }, ..Spec::default() },
            Spec { form: Form::Circle, points: vec![at(0.5, 0.5, 0.5)], fill: true, depth: 9, glass: Some(crate::glass::Glass::DEFAULT), rotunda: crate::rotunda::Rotunda { roof: crate::rotunda::Roof::Cone, ..crate::rotunda::Rotunda::default() }, ..Spec::default() },
            // a Bricks form, its bricks on one line
            Spec { form: Form::Bricks, points: vec![at(0.5, 0.5, 0.5)], bricks: std::sync::Arc::new(vec![crate::bricks::Brick::new(1, [2, -3, 0], [10, 20, 30, 128]), crate::bricks::Brick { orientation: 3, ..crate::bricks::Brick::new(9, [0, 0, 4], [255; 4]) }]), ..Spec::default() },
            Spec { form: Form::Imported, points: vec![at(0.5, 0.5, 20.0)], radius: 20.0, fill: true, import: crate::mesh::Import { name: "fedcba9876543210.ply".into(), mesh: None, up: crate::mesh::Up::Z, fitter: crate::mesh::Fitter::Smoothed, loose: 0, colours: 0, smooth: 0 }, ..Spec::default() },
            // a lawn, the one form with added points: the touches of its brush, sharp, flattening and lowering
            Spec { form: Form::Landscape, points: vec![at(-20.0, -20.0, 0.0), at(20.0, -20.0, 0.0), at(20.0, 20.0, 0.0), at(-20.0, 20.0, 0.0)], radius: 0.0, closed: true, protrude: true, rise: Some(8.0), grass: crate::grass::Grass { raised: true, cliffs: 3, facing: 0, ..Default::default() }, pulls: vec![(at(1.0, 2.0, 0.0), DVec3::new(14.0, 32.0, 6.5)), (at(-5.0, 3.0, 0.0), DVec3::new(9.0, 16.0, 2.0)), (at(8.0, -4.0, 0.0), DVec3::new(12.0, 0.0, -4.5))], pull_reach: 6.5, ..Spec::default() },
            Spec { form: Form::Tree, points: vec![at(3.0, -4.0, 0.0)], radius: 30.0, rise: Some(90.0), tree: crate::tree::Tree { kind: crate::tree::Kind::Oak, seed: 7, fullness: 100, count: 2, bend: 0, extras: false, girth: 50, baubles: 0, tinsel: false, hang: 80, lights: 0, shine: true, bloom: Default::default(), pot: Default::default(), trunk: 0, climb: Default::default(), ivy: false, growth: 50, stems: 1 }, ..Spec::default() },
            Spec { form: Form::Tree, points: vec![at(0.0, 0.0, 0.0)], radius: 20.0, rise: Some(24.0), tree: crate::tree::Tree { seed: 4, fullness: 80, bend: 15, extras: true, bloom: crate::tree::Bloom { flower: crate::tree::Flower::WaterLily, tilt: 90, turn: 359, stem: false, fallen: true }, ..crate::tree::Tree::of(crate::tree::Kind::Flower) }, ..Spec::default() },
            Spec { form: Form::Furniture, points: vec![at(0.0, 2.0, 30.0)], radius: 30.0, stretch: DVec3::new(0.6, 0.15, 1.0), furniture: crate::furniture::Furniture { kind: crate::furniture::Kind::Bookcase, seed: 12345678901234567890, board: 3, shelves: 4, spacing: 17, bay: 40, plinth: 5, back: false, moulding: true, books: 35, ..crate::furniture::Furniture::of(crate::furniture::Kind::Bookcase) }, ..Spec::default() },
            Spec { form: Form::Furniture, points: vec![at(1.0, 2.0, 11.5)], radius: 5.5, stretch: DVec3::new(1.0, 1.0, 2.0), furniture: crate::furniture::Furniture { kind: crate::furniture::Kind::Chair, seed: 77, books: 40, count: 3, choice: 2, second: 1, extra: true, shine: false, ..crate::furniture::Furniture::of(crate::furniture::Kind::Chair) }, ..Spec::default() },
            // a plant in a pot, a bare one, and a trellis
            Spec { form: Form::Tree, points: vec![at(1.0, 2.0, 0.0)], radius: 13.0, rise: Some(46.0), tube: true, tree: crate::tree::Tree { seed: 31, pot: crate::tree::Pot { shape: 4, plant: crate::tree::BARE, height: 5, ..Default::default() }, ..crate::tree::Tree::of(crate::tree::Kind::Potted) }, ..Spec::default() },
            Spec { form: Form::Tree, points: vec![at(1.0, 2.0, 0.0)], radius: 5.0, stretch: DVec3::new(3.6, 1.0, 1.0), rise: Some(56.0), tree: crate::tree::Tree { seed: 32, pot: crate::tree::Pot { lattice: 2, slats: 4, climber: 3, cover: 80, ..Default::default() }, ..crate::tree::Tree::of(crate::tree::Kind::Trellis) }, ..Spec::default() },
            // sizes past 1000, the span a form was held to until 2026-11-18 (`spec::MAX_SPAN`): an oak 2000 tall with its trunk at a tenth, the least, and a spline 20,000 long
            Spec { form: Form::Tree, points: vec![at(1.5, 2.5, 0.0)], radius: 1130.0, rise: Some(2000.0), tree: crate::tree::Tree { seed: 4, girth: crate::tree::GIRTH.0, ..crate::tree::Tree::of(crate::tree::Kind::Oak) }, ..Spec::default() },
            Spec { form: Form::Spline, points: vec![at(-10000.0, 0.5, 0.5), at(0.5, 3000.5, 0.5), at(10000.0, 0.5, 2500.0)], thick: 1500.0, ..Spec::default() },
        ];
        // a short line, as MCP sends one: what is left out is as the kind starts out, and what is out of range is brought within it
        assert_eq!(parse_spec("form = tree
tree = oak,7,100,2,0,0").unwrap().tree.girth, 100);
        assert_eq!(parse_spec("form = tree
tree = oak,7,100,2,0,0,900").unwrap().tree.girth, 200);
        // (a tenth is the least, since 2026-11-18; it was half)
        assert_eq!(parse_spec("form = tree
tree = oak,7,100,2,0,0,10").unwrap().tree.girth, 10);
        assert_eq!(parse_spec("form = tree
tree = oak,7,100,2,0,0,3").unwrap().tree.girth, 10);
        // each number is held to its own range once, by `Tree::clamped`: a stand of reeds may be 120 strong, which a reader that held every count to 100 first did not allow
        assert_eq!(parse_spec("tree = reeds,1,60,110").unwrap().tree.count, 110);
        assert_eq!(parse_spec("tree = reeds,1,60,99999999999").unwrap().tree.count, crate::tree::Tree::count_range(crate::tree::Kind::Reeds).1);
        // a pine's one tick is its star, and its decorations are the values after it, none of them on unless given
        let ticked = parse_spec("form = tree
tree = pine,1,60,15,50,1").unwrap().tree;
        assert_eq!((ticked.extras, ticked.baubles, ticked.tinsel, ticked.lights, ticked.shine), (true, 0, false, 0, true));
        let dressed = parse_spec("form = tree
tree = pine,1,60,15,50,1,100,50,1,1").unwrap().tree;
        assert_eq!((dressed.extras, dressed.baubles, dressed.tinsel, dressed.lights), (true, 50, true, 1));
        // a key left out keeps its default, and a blend out of range is refused
        assert_eq!(parse_spec("form = sphere").unwrap().blend, None);
        assert_eq!(parse_spec("blend = 0").unwrap().blend, Some(0.0));
        assert!(["blend = 7", "blend = -1", "blend = inf", "blend = nan", "blend = round"].iter().all(|line| parse_spec(line).is_err()));
        // with no line a form has no mesh; a name that is not a mesh's own name is refused, a path most of all
        assert_eq!(parse_spec("form = sphere").unwrap().import, Spec::default().import);
        assert_eq!(parse_spec("form = imported").unwrap().import.name, "");
        assert!(["import = ../../x.glb", "import = C:\\x.glb", "import = model.glb", "import = 0123456789abcdef.glb,q"].iter().all(|line| parse_spec(line).is_err()));
        assert!(!parse_spec("blend = 2").unwrap().carve && parse_spec("carve = true").unwrap().carve && parse_spec("carve = 1").is_err());
        let short = parse_spec("form = furniture
furniture = bookcase,7,3,4,17,40,5,0,1,35").unwrap().furniture;
        assert_eq!(short, crate::furniture::Furniture { seed: 7, board: 3, shelves: 4, spacing: 17, bay: 40, plinth: 5, back: false, moulding: true, books: 35, ..crate::furniture::Furniture::of(crate::furniture::Kind::Bookcase) });
        // a bench line stopping before the cushion width and bevel, as MCP may send one, has the usual width and flat cushions; one with them has its own
        let before = parse_spec("form = furniture
furniture = bench,1,2,0,11,34,3,1,1,85,0,0,2,1,1").unwrap().furniture;
        assert_eq!((before.span, before.bevel, before.second, before.extra), (crate::furniture::USUAL_SPAN, false, 2, true));
        let after = parse_spec("form = furniture
furniture = bench,1,2,0,11,34,3,1,1,85,0,0,2,1,1,12,1").unwrap().furniture;
        assert_eq!((after.span, after.bevel), (12, true));
        // (a width out of range is brought into it)
        assert_eq!(parse_spec("furniture = bench,1,2,0,11,34,3,1,1,85,0,0,2,1,1,1,0").unwrap().furniture.span, crate::furniture::LEAST_SPAN);
        assert!(parse_spec("furniture = chair,1,2,0,11,34,3,1,1,85,modern").is_err() && parse_spec("furniture = chair,1,2,0,11,34,3,1,1,85,1,2,3,1,1,9,1,9").is_err() && parse_spec("furniture = stool").is_err());
        assert!(!parse_spec("form = arch round").unwrap().hedge && parse_spec("hedge = true").unwrap().hedge && parse_spec("hedge = 1").is_err());
        // the words of earlier versions are no form: a torus (a circle built as a tube), a plant (a tree), an arch with no type
        for old in ["form = torus", "form = plant", "form = arch", "form = tree\ntree = rose"] {
            assert!(parse_spec(old).is_err(), "{old} was read");
        }
        for spec in specs {
            assert_eq!(parse_spec(&spec_text(&spec)).unwrap(), spec);
        }
        // every form by its save word, which is one of its facts (see `spec::FormFacts`), each word its own
        for form in crate::spec::FORMS {
            assert_eq!(parse_spec(&spec_text(&Spec { form, ..Spec::default() })).unwrap().form, form);
            assert_eq!(crate::spec::FORMS.iter().filter(|f| f.facts().word == form.facts().word).count(), 1, "{form:?}");
        }
        for form in crate::curves::ARCH_TYPES {
            assert_eq!(parse_spec(&spec_text(&Spec { form: Form::Arch(form), ..Spec::default() })).unwrap().form, Form::Arch(form));
        }
        // and the spline's Bézier mode, which is a spline in a save
        assert!(spec_text(&Spec { form: Form::Bezier, ..Spec::default() }).starts_with("form = spline pulled\n"));
        assert_eq!(parse_spec("form = spline pulled").unwrap().form, Form::Bezier);
        assert_eq!(parse_spec("form = spline").unwrap().form, Form::Spline);
    }

    /// A form, an arch type or a spline mode that is not one is refused,
    /// naming those there are, and not read as something else.
    #[test]
    fn a_form_that_is_not_one_is_refused() {
        assert!(matches!(parse_spec("form = bezier\npoints = 0,0,0; 4,0,8; 8,0,0").unwrap_err(), ReadError::UnknownWord { line: 1, setting: "form", .. }));
        assert!(parse_spec("form = arch parabolic").unwrap_err().to_string().contains("`conic`"));
        assert!(parse_spec("form = spline through").unwrap_err().to_string().contains("`pulled`"));
    }

    /// Each way of failing is its own variant, which a caller can tell
    /// apart without reading prose, and its message names the line, the
    /// setting and what it may be, from the same lists the reader reads by.
    #[test]
    fn each_failure_to_read_says_where_and_what_it_may_be() {
        let fails = |text: &str| parse_spec(text).unwrap_err();
        assert_eq!(fails("radius 3"), ReadError::NotKeyValue { line: 1, text: "radius 3".into() });
        assert_eq!(fails("form = sphere\ncolour = red"), ReadError::UnknownKey { line: 2, key: "colour".into() });
        let teapot = fails("form = teapot");
        assert!(matches!(&teapot, ReadError::UnknownWord { setting: "form", field: "form", words, .. } if words.contains(&"tree") && words.contains(&"arch")));
        assert!(teapot.to_string().starts_with("line 1: unknown form `teapot`: it is one of `arc`, "), "{teapot}");
        assert!(fails("form = arch gothic").to_string().contains("unknown arch type in `form` `gothic`: it is one of `round`, `pointed`"));
        // a kind's words are the kinds the tree knows, all of them
        let baobab = fails("tree = baobab");
        assert!(matches!(&baobab, ReadError::UnknownWord { setting: "tree", field: "kind", words, .. } if words.len() == crate::tree::KINDS.len()), "{baobab}");
        assert_eq!(fails("radius = wide"), ReadError::NotA { line: 1, setting: "radius", field: "", what: Value::Number, text: "wide".into() });
        assert_eq!(fails("tree = oak,x"), ReadError::NotA { line: 1, setting: "tree", field: "seed", what: Value::Seed, text: "x".into() });
        assert!(fails("tree = oak,1,lush").to_string() == "line 1: tree, its fullness is `lush`, which is not a whole number");
        // too many values: the message names them all, from the list the reader reads by
        assert_eq!(fails("maze = grid,1,2,3,4,5,6,7,8,9,10").to_string(), "line 1: maze: expected `kind,rings,divisions,grow,seed,entrance,floor,solution,hedge,path`, or the first few of them");
        assert_eq!(fails("mosaic = bricks,2").to_string(), "line 1: mosaic: expected `style,size,bevel,border,seed,mortar,stagger,upright,uneven_along,uneven_across,sunk,horizontal_stagger,vertical_stagger`, or the first 5 or more of them, or `none`");
        assert!(matches!(fails("points = 1,2"), ReadError::WrongCount { setting: "points", least: 3, .. }));
        assert!(matches!(fails("pulls = 1,2,3 to 4,5,6"), ReadError::NotAPull { line: 1, .. }));
        assert!(matches!(fails("blend = 7"), ReadError::OutOfRange { setting: "blend", .. }) && matches!(fails("stones = inf,1,0,1"), ReadError::OutOfRange { setting: "stones", field: "size", .. }));
        assert!(fails("import = ../x.glb").to_string().starts_with("line 1: import: "));
        // and a caller that keeps a message has the whole of it
        assert_eq!(String::from(fails("form = teapot")), teapot.to_string());
    }

    /// Every setting as a version-3 save writes it, read into a literal
    /// `Spec` and written back to the same text. A round trip alone would
    /// not notice two values swapped in both the writer and the reader:
    /// this pins each value to its place. Every number here differs from
    /// its neighbours, so a value read into the wrong place shows.
    #[test]
    fn every_setting_is_read_from_its_place_in_a_version_3_line() {
        let text = "form = arch catenary
points = -7.5,0.5,0.5; 8.5,0.5,3
weights = 1; 2.5
radius = 12.5
stretch = 1,0.5,2
rise = 6.5
thick = 3.5
depth = 7
fill = true
closed = true
tube = true
protrude = true
plane = 0
cut = -0.5,inf
flip = true,false,true
symmetric = true
mirror = false,true,false
turned = 7
grid = 0,0.6,0,0.8
grid_at = 3,-1.5,20
on_grid = 2
group = 3
pulls =\x20
pull_reach = 6.5
blend = 2.5
carve = true
hedge = true
mosaic = bricks,3,1,2,41,0,50,1,40,30,0,0,1
tree = palm,12345678901234567890,35,23,80,1,165,70,1,2,0,55,1,37,4
bloom = gerbera,35,250,1,0
pot = 3,-1,4,2,5,4,45
grass = 31,6,2,1,7,1,0,44,5,135,0,80,65,220,75,0,desert,30,70,10,1,85,30,60,5,9,20,45,55,20,9,60,12,80,25,200,70,120,0,100,5,95,35,80
furniture = chair,77,3,4,17,40,5,1,0,35,6,2,1,1,0,20,1
maze = grid,11,9,3,9876543210987654321,200,2,1,0,0
import = 0123456789abcdef.glb,x,blocks,9,21,14
stones = 6.5,1.5,0.25,99
";
        use crate::{furniture, maze, mesh, pattern, tree};
        let spec = Spec {
            form: Form::Arch(ArchType::Catenary),
            points: vec![DVec3::new(-7.5, 0.5, 0.5), DVec3::new(8.5, 0.5, 3.0)],
            weights: vec![1.0, 2.5],
            radius: 12.5,
            stretch: DVec3::new(1.0, 0.5, 2.0),
            rise: Some(6.5),
            thick: 3.5,
            depth: 7,
            fill: true,
            closed: true,
            tube: true,
            protrude: true,
            plane: 0,
            cut: Some((-0.5, f64::INFINITY)),
            flip: [true, false, true],
            symmetric: true,
            mirror: [false, true, false],
            turned: 7,
            grid: [0.0, 0.6, 0.0, 0.8],
            grid_at: [3.0, -1.5, 20.0],
            on_grid: 2,
            group: 3,
            pulls: Vec::new(),
            pull_reach: 6.5,
            max_ext: crate::bricks::MOST,
            reach: crate::spec::REACH,
            blend: Some(2.5),
            carve: true,
            hedge: true,
            mosaic: Some(pattern::Mosaic { style: pattern::STYLES.iter().position(|s| s.name == "bricks").unwrap(), size: 3, bevel: true, border: 2, seed: 41, mortar: false, sunk: false, stagger: 50, upright: true, horizontal_stagger: false, vertical_stagger: true, uneven: [40, 30] }),
            tree: tree::Tree { kind: tree::Kind::Palm, seed: 12345678901234567890, fullness: 35, count: 23, bend: 80, extras: true, girth: 165, baubles: 70, tinsel: true, lights: 2, shine: false, hang: 55, bloom: tree::Bloom { flower: tree::Flower::Gerbera, tilt: 35, turn: 250, stem: true, fallen: false }, pot: tree::Pot { shape: 3, plant: -1, height: 4, lattice: 2, slats: 5, climber: 4, cover: 45 }, trunk: 0, climb: tree::Climb::Wall, ivy: true, growth: 37, stems: 4 },
            grass: crate::grass::Grass { seed: 31, water: 6, cliffs: 2, raised: true, reeds: 7, frozen: true, passable: false, foliage: 44, landscape: 5, facing: 135, edge: false, slope: 80, rough: 65, river: 220, pond: 75, soft: false, climate: crate::grass::land::Climate::Desert, bushes: 30, flowers: 70, fungi: 10, island: true, protrude: 85, depth: 30, curvy: 60, shore: 5, river_depth: 9, pond_depth: 20, coverage: 45, cover: 55, separation: 20, tips: 9, area: 60, fall: 12, relief: 80, tree_height: [25, 200], trunk: [70, 120], lean: [0, 100], ivy: [5, 95], vines: [35, 80] },
            furniture: furniture::Furniture { kind: furniture::Kind::Chair, seed: 77, board: 3, shelves: 4, spacing: 17, bay: 40, plinth: 5, back: true, moulding: false, books: 35, count: 6, choice: 2, second: 1, extra: true, shine: false, span: 20, bevel: true },
            maze: maze::Maze { kind: maze::Kind::Grid, rings: 11, divisions: 9, grow: 3, seed: 9876543210987654321, entrance: 200, floor: 2, solution: true, hedge: false, path: false },
            import: mesh::Import { name: "0123456789abcdef.glb".into(), mesh: None, up: mesh::Up::X, fitter: mesh::Fitter::Blocks, loose: 9, colours: 21, smooth: 14 },
            stones: Some(pattern::Stones { size: 6.5, gap: 1.5, uneven: 0.25, seed: 99 }),
            // (a version-2 save has no glass, and a form with none writes no line for it)
            glass: None,
            canvas: None,
            // (nor a picture or a prompt, but where there is one)
            picture: Default::default(),
            face_pictures: Vec::new(),
            // (nor bricks, but for a Bricks form)
            bricks: Default::default(),
            // (and no limit of cells, which is the computer's: see `Spec::most_cells`)
            most_cells: crate::spec::USUAL_MOST_CELLS,
            // (nor a pillar's settings, but for a pillar, nor legs, nor a rotunda's but for a sphere or a circle off its default)
            pillar: crate::pillar::Pillar::default(),
            rotunda: crate::rotunda::Rotunda::default(),
            legs: None,
        };
        assert_eq!(parse_spec(text).unwrap(), spec);
        assert_eq!(spec_text(&spec), text);
        // a form saved with a setting since removed is refused, the setting named as gone
        for (key, label, _) in super::super::error::REMOVED {
            let refused = parse_spec(&format!("{text}{key} = 40\n")).unwrap_err();
            assert!(matches!(refused, ReadError::Removed { .. }), "{key}: {refused:?}");
            let said = refused.to_string();
            assert!(said.contains(&format!("`{key}` is the {label} setting, which no longer exists")), "{said}");
        }
        // A lawn's touches, from their own place: an arch has none, since
        // only grass takes added points. Each is where it touched, `>`,
        // then its range, what it does and its amount.
        let lawn = parse_spec("form = landscape\npulls = 1,2.5,-3 > 20,32,-4; 0.5,0.5,0.5 > 9,16,2").unwrap();
        assert_eq!(lawn.pulls, vec![(DVec3::new(1.0, 2.5, -3.0), DVec3::new(20.0, 32.0, -4.0)), (DVec3::new(0.5, 0.5, 0.5), DVec3::new(9.0, 16.0, 2.0))]);
        assert!(spec_text(&lawn).contains("\npulls = 1,2.5,-3 > 20,32,-4; 0.5,0.5,0.5 > 9,16,2\n"));
        // the eleventh value of a mosaic is the sunk mortar of cobblestone and bricks
        let cobbled = parse_spec("mosaic = cobblestone,2,0,0,7,1,50,0,60,50,1").unwrap().mosaic.unwrap();
        assert!(cobbled.sunk && !cobbled.bevel && cobbled.uneven == [60, 50] && cobbled.stagger == 50 && cobbled.mortar);
        // (and the two staggers after it, which were left out and are as MCP documents them: Horizontal on, Vertical off)
        assert!(spec_text(&Spec { mosaic: Some(cobbled), ..Spec::default() }).contains("mosaic = cobblestone,2,0,0,7,1,50,0,60,50,1,1,0\n"));
    }

    /// A save may be anyone's: one opened from a file is held to the counts
    /// a tool call over MCP is, of points and of grass's touches of a
    /// brush, whichever order its lines come in. Any other form with added
    /// points is refused: only grass has them now.
    #[test]
    fn a_save_of_too_many_points_or_pulls_is_refused() {
        let points = |n: usize| (0..n).map(|i| format!("{i}.5,0.5,0.5")).collect::<Vec<_>>().join("; ");
        let pulls = |n: usize| (0..n).map(|i| format!("{i}.5,0.5,0.5 > 0,0,1")).collect::<Vec<_>>().join("; ");
        let most = crate::spec::MOST_POINTS;
        assert_eq!(parse_spec(&format!("form = spline\npoints = {}", points(most))).unwrap().points.len(), most);
        let refused = parse_spec(&format!("form = spline\npoints = {}", points(most + 1))).unwrap_err().to_string();
        assert!(refused.contains(&format!("at most {most} points")), "{refused}");
        let pulled = |form: &str, n: usize| parse_spec(&format!("pulls = {}\n{form}", pulls(n)));
        // (the lawn's form after its pulls: the limit is the lawn's all the same)
        assert!(pulled("form = landscape", crate::spec::MOST_TOUCHES).is_ok() && pulled("form = landscape", crate::spec::MOST_TOUCHES + 1).is_err());
        // and grass is no plant: it is the Landscape form
        assert!(parse_spec("form = tree\ntree = grass").is_err());
        // one added point on any other form is refused, naming its line; none at all is what every other form's save has
        for form in ["form = spline", "form = sphere", "form = circle", "form = arch round", "form = cube", "form = revolve", "form = tree\ntree = hedge", "form = tree\ntree = reeds", "form = tree"] {
            assert_eq!(pulled(form, 1), Err(ReadError::PullsOffGrass { line: 1 }), "{form}");
            assert_eq!(pulled(form, 0).map(|spec| spec.pulls.len()), Ok(0), "{form}");
        }
        assert_eq!(pulled("form = sphere", 1).unwrap_err().to_string(), "line 1: pulls: only a landscape takes added points, as the touches of its brush; no other form has them any more");
    }

}
