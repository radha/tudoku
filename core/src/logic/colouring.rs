//! Colouring: chains of conjugate pairs on one digit.
//!
//! Along a chain of conjugate pairs the digit alternates: one cell has
//! it, the next doesn't, and so on. So the chain's cells split into two
//! colours, and one colour is all the digit while the other has none.

use super::{
    Cells, Grid, HOUSE_CELLS, Link, LinkKind, Pattern, Role, SEEN, Step, Technique, a_digit, are,
    bits, cell_list, cells_in, listing, rc, sees,
};
use crate::sudoku::{CELLS, HOUSES, N, box_of_cell, col_of, row_of};

/// A candidate: a digit in a cell.
type Cand = (usize, u8);

/// Candidates on two or more digits joined by strong links (a digit's
/// only two cells in a row, column or box, or a cell's only two digits),
/// coloured alternately.
struct Cluster {
    /// The candidates of each colour, in reading order.
    colours: [Vec<Cand>; 2],
    /// The strong links between them.
    links: Vec<(Cand, Cand)>,
}

/// A connected chain of conjugate pairs on one digit.
struct Chain {
    /// The cells of each colour.
    colours: [Vec<usize>; 2],
    /// The pairs, as the cells they join.
    pairs: Vec<(usize, usize)>,
}

impl Grid {
    /// Colour the chains of conjugate pairs on each digit. A colour that
    /// sees itself can't be the digit (wrap); a cell seeing both colours
    /// can't be it either (trap).
    pub(super) fn colouring(&self) -> Option<Step> {
        for digit in 1..=9u8 {
            for chain in self.chains(digit) {
                if let Some(step) = self
                    .wrap(digit, &chain)
                    .or_else(|| self.trap(digit, &chain))
                {
                    return Some(step);
                }
            }
        }
        None
    }

    /// The chains of three or more cells on `digit`.
    fn chains(&self, digit: u8) -> Vec<Chain> {
        let mut pairs: Vec<(usize, usize)> = (0..HOUSES.len())
            .filter_map(|h| self.conjugates(h, digit))
            .collect();
        // A pair that shares a row and a box is one pair.
        pairs.sort_unstable();
        pairs.dedup();
        let mut colour: [Option<usize>; CELLS] = [None; CELLS];
        let mut chains = Vec::new();
        for &(start, _) in &pairs {
            if colour[start].is_some() {
                continue;
            }
            colour[start] = Some(0);
            let mut cells = vec![start];
            let mut at = 0;
            let mut clash = false;
            while at < cells.len() {
                let cell = cells[at];
                at += 1;
                for &(a, b) in &pairs {
                    let other = if a == cell {
                        b
                    } else if b == cell {
                        a
                    } else {
                        continue;
                    };
                    let want = 1 - colour[cell].unwrap_or(0);
                    match colour[other] {
                        None => {
                            colour[other] = Some(want);
                            cells.push(other);
                        }
                        Some(c) => clash |= c != want,
                    }
                }
            }
            // An odd loop of pairs can't happen on a puzzle with a
            // solution, so there is nothing sound to say about one.
            if clash || cells.len() < 3 {
                continue;
            }
            let side = |k| {
                cells
                    .iter()
                    .copied()
                    .filter(|&c| colour[c] == Some(k))
                    .collect()
            };
            chains.push(Chain {
                colours: [side(0), side(1)],
                pairs: pairs
                    .iter()
                    .copied()
                    .filter(|&(a, _)| cells.contains(&a))
                    .collect(),
            });
        }
        chains
    }

    /// The pattern for a chain: its pairs as strong links, with the cells
    /// of each `shown` colour marked with its role.
    fn chain_pattern(&self, digit: u8, chain: &Chain, shown: &[(usize, Role)]) -> Pattern {
        let bit = 1u16 << digit;
        let mut marks = Vec::new();
        for &(k, role) in shown {
            marks.extend(self.marks(chain.colours[k].iter().copied(), bit, role));
        }
        let links = chain
            .pairs
            .iter()
            .map(|&(a, b)| Link {
                from: (a, digit),
                to: (b, digit),
                kind: LinkKind::Strong,
            })
            .collect();
        Pattern {
            digit: Some(digit),
            marks,
            links,
            ..Pattern::default()
        }
    }

