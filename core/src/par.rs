//! Work shared out over the processor's cores, with the results in the
//! order one core would have made them.
//!
//! A build is many pieces of work that do not depend on one another: the
//! layers of cells a measurement looks at, the rows of an outline's samples,
//! the stones of a path. [`Threads::map_ranges`] hands such pieces to several
//! threads and gives their results back in the order of the pieces, so what
//! is built from them is the same, bit for bit, on one thread or sixteen.
//! Nothing here lets the order threads happen to finish in reach a result.
//!
//! The rules for whoever calls it:
//!
//! - the work for one item must not depend on the work for another;
//! - whole numbers may be added up across pieces in any grouping, but sums
//!   of `f64` are not the same in every grouping, so those are added up by
//!   the caller, item by item, in order;
//! - work that does depend on what came before (a stone that must keep clear
//!   of the stones already laid) stays on one thread, after the part of it
//!   that does not has been done here.
//!
//! The threads are the standard library's scoped threads, started for one
//! call and joined before it returns:
//! <https://doc.rust-lang.org/std/thread/fn.scope.html>
//! A pool of threads kept between builds would save their starting, which
//! was measured at 50 to 100 microseconds a thread on a Windows desktop
//! with 16 logical cores (`spawn_cost` in core/examples/measure_core), three
//! quarters of a millisecond for all sixteen. The builds worth sharing out
//! take tens to hundreds of milliseconds, so a pool would save a few
//! hundredths of them, and would be state kept alive between builds, with
//! its own shutting down and its own behaviour when a piece of work panics.
//! What the starting costs is kept small the other way: work is shared out
//! only where each thread's part of it is several times longer than the
//! thread takes to start (see `least` in [`Threads::map_ranges`]). The `rayon` crate does all of
//! this well and was not taken either: the fitting crate depends on one
//! vector-maths crate and compiles in seconds, and what is needed of rayon
//! here is the hundred lines below.
//!
//! The browser build has no threads (`wasm32-unknown-unknown` cannot start
//! one), so there every call does its work in place on the one thread.
//!
//! Work shared out here is also what moves a progress bar (see
//! [`crate::progress`]): each piece a thread finishes is a step of the
//! current stage's share of the bar, and before taking a piece each thread
//! looks whether the work has been asked to stop. Both are a counter and a
//! flag read once a piece, so a build with a bar costs what one without
//! does, and makes the same bricks.

use std::ops::Range;

/// How many threads a build may use, decided once where the build starts
/// and handed down to whatever shares work out.
///
/// It is a value passed down, not a setting read where the work is done,
/// for two reasons. The number of cores is asked of the system once a build
/// and not once a call (on Linux the question reads files). And a test can
/// build the same form with one thread and with several and compare the two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Threads {
    count: usize,
    /// share out however little work there is (see [`Threads::forced`])
    always: bool,
}

impl Threads {
    /// One thread: everything is done in place, in order.
    pub const ONE: Threads = Threads { count: 1, always: false };

    /// As many threads as the machine has cores to run them on; one where
    /// that cannot be found out, and in the browser.
    /// <https://doc.rust-lang.org/std/thread/fn.available_parallelism.html>
    pub fn available() -> Threads {
        #[cfg(not(target_arch = "wasm32"))]
        let count = std::thread::available_parallelism().map_or(1, |n| n.get());
        #[cfg(target_arch = "wasm32")]
        let count = 1;
        Threads { count, always: false }
    }

    /// At most `count` threads, used only where there is enough work for
    /// them to pay for their starting.
    pub fn at_most(count: usize) -> Threads {
        Threads { count: count.max(1), always: false }
    }

    /// `count` threads used for any work at all, however small: for tests,
    /// which compare what several threads build with what one does, on
    /// forms too small to be worth sharing out otherwise.
    pub fn forced(count: usize) -> Threads {
        Threads { count: count.max(1), always: true }
    }

