# Playable web demo on GitHub Pages — design

Date: 2026-12-13. Status: approved by the owner 2026-12-13 (who it's for,
the approach, terminal performance untouched, the Play link a placeholder
until Gridsage is live). Builder check done. Its questions on the
game's size in the page and on touch devices were settled as calls; see the
sections "The game's size and look in the page" and "The page around the
game", and "Calls made in the design".

Built 2026-12-13 on branch `web-demo`. The terminal measures the same
before (`main` plus this spec) and after:

| Check | Before | After |
|---|---|---|
| `cargo tree`, tudoku and tudoku-core (native) | — | identical |
| grade-bench hashes | — | identical |
| grade-bench, µs/puzzle (3 runs) | hard 39.4–39.6, master 71.6–71.8, full 327.1–328.9 | hard 39.3–39.5, master 71.3–71.7, full 327.5–329.5 |
| `--offline-check`, median deal, `main`'s binary against the branch's, alternated 10 times | Easy 52 µs, Medium 626 µs, Hard 926 µs, Master 2.5 ms, Zen 2 ms | Easy 58 µs, Medium 522 µs, Hard 759 µs, Master 1 ms, Zen 1.5 ms |
| Release binary | 1,498,624 B | 1,497,504 B |
| Tests | 379 | 410, plus 1 slow test run with `--ignored` |

