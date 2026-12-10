//! Chains: candidates joined by strong and weak links.
//!
//! A strong link joins two candidates of which at least one is true: a
//! house's only two spots for a digit, or a cell's only two digits. A weak
//! link joins two that can't both be true: one digit in two cells that see
//! each other, or two digits in one cell. A chain alternates strong, weak,
//! strong... and starts and ends strong. If its first candidate is false,
//! each link in turn forces the next one true or false, and the last one
//! comes out true: so at least one end is true.

use super::{
    Cells, Grid, HOUSE_CELLS, Link, LinkKind, Mark, Pattern, Role, SEEN, Step, Technique, are,
    bits, cell_list, cells_in, digit_list, listing, rc, sees,
};

use super::sets::Als;

use crate::sudoku::{CELLS, N, box_of_cell, col_of, row_of};

/// The most links a chain may have. A chain starts and ends strong, so
/// its length is odd: 3, 5, ... 11.
const MAX_LINKS: usize = 11;

/// A candidate, numbered `cell * 9 + digit - 1`.
type Node = usize;

const NODES: usize = CELLS * N;

fn node(cell: usize, digit: u8) -> Node {
    cell * N + usize::from(digit) - 1
}

fn cell_of(n: Node) -> usize {
    n / N
}

fn digit_of(n: Node) -> u8 {
    (n % N) as u8 + 1
}

/// What makes a strong link.
#[derive(Clone, Copy, PartialEq)]
enum Strong {
    /// A house's only two spots for a digit.
    Houses,
    /// A cell's only two digits.
    Cells,
    /// Either.
    Both,
}

/// What a chain may pass through besides single candidates.
#[derive(Clone, Copy, PartialEq)]
enum Extras {
    None,
    /// Nodes for a digit's two or three cells in one box and one row or
    /// column, linked like single cells: Grouped X-Chain.
    Groups,
    /// Nodes for a digit in an almost locked set of two to four cells,
    /// with a strong link between any two digits of one set: AIC with ALS.
    Als,
}

/// Which links a kind of chain may use. Weak links between cells on one
/// digit are always allowed.
#[derive(Clone, Copy)]
struct Rules {
    strong: Strong,
    extras: Extras,
}

impl Rules {
    /// Strong links between a house's only two spots for a digit.
    fn conjugates(self) -> bool {
        self.strong != Strong::Cells
    }

    /// Strong links between a cell's only two digits.
    fn bivalue(self) -> bool {
        self.strong != Strong::Houses
    }

    /// Weak links between two digits of one cell.
    fn in_cell(self) -> bool {
        self.strong == Strong::Both
    }

    /// Only the candidates of cells with two digits take part.
    fn bivalue_only(self) -> bool {
        self.strong == Strong::Cells
    }

    fn groups(self) -> bool {
        self.extras == Extras::Groups
    }

    fn als(self) -> bool {
        self.extras == Extras::Als
    }
}

/// One digit: pairs in houses, and cells that see each other.
const X_CHAIN: Rules = Rules {
    strong: Strong::Houses,
    extras: Extras::None,
};

/// An X-Chain whose links may also join groups.
const GROUPED_X_CHAIN: Rules = Rules {
    extras: Extras::Groups,
    ..X_CHAIN
};

/// Cells with two digits: in on one, out on the other.
const XY_CHAIN: Rules = Rules {
    strong: Strong::Cells,
    extras: Extras::None,
};

const AIC: Rules = Rules {
    strong: Strong::Both,
    extras: Extras::None,
};

/// An AIC that may pass through almost locked sets.
const AIC_WITH_ALS: Rules = Rules {
    extras: Extras::Als,
    ..AIC
};

/// A node beyond the candidates: `digit` in one of `cells`, true when one
/// of them is the digit. Its id is `NODES` plus its index in `extras`.
struct Extra {
    cells: Cells,
    digit: u8,
    /// For a digit of an almost locked set, the set it was made for
    /// (indexing `Graph::sets`).
    als: Option<usize>,
}

/// A strong link inside an almost locked set: between two of its digits,
/// `set` indexing `Graph::sets`.
#[derive(Clone, Copy)]
struct AlsLink {
    from: Node,
    to: Node,
    set: usize,
}

/// The candidates a chain may run through, and the links between them.
struct Graph<'a> {
    grid: &'a Grid,
    rules: Rules,
    /// The candidates taking part, per cell.
    cands: [u16; CELLS],
    /// For each digit, the cells where it takes part.
    spots: [Cells; 10],
    /// For each digit, the cells where it is a candidate at all: what a
    /// chain can remove.
    all_spots: [Cells; 10],
    /// The nodes after the candidates.
    extras: Vec<Extra>,
    /// The almost locked sets of two to four cells, when the rules use them.
    sets: Vec<Als>,
    /// The strong links inside them, each way, in the order they were made.
    als_links: Vec<AlsLink>,
    /// Every node's links, worked out once when there are extras; without
    /// them, a candidate's links come straight from the board.
    links: Option<Links>,
}

/// The strong and weak links of each node, by id: node n's links are
/// `strong[strong_at[n]..strong_at[n + 1]]`, and the same for `weak`.
struct Links {
    strong: Vec<Node>,
    strong_at: Vec<u32>,
    weak: Vec<Node>,
    weak_at: Vec<u32>,
}

impl Links {
    fn strong(&self, n: Node) -> &[Node] {
        &self.strong[self.strong_at[n] as usize..self.strong_at[n + 1] as usize]
    }

    fn weak(&self, n: Node) -> &[Node] {
        &self.weak[self.weak_at[n] as usize..self.weak_at[n + 1] as usize]
    }
}

/// A chain's node as a step shows it: its cells, its digit, and the cell
/// where its links meet it.
struct View {
    cells: Vec<usize>,
    digit: u8,
    at: usize,
}

/// A chain found: its candidates from end to end, and what it removes.
struct Found {
    nodes: Vec<Node>,
    removals: Vec<(usize, u16)>,
}

