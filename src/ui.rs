//! Rendering: board, number pad, buttons, tutor pane, popups. Pure view code —
//! `render` draws the app and returns a `Drawn`: the clickable areas for
//! the event loop to hit-test mouse clicks against, and the pane the wheel
//! scrolls.

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Alignment, Margin, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
};

use std::time::Duration;

use crate::app::{
    Action, App, Ask, BoardAction, EXAMPLE_STAGES, Finder, MenuRow, Overlay, TutorStage,
};
use crate::deal::Difficulty;
use crate::game::Game;
use crate::sudoku::{CELLS, box_of, idx};
use crate::tutor::{Advice, examples};

mod library;
pub(crate) mod tutor;

// ---------------------------------------------------------------- palette

// Every color is explicit RGB, backgrounds included, so the game looks the
// same whatever theme the terminal runs — a light theme or a washed-out
// ANSI palette can't bleed through. Nothing uses the terminal's DIM
// attribute either: it halves contrast unpredictably, so secondary text
// gets its own readable color instead.
//
// Each hue has one job, the same as in Gridsage, tudoku's Android twin, so
// a color can be read without its label:
// - cyan (ACCENT): the tutor, its words, and what a pattern turns on
// - violet (VIOLET): a pattern's second part, and nothing else
// - blue (SEL_BG, SAME_BG, LIT, LIT_BG): where you are, the digit you are
//   looking at, and the button to press next
// - amber (PEN, PENCIL_*): what you put in
// - green (GREEN): right: solved, placed, a new best
// - red (RED, ERR_BG): wrong, removed or lost
// Levels have no hue: `level_bars` counts them out instead.

// Surfaces, darkest first.
const BG: Color = Color::Rgb(13, 15, 22);
const SURFACE: Color = Color::Rgb(21, 24, 34);
const POPUP_BG: Color = Color::Rgb(27, 31, 45);
/// Every other box of your board, beside SURFACE, so a box reads as a block
/// and its lines can be quiet.
const BOX_BG: Color = Color::Rgb(27, 31, 45);
/// The cursor's row, column and box, on either of those.
const CROSS_BG: Color = Color::Rgb(40, 47, 69);
/// A cell the lit digit could go in, by your notes.
const LIT_BG: Color = Color::Rgb(30, 46, 88);
const SAME_BG: Color = Color::Rgb(39, 58, 104);
const ERR_BG: Color = Color::Rgb(74, 27, 38);
const SEL_BG: Color = Color::Rgb(40, 84, 196);

// Lines.
const GRID_THIN: Color = Color::Rgb(46, 53, 72);
const LINE: Color = Color::Rgb(74, 84, 110);
const GRID_BOX: Color = Color::Rgb(128, 140, 170);
/// The frame and box lines of your board.
const BOARD_LINE: Color = Color::Rgb(102, 114, 143);

// Text.
const INK: Color = Color::Rgb(236, 239, 245);
const BRIGHT: Color = Color::Rgb(255, 255, 255);
const MUTED: Color = Color::Rgb(142, 152, 178);
// Notes sit below the placed digits, so the two never read alike, but stay
// readable on the selected cell's row, column and box.
const NOTE: Color = MUTED;
/// Notes where three digits fit, and where one or two do: the fewer, the
/// brighter, as pairs, wings and rectangles start in the sparest cells.
const NOTE_THREE: Color = Color::Rgb(184, 194, 220);
const NOTE_FEW: Color = Color::Rgb(232, 238, 252);
/// The lit digit's notes, the frames round its placed copies, and its key.
const LIT: Color = Color::Rgb(140, 182, 255);
/// A placed digit that steps back: out of the light, or all nine in.
const FAINT: Color = Color::Rgb(104, 114, 142);
// ...but the selected cell's bright fill would swallow that gray.
const NOTE_SEL: Color = Color::Rgb(200, 216, 252);
const PEN: Color = Color::Rgb(255, 196, 92);
// Notes mode, in the pencil's amber: the cursor, the notes in it, and the
// number pad's frames.
const PENCIL_BG: Color = Color::Rgb(77, 59, 24);
const PENCIL_NOTE: Color = Color::Rgb(255, 227, 173);
const PENCIL_LINE: Color = Color::Rgb(154, 122, 62);
// Your digit on the selected cell: still amber, so a given and your own
// digit look different under the cursor too.
const PEN_SEL: Color = Color::Rgb(255, 214, 140);
const ACCENT: Color = Color::Rgb(64, 216, 240);
const GREEN: Color = Color::Rgb(84, 222, 150);
const RED: Color = Color::Rgb(255, 112, 112);
const VIOLET: Color = Color::Rgb(176, 140, 255);
// The tutor's pattern board: placed digits that don't matter, the cells a
// pattern is built on, and the houses it looks along.
const DIM: Color = Color::Rgb(94, 104, 132);
const PAT_BG: Color = Color::Rgb(22, 52, 64);
const BAND_BG: Color = Color::Rgb(27, 33, 50);

// ------------------------------------------------------------ sizing

// Every cell has its own frame, so the grid pitch is (CELL_W+1) x (CELL_H+1).
// Terminal glyphs run ~2x taller than wide, so an 8x4 pitch looks square.
// 7 wide also centers the pencil-mark mini-grid (" 1 2 3 ") on the value.
pub const CELL_W: u16 = 7;
pub const CELL_H: u16 = 3;
pub const BOARD_W: u16 = 9 * (CELL_W + 1) + 1; // 73
pub const BOARD_H: u16 = 9 * (CELL_H + 1) + 1; // 37

// The number pad and action buttons sit beside the board rather than below
// it, since terminals are almost always much wider than they are tall — that
// keeps the required height pinned to the board's own height instead of
// stacking on top of it.
const DIGIT_W: u16 = 7;
const DIGIT_GAP: u16 = 2;
const DIGIT_GRID_W: u16 = 3 * DIGIT_W + 2 * DIGIT_GAP; // 25, as wide as the buttons
const DIGIT_GRID_H: u16 = 3 * CELL_H; // 9
const BTN_W: u16 = 12;
const BTN_GAP: u16 = 1;
const BTN_GRID_W: u16 = 2 * BTN_W + BTN_GAP; // 25
/// The panel from the top: what a digit key does, the number pad, a gap
/// that holds messages, then the buttons, or the tutor's pane in their
/// place. The pad never moves.
const PAD_TITLE_H: u16 = 1;
const PANEL_GROUP_GAP: u16 = 2;
/// Rows from the panel's top to the buttons or the tutor's pane.
const PANEL_TOP_H: u16 = PAD_TITLE_H + DIGIT_GRID_H + PANEL_GROUP_GAP; // 12
/// The buttons for solving, over the ones for the game around it.
const SOLVE_ROWS: u16 = 3;
const BTN_ROWS: u16 = 5;
const PANEL_W: u16 = if DIGIT_GRID_W > BTN_GRID_W {
    DIGIT_GRID_W
} else {
    BTN_GRID_W
};
const PANEL_GAP: u16 = 3;
const BLOCK_W: u16 = BOARD_W + PANEL_GAP + PANEL_W; // 101
/// The widest the tutor's pane and a lesson's grow on a wide screen: a
/// line of 64 columns of text, about as long as reads easily. The number
/// pad's width is the narrowest, on the smallest screen.
const PANE_MAX_W: u16 = 68;

pub const MIN_W: u16 = BLOCK_W + 2; // 103: room for the row labels
pub const MIN_H: u16 = 2 + BOARD_H; // 39: header (2 lines) + board

/// How long a message stays up under the number pad.
pub const MESSAGE_TTL: Duration = Duration::from_secs(4);

/// Whether the screen is big enough to draw the board.
pub fn fits(area: Rect) -> bool {
    area.width >= MIN_W && area.height >= MIN_H
}

// ------------------------------------------------------------ clicks

/// A clickable area. `action: None` swallows the click — popups use that
/// to keep clicks from reaching whatever is drawn underneath them.
#[derive(Debug, Clone, Copy)]
pub struct Hit {
    pub rect: Rect,
    pub action: Option<Action>,
}

fn push_hit(hits: &mut Vec<Hit>, rect: Rect, action: Option<Action>) {
    hits.push(Hit { rect, action });
}

/// The action under `(x, y)`, from the topmost (last drawn) hit area.
pub fn hit_at(hits: &[Hit], x: u16, y: u16) -> Option<Action> {
    hits.iter()
        .rev()
        .find(|h| h.rect.contains(Position { x, y }))
        .and_then(|h| h.action)
}

// ------------------------------------------------------------ helpers

pub fn format_time(d: std::time::Duration) -> String {
    let s = d.as_secs();
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}", s / 60, s % 60)
    }
}

/// A `w` by `h` rectangle centred in `area` (the odd column or row goes
/// before it), or all of `area` along an axis it is too big for.
fn centered_rect(area: Rect, w: u16, h: u16) -> Rect {
    let (w, h) = (w.min(area.width), h.min(area.height));
    Rect::new(
        area.x + (area.width - w).div_ceil(2),
        area.y + (area.height - h).div_ceil(2),
        w,
        h,
    )
}

/// Top-left of your board on a screen `area`, which the tutor's pane
/// leaves where it is: the board and the number pad's panel are centered
/// together, under the header and divider. A worked example's board sits
/// beside its lesson instead.
#[cfg(test)]
fn board_origin(area: Rect) -> (u16, u16) {
    origin_of(side_panel(area, PANEL_W))
}

/// The side panel, `w` wide, beside the board: the two centered together
/// on `area`, under the header and divider.
fn side_panel(area: Rect, w: u16) -> Rect {
    let block = BOARD_W + PANEL_GAP + w;
    let ox = area.x + area.width.saturating_sub(block) / 2;
    let oy = layout_top(area) + header_h(area);
    Rect::new(ox + BOARD_W + PANEL_GAP, oy, w, BOARD_H)
}

/// Top-left of the board beside `panel`.
fn origin_of(panel: Rect) -> (u16, u16) {
    (panel.x - PANEL_GAP - BOARD_W, panel.y)
}

/// How wide a lesson's pane is beside its worked example, on a screen
/// `width` wide: all the screen spares, up to `PANE_MAX_W`. The example
/// and the lesson are centered together, so a wider lesson moves the
/// example over: it is a screen of its own, not your board.
pub(crate) fn lesson_pane_w(width: u16) -> u16 {
    width
        .saturating_sub(MIN_W - PANEL_W)
        .clamp(PANEL_W, PANE_MAX_W)
}

/// How wide the tutor's pane is over your game, on a screen `width`
/// wide: your board stays where it is, and the pane reaches into the room
/// to the right of the number pad, leaving the column `MIN_W` leaves
/// there, up to `PANE_MAX_W`.
pub(crate) fn tutor_pane_w(width: u16) -> u16 {
    let panel = side_panel(Rect::new(0, 0, width, MIN_H), PANEL_W);
    width.saturating_sub(panel.x + 1).clamp(PANEL_W, PANE_MAX_W)
}

/// Where a lesson sits beside a worked example: the whole side panel.
fn lesson_pane(area: Rect) -> Rect {
    side_panel(area, lesson_pane_w(area.width))
}

/// The side panel while the tutor is open over your game: where the
/// number pad and the buttons are, but as wide as the tutor's pane. The
/// wheel scrolls a Show me step from all of it.
fn tutor_panel(area: Rect) -> Rect {
    Rect {
        width: tutor_pane_w(area.width),
        ..side_panel(area, PANEL_W)
    }
}

/// Rows above the board: the two header lines, plus a divider carrying the
/// column numbers when the terminal has a row to spare.
fn header_h(area: Rect) -> u16 {
    if area.height > MIN_H { 3 } else { 2 }
}

/// First row of the game layout (header, board, footer), centered
/// vertically so popups, which center on the screen, sit over the board.
fn layout_top(area: Rect) -> u16 {
    area.y + area.height.saturating_sub(header_h(area) + BOARD_H + 1) / 2
}

/// Top-left of a cell's interior.
fn cell_screen(ox: u16, oy: u16, row: usize, col: usize) -> (u16, u16) {
    let x = ox + 1 + col as u16 * (CELL_W + 1);
    let y = oy + 1 + row as u16 * (CELL_H + 1);
    (x, y)
}

/// Where candidate `digit` sits in the cell whose interior starts at
/// `(x, y)`: a 3x3 mini-grid, centered on the value spot.
fn slot(x: u16, y: u16, digit: u8) -> (u16, u16) {
    let k = u16::from(digit - 1);
    (x + 1 + 2 * (k % 3), y + k / 3)
}

/// The grid line glyph at board offset `(gx, gy)`, and whether it is part
/// of a heavy box line; `None` inside a cell. Light lines frame cells,
/// heavy ones frame boxes and the board, and every crossing gets the
/// junction glyph that joins exactly the strokes meeting there.
fn grid_glyph(gx: u16, gy: u16) -> Option<(char, bool)> {
    let on_v = gx.is_multiple_of(CELL_W + 1);
    let on_h = gy.is_multiple_of(CELL_H + 1);
    let (c, r) = (gx / (CELL_W + 1), gy / (CELL_H + 1));
    let heavy_v = on_v && c.is_multiple_of(3);
    let heavy_h = on_h && r.is_multiple_of(3);
    let glyph = match (on_v, on_h) {
        (false, false) => return None,
        (true, false) => {
            if heavy_v {
                '┃'
            } else {
                '│'
            }
        }
        (false, true) => {
            if heavy_h {
                '━'
            } else {
                '─'
            }
        }
        (true, true) => match (c, r) {
            (0, 0) => '┏',
            (9, 0) => '┓',
            (0, 9) => '┗',
            (9, 9) => '┛',
            (_, 0) if heavy_v => '┳',
            (_, 0) => '┯',
            (_, 9) if heavy_v => '┻',
            (_, 9) => '┷',
            (0, _) if heavy_h => '┣',
            (0, _) => '┠',
            (9, _) if heavy_h => '┫',
            (9, _) => '┨',
            _ => match (heavy_v, heavy_h) {
                (true, true) => '╋',
                (true, false) => '╂',
                (false, true) => '┿',
                (false, false) => '┼',
            },
        },
    };
    Some((glyph, heavy_v || heavy_h))
}

