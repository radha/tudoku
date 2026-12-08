# Three more strategies — design

Date: 2026-12-08. Status: agreed in conversation (which strategies, from
measurements on 200,000 puzzles; one Library entry each). Builder check
done: its one real question (BUG+n's place takes steps from Master's
existing strategies) answered by measuring both places; see Calls.

## Intent

tudoku is its owner's sudoku coach (see `2026-10-23-tutor-design.md`). The
owner learns strategies from the Library and practises each one in real
games with `d` (see `2026-12-08-practice-deal-design.md`). For this round
of new strategies the owner set these rules on 2026-12-08:

- The goal is **new patterns a person can learn to spot**. Rescuing the
  puzzles dealing throws away (0.76% stall) is only a side effect.
- **Games only:** a strategy goes in only if it comes up in games, which
  now means `d` in the Library finds a game that uses it within a second
  or two. Library-only lessons are out.
- **Skip a narrower strategy if tudoku already has a broader one, unless
  the narrow one is much easier to spot** (the rule from 2026-11-26).
- Logic alone, never guessing: no forcing chains or nets, Nishio, Kraken
  fish, templates.

A throwaway spike measured the owner's shortlist, each candidate bolted on
alone at a proposed place in the order, over the 200,000 seeded puzzles of
the earlier spikes. It lives in
`docs/superpowers/spikes/2026-12-08-practice-rates/` (`src/bin/candidates.rs`,
`results/candidates-200k.txt`, `results/candidates-times.txt`; its README
says how to run it). Its detectors are a sound reference for what each
strategy should find, not code to copy. No candidate ever removed a wrong
candidate.

| Candidate | Used in a game at its level | Simulated practice deal, median | Same removals from one later tudoku step | Decision |
|---|---|---|---|---|
| UR type 6 | never | — | — | skip: never the first step (below) |
| Extended UR (2x3) | 169 (1 in 1,183) | 85 ms | 3% | **add** |
| Unique Loop | 121 (1 in 1,652) | 148 ms | 13% (mostly 3D Medusa) | **add** |
| BUG+2 and up | 276 (1 in 724) | 137 ms | 74% (mostly 3D Medusa) | **add**: BUG+1's idea, in Master, much easier to spot than 3D Medusa |
| Franken fish | 63 (1 in 3,174) | 443 ms | 23% (Grouped X-Chain) | skip |
| Franken fish, finned too | 600 (1 in 333) | 285 ms | 72% (Grouped X-Chain, X-Chain) | skip: mostly repeats chain removals, and fish of boxes and lines are hard to spot |

"Same removals" is a lower bound: the spike checked only each later
strategy's first step. The bar for "a second or two" is about 1 game in
20,000 at the strategy's level: Hidden Quad (1 in 25,000) takes 1.2 s to
practise today, Sue de Coq (1 in 67,000) 13 s.

UR type 6 turns up in 13% of solves but can never be the first step in
tudoku's order: its digit, locked in the rectangle's two rows, is an X-Wing.
If that X-Wing removes anything, X-Wing runs first; if it removes nothing,
the digit is locked in both columns too, and Hidden Rectangle (which runs
before) finds it. HoDoKu notes each type 6 comes with two Hidden Rectangles.

## Goals

- The solver, grader and tutor know three more strategies: **Extended
  Rectangle**, **Unique Loop** and **BUG+n**. 46 in all.
- Each comes with everything an existing strategy has: a step with its
  pattern drawn on the board and a reason in words, a lesson (setup, logic,
  result) beside a worked example, a gist on the library map, its level,
  and a practice deal (which follows from `Technique::ALL`).
