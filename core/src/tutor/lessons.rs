//! What each strategy is, in three stages: the text beside the worked
//! example. A lesson's steps come in the order the example lights them:
//! the setup (what to look at), the logic (why it works) and the result
//! (what it settles). Each step is one short sentence in plain words,
//! and the roles name what the chip colours on the example stand for.

use crate::logic::Technique;

/// How many stages a lesson has: setup, logic, result.
pub const STAGES: u8 = 3;

/// A strategy's explanation in three stages, each of one or more steps,
/// numbered on screen from the setup's first to the result's last.
pub struct Lesson {
    /// What to look at on the board.
    pub setup: &'static [&'static str],
    /// Why the pattern forces its result.
    pub logic: &'static [&'static str],
    /// What the pattern settles.
    pub result: &'static [&'static str],
    /// What the `Role::Key` and `Role::Other` chips on the example mean,
    /// for the legend; `""` for a role the strategy doesn't mark.
    pub roles: (&'static str, &'static str),
}

impl Lesson {
    /// Every step in order: setup, then logic, then result.
    pub fn steps(&self) -> Vec<&'static str> {
        [self.setup, self.logic, self.result].concat()
    }

    /// The indices into `steps()` that `stage` covers: 0 is the setup, 1
    /// the logic, 2 or more the result.
    pub fn stage_steps(&self, stage: u8) -> std::ops::Range<usize> {
        let (s, l) = (self.setup.len(), self.logic.len());
        match stage {
            0 => 0..s,
            1 => s..s + l,
            _ => s + l..s + l + self.result.len(),
        }
    }
}

