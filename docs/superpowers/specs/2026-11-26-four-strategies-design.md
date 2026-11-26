# Four more strategies — design

Date: 2026-11-26. Status: agreed in conversation (which strategies, from
measurements on 200,000 puzzles; how to build Grouped X-Chain picked from
two approaches). Builder check done; its one question for the owner (which
strong links an ALS node may make) answered: inside the ALS and through a
row, column or box.

## Intent

tudoku is its owner's sudoku coach (see `2026-10-23-tutor-design.md`). The
owner learns from Sudoku Coach and wanted to know how complete tudoku's 39
strategies are. A throwaway spike measured it:

- tudoku's generator digs puzzles to minimal and grades them with the 39
  strategies. 98.1% solve; 1.9% (3,735 of 200,000) stall, early (median 47
  cells still empty), and dealing throws them away.
- AIC was the hardest step in 9.9% of all puzzles, the second most common
  after Hidden Single: a sign it stands in for strategies tudoku lacks, so
  the tutor teaches a generic chain where a person would see something
  simpler.

The owner's rule for what to add: **if tudoku already has a superset, don't
add the narrower strategy, unless the narrow case is a lot easier for a
person to spot.** Measured candidates, each bolted on alone (counts of
puzzles out of 200,000; every elimination checked against the solution,
zero wrong):

| Candidate | Fires in | Stalled unlocked | Decision |
|---|---|---|---|
| Grouped X-Chain | 3,005 | 156 | add |
| 3D Medusa (trap + wrap) | 19,983 | 28 | add (takes over many XY-Chain/AIC steps: a colouring flood fill the owner already knows from Simple Colouring) |
| Hidden Rectangle | 17,930 | 65 | add (no superset in tudoku; ~890 puzzles move to an easier level, mostly to Hard) |
| AIC through an ALS | — | 1,999 of the 3,484 still stalled after the three above (57%) | add |
| Unique Rectangle type 5 | 36 | 0 | not added: the diagonal case can never eliminate anything |
| Avoidable Rectangle | 214 | 0 | not added: rare, and needs the tutor to know which digits were given |
| 5/6/7-cell Y-Wings | 22,639 | 52 | not added: tudoku's ALS-XZ finds 82% of their eliminations, and Sudoku Coach itself says even 4-cell ones are "very tough to spot" |
| Hidden Single boxes before lines | — | — | not added: "no need to make easy things easier" |

Other generalisations measured on the puzzles still stalled after the
first three adds: grouped AIC 23% (26% uncapped), bigger ALS-XZ 6%, AIC
with no length cap 3%, Medusa's "cell emptied by colour" rule 0.1%.
Forcing chains would unlock all of them but are a tutor non-goal.

The spike is kept in `docs/superpowers/spikes/2026-11-26-strategy-coverage/`
(a standalone crate, not a workspace member, with its results and how to
run it). Its detectors are a sound reference for what each strategy should
find, not code to copy.

## Goals

- The solver, grader and tutor know four more strategies: **Grouped
  X-Chain**, **3D Medusa**, **Hidden Rectangle** and **AIC with ALS**
  (name: see Calls made in writing this up). 43 in all.
- Each comes with everything an existing strategy has: a step with its
  pattern drawn on the board and a reason in words, a lesson (setup, logic,
  result) beside a worked example, a gist on the library map, and its level.
- Grouped X-Chain is built by teaching tudoku's chain search about groups
  (approach B), so X-Chain, XY-Chain, AIC and the two new chains share one
  search, one way of choosing the chain to show, one chain wording and one
  way of drawing.

## Non-goals

- No other strategies (see the table). No forcing chains (tutor non-goal).
- No group nodes in AIC or in AIC with ALS. Grouped X-Chain is the only
  chain with groups.
- No change to how existing strategies find or explain anything, except
  one word in two lessons (see Calls: "cluster"). Grades of
  puzzles that don't need a new strategy may change only because a new
  strategy now comes earlier in the order (expected, see Verification).
- Gridsage (`/home/radha/projects/sudokututor`) is not changed here. It pins
  tudoku-core to a commit and picks this up when its pin is bumped (see
  Follow-ups).

## Anti-goals (a failure even if it works)

- The tutor is wrong: a new strategy removes a candidate that is the answer,
  or claims a pattern that isn't there. (The tutor design's first
  anti-goal.)
