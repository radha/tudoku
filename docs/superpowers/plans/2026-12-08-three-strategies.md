# Three More Strategies Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The solver, grader and tutor learn Extended Rectangle, Unique Loop and BUG+n (46 strategies), each with a step, a lesson beside a worked example, a gist, a level and a practice deal.

**Architecture:** Three new detectors in `core/src/logic/uniqueness.rs` beside the Unique Rectangles and BUG+1, each a new `Technique` wired in the way the four strategies of 2026-11-26 were. A throwaway spike bin snapshots today's solver first, so the last task can prove nothing earlier changed, nothing is ever wrong, and dealing stays fast.

**Tech Stack:** Rust 2024 workspace (`tudoku` binary crate in `src/`, `tudoku-core` in `core/`), Ratatui. The spike crate `docs/superpowers/spikes/2026-12-08-practice-rates/` is standalone (its own `[workspace]`) and builds against `core/` by path. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-08-three-strategies-design.md` (read it first: the definitions, the measurements and the reasons are there and aren't repeated here).

## Global Constraints

- Commit straight to `main` in `/Users/radha/projects/tudoku`; don't push. The working tree holds the owner's uncommitted dependency bump (`Cargo.lock`, `core/Cargo.toml`): never `git add -A` or `git commit -a`; add files by name.
- The spike's `Cargo.lock` is tracked. If building the spike changes it (it resolves `core/`'s dependencies, and the owner's bump is uncommitted), leave that change out of every commit.
- Baseline: 329 tests pass (139 + 1 + 189), in about 16 s. Every task ends with all three clean: `cargo test --workspace --quiet 2>&1 | grep -E "test result|FAILED|panicked"`, `cargo clippy --workspace --all-targets --quiet -- -D warnings`, `cargo fmt --check`.
- Commit messages follow `git log`: `Area: sentence` (`Grader: …`, `Tutor: …`, `Spike: …`), ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Variants and names, exactly: `Technique::BugPlusN` named `"BUG+n"`, `Technique::ExtendedRectangle` named `"Extended Rectangle"`, `Technique::UniqueLoop` named `"Unique Loop"`. All three are `Difficulty::Master` in `level_of`.
- Order, in the enum and in `Technique::ALL` alike: `BugPlusN` right after `BugPlusOne`; `ExtendedRectangle` then `UniqueLoop` right after `FinnedJellyfish` (before `XChain`).
- Detectors work from `self.cands` (the player's notes or the full candidates) and use only empty cells. They return a `Step` through `self.eliminating(...)`, with `self.pattern(|| …)` and `self.why(|| …)` as the existing ones do.
- Pattern rules (`assert_consistent` in `core/src/logic/mod.rs` enforces them): never mark a candidate the step removes; marks only on empty cells' real candidates.
- Lesson writing rules (the spec's Constraints): each lesson explains only what is new on the path through `Technique::ALL`; "row, column or box", never "house"; "fits", not "spots"; one idea per step, full sentences; counts in words; no digits or cell names; role words appear in the steps; roles at most 17 characters; gists at most 60 characters, a phrase with no digits and no full stop; ASCII punctuation.
- Linux and arm64 Mac both build this; nothing here is platform-specific, so no `cfg` code.

## Review Focus

1. **A filled cell inside a would-be pattern** (a digit the player placed, right or wrong): it is never a pattern cell, so no step. Tested in Task 3 (`an_extended_rectangle_needs_six_empty_cells`) and Task 4 (by construction: the loop search only walks empty cells; `a_loop_needs_two_per_row_column_and_box` covers the shape rule).
2. **An empty cell fitting one digit or none** (a single not yet placed, or a board broken by a wrong digit): BUG+n gives no step and doesn't panic. Tested in Task 2 (`bug_plus_n_waits_for_singles`).
3. **A board full of candidates** (a puzzle's first state, or a player who never prunes notes): Unique Loop must still answer quickly, since the tutor and the soundness tests call every detector at every state. Checked in Task 4 (test-suite time and `deal-times`).
4. **Player notes that differ from the solver's candidates:** the existing `every_detector_is_sound_on_player_notes` runs every detector on such notes; Tasks 2 to 4 keep it passing with the new detectors in it.
5. **An existing strategy's step changing:** checked over 200,000 puzzles in Task 5 against the snapshot from Task 1.

---

### Task 1: Snapshot today's solver and dealing times

**Files:**
- Create: `docs/superpowers/spikes/2026-12-08-practice-rates/src/bin/built.rs`
- Create: `docs/superpowers/spikes/2026-12-08-practice-rates/results/deal-times-before.txt`
- Modify: `docs/superpowers/spikes/2026-12-08-practice-rates/README.md`

**Interfaces:**
- Produces a throwaway bin with three modes, all over `puzzle(i)` for `i in 0..n`: seed `StdRng::seed_from_u64(7 * 1_000_000_007 + i)`, `full_solution`, `dig(&sol, CELLS, ..)` (as in `candidates.rs`), solved with tudoku's own `Grid::next_step` loop, 8 threads.
  - `built snapshot N PATH`: for each puzzle writes its level (0-4 from `level_of(hardest).index()`, 5 if it stalls), `used` bits (bit `t as u64` per technique applied) and the prefix hashes `h[1..=n]`, where `h[k]` hashes the first `k` steps (each step's technique and effect, FNV-1a; `h[0]` is the FNV offset). Binary, puzzles in order.
  - `built check N PATH`: grades again and reports against the snapshot (used by Task 5; spelled out there). The new techniques are `Technique::from_name("BUG+n")`, `("Extended Rectangle")`, `("Unique Loop")`, which are `None` today, so `check` builds and runs before the change too (and must report no differences).
  - `built deal-times`: for each level in `Difficulty::ALL`, 300 calls of `deal::deal(level, &mut StdRng::seed_from_u64(1_000 + i))`; prints each level's median and p95 in milliseconds.

- [ ] **Step 1: Write `built.rs`** with the three modes above.
- [ ] **Step 2: Snapshot.** In the spike folder: `cargo run --release --bin built -- snapshot 200000 target/before-200k.bin` (about 30 s; `target/` is git-ignored, so the file stays local). Then `cargo run --release --bin built -- check 200000 target/before-200k.bin`. Expected: zero differences of every kind.
- [ ] **Step 3: Time dealing.** `cargo run --release --bin built -- deal-times | tee results/deal-times-before.txt`. Note `uptime` at the top of the file (other apps' load skews it).
- [ ] **Step 4: README.** One paragraph on `built.rs`: what each mode does, and that `target/before-200k.bin` was taken on the commit before Task 2.
- [ ] **Step 5: Run the three checks** (the workspace is untouched; they must still pass) and **commit** the three files: `Spike: snapshot the 43-strategy solver and time dealing, to check the next three against`.

---

### Task 2: BUG+n

**Files:**
- Modify: `core/src/logic/uniqueness.rs` (`bug_plus_n`, tests)
- Modify: `core/src/logic/mod.rs` (variant, `ALL`, `name`, `find`, player-notes test)
- Modify: `core/src/deal.rs` (`level_of`)
- Modify: `core/src/tutor/lessons.rs` (`lesson`, `gist`)
- Modify: `core/src/tutor/examples.txt` (one line)
- Modify: `core/src/library.rs` (tests), `src/ui/library.rs` (test)

**Interfaces:**
- Produces: `Technique::BugPlusN`; `pub(super) fn bug_plus_n(&self) -> Option<Step>` on `Grid`.
- Behaviour (the spec's section 3):
  - `None` unless every empty cell fits at least two digits, and between one and four empty cells fit three or more. The extras number `n = Σ(count - 2)` over those cells; `None` if `n < 2` (that's BUG+1).
  - Extras: from each of those cells choose `count - 2` of its digits so that, without them, every digit fits exactly zero or two times in every row, column and box. Try the choices in a fixed order: cells by index, each cell's digit sets as `subsets(cands, count - 2)` yields them.
  - For the first choice that removes something: remove every candidate `(c, d)` not among the extras such that every extra `(e, x)` rules it out: `e == c && x != d`, or `x == d && e != c && sees(e, c)`.
  - Pattern: `cells` = the cells holding extras; each extra marked `Role::Key`; nothing else marked.
  - `why` names each cell that fits more than two digits with its digits, each extra, says one of the extras must be true or the rest would be a BUG with no solution or several, and ends with what can't be where. Contains `"(BUG+n)"`.

- [ ] **Step 1: Write the failing tests** in `uniqueness.rs` tests. A full-board BUG from `crate::sudoku::test_board().1` (call it `S`): every cell empty and fitting `S[c]` and `S[c] % 9 + 1`, plus the extras:

```rust
/// Every cell empty, fitting its digit in `test_board`'s solution and the
/// next digit round (9 to 1): each digit fits exactly twice in every row,
/// column and box. Then the extras.
fn bug_board(extras: &[(usize, u8)]) -> Grid {
    let s = test_board().1;
    let mut cands: [u16; CELLS] = std::array::from_fn(|c| 1 << s[c] | 1 << (s[c] % 9 + 1));
    for &(c, d) in extras {
        cands[c] |= 1 << d;
    }
    Grid::with_candidates(&[0; CELLS], &cands)
}
```

  Row 1 of `S` is `5 3 4 6 7 8 9 1 2`, so r1c1 fits {5,6} and r1c5 fits {7,8}.
  - `bug_plus_n_removes_a_shared_extra_digit`: `bug_board(&[(idx(0, 0), 9), (idx(0, 4), 9)])`. Assert technique `BugPlusN`, `removals(step) == [(idx(0, 5), 1 << 9), (idx(0, 6), 1 << 9)]` (the row's other two cells fitting 9), marks `[(idx(0,0), 9, Key), (idx(0,4), 9, Key)]`, and `why.contains("(BUG+n)")`.
  - `bug_plus_n_keeps_a_cell_to_its_extras`: `bug_board(&[(idx(0, 0), 8), (idx(0, 0), 9)])`. `removals == [(idx(0, 0), 1 << 5 | 1 << 6)]`.
  - `bug_plus_n_rules_out_what_every_extra_does`: `bug_board(&[(idx(0, 0), 9), (idx(0, 4), 5)])`: if r1c1 were 5, it isn't 9, and r1c5, which sees it, isn't 5. `removals == [(idx(0, 0), 1 << 5)]`.
  - `bug_plus_n_leaves_bug_plus_one_alone`: the existing `bug_grid()` gives `None`.
  - `bug_plus_n_needs_a_bug_underneath` (the spec's near-BUG with a digit fitting three times in a row the extras don't touch): the shared-extra board with r9c9 changed from {9,1} to {9,2}, so row 9 fits 2 three times and 1 once: `None`.
  - `bug_plus_n_waits_for_singles`: the shared-extra board with r9c9 cut to {9}: `None`, no panic.

- [ ] **Step 2: Run them:** `cargo test -p tudoku-core bug_plus_n`. Expected: doesn't compile (`BugPlusN`, `bug_plus_n` unknown).
- [ ] **Step 3: Implement.** The variant, `ALL`, `name()`, the `find` arm (`BugPlusN => self.bug_plus_n()`), `level_of`, and `bug_plus_n` as the Interfaces block says. Add `lesson` and `gist` arms with placeholder text so it builds.
- [ ] **Step 4: Run the Step 1 tests.** Expected: PASS.
- [ ] **Step 5: Write the lesson and gist.** Roles `("extra digit", "")`. Setup: every empty cell fits two digits except a few that fit three or more; find the extra digits, the ones to set aside so that what's left is a BUG (BUG+1's word, taken as read), two or more of them. Logic: if none of the extras were true, the board would be a BUG, with no solution or several, so at least one is true. Result: a candidate that every extra rules out is false; then the two common cases: extras all in one cell remove that cell's other digits; extras all the same digit remove it from every cell that sees all of them.
- [ ] **Step 6: Find a worked example:** `cargo run --release -- --find-examples "BUG+n" --puzzles 20000`; paste the printed line into `core/src/tutor/examples.txt` after the `BUG+1` line.
- [ ] **Step 7: Move the pinned tests.**
  - `core/src/library.rs`: counts `[3, 6, 13, 12, 10]`; `map_move(FinnedJellyfish, 0, -1) == UniqueRectangle4` (its comment: Master's row 12 to Hard, which has 13); `place(DeathBlossom) == 43`, `place(AicWithAls) == 44`; add `turn(BugPlusOne, 1) == BugPlusN` and `turn(BugPlusN, 1) == Jellyfish`.
  - `src/ui/library.rs` `the_map_shows_every_technique_by_level_at_the_minimum_size`: counts `[3, 6, 13, 12, 10]`; the longest-names line is now `"Unique Rectangle 2  Finned Swordfish"`.
  - `core/src/logic/mod.rs` `every_detector_is_sound_on_player_notes`: exempt `BugPlusN` beside `BugPlusOne`, and say so in the comment (random notes never leave a near-BUG either).
  - `core/src/deal.rs` `deal_is_unchanged_for_a_seed`: if it fails, find which seeded deal changed and confirm a new strategy is why (a puzzle that graded Zen now grades Master); then set `DEALT` to the new value and say why in the commit message. Any other cause is a bug.
- [ ] **Step 8: Run the three checks.** All pass.
- [ ] **Step 9: Commit** the seven files: `Grader: BUG+n, BUG+1 with two or more extra digits, after BUG+1 in Master`.

---

### Task 3: Extended Rectangle

**Files:**
- Modify: `core/src/logic/uniqueness.rs` (`extended_rectangle`, tests)
- Modify: `core/src/logic/mod.rs` (variant, `ALL`, `name`, `find`, dealt-puzzles test)
- Modify: `core/src/deal.rs`, `core/src/tutor/lessons.rs`, `core/src/tutor/examples.txt`, `core/src/library.rs` (tests), `src/ui/library.rs` (test)

**Interfaces:**
- Produces: `Technique::ExtendedRectangle`; `pub(super) fn extended_rectangle(&self) -> Option<Step>`.
- Behaviour (the spec's section 1):
  - Shapes: two rows of one band and three columns, one in each stack (243 shapes), and the same turned round (two columns of one stack, three rows, one in each band). All six cells empty.
  - Type 1, tried on every shape first: five of the six fit only three digits `D` between them, and the sixth fits some of `D` and something else. Remove `D` from the sixth.
  - Type 2, then: the six fit four digits between them; the extra digit `z` fits two or more of the six. Try the candidates for `z` from the one fitting the fewest of the six (ties: the smaller digit); the first whose removals aren't empty wins. Remove `z` from every other cell that fits it and sees every one of the six that fits it.
  - Pattern: `cells` = the six. `Role::Other` on the three digits in the six (not the ones being removed). `Role::Key`: type 1, the sixth cell's other digits; type 2, `z` in the cells of the six that fit it.
  - `why` names the six cells, the three digits and the cell or cells with the extra digit, says the two rows (or columns) could swap their digits for a second solution, and ends with what can't be where. Contains `"(Extended Rectangle)"`.

- [ ] **Step 1: Write the failing tests** (staged with `staged()`):
  - `extended_rectangle_type_1_in_rows`: r1c1 {1,2}, r1c4 {2,3}, r1c7 {1,3}, r2c1 {2,3}, r2c4 {1,3}, r2c7 {1,2,5}. `removals == [(idx(1, 6), 1 << 1 | 1 << 2)]`; Key marks `[(idx(1,6), 5)]`; `pattern.cells` the six in reading order.
  - `extended_rectangle_type_1_in_columns`: the same digits turned round: columns 1 and 2, rows 1, 4 and 7 (r1c1 {1,2}, r4c1 {2,3}, r7c1 {1,3}, r1c2 {2,3}, r4c2 {1,3}, r7c2 {1,2,5}). `removals == [(idx(6, 1), 1 << 1 | 1 << 2)]`.
  - `extended_rectangle_type_2`: r1c1 {1,2}, r1c4 {2,3}, r1c7 {1,3}, r2c1 {2,3,5}, r2c4 {1,3,5}, r2c7 {1,2}, plus r2c9 {5,8} (sees both cells with 5) and r3c1 {5,9} (sees only one). `removals == [(idx(1, 8), 1 << 5)]`.
  - `an_extended_rectangle_needs_one_band`: the type 1 digits on rows 1 and 4: `None`.
  - `an_extended_rectangle_needs_six_empty_cells`: the type 1 board without staging r2c7 (so it is filled): `None`.
- [ ] **Step 2: Run them** (`cargo test -p tudoku-core extended_rectangle`). Expected: doesn't compile.
- [ ] **Step 3: Implement** the variant, `ALL`, `name()`, `find` arm, `level_of` and `extended_rectangle`, with placeholder lesson and gist arms.
- [ ] **Step 4: Run the Step 1 tests.** Expected: PASS.
- [ ] **Step 5: Write the lesson and gist.** Roles `("extra digit", "six cells")`. Setup: six empty cells in two rows that pass through the same three boxes, one cell above the other in each box; five fit only three digits between them. Logic: if all six held only those three digits, each row would hold all three once there, and swapping the two rows' digits in the six cells would leave every row, column and box with the same digits: a second solution (the Unique Rectangle's argument, taken as read). Result: type 1, the sixth cell can't be any of the three; type 2, when the six fit one extra digit between them in two or more cells, one of those is it, so no cell that sees them all can be. End with the "rows and columns swapped" sentence the fish lessons use; then `gists_cover_both_ways_a_lesson_says_it_works` requires the gist to say "rows" and "columns".
- [ ] **Step 6: Find a worked example:** `cargo run --release -- --find-examples "Extended Rectangle" --puzzles 20000`; add the line after `finned Jellyfish`'s.
- [ ] **Step 7: Move the pinned tests.**
  - `core/src/library.rs`: counts `[3, 6, 13, 13, 10]`; `place(DeathBlossom) == 44`, `place(AicWithAls) == 45`; `turn(FinnedJellyfish, 1) == ExtendedRectangle`; `turn(ExtendedRectangle, 1) == XChain` ("crosses into Zen"); `map_move(ExtendedRectangle, 0, -1) == HiddenRectangle`.
  - `src/ui/library.rs`: counts `[3, 6, 13, 13, 10]`, and assert the screen contains `"Hidden Rectangle    Extended Rectangle"` (the longest name, 18 characters, drawn whole beside Hard's last).
  - `core/src/logic/mod.rs`: add `ExtendedRectangle` to the list in `every_detector_is_sound_on_dealt_puzzles` if it fires in that test's 20 puzzles; if not, leave it out and say so in the commit message. If `every_detector_is_sound_on_player_notes` finds it never fires, exempt it there with a comment saying so.
  - `DEALT`: as in Task 2.
- [ ] **Step 8: Run the three checks.** All pass.
- [ ] **Step 9: Commit** the seven files: `Grader: Extended Rectangle, the unique rectangle on six cells and three digits, at the end of Master`.

---

### Task 4: Unique Loop

**Files:**
- Modify: `core/src/logic/uniqueness.rs` (`unique_loop`, tests)
- Modify: `core/src/logic/mod.rs`, `core/src/deal.rs`, `core/src/tutor/lessons.rs` (lesson, gist, terms test), `core/src/tutor/examples.txt`, `core/src/library.rs` (tests), `src/ui/library.rs` (`MAP_H`, test)

**Interfaces:**
- Produces: `Technique::UniqueLoop`; `pub(super) fn unique_loop(&self) -> Option<Step>`.
- Behaviour (the spec's section 2):
  - For each pair of digits `{a, b}`: six or eight empty cells, all fitting both, where every row, column and box holding one of them holds exactly two, and which can be visited in a closed loop, each step to a cell in the same row, column or box. All six-cell loops before any eight-cell loop.
  - Type 1: exactly one loop cell fits more than `{a, b}`: remove `{a, b}` from it.
  - Type 2: two or more loop cells fit more, each exactly one more digit, the same `z` in all: remove `z` from every cell outside the loop that fits it and sees all of them.
  - Search only what types 1 and 2 can use: cells fitting exactly `{a, b}`, cells fitting `{a, b}` and one more digit, and at most one loop cell fitting two or more digits besides `{a, b}`.
  - Pattern: `cells` = the loop. `Role::Other` on `a` and `b` in the loop cells (not the ones being removed). `Role::Key`: type 1, the extra cell's other digits; type 2, `z` in the extra cells.
  - `why` names the loop cells, the two digits and the cell or cells with extras, says swapping the two digits round the loop would give a second solution, and ends with what can't be where. Contains `"(Unique Loop)"`.

- [ ] **Step 1: Write the failing tests** (staged):
  - `unique_loop_type_1_on_six_cells`: {1,2} in r1c1, r1c5, r2c5, r2c2, r5c2, and r5c1 {1,2,7}. (Rows 1, 2, 5; columns 1, 2, 5; boxes 1, 2, 4: two each. Loop r1c1, r1c5, r2c5, r2c2, r5c2, r5c1.) `removals == [(idx(4, 0), 1 << 1 | 1 << 2)]`; Key marks `[(idx(4,0), 7)]`.
  - `unique_loop_type_1_on_eight_cells`: {1,2} in r1c1, r1c5, r2c5, r2c2, r4c2, r5c8, r5c1, and r4c8 {1,2,6}. (Rows 1, 2, 4, 5; columns 1, 2, 5, 8; boxes 1, 2, 4, 6.) `removals == [(idx(3, 7), 1 << 1 | 1 << 2)]`.
  - `unique_loop_type_2`: the six-cell loop with r1c1 {1,2,7}, r1c5 {1,2,7} and the rest {1,2}, plus r1c9 {7,8} (sees both) and r3c1 {7,9} (sees one). `removals == [(idx(0, 8), 1 << 7)]`.
  - `four_cells_are_a_rectangle_not_a_loop`: the `unique_rectangle_type_1` board: `unique_loop()` is `None`.
  - `a_loop_needs_two_per_row_column_and_box` (the spec's "row with three loop cells", in a box, so that only the count rejects it): {1,2} in r1c1, r1c5, r2c5, r5c4, r5c1, and r2c4 {1,2,7}. The six close a loop (r1c1, r1c5, r2c5, r2c4, r5c4, r5c1) and rows and columns pair up, but box 2 holds three and boxes 1, 4 and 5 one each. `None`.
- [ ] **Step 2: Run them** (`cargo test -p tudoku-core loop`). Expected: doesn't compile.
- [ ] **Step 3: Implement** the variant, `ALL`, `name()`, `find` arm, `level_of` and `unique_loop`, with placeholder lesson and gist arms.
- [ ] **Step 4: Run the Step 1 tests.** Expected: PASS.
- [ ] **Step 5: Check its speed.** `cargo test --workspace --quiet` takes no more than 2 s longer than at the start of the task (the soundness tests call every detector at every state, full boards included). In the spike folder, `cargo run --release --bin built -- deal-times`: Master's and Zen's p95 within 25% of `results/deal-times-before.txt`. If not, prune further before going on.
- [ ] **Step 6: Write the lesson and gist.** Roles `("extra digit", "loop")`. Setup: six or eight empty cells that all fit the same two digits, joined in a closed loop, each step to the next along a row, column or box and the last back to the first; every row, column and box holding loop cells holds exactly two. Logic: if every loop cell held one of the two digits, each such row, column and box would hold one of each; swapping the two digits all round the loop keeps that so: a second solution (as in the Unique Rectangle). Result: types 1 and 2, as in the spec. In `each_term_is_explained_where_the_path_first_meets_it`, add `(&["loop", "loops"], "closed loop")`: the first lesson to say "loop" must say "closed loop".
- [ ] **Step 7: Find a worked example:** `cargo run --release -- --find-examples "Unique Loop" --puzzles 30000`; add the line after Extended Rectangle's.
- [ ] **Step 8: Move the pinned tests.**
  - `src/ui/library.rs`: `MAP_H` 23 to 24 (Master's column is 14 rows); counts `[3, 6, 13, 14, 10]`.
  - `core/src/library.rs`: counts `[3, 6, 13, 14, 10]`; `place(DeathBlossom) == 45`, `place(AicWithAls) == 46`; `turn(ExtendedRectangle, 1) == UniqueLoop`; `turn(UniqueLoop, 1) == XChain`; `map_move(UniqueLoop, 0, -1) == HiddenRectangle` (Master's row 14 to Hard, which has 13); `map_move(UniqueLoop, 1, 0) == UniqueLoop` ("no falling into Zen").
  - `core/src/logic/mod.rs`: add `UniqueLoop` to `every_detector_is_sound_on_dealt_puzzles`'s list if it fires in that test's 20 puzzles; if not, leave it out and say so in the commit message. Same rule as Task 3 for the player-notes test.
  - `DEALT`: as in Task 2.
- [ ] **Step 9: Run the three checks.** All pass, including `the_map_shows_every_technique_by_level_at_the_minimum_size` and `every_lesson_offers_practise_at_the_minimum_size`.
- [ ] **Step 10: Commit** the files: `Grader: Unique Loop, the unique rectangle on six or eight cells, at the end of Master`.

---

### Task 5: Prove it on 200,000 puzzles; README

**Files:**
- Modify: `docs/superpowers/spikes/2026-12-08-practice-rates/src/bin/built.rs` (only if `check` needs fixing)
- Create: `.../results/built-200k.txt`, `.../results/deal-times-after.txt`, `.../results/practice-times-46.txt`; modify the spike's `README.md`
- Modify: `README.md`

**Interfaces:**
- Consumes: `built check`, `built deal-times` (Task 1), `practice_times` (exists), the three techniques (Tasks 2 to 4).

- [ ] **Step 1: Check against the snapshot:** in the spike folder, `cargo run --release --bin built -- check 200000 target/before-200k.bin | tee results/built-200k.txt`. It must report:
  - wrong removals or placements by the three new strategies, checked against each puzzle's solution: **0**;
  - puzzles whose steps before their first new-strategy step differ from the snapshot (`h[k]` before and after, `k` = steps before it): **0**;
  - puzzles that use no new strategy whose level, `used` or full step hash changed: **0**;
  - per new strategy, puzzles using it at Master and moves from Zen to Master. Spike targets, each alone: BUG+n 276 (must be 248 to 304), Extended Rectangle 169 (127 to 186), Unique Loop 121 (91 to 133); Zen to Master 131, 168, 121. Outside a range: explain before going on;
  - existing Master strategies used at Master, before and after: WXYZ-Wing may drop by about 61; Jellyfish, Finned Swordfish and Finned Jellyfish must not drop.
- [ ] **Step 2: Dealing time:** `cargo run --release --bin built -- deal-times | tee results/deal-times-after.txt` (with `uptime`). Every level's p95 within 25% of `deal-times-before.txt`, and still a few milliseconds.
- [ ] **Step 3: Practice deals:** `cargo run --release --bin practice_times | tee results/practice-times-46.txt`. BUG+n, Extended Rectangle and Unique Loop each have a median of 1 s or less, and Jellyfish and Finned Jellyfish are no slower than in `practice-times.txt` beyond noise.
- [ ] **Step 4: Spike README:** a line for each new results file.
- [ ] **Step 5: README:** "43" becomes "46" in the Strategies section; the Master row of the level table adds "BUG+n, Extended Rectangle, Unique Loop"; the Master list in Strategies becomes "Swordfish, XYZ-Wing, W-Wing, finned X-Wing, Remote Pair, Simple Colouring, BUG+1, BUG+n, Jellyfish, finned Swordfish, WXYZ-Wing, finned Jellyfish, Extended Rectangle, Unique Loop".
- [ ] **Step 6: Run the three checks.** All pass.
- [ ] **Step 7: Commit** `README.md` and the spike's changed files: `Strategies: 46, checked on 200,000 puzzles against the 43-strategy solver; README`.

---

**Not in this plan** (the spec's Follow-ups): Gridsage, on the owner's Linux workstation, needs a `look_for()` arm for each new strategy, "43 strategies" changed to 46 in its store listing, and its library and lesson layouts checked with a 14-row Master column, when its pin on tudoku-core is bumped.
