//! Copied from Gridsage (sudokututor) at 3a04f0a; regenerate there with its shipped-deals bin.
//!
//! Practice puzzles shipped with the app, for the strategies a phone may take
//! over two seconds to find one for.
//!
//! `src/shipped_deals.txt` is written by the `shipped-deals` bin: the
//! strategy's name, a tab, then the puzzle as 81 digits.

use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, RngExt, SeedableRng};
use tudoku::deal::{Deal, level_of};
use tudoku::logic::{self, Grade, Technique};
use tudoku::sudoku::{self, Board, CELLS};

use Technique::*;

/// The strategies with shipped puzzles, in Library order.
pub const STRATEGIES: [Technique; 6] = [
    HiddenQuad,
    RemotePair,
    Jellyfish,
    FinnedJellyfish,
    SueDeCoq,
    DeathBlossom,
];

/// How many puzzles each of `STRATEGIES` has.
pub const PER_STRATEGY: usize = 12;

const SHIPPED: &str = include_str!("shipped_deals.txt");

/// The shipped puzzles for `t`, in file order; none for any other strategy.
pub fn puzzles(t: Technique) -> Vec<Board> {
    SHIPPED
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_once('\t'))
        .filter(|(name, _)| *name == t.name())
        .filter_map(|(_, puzzle)| sudoku::parse_board(puzzle))
        .collect()
}

/// Whether `t` has shipped puzzles. Parses nothing, as it is asked every tick.
pub fn has(t: Technique) -> bool {
    STRATEGIES.contains(&t)
}

/// The last technique of `t`'s level, the most a search for `t` at its own
/// level may use (the engine's `Difficulty::ceiling` is private).
pub fn own_ceiling(t: Technique) -> Technique {
    *Technique::ALL
        .iter()
        .rfind(|&&u| level_of(u) == level_of(t))
        .expect("every level has techniques")
}

/// `puzzle` graded within `t`'s own level, if it suits practising `t` there.
pub fn suits_own_level(t: Technique, puzzle: &Board) -> Option<Grade> {
    logic::grade_within(puzzle, own_ceiling(t))
        .filter(|grade| grade.uses(t) && level_of(grade.hardest) == level_of(t))
}

/// `p` as its 81-digit line, 0 for an empty cell, as `shipped_deals.txt`
/// holds it.
pub fn line(p: &Board) -> String {
    p.iter().map(|&v| char::from(b'0' + v)).collect()
}

/// How many shuffled copies of a puzzle `deal` tries before it deals the
/// original.
pub const SHUFFLE_TRIES: usize = 3;

/// How many seeded shuffles a shipped puzzle must survive: the generator
/// keeps a puzzle only if all of them suit, and a test checks the file
/// against the first eighth of them (the seeds 0 to 7). That test runs on request:
/// `cargo test -p tudoku-web -- --ignored`.
pub const SURVIVED_SHUFFLES: u64 = 64;

/// Whether `puzzle` still suits `t`'s own level under each of `shuffles`
/// shuffles, seeded 0, 1, 2 and so on.
pub fn survives_shuffles(t: Technique, puzzle: &Board, shuffles: u64) -> bool {
    (0..shuffles).all(|seed| {
        let shuffle = Shuffle::random(&mut StdRng::seed_from_u64(seed));
        suits_own_level(t, &shuffle.apply(puzzle)).is_some()
    })
}

/// A relabelling of a sudoku that keeps it a sudoku with the same solution
/// structure: bands, rows within a band, stacks and columns within a stack
/// reordered, optionally transposed, and the digits permuted.
pub struct Shuffle {
    rows: [usize; 9],
    cols: [usize; 9],
    transpose: bool,
    digits: [u8; 10],
}

/// A random order of three groups of three lines, as a map from new line to
/// source line.
fn line_map<R: Rng + ?Sized>(rng: &mut R) -> [usize; 9] {
    let mut groups = [0, 1, 2];
    groups.shuffle(rng);
    let mut inner = [[0, 1, 2]; 3];
    for g in &mut inner {
        g.shuffle(rng);
    }
    std::array::from_fn(|i| 3 * groups[i / 3] + inner[i / 3][i % 3])
}

