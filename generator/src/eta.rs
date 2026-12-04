//! How long a picture has left: the live ETA the editor's progress bar
//! shows (brickloft-notes/generator-research.md, "The live ETA").
//!
//! A picture is five stages: checking the model's files (only before the
//! model is first read), loading the model, reading the prompt (the text
//! encoder), the sampling steps, and decoding. The steps are most of the
//! time once the model is loaded, and each takes about the same, so once
//! one is timed after the first (which carries the warm-up and the
//! diffusion model's reading), the mean of those timed times the steps
//! left is a close estimate. The check is bytes
//! read at a rate measured as it goes. Before the steps, and for the
//! stages that have no count of their own, the estimate is the time those
//! stages took last time on this computer ([`Times`], kept in the
//! generator's folder), scaled to the picture's pixels; on the first
//! picture ever it is a prior for the device ([`Times::prior`]).

/// The stages of a picture, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// the model's files checked against the built-in list, by bytes
    Check,
    Load,
    Encode,
    Picture,
    Decode,
}

impl Stage {
    /// The stage's name in the protocol (the editor's `generator::stage`).
    pub fn name(self) -> &'static str {
        match self {
            Stage::Check => "check",
            Stage::Load => "load",
            Stage::Encode => "encode",
            Stage::Picture => "picture",
            Stage::Decode => "decode",
        }
    }
}

/// What a picture's stages took, for the next estimate, in seconds: the
/// time to the end of the first step, after any check, when the model had
/// to be read from disk (`first`) and when it was in memory already
/// (`before`); a later step per megapixel; and the decode per megapixel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Times {
    pub first: f64,
    pub before: f64,
    pub step_per_mp: f64,
    pub decode_per_mp: f64,
}

/// The device kinds, for the prior.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Cuda,
    Vulkan,
    Cpu,
}

/// Bytes a second the model's files are checked at before it is measured:
/// SHA-256 with the processor's instructions, three files at once, rounded
/// down from the 5800X3D's.
pub const CHECK_RATE: f64 = 1.5e9;

impl Times {
    /// The estimate before anything was measured on this computer, for a
    /// device and a layout (`layout::Layout::code`). CUDA is
    /// ERNIE-Image-Turbo's on the RTX 4060 Ti with its weights in memory
    /// (brickloft-notes/gen118/layouts.md: about 1 s before the steps once
    /// the model is set up, 0.8 s a step at 608 and 2.1 s at 1024, 0.4 s and
    /// 1.3 s to decode; the first picture after the generator starts 27 s
    /// to its first step's end at 608, as the weights are read from disk:
    /// brickloft-notes/gen118/real-run), rounded up; with the
    /// text encoder read from disk a second more before the steps; with
    /// every weight read from disk about 10 s a step at 608 (gen114). Vulkan
    /// twice CUDA; the processor an estimate for the 5800X3D
    /// (docs/generator.md, "Hardware").
    pub fn prior(kind: Kind, layout: &str) -> Times {
        let memory = Times { first: 28.0, before: 2.5, step_per_mp: 2.1, decode_per_mp: 1.3 };
        let cuda = match layout {
            "lean" => Times { first: 30.0, before: 3.5, ..memory },
            "disk" => Times { first: 40.0, before: 12.0, step_per_mp: 27.0, decode_per_mp: 2.0 },
            _ => memory,
        };
        match kind {
            Kind::Cuda => cuda,
            Kind::Vulkan => Times { first: 1.5 * cuda.first, before: 2.0 * cuda.before, step_per_mp: 2.0 * cuda.step_per_mp, decode_per_mp: 2.0 * cuda.decode_per_mp },
            Kind::Cpu => Times { first: 150.0, before: 120.0, step_per_mp: 400.0, decode_per_mp: 60.0 },
        }
    }

