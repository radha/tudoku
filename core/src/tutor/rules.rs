//! When the tutor may act for the player, and what acting does: the
//! rules any front end shares.

use super::{Advice, NoteMode, consult, examples};
use crate::game::Game;
use crate::logic::Effect;
use crate::sudoku::CELLS;

/// With notes still to fill in, there's more to try alone first. A wrong
/// digit is always worth hearing about at once.
pub fn starts_with_try_first(mode: NoteMode, advice: &Advice) -> bool {
    mode == NoteMode::PairMarks && matches!(advice, Advice::Step(_) | Advice::Stuck)
}

/// The most cells without notes that the word to try first names.
const MOST_NAMED: usize = 3;

/// The empty cells still without notes, when they are few enough for the
/// word to try first to name. None when there are more: then the notes
/// aren't nearly full, and a list would only be noise.
pub fn cells_to_note(game: &Game) -> Vec<usize> {
    let mut cells: Vec<usize> = (0..CELLS)
        .filter(|&i| game.values[i] == 0 && game.notes[i] == 0)
        .collect();
    if cells.len() > MOST_NAMED {
        cells.clear();
    }
    cells
}

/// Whether the advice is a step whose technique has a worked example.
pub fn has_example(advice: &Advice) -> bool {
    matches!(advice, Advice::Step(step) if examples::example(step.technique).is_some())
}

/// Whether "do it for me" can act: place a single or clear the eliminated
/// notes once the step is `shown`, or place one digit when no strategy
/// applies. Eliminations need full notes to clear.
pub fn can_apply(mode: NoteMode, advice: &Advice, shown: bool) -> bool {
    match advice {
        Advice::Stuck => true,
        Advice::Step(step) => {
            shown
                && match step.effect {
                    Effect::Place { .. } => true,
                    Effect::Eliminate(_) => mode == NoteMode::Full,
                }
        }
        Advice::WrongDigit(_) | Advice::WrongNotes(_) => false,
    }
}

/// Do what the advice says. When no strategy applies, the answer goes in
/// the selected cell if it is empty, else the first empty one. False if
/// there was nothing to do.
pub fn apply(game: &mut Game, mode: NoteMode, advice: &Advice) -> bool {
    match advice {
        Advice::Step(step) => game.apply_step(step, mode),
        Advice::Stuck => {
            let s = game.selected_idx();
            let open = if game.values[s] == 0 {
                Some(s)
            } else {
                (0..CELLS).find(|&i| game.values[i] == 0)
            };
            open.is_some_and(|cell| game.place_answer(cell))
        }
        Advice::WrongDigit(_) | Advice::WrongNotes(_) => false,
    }
}

/// Whether the board no longer reads the way it did when the advice was given.
pub fn is_stale(game: &Game, mode: NoteMode, advice: &Advice) -> bool {
    let (now_mode, now_advice) = consult(game);
    now_mode != mode || now_advice != *advice
}

#[cfg(test)]
mod tests {
    use super::super::testing::{full_notes, test_game};
    use super::*;
    use crate::logic::{Grid, Pattern, Step, Technique};
    use crate::sudoku::test_board;

    fn eliminate() -> Advice {
        Advice::Step(Step {
            technique: Technique::Skyscraper,
            effect: Effect::Eliminate(vec![(0, 1 << 1)]),
            pattern: Pattern::default(),
            why: String::new(),
        })
    }

    fn place() -> Advice {
        let (p, _) = test_board();
        Advice::Step(Grid::new(&p).next_step().unwrap())
    }

    #[test]
    fn try_first_only_with_pair_marks_and_a_step_or_stuck() {
        assert!(starts_with_try_first(NoteMode::PairMarks, &Advice::Stuck));
        assert!(starts_with_try_first(NoteMode::PairMarks, &place()));
        assert!(!starts_with_try_first(NoteMode::Full, &Advice::Stuck));
        assert!(!starts_with_try_first(
            NoteMode::PairMarks,
            &Advice::WrongDigit(3)
        ));
    }

    #[test]
    fn cells_to_note_are_named_only_when_few() {
        let mut g = test_game();
        full_notes(&mut g);
        assert!(cells_to_note(&g).is_empty(), "nothing left to note");
        let empty: Vec<usize> = (0..CELLS).filter(|&i| g.values[i] == 0).collect();
        for n in 1..=3 {
            g.notes[empty[n - 1]] = 0;
            assert_eq!(cells_to_note(&g), empty[..n]);
        }
        g.notes[empty[3]] = 0;
        assert!(cells_to_note(&g).is_empty(), "too many to name");
    }

    #[test]
    fn can_apply_matrix() {
        for mode in [NoteMode::Full, NoteMode::PairMarks] {
            for shown in [false, true] {
                assert!(can_apply(mode, &Advice::Stuck, shown));
                assert!(!can_apply(mode, &Advice::WrongDigit(0), shown));
                assert!(!can_apply(mode, &Advice::WrongNotes(0), shown));
            }
            assert!(!can_apply(mode, &place(), false));
            assert!(can_apply(mode, &place(), true));
        }
        assert!(!can_apply(NoteMode::Full, &eliminate(), false));
        assert!(can_apply(NoteMode::Full, &eliminate(), true));
        assert!(!can_apply(NoteMode::PairMarks, &eliminate(), true));
    }

    #[test]
    fn has_example_follows_the_technique() {
        assert!(has_example(&eliminate()));
        assert!(!has_example(&Advice::Stuck));
    }

    #[test]
    fn apply_stuck_places_in_selected_empty_cell_else_first_empty() {
        let mut g = test_game();
        let given = (0..CELLS).find(|&i| g.values[i] != 0).unwrap();
        let first = (0..CELLS).find(|&i| g.values[i] == 0).unwrap();
        g.set_selected(given / 9, given % 9);
        assert!(apply(&mut g, NoteMode::PairMarks, &Advice::Stuck));
        assert_eq!(g.values[first], g.solution[first]);

        let mut g = test_game();
        let other = (0..CELLS).filter(|&i| g.values[i] == 0).nth(4).unwrap();
        g.set_selected(other / 9, other % 9);
        assert!(apply(&mut g, NoteMode::PairMarks, &Advice::Stuck));
        assert_eq!(g.values[other], g.solution[other]);
        assert_eq!(g.values[first], 0);
    }

    #[test]
    fn apply_does_nothing_for_wrong_digit_or_notes() {
        let mut g = test_game();
        assert!(!apply(&mut g, NoteMode::Full, &Advice::WrongDigit(2)));
        assert!(!apply(&mut g, NoteMode::Full, &Advice::WrongNotes(2)));
    }

    #[test]
    fn applying_stuck_does_nothing_on_a_paused_game_and_says_so() {
        let mut g = test_game();
        g.set_paused(true);
        let before = g.values;
        assert!(!apply(&mut g, NoteMode::Full, &Advice::Stuck));
        assert_eq!(g.values, before);
        g.set_paused(false);
        assert!(apply(&mut g, NoteMode::Full, &Advice::Stuck));
        let filled = (0..CELLS).filter(|&i| g.values[i] != before[i]).count();
        assert_eq!(filled, 1);
    }

    #[test]
    fn stale_when_board_changes_the_advice() {
        let mut g = test_game();
        full_notes(&mut g);
        let (mode, advice) = consult(&g);
        assert!(!is_stale(&g, mode, &advice));
        let cell = (0..CELLS).find(|&i| g.values[i] == 0).unwrap();
        g.values[cell] = g.solution[cell] % 9 + 1;
        assert!(is_stale(&g, mode, &advice));
    }
}
