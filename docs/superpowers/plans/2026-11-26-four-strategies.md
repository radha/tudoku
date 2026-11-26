# Four More Strategies Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** tudoku's solver, grader, tutor and library learn Hidden Rectangle, Grouped X-Chain, 3D Medusa and AIC with ALS (39 strategies become 43).

**Architecture:** The chain search in `core/src/logic/chains.rs` first learns a general node (a single candidate, or an "extra" node with a cell mask and a digit), with no change in behaviour. Grouped X-Chain and AIC with ALS then switch extra nodes on through `Rules`. 3D Medusa sits beside Simple Colouring in `colouring.rs`. Hidden Rectangle is one more kind in `uniqueness.rs`'s rectangle search. Each strategy is wired in the way the existing 39 are: enum, order, name, `find`, level, lesson, gist, worked example, library counts, README.

**Tech Stack:** Rust 2024 workspace (`tudoku` binary crate, `core/` = `tudoku-core`), Ratatui. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-11-26-four-strategies-design.md` (read it first: the rules of each strategy are there, and this plan doesn't repeat them).

## Global Constraints

- Work on branch `four-strategies` in `/home/radha/projects/tudoku`. Don't touch `/home/radha/projects/sudokututor` (Gridsage pins tudoku-core to a commit; its follow-ups are listed in the spec).
- `Technique::ALL` lists every variant in declaration order (`technique_list_is_complete`); `grade_within` slices `ALL` by `ceiling as usize`. Insert each new variant at the same place in the enum and in `ALL`. The final order is: `… UniqueRectangle4, HiddenRectangle, Swordfish, … FinnedJellyfish, XChain, GroupedXChain, Medusa, XYChain, Aic, AlsXz, AlsXyWing, SueDeCoq, DeathBlossom, AicWithAls`.
- Names (`Technique::name`): `"Hidden Rectangle"`, `"Grouped X-Chain"`, `"3D Medusa"`, `"AIC with ALS"`. Levels (`deal::level_of`): Hidden Rectangle is Hard; the other three are Zen. Level blurbs don't change.
- Lessons and gists follow section 2, "Writing rules", of `/home/radha/projects/sudokututor/docs/superpowers/specs/2026-11-26-clearer-lessons-design.md`. Each lesson explains only what is new on the graded path. Role labels are at most 17 characters and appear in the steps. Gists are at most 60 characters. The tests in `core/src/tutor/lessons.rs` enforce part of this.
- Every detector reads `self.cands` (the player's notes or the full candidates) and builds its picture and words only through `self.pattern(..)` and `self.why(..)`, so grading (`explain = false`) skips them.
- Each new strategy must stay quiet where only a narrower strategy applies. Grouped X-Chain reports only chains with at least one group, AIC with ALS only chains with at least one ALS node, and 3D Medusa only clusters on two or more digits.
- Baseline: 277 tests pass (121 + 1 + 155). Every task ends with all three of these clean:
  `cargo test --workspace --quiet 2>&1 | grep -E "test result|FAILED|panicked"`, `cargo clippy --workspace --all-targets --quiet -- -D warnings`, `cargo fmt --check`.
  (Plain `cargo test` at the root skips `tudoku-core`.)
- Commit messages follow `git log`: `Area: sentence` (e.g. `Solver: …`, `Lessons: …`), no `feat:` prefix, ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Adding a variant breaks five exhaustive `match`es: `Technique::name`, `Grid::find`, `deal::level_of`, `lessons::lesson` and `lessons::gist`. Each task's "wire the variant in" step adds all five arms. The `lesson` arm starts as a placeholder (one step per stage, with the final role labels), and the task's lesson step replaces it.
- The tests' staged boards (`staged(&[(cell, digits)])`: every other cell filled, no candidates) were worked out by hand. If one trips a different rule first, or a narrower strategy finds something the comment says it can't, adjust the pads. Keep the case the test is named for and its assertions.
- Worked examples: `cargo run --release -- --find-examples ["Name" …] [--puzzles N]` prints `examples.txt` lines for the named strategies, or for every strategy that has none. `every_technique_has_a_worked_example` (in `core/src/tutor/examples.rs`) requires each example to be the step `next_step` takes there. So a new strategy earlier in `ALL` can take over a later strategy's example. When that test names a strategy, delete its line from `core/src/tutor/examples.txt`, run `--find-examples` with no names, and put the printed lines back in `ALL` order.

## Review Focus

1. **A narrower pattern on the board:** where only an X-Chain, AIC or Simple Colouring applies, `find` of Grouped X-Chain, AIC with ALS or 3D Medusa returns `None`, never a relabelled narrower step. Tested in Tasks 3, 4, 5 (`…_needs_a_group`, `…_leaves_one_digit_clusters_to_simple_colouring`, `…_needs_an_als`).
2. **An end node with several cells:** a cell that sees only some cells of a group or ALS end must keep its candidate. Only cells seeing every cell of both ends lose it. Tested in Tasks 3 and 5 (`…_clears_only_cells_seeing_all_of_…`).
3. **Player notes with extra candidates:** every new detector stays sound on the notes `every_detector_is_sound_on_player_notes` makes, and fires there at least once. That test iterates `ALL`, so it covers each task automatically. If a new detector never fires there, find out why against the spike's counts before considering an exemption like BUG+1's, and write the reason in the test.
4. **The library map at the minimum terminal (103x39):** with Hard at 13 rows every name, the gist line and the footer still show. Tested by `the_map_shows_every_technique_by_level_at_the_minimum_size` after `MAP_H` grows (Task 2).
5. **A legend chip with nothing drawn:** a worked example must draw a chip for every role its lesson names. 3D Medusa's wrap step marks only one colour, so its example must be a trap. Tested by `the_legend_names_the_chips_the_example_draws`; Task 4 makes `find_examples` skip states that would fail it.

---

### Task 1: Chain engine: general nodes, no change in behaviour

**Files:**
- Modify: `core/src/logic/chains.rs` (Graph, Rules, search, removals, chain, chain_step, tests)
- Modify: `core/src/logic/sets.rs` (visibility only)

**Interfaces:**
- Produces, in `chains.rs`:
  - `struct Rules { conjugates: bool, bivalue: bool, in_cell: bool, bivalue_only: bool, groups: bool, als: bool }`. `X_CHAIN`, `XY_CHAIN` and `AIC` set `groups: false, als: false`.
  - Node ids: `type Node = usize`. `0..NODES` are candidates as today (`cell * 9 + digit - 1`). Ids from `NODES` on are extra nodes, `Graph::extras[n - NODES]`.
  - `struct Extra { cells: Cells, digit: u8, als: Option<usize> }`. `als` indexes `Graph::sets: Vec<Als>` for an ALS node, and is `None` for a group.
  - `Graph::cells(&self, n: Node) -> Cells` and `Graph::digit(&self, n: Node) -> u8` work for every node, replacing `cell_of`/`digit_of` wherever a node may be extra.
  - `Found { nodes: Vec<Node>, removals: Vec<(usize, u16)> }` (unchanged).
  - `chain_step` builds the step from the `Graph` and the `Found`, so later tasks can mark and draw extra nodes.
- Produces, in `sets.rs`: `pub(super) struct Als` with `pub(super)` fields `cells`, `digits`, `set`, `spots`, and `pub(super) fn almost_locked_sets(&self, max: usize) -> Vec<Als>`.

- [ ] **Step 1: Write the characterisation test** in `chains.rs`'s `tests`:

```rust
/// FNV-1a: a stable hash, unlike `DefaultHasher`, across toolchains.
fn fnv(bytes: &[u8], mut h: u64) -> u64 {
    for &b in bytes {
        h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
    }
    h
}

