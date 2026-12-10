# Review Solver Speed-ups Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make grading about a fifth faster by reordering and tightening eight finders (findings P1-P8), and let a practice search skip puzzles that cannot contain a rare pattern (P9), without changing a single step the solver finds.

**Architecture:** Each finder keeps its signature and its result; only the order of its checks and its data shapes change (masks and fixed arrays for `Vec`s, cheap tests before dear ones). A harness outside the repo hashes every step, every direct find and every grade before and after, so "nothing changed" is checked, not argued. Reference prototypes exist for P1-P8; they carry instrumentation and are read, not applied.

**Tech Stack:** Rust 2024, `tudoku-core` only (`core/src/logic/`, `core/src/deal.rs`). Release profile: fat LTO, one codegen unit, `x86-64-v2`. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-09-code-review-findings.md` (section "P: performance"). Prototypes: `docs/superpowers/spikes/2026-12-09-review-prototypes/` and its README.

## Global Constraints

- Line numbers are as of commit `5b09c58`; find code by the function named.
- Work on branch `review/solver-speed`, cut after the bug-fix plan has merged (or from its branch). One commit per task. Do not push or merge without the owner's say-so.
- Gate after every task, all clean: `cargo test --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo fmt --all --check`.
- No finder may change what it finds. After every task the harness's `steps`, `finds` and three `grades` hashes equal the baseline's. A task that changes any hash is wrong, however fast.
- `chain_steps_are_unchanged` (its `DIGEST`) and `deal_is_unchanged_for_a_seed` pass unchanged; no task edits either constant. Task 10 is the one exception for nothing: it must not change `deal`, only `practice`.
- Do not add the things the spec lists under "Tried and rejected".
- Take nothing from the prototypes that the README says to leave out: no counters, no `set_explain`, no `pub mod fish`, no `digit_positions`, no review test modules.
- Timing is measured on a quiet machine, release build, best of three runs. A task whose own finder does not get faster is dropped, not committed, unless it also makes the code shorter.
- Never run the `tudoku` binary without `XDG_DATA_HOME` set to a temporary directory.
- Commit messages carry the before and after µs per puzzle, and end with the session's attribution trailer.

## Review Focus

Inputs the dealt-puzzle tests do not reach, each pinned by the harness or a test in the task named:

1. Player notes that disagree with the solver's candidates (digits crossed out that still fit, pair marks only): the tutor runs finders on these. The harness's `finds` hash runs every finder on states with a seeded 5% of candidate bits cleared. (Task 1, checked in every task.)
2. A finder asked directly out of solve order (`find(t)` for the library's examples and practice grading), where easier patterns are still on the board. The `finds` hash asks all 46 at each sampled state. (Task 1.)
3. A filled cell: P2 drops the `values` test because a filled cell has no candidates. A test pins that `Grid::with_candidates` guarantees it. (Task 3.)
4. Conjugate pairs that share a cell, and a house that is both first and second kind (Skyscraper takes rows or columns for both). (Task 2, by the `finds` hash and the existing staged tests.)
5. A practice search after it widens to every level: the prefilter must hold there too, since it argues from solve order, not from the level. (Task 10's soundness test grades at the full ceiling.)

---

### Task 1: The harness and the baseline

Nothing in the repo changes in this task.

**Files:**
- Create, outside the repo, in this session's scratch directory: `grade-bench/Cargo.toml`, `grade-bench/src/main.rs`, `grade-bench/baseline.txt`

- [ ] **Step 1: Write the harness.** `Cargo.toml`: package `grade-bench`, edition 2024, an empty `[workspace]`, `tudoku-core = { path = "/home/radha/projects/tudoku/core", default-features = false }`, `rand = "0.10.4"`, and a `[profile.release]` with `lto = "fat"`, `codegen-units = 1`. Build with `RUSTFLAGS="-C target-cpu=x86-64-v2"` and `CARGO_TARGET_DIR` inside the scratch directory.

```rust
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use std::time::Instant;
use tudoku_core::deal::{Difficulty, Progress, Search};
use tudoku_core::logic::{self, Grid, Technique};
use tudoku_core::sudoku::{self, Board, CELLS};

fn fnv(h: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *h = (*h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
    }
}

