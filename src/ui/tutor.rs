//! The tutor's pane, in the side panel under the number pad: first the
//! name of a strategy to look for, then the strategy explained beside a
//! worked example on a sample board, then the step itself in r#c# terms
//! on your own board, with the keys that go on from there. The worked
//! example's board and the lesson beside it serve the library too.

use std::ops::Range;

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Margin, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use super::{
    ACCENT, BAND_BG, BOARD_H, CELL_H, CELL_W, DIM, ERR_BG, GREEN, GRID_BOX, Hit, INK, LIT, MUTED,
    NOTE, PANEL_TOP_H, PAT_BG, PEN, RED, SURFACE, VIOLET, WIDE_DIGITS, badge, brand, cell_screen,
    draw_cell_frame, draw_grid, draw_labels, popup_block, push_hit, slot,
};
use crate::app::{Action, BoardAction, EXAMPLE_STAGES, Scroll, Tutor, TutorStage};
use crate::game::Game;
use crate::logic::{Effect, Link, LinkKind, Role, Step, Technique};
use crate::sudoku::{Board, CELLS, HOUSES};
use crate::tutor::examples::{Example, example};
use crate::tutor::lessons::{Lesson, lesson};
use crate::tutor::words::{self, EffectText, LegendKind};
use crate::tutor::{Advice, NoteMode, rules};

/// Columns of text in a pane `pane_w` wide: less the border and a column
/// of padding on each side.
pub(crate) const fn text_w(pane_w: u16) -> usize {
    pane_w as usize - 4
}

/// Columns of text in the narrowest pane, the number pad's width, on the
/// smallest screen: every lesson has to read well even there.
#[cfg(test)]
pub(crate) const MIN_TEXT_W: usize = text_w(super::PANEL_W);

