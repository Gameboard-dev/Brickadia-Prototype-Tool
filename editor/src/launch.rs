//! What the program is asked to do when it starts: the words after its name.
//!
//! `brickloft 5` opens on the sixth form in the menu, and `--claude` opens
//! it already listening for Claude (see `mcp`), for a script that starts
//! the editor and Claude together. Without it the listener is off until the
//! box in the panel is ticked.
//!
//! `--hidden` is for an agent that runs the editor to test it (the user,
//! 2026-11-18: "every time an agent opened the application, it opened for me
//! as well"). The editor runs whole, with no window on the screen and
//! nothing in the taskbar, draws each frame into a picture of `--size`, and
//! is reached through its MCP port alone, which it prints on its standard
//! output. A hidden editor listens on a free port of its own unless `--port`
//! or `BRICKLOFT_MCP_PORT` names one: an agent's editor on 7878 would take
//! the user's port, or be refused it, and the user's clicks once reached an
//! agent's session that way.
//!
//! A word the program does not know is refused, and the program stops with
//! what it takes, rather than the word being passed over: a mistyped
//! `--hiden` would otherwise open a window on the user's screen.

use crate::state::Menu;

/// The port the editor listens on for Claude unless it is told another.
/// Fixed, so that the address the player gives Claude once goes on working.
pub const PORT: u16 = 7878;

/// The size a hidden editor draws at unless `--size` says otherwise: a
/// laptop's screen, wide enough for the panel and a view beside it.
pub const HIDDEN_SIZE: [u32; 2] = [1280, 800];

/// The least and most a side of `--size` may be, in pixels. The least is
/// the narrowest picture `take_screenshot` gives; the most is within the
/// largest texture every OpenGL 3.3 driver offers (the standard asks for at
/// least 1024, and desktop drivers give 16384).
/// https://registry.khronos.org/OpenGL-Refpages/gl4/html/glGet.xhtml (GL_MAX_TEXTURE_SIZE)
const SIDES: std::ops::RangeInclusive<u32> = 64..=8192;

/// What the program takes, said when it is given something else.
pub const USAGE: &str = "\
usage: brickloft [form] [--claude] [--port N] [--hidden] [--size WxH] [--renderer gl|vulkan] [--most-plant-bricks N] [--rest-in-background] [--generator-port N]

  form        which form to open on, by its place in the menu counted from 0
  --claude    listen for Claude (MCP) from the start
  --port N    the port to listen on: 7878 unless given; 0 for any free port.
              BRICKLOFT_MCP_PORT gives it too, and --port wins over it
  --hidden    no window: draw off the screen and be driven over MCP alone.
              Implies --claude, and a free port unless one is given. The
              port taken is printed as `brickloft mcp port N`
  --size WxH  the size to draw at, in pixels: a hidden editor's picture
              (1280x800 unless given), or a window's inside
  --renderer  draw with OpenGL (gl) or Vulkan (vulkan), for testing; chosen
              by what the graphics card offers unless given. The panel says
              which is in use, and why
  --most-plant-bricks N
              the most bricks Randomize may give a landscape's plants on
              this computer, in place of the hard 4 million; the share of
              its memory still holds (see memory.rs)
  --rest-in-background
              draw nothing while the window is not the one in use, for
              this run, as the panel's Rest in the background does; a
              hidden editor then draws only the pictures asked of it
  --generator-port N
              the loopback port of the picture generator, 7879 unless
              given; the editor starts the generator on it, so a test's
              editor and generator never meet the user's";

/// How the editor is started.
#[derive(Clone, Debug, PartialEq)]
pub struct Launch {
    /// the form it opens on
    pub form: Menu,
    /// whether it listens for Claude from the start
    pub claude: bool,
    /// the port it listens on, now or once the box is ticked; 0 for any free one
    pub port: u16,
    /// whether it runs with no window on the screen
    pub hidden: bool,
    /// the size it draws at, in pixels: `None` for a window as large as the screen
    pub size: Option<[u32; 2]>,
    /// the renderer asked for, to test it: `None` to choose by what the card offers (see `render::choose`)
    pub renderer: Option<crate::render::Kind>,
    /// the most bricks a landscape's plants may be, in place of `memory::HARD_MOST`
    pub most_plant_bricks: Option<f64>,
    /// whether to rest in the background for this run, in place of the
    /// setting kept (see `rest`); the one way a hidden editor rests
    pub rest_in_background: bool,
    /// the picture generator's port, in place of `generator::PORT`
    pub generator_port: Option<u16>,
}