- An existing chain technique's steps change: the same board gives a
  different X-Chain, XY-Chain or AIC step than before.
- Dealing gets visibly slower. The README promises a few milliseconds per
  level; the new searches run on every Zen-grade attempt that would
  otherwise stall.
- A lesson that is vague or uses a term before explaining it (owner
  feedback: lessons must be exact; see the writing rules below).

## Constraints

- **Writing rules** for lessons and gists are section 2 of
  `/home/radha/projects/sudokututor/docs/superpowers/specs/2026-11-26-clearer-lessons-design.md`
  (graded path in `Technique::ALL` order, no "house", "fits" not "spots",
  one idea per step, counts in words, no digits or cell names, legend words
  appear in the steps, gists at most 60 characters, ASCII punctuation). The
  engine tests in `core/src/tutor/lessons.rs` enforce part of this.
- **`Technique::ALL` order is the enum's order.** `grade_within` slices
  `ALL` by `ceiling as usize`, so new variants go in the same position in
  both. Levels never go down along `ALL` (tested).
- **Names** fit the library map's column (at most 18 characters, `COL_W`
  in `src/ui/library.rs`).
- **Steps honour the player's notes.** Every detector works from
  `Grid::cands` (the notes, or the full candidates), like the existing ones.
- Uniqueness strategies are safe because every tudoku puzzle has exactly
  one solution (Hidden Rectangle relies on this, like the Unique
  Rectangles).

## Approaches considered (for Grouped X-Chain)

3D Medusa and Hidden Rectangle are straightforward detectors beside their
relatives. Grouped X-Chain needed a choice, because `core/src/logic/chains.rs`
only knows single candidates (a node is `cell * 9 + digit`, with fixed
arrays sized for 729 nodes and `u16` parents).

- **A. A separate grouped-chain detector.** Leaves the three existing chain
  techniques untouched; costs a second chain search with its own
  shortest-first rule, wording and drawing, and a third for ALS chains.
- **B. Teach `chains.rs` about groups (picked).** A chain node becomes a
  single candidate, a group, or (for AIC with ALS) a digit in an ALS,
  switched on per technique in `Rules`. The owner picked B: the tutor shows
  grouped chains exactly the way it shows X-Chains, and the general node is
  what AIC with ALS needs anyway. Its risk, changing the engine behind three
  existing techniques, is guarded by the checks in Verification.

## What the owner decided

- Add Grouped X-Chain, 3D Medusa with the trap and wrap rules, Hidden
  Rectangle, and an AIC that can pass through an ALS.
- Build Grouped X-Chain by approach B.
- Skip the others in the table, including Unique Rectangle type 5.

## Calls made in writing this up (accepted by the owner)

- **The name "AIC with ALS".** It says what the strategy is. HoDoKu's
  "ALS-Chain" means a chain made only of ALSs, which this isn't; Sudoku
  Coach has no name for it yet.
- **No group nodes in AIC with ALS** (section 4).
- **Placement and order** (the table below), following Sudoku Coach's
  order where it has these strategies.
- **At most 11 links** for both new chains, as for every chain today.
- **"Cluster", not "group", for colouring** (after the builder check). The
  Remote Pair and Simple Colouring lessons call a joined-up set of cells a
  "group"; Grouped X-Chain needs "group" for a digit's cells in one box and
  one row or column. One word per idea, so those two lessons (eight uses)
  say "cluster" instead, and 3D Medusa's lesson builds on that. Nothing
  else in them changes.

## The design

### Placement

| Strategy | Level | Goes right after | Why there |
|---|---|---|---|
| Hidden Rectangle | Hard | Unique Rectangle 4 | the rectangle family; Hard's blurb already says "rectangles" |
| Grouped X-Chain | Zen | X-Chain | Sudoku Coach's order: X-Chain, Grouped X-Chain, 3D Medusa, XY-Chain, AIC |
| 3D Medusa | Zen | Grouped X-Chain | as above; Sudoku Coach teaches it before XY-Chain and AIC |
| AIC with ALS | Zen | Death Blossom (last) | it generalises AIC and the ALS strategies, so everything narrower runs first |

Hard grows to 13 strategies, Zen to 10. Level blurbs stay as they are.

### 1. Grouped X-Chain

An X-Chain whose links may join groups as well as single cells.

- **One digit.** A node is a single cell where the digit fits, or a
  **group**: all the cells where the digit fits in one box and one row (or
  one box and one column), when there are two or three of them.