    /// Two cells of one colour see each other, so that colour can't be
    /// the digit: if it were, they would both be it.
    fn wrap(&self, digit: u8, chain: &Chain) -> Option<Step> {
        let bit = 1u16 << digit;
        for k in 0..2 {
            let cells = &chain.colours[k];
            let clash = cells.iter().enumerate().find_map(|(i, &a)| {
                cells[i + 1..]
                    .iter()
                    .find(|&&b| sees(a, b))
                    .map(|&b| (a, b))
            });
            let Some((a, b)) = clash else { continue };
            let why = self.why(|| {
                format!(
                    "Along these pairs, {digit} alternates: {} {} one colour and {} {} the other, \
                 and one colour is all {digit}. {} and {} are one colour and see each other, \
                 so that colour can't be all {digit} (Simple Colouring wrap). \
                 The other colour is, and {} can't be {digit}.",
                    cell_list(&chain.colours[0]),
                    are(&chain.colours[0]),
                    cell_list(&chain.colours[1]),
                    are(&chain.colours[1]),
                    rc(a),
                    rc(b),
                    cell_list(cells),
                )
            });
            let pattern = self.pattern(|| self.chain_pattern(digit, chain, &[(1 - k, Role::Key)]));
            let removals = cells.iter().map(|&c| (c, bit)).collect();
            return self.eliminating(Technique::SimpleColouring, removals, pattern, why);
        }
        None
    }

    /// A cell outside the chain sees one cell of each colour. One colour
    /// is the digit, so the cell sees it either way.
    fn trap(&self, digit: u8, chain: &Chain) -> Option<Step> {
        let bit = 1u16 << digit;
        let set = |side: &[usize]| side.iter().fold(0, |m: Cells, &c| m | 1 << c);
        let seen_by = |side: &[usize]| side.iter().fold(0, |m, &c| m | SEEN[c]);
        let [a, b] = &chain.colours;
        let targets: Vec<usize> = cells_in(!set(a) & !set(b) & seen_by(a) & seen_by(b))
            .filter(|&c| self.cands[c] & bit != 0)
            .collect();
        if targets.is_empty() {
            return None;
        }
        let why = self.why(|| {
            format!(
                "Along these pairs, {digit} alternates: {} {} one colour and {} {} the other, \
             and one colour is all {digit}. {} {} both colours, so {} {} either way \
             (Simple Colouring trap) and can't be {digit}.",
                cell_list(&chain.colours[0]),
                are(&chain.colours[0]),
                cell_list(&chain.colours[1]),
                are(&chain.colours[1]),
                cell_list(&targets),
                if targets.len() == 1 {
                    "sees"
                } else {
                    "each see"
                },
                if targets.len() == 1 {
                    "it sees"
                } else {
                    "they see"
                },
                a_digit(digit),
            )
        });
        let pattern =
            self.pattern(|| self.chain_pattern(digit, chain, &[(0, Role::Key), (1, Role::Other)]));
        let removals = targets.into_iter().map(|c| (c, bit)).collect();
        self.eliminating(Technique::SimpleColouring, removals, pattern, why)
    }
}

impl Grid {
    /// 3D Medusa: colour each cluster of two or more digits. A colour that
    /// appears twice in a cell, or twice on one digit in a row, column or
    /// box, is false (wrap); a candidate that sees both colours is false
    /// (trap).
    pub(super) fn medusa(&self) -> Option<Step> {
        for cluster in self.clusters() {
            if let Some(step) = self
                .medusa_wrap(&cluster)
                .or_else(|| self.medusa_trap(&cluster))
            {
                return Some(step);
            }
        }
        None
    }

    /// The candidates `c`'s `d` has a strong link to.
    /// `spots` is where each digit fits, as `Grid::spots` gives it.
    fn strong_partners(&self, spots: &[Cells; 10], (c, d): Cand) -> Vec<Cand> {
        let mut out = Vec::new();
        for h in [row_of(c), N + col_of(c), 2 * N + box_of_cell(c)] {
            let here = HOUSE_CELLS[h] & spots[usize::from(d)];
            if here.count_ones() == 2 {
                let other = ((here & !(1 << c)).trailing_zeros() as usize, d);
                if !out.contains(&other) {
                    out.push(other);
                }
            }
        }
        let m = self.cands[c];
        if m.count_ones() == 2 {
            out.push((c, (m & !(1 << d)).trailing_zeros() as u8));
        }
        out
    }