#[test]
fn chain_steps_are_unchanged() {
    // Every X-Chain, XY-Chain and AIC step at every dealt state, as the
    // engine found them before chains could hold groups and ALS digits.
    let mut h = 0xcbf2_9ce4_8422_2325;
    dealt_states(|grid, _, _| {
        for t in [Technique::XChain, Technique::XYChain, Technique::Aic] {
            if let Some(s) = grid.find(t) {
                h = fnv(format!("{:?}{:?}{:?}{}", s.technique, s.effect, s.pattern, s.why).as_bytes(), h);
            }
        }
    });
    assert_eq!(h, DIGEST, "a chain step changed");
}
```

- [ ] **Step 2: Get the digest on the current code.** Put `const DIGEST: u64 = 0;` in the test module, run `cargo test -p tudoku-core --quiet chain_steps_are_unchanged`, and copy the value the failure prints into `DIGEST`. Run it again. Expected: PASS.
- [ ] **Step 3: Make the `sets.rs` items `pub(super)`** as in Interfaces. Change nothing else there.
- [ ] **Step 4: Generalise `Graph`** as in Interfaces. With `groups` and `als` both off there are no extras, and the search must behave exactly as today. Visit start nodes in today's order (candidates first, extras after). Keep today's order within `strong()` (row, column, box, then the cell's other digit) and for weak links (cells that see, then the cell's other digits), adding any links to extra nodes after those. Keep shortest-first and first-found on ties. `seen` and `parent` grow to cover every node id (`Vec`s sized to `NODES + extras.len()`; parents as `u32`). Keep the `repeats` and `hits_itself` checks, with `hits_itself` true when a removal takes a node's digit from any of the node's cells. In `removals`, two ends on one digit clear the cells (outside both ends) that see every cell of both. Ends on different digits keep today's rule, and only when both ends are candidates.
- [ ] **Step 5: Run the tests**

Run: `cargo test --workspace --quiet 2>&1 | grep -E "test result|FAILED|panicked"`
Expected: 278 passed, `chain_steps_are_unchanged` among them.

- [ ] **Step 6: Check the grades didn't move.** In `docs/superpowers/spikes/2026-11-26-strategy-coverage/`, run `cargo run --release -- 20000 none` (its `target/` is ignored by git). (`none` matches no candidate, so only the baseline line prints.) Expected: `baseline: 20000 puzzles, stuck 338`.
- [ ] **Step 7: Clippy, fmt, commit**

```bash
git add core/src/logic/chains.rs core/src/logic/sets.rs
git commit -m "Solver: chain nodes may be extra nodes (a cell mask and a digit), no change in any chain found"
```

---

### Task 2: Hidden Rectangle

**Files:**
- Modify: `core/src/logic/mod.rs` (variant after `UniqueRectangle4`, `ALL`, `name`, `find` arm, add to `every_detector_is_sound_on_dealt_puzzles`'s list)
- Modify: `core/src/logic/uniqueness.rs` (detector, tests)
- Modify: `core/src/deal.rs` (`level_of`: Hard)
- Modify: `core/src/tutor/lessons.rs` (`lesson`, `gist`)
- Modify: `core/src/tutor/examples.txt`
- Modify: `core/src/library.rs` tests, `src/ui/library.rs` (`MAP_H`, counts test), `README.md`

**Interfaces:**
- Produces: `Technique::HiddenRectangle`. `Grid::find(HiddenRectangle)` goes through `unique_rectangle(t)`. `rectangle()` gets an arm `Technique::HiddenRectangle if !floor.is_empty()` that tries each floor corner with `fn hidden_rectangle(&self, corners: [usize; 4], floor: usize, digits: [usize; 2]) -> Option<Step>` (corners in reading order 0 1 / 2 3, as today). The corner opposite the floor is `3 - floor`, its row partner is `(3 - floor) ^ 1`, and its column partner is `(3 - floor) ^ 2`. Use `self.conjugates(house, digit)` for the two links.

- [ ] **Step 1: Write the failing tests** in `uniqueness.rs`'s `tests`:

```rust
#[test]
fn hidden_rectangle_clears_the_other_digit() {
    // Corners r1c1 r1c2 / r5c1 r5c2 (boxes 1 and 4) all fit 3 and 7;
    // r1c1 fits only them. Opposite it, r5c2: 3 fits row 5 only at
    // r5c1 and r5c2, and column 2 only at r1c2 and r5c2. If r5c2 were 7,
    // r5c1 and r1c2 would be 3, r1c1 7: a pattern that could swap. The
    // extra 7s keep 7 from linking the same way.
    let grid = staged(&[
        (idx(0, 0), &[3, 7]),
        (idx(0, 1), &[3, 6, 7]),
        (idx(4, 0), &[3, 7, 8]),
        (idx(4, 1), &[3, 7, 9]),
        (idx(4, 5), &[7, 9]),
        (idx(7, 1), &[7, 8]),
    ]);
    let step = grid.find(Technique::HiddenRectangle).unwrap();
    assert_eq!(step.technique, Technique::HiddenRectangle);
    assert_eq!(removals(Some(step)), [(idx(4, 1), 1 << 7)]);
}