- **Strong link:** two nodes that share no cell and are, between them, all
  the cells where the digit fits in one row, column or box. (At least one
  is the digit.)
- **Weak link:** two nodes that share no cell, where every cell of one sees
  every cell of the other. (Both can't be the digit.)
- A node is true when one of its cells is the digit. A chain alternates
  strong and weak, starts and ends strong, has at most 11 links (today's
  `MAX_LINKS`), never repeats a cell, and has at least one group (a chain
  without one is an X-Chain, which runs first).
- **Result:** every cell where the digit fits, outside both end nodes, that
  sees every cell of both end nodes can't be the digit.
- Shown like an X-Chain: the shortest chain that removes something, ties to
  the first found.

### 2. 3D Medusa (trap and wrap)

Simple Colouring across several digits.

- **Strong links:** the digit's only two cells in a row, column or box
  (Simple Colouring's partners), and a cell's only two digits.
- Candidates joined by strong links form a cluster; colour it alternately A
  and B. Either every A is true and every B false, or the other way round.
  Skip a cluster whose colouring clashes (it can't happen on a board with a
  solution). A cluster on one digit only is Simple Colouring, which runs
  first.
- **Trap:** a candidate outside the cluster can't be true if it sees both
  colours: its cell holds candidates of both colours; or it sees its digit
  coloured A and its digit coloured B in other cells; or its cell holds a
  candidate of one colour and it sees its digit in the other colour
  elsewhere. Sudoku Coach's lesson teaches exactly this ("every candidate
  that sees both colours can be eliminated").
- **Wrap:** if one colour appears twice in a cell, or the same digit has
  the same colour twice in a row, column or box, that colour is false:
  every candidate of that colour is removed. These are the rules tudoku's
  Simple Colouring already teaches, so Medusa adds no new rule.
- Not included: "cell emptied by colour" (5 more unlocks; a different kind
  of argument).
- Lives in `core/src/logic/colouring.rs`; roles `("colour A", "colour B")`
  like Simple Colouring.

### 3. Hidden Rectangle

SudokuWiki's type 1.

- Four cells at the corners of a rectangle on two rows, two columns and two
  boxes, all fitting two digits, A and B.
- One corner fits only A and B. Look at the corner diagonally opposite it.
- If A fits only twice in that corner's row (there and the rectangle's
  corner beside it) and only twice in its column (there and the corner
  above or below it), that corner can't be B.
- Why: if it were B, A would go in both its neighbouring corners, the
  two-digit corner would be B, and the four corners would hold A and B in a
  pattern that could swap, giving a second solution.
- Lives in `core/src/logic/uniqueness.rs`.

### 4. AIC with ALS

An AIC that may pass through an almost locked set.

- Nodes are AIC's single candidates plus **ALS nodes**: one digit in an ALS
  of two to four cells (tudoku's ALS, `almost_locked_sets(4)` in
  `core/src/logic/sets.rs`; a one-cell ALS is a two-digit cell, which AIC
  already uses). An ALS node is true when the digit is in one of the ALS's
  cells where it fits.
- **Strong link inside an ALS:** any two of its digits. If the ALS doesn't
  hold one of them, its cells fit only as many digits as there are cells,
  so every other digit, including the second one, is in it.
- **Strong link through a row, column or box** (the owner's choice after
  the builder check): an ALS node and another node of the same digit (a
  single candidate or another ALS node) that share no cell and are, between
  them, all the cells where the digit fits in one row, column or box. This
  is the strong link single cells already have there, and what the spike
  measured: 57.4% of the stalled puzzles unlocked, against 50.2% with
  strong links inside the ALS only.
- **Weak link** between nodes of the same digit (single or ALS) that share
  no cell, where every cell of one where the digit fits sees every such cell
  of the other. AIC's other links stay as they are.
- At most 11 links; the link inside an ALS counts as one. The chain never
  repeats a node, as AIC's check does today; nodes may share cells (AIC's
  own link between two digits of one cell does). Every link is a fact
  about the board as it stands, so any path of them is sound; the spike's
  counts were measured with no cell-sharing rule.
- **Result:** as AIC. Same digit at both ends: a cell outside both end nodes
  that sees every cell of both where the digit fits can't be it. Different
  digits at two single-candidate ends in cells that see each other: as
  AIC.