fn puzzles(n: usize) -> Vec<Board> {
    let mut rng = StdRng::seed_from_u64(12345);
    (0..n)
        .map(|_| {
            let solution = sudoku::full_solution(&mut rng);
            sudoku::dig(&solution, CELLS, &mut rng)
        })
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("practice") {
        // practice <technique name> <runs>: median and p90 seconds.
        let t = Technique::from_name(&args[2]).expect("a technique name");
        let runs: usize = args[3].parse().unwrap();
        let mut secs: Vec<f64> = (0..runs)
            .map(|_| {
                let started = Instant::now();
                let search = Search::start(t);
                loop {
                    match search.poll() {
                        Progress::Found(_) => break started.elapsed().as_secs_f64(),
                        Progress::Failed => panic!("the search failed"),
                        Progress::Waiting => std::thread::sleep(std::time::Duration::from_millis(1)),
                    }
                }
            })
            .collect();
        secs.sort_by(f64::total_cmp);
        println!("{} median {:.3}s p90 {:.3}s", t.name(), secs[runs / 2], secs[runs * 9 / 10]);
        return;
    }

    // Every step of 2,000 solves, explanation and picture included.
    let mut steps = 0xcbf2_9ce4_8422_2325u64;
    // Every finder asked directly, on solver states and on thinned notes.
    let mut finds = 0xcbf2_9ce4_8422_2325u64;
    let mut noise = StdRng::seed_from_u64(777);
    for (p, puzzle) in puzzles(2_000).iter().enumerate() {
        let mut grid = Grid::new(puzzle);
        let mut n = 0;
        while let Some(step) = grid.next_step() {
            fnv(&mut steps, format!("{step:?}").as_bytes());
            if p < 300 && n % 10 == 0 {
                let mut thin = *grid.cands();
                for mask in &mut thin {
                    for d in 1..=9 {
                        if noise.random_range(0..20) == 0 {
                            *mask &= !(1 << d);
                        }
                    }
                }
                let thinned = Grid::with_candidates(grid.values(), &thin);
                for &t in Technique::ALL {
                    fnv(&mut finds, format!("{:?}", grid.find(t)).as_bytes());
                    fnv(&mut finds, format!("{:?}", thinned.find(t)).as_bytes());
                }
            }
            grid.apply(&step);
            n += 1;
        }
    }
    println!("steps hash {steps:#018x}");
    println!("finds hash {finds:#018x}");

    let dug = puzzles(30_000);
    let last = *Technique::ALL.last().unwrap();
    for (name, ceiling) in [
        ("hard", Difficulty::Hard.ceiling()),
        ("master", Difficulty::Master.ceiling()),
        ("full", last),
    ] {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let started = Instant::now();
        for puzzle in &dug {
            match logic::grade_within(puzzle, ceiling) {
                Some(g) => fnv(&mut h, format!("{:?}{}{}", g.hardest, g.steps, g.used).as_bytes()),
                None => fnv(&mut h, b"none"),
            }
        }
        let us = started.elapsed().as_secs_f64() * 1e6 / dug.len() as f64;
        println!("grades {name:<6} hash {h:#018x}  {us:.1} us/puzzle");
    }
}
```

Adjust only what the compiler demands (import paths, the `rand` 0.10 trait name for `random_range`, and `Technique::from_name` on a ceiling's name if `Difficulty::ceiling` is not public); the seeds, counts and what is hashed are fixed.

- [ ] **Step 2: Record the baseline.** On the untouched branch run the harness three times; save the output of the fastest run to `grade-bench/baseline.txt`. The five hashes must be the same in all three runs (if not, the harness is not deterministic: fix it before going on). Expect about 78, 140 and 530 µs per puzzle.

- [ ] **Step 3: Record practice baselines.** `grade-bench practice "hidden quad" 30`, `"hidden triple" 30`, `"Jellyfish" 30`; append to `baseline.txt`.

---

### Task 2: Skyscraper, 2-String Kite and Crane pair only the houses they can use (P1)

**Files:**
- Modify: `core/src/logic/single_digit.rs` (`chained_pairs` `:65-146`, and its three callers `skyscraper`, `two_string_kite`, `crane`)

**Interfaces:**
- `chained_pairs(&self, technique: Technique, first: Range<usize>, second: Range<usize>, join: impl Fn(..) -> Option<(Vec<usize>, usize)>) -> Option<Step>`: `first` and `second` are the house indices the first and second pair may come from. Skyscraper `0..BOXES` and `0..BOXES`; Kite `0..COLS` and `COLS..BOXES`; Crane `BOXES..3 * N` and `0..BOXES`.

- [ ] **Step 1: Read the reference.** `finders.diff`, the `single_digit.rs` hunks up to `empty_rectangle`.

- [ ] **Step 2: Implement.** Collect the digit's conjugate pairs once into a fixed `[(usize, [usize; 2]); 27]` over the union of the two ranges; loop the first pair over those in `first`, the second over those in `second`; skip `h1 == h2`; test `sees(a2, b1)` and that the four cells are distinct before calling `join`; only after `join` accepts, compute `seeing` from `SEEN[a1] & SEEN[b2]` less the two joined cells, filtered by the digit's candidates. Drop the per-digit `spots` scan.

- [ ] **Step 3: Check.** Run the gate, then the harness: all five hashes equal the baseline.

- [ ] **Step 4: Measure.** Hard and master µs per puzzle against the baseline (the review measured the three finders at 12.8 → 4.7, 6.5 → 2.2 and 8.5 → 3.7 µs per call).

- [ ] **Step 5: Commit.** `git commit -m "Skyscraper, Kite, Crane: pair only the houses each can use (hard N → M µs/puzzle)"`

---

### Task 3: Rectangles test the common digits before the boxes (P2)

**Files:**
- Modify: `core/src/logic/uniqueness.rs` (`rectangle` `:36-43`)
- Modify: `core/src/logic/mod.rs` tests (one test)

- [ ] **Step 1: Pin the invariant the change leans on.** Add test `a_filled_cell_has_no_candidates` in `core/src/logic/mod.rs`: for `Grid::new(&puzzle)` and for `Grid::with_candidates(&values, &[ALL_DIGITS; CELLS])` on the test board, every cell with a value has candidate mask 0. Run it: it must PASS before the change. If it fails, stop: keep the `values` test in `rectangle` and take only the reordering.

- [ ] **Step 2: Implement.** In `rectangle`, compute `common` first and return `None` unless it has two or more bits; then the box sort and the `spread != 2` test; drop the `values` test.

- [ ] **Step 3: Check.** Gate; harness hashes equal the baseline.

- [ ] **Step 4: Measure** (review: 11.4 → 2.4 µs per call, five calls per stuck state).

- [ ] **Step 5: Commit.** `git commit -m "Unique Rectangles: reject on common digits before sorting boxes (hard N → M µs/puzzle)"`

---

### Task 4: Finned fish decide on line masks before walking cells (P3)

**Files:**
- Modify: `core/src/logic/fish.rs` (`finned_fish` `:93-121`)

- [ ] **Step 1: Read the reference.** `finders.diff`, the `fish.rs` hunk. Take the mask precheck inside the `for cover in fin_covers(..)` loop; leave out the `CNT` static and the `union.count_ones()` test before the loop (measured: no change).

- [ ] **Step 2: Implement.** Before `fin_cells`: the base lines that have a spot outside `cover` (`finned`) must sit in one band of three lines, and some line of that band outside the base set must hold the digit in `cover` within the fins' chute. Only then run the existing cell code. Keep the existing box test: the precheck is necessary, not sufficient.

- [ ] **Step 3: Check.** Gate (the exhaustive `fin_covers` test and the staged finned tests must pass); harness hashes equal the baseline.

- [ ] **Step 4: Measure** master µs per puzzle (review: 12.0 → 7.1, 18.4 → 9.9, 23.4 → 11.8 µs per call for k = 2, 3, 4).

- [ ] **Step 5: Commit.** `git commit -m "Finned fish: rule a cover out on line masks before walking its cells (master N → M µs/puzzle)"`

---

### Task 5: Hidden single in one pass per house (P4)

**Files:**
- Modify: `core/src/logic/basic.rs` (`hidden_single` `:60-84`)

- [ ] **Step 1: Implement.** One pass over the house's cells keeping `once` and `twice` candidate masks (`twice |= once & m; once |= m;`), the idiom of `core/src/sudoku.rs:369-379`. The digits to try are `bits(once & !twice)`, lowest first, so the first hit is the one today's digit loop finds. The cell is the house's one cell with that candidate. Do not take `digit_positions` from the prototype.

- [ ] **Step 2: Check.** Gate; harness hashes equal the baseline.

- [ ] **Step 3: Measure** hard µs per puzzle (review: 346 → 87 ns per call, about 17 calls per puzzle).

- [ ] **Step 4: Commit.** `git commit -m "Hidden single: one pass per house (hard N → M µs/puzzle)"`

---

### Task 6: Empty Rectangle on masks (P5)

**Files:**
- Modify: `core/src/logic/single_digit.rs` (`empty_rectangle` `:152-252`)

- [ ] **Step 1: Read the reference**, the `empty_rectangle` hunks of `finders.diff`. The prototype leaves a dummy `let spots: Vec<usize> = Vec::new();` and a `let _ = &spots;`; neither survives.

- [ ] **Step 2: Implement.** Per digit, compute the 18 line conjugates once (`[Option<(usize, usize)>; 2 * N]`) and skip the digit when there are none. Per box, hold the digit's spots as the 9-bit `positions` mask; test the cross with a row mask (`0b111 << 3 * i`) and a column mask (`0b001_001_001 << j`), swapped for the second orientation: the spots must all lie on the cross, not all on its row and not all on its column. Move the two `format!`s for `rn` and `cn` inside the `why` closure. The `Role::Other` marks come from the box's cells that hold the digit: the same cells, in the same order, as `spots` gave.

- [ ] **Step 3: Check.** Gate; harness hashes equal the baseline. The `steps` hash covers the marks: if it differs, the mark order changed.

- [ ] **Step 4: Measure** (review: 7.5 → 3.9 µs per call).

- [ ] **Step 5: Commit.** `git commit -m "Empty Rectangle: box spots and the cross as masks, line pairs once per digit (hard N → M µs/puzzle)"`

---

### Task 7: WXYZ-Wing finds its one possible z first (P6)

**Files:**
- Modify: `core/src/logic/wings.rs` (`wxyz` `:245-295`)

- [ ] **Step 1: Read the reference**, the `wings.rs` hunk of `finders.diff`, less the four `CNT` lines.

- [ ] **Step 2: Implement.** Before the loop over z, find the digits of `union` whose holders do not all see each other (`loose`). Two or more: return `None`. Exactly one: it is the only z to try. None: try each digit as today. For the z in hand, the targets are the cells in the intersection of `SEEN` over the z-holding cells that have z as a candidate and are not one of the four; no `zcells` `Vec`, no walk of 20 peers. Keep the order of `targets` ascending by cell, as `peers(..)` filtered gave: check with the `steps` hash.

- [ ] **Step 3: Check.** Gate; harness hashes equal the baseline.

- [ ] **Step 4: Measure** master µs per puzzle (review: 25.5 → 15.7 µs per call).

- [ ] **Step 5: Commit.** `git commit -m "WXYZ-Wing: settle which digit can be z before looking for targets (master N → M µs/puzzle)"`

---

### Task 8: The chain link table as flat arrays (P7)

**Files:**
- Modify: `core/src/logic/chains.rs` (`Links` `:140-145`, `link_all` `:345-398`, `Graph::weak` and `Graph::strong` where they read `links`, `node_for`, the `HashMap` at `:217-222`)

**Interfaces:**
- `struct Links { strong: Vec<Node>, strong_at: Vec<u32>, weak: Vec<Node>, weak_at: Vec<u32> }` with `fn strong(&self, n: Node) -> &[Node]` and `fn weak(&self, n: Node) -> &[Node]`; node `n`'s links are `strong[strong_at[n]..strong_at[n + 1]]`.

- [ ] **Step 1: Read the reference**, the `chains.rs` hunks of `rectangles-chains-colouring.diff` up to `chain_profile`.

- [ ] **Step 2: Implement.** Bucket the extras by digit (`[Vec<(Cells, Node)>; 10]`) and look a node up by scanning its digit's bucket; for a single candidate use its three houses directly instead of filtering all 27; append each node's links to the flat arrays in the order they are added today (its own strong links, then house conjugates, then the links inside almost locked sets, sorted by source node and merged in at that node). Then finish what the prototype left: delete the old `node_for` method and the `HashMap` index in `link_all`; if the `HashMap` at `:217-222` (building the ALS nodes) can use the same per-digit buckets, do that and drop the `HashMap` import, otherwise leave it.

- [ ] **Step 3: Check.** Gate: `chain_steps_are_unchanged` must pass with its `DIGEST` untouched, which proves the link order is the same. Harness hashes equal the baseline.

- [ ] **Step 4: Measure** full-ceiling µs per puzzle (review: Grouped X-Chain 84 → 49 µs per call, AIC with ALS 805 → 715).

- [ ] **Step 5: Commit.** `git commit -m "Chains: the link table as flat arrays, extras looked up by digit (full N → M µs/puzzle)"`

---

### Task 9: Simple Colouring's trap as a mask expression (P8)

**Files:**
- Modify: `core/src/logic/colouring.rs` (`trap` `:176-189`)

- [ ] **Step 1: Implement.** The targets are the digit's spots, less both colours' cells, that lie in the union of `SEEN` over one colour and in the union of `SEEN` over the other; ascending by cell as today. See the `colouring.rs` hunk of `rectangles-chains-colouring.diff`.

- [ ] **Step 2: Check.** Gate; harness hashes equal the baseline.

- [ ] **Step 3: Measure** (review: 9.4 → 7.5 µs per call, 0.4% of finder time). This one is kept for being shorter even if the total does not move.

- [ ] **Step 4: Commit.** `git commit -m "Simple Colouring: trap targets from masks"`

---

### Task 10: A practice search skips puzzles that cannot hold the pattern (P9)

The idea is unmeasured; this task measures it and keeps only what pays.

**Files:**
- Modify: `core/src/deal.rs` (`try_practice` `:172-187`, new `could_use`, tests)

**Interfaces:**
- Produces:
  ```rust
  /// Whether a puzzle could need `t`, from its givens alone. Cheap, and
  /// never false for a puzzle whose solve uses `t`: in solve order a
  /// hidden triple only fires in a house with seven or more empty cells
  /// and a hidden quad in one with nine (fewer, and the other cells form
  /// a naked set tried first), and a Jellyfish needs a digit with eight
  /// or more unplaced lines (fewer, and the smaller fish the other way
  /// was tried first).
  fn could_use(t: Technique, puzzle: &Board) -> bool;
  ```
  `HiddenTriple`: some house has at most 2 givens. `HiddenQuad`: some house has no givens. `Jellyfish`: some digit is given at most once. Every other technique: `true`.
- `try_practice` calls it after `dig` and returns `None` before grading when it is false.

- [ ] **Step 1: Write the soundness test** `a_puzzle_that_uses_a_strategy_could_use_it` in `core/src/deal.rs`: 3,000 seeded puzzles (`dig` with `Difficulty::Master.holes()`), graded at the full ceiling; for `t` in `[HiddenTriple, HiddenQuad, Jellyfish]`, `grade.uses(t)` implies `could_use(t, &puzzle)`. Assert at least one puzzle used a hidden triple, so the test is live. It fails to compile until `could_use` exists.

- [ ] **Step 2: Implement `could_use` and the call.**

- [ ] **Step 3: Run the test and the gate.** `deal_is_unchanged_for_a_seed` passes untouched (`deal` does not call `could_use`).

- [ ] **Step 4: Check the rare two at scale.** In the scratch harness directory, a one-off run over 200,000 seeded puzzles graded at the full ceiling: count puzzles that use a hidden quad or a Jellyfish, and assert `could_use` holds for every one. Also print, for each of the three techniques, the share of puzzles `could_use` rejects.

- [ ] **Step 5: Measure.** `grade-bench practice` for the three techniques, 30 runs each, against Task 1's baselines.

- [ ] **Step 6: Keep what pays.** Keep a technique's arm only if it rejects at least a quarter of puzzles and the median search time falls by at least a fifth; delete the others and their lines of the doc comment. If none pays, revert the task and say so.

- [ ] **Step 7: Commit.** `git commit -m "Practice deals: skip grading a puzzle whose givens rule the pattern out (hidden quad median N → M s)"`

---

### Task 11: Wrap up

- [ ] **Step 1: Final numbers.** Run the harness three times on the branch tip; the five hashes equal the baseline; record best-of-three µs per puzzle for hard, master and full beside the baseline's.
- [ ] **Step 2: Soundness.** `cargo test -p tudoku-core every_detector_is_sound` passes.
- [ ] **Step 3: Remove the prototypes.** `git rm -r docs/superpowers/spikes/2026-12-09-review-prototypes` if tracked, else delete the folder. Commit: `git commit -m "Remove the review prototypes: the speed-ups are in"`.
- [ ] **Step 4: Report to the owner:** the before-and-after table, which tasks were dropped for not paying, and the practice-search times for the three rare techniques.