#[test]
fn hidden_rectangle_with_the_floor_opposite() {
    // The same rectangle turned round: r5c2 fits only 3 and 7, and 7
    // fits row 1 only at r1c1 and r1c2, column 1 only at r1c1 and r5c1.
    let grid = staged(&[
        (idx(4, 1), &[3, 7]),
        (idx(0, 0), &[3, 7, 9]),
        (idx(0, 1), &[3, 6, 7]),
        (idx(4, 0), &[3, 7, 8]),
        (idx(0, 5), &[3, 9]),
        (idx(7, 0), &[3, 8]),
    ]);
    assert_eq!(
        removals(grid.find(Technique::HiddenRectangle)),
        [(idx(0, 0), 1 << 3)]
    );
}

#[test]
fn hidden_rectangle_needs_both_links() {
    // As the first test, but 3 also fits r5c7: no link along row 5.
    let grid = staged(&[
        (idx(0, 0), &[3, 7]),
        (idx(0, 1), &[3, 6, 7]),
        (idx(4, 0), &[3, 7, 8]),
        (idx(4, 1), &[3, 7, 9]),
        (idx(4, 5), &[7, 9]),
        (idx(7, 1), &[7, 8]),
        (idx(4, 6), &[3, 9]),
    ]);
    assert_eq!(grid.find(Technique::HiddenRectangle), None);
}
```

- [ ] **Step 2: Run them.** `cargo test -p tudoku-core --quiet hidden_rectangle`. Expected: compile error, no `Technique::HiddenRectangle`.
- [ ] **Step 3: Wire the variant in** (enum, `ALL`, `name`, `find` arm, `level_of` Hard, placeholder `lesson` and `gist` arms). Add it to `every_detector_is_sound_on_dealt_puzzles`'s list.
- [ ] **Step 4: Implement `hidden_rectangle`** as in Interfaces and spec section 3. Try both digits as the linked one. The pattern uses `rectangle_pattern` or its marks, plus the two links as `LinkKind::Strong` on the linked digit. The `why` names the four corners, the two links and the digit removed. Run the step 1 tests. Expected: PASS.
- [ ] **Step 5: Lesson and gist.** Write `lesson(HiddenRectangle)` and `gist(HiddenRectangle)` per the writing rules. The lesson builds on the Unique Rectangle lessons (rectangle, floor) and explains the two links and why the opposite corner can't be the other digit. Choose role labels (at most 17 characters, used in the steps) that match what the pattern marks Key and Other.
- [ ] **Step 6: Worked example.** Run `cargo run --release -- --find-examples "Hidden Rectangle"` and add the printed line to `examples.txt` after the Unique Rectangle 4 line. Then run the examples tests and re-find any example that `every_technique_has_a_worked_example` names, as Global Constraints describe.
- [ ] **Step 7: Library and README.** In `core/src/library.rs` tests: `turn(UniqueRectangle4, 1)` is `HiddenRectangle`, and add `turn(HiddenRectangle, 1) == Swordfish` with the message "crosses into Master". `turn(Swordfish, -1)` is `HiddenRectangle`. `place(DeathBlossom)` is 40. The comment at `map_move(FinnedJellyfish, …)` says Hard has 13. In `src/ui/library.rs`: `MAP_H` goes from 22 to 23, and its comment counts the rows (frame 2, header 4, longest column 13, foot 4). The counts in `the_map_shows_every_technique_by_level_at_the_minimum_size` become `[3, 6, 13, 11, 7]`. In `README.md`: add Hidden Rectangle to the Hard row of the level table and the Hard strategy list, and change "39 strategies" to "40 strategies".
- [ ] **Step 8: Full tests, clippy, fmt.** Expected: 281 passed.
- [ ] **Step 9: Commit**

```bash
git add core/src/logic core/src/deal.rs core/src/tutor core/src/library.rs src/ui/library.rs README.md
git commit -m "Hidden Rectangle: a Hard strategy after the Unique Rectangles, with its lesson and example"
```

---

### Task 3: Grouped X-Chain

**Files:**
- Modify: `core/src/logic/chains.rs` (`GROUPED_X_CHAIN`, group nodes, `grouped_x_chain`, how a group reads and is drawn, tests)
- Modify: `core/src/logic/mod.rs`, `core/src/deal.rs`, `core/src/tutor/lessons.rs`, `core/src/tutor/examples.txt`, `core/src/library.rs` tests, `src/ui/library.rs` counts, `README.md`

**Interfaces:**
- Consumes: Task 1's `Rules`, `Extra`, `Graph::cells`, `Graph::digit`.
- Produces: `Technique::GroupedXChain` (after `XChain`); `const GROUPED_X_CHAIN: Rules` (`X_CHAIN` plus `groups: true`); `pub(super) fn grouped_x_chain(&self) -> Option<Step>`, which calls `self.chain_step(Technique::GroupedXChain, GROUPED_X_CHAIN)`. With `groups` on, `Graph::new` adds an `Extra { cells, digit, als: None }` for each box-row and box-column intersection where the digit fits in two or three cells. A strong link joins two nodes that share no cell and are, between them, all the cells where the digit fits in one row, column or box. A weak link joins two nodes that share no cell, where every cell of one sees every cell of the other. With `groups` (or, later, `als`) on, `chain` rejects a chain with no extra node.

- [ ] **Step 1: Write the failing tests** in `chains.rs`'s `tests`:

```rust
#[test]
fn grouped_x_chain_through_a_group() {
    // On 4: row 1 fits it at r1c1 and the group r1c5, r1c6 (box 2).
    // r3c4 sees both group cells (box 2). Column 4 fits 4 only at r3c4
    // and r8c4. If r1c1 isn't 4 the group holds it, so r3c4 isn't and
    // r8c4 is: r1c1 or r8c4 is 4, and r8c1 sees both. r6c1 and r8c9
    // keep column 1 and row 8 from pairing, so no plain X-Chain exists.
    const D: u8 = 4;
    // Each cell's other digit fits nowhere else, so it links nothing.
    let grid = staged(&[
        (idx(0, 0), &[D, 1]),
        (idx(0, 4), &[D, 2]),
        (idx(0, 5), &[D, 3]),
        (idx(2, 3), &[D, 5]),
        (idx(7, 3), &[D, 6]),
        (idx(7, 0), &[D, 7]),
        (idx(5, 0), &[D, 8]),
        (idx(7, 8), &[D, 9]),
    ]);
    assert_eq!(grid.x_chain(), None);
    let step = grid.grouped_x_chain().unwrap();
    assert_eq!(step.technique, Technique::GroupedXChain);
    assert_eq!(step.pattern.digit, Some(D));
    assert_eq!(kinds(&step), [S, W, S]);
    assert_eq!(removals(Some(step)), [(idx(7, 0), 1 << D)]);
}

