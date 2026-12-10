# Full code review, 2026-12-09: findings

A review of every Rust file in `src/`, `core/src/` and `tests/` at commit
`5b09c58` (v0.3.0), asked for as "the cleanest, performant, lean code".
Three plans implement it, one per kind of finding:

- `docs/superpowers/plans/2026-12-10-review-bug-fixes.md` (B findings)
- `docs/superpowers/plans/2026-12-10-review-solver-speed.md` (P findings)
- `docs/superpowers/plans/2026-12-10-review-lean.md` (L findings)

Line numbers are as of `5b09c58`. Later plans run after earlier ones have
moved lines, so find code by the function named, not the number.

## How it was done

Seven reviewers: one on the last commit, six on the whole tree split by
area. Each had to trace a finding through its callers before reporting.
Evidence is one of:

- **test** — reproduced in a scratch copy of the repo or a scratch crate;
- **read** — confirmed by reading callers and callees;
- **checked** — the main session also read the code and agrees.

Baseline at `5b09c58`: `cargo test --workspace` passes (144 + 1 + 212),
default clippy on all targets and features is clean, `cargo fmt --check`
passes, the release binary is 1.48 MB.

Soundness: every finder was run at every solver state of dealt puzzles
against the brute-force solution (about 22.8 million steps for the 29
simpler finders over 24,000 puzzles; 3,000 puzzles plus noisy notes for
chains, colouring and uniqueness). No wrong removal or placement, no panic.

## B: bugs

| Id | Where | What | Evidence |
|---|---|---|---|
| B1 | `core/src/store.rs:221` `load_game` | A save that exists but can't be read (EACCES, EIO) becomes "no save" via `.ok()?` and is not set aside. The title shows no Continue, nothing asks, and the next new game renames over it. `load_stats` refuses exactly this. | test, checked |
| B2 | `src/app.rs:764` `report` | `storage_failing` is set even when `self.game` is `None`, so nothing is shown. Start a new game over a saved one with a read-only data directory: `give_up` fails on the title screen, the flag latches, and every later failed save is silent. | test, checked |
| B3 | `src/ui/tutor.rs:292` `draw_pane`, `core/src/tutor/words.rs:51` | In Show me, the reason gets only the rows the effect lines leave. 19 effect lines leave none, with no "…"; from 20 the effect list itself is cut. 2,236 of 18,458 3D Medusa steps (12%) lost the reason. Separately the reason is cut with "…" for 1,308 of 2,523 AIC with ALS steps (52%), 15% of Unique Rectangle 3 and 11% of Simple Colouring; the pane does not scroll. | test (two reviewers) |
| B4 | `core/src/logic/chains.rs:830-838`, `:230-235` | AIC with ALS introduces a set the chain does not use. A node shared by two sets keeps only the first in `Extra.als`; `chain_step` names that set even when `inside()` says the link runs through another. 69 of 290 steps on 300 puzzles. Removals are sound; the text and `pattern.cells` are wrong. | test |
| B5 | `core/src/tutor/lessons.rs:481` (BUG+n result step 5) | "Remove Y from the first cell, and … X from the second cell. Each cell keeps its own extra digit and loses the other cell's." Half the time only one cell has the other's digit to lose (37 of 74 two-extra steps in 120,000 puzzles). | test |
| B5b | `core/src/tutor/lessons.rs:470` (BUG+n setup step 7) | The way to pin extra digits covers only a wide cell alone in a row, column or box. A wide cell that shares all three with other wide cells is left at "the counts can leave a choice" (112 of 337 BUG+n steps). | test |
| B5c | `core/src/tutor/lessons.rs:468` (BUG+n setup step 5) | The step wraps to 23 rows of a 25-row (library) or 26-row (tutor) window; PgUp, PgDn, Home, End only reach offsets that split it. Step 14 splits the same way. | test |
| B6 | `src/main.rs:118-123` `stop_on_signals` | A second SIGTERM/SIGINT/SIGHUP inside the shutdown window (up to one poll timeout, about a second) hits `register_conditional_shutdown`: exit status 1, raw mode and alternate screen left on, final save skipped. Two SIGTERMs 50 ms apart reproduce it. | test, checked |
| B7 | `core/src/logic/mod.rs:72`, `:821` | `Technique::ALL` is hand-written; `technique_list_is_complete` checks only listed entries and that the last is `AicWithAls`. A variant appended to the enum but not to `ALL` passes all 357 tests while never tried by the solver, absent from the library and without an example. | test, checked |
| B8 | `core/src/game.rs:555` `restore`, `core/src/sudoku.rs:124` | `Solver::new` never checks that givens obey the rules, so `is_unique` and `solve_one` answer for boards with duplicate givens, and `restore` accepts a hand-edited save with two 3s in a row. No panic follows. | test |
| B9 | `src/app.rs:868-875` `play` | After an edit, `drop_stale_tutor()` runs the solver on the player's notes before `self.save()`. A solver panic there loses the edit, though `src/main.rs:135` relies on every edit being saved. No such panic is known. | read, checked |
| B10 | `src/main.rs:288`, `:145` | `thread::spawn` panics on the main thread if the OS can't create a thread (RLIMIT_NPROC, cgroup pids.max). The practice search already uses `thread::Builder` and a fallback. | read |
| B11 | `core/src/store.rs:131-135` `into_stats` | Any stats file with `version >= 1` is read with today's names and rewritten as version 1. Latent until `STATS_VERSION` goes to 2, when an older binary would mangle a newer file. A newer game save is set aside; newer stats are not. | read |
| B12 | `src/ui/library.rs:155-165`, `MAP_W` at `:27` | The map's last column (Zen) has an 18-column highlight bar; the other four have 19. The popup's inside is 99 columns; a full last bar needs 100. | test |
| B13 | `src/main.rs:512`, `README.md:187` | Both name `src/tutor/examples.txt`; the file is `core/src/tutor/examples.txt`. | read |
| B14 | `core/src/tutor/rules.rs:43-54` `apply` | The `Stuck` arm returns true even when nothing was placed (paused game, no empty cell), against its doc. Not reachable from this binary: `src/app.rs:984` guards first. | test, checked |
| B15 | `core/src/tutor/words.rs:48` | `NotDigit` cells are listed in the detector's order, not board order: "Not 2: r2c8, r3c1, r9c3, r8c7, …" for Simple Colouring. | test |
| B16 | `core/src/tutor/examples.rs:29-70` | No test checks that every `examples.txt` line is used: a misspelt name or a second line for a technique is silently dead. The file is clean today. | read |
| B17 | `tests/hangup.rs:66` | The test accepts any exit, including a crash or the status-1 hard exit of B6. | read |

