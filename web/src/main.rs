//! The page: tudoku's own app and screen, drawn in the browser by ratzilla's
//! DOM backend. There is nothing here on native targets.

#[cfg(target_arch = "wasm32")]
fn main() {
    console_error_panic_hook::set_once();
    wasm_bindgen_futures::spawn_local(page::run());
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {}

#[cfg(target_arch = "wasm32")]
mod page {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use ratzilla::event::{MouseButton, MouseEvent, MouseEventKind};
    use ratzilla::ratatui::backend::Backend;
    use ratzilla::ratatui::layout::{Rect, Size};
    use ratzilla::ratatui::{Terminal, TerminalOptions, Viewport};
    use ratzilla::{DomBackend, WebRenderer};
    use std::time::Duration;
    use tudoku::app::{Action, App};
    use tudoku::deal::{self, Progress, Search};
    use tudoku::drive::{SearchChange, search_change, wheel_action};
    use tudoku::game::Game;
    use tudoku::store::Store;
    use tudoku::time::Instant;
    use tudoku::ui::{self, Hit, MIN_H, MIN_W};
    use tudoku_web::{fit, keys, shipped};
    use wasm_bindgen::{JsCast, closure::Closure};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Document, Element, HtmlElement, KeyboardEvent, WheelEvent};

    /// How long a practice search runs before a shipped puzzle is dealt instead.
    const SHIPPED_AFTER: Duration = Duration::from_secs(2);

    /// The font size a cell is first measured at.
    const PROBE_PX: f64 = 100.0;
    /// The most font sizes `fit_game` tries before it shows the still view.
    const FIT_TRIES: usize = 24;

    /// What the events and the frames share.
    struct Shared {
        app: App,
        /// The last frame's click targets.
        hits: Vec<Hit>,
        /// The pane the wheel scrolls in the last frame, if any.
        wheel: Option<Rect>,
        /// The last frame's size, in cells, for turning a point on the page into a cell
        /// (the wheel's; clicks are turned into cells by ratzilla).
        size: Size,
    }

    /// Applies `action`. The app asking to quit has nowhere to go in a browser: it goes to
    /// the title screen instead, as `m` does, and that saves the game (once).
    fn apply(app: &mut App, action: Action) {
        if app.apply(action) {
            app.apply(Action::ToTitle);
        }
    }

    pub async fn run() {
        let window = web_sys::window().expect("a window");
        let document = window.document().expect("a document");
        let body = document.body().expect("a body");
        // Touch only (phones, tablets): no keyboard to play with.
        let fine = window
            .match_media("(any-pointer: fine)")
            .ok()
            .flatten()
            .is_some_and(|m| m.matches());
        if !fine {
            let _ = body.class_list().add_1("still");
            return;
        }
        // Measure the page's own font, not the fallback shown while it loads. A font that
        // fails to load leaves the fallback.
        let _ = JsFuture::from(document.fonts().load("16px TudokuMono")).await;
        let game: HtmlElement = document
            .get_element_by_id("game")
            .expect("#game")
            .dyn_into()
            .expect("#game is an HTML element");
        let Some(cell) = cell_size(&document, &game, Some(PROBE_PX)) else {
            let _ = body.class_list().add_1("still");
            return;
        };
        let probe = (cell.w / PROBE_PX, cell.h / PROBE_PX);
        fit_game(&document, &body, &game, probe);
        // Sized again on every resize, and drawn on a new grid at the next frame.
        let resized = Rc::new(Cell::new(false));
        let on_resize = Closure::<dyn FnMut()>::new({
            let (document, body, game) = (document.clone(), body.clone(), game.clone());
            let resized = resized.clone();
            move || {
                fit_game(&document, &body, &game, probe);
                resized.set(true);
            }
        });
        let _ =
            window.add_event_listener_with_callback("resize", on_resize.as_ref().unchecked_ref());
        on_resize.forget();

        let shared = Rc::new(RefCell::new(Shared {
            app: App::new(Store::browser()),
            hits: Vec::new(),
            wheel: None,
            size: Size::default(),
        }));

        let on_key = Closure::<dyn FnMut(KeyboardEvent)>::new({
            let (shared, body) = (shared.clone(), body.clone());
            move |e: KeyboardEvent| {
                // Not while the still view shows, and not for the page's own links and
                // buttons' own keys: Enter and Space press them, Tab moves between them.
                if body.class_list().contains("still") {
                    return;
                }
                // Ctrl+C on selected page text copies it; the game's Quit is for no selection.
                if e.ctrl_key() {
                    let selected = web_sys::window()
                        .and_then(|w| w.get_selection().ok().flatten())
                        .is_some_and(|sel| !sel.is_collapsed());
                    if selected {
                        return;
                    }
                }
                let on_page = e
                    .target()
                    .and_then(|t| t.dyn_into::<Element>().ok())
                    .is_some_and(|t| match t.tag_name().as_str() {
                        "A" | "BUTTON" => matches!(e.key().as_str(), "Enter" | " " | "Tab"),
                        "INPUT" => true,
                        _ => false,
                    });
                if on_page {
                    return;
                }
                let Some((code, mods)) = keys::from_browser(
                    &e.key(),
                    e.ctrl_key(),
                    e.shift_key(),
                    e.alt_key(),
                    e.meta_key(),
                ) else {
                    return;
                };
                let mut s = shared.borrow_mut();
                // A key the game uses is kept from the browser; any other is left to it.
                if let Some(action) = s.app.key_action(code, mods) {
                    e.prevent_default();
                    apply(&mut s.app, action);
                }
            }
        });
        let _ = window.add_event_listener_with_callback("keydown", on_key.as_ref().unchecked_ref());
        on_key.forget();

        // The wheel over the lesson pane scrolls it. ratzilla doesn't report the wheel, so
        // it is turned into a cell here, against the same grid element, and by the same
        // scaling, as ratzilla's clicks.
        let on_wheel = Closure::<dyn FnMut(WheelEvent)>::new({
            let (shared, document) = (shared.clone(), document.clone());
            move |e: WheelEvent| {
                let Some(grid) = document.get_element_by_id("game_ratzilla_grid") else {
                    return;
                };
                let rect = grid.get_bounding_client_rect();
                let mut s = shared.borrow_mut();
                let Some((col, row)) = fit::cell_at(
                    f64::from(e.client_x()) - rect.left(),
                    f64::from(e.client_y()) - rect.top(),
                    rect.width(),
                    rect.height(),
                    s.size.width,
                    s.size.height,
                ) else {
                    return;
                };
                let dy = e.delta_y();
                if dy == 0.0 {
                    return;
                }
                if let Some(action) = wheel_action(s.wheel, col, row, dy < 0.0) {
                    e.prevent_default();
                    apply(&mut s.app, action);
                }
            }
        });
        let not_passive = web_sys::AddEventListenerOptions::new();
        not_passive.set_passive(false);
        let _ = game.add_event_listener_with_callback_and_add_event_listener_options(
            "wheel",
            on_wheel.as_ref().unchecked_ref(),
            &not_passive,
        );
        on_wheel.forget();

        // Looking away pauses the game; leaving the page saves it.
        let listen = |target: &web_sys::EventTarget, event: &str, f: Box<dyn FnMut()>| {
            let f = Closure::<dyn FnMut()>::new(f);
            let _ = target.add_event_listener_with_callback(event, f.as_ref().unchecked_ref());
            f.forget();
        };
        let focus = |on: bool| -> Box<dyn FnMut()> {
            let shared = shared.clone();
            Box::new(move || shared.borrow_mut().app.set_focus(on))
        };
        listen(&window, "blur", focus(false));
        listen(&window, "focus", focus(true));
        listen(
            &document,
            "visibilitychange",
            Box::new({
                let (shared, document) = (shared.clone(), document.clone());
                move || {
                    let mut s = shared.borrow_mut();
                    if document.hidden() {
                        s.app.set_focus(false);
                        s.app.save();
                    } else {
                        s.app.set_focus(true);
                    }
                }
            }),
        );
        listen(
            &window,
            "pagehide",
            Box::new({
                let shared = shared.clone();
                move || shared.borrow_mut().app.save()
            }),
        );

        let mut terminal = terminal(&game, &shared);
        let mut search: Option<Search> = None;
        let mut searching_since = Instant::now();
        every_frame(move || {
            // The still view hides the game: it is paused and not drawn, and the grid is
            // built again when the game comes back (`resized` stays set until then).
            let still = body.class_list().contains("still");
            if !still && resized.replace(false) {
                terminal = self::terminal(&game, &shared);
            }
            let mut guard = shared.borrow_mut();
            let s = &mut *guard;
            s.app.autosave();
            if let Some(level) = s.app.dealing {
                // Milliseconds, as in the terminal: dealt before this frame is drawn.
                let dealt = deal::deal(level, &mut rand::rng());
                s.app
                    .start_game(Game::new(level, dealt.puzzle, dealt.solution));
            }
            // The practice search works for one slice a frame.
            match search_change(s.app.practising(), search.as_ref().map(Search::technique)) {
                SearchChange::Start(t) => {
                    search = Some(Search::start(t));
                    searching_since = Instant::now();
                }
                SearchChange::Stop => search = None,
                SearchChange::Keep => {}
            }
            // A strategy that takes the browser too long to find gets a shipped puzzle.
            if let Some(t) = search.as_ref().map(Search::technique)
                && shipped::has(t)
                && searching_since.elapsed() >= SHIPPED_AFTER
                && let Some(shipped_deal) = shipped::deal(t, &mut rand::rng())
            {
                search = None;
                s.app.practice_found(shipped_deal.deal);
            }
            match search.as_ref().map(Search::poll) {
                Some(Progress::Found(found)) => {
                    search = None;
                    s.app.practice_found(found);
                }
                Some(Progress::Failed) => {
                    search = None;
                    s.app.practice_failed();
                }
                Some(Progress::Waiting) | None => {}
            }
            if still {
                s.app.set_fits(false);
                return;
            }
            terminal
                .draw(|f| {
                    let area = f.area();
                    s.app.set_fits(ui::fits(area));
                    s.app.set_width(area.width);
                    let ui::Drawn { hits, wheel } = ui::render(f, &s.app);
                    s.hits = hits;
                    s.wheel = wheel;
                    s.size = area.as_size();
                })
                .expect("drawing the game");
        });
    }

    /// A terminal on a new grid in `#game`, at the font `#game` has now, with left clicks
    /// going to the game.
    fn terminal(game: &HtmlElement, shared: &Rc<RefCell<Shared>>) -> Terminal<DomBackend> {
        // With an old grid in place, the backend would build its grid again at its first
        // draw and leave its click listener on the one it built here.
        game.set_inner_html("");
        let mut dom = DomBackend::new_by_id("game").expect("the DOM backend");
        // ratzilla gives the terminal the window's size at a guessed 10×20 px a cell, but
        // lays its grid out from the cell it measures: draw on the grid's size.
        let Size { width, height } = dom.window_size().expect("the grid's size").columns_rows;
        let viewport = Viewport::Fixed(Rect::new(0, 0, width, height));
        let mut terminal =
            Terminal::with_options(dom, TerminalOptions { viewport }).expect("a terminal");
        let shared = shared.clone();
        terminal
            .on_mouse_event(move |e: MouseEvent| {
                if e.kind != MouseEventKind::ButtonDown(MouseButton::Left) {
                    return;
                }
                let mut s = shared.borrow_mut();
                if let Some(action) = ui::hit_at(&s.hits, e.col, e.row) {
                    apply(&mut s.app, action);
                }
            })
            .expect("clicks");
        terminal
    }

    /// Calls `frame` on every animation frame for as long as the page is open.
    fn every_frame(mut frame: impl FnMut() + 'static) {
        let next = Rc::new(RefCell::new(None::<Closure<dyn FnMut()>>));
        let again = next.clone();
        *next.borrow_mut() = Some(Closure::new(move || {
            frame();
            request_frame(again.borrow().as_ref());
        }));
        request_frame(next.borrow().as_ref());
    }

    fn request_frame(callback: Option<&Closure<dyn FnMut()>>) {
        if let (Some(window), Some(callback)) = (web_sys::window(), callback) {
            let _ = window.request_animation_frame(callback.as_ref().unchecked_ref());
        }
    }

    /// Sets the game's font to the largest size at which `MIN_W`×`MIN_H` cells fit in
    /// `#game`, or shows the still view when they can't. `probe` is a cell's width and
    /// height per pixel of font size, measured at `PROBE_PX`.
    fn fit_game(document: &Document, body: &HtmlElement, game: &HtmlElement, probe: (f64, f64)) {
        let classes = body.class_list();
        // `#game` laid out as it is without the still view; its height, under the bar,
        // is the CSS's.
        let _ = classes.remove_1("still");
        let space = game.get_bounding_client_rect();
        let (w, h) = (space.width(), space.height());
        let mut font = fit::font_px(w, h, probe.0, probe.1);
        // The last size at which the grid fit, and its line height.
        let mut fitted = None;
        for _ in 0..FIT_TRIES {
            // Whole 1/64 px, the steps the browser sizes fonts in.
            let Some(size) = font.map(|f| (f * 64.0).floor() / 64.0) else {
                break;
            };
            let _ = game.style().set_property("font-size", &format!("{size}px"));
            let Some(cell) = cell_size(document, game, None) else {
                break;
            };
            // Whole cells, as ratzilla counts them.
            if (w / cell.w).floor() < f64::from(MIN_W) || (h / cell.h).floor() < f64::from(MIN_H) {
                // The browser rounds a line's height to whole pixels, so the cell can come
                // out taller than the probe said: size again from the cell measured here.
                font = fit::font_px(w, h, cell.w / size, cell.h / size);
                continue;
            }
            fitted = Some((size, cell.h));
            // At some sizes `2ch` measured 1/64 px wider than two `1ch`, and a line with
            // wide glyphs (０-９, 🎓) drifted along until its backgrounds stopped lining
            // up with the lines around it: a step down has been enough.
            if cell.w2 != 2.0 * cell.w {
                font = Some(size - 1.0 / 64.0);
                continue;
            }
            break;
        }
        // Out of tries only because of that step down: the grid fit, so it stays.
        let Some((size, line)) = fitted.filter(|_| font.is_some()) else {
            let _ = classes.add_1("still");
            return;
        };
        let style = game.style();
        let _ = style.set_property("font-size", &format!("{size}px"));
        // Every cell a line high, whichever font draws it: a fallback glyph's taller
        // line (０-９, 🎓) then sits centred in its cell. The probe keeps measuring
        // `normal`.
        let _ = style.set_property("line-height", &format!("{line}px"));
    }

    /// A cell as the browser lays it out.
    struct CellSize {
        /// `1ch`, in pixels.
        w: f64,
        /// A line, in pixels.
        h: f64,
        /// `2ch`, a wide glyph's cell, in pixels.
        w2: f64,
    }

    /// One cell's size, measured as ratzilla measures it, in `parent`'s font (at `font_px`
    /// when given), and a wide glyph's cell beside it.
    fn cell_size(document: &Document, parent: &Element, font_px: Option<f64>) -> Option<CellSize> {
        let pre = document.create_element("pre").ok()?;
        let mut style = String::from("margin:0;padding:0;border:0;line-height:normal;");
        if let Some(font) = font_px {
            style.push_str(&format!("font-size:{font}px;"));
        }
        pre.set_attribute("style", &style).ok()?;
        let span = |width: &str| -> Option<Element> {
            let span = document.create_element("span").ok()?;
            span.set_attribute("style", &format!("display:inline-block;width:{width}"))
                .ok()?;
            span.set_text_content(Some("\u{2588}"));
            pre.append_child(&span).ok()?;
            Some(span)
        };
        let (one, two) = (span("1ch")?, span("2ch")?);
        parent.append_child(&pre).ok()?;
        let (rect, wide) = (
            one.get_bounding_client_rect(),
            two.get_bounding_client_rect(),
        );
        let _ = parent.remove_child(&pre);
        (rect.width() > 0.0 && rect.height() > 0.0).then(|| CellSize {
            w: rect.width(),
            h: rect.height(),
            w2: wide.width(),
        })
    }
}
