//! Long work under way, shown as a progress bar over the view and told to
//! Claude by the `get_jobs` tool.
//!
//! The user asked (2026-11-18): "Any operation that could be expensive
//! should bring up a progress bar." What is under way is not kept in a
//! list of its own. Each kind of work already has its place in the
//! [`State`](crate::state::State) (a build behind the window, the plants
//! waiting for their bricks, a search for the best fit), and the list is
//! made from those places when it is wanted ([`State::jobs`]). A list kept
//! beside them would have to be told whenever one of them starts or ends,
//! and a job it was not told had ended would stay on the screen.
//!
//! [`State::jobs`]: crate::state::State::jobs

use brickloft_core::progress::Progress;
use std::sync::Arc;

/// How long a job has to have run before its bar is shown, in
/// milliseconds: a quarter of a second, so that an edit that is quick,
/// which nearly every edit is, never flashes a bar.
pub const SHOWN_AFTER_MS: f64 = 250.0;

/// What a job's Cancel button does: each kind of job is put back in its
/// own way (see `State::cancel`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cancel {
    /// stop building the form being edited, and put the form back as its
    /// bricks on screen show it
    Build,
    /// take back the Randomize that set the plants down
    Plants,
    /// stop the search for the best fit, leaving the form as it was
    Search,
    /// stop opening a mesh file, adding nothing
    Mesh,
    /// stop writing a report, writing nothing
    Report,
    /// stop copying the bricks, leaving the clipboard as it was
    Copy,
    /// stop saving the bricks as a world, leaving the worlds folder as it was
    World,
}

impl Cancel {
    /// The word MCP's `cancel_job` takes for it.
    pub fn word(self) -> &'static str {
        match self {
            Cancel::Build => "build",
            Cancel::Plants => "plants",
            Cancel::Search => "search",
            Cancel::Mesh => "mesh",
            Cancel::Report => "report",
            Cancel::Copy => "copy",
            Cancel::World => "world",
        }
    }

    pub fn of_word(word: &str) -> Option<Cancel> {
        [Cancel::Build, Cancel::Plants, Cancel::Search, Cancel::Mesh, Cancel::Report, Cancel::Copy, Cancel::World].into_iter().find(|c| c.word() == word)
    }
}

/// One piece of work under way.
#[derive(Clone, Debug)]
pub struct Job {
    /// what it is, as the bar names it: "Building the oak"
    pub name: String,
    /// when it began, by `crate::now_ms`
    pub began_ms: f64,
    /// how far it has got, which the work moves on as it goes
    pub progress: Arc<Progress>,
    /// what its Cancel button does; `None` where it cannot be stopped
    /// without leaving the workspace other than it was
    pub cancel: Option<Cancel>,
}

impl Job {
    /// The words on its bar: its name, its stage where it has one, and
    /// how far it has got where that is known ("Building the oak: fitting,
    /// 40%"), or an ellipsis where it is not.
    pub fn told(&self) -> String {
        let stage = self.progress.stage();
        let staged = if stage == brickloft_core::progress::Stage::Starting { self.name.clone() } else { format!("{}: {}", self.name, stage.word()) };
        match self.progress.fraction() {
            Some(done) => format!("{staged}, {:.0}%", done * 100.0),
            None => format!("{staged}..."),
        }
    }
}

/// The job whose bar is shown at `now_ms`, if any: of those that have run
/// for [`SHOWN_AFTER_MS`], the one that has run longest. One bar, and not
/// a stack of them: two jobs at once are rare (a build of the form being
/// edited while plants are built behind it), and the longest is the one
/// the user has waited for.
pub fn shown(jobs: &[Job], now_ms: f64) -> Option<&Job> {
    jobs.iter().filter(|job| now_ms - job.began_ms >= SHOWN_AFTER_MS).min_by(|a, b| a.began_ms.total_cmp(&b.began_ms))
}

/// Where the moving part of a bar whose fraction is not known stands at
/// `seconds`: the left end of a block a quarter of the bar wide, which
/// goes back and forth across it once every two seconds.
pub fn sweep(seconds: f64) -> f32 {
    let phase = (seconds / 2.0).fract();
    let there_and_back = if phase < 0.5 { phase * 2.0 } else { 2.0 - phase * 2.0 };
    (there_and_back * 0.75) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(name: &str, began_ms: f64) -> Job {
        Job { name: name.into(), began_ms, progress: Progress::new(), cancel: None }
    }

    #[test]
    fn a_quick_job_never_shows_a_bar_and_a_slow_one_does_after_a_quarter_second() {
        // a frame loop at 60 a second, by a clock that is only numbers
        let quick = [job("Building the cube", 1000.0)];
        let frames = |jobs: &[Job], until: f64| (0..).map(|n| 1000.0 + n as f64 * 16.7).take_while(|t| *t < until).filter(|t| shown(jobs, *t).is_some()).count();
        // done in 200 ms: no frame of those 200 shows it
        assert_eq!(frames(&quick, 1200.0), 0);
        // one that runs a second is shown from 250 ms on, and not before
        let slow = [job("Building the oak", 1000.0)];
        assert!(shown(&slow, 1249.0).is_none());
        assert_eq!(shown(&slow, 1250.0).map(|j| j.name.as_str()), Some("Building the oak"));
        // (from the frame at 1250.5 ms to the one at 1985.3)
        assert_eq!(frames(&slow, 2000.0), 45);
    }

    #[test]
    fn of_several_the_longest_running_is_shown() {
        let jobs = [job("Building the plants", 500.0), job("Building the oak", 200.0), job("Finding the best fit", 900.0)];
        assert_eq!(shown(&jobs, 1000.0).map(|j| j.name.as_str()), Some("Building the oak"));
        assert!(shown(&[], 1000.0).is_none());
    }

    #[test]
    fn a_bar_says_its_stage_and_how_far_it_has_got_or_that_it_does_not_know() {
        let mut building = job("Building the oak", 0.0);
        assert_eq!(building.told(), "Building the oak...");
        building.progress.set_stage(brickloft_core::progress::Stage::Fitting);
        building.progress.reach(0.4);
        assert_eq!(building.told(), "Building the oak: fitting, 40%");
        building.cancel = Some(Cancel::Build);
        assert_eq!(Cancel::of_word(Cancel::Build.word()), Some(Cancel::Build));
        // the moving block stays on the bar
        assert!((0..400).map(|n| sweep(n as f64 * 0.01)).all(|at| (0.0..=0.75).contains(&at)));
    }
}