### Not planned: the owner's call or unproven

- **Streak survives restart-then-new-game** (`core/src/game.rs:393`).
  `has_progress` looks only at the board and undo stacks; `restart()` empties
  them, so a new game afterwards asks nothing and `stats.abandon` is never
  called. Whether that should cost the streak is a rules decision.
  Decided 2026-12-10: it does. A restart keeps the game begun
  (`Game::begun`, saved as `restarted`), so a new game asks first and
  ends the streak.
- **Timer ran while paused** (report of 2026-10-31). No path found: 160,000
  random events never advanced the clock while `paused` was set. Hypothesis,
  unproven: any left click anywhere resumes a paused game
  (`src/ui.rs:948`, `src/app.rs:810`), and losing focus puts up the same
  Paused box. Logging the cause of each pause and resume would settle it.
- **No fsync on `save_game`** (`core/src/store.rs:232`). On a filesystem
  that doesn't order data before a rename-over, a power cut could leave an
  empty `game.json`. btrfs is believed fine; APFS is unchecked.
- **Grouped X-Chain can miss a chain** (`core/src/logic/chains.rs:470-546`).
  26 of 364 states, all where a plain X-Chain exists, so grading never
  sees it. Decision: soften the "shortest chain" comment (L plan) rather
  than add search state.
- **At exactly 40 rows** the footer key hints are not drawn; the spare row
  goes to the divider (`src/ui.rs:174-182`). Intent unknown.
- **Wide-character messages** would be cut without "…" by `fit`
  (`src/ui.rs:439`). Every message today is single-width.
- **macOS `wait_for_hangup`** reads correctly but was not run on a Mac.

## P: performance