#[test]
fn grouped_x_chain_needs_a_group() {
    // x_chain_of_five_links's board: a plain X-Chain, nothing grouped.
    // (Build it with the same staged cells as that test.)
    assert_eq!(five_link_board().grouped_x_chain(), None);
}

#[test]
fn grouped_x_chain_clears_only_cells_seeing_all_of_a_group_end() {
    // A chain whose end is a group. One cell where the digit fits sees
    // the other end and every group cell, and loses it. A second sees
    // the other end and only one group cell, and keeps it.
    let (grid, cleared, kept) = group_end_board();
    let r = removals(grid.grouped_x_chain());
    assert!(r.contains(&(cleared, 1 << 4)), "{r:?}");
    assert!(r.iter().all(|&(c, _)| c != kept), "{r:?}");
}
```

Factor `x_chain_of_five_links`'s staged cells into `fn five_link_board() -> Grid` and reuse it there. Stage `group_end_board() -> (Grid, usize, usize)` on digit 4: a group end, a single-cell other end, one cell where 4 fits seeing all of both, and one seeing the other end and only one group cell. Pad the rows, columns and boxes you don't want linked with a third cell where 4 fits, as in step 1's test. Add `Technique::GroupedXChain` to the list in `chains_never_exceed_eleven_links`.

- [ ] **Step 2: Run them.** `cargo test -p tudoku-core --quiet grouped_x_chain`. Expected: compile error.
- [ ] **Step 3: Wire the variant in** (enum after `XChain`, `ALL`, `name`, `find`, `level_of` Zen, placeholder `lesson` and `gist`, the dealt-soundness list).
- [ ] **Step 4: Implement group nodes and `grouped_x_chain`** as in Interfaces and spec section 1. A step marks every cell of a group end Key and of a middle group Other, on the digit. A link to or from a group starts or ends at one of the group's cells (builder's pick; it must be a marked candidate). The `why` names a group by its cells, consistent with how `walk` reads single cells. Run the step 1 tests. Expected: PASS.
- [ ] **Step 5: Lessons.** In the Remote Pair and Simple Colouring lessons, replace "group" with "cluster" (eight uses, nothing else). Add two entries to `each_term_is_explained_where_the_path_first_meets_it` (the array grows from 3 to 5):

```rust
(&["cluster", "clusters"], "joined up"),
(&["group", "groups"], "one box and one row or column"),
```

Write `lesson(GroupedXChain)` and `gist(GroupedXChain)`. The lesson takes X-Chain as read and explains the group, its strong and weak links, and the result for a group end.

- [ ] **Step 6: Worked example.** `cargo run --release -- --find-examples "Grouped X-Chain"`: add the line after X-Chain's. Re-find any example that's now taken over.
- [ ] **Step 7: Library and README.** `place(DeathBlossom)` is 41. Map counts become `[3, 6, 13, 11, 8]`. In the README, add Grouped X-Chain to Zen (table and list), and change 40 to 41.
- [ ] **Step 8: Full tests, clippy, fmt.** Expected: 284 passed.
- [ ] **Step 9: Commit**

```bash
git add core/src src README.md
git commit -m "Grouped X-Chain: X-Chain's links may join a digit's cells in one box and line, with its lesson and example"
```

---

### Task 4: 3D Medusa (trap and wrap)

**Files:**
- Modify: `core/src/logic/colouring.rs` (`medusa`, tests)
- Modify: `core/src/tutor/examples.rs` (`find_examples` skips states whose chips don't match the lesson's roles)
- Modify: `core/src/logic/mod.rs`, `core/src/deal.rs`, `core/src/tutor/lessons.rs`, `core/src/tutor/examples.txt`, `core/src/library.rs` tests, `src/ui/library.rs` counts, `README.md`

**Interfaces:**
- Produces: `Technique::Medusa` (after `GroupedXChain`, name `"3D Medusa"`), `pub(super) fn medusa(&self) -> Option<Step>`. Clusters join candidates by Simple Colouring's partners (via `self.conjugates`) and by a cell's only two digits. They are coloured A and B. A cluster whose colouring clashes is skipped, and so is a cluster on one digit. Wrap is tried before trap, cluster by cluster, as in `colouring()`. The pattern has `digit: None`, `cells` set to the cluster's cells, and its strong links. A trap marks colour A Key and colour B Other. A wrap marks the colour that stays Key and removes every candidate of the other. Lesson roles: `("colour A", "colour B")`.

- [ ] **Step 1: Write the failing tests** in `colouring.rs`'s `tests` (the comments give each board's colours):

```rust
#[test]
fn medusa_trap_two_colours_in_a_cell() {
    // r1c1 fits 1 and 2: 1 is A, 2 is B. Row 1 fits 1 and 2 only at
    // r1c1 and r1c5, so r1c5's 1 is B and its 2 is A. r1c5 holds both
    // colours, so it can't be 9.
    let grid = staged(&[(idx(0, 0), &[1, 2]), (idx(0, 4), &[1, 2, 9])]);
    assert_eq!(removals(grid.medusa()), [(idx(0, 4), 1 << 9)]);
}