impl<'a> Graph<'a> {
    fn new(grid: &'a Grid, rules: Rules) -> Graph<'a> {
        let cands: [u16; CELLS] = std::array::from_fn(|c| {
            let m = grid.cands[c];
            if rules.bivalue_only() && m.count_ones() != 2 {
                0
            } else {
                m
            }
        });
        let spread = |cands: &[u16; CELLS]| {
            let mut spots = [0; 10];
            for (c, &m) in cands.iter().enumerate() {
                for (d, s) in spots.iter_mut().enumerate() {
                    if m & (1 << d) != 0 {
                        *s |= 1 << c;
                    }
                }
            }
            spots
        };
        let mut graph = Graph {
            grid,
            rules,
            spots: spread(&cands),
            all_spots: spread(&grid.cands),
            cands,
            extras: Vec::new(),
            sets: Vec::new(),
            als_links: Vec::new(),
            links: None,
        };
        if rules.groups() {
            graph.add_groups();
        }
        if rules.als() {
            graph.add_als();
        }
        if !graph.extras.is_empty() || !graph.als_links.is_empty() {
            graph.links = Some(graph.link_all());
        }
        graph
    }

    /// A node for each digit of each almost locked set of two to four
    /// cells (its cells where the digit fits; one cell is that candidate),
    /// and a strong link between any two digits of one set: if the set
    /// doesn't hold one, its cells fit only as many digits as there are
    /// cells, so it holds every other.
    fn add_als(&mut self) {
        let sets: Vec<Als> = self
            .grid
            .almost_locked_sets(4)
            .into_iter()
            .filter(|s| s.set.count_ones() >= 2)
            .collect();
        let mut by_digit = self.buckets();
        for (i, set) in sets.iter().enumerate() {
            let ids: Vec<Node> = bits(set.digits)
                .map(|d| {
                    let (cells, d) = (set.spots[d], d as u8);
                    if cells.count_ones() == 1 {
                        node(cells.trailing_zeros() as usize, d)
                    } else {
                        let bucket = &mut by_digit[usize::from(d)];
                        if let Some(&(_, n)) = bucket.iter().find(|&&(x, _)| x == cells) {
                            n
                        } else {
                            self.extras.push(Extra {
                                cells,
                                digit: d,
                                als: Some(i),
                            });
                            let n = NODES + self.extras.len() - 1;
                            bucket.push((cells, n));
                            n
                        }
                    }
                })
                .collect();
            for (a, &from) in ids.iter().enumerate() {
                for &to in &ids[a + 1..] {
                    self.als_links.push(AlsLink { from, to, set: i });
                    self.als_links.push(AlsLink {
                        from: to,
                        to: from,
                        set: i,
                    });
                }
            }
        }
        self.sets = sets;
    }

    /// The set whose inside strong link joins `from` to `to`, if any.
    fn als_link(&self, from: Node, to: Node) -> Option<usize> {
        self.als_links
            .iter()
            .find(|l| l.from == from && l.to == to)
            .map(|l| l.set)
    }

    /// Whether a strong link that needs no almost locked set joins `u` and
    /// `v`: one digit's only cells in a row, column or box, or a cell's
    /// only two digits.
    fn plain_strong(&self, u: Node, v: Node) -> bool {
        let (cu, cv) = (self.cells(u), self.cells(v));
        let (du, dv) = (self.digit(u), self.digit(v));
        if du == dv {
            self.rules.conjugates()
                && cu & cv == 0
                && HOUSE_CELLS
                    .iter()
                    .any(|&h| self.spots[usize::from(du)] & h == cu | cv)
        } else {
            self.rules.bivalue()
                && u < NODES
                && v < NODES
                && cu == cv
                && self.cands[cell_of(u)].count_ones() == 2
        }
    }

    /// For each link of the chain `nodes`, the set it passes through: a
    /// strong link (even place) between two digits of one set that no
    /// plain strong link joins. A weak link, or a cell's own strong link,
    /// never counts, even where a set's digits coincide with it.
    fn inside(&self, nodes: &[Node]) -> Vec<Option<usize>> {
        nodes
            .windows(2)
            .enumerate()
            .map(|(i, w)| {
                if i % 2 == 0 && !self.plain_strong(w[0], w[1]) {
                    self.als_link(w[0], w[1])
                } else {
                    None
                }
            })
            .collect()
    }

    /// A node for each box-row and box-column crossing where a digit takes
    /// part in two or three cells.
    fn add_groups(&mut self) {
        for d in 1..=9u8 {
            let spots = self.spots[usize::from(d)];
            for b in 0..N {
                let in_box = HOUSE_CELLS[2 * N + b];
                let (r0, c0) = (b / 3 * 3, b % 3 * 3);
                for line in (r0..r0 + 3).chain((c0..c0 + 3).map(|c| N + c)) {
                    let cells = spots & in_box & HOUSE_CELLS[line];
                    if cells.count_ones() >= 2 {
                        self.extras.push(Extra {
                            cells,
                            digit: d,
                            als: None,
                        });
                    }
                }
            }
        }
    }

    /// The extras' nodes by digit, each with its cells.
    fn buckets(&self) -> [Vec<(Cells, Node)>; 10] {
        let mut by_digit: [Vec<(Cells, Node)>; 10] = Default::default();
        for (i, x) in self.extras.iter().enumerate() {
            by_digit[usize::from(x.digit)].push((x.cells, NODES + i));
        }
        by_digit
    }

    /// The node for `digit` in exactly `cells`, if there is one.
    fn node_for(
        &self,
        cells: Cells,
        digit: u8,
        by_digit: &[Vec<(Cells, Node)>; 10],
    ) -> Option<Node> {
        if cells.count_ones() == 1 {
            let c = cells.trailing_zeros() as usize;
            (self.cands[c] & (1 << digit) != 0).then(|| node(c, digit))
        } else {
            by_digit[usize::from(digit)]
                .iter()
                .find(|&&(x, _)| x == cells)
                .map(|&(_, n)| n)
        }
    }

    /// Every node's links: a candidate's as the board gives them, then
    /// those to and between extras. A strong link joins two nodes that
    /// share no cell and are, between them, every cell where the digit
    /// takes part in a row, column or box. A weak link joins two nodes of
    /// one digit that share no cell, every cell of one seeing every cell
    /// of the other.
    fn link_all(&self) -> Links {
        let total = self.len();
        let by_digit = self.buckets();
        let mut als_at: Vec<&AlsLink> = self.als_links.iter().collect();
        als_at.sort_by_key(|l| l.from);
        let mut als = als_at.into_iter().peekable();
        let mut links = Links {
            strong: Vec::new(),
            strong_at: vec![0],
            weak: Vec::new(),
            weak_at: vec![0],
        };
        let mut out = Vec::new();
        for n in 0..total {
            let first = links.strong.len();
            if n >= NODES || self.cands[cell_of(n)] & (1 << digit_of(n)) != 0 {
                let (cells, d) = (self.cells(n), self.digit(n));
                let du = usize::from(d);
                if n < NODES {
                    self.strong(n, &mut out);
                    links.strong.extend_from_slice(&out);
                }
                if self.rules.conjugates() {
                    let conjugate = |h: usize, links: &mut Links| {
                        let rest = self.spots[du] & HOUSE_CELLS[h] & !cells;
                        if let Some(m) = self.node_for(rest, d, &by_digit)
                            && (n >= NODES || m >= NODES)
                            && !links.strong[first..].contains(&m)
                        {
                            links.strong.push(m);
                        }
                    };
                    if n < NODES {
                        let c = cell_of(n);
                        for h in [row_of(c), N + col_of(c), 2 * N + box_of_cell(c)] {
                            conjugate(h, &mut links);
                        }
                    } else {
                        for h in (0..HOUSE_CELLS.len()).filter(|&h| cells & !HOUSE_CELLS[h] == 0) {
                            conjugate(h, &mut links);
                        }
                    }
                }
                let seers = cells_in(cells).fold(!0, |s, c| s & SEEN[c]);
                if n < NODES {
                    self.weak(n, &mut out);
                    links.weak.extend_from_slice(&out);
                } else {
                    links
                        .weak
                        .extend(cells_in(seers & self.spots[du] & !cells).map(|p| node(p, d)));
                }
                for (i, x) in self.extras.iter().enumerate() {
                    if NODES + i != n
                        && x.digit == d
                        && x.cells & cells == 0
                        && x.cells & !seers == 0
                    {
                        links.weak.push(NODES + i);
                    }
                }
            }
            // Then the links inside each almost locked set, after the
            // node's others.
            while let Some(l) = als.next_if(|l| l.from == n) {
                if !links.strong[first..].contains(&l.to) {
                    links.strong.push(l.to);
                }
            }
            links.strong_at.push(links.strong.len() as u32);
            links.weak_at.push(links.weak.len() as u32);
        }
        links
    }

    /// How many node ids there are: the candidates, then the extras.
    fn len(&self) -> usize {
        NODES + self.extras.len()
    }

    /// The cells of node `n`: one for a candidate.
    fn cells(&self, n: Node) -> Cells {
        if n < NODES {
            1 << cell_of(n)
        } else {
            self.extras[n - NODES].cells
        }
    }

    /// The digit of node `n`.
    fn digit(&self, n: Node) -> u8 {
        if n < NODES {
            digit_of(n)
        } else {
            self.extras[n - NODES].digit
        }
    }

    /// The nodes `n` has a weak link to, candidates first: the digit in a
    /// cell that sees `n`'s, then `n`'s cell's other digits.
    fn weak(&self, n: Node, out: &mut Vec<Node>) {
        out.clear();
        if let Some(links) = &self.links {
            out.extend_from_slice(links.weak(n));
            return;
        }
        if n < NODES {
            let (c, d) = (cell_of(n), digit_of(n));
            out.extend(cells_in(SEEN[c] & self.spots[usize::from(d)]).map(|p| node(p, d)));
            if self.rules.in_cell() {
                out.extend(
                    (1..=9u8)
                        .filter(|&e| e != d && self.cands[c] & (1 << e) != 0)
                        .map(|e| node(c, e)),
                );
            }
        }
    }

    /// The candidates `n` has a strong link to. A house can hold the same
    /// pair as a row and a box, so one may come twice.
    fn strong(&self, n: Node, out: &mut Vec<Node>) {
        out.clear();
        if let Some(links) = &self.links {
            out.extend_from_slice(links.strong(n));
            return;
        }
        if n >= NODES {
            return;
        }
        let (c, d) = (cell_of(n), digit_of(n));
        if self.rules.conjugates() {
            for h in [row_of(c), N + col_of(c), 2 * N + box_of_cell(c)] {
                let spots = HOUSE_CELLS[h] & self.spots[usize::from(d)];
                if spots.count_ones() == 2 {
                    out.push(node((spots & !(1 << c)).trailing_zeros() as usize, d));
                }
            }
        }
        let m = self.cands[c];
        if self.rules.bivalue() && m.count_ones() == 2 {
            out.push(node(c, (m & !(1 << d)).trailing_zeros() as u8));
        }
    }

    /// The first chain the search reaches that removes something, trying
    /// every node as its first end, candidates first. A chain is only
    /// taken if it is shorter than the best so far, so ties go to the
    /// first found; for Grouped X-Chain it is not always the shortest.
    fn shortest(&self) -> Option<Found> {
        // A chain grows from its first end one link at a time. A state is
        // a node and whether the next link must be strong (0) or weak (1);
        // `seen` marks the states reached and `parent` the node each was
        // reached from.
        let total = self.len();
        let mut parent = vec![[0u32; 2]; total];
        let mut seen = vec![[false; 2]; total];
        let mut queue: Vec<(Node, usize)> = Vec::with_capacity(2 * total);
        let mut strong = Vec::with_capacity(4);
        let mut weak = Vec::with_capacity(32);
        let mut best: Option<Found> = None;
        let mut limit = MAX_LINKS;
        let candidates = (0..CELLS).flat_map(|c| {
            (1..=9u8)
                .filter(move |&d| self.cands[c] & (1 << d) != 0)
                .map(move |d| node(c, d))
        });
        for start in candidates.chain(NODES..total) {
            if limit < 3 {
                break;
            }
            self.strong(start, &mut strong);
            if strong.is_empty() {
                continue;
            }
            seen.fill([false; 2]);
            seen[start] = [true; 2];
            queue.clear();
            queue.push((start, 0));
            let mut layer = 0..1;
            // Only a chain shorter than the best so far will do.
            let bound = limit;
            // `links` is the length of the paths in `layer`.
            'search: for links in 0..bound {
                for at in layer.clone() {
                    let (n, next) = queue[at];
                    if next == 0 {
                        // A strong link ends a chain of `links + 1`.
                        self.strong(n, &mut strong);
                        for &m in &strong {
                            if seen[m][1] {
                                continue;
                            }
                            seen[m][1] = true;
                            parent[m][1] = n as u32;
                            queue.push((m, 1));
                            if links + 1 >= 3
                                && let Some(found) = self.chain(start, m, links + 1, &parent)
                            {
                                limit = links + 1 - 2;
                                best = Some(found);
                                break 'search;
                            }
                        }
                    } else if links + 2 <= bound {
                        // A weak link, which a strong one must then follow.
                        self.weak(n, &mut weak);
                        for &m in &weak {
                            if !seen[m][0] {
                                seen[m][0] = true;
                                parent[m][0] = n as u32;
                                queue.push((m, 0));
                            }
                        }
                    }
                }
                layer = layer.end..queue.len();
                if layer.is_empty() {
                    break;
                }
            }
        }
        best
    }