/// The ground of the box that cell `(row, col)` is in: the boxes alternate
/// in tone, so each reads as a block.
fn box_bg(row: usize, col: usize) -> Color {
    if (row / 3 + col / 3).is_multiple_of(2) {
        SURFACE
    } else {
        BOX_BG
    }
}

/// The grid lines of the board at `(ox, oy)`, the box lines and the frame
/// in `heavy`. The thin ones lie on their box's ground when the boxes are
/// `toned`, as on your own board, else all on SURFACE.
fn draw_grid(buf: &mut Buffer, ox: u16, oy: u16, heavy: Color, toned: bool) {
    for gy in 0..BOARD_H {
        for gx in 0..BOARD_W {
            if let Some((glyph, thick)) = grid_glyph(gx, gy) {
                let (row, col) = (gy / (CELL_H + 1), gx / (CELL_W + 1));
                let bg = if toned && !thick {
                    box_bg(row.into(), col.into())
                } else {
                    SURFACE
                };
                buf[(ox + gx, oy + gy)]
                    .set_char(glyph)
                    .set_fg(if thick { heavy } else { GRID_THIN })
                    .set_bg(bg);
            }
        }
    }
}

/// The row numbers left of the board and the column numbers on row
/// `labels_y`: the one above the board, or on a short terminal the
/// board's own top edge, so they go on after the grid. The numbers of every
/// `lit` cell's row and column stand out in `hue`, to find your place, or
/// the cells a step names.
fn draw_labels(buf: &mut Buffer, ox: u16, oy: u16, labels_y: u16, lit: &[usize], hue: Color) {
    let style = |on: bool| {
        if on {
            Style::default().fg(hue).add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(MUTED)
        }
    };
    for k in 0..9 {
        // Column k's left edge and row k's top.
        let (x, y) = cell_screen(ox, oy, k, k);
        let number = char::from(b'1' + k as u8);
        buf[(ox - 1, y + CELL_H / 2)]
            .set_char(number)
            .set_style(style(lit.iter().any(|i| i / 9 == k)));
        buf[(x + CELL_W / 2, labels_y)]
            .set_char(number)
            .set_style(style(lit.iter().any(|i| i % 9 == k)));
    }
}

/// The selected cell's fill: amber while digit keys write notes.
fn cursor_bg(notes_mode: bool) -> Color {
    if notes_mode { PENCIL_BG } else { SEL_BG }
}

/// The notes in the selected cell, on that fill.
fn cursor_note(notes_mode: bool) -> Color {
    if notes_mode { PENCIL_NOTE } else { NOTE_SEL }
}

/// The grid lines round a cell in `hue`: amber for the cursor in notes mode,
/// blue for a placed copy of the lit digit.
fn draw_cell_frame(buf: &mut Buffer, ox: u16, oy: u16, (row, col): (usize, usize), hue: Color) {
    let (x, y) = cell_screen(ox, oy, row, col);
    let (left, top, right, bottom) = (x - 1, y - 1, x + CELL_W, y + CELL_H);
    for gx in left..=right {
        buf[(gx, top)].set_fg(hue);
        buf[(gx, bottom)].set_fg(hue);
    }
    for gy in y..bottom {
        buf[(left, gy)].set_fg(hue);
        buf[(right, gy)].set_fg(hue);
    }
}

/// Every cell of the board at `(ox, oy)` a click target that selects it.
fn push_cell_hits(hits: &mut Vec<Hit>, ox: u16, oy: u16) {
    for r in 0..9 {
        for c in 0..9 {
            let (x, y) = cell_screen(ox, oy, r, c);
            let action = Action::Board(BoardAction::Select(r, c));
            push_hit(hits, Rect::new(x, y, CELL_W, CELL_H), Some(action));
        }
    }
}

// ------------------------------------------------------------ board

/// The digits 0 to 9, fullwidth: two columns each.
pub(super) const WIDE_DIGITS: [&str; 10] =
    ["０", "１", "２", "３", "４", "５", "６", "７", "８", "９"];

/// A rule the width of the board and the widest panel, sliced to the
/// panel drawn, and the progress bar, sliced for its two halves:
/// constants, so drawing them allocates nothing. Each glyph is three
/// bytes.
const RULE: &str = "────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────────";
const BAR: &str = "██████████████";
const BAR_W: usize = 14;
const _: () = assert!(
    RULE.len() == 3 * (BOARD_W + PANEL_GAP + PANE_MAX_W) as usize && BAR.len() == 3 * BAR_W
);
// Terminal glyphs run ~2x taller than wide, so the grid pitch (a cell and
// its line) is ~2x as wide as tall: square on ~2:1 fonts, give or take
// 15% for fonts whose glyph aspect strays from that.
const _: () = assert!(10 * (CELL_W + 1).abs_diff(2 * (CELL_H + 1)) <= 3 * (CELL_H + 1));
// The buttons, and the row between their two groups, fit under the pad.
const _: () = assert!(PANEL_TOP_H + BTN_ROWS * CELL_H < BOARD_H);
// The number pad lines up with the buttons under it.
const _: () = assert!(DIGIT_GRID_W == BTN_GRID_W);

/// Your board, its row and column numbers lit at the selected cell unless
/// paused; `labels_y` is the row for the column numbers (see `draw_labels`).
/// With a digit lit, the cells it could go in by your notes fill, its placed
/// copies get a frame, and everything else steps back. A solved board lets
/// go: no cursor, no cross, no light.
fn draw_board(frame: &mut Frame, game: &Game, found: u8, ox: u16, oy: u16, labels_y: u16) {
    let buf = frame.buffer_mut();
    let done = game.completed;
    let sel_val = match found {
        _ if done => 0,
        0 => game.highlight(),
        d => d,
    };
    let (sel_r, sel_c) = game.selected;
    let remaining = game.remaining();

    // Cell interiors.
    for r in 0..9 {
        for c in 0..9 {
            let i = idx(r, c);
            let (x, y) = cell_screen(ox, oy, r, c);
            let is_sel = !done && r == sel_r && c == sel_c;
            let peer = !done
                && !is_sel
                && (r == sel_r || c == sel_c || box_of(r, c) == box_of(sel_r, sel_c));
            let same_val = !is_sel && sel_val != 0 && game.values[i] == sel_val;
            let err = game.values[i] != 0 && game.cell_error(i);
            let bg = if game.paused {
                box_bg(r, c)
            } else if is_sel {
                cursor_bg(game.notes_mode)
            } else if err {
                ERR_BG
            } else if same_val && found == 0 {
                SAME_BG
            } else if found != 0 && game.notes[i] & (1 << found) != 0 {
                LIT_BG
            } else if found == 0 && peer {
                CROSS_BG
            } else {
                box_bg(r, c)
            };
            buf.set_style(Rect::new(x, y, CELL_W, CELL_H), Style::default().bg(bg));
            if game.paused {
                continue;
            }
            let ym = y + CELL_H / 2;
            let v = game.values[i];
            if v != 0 {
                // Out of the light, or all nine in: nothing more to find
                // there.
                let finished = !done && remaining[usize::from(v)] == 0;
                let back = !is_sel && !err && !same_val && (found != 0 || finished);
                let fg = match (is_sel, err, game.given[i]) {
                    (true, false, false) => PEN_SEL,
                    (true, ..) => BRIGHT,
                    (false, true, _) => RED,
                    _ if back => FAINT,
                    (false, false, true) => INK,
                    (false, false, false) => PEN,
                };
                // Fullwidth digits fill two columns, so they draw a size up
                // from the one-column pencil marks. Given ones are heavier
                // than yours, so the two differ in more than color.
                let weight = if game.given[i] && !back {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                };
                buf.set_string(
                    x + CELL_W / 2,
                    ym,
                    WIDE_DIGITS[usize::from(v)],
                    Style::default().fg(fg).bg(bg).add_modifier(weight),
                );
                // Conflict marker: duplicates show even without color.
                if err {
                    buf[(x, ym)].set_char('!').set_style(
                        Style::default()
                            .fg(if is_sel { BRIGHT } else { RED })
                            .bg(bg)
                            .add_modifier(Modifier::BOLD),
                    );
                }
            } else {
                // Pencil marks as a 3x3 mini-grid, centered on the value
                // spot. Marks for the highlighted digit stand out, to show
                // where it can still go.
                let note = match game.notes[i].count_ones() {
                    _ if is_sel => cursor_note(game.notes_mode),
                    _ if found != 0 && bg != LIT_BG => DIM,
                    _ if found != 0 => NOTE,
                    1 | 2 => NOTE_FEW,
                    3 => NOTE_THREE,
                    _ => NOTE,
                };
                let note_style = Style::default().fg(note).bg(bg);
                let match_style = Style::default()
                    .fg(if is_sel { BRIGHT } else { LIT })
                    .bg(bg)
                    .add_modifier(Modifier::BOLD);
                for d in 1..=9u8 {
                    if game.notes[i] & (1 << d) != 0 {
                        let style = if d == sel_val {
                            match_style
                        } else {
                            note_style
                        };
                        buf[slot(x, y, d)]
                            .set_char(char::from(b'0' + d))
                            .set_style(style);
                    }
                }
                if game.notes[i] == 0 && is_sel {
                    buf[(x + CELL_W / 2, ym)]
                        .set_char('·')
                        .set_style(Style::default().fg(BRIGHT).bg(bg));
                }
            }
        }
    }

    draw_grid(buf, ox, oy, BOARD_LINE, true);
    let live = !game.paused && !done;
    if live && found != 0 {
        for i in (0..CELLS).filter(|&i| game.values[i] == found && !game.cell_error(i)) {
            draw_cell_frame(buf, ox, oy, (i / 9, i % 9), LIT);
        }
    }
    if live && game.notes_mode {
        draw_cell_frame(buf, ox, oy, game.selected, PEN);
    }
    let here = [game.selected_idx()];
    let lit = if live { &here[..] } else { &[] };
    draw_labels(buf, ox, oy, labels_y, lit, LIT);
}

// ------------------------------------------------------------ widgets

struct Button<'a> {
    title: &'a str,
    hint: &'a str,
    /// The colour it lights up in while what it turns on is on.
    lit: Option<Color>,
    /// Nothing for it to do just now: drawn dim, but still pressable.
    dim: bool,
    action: Action,
}

fn draw_button(frame: &mut Frame, rect: Rect, btn: &Button, hits: &mut Vec<Hit>) {
    let border = match btn.lit {
        Some(colour) => Style::default().fg(colour).add_modifier(Modifier::BOLD),
        None => Style::default().fg(if btn.dim { GRID_THIN } else { LINE }),
    };
    let ink = if btn.dim { MUTED } else { INK };
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(border);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    push_hit(hits, rect, Some(btn.action));
    let line = Line::from(vec![
        Span::styled(
            btn.title,
            Style::default()
                .fg(btn.lit.unwrap_or(ink))
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!(" {}", btn.hint), Style::default().fg(MUTED)),
    ]);
    frame.render_widget(Paragraph::new(line).alignment(Alignment::Center), inner);
}

/// "best 08:12", or nothing before the first tutor-free solve.
fn best_label(best: Option<Duration>) -> String {
    best.map_or_else(String::new, |t| format!("best {}", format_time(t)))
}

/// A level as five bars, one heavy for Easy up to five for Zen: a level is
/// counted, not told by a color. The heavy ones are in `ink`.
fn level_bars(level: Difficulty, ink: Color) -> [Span<'static>; 2] {
    const HEAVY: &str = "┃┃┃┃┃";
    const LIGHT: &str = "│││││";
    // Three bytes a bar.
    let on = 3 * (level.index() + 1);
    [
        Span::styled(&HEAVY[..on], Style::default().fg(ink)),
        Span::styled(&LIGHT[on..], Style::default().fg(LINE)),
    ]
}

/// `text` cut to `width` columns, ending in "…" when it had to be cut.
fn fit(text: &str, width: usize) -> String {
    if Line::raw(text).width() <= width {
        return text.to_string();
    }
    let mut out: String = text.chars().take(width.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// The game's name, as every header starts.
fn brand() -> Span<'static> {
    let style = Style::default()
        .fg(BRIGHT)
        .bg(SEL_BG)
        .add_modifier(Modifier::BOLD);
    Span::styled(" TUDOKU ", style)
}

/// A solid badge in `fill`, its text dark and bold.
fn badge(fill: Color) -> Style {
    Style::default()
        .fg(BG)
        .bg(fill)
        .add_modifier(Modifier::BOLD)
}

/// The two header lines.
fn header_lines(game: &Game, best: Option<Duration>) -> (Line<'static>, Line<'static>) {
    let diff = game.difficulty;
    let (done, total) = game.progress();
    let filled = done * BAR_W / total.max(1);
    let [on, off] = level_bars(diff, INK);
    let top = Line::from(vec![
        brand(),
        Span::raw("   "),
        on,
        off,
        Span::styled(
            format!(" {} ", diff.name()),
            Style::default().fg(INK).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{}   ", diff.blurb()),
            Style::default().fg(MUTED).add_modifier(Modifier::ITALIC),
        ),
        Span::styled(best_label(best), Style::default().fg(INK)),
    ]);
    let bottom = if game.completed {
        Line::from(vec![
            Span::styled(
                format!("✓ Solved in {}   ", format_time(game.elapsed())),
                Style::default().fg(GREEN).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("✖ {}   🎓 {}   ", game.mistakes, game.tutor_used),
                Style::default().fg(MUTED),
            ),
            Span::styled("N new puzzle · d change level", Style::default().fg(INK)),
        ])
    } else {
        stats_line(game, done, total, filled, BAR_W - filled)
    };
    (top, bottom)
}

/// Clock, mistakes, tutor use, progress and notes mode for a game in play.
fn stats_line(
    game: &Game,
    done: usize,
    total: usize,
    filled: usize,
    empty: usize,
) -> Line<'static> {
    // Notes mode changes what every digit key does, so when it is on it
    // reads as a solid badge rather than one more word in the line.
    let notes = if game.notes_mode {
        Span::styled(" ✎ NOTES ON ", badge(PEN))
    } else {
        Span::styled("✎ notes off", Style::default().fg(MUTED))
    };
    Line::from(vec![
        Span::styled(
            format!("⏱ {}  ", format_time(game.elapsed())),
            Style::default().fg(INK).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("✖ {}   ", game.mistakes),
            Style::default().fg(if game.mistakes > 0 { RED } else { MUTED }),
        ),
        Span::styled(
            format!("🎓 {}   ", game.tutor_used),
            Style::default().fg(MUTED),
        ),
        Span::styled(&BAR[..3 * filled], Style::default().fg(GREEN)),
        Span::styled(&BAR[..3 * empty], Style::default().fg(GRID_THIN)),
        Span::styled(format!(" {done}/{total}   "), Style::default().fg(MUTED)),
        notes,
    ])
}

