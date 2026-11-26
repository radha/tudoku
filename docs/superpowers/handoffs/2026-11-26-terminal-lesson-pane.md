# Handoff: the terminal's lesson pane after the clearer lessons

For an agent who has seen neither repo. Do this work in `/home/radha/projects/tudoku`
on the branch `clearer-lessons` (already checked out).

## Why

The owner found the lessons hard to follow. They were rewritten in the shared
engine (`core/`, crate `tudoku-core`) as clear, complete explanations, and so
they are now longer than the terminal's lesson pane can hold. The terminal
must show them whole by letting the pane scroll, and show the example's three
stages the way the Android app (Gridsage) does.

The design, including the writing rules for the lessons:
`/home/radha/projects/sudokututor/docs/superpowers/specs/2026-11-26-clearer-lessons-design.md`.
Its "Writing rules" section (section 2) is what anyone editing a lesson must
follow. Section 4 describes Gridsage's scrolling steps window.

## What changed in the engine (already done, do not redo)

`core/src/tutor/lessons.rs`:

- `Lesson` is now three lists, `setup`, `logic`, `result` (each a
  `&'static [&'static str]`), plus `roles: (&str, &str)`. There is no `.steps`
  field any more.
- `Lesson::steps() -> Vec<&'static str>`: every step in order, setup then logic
  then result.
- `Lesson::stage_steps(stage: u8) -> Range<usize>`: indices into `steps()` for a
  stage (0 setup, 1 logic, 2 or more result).
- `pub const STAGES: u8 = 3`. The terminal's own `EXAMPLE_STAGES` in
  `src/app.rs:135` is also 3; keep them equal (consider defining one from the
  other).
- All 39 lessons are rewritten: about a dozen steps at most, with no cap on steps; do not depend on any count. Lessons
  are a graded path in `Technique::ALL` order (each explains what is new and
  takes earlier lessons as read). Role labels (`roles`) are at most 17
  characters. The wording may still get small owner edits; the shape and API
  will not change, so never depend on exact text or exact step counts.
- Which stage shows what on the example board (from the spec): stage 0 the
  setup, no chips yet; stage 1 the logic, adds the coloured chips and links;
  stage 2 the result, adds what is removed (struck) or placed.

The terminal's only change so far is `.steps` to `.steps()` so it compiles.

## What fails in the terminal now

Run `cargo test --workspace --no-fail-fast 2>&1 | grep -E "FAILED|panicked"`
(plain `cargo test` at the root skips `tudoku-core`). Four tests fail, all in
`src/ui/tutor.rs`, all because they assume a lesson fits the pane:

- `lesson_text_fits_the_pane` (assert at ~line 822): caps a lesson at 3 to 5
  steps and requires steps, legend, keys and spacing to fit within
  `BOARD_H - 3` rows at `TEXT_W`. A long lesson now runs far more rows than that (measure; do not assume a figure).
- `explain_shows_the_example_not_your_game` (~1327): wants every step of
  Pointing in the pane at once. A scrolling pane cannot show them all.
- `explain_fits_the_minimum_terminal` (~1439): wants every step of every
  lesson, uncut, at the minimum terminal size, for every technique.
- `the_legend_lists_every_digit_and_fits_the_smallest_pane` (~1220): at the
  minimum size long steps are cut with "…", and then the legend no longer fits
  under them.

Underlying code that causes the cutting:

- `src/ui/tutor.rs:292` `put_keys`: if text lines exceed the pane's inner
  height minus the key rows, it truncates the lines and replaces the last
  with a lone "…". For a lesson this silently drops the legend and the end of
  the steps. This is the behaviour to replace for lessons.
- `src/ui/tutor.rs:338` `draw_lesson`: builds one flat `Vec<Line>` of all
  numbered steps (`lesson.steps()`, each wrapped at `TEXT_W`, a blank line
  after each), then `legend(...)`, then calls `put_keys`. No stage awareness.
- `src/ui/tutor.rs:85` `cut` also ends text in "…", but is used only for the
  tutor's step-reason text (ShowMe/Explain without an example), not for
  lessons. Leave it.

## What to build