    /// The chain from `start` to `end`, `links` long, traced back through
    /// `parent`, if it never repeats a candidate and removes something
    /// that isn't one of its own.
    fn chain(&self, start: Node, end: Node, links: usize, parent: &[[u32; 2]]) -> Option<Found> {
        let removals = self.removals(start, end);
        if removals.is_empty() {
            return None;
        }
        let mut nodes = vec![end];
        let mut at = end;
        for k in 0..links {
            at = parent[at][1 - k % 2] as usize;
            nodes.push(at);
        }
        nodes.reverse();
        debug_assert_eq!(nodes[0], start);
        let repeats = (1..nodes.len()).any(|i| nodes[..i].contains(&nodes[i]));
        // A chain with groups is a Grouped X-Chain only if it uses one, and
        // never uses a cell twice.
        if self.rules.groups() {
            let mut used: Cells = 0;
            for &n in &nodes {
                if used & self.cells(n) != 0 {
                    return None;
                }
                used |= self.cells(n);
            }
            if nodes.iter().all(|&n| n < NODES) {
                return None;
            }
        }
        // An AIC with ALS must pass through a set: an ALS node, or the
        // strong link between two of a set's digits.
        if self.rules.als()
            && nodes.iter().all(|&n| n < NODES)
            && self.inside(&nodes).iter().all(Option::is_none)
        {
            return None;
        }
        let hits_itself = removals.iter().any(|&(c, mask)| {
            nodes
                .iter()
                .any(|&n| self.cells(n) & (1 << c) != 0 && mask & (1 << self.digit(n)) != 0)
        });
        (!repeats && !hits_itself).then_some(Found { nodes, removals })
    }

    /// What a chain whose ends are `start` and `end` removes: one of them
    /// is true. On one digit, a cell seeing both can't be it. On two
    /// digits, in two cells that see each other, neither cell can be the
    /// other's digit.
    fn removals(&self, start: Node, end: Node) -> Vec<(usize, u16)> {
        let (x, y) = (self.digit(start), self.digit(end));
        if x == y {
            // Outside both ends, seeing every cell of each.
            let ends = self.cells(start) | self.cells(end);
            let targets =
                cells_in(ends).fold(self.all_spots[usize::from(x)] & !ends, |t, c| t & SEEN[c]);
            return cells_in(targets).map(|c| (c, 1 << x)).collect();
        }
        if start >= NODES || end >= NODES {
            return Vec::new();
        }
        let (a, b) = (cell_of(start), cell_of(end));
        let cands = &self.grid.cands;
        let mut removals = Vec::new();
        if sees(a, b) {
            if cands[a] & (1 << y) != 0 {
                removals.push((a, 1 << y));
            }
            if cands[b] & (1 << x) != 0 {
                removals.push((b, 1 << x));
            }
        }
        removals
    }
}