In the browser (release build, `[profile.web]`), a frame with the clock
running costs 1.3 ms of script (median; p95 1.5 ms). The live practice
search failed the gate: Sue de Coq's median was about 5 minutes and Hidden
Quad's 11.8 s, while AIC with ALS took 0.37 s. So the page now deals one of
Gridsage's shipped puzzles after 2 s for the six strategies Gridsage ships,
and `d` to the board takes 2.1 s for Sue de Coq and Hidden Quad (see "Calls
made in the design").

## Intent

People browsing the tudoku repo should be able to **try the game before
installing anything**: open a page, play a real puzzle with the real tutor,
and then go one of two ways:

- **On your phone:** get Gridsage (the Android app built on tudoku-core)
  from Google Play.
- **In your terminal:** clone the repo and `cargo run --release`.

The page is a try-it-first demo, not a place to play every day. It exists
to show what cloning gets you, so it is **tudoku itself** (the same screen,
tutor, library, keys and mouse) running in the browser, not a look-alike.

The owner's constraint (2026-12-13): **the web paths (clock, workers, etc.)
must not degrade terminal performance.**

## Goals

- A page at `https://radha.github.io/tudoku/` that runs tudoku's own `App`
  and `ui` in the browser through ratzilla (a ratatui backend for the web),
  playable with keyboard and mouse on a laptop or desktop.
- Around the game: one line saying what tudoku is, the Play Store link, the
  clone-and-run command, and a link to the repo.
- On a screen too small for the game (phones), the page leads with the
  Play Store link and the clone command, with a still image of the game
  in place of the live one.
- The page rebuilds and republishes itself from `main` (GitHub Actions →
  Pages); nobody builds or uploads it by hand.
- The README links to it near the top.

## Non-goals

- A phone or touch version of the demo. Phones get Gridsage.
- Any change to how tudoku looks or behaves in the terminal.
- Running the developer tools (`--offline-check`, `--find-examples`) on
  the web.
- Tests for the web crate beyond its building and a manual check in a
  browser (see Verification).

## Anti-goals (failure even if it works)

- **The terminal build gets slower, bigger, or pulls in new crates.** Every
  web-only piece is behind `cfg(target_arch = "wasm32")` or in the web crate,
  and every web-only dependency is a target-specific dependency, so a native
  build doesn't compile any of it. See "Keeping the terminal build as it is".
- The root `[profile.release]` changes. It is tuned for the native binary
  (fat LTO, one codegen unit, strip); the web build gets its own profile.
- The demo looks different from the terminal app (other colours, other
  layout, other glyphs) beyond what a browser font forces.
- Keys the game uses do browser things instead: `Ctrl+R` (redo) reloads the
  page, arrows scroll it, `F1` opens browser help, `Backspace` navigates back.
- Gridsage changes. It pins tudoku-core by commit and isn't touched here.
  The engine changes are all wasm-only, so a later pin bump sees no
  difference on Android.

## Constraints found in the code

- **Clock.** `core/src/game.rs` (the game clock, header messages),
  `core/src/deal.rs` (the practice search's widening) and `src/app.rs`
  (the 30 s autosave) use `std::time::Instant`, which panics on
  `wasm32-unknown-unknown`.
- **Threads.** `src/main.rs` deals each puzzle on a short-lived thread, and
  `deal::Search` runs one practice worker per core. Threads can't be spawned
  on `wasm32-unknown-unknown`.
- **Randomness.** rand 0.10.5 uses getrandom 0.4.4, which needs its
  `wasm_js` feature in the browser (the feature alone, no `--cfg` flag).
- **Saves.** `core::store::Store` reads and writes files under a directory.
  `std::fs` returns "unsupported" in the browser.
- **Key types.** `src/app.rs` takes crossterm's `KeyCode` and `KeyModifiers`
  in `App::key_action` (14 uses), and `src/app/tests.rs` uses them 282 times.
  crossterm doesn't build for the browser.
- **Terminal loop.** Everything terminal-specific (raw mode, signals,
  `libc` poll/kqueue, the panic hook, `event_loop`, `next_wake`) is in
  `src/main.rs`. `src/ui.rs` and `src/ui/*.rs` don't name crossterm at all.
- **Size.** The game needs 103×39 cells (`ui::fits`). Below that it pauses
  and asks for a bigger window, in the browser too.
- ratzilla 0.3.1 uses ratatui 0.30.1, the same version tudoku uses. It has
  DOM, Canvas and WebGL2 backends, and it reports key events and mouse
  clicks in cell coordinates. Its mouse event kinds don't include the wheel.
- The wasm toolchain is installed on the owner's Linux machine:
  the `wasm32-unknown-unknown` target, `trunk` and `wasm-pack`.
- The repo has no GitHub Actions yet, so this adds the first workflow.

## Approaches

Considered on 2026-12-13; the owner agreed with the first.

1. **Run tudoku itself in the page (chosen).** ratzilla draws tudoku's own
   `ui::render` in a browser, and a small web entry point replaces
   `main.rs`'s terminal loop. The demo is exactly what cloning gets you.
   It needs wasm-only changes in core (clock, threads, randomness, saves)
   and a small refactor of the TUI's key handling. It's desktop-sized
   (103×39), which suits the purpose: phone visitors are sent to Gridsage.
2. **A recording (GIF or asciinema cast).** Cheapest, with no code changes,
   but not playable. Rejected: the owner asked for playable.
3. **A new HTML sudoku over the engine compiled to wasm.** It would work on
   phones, but it's a third UI to maintain, it doesn't look like what
   cloning gets you, and on phones it competes with Gridsage. Rejected.
4. **Gridsage's software canvas in the browser.** It's touch-friendly, but
   it would give away the ad-supported Play app for free, lives in another
   repo, and shows the phone app rather than this one. Rejected.

## The design

### Crates and where code lives

- **`tudoku` becomes a library plus a binary.** `src/lib.rs` exports `app`
  and `ui` (and whatever they need); `src/main.rs` keeps the terminal loop,
  signals, panic hook and developer tools, and uses the library. crossterm,
  ratatui's `crossterm` feature, signal-hook and libc become dependencies
  only for `cfg(not(target_arch = "wasm32"))`, so the library builds for
  the browser.
- **A new workspace member, `web/`** (package `tudoku-web`, `publish =
  false`), holds the browser entry point, `index.html`, the page's CSS, the
  still image, and `Trunk.toml`. Its browser code is wasm-only. Its
  dependencies, apart from `tudoku` itself (ratzilla, wasm-bindgen,
  web-sys and console_error_panic_hook), are target-specific. Only two small
  modules build on every target, so native tests can cover them: the
  sizing arithmetic and the browser-key names. They have no dependencies
  of their own. Nothing in `web/` is a dependency of the terminal binary.
- **The ratzilla backend is DOM** (plan-time call, 2026-12-13). It measures
  its cell from the page's CSS and does so again on every resize, which
  the scaling below needs. Fixed-width cells
  (`display: inline-block; width: 1ch`) keep wide and fallback glyphs on
  the grid.

### Keys

`src/app.rs` gets its own `KeyCode` and `KeyModifiers` types, **named and
shaped like crossterm's for the keys and modifiers the app uses** (`Char`,
the arrows, `Enter`, `Esc`, `Backspace`, `Delete`, `F(n)`, and whatever
else `key_action` matches; `CONTROL`, `SHIFT`, `NONE`, and `contains`). The
tests then only change their `use` line. `main.rs` converts crossterm's key
event to these with one `match` per key press, and the web entry converts
ratzilla's. Key presses come at human speed and nothing is converted per
frame, so the terminal doesn't notice.

### Clock

`tudoku-core` gets a `time` module: on native it is
`pub use std::time::Instant;` (the very same type, nothing wrapped), and on
wasm it re-exports `web_time::Instant`. web-time is a wasm-only dependency of
core. `game.rs`, `deal.rs` and `app.rs` import `Instant` from there.
`Duration` stays `std::time::Duration` everywhere (it works on wasm).

### Dealing and the practice search, without threads

- **Dealing a puzzle.** Native: unchanged (a short-lived thread in
  `main.rs`). Web: the web loop calls `deal::deal` directly before the next
  frame. It takes milliseconds, as on native, so no Web Worker is needed.
- **Practice search (the library's `d`).** Native: `deal::Search` is
  unchanged (one worker thread per core). Wasm: a different `Search`, behind
  `cfg(target_arch = "wasm32")`, with the same `start`, `technique` and
  `poll`. Its `poll` does the work itself, running `try_practice` attempts
  until about 8 ms have passed and then returning `Waiting`, with the same
  widening after `WIDEN_AFTER`. The web loop calls it once per animation
  frame, so the page stays responsive and `Esc` still stops it between
  slices. Because it uses one core instead of all of them, rare strategies
  take longer than in the terminal (see the gate under Verification).
- **No Web Workers.** A worker would mean a second wasm instance and
  passing messages back and forth, for a demo in which dealing is
  milliseconds and practice is a side path. If the measurement gate below
  fails, Gridsage's approach (shipped puzzles for the slowest strategies)
  is the fallback, not workers.

### Randomness

core gets getrandom 0.4 with `features = ["wasm_js"]` as a wasm-only
dependency, so `rand::rng()` works in the browser. No change to `.cargo/config.toml`.

### Saves and stats in the browser

On wasm, `Store`'s private read, write, set-aside and remove go to the
browser's `localStorage` instead of files: key `tudoku/game.json` for the
game, `tudoku/stats.json` for stats, and `tudoku/<file>.damaged` for a
set-aside copy. The stored JSON is the same JSON the files hold. A new
`Store::browser()` (wasm-only) opens it. Native `Store` code is
unchanged. So the page keeps a game across a reload, offers **Continue**,
autosaves every 30 s, and has working Stats, as the terminal does. The web
loop also saves when the page is hidden (`pagehide` / `visibilitychange`),
the equivalent of `save_on_exit`.

### The web loop

`web/src/main.rs` builds `App::new(Store::browser())` and runs ratzilla's
draw loop. On each frame, in the order of `main.rs`'s `event_loop`:

1. `app.autosave()`.
2. If `app.dealing` is set, deal and `app.start_game(...)`.
3. Bring the practice search in line with `app.practising()`, using the
   same rule as `main.rs`'s `search_change` (moved to the library so both
   loops share it), and `poll` it.
4. Draw: `app.set_fits(ui::fits(area))`, `app.set_width(area.width)`, and
   `ui::render`, keeping its hits for clicks.

Events:

- **Keys** go through `app.key_action` and then `app.apply`. While the game
  has focus, the default browser action is stopped for every key the app
  handles (arrows, `Ctrl+R`, `F1`, `Backspace`, `Space`), and for no others.
- **Left clicks** go to `ui::hit_at` on the last frame's hits.
- **The mouse wheel** over the lesson pane scrolls it, as `wheel_action`
  does in the terminal (also moved to the library). ratzilla doesn't
  report the wheel, so the web entry listens for `wheel` events itself and
  converts pixels to cells.
- **Window blur or a hidden tab** calls `app.set_focus(false)` (the game
  pauses, as when a terminal loses focus); focus coming back calls
  `set_focus(true)`.
- **Quit** (`q`, `Ctrl+C`): there is nothing to quit to in a browser, so
  when `app.apply` asks to quit, the web loop saves and goes to the title
  screen, the same as `m`. The help screen's wording stays as it is.

### The game's size and look in the page

- **The game scales to the window.** The page's "Like it?" links sit in a
  thin bar above the game (about 40 px; see the sketch), so they show
  without scrolling. The game gets the rest of the window. The cell size is
  the largest that fits 103×39 cells in that space, capped at 12×24 px. It
  is worked out again on every resize. Space left over at that size becomes
  extra columns and rows, which `set_width` and the layout use as in a
  bigger terminal (the game centres itself past about 146 columns). On a
  1280×720 laptop window this gives cells of about 7.5×15 px (a font of
  about 12 px). On a 1920×1080 monitor it reaches the cap. It is never
  fewer than 103×39 cells.
- Cells are twice as tall as wide, as on the terminal fonts tudoku's square
  grid is drawn for. Clicks must land on the right cell at every size, so
  the cells are drawn at their real size, never scaled afterwards with
  CSS `transform`. (This rules out ratzilla's Canvas backend as it stands:
  its cells are fixed at 10×19 px. WebGL2 would have to be rebuilt on
  resize; DOM measures again by itself.)
- The page has a dark background matching the game's.
- The font is a web font bundled with the page that covers every glyph
  tudoku draws (box drawing, arrows, symbols), with the 🎓 counter falling
  back to the system emoji font.
- The ratzilla backend (DOM, Canvas or WebGL2) is the builder's choice.
  It must pass these checks: box-drawing lines join with no gaps between
  rows or cells, 🎓 and wide characters line up, clicks land on the
  cell drawn under the pointer, and a frame with the clock ticking costs
  under 4 ms on the owner's machine.
- **When the page shows the still image instead.** The live game isn't
  started, and the page shows the still image and the links (below), when
  either of these holds:
  - 103×39 cells would come out smaller than 6×12 px in the space under the
    bar, in either width or height. (6×12 is about a 10 px font, the
    smallest that stays legible.)
  - The device has no fine pointer: CSS `(any-pointer: fine)` doesn't match,
    as on phones and tablets. Touch play isn't a goal, and there's no
    keyboard.

  A resize across the size threshold switches between the two views, and
  the live game keeps its state while it is hidden.

### The page around the game

The bar (one line, about 40 px), with the game below it filling the
window:

```
 tudoku · sudoku with a tutor │ Like it?  Android: coming soon to Google Play  Terminal: git clone … [copy]  │ [GitHub]
 ┌──────────────────────────────────────────────────────────────────────────────────────────┐
 │                                                                                          │
 │                       the game (103×39 cells or more, scaled to fit)                     │
 │                                                                                          │
 └──────────────────────────────────────────────────────────────────────────────────────────┘
```

The bar's copy button copies all three lines:
`git clone https://github.com/radha/tudoku`, `cd tudoku`,
`cargo run --release`. Hovering or focusing it shows them, with "needs
Rust: rustup.rs". The game's own help (`?`) covers the keys, and its title
screen says how to start, so the page doesn't repeat them.

On a narrow or touch screen the page is a short column, in this order:
- the title line;
- "Like it?" with Android → Google Play first, then the terminal commands
  in full with a copy button;
- the still image of the game;
- a note that the playable demo needs a computer with a keyboard and a
  wider window.

Gridsage is Android only, so the link is labelled **Android**. iPhone and
iPad visitors get the terminal route.

- **The Play link is a placeholder for now** (owner, 2026-12-13: Gridsage
  isn't live on Play yet). The Android slot reads "Gridsage: coming soon
  to Google Play". It is plain text, not a link, and no Play badge is shown.
  Going live is a one-line change: the slot's `href` and label sit together
  in `web/index.html`, marked with a comment that names the listing URL,
  `https://play.google.com/store/apps/details?id=io.github.radha.gridsage`.
- The still image is a PNG of the web build itself (a game in progress, with
  the tutor's nudge up), captured in a browser and committed under `web/`.
- Plain HTML and CSS, no framework and no analytics. tudoku's README
  promises "no network access, ever" for the game; the page loads only its
  own files (its wasm, JS, font and image) and makes no other request.

### Build and publish

- `web/Trunk.toml` builds with `--public-url /tudoku/`, with `wasm-opt`.
- The wasm gets its own Cargo profile, `[profile.web]` (inherits `release`
  and adds what helps size, e.g. `opt-level = "s"` and `panic = "abort"`;
  the builder measures). The root `[profile.release]` doesn't change.
- `.github/workflows/pages.yml`: on push to `main` and by hand
  (`workflow_dispatch`). It installs stable Rust with the
  `wasm32-unknown-unknown` target and a prebuilt trunk, runs
  `trunk build --release` (with the web profile) in `web/`, then
  `actions/upload-pages-artifact` and `actions/deploy-pages`, with
  `pages: write`, `id-token: write` and one `pages` concurrency group. A
  failing build leaves the last good page up.
- **Owner, once:** repo Settings → Pages → Source: **GitHub Actions**. (`gh`
  isn't logged in on this machine.)
- Local preview: `cd web && trunk serve`. The README's Self-checks section
  gets that line.

### Keeping the terminal build as it is

The owner's constraint, and how each piece meets it:

| Web need | Native build |
|---|---|
| Clock | `tudoku_core::time::Instant` *is* `std::time::Instant` (a re-export) |
| No threads | Native `Search` and the dealing thread are unchanged; the sliced `Search` exists only on wasm |
| Randomness | getrandom's `wasm_js` is a wasm-only dependency |
| Saves | Native `Store` file code unchanged; localStorage code exists only on wasm |
| Keys | One `match` per key press converts crossterm's event; nothing per frame |
| Library/binary split | Fat LTO and one codegen unit see the whole program, as before |
| Web crate | Empty on native; its dependencies are wasm-only |
| Size profile | A separate `[profile.web]`; `[profile.release]` unchanged |

## Verification

Run on the owner's Linux machine, before the change (on `main`) and after:

1. **Same native dependencies:** `cargo tree -e normal --target
   x86_64-unknown-linux-gnu -p tudoku` and the same for `-p tudoku-core`
   list the same crates before and after.
2. **Same engine speed and results:** `.superpowers/grade-bench/run.sh`.
   Hashes identical, times within run-to-run noise of `baseline.txt` (re-run
   the baseline on `main` first, the same day).
3. **Same deal times:** `cargo run --release -- --offline-check`, median
   deal times within noise.
4. `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D
   warnings`, `cargo fmt --check`, all native, all green; plus
   `cargo clippy -p tudoku-web --target wasm32-unknown-unknown -- -D
   warnings` and `cargo check -p tudoku-core --target
   wasm32-unknown-unknown`.
5. **Terminal by hand** (pty + pyte, `XDG_DATA_HOME` set to a temp dir):
   keys, a click, the wheel over a lesson, `Ctrl+Z`/`Ctrl+R`, and quit and
   continue, all as before.
6. **Browser by hand** (`trunk serve`, Chrome via the browser tools): deal
   each level, play some moves, notes, undo/redo, the tutor through `t t t`
   and `a`, the library and a lesson with the wheel, `d` for a Medium
   strategy, reload and **Continue**, Stats after a solve, pause on tab
   switch, and the game at 1280×720 and 1920×1080 with a resize across the
   size threshold and back. Then the still-image page at phone width, and
   with touch emulated at desktop width.
7. **Practice search gate.** In the browser, time `d` for the three slowest
   strategies (Sue de Coq, Hidden Quad, and the slowest Zen chain). If any
   median is over 10 s, stop and bring it to the owner. The fallback is
   shipped puzzles for those strategies, the way Gridsage does it.
8. After the first deploy: the published page loads with no request to any
   other origin (browser network panel).

## Calls made in the design (owner to check)

- **Practice in the browser (owner, 2026-12-13, after the gate failed):**
  the page reuses Gridsage's shipped puzzles, 12 each for Sue de Coq,
  Hidden Quad, Jellyfish, Remote Pair, Death Blossom and Finned Jellyfish
  (`web/src/shipped.rs` and `web/src/shipped_deals.txt`, copied from
  sudokututor at 3a04f0a). After 2 s of live search for one of those six,
  it deals a shipped puzzle instead. Web only: the terminal still searches
  live on every core.

- Saves and stats are kept in the browser (`localStorage`), so a reload
  doesn't lose the game and the page behaves like the terminal app.
- `q` goes to the title screen on the web rather than doing nothing.
- No Web Workers: the practice search runs in 8 ms slices on the page's
  own thread.
- The page rebuilds on every push to `main` (pushes to `main` are already
  deliberate here), and can be run by hand.
- A narrow, short or touch screen gets a still image and the links, not
  a shrunken game. The game scales to fill the window up to 12×24 px
  cells, and the links sit in a bar above it so they are always in view.
- `tudoku` becomes library plus binary; the web code is a separate
  `web/` member.

## Left to the builder

- (Settled at plan time: the DOM backend, under "Crates and where code lives".)
- Which bundled web font, against the glyph check.
- `[profile.web]`'s exact settings and trunk's wasm-opt level, by measured
  size and speed.
- Exact page copy and CSS, within the sketch.
- How the still image is captured.
