# Practice Deal Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `d` on a strategy in the Library deals an ordinary game whose solve uses that strategy, searching on every core, with Esc to stop.

**Architecture:** The grader records which strategies a solve used (a bit set in `Grade`). `core/src/deal.rs` gains a practice deal: one attempt digs and grades like `deal`, and keeps the puzzle if it suits the strategy. A `Search` runs attempts on every core and hands back the first puzzle found. The app only holds a request (`App::practising`) and a "Looking for..." overlay. The event loop in `src/main.rs` starts, polls and drops the `Search` to match that request, the same way it deals for `App::dealing` today.

**Tech Stack:** Rust 2024 workspace (`tudoku` binary crate, `core/` = `tudoku-core`), Ratatui, `std::thread` and `std::sync::mpsc`. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-08-practice-deal-design.md` (read it first; the measurements and the reasons are there and aren't repeated here).

## Global Constraints

- Work on branch `practice-deal` from `main` in `/Users/radha/projects/tudoku`. The working tree has the owner's uncommitted dependency bump (`Cargo.lock`, `core/Cargo.toml`). Leave it alone: never `git add -A` or `git commit -a`; add files by name.
- Baseline: 300 tests pass (121 + 1 + 178). Every task ends with all three of these clean:
  `cargo test --workspace --quiet 2>&1 | grep -E "test result|FAILED|panicked"`, `cargo clippy --workspace --all-targets --quiet -- -D warnings`, `cargo fmt --check`.
- Commit messages follow `git log`: `Area: sentence` (e.g. `Grader: …`, `Library: …`), no `feat:` prefix, ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- "Uses X" means: the grader's easiest-first solve used X at least once, and the puzzle solves by logic alone. Before widening, the puzzle's hardest step is at X's level. After widening it may be any level. Digging as `deal` does for X's level: `level_of(X).holes()`.
- `WIDEN_AFTER = Duration::from_secs(1)` (in `deal.rs`). `SEARCH_POLL = Duration::from_millis(50)` (in `main.rs`).
- `deal()` doesn't change: still one thread, and the same puzzle for the same seeded rng.
- Exact copy (ASCII punctuation, British "practise" for the verb, as the code writes "Colouring"):
  - Overlay title `Practice`. Lines: `Looking for a puzzle with {name}...` and `Esc to stop`.
  - Lesson key: `d`, `practise it`. Map footer: ` Enter open   d practise   Esc back to the menu`.
  - Help row, right after the `Learn` row: `("", "d on a technique: a game to practise it")`.
  - Confirm popup for a practice deal: title `New puzzle?`, question `Deal a puzzle with {name}?`, and the same "Your {level} game so far will be lost." line as `Ask::NewGame`.
  - `{name}` is `Technique::name()`.

## Review Focus

1. **Esc after agreeing to replace a saved game:** the saved game stays on Continue and its streak isn't ended. Only a found puzzle ends it. Tested in Task 3 (`esc_after_agreeing_keeps_the_saved_game_and_its_streak`).
2. **A puzzle found just as Esc is pressed:** it's thrown away, and the player stays in the Library where they were. Tested in Task 3 (`a_puzzle_found_after_esc_is_dropped`).
3. **`d` on another strategy straight after Esc,** before the old search has been dropped: the search restarts for the new strategy. Tested in Task 5 (`the_search_follows_the_request`).
4. **The lesson pane at the minimum terminal (103x39) with a fourth key:** for every technique, all of the library's keys show and the steps still scroll, and the tutor's pane keeps its three keys and its window. Tested in Task 4 (`every_lesson_offers_practise_at_the_minimum_size`, plus the existing pane tests).
5. **Quitting while searching:** `q` quits from the overlay, and dropping the `Search` stops its workers within one attempt each, so the exit (and its save) isn't held up. Tested in Tasks 2 (`dropping_a_search_stops_its_workers`) and 3 (`q_quits_while_searching`).

---

### Task 1: The grader records the strategies a solve used

**Files:**
- Modify: `core/src/logic/mod.rs` (`Grade`, `grade_using`, tests)
- Modify: `core/src/deal.rs` (tests only)

**Interfaces:**
- Produces, in `logic`:
  - `pub struct Grade { pub hardest: Technique, pub steps: u32, pub used: u64 }`. Bit `1 << (t as u64)` is set for every technique the solve applied.
  - `impl Grade { pub fn uses(&self, t: Technique) -> bool }`.
  - A compile-time check that `Technique::ALL.len() <= 64`.

- [ ] **Step 1: Pin today's deals.** In `deal.rs` tests, add `deal_is_unchanged_for_a_seed`. With `StdRng::seed_from_u64(5)`, deal each level in `Difficulty::ALL` order, write each puzzle's 81 digits into one string, and hash it with an FNV-1a helper (`h = (h ^ byte).wrapping_mul(0x100_0000_01b3)`, starting at `0xcbf2_9ce4_8422_2325`). Assert it equals `const DEALT: u64`. Run it once on the unchanged code, paste the printed value into `DEALT`, and run again: PASS.

- [ ] **Step 2: Write the failing test** in `logic/mod.rs` tests:

```rust
#[test]
fn a_grade_records_every_strategy_its_solve_used() {
    let mut rng = StdRng::seed_from_u64(77);
    for _ in 0..20 {
        let solution = sudoku::full_solution(&mut rng);
        let puzzle = sudoku::dig(&solution, CELLS, &mut rng);
        let Some(grade) = grade(&puzzle) else { continue };
        // Walk the same solve by hand.
        let mut grid = Grid::new(&puzzle);
        let mut used = 0u64;
        while !grid.is_solved() {
            let step = grid.easiest(Technique::ALL).unwrap();
            used |= 1 << (step.technique as u64);
            grid.apply(&step);
        }
        assert_eq!(grade.used, used);
        assert!(grade.uses(grade.hardest));
        assert_eq!(63 - used.leading_zeros(), grade.hardest as u32);
    }
}
```

- [ ] **Step 3: Run it** (`cargo test -p tudoku-core a_grade_records`). Expected: doesn't compile (`no field used`).

- [ ] **Step 4: Implement it.** Add `used` to `Grade`, set the bit for each step in `grade_using`, and add `uses`. `Grade` has no other literal outside `grade_using`.

- [ ] **Step 5: Run the three checks.** All pass, including `deal_is_unchanged_for_a_seed`, and `grading_up_to_a_level_decides_like_grading_in_full`, which now compares `used` too.

- [ ] **Step 6: Commit** `core/src/logic/mod.rs core/src/deal.rs`: `Grader: record every strategy a solve used, beside the hardest`.

---

### Task 2: Practice deal and `Search` in `deal.rs`

**Files:**
- Modify: `core/src/deal.rs`

**Interfaces:**
- Consumes: `Grade::uses` (Task 1).
- Produces, in `deal`:
  - `pub const WIDEN_AFTER: Duration` (1 s).
  - `pub fn suits(t: Technique, grade: &Grade, wide: bool) -> bool`: `grade.uses(t)`, and either `wide` or `level_of(grade.hardest) == level_of(t)`.
  - `pub fn practice<R: Rng>(t: Technique, rng: &mut R, widen_at: Instant, stop: &AtomicBool) -> Option<Deal>`. It loops over attempts, returning `None` as soon as `stop` is set (checked before each attempt). An attempt is `wide = Instant::now() >= widen_at`, then `full_solution`, then `dig(.., level_of(t).holes(), ..)`, then `logic::grade_within(.., if wide { the last technique } else { level_of(t).ceiling() })`, kept if `suits(t, &grade, wide)`.
  - `pub struct Search` (fields private: the technique, an `Arc<AtomicBool>` stop flag, an `mpsc::Receiver<Deal>`, `Vec<JoinHandle<()>>`).
  - `Search::start(t: Technique) -> Search`: one worker per `std::thread::available_parallelism()` (1 if unknown), threads named `practice`. They share `widen_at = Instant::now() + WIDEN_AFTER`, and each uses its own `rand::rng()`. A worker that finds a puzzle sets the stop flag and sends it; a failed send is ignored.
  - `Search::technique(&self) -> Technique`. `Search::poll(&self) -> Option<Deal>` (`try_recv`, never blocks).
  - `impl Drop for Search`: set the stop flag, then join every worker.

- [ ] **Step 1: Write the failing tests** in `deal.rs` tests:

```rust
fn far() -> Instant { Instant::now() + Duration::from_secs(3600) }

