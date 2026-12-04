//! Where the model's weights live while it draws, chosen from the memory
//! free when the model is first read, and changed only when a picture
//! fails for want of memory or the memory it was short of comes back
//! (docs/generator.md, "Layouts and fallbacks").
//!
//! Measured on the RTX 4060 Ti (8 GB) with 32 GB of memory, ERNIE-Image-
//! Turbo Q5_K_M, the same three prompts at 608 and at 1024
//! (brickloft-notes/gen118/layouts.md):
//!
//! - Weights in the computer's memory, the card keeping as much of the
//!   diffusion model as its budget holds between steps and streaming the
//!   rest ([`Layout::Memory`]): a warm picture in about 8 s at 608 and 20 s
//!   at 1024 (0.8 s and 2.1 s a step).
//! - The diffusion model's 5.66 GB placed on the card for good
//!   (`params_backend` `diffusion=cuda0`): it does not fit beside the
//!   desktop's 1 GB, the CUDA runtime and a step's working memory, so the
//!   library evicted its own layers and read them back from disk every
//!   step: 10 s a step. Not offered.
//! - The weights' budget capped at 12 GiB (`max_ram`, the setting shipped
//!   before), with the computer short of memory: the same eviction from
//!   the computer's memory, 11 s a step (brickloft-notes/gen114). With
//!   memory to spare the cap changed nothing, so it is gone; when memory
//!   is short, a layout that needs less of it is chosen instead.

/// MiB as bytes.
const MIB: u64 = 1 << 20;

/// The weights' sizes as the library reports them (`model_runtime.cpp`):
/// the diffusion model, the text encoder and the VAE.
pub const DIFFUSION: u64 = 5658 * MIB;
pub const TEXT_ENCODER: u64 = 3475 * MIB;
pub const VAE: u64 = 165 * MIB;

/// Memory left beside the weights for the library's working memory and
/// the rest of the computer: the library refuses to allocate the last
/// 1 GiB of the memory free (its docs/dgl.md, "Memory budgets"), and the
/// pinned copies it stages to the card come on top.
const MARGIN: u64 = 2048 * MIB;

/// The card's memory free when the model is first read below which the
/// most of the diffusion model cannot stay on the card between steps, so
/// that much more of it is moved every step: the library keeps all but
/// 2 GiB of what is free (`max_vram` -2), and 4.9 GiB of a free 6.9 kept
/// the 8 s and 20 s above.
pub const CARD_COMFORT: u64 = 5 << 30;

/// Where the weights are kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// all in the computer's memory; the card caches what it can
    Memory,
    /// the diffusion model and VAE in memory, the text encoder read from
    /// disk for each picture (3.5 GB less memory, a few seconds a picture)
    Lean,
    /// every weight read from disk as it is needed: the least memory, and
    /// many times slower (the diffusion model is read again every step)
    Disk,
}

impl Layout {
    /// The protocol's name.
    pub fn code(self) -> &'static str {
        match self {
            Layout::Memory => "memory",
            Layout::Lean => "lean",
            Layout::Disk => "disk",
        }
    }

    /// The layout that needs less memory, after a failure for want of it.
    pub fn next(self) -> Option<Layout> {
        match self {
            Layout::Memory => Some(Layout::Lean),
            Layout::Lean => Some(Layout::Disk),
            Layout::Disk => None,
        }
    }

    /// The computer's memory the layout's weights hold, with the margin.
    pub fn ram_need(self) -> u64 {
        MARGIN
            + match self {
                Layout::Memory => DIFFUSION + TEXT_ENCODER + VAE,
                Layout::Lean => DIFFUSION + VAE,
                Layout::Disk => 0,
            }
    }

    /// The library's context options for it (`params_backend`, the
    /// release's docs/guides/backend.md): the device runs every part, and
    /// the card keeps all but 2 GiB of its memory free at the first
    /// picture for the weights it caches and the working memory
    /// (`max_vram` -2: with -1, or none set, gen99 saw the library plan
    /// more on the card than the CUDA runtime's own share left room for,
    /// and every picture fail; 0 drew no faster than -2 in gen118).
    pub fn options(self) -> [(&'static str, &'static str); 2] {
        let params = match self {
            Layout::Memory => "cpu",
            Layout::Lean => "diffusion=cpu,te=disk,vae=cpu",
            Layout::Disk => "disk",
        };
        [("params_backend", params), ("max_vram", "-2")]
    }

    /// The best layout `ram` bytes of free memory hold.
    pub fn choose(ram: u64) -> Layout {
        [Layout::Memory, Layout::Lean].into_iter().find(|l| ram >= l.ram_need()).unwrap_or(Layout::Disk)
    }
}