pub fn lesson(t: Technique) -> Lesson {
    use Technique::*;
    match t {
        FullHouse => Lesson {
            setup: &["Find a row, column or box with just one empty cell."],
            logic: &["Only one digit is missing from it."],
            result: &["That digit goes in the empty cell."],
            roles: ("", ""),
        },
        NakedSingle => Lesson {
            setup: &["Pick an empty cell."],
            logic: &["Rule out every digit already in its row, column or box."],
            result: &["If only one digit is left, it goes there."],
            roles: ("", ""),
        },
        HiddenSingle => Lesson {
            setup: &["Pick a row, column or box, and a digit it still needs."],
            logic: &["Rule out each empty cell whose row, column or box already has that digit."],
            result: &["If only one cell is left, the digit goes there."],
            roles: ("", ""),
        },
        Pointing => Lesson {
            setup: &["Pick a box, and find the cells where a digit fits in it."],
            logic: &[
                "If they all sit in one row or column, the digit must go in one of those cells.",
            ],
            result: &["So the rest of that row or column can't be the digit."],
            roles: ("where it fits", ""),
        },
        Claiming => Lesson {
            setup: &["Pick a row or column, and find the cells where a digit fits in it."],
            logic: &["If they all sit in one box, the digit must go in one of those cells."],
            result: &["So the rest of that box can't be the digit."],
            roles: ("where it fits", ""),
        },
        NakedPair => Lesson {
            setup: &["Find two cells in a row, column or box where only the same two digits fit."],
            logic: &["Those two digits must fill those two cells, one each."],
            result: &["So no other cell there can be either digit."],
            roles: ("the pair", ""),
        },
        HiddenPair => Lesson {
            setup: &[
                "In a row, column or box, find two digits that fit in only the same two cells.",
            ],
            logic: &["Those two cells must hold those two digits, one each."],
            result: &["So they can't hold any other digit."],
            roles: ("the pair", ""),
        },
        NakedTriple => Lesson {
            setup: &[
                "Find three cells in a row, column or box where only three digits fit between them.",
            ],
            logic: &[
                "Some of the cells may fit just two of them.",
                "Those three digits must fill those three cells.",
            ],
            result: &["So no other cell there can be any of them."],
            roles: ("the triple", ""),
        },
        HiddenTriple => Lesson {
            setup: &[
                "In a row, column or box, find three digits that fit in only the same three cells.",
            ],
            logic: &[
                "Some of the digits may fit in just two of them.",
                "Those cells must hold those three digits.",
            ],
            result: &["So they can't hold any other digit."],
            roles: ("the triple", ""),
        },
        NakedQuad => Lesson {
            setup: &[
                "Find four cells in a row, column or box where only four digits fit between them.",
            ],
            logic: &[
                "Some of the cells may fit just two or three of them.",
                "Those four digits must fill those four cells.",
            ],
            result: &["So no other cell there can be any of them."],
            roles: ("the quad", ""),
        },
        HiddenQuad => Lesson {
            setup: &[
                "In a row, column or box, find four digits that fit in only the same four cells.",
            ],
            logic: &[
                "Some of the digits may fit in just two or three of them.",
                "Those cells must hold those four digits.",
            ],
            result: &["So they can't hold any other digit."],
            roles: ("the quad", ""),
        },
        XWing => Lesson {
            setup: &["Find two rows where a digit fits in only two cells each."],
            logic: &[
                "If those cells line up in the same two columns, they make a rectangle.",
                "The digit takes opposite corners, so each column gets it in one of these rows.",
                "So the rest of those columns can't be the digit.",
            ],
            result: &["It works the same with rows and columns swapped."],
            roles: ("corners", ""),
        },
        Skyscraper => Lesson {
            setup: &["Find two rows or two columns where a digit fits in only two cells each."],
            logic: &[
                "One end of each lines up across them: the base. They can't both be the digit.",
                "So at least one of the other ends, the tops, is the digit.",
            ],
            result: &["Any cell that sees both tops can't be it."],
            roles: ("top", "base"),
        },
        TwoStringKite => Lesson {
            setup: &["Find a row and a column where a digit fits in only two cells each."],
            logic: &[
                "One end of each sits in the same box: the knot. They can't both be the digit.",
                "So one of the two far ends is the digit.",
            ],
            result: &["Any cell that sees both far ends can't be it."],
            roles: ("end", "knot"),
        },
        Crane => Lesson {
            setup: &[
                "Find a box and a row or column outside it where a digit fits in only two cells each.",
            ],
            logic: &[
                "One end of each sits in the same row or column: the link. They can't both be the digit.",
                "So one of the two far ends is the digit.",
            ],
            result: &["Any cell that sees both far ends can't be it."],
            roles: ("end", "link"),
        },
        EmptyRectangle => Lesson {
            setup: &["In a box, find a digit whose spots all lie in one row and one column of it."],
            logic: &[
                "Outside the box, find a column where it fits in only two cells, one in that row. (Or a row, with one in that column.)",
                "If that one is the digit, the box's row can't be, so the box's digit is in its column.",
            ],
            result: &[
                "If the pair's other cell is the digit, it sees the cell where its row meets that column, outside the box. Either way, that cell can't be it.",
            ],
            roles: ("pair", "box"),
        },
        XYWing => Lesson {
            setup: &["Find a cell where only two digits fit: the pivot."],
            logic: &[
                "Find two cells it sees where only two digits fit: the pincers.",
                "Each shares a different digit with the pivot, and both share a third.",
                "Whichever digit the pivot is, one pincer is the third digit.",
            ],
            result: &["So any cell that sees both pincers can't be it."],
            roles: ("third digit", "pivot's digits"),
        },
        Swordfish => Lesson {
            setup: &["Find three rows where a digit fits in only two or three cells each."],
            logic: &[
                "If those cells all fall in the same three columns, each row puts the digit in a different one of them.",
                "So the rest of those columns can't be the digit.",
            ],
            result: &["It works the same with rows and columns swapped."],
            roles: ("where it fits", ""),
        },
        XYZWing => Lesson {
            setup: &["Find a cell where only three digits fit: the pivot."],
            logic: &[
                "Find two cells it sees where only two of its digits fit: the pincers.",
                "The pincers share just one digit.",
                "Whatever the pivot is, it or a pincer is that digit.",
            ],
            result: &["So any cell that sees all three can't be it."],
            roles: ("shared digit", "other digits"),
        },
        WWing => Lesson {
            setup: &[
                "Find two cells that don't see each other, with only the same two digits: the ends.",
            ],
            logic: &[
                "Pick one digit, the bridge. Find a house where it fits in just two cells, one seeing each end.",
                "If an end is the bridge, the house cell it sees isn't, so the other is, and the far end isn't.",
                "Then the far end is the other digit; if neither is the bridge, both are.",
            ],
            result: &["Any cell that sees both ends can't be the other digit."],
            roles: ("other digit", "bridge"),
        },
        SimpleColouring => Lesson {
            setup: &[
                "Pairs: houses where a digit fits only two cells. Pairs sharing a cell make a chain of 3+ cells.",
            ],
            logic: &[
                "Each pair holds it once, so colour the chain A, B, A, B: one colour is all the digit, the other none.",
                "Trap: a cell outside the chain seeing an A and a B sees the digit either way. So it isn't the digit.",
            ],
            result: &[
                "Wrap: two cells of one colour seeing each other can't both be it. That colour is false: clear it.",
            ],
            roles: ("colour A", "colour B"),
        },
        UniqueRectangle1 => Lesson {
            setup: &["Find four cells at a rectangle's corners, in exactly two boxes."],
            logic: &[
                "Three of them fit only the same two digits. They are the floor.",
                "If the fourth fit one of those digits too, the four could swap them: two solutions. A puzzle has one.",
            ],
            result: &["So the fourth cell isn't either digit."],
            roles: ("", "floor"),
        },
        UniqueRectangle2 => Lesson {
            setup: &[
                "Find four cells at a rectangle's corners, in two boxes, all fitting the same two digits.",
            ],
            logic: &[
                "Two side by side fit only those two. They are the floor. The other two, the roof, each fit one extra digit, the same one.",
                "If neither roof cell were the extra digit, the four could swap the two digits: two solutions. A puzzle has one.",
            ],
            result: &["So one roof cell is the extra digit. Any cell seeing both can't be it."],
            roles: ("extra digit", "floor"),
        },
        UniqueRectangle3 => Lesson {
            setup: &[
                "Find four cells at a rectangle's corners, in two boxes, all fitting the same two digits.",
            ],
            logic: &[
                "Two side by side fit only those two: the floor. The other two, the roof, fit extras too.",
                "With no extra in the roof, the four could swap: two solutions. So a roof cell holds an extra.",
            ],
            result: &[
                "Count the roof as one cell fitting its extras. In a house with both, if n cells fit only n digits, no other cell there fits them.",
            ],
            roles: ("the n digits", "floor"),
        },
        UniqueRectangle4 => Lesson {
            setup: &[
                "Find four cells at a rectangle's corners, in two boxes, all fitting the same two digits.",
            ],
            logic: &[
                "Two side by side fit only those two. They are the floor. The other two are the roof.",
                "In a row, column or box with both roof cells, one of the two digits fits only in them. So one of them is it.",
            ],
            result: &[
                "If a roof cell were the other digit, the four could swap: two solutions. So neither is.",
            ],
            roles: ("roof", "floor"),
        },
        BugPlusOne => Lesson {
            setup: &[
                "Look for a board where every empty cell fits two digits, except one that fits three.",
            ],
            logic: &[
                "Check every unplaced digit fits twice in each row, column and box, except one of that cell's digits: three times in its row, column and box.",
            ],
            result: &[
                "Without that digit in the cell, all would fit twice: any solution could flip every cell to its other digit. A puzzle has one, so the cell is that digit.",
            ],
            roles: ("three-way cell", ""),
        },
        Jellyfish => Lesson {
            setup: &["Find four rows where a digit fits in only two to four cells each."],
            logic: &[
                "If those cells all fall in the same four columns, each row puts the digit in a different one of them.",
                "So the rest of those columns can't be the digit.",
            ],
            result: &["It works the same with rows and columns swapped."],
            roles: ("where it fits", ""),
        },
        FinnedXWing => Lesson {
            setup: &[
                "Find two rows where a digit fits only in the same two columns, plus extra cells in one box: the fins.",
            ],
            logic: &[
                "If no fin is the digit, it's an X-Wing; if one is, the fin box has it.",
                "Either way, cells in the fin box and those columns, but outside those rows, can't be it.",
            ],
            result: &[
                "It works the same with rows and columns swapped. A row may miss a column (sashimi).",
            ],
            roles: ("fish cells", "fins"),
        },
        FinnedSwordfish => Lesson {
            setup: &[
                "Find three rows where a digit fits only in the same three columns, plus extra cells in one box: the fins.",
            ],
            logic: &[
                "If no fin is the digit, it's a Swordfish; if one is, the fin box has it.",
                "Either way, cells in the fin box and those columns, but outside those rows, can't be it.",
            ],
            result: &[
                "It works the same with rows and columns swapped. A row may miss a column (sashimi).",
            ],
            roles: ("fish cells", "fins"),
        },
        WXYZWing => Lesson {
            setup: &["Take a pivot and three cells it sees, each fitting two or more digits."],
            logic: &[
                "Together they fit exactly four digits.",
                "One digit is loose and fits in two or more of them. For every other digit, its cells among them all see each other.",
                "So each other digit fills at most one: three can't fill four cells. One cell is the loose digit.",
            ],
            result: &["Any other cell that sees all the loose digit's cells can't be it."],
            roles: ("loose digit", "locked digits"),
        },
        FinnedJellyfish => Lesson {
            setup: &[
                "Find four rows where a digit fits only in the same four columns, plus extra cells in one box: the fins.",
            ],
            logic: &[
                "If no fin is the digit, it's a Jellyfish; if one is, the fin box has it.",
                "Either way, cells in the fin box and those columns, but outside those rows, can't be it.",
            ],
            result: &[
                "It works the same with rows and columns swapped. A row may miss a column (sashimi).",
            ],
            roles: ("fish cells", "fins"),
        },
        RemotePair => Lesson {
            setup: &[
                "Find four or more cells where only the same two digits fit, joined into one group by seeing each other.",
            ],
            logic: &[
                "Two of them that see each other can't match: one is each digit. So colour the group A and B, with cells that see each other in different colours.",
                "Then all the As are one digit and all the Bs the other.",
            ],
            result: &[
                "A cell outside the group that sees an A and a B sees both digits, so it can't be either.",
            ],
            roles: ("colour A", "colour B"),
        },
        XChain => Lesson {
            setup: &[
                "Strong link: a house where a digit fits only two cells. If one isn't it, the other is.",
            ],
            logic: &[
                "Weak link: two cells that see each other. If one is it, the other isn't.",
                "Chain them strong, weak, strong ... ending strong, no cell twice.",
                "If either end isn't the digit, each link forces the next, and the far end is. So one end is.",
            ],
            result: &["Any other cell that sees both ends can't be the digit."],
            roles: ("ends", "chain"),
        },
        XYChain => Lesson {
            setup: &["Find cells that fit only two digits, each seeing the next in a path."],
            logic: &[
                "Pick a start digit in the first cell. If it isn't that, it's its other. The next must also fit that, and can't be it: it's its other. And so on.",
                "So the last is its other: the end digit. One end is true.",
            ],
            result: &[
                "Same digit at both ends: a cell seeing both can't be it. Else, if the end cells see each other, neither can be the other's digit, or both would be false.",
            ],
            roles: ("ends", "chain"),
        },
        Aic => Lesson {
            setup: &[
                "Strong link: a house's only two spots for a digit, or a cell's only two digits. One is true.",
            ],
            logic: &[
                "Weak link: a digit in two cells that see each other, or two digits in a cell. At most one is true.",
                "Chain them strong, weak ... strong. If one end is false, the other is forced true.",
            ],
            result: &[
                "Same digit at both ends: a cell seeing both can't be it. Else, if the end cells see each other, neither can be the other's digit, or both would be false.",
            ],
            roles: ("ends", "chain"),
        },
        AlsXz => Lesson {
            setup: &[
                "ALS (almost locked set): 1-4 cells in one house, one more digit than cells. No digit repeats, so rule one out and the rest fill them.",
            ],
            logic: &[
                "Find two ALSs, no shared cell, and a link digit X both fit: every X in one sees every X in the other. They can't both hold X: at least one lacks it, so holds all its other digits.",
            ],
            result: &[
                "So a digit Z both fit (not X) is in one of them. A cell outside both seeing all their Zs can't be Z.",
            ],
            roles: ("Z digit", "link digit"),
        },
        AlsXyWing => Lesson {
            setup: &[
                "ALS (almost locked set): 1-4 cells in one house, one more digit than cells. No digit repeats, so rule one out and the rest fill them.",
            ],
            logic: &[
                "Find ALSs A, B, C, no shared cells, and links X in A and C, Y (not X) in B and C: every X in A sees every X in C, every Y in B every Y in C.",
            ],
            result: &[
                "C misses one digit at most, so holds X or Y: A lacks X or B lacks Y, and holds its others. So a Z in A and B (not X or Y) is in one. Cells outside seeing all their Zs can't be Z.",
            ],
            roles: ("Z digit", "link digit"),
        },
        SueDeCoq => Lesson {
            setup: &[
                "Where a box meets a line (row or column), take 2-3 empty cells fitting 2 digits more than cells.",
            ],
            logic: &[
                "Add a line cell outside the box and a box cell outside the line, each fitting only two digits, both from those, none shared.",
            ],
            result: &[
                "Any two share a house or no digit, so all differ; with as many digits, each fills one. So the line cell's digits stay in the line, the box cell's in the box, the rest in both: other cells of each house lose them.",
            ],
            roles: ("intersection", "helpers"),
        },
        DeathBlossom => Lesson {
            setup: &[
                "Stem: a cell fitting 2 or 3 digits. Each stem digit has a petal: an ALS (almost locked set: 1-3 cells in one house, one more digit than cells) holding it, whose spots for it all see the stem. No shared cells.",
            ],
            logic: &[
                "The stem is one digit, so that digit's petal lacks it, and (no digit repeating) holds all its others.",
            ],
            result: &[
                "So a digit Z every petal fits, and the stem doesn't, is in a petal. A cell outside seeing all petal Zs can't be Z.",
            ],
            roles: ("Z digit", "stem & petals"),
        },
    }
}