impl Default for Launch {
    /// As the program starts with nothing after its name, and as the
    /// browser page starts.
    fn default() -> Launch {
        Launch { form: Menu::Cube, claude: false, port: PORT, hidden: false, size: None, renderer: None, most_plant_bricks: None, rest_in_background: false, generator_port: None }
    }
}

/// Read the words after the program's name, and the port the environment
/// names (`BRICKLOFT_MCP_PORT`), into how the editor is to start. `Err`
/// says what was wrong with them.
pub fn parse(args: &[String], port_from_env: Option<&str>) -> Result<Launch, String> {
    let mut launch = Launch::default();
    let (mut port, mut form) = (None, None);
    let mut words = args.iter();
    while let Some(word) = words.next() {
        // (`--port=N` as well as `--port N`, as most programs take both)
        let (flag, joined) = match word.split_once('=') {
            Some((flag, value)) if flag.starts_with("--") => (flag, Some(value.to_string())),
            _ => (word.as_str(), None),
        };
        let mut value = || joined.clone().or_else(|| words.next().cloned()).ok_or(format!("{flag} needs a value after it"));
        match flag {
            "--claude" | "--hidden" | "--rest-in-background" if joined.is_some() => return Err(format!("{flag} takes no value")),
            "--claude" => launch.claude = true,
            "--hidden" => launch.hidden = true,
            "--rest-in-background" => launch.rest_in_background = true,
            "--port" => port = Some(port_of(&value()?).map_err(|why| format!("--port {why}"))?),
            "--generator-port" => launch.generator_port = Some(port_of(&value()?).ok().filter(|p| *p > 0).ok_or("--generator-port is a port number from 1 to 65535")?),
            "--size" => launch.size = Some(size_of(&value()?)?),
            "--renderer" => {
                let word = value()?;
                launch.renderer = Some(crate::render::Kind::parse(&word).ok_or(format!("--renderer is gl or vulkan, not {word:?}"))?);
            }
            "--most-plant-bricks" => {
                let word = value()?;
                launch.most_plant_bricks = Some(word.parse::<u64>().ok().filter(|n| *n > 0).ok_or(format!("--most-plant-bricks is a whole number of bricks above 0, not {word:?}"))? as f64);
            }
            unknown if unknown.starts_with('-') => return Err(format!("{unknown} is not an option this program has")),
            // The first number is the form, as it always was, and one past
            // the end of the menu opens on the cube. Any other word is left
            // alone: Windows' "Open with" gives a file's path, which the
            // editor opens by dropping or pasting instead.
            other => {
                if let (None, Ok(n)) = (form, other.parse::<usize>()) {
                    form = Some(n);
                }
            }
        }
    }
    launch.form = form.and_then(|n| Menu::OFFERED.get(n).copied()).unwrap_or(Menu::Cube);
    let from_env = match port_from_env.map(str::trim).filter(|p| !p.is_empty()) {
        Some(text) => Some(port_of(text).map_err(|why| format!("BRICKLOFT_MCP_PORT {why}"))?),
        None => None,
    };
    // (a hidden editor can be reached no other way, so it listens; and on a
    // port of its own, so that it never takes the user's)
    launch.claude |= launch.hidden;
    launch.port = port.or(from_env).unwrap_or(if launch.hidden { 0 } else { PORT });
    if launch.hidden {
        launch.size = launch.size.or(Some(HIDDEN_SIZE));
    }
    Ok(launch)
}

/// A port, 0 to 65535, from its digits.
fn port_of(text: &str) -> Result<u16, String> {
    text.parse::<u16>().map_err(|_| format!("is a port from 0 to 65535 (0 for any free one), not {text:?}"))
}

