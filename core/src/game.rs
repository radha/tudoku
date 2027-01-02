//! Mutable game state: values, notes, undo, timer, mistakes, tutor use.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::deal::Difficulty;
use crate::logic::{Effect, Step};
use crate::sudoku::{
    ALL_DIGITS, Board, CELLS, candidates_mask, col_of, idx, is_unique, is_valid_solution,
    parse_board, peers, row_of, solve_one,
};
use crate::time::Instant;
use crate::tutor::{NoteMode, rules};

/// Snapshot of one cell (plus auto-removed peer notes) for undo, or for
/// redo after an undo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct UndoEntry {
    cell: u8,
    prev_value: u8,
    prev_notes: u16,
    peer_notes: Vec<(u8, u16)>,
}

impl UndoEntry {
    /// Could this entry have come from playing `puzzle`?
    fn fits(&self, puzzle: &Board) -> bool {
        let notes_ok = |m: u16| m & !ALL_DIGITS == 0;
        usize::from(self.cell) < CELLS
            && puzzle[usize::from(self.cell)] == 0
            && self.prev_value <= 9
            && notes_ok(self.prev_notes)
            && self
                .peer_notes
                .iter()
                .all(|&(p, m)| usize::from(p) < CELLS && puzzle[usize::from(p)] == 0 && notes_ok(m))
    }
}

/// Everything needed to resume a game, in a stable on-disk shape. Boards
/// are 81-digit strings so a save file stays readable. Saves from before
/// the tutor also carry `hinted` cells (and `prev_hinted` in undo
/// entries); those are ignored, so a hinted cell resumes as an ordinary
/// entry.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SavedGame {
    version: u32,
    difficulty: String,
    puzzle: String,
    solution: String,
    values: String,
    notes: Vec<u16>,
    selected: (usize, usize),
    notes_mode: bool,
    mistakes: u32,
    #[serde(alias = "hints_used")]
    tutor_used: u32,
    elapsed_ms: u64,
    undo: Vec<UndoEntry>,
    #[serde(default)]
    redo: Vec<UndoEntry>,
    #[serde(default)]
    restarted: bool,
}

const SAVE_VERSION: u32 = 2;

/// A board as its 81-digit string, written from a stack buffer.
struct BoardText([u8; CELLS]);

impl BoardText {
    fn new(board: &Board) -> Self {
        Self(board.map(|v| b'0' + v))
    }
}

impl Serialize for BoardText {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Only ASCII digits go in, so this never fails.
        serializer.serialize_str(std::str::from_utf8(&self.0).map_err(serde::ser::Error::custom)?)
    }
}

/// [`SavedGame`] by reference, for writing a save without copying the
/// undo history: the same fields in the same order, so it serializes to
/// what is read back as a [`SavedGame`]. Only written, never read.
#[derive(Serialize)]
pub(crate) struct SavedGameRef<'a> {
    version: u32,
    difficulty: &'a str,
    puzzle: BoardText,
    solution: BoardText,
    values: BoardText,
    notes: &'a [u16],
    selected: (usize, usize),
    notes_mode: bool,
    mistakes: u32,
    tutor_used: u32,
    elapsed_ms: u64,
    undo: &'a [UndoEntry],
    redo: &'a [UndoEntry],
    restarted: bool,
}

pub struct Game {
    pub difficulty: Difficulty,
    pub solution: Board,
    pub values: Board,
    pub given: [bool; CELLS],
    pub notes: [u16; CELLS],
    pub selected: (usize, usize),
    /// The digit last picked on purpose, by clicking a placed digit or
    /// typing one. It stays highlighted while you visit empty cells.
    pinned: u8,
    pub notes_mode: bool,
    pub mistakes: u32,
    /// Times the tutor was opened. Any use costs the puzzle its best time.
    pub tutor_used: u32,
    pub completed: bool,
    undo: Vec<UndoEntry>,
    /// Edits undone, latest last, until a new edit drops them.
    redo: Vec<UndoEntry>,
    /// Cleared back to the givens at least once: still a game begun.
    restarted: bool,
    started: Instant,
    banked: Duration,
    pub paused: bool,
    pub status: Option<(String, Instant)>,
}

impl Game {
    pub fn new(difficulty: Difficulty, puzzle: Board, solution: Board) -> Self {
        let given = puzzle.map(|v| v != 0);
        // Start selection on the first editable cell.
        let first = (0..CELLS).find(|&i| !given[i]).unwrap_or(0);
        Self {
            difficulty,
            solution,
            values: puzzle,
            given,
            notes: [0; CELLS],
            selected: (row_of(first), col_of(first)),
            pinned: 0,
            notes_mode: false,
            mistakes: 0,
            tutor_used: 0,
            completed: false,
            undo: Vec::new(),
            redo: Vec::new(),
            restarted: false,
            started: Instant::now(),
            banked: Duration::ZERO,
            paused: false,
            status: None,
        }
    }

    pub fn selected_idx(&self) -> usize {
        idx(self.selected.0, self.selected.1)
    }

    fn select_cell(&mut self, i: usize) {
        self.selected = (row_of(i), col_of(i));
    }

    pub fn move_selection(&mut self, dr: i32, dc: i32) {
        let (r, c) = self.selected;
        let nr = (r as i32 + dr).rem_euclid(9) as usize;
        let nc = (c as i32 + dc).rem_euclid(9) as usize;
        self.selected = (nr, nc);
    }

    /// Select the next empty cell in reading order, or the one before when
    /// `back`, round past the ends of the board. Stays put when no other
    /// cell is empty.
    pub fn select_empty(&mut self, back: bool) {
        let from = self.selected_idx();
        let at = |k: usize| (from + if back { CELLS - k } else { k }) % CELLS;
        if let Some(i) = (1..CELLS).map(at).find(|&i| self.values[i] == 0) {
            self.select_cell(i);
        }
    }

