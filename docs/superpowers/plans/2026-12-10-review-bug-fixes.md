# Review Bug Fixes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fix the bugs the 2026-12-09 full review found (findings B1-B17), each pinned by a test.

**Architecture:** No structural change. Each task is one bug or one file's worth of related bugs, test first. Three tasks change what the player reads (the Show me pane, the AIC with ALS explanation, the BUG+n lesson); those wait for the owner's read before commit.

**Tech Stack:** Rust 2024 workspace: `tudoku` (ratatui 0.30, crossterm 0.29, signal-hook) and `tudoku-core` (serde, serde_json, rand). No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-09-code-review-findings.md` (section "B: bugs").

## Global Constraints

- Line numbers are as of commit `5b09c58`; find code by the function named.
- Work on branch `review/bug-fixes` cut from `main`. One commit per task. Do not push or merge without the owner's say-so.
- Gate after every task, all three clean:
  `cargo test --workspace`,
  `cargo clippy --workspace --all-targets --all-features -- -D warnings`,
  `cargo fmt --all --check`.
- `chain_steps_are_unchanged` (its `DIGEST`) and `deal_is_unchanged_for_a_seed` must pass unchanged. No task here may edit either constant.
- Never run the `tudoku` binary without `XDG_DATA_HOME` set to a temporary directory: a test game otherwise overwrites the owner's save.
- Tutor and lesson wording: exact and unambiguous, in the vocabulary the lessons already use ("fits", "wide cell", "extra digit", rNcM cell names, Sudoku Coach strategy names). Every lesson step must still fit the lesson window; the existing tests enforce it.
- Tasks 3, 4 and 5 change player-facing text or layout: show the owner the before and after and wait for their read before committing those tasks.
- Commit messages end with the session's attribution trailer.

## Review Focus

Conditions the findings imply that are most likely to bite, each pinned by a test in the task named:

1. Show me in pair-mark mode: the "Going by placed digits" paragraph takes rows, so a step that fits with full notes may scroll without them. (Task 3, both note modes.)
2. A scroll left over from a lesson when Show me opens, or from one step when the next is shown: the text must start at the top. (Task 3.)
3. A popup or pause over Show me: PgDn and the wheel must not move the text behind it. (Task 3.)
4. An unreadable save in a directory that is also read-only, so setting it aside fails too: `load_game` returns `None` without panicking, and the next failed save is reported. (Tasks 1 and 2.)
5. A lesson step taller than the window: paging must still advance and reach the end, never loop. (Task 6.)

---

### Task 1: An unreadable save is set aside; newer stats are refused (B1, B11)

**Files:**
- Modify: `core/src/store.rs` (`load_game`, `load_stats`, tests)

- [ ] **Step 1: Write the failing tests** in `core/src/store.rs` `mod tests`.

```rust
#[cfg(unix)]
#[test]
fn an_unreadable_save_is_set_aside_not_overwritten() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path());
    store.save_game(&game()).unwrap();
    let path = dir.path().join(GAME_FILE);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read(&path).is_ok() {
        return; // running as root: nothing is unreadable
    }
    assert!(store.load_game().is_none());
    assert!(!path.exists(), "the unread save is still in the way");
    assert!(dir.path().join("game.json.damaged").exists());
    store.save_game(&game()).unwrap();
    assert!(dir.path().join("game.json.damaged").exists());
}

#[cfg(unix)]
#[test]
fn an_unreadable_save_that_cannot_be_moved_is_still_no_game() {
    // As above, then make the directory 0o555 before load_game:
    // load_game() is None, nothing panics, and save_game() is Err.
    // Restore 0o755 on the directory before the tempdir drops.
}

