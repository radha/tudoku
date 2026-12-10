//! The techniques library: every strategy the tutor knows, laid out by
//! level in `Technique::ALL`'s order, easiest first, to read like a short
//! course or to look a name up.

use crate::deal::{Difficulty, level_of};
use crate::logic::Technique;

/// What the library shows in place of the title menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Library {
    /// Every technique, by level, with `at` highlighted.
    Map { at: Technique },
    /// The tutor's explanation of `at`, its worked example at `stage`.
    Lesson { at: Technique, stage: u8 },
}

/// `level`'s techniques, easiest first: one column of the map.
///
/// `Technique::ALL` runs level by level, so a column is one stretch of it.
pub fn column(level: Difficulty) -> &'static [Technique] {
    let all = Technique::ALL;
    let end = all.partition_point(|&t| level_of(t) <= level);
    &all[column_start(level)..end]
}

/// The index in `Technique::ALL` of `level`'s first technique.
fn column_start(level: Difficulty) -> usize {
    Technique::ALL.partition_point(|&t| level_of(t) < level)
}

/// Where the map's arrows go from `at`: `dr` rows within its column, or
/// `dc` columns across, keeping the row where the next column has one and
/// taking its last technique where it's shorter. Nothing wraps.
pub fn map_move(at: Technique, dr: i8, dc: i8) -> Technique {
    let level = level_of(at);
    let row = at as usize - column_start(level);
    let col = step(level.index(), dc, Difficulty::ALL.len());
    let techniques = column(Difficulty::ALL[col]);
    let row = if col == level.index() {
        step(row, dr, techniques.len())
    } else {
        row.min(techniques.len() - 1)
    };
    techniques[row]
}

/// The technique `delta` places from `at` in `Technique::ALL`, crossing
/// levels, stopping at the first and the last.
pub fn turn(at: Technique, delta: i8) -> Technique {
    let i = place(at) - 1;
    Technique::ALL[step(i, delta, Technique::ALL.len())]
}

/// `at`'s place in the whole list, counting from 1.
pub fn place(at: Technique) -> usize {
    at as usize + 1
}

/// `i` moved by `delta`, kept within `0..len`.
fn step(i: usize, delta: i8, len: usize) -> usize {
    i.saturating_add_signed(isize::from(delta)).min(len - 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Technique::*;

    #[test]
    fn columns_hold_every_technique_once_by_level() {
        let counts: Vec<usize> = Difficulty::ALL.iter().map(|&d| column(d).len()).collect();
        assert_eq!(counts, [3, 6, 13, 14, 10]);
        let all: Vec<Technique> = Difficulty::ALL
            .iter()
            .flat_map(|&d| column(d).iter().copied())
            .collect();
        assert_eq!(all, Technique::ALL);
        assert_eq!(column(Difficulty::Hard)[3], Skyscraper);
    }

    #[test]
    fn up_and_down_stay_in_the_column_and_stop_at_its_ends() {
        assert_eq!(map_move(Skyscraper, 1, 0), TwoStringKite);
        assert_eq!(map_move(Skyscraper, -1, 0), XWing);
        assert_eq!(map_move(UniqueRectangle4, 1, 0), HiddenRectangle);
        assert_eq!(
            map_move(HiddenRectangle, 1, 0),
            HiddenRectangle,
            "no falling into Master"
        );
        assert_eq!(
            map_move(UniqueLoop, 1, 0),
            UniqueLoop,
            "no falling into Zen"
        );
        assert_eq!(
            map_move(NakedQuad, -1, 0),
            NakedQuad,
            "no climbing into Medium"
        );
        assert_eq!(map_move(FullHouse, -1, 0), FullHouse);
    }

    #[test]
    fn left_and_right_keep_the_row_or_take_the_last() {
        assert_eq!(map_move(Skyscraper, 0, -1), HiddenPair, "row 4 to row 4");
        assert_eq!(map_move(Skyscraper, 0, 1), FinnedXWing);
        // Master's row 12 to Hard, which has 13.
        assert_eq!(map_move(FinnedJellyfish, 0, -1), UniqueRectangle4);
        assert_eq!(map_move(ExtendedRectangle, 0, -1), HiddenRectangle);
        // Master's row 14 to Hard, which has 13.
        assert_eq!(map_move(UniqueLoop, 0, -1), HiddenRectangle);
        assert_eq!(map_move(XYWing, 0, -1), HiddenTriple, "Medium has 6");
        assert_eq!(
            map_move(HiddenSingle, 0, -1),
            HiddenSingle,
            "no wrap at Easy"
        );
        assert_eq!(map_move(DeathBlossom, 0, 1), DeathBlossom, "no wrap at Zen");
    }

    #[test]
    fn turning_runs_through_all_in_order_and_stops_at_the_ends() {
        assert_eq!(turn(EmptyRectangle, 1), XYWing);
        assert_eq!(turn(XYWing, 1), UniqueRectangle1);
        assert_eq!(turn(UniqueRectangle4, 1), HiddenRectangle);
        assert_eq!(turn(HiddenRectangle, 1), Swordfish, "crosses into Master");
        assert_eq!(turn(Swordfish, -1), HiddenRectangle);
        assert_eq!(turn(BugPlusOne, 1), BugPlusN);
        assert_eq!(turn(BugPlusN, 1), Jellyfish);
        assert_eq!(turn(FinnedJellyfish, 1), ExtendedRectangle);
        assert_eq!(turn(ExtendedRectangle, 1), UniqueLoop);
        assert_eq!(turn(UniqueLoop, 1), XChain, "crosses into Zen");
        assert_eq!(turn(FullHouse, -1), FullHouse);
        assert_eq!(turn(DeathBlossom, 1), AicWithAls);
        assert_eq!(turn(AicWithAls, 1), AicWithAls);
    }

    #[test]
    fn places_count_from_one() {
        assert_eq!(place(FullHouse), 1);
        assert_eq!(place(Skyscraper), 13);
        assert_eq!(place(DeathBlossom), 45);
        assert_eq!(place(AicWithAls), 46);
    }
}
