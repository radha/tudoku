//! tudoku — an offline Sudoku TUI.
//!
//! Keyboard and mouse friendly: arrows/hjkl + 1-9, or click cells,
//! the number pad, and the action buttons. All puzzles are generated
//! locally; there is no network access at any point.

mod app;
mod keys;
mod ui;

use tudoku_core::{deal, game, library, logic, store, sudoku, tutor};

use std::io::{self, BufWriter, IsTerminal, StdoutLock};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crossterm::{
    cursor,
    event::{
        self, DisableFocusChange, EnableFocusChange, Event, KeyEventKind, MouseButton,
        MouseEventKind,
    },
    execute,
    style::Print,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Terminal,
    backend::CrosstermBackend,
    layout::{Position, Rect},
};

use crate::app::{Action, App, Scroll};
use crate::deal::Difficulty;
use crate::game::Game;
use crate::logic::Technique;
use crate::store::Store;

/// Ask for button events only, in SGR form. crossterm's `EnableMouseCapture`
/// also turns on any-motion tracking (`?1002h ?1003h`), which sends an event
/// for every cell the pointer crosses; the app only uses left-button presses
/// and the wheel, which comes as presses of buttons of its own.
const MOUSE_ON: &str = "\x1b[?1000h\x1b[?1006h";
const MOUSE_OFF: &str = "\x1b[?1006l\x1b[?1000l";

/// Raw mode, alternate screen and mouse capture for as long as it lives.
/// Dropping it restores the terminal, so an early `?` return can't leave
/// the shell in raw mode.
struct TerminalGuard;

impl TerminalGuard {
    fn enter() -> io::Result<Self> {
        enable_raw_mode()?;
        let guard = TerminalGuard;
        execute!(
            io::stdout(),
            EnterAlternateScreen,
            Print(MOUSE_ON),
            EnableFocusChange
        )?;
        Ok(guard)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        restore_terminal();
    }
}

/// Leave TUI mode. Only the first call does anything: a second
/// alternate-screen exit would jump the cursor back over whatever was
/// printed after the first (like a panic message).
fn restore_terminal() {
    static RESTORED: AtomicBool = AtomicBool::new(false);
    if RESTORED.swap(true, Ordering::SeqCst) {
        return;
    }
    let _ = execute!(
        io::stdout(),
        DisableFocusChange,
        Print(MOUSE_OFF),
        LeaveAlternateScreen,
        cursor::Show
    );
    let _ = disable_raw_mode();
}

/// A thread other than the main one panicked, and its message was printed
/// over the game: the event loop clears and redraws the whole screen.
static SCREEN_SPOILED: AtomicBool = AtomicBool::new(false);

/// Restore the terminal before a main-thread panic message prints, so it
/// lands on the normal screen instead of vanishing with the alternate one.
/// Panics on the dealing and practice threads leave the terminal as it is:
/// the main thread outlives them, and repaints over the message.
fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let main = thread::current().name() == Some("main");
        if main {
            restore_terminal();
        }
        default_hook(info);
        if !main {
            SCREEN_SPOILED.store(true, Ordering::Relaxed);
        }
    }));
}

/// How long the event loop gets to leave after the first signal.
#[cfg(unix)]
const SHUTDOWN_GRACE: Duration = Duration::from_secs(2);

/// SIGTERM, SIGINT or SIGHUP (e.g. from `kill`) asks the event loop to
/// stop, so the game is saved, with its clock, and the terminal restored on
/// the way out. Further signals while that happens change nothing. If the
/// loop is stuck and hasn't left after `SHUTDOWN_GRACE`, the game exits
/// anyway. Closing the window doesn't get this far: its SIGHUP comes
/// with a hang-up that has crossterm spinning before the flag is looked at,
/// and `exit_if_terminal_vanishes` ends the game instead.
#[cfg(unix)]
fn stop_on_signals() -> io::Result<Arc<AtomicBool>> {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    let stop = Arc::new(AtomicBool::new(false));
    let mut signals = signal_hook::iterator::Signals::new([SIGTERM, SIGINT, SIGHUP])?;
    let flag = Arc::clone(&stop);
    thread::Builder::new()
        .name("signals".into())
        .spawn(move || {
            if signals.forever().next().is_some() {
                flag.store(true, Ordering::Relaxed);
                thread::sleep(SHUTDOWN_GRACE);
                std::process::exit(1);
            }
        })?;
    Ok(stop)
}