    /// The clusters on two or more digits whose colouring doesn't clash,
    /// each from its first candidate in reading order.
    fn clusters(&self) -> Vec<Cluster> {
        let id = |(c, d): Cand| c * 10 + usize::from(d);
        let mut colour: Vec<Option<usize>> = vec![None; CELLS * 10];
        let spots = self.spots();
        let mut clusters = Vec::new();
        for c in 0..CELLS {
            for d in bits(self.cands[c]).map(|d| d as u8) {
                let start = (c, d);
                if colour[id(start)].is_some() || self.strong_partners(&spots, start).is_empty() {
                    continue;
                }
                colour[id(start)] = Some(0);
                let mut members = vec![start];
                let mut links: Vec<(Cand, Cand)> = Vec::new();
                let mut clash = false;
                let mut at = 0;
                while at < members.len() {
                    let here = members[at];
                    at += 1;
                    let want = 1 - colour[id(here)].unwrap_or(0);
                    for other in self.strong_partners(&spots, here) {
                        let link = (here.min(other), here.max(other));
                        if !links.contains(&link) {
                            links.push(link);
                        }
                        match colour[id(other)] {
                            None => {
                                colour[id(other)] = Some(want);
                                members.push(other);
                            }
                            Some(k) => clash |= k != want,
                        }
                    }
                }
                // A clash can't happen on a puzzle with a solution, and a
                // cluster on one digit is Simple Colouring.
                if clash || members.iter().all(|m| m.1 == d) {
                    continue;
                }
                let side = |k| {
                    let mut v: Vec<Cand> = members
                        .iter()
                        .copied()
                        .filter(|&m| colour[id(m)] == Some(k))
                        .collect();
                    v.sort_unstable();
                    v
                };
                clusters.push(Cluster {
                    colours: [side(0), side(1)],
                    links,
                });
            }
        }
        clusters
    }

    /// The pattern for a cluster: its strong links, the candidates of each
    /// `shown` colour marked with its role.
    fn cluster_pattern(&self, cluster: &Cluster, shown: &[(usize, Role)]) -> Pattern {
        let mut marks = Vec::new();
        for &(k, role) in shown {
            for &(c, d) in &cluster.colours[k] {
                marks.extend(self.marks([c], 1 << d, role));
            }
        }
        let mut cells: Vec<usize> = cluster.colours.iter().flatten().map(|m| m.0).collect();
        cells.sort_unstable();
        cells.dedup();
        let links = cluster
            .links
            .iter()
            .map(|&(from, to)| Link {
                from,
                to,
                kind: LinkKind::Strong,
            })
            .collect();
        Pattern {
            cells,
            marks,
            links,
            ..Pattern::default()
        }
    }

    /// Two candidates of one colour share a cell, or are one digit in
    /// cells that see each other: that colour can't be true.
    fn medusa_wrap(&self, cluster: &Cluster) -> Option<Step> {
        for k in 0..2 {
            let side = &cluster.colours[k];
            let clash = side.iter().enumerate().find_map(|(i, &(a, x))| {
                side[i + 1..]
                    .iter()
                    .find(|&&(b, y)| a == b || (x == y && sees(a, b)))
                    .map(|&q| ((a, x), q))
            });
            let Some((p, q)) = clash else { continue };
            let why = self.why(|| {
                format!(
                    "Along these strong links, true and false alternate, so one colour is all \
                 true. {} and {} are one colour and {}, so that colour can't be true (3D \
                 Medusa wrap), and every candidate of it goes.",
                    candidate(p),
                    candidate(q),
                    if p.0 == q.0 {
                        "share a cell"
                    } else {
                        "see each other"
                    },
                )
            });
            let pattern = self.pattern(|| self.cluster_pattern(cluster, &[(1 - k, Role::Key)]));
            return self.eliminating(Technique::Medusa, by_cell(side), pattern, why);
        }
        None
    }

