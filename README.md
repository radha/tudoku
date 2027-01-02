# tudoku — offline Sudoku in your terminal

A good-looking Sudoku TUI built with Rust and Ratatui. Puzzles are generated
locally and graded by a human-style logic solver — no network access, ever.
Play with the keyboard, the mouse, or both.

**Try it in your browser:** https://radha.github.io/tudoku/ (a computer with a keyboard; on Android, Gridsage is coming to Google Play).

## Run

```sh
cargo run --release
```

On x86-64, builds target x86-64-v2 (any CPU from about 2009 on); see `.cargo/config.toml`.

Requires a terminal at least **103x39** (every cell gets its own frame, and
the grid is drawn square on typical 2:1 fonts). Shrink the window below that
mid-game and the game pauses until it's big enough again. A 24-bit-color terminal
such as Ghostty, kitty, WezTerm or iTerm2 looks best; mouse support needs
one that reports clicks (most modern ones do).

## Difficulties

Levels are graded by **what it takes to solve**, not just how many cells
are blank. A built-in human-style solver works each puzzle with the
techniques people use, easiest first, and a level is defined by the
hardest one the puzzle needs:

| Level  | Strategies it can need                                                                                                           | Clues  |
| ------ | -------------------------------------------------------------------------------------------------------------------------------- | ------ |
| Easy   | full house, naked & hidden singles                                                                                               | ~31    |
| Medium | pointing, claiming, naked & hidden pairs and triples                                                                             | ~22-27 |
| Hard   | quads, X-Wing, Skyscraper, 2-String Kite, Crane, Empty Rectangle, XY-Wing, Unique and Hidden Rectangles                          | ~22-27 |
| Master | Swordfish, Jellyfish, finned fish, XYZ/W/WXYZ-Wing, Remote Pair, Simple Colouring, BUG+1, BUG+n, Extended Rectangle, Unique Loop | ~22-27 |
| Zen    | X-Chain, Grouped X-Chain, 3D Medusa, XY-Chain, AIC, ALS-XZ, ALS-XY-Wing, Sue de Coq, Death Blossom, AIC with ALS                 | ~22-27 |

Every puzzle has exactly one solution (cells are removed from a random
complete grid only while a solver confirms uniqueness) and can be finished
by logic alone — never by guessing. Puzzles are dealt on a background
thread; every level typically takes a few milliseconds.

## Saves and best times

Your game is saved after every move, and every 30 seconds while you
think (which keeps the clock and selection), so quitting, closing the
window or a crash never costs you a puzzle. `m` takes you back to the title screen mid-game, and next launch
the title screen offers **Continue** (Enter or `c`). Dealing a new puzzle
over a game with anything on it asks first.

Best times, average times and streaks are kept per level and only count
puzzles solved **without the tutor**; a streak also ends when you leave a
game for a new one. **Stats** (`7`) on the title screen shows them all.
Everything lives in two small JSON files:

- Linux: `~/.local/share/tudoku/` (or `$XDG_DATA_HOME/tudoku/`)
- macOS: `~/Library/Application Support/tudoku/`

Delete that folder to start over. A file tudoku can't make sense of is
kept beside it as `*.damaged` rather than overwritten.

## Tutor