#[test]
fn medusa_trap_sees_both_colours_of_its_digit() {
    // r1c1 {1,2}: 1 A, 2 B. Row 1: 2 only at r1c1, r1c5, so r1c5's 2 is
    // A, and r1c5 {2,3} makes its 3 B. Column 5: 3 only at r1c5, r5c5,
    // so r5c5's 3 is A and, r5c5 {1,3}, its 1 B. r5c1 sees r1c1's 1 (A)
    // and r5c5's 1 (B). r8c1 and r5c8 keep column 1 and row 5 from
    // pairing on 1.
    let grid = staged(&[
        (idx(0, 0), &[1, 2]),
        (idx(0, 4), &[2, 3]),
        (idx(4, 4), &[1, 3]),
        (idx(4, 0), &[1, 9]),
        (idx(7, 0), &[1, 8]),
        (idx(4, 7), &[1, 8]),
    ]);
    assert_eq!(removals(grid.medusa()), [(idx(4, 0), 1 << 1)]);
}

#[test]
fn medusa_trap_cell_colour_and_digit_colour() {
    // r1c1 {1,2}: 1 A, 2 B. Column 1: 2 only at r1c1, r5c1, so r5c1's 2
    // is A. Row 1: 1 only at r1c1, r1c5, so r1c5's 1 is B, and r1c5
    // {1,3} makes its 3 A. Column 5: 3 only at r1c5, r5c5: r5c5's 3 is
    // B. r5c1 holds an A (its 2) and sees r5c5's 3 (B), so it can't be
    // 3. r5c9 keeps row 5 from pairing on 3.
    let grid = staged(&[
        (idx(0, 0), &[1, 2]),
        (idx(4, 0), &[2, 3, 7]),
        (idx(0, 4), &[1, 3]),
        (idx(4, 4), &[3, 8, 9]),
        (idx(4, 8), &[3, 6]),
    ]);
    assert_eq!(removals(grid.medusa()), [(idx(4, 0), 1 << 3)]);
}