    /// These times moved toward a picture's measured ones: halfway, so one
    /// slow picture does not set the next estimate alone. `NaN` in
    /// `measured` leaves that time as it was.
    pub fn learn(self, measured: Times) -> Times {
        let mix = |a: f64, b: f64| if b.is_finite() && b > 0.0 { 0.5 * a + 0.5 * b } else { a };
        Times { first: mix(self.first, measured.first), before: mix(self.before, measured.before), step_per_mp: mix(self.step_per_mp, measured.step_per_mp), decode_per_mp: mix(self.decode_per_mp, measured.decode_per_mp) }
    }

    /// As a line for the times file: four numbers.
    pub fn line(&self) -> String {
        format!("{} {} {} {}", self.first, self.before, self.step_per_mp, self.decode_per_mp)
    }

    /// From [`Times::line`]'s line, if it is four positive numbers under a
    /// day (an older file of three is not read, and the prior is used).
    pub fn read(line: &str) -> Option<Times> {
        let v: Vec<f64> = line.split_whitespace().map(|w| w.parse().ok()).collect::<Option<_>>()?;
        (v.len() == 4 && v.iter().all(|x| x.is_finite() && *x > 0.0 && *x < 86_400.0)).then(|| Times { first: v[0], before: v[1], step_per_mp: v[2], decode_per_mp: v[3] })
    }
}

/// Where a picture has got: its stage and the stage's count done and of
/// (bytes for the check, tensors for the load, steps for the picture);
/// the seconds since the stages before the first step began (after any
/// check) and since this stage began; the seconds each finished step took;
/// the picture's megapixels and steps; and whether the model was in
/// memory when the picture began.
#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    pub stage: Stage,
    pub done: u64,
    pub of: u64,
    pub elapsed: f64,
    pub in_stage: f64,
    pub steps_taken: Vec<f64>,
    pub megapixels: f64,
    pub steps: u64,
    pub loaded: bool,
}

/// The seconds a step takes: the mean of the steps timed so far, else
/// from `times`. The steps are timed from the end of the first, which
/// carries the warm-up and the diffusion model's reading (see
/// `engine::stage_of`), so every one timed is a plain step.
pub fn step_seconds(p: &Progress, times: Times) -> f64 {
    if p.steps_taken.is_empty() {
        times.step_per_mp * p.megapixels
    } else {
        p.steps_taken.iter().sum::<f64>() / p.steps_taken.len() as f64
    }
}