#[test]
fn stats_from_a_newer_tudoku_are_not_read_or_overwritten() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(STATS_FILE);
    let text = format!(r#"{{"version":{},"levels":{{}}}}"#, STATS_VERSION + 1);
    fs::write(&path, &text).unwrap();
    assert!(Store::at(dir.path()).load_stats().is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}
```

- [ ] **Step 2: Run them.** `cargo test -p tudoku-core store::` — expect the first and third to fail (`load_game` leaves the file; `load_stats` is `Ok`).

- [ ] **Step 3: Fix `load_game`.** Match on `self.read::<SavedGame>(GAME_FILE)` without `.ok()?`: `Ok(Stored::Missing)` returns `None`; `Ok(Stored::Fine(saved))` restores; `Ok(Stored::Damaged) | Err(_)` gives `None` and falls through to the existing `set_aside`. Add "or one that can't be read" to the doc comment.

- [ ] **Step 4: Fix `load_stats`.** A `Stored::Fine(file)` with `file.version > STATS_VERSION` returns `Err(io::Error::other("stats.json was written by a newer tudoku"))`, before `into_stats`. Check the two callers in `src/app.rs` (`:295`, `:667`): an `Err` there must not lead to a write of fresh stats; today's handling of an unreadable file already guarantees that, so no change is expected.

- [ ] **Step 5: Run the gate.** All three commands clean.

- [ ] **Step 6: Commit.** `git commit -m "Store: set an unreadable save aside; refuse stats from a newer tudoku"`

---

### Task 2: A storage failure is told when there is a game to tell it on; edits save before the tutor looks (B2, B9)

**Files:**
- Modify: `src/app.rs` (`report`, `play`, and the two other `drop_stale_tutor()` call sites near `:905` and `:1015`, tests)

- [ ] **Step 1: Write the failing test** in `src/app.rs` `mod tests`, `#[cfg(unix)]`, named `a_storage_failure_with_no_game_on_screen_is_told_on_the_next_one`. Build an `App` on a temp directory holding a saved game in progress, make the directory `0o555`, start a new level from the title menu and confirm, hand the app a dealt game with `start_game`, then make one edit. Assert `app.game.as_ref().unwrap().message(Duration::from_secs(4))` is `Some` and names the failure. Skip (return) if a write into the `0o555` directory succeeds (root). Restore `0o755` before the tempdir drops.

- [ ] **Step 2: Run it.** `cargo test -p tudoku a_storage_failure_with_no_game` — expect FAIL with the message `None`.

- [ ] **Step 3: Fix `report`.** Set `self.storage_failing = true` only inside the `if let Some(game) = &mut self.game` branch that calls `say`.

- [ ] **Step 4: Save before the solver runs.** In `play`, and at the other two sites, the `self.save()` (or `self.finish()`) for an edit comes before `self.drop_stale_tutor()`. No new test: the order is not observable without a panicking solver. The existing suite must pass unchanged.

- [ ] **Step 5: Run the gate.**

- [ ] **Step 6: Commit.** `git commit -m "App: report a storage failure once there is a game to show it; save an edit before the tutor re-checks"`

---

### Task 3: Show me scrolls instead of dropping the reason (B3, B15)

Owner read before commit. The change: the reason and what the step does become one column that scrolls when it is too long, with the lesson pane's "↑ more" and "↓ more" edges and its scroll keys. Nothing is cut with "…" any more. A long step no longer has its effect on screen at the top of the scroll; that trade is the thing for the owner to look at.

**Files:**
- Modify: `src/ui/tutor.rs` (`draw_pane`, new `ShowMeView`, `show_me_view`, tests)
- Modify: `src/ui.rs` (`draw_game` passes the scroll)
- Modify: `src/app.rs` (`scroll_lesson`, `key_action`, where the tutor's step changes, tests)
- Modify: `core/src/tutor/words.rs` (`effect_text` order, test)

**Interfaces:**
- Produces, in `src/ui/tutor.rs`:
  ```rust
  /// The Show me text as its pane lays it out: the reason, a blank row,
  /// then what the step does, in a window that scrolls when it is too long.
  pub(crate) struct ShowMeView { rows: Vec<Line<'static>>, pub window: usize }
  impl ShowMeView {
      pub fn scrolls(&self) -> bool;
      pub fn scroll_max(&self) -> usize;
  }
  /// `None` unless the tutor is showing a step (`Advice::Step` at
  /// `TutorStage::ShowMe`, or at `Explain` without an example).
  pub(crate) fn show_me_view(tutor: &Tutor) -> Option<ShowMeView>;
  pub(super) fn draw_pane(frame: &mut Frame, area: Rect, tutor: &Tutor, scroll: usize, hits: &mut Vec<Hit>);
  ```
- Layout, fixed because the pane is fixed: `SHOW_ME_ROWS = BOARD_H - DIGIT_GRID_H - PANEL_GROUP_GAP - 2` rows inside the frame (24). Top to bottom: one edge row, the window, one edge row, the keys. `rows` = the pair-marks paragraph and a blank when `tutor.mode == NoteMode::PairMarks`, the wrapped reason, a blank, the effect lines. `room = SHOW_ME_ROWS - 2 - keys`, where `keys` is 2 when `tutor.can_apply()` else 1. `window = rows.len()` when that fits in `room`, else `room - 1` (the scroll keys' line, the existing `SCROLL` key, joins the keys).
- Scroll state: the existing `App::lesson_scroll`. It is set to 0 wherever the tutor's stage becomes `ShowMe` and wherever `self.tutor` is given new advice.

- [ ] **Step 1: Write the failing tests.**

In `core/src/tutor/words.rs`:

```rust
#[test]
fn removals_read_in_board_order() {
    // An Eliminate of digit 2 from r2c8, r3c1, r9c3, r8c7, in that order.
    // effect_text gives NotDigit { digit: 2, cells: ["r2c8", "r3c1", "r8c7", "r9c3"] }.
}
```

In `src/ui/tutor.rs`, `show_me_scrolls_a_step_too_long_for_the_pane`: seed `StdRng::seed_from_u64(7)`, deal and discard 81 puzzles (`full_solution` then `dig(&solution, CELLS, &mut rng)`), deal the 82nd, walk it with `Grid::next_step`, and take the first step whose `Effect::Eliminate` has 20 or more cells (assert there is one; it is a 3D Medusa step removing from 34 cells). For that step in both `NoteMode`s assert:
- `view.scroll_max() > 0`;
- drawn at scroll 0: the first text row is the reason's first wrapped line (or the pair-marks line), the row under the window reads "↓ more", every key line is on screen;
- drawn at `scroll_max()`: the row over the window reads "↑ more", the last effect line is on screen, every key line is on screen;
- no drawn row at any scroll from 0 to `scroll_max()` contains '…';
- the rows seen across all scrolls are exactly `view.rows`, each line of the reason and of the effect once.

Rework the existing helper `shows_the_effect` and `show_me_always_says_what_the_step_does` to the new claim: for every worked example and every dealt step, nothing is cut with '…', and the whole effect is reachable by scrolling (on screen at scroll 0 whenever `scroll_max() == 0`).

In `src/app.rs`:
- `page_keys_scroll_show_me_no_further_than_it_goes`: with the long step on Show me, PgDn raises `lesson_scroll`, End gives `scroll_max()`, a further PgDn leaves it, Home gives 0; a wheel notch over the side panel moves it by 3. With a short step, PgDn leaves 0.
- `show_me_starts_at_the_top_for_each_new_step`: scroll a lesson at the Explain stage, press `t` to reach Show me: `lesson_scroll == 0`. Scroll Show me, apply the step so the tutor shows another: 0 again.
- `a_popup_over_show_me_keeps_its_place`: scroll, open Help, PgDn: unchanged.

- [ ] **Step 2: Run them.** `cargo test --workspace show_me removals_read page_keys a_popup_over` — expect each new test to FAIL (no `show_me_view`; order as found; scroll stays 0).

- [ ] **Step 3: `effect_text` in board order.** Sort a copy of the removals by cell before building either `NotDigit` or `PerCell`.

- [ ] **Step 4: `show_me_view` and `draw_pane`.** Build the rows as the Interfaces block says. In `draw_pane`'s step arm draw `edge(at > 0, "↑ more")`, `rows[at..at + window]`, `edge(at < scroll_max, "↓ more")`, then the keys with `SCROLL` added when `view.scrolls()`; share the `edge` closure with `draw_lesson` rather than copying it. Replace the "always shows in full" comment. Delete `cut` if nothing else calls it.

- [ ] **Step 5: The app.** `scroll_lesson` takes its window and limit from `steps_view()` or, failing that, `show_me_view(tutor)`. In `key_action` the PgUp, PgDn, Home, End arms apply when a lesson or a Show me step is on screen; the arrows stay board moves on Show me. Reset `lesson_scroll` as the Interfaces block says. `draw_game` passes `app.lesson_scroll` to `draw_pane`.

- [ ] **Step 6: Run the gate.**

- [ ] **Step 7: Look at it.** Drive the game under a pty with `XDG_DATA_HOME` in a temp directory (see the memory note on driving the TUI) to a 3D Medusa or AIC with ALS step on Show me; capture the pane at the top and the bottom of its scroll for the owner.

- [ ] **Step 8: Owner read, then commit.** `git commit -m "Tutor: Show me scrolls a long reason or effect instead of cutting it; removals read in board order"`

---

### Task 4: AIC with ALS names only the sets its links use (B4)

Owner read before commit (three before-and-after explanations).

**Files:**
- Modify: `core/src/logic/chains.rs` (`chain_step` near `:830-838`, tests)

- [ ] **Step 1: Write the failing test** `aic_with_als_names_only_sets_its_links_use` in the `chains.rs` test module. Port the `named_sets` harness from `docs/superpowers/spikes/2026-12-09-review-prototypes/rectangles-chains-colouring.diff`: seed 5, 40 dealt puzzles (`dig` to `CELLS`), at every solver state at or past `Technique::XChain` build `Graph::new(&grid, AIC_WITH_ALS)` and take `shortest()`. For each chain, with `through = graph.inside(&nodes)`: for every link `i` with `through[i] == Some(s)`, neither end of the link, if it is an extra node, may contribute a set other than `s` to the names. To make that checkable, the naming moves into a function the test calls:

```rust
/// The sets a chain's explanation introduces, each once: the set every
/// link inside an almost locked set passes through, and, for a set node
/// reached only by row, column or box links, the set it was built from.
fn named_sets(graph: &Graph, nodes: &[Node], through: &[Option<usize>]) -> Vec<usize>;
```

Assert that at least one chain in the run has a node whose `Extra.als` differs from the set its link passes through (so the test is live), and that `named_sets` never returns such a node's `Extra.als` unless another link or node in the chain earns it.

- [ ] **Step 2: Run it.** `cargo test -p tudoku-core aic_with_als_names_only` — expect FAIL (about a quarter of the chains name a set no link uses).

- [ ] **Step 3: Implement `named_sets` and use it in `chain_step`** for both the intro text and `pattern.cells`. A node on a link that `inside()` attributes to `s` is covered by `s`; `Extra.als` is the fallback only for an extra node none of whose links is inside a set.

- [ ] **Step 4: Run the gate.** `chain_steps_are_unchanged` must pass untouched: its digest covers X-Chain, XY-Chain and AIC, not AIC with ALS.

- [ ] **Step 5: Owner read, then commit.** Print three steps' `why` before and after (the test's first three mismatches) for the owner. `git commit -m "AIC with ALS: introduce only the sets the chain's links pass through"`

---

### Task 5: BUG+n lesson says what the two-extra case really removes (B5, B5b)

Owner read before commit, to the lesson review standard: check the wording against the finder (`bug_plus_n` in `core/src/logic/uniqueness.rs`), look at the example board at each stage, and have an independent reviewer read it cold.

**Files:**
- Modify: `core/src/tutor/lessons.rs` (the `BugPlusN` arm, `:462-484`)

- [ ] **Step 1: Replace result step 5** (the line beginning "Either way the first cell isn't Y") with two steps:

```
"Either way the first cell isn't Y: remove Y from the first cell if it fits there.",
"For the same reason the second cell isn't X: remove X from the second cell if it fits there. Often only one of the two cells has the other's digit to lose.",
```

- [ ] **Step 2: Add a setup step after step 7** (the one ending "exactly the digits that fit three cells there."):

```
"A wide cell may share its row, its column and its box with other wide cells. Find the other wide cells' extra digits first: this cell's extra digits are then the ones the counts still need.",
```

- [ ] **Step 3: Check both claims against the solver.** In a scratch crate outside the repo (depend on `tudoku-core` by path), over 120,000 seeded dealt puzzles, for every BUG+n step: in the two-extra case count steps that remove from one cell and from both (the review found 37 and 37 of 74); for the new setup step confirm that a wide cell sharing all three houses always gets exactly the digits the counts need once the others are fixed. Report the counts to the owner.

- [ ] **Step 4: Run the gate.** The lesson-fits-the-window tests (`src/ui/tutor.rs`, `src/ui/library.rs`) must pass with the two added steps.

- [ ] **Step 5: Owner read, then commit.** `git commit -m "BUG+n lesson: the two-extra case removes a digit only where it fits; pinning a wide cell that shares every house"`

---

### Task 6: PgDn and PgUp stop at a step's first row (B5c)

**Files:**
- Modify: `src/ui/tutor.rs` (`StepsView`, tests)
- Modify: `src/app.rs` (`scroll_lesson`)

**Interfaces:**
- Produces: `impl StepsView { pub fn page(&self, at: usize, pages: i8) -> usize }` — one page down from `at` is the first row of the first step that is not whole in the window at `at`, when that row is past `at`; otherwise `at + window`. One page up is the mirror: the furthest step start back from `at` whose window still reaches `at`, otherwise `at - window`. Always clamped to `0..=scroll_max()`, and always a strict move unless already at the end it moves toward.

- [ ] **Step 1: Write the failing test** `paging_shows_every_step_whole` in `src/ui/tutor.rs`: for every technique and both key-row counts (`EXPLAIN_KEY_ROWS`, `LIBRARY_KEY_ROWS`), page down from 0 until the offset stops changing (assert it ends at `scroll_max()` within `rows.len()` presses), collecting the offsets; assert every step no taller than the window lies whole inside `offset..offset + window` for at least one collected offset. Then the same paging up from `scroll_max()`, ending at 0. A step taller than the window only has to have its first row reached.

- [ ] **Step 2: Run it.** `cargo test -p tudoku paging_shows_every_step_whole` — expect FAIL on BUG+n (steps 5 and 14 in the library window), possibly others.

- [ ] **Step 3: Implement `page`** and call it from `scroll_lesson` for `Scroll::Pages(n)` when a lesson is on screen; Show me (Task 3) keeps whole-window pages.

- [ ] **Step 4: Run the gate.**

- [ ] **Step 5: Commit.** `git commit -m "Lessons: PgDn and PgUp stop at a step's first row, so every step can be read whole"`

---

### Task 7: A second signal no longer skips the clean exit; no panic when a thread can't start (B6, B10, B17)

**Files:**
- Modify: `src/main.rs` (`stop_on_signals`, the deal thread near `:288`, `exit_if_terminal_vanishes` near `:145`)
- Modify: `tests/hangup.rs`

**Interfaces:**
- `stop_on_signals() -> io::Result<Arc<AtomicBool>>` keeps its signature. Inside: `signal_hook::iterator::Signals::new([SIGTERM, SIGINT, SIGHUP])`, and a thread started with `thread::Builder` that, on the first signal, sets the flag, sleeps `SHUTDOWN_GRACE` and then calls `process::exit(1)`. `const SHUTDOWN_GRACE: Duration = Duration::from_secs(2);`. No `register_conditional_shutdown`.

- [ ] **Step 1: Write the failing test** in `tests/hangup.rs`. Factor the pty start-up of the existing test into a helper that returns the child, the master fd and the output seen up to the first frame. New test `two_signals_in_a_row_still_leave_cleanly`: after the first frame send `SIGTERM` to the child twice, 50 ms apart; wait up to 3 s for exit while reading the master; assert `status.success()` and that the output contains `\x1b[?1049l`. Add `one_interrupt_leaves_cleanly` (one `SIGINT`, same assertions). In the existing hang-up test replace the bare `return` on exit with `assert!(status.success())`.

- [ ] **Step 2: Run it.** `cargo test -p tudoku --test hangup` — expect `two_signals_in_a_row_still_leave_cleanly` to FAIL with exit status 1.

- [ ] **Step 3: Rewrite `stop_on_signals`** as the Interfaces block says, and update its doc comment: a hung loop still dies, after the grace, instead of on the second signal.

- [ ] **Step 4: Thread starts that can fail.** The deal thread: `thread::Builder::new().spawn(..)`, and on `Err` deal inline on the main thread. The hang-up watcher: `thread::Builder`, and on `Err` go without a watcher.

- [ ] **Step 5: Run the gate**, then `cargo test -p tudoku --test hangup` five times in a row: all pass.

- [ ] **Step 6: Commit.** `git commit -m "Signals: a second one waits for the clean exit instead of cutting it short; thread starts that fail no longer panic"`

---

### Task 8: `Technique::ALL` cannot fall behind the enum; every example line is used (B7, B16)

**Files:**
- Modify: `core/src/logic/mod.rs` (the `Technique` enum, `ALL`, `name`, `technique_list_is_complete`)
- Modify: `core/src/tutor/examples.rs` (test)

- [ ] **Step 1: Write the test** `every_data_line_is_one_technique_s_example` in `core/src/tutor/examples.rs`: every line of the embedded `examples.txt` after the header parses with `parse`, and the lines' techniques, in order, equal `Technique::ALL`. It passes today; it is the guard B16 asks for. Run it: PASS.

- [ ] **Step 2: Generate the enum, `ALL` and `name()` from one list.**

```rust
macro_rules! techniques {
    ($($(#[$doc:meta])* $variant:ident => $name:literal,)+) => {
        /* the existing derives and doc comment */
        pub enum Technique { $($(#[$doc])* $variant,)+ }
        impl Technique {
            pub const ALL: &'static [Technique] = &[$(Technique::$variant,)+];
            pub fn name(self) -> &'static str {
                match self { $(Technique::$variant => $name,)+ }
            }
        }
    };
}
```

Keep the order, the names and every variant's doc comment exactly. `technique_list_is_complete` loses its `last()` assertion; keep the discriminant-equals-index loop, since `Grade::used` and `library.rs` rely on it.

- [ ] **Step 3: Prove the gap is closed.** Temporarily add a variant `Phantom => "phantom"` at the end of the list and run `cargo test --workspace`: the compiler demands arms in `find`, `level_of`, `lesson` and `gist`, and once those are stubbed `every_technique_has_a_worked_example` fails. Remove the variant and the stubs.

- [ ] **Step 4: Run the gate.**

- [ ] **Step 5: Commit.** `git commit -m "Techniques: one list makes the enum, ALL and the names; every example line is checked"`

---

### Task 9: A save with clashing givens is refused; applying "stuck" says whether it did anything (B8, B14)

**Files:**
- Modify: `core/src/game.rs` (`restore`, `place_answer`, tests)
- Modify: `core/src/tutor/rules.rs` (`apply`, test)
- Modify: `core/src/sudoku.rs` only if `is_valid_solution` is gated to tests: make it available to `game.rs`

- [ ] **Step 1: Write the failing tests.**

In `core/src/game.rs`: `a_save_with_clashing_givens_is_refused`. Take the test solution, change r1c1 from 5 to 3 (two 3s in row 1, column 1 and box 1) in both the solution and the puzzle, blank r9c9 in the puzzle, build the saved form and assert `Game::restore(saved).is_err()`.

In `core/src/tutor/rules.rs`: `applying_stuck_does_nothing_on_a_paused_game_and_says_so`: on a paused game `apply(&mut game, mode, &Advice::Stuck)` is `false` and the board is unchanged; on a running one it is `true` and one cell is filled.

- [ ] **Step 2: Run them.** `cargo test -p tudoku-core clashing applying_stuck` — expect both to FAIL.

- [ ] **Step 3: Fix.** Add `is_valid_solution(&solution)` to the `consistent` chain in `restore`. `Game::place_answer(&mut self, cell: usize) -> bool` returns whether it placed. The `Stuck` arm of `apply` returns `open.is_some_and(|cell| game.place_answer(cell))`.

- [ ] **Step 4: Run the gate.**

- [ ] **Step 5: Commit.** `git commit -m "Game: refuse a save whose givens clash; applying 'stuck' reports whether it placed"`

---

### Task 10: The map's last column is as wide as the rest; the notes name the right file (B12, B13)

**Files:**
- Modify: `src/ui/library.rs` (`:155-165`, `MAP_W` comment at `:27`, test)
- Modify: `src/main.rs` (the doc comment on `find_examples`), `README.md` (line 187)

- [ ] **Step 1: Write the failing test** `every_map_column_s_highlight_is_as_wide` in `src/ui/library.rs`: draw the map with the highlight on the first technique of each of the five levels in turn; on the highlighted row count the cells carrying the highlight background; assert the five counts are equal. Assert too that every technique's hit rect lies inside the popup's inner area.

- [ ] **Step 2: Run it.** Expect FAIL: 19, 19, 19, 19, 18.

- [ ] **Step 3: Fix.** The name span and its hit rect are `COL_W - 2` wide with a two-space gap, so bars, rules and hit cells are all 18 and `MAP_W`'s "- 2" is exact.

- [ ] **Step 4: Fix the paths.** `src/tutor/examples.txt` becomes `core/src/tutor/examples.txt` in both places.

- [ ] **Step 5: Run the gate.**

- [ ] **Step 6: Commit.** `git commit -m "Library map: every column's highlight is the same width; notes name core/src/tutor/examples.txt"`

---

### Task 11: Whole-branch check

- [ ] **Step 1: Run the gate once more on the branch tip.**
- [ ] **Step 2: Soundness.** `cargo test -p tudoku-core every_detector_is_sound` passes.
- [ ] **Step 3: Report to the owner:** what each commit fixes, the three owner-read items (Tasks 3, 4, 5) and their before-and-after, and the findings this plan leaves open by design (the "Not planned" list in the spec).