    /// A candidate outside the cluster that sees both colours can't be
    /// true: its cell holds both colours, or it sees its digit in each
    /// colour, or its cell holds one colour and it sees its digit in the
    /// other.
    fn medusa_trap(&self, cluster: &Cluster) -> Option<Step> {
        let mut held = [[0u16; CELLS]; 2];
        for k in 0..2 {
            for &(c, d) in &cluster.colours[k] {
                held[k][c] |= 1 << d;
            }
        }
        let sees_colour = |k: usize, c: usize, d: u8| {
            cluster.colours[k]
                .iter()
                .any(|&(e, y)| y == d && sees(c, e))
        };
        let mut targets: Vec<Cand> = Vec::new();
        for c in (0..CELLS).filter(|&c| self.values[c] == 0) {
            let coloured = held[0][c] | held[1][c];
            for d in bits(self.cands[c] & !coloured).map(|d| d as u8) {
                let holds = |k: usize| held[k][c] != 0;
                let sees = |k: usize| sees_colour(k, c, d);
                if (holds(0) || sees(0)) && (holds(1) || sees(1)) {
                    targets.push((c, d));
                }
            }
        }
        if targets.is_empty() {
            return None;
        }
        let why = self.why(|| {
            // One witness of each colour for the first target: a candidate
            // of that colour in its cell, or its digit in that colour in a
            // cell it sees.
            let (cell, digit) = targets[0];
            let witness = |k: usize| -> Cand {
                if held[k][cell] != 0 {
                    (cell, held[k][cell].trailing_zeros() as u8)
                } else {
                    cluster.colours[k]
                        .iter()
                        .copied()
                        .find(|&(e, y)| y == digit && sees(cell, e))
                        .unwrap_or((cell, digit))
                }
            };
            let rest = &targets[1..];
            let more = match rest.len() {
                0 => String::new(),
                1 => format!(" {} sees both colours too.", candidates(rest)),
                _ => format!(" {} each see both colours too.", candidates(rest)),
            };
            format!(
                "Along these strong links, true and false alternate, so one colour is all true. \
             {} sees {} and {}, one of each colour, so it is false either way (3D Medusa \
             trap).{more}",
                candidate(targets[0]),
                candidate(witness(0)),
                candidate(witness(1)),
            )
        });
        let pattern =
            self.pattern(|| self.cluster_pattern(cluster, &[(0, Role::Key), (1, Role::Other)]));
        self.eliminating(Technique::Medusa, by_cell(&targets), pattern, why)
    }
}

/// A candidate as players say it: "r1c5's 3".
fn candidate((c, d): Cand) -> String {
    format!("{}'s {d}", rc(c))
}

/// Candidates as players say them: "r1c1's 1, r1c5's 2 and r5c5's 3".
fn candidates(list: &[Cand]) -> String {
    listing(list.iter().map(|&m| candidate(m)), "and")
}