    pub fn set_selected(&mut self, row: usize, col: usize) {
        self.selected = (row.min(8), col.min(8));
    }

    /// Select a cell by clicking it. Clicking a placed digit pins its
    /// highlight; arrowing onto one only shows it while you're there, so
    /// digits you pass on the way don't steal the highlight.
    /// Let go of the digit a click or a key picked out, so only the one under
    /// the cursor is highlighted.
    pub fn unpin(&mut self) {
        self.pinned = 0;
    }

    pub fn click(&mut self, row: usize, col: usize) {
        self.set_selected(row, col);
        let v = self.values[self.selected_idx()];
        if v != 0 {
            self.pinned = v;
        }
    }

    /// The digit to highlight across the board: the selected cell's own
    /// digit, else the pinned one.
    pub fn highlight(&self) -> u8 {
        match self.values[self.selected_idx()] {
            0 => self.pinned,
            v => v,
        }
    }

    pub fn toggle_notes_mode(&mut self) -> bool {
        if self.completed {
            return false;
        }
        self.notes_mode = !self.notes_mode;
        true
    }

    pub fn elapsed(&self) -> Duration {
        if self.running() {
            self.banked + self.started.elapsed()
        } else {
            self.banked
        }
    }

    /// The clock is going: neither paused nor finished.
    pub fn running(&self) -> bool {
        !self.paused && !self.completed
    }

    /// Pause or resume the timer. While paused the board is hidden.
    pub fn set_paused(&mut self, paused: bool) {
        if paused == self.paused || self.completed {
            return;
        }
        if paused {
            self.banked += self.started.elapsed();
        } else {
            self.started = Instant::now();
        }
        self.paused = paused;
    }

    fn mark_finished_if_done(&mut self) {
        if !self.completed && self.values == self.solution {
            self.completed = true;
            self.banked += self.started.elapsed();
        }
    }

    /// Clear `digit` from the pencil marks of every peer of `i` (same row,
    /// column, or box), returning the cleared cells' prior notes for undo.
    fn clear_peer_notes(&mut self, i: usize, digit: u8) -> Vec<(u8, u16)> {
        let bit = 1 << digit;
        let mut cleared = Vec::new();
        for p in peers(i) {
            if self.notes[p] & bit != 0 {
                cleared.push((p as u8, self.notes[p]));
                self.notes[p] &= !bit;
            }
        }
        cleared
    }

    /// Remember cell `i` (and the peer notes about to change) before an
    /// edit. A new edit takes the board somewhere else: what was undone
    /// can't be redone any more.
    fn push_undo(&mut self, i: usize, peer_notes: Vec<(u8, u16)>) {
        self.redo.clear();
        self.undo.push(UndoEntry {
            cell: i as u8,
            prev_value: self.values[i],
            prev_notes: self.notes[i],
            peer_notes,
        });
    }

    /// Enter a digit: place the value, or toggle a pencil mark in notes
    /// mode. True when the board changed.
    pub fn enter_digit(&mut self, digit: u8) -> bool {
        if !self.running() {
            return false;
        }
        debug_assert!((1..=9).contains(&digit));
        self.pinned = digit;
        let i = self.selected_idx();
        if self.values[i] == digit {
            return false; // already showing this digit: just pins it
        }
        if self.given[i] {
            self.say("Locked cell");
            return false;
        }
        if self.notes_mode {
            if self.values[i] != 0 {
                self.say("Erase the digit first (e), then note");
                return false;
            }
            self.push_undo(i, Vec::new());
            self.notes[i] ^= 1 << digit;
            return true;
        }
        // Auto-clean peer notes when a correct digit is placed.
        let correct = self.solution[i] == digit;
        let peers = if correct {
            self.clear_peer_notes(i, digit)
        } else {
            Vec::new()
        };
        self.push_undo(i, peers);
        self.values[i] = digit;
        self.notes[i] = 0;
        if !correct {
            // Mistakes are cumulative: fixing or undoing the cell later
            // must not decrement this counter.
            self.mistakes = self.mistakes.saturating_add(1);
            self.say("Not quite — that digit is wrong");
        }
        self.mark_finished_if_done();
        true
    }

    /// Whether the notes can be filled in: some empty cell has none, and no
    /// digit is wrong. Front ends offer it only then.
    pub fn can_fill_notes(&self) -> bool {
        self.fill_notes_bar().is_none()
    }