impl Grid {
    /// Cells holding only the same two digits, each joined to the ones it
    /// sees: two that see each other can't match, so the digits alternate
    /// along them. A cell seeing one of each colour sees both digits.
    pub(super) fn remote_pair(&self) -> Option<Step> {
        let mut grouped = [false; CELLS];
        for first in 0..CELLS {
            let pair = self.cands[first];
            if grouped[first] || pair.count_ones() != 2 {
                continue;
            }
            // Colour the group outward from its first cell, keeping the
            // links used to reach each cell.
            let mut colour: [Option<usize>; CELLS] = [None; CELLS];
            colour[first] = Some(0);
            let mut group = vec![first];
            let mut used = Vec::new();
            let mut clash = false;
            let mut at = 0;
            while at < group.len() {
                let cell = group[at];
                at += 1;
                let want = 1 - colour[cell].unwrap_or(0);
                for other in (0..CELLS).filter(|&o| self.cands[o] == pair && sees(cell, o)) {
                    match colour[other] {
                        None => {
                            colour[other] = Some(want);
                            group.push(other);
                            used.push((cell, other));
                        }
                        Some(c) => clash |= c != want,
                    }
                }
            }
            for &c in &group {
                grouped[c] = true;
            }
            // Two cells of one colour seeing each other can't happen on a
            // puzzle with a solution, so there is nothing sound to say.
            if clash || group.len() < 4 {
                continue;
            }
            let side = |k| -> Vec<usize> {
                let mut cells: Vec<usize> = group
                    .iter()
                    .copied()
                    .filter(|&c| colour[c] == Some(k))
                    .collect();
                cells.sort_unstable();
                cells
            };
            let sides = [side(0), side(1)];
            let seen_by = |side: &[usize]| side.iter().fold(0, |m, &c| m | SEEN[c]);
            let targets: Vec<usize> = cells_in(seen_by(&sides[0]) & seen_by(&sides[1]))
                .filter(|&t| self.cands[t] & pair != 0 && colour[t].is_none())
                .collect();
            if targets.is_empty() {
                continue;
            }
            let mut cells = group.clone();
            cells.sort_unstable();
            let (lo, hi) = (
                pair.trailing_zeros() as u8,
                (15 - pair.leading_zeros()) as u8,
            );
            let why = self.why(|| {
                format!(
                    "{} fit only {}, and any two that see each other differ. So {} {} one digit \
                 and {} {} the other. {} {} one of each, so {} both {lo} and {hi} and \
                 can't be either.",
                    cell_list(&cells),
                    digit_list(pair),
                    cell_list(&sides[0]),
                    are(&sides[0]),
                    cell_list(&sides[1]),
                    are(&sides[1]),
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
                )
            });
            let pattern = self.pattern(|| {
                let mut marks = self.marks(sides[0].iter().copied(), pair, Role::Key);
                marks.extend(self.marks(sides[1].iter().copied(), pair, Role::Other));
                // Follow one digit out of each cell: the one its colour
                // would be if colour 0 were the lower digit.
                let links = used
                    .iter()
                    .map(|&(from, to)| {
                        let d = if colour[from] == Some(0) { lo } else { hi };
                        Link {
                            from: (from, d),
                            to: (to, d),
                            kind: LinkKind::Weak,
                        }
                    })
                    .collect();
                Pattern {
                    cells,
                    marks,
                    links,
                    ..Pattern::default()
                }
            });
            let removals = targets.iter().map(|&t| (t, pair)).collect();
            if let Some(step) = self.eliminating(Technique::RemotePair, removals, pattern, why) {
                return Some(step);
            }
        }
        None
    }

    /// The shortest chain on one digit.
    pub(super) fn x_chain(&self) -> Option<Step> {
        self.chain_step(Technique::XChain, X_CHAIN)
    }

    /// The shortest chain on one digit that uses a group.
    pub(super) fn grouped_x_chain(&self) -> Option<Step> {
        self.chain_step(Technique::GroupedXChain, GROUPED_X_CHAIN)
    }

    /// The shortest chain through cells with two digits.
    pub(super) fn xy_chain(&self) -> Option<Step> {
        self.chain_step(Technique::XYChain, XY_CHAIN)
    }

    /// The shortest chain of any links.
    pub(super) fn aic(&self) -> Option<Step> {
        self.chain_step(Technique::Aic, AIC)
    }

    /// The shortest chain of any links that passes through an almost
    /// locked set.
    pub(super) fn aic_with_als(&self) -> Option<Step> {
        self.chain_step(Technique::AicWithAls, AIC_WITH_ALS)
    }

    fn chain_step(&self, technique: Technique, rules: Rules) -> Option<Step> {
        let graph = Graph::new(self, rules);
        let Found { nodes, removals } = graph.shortest()?;
        let one_digit = !rules.bivalue();
        // A link meets a node of several cells at the one nearest the node
        // before it (the first node: nearest the second).
        let distance =
            |a: usize, b: usize| row_of(a).abs_diff(row_of(b)) + col_of(a).abs_diff(col_of(b));
        let mut views: Vec<View> = Vec::with_capacity(nodes.len());
        for (i, &n) in nodes.iter().enumerate() {
            let cells: Vec<usize> = cells_in(graph.cells(n)).collect();
            let toward = if i == 0 {
                cells_in(graph.cells(nodes[1])).next().unwrap_or(cells[0])
            } else {
                views[i - 1].at
            };
            let at = *cells
                .iter()
                .min_by_key(|&&c| distance(c, toward))
                .unwrap_or(&cells[0]);
            views.push(View {
                cells,
                digit: graph.digit(n),
                at,
            });
        }
        let (first, last) = (&views[0], &views[views.len() - 1]);
        // The set each link inside an almost locked set passes through.
        let through = graph.inside(&nodes);
        let named = named_sets(&graph, &nodes, &through);
        let why = self.why(|| {
            let sets: Vec<Option<String>> = through
                .iter()
                .map(|s| s.map(|s| graph.sets[s].describe()))
                .collect();
            let intro: String = named
                .iter()
                .map(|&s| format!("{} is an ALS. ", graph.sets[s].describe()))
                .collect();
            format!(
                "{intro}{} {}",
                walk(&views, one_digit, &sets),
                conclusion(first, last, &removals)
            )
        });
        let pattern = self.pattern(|| {
            let links = views
                .windows(2)
                .enumerate()
                .map(|(i, w)| Link {
                    from: (w[0].at, w[0].digit),
                    to: (w[1].at, w[1].digit),
                    kind: if i % 2 == 0 {
                        LinkKind::Strong
                    } else {
                        LinkKind::Weak
                    },
                })
                .collect();
            let mark = |v: &View, role| -> Vec<Mark> {
                v.cells
                    .iter()
                    .map(|&cell| Mark {
                        cell,
                        digit: v.digit,
                        role,
                    })
                    .collect()
            };
            let mut marks = mark(first, Role::Key);
            marks.extend(mark(last, Role::Key));
            for v in &views[1..views.len() - 1] {
                marks.extend(mark(v, Role::Other));
            }
            let mut cells = Vec::new();
            if !one_digit {
                let in_sets = named
                    .iter()
                    .flat_map(|&s| super::cells_in(graph.sets[s].set));
                for c in views
                    .iter()
                    .flat_map(|v| v.cells.iter().copied())
                    .chain(in_sets)
                {
                    if !cells.contains(&c) {
                        cells.push(c);
                    }
                }
            }
            Pattern {
                digit: one_digit.then_some(first.digit),
                cells,
                marks,
                links,
                ..Pattern::default()
            }
        });
        self.eliminating(technique, removals, pattern, why)
    }
}

/// The sets a chain's explanation introduces, each once: the set every
/// link inside an almost locked set passes through, and, for a set node
/// reached only by row, column or box links, the set it was built from.
/// A node two sets share keeps only the first in `Extra.als`; on a link
/// inside the other, the other covers it. The sets come in the order the
/// chain reaches them.
fn named_sets(graph: &Graph, nodes: &[Node], through: &[Option<usize>]) -> Vec<usize> {
    let mut named = Vec::new();
    for (j, &n) in nodes.iter().enumerate() {
        // Node j's links: j - 1 before it, j after it.
        let before = j.checked_sub(1).and_then(|i| through[i]);
        let after = through.get(j).copied().flatten();
        let built_from = if n >= NODES && before.is_none() && after.is_none() {
            graph.extras[n - NODES].als
        } else {
            None
        };
        for set in [built_from, after].into_iter().flatten() {
            if !named.contains(&set) {
                named.push(set);
            }
        }
    }
    named
}