/// A strategy in one line, for the library map's gist line beside its
/// name. Like the lessons: general terms (no cells, no digits), in the
/// words that strategy's lesson and legend use.
pub fn gist(t: Technique) -> &'static str {
    use Technique::*;
    match t {
        FullHouse => "the one empty cell left in a row, column or box",
        NakedSingle => "a cell where only one digit fits",
        HiddenSingle => "a digit that fits only one cell in a row, column or box",
        Pointing => "a box's spots for a digit all in one row or column",
        Claiming => "a row or column's spots for a digit all in one box",
        NakedPair => "two cells where only the same two digits fit",
        HiddenPair => "two digits that fit only the same two cells",
        NakedTriple => "three cells where only three digits fit",
        HiddenTriple => "three digits that fit only the same three cells",
        NakedQuad => "four cells where only four digits fit",
        HiddenQuad => "four digits that fit only the same four cells",
        XWing => "a digit's two spots in two rows or columns form a rectangle",
        Skyscraper => "two rows (or columns), two spots each, with a shared base",
        TwoStringKite => "a row and a column, two spots each, tied at a knot",
        Crane => "a box and a line, two spots each, joined by a link",
        EmptyRectangle => "a box's spots in one row and column, and a pair outside",
        XYWing => "a two-digit pivot and two pincers sharing a third digit",
        Swordfish => "an X-Wing on three rows and three columns",
        XYZWing => "an XY-Wing whose pivot fits three digits",
        WWing => "two matching two-digit ends joined by a bridge",
        FinnedXWing => "an X-Wing on two rows or columns, plus fins in one box",
        RemotePair => "cells fitting the same two digits, coloured A and B",
        SimpleColouring => "one digit's pairs chained and coloured A and B",
        UniqueRectangle1 => "three corners fit one pair, so the fourth can't",
        UniqueRectangle2 => "two corners fit one pair, the other two share an extra",
        UniqueRectangle3 => "two corners fit one pair, the other two add spare digits",
        UniqueRectangle4 => "two corners fit one pair, the other two lose a digit",
        BugPlusOne => "every empty cell fits two digits but one fits three",
        Jellyfish => "an X-Wing on four rows and four columns",
        FinnedSwordfish => "a Swordfish on three rows or columns, plus fins in one box",
        WXYZWing => "a pivot and three cells fitting four digits, one loose",
        FinnedJellyfish => "a Jellyfish on four rows or columns, plus fins in one box",
        XChain => "one digit's strong and weak links, chained",
        XYChain => "a path of cells that each fit only two digits",
        Aic => "strong and weak links across cells and digits",
        AlsXz => "two ALSs joined by a link digit",
        AlsXyWing => "three ALSs joined by two link digits",
        SueDeCoq => "where a box meets a line, digits split between them",
        DeathBlossom => "a stem cell with a petal for each of its digits",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::Role;
    use crate::tutor::examples::example;

    /// The longest gist: it shares the map's gist line with the name.
    const GIST_MAX: usize = 60;

    #[test]
    fn every_technique_has_a_short_general_gist() {
        for &t in Technique::ALL {
            let g = gist(t);
            assert!(!g.is_empty(), "{t:?}");
            assert!(g.chars().count() <= GIST_MAX, "{t:?}: {g}");
            assert!(
                !g.contains(|c: char| c.is_ascii_digit()),
                "{t:?} names a digit: {g}"
            );
            assert_eq!(g, g.trim(), "{t:?}");
            assert!(
                !g.ends_with('.'),
                "{t:?}: a gist is a phrase, not a sentence"
            );
        }
    }

    #[test]
    fn gists_cover_both_ways_a_lesson_says_it_works() {
        for &t in Technique::ALL {
            let swapped = lesson(t)
                .steps()
                .iter()
                .any(|s| s.contains("rows and columns swapped"));
            if swapped {
                let g = gist(t);
                assert!(g.contains("rows") && g.contains("columns"), "{t:?}: {g}");
            }
        }
    }

    #[test]
    fn every_lesson_has_a_step_in_each_stage() {
        for &t in Technique::ALL {
            let l = lesson(t);
            assert!(
                !l.setup.is_empty() && !l.logic.is_empty() && !l.result.is_empty(),
                "{t:?}"
            );
        }
    }

    #[test]
    fn stage_steps_cut_the_steps_into_setup_logic_result() {
        for &t in Technique::ALL {
            let l = lesson(t);
            let n = l.steps().len();
            assert_eq!(n, l.setup.len() + l.logic.len() + l.result.len(), "{t:?}");
            assert_eq!(l.stage_steps(0), 0..l.setup.len(), "{t:?}");
            assert_eq!(l.stage_steps(1), l.setup.len()..n - l.result.len(), "{t:?}");
            assert_eq!(l.stage_steps(2), n - l.result.len()..n, "{t:?}");
            assert_eq!(l.stage_steps(STAGES), l.stage_steps(2), "{t:?}");
            assert_eq!(l.steps()[0], l.setup[0], "{t:?}");
            assert_eq!(l.steps()[n - 1], *l.result.last().unwrap(), "{t:?}");
        }
    }

    #[test]
    fn every_technique_has_a_worked_example() {
        for &t in Technique::ALL {
            assert!(example(t).is_some(), "{t:?}");
        }
    }

    #[test]
    fn the_legend_names_the_chips_the_example_draws() {
        for &t in Technique::ALL {
            let roles = lesson(t).roles;
            let step = example(t).unwrap_or_else(|| panic!("{t:?}")).step;
            let has = |role| step.pattern.marks.iter().any(|m| m.role == role);
            assert_eq!(!roles.0.is_empty(), has(Role::Key), "{t:?}: key chips");
            assert_eq!(!roles.1.is_empty(), has(Role::Other), "{t:?}: other chips");
        }
    }
}