/// Candidates as removals: each cell with the mask of its digits.
fn by_cell(list: &[Cand]) -> Vec<(usize, u16)> {
    let mut out: Vec<(usize, u16)> = Vec::new();
    for &(c, d) in list {
        match out.iter_mut().find(|(cell, _)| *cell == c) {
            Some((_, mask)) => *mask |= 1 << d,
            None => out.push((c, 1 << d)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::logic::testing::{removals, staged};
    use crate::logic::{Grid, LinkKind, Role, Technique};
    use crate::sudoku::idx;

    const D: u8 = 4;

    /// A chain of conjugate pairs: (0,0)-(0,5) in row 1, (0,5)-(4,5) in
    /// column 6 and (4,5)-(4,1) in row 5. Colours alternate: (0,0) and
    /// (4,5) are A, (0,5) and (4,1) are B. The cell (1,1) sees (0,0) by box
    /// and (4,1) by column. Padding keeps every other house from holding
    /// exactly two spots.
    fn trap_board() -> Grid {
        staged(&[
            (idx(0, 0), &[D]),
            (idx(0, 5), &[D]),
            (idx(4, 5), &[D]),
            (idx(4, 1), &[D]),
            (idx(1, 1), &[D]),
            (idx(2, 2), &[D]),
            (idx(7, 1), &[D]),
        ])
    }

    /// The chain (0,0)-(0,5)-(4,5)-(4,1)-(2,1): (0,0), (4,5) and (2,1) are
    /// A, and (0,0) and (2,1) share box 1 (which also holds the padding at
    /// (1,2), so it isn't a pair).
    fn wrap_board() -> Grid {
        staged(&[
            (idx(0, 0), &[D]),
            (idx(0, 5), &[D]),
            (idx(4, 5), &[D]),
            (idx(4, 1), &[D]),
            (idx(2, 1), &[D]),
            (idx(1, 2), &[D]),
        ])
    }

    fn simple_colouring_boards() -> Vec<Grid> {
        vec![trap_board(), wrap_board()]
    }

    #[test]
    fn colour_trap_clears_a_cell_seeing_both_colours() {
        let step = trap_board().colouring().unwrap();
        assert!(step.why.contains("trap"), "{}", step.why);
        assert!(
            step.why.contains("r1c1 and r5c6 are one colour")
                && step.why.contains("r1c6 and r5c2 are the other")
                && step.why.contains("r2c2 sees both colours, so it sees a 4"),
            "{}",
            step.why
        );
        assert_eq!(step.pattern.digit, Some(D));
        assert_eq!(step.pattern.links.len(), 3);
        assert!(
            step.pattern
                .links
                .iter()
                .all(|l| l.kind == LinkKind::Strong)
        );
        let side = |role| {
            let mut cells: Vec<usize> = step
                .pattern
                .marks
                .iter()
                .filter(|m| m.role == role)
                .map(|m| m.cell)
                .collect();
            cells.sort_unstable();
            cells
        };
        assert_eq!(side(Role::Key), vec![idx(0, 0), idx(4, 5)]);
        assert_eq!(side(Role::Other), vec![idx(0, 5), idx(4, 1)]);
        assert_eq!(removals(Some(step)), vec![(idx(1, 1), 1 << D)]);
    }

    #[test]
    fn colour_wrap_clears_the_clashing_colour() {
        // A can't be the digit.
        let step = wrap_board().colouring().unwrap();
        assert!(step.why.contains("wrap"), "{}", step.why);
        let marked: Vec<usize> = step.pattern.marks.iter().map(|m| m.cell).collect();
        assert!(step.pattern.marks.iter().all(|m| m.role == Role::Key));
        assert_eq!(marked.len(), 2);
        assert!(marked.contains(&idx(0, 5)) && marked.contains(&idx(4, 1)));
        assert_eq!(
            removals(Some(step)),
            vec![
                (idx(0, 0), 1 << D),
                (idx(2, 1), 1 << D),
                (idx(4, 5), 1 << D)
            ]
        );
    }

    #[test]
    fn medusa_trap_two_colours_in_a_cell() {
        // r1c1 fits 1 and 2: 1 is A, 2 is B. Row 1 fits 1 and 2 only at
        // r1c1 and r1c5, so r1c5's 1 is B and its 2 is A. r1c5 holds both
        // colours, so it can't be 9.
        let grid = staged(&[(idx(0, 0), &[1, 2]), (idx(0, 4), &[1, 2, 9])]);
        let step = grid.medusa().unwrap();
        assert_eq!(step.technique, Technique::Medusa);
        assert_eq!(step.pattern.digit, None);
        assert_eq!(removals(Some(step)), [(idx(0, 4), 1 << 9)]);
    }

    #[test]
    fn medusa_trap_sees_both_colours_of_its_digit() {
        // r1c1 {1,2}: 1 A, 2 B. Row 1: 2 only at r1c1, r1c5, so r1c5's 2 is
        // A, and r1c5 {2,3} makes its 3 B. Column 5: 3 only at r1c5, r5c5,
        // so r5c5's 3 is A and, r5c5 {1,3}, its 1 B. r5c1 sees r1c1's 1 (A)
        // and r5c5's 1 (B). r8c1 and r5c8 keep column 1 and row 5 from
        // pairing on 1.
        let grid = staged(&[
            (idx(0, 0), &[1, 2]),
            (idx(0, 4), &[2, 3]),
            (idx(4, 4), &[1, 3]),
            (idx(4, 0), &[1, 9]),
            (idx(7, 0), &[1, 8]),
            (idx(4, 7), &[1, 8]),
        ]);
        assert_eq!(removals(grid.medusa()), [(idx(4, 0), 1 << 1)]);
    }

    #[test]
    fn medusa_trap_cell_colour_and_digit_colour() {
        // r1c1 {1,2}: 1 A, 2 B. Column 1: 2 only at r1c1, r5c1, so r5c1's 2
        // is A. Row 1: 1 only at r1c1, r1c5, so r1c5's 1 is B, and r1c5
        // {1,3} makes its 3 A. Column 5: 3 only at r1c5, r5c5: r5c5's 3 is
        // B. r5c1 holds an A (its 2) and sees r5c5's 3 (B), so it can't be
        // 3. r5c9 keeps row 5 from pairing on 3.
        let grid = staged(&[
            (idx(0, 0), &[1, 2]),
            (idx(4, 0), &[2, 3, 7]),
            (idx(0, 4), &[1, 3]),
            (idx(4, 4), &[3, 8, 9]),
            (idx(4, 8), &[3, 6]),
        ]);
        let step = grid.medusa().unwrap();
        // The reason names a witness of each colour.
        assert!(
            step.why.contains("r5c1's 3 sees r5c1's 2 and r5c5's 3"),
            "{}",
            step.why
        );
        assert_eq!(removals(Some(step)), [(idx(4, 0), 1 << 3)]);
    }

    #[test]
    fn the_medusa_example_is_small_enough_to_follow() {
        let e = crate::tutor::examples::example(Technique::Medusa).unwrap();
        let links = e.step.pattern.links.len();
        assert!(links <= 16, "the worked example draws {links} links");
    }

    #[test]
    fn medusa_wrap_one_colour_twice_in_a_cell() {
        // r1c1 {1,2}: 1 A, 2 B. Row 1: 2 only at r1c1, r1c5: r1c5's 2 is A,
        // and r1c5 {2,7} makes its 7 B. Column 5: 7 only at r1c5, r5c5:
        // r5c5's 7 is A. Column 1: 1 only at r1c1, r5c1: r5c1's 1 is B. Row
        // 5: 1 only at r5c1, r5c5: r5c5's 1 is A. r5c5 holds A twice, so A
        // is false: every A candidate goes.
        let grid = staged(&[
            (idx(0, 0), &[1, 2]),
            (idx(0, 4), &[2, 7]),
            (idx(4, 4), &[1, 5, 7]),
            (idx(4, 0), &[1, 6, 8]),
        ]);
        assert_eq!(
            removals(grid.medusa()),
            [
                (idx(0, 0), 1 << 1),
                (idx(0, 4), 1 << 2),
                (idx(4, 4), 1 << 1 | 1 << 7)
            ]
        );
    }

    /// r1c1 {1,2}: 1 A, 2 B. Column 1: 2 only at r1c1, r5c1, so r5c1's 2
    /// is A, and r5c1 {2,3} makes its 3 B. Row 5: 3 only at r5c1, r5c5:
    /// r5c5's 3 is A, and r5c5 {1,3} makes its 1 B. Column 5: 1 only at
    /// r5c5, r1c5: r1c5's 1 is A. Row 1 holds 1 coloured A twice (r1c1 and
    /// r1c5; r1c9 keeps it from pairing), so A is false.
    fn wrap_in_a_row_board() -> (Grid, Vec<(usize, u16)>) {
        let grid = staged(&[
            (idx(0, 0), &[1, 2]),
            (idx(4, 0), &[2, 3]),
            (idx(4, 4), &[1, 3]),
            (idx(0, 4), &[1, 5, 6]),
            (idx(0, 8), &[1, 9]),
        ]);
        let a = vec![
            (idx(0, 0), 1 << 1),
            (idx(0, 4), 1 << 1),
            (idx(4, 0), 1 << 2),
            (idx(4, 4), 1 << 3),
        ];
        (grid, a)
    }

    #[test]
    fn medusa_wrap_one_colour_twice_in_a_row() {
        let (grid, false_colour) = wrap_in_a_row_board();
        assert_eq!(removals(grid.medusa()), false_colour);
    }

    #[test]
    fn medusa_leaves_one_digit_clusters_to_simple_colouring() {
        for grid in simple_colouring_boards() {
            assert_eq!(grid.medusa(), None);
        }
    }
}