/// Why pictures are slower than they could be: a code for the editor's
/// three-part note (`editor/src/generator.rs`, `layout_note`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Short {
    /// another program holds much of the card's memory
    Card,
    /// the computer's memory is short (the layout says how short)
    Memory,
}

impl Short {
    pub fn code(self) -> &'static str {
        match self {
            Short::Card => "card_busy",
            Short::Memory => "memory_short",
        }
    }
}

/// What a layout opened with: the memory free then, for the note and for
/// whether a better layout may be tried later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opened {
    pub layout: Layout,
    /// the card's memory free, if there is a card
    pub card_free: Option<u64>,
}

impl Opened {
    /// What is short, if anything: the computer's memory before the card's,
    /// as it costs the more.
    pub fn short(&self) -> Option<Short> {
        if self.layout != Layout::Memory {
            Some(Short::Memory)
        } else if self.card_free.is_some_and(|f| f < CARD_COMFORT) {
            Some(Short::Card)
        } else {
            None
        }
    }
}

/// Whether memory free now (`ram`, `card_free`, measured with this
/// process's idle copies on the card released) allows a better layout
/// than `opened`, so that the model is set up again: the layout's own
/// memory is counted as free, as it is given back first.
pub fn better(opened: &Opened, ram: u64, card_free: Option<u64>) -> bool {
    let held = opened.layout.ram_need() - MARGIN;
    let layout_better = Layout::choose(ram.saturating_add(held)) != opened.layout && Layout::choose(ram.saturating_add(held)).ram_need() > opened.layout.ram_need();
    let card_better = opened.short() == Some(Short::Card) && card_free.is_some_and(|f| f >= CARD_COMFORT);
    layout_better || card_better
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1 << 30;

    #[test]
    fn the_layout_is_the_best_the_free_memory_holds() {
        assert_eq!(Layout::choose(20 * GIB), Layout::Memory);
        // (9.1 GiB of weights and the 2 GiB margin)
        assert_eq!(Layout::choose(11 * GIB), Layout::Lean);
        assert_eq!(Layout::choose(8 * GIB), Layout::Lean);
        assert_eq!(Layout::choose(7 * GIB), Layout::Disk);
        assert_eq!(Layout::Memory.next(), Some(Layout::Lean));
        assert_eq!(Layout::Disk.next(), None);
    }

    #[test]
    fn what_is_short_is_said_and_a_better_layout_is_tried_once_memory_comes_back() {
        let full = Opened { layout: Layout::Memory, card_free: Some(7 * GIB) };
        assert_eq!(full.short(), None);
        let busy = Opened { layout: Layout::Memory, card_free: Some(3 * GIB) };
        assert_eq!(busy.short(), Some(Short::Card));
        assert!(!better(&busy, 20 * GIB, Some(4 * GIB)));
        assert!(better(&busy, 20 * GIB, Some(6 * GIB)));
        let lean = Opened { layout: Layout::Lean, card_free: Some(7 * GIB) };
        assert_eq!(lean.short(), Some(Short::Memory));
        // (the lean layout's own 5.7 GiB counted as free: 4 GiB more free is not enough, 6 GiB is)
        assert!(!better(&lean, 4 * GIB, Some(7 * GIB)));
        assert!(better(&lean, 6 * GIB, Some(7 * GIB)));
        assert!(!better(&full, 30 * GIB, Some(7 * GIB)));
    }
}
