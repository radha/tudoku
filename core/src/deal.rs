//! Difficulty levels and dealing puzzles that match them.
//!
//! A level is defined by the hardest technique a puzzle needs, as graded
//! by the human-style solver in `logic`. Every puzzle has exactly one
//! solution and can be finished by logic alone — no guessing, ever.

#[cfg(not(target_arch = "wasm32"))]
use std::num::NonZero;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, mpsc};
#[cfg(not(target_arch = "wasm32"))]
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rand::Rng;

use crate::logic::{self, Grade, Technique};
use crate::sudoku::{self, Board, CELLS};
use crate::time::Instant;

/// Five difficulty levels, ordered easy -> zen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
    Master,
    Zen,
}

impl Difficulty {
    pub const ALL: [Difficulty; 5] = [
        Difficulty::Easy,
        Difficulty::Medium,
        Difficulty::Hard,
        Difficulty::Master,
        Difficulty::Zen,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Difficulty::Easy => "Easy",
            Difficulty::Medium => "Medium",
            Difficulty::Hard => "Hard",
            Difficulty::Master => "Master",
            Difficulty::Zen => "Zen",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            Difficulty::Easy => "Warm-up: just singles",
            Difficulty::Medium => "Needs notes: pointing & pairs",
            Difficulty::Hard => "X-Wing, XY-Wing & rectangles",
            Difficulty::Master => "Big fish, wings & colouring",
            Difficulty::Zen => "Chains & sets",
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    /// Whether a puzzle whose hardest step is `hardest` belongs at this
    /// level.
    pub fn accepts(self, hardest: Technique) -> bool {
        level_of(hardest) == self
    }

    /// The level with this name (as shown and as saved).
    pub fn from_name(name: &str) -> Option<Difficulty> {
        Difficulty::ALL.into_iter().find(|d| d.name() == name)
    }

    /// The level a name from before the tutor (Easy, Medium, Hard, Expert,
    /// Zen) stands for now, keeping the same puzzles.
    pub fn from_legacy_name(name: &str) -> Option<Difficulty> {
        match name {
            "Easy" | "Medium" => Some(Difficulty::Easy),
            "Hard" => Some(Difficulty::Medium),
            "Expert" => Some(Difficulty::Hard),
            "Zen" => Some(Difficulty::Master),
            _ => None,
        }
    }

    /// The hardest technique this level's puzzles may need.
    fn ceiling(self) -> Technique {
        *Technique::ALL
            .iter()
            .rfind(|&&t| level_of(t) == self)
            .expect("every level has a technique")
    }

    /// How many cells to blank. The harder levels dig until no more cells
    /// can go, which leaves ~22-27 clues.
    fn holes(self) -> usize {
        match self {
            Difficulty::Easy => 50,
            _ => CELLS,
        }
    }
}

/// The level whose puzzles have `t` as their hardest step.
pub fn level_of(t: Technique) -> Difficulty {
    use Technique::*;
    match t {
        FullHouse | NakedSingle | HiddenSingle => Difficulty::Easy,
        Pointing | Claiming | NakedPair | HiddenPair | NakedTriple | HiddenTriple => {
            Difficulty::Medium
        }
        NakedQuad | HiddenQuad | XWing | Skyscraper | TwoStringKite | Crane | EmptyRectangle
        | XYWing | UniqueRectangle1 | UniqueRectangle2 | UniqueRectangle3 | UniqueRectangle4
        | HiddenRectangle => Difficulty::Hard,
        Swordfish | XYZWing | WWing | FinnedXWing | RemotePair | SimpleColouring | BugPlusOne
        | BugPlusN | Jellyfish | FinnedSwordfish | WXYZWing | FinnedJellyfish
        | ExtendedRectangle | UniqueLoop => Difficulty::Master,
        XChain | GroupedXChain | Medusa | XYChain | Aic | AlsXz | AlsXyWing | SueDeCoq
        | DeathBlossom | AicWithAls => Difficulty::Zen,
    }
}

/// A freshly dealt puzzle.
#[derive(Debug, Clone, Copy)]
pub struct Deal {
    pub puzzle: Board,
    pub solution: Board,
    pub grade: Grade,
}

impl Deal {
    pub fn givens(&self) -> usize {
        self.puzzle.iter().filter(|&&v| v != 0).count()
    }
}

/// One attempt: dig a random grid and grade it, giving up at the first step
/// harder than `ceiling`, so a puzzle that belongs higher up never runs the
/// hardest techniques.
fn attempt<R: Rng>(level: Difficulty, ceiling: Technique, rng: &mut R) -> Option<Deal> {
    let solution = sudoku::full_solution(rng);
    let puzzle = sudoku::dig(&solution, level.holes(), rng);
    let grade = logic::grade_within(&puzzle, ceiling)?;
    Some(Deal {
        puzzle,
        solution,
        grade,
    })
}

/// Deal a puzzle at `level`. Deterministic for a seeded `rng`.
pub fn deal<R: Rng>(level: Difficulty, rng: &mut R) -> Deal {
    loop {
        if let Some(deal) =
            attempt(level, level.ceiling(), rng).filter(|d| level.accepts(d.grade.hardest))
        {
            return deal;
        }
    }
}

/// How long a practice search keeps to the strategy's own level before it
/// also takes puzzles from harder ones.
const WIDEN_AFTER: Duration = Duration::from_secs(1);

/// One attempt at a puzzle for practising `t`: dig as `deal` does for `t`'s
/// level and keep the puzzle if its solve uses `t`. Narrow, the ceiling keeps
/// the hardest step at that level; wide, any level will do (which can only
/// be `t`'s or harder, since the solve uses `t`).
fn try_practice<R: Rng>(t: Technique, wide: bool, rng: &mut R) -> Option<Deal> {
    let level = level_of(t);
    let ceiling = if wide {
        *Technique::ALL.last().expect("there are techniques")
    } else {
        level.ceiling()
    };
    attempt(level, ceiling, rng).filter(|d| d.grade.uses(t))
}

#[cfg(not(target_arch = "wasm32"))]
/// Deal a puzzle for practising `t` on this thread: one that suits `t` at
/// its own level until `widen_at`, at any level after. `None` once `stop`
/// is set, which is looked at before every attempt.
pub fn practice<R: Rng>(
    t: Technique,
    rng: &mut R,
    widen_at: Instant,
    stop: &AtomicBool,
) -> Option<Deal> {
    while !stop.load(Ordering::Relaxed) {
        if let Some(deal) = try_practice(t, Instant::now() >= widen_at, rng) {
            return Some(deal);
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
/// A search for a puzzle to practise one technique, on every core. The
/// first worker to find one hands it over and stops the rest. A worker
/// that panics just drops out; the search fails only once none is left.
/// Dropping the search stops and joins every worker, each within one
/// attempt.
pub struct Search {
    technique: Technique,
    stop: Arc<AtomicBool>,
    found: mpsc::Receiver<Deal>,
    workers: Vec<JoinHandle<()>>,
}

/// How a search is going.
#[derive(Debug)]
pub enum Progress {
    /// Still looking.
    Waiting,
    /// A puzzle that suits.
    Found(Deal),
    /// Every worker stopped without one (they panicked, or none could be
    /// started): nothing more will come.
    Failed,
}

#[cfg(not(target_arch = "wasm32"))]
impl Search {
    /// Start searching for a puzzle that suits `t`: one worker per core,
    /// all widening together `WIDEN_AFTER` from now.
    pub fn start(t: Technique) -> Search {
        let cores = thread::available_parallelism().map_or(1, NonZero::get);
        Search::start_with(t, cores, |t, widen_at, stop| {
            practice(t, &mut rand::rng(), widen_at, stop)
        })
    }

    /// Start `workers` threads, each running `work(t, widen_at, stop)` and
    /// handing over what it finds. A thread that can't be started is left
    /// out, so this never panics.
    fn start_with<F>(t: Technique, workers: usize, work: F) -> Search
    where
        F: Fn(Technique, Instant, &AtomicBool) -> Option<Deal> + Send + Sync + 'static,
    {
        let stop = Arc::new(AtomicBool::new(false));
        let (send, found) = mpsc::channel();
        let widen_at = Instant::now() + WIDEN_AFTER;
        let work = Arc::new(work);
        let workers = (0..workers)
            .filter_map(|_| {
                let (stop, send, work) = (Arc::clone(&stop), send.clone(), Arc::clone(&work));
                let spawned = thread::Builder::new()
                    .name("practice".into())
                    .spawn(move || {
                        if let Some(deal) = work(t, widen_at, &stop) {
                            stop.store(true, Ordering::Relaxed);
                            // The search may already be gone.
                            let _ = send.send(deal);
                        }
                    });
                spawned.ok()
            })
            .collect();
        // Only the workers hold a sender now: once they have all stopped,
        // `poll` sees the channel close.
        drop(send);
        Search {
            technique: t,
            stop,
            found,
            workers,
        }
    }

    /// The technique this search is for.
    pub fn technique(&self) -> Technique {
        self.technique
    }

    /// How the search is going. Never waits.
    pub fn poll(&self) -> Progress {
        match self.found.try_recv() {
            Ok(deal) => Progress::Found(deal),
            Err(mpsc::TryRecvError::Empty) => Progress::Waiting,
            Err(mpsc::TryRecvError::Disconnected) => Progress::Failed,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for Search {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for worker in self.workers.drain(..) {
            // A worker that panicked has stopped all the same.
            let _ = worker.join();
        }
    }
}

/// How long one `SlicedSearch::poll` works before giving the page back.
#[cfg(any(target_arch = "wasm32", test))]
pub const SLICE: Duration = Duration::from_millis(8);

/// The same search without threads, for the browser: each `poll` works for
/// about `SLICE`, then hands control back. It widens `WIDEN_AFTER` after it
/// started, as the threaded search does, and never fails.
#[cfg(any(target_arch = "wasm32", test))]
pub struct SlicedSearch {
    technique: Technique,
    widen_at: Instant,
    slice: Duration,
}

#[cfg(any(target_arch = "wasm32", test))]
impl SlicedSearch {
    /// Start searching for a puzzle that suits `t`.
    pub fn start(t: Technique) -> SlicedSearch {
        SlicedSearch {
            technique: t,
            widen_at: Instant::now() + WIDEN_AFTER,
            slice: SLICE,
        }
    }

    /// The technique this search is for.
    pub fn technique(&self) -> Technique {
        self.technique
    }

    /// Search for about one slice (one attempt past it, at most). `Found`
    /// when an attempt suits, else `Waiting`; never `Failed`.
    pub fn poll(&self) -> Progress {
        let mut rng = rand::rng();
        let end = Instant::now() + self.slice;
        loop {
            let wide = Instant::now() >= self.widen_at;
            if let Some(deal) = try_practice(self.technique, wide, &mut rng) {
                return Progress::Found(deal);
            }
            if Instant::now() >= end {
                return Progress::Waiting;
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
pub use SlicedSearch as Search;

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;
    #[cfg(not(target_arch = "wasm32"))]
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn indices_match_order() {
        for (i, d) in Difficulty::ALL.iter().enumerate() {
            assert_eq!(d.index(), i);
        }
    }

    #[test]
    fn five_levels_in_order() {
        assert_eq!(
            Difficulty::ALL.map(Difficulty::name),
            ["Easy", "Medium", "Hard", "Master", "Zen"]
        );
    }

    #[test]
    fn technique_levels_never_go_down() {
        let levels: Vec<_> = Technique::ALL.iter().map(|&t| level_of(t)).collect();
        assert!(levels.windows(2).all(|w| w[0] <= w[1]), "{levels:?}");
        assert_eq!(level_of(Technique::XWing), Difficulty::Hard);
        assert_eq!(level_of(Technique::Swordfish), Difficulty::Master);
    }

    #[test]
    fn zen_deals_only_chain_and_set_puzzles() {
        assert!(!Difficulty::Zen.accepts(Technique::Jellyfish));
        assert!(Difficulty::Zen.accepts(Technique::XChain));
        assert!(Difficulty::Zen.accepts(Technique::DeathBlossom));
        assert!(Difficulty::Master.accepts(Technique::Jellyfish));
        assert!(!Difficulty::Master.accepts(Technique::XWing));
    }

    #[test]
    fn a_level_s_ceiling_is_its_hardest_technique() {
        for level in Difficulty::ALL {
            let ceiling = level.ceiling();
            assert!(level.accepts(ceiling), "{level:?}");
            let harder = &Technique::ALL[ceiling as usize + 1..];
            assert!(harder.iter().all(|&t| level_of(t) > level), "{level:?}");
        }
    }

    #[test]
    fn grading_up_to_a_level_decides_like_grading_in_full() {
        let mut rng = StdRng::seed_from_u64(31337);
        for _ in 0..25 {
            let solution = sudoku::full_solution(&mut rng);
            let puzzle = sudoku::dig(&solution, CELLS, &mut rng);
            let full = logic::grade(&puzzle);
            for level in Difficulty::ALL {
                let capped = logic::grade_within(&puzzle, level.ceiling());
                let fits = |g: &Grade| level.accepts(g.hardest);
                assert_eq!(capped.filter(fits), full.filter(fits), "{level:?}");
            }
        }
    }

    #[test]
    fn every_level_deals_a_unique_puzzle_graded_at_that_level() {
        let mut rng = StdRng::seed_from_u64(5);
        for level in Difficulty::ALL {
            let d = deal(level, &mut rng);
            assert!(sudoku::is_valid_solution(&d.solution), "{level:?}");
            assert!(sudoku::is_unique(&d.puzzle), "{level:?}");
            assert_eq!(sudoku::solve_one(&d.puzzle), Some(d.solution));
            assert!(level.accepts(d.grade.hardest), "{level:?}");
            assert_eq!(logic::grade(&d.puzzle), Some(d.grade));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn far() -> Instant {
        Instant::now() + Duration::from_secs(3600)
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_practice_deal_uses_the_strategy_at_its_level() {
        let mut rng = StdRng::seed_from_u64(8);
        let stop = AtomicBool::new(false);
        use Technique::*;
        for t in [HiddenSingle, Pointing, XYWing, WWing, Aic] {
            let d = practice(t, &mut rng, far(), &stop).unwrap();
            assert!(d.grade.uses(t), "{t:?}");
            assert_eq!(level_of(d.grade.hardest), level_of(t), "{t:?}");
            assert!(sudoku::is_unique(&d.puzzle), "{t:?}");
            assert_eq!(sudoku::solve_one(&d.puzzle), Some(d.solution));
            assert_eq!(logic::grade(&d.puzzle), Some(d.grade));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_wide_practice_deal_may_come_from_a_harder_level() {
        // Widened from the start. Most X-Wing puzzles at any level are
        // harder than Hard (about 69% in the spike), so a few deals find one.
        let mut rng = StdRng::seed_from_u64(10);
        let stop = AtomicBool::new(false);
        let harder = (0..20).any(|_| {
            let d = practice(Technique::XWing, &mut rng, Instant::now(), &stop).unwrap();
            assert!(d.grade.uses(Technique::XWing));
            level_of(d.grade.hardest) > Difficulty::Hard
        });
        assert!(harder);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_practice_deal_gives_up_when_told_to_stop() {
        let stop = AtomicBool::new(true);
        let mut rng = StdRng::seed_from_u64(9);
        assert!(practice(Technique::SueDeCoq, &mut rng, far(), &stop).is_none());
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// Poll `search` until it has found a puzzle or failed.
    fn outcome(search: &Search) -> Progress {
        let started = Instant::now();
        loop {
            match search.poll() {
                Progress::Waiting => {}
                done => return done,
            }
            assert!(started.elapsed() < Duration::from_secs(30), "still waiting");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_search_finds_a_puzzle_on_its_own() {
        let search = Search::start(Technique::HiddenSingle);
        assert_eq!(search.technique(), Technique::HiddenSingle);
        let Progress::Found(d) = outcome(&search) else {
            panic!("the search failed");
        };
        assert!(d.grade.uses(Technique::HiddenSingle));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_search_carries_on_when_a_worker_panics() {
        // The first attempt to start panics; the other workers go on.
        let calls = AtomicUsize::new(0);
        let search = Search::start_with(Technique::HiddenSingle, 4, move |t, widen_at, stop| {
            assert!(calls.fetch_add(1, Ordering::Relaxed) > 0, "a worker dies");
            practice(t, &mut rand::rng(), widen_at, stop)
        });
        assert!(matches!(outcome(&search), Progress::Found(_)));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_search_fails_when_every_worker_dies() {
        let search = Search::start_with(Technique::HiddenSingle, 3, |_, _, _| -> Option<Deal> {
            panic!("every worker dies")
        });
        assert!(matches!(outcome(&search), Progress::Failed));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_search_with_no_workers_fails_at_once() {
        // As when no worker thread could be started at all.
        let search = Search::start_with(Technique::HiddenSingle, 0, |t, widen_at, stop| {
            practice(t, &mut rand::rng(), widen_at, stop)
        });
        assert!(matches!(search.poll(), Progress::Failed));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn dropping_a_search_stops_its_workers() {
        let search = Search::start(Technique::SueDeCoq);
        std::thread::sleep(Duration::from_millis(50));
        let started = Instant::now();
        drop(search); // joins every worker
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn a_sliced_search_finds_a_common_strategy() {
        let search = SlicedSearch::start(Technique::HiddenSingle);
        assert_eq!(search.technique(), Technique::HiddenSingle);
        let found = (0..10_000).find_map(|_| match search.poll() {
            Progress::Found(d) => Some(d),
            Progress::Waiting => None,
            Progress::Failed => panic!("a sliced search never fails"),
        });
        assert!(
            found
                .expect("found within 10,000 slices")
                .grade
                .uses(Technique::HiddenSingle)
        );
    }

    #[test]
    fn a_sliced_poll_gives_the_page_back_soon() {
        // Sue de Coq is rare: one poll almost always ends on the clock.
        let search = SlicedSearch::start(Technique::SueDeCoq);
        let started = std::time::Instant::now();
        let _ = search.poll();
        // One slice plus at most one unoptimised attempt.
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    /// FNV-1a over `bytes`, from `h`: stable across toolchains, unlike
    /// `DefaultHasher`.
    fn fnv(bytes: &[u8], mut h: u64) -> u64 {
        for &b in bytes {
            h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
        h
    }

    /// Each level's puzzle for seed 5, as dealt before practice deals.
    const DEALT: u64 = 0x2c36_525c_4193_1005;

    #[test]
    fn deal_is_unchanged_for_a_seed() {
        let mut rng = StdRng::seed_from_u64(5);
        let digits: String = Difficulty::ALL
            .iter()
            .flat_map(|&level| deal(level, &mut rng).puzzle)
            .map(|v| char::from(b'0' + v))
            .collect();
        let h = fnv(digits.as_bytes(), 0xcbf2_9ce4_8422_2325);
        assert_eq!(h, DEALT, "dealing changed: {h:#x}");
    }

    #[test]
    fn easier_levels_keep_more_clues() {
        let mut rng = StdRng::seed_from_u64(6);
        let easy = deal(Difficulty::Easy, &mut rng).givens();
        assert!(easy <= 31);
        assert!(deal(Difficulty::Medium, &mut rng).givens() < easy);
    }
}
