//! Worked examples: one sample board per strategy, with the notes that
//! make the strategy stand out. They are picked ahead of time by
//! `tudoku --find-examples` and kept in `examples.txt`.

use std::sync::OnceLock;

use rand::SeedableRng;
use rand::rngs::StdRng;

use crate::logic::{Grid, Role, Step, Technique};
use crate::sudoku::{self, Board, CELLS};
use crate::tutor::lessons::lesson;

/// One line per example: `name|values|candidate masks`, where values are
/// 81 digits (0 for empty) and the masks are 81 three-digit hex numbers,
/// bit `d` for candidate `d`.
const EXAMPLES: &str = include_str!("examples.txt");

/// The search stops looking for a technique once it has seen this many.
const ENOUGH: usize = 25;

/// A sample board and the step the strategy finds on it.
pub struct Example {
    pub values: Board,
    pub cands: [u16; CELLS],
    pub step: Step,
}

/// The worked example for `t`, if one has been found: read from
/// `examples.txt` the first time it is asked for, and kept.
pub fn example(t: Technique) -> Option<&'static Example> {
    static READ: [OnceLock<Option<Box<Example>>>; Technique::ALL.len()] =
        [const { OnceLock::new() }; Technique::ALL.len()];
    READ[t as usize]
        .get_or_init(|| {
            let name = t.name();
            EXAMPLES
                .lines()
                .filter(|line| {
                    line.split('|')
                        .next()
                        .is_some_and(|field| field.eq_ignore_ascii_case(name))
                })
                .find_map(parse)
                .map(Box::new)
        })
        .as_deref()
}

/// An example from its line, if the line is well formed and the board
/// really shows its strategy. Comment lines name no strategy.
fn parse(line: &str) -> Option<Example> {
    let mut fields = line.split('|');
    let t = Technique::from_name(fields.next()?)?;
    let (values, masks) = (fields.next()?, fields.next()?);
    if fields.next().is_some()
        || !values.is_ascii()
        || values.len() != CELLS
        || !masks.is_ascii()
        || masks.len() != 3 * CELLS
    {
        return None;
    }
    let mut board: Board = [0; CELLS];
    for (v, c) in board.iter_mut().zip(values.bytes()) {
        *v = char::from(c).to_digit(10)? as u8;
    }
    let mut cands = [0u16; CELLS];
    for (m, hex) in cands.iter_mut().zip(masks.as_bytes().chunks(3)) {
        *m = u16::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok()?;
    }
    let grid = Grid::with_candidates(&board, &cands);
    let step = grid.find(t)?;
    Some(Example {
        values: board,
        cands: *grid.cands(),
        step,
    })
}

/// Whether `step` marks a chip for each role its lesson's legend names,
/// and none for a role the legend leaves out: a worked example must, or
/// its legend names something the board doesn't show.
pub(crate) fn shows_every_chip(step: &Step) -> bool {
    let roles = lesson(step.technique).roles;
    let has = |role| step.pattern.marks.iter().any(|m| m.role == role);
    roles.0.is_empty() != has(Role::Key) && roles.1.is_empty() != has(Role::Other)
}

/// The `examples.txt` line for `t` on `grid`.
fn line(t: Technique, grid: &Grid) -> String {
    let values: String = grid
        .values()
        .iter()
        .map(|&v| char::from(b'0' + v))
        .collect();
    let masks: String = grid.cands().iter().map(|m| format!("{m:03x}")).collect();
    format!("{}|{values}|{masks}", t.name())
}