#[test]
fn medusa_wrap_one_colour_twice_in_a_cell() {
    // r1c1 {1,2}: 1 A, 2 B. Row 1: 2 only at r1c1, r1c5: r1c5's 2 is A,
    // and r1c5 {2,7} makes its 7 B. Column 5: 7 only at r1c5, r5c5:
    // r5c5's 7 is A. Column 1: 1 only at r1c1, r5c1: r5c1's 1 is B. Row
    // 5: 1 only at r5c1, r5c5: r5c5's 1 is A. r5c5 holds A twice, so A
    // is false: every A candidate goes.
    let grid = staged(&[
        (idx(0, 0), &[1, 2]),
        (idx(0, 4), &[2, 7]),
        (idx(4, 4), &[1, 5, 7]),
        (idx(4, 0), &[1, 6, 8]),
    ]);
    assert_eq!(
        removals(grid.medusa()),
        [(idx(0, 0), 1 << 1), (idx(0, 4), 1 << 2), (idx(4, 4), 1 << 1 | 1 << 7)]
    );
}

#[test]
fn medusa_wrap_one_colour_twice_in_a_row() {
    // A two-digit cluster in which one digit has the same colour in two
    // cells of one row: that colour is false.
    let (grid, false_colour) = wrap_in_a_row_board();
    assert_eq!(removals(grid.medusa()), false_colour);
}