    /// Why the notes can't be filled in, if they can't.
    fn fill_notes_bar(&self) -> Option<&'static str> {
        // A wrong digit would keep a right one out of its peers' notes.
        if (0..CELLS).any(|i| self.values[i] != 0 && !self.is_correct(i)) {
            return Some("Fix the wrong digit first");
        }
        let mut empty = (0..CELLS).filter(|&i| self.values[i] == 0);
        if empty.all(|i| self.notes[i] != 0) {
            return Some("Every empty cell has notes already");
        }
        None
    }

    /// Note every digit that still fits, going by the placed digits, as one
    /// edit to undo. When only a few cells have none and every other note
    /// includes its cell's answer, the rest are candidates you may have
    /// crossed some out of, so only the bare cells are filled; otherwise
    /// they are pair marks, and every empty cell is noted afresh. Refused,
    /// saying why, unless `can_fill_notes`. True when the board changed.
    pub fn fill_notes(&mut self) -> bool {
        if !self.running() {
            return false;
        }
        if let Some(why) = self.fill_notes_bar() {
            self.say(why);
            return false;
        }
        let empty = |i: &usize| self.values[*i] == 0;
        let few = rules::cells_to_note(self);
        let misses = |i: usize| self.notes[i] != 0 && self.notes[i] & (1 << self.solution[i]) == 0;
        let marks = (0..CELLS).filter(empty).any(misses);
        let cells: Vec<usize> = if few.is_empty() || marks {
            (0..CELLS).filter(empty).collect()
        } else {
            few
        };
        // Undo selects the cell its entry is for: the one you are on, if
        // it is among them.
        let here = self.selected_idx();
        let first = if cells.contains(&here) {
            here
        } else {
            cells[0]
        };
        let others = cells.iter().filter(|&&i| i != first);
        let before = others.map(|&i| (i as u8, self.notes[i])).collect();
        self.push_undo(first, before);
        for i in cells {
            self.notes[i] = candidates_mask(&self.values, i);
        }
        self.say("Notes filled in (u to undo)");
        true
    }

    /// Clear the selected cell (value + notes) unless it is a given. True
    /// when there was something to clear.
    pub fn erase(&mut self) -> bool {
        if !self.running() {
            return false;
        }
        let i = self.selected_idx();
        if self.given[i] {
            self.say("Locked cell");
            return false;
        }
        if self.values[i] == 0 && self.notes[i] == 0 {
            return false;
        }
        self.push_undo(i, Vec::new());
        self.values[i] = 0;
        self.notes[i] = 0;
        true
    }

    /// Put back the cells `e` remembers, and return an entry remembering
    /// them as they were just now, to step the other way.
    fn revert(&mut self, e: UndoEntry) -> UndoEntry {
        let cell = usize::from(e.cell);
        let back = UndoEntry {
            cell: e.cell,
            prev_value: self.values[cell],
            prev_notes: self.notes[cell],
            peer_notes: e
                .peer_notes
                .iter()
                .map(|&(p, _)| (p, self.notes[usize::from(p)]))
                .collect(),
        };
        for (p, prev) in e.peer_notes {
            self.notes[usize::from(p)] = prev;
        }
        self.values[cell] = e.prev_value;
        self.notes[cell] = e.prev_notes;
        self.select_cell(cell);
        back
    }

    /// Whether `undo` would step back, for a button to say so before it is
    /// pressed.
    pub fn can_undo(&self) -> bool {
        self.running() && !self.undo.is_empty()
    }

    /// Whether `redo` would step forward again.
    pub fn can_redo(&self) -> bool {
        self.running() && !self.redo.is_empty()
    }

    /// Step back one edit. A solved puzzle stays solved. Mistakes stay
    /// counted: the counter is cumulative.
    pub fn undo(&mut self) -> bool {
        if !self.running() {
            return false;
        }
        let Some(e) = self.undo.pop() else {
            self.say("Nothing to undo");
            return false;
        };
        let back = self.revert(e);
        self.redo.push(back);
        true
    }

    /// Step forward again over the last undo. A wrong digit redone isn't
    /// counted twice. Redo never solves the puzzle: it only goes back to
    /// boards that were undone, and a solved one can't be.
    pub fn redo(&mut self) -> bool {
        if !self.running() {
            return false;
        }
        let Some(e) = self.redo.pop() else {
            self.say("Nothing to redo");
            return false;
        };
        let back = self.revert(e);
        self.undo.push(back);
        true
    }

    /// Clear every digit and note you put in, back to the givens. The
    /// clock, the mistakes and the tutor count carry on, and the game
    /// stays begun; the undo history goes, since there's nothing left to
    /// step back through. True when there was anything to clear.
    pub fn restart(&mut self) -> bool {
        if self.paused || self.completed || !self.has_progress() {
            return false;
        }
        for i in (0..CELLS).filter(|&i| !self.given[i]) {
            self.values[i] = 0;
            self.notes[i] = 0;
        }
        self.undo.clear();
        self.redo.clear();
        self.pinned = 0;
        self.restarted = true;
        true
    }

    /// Whether anything has been put on the board: a digit, a note, or an
    /// edit since undone. A game without any is no loss to drop.
    pub fn has_progress(&self) -> bool {
        !self.undo.is_empty()
            || !self.redo.is_empty()
            || (0..CELLS).any(|i| !self.given[i] && (self.values[i] != 0 || self.notes[i] != 0))
    }

    /// Whether the game has been begun: anything on the board, or a
    /// restart that cleared it. Dropping a game begun ends its level's
    /// streak; restarting is starting over, not starting fresh.
    pub fn begun(&self) -> bool {
        self.restarted || self.has_progress()
    }

    /// Count one opening of the tutor.
    pub fn use_tutor(&mut self) {
        self.tutor_used = self.tutor_used.saturating_add(1);
    }

    /// Apply the tutor's step. A placement goes in the way a correct entry
    /// does; an elimination crosses candidates out of the notes, which only
    /// makes sense when the notes are full candidates. One undo entry
    /// covers the whole step. False means nothing was applied.
    pub fn apply_step(&mut self, step: &Step, mode: NoteMode) -> bool {
        if !self.running() {
            return false;
        }
        match &step.effect {
            Effect::Place { cell, digit } => {
                self.place_correct(*cell, *digit);
                true
            }
            Effect::Eliminate(removals) => {
                let Some(&(first, _)) = removals.first() else {
                    return false;
                };
                if mode != NoteMode::Full {
                    return false;
                }
                let others = removals[1..]
                    .iter()
                    .map(|&(cell, _)| (cell as u8, self.notes[cell]))
                    .collect();
                self.push_undo(first, others);
                for &(cell, mask) in removals {
                    self.notes[cell] &= !mask;
                }
                true
            }
        }
    }

    /// Place the right digit in `cell`, as the tutor's "put it in for me".
    /// False if the game is paused or finished, so nothing was placed.
    pub fn place_answer(&mut self, cell: usize) -> bool {
        if !self.running() {
            return false;
        }
        self.place_correct(cell, self.solution[cell]);
        true
    }

    fn place_correct(&mut self, cell: usize, digit: u8) {
        self.select_cell(cell);
        let peers = self.clear_peer_notes(cell, digit);
        self.push_undo(cell, peers);
        self.values[cell] = digit;
        self.notes[cell] = 0;
        self.mark_finished_if_done();
    }

    fn is_correct(&self, i: usize) -> bool {
        self.values[i] != 0 && self.values[i] == self.solution[i]
    }

    /// How many of each digit are still missing (for the number bar).
    pub fn remaining(&self) -> [u32; 10] {
        let mut out = [9u32; 10];
        out[0] = 0;
        for i in (0..CELLS).filter(|&i| self.is_correct(i)) {
            out[usize::from(self.values[i])] -= 1;
        }
        out
    }

    /// True when the current value breaks Sudoku rules or disagrees with
    /// the solution. Used for red error highlighting.
    pub fn cell_error(&self, i: usize) -> bool {
        let v = self.values[i];
        if v == 0 || self.given[i] {
            return false;
        }
        // A correct digit can still conflict if the user duplicated it
        // elsewhere (both cells show the error).
        v != self.solution[i] || peers(i).any(|p| self.values[p] == v)
    }

    /// Blanks filled correctly so far, out of the puzzle's blanks.
    pub fn progress(&self) -> (usize, usize) {
        let open = || (0..CELLS).filter(|&i| !self.given[i]);
        let done = open().filter(|&i| self.is_correct(i)).count();
        (done, open().count())
    }

    /// Show a transient message in the header.
    pub fn say(&mut self, msg: &str) {
        self.status = Some((msg.to_string(), Instant::now()));
    }

    /// Current transient message, if younger than `ttl`.
    pub fn message(&self, ttl: Duration) -> Option<&str> {
        self.status
            .as_ref()
            .filter(|(_, t)| t.elapsed() < ttl)
            .map(|(m, _)| m.as_str())
    }

    /// What is saved, borrowed from the game, to write out.
    pub(crate) fn saved_ref(&self) -> SavedGameRef<'_> {
        let puzzle: Board = std::array::from_fn(|i| if self.given[i] { self.values[i] } else { 0 });
        SavedGameRef {
            version: SAVE_VERSION,
            difficulty: self.difficulty.name(),
            puzzle: BoardText::new(&puzzle),
            solution: BoardText::new(&self.solution),
            values: BoardText::new(&self.values),
            notes: &self.notes,
            selected: self.selected,
            notes_mode: self.notes_mode,
            mistakes: self.mistakes,
            tutor_used: self.tutor_used,
            elapsed_ms: u64::try_from(self.elapsed().as_millis()).unwrap_or(u64::MAX),
            undo: &self.undo,
            redo: &self.redo,
            restarted: self.restarted,
        }
    }

    /// Rebuild a game from a save, refusing anything that isn't a
    /// consistent, unfinished, uniquely solvable puzzle.
    pub fn restore(s: SavedGame) -> Result<Game, String> {
        // Version 1 was written before the tutor, with the old level names.
        let difficulty = match s.version {
            1 => Difficulty::from_legacy_name(&s.difficulty),
            SAVE_VERSION => Difficulty::from_name(&s.difficulty),
            v => return Err(format!("unknown save version {v}")),
        }
        .ok_or_else(|| format!("unknown level {}", s.difficulty))?;
        let board = |name: &str, text: &str| {
            parse_board(text).ok_or_else(|| format!("unreadable {name} board"))
        };
        let puzzle = board("puzzle", &s.puzzle)?;
        let solution = board("solution", &s.solution)?;
        let values = board("values", &s.values)?;
        let consistent = is_valid_solution(&solution)
            && is_unique(&puzzle)
            && solve_one(&puzzle) == Some(solution)
            && (0..CELLS).all(|i| puzzle[i] == 0 || values[i] == puzzle[i])
            && values != solution
            && s.notes.len() == CELLS
            && s.notes.iter().all(|&m| m & !ALL_DIGITS == 0)
            && s.selected.0 < 9
            && s.selected.1 < 9
            && s.undo.iter().chain(&s.redo).all(|e| e.fits(&puzzle));
        if !consistent {
            return Err("inconsistent save".to_string());
        }
        let mut game = Game::new(difficulty, puzzle, solution);
        game.values = values;
        game.notes.copy_from_slice(&s.notes);
        game.selected = s.selected;
        game.notes_mode = s.notes_mode;
        game.mistakes = s.mistakes;
        game.tutor_used = s.tutor_used;
        game.banked = Duration::from_millis(s.elapsed_ms);
        game.paused = true;
        game.undo = s.undo;
        game.redo = s.redo;
        game.restarted = s.restarted;
        Ok(game)
    }
}