- **One Library entry each** (the owner's choice). Extended Rectangle and
  Unique Loop each have two types; one lesson teaches the pattern once and
  gives both endings in its result, the way Simple Colouring's lesson
  covers two rules. BUG+n covers any number of extras from two up.

## Non-goals

- No other strategies: not UR type 6 or Franken fish (the table), not
  loops longer than eight cells (none in 200,000 puzzles), not the third
  and fourth types of Extended Rectangle or Unique Loop (not measured;
  SudokuWiki doesn't define Extended Rectangle type 3).
- No change to how existing strategies find or explain anything. BUG+1
  stays exactly as it is. Grades change only where a new strategy now
  comes before a Zen one (expected; see Verification).
- No forcing chains (a tutor non-goal).
- Gridsage (`/home/radha/projects/sudokututor`, on the owner's Linux
  workstation) is not changed here; see Follow-ups.

## Anti-goals (a failure even if it works)

- The tutor is wrong: a new strategy removes a candidate that is the
  answer, or claims a pattern that isn't there.
- An existing strategy's step changes: a board where any strategy before
  the new ones applies must give exactly the step it gives today.
- Dealing gets visibly slower. The README promises a few milliseconds per
  level, and the new searches run on every Master- and Zen-grade attempt
  that gets past BUG+1. The spike's plain Unique Loop search made grading
  about 60% slower overall (51 s against 31 s for 200,000 puzzles); that
  can't ship as is.
- A practice deal for a new strategy that takes more than a second or two.
- A lesson that is vague or uses a term before explaining it.

## Constraints

- **Writing rules** for lessons and gists are section 2 of
  `/home/radha/projects/sudokututor/docs/superpowers/specs/2026-11-26-clearer-lessons-design.md`
  (on the Linux workstation, not this Mac). In short: a graded path in
  `Technique::ALL` order, each lesson explaining only what is new; no
  "house" (say "row, column or box"); "fits", not "spots"; one idea per
  step in full sentences; counts in words; no digits or cell names; the
  legend's role words appear in the steps; gists at most 60 characters, a
  phrase with no digits and no full stop; ASCII punctuation. The engine
  tests in `core/src/tutor/lessons.rs` enforce part of this.
- **`Technique::ALL` order is the enum's order.** `grade_within` slices
  `ALL` by `ceiling as usize`, so new variants go in the same position in
  both. Levels never go down along `ALL` (tested).
- **Names** fit the library map's column: at most 18 characters (`COL_W`
  in `src/ui/library.rs`).
- **Steps honour the player's notes.** Every detector works from
  `Grid::cands` (the notes, or the full candidates), like the existing
  ones.
- **Uniqueness.** Extended Rectangle and Unique Loop are safe because every
  tudoku puzzle has exactly one solution, like the Unique Rectangles. Their
  cells are all empty, so they never need to know which digits were given
  (the reason Avoidable Rectangle was turned down on 2026-11-26).
- `Grade::used` is a `u64` bit set with a compile-time check that
  `Technique::ALL.len() <= 64`; 46 fits.

## Approaches considered

- **A. Three new detectors beside their relatives (picked; the builder's
  call, stated to the owner).** Extended Rectangle and Unique Loop next to
  the Unique Rectangles and Hidden Rectangle in
  `core/src/logic/uniqueness.rs`, BUG+n next to BUG+1, each a new
  `Technique`, wired in like the four strategies of 2026-11-26.
- **B. Fold BUG+1 into one BUG+n.** Changes a strategy the owner already
  has (an anti-goal) and drops the easy lesson BUG+n builds on.
- **C. One search for Unique Rectangles and Unique Loops**, a rectangle
  being a four-cell loop. Reroutes Unique Rectangles 1 to 4 through new
  code, so their steps could change (an anti-goal); nothing to gain.
- **One entry per type** (Extended UR 1 and 2, Unique Loop 1 and 2, like
  Unique Rectangle 1 to 4) was put to the owner, who chose one entry each:
  type 2 differs from type 1 only in its last step, while the Unique
  Rectangle types differ in their logic.

## What the owner decided

- Add Extended Rectangle (the spike's "Extended UR (2x3)"), Unique Loop
  and BUG+n; skip UR type 6 and Franken fish.
- One Library entry each.

## Calls made in writing this up

- **Approach A** (above).
- **Names:** "Extended Rectangle" (18 characters, beside "Unique Rectangle
  1" and "Hidden Rectangle"), "Unique Loop", "BUG+n" (beside "BUG+1").
- **Placement** (the table below): where the spike measured them, so its
  numbers hold. Master grows from 11 strategies to 14; level blurbs stay
  as they are.
  - Extended Rectangle and Unique Loop at the end of Master take no steps
    from Master's existing strategies.
  - BUG+n right after BUG+1, next to the lesson it builds on (proposed with
    the measurement plan). There it does take steps from the strategies
    after it, so the spike measured both places
    (`results/candidates-bugn-200k.txt`). After BUG+1: used in 276 Master
    games, and WXYZ-Wing is used at Master in 61 fewer games (6,237 to
    6,176, 1%); Jellyfish, Finned Swordfish and Finned Jellyfish lose
    none, so their practice deals don't change. At the end of Master: used
    in only 131 Master games (the ones it lifts from Zen), taking nothing.
    Twice the practice for a 1% dent in WXYZ-Wing's games is the better
    trade.
- **Writing rules from the summary below.** Section 2 of the clearer-lessons
  spec isn't on this Mac; the builder writes to the summary and to the
  existing lessons (which follow it), and the owner checks the three
  lessons against section 2.
- **Loops of six or eight cells.** Ten never turned up.
- **Two types each** for Extended Rectangle and Unique Loop, as measured.
- **BUG+n's result is the general rule** ("anything every extra rules
  out"), with one choice of extras per step.

## The design

### Placement

| Strategy | Level | Goes right after | Why there |
|---|---|---|---|
| BUG+n | Master | BUG+1 | the same idea with more extras; tried only when BUG+1 finds nothing |
| Extended Rectangle | Master | Finned Jellyfish | the end of Master, as measured |
| Unique Loop | Master | Extended Rectangle | the end of Master, as measured; a loop is harder to see than a block of six cells |

Master becomes: Swordfish, XYZ-Wing, W-Wing, Finned X-Wing, Remote Pair,
Simple Colouring, BUG+1, BUG+n, Jellyfish, Finned Swordfish, WXYZ-Wing,
Finned Jellyfish, Extended Rectangle, Unique Loop.

### 1. Extended Rectangle

The Unique Rectangle's deadly pattern on six cells and three digits
(SudokuWiki's "extended unique rectangle", 2x3).

- **The cells:** six empty cells in two rows of the same band (the same
  three boxes side by side), in three columns that lie in three different
  boxes. Each box holds two of the cells, one above the other. Or the same
  turned round: two columns of one stack, three rows in three different
  boxes.
- **Why it works:** if the six held only three digits, each of the two rows
  would hold all three once in those cells. Swapping the two rows' digits
  in the six cells would keep every row, column and box holding the same
  digits: a second solution.
- **Type 1:** five of the cells fit only three digits between them; the
  sixth fits at least one of those three and something else. The sixth
  can't be any of the three: remove them from it.
- **Type 2:** the six cells fit four digits between them, and one of them,
  the extra digit, fits in two or more of the cells. Without it the six
  would fit only three digits, so one of the cells where it fits must be
  it. Remove it from every other cell that sees all of those cells.

### 2. Unique Loop

The deadly pattern of the Unique Rectangle, on a longer path.

- **The cells:** six or eight empty cells that all fit the same two
  digits, such that every row, column and box holding one of them holds
  exactly two, and they can be visited in a closed loop, each step going
  to a cell in the same row, column or box. (Four such cells are a Unique
  Rectangle, which runs earlier.) The second-solution argument needs only
  the "exactly two" rule; the closed loop is what the lesson teaches and
  the board draws. The spike's search found cells joined in a path but
  didn't check that it closes; the count check in Verification covers any
  difference.
- **Why it works:** if every loop cell held one of the two digits, each
  row, column and box holding loop cells would hold one of each. Swapping
  the two digits in every loop cell would keep that so: a second solution.
- **Type 1:** exactly one loop cell fits more than the two digits. It
  can't be either of them: remove both from it.
- **Type 2:** two or more loop cells fit more than the two digits, each
  exactly one more, and it is the same digit, the extra digit. One of
  those cells must be it: remove it from every other cell that sees all of
  them.
- As measured: type 1 on six cells in 146 puzzles, on eight in 14; type 2
  on six cells in 101, on eight in 1.

### 3. BUG+n

BUG+1 with more than one extra digit.

- **The board:** every empty cell fits two digits except a few (as built:
  up to four cells) that fit three or more.
- **The extras:** take digits out of those cells, one from a three-digit
  cell, two from a four-digit cell and so on, so that what's left is a BUG:
  every empty cell fits two digits, and every digit fits exactly twice in
  each row, column and box where it isn't yet placed. The digits taken out
  are the extras; there are two or more (one would be BUG+1, which runs
  first). As measured: two extras in 280 puzzles, three in 190, four in 43,
  five in 6.
- **Why it works:** if none of the extras were true, the board would be a
  BUG, which has no solution or more than one (BUG+1's lesson). So at
  least one extra is true.
- **Result:** any candidate that every extra rules out is false. An extra
  rules out the other digits of its own cell, and its own digit in every
  cell it sees. The common cases: all the extras in one cell remove that
  cell's other digits; extras that are all the same digit remove that
  digit from every cell that sees all of them.
- When the extras can be chosen more than one way, each way is sound; a
  step uses one of them and shows its removals.

### 4. Wiring each strategy in

For each of the three: the `Technique` variant and its place in `ALL`, its
`name()` (and `from_name`), its arm in `Grid::find`, `level_of` in
`core/src/deal.rs`, a `lesson()` and a `gist()` in
`core/src/tutor/lessons.rs`, a worked example in
`core/src/tutor/examples.txt` found with `tudoku --find-examples` (each
turns up in about one Master game in 700 to 1,700, so `--puzzles` will
need to go well above the default 3,000), and the README's level table,
strategy list and count ("43" becomes "46").

Lessons build on the graded path: Extended Rectangle and Unique Loop take
the Unique Rectangle's second-solution argument as read and explain only
their own cells; BUG+n takes the BUG and its argument from BUG+1's lesson.
Each result gives both endings (types 1 and 2, or BUG+n's common cases)
so the worked example, which shows one, is never the whole story.

Tests that pin counts or ends move with them: the map's per-level counts
(`[3, 6, 13, 11, 10]` in `src/ui/library.rs`, now `[3, 6, 13, 14, 10]`),
`MAP_H` (23 to 24 for a 14-row Master column), the `turn` and `map_move`
cases in `core/src/library.rs`, the technique lists in
`core/src/logic/mod.rs` and `core/src/deal.rs` tests, and
`deal_is_unchanged_for_a_seed` in `core/src/deal.rs` if the seeded deals
change (they may: a puzzle that used to need a Zen step may now grade as
Master; update `DEALT` and say why in the commit). The random-notes
soundness test in `core/src/logic/mod.rs` exempts BUG+1 from "every
detector fires" because random notes never leave a near-BUG; BUG+n needs
the same exemption, and Extended Rectangle and Unique Loop may need it too
if that test's sample is too small for them.

### 5. Verification

- **Soundness, per strategy:** unit tests on staged boards
  (`Grid::staged`), in the existing detectors' style: Extended Rectangle
  type 1 in both orientations and type 2; Unique Loop type 1 on six and on
  eight cells and type 2; BUG+n with the extras in one cell, with the
  extras all one digit in several cells, and a mixed case. And patterns
  that must not fire: four loop cells (a rectangle), a row with three loop
  cells, six cells in two rows of different bands, a near-BUG where a
  digit fits three times in a row the extras don't touch.
- **Soundness, in bulk (run once, not a permanent test):** grade the
  spike's 200,000 seeded puzzles with tudoku's own solver and check every
  removal the three strategies make against the known solution; zero
  allowed. (A `built` mode in the spike, as the 2026-11-26 spike has.)
- **No change to earlier steps (run once):** on the same puzzles, every
  step before the first new-strategy step is identical before and after,
  and puzzles that never use a new strategy keep their grades.
- **Expected effect (run once):** the spike, each strategy alone, used at
  Master: BUG+n 276 puzzles, Extended Rectangle 169, Unique Loop 121; Zen
  to Master: 131, 168, 121. Built together they share puzzles, and the
  built solver shows the pattern its search meets first, so counts won't
  match exactly. BUG+n comes first and should be within 10% of the spike;
  Extended Rectangle and Unique Loop may come in lower because earlier new
  strategies take some of their puzzles, but more than 25% below the
  spike (or anything above it by more than 10%) means a detector finds
  something different and needs explaining before going on.
- **Master's existing strategies (run once, with the expected-effect
  run):** games that use each existing Master strategy at Master, before
  and after. WXYZ-Wing may drop by about 61 (BUG+n takes those steps);
  Jellyfish, Finned Swordfish and Finned Jellyfish must not drop, and
  every other change should be a gain from games lifted out of Zen.
- **Dealing time:** the p95 of `deal` per level before and after (300
  deals per level, release, as measured on 2026-10-25). The README's "a
  few milliseconds" must stay true, and no level may be more than 25%
  slower. If Unique Loop's search is the cause, prune it (for example,
  skip digit pairs that too few cells fit exactly, given that types 1 and
  2 need most loop cells to fit only the two digits) and check its count
  still matches the spike.
- **Practice deals:** re-run the spike's `practice_times` with the built
  strategies; each new one must have a median of 1 s or less (the spike
  simulated 85 ms, 148 ms and 137 ms).
- The lesson and map tests at the minimum terminal size pass, including
  `the_map_shows_every_technique_by_level_at_the_minimum_size` with a
  14-row Master column, and `every_lesson_offers_practise_at_the_minimum_size`
  for the new lessons.

## Follow-ups (not in this work)

- **Gridsage, when its pin on tudoku-core is bumped:** `look_for()` in
  `sudokututor/src/ui/tutor.rs` needs an arm for each new strategy; its
  store listing's "43 strategies" becomes 46; check its library and lesson
  layouts with a 14-row Master column.

## Left to the builder

- How each detector is structured and pruned, and which pattern a step
  shows when several are on the board (the first found, or the smallest).
- For Extended Rectangle type 2, which digit is the extra when more than
  one would do (suggestion: the one that fits the fewest of the six cells).
- How each step reads in words and is drawn: which cells get chips, role
  labels (at most 17 characters, used in the lesson's steps), house tints.
- The lessons' and gists' wording, within the writing rules. "Loop" is
  first used, and must be explained, in Unique Loop's lesson.
- The worked example picked for each strategy.
- Moving the spike's removal checks into a permanent test, or not.