Grading (running the finders over a dug puzzle) is 36-50% of a practice
attempt; generation (`full_solution` + `dig`, about 139 µs) and rarity are
the rest. Per-puzzle grading: 78 µs at the Hard ceiling, 140 µs at Master,
about 530 µs at the full ceiling. All figures: release, fat LTO,
x86-64-v2, one thread.

| Id | Where | What | Measured |
|---|---|---|---|
| P1 | `core/src/logic/single_digit.rs:65-146` `chained_pairs` | Skyscraper, Kite and Crane collect conjugate pairs of all 27 houses and try every ordered pair in 4 orientations before `join` rejects on house kind. `spots` scans 81 cells per digit first; `join` allocates before the `seeing == 0` test. 25% of Hard grading, 20% of Master. | 12.8 → 4.7, 6.5 → 2.2, 8.5 → 3.7 µs/call |
| P2 | `core/src/logic/uniqueness.rs:36-43` `rectangle` | Sorts the four box numbers for all 1,296 rectangles before the cheap common-digits test that rejects nearly all. Five passes per stuck state: 15% of finder time. The `values` test is redundant (a filled cell has no candidates). | 11.4 → 2.4 µs/call |
| P3 | `core/src/logic/fish.rs:93-121` `finned_fish` | For every (base set, cover), fin cells are walked twice and removals built, though almost every cover fails. 10% of Master grading. | 12.0 → 7.1, 18.4 → 9.9, 23.4 → 11.8 µs/call |
| P4 | `core/src/logic/basic.rs:60-84` `hidden_single` | Nine `positions` passes per house. Reached about 17 times per puzzle. | 346 → 87 ns/call |
| P5 | `core/src/logic/single_digit.rs:152-252` `empty_rectangle` | A `Vec` of box spots per (digit, box), three `iter().all` passes per cross, `conjugates` recomputed in the innermost loop, two `format!`s outside `why`. | 7.5 → 3.9 µs/call |
| P6 | `core/src/logic/wings.rs:206-295` `wxyz` | `holders`/`locked` recomputed for three digits inside the loop over z; `zcells` allocated and 20 peers walked per z. 5.8% of Master grading. | 25.5 → 15.7 µs/call |
| P7 | `core/src/logic/chains.rs:345-398` `link_all` | The link table costs more than the search: a SipHash `HashMap` lookup per node per house, a scan of all extras per node, about a thousand small `Vec`s. Grouped X-Chain is 12.3% of finder time. | Grouped X-Chain 84 → 49, AIC with ALS 805 → 715 µs/call |
| P8 | `core/src/logic/colouring.rs:179-189` `trap` | Scans 81 cells with nested `any(sees)`; masks do the same. | 9.4 → 7.5 µs/call |
| P9 | `core/src/deal.rs:172` `try_practice` | Built in `7ad6ee7`, removed in `1e7835e`: see "Tried and rejected". In solve order a hidden quad can only fire in a house with all 9 cells empty (otherwise the other cells form a naked subset tried first), and a Jellyfish needs a digit with 8 or more unplaced lines. Only 38% of minimal puzzles have a house with no givens, so a practice search for hidden quad could skip grading the rest. | 178.5 → 151.0 µs/attempt (-15%, bar -20%): rejected |

Combined, prototyped in scratch copies with all 212 engine tests passing
and identical grades on 30,000 puzzles: P1, P3-P6 took grading from 77.9
to 60.6 µs/puzzle at Hard (-22%) and 140.2 to 104.7 at Master (-25%). P2
and P7 took all-technique grading from 3.655 s to 3.07 s over 5,000
puzzles (-16%). The two runs have different baselines; do not add them.

The prototypes were kept as reference diffs, with instrumentation still in
them, in `docs/superpowers/spikes/2026-12-09-review-prototypes/` (removed in e2cda83; see 22b1257 for the diffs).

### Tried and rejected, so nobody repeats them

- A per-digit cell bitboard kept in `Grid`: helped hidden single, fish and
  conjugates by about 15%, nothing else; P4 gets the hidden-single win
  with no new state.
- Enumerating k-subsets directly: fish faster, naked subsets slower.
- Per-house digit positions in one pass for `locked` and `hidden_subset`:
  no measurable change.
