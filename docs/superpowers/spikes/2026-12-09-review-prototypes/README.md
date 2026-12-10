# Review prototypes, 2026-12-09

Reference diffs from the full code review
(`docs/superpowers/specs/2026-12-09-code-review-findings.md`), against
commit `5b09c58`. They are measurement prototypes with instrumentation
still in them. Read them for the algorithm; do not apply them as patches.
`docs/superpowers/plans/2026-12-10-review-solver-speed.md` says which
hunks to take and which to leave.

- `finders.diff` — P1 (`chained_pairs`), P3 (`finned_fish`), P4
  (`hidden_single`), P5 (`empty_rectangle`), P6 (`wxyz`).
  Leave out: the `CNT`, `PROF_NS`, `PROF_CALLS`, `PROF_HITS` counters,
  `set_explain`, `pub mod fish`, the timing wrapper in `easiest`, and
  `digit_positions` with its two uses in `locked` and `hidden_subset`
  (measured: no change).
- `rectangles-chains-colouring.diff` — P2 (`rectangle`), P7 (`link_all`),
  P8 (`trap`). Leave out: `chain_profile`, the `review_tests`,
  `review_vacuity` and `review_loops` modules, `review_shapes`. The
  prototype leaves the old `node_for` method and the `add_als` `HashMap`
  in place; the plan removes them.

With all of these in, the 212 engine tests passed (including
`chain_steps_are_unchanged` and `deal_is_unchanged_for_a_seed`) and grades
were identical on 30,000 seeded puzzles.

Delete this folder once the speed plan is done.
