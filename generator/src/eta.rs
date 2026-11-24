//! How long a picture has left: the live ETA the editor's progress bar
//! shows (brickloft-notes/generator-research.md, "The live ETA").
//!
//! A picture is four stages: loading the models, reading the prompt (the
//! text encoder), the sampling steps, and decoding. The steps are most of
//! the time once the models are loaded, and each takes about the same, so
//! once two are done the mean of the steps after the first (which carries
//! the warm-up) times the steps left is a close estimate. Before then, and
//! for the stages that have no steps of their own, the estimate is the
//! time those stages took last time on this computer ([`Times`], kept in
//! the generator's folder), scaled to the picture's pixels; on the first
//! picture ever it is a prior for the device ([`Times::prior`]).

/// The stages of a picture, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Load,
    Encode,
    Picture,
    Decode,
}

impl Stage {
    /// The stage's name in the protocol (the editor's `generator::stage`).
    pub fn name(self) -> &'static str {
        match self {
            Stage::Load => "load",
            Stage::Encode => "encode",
            Stage::Picture => "picture",
            Stage::Decode => "decode",
        }
    }
}

/// What a picture's stages took, for the next estimate: everything before
/// the first step (loading and reading the prompt), a step per megapixel,
/// and the decode per megapixel. Seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Times {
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

impl Times {
    /// The estimate before anything was measured on this computer. CUDA is
    /// the RTX 4060 Ti's measured times (docs/generator.md, Hardware),
    /// rounded up; Vulkan twice that; the processor the 5800X3D's.
    pub fn prior(kind: Kind) -> Times {
        let cuda = Times { before: 6.0, step_per_mp: 1.6, decode_per_mp: 2.0 };
        match kind {
            Kind::Cuda => cuda,
            Kind::Vulkan => Times { before: 8.0, step_per_mp: 2.0 * cuda.step_per_mp, decode_per_mp: 2.0 * cuda.decode_per_mp },
            Kind::Cpu => Times { before: 30.0, step_per_mp: 300.0, decode_per_mp: 60.0 },
        }
    }

    /// These times moved toward a picture's measured ones: halfway, so one
    /// slow picture (the first, reading the models from disk) does not
    /// set the next estimate alone.
    pub fn learn(self, measured: Times) -> Times {
        let mix = |a: f64, b: f64| if b.is_finite() && b > 0.0 { 0.5 * a + 0.5 * b } else { a };
        Times { before: mix(self.before, measured.before), step_per_mp: mix(self.step_per_mp, measured.step_per_mp), decode_per_mp: mix(self.decode_per_mp, measured.decode_per_mp) }
    }

    /// As a line for the times file: three numbers.
    pub fn line(&self) -> String {
        format!("{} {} {}", self.before, self.step_per_mp, self.decode_per_mp)
    }

    /// From [`Times::line`]'s line, if it is three positive numbers under a day.
    pub fn read(line: &str) -> Option<Times> {
        let v: Vec<f64> = line.split_whitespace().map(|w| w.parse().ok()).collect::<Option<_>>()?;
        (v.len() == 3 && v.iter().all(|x| x.is_finite() && *x > 0.0 && *x < 86_400.0)).then(|| Times { before: v[0], step_per_mp: v[1], decode_per_mp: v[2] })
    }
}

/// Where a picture has got: its stage, the stage's count done and of, the
/// seconds since the picture began and since the stage began, the
/// seconds each finished step took, and the picture's megapixels and
/// steps.
#[derive(Clone, Debug, PartialEq)]
pub struct Progress {
    pub stage: Stage,
    pub done: u64,
    pub of: u64,
    pub elapsed: f64,
    pub steps_taken: Vec<f64>,
    pub megapixels: f64,
    pub steps: u64,
}

/// The seconds a step takes, from the steps done where there are two or
/// more (the first left out, as it carries the warm-up), else from `times`.
pub fn step_seconds(p: &Progress, times: Times) -> f64 {
    if p.steps_taken.len() >= 2 {
        let rest = &p.steps_taken[1..];
        rest.iter().sum::<f64>() / rest.len() as f64
    } else {
        times.step_per_mp * p.megapixels
    }
}

/// Seconds left for the picture at `p`, estimated with `times`.
pub fn left(p: &Progress, times: Times) -> f64 {
    let step = step_seconds(p, times);
    let decode = times.decode_per_mp * p.megapixels;
    let secs = match p.stage {
        // (what is left of the time before the first step, at least a second while not there)
        Stage::Load | Stage::Encode => (times.before - p.elapsed).max(1.0) + p.steps as f64 * step + decode,
        Stage::Picture => p.of.saturating_sub(p.done) as f64 * step + decode,
        Stage::Decode => (decode * 0.5).max(0.5),
    };
    secs.max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(stage: Stage, done: u64, elapsed: f64, steps_taken: Vec<f64>) -> Progress {
        Progress { stage, done, of: 8, elapsed, steps_taken, megapixels: 1.0, steps: 8 }
    }

    #[test]
    fn the_step_time_is_the_mean_after_the_first_step_once_two_are_done() {
        let times = Times { before: 5.0, step_per_mp: 2.0, decode_per_mp: 1.0 };
        // (one step done: the first carries the warm-up, so the remembered time is used)
        assert_eq!(step_seconds(&at(Stage::Picture, 1, 9.0, vec![4.0]), times), 2.0);
        // (three done: the mean of the second and third)
        assert_eq!(step_seconds(&at(Stage::Picture, 3, 9.0, vec![4.0, 1.0, 1.5]), times), 1.25);
        // 5 steps left at 1.25 s, and the decode
        assert_eq!(left(&at(Stage::Picture, 3, 9.0, vec![4.0, 1.0, 1.5]), times), 5.0 * 1.25 + 1.0);
    }

    #[test]
    fn before_the_steps_the_eta_counts_down_the_remembered_load_and_all_eight_steps() {
        let times = Times { before: 5.0, step_per_mp: 2.0, decode_per_mp: 1.0 };
        assert_eq!(left(&at(Stage::Load, 0, 0.0, vec![]), times), 5.0 + 16.0 + 1.0);
        assert_eq!(left(&at(Stage::Encode, 0, 3.0, vec![]), times), 2.0 + 16.0 + 1.0);
        // (a load slower than remembered keeps a second in hand rather than reaching zero)
        assert_eq!(left(&at(Stage::Load, 0, 30.0, vec![]), times), 1.0 + 16.0 + 1.0);
        // (scaled to the picture's pixels: a quarter megapixel takes a quarter of the steps' time)
        let small = Progress { megapixels: 0.25, ..at(Stage::Load, 0, 0.0, vec![]) };
        assert_eq!(left(&small, times), 5.0 + 4.0 + 0.25);
    }

    #[test]
    fn the_remembered_times_move_halfway_to_each_measured_picture_and_read_back() {
        let t = Times { before: 10.0, step_per_mp: 2.0, decode_per_mp: 1.0 };
        let learnt = t.learn(Times { before: 4.0, step_per_mp: 1.0, decode_per_mp: f64::NAN });
        assert_eq!(learnt, Times { before: 7.0, step_per_mp: 1.5, decode_per_mp: 1.0 });
        assert_eq!(Times::read(&learnt.line()), Some(learnt));
        assert_eq!(Times::read("1 2"), None);
        assert_eq!(Times::read("1 -2 3"), None);
        assert_eq!(Times::read("1 2 1e9"), None);
    }
}