#[test]
fn medusa_leaves_one_digit_clusters_to_simple_colouring() {
    // Every board in this module's Simple Colouring tests.
    for grid in simple_colouring_boards() {
        assert_eq!(grid.medusa(), None);
    }
}
```

Stage `wrap_in_a_row_board() -> (Grid, Vec<(usize, u16)>)` and factor the existing Simple Colouring tests' boards into `simple_colouring_boards() -> Vec<Grid>`.

- [ ] **Step 2: Run them.** `cargo test -p tudoku-core --quiet medusa`. Expected: compile error.
- [ ] **Step 3: Wire the variant in** (enum after `GroupedXChain`, `ALL`, `name`, `find`, `level_of` Zen, placeholder `lesson` with roles `("colour A", "colour B")` and `gist`, the dealt-soundness list).
- [ ] **Step 4: Implement `medusa`** as in Interfaces and spec section 2. Run the step 1 tests. Expected: PASS.
- [ ] **Step 5: Examples draw every legend chip.** In `find_examples`, count a state only if its step marks a `Role::Key` chip exactly when `lesson(t).roles.0` is non-empty, and a `Role::Other` chip exactly when `roles.1` is non-empty. This is the condition `the_legend_names_the_chips_the_example_draws` checks. Test: `found_examples_draw_every_legend_chip`, running `find_examples(&[Technique::Medusa], 7, 3000)` and asserting its step has both chips.
- [ ] **Step 6: Lesson and gist.** Write `lesson(Medusa)` and `gist(Medusa)`. The lesson takes Simple Colouring as read (clusters, colours A and B, trap, wrap) and explains what is new: a cell's only two digits also join the cluster, and the three ways a candidate sees both colours. Then run `--find-examples "3D Medusa"`, add the line after Grouped X-Chain's, and re-find any example now taken over.
- [ ] **Step 7: Library and README.** `place(DeathBlossom)` is 42. Map counts become `[3, 6, 13, 11, 9]`. In the README, add 3D Medusa to Zen and change 41 to 42.
- [ ] **Step 8: Full tests, clippy, fmt.** Expected: 291 passed.
- [ ] **Step 9: Commit**

```bash
git add core/src src README.md
git commit -m "3D Medusa: Simple Colouring across a cell's two digits, trap and wrap, with its lesson and example"
```

---

### Task 5: AIC with ALS

**Files:**
- Modify: `core/src/logic/chains.rs` (`AIC_WITH_ALS`, ALS nodes, `aic_with_als`, how an ALS node reads and is drawn, tests)
- Modify: `core/src/logic/mod.rs` (variant last; `technique_list_is_complete` now ends with `AicWithAls`), `core/src/deal.rs`, `core/src/tutor/lessons.rs`, `core/src/tutor/examples.txt`, `core/src/library.rs` tests, `src/app.rs` (the library test at ~line 2006), `src/ui/library.rs` counts, `README.md`

**Interfaces:**
- Consumes: Task 1's `Extra`, `Graph::sets`, `Als`, `almost_locked_sets`.
- Produces: `Technique::AicWithAls` (last in `ALL`, name `"AIC with ALS"`), `const AIC_WITH_ALS: Rules` (`AIC` plus `als: true`), and `pub(super) fn aic_with_als(&self) -> Option<Step>`. With `als` on, `Graph::new` takes `almost_locked_sets(4)` and keeps those of two or more cells. For each such ALS and each of its digits, it adds an `Extra { cells: als.spots[d], digit: d, als: Some(i) }`. When that mask is a single cell, it reuses the candidate's node id instead. Links, per spec section 4: a strong link between any two digit nodes of one ALS; the strong link through a row, column or box, which every node gets (the cells where a digit fits there, split into two nodes that share no cell); and same-digit weak links as for groups. A chain never repeats a node, and nodes may share cells.

- [ ] **Step 1: Write the failing tests** in `chains.rs`'s `tests`:

```rust
#[test]
fn aic_with_als_enters_on_one_digit_and_leaves_on_another() {
    // r1c5 {2,3,7} and r1c6 {2,7} are an ALS in row 1. If r1c1 {1,2}
    // isn't 1 it's 2, so the ALS has no 2 and holds 3 and 7: r1c5 is 3.
    // Then r5c5 {1,3} isn't 3, so it's 1. r1c1 or r5c5 is 1, and r5c1
    // sees both. r8c1 and r5c9 keep column 1 and row 5 from pairing.
    let grid = staged(&[
        (idx(0, 0), &[1, 2]),
        (idx(0, 4), &[2, 3, 7]),
        (idx(0, 5), &[2, 7]),
        (idx(4, 4), &[1, 3]),
        (idx(4, 0), &[1, 9]),
        (idx(7, 0), &[1, 8]),
        (idx(4, 8), &[1, 8]),
    ]);
    assert_eq!(grid.aic(), None, "no chain of single candidates does it");
    let step = grid.aic_with_als().unwrap();
    assert_eq!(step.technique, Technique::AicWithAls);
    assert_eq!(kinds(&step), [S, W, S, W, S]);
    assert_eq!(removals(Some(step)), [(idx(4, 0), 1 << 1)]);
}

#[test]
fn aic_with_als_links_an_als_through_a_row() {
    // A chain whose only link touching the ALS is the strong link in a
    // row between the ALS's cells where a digit fits and the one other
    // cell where it fits in that row.
    let (grid, want) = als_row_link_board();
    assert_eq!(removals(grid.aic_with_als()), want);
}

#[test]
fn aic_with_als_needs_an_als() {
    // aic_with_mixed_links's board has no ALS of two or more cells.
    assert_eq!(mixed_links_board().aic_with_als(), None);
}

