//! Which device draws the pictures, chosen once at start: CUDA where an
//! NVIDIA card has the memory and the CUDA files are installed, else
//! Vulkan where any graphics card has it, else the processor at 512
//! pixels where the computer has the memory, else none (docs/generator.md,
//! "Hardware"). The editor says each case to the player in
//! its own words, from the codes here ([`Choice::code`], [`Why::code`]).

/// The least graphics memory, in bytes, for the generator to draw on a
/// card: 5.5 GiB, so that a 6 GB card (which reports a little under 6 GiB)
/// qualifies. stable-diffusion.cpp streams the model's layers to a card
/// that cannot hold them all, which an 8 GB card beside the desktop and
/// the editor does too (measured: 2.2 GB in use by other programs, the
/// picture still drawn on the card), so the total is what decides, not
/// what is free at start.
pub const CARD_LEAST: u64 = 5632 << 20;

/// The least memory, in bytes, for the processor fallback: 15 GiB, so that
/// a computer sold as 16 GB qualifies. The weights alone are 9.9 GB, held
/// in memory beside Windows and the editor.
pub const RAM_LEAST: u64 = 15 << 30;

/// The longest side drawn on the processor: a picture of 512 by 512 takes
/// minutes there, and one of 1024 four times as long.
pub const CPU_SIDE: u32 = 512;

/// What is known of the computer at start.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    /// the NVIDIA card with the most memory, by NVML: its name and total bytes
    pub nvidia: Option<(String, u64)>,
    /// whether the CUDA set of DLLs is installed
    pub cuda_installed: bool,
    /// the graphics card with the most memory that Vulkan sees
    /// (`probe::vulkan_card`): its name and its own memory in bytes
    pub vulkan: Option<(String, u64)>,
    /// the computer's memory, in bytes
    pub ram: u64,
}

/// Why the generator is not on CUDA.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// it is: nothing to say
    None,
    /// an NVIDIA card is there but the CUDA files are not installed
    CudaNotInstalled,
    /// no NVIDIA card
    NoNvidia,
    /// the graphics cards there have too little memory
    CardTooSmall,
    /// no graphics card that Vulkan can use
    NoCard,
    /// no card, and too little memory for the processor
    TooLittleMemory,
}

impl Why {
    pub fn code(self) -> &'static str {
        match self {
            Why::None => "",
            Why::CudaNotInstalled => "cuda_not_installed",
            Why::NoNvidia => "no_nvidia",
            Why::CardTooSmall => "card_too_small",
            Why::NoCard => "no_card",
            Why::TooLittleMemory => "too_little_memory",
        }
    }
}

/// The device chosen, with the card's name where it is one.
#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    Cuda(String),
    Vulkan(String, Why),
    Cpu(Why),
    Unsupported(Why),
}

impl Choice {
    /// The device's code in the protocol's health answer.
    pub fn code(&self) -> &'static str {
        match self {
            Choice::Cuda(_) => "cuda",
            Choice::Vulkan(..) => "vulkan",
            Choice::Cpu(_) => "cpu",
            Choice::Unsupported(_) => "unsupported",
        }
    }

    pub fn why(&self) -> Why {
        match self {
            Choice::Cuda(_) => Why::None,
            Choice::Vulkan(_, w) | Choice::Cpu(w) | Choice::Unsupported(w) => *w,
        }
    }

    /// The card's name, for the editor to say where it draws.
    pub fn card(&self) -> Option<&str> {
        match self {
            Choice::Cuda(n) | Choice::Vulkan(n, _) => Some(n),
            _ => None,
        }
    }

    /// The longest side of a picture on this device.
    pub fn most_side(&self) -> u32 {
        if matches!(self, Choice::Cpu(_)) { CPU_SIDE } else { 1024 }
    }

    /// The set of DLLs it loads (a folder under `runtime/`), if any.
    pub fn runtime(&self) -> Option<&'static str> {
        match self {
            Choice::Cuda(_) => Some("cuda"),
            Choice::Vulkan(..) | Choice::Cpu(_) => Some("vulkan"),
            Choice::Unsupported(_) => None,
        }
    }
}