1. **A lesson pane that scrolls.**
   - Keep the keys and the legend pinned and scroll only the numbered steps
     between them (or scroll the step block with the legend kept in view; your
     choice, but the keys and the legend must always be visible, and nothing
     may be cut with "…").
   - Scroll by keyboard and mouse wheel. Show that more is above or below
     (for example a faded or marked edge, or "↑ more" / "↓ more" in the muted
     colour) so a reader knows to scroll.
   - A stage change brings that stage's first step into view; opening a new
     lesson (or entering Explain) starts at the top; an overlay (help)
     keeps the place. Gridsage does all three.
   - Scroll state belongs on `App` (a number, reset where the lesson or the
     Explain stage starts). The places that change the lesson: `browse` and
     `step_example` in `src/app.rs` (`step_example` at 817, `browse` just after), `ask_tutor`
     (`src/app.rs:768`, sets `Explain { stage: 0 }`).
2. **Each stage lights its own steps**, as Gridsage does. `draw_lesson`
   currently receives no stage. Pass it (the callers are `draw_explain` at
   `src/ui.rs:1219`, which already has `stage`, and, through it, both the
   tutor's Explain and the library lesson). Use
   `lesson.stage_steps(stage)`: the current stage's steps are drawn in full
   ink with their numbers in the accent colour; the other stages' steps are
   dimmed (muted), not hidden, since the reader scrolls through all of them.
3. **The header names the stage.** `explain_header`
   (`src/ui/tutor.rs:443`) currently prints "step N of 3". Change to
   `Pointing  ·  the setup   ← → steps through it` with the names
   "the setup", "the logic", "the result" (Gridsage's `STAGE_NAMES`). It is
   used by both the tutor Explain and the library (`src/ui/library.rs:58`);
   several tests assert the old text ("step 3 of 3" at ~1299 and "step 1 of 3"
   at ~1423 in `tutor.rs`, "step 2 of 3" at ~287 in `src/ui/library.rs`);
   update them.
4. **Rewrite the fit tests as "scrolls, never cuts".** For every technique at
   `MIN_W` x `MIN_H` and also at a larger terminal:
   - no "…" appears in the pane;
   - scrolled to the top, step 1 shows; scrolled to the end, the last step
     shows; stepping through the stages with the scroll following puts each
     stage's first step on screen;
   - the legend and the key lines are on screen at every scroll position;
   - every wrapped line is at most `TEXT_W` wide, every role label at most 17
     characters (`3 + 1 + label <= TEXT_W`), and the lesson's whole text is
     reachable by scrolling (concatenate the pages and compare to
     `steps()`);
   - no lesson is capped: do not reintroduce a step-count limit. Remove the
     3 to 5 step assertion from `lesson_text_fits_the_pane`.
   `explain_shows_the_example_not_your_game` should keep what it is about (the
   EXAMPLE badge, the violet frame, the board unselectable, no `Select`
   hits) and check the first step, not all of them.

## Limits you work within

- `TEXT_W = PANEL_W - 4 = 21` columns (`src/ui/tutor.rs:29`; `PANEL_W` is
  `src/ui.rs:92`). The pane is `PANEL_W` x `BOARD_H` (37 rows,
  `src/ui.rs:77`), border and margin included, so the inner text height is
  about 35 rows, minus the pinned legend and the key lines.
- The minimum terminal is 103 x 39 (`MIN_W`, `MIN_H`, `src/ui.rs:101-102`).
  You cannot widen the pane or let the board give way as Gridsage does: the
  board is fixed, so the answer here is scrolling alone.
- The pane's keys come from `EXPLAIN_KEYS` (`src/ui/tutor.rs:138`, the
  tutor) and `LIBRARY_KEYS` (the library). `put_keys` registers each as a
  click target and `draw_footer` (`src/ui.rs:1195`) repeats them under the
  board. If you add a scroll key line to these, update both and the
  tests that look for the key text (for example `"← →  step"`,
  `"Esc  back to solving"`).
- Legend: `legend()` in `src/ui/tutor.rs:378` and `words::legend` in
  `core/src/tutor/words.rs:82`. It is one line per role, a chip then a label,
  wrapped under the chip when long. It must stay on screen.
- Mouse: `src/main.rs:309` handles only a left-button press by looking up
  `ui::hit_at(&hits, col, row)` among click rectangles (`Vec<Hit>` built each
  frame). The terminal is put in mode `?1000h ?1006h` (`MOUSE_ON`,
  `main.rs:39`), which reports button presses including the wheel but not
  motion. Add `MouseEventKind::ScrollUp` / `ScrollDown` handling in the event
  loop, produce an action (a new `Action` variant, for example
  `ScrollLesson(i8)`) when the pointer is over the lesson pane, and
  apply it in `App::apply`. The pane's rectangle is known when drawing; either
  register a hit for it or keep it on a small shared value. Update the
  comment above `MOUSE_ON`, which says only left presses are used. Dragging
  is not available in this mouse mode and is not needed.

## Keys already taken (you pick the scroll keys)

In an Explain stage or a library lesson:

- `←` / `h` and `→` / `l`: step the example's stage (`ExampleStep`;
  `library_key` at `src/app.rs:218` for the library, `base_key` at `src/app.rs:366` for the tutor).
