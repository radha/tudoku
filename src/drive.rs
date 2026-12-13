//! Choices the event loop makes the same way wherever it runs: what the
//! wheel does, and what to do with the practice search.

use ratatui::layout::{Position, Rect};

use crate::app::{Action, Scroll};
use crate::logic::Technique;

/// Rows a notch of the mouse wheel scrolls a lesson's steps, or a step.
pub const WHEEL_ROWS: i8 = 3;

/// What a notch of the wheel at `(x, y)`, up or down, does: it scrolls
/// the pane the last frame drew as the one that scrolls (`wheel`) when it
/// is over it, and does nothing anywhere else, not even redraw.
pub fn wheel_action(wheel: Option<Rect>, x: u16, y: u16, up: bool) -> Option<Action> {
    let over = wheel.is_some_and(|pane| pane.contains(Position { x, y }));
    let rows = if up { -WHEEL_ROWS } else { WHEEL_ROWS };
    over.then_some(Action::ScrollLesson(Scroll::Rows(rows)))
}

/// What to do with the practice search to match what the app wants.
#[derive(Debug, PartialEq, Eq)]
pub enum SearchChange {
    Keep,
    Start(Technique),
    Stop,
}

/// How to bring the practice search running for `running` in line with
/// the app wanting one for `wanted`: start one for a technique wanted and
/// not already searched for (replacing any other), stop one nobody wants.
pub fn search_change(wanted: Option<Technique>, running: Option<Technique>) -> SearchChange {
    match (wanted, running) {
        (Some(t), Some(r)) if t == r => SearchChange::Keep,
        (Some(t), _) => SearchChange::Start(t),
        (None, Some(_)) => SearchChange::Stop,
        (None, None) => SearchChange::Keep,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