/// Whether CUDA is chosen from what NVML says alone, before Vulkan is asked:
/// the NVIDIA card's name if so.
pub fn cuda(facts: &Facts) -> Option<String> {
    facts.nvidia.as_ref().filter(|(_, total)| *total >= CARD_LEAST && facts.cuda_installed).map(|(n, _)| n.clone())
}

/// The device, from everything known.
pub fn choose(facts: &Facts) -> Choice {
    // (the weights are held in the computer's memory on every device, a segment at a time going to the card (see
    // `engine::Engine::new`), so too little of it rules out the card as well as the processor; 0 is "not known")
    if facts.ram > 0 && facts.ram < RAM_LEAST {
        return Choice::Unsupported(Why::TooLittleMemory);
    }
    if let Some(name) = cuda(facts) {
        return Choice::Cuda(name);
    }
    let nvidia_fits = facts.nvidia.as_ref().is_some_and(|(_, t)| *t >= CARD_LEAST);
    // (why not CUDA: no NVIDIA card, or one without the files, or one too small)
    let why_not_cuda = match &facts.nvidia {
        None => Why::NoNvidia,
        Some(_) if nvidia_fits => Why::CudaNotInstalled,
        Some(_) => Why::CardTooSmall,
    };
    if let Some((name, _)) = facts.vulkan.as_ref().filter(|(_, t)| *t >= CARD_LEAST) {
        return Choice::Vulkan(name.clone(), why_not_cuda);
    }
    let why_no_card = if facts.nvidia.is_some() || facts.vulkan.is_some() { Why::CardTooSmall } else { Why::NoCard };
    if facts.ram >= RAM_LEAST {
        Choice::Cpu(why_no_card)
    } else {
        Choice::Unsupported(Why::TooLittleMemory)
    }
}

/// The packs the Install action offers, ticked: the CUDA runtime where an
/// NVIDIA card has the memory; the Vulkan runtime always, as it carries
/// the processor's backends too and is the fallback if CUDA will not load;
/// and the model. None where the computer cannot run the generator.
pub fn offer(facts: &Facts) -> Vec<&'static str> {
    let unsupported = matches!(choose(&Facts { cuda_installed: true, ..facts.clone() }), Choice::Unsupported(_));
    if unsupported {
        return Vec::new();
    }
    let nvidia = facts.nvidia.as_ref().is_some_and(|(_, t)| *t >= CARD_LEAST);
    [nvidia.then_some("cuda"), Some("vulkan"), Some("model")].into_iter().flatten().collect()
}

/// The computer's memory in bytes, or 0 if it cannot be read.
pub fn ram() -> u64 {
    memory().0
}

/// The computer's memory free for the model now, bytes: the smaller of
/// the physical memory free and the commit charge left, as
/// stable-diffusion.cpp counts both on Windows before it allocates
/// (its docs/dgl.md, "Memory budgets"); `u64::MAX` if it cannot be read.
pub fn ram_available() -> u64 {
    match memory() {
        (0, _) => u64::MAX,
        (_, free) => free,
    }
}

