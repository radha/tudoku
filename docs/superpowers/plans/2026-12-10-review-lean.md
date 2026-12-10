# Review Leanness Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Remove the dead code, the logic written twice and the state that could be derived that the 2026-12-09 full review found (findings L1-L34), with no change in behaviour.

**Architecture:** Deletions and merges only; nothing the player sees changes. Each task is one area of the tree and is safe to drop without affecting the others, except where a task names another. Solver tasks are checked by the same hash harness as the speed plan; everything else by the existing suite, which is the specification here.

**Tech Stack:** Rust 2024 workspace: `tudoku` (ratatui 0.30, crossterm 0.29, signal-hook) and `tudoku-core`. No new dependencies; one is narrowed.

**Spec:** `docs/superpowers/specs/2026-12-09-code-review-findings.md` (section "L: leanness", including its "Leave alone" list).

## Global Constraints

- Line numbers are as of commit `5b09c58`; the bug-fix and speed plans run first and move lines. Find code by the function named.
- Work on branch `review/lean`, cut after the bug-fix and speed plans have merged. One commit per task (Task 9 has two). Do not push or merge without the owner's say-so.
- Gate after every task, all clean: `cargo test --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo fmt --all --check`.
- No behaviour change: no drawn frame, saved file, dealt puzzle, solver step or explanation may differ. `chain_steps_are_unchanged` (its `DIGEST`) and `deal_is_unchanged_for_a_seed` pass with their constants untouched.
- A test is deleted only when the task names it and says why it tests nothing or repeats another. Every other test passes unchanged or is adapted to a renamed item without weakening an assertion.
- Do not touch what the spec lists under "Leave alone".
- A simplification that does not make the code shorter or plainer is skipped, not forced; say so in the task's commit message.
- Never run the `tudoku` binary without `XDG_DATA_HOME` set to a temporary directory.
- Commit messages end with the session's attribution trailer.

## Review Focus

What a deletion or merge is most likely to break without a test noticing, each pinned in the task named:

1. Saves written by older versions (version 1 game saves, version 0 stats) must still load after the second serializer and `merge` go. (Task 2: the legacy-save and legacy-stats tests stay and pass.)
2. The order random numbers are drawn in when `try_deal` and `try_practice` merge: one extra draw changes every dealt puzzle. (Task 3: `deal_is_unchanged_for_a_seed`.)
3. An example or lesson layout asked for from two threads, or for a technique at index 0 or 45, once they are memoised. (Task 8: a test asks for every technique twice and compares pointers.)
4. Mouse wheel over the side panel with no lesson showing, with a popup up, and on the library map: no scroll, no redraw. (Task 11.)
5. Arrow and hjkl keys in every mode after the key tables merge: board, title menu, library map, lesson, levels popup. (Task 10: a table-driven test over all five.)

---

### Task 1: Baseline

Nothing in the repo changes in this task.

