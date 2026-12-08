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

After the build, `cargo run --release --bin practice_times` times the real
`deal::Search` for every strategy (median and slowest of five) on the
owner's Mac, 8 cores, with other apps busy (load average 4-8):
`results/practice-times.txt`. Everything but Sue de Coq comes back in a
median of 1.2 s or less (Hidden Quad 1.19 s, Death Blossom 0.93 s, Remote
Pair 0.66 s); Sue de Coq takes a median of 13 s, slowest 23 s.