- Pruning hidden subsets and fish by empty-cell count inside the finders:
  3 µs per puzzle, breaks five tests, makes `find(t)` differ from the
  in-order result.
- Settling the shared state once in `dig`: 14% slower. A rolling house
  scan: 3%, within noise.
- A short first pass before the full chain search: slower. The AIC search
  itself has no cheap cut.
- P9, a practice search that skips grading when the givens rule the
  technique out (built in `7ad6ee7`, removed in `1e7835e`). The hidden quad
  test (some house has no givens) never turned away a puzzle that used a
  hidden quad (200,000 seeded puzzles, 34 users) and rejected 62% of dug
  puzzles. But per attempt it saved only 15% at the level ceiling
  (178.5 → 151.0 µs), against a bar of 20%; its 48% saving after the search
  widens to every level didn't change that. The median time to deal a hidden
  quad practice moved from 0.369 to 0.355 s (100 runs); the 0.471 → 0.26 s in
  `7ad6ee7`'s message mixes in eight finder speed-ups. The Jellyfish test
  (some digit given at most once) rejected 24.9% against a bar of 25%, and
  the hidden triple test (a house with at most 2 givens) rejected none, so
  neither was kept.

### Not worth doing

- Drawing: a frame costs 105-131 µs and is drawn only on input or once a
  second. `consult` worst case 3.6 ms. `save_game` 24 µs.
- Extended Rectangle builds its 486 shapes twice per call: at most 1% of
  finder time.
- Sharing one ALS enumeration between ALS-XZ, ALS-XY-Wing, Death Blossom
  and AIC with ALS: 2% of full-ceiling grading.
- Sue de Coq, hidden quad and Jellyfish practice deals are slow because
  the patterns are rare (hidden quad about 1 in 24,000 puzzles), not
  because the finders are slow.

## L: leanness

### Dead code

| Id | Where | What |
|---|---|---|
| L1 | `core/src/game.rs:500-517`, `:45`, `:940-968`; `core/src/sudoku.rs:494` | `Game::snapshot()`, `Serialize` on `SavedGame` and `format_board` are called only by tests; production saves through `saved_ref()`. A 30-line test exists only to keep the two serializers in step. |
| L2 | `core/src/store.rs:53-63`, `:137` | `LevelStats::merge` never merges: its one caller folds into an empty `Stats` through one-to-one name maps. |
| L3 | `src/main.rs:256-263` | `retry_interrupted` is dead: crossterm 0.29 retries EINTR itself (`source/unix/mio.rs:80`, `:111`). |
| L4 | `src/main.rs:151-158` | The sleeping fallback in `exit_if_terminal_vanishes` is unreachable on Linux and useless on macOS, where `isatty()` stays true after a hang-up. |
| L5 | `src/main.rs:293` | `term.clear()?` after a panicked deal thread is redundant: the hook sets `SCREEN_SPOILED` and lines 322-325 clear in the same pass. |
| L6 | `src/ui/tutor.rs:883` | The first `put(buf, &chips)` is overwritten by the second at `:919`. Identical output on 1,221 screens without it. |
| L7 | `src/ui.rs:1204-1211`, `src/ui/tutor.rs:208`, `:272-274` | `draw_pane` can never run at the Explain stage: `ask_tutor` enters Explain only when `rules::has_example` holds, and then `draw_explain` draws. Only the paused arm is live. |
| L8 | `core/src/deal.rs:166-168`, `:399-410` | Inside `try_practice` the level test in `suits` can never decide: `suits(t, &grade, wide)` equals `grade.uses(t)`. |
| L9 | `core/src/sudoku.rs:44`, `:241`; `core/src/deal.rs:161`, `:166`; `core/src/logic/mod.rs:258`, `:460` | `PEERS`, `count_solutions`, `WIDEN_AFTER`, `suits`, `house_name`, `is_solved` are `pub` but used only in their own file or module, which hides dead code from rustc. |
| L10 | `core/src/logic/uniqueness.rs:185`, `:263-266` | `extra_a == 0 \|\| extra_b == 0` can never be true; type 4 searches all 27 houses for a house the two roof cells share. |

### Written twice

