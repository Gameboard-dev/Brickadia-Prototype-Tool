//! How much memory the computer has, and the most bricks a landscape's
//! plants may be on it (`State::most_plant_bricks`).
//!
//! The user, 2026-11-21: "The cap should be set to a reasonable value
//! relative to their hardware, but it should not go beyond a hard
//! threshold(s) the user can override via launch arguments." So the
//! ceiling is a share of the computer's memory and of the graphics card's,
//! at what a plant's brick takes in each, held to [`HARD_MOST`] unless
//! `--most-plant-bricks` gives another; and a browser page, which can ask
//! for neither, keeps the core's fixed one
//! (`brickloft_core::grass::land::MOST_PLANTED_BRICKS`).
//!
//! That is where the panel's **Most plant bricks** starts, and the user may
//! set it to anything (the user, 2026-11-22: "Can you let the user set any
//! arbitrary value for the maximum number of plant bricks (the cap) even to
//! a ridiculous value ... in the settings / in the editor"): see
//! [`at_start`].

/// What a brick of a plant takes of the computer's memory once built and
/// drawn, in bytes: its `CellBrick` (32 bytes) in the plant's build, the
/// copies the editor keeps to colour and draw it by tile, and the
/// allocator's slack. Measured on 2026-11-21 (docs/performance.md,
/// "Randomize on a large lawn"): the editor's private bytes grew by 1,281
/// MB for the 4.1 million plant bricks of a Mediterranean lawn 1000 by
/// 800 at 100%, of which 367 MB was the lawn's own (it grew as much with
/// 20 plants): about 230 a brick; 400 for a margin.
pub const RAM_PER_BRICK: f64 = 400.0;

/// What a brick of a plant takes of the graphics card's memory, in bytes:
/// its place, size, pose and colour in the blocks the card draws from
/// (`render::vulkan::store`). Measured with the same lawn, as the card's
/// memory in use before and after (`nvidia-smi`): 159 MB, 41 a brick; 64
/// for a margin, and for OpenGL's instance buffers.
pub const CARD_PER_BRICK: f64 = 64.0;

/// The part of the computer's memory a landscape's plants may take: a
/// quarter. The rest is for the system and the other programs, the lawn
/// itself (the Blades lawn 1000 by 800 keeps up to 256 MB, `kept::MOST_BYTES`),
/// the other forms, undo, and a plant's build while it is under way (a
/// large tree's held about 90 MB at its height).
pub const RAM_SHARE: f64 = 0.25;

/// The part of the card's memory they may take: a half. The rest is for
/// the lawn's own bricks, the other forms', the shadow map and the frames
/// being drawn, and the other programs that draw.
pub const CARD_SHARE: f64 = 0.5;

/// The most bricks a landscape's plants may be on any computer unless
/// `--most-plant-bricks` says otherwise, however much memory it has: 4
/// million. Past memory, what grows with the bricks is time, which no
/// amount of memory buys back. Measured on 2026-11-21 with the lawn above
/// (957 plants, 4.1 million bricks, 16 threads, an RTX 4060 Ti): the
/// plants are built one at a time behind the window at about 27,000
/// bricks a second (small plants are mostly the cost of starting a
/// build), so 4 million are two and a half minutes of building; and
/// every frame draws them, 23 ms of the processor's and 15 of the card's
/// with the lawn's 1.4 million, where three times as many would be under
/// 20 frames a second.
pub const HARD_MOST: f64 = 4_000_000.0;

/// The most bricks a landscape's plants may be here, and why, in words
/// for the note that says it held plants back: the least of what the
/// computer's memory and the card's allow at their shares, and of
/// `hard` (`--most-plant-bricks`, or [`HARD_MOST`]). `card` is the card's
/// own memory in bytes, where the renderer knows it.
pub fn most_plant_bricks(hard: Option<f64>, card: Option<u64>) -> (f64, String) {
    most_for(installed(), card, hard)
}

/// [`most_plant_bricks`] for a computer with `ram` bytes of memory.
pub fn most_for(ram: Option<u64>, card: Option<u64>, hard: Option<f64>) -> (f64, String) {
    let gb = |bytes: u64| bytes as f64 / (1u64 << 30) as f64;
    let mut limits: Vec<(f64, String)> = Vec::new();
    match ram {
        Some(ram) => limits.push((ram as f64 * RAM_SHARE / RAM_PER_BRICK, format!("a quarter of this computer's {:.0} GB of memory at about {RAM_PER_BRICK:.0} bytes a brick", gb(ram)))),
        // (a computer whose memory could not be read keeps the browser's ceiling: nothing says more is safe)
        None => limits.push((brickloft_core::grass::land::MOST_PLANTED_BRICKS, "the fixed ceiling, since this computer's memory could not be read".into())),
    }
    if let Some(card) = card {
        limits.push((card as f64 * CARD_SHARE / CARD_PER_BRICK, format!("half the graphics card's {:.0} GB at about {CARD_PER_BRICK:.0} bytes a brick", gb(card))));
    }
    limits.push(match hard {
        Some(n) => (n, "the most --most-plant-bricks gives".into()),
        None => (HARD_MOST, "the most on any computer unless you set more".into()),
    });
    limits.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).map(|(n, why)| (n.floor(), why)).unwrap_or_default()
}