/// A node being the digit, or not: "r1c6 is", "r1c5 or r1c6 is",
/// "r1c5 and r1c6 aren't".
fn phrase(v: &View, true_: bool) -> String {
    match (&v.cells[..], true_) {
        ([c], true) => format!("{} is", rc(*c)),
        ([c], false) => format!("{} isn't", rc(*c)),
        (cells, true) => format!("{} is", either(cells)),
        (cells, false) => format!("{} aren't", cell_list(cells)),
    }
}

/// Cells as one of them: "r1c6", "r1c5 or r1c6".
fn either(cells: &[usize]) -> String {
    listing(cells.iter().map(|&c| rc(c)), "or")
}

/// The chain read from its first end: "If r1c1 isn't 4, r1c6 is, so r4c6
/// isn't, so ...". On one digit the digit is named only once. A link
/// inside an almost locked set names the set (`sets`, one per link).
fn walk(chain: &[View], one_digit: bool, sets: &[Option<String>]) -> String {
    let first = &chain[0];
    let steps: Vec<String> = chain
        .windows(2)
        .enumerate()
        .map(|(i, w)| {
            let (from, to) = (&w[0], &w[1]);
            let d = to.digit;
            if let Some(Some(set)) = sets.get(i) {
                format!("the set {set} then holds {d}, so {} {d}", phrase(to, true))
            } else if to.cells.len() == 1 && to.cells == from.cells {
                if i % 2 == 0 {
                    format!("it's {d}")
                } else {
                    format!("it isn't {d}")
                }
            } else if one_digit {
                phrase(to, i % 2 == 0)
            } else {
                format!("{} {d}", phrase(to, i % 2 == 0))
            }
        })
        .collect();
    format!(
        "If {} {}, {}.",
        phrase(first, false),
        first.digit,
        steps.join(", so ")
    )
}

/// Why the chain's removals follow from one of its ends being true.
fn conclusion(first: &View, last: &View, removals: &[(usize, u16)]) -> String {
    let (x, y) = (first.digit, last.digit);
    if x == y {
        let targets: Vec<usize> = removals.iter().map(|&(c, _)| c).collect();
        let both = if first.cells.len() + last.cells.len() == 2 {
            "both"
        } else {
            "all of them"
        };
        return format!(
            "So {} or {} is {x}, and {} {} {both}, so {} {x}.",
            either(&first.cells),
            either(&last.cells),
            cell_list(&targets),
            if targets.len() == 1 { "sees" } else { "see" },
            if targets.len() == 1 {
                "it can't be"
            } else {
                "they can't be"
            },
        );
    }
    // Each end is its own digit, or sees the other end being its digit.
    let (a, b) = (first.at, last.at);
    let cuts: Vec<String> = removals
        .iter()
        .map(|&(c, _)| {
            let (own, other, theirs) = if c == a { (x, b, y) } else { (y, a, x) };
            format!(
                "{} can't be {theirs} (it's {own}, or it sees {}'s {theirs})",
                rc(c),
                rc(other)
            )
        })
        .collect();
    format!(
        "So {} is {x} or {} is {y}. Either way {}.",
        rc(a),
        rc(b),
        cuts.join(", and ")
    )
}

#[cfg(test)]
mod tests {
    use super::{Graph, MAX_LINKS, NODES};
    use crate::logic::testing::{dealt_states, removals, staged};
    use crate::logic::{LinkKind, Role, Step, Technique};
    use crate::sudoku::idx;

    use LinkKind::{Strong as S, Weak as W};

    /// A chain step's nodes from end to end, checking its links join up.
    fn nodes(step: &Step) -> Vec<(usize, u8)> {
        let links = &step.pattern.links;
        let mut nodes = vec![links[0].from];
        for l in links {
            assert_eq!(l.from, *nodes.last().unwrap(), "{links:?}");
            nodes.push(l.to);
        }
        nodes
    }

    fn kinds(step: &Step) -> Vec<LinkKind> {
        step.pattern.links.iter().map(|l| l.kind).collect()
    }

    /// The marks of `role`, sorted.
    fn marked(step: &Step, role: Role) -> Vec<(usize, u8)> {
        let mut marks: Vec<(usize, u8)> = step
            .pattern
            .marks
            .iter()
            .filter(|m| m.role == role)
            .map(|m| (m.cell, m.digit))
            .collect();
        marks.sort_unstable();
        marks
    }

    /// The two ends of a chain, sorted.
    fn ends(step: &Step) -> Vec<(usize, u8)> {
        let nodes = nodes(step);
        let mut ends = vec![nodes[0], *nodes.last().unwrap()];
        ends.sort_unstable();
        ends
    }

    #[test]
    fn remote_pair_clears_both_digits() {
        // Four cells holding only 2 and 7, each seeing the next: r1c1 and
        // r1c7 share row 1, r1c7 and r3c8 box 3, r3c8 and r8c8 column 8.
        // Two that see each other can't match, so r1c1 and r3c8 are one
        // digit and r1c7 and r8c8 the other. r8c1 sees r1c1 (column 1) and
        // r8c8 (row 8), one of each, so it sees a 2 and a 7.
        let pair: &[u8] = &[2, 7];
        let grid = staged(&[
            (idx(0, 0), pair),
            (idx(0, 6), pair),
            (idx(2, 7), pair),
            (idx(7, 7), pair),
            (idx(7, 0), &[2, 5, 7]),
        ]);
        let step = grid.remote_pair().unwrap();
        assert_eq!(step.technique, Technique::RemotePair);
        assert_eq!(step.pattern.digit, None);
        let both = |cells: [usize; 2]| {
            let mut marks: Vec<(usize, u8)> =
                cells.iter().flat_map(|&c| [(c, 2), (c, 7)]).collect();
            marks.sort_unstable();
            marks
        };
        assert_eq!(marked(&step, Role::Key), both([idx(0, 0), idx(2, 7)]));
        assert_eq!(marked(&step, Role::Other), both([idx(0, 6), idx(7, 7)]));
        assert_eq!(kinds(&step), [W, W, W]);
        assert!(step.why.contains("r8c1"), "{}", step.why);
        assert_eq!(removals(Some(step)), [(idx(7, 0), 1 << 2 | 1 << 7)]);
    }

    #[test]
    fn remote_pair_needs_four_cells() {
        // Three cells of the pair, and r1c4 sees r1c1 and r1c7 of
        // different colours: that's a naked pair, not a Remote Pair.
        let pair: &[u8] = &[2, 7];
        let grid = staged(&[
            (idx(0, 0), pair),
            (idx(0, 6), pair),
            (idx(2, 7), pair),
            (idx(0, 3), &[2, 5, 7]),
        ]);
        assert_eq!(grid.remote_pair(), None);
    }