    /// The most threads that will be used.
    pub fn count(self) -> usize {
        self.count
    }

    /// How many threads `len` items are worth, if `least` of them are the
    /// fewest worth a thread of their own.
    fn worth(self, len: usize, least: usize) -> usize {
        if cfg!(target_arch = "wasm32") {
            return 1;
        }
        let most = if self.always { len } else { len / least.max(1) };
        self.count.min(most).max(1)
    }

    /// `work` done on each of several ranges that together are `0..len`,
    /// with the results in the order of the ranges.
    ///
    /// `least` is the fewest items worth giving a thread of their own: the
    /// number whose work takes about half a millisecond, five to ten times
    /// the 50 to 100 microseconds starting a thread was measured to cost.
    /// Each place that calls this says how long one of its items was
    /// measured to take. With fewer than twice `least`, `work` is called
    /// once, on this thread, for the whole range; with more, there is a
    /// thread for every `least` items, up to the number of cores.
    ///
    /// Where the ranges fall depends on the number of threads, so `work`
    /// must give results that do not depend on that once they are put end
    /// to end (see the rules at the top of this file).
    ///
    /// The items are cut into more ranges than there are threads, four to
    /// a thread, and each thread takes the next range not yet taken. Cut
    /// into one range a thread, a form with most of its surface at one end
    /// of the range of items kept one thread busy while the rest had
    /// finished. Which thread does which range is then left to chance, and
    /// does not matter: each result is put back in its range's place.
    pub fn map_ranges<R: Send>(self, len: usize, least: usize, work: impl Fn(Range<usize>) -> R + Sync) -> Vec<R> {
        let threads = self.worth(len, least);
        if threads <= 1 {
            // (work too small to share out is too small to show on a bar, but a build asked to stop stops here too)
            crate::progress::check();
            return vec![work(0..len)];
        }
        self.share(len, threads, &work)
    }

    #[cfg(target_arch = "wasm32")]
    fn share<R: Send>(self, len: usize, _threads: usize, work: &(impl Fn(Range<usize>) -> R + Sync)) -> Vec<R> {
        vec![work(0..len)]
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn share<R: Send>(self, len: usize, threads: usize, work: &(impl Fn(Range<usize>) -> R + Sync)) -> Vec<R> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let pieces = (threads * 4).min(len);
        // piece `k` of `pieces`: as near equal as whole numbers allow
        let range = |k: usize| k * len / pieces..(k + 1) * len / pieces;
        // The next piece nobody has taken: one number, counted up. A queue
        // of pieces behind a lock would do the same with more to go wrong.
        // https://doc.rust-lang.org/std/sync/atomic/struct.AtomicUsize.html#method.fetch_add
        let next = AtomicUsize::new(0);
        // The progress bar's share for this work, if it has one: moved on
        // by each piece finished, out of all of them (see `progress`). Each
        // thread works with it quiet, so that work shared out again inside
        // a piece does not move the bar for the whole share.
        let span = crate::progress::current();
        let finished = AtomicUsize::new(0);
        let take = || {
            crate::progress::within(span.as_ref().map(|s| s.quiet()), || {
                let mut done: Vec<(usize, R)> = Vec::new();
                loop {
                    if let Some(span) = &span {
                        span.check();
                    }
                    // (`Relaxed`: only the count itself is shared, and each number is handed out once whatever the ordering)
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    if k >= pieces {
                        return done;
                    }
                    done.push((k, work(range(k))));
                    if let Some(span) = &span {
                        span.reach((finished.fetch_add(1, Ordering::Relaxed) + 1) as f64 / pieces as f64);
                    }
                }
            })
        };
        let mut results: Vec<Option<R>> = (0..pieces).map(|_| None).collect();
        #[cfg(any(test, feature = "meter"))]
        let meter = meter::current();
        std::thread::scope(|scope| {
            // this thread works too, so one fewer is started
            // (in a test, each thread's processor time is counted to the meter the caller set, if any: see `meter`)
            #[cfg(any(test, feature = "meter"))]
            let started = || {
                let _counted = meter::Counted::start(meter.clone());
                take()
            };
            #[cfg(not(any(test, feature = "meter")))]
            let started = take;
            let others: Vec<_> = (1..threads).map(|_| scope.spawn(started)).collect();
            let mine = take();
            let theirs = others.into_iter().flat_map(|thread| match thread.join() {
                Ok(done) => done,
                // a panic in the work is the caller's panic, as it would have been on one thread
                Err(panic) => std::panic::resume_unwind(panic),
            });
            for (k, result) in mine.into_iter().chain(theirs) {
                results[k] = Some(result);
            }
        });
        results.into_iter().map(|r| r.expect("every piece is taken once")).collect()
    }