/// A popup's or a pane's frame, titled: in `hue` when the color says
/// something (the tutor, a solve), or quiet with an INK title.
fn popup_block(title: &str, hue: Color) -> Block<'static> {
    let border = if hue == INK { GRID_BOX } else { hue };
    Block::default()
        .title(Span::styled(
            format!(" {title} "),
            Style::default().fg(hue).add_modifier(Modifier::BOLD),
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border))
        .style(Style::default().bg(POPUP_BG).fg(INK))
}

/// Clear a centered `w`x`h` box, frame it, and return `(frame, content)`
/// where content is the inside with one column of padding.
fn popup(frame: &mut Frame, area: Rect, w: u16, h: u16, title: &str) -> (Rect, Rect) {
    popup_in(frame, area, w, h, title, INK)
}

/// `popup`, its frame in `hue`.
fn popup_in(
    frame: &mut Frame,
    area: Rect,
    w: u16,
    h: u16,
    title: &str,
    hue: Color,
) -> (Rect, Rect) {
    let r = centered_rect(area, w, h);
    frame.render_widget(Clear, r);
    // A two-column glyph (a board digit) just left of the popup would
    // run on under its border, so it goes too.
    if r.x > area.x {
        let buf = frame.buffer_mut();
        for y in r.top()..r.bottom() {
            let cell = &mut buf[(r.x - 1, y)];
            if Span::raw(cell.symbol()).width() > 1 {
                cell.set_symbol(" ");
            }
        }
    }
    let block = popup_block(title, hue);
    let inner = block.inner(r).inner(Margin::new(1, 0));
    frame.render_widget(block, r);
    (r, inner)
}

/// Text width of one level-menu row.
const MENU_TEXT_W: usize = 66;

/// What the title menu's Library and Stats rows say they are.
const LIBRARY_BLURB: &str = "Every strategy, with a worked example";
const STATS_BLURB: &str = "Best and average times, streaks";

/// A level menu's height: its rows, the hint and footer around them, and
/// the rule over the Library row if it has one.
fn menu_height(rows: &[MenuRow]) -> u16 {
    rows.len() as u16 + 6 + u16::from(rows.contains(&MenuRow::Library))
}

/// A menu of levels (and, on the title screen, "Continue"), with best
/// times. Returns the popup's frame; each row registers its own click.
fn draw_levels_menu(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    rows: &[MenuRow],
    cursor: usize,
    footer: &str,
    hits: &mut Vec<Hit>,
) -> Rect {
    let title = if rows.contains(&MenuRow::Continue) {
        "Welcome back"
    } else {
        "New game — pick difficulty"
    };
    let (r, inner) = popup(
        frame,
        area,
        MENU_TEXT_W as u16 + 4,
        menu_height(rows),
        title,
    );
    let last_key = if rows.contains(&MenuRow::Stats) { 7 } else { 5 };
    let mut lines: Vec<Line> = vec![
        Line::styled(
            format!(" ↑↓/jk + Enter, keys 1-{last_key}, or click"),
            Style::default().fg(MUTED),
        ),
        Line::from(""),
    ];
    for (i, &row) in rows.iter().enumerate() {
        let sel = i == cursor;
        let marker = if sel { "▶" } else { " " };
        // What comes before a level's bars, and after them.
        let mut head = String::new();
        let (text, action) = match row {
            MenuRow::Continue => {
                let Some(g) = &app.resume else { continue };
                let (done, total) = g.progress();
                let text = format!(
                    " {marker} c. Continue  {} · {} · {done}/{total} done",
                    g.difficulty.name(),
                    format_time(g.elapsed()),
                );
                (text, Action::Continue)
            }
            MenuRow::Level(d) => {
                let best = best_label(app.stats.level(d).best());
                head = format!(" {marker} {}. ", d.index() + 1);
                let text = format!(" {:<6}  {:<31}  {best:>12}", d.name(), d.blurb());
                (text, Action::StartLevel(d))
            }
            MenuRow::Library => {
                // Set apart from the levels: it deals no puzzle.
                lines.push(Line::styled(
                    format!(" {}", "─".repeat(MENU_TEXT_W - 2)),
                    Style::default().fg(LINE),
                ));
                let text = format!(" {marker} 6. Library {LIBRARY_BLURB}");
                (text, Action::OpenLibrary)
            }
            MenuRow::Stats => {
                let text = format!(" {marker} 7. Stats   {STATS_BLURB}");
                (text, Action::OpenStats)
            }
        };
        let style = Style::default()
            .fg(if sel { BRIGHT } else { INK })
            .bg(if sel { SEL_BG } else { POPUP_BG })
            .add_modifier(Modifier::BOLD);
        let mut spans = vec![Span::raw(head)];
        if let MenuRow::Level(d) = row {
            spans.extend(level_bars(d, if sel { BRIGHT } else { INK }));
        }
        spans.push(Span::raw(text));
        let used: usize = spans.iter().map(Span::width).sum();
        spans.push(Span::raw(" ".repeat(MENU_TEXT_W.saturating_sub(used))));
        lines.push(Line::from(spans).style(style));
        let y = inner.y + lines.len() as u16 - 1;
        push_hit(hits, Rect::new(r.x + 1, y, r.width - 2, 1), Some(action));
    }
    lines.push(Line::from(""));
    lines.push(Line::styled(footer.to_string(), Style::default().fg(MUTED)));
    frame.render_widget(Paragraph::new(lines), inner);
    r
}

/// Every key, grouped by what you are doing: solving on the left, the
/// tutor, the library and the game around it on the right.
fn draw_help(frame: &mut Frame, area: Rect) {
    type Group = (&'static str, &'static [(&'static str, &'static str)]);
    const LEFT: [Group; 2] = [
        (
            "Solve",
            &[
                ("arrows/hjkl", "move"),
                ("Tab", "next empty cell"),
                ("Shift+Tab", "the one before"),
                ("1-9", "fill, or note in notes mode"),
                ("n", "notes mode on or off"),
                ("F", "note every digit that fits"),
                ("f, then 1-9", "light a digit; f again stops"),
                ("Enter", "light the digit you are on"),
                ("e 0 x Del", "erase"),
                ("u or Ctrl+Z", "undo"),
                ("r or Ctrl+R", "redo"),
            ],
        ),
        (
            "Mouse",
            &[
                ("click", "cells, the pad, buttons, keys"),
                ("", "a placed digit lights it"),
                ("wheel", "scroll a lesson"),
            ],
        ),
    ];
    const RIGHT: [Group; 3] = [
        (
            "Tutor",
            &[
                ("t", "name a strategy"),
                ("t again", "explain it on an example"),
                ("Enter", "try it myself, from there"),
                ("t once more", "show it on my board"),
                ("b", "explain it again"),
                ("a", "do it for me"),
                ("Esc", "close the tutor"),
            ],
        ),
        (
            "Library",
            &[
                ("6", "open it, on the title menu"),
                ("d", "deal a game to practise one"),
                ("PgUp PgDn", "scroll; Home and End too"),
            ],
        ),
        (
            "Game (saves itself)",
            &[
                ("p", "pause; so does leaving"),
                ("N", "new puzzle, same level"),
                ("d", "change level"),
                ("R", "start this one over"),
                ("w", "a solved game's result"),
                ("m", "title menu; your game waits"),
                ("q", "quit"),
            ],
        ),
    ];
    let column = |groups: &[Group]| {
        let mut lines: Vec<Line> = Vec::new();
        for &(name, keys) in groups {
            if !lines.is_empty() {
                lines.push(Line::from(""));
            }
            lines.push(Line::styled(
                name,
                Style::default()
                    .fg(INK)
                    .add_modifier(Modifier::BOLD | Modifier::UNDERLINED),
            ));
            for &(key, what) in keys {
                lines.push(Line::from(vec![
                    Span::styled(
                        format!("{key:<13}"),
                        Style::default().fg(INK).add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(what, Style::default().fg(INK)),
                ]));
            }
        }
        lines
    };
    let (left, right) = (column(&LEFT), column(&RIGHT));
    let rows = left.len().max(right.len()) as u16;
    // The columns, a line and a blank over them, a blank and a line under.
    let (_, inner) = popup(frame, area, 92, rows + 6, "How to play  (?)");
    let text = inner.inner(Margin::new(1, 0));
    let line = |y: u16| Rect::new(text.x, text.y + y, text.width, 1);
    frame.render_widget(
        Line::styled(
            "Fill every row, column and 3x3 box with 1-9.",
            Style::default().fg(INK),
        ),
        line(0),
    );
    let half = text.width / 2;
    for (k, lines) in [left, right].into_iter().enumerate() {
        let area = Rect::new(text.x + k as u16 * half, text.y + 2, half, rows);
        frame.render_widget(Paragraph::new(lines), area);
    }
    frame.render_widget(
        Line::styled(
            "press Esc or click anywhere to close",
            Style::default().fg(MUTED),
        ),
        line(rows + 3),
    );
}

/// A short note in a `w`-wide popup: `line`, and under it `hint`, muted.
/// Returns the note's frame.
fn note(frame: &mut Frame, area: Rect, w: u16, title: &str, line: &str, hint: &str) -> Rect {
    let (r, inner) = popup(frame, area, w, 6, title);
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(""),
            Line::styled(line, Style::default().fg(INK)),
            Line::styled(hint, Style::default().fg(MUTED)),
        ])
        .alignment(Alignment::Center),
        inner,
    );
    r
}

/// Two buttons side by side along the bottom of popup `r`; returns where
/// they are.
fn popup_buttons(frame: &mut Frame, r: Rect, labels: [Line<'static>; 2]) -> [Rect; 2] {
    const W: u16 = 12;
    let y = r.y + r.height - 4;
    let x = r.x + (r.width.saturating_sub(W * 2 + 2)) / 2;
    let rects = [Rect::new(x, y, W, 3), Rect::new(x + W + 2, y, W, 3)];
    for (label, rect) in labels.into_iter().zip(rects) {
        let button = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(LINE));
        frame.render_widget(
            Paragraph::new(label)
                .alignment(Alignment::Center)
                .block(button),
            rect,
        );
    }
    rects
}

/// Returns the popup's frame and its two buttons.
fn draw_won(frame: &mut Frame, area: Rect, game: &Game, app: &App) -> (Rect, Rect, Rect) {
    let (r, inner) = popup_in(frame, area, 48, 13, "Solved!", GREEN);
    let best = app.stats.level(game.difficulty).best();
    let record = if app.new_best {
        let was = app
            .previous_best
            .map_or_else(String::new, |t| format!(" (was {})", format_time(t)));
        Line::styled(
            format!("★ New best time!{was} ★"),
            Style::default().fg(GREEN).add_modifier(Modifier::BOLD),
        )
    } else if game.tutor_used > 0 {
        Line::styled(
            "best times count tutor-free solves only",
            Style::default().fg(MUTED),
        )
    } else {
        Line::styled(best_label(best), Style::default().fg(MUTED))
    };
    let lines = vec![
        Line::styled(
            format!("{} puzzle cleared", game.difficulty.name()),
            Style::default().fg(GREEN).add_modifier(Modifier::BOLD),
        ),
        Line::from(""),
        Line::styled(
            format!(
                "Time {}   Mistakes {}   Tutor {}",
                format_time(game.elapsed()),
                game.mistakes,
                game.tutor_used
            ),
            Style::default().fg(INK),
        ),
        record,
        Line::from(""),
        Line::styled(
            "Enter new · d levels · m menu · Esc board",
            Style::default().fg(MUTED),
        ),
    ];
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center), inner);
    let [new_btn, levels_btn] = popup_buttons(
        frame,
        r,
        [
            Line::styled(
                " ↻ New ",
                Style::default().fg(LIT).add_modifier(Modifier::BOLD),
            ),
            Line::styled(" ◈ Levels ", Style::default().fg(INK)),
        ],
    );
    (r, new_btn, levels_btn)
}

/// "Are you sure?" Returns the popup's frame and its yes and no buttons.
fn draw_confirm(frame: &mut Frame, area: Rect, app: &App, ask: Ask) -> (Rect, Rect, Rect) {
    let lost = || {
        app.at_stake().map_or_else(String::new, |g| {
            format!("Your {} game so far will be lost.", g.difficulty.name())
        })
    };
    let (title, question, cost) = match ask {
        Ask::NewGame(level) => (
            "New puzzle?",
            format!("Deal a fresh {} puzzle?", level.name()),
            lost(),
        ),
        Ask::Restart => (
            "Start over?",
            "Clear all your digits and notes?".to_string(),
            "The clock and mistakes carry on.".to_string(),
        ),
        Ask::Practise(t) => (
            "New puzzle?",
            format!("Deal a puzzle with {}?", t.name()),
            lost(),
        ),
    };
    let (r, inner) = popup(frame, area, 44, 10, title);
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(""),
            Line::styled(
                question,
                Style::default().fg(INK).add_modifier(Modifier::BOLD),
            ),
            Line::styled(cost, Style::default().fg(MUTED)),
        ])
        .alignment(Alignment::Center),
        inner,
    );
    let key = |k: &'static str, what: &'static str, colour| {
        Line::from(vec![
            Span::styled(k, Style::default().fg(colour).add_modifier(Modifier::BOLD)),
            Span::styled(what, Style::default().fg(INK)),
        ])
    };
    let [yes, no] = popup_buttons(frame, r, [key("y", " Yes", RED), key("n", " No", LIT)]);
    (r, yes, no)
}