    #[test]
    fn x_chain_of_five_links() {
        // On 4, rows 1, 4 and 7 hold just two spots each:
        // r1c1=r1c6 -column 6- r4c6=r4c9 -column 9- r7c9=r7c3.
        // If r1c1 isn't 4, r1c6 is, r4c6 isn't, r4c9 is, r7c9 isn't and
        // r7c3 is: one end is 4. r3c3 sees r1c1 (box 1) and r7c3 (column
        // 3). The pads give every other house one or three 4s, so those
        // rows are the only pairs and no shorter chain removes anything.
        const D: u8 = 4;
        let grid = staged(&[
            (idx(0, 0), &[D]),
            (idx(0, 5), &[D]),
            (idx(3, 5), &[D]),
            (idx(3, 8), &[D]),
            (idx(6, 8), &[D]),
            (idx(6, 2), &[D]),
            (idx(2, 2), &[D]),
            (idx(2, 1), &[D]),
            (idx(2, 8), &[D]),
            (idx(4, 2), &[D]),
            (idx(8, 5), &[D]),
        ]);
        let step = grid.x_chain().unwrap();
        assert_eq!(step.technique, Technique::XChain);
        assert_eq!(step.pattern.digit, Some(D));
        assert_eq!(kinds(&step), [S, W, S, W, S]);
        assert_eq!(ends(&step), [(idx(0, 0), D), (idx(6, 2), D)]);
        assert_eq!(marked(&step, Role::Key), ends(&step));
        assert_eq!(marked(&step, Role::Other).len(), 4);
        assert_eq!(removals(Some(step)), [(idx(2, 2), 1 << D)]);
    }

    #[test]
    fn grouped_x_chain_through_a_group() {
        // On 4: row 1 fits it at r1c1 and the group r1c5, r1c6 (box 2).
        // r3c4 sees both group cells (box 2). Column 4 fits 4 only at r3c4
        // and r8c4. If r1c1 isn't 4 the group holds it, so r3c4 isn't and
        // r8c4 is: r1c1 or r8c4 is 4, and r8c1 sees both. r6c1 and r8c9
        // keep column 1 and row 8 from pairing, so no plain X-Chain exists.
        const D: u8 = 4;
        // Each cell's other digit fits nowhere else, so it links nothing.
        let grid = staged(&[
            (idx(0, 0), &[D, 1]),
            (idx(0, 4), &[D, 2]),
            (idx(0, 5), &[D, 3]),
            (idx(2, 3), &[D, 5]),
            (idx(7, 3), &[D, 6]),
            (idx(7, 0), &[D, 7]),
            (idx(5, 0), &[D, 8]),
            (idx(7, 8), &[D, 9]),
        ]);
        assert_eq!(grid.x_chain(), None);
        let step = grid.grouped_x_chain().unwrap();
        assert_eq!(step.technique, Technique::GroupedXChain);
        assert_eq!(step.pattern.digit, Some(D));
        assert_eq!(kinds(&step), [S, W, S]);
        // Both cells of the group are marked.
        assert!(marked(&step, Role::Other).contains(&(idx(0, 4), D)));
        assert!(marked(&step, Role::Other).contains(&(idx(0, 5), D)));
        assert_eq!(removals(Some(step)), [(idx(7, 0), 1 << D)]);
    }

    #[test]
    fn grouped_x_chain_needs_a_group() {
        // A Skyscraper on 4: columns 1 and 5 pair it at r1c1, r7c1 and
        // r2c5, r7c5, and r2c2 sees both tops. No box holds two cells of
        // 4 in one row or column, so there is no group: an X-Chain, not a
        // Grouped X-Chain.
        const D: u8 = 4;
        let grid = staged(&[
            (idx(0, 0), &[D]),
            (idx(6, 0), &[D]),
            (idx(1, 4), &[D]),
            (idx(6, 4), &[D]),
            (idx(1, 1), &[D]),
        ]);
        assert!(grid.x_chain().is_some());
        assert_eq!(grid.grouped_x_chain(), None);
    }

    #[test]
    fn grouped_x_chain_clears_only_cells_seeing_all_of_a_group_end() {
        // Ends: the group r1c5, r1c6 and r6c4. r2c4 sees all three (box
        // 2 and column 4) and loses 4; r5c5 sees r6c4 (box 5) and r1c5
        // (column 5) but not r1c6, so it keeps 4.
        const D: u8 = 4;
        let grid = staged(&[
            (idx(0, 4), &[D]),
            (idx(0, 5), &[D]),
            (idx(5, 3), &[D]),
            (idx(1, 3), &[D]),
            (idx(4, 4), &[D]),
        ]);
        let graph = Graph::new(&grid, super::GROUPED_X_CHAIN);
        let group = (0..graph.len())
            .find(|&n| graph.cells(n) == (1 << idx(0, 4)) | (1 << idx(0, 5)))
            .expect("the group is a node");
        let end = super::node(idx(5, 3), D);
        assert_eq!(graph.removals(group, end), [(idx(1, 3), 1 << D)]);
    }

    #[test]
    fn xy_chain_clears_the_end_digit() {
        // r1c1 {1,2} -2- r1c5 {2,3} -3- r5c5 {3,5} -5- r5c9 {5,1}.
        // If r1c1 isn't 1 it's 2, so r1c5 is 3, r5c5 is 5 and r5c9 is 1.
        // r5c1 sees both ends, so it can't be 1.
        let grid = staged(&[
            (idx(0, 0), &[1, 2]),
            (idx(0, 4), &[2, 3]),
            (idx(4, 4), &[3, 5]),
            (idx(4, 8), &[1, 5]),
            (idx(4, 0), &[1, 8, 9]),
        ]);
        let step = grid.xy_chain().unwrap();
        assert_eq!(step.technique, Technique::XYChain);
        assert_eq!(step.pattern.digit, None);
        assert_eq!(kinds(&step), [S, W, S, W, S, W, S]);
        // Strong links inside a cell, weak ones between cells.
        for l in &step.pattern.links {
            assert_eq!(l.kind == S, l.from.0 == l.to.0, "{l:?}");
        }
        assert_eq!(ends(&step), [(idx(0, 0), 1), (idx(4, 8), 1)]);
        assert_eq!(removals(Some(step)), [(idx(4, 0), 1 << 1)]);
    }

    /// r1c1=1 =cell= r1c1=2 -row 1- r1c4=2 =column 4= r6c4=2 -cell-
    /// r6c4=7 =row 6= r6c1=7. So r1c1 is 1 or r6c1 is 7; they share
    /// column 1, so r6c1 can't be 1 either way. r9c1 keeps column 1 from
    /// being a pair on 1.
    fn mixed_links_board() -> crate::logic::Grid {
        staged(&[
            (idx(0, 0), &[1, 2]),
            (idx(0, 3), &[2, 6, 9]),
            (idx(5, 3), &[2, 7, 8]),
            (idx(5, 0), &[1, 3, 7]),
            (idx(8, 0), &[1, 4, 5]),
        ])
    }

    #[test]
    fn aic_with_mixed_links() {
        let grid = mixed_links_board();
        let step = grid.aic().unwrap();
        assert_eq!(step.technique, Technique::Aic);
        assert_eq!(step.pattern.digit, None);
        assert_eq!(kinds(&step), [S, W, S, W, S]);
        let inside = |kind| {
            step.pattern
                .links
                .iter()
                .filter(|l| l.kind == kind)
                .map(|l| l.from.0 == l.to.0)
                .collect::<Vec<bool>>()
        };
        // Strong and weak links both inside a cell and between cells.
        assert!(inside(S).contains(&true) && inside(S).contains(&false));
        assert!(inside(W).contains(&true) && inside(W).contains(&false));
        assert_eq!(ends(&step), [(idx(0, 0), 1), (idx(5, 0), 7)]);
        assert_eq!(removals(Some(step)), [(idx(5, 0), 1 << 1)]);
    }

