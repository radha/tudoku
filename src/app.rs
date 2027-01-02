//! What's on screen, and how input changes it.
//!
//! The base screen is the title menu (no game yet), the techniques
//! library in its place, or the board.
//! Popups live on a stack of [`Overlay`]s: the top one receives every key
//! and click, and `ui::render` draws them bottom to top. Input and drawing
//! read the same stack, so they can never disagree about which popup is
//! really open.
//!
//! Keys and clicks both become an [`Action`], and [`App::apply`] is the one
//! place that decides what an action does.
//!
//! The tutor is not a popup: its pane sits beside a board that stays in
//! play, so the board keys keep working while it is open.

use std::io;
use std::time::Duration;

use crate::deal::{Deal, Difficulty, level_of};
use crate::game::Game;
use crate::keys::{KeyCode, KeyModifiers};
use crate::library::{self, Library};
use crate::logic::Technique;
use crate::store::{Stats, Store};
use crate::sudoku::{col_of, row_of};
use crate::time::Instant;
use crate::tutor::{self, Advice, NoteMode, rules};
use crate::ui::{
    self,
    tutor::{ShowMeView, StepsView},
};

/// How often a running game is saved even without edits. Edits, quitting
/// and signals already save at once; this only keeps the clock and selection
/// from going stale against a hard kill or power cut.
const AUTOSAVE_EVERY: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    Help,
    /// Difficulty picker with its highlighted row.
    Levels {
        cursor: usize,
    },
    /// Board hidden, timer stopped.
    Paused,
    /// Puzzle solved. Dismissing it leaves the finished board on screen.
    Won,
    /// "Are you sure?" before throwing away a game's progress.
    Confirm(Ask),
    /// Solves, best and average times and streaks, per level.
    Stats,
    /// Looking for a puzzle to practise this technique; Esc stops.
    Searching(Technique),
    /// The search for this technique stopped without a puzzle.
    SearchFailed(Technique),
}

/// Something that loses work, asked about first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// Deal a new puzzle at this level in place of the game so far.
    NewGame(Difficulty),
    /// Clear the board back to its givens.
    Restart,
    /// Deal a puzzle that uses this technique in place of the game so far.
    Practise(Technique),
}

/// Something done to the board itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoardAction {
    Move(i32, i32),
    Select(usize, usize),
    Digit(u8),
    Erase,
    ToggleNotes,
    Undo,
    Redo,
    /// On to the next empty cell, or `back` to the one before.
    NextEmpty {
        back: bool,
    },
    /// Note every digit that still fits.
    FillNotes,
    /// Start the finder, or put it away.
    Find,
    /// Light the digit under the cursor, as a click on it does.
    Light,
}

/// The finder: one digit lit across the board, wherever you go. `f` and a
/// digit lights it, and so does a click on a placed one. It shows only
/// what is on the board and in your notes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Finder {
    Off,
    /// `f` pressed: the next digit is the one to find, not one to enter.
    Asking,
    On(u8),
}

/// Everything the player can ask for, by key or by click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Quit,
    Board(BoardAction),
    /// New puzzle at the current difficulty.
    NewGame,
    StartLevel(Difficulty),
    /// Pick the saved game back up.
    Continue,
    /// Clear the board back to its givens (after asking).
    Restart,
    /// Leave the game, saved, for the title menu.
    ToTitle,
    /// Bring back the "Solved!" popup over a finished board.
    ShowResult,
    OpenStats,
    CursorUp,
    CursorDown,
    /// Enter on a menu: take the highlighted row.
    Confirm,
    OpenLevels,
    OpenHelp,
    Pause,
    /// Dismiss the top overlay: Esc, or a click outside it.
    Close,
    /// Open the tutor, or take it one stage deeper.
    Tutor,
    /// From the worked example back to your own board, the strategy's name
    /// still up, to look for the step yourself.
    TutorTryIt,
    /// Back to the worked example, from trying the step or being shown it.
    TutorExplain,
    /// Let the tutor do what it advises.
    TutorApply,
    CloseTutor,
    /// Step the worked example back (-1) or on (+1).
    ExampleStep(i8),
    /// Show the library's map, from the title menu.
    OpenLibrary,
    /// Move the map's highlight `(rows, columns)`.
    LibraryMove(i8, i8),
    /// Show a technique's lesson.
    LibraryOpen(Technique),
    /// Go to the previous (-1) or next (+1) technique's lesson.
    LibraryTurn(i8),
    /// From a lesson to the map; from the map to the title menu.
    LibraryBack,
    /// Scroll the steps of the lesson beside a worked example, or the
    /// text of the step the tutor shows.
    ScrollLesson(Scroll),
    /// Deal a game that uses the technique on the library's screen: the
    /// map's highlight or the open lesson (after asking, if a game would
    /// be lost).
    Practise,
}

/// How far to scroll a lesson's steps, or the step the tutor shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scroll {
    /// Back (-) or on (+) by some rows: the mouse wheel.
    Rows(i8),
    /// Back or on by a page: PgUp, PgDn.
    Pages(i8),
    /// To the top: Home.
    Top,
    /// To the bottom: End.
    End,
}

/// How far the tutor has gone with its advice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TutorStage {
    /// Notes aren't filled in yet: a word to try first, which names no
    /// strategy and so costs nothing. It may name cells to note.
    TryFirst,
    /// Only the strategy's name, so you can hunt for it yourself.
    Nudge,
    /// The strategy in plain steps, and a worked example on a sample
    /// board, at one of its `EXAMPLE_STAGES`.
    Explain { stage: u8 },
    /// The strategy's name again, beside your own board, while you try it.
    TryIt,
    /// The step itself, on your own board.
    ShowMe,
}

