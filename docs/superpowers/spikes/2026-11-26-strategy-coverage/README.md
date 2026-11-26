# Strategy coverage spike (2026-11-26)

Throwaway code that bolted candidate strategies onto tudoku's solver from
outside, through tudoku-core's public API, to count what each would change.
It is the reference for the measurements in
`../../specs/2026-11-26-four-strategies-design.md`. It is not product code:
its detectors are sound (every elimination is checked against the known
solution) but written for counting, not for showing a step.

It digs the same 200,000 puzzles as `deal.rs` does for the harder levels
(seed `7 * 1_000_000_007 + i`, dug to minimal) and grades each with
tudoku's 39 strategies plus the candidates.

    cargo run --release -- 200000            # each candidate alone, vs the 39
    cargo run --release -- 200000 beyond     # extensions, on what still stalls
                                             # after HR + GXC + Medusa (trap+wrap)
    cargo run --release -- 200000 beyond als # just the AIC-with-ALS variants
    cargo run --release -- 200000 built      # tudoku's own solver, after the build

Results from 2026-11-26 are in `results/`:

- `spike-200k.txt`: each candidate alone (fires in, stalled unlocked, level
  changes), and the Y-Wing check against tudoku-style ALS-XZ.
- `beyond-200k.txt`: generalisations on the 3,484 puzzles still stalled.
- `als-rules-200k.txt`: AIC with ALS under each link rule, with and without
  group nodes.
- `built-200k.txt`: the four strategies as built, graded by tudoku's own
  solver and checked against the solution, compared with the targets, and
  dealing times.

A full run takes about two minutes on 16 threads.