    /// `work` done for each of `0..len`, with the results in that order.
    /// `least` is as for [`Threads::map_ranges`].
    pub fn map<T: Send>(self, len: usize, least: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
        let mut parts = self.map_ranges(len, least, |range| range.map(&work).collect::<Vec<T>>());
        if parts.len() == 1 {
            return parts.pop().unwrap_or_default();
        }
        let mut all = Vec::with_capacity(len);
        for part in parts {
            all.extend(part);
        }
        all
    }
}

/// The processor time the calling thread has used, in the units of the
/// processor's time-stamp counter, where the system tells it (Windows on
/// x86-64); `None` elsewhere. [`cycles_a_nanosecond`] turns it into time.
///
/// `QueryThreadCycleTime` adds up the counter's advance over each stretch
/// the thread runs, read as it is switched in and out, so it is exact to
/// the switch and does not grow while the thread waits for a core. The
/// other way, `GetThreadTimes`, moves in whole ticks of the system's
/// clock, 15.6 ms, each given to whichever thread is running when it
/// falls: right on average over seconds, but a piece of work of a few
/// milliseconds reads as none or as several ticks. Both the frame times
/// (`thread_ms`, editor/src/timing.rs) and [`meter`] count by this one.
/// The counter runs at a fixed rate whatever the cores' own clocks do (an
/// invariant counter, which Windows' own clock is built on), and the
/// count is in its units: a thread spinning 2 s on a quiet machine
/// counted 97 to 99 hundredths of the counter's advance over the spin,
/// the rest being the core lent to other work (scratch probe, 2026-11-22),
/// where the core's own cycles, at up to 4.5 GHz against the counter's
/// 3.4 (a Ryzen 7 5800X3D), would have counted a third more.
/// <https://learn.microsoft.com/en-us/windows/win32/api/realtimeapiset/nf-realtimeapiset-querythreadcycletime>
pub fn thread_cycles() -> Option<u64> {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetCurrentThread() -> *mut std::ffi::c_void;
            fn QueryThreadCycleTime(thread: *mut std::ffi::c_void, cycles: *mut u64) -> i32;
        }
        let mut cycles = 0u64;
        // SAFETY: the pseudo-handle of the calling thread, always valid, and a pointer to a u64 that lives across the call
        let ok = unsafe { QueryThreadCycleTime(GetCurrentThread(), &mut cycles) };
        (ok != 0).then_some(cycles)
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        None
    }
}

