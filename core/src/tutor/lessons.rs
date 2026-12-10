//! What each strategy is, in three stages: the text beside the worked
//! example. A lesson's steps come in the order the example lights them:
//! the setup (what to look at), the logic (why it works) and the result
//! (what it settles). Each step is one idea in full sentences, and a
//! stage has as many steps as clarity needs: the apps scroll them. The
//! roles name what the chip colours on the example stand for, in the
//! words the steps use.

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

/// The lessons, in the order of `Technique::ALL`: a graded path. Each one
/// explains what is new in its strategy and takes the earlier ones as
/// read, and a term is explained in the first lesson that uses it.
pub fn lesson(t: Technique) -> Lesson {
    use Technique::*;
    match t {
        FullHouse => Lesson {
            setup: &["Find a row, column or box with only one empty cell."],
            logic: &[
                "Its other eight cells are filled, so exactly one of the nine digits is missing from it.",
            ],
            result: &["The missing digit goes in the empty cell."],
            roles: ("", ""),
        },
        NakedSingle => Lesson {
            setup: &["Pick an empty cell."],
            logic: &[
                "A cell sees every other cell in the same row, column or box.",
                "The cell can't be any digit already placed in a cell it sees, so rule those digits out.",
                "The digits left are the ones that still fit the cell.",
            ],
            result: &["If only one digit still fits, it goes in the cell."],
            roles: ("", ""),
        },
        HiddenSingle => Lesson {
            setup: &["Pick a row, column or box, and a digit it still needs."],
            logic: &[
                "The digit can't go in an empty cell that sees a cell already holding it, so rule those cells out.",
                "The row, column or box must still hold the digit in one of the cells left.",
            ],
            result: &[
                "If only one cell is left, the digit goes there, even if other digits also fit that cell.",
            ],
            roles: ("", ""),
        },
        Pointing => Lesson {
            setup: &[
                "Pick a box and a digit it still needs.",
                "Find the cells of the box where the digit fits, and check that they all lie in one row or one column.",
            ],
            logic: &[
                "The box must hold the digit in one of the cells where it fits.",
                "Those cells all lie in that row or column, so whichever of them holds the digit, the row or column holds it there, inside the box.",
            ],
            result: &["No other cell of that row or column, outside the box, can be the digit."],
            roles: ("where it fits", ""),
        },
        Claiming => Lesson {
            setup: &[
                "Pick a row or column and a digit it still needs.",
                "Find the cells of the row or column where the digit fits, and check that they all lie in one box.",
            ],
            logic: &[
                "The row or column must hold the digit in one of the cells where it fits.",
                "Those cells all lie in that box, so whichever of them holds the digit, the box holds it there, inside the row or column.",
            ],
            result: &["No other cell of that box, outside the row or column, can be the digit."],
            roles: ("where it fits", ""),
        },
        NakedPair => Lesson {
            setup: &[
                "Find two cells in one row, column or box where only the same two digits fit.",
            ],
            logic: &[
                "Each of the two cells must be one of the two digits, and the two cells can't be the same digit, because they share a row, column or box.",
                "So the pair uses up both digits: one cell is one digit, and the other cell is the other.",
            ],
            result: &["No other cell in that row, column or box can be either digit."],
            roles: ("the pair", ""),
        },
        HiddenPair => Lesson {
            setup: &[
                "In a row, column or box, find two digits that fit only in the same two cells.",
            ],
            logic: &[
                "Each of the two digits must go in one of those two cells, and the two digits can't share a cell.",
                "So the pair fills both cells: one cell gets one digit, and the other cell gets the other.",
            ],
            result: &[
                "Neither cell can be any digit outside the pair, so remove their other digits.",
            ],
            roles: ("the pair", ""),
        },
        NakedTriple => Lesson {
            setup: &[
                "Find three cells in one row, column or box that between them fit only three digits.",
            ],
            logic: &[
                "Each of the cells fits two or three of those digits; a cell doesn't have to fit all three.",
                "The three cells need three different digits, and only those three digits fit them.",
                "So the triple uses up all three digits, one in each cell.",
            ],
            result: &["No other cell in that row, column or box can be any of the three digits."],
            roles: ("the triple", ""),
        },
        HiddenTriple => Lesson {
            setup: &[
                "In a row, column or box, find three digits that between them fit in only three cells.",
            ],
            logic: &[
                "Each of the digits fits in two or three of those cells; a digit doesn't have to fit all three.",
                "Each of the three digits must go in one of the three cells, and no two of the digits can share a cell.",
                "So the triple fills all three cells, one digit in each.",
            ],
            result: &[
                "Those three cells can't be any digit outside the triple, so remove their other digits.",
            ],
            roles: ("the triple", ""),
        },
        NakedQuad => Lesson {
            setup: &[
                "Find four cells in one row, column or box that between them fit only four digits.",
            ],
            logic: &[
                "Each of the cells fits two, three or four of those digits; a cell doesn't have to fit all four.",
                "The four cells need four different digits, and only those four digits fit them.",
                "So the quad uses up all four digits, one in each cell.",
            ],
            result: &["No other cell in that row, column or box can be any of the four digits."],
            roles: ("the quad", ""),
        },
        HiddenQuad => Lesson {
            setup: &[
                "In a row, column or box, find four digits that between them fit in only four cells.",
            ],
            logic: &[
                "Each of the digits fits in two, three or four of those cells; a digit doesn't have to fit all four.",
                "Each of the four digits must go in one of the four cells, and no two of the digits can share a cell.",
                "So the quad fills all four cells, one digit in each.",
            ],
            result: &[
                "Those four cells can't be any digit outside the quad, so remove their other digits.",
            ],
            roles: ("the quad", ""),
        },
        XWing => Lesson {
            setup: &[
                "Find two rows where a digit fits in exactly two cells each.",
                "Check that the two rows' cells lie in the same two columns. Then the four cells are the corners of a rectangle.",
            ],
            logic: &[
                "Each row must hold the digit in one of its two corners.",
                "If the top row holds the digit in the left column, the bottom row can't also hold it there, because a column holds the digit only once, so the bottom row holds the digit in the right column.",
                "If the top row holds the digit in the right column, the bottom row holds the digit in the left column, for the same reason.",
                "Either way, the digit fills two opposite corners, so each of the two columns holds the digit in one of the two rows.",
            ],
            result: &[
                "No other cell in those two columns, outside the two rows, can be the digit.",
                "It works the same with rows and columns swapped: two columns where a digit fits only in the same two rows clear it from the rest of those rows.",
            ],
            roles: ("corners", ""),
        },
        Skyscraper => Lesson {
            setup: &[
                "Find two rows where a digit fits in exactly two cells each.",
                "One cell of the first row and one cell of the second row must lie in the same column: those two cells are the base.",
                "The other two cells are the tops. They must not share a column, or the four cells would be an X-Wing.",
            ],
            logic: &[
                "The two base cells share a column, so at most one of them is the digit.",
                "In each row, if the base cell isn't the digit, the top is, because the row must hold the digit in one of its two cells.",
                "At least one base cell isn't the digit, so at least one of the tops is.",
            ],
            result: &[
                "Any cell that sees both tops can't be the digit.",
                "It works the same with rows and columns swapped: two columns, with a base whose two cells share a row.",
            ],
            roles: ("tops", "base"),
        },
        TwoStringKite => Lesson {
            setup: &[
                "Find a row and a column where a digit fits in exactly two cells each.",
                "One of the row's two cells and one of the column's two cells must lie in the same box, without being the same cell: those two cells are the knot, and the other two are the ends.",
            ],
            logic: &[
                "The two knot cells share a box, so at most one of them is the digit.",
                "If the row's knot cell isn't the digit, the row's end is. If the column's knot cell isn't the digit, the column's end is.",
                "At least one knot cell isn't the digit, so at least one of the ends is.",
            ],
            result: &["Any cell that sees both ends can't be the digit."],
            roles: ("ends", "knot"),
        },
        Crane => Lesson {
            setup: &[
                "Find a box where a digit fits in exactly two cells.",
                "Then find a row that doesn't pass through the box, where the digit also fits in exactly two cells.",
                "One of the box's two cells must share a column with one of the row's two cells: those two cells are the hinge, and the other two are the ends.",
            ],
            logic: &[
                "The two hinge cells share a column, so at most one of them is the digit.",
                "If the box's hinge cell isn't the digit, the box's end is. If the row's hinge cell isn't the digit, the row's end is.",
                "At least one hinge cell isn't the digit, so at least one of the ends is.",
            ],
            result: &[
                "Any cell that sees both ends can't be the digit.",
                "It works the same with a column in place of the row: then the two hinge cells share a row.",
            ],
            roles: ("ends", "hinge"),
        },
        EmptyRectangle => Lesson {
            setup: &[
                "Find a box where a digit fits only in one row and one column of the box: call them the box's row and the box's column. The box's other four cells, where the digit doesn't fit, are the empty rectangle.",
                "The digit must fit somewhere in the box's row outside the box's column, and somewhere in the box's column outside the box's row.",
                "Outside the box, find a column that doesn't pass through it, where the digit fits in exactly two cells: the near cell, in the box's row, and the far cell, outside the box's three rows.",
            ],
            logic: &[
                "If the near cell is the digit, the box can't hold the digit in the box's row, so the box holds it in the box's column, and no cell of that column outside the box can be the digit.",
                "If instead the far cell is the digit, no other cell in the far cell's row can be the digit.",
                "One of the near and far cells is the digit, so one of these two cases holds, and a cell that both cases rule out can't be the digit.",
            ],
            result: &[
                "Both cases rule out the cell where the far cell's row meets the box's column, so remove the digit from it.",
                "It works the same with a row in place of the column, swapping rows and columns throughout.",
            ],
            roles: ("near and far", "the box"),
        },
        XYWing => Lesson {
            setup: &[
                "Find a cell where only two digits fit: the pivot. Call the pivot's digits X and Y.",
                "Find two cells that the pivot sees, the pincers, where only two digits fit each: X and a third digit, Z, in one pincer, and Y and Z in the other.",
                "The pincers don't need to see each other.",
            ],
            logic: &[
                "If the pivot is X, the pincer with X sees it, so that pincer can't be X and must be Z.",
                "If the pivot is Y, the pincer with Y can't be Y, for the same reason, so it must be Z.",
                "The pivot is X or Y, so either way one of the pincers is Z.",
            ],
            result: &["Any cell that sees both pincers can't be Z."],
            roles: ("third digit", "pivot's digits"),
        },
        UniqueRectangle1 => Lesson {
            setup: &[
                "Find four empty cells at the corners of a rectangle: in two rows, two columns and exactly two boxes.",
                "Three of the corners fit only the same two digits: they are the floor. The fourth corner fits those two digits and at least one more.",
            ],
            logic: &[
                "Suppose each of the four corners held one of those two digits. Corners in the same row or column see each other, so each row and each column of the rectangle would hold one of each digit.",
                "Because the corners lie in exactly two boxes, each box holds two corners that share a row or column, so each box would hold one of each digit too.",
                "Swapping the two digits in all four corners would then leave every row, column and box correct, and give the puzzle a second solution, but a proper puzzle has only one.",
                "That is what the two boxes are for: in four boxes, a box holding a single corner might already hold the other digit elsewhere, and the swap would put that digit in the box twice.",
                "So the four corners can't all hold those two digits, and since the floor can only hold those two, the fourth corner can't be either of them.",
            ],
            result: &["Remove both of the two digits from the fourth corner."],
            roles: ("", "floor"),
        },
        UniqueRectangle2 => Lesson {
            setup: &[
                "Find four corners as in the first Unique Rectangle: empty cells in two rows, two columns and exactly two boxes, all fitting the same two digits.",
                "Two corners side by side, in one row or column, fit only those two digits: they are the floor.",
                "The other two corners, the roof, each fit exactly one extra digit besides the two, and it is the same extra digit in both.",
            ],
            logic: &[
                "If neither roof corner were the extra digit, all four corners would hold only the two digits, and the two digits could be swapped for a second solution.",
                "A proper puzzle has only one solution, so at least one roof corner is the extra digit.",
            ],
            result: &["Any cell that sees both roof corners can't be the extra digit."],
            roles: ("extra digit", "floor"),
        },
        UniqueRectangle3 => Lesson {
            setup: &[
                "Find four corners as in the first Unique Rectangle, with a floor of two corners side by side that fit only the two digits.",
                "Both roof corners fit extra digits besides the two. Their extra digits may differ, and each may have more than one.",
                "In a row, column or box that holds both roof corners, find one, two or three other cells whose digits, together with the roof's extra digits, come to exactly one more digit than there are cells.",
            ],
            logic: &[
                "If neither roof corner were one of its extra digits, all four corners would hold only the two digits, and the puzzle would have a second solution.",
                "So at least one roof corner is an extra digit, and the two roof corners act like a single cell that fits only their extra digits.",
                "The cells you found, plus the roof counted as one cell, fit only as many digits as there are cells. They form a naked subset, like a naked pair, triple or quad.",
            ],
            result: &[
                "No other cell in that row, column or box can be any of the naked subset's digits.",
            ],
            roles: ("naked subset", "floor"),
        },
        UniqueRectangle4 => Lesson {
            setup: &[
                "Find four corners as in the first Unique Rectangle, with a floor of two corners side by side that fit only the two digits.",
                "Then find a row, column or box that holds both roof corners, where one of the two digits fits only in the roof corners. Call that digit X, and the other digit Y.",
            ],
            logic: &[
                "X must go in one of the roof corners, because they are the only cells in that row, column or box where X fits.",
                "If either roof corner were Y, the roof would hold X and Y, all four corners would hold only the two digits, and the puzzle would have a second solution.",
            ],
            result: &["So neither roof corner can be Y: remove Y from both roof corners."],
            roles: ("roof", "floor"),
        },
        HiddenRectangle => Lesson {
            setup: &[
                "Find four corners as in the first Unique Rectangle: empty cells in two rows, two columns and exactly two boxes, all fitting the same two digits.",
                "One corner fits only those two digits: it is the floor. Look at the corner diagonally opposite the floor.",
                "In the opposite corner's row, one of the two digits fits only in the opposite corner and the rectangle's corner beside it. Call it the digit X, and the other digit Y.",
                "In the opposite corner's column, the digit X also fits only in the opposite corner and the rectangle's corner above or below it.",
            ],
            logic: &[
                "Suppose the opposite corner were Y. Then it isn't the digit X, so the digit X must go in the corner beside it, the only other cell in that row where X fits.",
                "For the same reason, the digit X must go in the corner above or below the opposite corner, the only other cell in that column where X fits.",
                "The floor shares a row with one of those two corners and a column with the other, so it sees both and can't be the digit X. The floor fits only X and Y, so it would be Y.",
                "Then the floor and the opposite corner would be Y, and the other two corners X. Each of the rectangle's two rows, two columns and two boxes would hold one X and one Y, as in the first Unique Rectangle.",
                "Some corners fit other digits too, but that makes no difference: swapping X and Y in the four corners would still give the puzzle a second solution, and a proper puzzle has only one.",
            ],
            result: &[
                "So the opposite corner can't be Y: remove Y from it. It may still be X, or any other digit that fits it.",
            ],
            roles: ("digit X", "floor"),
        },
        Swordfish => Lesson {
            setup: &[
                "Find three rows where a digit fits in only two or three cells each.",
                "Check that the cells where it fits in those rows all lie in the same three columns. A row doesn't have to use all three columns.",
            ],
            logic: &[
                "Each of the three rows must hold the digit in one of those three columns.",
                "A column holds the digit only once, so no two of the rows can hold it in the same column: the three rows hold it in three different columns.",
                "So each of the three columns holds the digit in one of the three rows, as in an X-Wing.",
            ],
            result: &[
                "No other cell in those three columns, outside the three rows, can be the digit.",
                "It works the same with rows and columns swapped: three columns where a digit fits only in the same three rows clear it from the rest of those rows.",
            ],
            roles: ("where it fits", ""),
        },
        XYZWing => Lesson {
            setup: &[
                "Find a pivot where exactly three digits fit, and call them X, Y and Z.",
                "Find two pincers that the pivot sees: one where only X and Z fit, and one where only Y and Z fit. Z, fitting all three cells, is the shared digit; X and Y are the other digits.",
            ],
            logic: &[
                "If the pivot is X, the pincer with X can't be X, so it is Z.",
                "If the pivot is Y, the pincer with Y can't be Y, so it is Z.",
                "If the pivot is Z, the pivot itself is Z.",
                "So whichever digit the pivot is, one of the three cells is Z.",
            ],
            result: &[
                "Any cell that sees the pivot and both pincers can't be Z. Unlike in the XY-Wing, it must see the pivot too, because the pivot may be the one that is Z.",
            ],
            roles: ("shared digit", "other digits"),
        },
        WWing => Lesson {
            setup: &[
                "Find two cells where only the same two digits fit, and that don't see each other. They are the ends.",
                "Pick one of the two digits as the bridge digit, X, and call the other digit Y.",
                "Find a row, column or box where X fits in exactly two cells, one seeing each end. These two cells are the bridge.",
            ],
            logic: &[
                "If one end is X, the bridge cell it sees can't be X, so the other bridge cell is X.",
                "Then the other end, which sees that bridge cell, can't be X, so it is Y.",
                "So if either end is X, the other end is Y. And if neither end is X, both are Y.",
                "Either way, at least one end is Y.",
            ],
            result: &["Any cell that sees both ends can't be Y."],
            roles: ("other digit", "bridge digit"),
        },
        FinnedXWing => Lesson {
            setup: &[
                "Find two rows where a digit fits only in the same two columns, apart from one or more extra cells that all lie in one box.",
                "The extra cells are the fins, and the box they lie in is the fins' box. The cells in the two columns are the fish cells.",
            ],
            logic: &[
                "If no fin is the digit, the fish cells act as an X-Wing, so no other cell in the two columns, outside the two rows, can be the digit.",
                "If a fin is the digit, no other cell in the fins' box can be the digit.",
                "One of these two cases holds, so a cell that both cases rule out can't be the digit.",
            ],
            result: &[
                "Both cases rule out the cells of the two columns that lie inside the fins' box but outside the two rows, so remove the digit from them.",
                "It works the same with rows and columns swapped.",
                "A row may have just one fish cell besides its fins. The pattern is then called a sashimi X-Wing, and the reasoning is the same.",
            ],
            roles: ("fish cells", "fins"),
        },
        RemotePair => Lesson {
            setup: &[
                "Find a cluster of four or more cells where only the same two digits fit, joined up by seeing each other: you can get from any cell of the cluster to any other, one cell it sees at a time.",
            ],
            logic: &[
                "Two cells of the cluster that see each other can't be the same digit, so one is each digit.",
                "Colour one cell of the cluster A. Colour the cluster's cells that it sees B, the cluster's cells that those see A, and so on, until the whole cluster is coloured.",
                "Cells that see each other always get different colours, so every colour A cell is one of the two digits, and every colour B cell is the other.",
            ],
            result: &[
                "A cell outside the cluster that sees both a colour A cell and a colour B cell sees both digits, so it can't be either of them.",
            ],
            roles: ("colour A", "colour B"),
        },
        SimpleColouring => Lesson {
            setup: &[
                "Pick a digit, and find the rows, columns and boxes where it fits in exactly two cells. In each of them, call the two cells partners.",
                "A cell can have a partner in its row, in its column and in its box, so partners join up into a cluster: from any cell of the cluster you can reach any other, one partner at a time.",
                "Find a cluster of three or more cells.",
            ],
            logic: &[
                "Of two partners, exactly one is the digit.",
                "Colour the cluster as in the Remote Pair: one cell A, its partners B, their partners A, and so on.",
                "Partners always get different colours, so either every colour A cell is the digit and no colour B cell is, or the other way round.",
            ],
            result: &[
                "A cell outside the cluster that sees both a colour A cell and a colour B cell can't be the digit, because one of those two cells is the digit.",
                "Also look for two cells of the same colour that see each other. That colour can't be the digit, or both cells would be, so remove the digit from every cell of that colour.",
            ],
            roles: ("colour A", "colour B"),
        },
        BugPlusOne => Lesson {
            setup: &[
                "Look for a board where every empty cell fits exactly two digits, except one cell that fits three: the three-way cell.",
                "Check that in every row, column and box, each digit not yet placed there fits in exactly two cells.",
                "The one exception is one digit of the three-way cell, call it X, which fits in three cells of each of the three-way cell's row, column and box.",
            ],
            logic: &[
                "Suppose the three-way cell weren't X. Removing X from it would leave every empty cell fitting exactly two digits, and every digit fitting exactly twice in each row, column and box.",
                "Such a board is called a BUG, short for bivalue universal grave. In any solution of a BUG, switching every empty cell to its other digit gives a second solution.",
                "That is because in each row, column and box, each digit moves from one of its two cells to the other, so it still appears there exactly once.",
            ],
            result: &[
                "A proper puzzle has only one solution, so the three-way cell must be X: place X in it.",
            ],
            roles: ("three-way cell", ""),
        },
        BugPlusN => Lesson {
            setup: &[
                "Look for a board where every empty cell fits exactly two digits, except one to four cells that fit three digits or more. Call these the wide cells.",
                "From each wide cell, set aside digits until it fits only two: one from a cell that fits three, two from a cell that fits four, and so on. These are the extra digits.",
                "There must be two or more extra digits. A lone extra digit would simply go in its cell.",
                "Choose the extra digits so that what's left is a BUG: in every row, column and box, each digit not yet placed there fits in exactly two cells.",
                "To find them, look at the rows, columns and boxes of the wide cells. In each, setting the extra digits aside must leave each digit not yet placed there fitting exactly two cells. So a digit that fits three cells there is an extra digit in one of the cells where it fits, a digit that fits four cells is an extra digit in two of them, and so on, and a digit that fits two cells is an extra digit in none of them. Only wide cells have extra digits.",
                "In a row, column or box that holds two or more wide cells, the counts can leave a choice: a digit that fits three cells there, two of them wide cells, could be an extra digit of either of those two.",
                "So also look at a row, column or box that holds just one wide cell. There, that cell is the only one with extra digits, so its extra digits are exactly the digits that fit three cells there.",
                "A wide cell may share its row, its column and its box with other wide cells, so none of those three holds it alone. Find one of the three where the extra digits of every other wide cell there are already known, and set those extra digits aside. There this cell is the only one with extra digits left, so its extra digits are exactly the digits that still fit three cells there.",
            ],
            logic: &[
                "Suppose no extra digit went in its cell. Then every empty cell would be one of the two digits left in it, so the puzzle's solution would also be a solution of the BUG that is left.",
                "In a BUG, switching every empty cell to its other digit turns one solution into a second one, but a proper puzzle has only one. So at least one extra digit goes in its cell. Not every extra digit has to go in its cell.",
            ],
            result: &[
                "If an extra digit goes in its cell, that cell can't be any of its other digits, and no cell that sees its cell can be the extra digit. That is what the extra digit rules out.",
                "Which extra digit goes in its cell isn't known, so look for a cell, and a digit in it, that every extra digit rules out. Whichever extra digit goes in its cell, the cell you found can't be the digit you found: remove the digit from that cell.",
                "When there are just two extra digits, different ones, in two wide cells that see each other, call the first cell's extra digit X and the second cell's extra digit Y. At least one of them goes in its cell.",
                "If X goes in the first cell, the first cell isn't Y. If Y goes in the second cell, the first cell isn't Y either, because the first cell sees the second cell.",
                "Either way the first cell isn't Y: remove Y from the first cell if it fits there.",
                "For the same reason the second cell isn't X: remove X from the second cell if it fits there. Often only one of the two cells fits the other cell's extra digit, so only that cell loses a digit.",
                "When the extra digits all come from one wide cell, which then fits four digits or more, that cell must be one of them: remove its other digits.",
                "When the extra digits are all the same digit, call it X, one of their cells is X: remove X from every cell that sees all of their cells.",
            ],
            roles: ("extra digit", ""),
        },
        Jellyfish => Lesson {
            setup: &[
                "Find four rows where a digit fits in only two, three or four cells each.",
                "Check that the cells where it fits in those rows all lie in the same four columns. A row doesn't have to use all four columns.",
            ],
            logic: &[
                "Each of the four rows must hold the digit in one of those four columns.",
                "A column holds the digit only once, so no two of the rows can hold it in the same column: the four rows hold it in four different columns.",
                "So each of the four columns holds the digit in one of the four rows, as in an X-Wing or a Swordfish.",
            ],
            result: &[
                "No other cell in those four columns, outside the four rows, can be the digit.",
                "It works the same with rows and columns swapped: four columns where a digit fits only in the same four rows clear it from the rest of those rows.",
            ],
            roles: ("where it fits", ""),
        },
        FinnedSwordfish => Lesson {
            setup: &[
                "This is a finned X-Wing grown to three rows: find three rows where a digit fits only in the same three columns, apart from fins that all lie in one box.",
            ],
            logic: &[
                "The reasoning is the finned X-Wing's. If no fin is the digit, the fish cells act as a Swordfish, so no other cell in the three columns, outside the three rows, can be the digit.",
                "If a fin is the digit, no other cell in the fins' box can be the digit.",
            ],
            result: &[
                "Both cases rule out the cells of the three columns that lie inside the fins' box but outside the three rows, so remove the digit from them.",
                "It works the same with rows and columns swapped.",
                "A row may have just one fish cell besides its fins. The pattern is then called a sashimi Swordfish, and the reasoning is the same.",
            ],
            roles: ("fish cells", "fins"),
        },
        WXYZWing => Lesson {
            setup: &[
                "Find a pivot and three cells it sees; the three cells don't need to see each other. Together, the pivot and the three cells are the wing.",
                "The wing's four cells must between them fit exactly four digits, each cell fitting two, three or four of them.",
                "For three of the four digits, every cell of the wing that fits the digit must see every other cell of the wing that fits it. These are the locked digits.",
                "The fourth digit is the loose digit. It fits two or more cells of the wing, and those cells don't need to see each other.",
            ],
            logic: &[
                "A locked digit can be in at most one cell of the wing, because its cells all see each other.",
                "So the three locked digits can fill at most three of the wing's four cells.",
                "The wing's cells fit only the four digits, so at least one of them must be the loose digit.",
            ],
            result: &[
                "A cell outside the wing that sees every cell of the wing where the loose digit fits, the pivot included if the loose digit fits it, can't be the loose digit.",
            ],
            roles: ("loose digit", "locked digits"),
        },
        FinnedJellyfish => Lesson {
            setup: &[
                "This is a finned X-Wing grown to four rows: find four rows where a digit fits only in the same four columns, apart from fins that all lie in one box.",
            ],
            logic: &[
                "The reasoning is the finned X-Wing's. If no fin is the digit, the fish cells act as a Jellyfish, so no other cell in the four columns, outside the four rows, can be the digit.",
                "If a fin is the digit, no other cell in the fins' box can be the digit.",
            ],
            result: &[
                "Both cases rule out the cells of the four columns that lie inside the fins' box but outside the four rows, so remove the digit from them.",
                "It works the same with rows and columns swapped.",
                "A row may have just one fish cell besides its fins. The pattern is then called a sashimi Jellyfish, and the reasoning is the same.",
            ],
            roles: ("fish cells", "fins"),
        },
        ExtendedRectangle => Lesson {
            setup: &[
                "Find six empty cells in two rows that pass through the same three boxes, one cell above the other in each box. These are the six cells.",
                "Five of the six cells fit only three digits between them: these are the three digits. The sixth cell fits one or more of the three digits and at least one extra digit.",
            ],
            logic: &[
                "Suppose the six cells held only the three digits. The three cells in each row see each other, so each row would hold each of the three digits once there.",
                "Now swap the digits of the two cells in each box, so that each cell takes the digit of the cell above or below it. Each row then holds the other row's digits, which are the same three digits, so each row still holds each of them once.",
                "Because the two rows pass through the same three boxes, each column and each box holding any of the six cells holds two of them, one in each row. So each still holds the same two digits, only traded between its two cells.",
                "The swap would leave every row, column and box correct and give the puzzle a second solution, as with the Unique Rectangle, but a proper puzzle has only one. So the six cells can't hold only the three digits.",
            ],
            result: &[
                "The five cells fit only the three digits, so if the sixth cell were one of them too, the six cells would hold only the three digits. So the sixth cell can't be any of the three digits: remove them from it.",
                "The six cells may instead fit four digits between them, where one digit, the extra digit, fits two or more of the cells, and the other three are the three digits.",
                "Then one of the cells where the extra digit fits must be the extra digit, or the six cells would hold only the three digits. No cell that sees all of those cells can be the extra digit.",
                "It works the same with rows and columns swapped: two columns that pass through the same three boxes, one cell beside the other in each box.",
            ],
            roles: ("extra digit", "three digits"),
        },
        UniqueLoop => Lesson {
            setup: &[
                "Find six or eight empty cells that all fit the same two digits and can be joined in a closed loop: going from cell to cell, each cell sees the next, and the last cell sees the first. These cells are the loop.",
                "Check that every row, column and box holding cells of the loop holds exactly two of them.",
                "All the cells of the loop but one fit only the two digits. That one cell fits at least one extra digit too.",
            ],
            logic: &[
                "Suppose every cell of the loop held one of the two digits. A row, column or box holding loop cells holds exactly two, which see each other, so it would hold one of each digit.",
                "Swapping the two digits in every cell of the loop would still leave one of each in each of those rows, columns and boxes, and change nothing else. So the puzzle would have a second solution, as with the Unique Rectangle, but a proper puzzle has only one.",
            ],
            result: &[
                "The other cells of the loop fit only the two digits, so if the cell with the extra digit were one of them too, every cell of the loop would hold one of the two digits. So that cell can't be either of the two digits: remove both from it.",
                "The loop may instead have two or more cells that each fit the two digits and one extra digit, the same extra digit in each, while every other cell of the loop fits only the two digits.",
                "Then one of the cells with the extra digit must be the extra digit, or every cell of the loop would hold one of the two digits. No cell that sees all of the cells with the extra digit can be the extra digit.",
            ],
            roles: ("extra digit", "loop"),
        },
        XChain => Lesson {
            setup: &[
                "Pick a digit, and find a chain of cells where it fits. The first and last cells of the chain are its ends.",
            ],
            logic: &[
                "Each cell of the chain is joined to the next by a link. A strong link joins the only two cells where the digit fits in some row, column or box: if one of them isn't the digit, the other is.",
                "A weak link joins two cells that see each other: if one of them is the digit, the other isn't.",
                "Along the chain the links alternate between strong and weak, starting and ending with a strong link, and no cell is used twice.",
                "Suppose one end isn't the digit. Its strong link makes the next cell the digit, the weak link after that makes the following cell not the digit, and so on, until the last strong link makes the other end the digit.",
                "So at least one of the two ends is the digit.",
            ],
            result: &[
                "Any cell outside the chain that sees both ends can't be the digit, just as in the Skyscraper, the Kite and the Crane, which are X-Chains of three links.",
            ],
            roles: ("ends", "chain"),
        },
        GroupedXChain => Lesson {
            setup: &[
                "Pick a digit. A group is every cell where the digit fits in one box and one row or column, when there are two or three of them.",
                "A group counts as the digit when one of its cells is the digit, and as not the digit when none of them is.",
                "Find a chain as in the X-Chain, except that a link may join a group in place of a single cell, and at least one group is in the chain. The first and last cells or groups of the chain are its ends.",
            ],
            logic: &[
                "A strong link joins two cells or groups that between them are every cell where the digit fits in some row, column or box: if one of them isn't the digit, the other is.",
                "A weak link joins two cells or groups where every cell of one sees every cell of the other: if one of them is the digit, the other isn't.",
                "No cell is used twice, so the chain works as in the X-Chain: at least one of the two ends is the digit.",
            ],
            result: &[
                "Any cell outside the chain that sees every cell of both ends can't be the digit.",
                "A cell that sees only some cells of a group at an end keeps the digit, because the digit could be in a cell of the group that it doesn't see.",
            ],
            roles: ("ends", "chain"),
        },
        Medusa => Lesson {
            setup: &[
                "A candidate is one digit in one cell where it fits. It is true if the cell turns out to be that digit, and false if not.",
                "Two kinds of strong link join candidates: a digit in two partner cells, as in Simple Colouring, and the only two digits that fit a cell. Of two candidates joined this way, exactly one is true.",
                "Strong links join candidates up into a cluster, as partners did in Simple Colouring, but now a cluster can pass from one digit to another inside a cell. Find a cluster on two or more digits.",
            ],
            logic: &[
                "Colour the cluster as in Simple Colouring: one candidate colour A, the candidates joined to it colour B, the ones joined to those colour A, and so on.",
                "Either every colour A candidate is true and every colour B candidate false, or the other way round.",
            ],
            result: &[
                "A candidate outside the cluster, an outside candidate, sees a colour when its own cell holds a candidate of that colour, or when it sees a cell where its digit has that colour.",
                "Suppose colour A is true. An outside candidate that sees colour A then sees a true candidate: one in the outside candidate's own cell, which makes that cell another digit, or one of the same digit in a cell the outside candidate sees. Either way the outside candidate is false.",
                "If colour B is true instead, the same holds for colour B. So an outside candidate that sees both colours is false either way: remove it.",
                "Also look for one colour twice in a cell, or one digit with the same colour in two cells that see each other. That colour can't be true, or a cell would hold two digits or a row, column or box would hold the digit twice, so remove every candidate of that colour.",
            ],
            roles: ("colour A", "colour B"),
        },
        XYChain => Lesson {
            setup: &[
                "Find a chain of cells that each fit only two digits, where each cell sees the next.",
                "Choose a digit X in the first cell. The first cell's other digit must also fit the second cell, the second cell's remaining digit must fit the third cell, and so on to the last cell.",
                "Call the last cell's remaining digit Y. The ends of the chain are X in the first cell and Y in the last cell.",
            ],
            logic: &[
                "Suppose the first cell isn't X. Then the first cell is its other digit: a cell's only two digits form a strong link.",
                "The second cell sees the first cell and fits that digit too, so the second cell isn't that digit, and is its remaining digit: each step from one cell to the next is a weak link.",
                "The same happens at every cell down the chain, until the last cell is Y. So the first cell is X, or the last cell is Y.",
            ],
            result: &[
                "If X and Y are the same digit, any cell that sees both end cells can't be that digit.",
                "If X and Y are different digits and the two end cells see each other, the first cell can't be Y, and the last cell can't be X.",
                "That is because if the first cell were Y, it wouldn't be X, so the last cell would be Y too, but the end cells see each other and can't both be Y. The same argument, turned round, rules X out of the last cell.",
            ],
            roles: ("ends", "chain"),
        },
        Aic => Lesson {
            setup: &[
                "An alternating inference chain, or AIC, joins candidates. A candidate is one digit in one cell where it fits: it is true if the cell is that digit, and false if not.",
                "Find a chain of candidates whose links alternate strong and weak, starting and ending with a strong link, as in the X-Chain.",
                "The first and last candidates are the ends: call the first end's digit X and the last end's digit Y.",
            ],
            logic: &[
                "A strong link joins two candidates of which at least one is true: a digit in the only two cells where it fits in a row, column or box, as in the X-Chain, or the only two digits that fit a cell, as in the XY-Chain.",
                "A weak link joins two candidates that can't both be true: a digit in two cells that see each other, or, new here, two digits in one cell, since a cell is only one digit.",
                "Suppose the first end is false. Each strong link then makes the next candidate true, and each weak link makes the one after it false, until the last end is true.",
                "So at least one end is true: the first end's cell is X, or the last end's cell is Y.",
            ],
            result: &[
                "If X and Y are the same digit, any cell that sees both end cells can't be that digit.",
                "If X and Y are different digits and the two end cells see each other, the first end's cell can't be Y, and the last end's cell can't be X, for the same reason as in the XY-Chain.",
            ],
            roles: ("ends", "chain"),
        },
        AlsXz => Lesson {
            setup: &[
                "An almost locked set, or ALS, is one to four cells in one row, column or box that between them fit exactly one more digit than there are cells. A single cell where only two digits fit is an ALS too.",
                "Find two ALSs that share no cell, and two digits that both of them fit: the link digit, X, and the Z digit.",
                "For the link digit, every cell of one ALS where X fits must see every cell of the other ALS where X fits.",
            ],
            logic: &[
                "The cells of an ALS share a row, column or box, so no two of them hold the same digit. With one more digit than cells, an ALS that doesn't hold one of its digits holds all the others.",
                "The two ALSs can't both hold X, because an X in one would see an X in the other.",
                "So at least one of them doesn't hold X, and that one holds all its other digits, the Z digit among them. Either way, Z is in one of the two ALSs.",
            ],
            result: &[
                "A cell outside both ALSs that sees all the cells of both ALSs where Z fits can't be Z.",
            ],
            roles: ("Z digit", "link digit"),
        },
        AlsXyWing => Lesson {
            setup: &[
                "Find three ALSs, A, B and C, that share no cells, with two link digits: X joins A to C, and Y joins B to C. C plays the part of an XY-Wing's pivot, and A and B its pincers.",
                "As in the ALS-XZ, every cell of A where X fits must see every cell of C where X fits; the same goes for Y between B and C.",
                "A and B must both fit a Z digit, which is neither X nor Y.",
            ],
            logic: &[
                "C holds every one of its digits but one, so it holds X or Y, or both.",
                "If C holds X, A can't hold X, because every X in A sees every X in C. So A holds all its other digits, the Z digit among them.",
                "If C holds Y, B can't hold Y, for the same reason. So B holds all its other digits, the Z digit among them.",
                "Either way, Z is in A or in B.",
            ],
            result: &[
                "A cell outside all three ALSs that sees all the cells of A and B where Z fits can't be Z.",
            ],
            roles: ("Z digit", "link digits"),
        },
        SueDeCoq => Lesson {
            setup: &[
                "Pick a box and a column that crosses it. Where they meet, find two or three empty cells, the intersection, that between them fit exactly two more digits than there are cells.",
                "Find two helpers with no digit in common, each a cell where only two digits fit, both of them among the intersection's digits.",
                "The column helper lies in the column outside the box, and the box helper lies in the box outside the column.",
            ],
            logic: &[
                "All these cells hold different digits: the intersection's cells share the box and the column, each helper shares the column or the box with the intersection, and the two helpers share no digit.",
                "There are as many of these cells as digits they fit, so each of those digits goes in exactly one of them.",
                "The box helper doesn't fit the column helper's digits, so they go in the column helper or the intersection: either way, they end up in the column.",
                "The column helper doesn't fit the box helper's digits, so they go in the box helper or the intersection: either way, they end up in the box.",
                "The leftover digits, those that fit neither helper, must go in the intersection, which is in both the column and the box.",
            ],
            result: &[
                "No other cell in the column can be one of the column helper's digits or a leftover digit.",
                "No other cell in the box can be one of the box helper's digits or a leftover digit.",
                "It works the same with a row in place of the column.",
            ],
            roles: ("intersection", "helpers"),
        },
        DeathBlossom => Lesson {
            setup: &[
                "Find a stem: a cell where only two or three digits fit. The digits that fit it are the stem digits.",
                "For each stem digit, find a petal: an ALS of one to three cells that fits that digit, where every cell of the petal that fits it sees the stem.",
                "The stem and the petals must share no cells, and every petal must fit the Z digit, a digit the stem doesn't fit.",
            ],
            logic: &[
                "The stem is one of the stem digits. That digit's petal can't hold it, because every cell of the petal where it fits sees the stem.",
                "An ALS that doesn't hold one of its digits holds all the others, so that petal holds the Z digit.",
                "Whichever digit the stem is, one of the petals holds Z.",
            ],
            result: &[
                "A cell outside the stem and the petals that sees all the cells of the petals where Z fits can't be Z.",
            ],
            roles: ("Z digit", "stem digits"),
        },
        AicWithAls => Lesson {
            setup: &[
                "Find a chain as in the AIC that also passes through an ALS, as in ALS-XZ.",
                "In the chain, an ALS digit stands for the cells of the ALS where that digit fits: it is true if one of those cells is that digit, and false if none is.",
                "The first and last candidates or ALS digits of the chain are its ends.",
            ],
            logic: &[
                "Two digits of one ALS have a strong link. If the ALS doesn't hold one of them, its cells fit only as many digits as there are cells, so each of its other digits is in it, and the second digit too.",
                "An ALS digit can also have the strong link a candidate has: if its cells and the cells of one other candidate or ALS digit are all the cells where that digit fits in some row, column or box, one of them holds it.",
                "A weak link joins two candidates or ALS digits of the same digit when every cell of one where the digit fits sees every such cell of the other: if one is true, the other is false.",
                "As in the AIC, if the first end is false, the links make the last end true, so at least one end is true.",
            ],
            result: &[
                "If both ends are the same digit, any cell outside the chain that sees every cell of both ends where the digit fits can't be that digit.",
                "If the ends are candidates on different digits in cells that see each other, each end's cell can't be the other end's digit, as in the AIC.",
            ],
            roles: ("ends", "chain"),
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
        Pointing => "a box where a digit fits only in one row or column",
        Claiming => "a row or column where a digit fits only in one box",
        NakedPair => "two cells where only the same two digits fit",
        HiddenPair => "two digits that fit only the same two cells",
        NakedTriple => "three cells where only three digits fit",
        HiddenTriple => "three digits that fit only the same three cells",
        NakedQuad => "four cells where only four digits fit",
        HiddenQuad => "four digits that fit only the same four cells",
        XWing => "a digit's two cells in two rows or columns form a rectangle",
        Skyscraper => "two rows or columns, two cells each, with a shared base",
        TwoStringKite => "a row and a column, two cells each, tied at a knot",
        Crane => "a box and a row or column, two cells each, joined at a hinge",
        EmptyRectangle => "a box's cells in one row and column, plus near and far cells",
        XYWing => "a two-digit pivot and two pincers sharing a third digit",
        UniqueRectangle1 => "three corners fit only two digits, which the fourth can't be",
        UniqueRectangle2 => "a floor of two digits, and a roof with one extra digit",
        UniqueRectangle3 => "a roof whose extra digits make a naked subset",
        UniqueRectangle4 => "a roof that must hold one digit, so it can't hold the other",
        HiddenRectangle => "the corner opposite the floor, where a digit fits only twice",
        Swordfish => "an X-Wing on three rows and three columns",
        XYZWing => "an XY-Wing whose pivot fits three digits",
        WWing => "two matching two-digit ends joined by a bridge",
        FinnedXWing => "an X-Wing on two rows or columns, plus fins in one box",
        RemotePair => "cells fitting the same two digits, coloured A and B",
        SimpleColouring => "one digit's partners, joined up and coloured A and B",
        BugPlusOne => "every empty cell fits two digits but one fits three",
        BugPlusN => "a BUG once two or more extra digits are set aside",
        Jellyfish => "an X-Wing on four rows and four columns",
        FinnedSwordfish => "a Swordfish on three rows or columns, plus fins in one box",
        WXYZWing => "a pivot and three cells fitting four digits, one loose",
        FinnedJellyfish => "a Jellyfish on four rows or columns, plus fins in one box",
        ExtendedRectangle => "a Unique Rectangle on six cells in two rows or columns",
        UniqueLoop => "a Unique Rectangle on a closed loop of six or eight cells",
        XChain => "one digit's strong and weak links, chained",
        GroupedXChain => "an X-Chain whose links may also join groups of cells",
        Medusa => "Simple Colouring across a cell's two digits as well",
        XYChain => "a chain of cells that each fit only two digits",
        Aic => "strong and weak links across cells and digits",
        AlsXz => "two ALSs joined by a link digit",
        AlsXyWing => "three ALSs joined by two link digits",
        SueDeCoq => "where a box meets a row or column, digits split between them",
        DeathBlossom => "a stem cell with a petal for each of its digits",
        AicWithAls => "an AIC that may pass through an almost locked set",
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

    fn words_of(s: &str) -> impl Iterator<Item = String> + '_ {
        s.split(|c: char| !c.is_alphanumeric() && c != '\'')
            .map(str::to_lowercase)
    }

    #[test]
    fn every_step_is_a_plain_sentence() {
        for &t in Technique::ALL {
            for s in lesson(t).steps() {
                assert!(!s.is_empty() && s == s.trim(), "{t:?}: {s:?}");
                assert!(s.ends_with('.'), "{t:?}: {s}");
                assert!(
                    !s.contains(|c: char| c.is_ascii_digit()),
                    "{t:?} has a numeral: {s}"
                );
                assert!(!s.contains('…'), "{t:?}: {s}");
            }
        }
    }

    #[test]
    fn no_lesson_says_house_or_spots() {
        for &t in Technique::ALL {
            for s in lesson(t).steps() {
                for w in words_of(s) {
                    assert!(
                        !["house", "houses", "spot", "spots"].contains(&w.as_str()),
                        "{t:?}: {s}"
                    );
                }
            }
        }
    }

    #[test]
    fn each_term_is_explained_where_the_path_first_meets_it() {
        // (words that use the term, what its first lesson must say)
        let terms: [(&[&str], &str); 6] = [
            (&["see", "sees", "seeing"], "same row, column or box"),
            (&["als", "alss"], "almost locked set"),
            (&["strong"], "strong link"),
            (&["cluster", "clusters"], "joined up"),
            (&["group", "groups"], "one box and one row or column"),
            (&["loop", "loops"], "closed loop"),
        ];
        for (uses, says) in terms {
            let first = Technique::ALL.iter().find(|&&t| {
                words_of(&lesson(t).steps().join(" ")).any(|w| uses.contains(&w.as_str()))
            });
            if let Some(&t) = first {
                let text = lesson(t).steps().join(" ").to_lowercase();
                assert!(
                    text.contains(says),
                    "{t:?} is the first to use {uses:?} but never says {says:?}"
                );
            }
        }
    }

    #[test]
    fn medusa_spells_out_both_colour_cases() {
        // The trap splits on which colour is true: each case gets its own
        // sentence, and the step after says what they share.
        let result = lesson(Technique::Medusa).result;
        assert!(
            result
                .iter()
                .any(|s| s.starts_with("Suppose colour A is true.")),
            "{result:?}"
        );
        assert!(
            result
                .iter()
                .any(|s| s.starts_with("If colour B is true instead")),
            "{result:?}"
        );
    }

    #[test]
    fn every_role_is_named_in_its_lesson() {
        for &t in Technique::ALL {
            let l = lesson(t);
            let text = l.steps().join(" ").to_lowercase();
            for role in [l.roles.0, l.roles.1].into_iter().filter(|r| !r.is_empty()) {
                assert!(
                    text.contains(&role.to_lowercase()),
                    "{t:?}: the steps never say {role:?}"
                );
                assert!(
                    role.chars().count() <= 17,
                    "{t:?}: {role:?} is too long for the terminal's legend"
                );
            }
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