#[cfg(not(unix))]
fn stop_on_signals() -> io::Result<Arc<AtomicBool>> {
    Ok(Arc::new(AtomicBool::new(false)))
}

/// If the terminal goes away, crossterm's input loop spins forever on
/// end-of-file and the main thread never gets control back, not even to see
/// the stop flag the hang-up's SIGHUP sets. Watch for that from the side and
/// exit; every edit has already been saved, so at most the last 30 s of
/// clock and selection are lost. This is crossterm's issue 793
/// (<https://github.com/crossterm-rs/crossterm/issues/793>): once a release
/// returns an error on end-of-file instead (its PR 1067), the event loop
/// ends on its own and saves the clock too, and this watcher and both
/// `wait_for_hangup`s can go.
fn exit_if_terminal_vanishes() {
    if !io::stdin().is_terminal() {
        return; // input comes from /dev/tty some other way; nothing to watch
    }
    // If no thread can be started the game goes without a watcher.
    let _ = thread::Builder::new().name("hangup".into()).spawn(|| {
        #[cfg(unix)]
        if wait_for_hangup().is_ok() {
            std::process::exit(0);
        }
        // Without a way to wait, look now and then.
        #[cfg(not(unix))]
        loop {
            thread::sleep(Duration::from_secs(5));
            if !io::stdin().is_terminal() {
                std::process::exit(0);
            }
        }
    });
}

/// Block until the terminal on stdin hangs up, with no wakeups before then.
/// poll() with no events asked for and no timeout returns only for
/// POLLHUP/POLLERR/POLLNVAL: when the terminal goes away.
#[cfg(all(unix, not(target_os = "macos")))]
fn wait_for_hangup() -> io::Result<()> {
    let mut fd = libc::pollfd {
        fd: libc::STDIN_FILENO,
        events: 0,
        revents: 0,
    };
    loop {
        // SAFETY: `fd` is a valid pollfd and we pass a count of 1.
        let r = unsafe { libc::poll(&mut fd, 1, -1) };
        if r > 0 {
            return Ok(());
        }
        if r < 0 {
            let e = io::Error::last_os_error();
            if e.kind() != io::ErrorKind::Interrupted {
                return Err(e);
            }
        }
    }
}