/// A size written `WxH`, each side within [`SIDES`].
fn size_of(text: &str) -> Result<[u32; 2], String> {
    let bad = || format!("--size is two numbers of pixels from {} to {} with an x between, such as 1280x800, not {text:?}", SIDES.start(), SIDES.end());
    let (w, h) = text.split_once(['x', 'X']).ok_or_else(bad)?;
    let side = |n: &str| n.trim().parse::<u32>().ok().filter(|n| SIDES.contains(n));
    Ok([side(w).ok_or_else(bad)?, side(h).ok_or_else(bad)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    fn launch(line: &str) -> Launch {
        parse(&words(line), None).unwrap()
    }

    #[test]
    fn the_form_and_claude_are_taken_as_they_always_were() {
        assert_eq!(launch(""), Launch::default());
        assert_eq!(launch("").port, 7878);
        assert_eq!(launch("4").form, Menu::Revolve);
        assert_eq!(launch("--claude 5"), Launch { form: Menu::Pyramid, claude: true, ..Launch::default() });
        // one past the end of the menu opens on the cube, and only the first number is the form
        assert_eq!(launch("99").form, Menu::Cube);
        assert_eq!(launch("0 4").form, Menu::Arch);
        // a file's path, as "Open with" gives one, is passed over
        assert_eq!(launch(r"C:\Users\someone\a.brz"), Launch::default());
    }

    #[test]
    fn a_port_is_given_by_the_option_or_the_environment_and_the_option_wins() {
        assert_eq!(launch("--claude --port 51234").port, 51234);
        assert_eq!(launch("--port=8000").port, 8000);
        assert_eq!(launch("--port 0").port, 0);
        // a port is not taken for the form, which the first number once was
        assert_eq!(launch("--port 3 2"), Launch { form: Menu::Spline, port: 3, ..Launch::default() });
        assert_eq!(parse(&words("--claude"), Some("9001")).unwrap().port, 9001);
        assert_eq!(parse(&words("--port 9002"), Some("9001")).unwrap().port, 9002);
        // (an empty variable is as good as none)
        assert_eq!(parse(&words(""), Some(" ")).unwrap().port, 7878);
        for refused in ["--port", "--port 70000", "--port -1", "--port seven"] {
            assert!(parse(&words(refused), None).is_err(), "{refused} was taken");
        }
        assert!(parse(&words(""), Some("x")).unwrap_err().contains("BRICKLOFT_MCP_PORT"));
    }

    #[test]
    fn hidden_listens_on_a_free_port_at_a_size_unless_told_otherwise() {
        assert_eq!(launch("--hidden"), Launch { claude: true, hidden: true, port: 0, size: Some(HIDDEN_SIZE), ..Launch::default() });
        assert_eq!(launch("--claude --hidden --port 0 --size 320x200"), Launch { claude: true, hidden: true, port: 0, size: Some([320, 200]), ..Launch::default() });
        assert_eq!(launch("--hidden --port 7000").port, 7000);
        assert_eq!(parse(&words("--hidden"), Some("7001")).unwrap().port, 7001);
        assert_eq!(launch("--renderer vulkan").renderer, Some(crate::render::Kind::Vulkan));
        assert_eq!(launch("--renderer=gl").renderer, Some(crate::render::Kind::Gl));
        assert!(parse(&words("--renderer dx12"), None).is_err());
        assert_eq!(launch("--most-plant-bricks 30000000").most_plant_bricks, Some(3e7));
        assert!(parse(&words("--most-plant-bricks 0"), None).is_err() && parse(&words("--most-plant-bricks many"), None).is_err());
        assert!(launch("--hidden --rest-in-background").rest_in_background && !launch("--hidden").rest_in_background);
        assert_eq!(launch("--hidden --generator-port 7979").generator_port, Some(7979));
        assert_eq!(launch("--hidden").generator_port, None);
        assert!(parse(&words("--generator-port 0"), None).is_err());
        assert!(parse(&words("--rest-in-background=yes"), None).is_err());
        // a size without --hidden is the window's
        assert_eq!(launch("--size=800X600"), Launch { size: Some([800, 600]), ..Launch::default() });
        for refused in ["--size 10x10", "--size 9000x600", "--size 800", "--size x", "--size 800x600x2"] {
            assert!(parse(&words(refused), None).is_err(), "{refused} was taken");
        }
    }

    #[test]
    fn a_word_the_program_does_not_know_stops_it() {
        for refused in ["--hiden", "-x", "--hidden=yes", "--claude=1"] {
            assert!(parse(&words(refused), None).is_err(), "{refused} was taken");
        }
    }
}