/// Each level's record: solves, best and average times, and streaks.
fn draw_stats(frame: &mut Frame, area: Rect, app: &App) {
    let muted = Style::default().fg(MUTED);
    let time = |t: Option<Duration>| t.map_or_else(String::new, format_time);
    let mut lines = vec![
        Line::from(""),
        Line::styled(
            format!(
                " {:<13}{:>7}{:>10}{:>10}{:>8}{:>8}",
                "", "Solved", "Best", "Average", "Streak", "Most"
            ),
            muted,
        ),
    ];
    for level in Difficulty::ALL {
        let s = app.stats.level(level);
        // A level never solved has no streak to speak of.
        let streak = |n: u32| {
            if s.solved > 0 {
                n.to_string()
            } else {
                String::new()
            }
        };
        let [on, off] = level_bars(level, INK);
        let bold = Style::default().fg(INK).add_modifier(Modifier::BOLD);
        lines.push(Line::from(vec![
            Span::raw(" "),
            on,
            off,
            Span::styled(format!(" {:<7}", level.name()), bold),
            Span::styled(
                format!(
                    "{:>7}{:>10}{:>10}{:>8}{:>8}",
                    s.solved,
                    time(s.best()),
                    time(s.average()),
                    streak(s.streak),
                    streak(s.best_streak),
                ),
                Style::default().fg(INK),
            ),
        ]));
    }
    lines.extend([
        Line::from(""),
        Line::styled(
            " Times and streaks count tutor-free solves; a",
            Style::default().fg(MUTED),
        ),
        Line::styled(
            " streak ends with a tutor's help or a game left.",
            Style::default().fg(MUTED),
        ),
        Line::from(""),
        Line::styled(
            " press Esc or click anywhere to close",
            Style::default().fg(MUTED),
        ),
    ]);
    let (_, inner) = popup(frame, area, 62, lines.len() as u16 + 2, "Stats");
    frame.render_widget(Paragraph::new(lines), inner);
}

/// Draw one overlay and register its click areas. Every overlay first
/// covers the whole screen, so nothing underneath can be clicked.
fn draw_overlay(frame: &mut Frame, area: Rect, app: &App, overlay: Overlay, hits: &mut Vec<Hit>) {
    // Clicking outside a popup is the same as pressing Esc.
    push_hit(hits, area, Some(Action::Close));
    match overlay {
        Overlay::Help => draw_help(frame, area),
        Overlay::Paused => {
            let line = "board hidden, timer stopped";
            let hint = "press p or click anywhere to resume";
            note(frame, area, 41, "Paused", line, hint);
        }
        Overlay::Levels { cursor } => {
            let levels = Difficulty::ALL.map(MenuRow::Level);
            let footer = " Enter start   Esc cancel";
            // The popup's frame swallows clicks, under its rows.
            let first_row = hits.len();
            let r = draw_levels_menu(frame, area, app, &levels, cursor, footer, hits);
            hits.insert(
                first_row,
                Hit {
                    rect: r,
                    action: None,
                },
            );
        }
        Overlay::Won => {
            let Some(game) = &app.game else { return };
            let (r, new_btn, levels_btn) = draw_won(frame, area, game, app);
            push_hit(hits, r, None);
            push_hit(hits, new_btn, Some(Action::NewGame));
            push_hit(hits, levels_btn, Some(Action::OpenLevels));
        }
        Overlay::Confirm(ask) => {
            let (r, yes, no) = draw_confirm(frame, area, app, ask);
            push_hit(hits, r, None);
            push_hit(hits, yes, Some(Action::Confirm));
            push_hit(hits, no, Some(Action::Close));
        }
        Overlay::Stats => draw_stats(frame, area, app),
        Overlay::Searching(t) => {
            // The practice search at work: what it looks for, and how to
            // stop it. Only Esc stops it, as the note says, or a click
            // outside it: a click on the note does nothing.
            let line = format!("Looking for a puzzle with {}...", t.name());
            let r = note(frame, area, 52, "Practice", &line, "Esc to stop");
            push_hit(hits, r, None);
        }
        Overlay::SearchFailed(t) => {
            // The search stopped without a puzzle: its workers failed.
            let line = format!("Couldn't find a puzzle with {}:", t.name());
            let hint = "something went wrong. Esc to close";
            note(frame, area, 52, "Practice", &line, hint);
        }
    }
}

fn draw_too_small(frame: &mut Frame, area: Rect) {
    let (_, inner) = popup(frame, area, 44, 7, "Terminal too small");
    frame.render_widget(
        Paragraph::new(vec![
            Line::raw(format!("need at least {MIN_W}x{MIN_H}")),
            Line::raw(format!("now {}x{}", area.width, area.height)),
            Line::raw("enlarge the window, then keep playing"),
        ])
        .alignment(Alignment::Center),
        inner,
    );
}

fn draw_title(frame: &mut Frame, area: Rect, app: &App, hits: &mut Vec<Hit>) {
    let rows = app.menu_rows();
    let prompt = if app.resume.is_some() {
        "pick up where you left off, or deal a fresh puzzle"
    } else {
        "pick a difficulty to deal a fresh puzzle"
    };
    let title = vec![
        Line::styled(
            "T U D O K U",
            Style::default().fg(INK).add_modifier(Modifier::BOLD),
        ),
        Line::styled(
            "offline sudoku for your terminal",
            Style::default().fg(MUTED).add_modifier(Modifier::ITALIC),
        ),
        Line::from(""),
        Line::styled(prompt, Style::default().fg(INK)),
    ];
    let menu = centered_rect(area, MENU_TEXT_W as u16 + 4, menu_height(rows));
    let tr = Rect::new(area.x, menu.y.saturating_sub(6), area.width, 5);
    frame.render_widget(Paragraph::new(title).alignment(Alignment::Center), tr);
    // Under a popup (help) the menu would only peek out around it.
    if app.overlays.is_empty() {
        let footer = " Enter start   ? help   q quit";
        draw_levels_menu(frame, area, app, rows, app.menu_cursor, footer, hits);
    }
}

/// What the number keys do just now, over the pad they stand for.
fn draw_pad_title(frame: &mut Frame, app: &App, game: &Game, x: u16, y: u16) {
    let (title, colour, hint) = if game.completed {
        ("Solved", GREEN, "")
    } else if app.finder == Finder::Asking {
        ("Find which digit?", LIT, "1-9")
    } else if game.notes_mode {
        ("✎ Notes", PEN, "n to fill")
    } else {
        ("Fill", INK, "n for notes")
    };
    let row = Rect::new(x, y, PANEL_W, PAD_TITLE_H);
    let title = Line::styled(
        title,
        Style::default().fg(colour).add_modifier(Modifier::BOLD),
    );
    frame.render_widget(Paragraph::new(title), row);
    let hint = Line::styled(hint, Style::default().fg(MUTED));
    frame.render_widget(Paragraph::new(hint).alignment(Alignment::Right), row);
}

/// The number pad: a 3x3 grid of digit buttons.
fn draw_numpad(frame: &mut Frame, app: &App, game: &Game, x: u16, y: u16, hits: &mut Vec<Hit>) {
    let remaining = game.remaining();
    let lit = match app.finder {
        _ if !game.running() => 0,
        Finder::On(d) => d,
        Finder::Asking => 0,
        Finder::Off => game.highlight(),
    };
    // In notes mode the keys are the pencil's.
    let pencil = game.notes_mode && !game.completed && app.finder != Finder::Asking;
    for d in 1..=9u8 {
        let col = u16::from(d - 1) % 3;
        let row = u16::from(d - 1) / 3;
        let r = Rect::new(
            x + col * (DIGIT_W + DIGIT_GAP),
            y + row * CELL_H,
            DIGIT_W,
            CELL_H,
        );
        let left = remaining[usize::from(d)];
        let done = left == 0;
        // The key for the highlighted digit is lit, like its cells.
        let border = if d == lit {
            Style::default().fg(LIT).add_modifier(Modifier::BOLD)
        } else if done {
            Style::default().fg(GRID_THIN)
        } else if pencil {
            Style::default().fg(PENCIL_LINE)
        } else {
            Style::default().fg(LINE)
        };
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(border);
        let inner = block.inner(r);
        frame.render_widget(block, r);
        push_hit(hits, r, Some(Action::Board(BoardAction::Digit(d))));
        let digit = if d == lit {
            LIT
        } else if done {
            DIM
        } else if pencil {
            PEN
        } else {
            INK
        };
        // How many are left, marked as a count so "7 5" can't read as 75.
        let (count, count_colour) = if done {
            (" ✓".to_string(), GREEN)
        } else {
            (format!(" x{left}"), MUTED)
        };
        let label = Line::from(vec![
            Span::styled(
                format!("{d}"),
                Style::default().fg(digit).add_modifier(Modifier::BOLD),
            ),
            Span::styled(count, Style::default().fg(count_colour)),
        ]);
        frame.render_widget(Paragraph::new(label).alignment(Alignment::Center), inner);
    }
}

/// The game's latest message, while it is fresh; a move taken back wipes it.
pub fn message(game: &Game) -> Option<&str> {
    game.message(MESSAGE_TTL).filter(|m| !m.is_empty())
}

/// Under the pad: the latest message, or else what the finder found, in
/// `area`, ending in "…" when there is more than fits.
fn draw_message(frame: &mut Frame, app: &App, game: &Game, area: Rect) {
    let showing_step = app
        .tutor
        .as_ref()
        .is_some_and(|t| t.stage == TutorStage::ShowMe);
    let (text, colour) = match (message(game), app.finder) {
        (Some(msg), _) => (msg.to_string(), PEN),
        (None, Finder::On(d)) if !game.paused && !showing_step => {
            let noted = game.notes.iter().filter(|&&m| m & (1 << d) != 0).count();
            let text = match noted {
                0 => format!("{d} isn't in your notes"),
                1 => format!("{d} is in your notes in 1 cell"),
                n => format!("{d} is in your notes in {n} cells"),
            };
            (text, LIT)
        }
        _ => return,
    };
    let (width, rows) = (usize::from(area.width), usize::from(area.height));
    let mut lines = tutor::wrap(&text, width);
    if lines.len() > rows {
        let rest = lines.split_off(rows - 1).join(" ");
        lines.push(fit(&rest, width));
    }
    let lines: Vec<Line> = lines.into_iter().map(Line::raw).collect();
    frame.render_widget(
        Paragraph::new(lines).style(Style::default().fg(colour)),
        area,
    );
}

/// The action buttons, in two columns: the ones for solving, and a row
/// under them the ones for the game around it.
fn draw_buttons(frame: &mut Frame, app: &App, game: &Game, x: u16, y: u16, hits: &mut Vec<Hit>) {
    let notes = (game.notes_mode && !game.completed).then_some(PEN);
    let find = (app.finder != Finder::Off).then_some(LIT);
    let board = Action::Board;
    let specs = [
        ("Notes", "n", notes, board(BoardAction::ToggleNotes)),
        ("Find", "f", find, board(BoardAction::Find)),
        ("Undo", "u", None, board(BoardAction::Undo)),
        ("Redo", "r", None, board(BoardAction::Redo)),
        ("Erase", "e", None, board(BoardAction::Erase)),
        ("Tutor", "t", None, Action::Tutor),
        ("Pause", "p", None, Action::Pause),
        ("Help", "?", None, Action::OpenHelp),
        ("New", "N", None, Action::NewGame),
        ("Level", "d", None, Action::OpenLevels),
    ];
    const { assert!(BTN_ROWS * 2 == 10) };
    for (k, (title, hint, lit, action)) in specs.into_iter().enumerate() {
        let col = k as u16 % 2;
        let row = k as u16 / 2;
        let gap = u16::from(row >= SOLVE_ROWS);
        let r = Rect::new(
            x + col * (BTN_W + BTN_GAP),
            y + row * CELL_H + gap,
            BTN_W,
            CELL_H,
        );
        let btn = Button {
            title,
            hint,
            lit,
            dim: match action {
                Action::Board(BoardAction::Undo) => !game.can_undo(),
                Action::Board(BoardAction::Redo) => !game.can_redo(),
                _ => false,
            },
            action,
        };
        draw_button(frame, r, &btn, hits);
    }
}

/// The keys worth knowing right now, for the line under your board.
fn footer_keys(app: &App, game: &Game) -> &'static [(&'static str, &'static str)] {
    if game.completed {
        return &[
            ("Enter", "new puzzle"),
            ("d", "level"),
            ("w", "result again"),
            ("m", "menu"),
            ("?", "help"),
            ("q", "quit"),
        ];
    }
    if game.paused {
        return &[("p", "resume"), ("?", "help"), ("q", "quit")];
    }
    if app.finder == Finder::Asking {
        return &[
            ("1-9", "the digit to find"),
            ("arrows", "move"),
            ("f", "never mind"),
        ];
    }
    let showing_step = app
        .tutor
        .as_ref()
        .is_some_and(|t| t.stage == TutorStage::ShowMe);
    match (app.finder, game.notes_mode) {
        (Finder::On(_), false) if !showing_step => &[
            ("f", "stop finding"),
            ("arrows", "move"),
            ("1-9", "fill"),
            ("n", "notes"),
            ("Tab", "next empty"),
            ("u", "undo"),
            ("t", "tutor"),
            ("?", "help"),
        ],
        (Finder::On(_), true) if !showing_step => &[
            ("f", "stop finding"),
            ("1-9", "note on or off"),
            ("n", "back to filling"),
            ("Tab", "next empty"),
            ("u", "undo"),
            ("?", "help"),
        ],
        (_, true) if game.can_fill_notes() => &[
            ("1-9", "note on or off"),
            ("n", "back to filling"),
            ("F", "fill all notes"),
            ("Tab", "next empty"),
            ("u", "undo"),
            ("?", "help"),
        ],
        (_, true) => &[
            ("1-9", "note on or off"),
            ("n", "back to filling"),
            ("Tab", "next empty"),
            ("u", "undo"),
            ("?", "help"),
        ],
        (_, false) => &[
            ("arrows", "move"),
            ("1-9", "fill"),
            ("n", "notes"),
            ("f", "find"),
            ("Tab", "next empty"),
            ("u", "undo"),
            ("t", "tutor"),
            ("?", "help"),
            ("q", "quit"),
        ],
    }
}