/// The memory in all, and free now, in bytes; (0, 0) if unknown.
fn memory() -> (u64, u64) {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct MemoryStatusEx {
            length: u32,
            load: u32,
            total_phys: u64,
            avail_phys: u64,
            total_page: u64,
            avail_page: u64,
            total_virtual: u64,
            avail_virtual: u64,
            avail_extended_virtual: u64,
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GlobalMemoryStatusEx(status: *mut MemoryStatusEx) -> i32;
        }
        let mut s = MemoryStatusEx { length: std::mem::size_of::<MemoryStatusEx>() as u32, load: 0, total_phys: 0, avail_phys: 0, total_page: 0, avail_page: 0, total_virtual: 0, avail_virtual: 0, avail_extended_virtual: 0 };
        // SAFETY: a structure of the documented layout with its length set
        if unsafe { GlobalMemoryStatusEx(&mut s) } != 0 {
            return (s.total_phys, s.avail_phys.min(s.avail_page));
        }
        (0, 0)
    }
    #[cfg(not(windows))]
    {
        // (Linux: /proc/meminfo's "MemTotal: N kB" and "MemAvailable: N kB")
        let text = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let field = |name: &str| text.lines().find(|l| l.starts_with(name)).and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok()).map_or(0, |kb| kb * 1024);
        (field("MemTotal:"), field("MemAvailable:"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1 << 30;

    fn facts(nvidia: Option<u64>, cuda_installed: bool, vulkan: Option<u64>, ram: u64) -> Facts {
        Facts { nvidia: nvidia.map(|t| ("NVIDIA card".into(), t)), cuda_installed, vulkan: vulkan.map(|t| ("Vulkan card".into(), t)), ram: ram * GB }
    }

    #[test]
    fn an_nvidia_card_with_the_memory_and_the_cuda_files_draws_through_cuda() {
        // (this computer: 8188 MiB)
        assert_eq!(choose(&facts(Some(8188 << 20), true, None, 32)), Choice::Cuda("NVIDIA card".into()));
        // (a 6 GB card reports a little under 6 GiB, and qualifies)
        assert_eq!(choose(&facts(Some(6 * GB - (100 << 20)), true, None, 16)).code(), "cuda");
    }

    #[test]
    fn without_cuda_a_card_with_the_memory_draws_through_vulkan_and_says_why() {
        assert_eq!(choose(&facts(Some(8 * GB), false, Some(8 * GB), 32)), Choice::Vulkan("Vulkan card".into(), Why::CudaNotInstalled));
        assert_eq!(choose(&facts(None, false, Some(16 * GB), 32)), Choice::Vulkan("Vulkan card".into(), Why::NoNvidia));
        assert_eq!(choose(&facts(Some(4 * GB), true, Some(12 * GB), 32)), Choice::Vulkan("Vulkan card".into(), Why::CardTooSmall));
    }

    #[test]
    fn without_a_card_with_the_memory_the_processor_draws_at_512_or_nothing_does() {
        let small_card = choose(&facts(Some(4 * GB), true, Some(4 * GB), 32));
        assert_eq!(small_card, Choice::Cpu(Why::CardTooSmall));
        assert_eq!(small_card.most_side(), 512);
        assert_eq!(choose(&facts(None, false, None, 16)), Choice::Cpu(Why::NoCard));
        assert_eq!(choose(&facts(None, false, None, 8)), Choice::Unsupported(Why::TooLittleMemory));
        assert_eq!(choose(&facts(None, false, None, 8)).runtime(), None);
        assert_eq!(choose(&facts(Some(8 * GB), true, None, 16)).most_side(), 1024);
    }

    #[test]
    fn too_little_memory_rules_out_a_card_too_as_the_weights_are_held_in_it() {
        // (the weights, 9.9 GB, stay in the computer's memory and go to the card a segment at a time)
        assert_eq!(choose(&facts(Some(8 * GB), true, None, 8)), Choice::Unsupported(Why::TooLittleMemory));
        assert_eq!(choose(&facts(None, false, Some(12 * GB), 8)), Choice::Unsupported(Why::TooLittleMemory));
        // (memory not known: the card decides)
        assert_eq!(choose(&Facts { ram: 0, ..facts(Some(8 * GB), true, None, 0) }).code(), "cuda");
    }

    #[test]
    fn the_install_offer_is_cuda_where_an_nvidia_card_has_the_memory_and_vulkan_always() {
        assert_eq!(offer(&facts(Some(8188 << 20), false, None, 32)), vec!["cuda", "vulkan", "model"]);
        assert_eq!(offer(&facts(Some(4 * GB), false, Some(4 * GB), 32)), vec!["vulkan", "model"]);
        assert_eq!(offer(&facts(None, false, Some(16 * GB), 32)), vec!["vulkan", "model"]);
        assert_eq!(offer(&facts(None, false, None, 16)), vec!["vulkan", "model"]);
        // (nothing to offer a computer that cannot run it)
        assert!(offer(&facts(None, false, None, 8)).is_empty());
    }
}