/// A game as the JSON a save file holds, through the production writer.
#[cfg(test)]
pub(crate) fn saved(g: &Game) -> serde_json::Value {
    serde_json::to_value(g.saved_ref()).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::Technique;
    use crate::sudoku::test_board;

    fn test_game() -> Game {
        let (p, s) = test_board();
        Game::new(Difficulty::Easy, p, s)
    }

    #[test]
    fn apply_step_places_a_single_and_clears_peer_notes() {
        let mut g = test_game();
        let cell = (0..CELLS).find(|&i| g.values[i] == 0).unwrap();
        let digit = g.solution[cell];
        let peer = peers(cell).find(|&p| g.values[p] == 0).unwrap();
        g.notes[peer] = 1 << digit | 1 << (digit % 9 + 1);
        let before = g.notes[peer];
        let step = Step {
            technique: Technique::NakedSingle,
            effect: Effect::Place { cell, digit },
            pattern: Default::default(),
            why: String::new(),
        };
        assert!(g.apply_step(&step, NoteMode::PairMarks));
        assert_eq!(g.values[cell], digit);
        assert_eq!(g.notes[peer], before & !(1 << digit));
        assert_eq!(g.selected_idx(), cell);
        g.undo();
        assert_eq!(g.values[cell], 0);
        assert_eq!(g.notes[peer], before);
    }

    #[test]
    fn apply_step_removes_notes_in_full_mode_and_one_undo_restores_them() {
        let mut g = test_game();
        let cells: Vec<usize> = (0..CELLS).filter(|&i| g.values[i] == 0).take(2).collect();
        g.notes[cells[0]] = 0b110;
        g.notes[cells[1]] = 0b1100;
        let step = Step {
            technique: Technique::Pointing,
            effect: Effect::Eliminate(vec![(cells[0], 0b10), (cells[1], 0b100)]),
            pattern: Default::default(),
            why: String::new(),
        };
        assert!(g.apply_step(&step, NoteMode::Full));
        assert_eq!((g.notes[cells[0]], g.notes[cells[1]]), (0b100, 0b1000));
        g.undo();
        assert_eq!((g.notes[cells[0]], g.notes[cells[1]]), (0b110, 0b1100));
    }

    #[test]
    fn place_answer_enters_the_solution_digit_and_undoes() {
        let mut g = test_game();
        let cell = (0..CELLS).find(|&i| g.values[i] == 0).unwrap();
        g.place_answer(cell);
        assert_eq!(g.values[cell], g.solution[cell]);
        assert_eq!(g.mistakes, 0);
        g.undo();
        assert_eq!(g.values[cell], 0);
    }

    #[test]
    fn apply_step_refuses_eliminations_in_pair_mark_mode() {
        let mut g = test_game();
        let cell = (0..CELLS).find(|&i| g.values[i] == 0).unwrap();
        g.notes[cell] = 0b110;
        let step = Step {
            technique: Technique::Pointing,
            effect: Effect::Eliminate(vec![(cell, 0b10)]),
            pattern: Default::default(),
            why: String::new(),
        };
        assert!(!g.apply_step(&step, NoteMode::PairMarks));
        assert_eq!(g.notes[cell], 0b110);
        g.undo();
        assert_eq!(g.notes[cell], 0b110);
    }

    #[test]
    fn version_1_saves_resume_at_the_level_their_puzzle_belongs_to() {
        let g = test_game();
        for (old, new) in [
            ("Zen", Difficulty::Master),
            ("Expert", Difficulty::Hard),
            ("Medium", Difficulty::Easy),
            ("Easy", Difficulty::Easy),
            ("Hard", Difficulty::Medium),
        ] {
            let mut v = saved(&g);
            v["version"] = 1.into();
            v["difficulty"] = old.into();
            let back = Game::restore(serde_json::from_value(v).unwrap()).unwrap();
            assert_eq!(back.difficulty, new, "{old}");
        }
    }

    #[test]
    fn a_save_with_clashing_givens_is_refused() {
        let (_, mut solution) = test_board();
        // Two 3s in row 1, column 1 and box 1.
        solution[0] = 3;
        let mut puzzle = solution;
        puzzle[CELLS - 1] = 0;
        let saved = serde_json::from_value::<SavedGame>(saved(&Game::new(
            Difficulty::Easy,
            puzzle,
            solution,
        )))
        .unwrap();
        assert!(Game::restore(saved).is_err());
    }

    #[test]
    fn version_2_saves_use_current_names_and_reject_unknown_ones() {
        let mut v = saved(&test_game());
        assert_eq!(v["version"], 2);
        v["difficulty"] = "Master".into();
        let back = Game::restore(serde_json::from_value(v.clone()).unwrap()).unwrap();
        assert_eq!(back.difficulty, Difficulty::Master);
        v["difficulty"] = "Expert".into();
        assert!(Game::restore(serde_json::from_value(v).unwrap()).is_err());
    }

    #[test]
    fn old_saves_with_hints_resume_as_ordinary_entries() {
        let mut g = test_game();
        g.set_selected(0, 2);
        g.enter_digit(4); // correct, as a hint would have placed it
        let mut v = saved(&g);
        let fields = v.as_object_mut().unwrap();
        fields.remove("tutor_used");
        fields.insert("hints_used".into(), 2.into());
        fields.insert("hinted".into(), serde_json::json!([idx(0, 2)]));
        for entry in fields["undo"].as_array_mut().unwrap() {
            entry["prev_hinted"] = false.into();
        }
        let mut back = Game::restore(serde_json::from_value(v).unwrap()).unwrap();
        assert_eq!(back.tutor_used, 2);
        back.set_paused(false);
        back.set_selected(0, 2);
        back.erase();
        assert_eq!(back.values[idx(0, 2)], 0, "a hinted cell no longer locks");
    }

    fn solve_all(g: &mut Game) {
        for i in 0..CELLS {
            if !g.given[i] {
                g.set_selected(row_of(i), col_of(i));
                g.notes_mode = false;
                g.enter_digit(g.solution[i]);
            }
        }
    }

    #[test]
    fn fill_notes_notes_every_candidate_and_one_undo_takes_them_back() {
        let mut g = test_game();
        let empty: Vec<usize> = (0..CELLS).filter(|&i| g.values[i] == 0).collect();
        // A pair mark: not the whole of what fits there.
        g.notes[empty[4]] = 1 << 1;
        let before = g.notes;
        g.select_cell(empty[2]);
        assert!(g.fill_notes());
        for &i in &empty {
            assert_eq!(g.notes[i], candidates_mask(&g.values, i));
            assert_ne!(g.notes[i] & 1 << g.solution[i], 0, "the answer is noted");
        }
        assert_eq!(g.tutor_used, 0, "costs nothing");
        assert_eq!(g.mistakes, 0);
        g.undo();
        assert_eq!(g.notes, before);
        assert_eq!(g.selected_idx(), empty[2], "undo leaves you where you were");
        g.redo();
        assert_ne!(g.notes, before);
        // Its undo entry is one a save can hold.
        let back = Game::restore(serde_json::from_value(saved(&g)).unwrap()).unwrap();
        assert_eq!(back.notes, g.notes);
    }

    #[test]
    fn fill_notes_never_puts_back_what_you_crossed_out() {
        let mut g = test_game();
        assert!(g.fill_notes());
        let crossed = (0..CELLS)
            .find(|&i| g.values[i] == 0 && g.notes[i].count_ones() > 2)
            .unwrap();
        let bit = 1
            << (1..=9)
                .find(|&d| g.notes[crossed] & 1 << d != 0 && d != g.solution[crossed])
                .unwrap();
        g.notes[crossed] &= !bit;
        let kept = g.notes[crossed];
        // Full notes: there is nothing to fill.
        assert!(!g.fill_notes());
        assert_eq!(g.notes[crossed], kept);
        // One bare cell: only it is filled.
        let bare = (0..CELLS)
            .find(|&i| g.values[i] == 0 && i != crossed)
            .unwrap();
        g.notes[bare] = 0;
        assert!(g.fill_notes());
        assert_eq!(g.notes[bare], candidates_mask(&g.values, bare));
        assert_eq!(g.notes[crossed], kept);
    }

    /// Pairs and triples marked nearly everywhere, then everything: a mark
    /// without its cell's answer shows the notes aren't candidates yet, so
    /// keeping it would show a hidden single that isn't one.
    #[test]
    fn fill_notes_redoes_pair_marks_however_few_cells_are_bare() {
        let mut g = test_game();
        assert!(g.can_fill_notes(), "no notes yet");
        assert!(g.fill_notes());
        assert!(!g.can_fill_notes(), "nothing left to fill");
        let full = g.notes;
        let empty: Vec<usize> = (0..CELLS).filter(|&i| g.values[i] == 0).collect();
        g.notes[empty[4]] = 1 << (g.solution[empty[4]] % 9 + 1);
        g.notes[empty[9]] = 0;
        let before = g.notes;
        assert!(g.can_fill_notes());
        assert!(g.fill_notes());
        assert_eq!(g.notes, full);
        g.undo();
        assert_eq!(g.notes, before, "one undo brings the marks back");
    }

    #[test]
    fn fill_notes_waits_for_a_wrong_digit_and_a_running_game() {
        let mut g = test_game();
        let i = g.selected_idx();
        g.enter_digit(g.solution[i] % 9 + 1);
        let before = g.notes;
        assert!(!g.can_fill_notes());
        assert!(!g.fill_notes());
        assert_eq!(g.notes, before);
        g.undo();
        g.set_paused(true);
        assert!(!g.fill_notes());
        g.set_paused(false);
        assert!(g.fill_notes());
    }

    #[test]
    fn select_empty_goes_round_the_empty_cells_both_ways() {
        let mut g = test_game();
        let empty: Vec<usize> = (0..CELLS).filter(|&i| g.values[i] == 0).collect();
        g.select_cell(empty[0]);
        for &i in empty[1..].iter().chain(&empty[..1]) {
            g.select_empty(false);
            assert_eq!(g.selected_idx(), i);
        }
        for &i in empty.iter().rev() {
            g.select_empty(true);
            assert_eq!(g.selected_idx(), i);
        }
        solve_all(&mut g);
        let at = g.selected;
        g.select_empty(false);
        assert_eq!(g.selected, at, "nowhere to go");
    }

    #[test]
    fn starts_on_first_editable_cell() {
        let g = test_game();
        assert_eq!(g.selected, (0, 2));
    }

    #[test]
    fn clicked_digits_pin_the_highlight_and_arrows_only_peek() {
        // Row 0 is 5 3 _ _ 7 _ _ _ _.
        let mut g = test_game();
        assert_eq!(g.highlight(), 0, "nothing picked yet");
        g.click(0, 1);
        assert_eq!(g.highlight(), 3);
        g.click(0, 2);
        assert_eq!(g.highlight(), 3, "an empty cell keeps it");
        g.move_selection(0, 2);
        assert_eq!(g.highlight(), 7, "the 7 shows while you're on it");
        g.move_selection(0, 1);
        assert_eq!(g.highlight(), 3, "but passing it doesn't steal the pin");
    }

    #[test]
    fn typed_digits_pin_the_highlight() {
        let mut g = test_game();
        g.toggle_notes_mode();
        g.set_selected(0, 2);
        g.enter_digit(2);
        g.move_selection(0, 1);
        assert_eq!(g.highlight(), 2, "a typed note pins its digit");
        g.set_selected(0, 0); // a given 5
        g.enter_digit(5);
        assert_eq!(g.status, None, "typing a cell's own digit just pins it");
        g.set_selected(0, 3);
        assert_eq!(g.highlight(), 5);
    }

    #[test]
    fn correct_entry_is_quiet_and_wrong_counts_a_mistake() {
        let mut g = test_game();
        // First empty cell is (0,2) with solution 4.
        g.set_selected(0, 2);
        g.enter_digit(4);
        assert_eq!(g.mistakes, 0);
        assert_eq!(g.values[idx(0, 2)], 4);
        g.enter_digit(9);
        assert_eq!(g.mistakes, 1);
        assert!(g.cell_error(idx(0, 2)));
    }

    #[test]
    fn duplicate_of_a_correct_digit_flags_both_cells() {
        let mut g = test_game();
        g.set_selected(0, 2);
        g.enter_digit(4); // correct
        g.set_selected(0, 3);
        g.enter_digit(4); // wrong, and duplicates (0,2) in row 0
        assert!(g.cell_error(idx(0, 3)));
        assert!(g.cell_error(idx(0, 2)));
        assert!(!g.cell_error(idx(0, 0)), "givens never flag");
    }

    #[test]
    fn notes_toggle_and_undo_restore() {
        let mut g = test_game();
        g.set_selected(0, 2);
        g.toggle_notes_mode();
        g.enter_digit(3);
        g.enter_digit(7);
        assert_eq!(g.notes[idx(0, 2)], (1 << 3) | (1 << 7));
        g.undo();
        assert_eq!(g.notes[idx(0, 2)], 1 << 3);
        g.undo();
        assert_eq!(g.notes[idx(0, 2)], 0);
    }

    #[test]
    fn redo_steps_forward_again_until_a_new_edit() {
        let mut g = test_game();
        // (0,2) is 4: placing it clears the 4 noted in (0,3).
        g.toggle_notes_mode();
        g.set_selected(0, 3);
        g.enter_digit(4);
        g.toggle_notes_mode();
        g.set_selected(0, 2);
        g.enter_digit(4);
        g.set_selected(0, 3);
        g.enter_digit(9); // wrong
        assert_eq!(g.mistakes, 1);
        let after = (g.values, g.notes);
        assert!(g.undo() && g.undo());
        assert_eq!(g.notes[idx(0, 3)], 1 << 4, "the cleared note is back");
        assert!(g.redo() && g.redo());
        assert_eq!((g.values, g.notes), after);
        assert_eq!(g.mistakes, 1, "a redone wrong digit isn't counted again");
        assert!(!g.redo());
        assert_eq!(g.message(Duration::from_secs(5)), Some("Nothing to redo"));
        g.undo();
        g.set_selected(1, 1);
        g.enter_digit(7); // a new edit
        assert!(!g.redo(), "a new edit drops what was undone");
    }

    #[test]
    fn can_undo_and_can_redo_say_what_undo_and_redo_would_do() {
        let mut g = test_game();
        let can = |g: &Game| (g.can_undo(), g.can_redo());
        assert_eq!(can(&g), (false, false), "a new game");
        g.set_selected(0, 2);
        g.enter_digit(4);
        assert_eq!(can(&g), (true, false));
        g.set_paused(true);
        assert_eq!(can(&g), (false, false), "paused");
        g.set_paused(false);
        g.undo();
        assert_eq!(can(&g), (false, true));
        g.set_paused(true);
        assert_eq!(can(&g), (false, false), "paused");
        g.set_paused(false);
        g.redo();
        assert_eq!(can(&g), (true, false));
        g.undo();
        g.enter_digit(4);
        assert_eq!(can(&g), (true, false), "a new edit drops the redo");
        solve_all(&mut g);
        assert_eq!(can(&g), (false, false), "solved");
    }

    #[test]
    fn restart_clears_your_entries_and_keeps_the_rest() {
        let mut g = test_game();
        assert!(!g.has_progress());
        assert!(!g.restart(), "nothing to clear");
        g.set_selected(0, 2);
        g.enter_digit(9); // wrong
        g.toggle_notes_mode();
        g.set_selected(0, 3);
        g.enter_digit(6);
        g.use_tutor();
        assert!(g.has_progress());
        assert!(g.restart());
        let (puzzle, _) = test_board();
        assert_eq!(g.values, puzzle);
        assert!(g.notes.iter().all(|&m| m == 0));
        assert_eq!((g.mistakes, g.tutor_used), (1, 1), "carried on");
        assert!(!g.undo() && !g.redo(), "no history left");
        assert!(!g.has_progress());
    }

    #[test]
    fn saves_round_trip_through_json() {
        let mut g = test_game();
        g.set_selected(0, 2);
        g.enter_digit(9); // wrong
        g.toggle_notes_mode();
        g.set_selected(1, 1);
        g.enter_digit(4);
        g.enter_digit(8);
        g.toggle_notes_mode();
        g.set_selected(0, 3);
        g.enter_digit(6); // correct
        g.use_tutor();
        let json = saved(&g);
        let elapsed_ms = json["elapsed_ms"].as_u64().unwrap();
        let mut back = Game::restore(serde_json::from_value(json).unwrap()).unwrap();
        assert_eq!(back.difficulty, g.difficulty);
        assert_eq!(back.values, g.values);
        assert_eq!(back.given, g.given);
        assert_eq!(back.notes, g.notes);
        assert_eq!(back.selected, g.selected);
        assert_eq!(back.mistakes, 1);
        assert_eq!(back.tutor_used, 1);
        assert!(back.paused, "restored games wait with the clock stopped");
        assert!(!back.completed);
        assert_eq!(back.elapsed(), Duration::from_millis(elapsed_ms));
        back.set_paused(false);
        // Undo history survives the trip.
        for _ in 0..4 {
            back.undo();
            g.undo();
            assert_eq!(back.values, g.values);
            assert_eq!(back.notes, g.notes);
        }
        assert_eq!(back.values[idx(0, 2)], 0, "back to the start");
    }

    #[test]
    fn restore_rejects_tampered_or_finished_saves() {
        let good = serde_json::from_value::<SavedGame>(saved(&test_game())).unwrap();
        assert!(Game::restore(good.clone()).is_ok());
        let tampered: [fn(&mut SavedGame); 9] = [
            |s| s.version = 99,
            |s| s.values.replace_range(0..1, "9"), // overwrites a given
            |s| s.solution.replace_range(0..2, "35"),
            |s| s.puzzle = "0".repeat(81),     // not unique
            |s| s.values = s.solution.clone(), // already solved
            |s| s.notes[2] = 1,                // bit 0 isn't a digit
            |s| s.selected = (9, 0),
            // A cell off the board.
            |s| {
                s.undo.push(UndoEntry {
                    cell: 81,
                    prev_value: 0,
                    prev_notes: 0,
                    peer_notes: Vec::new(),
                })
            },
            // Undo history that could never come from play: editing a given.
            |s| {
                s.undo.push(UndoEntry {
                    cell: 0,
                    prev_value: 0,
                    prev_notes: 0,
                    peer_notes: Vec::new(),
                })
            },
        ];
        for (n, tamper) in tampered.iter().enumerate() {
            let mut s = good.clone();
            tamper(&mut s);
            assert!(Game::restore(s).is_err(), "tampering #{n} slipped through");
        }
    }

    #[test]
    fn a_cell_beyond_the_board_in_a_save_is_refused() {
        let mut g = test_game();
        g.set_selected(0, 2);
        g.enter_digit(4);
        let json = saved(&g);
        assert!(serde_json::from_value::<SavedGame>(json.clone()).is_ok());
        for (field, bad) in [("cell", 81), ("cell", 300), ("peer", 81), ("peer", 300)] {
            let mut v = json.clone();
            let entry = &mut v["undo"][0];
            if field == "cell" {
                entry["cell"] = bad.into();
            } else {
                entry["peer_notes"] = serde_json::json!([[bad, 2]]);
            }
            let refused =
                serde_json::from_value::<SavedGame>(v).map_or(true, |s| Game::restore(s).is_err());
            assert!(refused, "{field} {bad}");
        }
    }

    #[test]
    fn repeated_wrong_digit_does_not_inflate_mistakes() {
        let mut g = test_game();
        // First empty cell is (0,2) with solution 4; 9 is wrong.
        g.set_selected(0, 2);
        g.enter_digit(9);
        g.enter_digit(9);
        g.enter_digit(9);
        assert_eq!(g.mistakes, 1, "re-entering the same wrong digit is a no-op");
    }

    #[test]
    fn mistakes_survive_undo() {
        let mut g = test_game();
        // First empty cell is (0,2) with solution 4; 9 is wrong.
        g.set_selected(0, 2);
        g.enter_digit(9);
        assert_eq!(g.mistakes, 1);
        g.undo();
        assert_eq!(g.values[idx(0, 2)], 0);
        assert_eq!(
            g.mistakes, 1,
            "undo must not erase a mistake from the count"
        );
        // Finish the puzzle correctly: the win screen must still report 1.
        solve_all(&mut g);
        assert!(g.completed);
        assert_eq!(g.mistakes, 1);
    }

    #[test]
    fn completing_every_cell_wins() {
        let mut g = test_game();
        solve_all(&mut g);
        assert!(g.completed);
        let (done, total) = g.progress();
        assert_eq!((done, total), (51, 51), "counts the 51 blanks, not givens");
        assert_eq!(g.remaining(), [0; 10]);
        // A solved board is frozen: not even notes mode changes.
        g.toggle_notes_mode();
        assert!(!g.notes_mode);
    }

    #[test]
    fn counters_saturate_instead_of_wrapping() {
        let mut g = test_game();
        g.mistakes = u32::MAX;
        g.tutor_used = u32::MAX;
        g.set_selected(0, 2);
        g.enter_digit(9);
        g.use_tutor();
        assert_eq!((g.mistakes, g.tutor_used), (u32::MAX, u32::MAX));
    }

    #[test]
    fn remaining_counts_only_correct_placements() {
        let mut g = test_game();
        let before = g.remaining();
        g.set_selected(0, 2);
        g.enter_digit(9); // wrong: 9 still missing the same number of times
        assert_eq!(g.remaining()[9], before[9]);
        g.enter_digit(4); // correct
        assert_eq!(g.remaining()[4], before[4] - 1);
    }

    #[test]
    fn selection_wraps_around_board_edges() {
        let mut g = test_game();
        g.set_selected(0, 4);
        g.move_selection(-1, 0);
        assert_eq!(g.selected, (8, 4));
        g.move_selection(1, 0);
        assert_eq!(g.selected, (0, 4));
        g.set_selected(5, 0);
        g.move_selection(0, -1);
        assert_eq!(g.selected, (5, 8));
        g.move_selection(0, 1);
        assert_eq!(g.selected, (5, 0));
    }

    #[test]
    fn erase_and_peer_note_cleanup() {
        let mut g = test_game();
        // Pencil 4 in a peer of (0,2), then place the correct 4: peer note clears.
        g.toggle_notes_mode();
        g.set_selected(0, 0); // given cell: notes refused, stays empty
        g.enter_digit(4);
        assert_eq!(g.notes[idx(0, 0)], 0);
        g.set_selected(1, 1);
        g.enter_digit(4);
        assert_ne!(g.notes[idx(1, 1)], 0);
        g.toggle_notes_mode();
        g.set_selected(0, 2);
        g.enter_digit(4);
        assert_eq!(g.notes[idx(1, 1)] & (1 << 4), 0);
        // Undo brings the peer's pencil mark back.
        g.undo();
        assert_ne!(g.notes[idx(1, 1)] & (1 << 4), 0);
    }
}