impl Shuffle {
    /// The shuffle that changes nothing.
    #[cfg(test)]
    pub fn identity() -> Shuffle {
        Shuffle {
            rows: std::array::from_fn(|i| i),
            cols: std::array::from_fn(|i| i),
            transpose: false,
            digits: std::array::from_fn(|i| i as u8),
        }
    }

    /// A random shuffle.
    pub fn random<R: Rng + ?Sized>(rng: &mut R) -> Shuffle {
        let rows = line_map(rng);
        let cols = line_map(rng);
        let transpose = rng.random_bool(0.5);
        let mut digits = [1, 2, 3, 4, 5, 6, 7, 8, 9];
        digits.shuffle(rng);
        let mut map = [0; 10];
        map[1..].copy_from_slice(&digits);
        Shuffle {
            rows,
            cols,
            transpose,
            digits: map,
        }
    }

    /// `b` under this shuffle: output cell (r, c) is source cell
    /// (rows[r], cols[c]), or (cols[c], rows[r]) when transposed, with its
    /// digit mapped.
    pub fn apply(&self, b: &Board) -> Board {
        let mut out = [0; CELLS];
        for r in 0..9 {
            for c in 0..9 {
                let (sr, sc) = if self.transpose {
                    (self.cols[c], self.rows[r])
                } else {
                    (self.rows[r], self.cols[c])
                };
                out[r * 9 + c] = self.digits[usize::from(b[sr * 9 + sc])];
            }
        }
        out
    }
}

/// A dealt shipped puzzle.
pub struct Shipped {
    pub deal: Deal,
    /// The puzzle's place in `puzzles(t)`, from 0.
    pub index: usize,
    /// Whether the puzzle is a shuffled copy rather than the original.
    pub shuffled: bool,
}

/// A shipped puzzle for `t`, shuffled if a copy still suits `t`'s own level
/// within `SHUFFLE_TRIES`, else the original; `None` if `t` has none shipped.
pub fn deal<R: Rng + ?Sized>(t: Technique, rng: &mut R) -> Option<Shipped> {
    deal_with(t, rng, SHUFFLE_TRIES)
}

fn deal_with<R: Rng + ?Sized>(t: Technique, rng: &mut R, tries: usize) -> Option<Shipped> {
    let all = puzzles(t);
    if all.is_empty() {
        return None;
    }
    let index = rng.random_range(0..all.len());
    let original = all[index];
    for _ in 0..tries {
        let copy = Shuffle::random(rng).apply(&original);
        if let Some(grade) = suits_own_level(t, &copy) {
            return shipped(copy, grade, index, true);
        }
    }
    let grade = suits_own_level(t, &original)?;
    shipped(original, grade, index, false)
}