| Id | Where | What |
|---|---|---|
| L11 | `core/src/deal.rs:137-148`, `:172-187` | `try_deal` and `try_practice` are the same four steps with a different ceiling and predicate. |
| L12 | `core/src/sudoku.rs:418-423`, `:469-474`, `:341`; `:198-236` | The closure in `propagate::solvable` and in `only_digit_fits` are the same chain, and the `run` in both is redundant (identical puzzles on 15,000 digs without it). `Solver::solve` and `Solver::fill_random` differ only in the shuffle. |
| L13 | `src/ui.rs:257` `draw_board`, `src/ui/tutor.rs:695` `draw_focus_board`, `src/ui.rs:1189` | Row labels, the 37×73 grid-line loop, column labels, pencil-mark slot arithmetic and the 81 Select hits each exist twice. Already drifting: in Show me the selected cell's row and column labels are not lit (owner, 2026-12-10: light them, as the board does; done). |
| L14 | `src/ui/tutor.rs:423-469` `steps_view`; `src/app.rs:545-553`, `:562`, `:584`; `src/ui.rs:1323` | The lesson layout is built by the UI on every lesson frame and again by the app on every scroll, and both must pick the same key-row count (`EXPLAIN_KEY_ROWS`, `LIBRARY_KEY_ROWS`). 265 allocations per build. |
| L15 | `core/src/tutor/examples.rs:29`, `core/src/tutor/rules.rs:16`; `src/app.rs:592-601`; `src/ui.rs:1159`; `src/ui/library.rs:52`; `src/main.rs:447` | `example(t)` re-parses on every call and tells callers to cache, so the cache and its sync protocol live in the app (`App.example`, `sync_example`). `has_example` runs the whole thing for a bool. |
| L16 | `src/app.rs:249-273`, `:369-372`, `:424-449` | The six lesson bindings are written twice; the arrow-or-hjkl pairing on 18 lines across five tables; `Char('?') \| F(1) => OpenHelp` five times. |
| L17 | `src/main.rs:387-388`, `:418-475`; `src/ui.rs:489`, `:1152-1162`; `src/app.rs:780-783` | `MESSAGE_TTL` repeats the literal 4 s in `ui.rs`; `running()` repeats the test in `app.rs` and `game.rs:200`; "fits" is spelled at `ui.rs:134`, `:1343` and `main.rs:331`. |
| L18 | `core/src/tutor/mod.rs:34`; `src/ui/tutor.rs:667-676` | `read` computes candidates and then `Grid::with_candidates` does it again; `focus_cands` in the UI re-implements the rule, with a test to keep the copies equal. |
| L19 | `core/src/logic/uniqueness.rs:376-384`; `:115`, `:154`, `:220`, `:273` | `bug_plus_one` re-implements `leaves_a_bug` (`:898`); four sites repeat a closure `rectangle_pattern` already has (`:89`). |
| L20 | `core/src/logic/colouring.rs:241-256`; `:60-90`, `:262-292`; `core/src/logic/chains.rs:637-662`, `:678-684` | `strong_partners` duplicates `Graph::strong`; the two-colouring loop is written three times; the Remote Pair target scan is the nested `any(sees)` of P8. |
| L21 | `src/ui/tutor.rs:125-181`, `:235-314`, `:810-859`; `src/ui.rs:457`, `:512`, `:720-771`, `:851-870`; `src/ui/library.rs:80` | Ten six-line `Key` literals with `back: None`; four near-identical `chips.push(Chip {..})` blocks; the badge style seven times; three identical six-row note popups. |
| L22 | tests | Duplicated tests and helpers: `lessons.rs:982` is a subset of `examples.rs:195`; `examples.rs:207` repeats `:214`; `app.rs:2105` and `:2525` are one helper; `tutor.rs:1921` repeats the 46-technique walk of the minimum-size test (5.3 s and 4.4 s of a 7.1 s suite); `panel_text`/`panel_rows`, `selects`/`cell_hits`, `slot_at` inline three times. `tutor.rs:1030` asserts something `wrap` guarantees. |

### Stored but derivable, or the wrong shape