/// macOS builds poll() on kqueue and gives a pollfd with no events nothing
/// to wait on, so the poll() above would sleep through the hang-up; and
/// isatty() stays true after it, so asking isatty can't see it either. Ask
/// kqueue directly: its read filter flags EV_EOF when the terminal hangs up.
/// Edge-triggered (EV_CLEAR), it wakes once per burst of input, which the
/// main thread is awake for anyway, rather than until that input is read.
#[cfg(target_os = "macos")]
fn wait_for_hangup() -> io::Result<()> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::ptr;

    // SAFETY: no arguments; the descriptor it returns is ours alone.
    let kq = match unsafe { libc::kqueue() } {
        -1 => return Err(io::Error::last_os_error()),
        fd => unsafe { OwnedFd::from_raw_fd(fd) },
    };
    let watch = libc::kevent {
        ident: libc::STDIN_FILENO as usize,
        filter: libc::EVFILT_READ,
        flags: libc::EV_ADD | libc::EV_CLEAR,
        fflags: 0,
        data: 0,
        udata: ptr::null_mut(),
    };
    // SAFETY: one valid change in, no room for events out.
    if unsafe { libc::kevent(kq.as_raw_fd(), &watch, 1, ptr::null_mut(), 0, ptr::null()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    loop {
        let mut event = watch;
        // SAFETY: no changes in, room for one event out, no timeout.
        let n = unsafe { libc::kevent(kq.as_raw_fd(), ptr::null(), 0, &mut event, 1, ptr::null()) };
        if n > 0 && event.flags & libc::EV_ERROR != 0 {
            return Err(io::Error::from_raw_os_error(event.data as i32));
        }
        if n > 0 && event.flags & libc::EV_EOF != 0 {
            return Ok(());
        }
        if n < 0 {
            let e = io::Error::last_os_error();
            if e.kind() != io::ErrorKind::Interrupted {
                return Err(e);
            }
        }
    }
}

fn run() -> io::Result<()> {
    install_panic_hook();
    let stop = stop_on_signals()?;
    let _guard = TerminalGuard::enter()?;
    exit_if_terminal_vanishes();
    let mut term = Terminal::new(CrosstermBackend::new(BufWriter::with_capacity(
        8 * 1024,
        io::stdout().lock(),
    )))?;
    let mut app = App::new(Store::open_default());
    // However the loop ends (q, a signal, a dead terminal), keep the game.
    // A failed final save is reported once the screen is restored.
    let result = event_loop(&mut term, &mut app, &stop);
    let saved = app
        .save_on_exit()
        .map_err(|e| io::Error::new(e.kind(), format!("couldn't save your game: {e}")));
    match (result, saved) {
        (Err(e), Err(s)) => Err(io::Error::new(e.kind(), format!("{e}; and {s}"))),
        (result, saved) => result.and(saved),
    }
}

fn event_loop(
    term: &mut Terminal<CrosstermBackend<BufWriter<StdoutLock<'static>>>>,
    app: &mut App,
    stop: &AtomicBool,
) -> io::Result<()> {
    // What the last frame drew: its click targets, and the pane the
    // wheel scrolls, if one does.
    let mut hits = Vec::new();
    let mut wheel = None;
    // Redraw after anything that can change the screen, and when something
    // that depends on time changes what's showing (the clock's whole
    // second, a header message expiring), not on a fixed tick.
    let mut dirty = true;
    let mut shown = Shown::default();
    let mut search: Option<deal::Search> = None;

    while !stop.load(Ordering::Relaxed) {
        app.autosave();
        if let Some(level) = app.dealing {
            // Dealt (fully offline) before the next frame: it takes
            // milliseconds, so the board is simply the next thing drawn.
            // On a thread of its own so a panicking worker can't take the
            // game down with it.
            let worker = thread::Builder::new()
                .name("deal".into())
                .spawn(move || deal::deal(level, &mut rand::rng()));
            let dealt = match worker.map(thread::JoinHandle::join) {
                Ok(Ok(d)) => d,
                // A worker panicked (its message is repainted by the
                // SCREEN_SPOILED check below), or no thread could be
                // started: deal here.
                Ok(Err(_)) | Err(_) => deal::deal(level, &mut rand::rng()),
            };
            app.start_game(Game::new(level, dealt.puzzle, dealt.solution));
            dirty = true;
        }
        // A practice search runs beside the loop: started, replaced or
        // stopped (dropping it stops and joins its workers) to match the
        // app, and looked at on every pass.
        match search_change(
            app.practising(),
            search.as_ref().map(deal::Search::technique),
        ) {
            SearchChange::Start(t) => search = Some(deal::Search::start(t)),
            SearchChange::Stop => search = None,
            SearchChange::Keep => {}
        }
        match search.as_ref().map(deal::Search::poll) {
            Some(deal::Progress::Found(found)) => {
                search = None;
                app.practice_found(found);
                dirty = true;
            }
            Some(deal::Progress::Failed) => {
                search = None;
                app.practice_failed();
                dirty = true;
            }
            Some(deal::Progress::Waiting) | None => {}
        }
        // A worker's panic message is on screen: paint it all again.
        if SCREEN_SPOILED.swap(false, Ordering::Relaxed) {
            term.clear()?;
            dirty = true;
        }

        if dirty || Shown::of(app) != shown {
            term.draw(|f| {
                // One size query per frame: the one `draw` already made.
                app.set_fits(ui::fits(f.area()));
                app.set_width(f.area().width);
                ui::Drawn { hits, wheel } = ui::render(f, app);
            })?;
            shown = Shown::of(app);
            dirty = false;
        }

        if !event::poll(next_wake(app))? {
            continue;
        }
        let event = event::read()?;
        let action = match event {
            Event::Key(key) if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) => {
                key_from(key.code, key.modifiers)
                    .and_then(|(code, mods)| app.key_action(code, mods))
            }
            Event::Mouse(m) if m.kind == MouseEventKind::Down(MouseButton::Left) => {
                ui::hit_at(&hits, m.column, m.row)
            }
            Event::Mouse(m)
                if matches!(
                    m.kind,
                    MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
                ) =>
            {
                let up = m.kind == MouseEventKind::ScrollUp;
                wheel_action(wheel, m.column, m.row, up)
            }
            Event::FocusLost => {
                app.set_focus(false);
                dirty = true;
                None
            }
            Event::FocusGained => {
                app.set_focus(true);
                dirty = true;
                None
            }
            Event::Resize(..) => {
                dirty = true;
                None
            }
            _ => None,
        };
        if let Some(action) = action {
            dirty = true;
            if app.apply(action) {
                return Ok(());
            }
        }
    }
    Ok(())
}