- [ ] **Step 1: Build the hash harness** exactly as Task 1 of `docs/superpowers/plans/2026-12-10-review-solver-speed.md` describes (outside the repo, in this session's scratch directory) and save its output as the baseline: the `steps` hash, the `finds` hash and the three `grades` hashes with their µs per puzzle.
- [ ] **Step 2: Record the size of things:** `git ls-files '*.rs' | grep -v '^docs/' | xargs wc -l | tail -1`, the release binary's size, the number of tests each crate runs, and the wall time of `cargo test --workspace`.

---

### Task 2: Engine dead code (L1, L2, L9)

**Files:**
- Modify: `core/src/game.rs`, `core/src/sudoku.rs`, `core/src/store.rs`, `core/src/deal.rs`, `core/src/logic/mod.rs`

- [ ] **Step 1: One serializer (L1).** Delete `Game::snapshot()`, `Serialize` on `SavedGame`, `sudoku::format_board` and the test `the_borrowed_save_is_the_snapshot_byte_for_byte`. Tests that need a `SavedGame` or its JSON get it from the production path through one test helper in `game.rs`:

```rust
#[cfg(test)]
fn saved(g: &Game) -> serde_json::Value {
    serde_json::to_value(g.saved_ref()).unwrap()
}
```

and `serde_json::from_value::<SavedGame>(saved(&g))` where the struct is wanted. The `parse_board(&format_board(..))` round trip in `sudoku.rs` becomes a `parse_board` test on a literal 81-character string. `core/src/store.rs:467` uses the same production path.

- [ ] **Step 2: `merge` (L2).** In `StatsFile::into_stats`, `stats.levels.insert(level, level_stats);` and delete `LevelStats::merge`. The version-0 conversion tests must pass unchanged. The comment at `core/src/store.rs:20` says version 0 is "the five-level build"; today's build also has five levels, so say "the build with the old level names (Easy, Medium, Hard, Expert, Zen)" (L32).

- [ ] **Step 3: Visibility (L9).** Make private (or `pub(crate)` where another module of the crate uses it): `sudoku::PEERS`, `sudoku::count_solutions`, `deal::WIDEN_AFTER`, `logic::house_name`, `logic::is_solved`. Check the spike crates under `docs/superpowers/spikes/` do not use them (`grep`); if rustc now reports one as dead, delete it. `count_solutions` folds into `is_unique` if its only other caller is one test.

- [ ] **Step 4: Run the gate.** Also `grep -rn "snapshot()\|format_board\|fn merge" core/src src` returns nothing.

- [ ] **Step 5: Commit.** `git commit -m "Engine: one save serializer; drop a merge that never merged; narrow what is public"`

---

### Task 3: One dealing attempt (L8, L11)

**Files:**
- Modify: `core/src/deal.rs`

**Interfaces:**
- Produces: `fn attempt<R: Rng>(level: Difficulty, ceiling: Technique, rng: &mut R) -> Option<Deal>` — `full_solution`, `dig` with `level.holes()`, `grade_within(&puzzle, ceiling)`, in that order with the same draws as today. `deal` keeps `level.accepts(grade.hardest)`; `practice` keeps `grade.uses(t)`.

- [ ] **Step 1: Merge.** `try_deal` and `try_practice` become calls to `attempt`. If the speed plan kept `could_use`, practice still tests it between `dig` and grading: give `attempt` a `keep: impl Fn(&Board) -> bool` parameter (`|_| true` for `deal`) rather than a second copy of the steps.
- [ ] **Step 2: Delete `suits`** and its test `suits_wants_the_strategy_and_its_level_until_wide`: inside practice the level test cannot decide (narrow, the ceiling already forces the level; wide, it is skipped). Delete the test `legacy_names_map_to_the_same_puzzles`, which restates five match arms already covered end to end in `game.rs` and `store.rs`. Merge the match arms with identical bodies near `:76` (L34).
- [ ] **Step 3: Run the gate.** `deal_is_unchanged_for_a_seed`, `a_practice_deal_uses_the_strategy_at_its_level` and `a_wide_practice_deal_may_come_from_a_harder_level` pass unchanged.
- [ ] **Step 4: Commit.** `git commit -m "Dealing: one attempt for a level's deal and a practice deal"`

---

### Task 4: `sudoku.rs` says each thing once (L12, part of L32)

**Files:**
- Modify: `core/src/sudoku.rs`

**Interfaces:**
- Produces, inside `mod propagate`: `fn fits(state: &State, cell: usize, v: u8) -> bool` — copy the state, assign, settle, and report whether it is still solvable. `solvable` and `only_digit_fits` both call it. `Queue`, `run`, `assign`, `settle` and `State::cands` become private to the module where nothing outside uses them.

- [ ] **Step 1: `fits`.** Replace the two closures. Drop the `run` call from the chain: `settle` begins by queueing every single-candidate cell and running them (the review checked 15,000 seeded digs: identical puzzles).
- [ ] **Step 2: One recursion.** `Solver::solve` and `Solver::fill_random` become one function that takes how to order a cell's candidates as a closure: a no-op for `solve_one`, the shuffle for `full_solution`. The shuffle must draw from the rng exactly as today.
- [ ] **Step 3: The queue (L32).** A cell reaches one candidate once, so it is queued at most once per queue: the array is `[u8; CELLS]`, and the comment at `:293-295` says "once".
- [ ] **Step 4: Run the gate.** `deal_is_unchanged_for_a_seed` and the `dig` definition test pass unchanged. Harness: the five hashes equal the baseline (its puzzles come from `full_solution` and `dig`).
- [ ] **Step 5: Commit.** `git commit -m "Sudoku: one propagation check, one fill recursion"`

---

### Task 5: The library finds a technique by its index (L27)

**Files:**
- Modify: `core/src/library.rs` (`place` `:32`, `map_move` `:46-53`, `column`)

- [ ] **Step 1: Implement.** A technique's discriminant is its index in `Technique::ALL` (asserted by `technique_list_is_complete`): `place(at)` is `at as usize + 1`; a row in a column is `at as usize` less the column's first index. No linear search, no `unwrap_or(0)`. In `column`, compare levels with `level_of(t) < level`.
- [ ] **Step 2: Run the gate.** The library's own tests pass unchanged.
- [ ] **Step 3: Commit.** `git commit -m "Library: a technique's place from its index"`

---

### Task 6: Solver tidying, checked by hash (L10, L19, L20, L25, L26, L28, L31, parts of L32 and L34)

Four commits' worth of work in one task, because all four are checked the same way: after each step the gate passes and the harness's five hashes equal the baseline.

**Files:**
- Modify: `core/src/logic/chains.rs`, `sets.rs`, `basic.rs`, `uniqueness.rs`, `colouring.rs`, `mod.rs`, and the eager-building sites in `fish.rs`, `single_digit.rs`, `wings.rs`

**Interfaces:**
- Produces, in `chains.rs`:
  ```rust
  /// What makes a strong link.
  enum Strong { Houses, Cells, Both }
  /// What a chain may pass through besides single candidates.
  enum Extras { None, Groups, Als }
  struct Rules { strong: Strong, extras: Extras }
  ```
  The five rule sets: X-Chain `Houses`/`None`; Grouped X-Chain `Houses`/`Groups`; XY-Chain `Cells`/`None`; AIC `Both`/`None`; AIC with ALS `Both`/`Als`. Each of the six old bools becomes a method on `Rules` (`conjugates()`, `bivalue()`, `in_cell()`, `bivalue_only()`, `groups()`, `als()`) so call sites read as before.

- [ ] **Step 1: `Rules` (L25).** As above. `chain_step` takes `one_digit` from `!rules.bivalue()` instead of re-deriving it from the technique. In the same file: the test `aic_with_als_reads_weak_links_as_weak` uses `.expect("the board has a chain")` in place of `if let Some`; the doc comment on `shortest` says it returns the first chain the search reaches, which for Grouped X-Chain is not always the shortest (L32). Gate, hashes.
- [ ] **Step 2: `Als.cells` (L26).** Delete the field; use `cells_in(als.set)` where the cells are walked (they were pushed in ascending order, so the sequence is the same). `Als` can then derive `Copy` if every other field allows. Gate, hashes.
- [ ] **Step 3: Small duplications.**
  - `locked` in `basic.rs` (L28): one `Option<usize>` target house computed from the position mask (`pos` inside `0b111 << 3 * i` is a shared line of a box; inside `0b001_001_001 << j` a shared column of a box); the `shared` array, `count`, `spots` and the `same` closure go.
  - `bug_plus_one` in `uniqueness.rs` (L19): `bits(self.cands[odd]).find(|&d| leaves_a_bug(count, &[odd], &[1 << d]))`. The four repeats of `cell_list(&floor.iter().map(|&k| corners[k]).collect::<Vec<_>>())` use the closure `rectangle_pattern` already has.
  - `uniqueness.rs` (L10): delete the `extra_a == 0 || extra_b == 0` test that cannot be true; type 4 looks only at the houses the two roof cells share.
  - `strong_partners` in `colouring.rs` and the Remote Pair target scan in `chains.rs` (L20): masks, as `Graph::strong` and `Graph::removals` already do. Leave the three two-colouring loops as they are.
  - `mod.rs` (L34): drop the unused `self` near `:587`.
  Gate, hashes.
- [ ] **Step 4: What `explain` off really skips (L31).** At each site the spec lists, move the marks, links, cell lists and strings that only the pattern or the reason use into the `pattern` or `why` closure, where that is a plain move. Where a value is also needed for the effect, leave it. Then the comment on `Grid::explain` is true; if a site cannot move, reword the comment to "skip building most of the rest". Gate, hashes, and the full-ceiling µs per puzzle must not rise.
- [ ] **Step 5: Commit** after each step or once: `git commit -m "Solver: chain rules as two choices; sets without a second cell list; small duplications gone; explain off skips what it says"`

---

### Task 7: Tutor core says each thing once (L18, part of L22, part of L34)

**Files:**
- Modify: `core/src/tutor/mod.rs`, `words.rs`, `examples.rs`, `lessons.rs`, `rules.rs`
- Modify: `src/ui/tutor.rs` (`focus_cands` and its test), `src/ui.rs` (its caller), `src/main.rs` (`find_examples`' caller)

**Interfaces:**
- `tutor::read` keeps its signature; its body is `if full { Grid::with_candidates(values, notes) } else { Grid::new(values) }` with the mode.
- `examples::find_examples` returns the techniques it found no example for (alongside the lines it found) instead of printing them; `src/main.rs` prints them.
- `LegendEntry.label: &'static str`.

- [ ] **Step 1: `read` (L18).** As above. The UI's `focus_cands` and the test that kept it equal to `read` are deleted; `draw_game` takes the candidates from `tutor::read(&game.values, &game.notes).1.cands()`. Check first that the candidates are identical: the existing `focus_cands` test, pointed at the new expression, must pass before it is deleted.
- [ ] **Step 2: `find_examples`.** No `eprintln!` in the core crate. A technique named twice in `wanted` is reported once.
- [ ] **Step 3: `LegendEntry.label`** as `&'static str`; simplify the two booleans at `examples.rs:78` (`roles.0.is_empty() != has(Role::Key)`).
- [ ] **Step 4: Duplicate tests.** Delete `lessons.rs` `every_technique_has_a_worked_example` (a strict subset of the same-named test in `examples.rs`) and `examples.rs` `find_examples_finds_a_common_technique` (the same call as the next test, which asserts more). Make `shows_every_chip` `pub(crate)` and call it from `the_legend_names_the_chips_the_example_draws` instead of repeating it inline. The `full_notes` and game helpers copied between the test modules of `mod.rs` and `rules.rs` live once, in a `#[cfg(test)]` helper both use.
- [ ] **Step 5: Run the gate.**
- [ ] **Step 6: Commit.** `git commit -m "Tutor: read computes candidates once; the core crate prints nothing; duplicate tests gone"`

---

### Task 8: Examples and lesson layouts are built once, where they are made (L14, L15)

The largest task, and independent: it can be dropped whole.

**Files:**
- Modify: `core/src/tutor/examples.rs`, `core/src/tutor/rules.rs`
- Modify: `src/ui/tutor.rs` (`steps_view`, `StepRow`, `draw_lesson`), `src/ui.rs`, `src/ui/library.rs`
- Modify: `src/app.rs` (`example`, `sync_example`, `steps_view`, `lesson_shown`), `src/main.rs` (`:447`)

**Interfaces:**
- `pub fn example(t: Technique) -> Option<&'static Example>` in `core/src/tutor/examples.rs`, memoised in a `static [OnceLock<Option<Example>>; Technique::ALL.len()]` indexed by `t as usize`. `rules::has_example` is a lookup.
- `pub(crate) fn steps_view(t: Technique, library: bool) -> Option<&'static StepsView>` in `src/ui/tutor.rs`, memoised the same way, one per technique and pane (`library` picks the key rows). `EXPLAIN_KEY_ROWS` and `LIBRARY_KEY_ROWS` are private to `ui/tutor.rs`.
- `App` loses the `example` field and `sync_example`. `pub(crate) fn lesson_shown(&self) -> Option<(Technique, u8)>` is what `src/main.rs` asks in place of `app.example.is_some()`.

- [ ] **Step 1: Write the test** `an_example_is_built_once` in `core/src/tutor/examples.rs`: for every technique, two calls to `example(t)` return `Some` and `std::ptr::eq` on the two references holds. And `a_lesson_layout_is_built_once` in `src/ui/tutor.rs`, the same for `steps_view(t, false)` and `steps_view(t, true)`. Both fail to compile until the signatures change.
- [ ] **Step 2: Memoise `example`** and update its doc (it no longer tells callers to cache).
- [ ] **Step 3: Memoise `steps_view`.** `draw_lesson` borrows rows from the view instead of cloning, lights rows by `view.stages[stage]`, and stores the step number's length in `StepRow` instead of gluing it on and splitting it off again; drop `StepRow` fields nothing then reads (keep what `StepsView::page` needs).
- [ ] **Step 4: The app.** Delete `App.example`, `sync_example` and every call to it; `App::steps_view` is `self.lesson_shown().and_then(|(t, _)| ui::tutor::steps_view(t, self.library.is_some()))`. The technique re-checks in `src/ui.rs` (`draw_game`) and `src/ui/library.rs` go: the example is looked up from the technique on screen.
- [ ] **Step 5: Run the gate.** Tests that set `app.example` or called `sync_example` lose those lines.
- [ ] **Step 6: Commit.** `git commit -m "Examples and lesson layouts: built once where they are made; the app no longer keeps a copy in step"`

---

### Task 9: `main.rs` is set-up and the loop (L3, L4, L5, L17, L33)

**Files:**
- Modify: `src/main.rs`, `src/ui.rs`, `src/app.rs`, `core/src/game.rs`, `Cargo.toml`, `Cargo.lock`

**Interfaces:**
- `pub const MESSAGE_TTL: Duration = Duration::from_secs(4);` in `src/ui.rs`, the only definition.
- `pub fn running(&self) -> bool` on `Game` in `core/src/game.rs`: not paused, not completed.
- `pub fn fits(area: Rect) -> bool` in `src/ui.rs`: `area.width >= MIN_W && area.height >= MIN_H`.

- [ ] **Step 1: Dead code.** Delete `retry_interrupted` and use `event::poll(next_wake(app))?` and `event::read()?` directly (L3). Reduce the hang-up watcher's thread body to `if wait_for_hangup().is_ok() { std::process::exit(0) }` on unix, keeping whatever non-unix needs (L4). Delete the `term.clear()?` in the panicked-deal branch and its half of the comment (L5).
- [ ] **Step 2: One definition each (L17).** `MESSAGE_TTL`, `Game::running` (used by `main.rs`' `running`, `app.rs` near `:780` and `game.rs` near `:200`) and `ui::fits` (three sites).
- [ ] **Step 3: Run the gate**, and `cargo test -p tudoku --test hangup` five times.
- [ ] **Step 4: Commit.** `git commit -m "Main: drop a retry crossterm already does and a fallback that never runs; one message lifetime, one 'running', one 'fits'"`
- [ ] **Step 5: One `signal-hook` (L33).** In `Cargo.toml` set `signal-hook = "0.3"`. `cargo tree -d` must no longer list `signal-hook`. Everything `src/main.rs` uses (`flag::register`, `consts`, and `iterator::Signals` after the bug-fix plan) exists in 0.3; if the build fails, revert this step and say why.
- [ ] **Step 6: Run the gate; commit.** `git commit -m "Build: one signal-hook, the version crossterm already brings"`

---

### Task 10: `app.rs` stores less and says keys once (L16, L23, L24, L30, parts of L22 and L34)

**Files:**
- Modify: `src/app.rs`, `src/main.rs`, `src/ui.rs` (callers of `menu_rows` and `practising`)
- Create: `src/app/tests.rs`

**Interfaces:**
- `pub fn practising(&self) -> Option<Technique>` on `App`: `Some(t)` when the top overlay is `Overlay::Searching(t)`. The field goes.
- `const MENU: [MenuRow; 8]` (Continue, the five levels, Library, Stats) and `pub fn menu_rows(&self) -> &'static [MenuRow]`: `&MENU[usize::from(self.resume.is_none())..]`. `MenuRows` and its `Deref` go.
- `fn direction(code: KeyCode) -> Option<(i8, i8)>`: `(rows, columns)` for the arrows and hjkl. `fn lesson_key(code: KeyCode) -> Option<Action>`: Left/h, Right/l, PgUp, PgDn, Home, End as a lesson reads them.

- [ ] **Step 1: Write the test** `arrows_and_hjkl_mean_the_same_in_every_mode`: for each of board, title menu, library map, library lesson and levels popup, each arrow and its letter give the same action, and that action is the one the mode gives today (write the expected actions out as a table).
- [ ] **Step 2: `direction` and `lesson_key`.** Each key table interprets `direction`; the six lesson bindings are written once; `Char('?') | F(1) => OpenHelp` once per table at most. Run the new test and the gate.
- [ ] **Step 3: `practising` (L23).** Derive it. The four hand-kept sync sites go, and the "stopped meanwhile" guards in `practice_found` and `practice_failed` become `let Some(t) = self.practising() else { return };`. `src/main.rs` calls the method.
- [ ] **Step 4: `MENU` (L24).** As above. `last_level` is set in `start_game` only. Merge the identical match arms near `:935` (L34).
- [ ] **Step 5: Tests (L22).** One helper for `reading` and `reading_lesson`; the last assert at `:1453` (it compares stats with what the same app just wrote) is deleted; the two tests at `:1225-1240` with one setup become one test with both asserts.
- [ ] **Step 6: Run the gate; commit.** `git commit -m "App: practising derived from the overlay; the menu as a slice; arrows and lesson keys said once"`
- [ ] **Step 7: Move the tests (L30).** `mod tests { .. }` becomes `#[cfg(test)] mod tests;` with the body in `src/app/tests.rs`, unchanged but for indentation. `cargo test -p tudoku` runs the same number of tests as before the move.
- [ ] **Step 8: Commit.** `git commit -m "App: tests in their own file"`

---

### Task 11: Drawing code drawn once (L6, L7, L13, L21, L29, parts of L22 and L32)

**Files:**
- Modify: `src/ui.rs`, `src/ui/tutor.rs`, `src/ui/library.rs`, `src/main.rs` (the wheel)

**Interfaces:**
- In `src/ui.rs`:
  ```rust
  fn draw_grid(buf: &mut Buffer, ox: u16, oy: u16, heavy: Color);
  fn draw_labels(buf: &mut Buffer, ox: u16, oy: u16, labels_y: u16, lit: Option<(usize, usize)>);
  fn push_cell_hits(hits: &mut Vec<Hit>, ox: u16, oy: u16);
  fn badge(fill: Color) -> Style;                 // fg BG, bg fill, bold
  fn note(frame: &mut Frame, area: Rect, w: u16, title: &str, line: &str, hint: &str) -> Rect;
  pub struct Drawn { pub hits: Vec<Hit>, pub wheel: Option<Rect> }
  pub fn render(frame: &mut Frame, app: &App) -> Drawn;
  ```
  `wheel` is the pane that scrolls on this frame (the lesson pane beside an example, or the tutor pane on Show me), `None` when nothing scrolls or a popup is over it.
- In `src/ui/tutor.rs`: `const fn key(key: &'static str, what: &'static str, action: Action) -> Key` (with `back: None`); `fn draw_links(buf: &mut Buffer, ox: u16, oy: u16, links: &[Link])` beside `draw_ring`.

- [ ] **Step 1: Pin the pixels.** Add a test `frames_are_unchanged` in `src/ui.rs` that draws a fixed set of screens on a `TestBackend` at 110x50 (title, a game mid-solve, Show me on the XY-Wing board, every worked example at its three stages, the library map, each popup) and compares a hash of every cell's symbol, colours and modifiers with a constant. Record the constant from the code as it is before any other step. It stays in the suite afterwards.
- [ ] **Step 2: Dead drawing.** Delete the first `put(buf, &chips)` in `draw_focus_board` and reword the comment above the links (L6). `draw_pane` loses the Explain fallback: at the Explain stage the side panel shows only the frame while paused, and `show_me_view` answers for `ShowMe` alone; the comment at the old `:272` goes (L7).
- [ ] **Step 3: The board's parts once (L13).** `draw_grid`, `draw_labels` and `push_cell_hits` serve `draw_board`, `draw_focus_board` and `draw_game`; `draw_board` uses `slot()`. The focus board passes `lit: None`, as it draws today (see the question for the owner in Task 12). `draw_links` takes the link loop out of `draw_focus_board`; the four `chips.push(Chip {..})` blocks become one local closure. Do not split either board's cell loop.
- [ ] **Step 4: Small repeats (L21).** `key(..)` for the ten `Key` literals; `badge(..)` for the seven style expressions and the three " TUDOKU " spans; `note(..)` for `draw_searching`, `draw_search_failed` and `draw_paused`; one `lost` closure for the two confirm arms; `explain_header` split so the library asks only for the stage line. `stage: 2` is `EXAMPLE_STAGES - 1`; the `let bar_w = BAR_W` alias goes; the two runtime tests that compare constants become `const _: () = assert!(..);` beside the one that exists.
- [ ] **Step 5: The wheel (L29).** `render` returns `Drawn`; `src/main.rs` keeps `wheel: Option<Rect>` in place of the saved `drawn` rect and sends `ScrollLesson` only when the pointer is inside it. `wheel_at` goes. Test `the_wheel_scrolls_only_what_scrolls`: `Drawn::wheel` is `Some` on a lesson and on a Show me step that scrolls, and `None` on a plain game, under a popup, and on the library map.
- [ ] **Step 6: Tests and comments (L22, L32).** `lesson_text_fits_the_pane` asserts that no word is longer than the line (so nothing is split mid-word) and keeps one role assertion. `explain_scrolls_the_same_on_a_larger_terminal` walks one long lesson (BUG+n) at the larger size instead of all 46. `panel_text` is `panel_rows` filtered and joined; `selects` uses `cell_hits`; `slot_at` replaces its three inline copies; the four tests that build a `Terminal` by hand use `draw` or `screen`; the `draw_pane` tests in `ui.rs` move to `ui/tutor.rs`. Comments: RULE is not "sliced"; the header of `ui/tutor.rs` and `FocusView` say they also serve examples; the repeated block at `ui.rs:1143-1147` goes.
- [ ] **Step 7: Run the gate.** `frames_are_unchanged` passes with its constant untouched after every step above.
- [ ] **Step 8: Commit.** `git commit -m "Drawing: the board's grid, labels and hits drawn by one function each; small repeats and a dead fallback gone; the wheel goes only where something scrolls"`

---

### Task 12: Wrap up

- [ ] **Step 1: Final check.** The gate; the harness's five hashes equal Task 1's baseline; full-ceiling µs per puzzle has not risen.
- [ ] **Step 2: Measure what went.** The same four numbers as Task 1 Step 2, before and after.
- [ ] **Step 3: Stricter lints, once.** `cargo clippy --workspace --all-targets --all-features -- -W clippy::pedantic -W clippy::nursery`: fix what is a real simplification in code this plan touched (`src/ui/tutor.rs` unnecessary `!=`); leave the style-only groups (`Self` repetition, cast truncation, `const fn` candidates).
- [ ] **Step 4: Report to the owner,** with three questions the review left for them:
  - In Show me, should the selected cell's row and column numbers light up as on the normal board? (One argument to `draw_labels`.)
  - Keep or drop the two spike crates under `docs/superpowers/spikes/`?
  - Should restarting and then starting a new game cost the streak? (Spec, "Not planned".)