| Id | Where | What |
|---|---|---|
| L23 | `src/app.rs:219-221` and four sync sites | `App.practising` always equals "the top overlay is `Searching(t)`" (40 seeds × 4,000 random events). |
| L24 | `src/app.rs:191-208`, `:315-333` | `MenuRows` is a hand-rolled stack array with `Deref` for a list that is one fixed sequence with or without its first element. |
| L25 | `core/src/logic/chains.rs:45-60` | The six-bool `Rules`: `in_cell` equals `conjugates && bivalue`, `bivalue_only` equals `bivalue && !conjugates`. The five rule sets are two three-way choices. |
| L26 | `core/src/logic/sets.rs:19`, `:43` | `Als.cells: Vec<usize>` duplicates `Als.set` (cells are chosen in ascending order): one allocation per set, and it keeps the struct from being plain data. |
| L27 | `core/src/library.rs:32`, `:46`, `:51-53` | `place` and `map_move` search `Technique::ALL` linearly with an unreachable `unwrap_or(0)`; a technique's discriminant is its index. |
| L28 | `core/src/logic/basic.rs:119-181` `locked` | `shared: [usize; 2]` and `count` allow two target houses; there is at most one. The `spots` array and `same(fn)` closure redo what the position mask says. |
| L29 | `src/ui.rs:133-138` `wheel_at` | The wheel's target is re-derived from a saved rect, so every notch over the side panel sends `ScrollLesson` and costs a full redraw even with no lesson showing. |
| L30 | `src/app.rs` | 60% of the file (lines 1093-2698) is tests. |

### Comments that no longer match

| Id | Where | What |
|---|---|---|
| L31 | `core/src/logic/mod.rs:414-416` | Says detectors "skip building the rest" with `explain` off, but about ten sites build marks, links and strings eagerly (`fish.rs:126`, `single_digit.rs:117`, `:194`, `:218`, `wings.rs:170`, `:282`, `:310`, `sets.rs:237`, `:326`, `:420`, `:445`, `:514`, `:536`). |
| L32 | `core/src/store.rs:20`; `core/src/sudoku.rs:293-295`; `core/src/logic/chains.rs` `shortest` doc; `src/ui.rs:247-250`, `:1143-1147`; `src/ui/tutor.rs:1-4`, `:649-650` | "Five-level build" (today's also has five); "queued at most twice" (once, so the array can be `[u8; CELLS]`); "the shortest chain" (see B list); RULE "sliced"; the tutor file and `FocusView` described as only the player's board. |

### Build

| Id | Where | What |
|---|---|---|
| L33 | `Cargo.toml` | `signal-hook` is compiled twice: 0.4.6 directly, 0.3.18 through crossterm. Both calls in `src/main.rs` exist in 0.3. |
| L34 | stricter lints | `core/src/logic/mod.rs:587` unused `self`; `core/src/deal.rs:76` and `src/app.rs:935` match arms with identical bodies; `src/ui/tutor.rs:984` unnecessary `!=`; `core/src/tutor/examples.rs:78` booleans that simplify. |

### Leave alone

- The 711-line `lesson` match (`core/src/tutor/lessons.rs:49`): the
  exhaustive match makes a missing lesson a compile error and costs 2.2 ns
  a call. A static table loses name-keyed checking; a data file adds a
  parser and a runtime failure mode.
- `dig` and the `propagate` design; the const peer and house tables.
- The chain search structure, the `Path` pruning in Unique Loop, the BUG+n
  enumeration, `subsets`, `eliminating`.
- The stateless solver that restarts from the easiest technique each step.
- `chain_steps_are_unchanged` and its digest; the soundness walks; the
  exhaustive `subsets` and `fin_covers` checks.
- The hand-rolled `centered_rect`; event-driven redraws; hits rebuilt with
  every frame.
- The hang-up watcher: crossterm's `use-dev-tty` source spins a core
  forever when no SIGHUP arrives.
- `App`'s four bools (`new_best`, `focused`, `fits`, `storage_failing`):
  independent facts, every combination meaningful.
- `src/main.rs:466`: `into` comes from `subsec_nanos()`, so the `Duration`
  subtraction cannot underflow.
- The two spike crates under `docs/superpowers/spikes/`: the record of how
  rates and timings were measured; keeping or dropping them is the
  owner's call. Dropped at the owner's call on 2026-12-10, after the lean
  pass; they are in git history before that commit.