    /// FNV-1a: a stable hash, unlike `DefaultHasher`, across toolchains.
    fn fnv(bytes: &[u8], mut h: u64) -> u64 {
        for &b in bytes {
            h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
        h
    }

    /// The digest of every X-Chain, XY-Chain and AIC step along the solves
    /// of `dealt_states`' puzzles by the 39 strategies tudoku had before
    /// chains could hold groups and ALS digits. A new strategy changes the
    /// solver's path, so the walk keeps to those 39.
    const DIGEST: u64 = 12_022_440_975_502_628_499;

    /// `Technique::ALL` as it was before the four strategies of 2026-11-26.
    const ORIGINAL: [Technique; 39] = {
        use Technique::*;
        [
            FullHouse,
            NakedSingle,
            HiddenSingle,
            Pointing,
            Claiming,
            NakedPair,
            HiddenPair,
            NakedTriple,
            HiddenTriple,
            NakedQuad,
            HiddenQuad,
            XWing,
            Skyscraper,
            TwoStringKite,
            Crane,
            EmptyRectangle,
            XYWing,
            UniqueRectangle1,
            UniqueRectangle2,
            UniqueRectangle3,
            UniqueRectangle4,
            Swordfish,
            XYZWing,
            WWing,
            FinnedXWing,
            RemotePair,
            SimpleColouring,
            BugPlusOne,
            Jellyfish,
            FinnedSwordfish,
            WXYZWing,
            FinnedJellyfish,
            XChain,
            XYChain,
            Aic,
            AlsXz,
            AlsXyWing,
            SueDeCoq,
            DeathBlossom,
        ]
    };

    #[test]
    fn chain_steps_are_unchanged() {
        use rand::SeedableRng;
        use rand::rngs::StdRng;
        let mut h = 0xcbf2_9ce4_8422_2325;
        // The puzzles `dealt_states` walks.
        let mut rng = StdRng::seed_from_u64(99);
        for _ in 0..20 {
            let solution = crate::sudoku::full_solution(&mut rng);
            let puzzle = crate::sudoku::dig(&solution, crate::sudoku::CELLS, &mut rng);
            let mut grid = crate::logic::Grid::new(&puzzle);
            while let Some(step) = grid.easiest(&ORIGINAL) {
                for t in [Technique::XChain, Technique::XYChain, Technique::Aic] {
                    if let Some(s) = grid.find(t) {
                        // The pattern as it printed before it had
                        // `all_notes` and `ring`, which no chain sets.
                        let p = &s.pattern;
                        assert!(!p.all_notes && p.ring.is_empty(), "{t:?}");
                        let pattern = format!(
                            "Pattern {{ digit: {:?}, cells: {:?}, houses: {:?}, placed: {:?}, \
                             marks: {:?}, links: {:?} }}",
                            p.digit, p.cells, p.houses, p.placed, p.marks, p.links
                        );
                        let seen = format!("{:?}{:?}{pattern}{}", s.technique, s.effect, s.why);
                        h = fnv(seen.as_bytes(), h);
                    }
                }
                grid.apply(&step);
            }
        }
        assert_eq!(h, DIGEST, "a chain step changed");
    }

    #[test]
    fn aic_with_als_enters_on_one_digit_and_leaves_on_another() {
        // r1c1 {1,2}, r1c5 {2,3,7} and r1c6 {2,7} are an ALS in row 1: three
        // cells fitting 1, 2, 3 and 7. If r1c1 isn't 1, the set has no 1 and
        // holds 2, 3 and 7: r1c5 is 3. Then r5c5 {1,3} isn't 3, so it's 1.
        // r1c1 or r5c5 is 1, and r5c1 sees both. r8c1 and r5c9 keep column
        // 1 and row 5 from pairing.
        let grid = staged(&[
            (idx(0, 0), &[1, 2]),
            (idx(0, 4), &[2, 3, 7]),
            (idx(0, 5), &[2, 7]),
            (idx(4, 4), &[1, 3]),
            (idx(4, 0), &[1, 9]),
            (idx(7, 0), &[1, 8]),
            (idx(4, 8), &[1, 8]),
        ]);
        assert_eq!(grid.aic(), None, "no chain of single candidates does it");
        let step = grid.aic_with_als().unwrap();
        assert_eq!(step.technique, Technique::AicWithAls);
        assert_eq!(kinds(&step), [S, W, S]);
        // In on 1 at r1c1, out on 3 at r1c5.
        assert_eq!(step.pattern.links[0].from, (idx(0, 0), 1));
        assert_eq!(step.pattern.links[0].to, (idx(0, 4), 3));
        assert!(
            step.why.contains("r1c1, r1c5, r1c6 (1, 2, 3, 7)"),
            "{}",
            step.why
        );
        assert_eq!(removals(Some(step)), [(idx(4, 0), 1 << 1)]);
    }

    /// On 2: row 1 fits it at r1c1 and in the ALS r1c5 {2,7}, r1c6
    /// {2,7,9}, so r1c1 and the ALS's 2 are strongly linked through the
    /// row. r3c4 sees both ALS cells (box 2), and column 4 fits 2 only at
    /// r3c4 and r8c4. If r1c1 isn't 2 the ALS holds it, so r3c4 isn't and
    /// r8c4 is: r1c1 or r8c4 is 2, and r8c1 sees both. The pads' other
    /// digits keep them out of any ALS.
    fn als_row_link_board() -> (crate::logic::Grid, Vec<(usize, u16)>) {
        let grid = staged(&[
            (idx(0, 0), &[2, 4]),
            (idx(0, 4), &[2, 7]),
            (idx(0, 5), &[2, 7, 9]),
            (idx(2, 3), &[2, 8]),
            (idx(7, 3), &[2, 6]),
            (idx(7, 0), &[2, 5]),
            (idx(4, 0), &[2, 3, 9]),
            (idx(7, 8), &[2, 1, 3]),
        ]);
        (grid, vec![(idx(7, 0), 1 << 2)])
    }

    #[test]
    fn aic_with_als_links_an_als_through_a_row() {
        let (grid, want) = als_row_link_board();
        let step = grid.aic_with_als().unwrap();
        let into_the_als = step.pattern.links.iter().any(|l| {
            l.kind == S
                && [l.from, l.to].contains(&(idx(0, 0), 2))
                && [l.from, l.to]
                    .iter()
                    .any(|&(c, d)| d == 2 && [idx(0, 4), idx(0, 5)].contains(&c))
        });
        assert!(into_the_als, "{:?}", step.pattern.links);
        // The set is named even though no link inside it is used.
        assert!(
            step.why.starts_with("r1c5, r1c6 (2, 7, 9) is an ALS."),
            "{}",
            step.why
        );
        assert_eq!(removals(Some(step)), want);
    }

    #[test]
    fn aic_with_als_needs_an_als() {
        // aic_with_mixed_links's board has no ALS of two or more cells.
        assert_eq!(mixed_links_board().aic_with_als(), None);
    }

    #[test]
    fn aic_with_als_clears_only_cells_seeing_all_of_an_als_end() {
        // Ends: the ALS r1c5 {2,7}, r1c6 {2,7,9} on 2, and r6c4's 2. r2c4
        // sees both ALS cells (box 2) and r6c4 (column 4): it loses 2.
        // r5c5 sees r6c4 (box 5) and r1c5 (column 5) but not r1c6: it
        // keeps 2.
        let grid = staged(&[
            (idx(0, 4), &[2, 7]),
            (idx(0, 5), &[2, 7, 9]),
            (idx(5, 3), &[2, 8]),
            (idx(1, 3), &[2, 5, 6]),
            (idx(4, 4), &[2, 4, 6]),
        ]);
        let graph = Graph::new(&grid, super::AIC_WITH_ALS);
        let als = (0..graph.len())
            .find(|&n| graph.digit(n) == 2 && graph.cells(n) == (1 << idx(0, 4)) | (1 << idx(0, 5)))
            .expect("the ALS's 2 is a node");
        let end = super::node(idx(5, 3), 2);
        assert_eq!(graph.removals(als, end), [(idx(1, 3), 1 << 2)]);
    }

    #[test]
    fn aic_with_als_ignores_a_cells_own_links_inside_a_set() {
        // mixed_links_board's AIC, plus a naked pair r2c2, r3c3 {8,9} in
        // box 1. With r1c1 {1,2} they make an ALS (1, 2, 8 and 9 in three
        // cells) whose link between r1c1's two digits is just r1c1's own
        // strong link. The AIC uses only that, so it passes through no set.
        let mut cells = vec![(idx(1, 1), &[8u8, 9][..]), (idx(2, 2), &[8, 9][..])];
        cells.extend([
            (idx(0, 0), &[1u8, 2][..]),
            (idx(0, 3), &[2, 6, 9][..]),
            (idx(5, 3), &[2, 7, 8][..]),
            (idx(5, 0), &[1, 3, 7][..]),
            (idx(8, 0), &[1, 4, 5][..]),
        ]);
        let grid = staged(&cells);
        assert!(grid.aic().is_some());
        assert_eq!(grid.aic_with_als(), None);
    }

    /// A dealt state (found by the final review) where a two-digit cell
    /// and a naked pair make an ALS whose inside link is also the cell's
    /// own weak and strong links.
    const TWO_DIGIT_CELL_IN_A_SET: (&str, &str) = (
        "800400030073815000506030080302197008900643012060528309035900800600001003700304000",
        "0002062020000c02440260000a00140000000000000002542440500002160000840002040960000920000300000000000000700700000001201800000000000a00000000120000920000000000000900000160000000000c00440000940920003043100841200002302b4000000306302000120000266264062",
    );

    fn board((values, masks): (&str, &str)) -> crate::logic::Grid {
        let values: crate::sudoku::Board = std::array::from_fn(|i| values.as_bytes()[i] - b'0');
        let cands: [u16; crate::sudoku::CELLS] =
            std::array::from_fn(|i| u16::from_str_radix(&masks[3 * i..3 * i + 3], 16).unwrap());
        crate::logic::Grid::with_candidates(&values, &cands)
    }

    #[test]
    fn aic_with_als_reads_weak_links_as_weak() {
        let grid = board(TWO_DIGIT_CELL_IN_A_SET);
        let graph = Graph::new(&grid, super::AIC_WITH_ALS);
        let found = graph.shortest().expect("the board has a chain");
        for (i, set) in graph.inside(&found.nodes).iter().enumerate() {
            assert!(set.is_none() || i % 2 == 0, "weak link {i} read as a set");
        }
        let step = grid.aic_with_als().expect("the board has a chain");
        assert!(!step.why.contains("r8c4 is 2, so the set"), "{}", step.why);
    }

    /// An AIC with ALS introduces exactly the sets its chain uses, each
    /// once, in the order the chain reaches them. A chain uses the set each
    /// link inside an almost locked set passes through, as `inside` reads
    /// it; and, for a set node none of whose links is inside a set, the set
    /// it was built from. A set node two sets share keeps only the first in
    /// `Extra.als`, so when its link runs through the other, that first set
    /// is named only if another link or node earns it. Checked at every
    /// state from X-Chain on, over seed 5's first 40 dealt puzzles.
    #[test]
    fn aic_with_als_names_only_sets_its_links_use() {
        use rand::SeedableRng;
        use rand::rngs::StdRng;
        let mut rng = StdRng::seed_from_u64(5);
        let mut b4_states = 0;
        for _ in 0..40 {
            let solution = crate::sudoku::full_solution(&mut rng);
            let puzzle = crate::sudoku::dig(&solution, crate::sudoku::CELLS, &mut rng);
            let mut grid = crate::logic::Grid::new(&puzzle);
            while let Some(step) = grid.next_step() {
                if step.technique >= Technique::XChain && check_named_sets(&grid) {
                    b4_states += 1;
                }
                grid.apply(&step);
            }
        }
        assert!(
            b4_states > 0,
            "no chain ran a set node through a set it wasn't built from"
        );
    }

    /// Asserts that the AIC with ALS on `grid`, if any, introduces just the
    /// sets its chain uses and lights their cells. Returns whether the old
    /// naming would have named a set the chain doesn't use: the chain runs
    /// a set node through a set it wasn't built from, and earns that first
    /// set nowhere else, where naming `Extra.als` would be wrong.
    fn check_named_sets(grid: &crate::logic::Grid) -> bool {
        let graph = Graph::new(grid, super::AIC_WITH_ALS);
        let Some(found) = graph.shortest() else {
            return false;
        };
        let nodes = &found.nodes;
        let through = graph.inside(nodes);
        // Each set the chain uses, with where along the chain it comes:
        // node j at 2j, link i at 2i + 1.
        let mut earned: Vec<(usize, usize)> = through
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.map(|s| (2 * i + 1, s)))
            .collect();
        let mut not_its_link = Vec::new();
        for (j, &n) in nodes.iter().enumerate().filter(|&(_, &n)| n >= NODES) {
            let sides = [j.checked_sub(1), (j < through.len()).then_some(j)];
            let inside: Vec<usize> = sides.iter().flatten().filter_map(|&i| through[i]).collect();
            match graph.extras[n - NODES].als {
                Some(set) if inside.is_empty() => earned.push((2 * j, set)),
                Some(set) if !inside.contains(&set) => not_its_link.push(set),
                _ => {}
            }
        }
        let mut want: Vec<usize> = earned.iter().map(|&(_, s)| s).collect();
        want.sort_unstable();
        want.dedup();
        let describe = |sets: &[usize]| -> Vec<String> {
            sets.iter().map(|&s| graph.sets[s].describe()).collect()
        };
        let named = super::named_sets(&graph, nodes, &through);
        let mut got = named.clone();
        got.sort_unstable();
        assert_eq!(
            describe(&got),
            describe(&want),
            "not the sets used, once each"
        );
        let first = |s: usize| earned.iter().filter(|e| e.1 == s).map(|e| e.0).min();
        assert!(
            named.windows(2).all(|w| first(w[0]) < first(w[1])),
            "out of chain order: {:?}",
            describe(&named)
        );
        // The step introduces just those sets, and lights their cells and
        // the chain's.
        let shown = grid.aic_with_als().unwrap();
        let intro: String = describe(&named)
            .iter()
            .map(|s| format!("{s} is an ALS. "))
            .collect();
        assert!(
            shown
                .why
                .strip_prefix(&intro)
                .is_some_and(|walk| walk.starts_with("If ")),
            "{}",
            shown.why
        );
        let mut cells: Vec<usize> = nodes
            .iter()
            .flat_map(|&n| super::cells_in(graph.cells(n)))
            .chain(
                named
                    .iter()
                    .flat_map(|&s| super::cells_in(graph.sets[s].set)),
            )
            .collect();
        cells.sort_unstable();
        cells.dedup();
        let mut lit = shown.pattern.cells.clone();
        lit.sort_unstable();
        assert_eq!(lit, cells, "{}", shown.why);
        not_its_link.iter().any(|s| !want.contains(s))
    }

    #[test]
    fn chains_never_exceed_eleven_links() {
        let mut longest = 0;
        dealt_states(|grid, _, _| {
            for t in [
                Technique::XChain,
                Technique::GroupedXChain,
                Technique::XYChain,
                Technique::Aic,
                Technique::AicWithAls,
            ] {
                if let Some(step) = grid.find(t) {
                    longest = longest.max(step.pattern.links.len());
                }
            }
        });
        assert!(longest <= MAX_LINKS, "a chain of {longest} links");
        assert!(longest > 3, "only the shortest chains came up");
    }
}
