# Practice-deal rates spike (2026-12-08)

Throwaway counters behind `../../specs/2026-12-08-practice-deal-design.md`:
how often each of the 43 strategies turns up in a puzzle dug the way
`deal.rs` digs them (Easy: 50 holes; every other level: dug to minimal),
using tudoku-core's public API. Same seeds as the 2026-11-26 coverage spike
(`7 * 1_000_000_007 + i`; Easy-dug puzzles start at `i = 900_000_000`).
Not product code.

    cargo run --release --bin practice-rates -- 200000   # hardest step
    cargo run --release --bin used -- 200000             # used, puzzle at the strategy's level
    ANY=1 cargo run --release --bin used -- 200000       # used, puzzle at any level

Results from 2026-12-08 (8 threads, about 30 s each) are in `results/`:

- `hardest-200k.txt`: the strategy is the puzzle's hardest step; also the
  mean time of one attempt (dig + full grade, one thread): 1.08 ms.
- `used-same-level-200k.txt`: the solve uses the strategy and the puzzle's
  hardest step is at the strategy's level (the reading the owner picked).
- `used-any-level-200k.txt`: the solve uses the strategy, any level.

Easy strategies are counted over 50,000 Easy-dug puzzles, the rest over
200,000 dug to minimal.

## Candidates for the next round (`src/bin/candidates.rs`)

The owner's shortlist for the next strategies (UR type 6, extended unique
rectangle 2x3, unique loop, BUG+2 and up, Franken fish), bolted onto
tudoku's 43 from outside with the 2026-11-26 coverage spike's harness, each
alone at its proposed place: UR type 6 in Hard before Swordfish, BUG+n
before Jellyfish (after BUG+1), the rest at the end of Master. Definitions
are in the file's header.

    cargo run --release --bin candidates -- rates 200000   # results/candidates-200k.txt
    cargo run --release --bin candidates -- times          # results/candidates-times.txt
    cargo run --release --bin candidates -- presence 5000  # sanity check

- `candidates-200k.txt`: per candidate, wrong removals (none), puzzles that
  use it at its level and at any level, stalled puzzles unlocked, level
  changes, puzzles by variant, and how often one later tudoku step makes the
  same removals (a lower bound: only each later strategy's first step is
  checked).
- `candidates-bugn-200k.txt`: BUG+n right after BUG+1 and at the end of
  Master, with how many games each existing strategy is used in at its
  own level before and after (the builder check's question).
- `candidates-times.txt`: a practice search simulated with this harness
  (slower than tudoku's grader, which stops at the level's ceiling), with
  five tudoku strategies for calibration against `practice-times.txt`.
- `presence`: every detector finds its pattern along tudoku's own solves
  (UR type 6 in 13% of 5,000 puzzles) with no wrong removals; UR type 6 is
  just never the first step. Locked in both rows is an X-Wing: X-Wing fires
  first if it removes anything, and if it doesn't, the digit is locked in
  both columns too, which is a Hidden Rectangle (HoDoKu notes each type 6
  comes with two).

After the build, `cargo run --release --bin practice_times` times the real
`deal::Search` for every strategy (median and slowest of five) on the
owner's Mac, 8 cores, with other apps busy (load average 4-8):
`results/practice-times.txt`. Everything but Sue de Coq comes back in a
median of 1.2 s or less (Hidden Quad 1.19 s, Death Blossom 0.93 s, Remote
Pair 0.66 s); Sue de Coq takes a median of 13 s, slowest 23 s.

`built.rs` snapshots today's solver so the next three strategies (BUG+n,
Extended Rectangle, Unique Loop) can be checked against it. `snapshot N PATH`
solves puzzles `0..N` (same seeds, tudoku's own `next_step` loop, 8 threads)
and writes each one's level (0-4, 5 if it stalls), the techniques used (keyed
by name, so new variants renumbering the enum change nothing) and a hash of
the first k steps for every k. `check N PATH` grades again and reports wrong
removals by the new strategies, puzzles whose steps before their first new
step changed, changes in level, used techniques or step hash for puzzles that
use none, and the Zen-to-Master moves and Master strategy counts before and
after. `deal-times` times 300 seeded `deal::deal` calls per level and prints
median and p95. `target/before-200k.bin` was taken on the commit before the
three strategies were added (Task 2 of the plan); `results/deal-times-before.txt`
is the matching timing.

With the three strategies built (46 in all), the same three measurements
were repeated on 2026-12-09. `results/built-200k.txt` is `check 200000`
against the snapshot: no wrong removals, no earlier step changed, and no
level, `used` or step hash changed for the 198,782 puzzles that use none of
the three; a puzzle that uses two of them counts under both.
`results/deal-times-after.txt` is `deal-times` on the built solver, to set
beside `deal-times-before.txt`. `results/practice-times-46.txt` is
`practice_times` on the built solver, to set beside `practice-times.txt`.