/// Rows a notch of the mouse wheel scrolls a lesson's steps, or a step.
const WHEEL_ROWS: i8 = 3;

/// What a notch of the wheel at `(x, y)`, up or down, does: it scrolls
/// the pane the last frame drew as the one that scrolls (`wheel`) when it
/// is over it, and does nothing anywhere else, not even redraw.
fn wheel_action(wheel: Option<Rect>, x: u16, y: u16, up: bool) -> Option<Action> {
    let over = wheel.is_some_and(|pane| pane.contains(Position { x, y }));
    let rows = if up { -WHEEL_ROWS } else { WHEEL_ROWS };
    over.then_some(Action::ScrollLesson(Scroll::Rows(rows)))
}

/// The longest the loop sleeps: the stop flag (set by a signal) is only
/// looked at when `poll` returns, and the autosave wants a look-in.
const MAX_WAIT: Duration = Duration::from_secs(1);

/// The longest the loop sleeps while a practice search runs, so a puzzle
/// it finds is on screen soon after.
const SEARCH_POLL: Duration = Duration::from_millis(50);

/// What to do with the practice search to match what the app wants.
#[derive(Debug, PartialEq, Eq)]
enum SearchChange {
    Keep,
    Start(Technique),
    Stop,
}

/// How to bring the practice search running for `running` in line with
/// the app wanting one for `wanted`: start one for a technique wanted and
/// not already searched for (replacing any other), stop one nobody wants.
fn search_change(wanted: Option<Technique>, running: Option<Technique>) -> SearchChange {
    match (wanted, running) {
        (Some(t), Some(r)) if t == r => SearchChange::Keep,
        (Some(t), _) => SearchChange::Start(t),
        (None, Some(_)) => SearchChange::Stop,
        (None, None) => SearchChange::Keep,
    }
}

/// The time-dependent parts of the screen as last drawn.
#[derive(Default, PartialEq)]
struct Shown {
    /// Whole seconds on a running clock.
    secs: Option<u64>,
    /// Whether a header message was up.
    message: bool,
}

impl Shown {
    fn of(app: &App) -> Self {
        let Some(g) = &app.game else {
            return Shown::default();
        };
        if header_hidden(app, g) {
            return Shown::default();
        }
        Shown {
            secs: g.running().then(|| g.elapsed().as_secs()),
            message: g.message(ui::MESSAGE_TTL).is_some(),
        }
    }
}

