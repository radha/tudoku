//! Difficulty levels and dealing puzzles that match them.
//!
//! A level is defined by the hardest technique a puzzle needs, as graded
//! by the human-style solver in `logic`. Every puzzle has exactly one
//! solution and can be finished by logic alone — no guessing, ever.

use std::num::NonZero;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rand::Rng;

use crate::logic::{self, Grade, Technique};
use crate::sudoku::{self, Board, CELLS};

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
            "Easy" => Some(Difficulty::Easy),
            "Medium" => Some(Difficulty::Easy),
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

/// One attempt: dig a random grid and keep it if it grades at `level`.
fn try_deal<R: Rng>(level: Difficulty, rng: &mut R) -> Option<Deal> {
    let solution = sudoku::full_solution(rng);
    let puzzle = sudoku::dig(&solution, level.holes(), rng);
    // Grading gives up at the first step too hard for the level, so a
    // puzzle that belongs higher up never runs the hardest techniques.
    let grade = logic::grade_within(&puzzle, level.ceiling())?;
    level.accepts(grade.hardest).then_some(Deal {
        puzzle,
        solution,
        grade,
    })
}

/// Deal a puzzle at `level`. Deterministic for a seeded `rng`.
pub fn deal<R: Rng>(level: Difficulty, rng: &mut R) -> Deal {
    loop {
        if let Some(deal) = try_deal(level, rng) {
            return deal;
        }
    }
}

/// How long a practice search keeps to the strategy's own level before it
/// also takes puzzles from harder ones.
pub const WIDEN_AFTER: Duration = Duration::from_secs(1);

/// Whether a puzzle graded `grade` suits practising `t`: its solve uses
/// `t`, and its hardest step is at `t`'s level, or, once `wide`, at any
/// level (which can only be `t`'s or harder, since it uses `t`).
pub fn suits(t: Technique, grade: &Grade, wide: bool) -> bool {
    grade.uses(t) && (wide || level_of(grade.hardest) == level_of(t))
}

/// Whether a puzzle could need `t`, from its givens alone. Cheap, and
/// never false for a puzzle whose solve uses `t`: in solve order a
/// hidden quad only fires in a house with nine empty cells (fewer, and
/// the other cells form a naked set tried first).
fn could_use(t: Technique, puzzle: &Board) -> bool {
    match t {
        Technique::HiddenQuad => sudoku::HOUSES
            .iter()
            .any(|h| h.iter().all(|&i| puzzle[usize::from(i)] == 0)),
        _ => true,
    }
}

/// One attempt at a puzzle for practising `t`: dig as `deal` does for
/// `t`'s level and keep the puzzle if it suits.
fn try_practice<R: Rng>(t: Technique, wide: bool, rng: &mut R) -> Option<Deal> {
    let level = level_of(t);
    let solution = sudoku::full_solution(rng);
    let puzzle = sudoku::dig(&solution, level.holes(), rng);
    if !could_use(t, &puzzle) {
        return None;
    }
    let ceiling = if wide {
        *Technique::ALL.last().expect("there are techniques")
    } else {
        level.ceiling()
    };
    let grade = logic::grade_within(&puzzle, ceiling)?;
    suits(t, &grade, wide).then_some(Deal {
        puzzle,
        solution,
        grade,
    })
}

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

impl Drop for Search {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for worker in self.workers.drain(..) {
            // A worker that panicked has stopped all the same.
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;
    use std::sync::atomic::AtomicUsize;

    // The argument is in `could_use`'s doc comment, and a run over 200,000
    // seeded puzzles (34 hidden quad users, no violation) is the sampled
    // evidence. This pins one real quad user from that run.
    #[test]
    fn a_puzzle_that_uses_a_strategy_could_use_it() {
        let full = *Technique::ALL.last().expect("there are techniques");
        let quad = sudoku::parse_board(
            "000100046009708010000006800380000402054000000000000050010004000007003564905002000",
        )
        .expect("a board");
        let grade = logic::grade_within(&quad, full).expect("logic finishes it");
        assert!(grade.uses(Technique::HiddenQuad));
        assert!(could_use(Technique::HiddenQuad, &quad));

        // A house with a given cannot hold a hidden quad; this puzzle has
        // one in every house, so only techniques that don't look say yes.
        let (puzzle, _) = sudoku::test_board();
        assert!(
            sudoku::HOUSES
                .iter()
                .all(|h| h.iter().any(|&i| puzzle[usize::from(i)] != 0))
        );
        assert!(!could_use(Technique::HiddenQuad, &puzzle));
        assert!(could_use(Technique::Jellyfish, &puzzle));
    }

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
    fn legacy_names_map_to_the_same_puzzles() {
        use Difficulty::*;
        for (old, new) in [
            ("Easy", Easy),
            ("Medium", Easy),
            ("Hard", Medium),
            ("Expert", Hard),
            ("Zen", Master),
        ] {
            assert_eq!(Difficulty::from_legacy_name(old), Some(new), "{old}");
        }
        assert_eq!(Difficulty::from_legacy_name("Nope"), None);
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

    fn far() -> Instant {
        Instant::now() + Duration::from_secs(3600)
    }

    #[test]
    fn suits_wants_the_strategy_and_its_level_until_wide() {
        let bit = |t: Technique| 1u64 << (t as u64);
        let zen = Grade {
            hardest: Technique::Aic,
            steps: 0,
            used: bit(Technique::XWing) | bit(Technique::Aic),
        };
        assert!(!suits(Technique::XWing, &zen, false));
        assert!(suits(Technique::XWing, &zen, true));
        assert!(suits(Technique::Aic, &zen, false));
        assert!(!suits(Technique::Swordfish, &zen, true), "not used");
    }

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

    #[test]
    fn a_practice_deal_gives_up_when_told_to_stop() {
        let stop = AtomicBool::new(true);
        let mut rng = StdRng::seed_from_u64(9);
        assert!(practice(Technique::SueDeCoq, &mut rng, far(), &stop).is_none());
    }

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

    #[test]
    fn a_search_finds_a_puzzle_on_its_own() {
        let search = Search::start(Technique::HiddenSingle);
        assert_eq!(search.technique(), Technique::HiddenSingle);
        let Progress::Found(d) = outcome(&search) else {
            panic!("the search failed");
        };
        assert!(d.grade.uses(Technique::HiddenSingle));
    }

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

    #[test]
    fn a_search_fails_when_every_worker_dies() {
        let search = Search::start_with(Technique::HiddenSingle, 3, |_, _, _| -> Option<Deal> {
            panic!("every worker dies")
        });
        assert!(matches!(outcome(&search), Progress::Failed));
    }

    #[test]
    fn a_search_with_no_workers_fails_at_once() {
        // As when no worker thread could be started at all.
        let search = Search::start_with(Technique::HiddenSingle, 0, |t, widen_at, stop| {
            practice(t, &mut rand::rng(), widen_at, stop)
        });
        assert!(matches!(search.poll(), Progress::Failed));
    }

    #[test]
    fn dropping_a_search_stops_its_workers() {
        let search = Search::start(Technique::SueDeCoq);
        std::thread::sleep(Duration::from_millis(50));
        let started = Instant::now();
        drop(search); // joins every worker
        assert!(started.elapsed() < Duration::from_secs(2));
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