fn shipped(puzzle: Board, grade: Grade, index: usize, shuffled: bool) -> Option<Shipped> {
    let solution = sudoku::solve_one(&puzzle)?;
    Some(Shipped {
        deal: Deal {
            puzzle,
            solution,
            grade,
        },
        index,
        shuffled,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_six_have_twelve_each_and_nothing_else_is_shipped() {
        for &t in Technique::ALL {
            let listed = STRATEGIES.contains(&t);
            assert_eq!(
                puzzles(t).len(),
                if listed { PER_STRATEGY } else { 0 },
                "{}",
                t.name()
            );
            assert_eq!(has(t), listed, "{}", t.name());
        }
    }

    #[test]
    fn every_line_is_a_puzzle_for_a_listed_strategy() {
        // Read SHIPPED (the include_str!) directly: no line may be skipped.
        let lines: Vec<&str> = SHIPPED
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect();
        assert_eq!(lines.len(), STRATEGIES.len() * PER_STRATEGY);
        for line in lines {
            let (name, puzzle) = line.split_once('\t').expect(line);
            assert!(STRATEGIES.iter().any(|t| t.name() == name), "{line}");
            assert!(sudoku::parse_board(puzzle).is_some(), "{line}");
        }
    }

    #[test]
    fn every_shipped_puzzle_suits_its_strategy_at_its_level() {
        for t in STRATEGIES {
            for p in puzzles(t) {
                assert!(sudoku::is_unique(&p), "{}: {}", t.name(), line(&p));
                assert!(
                    suits_own_level(t, &p).is_some(),
                    "{}: {}",
                    t.name(),
                    line(&p)
                );
            }
        }
    }

    #[test]
    fn no_puzzle_is_shipped_twice() {
        let all: Vec<Board> = STRATEGIES.iter().flat_map(|&t| puzzles(t)).collect();
        let distinct: std::collections::HashSet<Board> = all.iter().copied().collect();
        assert_eq!(distinct.len(), all.len());
    }

    #[test]
    fn own_ceiling_is_the_last_strategy_of_the_level() {
        assert_eq!(own_ceiling(FullHouse), HiddenSingle);
        assert_eq!(own_ceiling(HiddenQuad), HiddenRectangle);
        assert_eq!(own_ceiling(Jellyfish), UniqueLoop);
        assert_eq!(own_ceiling(SueDeCoq), AicWithAls);
    }

    use rand::SeedableRng;
    use rand::rngs::StdRng;
    use tudoku::sudoku::CELLS;

    fn givens(b: &Board) -> usize {
        b.iter().filter(|&&d| d != 0).count()
    }

    #[test]
    fn the_identity_shuffle_changes_nothing() {
        let (p, s) = tudoku_core::sudoku::test_board();
        assert_eq!(Shuffle::identity().apply(&p), p);
        assert_eq!(Shuffle::identity().apply(&s), s);
    }

    #[test]
    fn a_shuffle_keeps_a_puzzle_and_its_solution_together() {
        let (p, s) = tudoku_core::sudoku::test_board();
        for seed in 0..20 {
            let sh = Shuffle::random(&mut StdRng::seed_from_u64(seed));
            let (sp, ss) = (sh.apply(&p), sh.apply(&s));
            assert!(sudoku::is_valid_solution(&ss));
            assert_eq!(givens(&sp), givens(&p));
            assert!((0..CELLS).all(|i| sp[i] == 0 || sp[i] == ss[i]));
            assert_eq!(sudoku::solve_one(&sp), Some(ss));
        }
    }

    #[test]
    fn a_seeded_shuffle_is_repeatable_and_seeds_differ() {
        let (p, _) = tudoku_core::sudoku::test_board();
        let at = |seed| Shuffle::random(&mut StdRng::seed_from_u64(seed)).apply(&p);
        assert_eq!(at(1), at(1));
        assert_ne!(at(1), at(2));
    }

    /// Bite: a shipped puzzle whose shuffles often stop suiting its strategy
    /// (so `deal` would fall back to the unshuffled original) fails it. Checks
    /// the first 8 of the generator's 64 seeds, to stay quick: a puzzle that
    /// suits 63% of the time or less (Death Blossom #6 did) escapes 8 in
    /// a row under 4% of the time.
    #[test]
    #[ignore = "slow in a debug build (~16 s): cargo test -p tudoku-web -- --ignored"]
    fn every_shipped_puzzle_suits_under_its_shuffles() {
        const SHUFFLES: u64 = SURVIVED_SHUFFLES / 8;
        for t in STRATEGIES {
            for (i, p) in puzzles(t).iter().enumerate() {
                assert!(
                    survives_shuffles(t, p, SHUFFLES),
                    "{} #{}: {}",
                    t.name(),
                    i + 1,
                    line(p)
                );
            }
        }
    }

    #[test]
    fn deal_gives_each_of_the_six_a_suitable_game() {
        let mut rng = StdRng::seed_from_u64(7);
        for t in STRATEGIES {
            let d = deal(t, &mut rng).unwrap();
            assert!(d.index < PER_STRATEGY);
            assert_eq!(suits_own_level(t, &d.deal.puzzle), Some(d.deal.grade));
            assert!(sudoku::is_valid_solution(&d.deal.solution));
            assert!(
                (0..CELLS).all(|i| d.deal.puzzle[i] == 0 || d.deal.puzzle[i] == d.deal.solution[i])
            );
        }
    }

    #[test]
    fn deal_is_none_for_a_strategy_with_nothing_shipped() {
        assert!(deal(XWing, &mut StdRng::seed_from_u64(0)).is_none());
    }

    #[test]
    fn with_no_tries_left_it_deals_the_original() {
        let d = deal_with(SueDeCoq, &mut StdRng::seed_from_u64(0), 0).unwrap();
        assert!(!d.shuffled);
        assert_eq!(d.deal.puzzle, puzzles(SueDeCoq)[d.index]);
    }
}