/// `text` broken at spaces into lines at most `width` columns wide. A
/// word too long for a line of its own is split.
pub(crate) fn wrap(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = Vec::new();
    let mut line = String::new();
    for mut word in text.split_whitespace() {
        loop {
            let used = line.chars().count();
            let gap = usize::from(used > 0);
            if used + gap + word.chars().count() <= width {
                if gap > 0 {
                    line.push(' ');
                }
                line.push_str(word);
                break;
            }
            if used > 0 {
                lines.push(std::mem::take(&mut line));
                continue;
            }
            let cut = word
                .char_indices()
                .nth(width)
                .map_or(word.len(), |(b, _)| b);
            lines.push(word[..cut].to_string());
            word = &word[cut..];
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// A strategy's name as a title: "Naked single", "X-Wing".
pub(super) fn heading(t: Technique) -> String {
    let mut chars = t.name().chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// `text`, wrapped to `width` columns, in `style`.
fn para(lines: &mut Vec<Line<'static>>, text: &str, width: usize, style: Style) {
    lines.extend(
        wrap(text, width)
            .into_iter()
            .map(|l| Line::styled(l, style)),
    );
}

/// An edge of a window that scrolls: `text`, muted, when there is more
/// that way, else a blank row.
fn edge(more: bool, text: &'static str) -> Line<'static> {
    if more {
        Line::styled(text, Style::default().fg(MUTED))
    } else {
        Line::from("")
    }
}

/// A key the pane offers, and what it does.
#[derive(Clone, Copy)]
pub(super) struct Key {
    pub key: &'static str,
    pub what: &'static str,
    pub action: Action,
    /// What a click on the key's first glyph does instead, for a pair of
    /// arrows: `←` steps back where the rest of the line steps on.
    pub back: Option<Action>,
}

/// A key whose whole line does one thing.
const fn key(key: &'static str, what: &'static str, action: Action) -> Key {
    Key {
        key,
        what,
        action,
        back: None,
    }
}

const BACK: Key = key("Esc", "back to solving", Action::CloseTutor);

/// The worked example again, from your own board.
const AGAIN: Key = key("b", "explain it again", Action::TutorExplain);

/// Stepping through a worked example.
const STEP: Key = Key {
    key: "← →",
    what: "step",
    action: Action::ExampleStep(1),
    back: Some(Action::ExampleStep(-1)),
};

/// Scrolling a lesson's steps, when they run longer than their window.
const SCROLL: Key = Key {
    key: "PgUp PgDn",
    what: "scroll",
    action: Action::ScrollLesson(Scroll::Pages(1)),
    back: Some(Action::ScrollLesson(Scroll::Pages(-1))),
};

/// The keys beside the tutor's worked example, and under it.
pub(super) const EXPLAIN_KEYS: [Key; 4] = [
    STEP,
    key("Enter", "try it myself", Action::TutorTryIt),
    key("t", "show me in my game", Action::Tutor),
    BACK,
];

/// The keys beside a worked example in the library, and under it.
pub(super) const LIBRARY_KEYS: [Key; 4] = [
    STEP,
    Key {
        key: "↑ ↓",
        what: "other techniques",
        action: Action::LibraryTurn(1),
        back: Some(Action::LibraryTurn(-1)),
    },
    key("d", "practise it", Action::Practise),
    key("Esc", "back to the list", Action::LibraryBack),
];

/// The key lines beside the tutor's lesson, but for the scroll keys.
const EXPLAIN_KEY_ROWS: usize = EXPLAIN_KEYS.len();
/// The key lines beside a library lesson, but for the scroll keys.
const LIBRARY_KEY_ROWS: usize = LIBRARY_KEYS.len();

/// `keys` as a lesson offers them: with the scroll keys after the step
/// keys when its steps scroll.
pub(super) fn lesson_keys(keys: &[Key], scrolls: bool) -> Vec<Key> {
    let mut all = keys.to_vec();
    if scrolls {
        let after = all.iter().position(|k| k.action == STEP.action);
        all.insert(after.map_or(0, |at| at + 1), SCROLL);
    }
    all
}

/// The pane's frame alone, for while the game is paused: like the board,
/// what the tutor has to say waits for the clock.
pub(super) fn draw_pane_frame(frame: &mut Frame, area: Rect) {
    frame.render_widget(popup_block("Tutor", ACCENT), area);
}

/// Rows inside the Show me pane's frame: the board's height, less the
/// number pad over the pane and the gap under the pad.
const SHOW_ME_ROWS: usize = (BOARD_H - PANEL_TOP_H - 2) as usize;

/// The Show me text as its pane lays it out: the reason, a blank row,
/// then what the step does, in a window that scrolls when it is too long.
pub(crate) struct ShowMeView {
    rows: Vec<Line<'static>>,
    /// How many rows show at once.
    pub window: usize,
}

impl ShowMeView {
    /// Whether some rows are always out of the window.
    pub fn scrolls(&self) -> bool {
        self.rows.len() > self.window
    }

    /// The furthest the text scrolls: the rows the window can't show.
    pub fn scroll_max(&self) -> usize {
        self.rows.len().saturating_sub(self.window)
    }
}

/// How the step the tutor shows lies in its pane, its text `width`
/// columns wide. `None` unless the tutor is showing a step
/// (`Advice::Step` at `TutorStage::ShowMe`).
pub(crate) fn show_me_view(tutor: &Tutor, width: usize) -> Option<ShowMeView> {
    let Advice::Step(step) = &tutor.advice else {
        return None;
    };
    (tutor.stage == TutorStage::ShowMe).then(|| step_view(tutor, step, width))
}

/// The keys under a step the tutor shows, but for the scroll keys.
fn step_keys(tutor: &Tutor) -> Vec<Key> {
    let mut keys = Vec::new();
    if tutor.can_apply() {
        keys.push(key("a", "do it for me", Action::TutorApply));
    }
    if rules::has_example(&tutor.advice) {
        keys.push(AGAIN);
    }
    keys.push(BACK);
    keys
}

/// How `step` lies in the Show me pane, its text `width` columns wide.
/// The window takes the rows the two edges and the keys leave, less one
/// for the scroll keys' line when the text needs more.
/// A cell it names is in the color the board gives that cell.
fn step_view(tutor: &Tutor, step: &Step, width: usize) -> ShowMeView {
    let mut rows = Vec::new();
    if tutor.mode == NoteMode::PairMarks {
        para(
            &mut rows,
            words::PAIR_MARKS,
            width,
            Style::default().fg(MUTED),
        );
        rows.push(Line::from(""));
    }
    rows.extend(
        wrap(&step.why, width)
            .iter()
            .map(|line| cells_in_color(line, step)),
    );
    rows.push(Line::from(""));
    effect_lines(&mut rows, step, width);
    let room = SHOW_ME_ROWS - 2 - step_keys(tutor).len();
    let window = if rows.len() <= room {
        rows.len()
    } else {
        room - 1
    };
    ShowMeView { rows, window }
}

/// Draw the pane into `area`, a step's text scrolled `scroll` rows. Each
/// key line is also a click target. Returns whether the text scrolls.
pub(super) fn draw_pane(
    frame: &mut Frame,
    area: Rect,
    game: &Game,
    tutor: &Tutor,
    scroll: usize,
    hits: &mut Vec<Hit>,
) -> bool {
    let shown = match (&tutor.advice, tutor.stage) {
        (Advice::Step(step), TutorStage::ShowMe) => Some(step),
        _ => None,
    };
    let title = shown.map_or_else(|| "Tutor".to_string(), |step| heading(step.technique));
    let block = popup_block(&title, ACCENT);
    let inner = block.inner(area).inner(Margin::new(1, 0));
    frame.render_widget(block, area);
    let width = usize::from(inner.width);

    // A step's text scrolls between two edges, which say when there is
    // more that way.
    if let Some(step) = shown {
        let view = step_view(tutor, step, width);
        let at = scroll.min(view.scroll_max());
        let mut lines = vec![edge(at > 0, "↑ more")];
        lines.extend_from_slice(&view.rows[at..at + view.window]);
        lines.push(edge(at < view.scroll_max(), "↓ more"));
        let keys = lesson_keys(&step_keys(tutor), view.scrolls());
        put_keys(frame, area, inner, lines, &keys, hits);
        return view.scrolls();
    }

    let ink = Style::default().fg(INK);
    let muted = Style::default().fg(MUTED);
    let mut lines = vec![Line::from("")];
    if tutor.mode == NoteMode::PairMarks && tutor.stage != TutorStage::TryFirst {
        para(&mut lines, words::PAIR_MARKS, width, muted);
        lines.push(Line::from(""));
    }
    let keys = match (&tutor.advice, tutor.stage) {
        (_, TutorStage::TryFirst) => {
            para(
                &mut lines,
                words::TRY_FIRST,
                width,
                ink.add_modifier(Modifier::BOLD),
            );
            lines.push(Line::from(""));
            // Read off the board each time: notes go in with the pane open.
            let detail = words::try_first(&rules::cells_to_note(game));
            para(&mut lines, &detail, width, ink);
            lines.push(Line::from(""));
            para(&mut lines, words::TRY_FIRST_COST, width, muted);
            vec![
                key(
                    "F",
                    "fill my notes in",
                    Action::Board(BoardAction::FillNotes),
                ),
                key("t", "name a strategy", Action::Tutor),
                key("Esc", "I'll keep at it", Action::CloseTutor),
            ]
        }
        (Advice::Step(step), TutorStage::Nudge) => {
            lines.push(Line::styled("Look for", ink));
            para(
                &mut lines,
                &step.technique.name().to_uppercase(),
                width,
                Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
            );
            vec![
                key("t", "what's that?", Action::Tutor),
                key("Esc", "I'll find it", Action::CloseTutor),
            ]
        }
        (Advice::Step(step), TutorStage::TryIt) => {
            lines.push(Line::styled("Try it yourself", ink));
            para(
                &mut lines,
                &step.technique.name().to_uppercase(),
                width,
                Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
            );
            vec![key("t", "show me", Action::Tutor), AGAIN, BACK]
        }
        (Advice::Step(_), TutorStage::Explain { .. } | TutorStage::ShowMe) => {
            unreachable!("Show me is drawn above, Explain beside its example")
        }
        (Advice::WrongDigit(cell), _) => {
            para(&mut lines, &words::wrong_digit(*cell), width, ink);
            vec![BACK]
        }
        (Advice::WrongNotes(cell), _) => {
            para(&mut lines, &words::wrong_notes(*cell), width, ink);
            vec![BACK]
        }
        (Advice::Stuck, _) => {
            para(&mut lines, words::STUCK, width, ink);
            vec![key("a", "place one digit", Action::TutorApply), BACK]
        }
    };
    lines.push(Line::from(""));
    put_keys(frame, area, inner, lines, &keys, hits);
    false
}

/// Draw `lines` and then `keys` into the pane's `inner` area, each key a
/// click target across the pane; a key's `back` takes clicks on its first
/// glyph, or word, and the padding either side. The keys stay in view even
/// if the text runs long. A lesson's and a step's text never do: they
/// scroll.
fn put_keys(
    frame: &mut Frame,
    area: Rect,
    inner: Rect,
    mut lines: Vec<Line<'_>>,
    keys: &[Key],
    hits: &mut Vec<Hit>,
) {
    let muted = Style::default().fg(MUTED);
    let room = usize::from(inner.height).saturating_sub(keys.len());
    if lines.len() > room {
        lines.truncate(room);
        if let Some(last) = lines.last_mut() {
            *last = Line::styled("…", muted);
        }
    }
    for key in keys {
        let y = inner.y + lines.len() as u16;
        push_hit(
            hits,
            Rect::new(area.x + 1, y, area.width.saturating_sub(2), 1),
            Some(key.action),
        );
        if let Some(back) = key.back {
            let first = key.key.split(' ').next().unwrap_or_default();
            let glyph = Rect::new(area.x + 1, y, first.chars().count() as u16 + 2, 1);
            push_hit(hits, glyph, Some(back));
        }
        // Keys line up in a column, unless a key is too wide for it or what
        // it does would run off the pane.
        let wide = key.key.chars().count() + 2;
        let column = if wide <= 5 && 5 + key.what.chars().count() <= usize::from(inner.width) {
            5
        } else {
            wide
        };
        lines.push(Line::from(vec![
            Span::styled(
                format!("{:<column$}", key.key),
                Style::default().fg(INK).add_modifier(Modifier::BOLD),
            ),
            Span::styled(key.what, muted),
        ]));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

/// Rows inside a lesson pane's frame: the pane is as tall as the board.
const LESSON_ROWS: usize = BOARD_H as usize - 2;

/// A row of a lesson's steps: a line of a step, the first one starting
/// with its number, or the blank row between two steps.
struct StepRow {
    /// How long the step's number and the space after it are, on its
    /// first row; 0 on the others.
    number: usize,
    text: String,
}

/// One stage of a lesson as the pane lays it out: its steps, numbered as
/// in the whole lesson, wrapped, a blank row between two, and shown in a
/// window between an edge under the pane's top and an edge over the
/// legend, with the keys under that at the pane's foot. A stage longer
/// than the window scrolls in it.
pub(crate) struct StepsView {
    rows: Vec<StepRow>,
    /// The rows of each step, in order.
    steps: Vec<Range<usize>>,
    legend: Vec<Line<'static>>,
    /// How many rows of steps show at once.
    pub window: usize,
}

impl StepsView {
    /// Whether some steps are always out of the window.
    pub fn scrolls(&self) -> bool {
        self.rows.len() > self.window
    }

    /// The furthest the steps scroll: the rows the window can't show.
    pub fn scroll_max(&self) -> usize {
        self.rows.len().saturating_sub(self.window)
    }

    /// The scroll one page (`pages` is 1 or -1) from `at`. Down goes to
    /// the first row of the first step the window at `at` shows only
    /// part of, when that is past `at`, else a window further. Up goes
    /// to the start of the step cut at the window's top, if any, else to
    /// the furthest step start back whose window still reaches `at`,
    /// else a window back. So no step is skipped whole, and each can be
    /// brought to the window's top. Within `0..=scroll_max()`.
    pub fn page(&self, at: usize, pages: i8) -> usize {
        let steps = &self.steps;
        let to = if pages > 0 {
            steps
                .iter()
                .find(|s| s.end > at + self.window && s.start > at)
                .map_or(at + self.window, |s| s.start)
        } else {
            let cut = steps.iter().find(|s| s.start < at && s.end > at);
            cut.map(|s| s.start).unwrap_or_else(|| {
                steps
                    .iter()
                    .map(|s| s.start)
                    .find(|&start| start < at && start + self.window >= at)
                    .unwrap_or(at.saturating_sub(self.window))
            })
        };
        to.min(self.scroll_max())
    }
}

/// How `stage` of `t`'s lesson lies in the library's pane or the tutor's,
/// its text `width` columns wide. None if `t` has no worked example. Laid out
/// afresh each time: wrapping a dozen sentences costs next to nothing,
/// and the width follows the screen's.
pub(crate) fn steps_view(
    t: Technique,
    stage: u8,
    library: bool,
    width: usize,
) -> Option<StepsView> {
    let keys = if library {
        LIBRARY_KEY_ROWS
    } else {
        EXPLAIN_KEY_ROWS
    };
    Some(lay_out(example(t)?, stage, keys, width))
}

/// How `stage` of `example`'s lesson lies in its pane, its text `width` columns
/// wide. The window takes the rows the two edges, the legend, a blank row
/// and the pane's `keys` lines leave, less one for the scroll keys' line
/// when the steps need more.
fn lay_out(example: &Example, stage: u8, keys: usize, width: usize) -> StepsView {
    let lesson = lesson(example.step.technique);
    let mut rows = Vec::new();
    let mut steps = Vec::new();
    let all = lesson.steps();
    for n in lesson.stage_steps(stage) {
        let step = &all[n];
        if !rows.is_empty() {
            rows.push(StepRow {
                number: 0,
                text: String::new(),
            });
        }
        let start = rows.len();
        for (k, text) in wrap(&format!("{} {step}", n + 1), width)
            .into_iter()
            .enumerate()
        {
            rows.push(StepRow {
                // The "N " a step starts with, when the row has it whole.
                number: if k == 0 {
                    text.find(' ').map_or(0, |i| i + 1)
                } else {
                    0
                },
                text,
            });
        }
        steps.push(start..rows.len());
    }
    let mut legend_lines = Vec::new();
    legend(&mut legend_lines, &lesson, &example.step, stage, width);
    let room = LESSON_ROWS.saturating_sub(2 + legend_lines.len() + 1 + keys);
    let window = if rows.len() <= room {
        rows.len()
    } else {
        room.saturating_sub(1)
    };
    StepsView {
        rows,
        steps,
        legend: legend_lines,
        window,
    }
}

/// The pane beside a worked example, the whole side panel: the stage's
/// steps in their window, scrolled `scroll` rows; an edge above and below
/// that says when there is more that way; the legend for the colors on the
/// example so far; and `keys`, at the foot, so they stay put from stage to
/// stage.
pub(super) fn draw_lesson(
    frame: &mut Frame,
    area: Rect,
    t: Technique,
    view: &StepsView,
    scroll: usize,
    keys: &[Key],
    hits: &mut Vec<Hit>,
) {
    let block = popup_block(&heading(t), ACCENT);
    let inner = block.inner(area).inner(Margin::new(1, 0));
    frame.render_widget(block, area);

    let number = Style::default().fg(ACCENT).add_modifier(Modifier::BOLD);
    let at = scroll.min(view.scroll_max());
    let mut lines = vec![edge(at > 0, "↑ more")];
    for row in &view.rows[at..at + view.window] {
        let (num, rest) = row.text.split_at(row.number);
        lines.push(Line::from(vec![
            Span::styled(num, number),
            Span::styled(rest, Style::default().fg(INK)),
        ]));
    }
    lines.push(edge(at < view.scroll_max(), "↓ more"));
    let used = lines.len() + view.legend.len() + 1 + keys.len();
    for _ in used..usize::from(inner.height) {
        lines.push(Line::from(""));
    }
    lines.extend(view.legend.iter().cloned());
    lines.push(Line::from(""));

    put_keys(frame, area, inner, lines, keys, hits);
}

/// What the colors on the example at `stage` mean: a chip for each role the
/// strategy marks, the placed digits it reasons from, then what the step
/// removes or places, in lines `width` columns wide. The setup marks
/// nothing yet, and the logic settles nothing.
fn legend(lines: &mut Vec<Line<'static>>, lesson: &Lesson, step: &Step, stage: u8, width: usize) {
    let muted = Style::default().fg(MUTED);
    let bold = Modifier::BOLD;
    for entry in words::legend(lesson, step) {
        let from = match entry.kind {
            LegendKind::Key | LegendKind::Other | LegendKind::RulesOut => 1,
            LegendKind::Placed | LegendKind::Removed => 2,
        };
        if stage < from {
            continue;
        }
        let digits = spaced(entry.digits);
        match entry.kind {
            LegendKind::Key | LegendKind::Other => {
                let fill = if entry.kind == LegendKind::Key {
                    ACCENT
                } else {
                    VIOLET
                };
                let c = vec![Span::styled(format!(" {digits} "), badge(fill))];
                chip_line(lines, c, entry.label, width);
            }
            LegendKind::RulesOut => lines.push(Line::from(vec![
                Span::styled(
                    format!(" {digits} "),
                    Style::default().fg(INK).bg(PAT_BG).add_modifier(bold),
                ),
                Span::styled(format!(" {}", entry.label), muted),
            ])),
            LegendKind::Placed => lines.push(Line::from(vec![
                Span::styled(format!(" {digits} "), badge(GREEN)),
                Span::styled(format!(" {}", entry.label), muted),
            ])),
            LegendKind::Removed => {
                let red = Style::default().fg(RED).bg(ERR_BG).add_modifier(bold);
                let c = vec![
                    Span::styled(" ", red),
                    Span::styled(digits, red.add_modifier(Modifier::CROSSED_OUT)),
                    Span::styled(" ", red),
                ];
                chip_line(lines, c, entry.label, width);
            }
        }
    }
}

/// The digits in `mask`, a space apart: "1 6".
fn spaced(mask: u16) -> String {
    (1..=9u8)
        .filter(|d| mask & 1 << d != 0)
        .map(|d| d.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

/// A legend line: a chip, then what it stands for, which goes on the line
/// below when a chip with many digits leaves no room beside it in `width`
/// columns.
fn chip_line(
    lines: &mut Vec<Line<'static>>,
    mut chip: Vec<Span<'static>>,
    name: &str,
    width: usize,
) {
    let muted = Style::default().fg(MUTED);
    let chip_w: usize = chip.iter().map(Span::width).sum();
    if chip_w + 1 + name.chars().count() <= width {
        chip.push(Span::styled(format!(" {name}"), muted));
        lines.push(Line::from(chip));
    } else {
        lines.push(Line::from(chip));
        lines.push(Line::styled(format!(" {name}"), muted));
    }
}

/// The example's stages, by name: what to look at, why it works, and what
/// it settles.
const STAGE_NAMES: [&str; EXAMPLE_STAGES as usize] = ["the setup", "the logic", "the result"];

/// The header over the tutor's worked example: an EXAMPLE badge, so the
/// sample board never reads as your game, over the stage line.
pub(super) fn explain_header(t: Technique, stage: u8) -> (Line<'static>, Line<'static>) {
    let top = Line::from(vec![
        brand(),
        Span::raw("  "),
        Span::styled(" EXAMPLE ", badge(GRID_BOX)),
        Span::styled(
            format!("  {}, on a sample board, not your game", heading(t)),
            Style::default().fg(MUTED),
        ),
    ]);
    (top, stage_line(t, stage))
}

/// The header's second line over a worked example, in the tutor or the
/// library: the strategy, and which stage the example is at.
pub(super) fn stage_line(t: Technique, stage: u8) -> Line<'static> {
    let stage = STAGE_NAMES[usize::from(stage).min(STAGE_NAMES.len() - 1)];
    Line::from(vec![
        Span::styled(
            heading(t),
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("  ·  {stage}   ← → steps through it"),
            Style::default().fg(MUTED),
        ),
    ])
}

/// `line` of a step's reason in INK, each cell it names in the color that
/// cell has on the board: red where the step removes, green where it
/// places, cyan or violet where the pattern marks.
fn cells_in_color(line: &str, step: &Step) -> Line<'static> {
    let ink = Style::default().fg(INK);
    let mut spans = Vec::new();
    let mut rest = line;
    while let Some((at, cell)) = next_cell(rest) {
        let (before, name) = rest.split_at(at);
        let (name, after) = name.split_at(CELL_NAME);
        spans.push(Span::styled(before.to_string(), ink));
        let style = Style::default().fg(cell_color(step, cell));
        spans.push(Span::styled(
            name.to_string(),
            style.add_modifier(Modifier::BOLD),
        ));
        rest = after;
    }
    spans.push(Span::styled(rest.to_string(), ink));
    Line::from(spans)
}

/// How long a cell's name is: "r4c5".
const CELL_NAME: usize = 4;

/// The first cell named in `text`: where its name starts, and its index.
fn next_cell(text: &str) -> Option<(usize, usize)> {
    text.as_bytes()
        .windows(CELL_NAME)
        .enumerate()
        .find_map(|(at, w)| {
            let nth = |b: u8| (b'1'..=b'9').contains(&b).then(|| usize::from(b - b'1'));
            match *w {
                [b'r', r, b'c', c] => Some((at, nth(r)? * 9 + nth(c)?)),
                _ => None,
            }
        })
}

/// The color `cell` has in `step`, drawn in full.
fn cell_color(step: &Step, cell: usize) -> Color {
    let marked = |role: Role| {
        let marks = &step.pattern.marks;
        marks.iter().any(|m| m.cell == cell && m.role == role)
    };
    match &step.effect {
        Effect::Eliminate(found) if found.iter().any(|&(c, _)| c == cell) => RED,
        Effect::Place { cell: at, .. } if *at == cell => GREEN,
        _ if marked(Role::Key) => ACCENT,
        _ if marked(Role::Other) => VIOLET,
        _ => INK,
    }
}

/// What the step does, by cell name, in lines `width` columns wide.
fn effect_lines(lines: &mut Vec<Line<'static>>, step: &Step, width: usize) {
    let ink = Style::default().fg(INK);
    match words::effect_text(step) {
        EffectText::Placed { cell, digit } => lines.push(Line::styled(
            format!("{cell} is {digit}"),
            Style::default().fg(GREEN).add_modifier(Modifier::BOLD),
        )),
        EffectText::NotDigit { digit, cells } => {
            lines.push(Line::styled(
                format!("Not {digit}:"),
                Style::default().fg(RED).add_modifier(Modifier::BOLD),
            ));
            para(lines, &cells.join(", "), width, ink);
        }
        EffectText::PerCell(texts) => {
            for text in texts {
                para(lines, &text, width, ink);
            }
        }
    }
}

/// What the focus board draws: a board narrowed to a step's pattern, your
/// own on Show me, or a worked example's in the tutor and the library.
pub(super) struct FocusView<'a> {
    pub values: &'a Board,
    pub cands: &'a [u16; CELLS],
    /// The cell you have selected, on your own board; none on an example. It
    /// gets a frame, not a fill: the fills are the step's.
    pub selected: Option<(usize, usize)>,
    /// Digit keys write notes: the cursor is amber.
    pub notes_mode: bool,
    pub step: &'a Step,
    /// 0 houses and cells, 1 adds marks, links and the placed digits it
    /// reasons from, 2 adds the effect.
    pub stage: u8,
}

/// One candidate to draw.
struct Chip {
    x: u16,
    y: u16,
    ch: char,
    style: Style,
}

/// The board with a step's pattern drawn on it: the houses it looks
/// along, the cells it is built on, candidate chips, the links between
/// them and what the step removes or places. Everything else is quiet.
pub(super) fn draw_focus_board(
    frame: &mut Frame,
    ox: u16,
    oy: u16,
    labels_y: u16,
    view: &FocusView,
) {
    let buf = frame.buffer_mut();
    let pattern = &view.step.pattern;
    let effect = &view.step.effect;
    let marks = if view.stage >= 1 {
        &pattern.marks[..]
    } else {
        &[]
    };
    let links = if view.stage >= 1 {
        &pattern.links[..]
    } else {
        &[]
    };

    let mut band = [false; CELLS];
    for &h in &pattern.houses {
        for &c in &HOUSES[h] {
            band[usize::from(c)] = true;
        }
    }
    let mut pat = [false; CELLS];
    for &c in &pattern.cells {
        pat[c] = true;
    }
    for m in &pattern.marks {
        pat[m.cell] = true;
    }
    if view.stage >= 1 {
        for &c in &pattern.placed {
            pat[c] = true;
        }
    }
    let mut touched = [false; CELLS];
    let mut removed = [0u16; CELLS];
    match effect {
        Effect::Place { cell, .. } => touched[*cell] = true,
        Effect::Eliminate(removals) => {
            for &(cell, mask) in removals {
                touched[cell] = true;
                removed[cell] |= mask;
            }
        }
    }
    let struck = view.stage >= 2;

    let mut chips: Vec<Chip> = Vec::new();
    // Candidate `d` of the cell whose interior starts at `(x, y)`.
    let mut chip = |x: u16, y: u16, d: u8, style: Style| {
        let (x, y) = slot(x, y, d);
        let ch = char::from(b'0' + d);
        chips.push(Chip { x, y, ch, style });
    };
    // Placed digits, fullwidth: two columns each.
    let mut digits: Vec<(u16, u16, &'static str, Style)> = Vec::with_capacity(CELLS);
    for r in 0..9 {
        for c in 0..9 {
            let i = r * 9 + c;
            let (x, y) = cell_screen(ox, oy, r, c);
            let bg = if struck && removed[i] != 0 {
                ERR_BG
            } else if pat[i] {
                PAT_BG
            } else if band[i] {
                BAND_BG
            } else {
                SURFACE
            };
            buf.set_style(Rect::new(x, y, CELL_W, CELL_H), Style::default().bg(bg));
            let v = view.values[i];
            if v != 0 {
                let on = pattern.digit == Some(v) || pat[i];
                let fg = if on { INK } else { DIM };
                digits.push((
                    x + CELL_W / 2,
                    y + CELL_H / 2,
                    WIDE_DIGITS[usize::from(v)],
                    Style::default().fg(fg).bg(bg).add_modifier(if on {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
                ));
                continue;
            }
            // Notes show all along the pattern's houses too, so you can
            // check what it says about the rest of them, and everywhere for
            // a step that reasons from the whole board.
            let shown = pat[i] || touched[i] || band[i] || pattern.all_notes;
            for d in 1..=9u8 {
                let bit = 1u16 << d;
                let wanted = match pattern.digit {
                    Some(only) => d == only,
                    None => shown,
                };
                if wanted && view.cands[i] & bit != 0 {
                    chip(x, y, d, Style::default().fg(NOTE).bg(bg));
                }
            }
            let bold = Modifier::BOLD;
            for m in marks.iter().filter(|m| m.cell == i) {
                let fill = match m.role {
                    Role::Key => ACCENT,
                    Role::Other => VIOLET,
                };
                chip(x, y, m.digit, badge(fill));
            }
            if struck {
                for d in 1..=9u8 {
                    if removed[i] & (1 << d) != 0 {
                        let style = Style::default().fg(RED).bg(ERR_BG);
                        chip(x, y, d, style.add_modifier(bold | Modifier::CROSSED_OUT));
                    }
                }
                if let Effect::Place { cell, digit } = effect
                    && *cell == i
                {
                    chip(x, y, *digit, badge(GREEN));
                }
            }
        }
    }
    draw_grid(buf, ox, oy, GRID_BOX, false);
    if let Some(cell) = view.selected {
        let hue = if view.notes_mode { PEN } else { LIT };
        draw_cell_frame(buf, ox, oy, cell, hue);
    }
    // The candidates go on after the links and the ring, on top of their
    // lines.
    draw_links(buf, ox, oy, links);
    draw_ring(buf, ox, oy, &pattern.ring);
    for chip in &chips {
        buf[(chip.x, chip.y)]
            .set_char(chip.ch)
            .set_style(chip.style);
    }
    // Placed digits go on last and whole, so a line through one looks
    // interrupted by it rather than splitting its two columns.
    for &(x, y, digit, style) in &digits {
        buf.set_string(x, y, digit, style);
    }
    // On your own board the numbers of the step's cells stand out, as its
    // reason names them: r4c7.
    let named: Vec<usize> = if view.selected.is_some() {
        (0..CELLS).filter(|&i| pat[i] || touched[i]).collect()
    } else {
        Vec::new()
    };
    draw_labels(buf, ox, oy, labels_y, &named, INK);
}

/// Each link from candidate to candidate, over whatever lies between:
/// along the first one's row, then up or down to the second. A strong
/// link is heavy and in the accent, a weak one dashed and violet.
fn draw_links(buf: &mut Buffer, ox: u16, oy: u16, links: &[Link]) {
    let at = |(cell, d): (usize, u8)| {
        let (x, y) = cell_screen(ox, oy, cell / 9, cell % 9);
        slot(x, y, d)
    };
    for link in links {
        let ((fx, fy), (tx, ty)) = (at(link.from), at(link.to));
        // Corners go down-right, up-right, down-left, up-left. There are
        // no dashed ones, so a weak link turns on a light corner.
        let (color, horizontal, vertical, corners) = match link.kind {
            LinkKind::Strong => (ACCENT, '━', '┃', ['┓', '┛', '┏', '┗']),
            LinkKind::Weak => (VIOLET, '╍', '╏', ['┐', '┘', '┌', '└']),
        };
        let mut line = |x: u16, y: u16, ch: char| {
            buf[(x, y)].set_char(ch).set_fg(color);
        };
        for x in fx.min(tx) + 1..fx.max(tx) {
            line(x, fy, horizontal);
        }
        if fx != tx && fy != ty {
            let corner = match (tx > fx, ty > fy) {
                (true, true) => corners[0],
                (true, false) => corners[1],
                (false, true) => corners[2],
                (false, false) => corners[3],
            };
            line(tx, fy, corner);
        }
        for y in fy.min(ty) + 1..fy.max(ty) {
            line(tx, y, vertical);
        }
    }
}

/// The way a ring's line leaves a point.
#[derive(Clone, Copy)]
enum Way {
    Left,
    Right,
    Up,
    Down,
}

/// The thin, rounded glyph joining two ways out of one point.
fn ring_glyph(a: Way, b: Way) -> char {
    use Way::{Down, Left, Right, Up};
    match (a, b) {
        (Down, Right) | (Right, Down) => '╭',
        (Down, Left) | (Left, Down) => '╮',
        (Up, Right) | (Right, Up) => '╰',
        (Up, Left) | (Left, Up) => '╯',
        (Left | Right, Left | Right) => '─',
        (Up | Down, Up | Down) => '│',
    }
}

/// A loop's cells joined in order, the last back to the first, centre to
/// centre in a thin INK line that is neither link's. Cells in a row or a
/// column join straight. Two cells of a box that share neither join down
/// (or up) to the grid line beside the first, across, and on into the
/// second: each cell has one step along its row and one down its column
/// or box, so its two lines leave it two different ways, and its centre
/// gets the corner or straight they make.
fn draw_ring(buf: &mut Buffer, ox: u16, oy: u16, ring: &[usize]) {
    let centre = |c: usize| {
        let (x, y) = cell_screen(ox, oy, c / 9, c % 9);
        slot(x, y, 5)
    };
    let mut line = |x: u16, y: u16, ch: char| {
        buf[(x, y)].set_char(ch).set_fg(INK);
    };
    let across = |from: u16, to: u16| if to > from { Way::Right } else { Way::Left };
    let upright = |from: u16, to: u16| if to > from { Way::Down } else { Way::Up };
    let between = |a: u16, b: u16| a.min(b) + 1..a.max(b);
    let mut ways: Vec<Vec<Way>> = vec![Vec::new(); ring.len()];
    for k in 0..ring.len() {
        let next = (k + 1) % ring.len();
        let ((ax, ay), (bx, by)) = (centre(ring[k]), centre(ring[next]));
        if ay == by {
            between(ax, bx).for_each(|x| line(x, ay, '─'));
            ways[k].push(across(ax, bx));
            ways[next].push(across(bx, ax));
            continue;
        }
        if ax == bx {
            between(ay, by).for_each(|y| line(ax, y, '│'));
        } else {
            let (_, top) = cell_screen(ox, oy, ring[k] / 9, ring[k] % 9);
            let gy = if by > ay { top + CELL_H } else { top - 1 };
            between(ay, gy).for_each(|y| line(ax, y, '│'));
            line(ax, gy, ring_glyph(upright(gy, ay), across(ax, bx)));
            between(ax, bx).for_each(|x| line(x, gy, '─'));
            line(bx, gy, ring_glyph(across(bx, ax), upright(gy, by)));
            between(gy, by).for_each(|y| line(bx, y, '│'));
        }
        ways[k].push(upright(ay, by));
        ways[next].push(upright(by, ay));
    }
    for (k, &c) in ring.iter().enumerate() {
        if let [a, b] = ways[k][..] {
            let (x, y) = centre(c);
            line(x, y, ring_glyph(a, b));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::logic::rc;
    use crate::ui::PAD_TITLE_H;

    #[test]
    fn tutor_text_wraps_at_21_columns() {
        assert_eq!(MIN_TEXT_W, 21);
        let text = "Going by placed digits — your notes aren't filled in yet.";
        let lines = wrap(text, MIN_TEXT_W);
        assert!(lines.iter().all(|l| l.chars().count() <= 21), "{lines:?}");
        assert_eq!(lines.join(" "), text, "breaks only at spaces");
        assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(wrap("a bcdefg", 4), ["a", "bcde", "fg"]);
        assert!(wrap("  ", 21).is_empty());
    }

    use crate::logic::Technique;
    use crate::tutor::lessons;

    /// No word of a lesson is longer than the narrowest pane's line, so
    /// none is split mid-word, and every role's chip and name fit side by
    /// side. A
    /// lesson has as many steps as it needs: they scroll, so nothing caps
    /// how many or how long.
    #[test]
    fn lesson_text_fits_the_pane() {
        for &t in Technique::ALL {
            let lesson = lessons::lesson(t);
            for step in lesson.steps() {
                let long = step
                    .split_whitespace()
                    .find(|w| w.chars().count() > MIN_TEXT_W);
                assert_eq!(long, None, "{t:?}: {step}");
            }
            for role in [lesson.roles.0, lesson.roles.1] {
                // A chip, a space and the role's name.
                assert!(3 + 1 + role.chars().count() <= MIN_TEXT_W, "{t:?}: {role}");
            }
        }
    }

    /// `t`'s steps, numbered as the pane numbers them.
    fn numbered(t: Technique) -> Vec<String> {
        lesson(t)
            .steps()
            .iter()
            .enumerate()
            .map(|(k, s)| format!("{} {s}", k + 1))
            .collect()
    }

    /// `text` with every run of spaces made one.
    fn words_of(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The rows inside the lesson pane's frame, top to bottom, drawn
    /// `w` x `h`.
    fn lesson_rows(app: &App, w: u16, h: u16) -> Vec<String> {
        let (_, oy) = board_origin(Rect::new(0, 0, w, h));
        let rows = panel_rows(&draw(app, w, h).0, w);
        rows[usize::from(oy) + 1..usize::from(oy + BOARD_H) - 1].to_vec()
    }

    /// The entries of `t`'s legend for what is on the example at `stage`,
    /// and no others, are in `pane`: a chip's digits, then its name beside
    /// the chip or on the line below it.
    fn legend_shown(pane: &str, t: Technique, stage: u8) {
        let step = &example(t).unwrap().step;
        for entry in words::legend(&lesson(t), step) {
            let settles = matches!(entry.kind, LegendKind::Placed | LegendKind::Removed);
            let beside = format!("{}  {}", spaced(entry.digits), entry.label);
            let below = format!("{} {}", spaced(entry.digits), entry.label);
            assert_eq!(
                pane.contains(&beside) || pane.contains(&below),
                stage >= if settles { 2 } else { 1 },
                "{t:?} at {stage}: {beside:?} in {pane}"
            );
        }
    }

    /// The tutor's keys beside its example, and the scroll keys exactly
    /// when the steps scroll. A wide enough pane lines what the keys do up
    /// in a column, so the spaces after a key vary.
    fn explain_keys_shown(rows: &[String], t: Technique, scrolls: bool) {
        let shown = |want: &str| rows.iter().any(|r| words_of(r) == want);
        for want in [
            "← → step",
            "Enter try it myself",
            "t show me in my game",
            "Esc back to solving",
        ] {
            assert!(shown(want), "{t:?}: {want} in {rows:#?}");
        }
        let scroll = shown("PgUp PgDn scroll");
        assert_eq!(scroll, scrolls, "{t:?}: {rows:#?}");
    }

    /// Explain each stage of `t` at `w` x `h` and read its steps from the
    /// top to the end a row at a time. Nothing is cut short, the legend and
    /// the keys never leave the pane, an edge says when there is more
    /// beyond it, the stage's whole text can be read, and every step fits
    /// the window whole.
    fn scrolls_and_never_cuts(t: Technique, w: u16, h: u16) {
        for stage in 0..EXAMPLE_STAGES {
            stage_never_cuts(t, stage, w, h);
        }
    }

    fn stage_never_cuts(t: Technique, stage: u8, w: u16, h: u16) {
        let mut app = app_explaining(t, stage);
        app.set_width(w);
        let width = text_w(lesson_pane_w(w));
        let steps = &numbered(t)[lesson(t).stage_steps(stage)];
        let rows = lesson_rows(&app, w, h);
        // The window runs from under the top edge to the bottom edge,
        // which says "↓ more" when there is more below.
        let Some(bottom) = rows.iter().position(|r| r == "↓ more") else {
            // Short enough to show whole.
            let pane = words_of(&rows.join(" "));
            for step in steps {
                assert!(pane.contains(&words_of(step)), "{t:?}: {step} in {pane}");
            }
            assert!(!rows.iter().any(|r| r == "↑ more"), "{t:?}: {rows:#?}");
            legend_shown(&pane, t, stage);
            explain_keys_shown(&rows, t, false);
            app.apply(Action::ScrollLesson(Scroll::Rows(1)));
            assert_eq!(app.lesson_scroll, 0, "{t:?} has nothing to scroll");
            return;
        };
        let window = 1..bottom;
        // Each window row as read at each scroll position, by its place in
        // the whole text.
        let mut read: Vec<Option<String>> = Vec::new();
        loop {
            let rows = lesson_rows(&app, w, h);
            let at = app.lesson_scroll;
            let pane = rows.join(" ");
            assert!(!pane.contains('…'), "{t:?} at {at} is cut: {rows:#?}");
            legend_shown(&pane, t, stage);
            explain_keys_shown(&rows, t, true);
            assert_eq!(rows[0] == "↑ more", at > 0, "{t:?} at {at}: {rows:#?}");
            for (k, row) in rows[window.clone()].iter().enumerate() {
                if read.len() <= at + k {
                    read.resize(at + k + 1, None);
                }
                let place = &mut read[at + k];
                assert!(
                    place.as_ref().is_none_or(|r| r == row),
                    "{t:?}: row {} read {place:?}, then {row:?}",
                    at + k
                );
                *place = Some(row.clone());
            }
            app.apply(Action::ScrollLesson(Scroll::Rows(1)));
            let end = app.lesson_scroll == at;
            assert_eq!(rows[bottom] == "↓ more", !end, "{t:?} at {at}: {rows:#?}");
            if end {
                break;
            }
            assert_eq!(app.lesson_scroll, at + 1, "{t:?}: a row at a time");
        }
        let read: Vec<String> = read.into_iter().map(|r| r.expect("no gaps")).collect();
        assert_eq!(
            words_of(&read.join(" ")),
            words_of(&steps.join(" ")),
            "{t:?}: the whole text, by scrolling"
        );
        let in_window = |app: &App, line: &str| {
            lesson_rows(app, w, h)[window.clone()].contains(&line.to_string())
        };
        for step in steps {
            assert!(wrap(step, width).len() <= window.len(), "{t:?}: {step}");
        }
        let last = wrap(steps.last().unwrap(), width).pop().unwrap();
        assert!(in_window(&app, &last), "{t:?}: the last step at the end");
        app.apply(Action::ScrollLesson(Scroll::Top));
        assert_eq!(
            lesson_rows(&app, w, h)[1],
            wrap(&steps[0], width)[0],
            "{t:?}"
        );
    }

    use crate::app::{App, BoardAction, Scroll};
    use crate::deal::Difficulty;
    use crate::game::Game;
    use crate::logic::{Grid, Link, Mark, Pattern};
    use crate::store::Store;
    use crate::sudoku::{
        candidates_mask, dig, full_solution, idx, parse_board, solve_one, test_board,
    };
    use crate::ui::tests::{W, app_with_game, cell_hits, draw, screen, text};
    use crate::ui::{
        BG, MIN_H, MIN_W, PANE_MAX_W, board_origin, hit_at, lesson_pane, lesson_pane_w, origin_of,
        tutor_panel,
    };
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    const XY_WING: &str =
        "800000046007000020920004005000010800035740000080090004000000060600500000200006013";

    fn app_showing(game: Game, step: Step, mode: NoteMode) -> App {
        let mut app = App::new(Store::none());
        app.start_game(game);
        app.tutor = Some(Tutor {
            mode,
            advice: Advice::Step(step),
            stage: TutorStage::ShowMe,
        });
        app
    }

    /// An XY-Wing step on a game whose notes are the solver's candidates.
    fn xy_wing_app() -> (App, Step) {
        let puzzle = parse_board(XY_WING).unwrap();
        let mut grid = Grid::new(&puzzle);
        let step = loop {
            if let Some(step) = grid.find(Technique::XYWing) {
                break step;
            }
            let next = grid.next_step().expect("the puzzle has an XY-Wing");
            grid.apply(&next);
        };
        let mut game = Game::new(Difficulty::Hard, puzzle, puzzle);
        game.values = *grid.values();
        game.notes = *grid.cands();
        (app_showing(game, step.clone(), NoteMode::Full), step)
    }

    /// Where candidate `digit` of `cell` sits on your board, on a `W` x
    /// 50 screen.
    fn slot_at(cell: usize, digit: u8) -> (u16, u16) {
        let (ox, oy) = board_origin(Rect::new(0, 0, W, 50));
        let (x, y) = cell_screen(ox, oy, cell / 9, cell % 9);
        slot(x, y, digit)
    }

    /// Top-left of a worked example's board on a `W` x 50 screen: it and
    /// the lesson beside it are centred together.
    fn example_origin() -> (u16, u16) {
        origin_of(lesson_pane(Rect::new(0, 0, W, 50)))
    }

    /// Where candidate `digit` of `cell` sits on a worked example's board,
    /// on a `W` x 50 screen.
    fn example_slot_at(cell: usize, digit: u8) -> (u16, u16) {
        let (ox, oy) = example_origin();
        let (x, y) = cell_screen(ox, oy, cell / 9, cell % 9);
        slot(x, y, digit)
    }

    #[test]
    fn show_me_narrows_a_single_digit_pattern() {
        let (puzzle, solution) = test_board();
        let game = Game::new(Difficulty::Easy, puzzle, solution);
        let step = Grid::new(&puzzle)
            .find(Technique::HiddenSingle)
            .expect("the board has a hidden single");
        let Effect::Place { cell, digit } = step.effect else {
            panic!("expected a placement")
        };
        assert_eq!(step.pattern.digit, Some(digit));
        let app = app_showing(game, step, NoteMode::PairMarks);
        let buf = screen(&app, W, 50);
        let (ox, oy) = board_origin(Rect::new(0, 0, W, 50));
        let mut seen = 0;
        for r in 0..9 {
            for c in 0..9 {
                let (x, y) = cell_screen(ox, oy, r, c);
                for dy in 0..CELL_H {
                    for dx in 0..CELL_W {
                        let ch = buf[(x + dx, y + dy)].symbol().chars().next().unwrap();
                        if ch.is_ascii_digit() {
                            assert_eq!(ch, char::from(b'0' + digit), "r{}c{}", r + 1, c + 1);
                            seen += 1;
                        }
                    }
                }
            }
        }
        assert!(seen > 1, "the digit's candidates stay");
        let (sx, sy) = slot_at(cell, digit);
        assert_eq!(buf[(sx, sy)].bg, GREEN);
    }

    #[test]
    fn show_me_draws_links_between_pattern_candidates() {
        let (app, step) = xy_wing_app();
        let buf = screen(&app, W, 50);
        let mut found = false;
        for link in &step.pattern.links {
            let (a, b) = (
                slot_at(link.from.0, link.from.1),
                slot_at(link.to.0, link.to.1),
            );
            for y in a.1.min(b.1)..=a.1.max(b.1) {
                for x in a.0.min(b.0)..=a.0.max(b.0) {
                    let cell = &buf[(x, y)];
                    if (x, y) != a && (x, y) != b && "╍╏".contains(cell.symbol()) {
                        assert_eq!(cell.fg, VIOLET);
                        found = true;
                    }
                }
            }
        }
        assert!(found, "no weak link line between the pattern's candidates");
        let Effect::Eliminate(_) = &step.effect else {
            panic!("an XY-Wing eliminates")
        };
        for m in step.pattern.marks.iter().filter(|m| m.role == Role::Key) {
            let (x, y) = slot_at(m.cell, m.digit);
            assert_eq!(buf[(x, y)].bg, ACCENT);
        }
    }

    #[test]
    fn removed_candidates_are_red_and_struck() {
        let (app, step) = xy_wing_app();
        let buf = screen(&app, W, 50);
        let Effect::Eliminate(removals) = &step.effect else {
            panic!("an XY-Wing eliminates")
        };
        let &(cell, mask) = removals.first().unwrap();
        let (x, y) = slot_at(cell, mask.trailing_zeros() as u8);
        let drawn = &buf[(x, y)];
        assert_eq!(drawn.fg, RED);
        assert_eq!(drawn.bg, ERR_BG);
        assert!(drawn.modifier.contains(Modifier::CROSSED_OUT));
    }

    #[test]
    fn show_me_lights_the_numbers_of_the_steps_cells() {
        let (mut app, step) = xy_wing_app();
        let (ox, oy) = board_origin(Rect::new(0, 0, W, 50));
        // The rows and columns whose numbers beside the board are lit.
        let lit = |app: &App, hue: Color| {
            let buf = screen(app, W, 50);
            let on = |cell: &ratatui::buffer::Cell| cell.fg == hue;
            let rows: Vec<usize> = (0..9)
                .filter(|&k| on(&buf[(ox - 1, cell_screen(ox, oy, k, k).1 + CELL_H / 2)]))
                .collect();
            let cols: Vec<usize> = (0..9)
                .filter(|&k| {
                    let x = cell_screen(ox, oy, k, k).0 + CELL_W / 2;
                    [oy - 1, oy].into_iter().any(|y| {
                        let cell = &buf[(x, y)];
                        on(cell) && cell.symbol() == (k + 1).to_string()
                    })
                })
                .collect();
            (rows, cols)
        };
        let (r, c) = app.game.as_ref().unwrap().selected;
        assert_eq!(
            app.tutor.as_ref().map(|t| t.stage),
            Some(TutorStage::ShowMe)
        );
        let Effect::Eliminate(removals) = &step.effect else {
            panic!("an XY-Wing eliminates")
        };
        let mut cells: Vec<usize> = step.pattern.cells.clone();
        cells.extend(removals.iter().map(|&(cell, _)| cell));
        let of = |part: fn(usize) -> usize| {
            (0..9)
                .filter(|&k| cells.iter().any(|&i| part(i) == k))
                .collect::<Vec<_>>()
        };
        assert_eq!(lit(&app, INK), (of(|i| i / 9), of(|i| i % 9)), "Show me");
        app.tutor = None;
        assert_eq!(lit(&app, LIT), (vec![r], vec![c]), "the board");
    }

    #[test]
    fn show_me_frames_the_selected_cell_and_leaves_its_fill_to_the_step() {
        let (mut app, step) = xy_wing_app();
        let (ox, oy) = board_origin(Rect::new(0, 0, W, 50));
        let at = |i: usize| cell_screen(ox, oy, i / 9, i % 9);
        // The line above a cell: no link of this step runs along it.
        let framed = |app: &App, i: usize, hue: Color| {
            let (x, y) = at(i);
            screen(app, W, 50)[(x, y - 1)].fg == hue
        };
        let Effect::Eliminate(removals) = &step.effect else {
            panic!("an XY-Wing eliminates")
        };
        let (cell, mask) = removals[0];
        assert!(!framed(&app, cell, LIT));
        app.apply(Action::Board(BoardAction::Select(cell / 9, cell % 9)));
        assert_eq!(
            app.tutor.as_ref().map(|t| t.stage),
            Some(TutorStage::ShowMe)
        );
        assert!(framed(&app, cell, LIT), "the cursor is a frame");
        let buf = screen(&app, W, 50);
        let (x, y) = at(cell);
        assert_eq!(buf[(x, y)].bg, ERR_BG, "and the fill the step's");
        let gone = &buf[slot(x, y, mask.trailing_zeros() as u8)];
        assert_eq!((gone.fg, gone.bg), (RED, ERR_BG), "still struck");
        app.apply(Action::Board(BoardAction::ToggleNotes));
        assert!(framed(&app, cell, PEN), "amber in notes mode");

        // A worked example isn't your game: nothing on it is selected.
        let buf = screen(&app_explaining(Technique::XYWing, 2), W, 50);
        assert!(buf.content.iter().all(|c| c.fg != LIT));
    }

    #[test]
    fn show_me_names_cells_in_the_colors_they_have_on_the_board() {
        let (_, step) = xy_wing_app();
        let Effect::Eliminate(removals) = &step.effect else {
            panic!("an XY-Wing eliminates")
        };
        let gone = removals[0].0;
        let key = step.pattern.marks.iter().find(|m| m.role == Role::Key);
        let key = key.unwrap().cell;
        let other = (0..CELLS).find(|i| cell_color(&step, *i) == INK).unwrap();
        let text = format!("{}'s and {}, not r2c45x {}.", rc(key), rc(gone), rc(other));
        let line = cells_in_color(&text, &step);
        let joined: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(joined, text, "nothing lost");
        let hue = |name: String| {
            let span = line.spans.iter().find(|s| s.content == name).unwrap();
            span.style.fg.unwrap()
        };
        assert_eq!(hue(rc(key)), ACCENT);
        assert_eq!(hue(rc(gone)), RED);
        assert_eq!(hue(rc(other)), INK);
        // Every reason the examples give is kept whole.
        for &t in Technique::ALL {
            let step = &example(t).unwrap().step;
            let line = cells_in_color(&step.why, step);
            let joined: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
            assert_eq!(joined, step.why, "{t:?}");
        }
    }

    #[test]
    fn try_it_names_the_strategy_beside_your_own_board() {
        let mut app = app_explaining(Technique::XWing, 1);
        app.apply(Action::TutorTryIt);
        let (lines, hits) = draw(&app, MIN_W, MIN_H);
        let screen = text(&lines);
        for want in ["Try it yourself", "X-WING", "show me", "explain it again"] {
            assert!(screen.contains(want), "{want} in {screen}");
        }
        assert!(!screen.contains("EXAMPLE"), "{screen}");
        assert_eq!(cell_hits(&hits), 81, "your board is in play");
        for want in [Action::Tutor, Action::TutorExplain, Action::CloseTutor] {
            assert!(hits.iter().any(|h| h.action == Some(want)), "{want:?}");
        }
    }

    #[test]
    fn show_me_fits_the_minimum_terminal() {
        let (app, _) = xy_wing_app();
        let (lines, hits) = draw(&app, MIN_W, MIN_H);
        assert!(text(&lines).contains("back to solving"));
        assert_eq!(cell_hits(&hits), 81, "every cell stays clickable");
    }

    /// The tutor pane's inside rows, as drawn `W` columns wide.
    fn pane_rows(lines: &[String]) -> Vec<String> {
        let panel = tutor_panel(Rect::new(0, 0, W, 50));
        let x = usize::from(panel.x);
        let top = usize::from(panel.y + PANEL_TOP_H);
        let h = usize::from(BOARD_H - PANEL_TOP_H);
        lines[top + 1..top + h - 1]
            .iter()
            .map(|l| {
                l.chars()
                    .skip(x + 1)
                    .take(usize::from(panel.width - 2))
                    .collect()
            })
            .collect()
    }

    /// The pane's words, with its wrapped lines joined back up.
    fn pane_text(lines: &[String]) -> String {
        pane_rows(lines)
            .iter()
            .map(|r| r.trim())
            .filter(|r| !r.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn names_a_cell(text: &str) -> bool {
        text.as_bytes()
            .windows(4)
            .any(|w| w[0] == b'r' && w[1].is_ascii_digit() && w[2] == b'c' && w[3].is_ascii_digit())
    }

    #[test]
    fn try_first_pane_names_nothing() {
        let mut app = app_with_game();
        app.apply(Action::Tutor);
        let (lines, hits) = draw(&app, W, 50);
        let pane = pane_text(&lines);
        assert!(pane.contains("Try first."), "{pane}");
        assert!(!pane.contains("Look for") && !names_a_cell(&pane), "{pane}");
        assert!(
            !pane.contains("Going by placed digits"),
            "said already: {pane}"
        );
        for want in [Action::Tutor, Action::CloseTutor] {
            assert!(hits.iter().any(|h| h.action == Some(want)), "{want:?}");
        }
        // Your board, not the step on it.
        let (screen, _) = draw(&app, W, 50);
        assert!(!text(&screen).contains("EXAMPLE"));
    }

    #[test]
    fn try_first_pane_names_the_few_cells_without_notes() {
        let mut app = app_with_game();
        let g = app.game.as_mut().unwrap();
        let empty: Vec<usize> = (0..CELLS).filter(|&i| g.values[i] == 0).collect();
        for &i in &empty {
            g.notes[i] = crate::sudoku::candidates_mask(&g.values, i);
        }
        let (a, b) = (empty[10], empty[20]);
        g.notes[a] = 0;
        g.notes[b] = 0;
        g.notes_mode = true;
        app.apply(Action::Tutor);
        let pane = pane_text(&draw(&app, W, 50).0);
        let want = format!("{} and {} have no notes yet.", rc(a), rc(b));
        assert!(pane.contains(&want), "{pane}");

        // Noting one leaves the other; noting both leaves nothing to try.
        let note = |app: &mut App, i: usize| {
            let d = app.game.as_ref().unwrap().solution[i];
            app.apply(Action::Board(BoardAction::Select(i / 9, i % 9)));
            app.apply(Action::Board(BoardAction::Digit(d)));
        };
        note(&mut app, a);
        let pane = pane_text(&draw(&app, W, 50).0);
        assert!(pane.contains(&format!("{} has no notes", rc(b))), "{pane}");
        assert!(!pane.contains(&rc(a)), "{pane}");
        note(&mut app, b);
        assert_eq!(app.tutor, None);
    }

    #[test]
    fn nudge_pane_names_only_the_strategy() {
        let mut app = app_with_game();
        app.apply(Action::Tutor);
        app.apply(Action::Tutor); // past "try first"
        let (lines, hits) = draw(&app, W, 50);
        let pane = pane_text(&lines);
        assert!(pane.contains("Look for"), "{pane}");
        assert!(
            pane.contains("HIDDEN SINGLE") || pane.contains("NAKED SINGLE"),
            "{pane}"
        );
        assert!(!names_a_cell(&pane), "{pane}");
        // The number pad stays where it is without the tutor.
        let (_, oy) = board_origin(Rect::new(0, 0, W, 50));
        let pad = hits
            .iter()
            .find(|h| h.action == Some(Action::Board(BoardAction::Digit(1))))
            .unwrap();
        assert_eq!(pad.rect.y, oy + PAD_TITLE_H);
        let (_, without) = draw(&app_with_game(), W, 50);
        assert!(
            without
                .iter()
                .any(|h| h.rect == pad.rect && h.action == pad.action)
        );
        // Its keys are clickable too.
        for want in [Action::Tutor, Action::CloseTutor] {
            assert!(hits.iter().any(|h| h.action == Some(want)), "{want:?}");
        }
    }

    #[test]
    fn pair_mark_mode_says_so() {
        let mut app = app_with_game();
        app.apply(Action::Tutor);
        app.apply(Action::Tutor); // past "try first"
        let pane = pane_text(&draw(&app, W, 50).0);
        assert!(
            pane.contains("Going by placed digits — your notes aren't filled in yet."),
            "{pane}"
        );

        let mut app = app_with_game();
        let game = app.game.as_mut().unwrap();
        for i in 0..CELLS {
            if game.values[i] == 0 {
                game.notes[i] = candidates_mask(&game.values, i);
            }
        }
        app.apply(Action::Tutor);
        let pane = pane_text(&draw(&app, W, 50).0);
        assert!(!pane.contains("Going by placed"), "full notes: {pane}");
    }

    #[test]
    fn wrong_digit_advice_names_the_cell() {
        let mut app = app_with_game();
        app.apply(Action::Board(BoardAction::Digit(9))); // (0,2) wants a 4
        app.apply(Action::Tutor);
        let pane = pane_text(&draw(&app, W, 50).0);
        assert!(pane.contains("r1c3 is wrong: clear it first."), "{pane}");
    }

    #[test]
    fn show_me_names_the_cell_and_the_digit() {
        let mut app = app_with_game();
        for _ in 0..4 {
            app.apply(Action::Tutor); // try first, nudge, explain, show me
        }
        let tutor = app.tutor.clone().unwrap();
        let Advice::Step(step) = &tutor.advice else {
            panic!("expected a step")
        };
        let Effect::Place { cell, digit } = step.effect else {
            panic!("expected a placement")
        };
        let (lines, hits) = draw(&app, W, 50);
        let pane = pane_text(&lines);
        let want = format!("{} is {digit}", rc(cell));
        assert!(pane.contains(&want), "{pane}");
        assert!(pane.contains("do it for me"), "{pane}");
        assert!(hits.iter().any(|h| h.action == Some(Action::TutorApply)));
        assert_eq!(tutor.stage, TutorStage::ShowMe);
        assert!(
            text(&lines).contains(&format!(" {} ", heading(step.technique))),
            "the pane is titled with the strategy"
        );
    }

    #[test]
    fn a_paused_tutor_shows_only_its_frame() {
        for presses in [1, 3] {
            let mut app = app_with_game();
            for _ in 0..presses {
                app.apply(Action::Tutor);
            }
            let Some(Advice::Step(step)) = app.tutor.as_ref().map(|t| t.advice.clone()) else {
                panic!("expected a step")
            };
            app.pause();
            let (lines, _) = draw(&app, W, 50);
            let rows = pane_rows(&lines);
            assert!(rows.iter().all(|r| r.trim().is_empty()), "{rows:?}");
            let screen = text(&lines);
            assert!(screen.contains("╭ Tutor ─"), "{presses}: a plain frame");
            assert!(!screen.contains(&heading(step.technique)), "{presses}");
            // Explaining, the frame and the board keep the places the
            // lesson and its example had, so nothing jumps about.
            let area = Rect::new(0, 0, W, 50);
            let explaining = presses == 3;
            let (ox, oy) = if explaining {
                example_origin()
            } else {
                board_origin(area)
            };
            let (x, y) = cell_screen(ox, oy, 0, 0);
            let row: String = lines[usize::from(y + 1)]
                .chars()
                .skip(usize::from(x))
                .take(usize::from(CELL_W))
                .collect();
            let hidden = " ".repeat(usize::from(CELL_W));
            assert_eq!(row, hidden, "{presses}: the board is hidden too");
            let pane = if explaining {
                lesson_pane(area)
            } else {
                let panel = tutor_panel(area);
                let y = panel.y + PANEL_TOP_H;
                Rect::new(panel.x, y, panel.width, panel.bottom() - y)
            };
            let corner = lines[usize::from(pane.y)].chars().nth(usize::from(pane.x));
            assert_eq!(corner, Some('╭'), "{presses}: the frame at {pane:?}");
            let right = lines[usize::from(pane.y)]
                .chars()
                .nth(usize::from(pane.right() - 1));
            assert_eq!(right, Some('╮'), "{presses}: the frame at {pane:?}");
        }
    }

    #[test]
    fn show_me_lists_what_goes() {
        let shown = |digit: Option<u8>, removals: Vec<(usize, u16)>| {
            let mut app = app_with_game();
            app.tutor = Some(Tutor {
                mode: NoteMode::Full,
                advice: Advice::Step(Step {
                    technique: Technique::Pointing,
                    effect: Effect::Eliminate(removals),
                    pattern: Pattern {
                        digit,
                        ..Default::default()
                    },
                    why: "Because.".to_string(),
                }),
                stage: TutorStage::ShowMe,
            });
            pane_text(&draw(&app, W, 50).0)
        };
        let pane = shown(Some(4), vec![(2, 1 << 4), (3, 1 << 4)]);
        assert!(pane.contains("Because. Not 4: r1c3, r1c4"), "{pane}");
        let pane = shown(None, vec![(2, 0b110), (3, 1 << 9)]);
        assert!(pane.contains("r1c3: not 1 and 2 r1c4: not 9"), "{pane}");
    }

    #[test]
    fn one_digit_out_of_every_cell_reads_as_not_d() {
        let shown = |step: Step| {
            let mut app = app_with_game();
            app.tutor = Some(Tutor {
                mode: NoteMode::Full,
                advice: Advice::Step(step),
                stage: TutorStage::ShowMe,
            });
            pane_text(&draw(&app, W, 50).0)
        };
        // A pattern on several digits can still take out just one.
        let pane = shown(Step {
            technique: Technique::NakedPair,
            effect: Effect::Eliminate(vec![(2, 1 << 7), (3, 1 << 7)]),
            pattern: Pattern::default(),
            why: "Because.".to_string(),
        });
        assert!(pane.contains("Not 7: r1c3, r1c4"), "{pane}");
        // A real XY-Wing, whose pattern names no digit.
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
        assert_eq!(step.pattern.digit, None);
        let Effect::Eliminate(removals) = &step.effect else {
            panic!("an XY-Wing eliminates")
        };
        let z = removals[0].1.trailing_zeros();
        let pane = shown(step);
        assert!(pane.contains(&format!("Not {z}:")), "{pane}");
        assert!(!pane.contains(": not"), "{pane}");
    }

    /// The rows of text in the lesson's pane, on a screen `w` wide.
    fn panel_rows(lines: &[String], w: u16) -> Vec<String> {
        rows_in(lines, lesson_pane(Rect::new(0, 0, w, 50)))
    }

    /// The rows of text in a side panel at `pane`.
    fn rows_in(lines: &[String], pane: Rect) -> Vec<String> {
        let x = usize::from(pane.x + 2);
        lines
            .iter()
            .map(|l| {
                l.chars()
                    .skip(x)
                    .take(text_w(pane.width))
                    .collect::<String>()
            })
            .map(|l| l.trim().to_string())
            .collect()
    }

    /// The lines saying what `step` removes or places, as text.
    fn effect_text(step: &Step) -> Vec<String> {
        let mut lines = Vec::new();
        effect_lines(&mut lines, step, MIN_TEXT_W);
        line_texts(&lines)
    }

    /// `lines` as text.
    fn line_texts(lines: &[Line]) -> Vec<String> {
        lines
            .iter()
            .map(|l| l.spans.iter().map(|s| s.content.as_ref()).collect())
            .collect()
    }

    /// The rows inside the Show me pane's frame, top to bottom, drawn at
    /// the minimum size with the text scrolled `at` rows.
    fn show_me_rows(app: &mut App, at: usize) -> Vec<String> {
        app.lesson_scroll = at;
        let (_, oy) = board_origin(Rect::new(0, 0, MIN_W, MIN_H));
        let top = usize::from(oy + PANEL_TOP_H) + 1;
        let pane = tutor_panel(Rect::new(0, 0, MIN_W, MIN_H));
        rows_in(&draw(app, MIN_W, MIN_H).0, pane)[top..top + SHOW_ME_ROWS].to_vec()
    }

    /// Draw `step` in show me at the minimum size and read it from the
    /// top of its scroll to the end: nothing is cut with "…", the keys
    /// stay in view, and what the step removes or places can all be read.
    /// When the text doesn't scroll, that is all on screen at once.
    fn shows_the_effect(game: Game, step: &Step, mode: NoteMode) {
        let mut app = app_showing(game, step.clone(), mode);
        let tutor = app.tutor.as_ref().unwrap();
        let view = show_me_view(tutor, MIN_TEXT_W).expect("a step on show me");
        let t = step.technique;
        let mut read = Vec::new();
        for at in 0..=view.scroll_max() {
            let rows = show_me_rows(&mut app, at);
            assert!(
                !rows.iter().any(|r| r.contains('…')),
                "{t:?} in {mode:?} at {at} is cut: {rows:#?}"
            );
            assert!(rows.iter().any(|r| r == "Esc  back to solving"), "{t:?}");
            read.truncate(at);
            read.extend_from_slice(&rows[1..=view.window]);
        }
        let effect = effect_text(step);
        assert!(
            read.windows(effect.len()).any(|w| w == effect.as_slice()),
            "{t:?} in {mode:?}: {effect:?} not all shown in {read:#?}"
        );
    }

    #[test]
    fn show_me_always_says_what_the_step_does() {
        let game = |values: Board, solution: Board, notes: [u16; CELLS]| {
            let mut game = Game::new(Difficulty::Zen, values, solution);
            game.notes = notes;
            game
        };
        // Every worked example, in both note modes.
        for &t in Technique::ALL {
            let ex = example(t).unwrap();
            let solution = solve_one(&ex.values).unwrap();
            shows_the_effect(
                game(ex.values, solution, ex.cands),
                &ex.step,
                NoteMode::Full,
            );
            shows_the_effect(
                game(ex.values, solution, [0; CELLS]),
                &ex.step,
                NoteMode::PairMarks,
            );
        }
        // Dealt puzzles, solved with notes and without.
        let mut rng = StdRng::seed_from_u64(7);
        for _ in 0..8 {
            let solution = full_solution(&mut rng);
            let puzzle = dig(&solution, CELLS, &mut rng);
            let mut grid = Grid::new(&puzzle);
            while let Some(step) = grid.next_step() {
                let values = *grid.values();
                if step.technique > Technique::HiddenSingle {
                    shows_the_effect(game(values, solution, *grid.cands()), &step, NoteMode::Full);
                }
                if let Some(fresh) = Grid::new(&values).next_step()
                    && fresh.technique > Technique::HiddenSingle
                {
                    shows_the_effect(
                        game(values, solution, [0; CELLS]),
                        &fresh,
                        NoteMode::PairMarks,
                    );
                }
                grid.apply(&step);
            }
        }
    }

    /// The 82nd puzzle dealt from seed 7, just before the first step that
    /// removes from 20 cells or more: its board, its solution, the
    /// solver's candidates there, and the step.
    fn long_step() -> (Board, Board, [u16; CELLS], Step) {
        let mut rng = StdRng::seed_from_u64(7);
        for _ in 0..81 {
            let solution = full_solution(&mut rng);
            let _ = dig(&solution, CELLS, &mut rng);
        }
        let solution = full_solution(&mut rng);
        let puzzle = dig(&solution, CELLS, &mut rng);
        let mut grid = Grid::new(&puzzle);
        while let Some(step) = grid.next_step() {
            if let Effect::Eliminate(removals) = &step.effect
                && removals.len() >= 20
            {
                assert_eq!((step.technique, removals.len()), (Technique::Medusa, 34));
                return (*grid.values(), solution, *grid.cands(), step);
            }
            grid.apply(&step);
        }
        panic!("no step removes from 20 cells or more");
    }

    /// Your game with the tutor showing `long_step` on it: your notes are
    /// the solver's candidates, or none for pair marks.
    pub(crate) fn long_step_app(mode: NoteMode) -> App {
        let (values, solution, cands, step) = long_step();
        let mut game = Game::new(Difficulty::Zen, values, solution);
        if mode == NoteMode::Full {
            game.notes = cands;
        }
        app_showing(game, step, mode)
    }

    #[test]
    fn show_me_scrolls_a_step_too_long_for_the_pane() {
        for mode in [NoteMode::Full, NoteMode::PairMarks] {
            let mut app = long_step_app(mode);
            let tutor = app.tutor.clone().unwrap();
            let Advice::Step(step) = &tutor.advice else {
                panic!("a step")
            };
            let view = show_me_view(&tutor, MIN_TEXT_W).expect("a step on show me");
            let max = view.scroll_max();
            assert!(max > 0, "{mode:?}");
            // The text: the pair-marks line and a blank row, the reason, a
            // blank row, and what the step does.
            let mut text = Vec::new();
            if mode == NoteMode::PairMarks {
                text.extend(wrap(words::PAIR_MARKS, MIN_TEXT_W));
                text.push(String::new());
            }
            text.extend(wrap(&step.why, MIN_TEXT_W));
            text.push(String::new());
            text.extend(effect_text(step));
            assert_eq!(line_texts(&view.rows), text, "{mode:?}");
            // An edge row, the window, an edge row, then the keys.
            let bottom = 1 + view.window;
            let mut keys = vec!["PgUp PgDn  scroll"];
            if tutor.can_apply() {
                keys.push("a    do it for me");
            }
            keys.push("b    explain it again");
            keys.push("Esc  back to solving");
            let keys_at = bottom + 1..bottom + 1 + keys.len();

            let rows = show_me_rows(&mut app, 0);
            assert_eq!(rows[0], "", "{mode:?}: {rows:#?}");
            assert_eq!(rows[1], text[0], "{mode:?}: {rows:#?}");
            assert_eq!(rows[bottom], "↓ more", "{mode:?}: {rows:#?}");
            assert_eq!(rows[keys_at.clone()], keys, "{mode:?}: {rows:#?}");

            let rows = show_me_rows(&mut app, max);
            assert_eq!(rows[0], "↑ more", "{mode:?}: {rows:#?}");
            assert_eq!(&rows[bottom - 1], text.last().unwrap(), "{mode:?}");
            assert_eq!(rows[bottom], "", "{mode:?}: {rows:#?}");
            assert_eq!(rows[keys_at], keys, "{mode:?}: {rows:#?}");

            // Each row of the text as read at each scroll, by its place.
            let mut read: Vec<Option<String>> = vec![None; text.len()];
            for at in 0..=max {
                let rows = show_me_rows(&mut app, at);
                assert!(
                    !rows.iter().any(|r| r.contains('…')),
                    "{mode:?} at {at}: {rows:#?}"
                );
                for (k, row) in rows[1..bottom].iter().enumerate() {
                    let place = &mut read[at + k];
                    assert!(
                        place.as_ref().is_none_or(|r| r == row),
                        "{mode:?}: row {} read {place:?}, then {row:?}",
                        at + k
                    );
                    *place = Some(row.clone());
                }
            }
            let read: Vec<String> = read.into_iter().map(|r| r.expect("no gaps")).collect();
            assert_eq!(read, text, "{mode:?}: the whole text, once, by scrolling");
        }
    }

    #[test]
    fn titles_name_the_strategy_with_a_capital() {
        assert_eq!(heading(Technique::NakedSingle), "Naked single");
        assert_eq!(heading(Technique::Pointing), "Pointing");
        assert_eq!(heading(Technique::XWing), "X-Wing");
        let (app, _) = xy_wing_app();
        assert!(text(&draw(&app, W, 50).0).contains("╭ XY-Wing ─"));
    }

    #[test]
    fn links_never_split_a_placed_digit() {
        // Row 1 reads 5 3 . . 7 . . . . : a link between the 4s of r1c3
        // and r1c6 runs through the 7 in r1c5.
        let (puzzle, solution) = test_board();
        let game = || Game::new(Difficulty::Easy, puzzle, solution);
        let ends = [(idx(0, 2), 4), (idx(0, 5), 4)];
        let step = Step {
            technique: Technique::XYWing,
            effect: Effect::Eliminate(vec![(idx(0, 8), 1 << 4)]),
            pattern: Pattern {
                cells: vec![idx(0, 2), idx(0, 5)],
                marks: ends
                    .iter()
                    .map(|&(cell, digit)| Mark {
                        cell,
                        digit,
                        role: Role::Other,
                    })
                    .collect(),
                links: vec![Link {
                    from: ends[0],
                    to: ends[1],
                    kind: LinkKind::Weak,
                }],
                ..Pattern::default()
            },
            why: "Because.".to_string(),
        };
        let mut plain = App::new(Store::none());
        plain.start_game(game());
        let plain = screen(&plain, W, 50);
        let shown = screen(&app_showing(game(), step, NoteMode::PairMarks), W, 50);

        let (ox, oy) = board_origin(Rect::new(0, 0, W, 50));
        let (x, y) = cell_screen(ox, oy, 0, 4);
        let (x, y) = (x + CELL_W / 2, y + CELL_H / 2);
        assert_eq!(shown[(x, y)].symbol(), "７");
        assert_eq!(shown[(x + 1, y)].symbol(), plain[(x + 1, y)].symbol());
        assert_eq!(
            shown[(x + 1, y)],
            plain[(x + 1, y)],
            "the digit's other half"
        );
        for x in [x - 1, x + 2] {
            assert_eq!(shown[(x, y)].symbol(), "╍", "the line runs on either side");
        }
    }

    #[test]
    fn explain_footer_matches_the_pane_keys() {
        let app = app_explaining(Technique::Pointing, 0);
        let (lines, _) = draw(&app, W, 50);
        let (_, oy) = board_origin(Rect::new(0, 0, W, 50));
        let footer = &lines[usize::from(oy + BOARD_H)];
        let pane = panel_text(&lines, W);
        for key in &EXPLAIN_KEYS {
            let pair = format!("{} {}", key.key, key.what);
            assert!(footer.contains(&pair), "{footer}");
            assert!(pane.contains(key.what), "{pane}");
        }
        // The scroll keys come and go with steps that scroll, in both.
        let mut scrolled = 0;
        for &t in Technique::ALL {
            let (lines, _) = draw(&app_explaining(t, 0), W, 50);
            let footer = &lines[usize::from(oy + BOARD_H)];
            let in_pane = panel_text(&lines, W).contains("PgUp PgDn  scroll");
            assert_eq!(
                footer.contains("PgUp PgDn scroll"),
                in_pane,
                "{t:?}: {footer}"
            );
            scrolled += usize::from(in_pane);
        }
        assert!(scrolled > 0, "some lessons run longer than the pane");
    }

    #[test]
    fn a_click_on_the_scroll_keys_scrolls() {
        // PgUp's half of the line scrolls back, the rest on, a page each.
        let t = Technique::ALL
            .iter()
            .copied()
            .max_by_key(|&t| {
                numbered(t)
                    .iter()
                    .map(|s| wrap(s, text_w(lesson_pane_w(W))).len() + 1)
                    .sum::<usize>()
            })
            .unwrap();
        let mut app = app_explaining(t, 0);
        app.set_width(W);
        let (lines, hits) = draw(&app, W, 50);
        let y = lines
            .iter()
            .position(|l| l.contains("PgUp PgDn  scroll"))
            .unwrap();
        let x = lines[y].chars().position(|c| c == 'P').unwrap();
        let click = |x: usize| hit_at(&hits, x as u16, y as u16);
        for dx in 0..4 {
            assert_eq!(click(x + dx), Some(Action::ScrollLesson(Scroll::Pages(-1))));
        }
        for dx in [5, 8, 11, 16] {
            assert_eq!(click(x + dx), Some(Action::ScrollLesson(Scroll::Pages(1))));
        }
        let view = steps_view(t, 0, false, text_w(lesson_pane_w(W))).unwrap();
        app.apply(click(x + 5).unwrap());
        let at = app.lesson_scroll;
        assert_eq!(at, view.page(0, 1), "a page on");
        assert!(at > 0);
        app.apply(click(x).unwrap());
        assert_eq!(app.lesson_scroll, view.page(at, -1), "a page back");
        assert!(app.lesson_scroll < at);
    }

    #[test]
    fn the_legend_lists_every_digit_and_fits_the_smallest_pane() {
        for &t in Technique::ALL {
            let mut app = app_explaining(t, 2);
            // At the top of the steps and at their end: the legend stays.
            for scroll in [Scroll::Top, Scroll::End] {
                app.apply(Action::ScrollLesson(scroll));
                let (lines, _) = draw(&app, MIN_W, MIN_H);
                let pane = panel_text(&lines, MIN_W);
                assert!(!pane.contains('…'), "{t:?} is cut short: {pane}");
                let step = &example(t).unwrap().step;
                let roles = lesson(t).roles;
                for (role, name) in [(Role::Key, roles.0), (Role::Other, roles.1)] {
                    let digits = step
                        .pattern
                        .marks
                        .iter()
                        .filter(|m| m.role == role)
                        .fold(0u16, |mask, m| mask | 1 << m.digit);
                    if !name.is_empty() {
                        // Beside the chip, or on the line below it.
                        let chip = format!("{}  {name}", spaced(digits));
                        let below = format!("{} {name}", spaced(digits));
                        assert!(
                            pane.contains(&chip) || pane.contains(&below),
                            "{t:?}: {chip:?} in {pane}"
                        );
                    }
                }
                if let Effect::Eliminate(removals) = &step.effect {
                    let digits = removals.iter().fold(0, |all, &(_, mask)| all | mask);
                    let chip = format!("{}  removed", spaced(digits));
                    assert!(pane.contains(&chip), "{t:?}: {chip:?} in {pane}");
                }
            }
        }
    }

    /// Your easy game, with the tutor explaining `t` at `stage`.
    pub(crate) fn app_explaining(t: Technique, stage: u8) -> App {
        let (puzzle, solution) = test_board();
        let mut app = App::new(Store::none());
        app.start_game(Game::new(Difficulty::Easy, puzzle, solution));
        let step = example(t)
            .unwrap_or_else(|| panic!("{t:?} has no example"))
            .step
            .clone();
        app.tutor = Some(Tutor {
            mode: NoteMode::Full,
            advice: Advice::Step(step),
            stage: TutorStage::Explain { stage },
        });
        app
    }

    /// The text inside the side panel, rows joined, for a screen `w` wide.
    fn panel_text(lines: &[String], w: u16) -> String {
        let rows = panel_rows(lines, w);
        let rows: Vec<String> = rows.into_iter().filter(|l| !l.is_empty()).collect();
        rows.join(" ")
    }

    #[test]
    fn a_bug_example_shows_every_empty_cells_notes() {
        // BUG+n reasons from every cell's notes, so none are hidden, and
        // only its own cells are tinted.
        let t = Technique::BugPlusN;
        let ex = example(t).unwrap();
        let buf = screen(&app_explaining(t, 0), W, 50);
        let (ox, oy) = example_origin();
        let outside: Vec<usize> = (0..CELLS)
            .filter(|&i| ex.values[i] == 0 && !ex.step.pattern.cells.contains(&i))
            .collect();
        assert!(outside.len() > 10, "{outside:?}");
        for i in outside {
            let (x, y) = cell_screen(ox, oy, i / 9, i % 9);
            assert_eq!(buf[(x, y)].bg, SURFACE, "{} is untinted", rc(i));
            for d in 1..=9u8 {
                let (sx, sy) = slot(x, y, d);
                let fits = ex.cands[i] & 1 << d != 0;
                let want = if fits {
                    char::from(b'0' + d).to_string()
                } else {
                    " ".into()
                };
                assert_eq!(buf[(sx, sy)].symbol(), want, "{} note {d}", rc(i));
            }
        }
    }

    #[test]
    fn a_unique_loop_example_draws_its_loop() {
        // The loop runs r2c6, r2c9, r3c9, r3c4, r5c4, r5c6 and back: along
        // row 2 from r2c6 and down column 6 to r5c6, so r2c6, with no 5 in
        // the middle of its notes, shows the corner between them.
        let t = Technique::UniqueLoop;
        let ring = &example(t).unwrap().step.pattern.ring;
        assert_eq!(ring.first(), Some(&idx(1, 5)));
        assert_eq!(ring.last(), Some(&idx(4, 5)));
        let buf = screen(&app_explaining(t, 0), W, 50);
        let centre = |c: usize| example_slot_at(c, 5);
        let (x, y) = centre(idx(1, 5));
        assert_eq!(buf[(x, y)].symbol(), "╭");
        assert_eq!(buf[(x, y)].fg, INK, "neither link colour");
        let right = centre(idx(1, 8)).0;
        assert!((x + 1..right).any(|gx| buf[(gx, y)].symbol() == "─"));
        let down = centre(idx(4, 5)).1;
        assert!((y + 1..down).any(|gy| buf[(x, gy)].symbol() == "│"));
    }

    #[test]
    fn a_ring_turns_through_a_box_on_the_grid_line() {
        // r1c4 to r2c5 share only box 2: down from r1c4 to the line under
        // row 1, across, and down into r2c5. r1c4's row step leaves it to
        // the left, so its centre turns left and down.
        let ring = [idx(0, 0), idx(0, 3), idx(1, 4), idx(4, 4), idx(4, 0)];
        let area = Rect::new(0, 0, W, 50);
        let mut buf = Buffer::empty(area);
        let (ox, oy) = board_origin(area);
        draw_ring(&mut buf, ox, oy, &ring);
        let centre = |c: usize| slot_at(c, 5);
        let ((ax, ay), (bx, by)) = (centre(idx(0, 3)), centre(idx(1, 4)));
        let gy = cell_screen(ox, oy, 0, 3).1 + CELL_H;
        let at = |x: u16, y: u16| buf[(x, y)].symbol().to_string();
        assert_eq!(at(ax, ay), "╮");
        assert_eq!(at(ax, ay + 1), "│");
        assert_eq!(at(ax, gy), "╰");
        assert!((ax + 1..bx).all(|x| at(x, gy) == "─"));
        assert_eq!(at(bx, gy), "╮");
        assert_eq!(at(bx, by), "│", "r2c5 goes on down column 5");
        assert_eq!(at(centre(idx(0, 0)).0, ay), "╭");
        assert_eq!(buf[(ax, gy)].fg, INK);
    }

    #[test]
    fn explain_shows_the_example_not_your_game() {
        let t = Technique::Pointing;
        let app = app_explaining(t, 2);
        let ex = example(t).unwrap();
        let buf = screen(&app, W, 50);
        let (lines, hits) = draw(&app, W, 50);
        let (ox, oy) = example_origin();

        let header = text(&lines[..usize::from(oy)]);
        assert!(
            header.contains(" EXAMPLE   Pointing, on a sample board, not your game"),
            "{header}"
        );
        assert!(
            header.contains("Pointing  ·  the result   ← → steps through it"),
            "{header}"
        );
        let badge = lines.iter().position(|l| l.contains("EXAMPLE")).unwrap();
        let bx = lines[badge].chars().position(|c| c == 'E').unwrap() as u16;
        assert_eq!(buf[(bx, badge as u16)].bg, GRID_BOX);
        assert_eq!(buf[(bx, badge as u16)].fg, BG);

        assert_eq!(buf[(ox, oy)].symbol(), "┏");
        let foot: String = (ox..ox + super::super::BOARD_W)
            .map(|x| buf[(x, oy + BOARD_H - 1)].symbol())
            .collect();
        assert!(foot.contains("━ EXAMPLE ━"), "on its edge too: {foot}");
        for (i, &v) in ex.values.iter().enumerate() {
            let (x, y) = cell_screen(ox, oy, i / 9, i % 9);
            let centre = buf[(x + CELL_W / 2, y + CELL_H / 2)].symbol();
            if v != 0 {
                let digit = char::from_u32(0xFF10 + u32::from(v)).unwrap();
                assert_eq!(centre, digit.to_string(), "{}", rc(i));
            } else {
                assert!(!centre.starts_with(|c| ('０'..='９').contains(&c)));
            }
        }
        assert_eq!(cell_hits(&hits), 0, "the example can't be played");

        let pane = panel_text(&lines, W);
        assert!(text(&lines).contains("╭ Pointing ─"));
        // The steps are the stage's own.
        let n = lesson(t).stage_steps(2).start;
        let first = &wrap(&numbered(t)[n], text_w(lesson_pane_w(W)))[0];
        assert!(pane.contains(first.as_str()), "{pane}");
        assert!(pane.contains(&format!(" {}", lesson(t).roles.0)), "{pane}");
        assert!(pane.contains("removed"), "{pane}");
        assert!(!pane.contains("Going by placed digits"), "{pane}");
        for want in [Action::Tutor, Action::CloseTutor] {
            assert!(hits.iter().any(|h| h.action == Some(want)), "{want:?}");
        }
        // The arrows' line: a click on the left arrow steps back, and
        // anywhere else on it steps on.
        let y = lines.iter().position(|l| l.contains("← →  step")).unwrap();
        let x = lines[y].chars().position(|c| c == '←').unwrap();
        let click = |x: usize| hit_at(&hits, x as u16, y as u16);
        assert_eq!(click(x), Some(Action::ExampleStep(-1)));
        assert_eq!(click(x + 2), Some(Action::ExampleStep(1)));
        assert_eq!(click(x + 6), Some(Action::ExampleStep(1)));
        assert!(
            !hits
                .iter()
                .any(|h| matches!(h.action, Some(Action::Board(_))))
        );
        let footer = &lines[usize::from(oy + BOARD_H)];
        assert!(footer.contains("show me in my game"), "{footer}");
        assert!(!footer.contains("fill"), "{footer}");
    }

    #[test]
    fn a_hidden_single_lights_what_rules_cells_out_on_its_second_step() {
        let t = Technique::HiddenSingle;
        let placed = &example(t).unwrap().step.pattern.placed;
        assert!(!placed.is_empty());
        let (ox, oy) = example_origin();
        for stage in 0..EXAMPLE_STAGES {
            let app = app_explaining(t, stage);
            let buf = screen(&app, W, 50);
            for &c in placed {
                let (x, y) = cell_screen(ox, oy, c / 9, c % 9);
                let lit = buf[(x + CELL_W / 2, y + CELL_H / 2)].bg == PAT_BG;
                assert_eq!(lit, stage >= 1, "{} at step {}", rc(c), stage + 1);
            }
            let pane = panel_text(&draw(&app, W, 50).0, W);
            assert_eq!(pane.contains("rules cells out"), stage >= 1, "{pane}");
        }
    }

    #[test]
    fn notes_show_along_the_houses_of_a_pattern() {
        // A hidden pair's claim is about the rest of its house: you need
        // to see that the two digits fit nowhere else there.
        let t = Technique::HiddenPair;
        let ex = example(t).unwrap();
        let buf = screen(&app_explaining(t, 0), W, 50);
        let (ox, oy) = example_origin();
        let mut checked = 0;
        for &h in &ex.step.pattern.houses {
            for &c in &HOUSES[h] {
                let c = usize::from(c);
                if ex.values[c] != 0 {
                    continue;
                }
                let (x, y) = cell_screen(ox, oy, c / 9, c % 9);
                for d in 1..=9u8 {
                    let (sx, sy) = slot(x, y, d);
                    let shown = buf[(sx, sy)].symbol() == d.to_string();
                    assert_eq!(shown, ex.cands[c] & (1 << d) != 0, "{} {d}", rc(c));
                }
                checked += 1;
            }
        }
        assert!(checked > 2, "the house has cells beyond the pair");
    }

    #[test]
    fn explain_steps_through_the_example() {
        let t = Technique::XYWing;
        let ex = example(t).unwrap();
        let Effect::Eliminate(removals) = &ex.step.effect else {
            panic!("an XY-Wing eliminates")
        };
        let &(cell, mask) = removals.first().unwrap();
        let key = ex.step.pattern.marks.iter().find(|m| m.role == Role::Key);
        let key = key.unwrap();
        let (kx, ky) = example_slot_at(key.cell, key.digit);
        let (rx, ry) = example_slot_at(cell, mask.trailing_zeros() as u8);
        let stage = |n| screen(&app_explaining(t, n), W, 50);
        let first = stage(0);
        assert_ne!(first[(kx, ky)].bg, ACCENT, "no chips yet");
        assert_ne!(first[(rx, ry)].fg, RED);
        let second = stage(1);
        assert_eq!(second[(kx, ky)].bg, ACCENT, "now the chips");
        assert_ne!(second[(rx, ry)].fg, RED);
        let third = stage(2);
        assert_eq!(third[(rx, ry)].fg, RED, "and last what goes");
        let (lines, _) = draw(&app_explaining(t, 0), W, 50);
        assert!(text(&lines).contains("XY-Wing  ·  the setup"));
        let (lines, _) = draw(&app_explaining(t, 1), W, 50);
        assert!(text(&lines).contains("XY-Wing  ·  the logic"));
    }

    #[test]
    fn explain_fits_the_minimum_terminal() {
        for &t in Technique::ALL {
            let (lines, hits) = draw(&app_explaining(t, 2), MIN_W, MIN_H);
            assert!(text(&lines).contains("EXAMPLE"), "{t:?}");
            assert_eq!(cell_hits(&hits), 0, "{t:?}");
            scrolls_and_never_cuts(t, MIN_W, MIN_H);
        }
    }

    #[test]
    fn explain_scrolls_the_same_on_a_larger_terminal() {
        // The pane is the board's height at any size: one long lesson
        // stands for the rest, which the minimum size walks.
        scrolls_and_never_cuts(Technique::BugPlusN, W, 50);
    }

    #[test]
    fn explain_reads_wider_on_a_wider_terminal() {
        // Every lesson, on a screen with room for a pane between the
        // smallest and the widest, and on one wider than the widest needs.
        for &t in Technique::ALL {
            for w in [131, 200] {
                scrolls_and_never_cuts(t, w, 50);
            }
        }
    }

    #[test]
    fn show_me_reads_wider_on_a_wider_terminal() {
        // Under the number pad, the step's pane reaches into the room on
        // the right: its text wraps wider and scrolls less, and the wheel
        // scrolls it from all of the wider panel.
        let w = 150;
        let area = Rect::new(0, 0, w, 50);
        let mut app = long_step_app(NoteMode::Full);
        app.set_width(w);
        let panel = tutor_panel(area);
        let width = text_w(panel.width);
        assert!(width > MIN_TEXT_W, "{panel:?}");
        let tutor = app.tutor.clone().unwrap();
        let Advice::Step(step) = &tutor.advice else {
            panic!("a step")
        };
        let narrow = show_me_view(&tutor, MIN_TEXT_W).unwrap();
        let wide = show_me_view(&tutor, width).unwrap();
        assert!(wide.scroll_max() < narrow.scroll_max());
        let (buf, drawn) = crate::ui::tests::render_on(&app, w, 50);
        assert_eq!(drawn.wheel, Some(panel));
        let lines: Vec<String> = (0..buf.area.height)
            .map(|y| (0..w).map(|x| buf[(x, y)].symbol()).collect())
            .collect();
        let top = usize::from(panel.y + PANEL_TOP_H) + 1;
        let rows = rows_in(&lines, panel);
        assert_eq!(rows[top + 1], wrap(&step.why, width)[0], "{rows:#?}");
        assert!(
            rows.iter().any(|r| r == "Esc  back to solving"),
            "{rows:#?}"
        );
    }

    /// Every width a lesson's text takes, the narrowest pane's to the
    /// widest's.
    fn lesson_widths() -> std::ops::RangeInclusive<usize> {
        MIN_TEXT_W..=text_w(PANE_MAX_W)
    }

    #[test]
    fn a_wider_pane_scrolls_a_lesson_less() {
        // Wider, a step wraps to as many rows or fewer, and so does the
        // legend: the steps scroll no further, and on the widest pane the
        // longest lessons scroll less than on the narrowest, or not at all.
        let (mut narrow, mut wide) = (0, 0);
        for (&t, stage) in Technique::ALL
            .iter()
            .flat_map(|t| (0..EXAMPLE_STAGES).map(move |s| (t, s)))
        {
            for library in [false, true] {
                let mut last: Option<StepsView> = None;
                for width in lesson_widths() {
                    let view = steps_view(t, stage, library, width).unwrap();
                    if let Some(narrower) = &last {
                        assert!(view.rows.len() <= narrower.rows.len(), "{t:?} at {width}");
                        assert!(view.legend.len() <= narrower.legend.len(), "{t:?}");
                        let max = view.scroll_max();
                        assert!(max <= narrower.scroll_max(), "{t:?} at {width}");
                    }
                    last = Some(view);
                }
                let scrolls = |width| steps_view(t, stage, library, width).unwrap().scrolls();
                narrow += usize::from(scrolls(*lesson_widths().start()));
                wide += usize::from(scrolls(*lesson_widths().end()));
            }
        }
        assert!(wide < narrow, "{wide} lessons scroll wide, {narrow} narrow");
    }

    #[test]
    fn paging_shows_every_step_whole() {
        for (&t, stage) in Technique::ALL
            .iter()
            .flat_map(|t| (0..EXAMPLE_STAGES).map(move |s| (t, s)))
        {
            for (library, width) in [false, true]
                .into_iter()
                .flat_map(|library| lesson_widths().map(move |w| (library, w)))
            {
                let view = steps_view(t, stage, library, width).unwrap();
                let steps = &view.steps;
                let whole = |offsets: &[usize]| {
                    for s in steps {
                        let fits = s.len() <= view.window;
                        let seen = offsets.iter().any(|&at| {
                            if fits {
                                s.start >= at && s.end <= at + view.window
                            } else {
                                s.start == at
                            }
                        });
                        assert!(
                            seen,
                            "{t:?} library {library} at {width}: step at rows {s:?} {offsets:?}"
                        );
                    }
                };
                let mut down = vec![0];
                loop {
                    let at = *down.last().unwrap();
                    let to = view.page(at, 1);
                    if to == at {
                        break;
                    }
                    assert!(to > at && down.len() <= view.rows.len(), "{t:?}");
                    down.push(to);
                }
                assert_eq!(down.last(), Some(&view.scroll_max()), "{t:?} down");
                whole(&down);
                let mut up = vec![view.scroll_max()];
                loop {
                    let at = *up.last().unwrap();
                    let to = view.page(at, -1);
                    if to == at {
                        break;
                    }
                    assert!(to < at && up.len() <= view.rows.len(), "{t:?}");
                    up.push(to);
                }
                assert_eq!(up.last(), Some(&0), "{t:?} up");
                whole(&up);
            }
        }
    }

    #[test]
    fn every_step_fits_the_library_window_whole() {
        // The library's lesson pane has one key line more than the tutor's,
        // so its steps window is the shorter: what fits the tutor's window
        // may not fit this one.
        for (&t, width) in Technique::ALL
            .iter()
            .flat_map(|t| lesson_widths().map(move |w| (t, w)))
        {
            for stage in 0..EXAMPLE_STAGES {
                let view = steps_view(t, stage, true, width).unwrap();
                for step in &view.steps {
                    let window = view.window;
                    assert!(step.len() <= window, "{t:?}: {step:?}, window {window}");
                }
            }
        }
    }

    /// A row of the lesson pane's text as `buf` has it, from its first
    /// column of text, and that column.
    fn panel_row(buf: &Buffer, y: u16) -> (String, u16) {
        let pane = lesson_pane(buf.area);
        let x = pane.x + 2;
        let row = (x..x + text_w(pane.width) as u16)
            .map(|x| buf[(x, y)].symbol())
            .collect::<String>();
        (row.trim_end().to_string(), x)
    }

    #[test]
    fn each_stage_shows_only_its_own_steps() {
        // In full ink, their numbers in the accent and counted through the
        // whole lesson.
        for &t in Technique::ALL {
            let steps = numbered(t);
            let mut app = app_explaining(t, 0);
            app.set_width(W);
            for stage in 0..EXAMPLE_STAGES {
                if stage > 0 {
                    app.apply(Action::ExampleStep(1));
                }
                let own = lesson(t).stage_steps(stage);
                let buf = screen(&app, W, 50);
                let mut shown = Vec::new();
                for y in 0..buf.area.height {
                    let (row, x) = panel_row(&buf, y);
                    let width = text_w(lesson_pane_w(W));
                    let Some(n) = steps.iter().position(|s| wrap(s, width)[0] == row) else {
                        continue;
                    };
                    shown.push(n);
                    let digits = (n + 1).to_string().len() as u16;
                    let (number, word) = (&buf[(x, y)], &buf[(x + digits + 1, y)]);
                    assert_eq!(number.fg, ACCENT, "{t:?} at {stage}: step {}", n + 1);
                    assert_eq!(word.fg, INK, "{t:?} at {stage}: step {}", n + 1);
                }
                assert_eq!(shown.first(), Some(&own.start), "{t:?} at {stage}");
                assert!(shown.iter().all(|n| own.contains(n)), "{t:?}: {shown:?}");
            }
        }
    }
}