/// The time-stamp counter's counts a nanosecond, which turn
/// [`thread_cycles`] into time; `None` where those are not told.
///
/// The system does not say the rate, so it is measured, once a run, from
/// the counter and the clock (`Instant`, which on Windows is the
/// performance counter) 20 ms apart. Measured once and kept, the same rate
/// turns both ends of a piece of work into time, so a difference of two
/// readings is the counts between them at that rate. A rate measured anew
/// at each reading would move a little each time, and over a thread that
/// had run for seconds a move of a ten-thousandth is milliseconds. Each
/// end is read as the counter, the clock, and the counter again, kept only
/// when the two counter readings are close (a few microseconds): a thread
/// switched out between them would put the counter and the clock apart.
/// So the rate is right to a few parts in ten thousand, which is that of
/// whatever is measured with it. The 20 ms are spent once, on the first
/// thread that asks, asleep, before anything that asks is measured.
/// <https://learn.microsoft.com/en-us/windows/win32/sysinfo/acquiring-high-resolution-time-stamps>
pub fn cycles_a_nanosecond() -> Option<f64> {
    #[cfg(all(windows, target_arch = "x86_64"))]
    {
        use std::sync::OnceLock;
        use std::time::{Duration, Instant};
        static RATE: OnceLock<Option<f64>> = OnceLock::new();
        *RATE.get_or_init(|| {
            thread_cycles()?;
            // SAFETY: reading the time-stamp counter has no preconditions on x86-64
            let counter = || unsafe { std::arch::x86_64::_rdtsc() };
            let read = || {
                let mut last = (0, Instant::now());
                for _ in 0..1000 {
                    let (before, clock, after) = (counter(), Instant::now(), counter());
                    last = (before / 2 + after / 2, clock);
                    if after.wrapping_sub(before) < 20_000 {
                        break;
                    }
                }
                last
            };
            let (from, from_clock) = read();
            std::thread::sleep(Duration::from_millis(20));
            let (to, to_clock) = read();
            let nanos = to_clock.duration_since(from_clock).as_nanos() as f64;
            (to > from && nanos > 0.0).then(|| (to - from) as f64 / nanos)
        })
    }
    #[cfg(not(all(windows, target_arch = "x86_64")))]
    {
        None
    }
}

/// A test's measure of the processor time a build takes, on every thread
/// it shares work out to: what a timing test holds to its bound.
///
/// The time on the clock (`Instant`) is what a player waits, but in a
/// test it is also how busy the machine is: the tests run many at once,
/// often while something else compiles, and a build whose threads wait
/// for a core took two and three times as long as alone and failed its
/// bound (`a_giant_mushroom_builds_in_a_few_seconds` most often). The
/// processor time a thread is given is the same however long it waits,
/// so a bound on it fails when the work itself grows, not the queue.
///
/// Each thread [`Threads::map_ranges`] starts adds its own processor
/// time, at its end, to the meter of the thread that started it (a
/// thread-local, passed on as `progress::current` is), and the caller
/// adds its own. A thread's processor time is asked of the system:
/// - Windows on x86-64: [`thread_cycles`], the time-stamp counter's
///   advance while the thread ran, turned into time by
///   [`cycles_a_nanosecond`]. It is exact to the switch, so a press of a
///   fraction of a millisecond reads as that.
/// - Windows elsewhere (and on x86-64 if the counter cannot be read):
///   `GetThreadTimes`, from kernel32, which the program links already.
///   It counts in whole ticks of the system clock, 15.6 ms, each given to
///   the thread running when it falls: right on average, so a test there
///   needs some hundreds of milliseconds of work to read it to a tenth.
///   <https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getthreadtimes>
///   It read 453 ms of a 2 s spin that the counter put at 320 ms, with a
///   build on every core (scratch probe, 2026-11-22).
/// - Linux: the first number of `/proc/thread-self/schedstat`, the
///   nanoseconds the thread has run.
///   <https://docs.kernel.org/scheduler/sched-stats.html>
/// - Elsewhere, the time on the clock of the caller's thread alone.
///
/// What it cannot leave out is a busy machine's effect on the work
/// itself: a core shared with another thread of the same core
/// (hyper-threading), and the cache and memory all the cores share, make
/// the same work take more of the thread's time. `least` of a few runs
/// is the run that lost least to them.
///
/// The editor's tests have it by the `meter` feature, which nothing but
/// their build switches on.
#[cfg(any(test, feature = "meter"))]
pub mod meter {
    use std::cell::RefCell;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    thread_local! {
        static METER: RefCell<Option<Arc<AtomicU64>>> = const { RefCell::new(None) };
    }