#[test]
fn aic_with_als_clears_only_cells_seeing_all_of_an_als_end() {
    // A chain ending on an ALS node whose digit fits two of the ALS's
    // cells. A cell seeing both and the other end loses the digit; one
    // seeing only one of them keeps it.
    let (grid, cleared, kept, d) = als_end_board();
    let r = removals(grid.aic_with_als());
    assert!(r.contains(&(cleared, 1 << d)), "{r:?}");
    assert!(r.iter().all(|&(c, _)| c != kept), "{r:?}");
}
```

Factor `aic_with_mixed_links`'s cells into `fn mixed_links_board() -> Grid`. Stage `als_row_link_board() -> (Grid, Vec<(usize, u16)>)` and `als_end_board() -> (Grid, usize, usize, u8)` for the cases their comments name. Add `Technique::AicWithAls` to `chains_never_exceed_eleven_links`.

- [ ] **Step 2: Run them.** `cargo test -p tudoku-core --quiet aic_with_als`. Expected: compile error.
- [ ] **Step 3: Wire the variant in.** Enum and `ALL` last; `name`; `find`; `level_of` Zen; placeholder `lesson` and `gist`; the dealt-soundness list. `technique_list_is_complete` asserts `AicWithAls` is last.
- [ ] **Step 4: Implement ALS nodes and `aic_with_als`** as in Interfaces and spec section 4. A step marks an ALS node's cells on its digit (Key at an end, Other in the middle) and puts every cell of each ALS used in `pattern.cells`, so its notes show. A link inside an ALS joins one marked cell of each digit. The `why` names an ALS the way `Als::describe` does in `sets.rs` ("r1c5, r1c6 (2, 3, 7)"). Run the step 1 tests. Expected: PASS.
- [ ] **Step 5: Lesson and gist.** Write `lesson(AicWithAls)` and `gist(AicWithAls)`. The lesson takes AIC and ALS (from ALS-XZ) as read. It explains the ALS node, the strong link between two digits of one ALS (and why it holds), the strong link through a row, column or box, and the result. Run `--find-examples "AIC with ALS"`, add the line last, and re-find any example now taken over.
- [ ] **Step 6: Library, app test and README.** In `core/src/library.rs` tests, `turn(DeathBlossom, 1)` is `AicWithAls`, and add `turn(AicWithAls, 1) == AicWithAls` and `place(AicWithAls) == 43` (`place(DeathBlossom)` stays 42). In `src/app.rs`'s test at ~line 2006, the stays-on-the-last-lesson check uses `Technique::AicWithAls` in place of `DeathBlossom`. Map counts become `[3, 6, 13, 11, 10]`. In the README, add AIC with ALS to Zen and change 42 to 43.
- [ ] **Step 7: Full tests, clippy, fmt.** Expected: 295 passed.
- [ ] **Step 8: Commit**

```bash
git add core/src src README.md
git commit -m "AIC with ALS: an AIC may pass through an almost locked set, with its lesson and example"
```

---

### Task 6: Check the build against the spike, and dealing time

**Files:**
- Modify: `docs/superpowers/spikes/2026-11-26-strategy-coverage/src/main.rs` (a `built` mode)
- Create: `docs/superpowers/spikes/2026-11-26-strategy-coverage/results/built-200k.txt`
- Modify: `docs/superpowers/spikes/2026-11-26-strategy-coverage/README.md` (the new mode and its result)

**Interfaces:**
- Consumes: tudoku-core's `Technique::ALL` (now 43), `Grid::next_step`, `Effect`.

- [ ] **Step 1: Add the `built` mode.** `cargo run --release -- 200000 built` grades the spike's 200,000 puzzles with tudoku's own `next_step`. It checks every elimination and placement against the solution, and prints the count of wrong ones (zero expected). It also prints how many puzzles still stall, and, for each of the four new strategies, the number of puzzles where it fired and where it was the hardest step.
- [ ] **Step 2: Run it and compare** with the spec's Verification targets. Wrong steps: 0. Still stalling: about 1,485. Hidden Rectangle fires in about 17,930, Grouped X-Chain in about 3,005, 3D Medusa in about 19,983 (each measured alone, so later strategies may fire somewhat less with the others in). A count more than 10% from its target needs an explanation in `results/built-200k.txt` before going on: why the built detector finds something different, and why that's right.
- [ ] **Step 3: Dealing time.** Run `cargo build --release` and then `./target/release/tudoku --offline-check` three times. Before this work, Zen's median was 2–4 ms, Master's 2–4 ms and Hard's 1–2 ms. Every level must stay within a few milliseconds. Record the three runs at the end of `results/built-200k.txt`.
- [ ] **Step 4: Full tests, clippy, fmt** (the spike isn't in the workspace; build it once with its own `cargo build --release` to be sure it compiles).
- [ ] **Step 5: Commit**

```bash
git add docs/superpowers/spikes/2026-11-26-strategy-coverage
git commit -m "Spike: check the built strategies against the measurements, and dealing time"
```

- [ ] **Step 6: For the owner's read.** Print the four new lessons and gists, plus the Remote Pair and Simple Colouring lessons with "cluster", as plain text in the final report. The owner reads lessons closely and may edit wording.