/// Search dealt puzzles for a worked example of each `wanted` technique,
/// as lines for `examples.txt`, and the techniques with none found, each
/// once.
///
/// Every state of every solve where a technique is the easiest step is a
/// candidate; the best marks the fewest candidates, then has the fewest
/// empty cells, so a small pattern stands out on a quiet board. Only states
/// where the tutor itself would name the technique count: a pattern an
/// easier one would catch first is often just smaller ones side by side,
/// like a hidden pair and a hidden single passing for a hidden triple.
pub fn find_examples(
    wanted: &[Technique],
    seed: u64,
    max_puzzles: usize,
) -> (Vec<String>, Vec<Technique>) {
    let mut rng = StdRng::seed_from_u64(seed);
    let mut seen = vec![0; wanted.len()];
    // (rank, line) of the best candidate so far.
    type Ranked = ((usize, usize), String);
    let mut best: Vec<Option<Ranked>> = vec![None; wanted.len()];
    for _ in 0..max_puzzles {
        if seen.iter().all(|&n| n >= ENOUGH) {
            break;
        }
        let solution = sudoku::full_solution(&mut rng);
        let puzzle = sudoku::dig(&solution, CELLS, &mut rng);
        let mut grid = Grid::new(&puzzle);
        while let Some(next) = grid.next_step() {
            if let Some(k) = wanted.iter().position(|&t| t == next.technique)
                && seen[k] < ENOUGH
                && shows_every_chip(&next)
            {
                seen[k] += 1;
                let empty = grid.values().iter().filter(|&&v| v == 0).count();
                let rank = (next.pattern.marks.len(), empty);
                if best[k].as_ref().is_none_or(|b| rank < b.0) {
                    best[k] = Some((rank, line(next.technique, &grid)));
                }
            }
            grid.apply(&next);
        }
    }
    let mut lines = Vec::new();
    let mut missing = Vec::new();
    for (&t, best) in wanted.iter().zip(best) {
        match best {
            Some((_, line)) => lines.push(line),
            None if !missing.contains(&t) => missing.push(t),
            None => {}
        }
    }
    (lines, missing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::testing::staged;
    use crate::logic::{Grid, Role};
    use crate::sudoku::idx;

    #[test]
    fn an_example_must_draw_every_chip_its_legend_names() {
        // A 3D Medusa wrap marks only the colour that stays; a trap marks
        // both, as its legend's two colours say.
        let wrap = staged(&[
            (idx(0, 0), &[1, 2]),
            (idx(0, 4), &[2, 7]),
            (idx(4, 4), &[1, 5, 7]),
            (idx(4, 0), &[1, 6, 8]),
        ]);
        let trap = staged(&[(idx(0, 0), &[1, 2]), (idx(0, 4), &[1, 2, 9])]);
        assert!(!shows_every_chip(&wrap.find(Technique::Medusa).unwrap()));
        assert!(shows_every_chip(&trap.find(Technique::Medusa).unwrap()));
    }

    #[test]
    fn found_examples_draw_every_legend_chip() {
        let (lines, _) = find_examples(&[Technique::Medusa], 7, 3000);
        let [line] = &lines[..] else {
            panic!("expected one line, got {lines:?}")
        };
        let e = parse(line).expect("the line parses");
        let has = |role| e.step.pattern.marks.iter().any(|m| m.role == role);
        assert!(has(Role::Key) && has(Role::Other), "{line}");
    }

    #[test]
    fn only_the_bugs_show_every_note_and_only_a_loop_is_drawn_round() {
        let sees = |a: usize, b: usize| sudoku::peers(a).any(|p| p == b);
        for &t in Technique::ALL {
            let p = &example(t).unwrap_or_else(|| panic!("{t:?}")).step.pattern;
            let bug = matches!(t, Technique::BugPlusOne | Technique::BugPlusN);
            assert_eq!(p.all_notes, bug, "{t:?}");
            if t == Technique::UniqueLoop {
                assert_eq!(p.ring, p.cells, "the loop's cells, in loop order");
                for (k, &c) in p.ring.iter().enumerate() {
                    let next = p.ring[(k + 1) % p.ring.len()];
                    assert!(
                        sees(c, next),
                        "{t:?}: each cell sees the next, the last the first"
                    );
                }
            } else {
                assert!(p.ring.is_empty(), "{t:?}");
            }
        }
    }

    #[test]
    fn every_technique_has_a_worked_example() {
        for &t in Technique::ALL {
            let e = example(t).unwrap_or_else(|| panic!("{t:?}"));
            assert_eq!(e.step.technique, t);
            let grid = Grid::with_candidates(&e.values, &e.cands);
            let next = grid.next_step().unwrap_or_else(|| panic!("{t:?}"));
            // And it is the step the tutor itself would name there.
            assert_eq!(next, e.step, "{t:?}");
        }
    }

    #[test]
    fn an_example_is_built_once() {
        // Asked for twice, once from another thread, it is the same one.
        let all = || {
            let get = |&t| example(t).unwrap_or_else(|| panic!("{t:?}"));
            Technique::ALL.iter().map(get).collect::<Vec<_>>()
        };
        let there = std::thread::spawn(all);
        let here = all();
        let there = there.join().unwrap();
        for ((t, a), b) in Technique::ALL.iter().zip(here).zip(there) {
            assert!(std::ptr::eq(a, b), "{t:?}");
        }
    }

    #[test]
    fn every_data_line_is_one_technique_s_example() {
        // A misspelt name or a second line for a technique would never be
        // used; the lines must be the techniques, once each, in order.
        let mut lines = EXAMPLES.lines();
        assert!(lines.next().is_some_and(|h| h.starts_with('#')), "header");
        let used: Vec<Technique> = lines
            .map(|l| parse(l).unwrap_or_else(|| panic!("unusable line: {l:.40}")))
            .map(|e| e.step.technique)
            .collect();
        assert_eq!(used, Technique::ALL);
    }

    #[test]
    fn found_examples_read_back_as_the_same_step() {
        let (lines, _) = find_examples(&[Technique::Pointing], 7, 200);
        let [line] = &lines[..] else {
            panic!("expected one line, got {lines:?}")
        };
        let fields: Vec<&str> = line.split('|').collect();
        assert_eq!(fields.len(), 3, "{line}");
        assert_eq!(fields[1].len(), CELLS);
        assert_eq!(fields[2].len(), 3 * CELLS);
        let e = parse(line).expect("the line parses");
        assert_eq!(e.step.technique, Technique::Pointing);
        let grid = Grid::with_candidates(&e.values, &e.cands);
        assert_eq!(grid.find(Technique::Pointing), Some(e.step));
    }

    #[test]
    fn malformed_lines_are_skipped() {
        for line in [
            "pointing",
            "pointing|123|456",
            "no such thing|0|0",
            &format!("pointing|{}|{}", "x".repeat(CELLS), "0".repeat(3 * CELLS)),
        ] {
            assert!(parse(line).is_none(), "{line}");
        }
    }
}