/// Seconds left for the picture at `p`, estimated with `times`. `before`
/// runs to the end of the first step, so the steps after it are one fewer
/// than the picture's.
pub fn left(p: &Progress, times: Times) -> f64 {
    let step = step_seconds(p, times);
    let decode = times.decode_per_mp * p.megapixels;
    let before = if p.loaded { times.before } else { times.first };
    let later_steps = p.steps.saturating_sub(1) as f64 * step;
    let secs = match p.stage {
        // (the bytes left at the rate so far, once a second of it gives a rate)
        Stage::Check => {
            let rate = if p.in_stage >= 1.0 && p.done > 0 { p.done as f64 / p.in_stage } else { CHECK_RATE };
            p.of.saturating_sub(p.done) as f64 / rate + before + later_steps + decode
        }
        // (what is left of the time to the first step's end, at least a second while not there)
        Stage::Load | Stage::Encode => (before - p.elapsed).max(1.0) + later_steps + decode,
        Stage::Picture => p.of.saturating_sub(p.done) as f64 * step + decode,
        Stage::Decode => (decode - p.in_stage).max(0.5),
    };
    secs.max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(stage: Stage, done: u64, elapsed: f64, steps_taken: Vec<f64>) -> Progress {
        Progress { stage, done, of: 8, elapsed, in_stage: 0.0, steps_taken, megapixels: 1.0, steps: 8, loaded: true }
    }

    const T: Times = Times { first: 20.0, before: 5.0, step_per_mp: 2.0, decode_per_mp: 1.0 };

    #[test]
    fn the_step_time_is_the_mean_of_the_steps_timed_once_one_is() {
        // (step 1 done, none timed yet: the remembered time)
        assert_eq!(step_seconds(&at(Stage::Picture, 1, 9.0, vec![]), T), 2.0);
        // (steps 2 and 3 timed after step 1's end)
        assert_eq!(step_seconds(&at(Stage::Picture, 3, 9.0, vec![1.0, 1.5]), T), 1.25);
        // 5 steps left at 1.25 s, and the decode
        assert_eq!(left(&at(Stage::Picture, 3, 9.0, vec![1.0, 1.5]), T), 5.0 * 1.25 + 1.0);
    }

    #[test]
    fn before_the_steps_the_eta_counts_down_the_remembered_time_to_the_first_and_the_seven_after() {
        assert_eq!(left(&at(Stage::Load, 0, 0.0, vec![]), T), 5.0 + 14.0 + 1.0);
        assert_eq!(left(&at(Stage::Encode, 0, 3.0, vec![]), T), 2.0 + 14.0 + 1.0);
        // (a load slower than remembered keeps a second in hand rather than reaching zero)
        assert_eq!(left(&at(Stage::Load, 0, 30.0, vec![]), T), 1.0 + 14.0 + 1.0);
        // (scaled to the picture's pixels: a quarter megapixel takes a quarter of the steps' time)
        let small = Progress { megapixels: 0.25, ..at(Stage::Load, 0, 0.0, vec![]) };
        assert_eq!(left(&small, T), 5.0 + 3.5 + 0.25);
        // (the model not in memory: the longer time of a load from disk)
        let fresh = Progress { loaded: false, ..at(Stage::Load, 0, 4.0, vec![]) };
        assert_eq!(left(&fresh, T), 16.0 + 14.0 + 1.0);
    }

    #[test]
    fn the_check_counts_its_bytes_down_at_the_rate_measured_then_adds_the_load() {
        let check = |done: u64, in_stage: f64| Progress { stage: Stage::Check, done, of: 9_000_000_000, in_stage, loaded: false, ..at(Stage::Check, 0, 0.0, vec![]) };
        // (before a second of it: the assumed 1.5 GB/s, 6 s for 9 GB)
        assert!((left(&check(0, 0.0), T) - (6.0 + 20.0 + 14.0 + 1.0)).abs() < 1e-9);
        // (3 GB in 2 s, 1.5 GB/s measured: 4 s for the 6 GB left)
        assert!((left(&check(3_000_000_000, 2.0), T) - (4.0 + 20.0 + 14.0 + 1.0)).abs() < 1e-9);
        // (a slower disk, 1 GB in 2 s: 16 s left)
        assert!((left(&check(1_000_000_000, 2.0), T) - (16.0 + 35.0)).abs() < 1e-9);
    }

    #[test]
    fn the_decode_counts_down_and_keeps_half_a_second() {
        assert_eq!(left(&Progress { in_stage: 0.25, ..at(Stage::Decode, 0, 0.0, vec![]) }, T), 0.75);
        assert_eq!(left(&Progress { in_stage: 3.0, ..at(Stage::Decode, 0, 0.0, vec![]) }, T), 0.5);
    }

    #[test]
    fn the_remembered_times_move_halfway_to_each_measured_picture_and_read_back() {
        let learnt = T.learn(Times { first: f64::NAN, before: 3.0, step_per_mp: 1.0, decode_per_mp: f64::NAN });
        assert_eq!(learnt, Times { first: 20.0, before: 4.0, step_per_mp: 1.5, decode_per_mp: 1.0 });
        assert_eq!(Times::read(&learnt.line()), Some(learnt));
        assert_eq!(Times::read("1 2 3"), None);
        assert_eq!(Times::read("1 -2 3 4"), None);
        assert_eq!(Times::read("1 2 3 1e9"), None);
    }
}