Stuck? Press `t`. If some empty cell has no notes yet, the tutor first
asks you to try on your own: note every digit that still fits, then look
again, or press `F` to have them filled in, which is free too. When only
one to three cells are left without notes, it names them
and selects the first. That costs nothing. Press `t` again (or straight away, once your
notes are full) and it reads your board and names the easiest
strategy that makes progress, and only its name ("Look for HIDDEN
SINGLE"), so you can still find it yourself. The board stays in play
while the nudge is up.

- `t` again explains the strategy in a few plain steps, beside a worked
  example on a sample board (marked EXAMPLE, so it never reads as your
  game). `←` `→` (or `h` `l`) go through it a stage at a time, each with
  its own steps: what's involved, then the links, then the result.
- `Enter` there goes back to your own board to try it yourself, with the
  strategy's name still up. `b` explains it again.
- `t` once more shows the step on your board: why it holds, and which
  digit it places or which candidates it removes, by cell name (`r3c4` is
  row 3, column 4). The names take the colors their cells have on the
  board, and those rows' and columns' numbers light up.
- `a` does it for you: it places the digit, or clears those candidates
  from your notes.
- `Esc` closes the tutor. The next `t` starts afresh from the board as it
  is then.

A wrong digit, or notes that cross out the digit a cell needs, come
first. Until every empty cell has notes, the tutor takes your notes for
pair marks, goes by the placed digits alone and says so; it can still
place a digit for you then, but leaves eliminations to you. If no
strategy it knows applies, it offers to place one correct digit.

Every time the tutor names a strategy (or a mistake) counts on the
header's 🎓 counter, and a puzzle you asked it about can't set a best
time.

### Strategies

The tutor knows 46 strategies, easiest first within each level:

- **Easy:** full house, naked single, hidden single
- **Medium:** pointing, claiming, naked pair, hidden pair, naked triple,
  hidden triple
- **Hard:** naked quad, hidden quad, X-Wing, Skyscraper, 2-String Kite,
  Crane, Empty Rectangle, XY-Wing, Unique Rectangle types 1, 2, 3 and 4,
  Hidden Rectangle
- **Master:** Swordfish, XYZ-Wing, W-Wing, finned X-Wing, Remote Pair,
  Simple Colouring, BUG+1, BUG+n, Jellyfish, finned Swordfish, WXYZ-Wing,
  finned Jellyfish, Extended Rectangle, Unique Loop
- **Zen:** X-Chain, Grouped X-Chain, 3D Medusa, XY-Chain, AIC, ALS-XZ,
  ALS-XY-Wing, Sue de Coq, Death Blossom, AIC with ALS

## Library

To learn the names before you need them, pick **Library** (`6`) on the
title screen. It lays out every strategy the tutor knows, one column per
level, easiest first, with a one-line gist of the highlighted one.

- Arrows (or `hjkl`) move around; Enter, or a click, opens a strategy:
  the tutor's explanation beside its worked example, as `t` `t` shows it.
- `←` `→` step through the example; `↑` `↓` go to the previous or next
  strategy, so you can read them all in order.
- `Esc` goes back to the map, and from there to the title screen.
- `d` deals a real game that uses the strategy on screen, to practise it:
  an ordinary game at its level, or a harder one if nothing turns up
  within a second. Rare ones can take a few seconds (Sue de Coq longer);
  `Esc` stops the search.

It's on the title screen (`m` gets you there mid-game), and reading it
doesn't touch your saved game, your best times or the 🎓 counter.

## Controls

### Keyboard

| Key                            | Action                                    |
| ------------------------------ | ----------------------------------------- |
| arrows / hjkl                  | move selection                            |
| Tab / Shift+Tab                | next / previous empty cell                |
| 1-9                            | fill cell (or pencil mark in notes mode)  |
| n                              | toggle pencil-mark mode                   |
| F (capital f)                  | note every digit that still fits          |
| f, then 1-9                    | light a digit; `f` again stops            |
| Enter / Space                  | light the digit you are on, or stop       |
| 0 / x / e / Backspace / Delete | erase cell                                |
| u / Ctrl+Z                     | undo                                      |
| r / Ctrl+R / Ctrl+Y            | redo                                      |
| t                              | tutor: names it, explains it, shows it    |
| a                              | tutor: do it for me                       |
| Enter, b                       | tutor: try it myself; explain it again    |
| N (capital n)                  | new puzzle, same difficulty               |
| R (capital r)                  | clear the board back to its givens        |
| d                              | difficulty picker                         |
| p                              | pause (automatic when you switch away)    |
| m                              | back to the title screen (game saved)     |
| ? / F1                         | help                                      |
| q / Ctrl+C                     | quit (your game is saved)                 |
| Esc                            | close popup or tutor, see finished board  |
| w                              | on a finished board: its result again     |
| y / n                          | answer "are you sure?"                    |

On the title screen: `c` or `Enter` continues a saved game; `1-5`,
`↑↓`/`jk` + `Enter`, or a click starts a level; `6` opens the library and
`7` the stats.

### Mouse

Click a placed digit to light it, and again, or a cell that has faded, to
stop. Cells to select, the number pad to fill, the action buttons (Notes, Find,
Undo, Redo, Erase, Tutor, Pause, Help, New, Level), the keys in the tutor's
pane and the buttons in popups are all clickable; filling every note
(outside the tutor's pane), starting over and the title screen are
keyboard-only. Clicking outside a popup closes it, just like
Esc.

## Features

- 5 difficulty levels graded by solving technique, all pure logic
- Pencil marks, undo and redo, erase, start over; the cursor and the number
  pad turn amber while digits go in as notes
- One key to note every digit that still fits, as one undo step. It's free:
  it costs neither the best time nor the streak
- A light for one digit: its copies get a frame, the cells it could go in
  by your notes fill, and the rest fades. It shows only what is already
  there
- Patterns made easier to see: brighter notes in the sparest cells, boxes
  in alternating tones, and digits that fade once all nine are in
- One job per color, the same as in Gridsage: cyan is the tutor, blue is
  where you are and what you're looking for, amber is what you put in
- A tutor that names the next strategy, shows it on your board and can
  apply it, with a 🎓 counter of how often you asked
- Mistake highlighting, remaining-digit counters, progress bar, timer
- Autosave and resume, tutor-free best and average times and streaks
  per level
- Pause that hides the board and stops the clock, automatically when
  the terminal loses focus
- Win screen with time / mistakes / tutor use and your record

## Self-checks

```sh
cargo test --workspace                   # solver, grader, generator + UI tests
cargo run --release -- --offline-check   # deals 5 puzzles per level, checks them, reports median deal time
cargo run --release -- --find-examples   # finds the tutor's worked examples still missing
# the browser demo needs `rustup target add wasm32-unknown-unknown` and trunk (`cargo install trunk`);
# --release because a debug build deals much more slowly
cd web && trunk serve --release   # the browser demo at http://127.0.0.1:8080/tudoku/
```

`--find-examples` is a developer tool for the tutor's worked examples. It
takes strategy names (`--find-examples X-Wing "naked pair"`) and prints
lines for `core/src/tutor/examples.txt`; `--puzzles N` sets how many dealt
puzzles to search (3000 by default).