/// The worked example's stages: what's involved, then the links, then
/// the result. The lesson beside it has the same three.
pub const EXAMPLE_STAGES: u8 = tutor::lessons::STAGES;

/// The tutor's pane: what it made of the board when it was opened, and
/// how far it has gone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tutor {
    pub mode: NoteMode,
    pub advice: Advice,
    pub stage: TutorStage,
}

impl Tutor {
    /// Whether `a` can do it for you: place a single or clear the
    /// eliminated notes once the step is shown, or place one digit when
    /// no strategy applies. Eliminations need full notes to clear.
    pub fn can_apply(&self) -> bool {
        self.stage != TutorStage::TryFirst
            && rules::can_apply(self.mode, &self.advice, self.stage == TutorStage::ShowMe)
    }
}

/// A row of the title-screen menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuRow {
    Continue,
    Level(Difficulty),
    Library,
    Stats,
}

/// The title menu, with "Continue" first: without a saved game it starts
/// at the second row.
const MENU: [MenuRow; 8] = [
    MenuRow::Continue,
    MenuRow::Level(Difficulty::Easy),
    MenuRow::Level(Difficulty::Medium),
    MenuRow::Level(Difficulty::Hard),
    MenuRow::Level(Difficulty::Master),
    MenuRow::Level(Difficulty::Zen),
    MenuRow::Library,
    MenuRow::Stats,
];

pub struct App {
    pub game: Option<Game>,
    pub overlays: Vec<Overlay>,
    /// Highlighted row of the title-screen menu (see [`App::menu_rows`]).
    pub menu_cursor: usize,
    pub last_level: Difficulty,
    /// A puzzle at this level has been asked for; the event loop deals it
    /// before drawing the next frame.
    pub dealing: Option<Difficulty>,
    /// A saved game, offered as "Continue" on the title screen.
    pub resume: Option<Game>,
    pub stats: Stats,
    /// The last solve set a new best time.
    pub new_best: bool,
    /// The best time the last solve was up against.
    pub previous_best: Option<Duration>,
    /// The tutor's pane, while it is open.
    pub tutor: Option<Tutor>,
    pub finder: Finder,
    /// The techniques library, while it is on screen instead of the title
    /// menu. Only reachable from the title menu.
    pub library: Option<Library>,
    /// How many rows the lesson's steps are scrolled beside the example,
    /// or the text of the step the tutor shows.
    pub lesson_scroll: usize,
    store: Store,
    last_saved: Instant,
    /// Whether the terminal window has focus, as far as we know.
    focused: bool,
    /// Whether the screen is big enough to show the game.
    fits: bool,
    /// How wide the screen is, which sets how wide the tutor's pane and
    /// a lesson's are, and so how their text wraps and scrolls.
    width: u16,
    /// Saving has failed and the player has been told.
    storage_failing: bool,
}

/// `(rows, columns)` an arrow key, or the letter that stands for it,
/// points.
fn direction(code: KeyCode) -> Option<(i8, i8)> {
    use KeyCode::{Char, Down, Left, Right, Up};

    match code {
        Up | Char('k') => Some((-1, 0)),
        Down | Char('j') => Some((1, 0)),
        Left | Char('h') => Some((0, -1)),
        Right | Char('l') => Some((0, 1)),
        _ => None,
    }
}

/// Up and down on a menu.
fn cursor_key(code: KeyCode) -> Option<Action> {
    match direction(code) {
        Some((-1, 0)) => Some(Action::CursorUp),
        Some((1, 0)) => Some(Action::CursorDown),
        _ => None,
    }
}

/// How a lesson is read: left and right through its stages, the page keys
/// through its text.
fn lesson_key(code: KeyCode) -> Option<Action> {
    use KeyCode::{Char, End, Home, Left, PageDown, PageUp, Right};

    match code {
        Left | Char('h') => Some(Action::ExampleStep(-1)),
        Right | Char('l') => Some(Action::ExampleStep(1)),
        PageUp => Some(Action::ScrollLesson(Scroll::Pages(-1))),
        PageDown => Some(Action::ScrollLesson(Scroll::Pages(1))),
        Home => Some(Action::ScrollLesson(Scroll::Top)),
        End => Some(Action::ScrollLesson(Scroll::End)),
        _ => None,
    }
}

/// Keys in the library: the map's arrows, or a lesson's steps and pages.
fn library_key(library: Library, code: KeyCode) -> Option<Action> {
    use KeyCode::{Char, Enter, Esc, F};
    use Library::{Lesson, Map};

    let action = match (library, code) {
        (_, Esc) => Action::LibraryBack,
        (_, Char('?') | F(1)) => Action::OpenHelp,
        (_, Char('d')) => Action::Practise,
        (Map { at }, Enter | Char(' ')) => Action::LibraryOpen(at),
        (Map { .. }, _) => {
            let (rows, columns) = direction(code)?;
            Action::LibraryMove(rows, columns)
        }
        (Lesson { .. }, _) => match (lesson_key(code), direction(code)) {
            (Some(action), _) => action,
            (None, Some((rows, 0))) => Action::LibraryTurn(rows),
            _ => return None,
        },
    };
    Some(action)
}

/// The level bound to a number key on the level menus (`1` = Easy).
fn level_for_key(code: KeyCode) -> Option<Action> {
    let KeyCode::Char(c) = code else { return None };
    let i = c.to_digit(10)?.checked_sub(1)?;
    let level = Difficulty::ALL.get(usize::try_from(i).ok()?)?;
    Some(Action::StartLevel(*level))
}