#[test]
fn suits_wants_the_strategy_and_its_level_until_wide() {
    let bit = |t: Technique| 1u64 << (t as u64);
    let zen = Grade { hardest: Technique::Aic, steps: 0, used: bit(Technique::XWing) | bit(Technique::Aic) };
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
    // Widened from the start. Most X-Wing puzzles at any level are harder
    // than Hard (about 69% in the spike), so a few deals find one.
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

#[test]
fn a_search_finds_a_puzzle_on_its_own() {
    let search = Search::start(Technique::HiddenSingle);
    assert_eq!(search.technique(), Technique::HiddenSingle);
    let started = Instant::now();
    let d = loop {
        if let Some(d) = search.poll() { break d; }
        assert!(started.elapsed() < Duration::from_secs(30), "nothing found");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(d.grade.uses(Technique::HiddenSingle));
}

#[test]
fn dropping_a_search_stops_its_workers() {
    let search = Search::start(Technique::SueDeCoq);
    std::thread::sleep(Duration::from_millis(50));
    let started = Instant::now();
    drop(search); // joins every worker
    assert!(started.elapsed() < Duration::from_secs(2));
}
```

- [ ] **Step 2: Run them** (`cargo test -p tudoku-core -- practice search suits`). Expected: doesn't compile (`practice`, `suits`, `Search` not found).

- [ ] **Step 3: Implement** `WIDEN_AFTER`, `suits`, `practice` and `Search` as the Interfaces block says, with doc comments in the module's style. `deal()` and `try_deal` stay as they are.

- [ ] **Step 4: Run the three checks.** All pass, including `deal_is_unchanged_for_a_seed`.

- [ ] **Step 5: Commit** `core/src/deal.rs`: `Dealing: a practice deal for one strategy, searched for on every core`.

---

### Task 3: The app asks for a practice deal and can stop it

**Files:**
- Modify: `src/app.rs`

**Interfaces:**
- Consumes: `deal::Deal`, `deal::level_of`.
- Produces, in `app`:
  - `Action::Practise`: deal a game that uses the technique on the library's screen (the map's highlight or the open lesson).
  - `Ask::Practise(Technique)`. `Overlay::Searching(Technique)`.
  - `pub practising: Option<Technique>` on `App`: a practice puzzle is wanted, and the event loop searches while this is `Some`.
  - `pub fn practice_found(&mut self, deal: Deal)`.
- Behaviour:
  - `library_key`: `Char('d')` gives `Action::Practise` on the map and in a lesson.
  - `Action::Practise` only acts in the Library with no overlay and no game. If `at_stake()`, it pushes `Overlay::Confirm(Ask::Practise(at))`. Otherwise it sets `practising = Some(at)` and pushes `Overlay::Searching(at)`.
  - `confirm()` on `Ask::Practise(t)` pops the popup and starts the search as above. It does **not** call `give_up()` yet.
  - Keys over `Overlay::Searching`: `Esc` gives `Close`, `q` gives `Quit`, and every other key gives nothing. A click outside the popup is already `Close`.
  - `close_top()`: when the overlay closed is `Searching`, set `practising = None`. `close_top` returns early when there's no game, so handle this before that early return.
  - `practice_found(deal)`: if `practising` is `None`, drop the deal (Esc won). Otherwise call `give_up()` (it ends the replaced game's streak only now), set `last_level` to `level_of(deal.grade.hardest)`, and call `start_game(Game::new(that level, deal.puzzle, deal.solution))`.
  - `start_game` also clears `practising`.

- [ ] **Step 1: Write the failing tests** in `app.rs` tests, with the module's helpers (`title()`, `app_with_game`, `key`). A deal for them comes from `deal::practice(t, &mut StdRng::seed_from_u64(3), Instant::now() + Duration::from_secs(3600), &AtomicBool::new(false)).unwrap()` (call it `practice_deal(t)`).
  - `d_in_the_library_asks_for_a_practice_deal`: `title()`, open the library, `LibraryOpen(XWing)`, key `d`. Assert `app.practising == Some(XWing)` and `app.top() == Some(Overlay::Searching(XWing))`. Do the same from the map with `Map { at: XWing }`.
  - `esc_stops_the_search_and_keeps_your_place`: after `d` in the `XWing` lesson, key `Esc`. Assert `practising == None`, no overlays, and `library == Some(Lesson { at: XWing, stage: 0 })`.
  - `practice_asks_before_replacing_a_saved_game`: `app_with_game(Hard)`, key `9`, key `m` (a saved game with a digit). Open the library and the `XWing` lesson, then key `d`. Assert the top overlay is `Confirm(Ask::Practise(XWing))` and `practising == None`. Then key `y`: `practising == Some(XWing)`. On a fresh app, key `n` instead: no overlays, `practising == None`.
  - `esc_after_agreeing_keeps_the_saved_game_and_its_streak`: as above, but first `app.stats.record(Hard, Duration::from_secs(60), 0)` (a tutor-free solve) so there's a streak. Then `d`, `y`, `Esc`. Assert `app.resume` is still the Hard game and `app.stats` equals a clone taken before `d`. Then `d`, `y`, `practice_found(practice_deal(XWing))`. Assert `app.stats` differs from the clone (the streak ended).
  - `a_found_practice_puzzle_starts_an_ordinary_game`: `d` in the `WWing` lesson, then `practice_found(d)` with `d = practice_deal(WWing)`. Assert the game's `difficulty == level_of(d.grade.hardest)`, `last_level` is the same, `library == None`, no overlays, `practising == None`.
  - `a_puzzle_found_after_esc_is_dropped`: `d`, `Esc`, then `practice_found(practice_deal(XWing))`. Assert `game == None` and `library == Some(Lesson { at: XWing, stage: 0 })`.
  - `q_quits_while_searching`: after `d`, `key(&mut app, Char('q'))` returns `true`.
  - `searching_ignores_other_keys`: after `d`, keys `Down`, `Right`, `d`, `6`. Assert the overlays are still `[Searching(XWing)]` and the library is still the `XWing` lesson at stage 0.

- [ ] **Step 2: Run them** (`cargo test -p tudoku`). Expected: doesn't compile. Add the new variants, with arms that draw nothing in `src/ui.rs`'s exhaustive matches (`draw_overlay`, `draw_confirm`), so it builds; Task 4 draws them. The tests then FAIL on their assertions.

- [ ] **Step 3: Implement** the behaviour above in `app.rs`.

- [ ] **Step 4: Run the three checks.** All pass.

- [ ] **Step 5: Commit** `src/app.rs src/ui.rs`: `Library: d asks for a game that uses the technique on screen; Esc stops the search`.

---

### Task 4: Drawing: the search note, the `d` key, the confirm popup, help

**Files:**
- Modify: `src/ui.rs` (`draw_overlay`, `draw_confirm`, `draw_help`, `draw_explain`'s call to `steps_view`, tests)
- Modify: `src/ui/library.rs` (map footer, tests)
- Modify: `src/ui/tutor.rs` (`LIBRARY_KEYS`, `steps_view`, `LESSON_KEYS`)
- Modify: `src/app.rs` (`App::steps_view`)

**Interfaces:**
- Consumes: `Action::Practise`, `Ask::Practise`, `Overlay::Searching` (Task 3).
- Produces, in `ui::tutor`:
  - `pub(crate) const EXPLAIN_KEYS: [Key; 3]` (unchanged contents). `pub(crate) const LIBRARY_KEYS: [Key; 4]`: `STEP`, then `↑ ↓ other techniques`, then `Key { key: "d", what: "practise it", action: Action::Practise, back: None }`, then `Esc back to the list`.
  - `pub(crate) fn steps_view(example: &Example, keys: usize) -> StepsView`, where `keys` is the pane's own key count, replacing `LESSON_KEYS` in the `room` sum. Remove `LESSON_KEYS` and its assert. `draw_explain` passes `keys.len()` of the list it was given. `App::steps_view` passes `LIBRARY_KEYS.len()` when the library is on screen and `EXPLAIN_KEYS.len()` otherwise.
- Copy: exactly as in Global Constraints. The Searching popup is `popup(frame, area, 52, 6, "Practice")`, its two lines centred like `draw_paused`.

- [ ] **Step 1: Write the failing tests**, rendering at `MIN_W` x `MIN_H` with each module's existing draw helper:
  - `ui.rs`, `the_search_note_names_the_strategy`: `title()` with the library open and `Overlay::Searching(UniqueRectangle4)` pushed. The screen contains `Looking for a puzzle with Unique Rectangle 4...` and `Esc to stop`.
  - `ui.rs`, `practice_confirm_names_the_strategy_and_the_cost`: a saved Hard game with a digit, and `Overlay::Confirm(Ask::Practise(XWing))`. The screen contains `Deal a puzzle with X-Wing?` and `Your Hard game so far will be lost.`
  - `ui.rs`, extend `help_popup_lists_controls`: contains `d on a technique: a game to practise it`.
  - `ui/library.rs`, `the_map_offers_practise`: the map at the minimum size contains `d practise`.
  - `ui/library.rs`, `every_lesson_offers_practise_at_the_minimum_size`: for every `t` in `Technique::ALL` (each has a worked example), the lesson at the minimum size shows `practise it`, and the hit on that line is `Some(Action::Practise)`.

- [ ] **Step 2: Run them.** Expected: FAIL (nothing drawn; no `d` key).

- [ ] **Step 3: Implement** the drawing, the keys, `steps_view(example, keys)` and the help row.

- [ ] **Step 4: Run the three checks.** All pass. In particular, the existing lesson-pane tests for the tutor and the library at the minimum size pass unchanged: the tutor's window must not shrink.

- [ ] **Step 5: Commit** `src/ui.rs src/ui/library.rs src/ui/tutor.rs src/app.rs`: `Library: draw the search note, the d key, its confirm popup and help line`.

---

### Task 5: The event loop runs the search; README; timing

**Files:**
- Modify: `src/main.rs` (event loop, `next_wake`, a new `#[cfg(test)] mod tests`)
- Modify: `README.md` (Library section)
- Create: `docs/superpowers/spikes/2026-12-08-practice-rates/src/bin/practice_times.rs`, `.../results/practice-times.txt`; modify its `README.md`

**Interfaces:**
- Consumes: `deal::Search` (Task 2), `App::practising`, `App::practice_found` (Task 3).
- Produces, in `main.rs`:
  - `const SEARCH_POLL: Duration = Duration::from_millis(50)`.
  - `enum SearchChange { Keep, Start(Technique), Stop }` and `fn search_change(wanted: Option<Technique>, running: Option<Technique>) -> SearchChange`. It gives `Start(t)` when `t` is wanted and nothing, or another technique, is running. It gives `Stop` when nothing is wanted but a search is running, and `Keep` otherwise.
- Behaviour, each pass of the loop, after the `app.dealing` block:
  - Hold `search: Option<deal::Search>` across passes. Apply `search_change(app.practising, search.as_ref().map(Search::technique))`. `Start` replaces `search` (dropping any old one stops it). `Stop` sets it to `None`.
  - Then, if `search.poll()` gives a deal: drop the search, call `app.practice_found(deal)`, and mark the frame dirty.
  - `next_wake`: while `app.practising.is_some()`, wait at most `SEARCH_POLL`.

- [ ] **Step 1: Write the failing tests** in the new `main.rs` tests module:
  - `the_search_follows_the_request`: the table `(None, None) → Keep`, `(Some(XWing), None) → Start(XWing)`, `(Some(XWing), Some(XWing)) → Keep`, `(Some(Crane), Some(XWing)) → Start(Crane)`, `(None, Some(XWing)) → Stop`. Derive `PartialEq, Debug` on `SearchChange`.
  - `next_wake_polls_while_searching`: `App::new(Store::none())` with `practising = Some(XWing)` gives `next_wake(&app) <= SEARCH_POLL`. With `None`, it gives `MAX_WAIT`.

- [ ] **Step 2: Run them** (`cargo test -p tudoku -- search_follows next_wake`). Expected: doesn't compile.

- [ ] **Step 3: Implement** `search_change`, the loop's handling and `next_wake` as above.

- [ ] **Step 4: README.** In the Library section, after the bullet on `Esc`, add: "- `d` deals a real game that uses the strategy on screen, to practise it: an ordinary game at its level, or a harder one if nothing turns up within a second. Rare ones can take a few seconds (Sue de Coq longer); `Esc` stops the search."

- [ ] **Step 5: Run the three checks.** All pass.

- [ ] **Step 6: Try it in the real app** (`cargo run --release`; in `tmux` if the session can't drive a terminal, or hand these three checks to the owner):
  - Library, the X-Wing lesson, `d`: a game appears within about a second at Hard or harder, and `t` eventually names X-Wing.
  - `d` on Sue de Coq, then `Esc` after a moment: back on the lesson, and the process's CPU drops to idle (check with `top -pid <pid>`).
  - With a saved game that has moves, `d` asks first. `n` keeps the game on Continue.

- [ ] **Step 7: Time every strategy once.** Add `practice_times.rs` to the spike crate. For each technique in `Technique::ALL`, run `Search::start(t)` and poll until a puzzle comes back, five times, then print the name and the median time. Run `cargo run --release --bin practice_times` in the spike folder and save the output to `results/practice-times.txt`, with a line in its README. Expected: about 2 s or less for every strategy except Sue de Coq (about 10 s). Bring any other strategy over 3 s to the owner before merging.

- [ ] **Step 8: Commit** `src/main.rs README.md docs/superpowers/spikes/2026-12-08-practice-rates`: `Practice deal: the event loop runs the search and hands the puzzle to the app; README and timings`.