    /// The meter this thread's work is counted to, if any.
    pub(crate) fn current() -> Option<Arc<AtomicU64>> {
        METER.with(|m| m.borrow().clone())
    }

    /// This thread's processor time so far, in nanoseconds; `None` where
    /// the system cannot say. (The whole of a meter's readings come one
    /// way: a counter that can be read once can be read every time.)
    pub fn thread_time() -> Option<u64> {
        if let (Some(cycles), Some(rate)) = (super::thread_cycles(), super::cycles_a_nanosecond()) {
            return Some((cycles as f64 / rate) as u64);
        }
        #[cfg(windows)]
        {
            #[repr(C)]
            #[derive(Default)]
            struct FileTime {
                low: u32,
                high: u32,
            }
            #[link(name = "kernel32")]
            extern "system" {
                fn GetCurrentThread() -> *mut std::ffi::c_void;
                fn GetThreadTimes(thread: *mut std::ffi::c_void, created: *mut FileTime, ended: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
            }
            let (mut created, mut ended, mut kernel, mut user) = Default::default();
            // SAFETY: the pseudo-handle of the calling thread, always valid, and four places to write to
            let ok = unsafe { GetThreadTimes(GetCurrentThread(), &mut created, &mut ended, &mut kernel, &mut user) };
            // (each in hundreds of nanoseconds)
            let hundreds = |t: &FileTime| (t.high as u64) << 32 | t.low as u64;
            (ok != 0).then(|| (hundreds(&kernel) + hundreds(&user)) * 100)
        }
        #[cfg(target_os = "linux")]
        {
            let text = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
            text.split_whitespace().next()?.parse().ok()
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        {
            None
        }
    }

    /// This thread counting its processor time to a meter until dropped,
    /// and handing the meter on to any thread it starts; then the meter it
    /// had before is put back.
    pub(crate) struct Counted {
        counting: Option<(Arc<AtomicU64>, u64)>,
        before: Option<Arc<AtomicU64>>,
    }

    impl Counted {
        pub(crate) fn start(meter: Option<Arc<AtomicU64>>) -> Counted {
            let before = METER.with(|m| m.replace(meter.clone()));
            Counted { counting: meter.zip(thread_time()), before }
        }
    }

    impl Drop for Counted {
        fn drop(&mut self) {
            if let Some((meter, from)) = &self.counting {
                meter.fetch_add(thread_time().unwrap_or(*from).saturating_sub(*from), Ordering::Relaxed);
            }
            METER.with(|m| *m.borrow_mut() = self.before.take());
        }
    }

    /// `work` done, and the processor time it took on every thread it
    /// shared out to; where a thread's time cannot be asked, the time on
    /// the clock.
    pub fn processor_time<R>(work: impl FnOnce() -> R) -> (R, Duration) {
        let total = Arc::new(AtomicU64::new(0));
        let clock = std::time::Instant::now();
        let out = {
            let _counted = Counted::start(Some(total.clone()));
            work()
        };
        let nanos = match thread_time() {
            Some(_) => total.load(Ordering::Relaxed),
            None => clock.elapsed().as_nanos() as u64,
        };
        (out, Duration::from_nanos(nanos))
    }

    /// The least processor time of `runs` goes of `work` (see
    /// [`processor_time`]): what is left of a run's time when the machine
    /// is busy is the cache and the memory it shares, and the least of
    /// several is the run that lost least to them.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn least<R>(runs: usize, mut work: impl FnMut() -> R) -> Duration {
        (0..runs.max(1)).map(|_| processor_time(|| std::hint::black_box(work())).1).min().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The meter counts the work of every thread a build shares out to,
    /// work shared out again inside a thread among them, and not the time
    /// spent waiting.
    #[test]
    #[cfg(any(windows, target_os = "linux"))]
    fn the_meter_counts_every_thread_and_not_waiting() {
        // (spinning until the thread itself has had the time: a spin by the clock would count less on a busy machine)
        let spin = |ms: u64| {
            let from = meter::thread_time().unwrap();
            while meter::thread_time().unwrap() - from < ms * 1_000_000 {
                std::hint::spin_loop();
            }
        };
        // (counted in the time-stamp counter's units, the readings are exact to a thread's switching; in the
        // system clock's ticks of 15.6 ms, a thread is counted up to a tick over or under, see `meter`)
        let precise = thread_cycles().is_some();
        let ((), slept) = meter::processor_time(|| std::thread::sleep(std::time::Duration::from_millis(300)));
        let most = if precise { 1 } else { 40 };
        assert!(slept.as_millis() < most, "a sleep of 300 ms measured {slept:?}");
        // four pieces of 150 ms on four threads (the caller's one of them), one of them shared out again over two
        let ((), four) = meter::processor_time(|| {
            Threads::forced(4).map(4, 1, |i| {
                if i == 0 {
                    Threads::forced(2).map(2, 1, |_| spin(150));
                } else {
                    spin(150);
                }
            });
        });
        // (750 ms in all, and the starting of four threads; in ticks, each thread stops at its first tick past 150 ms, so up to 16 ms over each)
        let near = if precise { 749..760 } else { 700..900 };
        assert!(near.contains(&four.as_millis()), "750 ms of work on five threads measured {four:?}");
    }

    #[test]
    fn results_are_in_order_whatever_the_number_of_threads() {
        let serial: Vec<u64> = (0..1000u64).map(|i| i * i % 37).collect();
        for count in [1, 2, 3, 7, 16, 64] {
            assert_eq!(Threads::forced(count).map(1000, 1, |i| (i * i % 37) as u64), serial, "{count} threads");
            let ranges = Threads::forced(count).map_ranges(1000, 1, |r| r);
            assert_eq!(ranges.first().map(|r| r.start), Some(0));
            assert_eq!(ranges.last().map(|r| r.end), Some(1000));
            assert!(ranges.windows(2).all(|pair| pair[0].end == pair[1].start), "{count} threads: the ranges do not follow on: {ranges:?}");
        }
    }

    #[test]
    fn results_are_in_order_when_no_thread_does_two_items_running() {
        // The test above passes with the results left in the order the
        // threads hand them back, if one thread happens to do all the work
        // before another has started, as it does for work this small. Here
        // an item is not finished until the item after it has been started,
        // which only another thread can do: so no thread does two items
        // running, and the order the threads hand results back in is never
        // the order of the items.
        use std::sync::atomic::{AtomicUsize, Ordering};
        for count in [2, 3, 8] {
            // (few enough items that each is a range of its own)
            let len = count * 3;
            let started = AtomicUsize::new(0);
            let found = Threads::forced(count).map(len, 1, |i| {
                started.fetch_max(i, Ordering::SeqCst);
                while i + 1 < len && started.load(Ordering::SeqCst) <= i {
                    std::hint::spin_loop();
                }
                i
            });
            assert_eq!(found, (0..len).collect::<Vec<_>>(), "{count} threads");
        }
    }

    #[test]
    fn little_work_is_not_shared_out() {
        // under twice the least worth a thread: one call, on this thread
        let here = std::thread::current().id();
        let ranges = Threads::at_most(8).map_ranges(199, 100, |r| (r, std::thread::current().id()));
        assert_eq!(ranges, vec![(0..199, here)]);
        assert!(Threads::at_most(8).map_ranges(800, 100, |r| r).len() > 1);
        assert_eq!(Threads::ONE.map_ranges(800, 1, |r| r), vec![0..800]);
        // nothing at all is still one (empty) range, and no items
        assert_eq!(Threads::forced(4).map_ranges(0, 1, |r| r), vec![0..0]);
        assert_eq!(Threads::forced(4).map(0, 1, |i| i), Vec::<usize>::new());
    }
}