/// The tutor's worked example replaces the whole game header (clock and
/// message) while it is up, so neither is on screen to go stale. `ui::draw_game`
/// shows the example only while the game is not paused; paused, the normal
/// header is drawn again.
fn header_hidden(app: &App, g: &Game) -> bool {
    app.lesson_shown().is_some() && !g.paused
}

/// Poll timeout: until the next thing on screen is due to change, at most
/// [`MAX_WAIT`].
fn next_wake(app: &App) -> Duration {
    let mut wait = MAX_WAIT;
    if app.practising().is_some() {
        wait = SEARCH_POLL;
    }
    // Nothing time-dependent is drawn behind the example screen, so the 1 s
    // cap is only for the stop flag and autosave. The clock itself keeps running.
    if let Some(g) = app.game.as_ref().filter(|g| !header_hidden(app, g)) {
        if g.running() {
            let into = Duration::from_nanos(u64::from(g.elapsed().subsec_nanos()));
            wait = wait.min(Duration::from_secs(1) - into + Duration::from_millis(1));
        }
        if g.message(ui::MESSAGE_TTL).is_some()
            && let Some((_, at)) = &g.status
        {
            wait =
                wait.min(ui::MESSAGE_TTL.saturating_sub(at.elapsed()) + Duration::from_millis(1));
        }
    }
    wait
}

/// Deal five puzzles per level, unseeded and as the game does
/// (`deal`), and check each one, proving the generator works
/// without any I/O or network. Reports what the last puzzle per level
/// actually is, not what the level promises, and the median deal time.
fn offline_check() {
    const DEALS: usize = 5;
    for level in Difficulty::ALL {
        let mut times = Vec::with_capacity(DEALS);
        let mut last = None;
        for _ in 0..DEALS {
            let started = Instant::now();
            let d = deal::deal(level, &mut rand::rng());
            times.push(started.elapsed());
            assert!(sudoku::is_valid_solution(&d.solution), "{level:?}");
            assert!(sudoku::is_unique(&d.puzzle), "{level:?}");
            assert_eq!(sudoku::solve_one(&d.puzzle), Some(d.solution), "{level:?}");
            assert!(level.accepts(d.grade.hardest), "{level:?}");
            last = Some(d);
        }
        times.sort();
        let median = times[DEALS / 2];
        let d = last.expect("at least one deal");
        println!(
            "{:<6}  {} givens, hardest step: {:<18} ({} steps)  median of {DEALS} deals: {:.0?}: OK",
            level.name(),
            d.givens(),
            d.grade.hardest.name(),
            d.grade.steps,
            median,
        );
    }
}

/// Developer tool: search dealt puzzles for a worked example of each
/// strategy named in `names`, or of every one that has none yet, and print
/// the lines for `core/src/tutor/examples.txt`. `--puzzles N` sets how many
/// dealt puzzles to search (3000 by default).
fn find_examples(args: &[String]) {
    let mut names = Vec::new();
    let mut puzzles = 3000;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == "--puzzles" {
            puzzles = args.next().and_then(|n| n.parse().ok()).unwrap_or_else(|| {
                eprintln!("tudoku: --puzzles needs a number");
                std::process::exit(2);
            });
        } else {
            names.push(arg.clone());
        }
    }
    let wanted: Vec<Technique> = if names.is_empty() {
        Technique::ALL
            .iter()
            .copied()
            .filter(|&t| tutor::examples::example(t).is_none())
            .collect()
    } else {
        names
            .iter()
            .map(|name| {
                Technique::from_name(name).unwrap_or_else(|| {
                    eprintln!("tudoku: no strategy called {name:?}");
                    std::process::exit(2);
                })
            })
            .collect()
    };
    let (lines, missing) = tutor::examples::find_examples(&wanted, 7, puzzles);
    for t in missing {
        eprintln!("no example found for {}", t.name());
    }
    for line in lines {
        println!("{line}");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--offline-check") {
        offline_check();
        return;
    }
    if let Some(at) = args.iter().position(|a| a == "--find-examples") {
        find_examples(&args[at + 1..]);
        return;
    }
    if let Err(e) = run() {
        eprintln!("tudoku: {e}");
        std::process::exit(1);
    }
}