- Library lesson: `↑` / `k` and `↓` / `j`: the previous or next technique
  (`LibraryTurn`), `Esc` back to the map, `?` / `F1` help.
- Tutor Explain (game screen): `t` goes to "show me in my game", `a` applies,
  `Esc` closes the tutor, `d` levels, `m` menu, `N` new game, `p` pause,
  `?` / `F1` help; digits, `n`, `u`, `r`, `R`, `x`, `e`, `0`, Backspace and
  Delete are swallowed while explaining (the board belongs to the example).
- Always: `q` / `Q` quit; `Ctrl+C`, `Ctrl+Q`, `Ctrl+Z`, `Ctrl+R`, `Ctrl+Y`.
- Free: `PageUp`, `PageDown`, `Home`, `End`, `Space`, `b`, `J`/`K`, `g`/`G`,
  `Tab`, and the number keys while in the library lesson (in the tutor's
  Explain they are swallowed, so they could be used there but would differ).

Note `↑ ↓` / `j k` already mean "other techniques" in the library, so scroll
must not use them there. PageUp/PageDown (a page of the steps window each) with
Home/End (top, bottom) are the obvious candidates and work the same in the
tutor and the library. Whatever you choose:

- add the keys to `base_key` and `library_key` in `src/app.rs`;
- show them in the pane's key list and the footer (mind `TEXT_W`: keys
  line up at column 5 unless the text would run off the pane);
- add them to the Help popup (`draw_help`, `src/ui.rs:655`; its rows are
  tested by snapshot-like assertions around `ui.rs:1576`, and it must still
  fit its popup: `popup(frame, area, 56, lines.len() as u16 + 2, ...)`);
- keep the Help text and the key list in agreement.

## Reference: how Gridsage did it

Repo `/home/radha/projects/sudokututor`, branch `clearer-lessons`. Its UI is
a different toolkit, so read these for the behaviour, not to copy code.

- Commit `8309fef` (the steps window), `src/ui/tutor.rs`: `StepsView`,
  `steps_view`, `example_layout`, `draw_lesson_text`, `STAGE_NAMES`
  (`"the setup"`, `"the logic"`, `"the result"`). Steps are at one size; the
  board gives way until every step fits or 8 lines show; the legend stays
  put; each stage lights its own steps via `lesson.stage_steps(stage)`; the
  window's edges fade to show there is more.
- Commit `13a5c2f` (scrolling), `src/app/library.rs`: `Scrolling::Steps`,
  `follow_steps`, `steps_shown`. A drag in the window scrolls (with fling);
  a stage change brings its first step into view; a new lesson or Explain
  starts at the top; an overlay keeps the place.

The behaviours you must match are the lit stage, the stage name, scrolling
that follows the stage, starts at the top, and keeps the place under an
overlay. The 8-line minimum and the board giving way do not apply here.

## How to check

1. `cargo test --workspace --no-fail-fast` passes, all of it, including the
   four tests above (rewritten, not deleted or `#[ignore]`d).
2. `cargo clippy --workspace --all-targets -- -D warnings` is clean, and
   `cargo fmt --check`.
3. Run the app in a terminal exactly 103 x 39 (`cargo run`; title menu, `6`
   for the library, Enter on a technique; also a game, `t` three times to
   reach a tutor Explain stage). For the longest lessons check: the whole
   text is reachable, no "…", the legend and keys never leave the screen, the
   wheel and your keys scroll, the stage change brings its step into view, a
   new lesson starts at the top, and opening Help and closing it keeps the
   place.

   To find the longest lessons, compute the wrapped row count of each
   `lesson(t).steps()` at `TEXT_W` in a throwaway test (the longest runs well past the pane;
   the owner may still adjust the text).

## Branch rule

Work and commit on `clearer-lessons`. When every test passes, fast-forward
`main` to it (`git checkout main && git merge --ff-only clearer-lessons`).
Never rebase or squash this branch and never rewrite its commits:
Gridsage pins `tudoku-core` to a commit on this branch by hash, and only a
fast-forward keeps that commit reachable on `main`.