/// The most bricks a landscape's plants may be at start, and why, and
/// this computer's own ([`most_for`] without the launch word), over which
/// the panel warns that it may run out of memory. `--most-plant-bricks`
/// (`launch`) wins where it is given, as it was before the setting; else
/// the setting kept from an earlier run (`kept`, its text: any whole
/// number over 0, taken as it is, past what memory allows: the user's to
/// choose); else this computer's.
pub fn at_start(launch: Option<f64>, kept: Option<&str>, ram: Option<u64>, card: Option<u64>) -> ((f64, String), f64) {
    let own = most_for(ram, card, None).0;
    match (launch, kept.and_then(|text| text.trim().parse::<u64>().ok()).filter(|n| *n > 0)) {
        (None, Some(n)) => ((n as f64, crate::state::SET_IN_PANEL.into()), own),
        _ => (most_for(ram, card, launch), own),
    }
}

/// The computer's memory in bytes, where it can be read without a crate:
/// on Windows from `GlobalMemoryStatusEx` in kernel32, which every Windows
/// program links already; on Linux from /proc/meminfo; elsewhere `None`.
/// https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-globalmemorystatusex
#[cfg(windows)]
pub fn installed() -> Option<u64> {
    #[repr(C)]
    struct MemoryStatusEx {
        length: u32,
        memory_load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page_file: u64,
        avail_page_file: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended_virtual: u64,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
    }
    let mut status = MemoryStatusEx { length: std::mem::size_of::<MemoryStatusEx>() as u32, memory_load: 0, total_phys: 0, avail_phys: 0, total_page_file: 0, avail_page_file: 0, total_virtual: 0, avail_virtual: 0, avail_extended_virtual: 0 };
    // (safe: the structure is the one the call documents, its length set as it asks, and it writes only into it)
    (unsafe { GlobalMemoryStatusEx(&mut status) } != 0).then_some(status.total_phys)
}

#[cfg(all(not(windows), target_os = "linux"))]
pub fn installed() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = text.lines().find(|line| line.starts_with("MemTotal:"))?;
    line.split_whitespace().nth(1)?.parse::<u64>().ok().map(|kb| kb * 1024)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn installed() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ceiling is the least of the memory's, the card's and the hard
    /// one, and says which; a computer whose memory is unknown keeps the
    /// fixed one; and the hard one is raised by the launch word.
    #[test]
    fn the_ceiling_is_the_least_of_the_memory_the_card_and_the_hard_one() {
        let gb = |n: u64| n << 30;
        let (n, why) = most_for(Some(gb(32)), Some(gb(16)), None);
        assert_eq!(n, (gb(32) as f64 * RAM_SHARE / RAM_PER_BRICK).min(gb(16) as f64 * CARD_SHARE / CARD_PER_BRICK).min(HARD_MOST).floor(), "{why}");
        let (small, why) = most_for(Some(gb(4)), None, None);
        assert!(small < HARD_MOST && why.contains("4 GB"), "{small} {why}");
        assert_eq!(most_for(None, None, None).0, brickloft_core::grass::land::MOST_PLANTED_BRICKS);
        let (raised, why) = most_for(Some(gb(1024)), None, Some(2.0 * HARD_MOST));
        assert!(raised == 2.0 * HARD_MOST && why.contains("--most-plant-bricks"), "{raised} {why}");
        // (this computer's, for the report)
        println!("this computer: {:?} bytes, {:?}", installed(), most_plant_bricks(None, None));
        assert!(cfg!(not(windows)) || installed().is_some_and(|n| n > 1 << 30));
    }

    /// **Most plant bricks** (see [`at_start`]): kept as any whole number,
    /// a hundred million among them, and read back from the settings' text
    /// as it was written; at start `--most-plant-bricks` wins over it, it
    /// wins over the computer's own, and a kept line that is not a whole
    /// number over 0 is passed over for the computer's.
    #[test]
    fn the_launch_word_wins_over_most_plant_bricks_kept_and_that_over_the_computer() {
        let gb = |n: u64| n << 30;
        let mut settings = crate::settings::Settings::default();
        settings.set(crate::state::PLANT_BRICKS_KEPT_AS, "100000000");
        let kept = crate::settings::Settings::parse(&settings.text());
        let ((n, why), own) = at_start(None, kept.get(crate::state::PLANT_BRICKS_KEPT_AS), Some(gb(32)), Some(gb(16)));
        assert_eq!((n, why.as_str()), (1e8, crate::state::SET_IN_PANEL));
        assert_eq!(own, most_for(Some(gb(32)), Some(gb(16)), None).0);
        assert!(own < n);
        let ((n, why), _) = at_start(Some(2e6), kept.get(crate::state::PLANT_BRICKS_KEPT_AS), Some(gb(32)), Some(gb(16)));
        assert!(n == 2e6 && why.contains("--most-plant-bricks"), "{n} {why}");
        for text in [None, Some("0"), Some("-5"), Some("many"), Some("1.5")] {
            assert_eq!(at_start(None, text, Some(gb(32)), Some(gb(16))).0, most_for(Some(gb(32)), Some(gb(16)), None), "{text:?}");
        }
    }
}