impl App {
    /// Start on the title screen, offering any saved game from `store`.
    pub fn new(store: Store) -> Self {
        let resume = store.load_game();
        let last_level = resume.as_ref().map_or(Difficulty::Easy, |g| g.difficulty);
        let mut app = Self {
            game: None,
            overlays: Vec::new(),
            menu_cursor: 0,
            last_level,
            dealing: None,
            resume,
            stats: store.load_stats().ok().flatten().unwrap_or_default(),
            new_best: false,
            previous_best: None,
            tutor: None,
            finder: Finder::Off,
            library: None,
            lesson_scroll: 0,
            store,
            last_saved: Instant::now(),
            focused: true,
            fits: true,
            width: ui::MIN_W,
            storage_failing: false,
        };
        if app.resume.is_none() {
            app.menu_cursor = app.menu_row_of(last_level);
        }
        app
    }

    /// The title menu: "Continue" first when there's a saved game, the
    /// library and stats last.
    pub fn menu_rows(&self) -> &'static [MenuRow] {
        &MENU[usize::from(self.resume.is_none())..]
    }

    fn menu_row_of(&self, level: Difficulty) -> usize {
        usize::from(self.resume.is_some()) + level.index()
    }

    pub fn top(&self) -> Option<Overlay> {
        self.overlays.last().copied()
    }

    /// The technique a puzzle has been asked for to practise: the event
    /// loop searches while this is `Some`, and Esc ends it. `Searching` is
    /// only ever the top overlay (its one key is Esc, and a click under any
    /// overlay can only close it), so the top being `Searching(t)` is the same
    /// as a search running.
    pub fn practising(&self) -> Option<Technique> {
        match self.top() {
            Some(Overlay::Searching(t)) => Some(t),
            _ => None,
        }
    }

    /// Translate a key press into an action for whatever has focus.
    pub fn key_action(&self, code: KeyCode, mods: KeyModifiers) -> Option<Action> {
        use KeyCode::{Char, Enter, Esc, F};

        if mods.contains(KeyModifiers::CONTROL) {
            return match code {
                Char('c' | 'q') => Some(Action::Quit),
                Char('z') if self.fits => Some(Action::Board(BoardAction::Undo)),
                Char('r' | 'y') if self.fits => Some(Action::Board(BoardAction::Redo)),
                _ => None,
            };
        }
        if let Char('q' | 'Q') = code {
            return Some(Action::Quit);
        }
        // Nothing else while the screen is too small to show what a key
        // would do.
        if !self.fits {
            return None;
        }
        let action = match self.top() {
            None => return self.base_key(code),
            Some(Overlay::Help) => match code {
                Esc | Enter | Char(' ' | '?') | F(1) => Action::Close,
                _ => return None,
            },
            Some(Overlay::Levels { .. }) => match code {
                Enter | Char(' ') => Action::Confirm,
                Esc | Char('d') => Action::Close,
                _ => return cursor_key(code).or(level_for_key(code)),
            },
            Some(Overlay::Paused) => match code {
                Esc | Enter | Char(' ' | 'p' | 'P') => Action::Close,
                Char('?') | F(1) => Action::OpenHelp,
                _ => return None,
            },
            Some(Overlay::Won) => match code {
                Enter | Char('n' | 'N') => Action::NewGame,
                Char('d') => Action::OpenLevels,
                Char('m') => Action::ToTitle,
                Esc => Action::Close,
                Char('?') | F(1) => Action::OpenHelp,
                _ => return None,
            },
            Some(Overlay::Confirm(_)) => match code {
                Enter | Char('y' | 'Y') => Action::Confirm,
                Esc | Char('n' | 'N') => Action::Close,
                _ => return None,
            },
            Some(Overlay::Stats) => match code {
                Esc | Enter | Char(' ' | '7') => Action::Close,
                _ => return None,
            },
            Some(Overlay::Searching(_)) => match code {
                Esc => Action::Close,
                _ => return None,
            },
            Some(Overlay::SearchFailed(_)) => match code {
                Esc | Enter | Char(' ') => Action::Close,
                _ => return None,
            },
        };
        Some(action)
    }

    /// Keys for the base screen, when no overlay is open.
    fn base_key(&self, code: KeyCode) -> Option<Action> {
        use BoardAction::{
            Digit, Erase, FillNotes, Find, Light, Move, NextEmpty, Redo, ToggleNotes, Undo,
        };
        use KeyCode::{BackTab, Backspace, Char, Delete, Enter, Esc, F, Tab};

        let Some(game) = &self.game else {
            if let Some(library) = self.library {
                return library_key(library, code);
            }
            // Title menu.
            return match code {
                Enter | Char(' ') => Some(Action::Confirm),
                Char('?') | F(1) => Some(Action::OpenHelp),
                Char('c') if self.resume.is_some() => Some(Action::Continue),
                Char('6') => Some(Action::OpenLibrary),
                Char('7') => Some(Action::OpenStats),
                _ => cursor_key(code).or(level_for_key(code)),
            };
        };
        let explaining = self.explaining();
        // A lesson scrolls, and so does a step on show me; there the
        // arrows still move about your board.
        let scrolling = explaining || self.showing_step();
        let lesson = lesson_key(code).filter(|action| match action {
            Action::ExampleStep(_) => explaining,
            _ => scrolling,
        });
        if lesson.is_some() {
            return lesson;
        }
        if let Some((rows, columns)) = direction(code) {
            return (!explaining).then_some(Action::Board(Move(rows.into(), columns.into())));
        }
        let action = match code {
            Char('d') => Action::OpenLevels,
            Char('?') | F(1) => Action::OpenHelp,
            Char('N') => Action::NewGame,
            Char('m') => Action::ToTitle,
            // A finished board only takes navigation and "what next" keys.
            Enter | Char('n') if game.completed => Action::NewGame,
            Char('w') if game.completed => Action::ShowResult,
            _ if game.completed => return None,
            Char(c @ '1'..='9') => Action::Board(Digit(c as u8 - b'0')),
            Char('0' | 'x' | 'X' | 'e' | 'E') | Backspace | Delete => Action::Board(Erase),
            Char('n') => Action::Board(ToggleNotes),
            Char('f') => Action::Board(Find),
            Char('F') => Action::Board(FillNotes),
            Tab => Action::Board(NextEmpty { back: false }),
            BackTab => Action::Board(NextEmpty { back: true }),
            Char('u' | 'U') => Action::Board(Undo),
            Char('r') => Action::Board(Redo),
            Char('R') => Action::Restart,
            Char('t') => Action::Tutor,
            Char('a') if self.tutor.is_some() => Action::TutorApply,
            Char('b') if self.tutor.is_some() => Action::TutorExplain,
            Enter if explaining => Action::TutorTryIt,
            Enter | Char(' ') => Action::Board(Light),
            Esc if self.finder == Finder::Asking => Action::Board(Find),
            Esc if self.tutor.is_some() => Action::CloseTutor,
            Esc if self.finder != Finder::Off => Action::Board(Find),
            Char('p' | 'P') => Action::Pause,
            _ => return None,
        };
        // The board on screen is an example: yours waits for you.
        if explaining && matches!(action, Action::Board(_) | Action::Restart) {
            return None;
        }
        Some(action)
    }

    /// Whether the tutor is showing its worked example in place of
    /// your board.
    fn explaining(&self) -> bool {
        self.tutor
            .as_ref()
            .is_some_and(|t| matches!(t.stage, TutorStage::Explain { .. }))
    }

    /// Whether the tutor is showing its step on your board.
    fn showing_step(&self) -> bool {
        self.tutor
            .as_ref()
            .is_some_and(|t| t.stage == TutorStage::ShowMe)
    }

    /// Apply an action. Returns true when the app should quit.
    pub fn apply(&mut self, action: Action) -> bool {
        let lesson_before = self.lesson_shown();
        match action {
            Action::Quit => return true,
            Action::Board(b) => self.play(b),
            Action::NewGame => self.new_game(self.last_level),
            Action::StartLevel(level) => self.new_game(level),
            Action::Continue => self.continue_saved(),
            Action::Restart => self.ask_restart(),
            Action::ToTitle => self.back_to_title(),
            Action::ShowResult => self.show_result(),
            Action::OpenStats => {
                if self.game.is_none() && self.library.is_none() {
                    self.overlays.push(Overlay::Stats);
                }
            }
            Action::CursorUp => self.move_cursor(-1),
            Action::CursorDown => self.move_cursor(1),
            Action::Confirm => self.confirm(),
            Action::OpenLevels => self.overlays.push(Overlay::Levels {
                cursor: self.last_level.index(),
            }),
            Action::OpenHelp => self.overlays.push(Overlay::Help),
            Action::Pause => self.pause(),
            Action::Close => self.close_top(),
            Action::Tutor => self.ask_tutor(),
            Action::TutorTryIt => self.try_it(),
            Action::TutorExplain => self.explain_again(),
            Action::TutorApply => self.apply_tutor(),
            Action::CloseTutor => self.tutor = None,
            Action::ExampleStep(delta) => self.step_example(delta),
            Action::OpenLibrary
            | Action::LibraryMove(..)
            | Action::LibraryOpen(_)
            | Action::LibraryTurn(_)
            | Action::LibraryBack => self.browse(action),
            Action::ScrollLesson(scroll) => self.scroll_lesson(scroll),
            Action::Practise => self.practise(),
        }
        self.follow_lesson(lesson_before);
        false
    }

    /// The technique whose worked example is on screen, if one is, and
    /// the example's stage: the tutor's while it explains, or the library
    /// lesson's.
    pub fn lesson_shown(&self) -> Option<(Technique, u8)> {
        match (&self.tutor, self.library) {
            (
                Some(Tutor {
                    advice: Advice::Step(step),
                    stage: TutorStage::Explain { stage },
                    ..
                }),
                _,
            ) => Some((step.technique, *stage)),
            (None, Some(Library::Lesson { at, stage })) => Some((at, stage)),
            _ => None,
        }
    }

    /// The lesson beside the example on screen, as its pane lays it out.
    fn steps_view(&self) -> Option<StepsView> {
        let width = ui::tutor::text_w(ui::lesson_pane_w(self.width));
        self.lesson_shown()
            .and_then(|(t, stage)| ui::tutor::steps_view(t, stage, self.library.is_some(), width))
    }

    /// The step the tutor shows, as its pane lays it out.
    fn show_me_view(&self) -> Option<ShowMeView> {
        let width = ui::tutor::text_w(ui::tutor_pane_w(self.width));
        ui::tutor::show_me_view(self.tutor.as_ref()?, width)
    }

    /// The furthest the lesson's steps, or the step the tutor shows,
    /// scroll; 0 when nothing does.
    fn scroll_max(&self) -> usize {
        self.steps_view()
            .map(|v| v.scroll_max())
            .or_else(|| self.show_me_view().map(|v| v.scroll_max()))
            .unwrap_or(0)
    }

    /// PgUp, PgDn, Home, End and the wheel: scroll the lesson's steps, or
    /// the step the tutor shows, no further than they go. A lesson's pages
    /// stop at its steps; a step's are a window each.
    fn scroll_lesson(&mut self, scroll: Scroll) {
        if !self.overlays.is_empty() {
            return;
        }
        let at = self.lesson_scroll;
        let to = |end: usize, page: &dyn Fn(i8) -> usize| match scroll {
            Scroll::Rows(n) => at.saturating_add_signed(isize::from(n)).min(end),
            Scroll::Pages(n) => page(n),
            Scroll::Top => 0,
            Scroll::End => end,
        };
        if let Some(view) = self.steps_view() {
            self.lesson_scroll = to(view.scroll_max(), &|n| view.page(at, n));
        } else if let Some(view) = self.show_me_view() {
            self.lesson_scroll = to(view.scroll_max(), &|n| {
                at.saturating_add_signed(isize::from(n) * view.window as isize)
                    .min(view.scroll_max())
            });
        }
    }

    /// After an action: a lesson or a stage of it new on screen starts at
    /// the top. Anything else, such as a popup opening or closing over it,
    /// keeps the place.
    fn follow_lesson(&mut self, before: Option<(Technique, u8)>) {
        let Some((t, stage)) = self.lesson_shown() else {
            return;
        };
        match before {
            Some((was, was_at)) if was == t => {
                // Each stage shows its own steps, from the top.
                if was_at != stage {
                    self.lesson_scroll = 0;
                }
            }
            _ => self.lesson_scroll = 0,
        }
    }

    fn confirm(&mut self) {
        match self.top() {
            Some(Overlay::Levels { cursor }) => self.new_game(Difficulty::ALL[cursor]),
            Some(Overlay::Confirm(ask)) => {
                self.overlays.pop();
                match ask {
                    Ask::NewGame(level) => {
                        self.give_up();
                        self.request_new_game(level);
                    }
                    Ask::Restart => self.restart(),
                    // The game it replaces is given up only once a
                    // puzzle is found: Esc before then keeps it whole.
                    Ask::Practise(t) => self.request_practice(t),
                }
            }
            None if self.game.is_none() => match self.menu_rows()[self.menu_cursor] {
                MenuRow::Continue => self.continue_saved(),
                MenuRow::Level(level) => self.new_game(level),
                MenuRow::Library => self.browse(Action::OpenLibrary),
                MenuRow::Stats => self.overlays.push(Overlay::Stats),
            },
            _ => {}
        }
    }

    /// The unfinished game a new puzzle would replace, if it has been
    /// begun (so dropping it costs the streak): the one on screen, or on
    /// the title menu the saved one.
    pub fn at_stake(&self) -> Option<&Game> {
        let game = match (&self.game, &self.resume) {
            (Some(game), _) | (None, Some(game)) => game,
            (None, None) => return None,
        };
        (!game.completed && game.begun()).then_some(game)
    }

    /// Deal a new puzzle at `level`, first asking if that throws away a
    /// game in progress.
    fn new_game(&mut self, level: Difficulty) {
        if self.at_stake().is_some() {
            if let Some(Overlay::Levels { .. }) = self.top() {
                self.overlays.pop();
            }
            self.overlays.push(Overlay::Confirm(Ask::NewGame(level)));
        } else {
            self.request_new_game(level);
        }
    }

    /// The game in progress is being dropped for a new one: that ends its
    /// level's streak.
    fn give_up(&mut self) {
        if let Some(level) = self.at_stake().map(|g| g.difficulty) {
            let ((), saved) = self.update_stats(|stats| stats.abandon(level));
            self.report(saved, "Couldn't save stats");
        }
    }

    /// Change the stats, building on what's on disk now: another running
    /// tudoku may have recorded solves since we loaded. If the file can't
    /// be read, the change stays in memory, since writing would replace
    /// records we never saw.
    fn update_stats<T>(&mut self, change: impl FnOnce(&mut Stats) -> T) -> (T, io::Result<()>) {
        let read = self.store.load_stats().map(|on_disk| {
            if let Some(stats) = on_disk {
                self.stats = stats;
            }
        });
        let out = change(&mut self.stats);
        let saved = read.and_then(|()| self.store.save_stats(&self.stats));
        (out, saved)
    }

    /// `R`: ask before clearing the board, if there's anything on it.
    fn ask_restart(&mut self) {
        let Some(g) = &mut self.game else { return };
        if !g.running() || !self.overlays.is_empty() {
            return;
        }
        if g.has_progress() {
            self.overlays.push(Overlay::Confirm(Ask::Restart));
        } else {
            g.say("Nothing to clear yet");
        }
    }

    fn restart(&mut self) {
        let Some(g) = &mut self.game else { return };
        if g.restart() {
            self.tutor = None;
            self.finder = Finder::Off;
            self.save();
        }
    }

    /// `m`: back to the title menu, where the game waits as "Continue"
    /// with its clock stopped. A finished game is simply left.
    fn back_to_title(&mut self) {
        let Some(g) = &mut self.game else { return };
        g.set_paused(true);
        self.save();
        let game = self.game.take().filter(|g| !g.completed);
        self.resume = game;
        self.tutor = None;
        self.overlays.clear();
        self.menu_cursor = if self.resume.is_some() {
            0
        } else {
            self.menu_row_of(self.last_level)
        };
    }

    /// `w`: the "Solved!" popup again, after Esc put it away.
    fn show_result(&mut self) {
        if self.game.as_ref().is_some_and(|g| g.completed) && self.overlays.is_empty() {
            self.overlays.push(Overlay::Won);
        }
    }

    fn move_cursor(&mut self, delta: isize) {
        let rows = self.menu_rows().len();
        let (cursor, n) = match self.overlays.last_mut() {
            Some(Overlay::Levels { cursor }) => (cursor, Difficulty::ALL.len()),
            None if self.game.is_none() => (&mut self.menu_cursor, rows),
            _ => return,
        };
        *cursor = (*cursor as isize + delta).rem_euclid(n as isize) as usize;
    }

    fn continue_saved(&mut self) {
        if let Some(mut game) = self.resume.take() {
            // Restored games wait with the clock stopped; it runs again now.
            game.set_paused(false);
            self.start_game(game);
        }
    }

    /// Save the game in progress, so quitting (or a crash, or a closed
    /// window) loses nothing. Finished games aren't kept.
    pub fn save(&mut self) {
        self.last_saved = Instant::now();
        let saved = self.write_game();
        self.report(saved, "Couldn't save");
    }

    /// The final save on the way out. Its error is the caller's to show,
    /// since by then the screen is gone.
    pub fn save_on_exit(&self) -> io::Result<()> {
        self.write_game()
    }

    fn write_game(&self) -> io::Result<()> {
        match &self.game {
            Some(game) if !game.completed => self.store.save_game(game),
            _ => Ok(()),
        }
    }

    /// Tell the player when storage starts failing, once, rather than
    /// drowning out every move's feedback with the same error.
    fn report(&mut self, result: io::Result<()>, what: &str) {
        match result {
            Ok(()) => self.storage_failing = false,
            Err(_) if self.storage_failing => {}
            Err(e) => {
                // With no game on screen there is nothing to say it on:
                // stay unflagged so the next failure is told.
                if let Some(game) = &mut self.game {
                    self.storage_failing = true;
                    game.say(&format!("{what}: {e}"));
                }
            }
        }
    }

    /// Every edit saves at once; this also keeps the clock and selection
    /// fresh on disk while the player is just thinking.
    pub fn autosave(&mut self) {
        let running = self.game.as_ref().is_some_and(Game::running);
        if running && self.last_saved.elapsed() >= AUTOSAVE_EVERY {
            self.save();
        }
    }

    /// Record a solve and forget the save.
    fn finish(&mut self) {
        self.tutor = None;
        self.finder = Finder::Off;
        let Some(game) = &self.game else { return };
        let (level, time, helped) = (game.difficulty, game.elapsed(), game.tutor_used);
        let ((previous, new_best), stats_saved) = self.update_stats(|stats| {
            let previous = stats.level(level).best();
            (previous, stats.record(level, time, helped))
        });
        self.previous_best = previous;
        self.new_best = new_best;
        // Clear the save even if the stats can't be written: a solved
        // puzzle must never come back as "Continue".
        let cleared = self.store.clear_game();
        self.report(stats_saved.and(cleared), "Couldn't save stats");
        self.overlays.push(Overlay::Won);
    }

    fn close_top(&mut self) {
        let closed = self.overlays.pop();
        let Some(g) = &mut self.game else { return };
        match closed {
            Some(Overlay::Paused) => g.set_paused(false),
            Some(Overlay::Won) => g.say("w shows the result again"),
            _ => {}
        }
    }

    /// How wide the screen is. Text that wraps wider scrolls less: the
    /// scroll comes back to the new end if it was past it.
    pub fn set_width(&mut self, width: u16) {
        if width != self.width {
            self.width = width;
            self.lesson_scroll = self.lesson_scroll.min(self.scroll_max());
        }
    }

    /// Whether the screen can show the game. A screen too small to show it
    /// pauses it, since you can't see what the clock is timing.
    pub fn set_fits(&mut self, fits: bool) {
        self.fits = fits;
        if !fits {
            self.pause();
        }
    }

    /// Hide the board and stop the clock, on top of whatever is open.
    pub fn pause(&mut self) {
        let Some(g) = &mut self.game else { return };
        if !g.running() {
            return;
        }
        g.set_paused(true);
        self.overlays.push(Overlay::Paused);
        self.save();
    }

    /// The terminal window gained or lost focus. Walking away pauses the
    /// game, so the clock never runs while you're elsewhere.
    pub fn set_focus(&mut self, focused: bool) {
        self.focused = focused;
        if !focused {
            self.pause();
        }
    }

    fn play(&mut self, action: BoardAction) {
        if !self.overlays.is_empty() || self.explaining() {
            return;
        }
        let showing_step = self.showing_step();
        let Some(g) = &mut self.game else { return };
        let was_done = g.completed;
        let was = g.values[g.selected_idx()];
        // Whether the game changed, so there's something to save.
        let edit = match action {
            BoardAction::Move(dr, dc) => {
                g.move_selection(dr, dc);
                false
            }
            BoardAction::Select(r, c) => {
                g.click(r, c);
                if !showing_step && g.running() {
                    self.finder = light(g, self.finder);
                }
                false
            }
            BoardAction::Light => {
                if !showing_step && g.running() {
                    self.finder = light(g, self.finder);
                }
                false
            }
            // All nine are in: it could only be a mistake or a useless note,
            // and there is nowhere left to look for it.
            BoardAction::Digit(d) if g.running() && all_in(g, d) => {
                g.say(&format!("All nine {d}s are in"));
                false
            }
            BoardAction::Digit(d) if self.finder == Finder::Asking => {
                self.finder = Finder::On(d);
                false
            }
            BoardAction::Digit(d) => g.enter_digit(d),
            BoardAction::Erase => g.erase(),
            BoardAction::ToggleNotes => g.toggle_notes_mode(),
            BoardAction::Undo | BoardAction::Redo => {
                let stepped = if action == BoardAction::Undo {
                    g.undo()
                } else {
                    g.redo()
                };
                // What the last move said is no longer so.
                if stepped {
                    g.say("");
                }
                stepped
            }
            BoardAction::NextEmpty { back } => {
                g.select_empty(back);
                false
            }
            BoardAction::FillNotes => g.fill_notes(),
            // The step has the board to itself.
            BoardAction::Find if showing_step => {
                g.say("Esc closes the tutor, then f finds");
                false
            }
            BoardAction::Find => {
                self.finder = match self.finder {
                    Finder::Off if g.running() => Finder::Asking,
                    _ => Finder::Off,
                };
                false
            }
        };
        // The digit lit from this cell has gone from it: a new one was wanted
        // here, not a look at the old.
        if edit && was != 0 && self.finder == Finder::On(was) && g.values[g.selected_idx()] != was {
            self.finder = Finder::Off;
        }
        let solved = g.completed && !was_done;
        // Save before the tutor re-checks: that runs the solver, and the
        // edit must not be lost if it fails.
        if solved {
            self.finish();
        } else if edit {
            self.save();
        }
        if edit {
            self.drop_stale_tutor();
            self.release_finished();
        }
    }

    /// Put out a lit digit once all nine are in: there is nowhere left to
    /// look for it.
    fn release_finished(&mut self) {
        if let (Finder::On(d), Some(g)) = (self.finder, &self.game)
            && all_in(g, d)
        {
            self.finder = Finder::Off;
        }
    }

    /// Enter on the worked example: your board again, with the strategy's
    /// name beside it, to find the step yourself. It costs nothing more.
    fn try_it(&mut self) {
        if let Some(t) = &mut self.tutor
            && self.overlays.is_empty()
            && matches!(t.stage, TutorStage::Explain { .. })
        {
            t.stage = TutorStage::TryIt;
        }
    }

    /// `b`: the worked example again, from its first stage.
    fn explain_again(&mut self) {
        if let Some(t) = &mut self.tutor
            && self.overlays.is_empty()
            && matches!(t.stage, TutorStage::TryIt | TutorStage::ShowMe)
            && rules::has_example(&t.advice)
        {
            t.stage = TutorStage::Explain { stage: 0 };
        }
    }

    /// `t`: open the tutor on a nudge, or take it one stage deeper: the
    /// worked example, then the step on your board. Each fresh opening
    /// counts against the puzzle's best time.
    fn ask_tutor(&mut self) {
        if !self.overlays.is_empty() {
            return;
        }
        let Some(g) = &mut self.game else { return };
        if !g.running() {
            return;
        }
        if self.finder == Finder::Asking {
            self.finder = Finder::Off;
        }
        if let Some(t) = &mut self.tutor {
            match (&t.advice, t.stage) {
                // Asked again after the word to try first: that's help.
                (_, TutorStage::TryFirst) => {
                    t.stage = TutorStage::Nudge;
                    g.use_tutor();
                    self.save();
                }
                (Advice::Step(_), TutorStage::Nudge) if rules::has_example(&t.advice) => {
                    t.stage = TutorStage::Explain { stage: 0 };
                }
                (Advice::Step(_), _) => {
                    // Asked again on Show me: keep the place.
                    if t.stage != TutorStage::ShowMe {
                        self.lesson_scroll = 0;
                    }
                    t.stage = TutorStage::ShowMe;
                }
                _ => {}
            }
            return;
        }
        let (mode, advice) = tutor::consult(g);
        // The tutor points at the cell it is talking about.
        if let Advice::WrongDigit(i) | Advice::WrongNotes(i) = advice {
            g.set_selected(row_of(i), col_of(i));
        }
        // With notes still to fill in, there's more to try alone first.
        // A wrong digit is always worth hearing about at once.
        let try_first = rules::starts_with_try_first(mode, &advice);
        if try_first && let Some(&i) = rules::cells_to_note(g).first() {
            g.set_selected(row_of(i), col_of(i));
        }
        self.tutor = Some(Tutor {
            mode,
            advice,
            stage: if try_first {
                TutorStage::TryFirst
            } else {
                TutorStage::Nudge
            },
        });
        self.lesson_scroll = 0;
        if !try_first {
            g.use_tutor();
            self.save();
        }
    }

    /// `←` / `→`: step the worked example back or on, within its stages,
    /// in the tutor or in a library lesson.
    fn step_example(&mut self, delta: i8) {
        if !self.overlays.is_empty() {
            return;
        }
        let stage = match (&mut self.tutor, &mut self.library) {
            (
                Some(Tutor {
                    stage: TutorStage::Explain { stage },
                    ..
                }),
                _,
            )
            | (None, Some(Library::Lesson { stage, .. })) => stage,
            _ => return,
        };
        *stage = stage.saturating_add_signed(delta).min(EXAMPLE_STAGES - 1);
    }

    /// Find your way about the library: open it from the title menu, move
    /// over the map, open a lesson, turn its pages, and back out. Each
    /// lesson starts at the example's first stage.
    fn browse(&mut self, action: Action) {
        if !self.overlays.is_empty() || self.game.is_some() {
            return;
        }
        use Library::{Lesson, Map};
        self.library = match (self.library, action) {
            (None, Action::OpenLibrary) => Some(Map {
                at: Technique::FullHouse,
            }),
            (Some(Map { at }), Action::LibraryMove(dr, dc)) => Some(Map {
                at: library::map_move(at, dr, dc),
            }),
            (Some(Map { .. }), Action::LibraryOpen(at)) => Some(Lesson { at, stage: 0 }),
            // Past the first or last technique, nothing moves.
            (Some(Lesson { at, stage }), Action::LibraryTurn(delta)) => {
                let next = library::turn(at, delta);
                let stage = if next == at { stage } else { 0 };
                Some(Lesson { at: next, stage })
            }
            (Some(Lesson { at, .. }), Action::LibraryBack) => Some(Map { at }),
            (Some(Map { .. }), Action::LibraryBack) => None,
            (library, _) => library,
        };
    }

    /// `a`: do what the tutor advises, then put the tutor away.
    fn apply_tutor(&mut self) {
        if !self.overlays.is_empty() {
            return;
        }
        let (Some(g), Some(t)) = (&mut self.game, &self.tutor) else {
            return;
        };
        if !g.running() {
            return;
        }
        if !t.can_apply() {
            g.say(match (&t.advice, t.stage) {
                (Advice::WrongDigit(_) | Advice::WrongNotes(_), _) => "Fix that first",
                (Advice::Step(_), TutorStage::ShowMe) => {
                    "a clears notes once every empty cell has them"
                }
                _ => "t until the tutor shows the step, then a",
            });
            return;
        }
        if !rules::apply(g, t.mode, &t.advice) {
            return;
        }
        let done = g.completed;
        self.tutor = None;
        self.release_finished();
        if done {
            self.finish();
        } else {
            self.save();
        }
    }

    /// After an edit, close the tutor if the board no longer reads the way
    /// it did when the tutor was opened.
    fn drop_stale_tutor(&mut self) {
        let (Some(g), Some(t)) = (&self.game, &self.tutor) else {
            return;
        };
        if rules::is_stale(g, t.mode, &t.advice) {
            self.tutor = None;
        }
    }

    /// `d` in the library: deal a game that uses the technique on screen,
    /// first asking if that throws away a game in progress.
    fn practise(&mut self) {
        if !self.overlays.is_empty() || self.game.is_some() {
            return;
        }
        let Some(Library::Map { at } | Library::Lesson { at, .. }) = self.library else {
            return;
        };
        if self.at_stake().is_some() {
            self.overlays.push(Overlay::Confirm(Ask::Practise(at)));
        } else {
            self.request_practice(at);
        }
    }

    /// Ask the event loop to search for a puzzle that uses `t`, with the
    /// note that says so on screen.
    fn request_practice(&mut self, t: Technique) {
        self.overlays.push(Overlay::Searching(t));
    }

    /// The practice search stopped without a puzzle: say so in place of
    /// the note, unless it was stopped meanwhile.
    pub fn practice_failed(&mut self) {
        let Some(t) = self.practising() else { return };
        self.overlays
            .retain(|o| !matches!(o, Overlay::Searching(_)));
        self.overlays.push(Overlay::SearchFailed(t));
    }

    /// The practice search found `deal`: play it as an ordinary game at
    /// its level, unless the search was stopped meanwhile.
    pub fn practice_found(&mut self, deal: Deal) {
        if self.practising().is_none() {
            return;
        }
        self.give_up();
        let level = level_of(deal.grade.hardest);
        self.start_game(Game::new(level, deal.puzzle, deal.solution));
    }

    fn request_new_game(&mut self, level: Difficulty) {
        self.tutor = None;
        self.dealing = Some(level);
        self.overlays.clear();
    }

    /// Swap in a new or resumed game (replacing any older save).
    pub fn start_game(&mut self, game: Game) {
        self.last_level = game.difficulty;
        self.game = Some(game);
        self.tutor = None;
        self.finder = Finder::Off;
        self.library = None;
        self.resume = None;
        self.dealing = None;
        self.new_best = false;
        self.overlays.clear();
        // A failure told on the game just replaced went with it.
        self.storage_failing = false;
        self.save();
        // Started while the player is in another window, or with the
        // window too small to show it: wait for them.
        if !self.focused || !self.fits {
            self.pause();
        }
    }
}

/// Whether all nine of `d` are on the board, rightly: a wrong copy doesn't
/// count.
fn all_in(game: &Game, d: u8) -> bool {
    game.remaining()[usize::from(d)] == 0
}

/// The finder after a click on the selected cell, or Enter there. A placed
/// digit lights, and puts itself out again; a cell in the light keeps it,
/// to work there; one that steps back from it puts it out. A cell with no
/// notes doesn't step back, as nothing in it says where the digit can't go.
/// A wrong digit isn't one to look for, nor one with all nine in.
fn light(game: &mut Game, finder: Finder) -> Finder {
    let i = game.selected_idx();
    let v = game.values[i];
    let next = match finder {
        _ if v != 0 => {
            if finder == Finder::On(v) || game.cell_error(i) || all_in(game, v) {
                Finder::Off
            } else {
                Finder::On(v)
            }
        }
        Finder::On(d) if game.notes[i] != 0 && game.notes[i] & (1 << d) == 0 => Finder::Off,
        _ => finder,
    };
    if finder != Finder::Off && next == Finder::Off {
        game.unpin();
    }
    next
}

#[cfg(test)]
mod tests;