/// The app's key for a terminal key, or `None` for one it has no use for.
/// Only Control, Shift and Alt carry over; the rest of crossterm's modifiers
/// (Super, Hyper, Meta) are dropped.
fn key_from(
    code: crossterm::event::KeyCode,
    mods: crossterm::event::KeyModifiers,
) -> Option<(keys::KeyCode, keys::KeyModifiers)> {
    use crossterm::event::{KeyCode as Ct, KeyModifiers as Cm};
    use keys::{KeyCode as K, KeyModifiers as M};
    let code = match code {
        Ct::Char(c) => K::Char(c),
        Ct::Up => K::Up,
        Ct::Down => K::Down,
        Ct::Left => K::Left,
        Ct::Right => K::Right,
        Ct::Home => K::Home,
        Ct::End => K::End,
        Ct::PageUp => K::PageUp,
        Ct::PageDown => K::PageDown,
        Ct::Enter => K::Enter,
        Ct::Esc => K::Esc,
        Ct::Backspace => K::Backspace,
        Ct::Delete => K::Delete,
        Ct::F(n) => K::F(n),
        _ => return None,
    };
    let mut out = M::NONE;
    for (from, to) in [
        (Cm::SHIFT, M::SHIFT),
        (Cm::CONTROL, M::CONTROL),
        (Cm::ALT, M::ALT),
    ] {
        if mods.contains(from) {
            out = out | to;
        }
    }
    Some((code, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_keys_become_the_app_s_keys() {
        use crate::keys::{KeyCode as K, KeyModifiers as M};
        use crossterm::event::{KeyCode as Ct, KeyModifiers as Cm};
        let cases = [
            (Ct::Char('x'), Cm::NONE, Some((K::Char('x'), M::NONE))),
            (Ct::Char('z'), Cm::CONTROL, Some((K::Char('z'), M::CONTROL))),
            (Ct::F(1), Cm::NONE, Some((K::F(1), M::NONE))),
            (Ct::PageDown, Cm::SHIFT, Some((K::PageDown, M::SHIFT))),
            (Ct::Esc, Cm::NONE, Some((K::Esc, M::NONE))),
            (Ct::Tab, Cm::NONE, None),
        ];
        for (code, mods, want) in cases {
            assert_eq!(key_from(code, mods), want, "{code:?} {mods:?}");
        }
    }

    #[test]
    fn the_search_follows_the_request() {
        use SearchChange::{Keep, Start, Stop};
        use Technique::{Crane, XWing};
        let cases = [
            ((None, None), Keep),
            ((Some(XWing), None), Start(XWing)),
            ((Some(XWing), Some(XWing)), Keep),
            ((Some(Crane), Some(XWing)), Start(Crane)),
            ((None, Some(XWing)), Stop),
        ];
        for ((wanted, running), change) in cases {
            assert_eq!(
                search_change(wanted, running),
                change,
                "{wanted:?} {running:?}"
            );
        }
    }

    #[test]
    fn a_panic_off_the_main_thread_asks_for_a_repaint() {
        install_panic_hook();
        SCREEN_SPOILED.store(false, Ordering::Relaxed);
        let worker = thread::Builder::new()
            .name("practice".into())
            .spawn(|| panic!("a worker dies"))
            .unwrap();
        assert!(worker.join().is_err());
        assert!(SCREEN_SPOILED.load(Ordering::Relaxed));
    }

    #[test]
    fn next_wake_polls_while_searching() {
        let mut app = App::new(Store::none());
        assert_eq!(next_wake(&app), MAX_WAIT);
        app.overlays
            .push(crate::app::Overlay::Searching(Technique::XWing));
        assert!(next_wake(&app) <= SEARCH_POLL);
    }
}