/// Your game, or the tutor's worked example in its place. Returns the
/// pane the wheel scrolls, if one does.
fn draw_game(
    frame: &mut Frame,
    area: Rect,
    app: &App,
    game: &Game,
    hits: &mut Vec<Hit>,
) -> Option<Rect> {
    // The side panel: the number pad and the buttons; the tutor's pane
    // under the pad, reaching into the room right of it; or, explaining,
    // the lesson beside its example, which keeps its place while paused,
    // as a bare frame, so nothing jumps about.
    let panel = match &app.tutor {
        Some(t) if matches!(t.stage, TutorStage::Explain { .. }) => lesson_pane(area),
        Some(_) => tutor_panel(area),
        None => side_panel(area, PANEL_W),
    };
    let (ox, oy) = origin_of(panel);

    // What the tutor puts in place of your board: its worked example, or
    // your board narrowed to its step. Pausing hides both, like the board.
    let step = app.tutor.as_ref().and_then(|t| match &t.advice {
        Advice::Step(step) if !game.paused => Some((step, t.stage)),
        _ => None,
    });
    let example = step.and_then(|(step, stage)| match stage {
        TutorStage::Explain { stage } => Some((examples::example(step.technique)?, stage)),
        _ => None,
    });
    if let Some((ex, stage)) = example {
        let header = tutor::explain_header(ex.step.technique, stage);
        let at = (stage, app.lesson_scroll);
        return draw_explain(frame, area, header, ex, at, false, hits);
    }
    let focus = step
        .filter(|&(_, stage)| stage == TutorStage::ShowMe)
        .map(|(step, _)| step);

    let header = header_lines(game, app.stats.level(game.difficulty).best());
    draw_header(frame, area, panel, header);

    let labels_y = if header_h(area) > 2 { oy - 1 } else { oy };
    if let Some(step) = focus {
        let (_, grid) = crate::tutor::read(&game.values, &game.notes);
        let view = tutor::FocusView {
            values: &game.values,
            cands: grid.cands(),
            selected: Some(game.selected),
            notes_mode: game.notes_mode,
            step,
            stage: EXAMPLE_STAGES - 1,
        };
        tutor::draw_focus_board(frame, ox, oy, labels_y, &view);
    } else {
        let found = match app.finder {
            Finder::On(d) => d,
            Finder::Off | Finder::Asking => 0,
        };
        draw_board(frame, game, found, ox, oy, labels_y);
    }
    push_cell_hits(hits, ox, oy);

    let panel_x = panel.x;
    let under_pad = oy + PANEL_TOP_H;
    // Paused, the pad and the buttons go with the cells: nothing there can
    // be used.
    if !game.paused {
        draw_pad_title(frame, app, game, panel_x, oy);
        draw_numpad(frame, app, game, panel_x, oy + PAD_TITLE_H, hits);
        let y = under_pad - PANEL_GROUP_GAP;
        let area = Rect::new(panel_x, y, panel.width, PANEL_GROUP_GAP);
        draw_message(frame, app, game, area);
    }
    let wheel = match &app.tutor {
        // Explaining, the tutor takes the whole side panel (drawn above,
        // beside its example), and keeps it while paused.
        Some(t) if matches!(t.stage, TutorStage::Explain { .. }) => {
            tutor::draw_pane_frame(frame, panel);
            None
        }
        // Otherwise it takes the buttons' place, down to the board's end.
        Some(t) => {
            let height = panel.bottom() - under_pad;
            let pane = Rect::new(panel_x, under_pad, panel.width, height);
            // A step that scrolls does so under the wheel anywhere on the
            // side panel, the number pad included, as a lesson does.
            if game.paused {
                tutor::draw_pane_frame(frame, pane);
                None
            } else {
                let scrolls = tutor::draw_pane(frame, pane, game, t, app.lesson_scroll, hits);
                scrolls.then_some(panel)
            }
        }
        None => {
            if !game.paused {
                draw_buttons(frame, app, game, panel_x, under_pad, hits);
            }
            None
        }
    };

    draw_footer(frame, area, panel, footer_keys(app, game));
    wheel
}

/// The two header lines over the board beside `panel`, and the divider
/// under them, as wide as the two, when the terminal has a row to spare.
fn draw_header(
    frame: &mut Frame,
    area: Rect,
    panel: Rect,
    (top, bottom): (Line<'static>, Line<'static>),
) {
    let (ox, _) = origin_of(panel);
    let top_y = layout_top(area);
    let header = Rect::new(ox, top_y, area.right() - ox, 2);
    frame.render_widget(Paragraph::new(vec![top, bottom]), header);
    if header_h(area) > 2 {
        let w = panel.right() - ox;
        frame.render_widget(
            Paragraph::new(&RULE[..3 * usize::from(w)]).style(Style::default().fg(GRID_THIN)),
            Rect::new(ox, top_y + 2, w, 1),
        );
    }
}

/// Key hints, directly under the board beside `panel`, if there's a row
/// for them.
fn draw_footer(frame: &mut Frame, area: Rect, panel: Rect, keys: &[(&str, &str)]) {
    let (ox, oy) = origin_of(panel);
    let footer_y = oy + BOARD_H;
    if footer_y >= area.bottom() {
        return;
    }
    let footer: Vec<Span> = keys
        .iter()
        .flat_map(|&(k, what)| {
            [
                Span::styled(
                    k.to_string(),
                    Style::default().fg(INK).add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!(" {what}  "), Style::default().fg(MUTED)),
            ]
        })
        .collect();
    frame.render_widget(
        Paragraph::new(Line::from(footer)),
        Rect::new(ox, footer_y, area.right() - ox, 1),
    );
}

/// The tutor's explain screen, or a `library` lesson: `header`, the worked
/// example at `stage` in place of a board, the lesson beside it, its steps
/// scrolled `scroll` rows, with the tutor's or the library's keys and the
/// scroll keys when the steps scroll, and the same keys under it. Returns
/// the lesson's pane if its steps scroll.
fn draw_explain(
    frame: &mut Frame,
    area: Rect,
    header: (Line<'static>, Line<'static>),
    example: &examples::Example,
    (stage, scroll): (u8, usize),
    library: bool,
    hits: &mut Vec<Hit>,
) -> Option<Rect> {
    let t = example.step.technique;
    let pane = lesson_pane(area);
    let steps = tutor::steps_view(t, stage, library, tutor::text_w(pane.width))?;
    let keys: &[tutor::Key] = if library {
        &tutor::LIBRARY_KEYS
    } else {
        &tutor::EXPLAIN_KEYS
    };
    let (ox, oy) = origin_of(pane);
    draw_header(frame, area, pane, header);
    // A sample board: nothing on it is selected or can be clicked, since
    // it isn't your game.
    let labels_y = if header_h(area) > 2 { oy - 1 } else { oy };
    let view = tutor::FocusView {
        values: &example.values,
        cands: &example.cands,
        selected: None,
        notes_mode: false,
        step: &example.step,
        stage,
    };
    tutor::draw_focus_board(frame, ox, oy, labels_y, &view);
    // In place of your game, it says what it is on its bottom edge too,
    // where nothing else goes. The library has no game to take it for.
    if !library {
        let tag = Rect::new(ox + (BOARD_W - 9) / 2, oy + BOARD_H - 1, 9, 1);
        frame.render_widget(Line::styled(" EXAMPLE ", badge(GRID_BOX)), tag);
    }
    let keys = tutor::lesson_keys(keys, steps.scrolls());
    tutor::draw_lesson(frame, pane, t, &steps, scroll, &keys, hits);
    let pairs: Vec<(&str, &str)> = keys.iter().map(|k| (k.key, k.what)).collect();
    draw_footer(frame, area, pane, &pairs);
    steps.scrolls().then_some(pane)
}

// ------------------------------------------------------------ main render

/// What a frame drew that the event loop goes by.
pub struct Drawn {
    /// The click targets.
    pub hits: Vec<Hit>,
    /// Where the wheel scrolls on this frame: the whole side panel, when
    /// the lesson beside a worked example scrolls, or the step the tutor
    /// shows on Show me (the number pad over it included). `None` when
    /// nothing scrolls, or a popup is over it.
    pub wheel: Option<Rect>,
}

