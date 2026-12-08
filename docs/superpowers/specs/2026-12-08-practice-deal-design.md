# Practice deal — design

Date: 2026-12-08. Status: agreed in conversation, short form (a small
change). Measurements in `../spikes/2026-12-08-practice-rates/`.

## Intent

The owner learns strategies from the Library and wants to practise the
one they just read in a real game. From the Library they ask for a deal
and get an ordinary game whose solve uses that strategy. Nothing special
happens after it's dealt: if they press `t`, the tutor behaves as it
always does, and at the right moment it names the strategy they picked.

This comes before adding new strategies (the next design), because it
works for all 43 at once. It also sets the test for new ones: "comes up in
games" now means "the practice deal finds a puzzle that needs it within a
second or two".

## What "a puzzle that uses strategy X" means (owner's pick)

The tutor's easiest-first solve, the grader's path in `Technique::ALL`
order, uses X at least once, and the puzzle solves by logic alone. The
puzzle's hardest step may be any strategy of X's level, including ones
after X: "it's alright to use the tutor for later strategies; the goal is
I get to practise the one I picked."

- **Own level first.** Accept a puzzle whose hardest step is at X's level.
- **Then harder levels.** If nothing turns up within about a second, also
  accept a harder level's puzzle. The tutor carries the player through the
  harder parts.
- **Digging** as `deal.rs` does for X's level: 50 holes for an Easy
  strategy, dug to minimal for any other.
- **The game's level** is the level of the puzzle's hardest step, as for
  any deal.

Considered and not picked: X as the puzzle's hardest step (everything else
comes earlier in the Library). It's stricter, but rare strategies get rarer
(Swordfish 1 in 1,124 against 1 in 289; Hidden Quad never in 200,000).

## Measurements (200,000 puzzles dug to minimal, 50,000 Easy-dug)

One attempt (dig plus full grade) takes 1.08 ms on one core of the owner's
Mac (8 cores). Most strategies turn up in 1 puzzle in a few hundred or
fewer at their own level. These are the rare ones:

| Strategy | 1 in N, own level | 1 in N, any level |
|---|---|---|
| Hidden Triple | 1,156 | 60 |
| Naked Quad | 1,639 | 421 |
| Finned Jellyfish | 7,143 | 606 |
| Death Blossom | 2,273 | 2,273 |
| Remote Pair | 3,390 | 2,857 |
| Jellyfish | 16,667 | 3,704 |
| Hidden Quad | 25,000 | 8,696 |
| Sue de Coq | 66,667 | 66,667 |

Across all cores, every strategy is expected in about a second or two,
except Sue de Coq: about 10 s on average here, sometimes 30 s or more, and
longer on a machine with fewer cores. The owner chose to let it search
(Esc stops it), with no special case.

## Goals

- `d` in the Library deals a practice puzzle for the strategy on screen:
  the open lesson, or the highlighted entry on the map.
- The search runs on every core (`std::thread::available_parallelism`)
  until one worker finds a puzzle or the player presses Esc. While it
  searches, a small note reads `Looking for a puzzle with <strategy>...
  Esc to stop`. Esc stops every worker and leaves the player where they
  were.
- The game is ordinary in every way: saved, offered as Continue, counted
  in best times, averages and streaks at its level (a solve without the
  tutor), with the tutor and the 🎓 counter as usual.

## Non-goals

- Nothing marks a game as practice once it's dealt: no header label, no
  change to the tutor.
- No change to normal dealing: still one thread, and the same puzzle for
  the same seeded rng.
- No pre-found or cached puzzles.
- Practice is offered only from the Library, not from the title menu or
  during a game.
- No new strategies (the next design).

## Anti-goals (a failure even if it works)

- A practice puzzle whose solve doesn't use the strategy picked, or that
  has more than one solution or needs guessing.
- The screen freezes, or Esc is slow to act, while it searches.
- Workers keep running after a puzzle is found or after Esc.
- Normal dealing gets slower or deals different puzzles.

## Constraints

- **Dealing blocks the main loop today** (`src/main.rs`: `deal::deal`
  runs on a thread that is joined before the next frame). That works
  because it takes milliseconds. A practice search can take seconds, so it
  must not block: the loop keeps drawing and reading keys, and
  `next_wake` must wake it when a puzzle arrives.
- **Grading stays as fast as today.** The grader records the strategies a
  solve used as a bit set (43 fit in a `u64`) beside `hardest`, from the
  steps it already finds, with no extra solving. `Grade` isn't saved
  anywhere (only `deal.rs` and `main.rs` read it), so adding a field
  changes no file format.
- **Library keys:** `d` is free there. In a game `p` is pause and `d`
  opens the levels; `d` keeps meaning "deal".
- **Minimum terminal (103x39):** the note fits with the longest name
  ("Unique Rectangle 4", 18 characters): about 60 characters in all.
- **Writing rules:** the note and help text use ASCII punctuation
  (`...`, not `…`), like the lessons.

## Approaches

- **A. Live search (picked).** Dig and grade on every core until a
  puzzle fits. Every deal is new, and works for any strategy, including
  ones added later.
- **B. Ship pre-found puzzles for the rare strategies.** Instant, but a
  fixed list that eventually repeats, and the README promises puzzles are
  generated on the player's machine.
- **C. Keep one puzzle ready per strategy, made in the background.**
  Instant after the first, but uses CPU during play to save a wait that is
  already about a second for all but Sue de Coq.

## Decided by the owner

- The Library flow: read a strategy, ask for a deal, play an ordinary game.
- "Uses X" (above), with the tutor helping on later strategies.
- For the rare strategies: search on every core, own level first, harder
  levels after about a second, a note with Esc. Sue de Coq searches as long
  as it takes.
- Approach A.

## Calls made (accepted in conversation, except the last)

- The key is `d`, on a lesson and on the map.
- Dealing over a saved game with moves in it asks first, like any deal.
- The game counts toward best times and streaks like any deal, at its
  level.
- **New, for the owner to check:** after a practice game is won, `n` deals
  an ordinary game at that game's level, as after any game. To practise
  again, go back to the Library.

## Verification

- Core, seeded: for a strategy from each level, the practice deal returns
  a puzzle whose grade's used set contains it, whose hardest step is at
  its level (or harder after widening), and which `sudoku` confirms has
  one solution.
- Core: `deal()` gives the same puzzle for the same seed as before.
- App: `d` on a lesson and on the map starts a search; Esc stops it and
  returns to the same screen; a found puzzle opens the board at its level;
  over a game with moves it asks first.
- Run once, on this Mac: a practice deal for each of the 43 strategies,
  timed (median of five). Expect about two seconds or less, except Sue de
  Coq.
- README: the Library section gains a line on `d`, and the help screen
  (`?`) lists it.

## Left to the builder

- How workers share the stop flag and hand back the puzzle (an
  `AtomicBool` and a channel, say), seeds for each worker, and where the
  roughly one-second widening clock lives.
- How `main.rs` polls for the result without blocking (with `next_wake`).
- Where the note is drawn, and whether the map and lesson footers have
  room for a `d` hint.
- Whether the levels menu's remembered level (`last_level`) follows a
  practice game.