- No group nodes (the owner chose AIC through an ALS; groups would add 2.5%
  of the stalled puzzles and a second new idea to the lesson).

### 5. The chain engine (approach B)

`chains.rs` grows a general node: a single candidate, a group (Grouped
X-Chain only), or an ALS node (AIC with ALS only), turned on by new fields
in `Rules`. With both off, the search must behave exactly as today: same
chains found, same order, same wording. The search, the choice of the
shortest chain (ties to the first found), the removals, the text and the
drawing are shared.

### 6. Wiring each strategy in

For each of the four: the `Technique` variant and its place in `ALL`, its
`name()`, its arm in `Grid::find`, `level_of` in `core/src/deal.rs`, a
`lesson()` and a `gist()` in `core/src/tutor/lessons.rs`, a worked example
in `core/src/tutor/examples.txt` found with `tudoku --find-examples`, and
the README's level table and strategy list ("39" becomes "43").

Tests that pin counts or ends move with them: the map's per-level counts
(`[3, 6, 12, 11, 7]` in `src/ui/library.rs`), `place(DeathBlossom) == 39`
in `core/src/library.rs`, `ALL.last()` in `core/src/logic/mod.rs`, and the
lists in `core/src/logic/mod.rs` and `core/src/deal.rs` tests.

### 7. Verification

- **Soundness, per strategy:** unit tests on staged boards (the existing
  detectors' style) for each rule and each variant: Medusa's three trap
  cases and two wrap cases; Hidden Rectangle in both orientations; a
  Grouped X-Chain with a group at an end and in the middle; an AIC with ALS
  that enters an ALS on one digit and leaves on another.
- **Soundness, in bulk (run once, not a permanent test):** grade a large
  seeded set of puzzles and check every elimination the new strategies make
  against the known solution; zero allowed. The spike did this for 200,000
  puzzles.
- **No change to existing chains (run once):** before and after the engine
  change, with no new technique turned on, the same seeded puzzles give
  identical X-Chain, XY-Chain and AIC steps and identical grades.
- **Expected effect (run once, on the spike's 200,000 seeded puzzles):**
  with Hidden Rectangle, Grouped X-Chain and 3D Medusa, 3,484 still stall;
  adding AIC with ALS, about 1,485 still stall (0.74%), since the spike
  unlocked 1,999 of the 3,484. Each strategy alone, as the spike measured:
  Hidden Rectangle fires in 17,930 puzzles and unlocks 65; Grouped X-Chain
  fires in 3,005 and unlocks 156; 3D Medusa fires in 19,983 and unlocks 28.
  The built solver picks the shortest chain while the spike took the first
  elimination it found, so solve paths differ and counts won't match
  exactly. A count more than 10% away from the spike's (builder's call
  where it falls in between) means a detector finds something different and
  needs explaining before going on.
- **Dealing time:** time dealing each level before and after; Zen must stay
  in the "few milliseconds" the README promises (if it doesn't, the ALS
  node search is the first place to look).
- The lesson and map tests at the minimum terminal size pass, including
  `the_map_shows_every_technique_by_level_at_the_minimum_size` with a
  13-row Hard column inside `MAP_H`.

## Follow-ups (not in this work)

- **Gridsage, when its pin is bumped:** `look_for()` in
  `sudokututor/src/ui/tutor.rs` lists every strategy and needs an arm for
  each new one ("Look for an AIC with ALS", "a" for the other three); the
  store listing says "39 strategies" and "from Full house to Death
  Blossom"; check its library and lesson layouts with 43 strategies.

## Left to the builder

- How the node generalisation is represented in `chains.rs` (ids beyond the
  729 candidates, per-node cell masks, how `seen` and `parent` grow).
- How a group or ALS node is written in a step's reason (for example
  `r1c4|r1c5`), consistent with how chains read today.
- How groups and ALS nodes are drawn: which cell a link meets, which cells
  get chips, house tints. The legend must name every chip the example
  draws.
- Role labels for Hidden Rectangle, Grouped X-Chain and AIC with ALS (at
  most 17 characters, and used in the lesson's steps).
- The lessons' wording, within the writing rules, each explaining only what
  is new on the graded path (groups in Grouped X-Chain, if earlier lessons
  haven't; the ALS link in AIC with ALS, taking ALS from the ALS-XZ lesson
  as read).
- Reusing Simple Colouring's cluster code for Medusa, or not.
- The worked example picked for each strategy.