/// Draw the whole screen; return what the event loop needs of it.
pub fn render(frame: &mut Frame, app: &App) -> Drawn {
    // A game frame registers about a hundred click areas.
    let mut hits = Vec::with_capacity(100);
    let area = frame.area();
    frame.render_widget(
        Block::default().style(Style::default().bg(BG).fg(INK)),
        area,
    );

    if !fits(area) {
        draw_too_small(frame, area);
        return Drawn { hits, wheel: None };
    }

    let mut wheel = match (&app.game, app.library) {
        (Some(game), _) => draw_game(frame, area, app, game, &mut hits),
        (None, Some(shown)) => {
            let covered = !app.overlays.is_empty();
            library::draw_library(frame, area, shown, app.lesson_scroll, covered, &mut hits)
        }
        (None, None) => {
            draw_title(frame, area, app, &mut hits);
            None
        }
    };
    // Only the top popup is drawn: nothing under it can be used anyway,
    // and half-covered frames would peek out around it.
    if let Some(overlay) = app.top() {
        draw_overlay(frame, area, app, overlay, &mut hits);
        wheel = None;
    }
    Drawn { hits, wheel }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{Tutor, TutorStage};
    use crate::library::Library;
    use crate::logic::{Grid, Technique};
    use crate::store::Store;
    use crate::sudoku::{parse_board, test_board};
    use crate::tutor::{Advice, NoteMode};
    use ratatui::{Terminal, backend::TestBackend};

    pub(super) fn app_with_game() -> App {
        let mut app = App::new(Store::none());
        let (p, s) = test_board();
        app.start_game(Game::new(Difficulty::Easy, p, s));
        app
    }

    /// `app` drawn `w` x `h`: what the terminal shows, and what `render`
    /// returned.
    pub(super) fn render_on(app: &App, w: u16, h: u16) -> (Buffer, Drawn) {
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        let mut drawn = None;
        terminal.draw(|f| drawn = Some(render(f, app))).unwrap();
        (terminal.backend().buffer().clone(), drawn.unwrap())
    }

    /// `app` drawn `w` x `h`, as the terminal shows it.
    pub(super) fn screen(app: &App, w: u16, h: u16) -> Buffer {
        render_on(app, w, h).0
    }

    pub(super) fn draw(app: &App, w: u16, h: u16) -> (Vec<String>, Vec<Hit>) {
        let (buf, drawn) = render_on(app, w, h);
        let lines = (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect();
        (lines, drawn.hits)
    }

    pub(super) fn text(lines: &[String]) -> String {
        lines.join("\n")
    }

    /// Screen width for tests: a little roomier than the minimum.
    pub(super) const W: u16 = 110;

    pub(super) fn cell_hits(hits: &[Hit]) -> usize {
        hits.iter()
            .filter(|h| matches!(h.action, Some(Action::Board(BoardAction::Select(..)))))
            .count()
    }

    /// Text row `dy` of a cell's interior, as drawn `W` columns wide.
    pub(super) fn cell_row(lines: &[String], row: usize, col: usize, dy: u16) -> String {
        let (ox, oy) = board_origin(Rect::new(0, 0, W, 50));
        let (x, y) = cell_screen(ox, oy, row, col);
        lines[usize::from(y + dy)]
            .chars()
            .skip(usize::from(x))
            .take(usize::from(CELL_W))
            .collect()
    }

    /// The glyph drawn at board offset `(gx, gy)`, `W` columns wide.
    pub(super) fn board_char(lines: &[String], gx: u16, gy: u16) -> char {
        let (ox, oy) = board_origin(Rect::new(0, 0, W, 50));
        let line = &lines[usize::from(oy + gy)];
        line.chars().nth(usize::from(ox + gx)).unwrap()
    }

    #[test]
    fn centered_rect_matches_ratatuis_centered() {
        use ratatui::layout::Constraint;
        for (x, y) in [(0, 0), (3, 2), (60000, 65000)] {
            for aw in [0, 1, 2, 5, 6, 40, 41, 103, 120] {
                for ah in [0, 1, 2, 5, 6, 33, 34, 45] {
                    let area = Rect::new(x, y, aw, ah);
                    for w in [0, 1, 2, 7, 8, 39, 48, 100, 121, 400] {
                        for h in [0, 1, 2, 7, 8, 13, 30, 46, 90] {
                            assert_eq!(
                                centered_rect(area, w, h),
                                area.centered(Constraint::Length(w), Constraint::Length(h)),
                                "{area:?} {w}x{h}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn grid_lines_use_matching_junctions() {
        let (lines, _) = draw(&app_with_game(), W, 50);
        let pitch_x = CELL_W + 1;
        let pitch_y = CELL_H + 1;
        let at = |cx: u16, cy: u16| board_char(&lines, cx * pitch_x, cy * pitch_y);
        // Corners and edge junctions: T-pieces, never crosses poking out.
        assert_eq!(at(0, 0), '┏');
        assert_eq!(at(9, 9), '┛');
        assert_eq!(at(1, 0), '┯', "cell line meets the top edge");
        assert_eq!(at(3, 0), '┳', "box line meets the top edge");
        assert_eq!(at(0, 1), '┠');
        assert_eq!(at(9, 3), '┫');
        // Inside: every mix of light cell lines and heavy box lines.
        assert_eq!(at(1, 1), '┼');
        assert_eq!(at(3, 1), '╂');
        assert_eq!(at(1, 3), '┿');
        assert_eq!(at(3, 3), '╋');
        // Every row has its own line, even inside a box.
        assert_eq!(board_char(&lines, 1, pitch_y), '─');
        assert_eq!(board_char(&lines, 1, 3 * pitch_y), '━');
        assert_eq!(board_char(&lines, pitch_x, 1), '│');
        assert_eq!(board_char(&lines, 3 * pitch_x, 1), '┃');
    }

    #[test]
    fn minimum_terminal_still_fits_board_and_controls() {
        let app = app_with_game();
        let (lines, hits) = draw(&app, MIN_W, MIN_H);
        let screen = text(&lines);
        assert!(
            !screen.contains("too small"),
            "board should fit at {MIN_W}x{MIN_H}"
        );
        assert_eq!(cell_hits(&hits), 81);
        for label in ["Notes", "Undo", "Tutor", "Erase"] {
            assert!(
                screen.contains(label),
                "{label} button missing at minimum size"
            );
        }
        assert!(lines[0].contains("TUDOKU"), "header pushed off the top");
        assert!(
            lines[usize::from(MIN_H - 1)].contains('┛'),
            "board bottom clipped"
        );
        // No row to spare for the divider: column numbers ride the top edge.
        assert!(lines[2].contains("┏━━━1━━━┯"), "{}", lines[2]);
        assert!(lines[2].contains("━━━9━━━┓"), "{}", lines[2]);

        let mut app = app_with_game();
        app.overlays.push(Overlay::Help);
        let screen = text(&draw(&app, MIN_W, MIN_H).0);
        assert!(screen.contains("press Esc"), "help popup clipped");
    }

    #[test]
    fn full_game_screen_has_board_and_controls() {
        let app = app_with_game();
        let (lines, hits) = draw(&app, W, 50);
        let screen = text(&lines);
        assert!(screen.contains("TUDOKU"), "title missing");
        assert!(screen.contains("Easy"), "difficulty missing");
        for label in ["Notes", "Undo", "Tutor", "Erase", "Level", "Pause", "Help"] {
            assert!(screen.contains(label), "{label} button missing");
        }
        // Board cells and number pad are clickable.
        let has = |want: Action| hits.iter().any(|h| h.action == Some(want));
        assert!(has(Action::Board(BoardAction::Select(0, 0))));
        assert!(has(Action::Board(BoardAction::Digit(5))));
        // Every cell is hit-testable exactly once.
        assert_eq!(cell_hits(&hits), 81);
    }

    #[test]
    fn title_screen_lists_all_difficulties() {
        let app = App::new(Store::none());
        let (lines, hits) = draw(&app, W, 50);
        let screen = text(&lines);
        for d in Difficulty::ALL {
            assert!(screen.contains(d.name()), "{d:?} missing on title");
            assert!(hits.iter().any(|h| h.action == Some(Action::StartLevel(d))));
        }
    }

    #[test]
    fn small_terminal_shows_size_warning() {
        let app = app_with_game();
        let (lines, _) = draw(&app, 50, 20);
        assert!(text(&lines).contains("too small"));
    }

    #[test]
    fn win_and_pause_overlays_render() {
        let mut app = app_with_game();
        app.overlays.push(Overlay::Won);
        let (lines, _) = draw(&app, W, 50);
        assert!(text(&lines).contains("Solved!"));

        let mut app = app_with_game();
        app.pause();
        let (lines, _) = draw(&app, W, 50);
        let screen = text(&lines);
        assert!(screen.contains("Paused"));
        // Board hidden while paused: the given 5 at (0,0) isn't drawn.
        assert_eq!(cell_row(&lines, 0, 0, 1), " ".repeat(usize::from(CELL_W)));
        let (lines, _) = draw(&app_with_game(), W, 50);
        assert_eq!(
            cell_row(&lines, 0, 0, 1),
            "   ５   ",
            "and is when unpaused"
        );
    }

    #[test]
    fn win_popup_action_buttons_are_visible() {
        let mut app = app_with_game();
        app.overlays.push(Overlay::Won);
        let (lines, hits) = draw(&app, W, 50);
        let screen = text(&lines);
        assert!(screen.contains("New"), "win popup New button text missing");
        assert!(
            screen.contains("Levels"),
            "win popup Levels button text missing"
        );
        for want in [Action::NewGame, Action::OpenLevels] {
            // The topmost hit for this action is the popup's button.
            let hit = hits
                .iter()
                .rev()
                .find(|h| h.action == Some(want))
                .unwrap_or_else(|| panic!("win popup hit missing: {want:?}"));
            // A bordered button needs a content row: height >= 3.
            assert!(
                hit.rect.height >= 3,
                "win popup button too short to show text: {hit:?}"
            );
            let (x, y) = (hit.rect.x + 1, hit.rect.y + 1);
            assert_eq!(hit_at(&hits, x, y), Some(want), "button is clickable");
        }
    }

    #[test]
    fn notes_render_as_mini_grid() {
        let mut app = app_with_game();
        let game = app.game.as_mut().unwrap();
        game.toggle_notes_mode();
        // Cell (0,3) is empty in the test puzzle; pencil 1, 5 and 9.
        game.set_selected(0, 3);
        game.enter_digit(1);
        game.enter_digit(5);
        game.enter_digit(9);
        game.toggle_notes_mode();
        let (lines, _) = draw(&app, W, 50);
        // The mini-grid is centered, so its middle column (2, 5, 8) lines
        // up with where a placed digit goes.
        assert_eq!(cell_row(&lines, 0, 3, 0), " 1     ");
        assert_eq!(cell_row(&lines, 0, 3, 1), "   5   ");
        assert_eq!(cell_row(&lines, 0, 3, 2), "     9 ");
    }

    #[test]
    fn every_overlay_swallows_clicks_outside_its_own_rect() {
        for overlay in [
            Overlay::Help,
            Overlay::Paused,
            Overlay::Won,
            Overlay::Levels { cursor: 0 },
        ] {
            let mut app = app_with_game();
            app.overlays.push(overlay);
            let (_, hits) = draw(&app, MIN_W, MIN_H);
            // A board cell near the left edge, well outside the popup: the
            // click must close the popup, never select the cell underneath.
            assert_eq!(
                hit_at(&hits, 2, MIN_H - 2),
                Some(Action::Close),
                "{overlay:?}"
            );
        }
    }

    #[test]
    fn the_wheel_scrolls_only_what_scrolls() {
        let wheel = |app: &App| render_on(app, W, 50).1.wheel;
        let area = Rect::new(0, 0, W, 50);
        let reading = |library| {
            let mut app = App::new(Store::none());
            app.library = Some(library);
            app
        };
        let helped = |app| with_overlay(app, Overlay::Help);
        let paused = |mut app: App| {
            app.pause();
            app
        };
        // Nothing scrolls on the title, your game, the tutor's first
        // words, a step it shows whole, or the library's map, popup or not.
        let mut still = vec![App::new(Store::none()), app_with_game()];
        for presses in [1, 2, 4] {
            let mut app = app_with_game();
            for _ in 0..presses {
                app.apply(Action::Tutor);
            }
            still.push(app);
        }
        let map = Library::Map {
            at: Technique::Skyscraper,
        };
        still.extend([reading(map), helped(reading(map))]);
        for (k, app) in still.iter().enumerate() {
            assert_eq!(wheel(app), None, "screen {k}");
        }
        // A lesson scrolls beside its example, in the tutor and in the
        // library, when its steps are too long for their window; not on
        // a screen too small to draw it, under a popup or while paused.
        for (t, scrolls) in [(Technique::BugPlusN, true), (Technique::NakedPair, false)] {
            for library in [false, true] {
                let width = tutor::text_w(lesson_pane(area).width);
                let view = tutor::steps_view(t, 0, library, width).unwrap();
                assert_eq!(view.scrolls(), scrolls, "{t:?} in the library: {library}");
                let lesson = || {
                    if library {
                        reading(Library::Lesson { at: t, stage: 0 })
                    } else {
                        tutor::tests::app_explaining(t, 0)
                    }
                };
                let want = scrolls.then_some(lesson_pane(area));
                assert_eq!(wheel(&lesson()), want, "{t:?} in the library: {library}");
                let small = render_on(&lesson(), MIN_W - 1, MIN_H).1.wheel;
                assert_eq!(small, None, "{t:?}");
                assert_eq!(wheel(&helped(lesson())), None, "{t:?}");
                if !library {
                    assert_eq!(wheel(&paused(lesson())), None, "{t:?}");
                }
            }
        }
        // So does a step too long for the Show me pane, from anywhere on
        // the side panel: the number pad over the pane too.
        let long = tutor::tests::long_step_app(NoteMode::Full);
        let drawn = render_on(&long, W, 50).1;
        assert_eq!(drawn.wheel, Some(tutor_panel(area)));
        let pad: Vec<&Hit> = drawn
            .hits
            .iter()
            .filter(|h| matches!(h.action, Some(Action::Board(BoardAction::Digit(_)))))
            .collect();
        assert_eq!(pad.len(), 9, "the number pad");
        for key in pad {
            let inside = tutor_panel(area).intersection(key.rect) == key.rect;
            assert!(inside, "{:?} is outside the wheel's pane", key.action);
        }
        let mut long = helped(long);
        assert_eq!(wheel(&long), None);
        long.overlays.clear();
        assert_eq!(wheel(&paused(long)), None);
    }

    #[test]
    fn the_search_note_names_the_strategy() {
        use crate::logic::Technique;
        let mut app = App::new(Store::none());
        app.library = Some(crate::library::Library::Map {
            at: Technique::UniqueRectangle4,
        });
        app.overlays
            .push(Overlay::Searching(Technique::UniqueRectangle4));
        let screen = text(&draw(&app, MIN_W, MIN_H).0);
        assert!(
            screen.contains("Looking for a puzzle with Unique Rectangle 4..."),
            "{screen}"
        );
        assert!(screen.contains("Esc to stop"), "{screen}");
    }

    #[test]
    fn a_click_on_the_search_note_keeps_it_searching() {
        // The note says Esc stops the search: a click on the note must not
        // throw a long search away. A click outside it stops it, as
        // outside any popup.
        use crate::logic::Technique;
        let mut app = App::new(Store::none());
        app.library = Some(Library::Map {
            at: Technique::SueDeCoq,
        });
        app.overlays.push(Overlay::Searching(Technique::SueDeCoq));
        let (lines, hits) = draw(&app, MIN_W, MIN_H);
        let y = lines
            .iter()
            .position(|l| l.contains("Looking for a puzzle"))
            .unwrap() as u16;
        // The note is centred, so the screen's middle column is on it.
        assert_eq!(hit_at(&hits, MIN_W / 2, y), None, "a click on the note");
        assert_eq!(
            hit_at(&hits, 2, MIN_H - 2),
            Some(Action::Close),
            "a click outside it"
        );
    }

    #[test]
    fn the_failure_note_names_the_strategy() {
        use crate::logic::Technique;
        let mut app = App::new(Store::none());
        app.library = Some(crate::library::Library::Map {
            at: Technique::UniqueRectangle4,
        });
        app.overlays
            .push(Overlay::SearchFailed(Technique::UniqueRectangle4));
        let screen = text(&draw(&app, MIN_W, MIN_H).0);
        assert!(
            screen.contains("Couldn't find a puzzle with Unique Rectangle 4:"),
            "{screen}"
        );
        assert!(
            screen.contains("something went wrong. Esc to close"),
            "{screen}"
        );
    }

    #[test]
    fn practice_confirm_names_the_strategy_and_the_cost() {
        use crate::app::Ask;
        use crate::logic::Technique;
        let mut app = App::new(Store::none());
        let (p, s) = test_board();
        app.start_game(Game::new(Difficulty::Hard, p, s));
        app.apply(Action::Board(BoardAction::Digit(9)));
        app.apply(Action::ToTitle);
        assert!(app.at_stake().is_some(), "a saved game with a digit");
        app.overlays
            .push(Overlay::Confirm(Ask::Practise(Technique::XWing)));
        let screen = text(&draw(&app, MIN_W, MIN_H).0);
        assert!(screen.contains("Deal a puzzle with X-Wing?"), "{screen}");
        assert!(
            screen.contains("Your Hard game so far will be lost."),
            "{screen}"
        );
    }

    #[test]
    fn help_popup_lists_controls() {
        let mut app = app_with_game();
        app.overlays.push(Overlay::Help);
        let (lines, _) = draw(&app, MIN_W, MIN_H);
        let screen = text(&lines);
        assert!(screen.contains("How to play"));
        // Lines from both columns, each whole.
        for want in [
            "1-9          fill, or note in notes mode",
            "F            note every digit that fits",
            "f, then 1-9  light a digit; f again stops",
            "Enter        light the digit you are on",
            "a placed digit lights it",
            "Enter        try it myself, from there",
            "b            explain it again",
            "Tab          next empty cell",
            "t            name a strategy",
            "t again      explain it on an example",
            "t once more  show it on my board",
            "a            do it for me",
            "6            open it, on the title menu",
            "d            deal a game to practise one",
            "PgUp PgDn    scroll; Home and End too",
            "m            title menu; your game waits  ",
        ] {
            assert!(screen.contains(want), "{want}\n{screen}");
        }
    }

    #[test]
    fn time_formats_with_hours_when_needed() {
        assert_eq!(format_time(Duration::from_secs(75)), "01:15");
        assert_eq!(format_time(Duration::from_secs(3600 + 62)), "1:01:02");
    }

    #[test]
    fn messages_show_on_a_finished_board_too() {
        let mut app = app_with_game();
        let game = app.game.as_mut().unwrap();
        game.values = game.solution;
        game.completed = true;
        game.say("Couldn't save stats: disk full");
        let (lines, _) = draw(&app, W, 50);
        let screen = text(&lines);
        assert!(screen.contains("Couldn't save stats: disk"), "{screen}");
        assert!(screen.contains("full"), "wrapped, not cut: {screen}");
    }

    #[test]
    fn long_messages_are_clipped_visibly_at_minimum_width() {
        let mut app = app_with_game();
        let msg = "Couldn't save: Read-only file system (os error 30), and more";
        app.game.as_mut().unwrap().say(msg);
        let (lines, _) = draw(&app, MIN_W, MIN_H);
        // Between the number pad and the buttons.
        let (_, oy) = board_origin(Rect::new(0, 0, MIN_W, MIN_H));
        let from = usize::from(oy + PANEL_TOP_H - PANEL_GROUP_GAP);
        let gap = text(&lines[from..from + usize::from(PANEL_GROUP_GAP)]);
        assert!(gap.contains("Couldn't save: Read-only"), "{gap}");
        assert!(gap.contains('…'), "a clipped message says so: {gap}");
    }

    #[test]
    fn menus_fit_best_times_over_an_hour() {
        let mut app = App::new(Store::none());
        app.stats
            .record(Difficulty::Zen, Duration::from_secs(10 * 3600 + 59), 0);
        let (lines, _) = draw(&app, MIN_W, MIN_H);
        assert!(text(&lines).contains("best 10:00:59"));
    }

    #[test]
    fn level_menus_show_every_blurb_and_best_time() {
        let with_bests = |mut app: App| {
            for d in Difficulty::ALL {
                app.stats.record(d, Duration::from_secs(553), 0);
            }
            app
        };
        let title = with_bests(App::new(Store::none()));
        let mut picker = with_bests(app_with_game());
        picker.overlays.push(Overlay::Levels { cursor: 0 });
        for (menu, app) in [("title", title), ("picker", picker)] {
            let (lines, _) = draw(&app, MIN_W, MIN_H);
            for d in Difficulty::ALL {
                let on = d.index() + 1;
                let bars = "┃".repeat(on) + &"│".repeat(5 - on);
                let name = format!("{on}. {bars} {}", d.name());
                let row = lines.iter().find(|l| l.contains(&name));
                let row = row.unwrap_or_else(|| panic!("{menu}: no {name}"));
                assert!(row.contains(d.blurb()), "{menu}: {row}");
                assert!(row.contains("best 09:13"), "{menu}: {row}");
            }
        }
    }

    #[test]
    fn only_the_top_popup_is_drawn() {
        let mut app = app_with_game();
        app.overlays.push(Overlay::Won);
        app.overlays.push(Overlay::Levels { cursor: 0 });
        let screen = text(&draw(&app, MIN_W, MIN_H).0);
        assert!(screen.contains("pick difficulty"));
        assert!(
            !screen.contains("Solved!"),
            "the win popup waits underneath"
        );

        let mut title = App::new(Store::none());
        title.overlays.push(Overlay::Help);
        let screen = text(&draw(&title, MIN_W, MIN_H).0);
        assert!(screen.contains("How to play"));
        assert!(!screen.contains("pick difficulty"), "no menu peeking out");
    }

    #[test]
    fn tall_terminals_center_the_board_under_popups() {
        let area = Rect::new(0, 0, W, 90);
        let (_, oy) = board_origin(area);
        assert_eq!(oy, (90 - (3 + BOARD_H + 1)) / 2 + 3);
        let popup = centered_rect(area, 48, 13);
        assert!(popup.y > oy && popup.bottom() < oy + BOARD_H, "{popup:?}");
    }

    #[test]
    fn placed_digits_sit_alone_at_the_cell_center() {
        let mut app = app_with_game();
        let game = app.game.as_mut().unwrap();
        // (0,2) is empty in the test puzzle, and its solution is 4.
        game.set_selected(0, 2);
        game.enter_digit(4);
        let (lines, _) = draw(&app, W, 50);
        let blank = " ".repeat(usize::from(CELL_W));
        for (col, digit) in [(1, "   ３   "), (2, "   ４   ")] {
            assert_eq!(cell_row(&lines, 0, col, 0), blank);
            assert_eq!(cell_row(&lines, 0, col, 1), digit);
            assert_eq!(cell_row(&lines, 0, col, 2), blank);
        }
    }

    #[test]
    fn notes_for_the_selected_digit_stand_out() {
        let mut app = app_with_game();
        let game = app.game.as_mut().unwrap();
        game.toggle_notes_mode();
        game.set_selected(0, 3);
        game.enter_digit(5);
        game.enter_digit(6);
        game.toggle_notes_mode();
        game.set_selected(0, 0); // a given 5
        let buf = screen(&app, W, 50);
        let (ox, oy) = board_origin(Rect::new(0, 0, W, 50));
        let (x, y) = cell_screen(ox, oy, 0, 3);
        let five = &buf[(x + 3, y + 1)];
        let six = &buf[(x + 5, y + 1)];
        assert_eq!((five.symbol(), six.symbol()), ("5", "6"));
        assert_eq!(five.fg, LIT);
        assert_eq!(six.fg, NOTE_FEW, "two notes only");
    }

    #[test]
    fn notes_mode_turns_the_cursor_and_the_pad_amber() {
        let mut app = app_with_game();
        app.game.as_mut().unwrap().set_selected(4, 4);
        let (ox, oy) = board_origin(Rect::new(0, 0, W, 50));
        let (x, y) = cell_screen(ox, oy, 4, 4);
        let pad = |app: &App| {
            let (_, hits) = draw(app, W, 50);
            let key = Some(Action::Board(BoardAction::Digit(1)));
            let r = hits.iter().find(|h| h.action == key).unwrap().rect;
            screen(app, W, 50)[(r.x, r.y)].fg
        };
        let buf = screen(&app, W, 50);
        assert_eq!(buf[(x, y)].bg, SEL_BG);
        assert_ne!(buf[(x - 1, y)].fg, PEN);
        assert_eq!(pad(&app), LINE);
        app.apply(Action::Board(BoardAction::ToggleNotes));
        let buf = screen(&app, W, 50);
        assert_eq!(buf[(x, y)].bg, PENCIL_BG);
        let round = [(x - 1, y), (x + CELL_W, y), (x, y - 1), (x, y + CELL_H)];
        for at in round {
            assert_eq!(buf[at].fg, PEN, "{at:?}");
        }
        assert_eq!(pad(&app), PENCIL_LINE);
        let lines = text(&draw(&app, W, 50).0);
        assert!(lines.contains("n to fill"), "and says so without colour");
        // Paused, nothing says where you were.
        app.pause();
        assert_ne!(screen(&app, W, 50)[(x - 1, y)].fg, PEN);
    }

    #[test]
    fn undo_and_redo_are_dim_with_nothing_to_step_to() {
        // Whether a button is dim: its frame and its title both say so.
        let dim = |app: &App, action| {
            let (buf, drawn) = render_on(app, W, 50);
            let key = Some(Action::Board(action));
            let r = drawn.hits.iter().find(|h| h.action == key).unwrap().rect;
            let title = (r.x..r.right())
                .map(|x| &buf[(x, r.y + 1)])
                .find(|c| c.symbol().starts_with(char::is_alphabetic))
                .unwrap();
            match (buf[(r.x, r.y)].fg, title.fg) {
                (GRID_THIN, MUTED) => true,
                (LINE, INK) => false,
                other => panic!("{action:?} drawn {other:?}"),
            }
        };
        let both = |app: &App| (dim(app, BoardAction::Undo), dim(app, BoardAction::Redo));
        let mut app = app_with_game();
        assert_eq!(both(&app), (true, true), "a new game");
        app.apply(Action::Board(BoardAction::Digit(4)));
        assert_eq!(both(&app), (false, true), "an edit to undo");
        app.apply(Action::Board(BoardAction::Undo));
        assert_eq!(both(&app), (true, false), "and to redo");
        assert!(!dim(&app, BoardAction::Erase), "the others stay lit");
    }

    #[test]
    fn the_finder_lights_a_digit_and_your_notes_of_it() {
        let mut app = app_with_game();
        let game = app.game.as_mut().unwrap();
        game.toggle_notes_mode();
        game.set_selected(0, 3);
        game.enter_digit(5);
        game.enter_digit(6);
        game.toggle_notes_mode();
        game.set_selected(8, 0);
        app.finder = Finder::On(5);
        let (ox, oy) = board_origin(Rect::new(0, 0, W, 50));
        let buf = screen(&app, W, 50);
        let at = |r, c| {
            let (x, y) = cell_screen(ox, oy, r, c);
            (x, y)
        };
        let digit = |r, c| {
            let (x, y) = at(r, c);
            &buf[(x + CELL_W / 2, y + CELL_H / 2)]
        };
        // Row 0 is 5 3 _ _ 7 _ _ _ _.
        // The 5 keeps its ground and gets a frame; the 3 steps back.
        assert_eq!((digit(0, 0).fg, digit(0, 0).bg), (INK, SURFACE));
        let (x, y) = at(0, 0);
        for edge in [(x - 1, y), (x + CELL_W, y), (x, y + CELL_H)] {
            assert_eq!(buf[edge].fg, LIT, "{edge:?}");
        }
        assert_eq!((digit(0, 1).fg, digit(0, 1).bg), (FAINT, SURFACE));
        let (x, y) = at(0, 3);
        assert_eq!(buf[(x, y)].bg, LIT_BG);
        assert_eq!(buf[(x + 3, y + 1)].fg, LIT, "the 5");
        assert_eq!(buf[(x + 5, y + 1)].fg, NOTE, "the 6");
        // An empty cell where a 5 could go says nothing: only your notes do.
        let (x, y) = at(0, 2);
        assert_eq!(buf[(x, y)].bg, SURFACE);
        let lines = text(&draw(&app, W, 50).0);
        assert!(lines.contains("5 is in your notes in 1"), "{lines}");
    }

    /// WCAG 2 contrast ratio of two colors.
    fn contrast(a: Color, b: Color) -> f32 {
        let lum = |c: Color| {
            let Color::Rgb(r, g, b) = c else {
                panic!("{c:?}")
            };
            let lin = |v: u8| {
                let v = f32::from(v) / 255.0;
                if v <= 0.040_45 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
        };
        let (a, b) = (lum(a), lum(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn text_reads_on_what_is_behind_it() {
        for ink in [NOTE, NOTE_THREE, NOTE_FEW, LIT, INK, PEN] {
            assert!(contrast(ink, CROSS_BG) >= 4.5, "{ink:?} on the cross");
        }
        for ink in [NOTE, LIT] {
            assert!(contrast(ink, LIT_BG) >= 4.5, "{ink:?} in the light");
        }
        for ink in [BRIGHT, PENCIL_NOTE, PEN_SEL] {
            assert!(contrast(ink, PENCIL_BG) >= 4.5, "{ink:?} in notes mode");
        }
        for ground in [BG, SURFACE, BOX_BG, POPUP_BG] {
            assert!(contrast(MUTED, ground) >= 4.5, "{ground:?}");
        }
        assert!(contrast(BRIGHT, SEL_BG) >= 4.5);
        assert!(contrast(RED, ERR_BG) >= 4.5);
        // What steps back is still there to read.
        for ground in [SURFACE, BOX_BG] {
            assert!(contrast(FAINT, ground) >= 3.0, "{ground:?}");
            assert!(contrast(DIM, ground) >= 2.8, "{ground:?}");
        }
    }

    #[test]
    fn sparse_cells_have_brighter_notes_and_given_digits_are_heavier() {
        let mut app = app_with_game();
        let game = app.game.as_mut().unwrap();
        // Row 0 is 5 3 _ _ 7 _ _ _ _; the 4 in its third cell is yours.
        game.enter_digit(4);
        game.notes[3] = 1 << 1 | 1 << 2;
        game.notes[5] = 1 << 1 | 1 << 2 | 1 << 3;
        game.notes[6] = 0b1111 << 1;
        game.set_selected(8, 0);
        game.unpin();
        let buf = screen(&app, W, 50);
        let (ox, oy) = board_origin(Rect::new(0, 0, W, 50));
        let one = |col| {
            let (x, y) = cell_screen(ox, oy, 0, col);
            buf[slot(x, y, 1)].fg
        };
        assert_eq!([one(3), one(5), one(6)], [NOTE_FEW, NOTE_THREE, NOTE]);
        let heavy = |col| {
            let (x, y) = cell_screen(ox, oy, 0, col);
            let cell = &buf[(x + CELL_W / 2, y + CELL_H / 2)];
            cell.modifier.contains(Modifier::BOLD)
        };
        assert!(heavy(0), "given");
        assert!(!heavy(2), "yours");
        // The boxes alternate: the first is darker than the second.
        let ground = |col| buf[cell_screen(ox, oy, 2, col)].bg;
        assert_eq!((ground(3), ground(6)), (BOX_BG, SURFACE));
    }

    #[test]
    fn a_digit_with_all_nine_in_fades() {
        let mut app = app_with_game();
        let game = app.game.as_mut().unwrap();
        for i in (0..CELLS).filter(|&i| game.solution[i] == 5) {
            game.values[i] = 5;
        }
        game.set_selected(0, 2);
        game.unpin();
        let (ox, oy) = board_origin(Rect::new(0, 0, W, 50));
        let (x, y) = cell_screen(ox, oy, 0, 0);
        let at = (x + CELL_W / 2, y + CELL_H / 2);
        assert_eq!(screen(&app, W, 50)[at].fg, FAINT);
        app.game.as_mut().unwrap().set_selected(0, 0);
        assert_eq!(screen(&app, W, 50)[at].fg, BRIGHT, "but not under you");
    }

    #[test]
    fn a_pause_hides_the_pad_and_the_buttons() {
        let mut app = app_with_game();
        let pad = |app: &App| text(&draw(app, W, 50).0).contains("╭─────╮  ╭─────╮");
        assert!(pad(&app));
        app.pause();
        assert!(!pad(&app));
        let screen = text(&draw(&app, W, 50).0);
        assert!(!screen.contains("Undo u"), "{screen}");
        assert!(screen.contains("p resume"), "{screen}");
    }

    #[test]
    fn a_new_best_says_what_it_beat() {
        let mut app = app_with_game();
        app.new_best = true;
        app.overlays.push(Overlay::Won);
        assert!(text(&draw(&app, W, 50).0).contains("★ New best time! ★"));
        app.previous_best = Some(Duration::from_secs(10 * 3600 + 59));
        let screen = text(&draw(&app, MIN_W, MIN_H).0);
        assert!(screen.contains("★ New best time! (was 10:00:59) ★"));
    }

    #[test]
    fn stats_leave_out_what_isn_t_there_yet() {
        let mut app = App::new(Store::none());
        app.stats
            .record(Difficulty::Hard, Duration::from_secs(600), 1);
        app.overlays.push(Overlay::Stats);
        let (lines, _) = draw(&app, MIN_W, MIN_H);
        let row = |name: &str| {
            let row = lines.iter().find(|l| l.contains(name)).unwrap();
            let figures = row.split(name).nth(1).unwrap().replace('│', "");
            figures.split_whitespace().map(String::from).collect()
        };
        let easy: Vec<String> = row("Easy");
        let hard: Vec<String> = row("Hard");
        assert_eq!(easy, ["0"]);
        assert_eq!(hard, ["1", "0", "0"], "solved with help: streaks, no times");
    }

    #[test]
    fn the_pad_marks_counts_and_keeps_a_finished_digits_number() {
        let mut app = app_with_game();
        let game = app.game.as_mut().unwrap();
        let left = game.remaining()[4];
        assert!(text(&draw(&app, W, 50).0).contains(&format!("4 x{left}")));
        let game = app.game.as_mut().unwrap();
        for i in 0..81 {
            if game.solution[i] == 4 {
                game.values[i] = 4;
            }
        }
        assert!(text(&draw(&app, W, 50).0).contains("4 ✓"));
    }

    #[test]
    fn the_footer_offers_what_the_keys_do_now_and_fits() {
        // One row more than the board needs, at the narrowest.
        let footer = |app: &App| draw(app, MIN_W, MIN_H + 2).0[usize::from(MIN_H + 1)].clone();
        let whole = |app: &App| {
            let keys = footer_keys(app, app.game.as_ref().unwrap());
            let row = footer(app);
            for (key, what) in keys {
                assert!(row.contains(&format!("{key} {what}")), "{key} in {row}");
            }
            row
        };
        let mut app = app_with_game();
        assert!(whole(&app).contains("1-9 fill"));
        app.finder = Finder::Asking;
        assert!(whole(&app).contains("the digit to find"));
        app.finder = Finder::On(3);
        assert!(whole(&app).contains("stop finding"));
        app.game.as_mut().unwrap().toggle_notes_mode();
        assert!(whole(&app).contains("stop finding"));
        app.finder = Finder::Off;
        let row = whole(&app);
        assert!(row.contains("back to filling") && row.contains("fill all notes"));
        // Nothing left to fill: the key isn't offered.
        assert!(app.game.as_mut().unwrap().fill_notes());
        let row = whole(&app);
        assert!(row.contains("back to filling") && !row.contains("fill all notes"));
        let game = app.game.as_mut().unwrap();
        game.values = game.solution;
        game.completed = true;
        let row = whole(&app);
        assert!(!row.contains("undo") && row.contains("new puzzle"), "{row}");
    }

    #[test]
    fn your_digit_stays_amber_under_the_cursor() {
        let mut app = app_with_game();
        let game = app.game.as_mut().unwrap();
        game.set_selected(0, 3);
        game.enter_digit(game.solution[3]);
        let (ox, oy) = board_origin(Rect::new(0, 0, W, 50));
        let digit_fg = |app: &App, c| {
            let (x, y) = cell_screen(ox, oy, 0, c);
            screen(app, W, 50)[(x + CELL_W / 2, y + CELL_H / 2)].fg
        };
        assert_eq!(digit_fg(&app, 3), PEN_SEL);
        app.game.as_mut().unwrap().set_selected(0, 0); // a given 5
        assert_eq!(digit_fg(&app, 0), BRIGHT);
        assert_eq!(digit_fg(&app, 3), PEN);
    }

    #[test]
    fn nothing_falls_through_to_terminal_colors() {
        // Every screen paints its own colors: the terminal's theme must
        // never show through as a default foreground or background.
        let mut app = app_with_game();
        let game = app.game.as_mut().unwrap();
        game.toggle_notes_mode();
        game.enter_digit(1);
        let mut screens = vec![app_with_game(), App::new(Store::none())];
        for overlay in [Overlay::Help, Overlay::Won, Overlay::Levels { cursor: 0 }] {
            let mut a = app_with_game();
            a.overlays.push(overlay);
            screens.push(a);
        }
        screens.push(app);
        for presses in 1..=3 {
            // The nudge, the worked example and the step on your board.
            let mut tutored = app_with_game();
            for _ in 0..presses {
                tutored.apply(Action::Tutor);
            }
            screens.push(tutored);
        }
        let at = Technique::Skyscraper;
        for shown in [Library::Map { at }, Library::Lesson { at, stage: 2 }] {
            let mut reading = App::new(Store::none());
            reading.library = Some(shown);
            screens.push(reading);
        }
        for (k, app) in screens.iter().enumerate() {
            for (w, h) in [(W, 50), (40, 20)] {
                let buf = screen(app, w, h);
                for y in 0..h {
                    // The cell after a wide glyph is never drawn.
                    let mut hidden = false;
                    for x in 0..w {
                        let cell = &buf[(x, y)];
                        if !std::mem::take(&mut hidden) {
                            assert_ne!(cell.bg, Color::Reset, "screen {k} at ({x},{y})");
                            assert_ne!(cell.fg, Color::Reset, "screen {k} at ({x},{y})");
                        }
                        hidden = Line::raw(cell.symbol()).width() > 1;
                        assert!(!cell.modifier.contains(Modifier::DIM), "screen {k}");
                    }
                }
            }
        }
    }

    #[test]
    fn popups_never_sit_on_half_a_board_digit() {
        // A board digit is two columns wide: the screen skips the column
        // after it, so a popup's border there never shows. A full board
        // puts a digit wherever an edge can fall.
        let (_, solution) = test_board();
        let mut app = App::new(Store::none());
        app.start_game(Game::new(Difficulty::Easy, solution, solution));
        for overlay in [
            Overlay::Confirm(Ask::Restart),
            Overlay::Levels { cursor: 0 },
        ] {
            app.overlays = vec![overlay];
            for (w, h) in (MIN_W..MIN_W + 12).flat_map(|w| (MIN_H..MIN_H + 4).map(move |h| (w, h)))
            {
                let (buf, drawn) = render_on(&app, w, h);
                // The popup swallows clicks on itself.
                let r = drawn
                    .hits
                    .iter()
                    .find(|hit| hit.action.is_none() && hit.rect != buf.area)
                    .unwrap()
                    .rect;
                for y in r.y + 1..r.bottom() - 1 {
                    assert_eq!(
                        buf[(r.x, y)].symbol(),
                        "│",
                        "{overlay:?} at {w}x{h}, row {y}"
                    );
                }
            }
        }
    }

    /// FNV-1a 64: written out so the digest means the same on every
    /// platform and Rust version.
    fn fnv(bytes: &[u8], mut h: u64) -> u64 {
        for &b in bytes {
            h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
        h
    }

    /// A screen's name, then every cell in order: symbol, colours, modifiers.
    fn frame_hash(name: &str, app: &App) -> u64 {
        let mut h = fnv(name.as_bytes(), 0xcbf2_9ce4_8422_2325);
        for cell in &screen(app, W, 50).content {
            let style = format!(
                "|{:?}|{:?}|{:?}|{:?}|",
                cell.fg,
                cell.bg,
                cell.underline_color,
                cell.modifier.bits()
            );
            h = fnv(cell.symbol().as_bytes(), h);
            h = fnv(style.as_bytes(), h);
        }
        h
    }

    /// An easy game a few moves in: a placed digit and a pencilled note.
    fn app_mid_solve() -> App {
        let mut app = app_with_game();
        app.apply(Action::Board(BoardAction::Digit(4)));
        app.apply(Action::Board(BoardAction::Move(1, 3)));
        app.apply(Action::Board(BoardAction::ToggleNotes));
        app.apply(Action::Board(BoardAction::Digit(2)));
        app.apply(Action::Board(BoardAction::Digit(7)));
        app
    }

    /// `app` with `overlay` on top.
    fn with_overlay(mut app: App, overlay: Overlay) -> App {
        app.overlays.push(overlay);
        app
    }

    /// The mid-solve game with `overlay` on top.
    fn app_over_game(overlay: Overlay) -> App {
        with_overlay(app_mid_solve(), overlay)
    }

    /// Every screen the lean pass could touch, by name, at 110x50. Each is
    /// handed to `show` as soon as it is built, so a game's running timer
    /// is drawn within moments of starting and reads 00:00.
    fn pinned_screens(show: &mut impl FnMut(String, App)) {
        use crate::app::{Ask, EXAMPLE_STAGES};
        use crate::tutor::examples::example;
        use std::time::Duration;
        let stats_app = || {
            let mut app = App::new(Store::none());
            app.stats
                .record(Difficulty::Easy, Duration::from_secs(300), 0);
            app.stats
                .record(Difficulty::Hard, Duration::from_secs(900), 1);
            app
        };
        show("title".into(), App::new(Store::none()));
        let mut resuming = App::new(Store::none());
        resuming.resume = Some(app_mid_solve().game.unwrap());
        show("title with continue".into(), resuming);
        show(
            "title over stats".into(),
            with_overlay(stats_app(), Overlay::Stats),
        );
        show(
            "title over levels".into(),
            with_overlay(App::new(Store::none()), Overlay::Levels { cursor: 2 }),
        );
        show("game mid-solve".into(), app_mid_solve());
        for (name, finder) in [("asking", Finder::Asking), ("on", Finder::On(7))] {
            let mut app = app_mid_solve();
            app.finder = finder;
            show(format!("finder {name}"), app);
        }
        show("tutor try it".into(), {
            let mut app = tutor::tests::app_explaining(Technique::XWing, 0);
            app.apply(Action::TutorTryIt);
            app
        });
        for (presses, name) in [
            (1, "try first"),
            (2, "nudge"),
            (3, "explain"),
            (4, "show me"),
        ] {
            let mut app = app_with_game();
            for _ in 0..presses {
                app.apply(Action::Tutor);
            }
            show(format!("tutor {name}"), app);
        }
        // A real XY-Wing, shown on the board.
        let p = parse_board(
            "800000046007000020920004005000010800035740000080090004000000060600500000200006013",
        )
        .unwrap();
        let mut grid = Grid::new(&p);
        let step = loop {
            let step = grid.next_step().expect("the puzzle needs an XY-Wing");
            if step.technique == Technique::XYWing {
                break step;
            }
            grid.apply(&step);
        };
        let mut xy = app_with_game();
        xy.tutor = Some(Tutor {
            mode: NoteMode::Full,
            advice: Advice::Step(step),
            stage: TutorStage::ShowMe,
        });
        show("show me on the xy-wing board".into(), xy);
        for &t in Technique::ALL {
            if example(t).is_none() {
                continue;
            }
            for stage in 0..EXAMPLE_STAGES {
                show(
                    format!("explain {t:?} stage {stage}"),
                    crate::ui::tutor::tests::app_explaining(t, stage),
                );
            }
        }
        let reading = |library| {
            let mut app = App::new(Store::none());
            app.library = Some(library);
            app
        };
        show(
            "library map".into(),
            reading(Library::Map {
                at: Technique::Skyscraper,
            }),
        );
        for stage in 0..EXAMPLE_STAGES {
            show(
                format!("library lesson stage {stage}"),
                reading(Library::Lesson {
                    at: Technique::NakedPair,
                    stage,
                }),
            );
        }
        show("popup help".into(), app_over_game(Overlay::Help));
        show(
            "popup levels".into(),
            app_over_game(Overlay::Levels { cursor: 1 }),
        );
        show("popup won".into(), app_over_game(Overlay::Won));
        show("popup stats".into(), {
            let mut app = app_mid_solve();
            app.stats = stats_app().stats;
            with_overlay(app, Overlay::Stats)
        });
        for (name, ask) in [
            ("new game", Ask::NewGame(Difficulty::Hard)),
            ("restart", Ask::Restart),
            ("practise", Ask::Practise(Technique::XYWing)),
        ] {
            show(
                format!("popup confirm {name}"),
                app_over_game(Overlay::Confirm(ask)),
            );
        }
        show(
            "popup searching".into(),
            app_over_game(Overlay::Searching(Technique::XYWing)),
        );
        show(
            "popup search failed".into(),
            app_over_game(Overlay::SearchFailed(Technique::XYWing)),
        );
        let mut paused = app_mid_solve();
        paused.pause();
        show("popup paused".into(), paused);
    }

    #[test]
    fn the_tutor_and_lessons_take_the_room_a_wider_screen_has() {
        // The smallest screen keeps the number pad's width: the baseline.
        assert_eq!(lesson_pane_w(MIN_W), PANEL_W);
        assert_eq!(tutor_pane_w(MIN_W), PANEL_W);
        let mut last = (PANEL_W, PANEL_W);
        for w in MIN_W..=240 {
            let area = Rect::new(0, 0, w, 50);
            let (lesson, tutor) = (lesson_pane(area), tutor_panel(area));
            for pane in [lesson, tutor] {
                let widths = PANEL_W..=PANE_MAX_W;
                assert!(widths.contains(&pane.width), "{w}: {pane:?}");
                assert!(pane.right() < w, "{w}: a column spare on the right");
            }
            // A wider screen never narrows either.
            assert!(lesson.width >= last.0 && tutor.width >= last.1, "{w}");
            last = (lesson.width, tutor.width);
            // A lesson and its example are centred together, the row
            // labels still on screen.
            let (ox, _) = origin_of(lesson);
            assert!(ox >= 1, "{w}");
            assert!((w - lesson.right()).abs_diff(ox) <= 1, "{w}: centred");
            // Over your game, the board stays where it is.
            assert_eq!(origin_of(tutor), board_origin(area), "{w}");
        }
        assert_eq!(last, (PANE_MAX_W, PANE_MAX_W), "the widest reach the cap");
    }

    #[test]
    fn frames_are_unchanged() {
        // Every drawn cell (symbol, colours, modifiers) of every screen,
        // folded into one digest, so a refactor of the drawing code that
        // changes a pixel fails here.
        let mut all = 0xcbf2_9ce4_8422_2325;
        let mut report = String::new();
        pinned_screens(&mut |name, app| {
            let h = frame_hash(&name, &app);
            report.push_str(&format!("{h:016x}  {name}\n"));
            all = fnv(&h.to_le_bytes(), all);
        });
        assert_eq!(
            all, 0x2d29_b768_8b7b_71ee,
            "a drawn frame changed; per screen:\n{report}"
        );
    }
}
