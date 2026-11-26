//! Throwaway spike: candidate strategies bolted onto tudoku's solver from
//! outside, to count what each would change. Not product code.

use rand::SeedableRng;
use rand::rngs::StdRng;
use std::collections::{HashSet, VecDeque};
use std::sync::OnceLock;
use tudoku_core::deal::level_of;
use tudoku_core::logic::{Effect, Grid, Technique};
use tudoku_core::sudoku::{self, Board, CELLS, HOUSES};

type Cells = u128;
type Removals = Vec<(usize, u16)>;

struct Geo {
    sees: [Cells; 81],
    house: [Cells; 27], // rows 0-8, columns 9-17, boxes 18-26
    row: [usize; 81],
    col: [usize; 81],
    bx: [usize; 81],
    rects: Vec<[usize; 4]>, // corners r1c1 r1c2 r2c1 r2c2, spanning exactly two boxes
}

static GEO: OnceLock<Geo> = OnceLock::new();

fn geo() -> &'static Geo {
    GEO.get_or_init(|| {
        let mut g = Geo {
            sees: [0; 81],
            house: [0; 27],
            row: [0; 81],
            col: [0; 81],
            bx: [0; 81],
            rects: vec![],
        };
        for c in 0..81 {
            g.row[c] = c / 9;
            g.col[c] = c % 9;
            g.bx[c] = (c / 27) * 3 + (c % 9) / 3;
        }
        for (h, cells) in HOUSES.iter().enumerate() {
            for &c in cells.iter() {
                g.house[h] |= 1u128 << c;
            }
        }
        for a in 0..81 {
            for b in 0..81 {
                if a != b && (g.row[a] == g.row[b] || g.col[a] == g.col[b] || g.bx[a] == g.bx[b]) {
                    g.sees[a] |= 1u128 << b;
                }
            }
        }
        for r1 in 0..9 {
            for r2 in r1 + 1..9 {
                for c1 in 0..9 {
                    for c2 in c1 + 1..9 {
                        if (r1 / 3 == r2 / 3) != (c1 / 3 == c2 / 3) {
                            g.rects.push([r1 * 9 + c1, r1 * 9 + c2, r2 * 9 + c1, r2 * 9 + c2]);
                        }
                    }
                }
            }
        }
        g
    })
}

fn cells_in(mut s: Cells) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        (s != 0).then(|| {
            let c = s.trailing_zeros() as usize;
            s &= s - 1;
            c
        })
    })
}

fn digits(mut m: u16) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        (m != 0).then(|| {
            let d = m.trailing_zeros() as usize;
            m &= m - 1;
            d
        })
    })
}

fn bit(c: usize) -> Cells {
    1u128 << c
}

struct S<'a> {
    g: &'a Geo,
    v: &'a Board,
    k: &'a [u16; 81],
    givens: &'a Board,
    spots: [Cells; 10],
}

fn spots_of(k: &[u16; 81]) -> [Cells; 10] {
    let mut sp = [0; 10];
    for (c, &m) in k.iter().enumerate() {
        for d in digits(m) {
            sp[d] |= bit(c);
        }
    }
    sp
}

fn targets_seeing_all(s: &S, d: usize, holders: Cells, exclude: Cells) -> Cells {
    let mut t = s.spots[d] & !exclude & !holders;
    for c in cells_in(holders) {
        t &= s.g.sees[c];
    }
    t
}

fn as_removals(t: Cells, d: usize) -> Removals {
    cells_in(t).map(|c| (c, 1u16 << d)).collect()
}

// ---------- Unique Rectangle Type 5 (Sudoku Coach) ----------
fn ur5(s: &S) -> Option<Removals> {
    for cs in &s.g.rects {
        if cs.iter().any(|&c| s.v[c] != 0) {
            continue;
        }
        let common = cs.iter().fold(0x3FEu16, |m, &c| m & s.k[c]);
        for a in digits(common) {
            for b in digits(common).filter(|&b| b > a) {
                let ab = (1u16 << a) | (1 << b);
                let ex: Vec<u16> = cs.iter().map(|&c| s.k[c] & !ab).collect();
                let union = ex.iter().fold(0, |m, &e| m | e);
                if union.count_ones() != 1 {
                    continue;
                }
                let holders: Cells = (0..4).filter(|&i| ex[i] != 0).fold(0, |m, i| m | bit(cs[i]));
                let n = holders.count_ones();
                if !(2..=3).contains(&n) {
                    continue;
                }
                let x = union.trailing_zeros() as usize;
                let all = cs.iter().fold(0, |m, &c| m | bit(c));
                let t = targets_seeing_all(s, x, holders, all);
                if t != 0 {
                    return Some(as_removals(t, x));
                }
            }
        }
    }
    None
}

// ---------- Hidden Rectangle, type 1 (SudokuWiki) ----------
fn hidden_rect(s: &S) -> Option<Removals> {
    for cs in &s.g.rects {
        if cs.iter().any(|&c| s.v[c] != 0) {
            continue;
        }
        let common = cs.iter().fold(0x3FEu16, |m, &c| m & s.k[c]);
        for a in digits(common) {
            for b in digits(common).filter(|&b| b > a) {
                let ab = (1u16 << a) | (1 << b);
                for i in 0..4 {
                    if s.k[cs[i]] != ab {
                        continue;
                    }
                    let di = 3 - i;
                    let (d, rp, cp) = (cs[di], cs[di ^ 1], cs[di ^ 2]);
                    let rowh = s.g.house[s.g.row[d]];
                    let colh = s.g.house[9 + s.g.col[d]];
                    for (x, y) in [(a, b), (b, a)] {
                        if s.spots[x] & rowh == bit(d) | bit(rp)
                            && s.spots[x] & colh == bit(d) | bit(cp)
                            && s.k[d] & (1 << y) != 0
                        {
                            return Some(vec![(d, 1 << y)]);
                        }
                    }
                }
            }
        }
    }
    None
}

// ---------- Avoidable Rectangle, types 1 and 2 ----------
fn avoidable_rect(s: &S) -> Option<Removals> {
    let solved_ng = |c: usize| s.v[c] != 0 && s.givens[c] == 0;
    for cs in &s.g.rects {
        let open: Vec<usize> = (0..4).filter(|&i| s.v[cs[i]] == 0).collect();
        let shut: Vec<usize> = (0..4).filter(|&i| s.v[cs[i]] != 0).collect();
        if !shut.iter().all(|&i| solved_ng(cs[i])) {
            continue;
        }
        if open.len() == 1 {
            let di = open[0];
            let (a, rp, cp) = (cs[3 - di], cs[di ^ 1], cs[di ^ 2]);
            let x = s.v[a] as usize;
            if s.v[rp] == s.v[cp] && s.k[cs[di]] & (1 << x) != 0 {
                return Some(vec![(cs[di], 1 << x)]);
            }
        } else if open.len() == 2 {
            let (i1, i2) = (shut[0], shut[1]);
            if i1 ^ i2 == 3 {
                continue; // diagonal
            }
            let (a, b) = (s.v[cs[i1]] as usize, s.v[cs[i2]] as usize);
            let (qa, qb) = (cs[3 - i1], cs[3 - i2]);
            let (ka, kb) = (s.k[qa], s.k[qb]);
            if ka.count_ones() == 2 && kb.count_ones() == 2 && ka & (1 << a) != 0 && kb & (1 << b) != 0 {
                let (za, zb) = (ka & !(1 << a), kb & !(1 << b));
                if za == zb {
                    let z = za.trailing_zeros() as usize;
                    let t = targets_seeing_all(s, z, bit(qa) | bit(qb), 0);
                    if t != 0 {
                        return Some(as_removals(t, z));
                    }
                }
            }
        }
    }
    None
}

// ---------- n-Y-Wing as a bent set: n cells, n digits, one loose digit ----------
fn bent(s: &S, nmin: usize, nmax: usize) -> Option<Removals> {
    let uns: Vec<usize> =
        (0..81).filter(|&c| s.v[c] == 0 && s.k[c].count_ones() as usize <= nmax).collect();
    for &p in &uns {
        let q: Vec<usize> = uns.iter().copied().filter(|&c| s.g.sees[p] & bit(c) != 0).collect();
        let mut holders = [0u128; 10];
        for d in digits(s.k[p]) {
            holders[d] |= bit(p);
        }
        let mut chosen = vec![p];
        if let Some(r) = bent_dfs(s, &q, 0, &mut chosen, s.k[p], &mut holders, 0, nmin, nmax) {
            return Some(r);
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn bent_dfs(
    s: &S,
    q: &[usize],
    start: usize,
    chosen: &mut Vec<usize>,
    union: u16,
    holders: &mut [Cells; 10],
    loose: u16,
    nmin: usize,
    nmax: usize,
) -> Option<Removals> {
    let n = chosen.len();
    if n >= nmin && union.count_ones() as usize == n && loose.count_ones() == 1 {
        let z = loose.trailing_zeros() as usize;
        let set = chosen.iter().fold(0, |m, &c| m | bit(c));
        let t = targets_seeing_all(s, z, holders[z], set);
        if t != 0 {
            return Some(as_removals(t, z));
        }
    }
    if n == nmax {
        return None;
    }
    for i in start..q.len() {
        let c = q[i];
        let u = union | s.k[c];
        if u.count_ones() as usize > nmax {
            continue;
        }
        let mut lo = loose;
        for d in digits(s.k[c]) {
            if holders[d] & !s.g.sees[c] != 0 {
                lo |= 1 << d;
            }
        }
        if lo.count_ones() >= 2 {
            continue;
        }
        for d in digits(s.k[c]) {
            holders[d] |= bit(c);
        }
        chosen.push(c);
        let r = bent_dfs(s, q, i + 1, chosen, u, holders, lo, nmin, nmax);
        chosen.pop();
        for d in digits(s.k[c]) {
            holders[d] &= !bit(c);
        }
        if r.is_some() {
            return r;
        }
    }
    None
}

// ---------- ALS-XZ as tudoku builds it (one house, <= 4 cells), every elimination ----------
struct Als {
    set: Cells,
    digits: u16,
    spots: [Cells; 10],
    seers: [Cells; 10],
}

fn als_list(s: &S) -> Vec<Als> {
    let mut seen = HashSet::new();
    let mut out = vec![];
    for h in 0..27 {
        let cells: Vec<usize> = cells_in(s.g.house[h]).filter(|&c| s.v[c] == 0).collect();
        grow(s, &cells, 0, 0, 0, 0, &mut seen, &mut out);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn grow(
    s: &S,
    cells: &[usize],
    from: usize,
    set: Cells,
    digs: u16,
    n: usize,
    seen: &mut HashSet<Cells>,
    out: &mut Vec<Als>,
) {
    for i in from..cells.len() {
        let c = cells[i];
        let d2 = digs | s.k[c];
        if d2.count_ones() as usize > 5 {
            continue;
        }
        let set2 = set | bit(c);
        if d2.count_ones() as usize == n + 2 && seen.insert(set2) {
            let mut spots = [0; 10];
            let mut seers = [0; 10];
            for d in digits(d2) {
                seers[d] = !0;
                for x in cells_in(set2).filter(|&x| s.k[x] & (1 << d) != 0) {
                    spots[d] |= bit(x);
                    seers[d] &= s.g.sees[x];
                }
            }
            out.push(Als { set: set2, digits: d2, spots, seers });
        }
        if n + 1 < 4 {
            grow(s, cells, i + 1, set2, d2, n + 1, seen, out);
        }
    }
}

fn als_xz_all(s: &S) -> HashSet<(usize, usize)> {
    let sets = als_list(s);
    let mut out = HashSet::new();
    for i in 0..sets.len() {
        for j in i + 1..sets.len() {
            let (a, b) = (&sets[i], &sets[j]);
            let common = a.digits & b.digits;
            if a.set & b.set != 0 || common.count_ones() < 2 {
                continue;
            }
            for x in digits(common) {
                if b.spots[x] & !a.seers[x] != 0 {
                    continue;
                }
                for z in digits(common & !(1 << x)) {
                    let t = a.seers[z] & b.seers[z] & s.spots[z] & !(a.set | b.set);
                    for c in cells_in(t) {
                        out.insert((c, z));
                    }
                }
            }
        }
    }
    out
}

// ---------- Grouped X-Chain ----------
fn grouped_x_chain(s: &S, max_links: u8) -> Option<Removals> {
    for d in 1..=9 {
        let sp = s.spots[d];
        if sp == 0 {
            continue;
        }
        let mut nodes: Vec<Cells> = cells_in(sp).map(bit).collect();
        for b in 0..9 {
            let bh = s.g.house[18 + b];
            for r in (b / 3) * 3..(b / 3) * 3 + 3 {
                let m = sp & bh & s.g.house[r];
                if m.count_ones() >= 2 {
                    nodes.push(m);
                }
            }
            for c in (b % 3) * 3..(b % 3) * 3 + 3 {
                let m = sp & bh & s.g.house[9 + c];
                if m.count_ones() >= 2 {
                    nodes.push(m);
                }
            }
        }
        let n = nodes.len();
        let mut strong = vec![vec![]; n];
        let mut weak = vec![vec![]; n];
        for i in 0..n {
            for j in 0..n {
                if i == j || nodes[i] & nodes[j] != 0 {
                    continue;
                }
                if cells_in(nodes[i]).all(|c| nodes[j] & !s.g.sees[c] == 0) {
                    weak[i].push(j);
                }
                let both = nodes[i] | nodes[j];
                if (0..27).any(|h| both & !s.g.house[h] == 0 && sp & s.g.house[h] == both) {
                    strong[i].push(j);
                }
            }
        }
        for st in 0..n {
            const NONE: usize = usize::MAX;
            let mut parent = vec![NONE; 2 * n];
            let mut depth = vec![0u8; 2 * n];
            let mut queue = VecDeque::new();
            parent[st * 2] = st * 2;
            for &t in &strong[st] {
                let id = t * 2 + 1;
                if parent[id] == NONE {
                    parent[id] = st * 2;
                    depth[id] = 1;
                    queue.push_back(id);
                }
            }
            while let Some(id) = queue.pop_front() {
                let (node, par, dep) = (id / 2, id % 2, depth[id]);
                if par == 1 && dep >= 3 {
                    let ends = nodes[st] | nodes[node];
                    let mut t = sp & !ends;
                    for c in cells_in(ends) {
                        t &= s.g.sees[c];
                    }
                    if t != 0 {
                        // the chain's nodes must not share cells
                        let mut used: Cells = 0;
                        let mut ok = true;
                        let mut at = id;
                        loop {
                            let nd = nodes[at / 2];
                            if used & nd != 0 {
                                ok = false;
                                break;
                            }
                            used |= nd;
                            if at == st * 2 {
                                break;
                            }
                            at = parent[at];
                        }
                        if ok {
                            return Some(as_removals(t, d));
                        }
                    }
                }
                if dep >= max_links {
                    continue;
                }
                let (nexts, np) = if par == 1 { (&weak[node], 0) } else { (&strong[node], 1) };
                for &m in nexts {
                    let mid = m * 2 + np;
                    if parent[mid] == NONE {
                        parent[mid] = id;
                        depth[mid] = dep + 1;
                        queue.push_back(mid);
                    }
                }
            }
        }
    }
    None
}

// ---------- 3D Medusa ----------
const TRAP: u8 = 1; // candidate seeing both colours (Sudoku Coach's rule)
const WRAP: u8 = 2; // a colour twice in a cell, or a digit twice in a house
const EMPTY: u8 = 4; // a cell whose every candidate sees one colour

fn medusa(s: &S, rules: u8) -> Option<Removals> {
    let nid = |c: usize, d: usize| c * 10 + d;
    let mut adj: Vec<Vec<usize>> = vec![vec![]; 810];
    for c in 0..81 {
        if s.v[c] == 0 && s.k[c].count_ones() == 2 {
            let ds: Vec<usize> = digits(s.k[c]).collect();
            adj[nid(c, ds[0])].push(nid(c, ds[1]));
            adj[nid(c, ds[1])].push(nid(c, ds[0]));
        }
    }
    for h in 0..27 {
        for d in 1..=9 {
            let m = s.spots[d] & s.g.house[h];
            if m.count_ones() == 2 {
                let cs: Vec<usize> = cells_in(m).collect();
                adj[nid(cs[0], d)].push(nid(cs[1], d));
                adj[nid(cs[1], d)].push(nid(cs[0], d));
            }
        }
    }
    let mut colour = [-1i8; 810];
    for seed in 0..810 {
        if adj[seed].is_empty() || colour[seed] >= 0 {
            continue;
        }
        let mut cluster = vec![seed];
        colour[seed] = 0;
        let mut clash = false;
        let mut i = 0;
        while i < cluster.len() {
            let x = cluster[i];
            i += 1;
            for &y in &adj[x] {
                if colour[y] < 0 {
                    colour[y] = 1 - colour[x];
                    cluster.push(y);
                } else if colour[y] == colour[x] {
                    clash = true;
                }
            }
        }
        if clash || cluster.len() < 2 {
            continue;
        }
        let mut cellcol = [[0u16; 81]; 2]; // per colour, per cell: coloured digits
        let mut digcol = [[0u128; 10]; 2]; // per colour, per digit: cells
        for &x in &cluster {
            let (c, d, k) = (x / 10, x % 10, colour[x] as usize);
            cellcol[k][c] |= 1 << d;
            digcol[k][d] |= bit(c);
        }
        let mut false_colour = None;
        if rules & WRAP != 0 {
            for k in 0..2 {
                if (0..81).any(|c| cellcol[k][c].count_ones() >= 2)
                    || (1..=9).any(|d| (0..27).any(|h| (digcol[k][d] & s.g.house[h]).count_ones() >= 2))
                {
                    false_colour = Some(k);
                    break;
                }
            }
        }
        if false_colour.is_none() && rules & EMPTY != 0 {
            'cells: for c in 0..81 {
                if s.v[c] != 0 || cellcol[0][c] | cellcol[1][c] != 0 {
                    continue;
                }
                for k in 0..2 {
                    if digits(s.k[c]).all(|d| digcol[k][d] & s.g.sees[c] != 0) {
                        false_colour = Some(k);
                        break 'cells;
                    }
                }
            }
        }
        if let Some(k) = false_colour {
            let mut rem = vec![];
            for c in 0..81 {
                if cellcol[k][c] != 0 {
                    rem.push((c, cellcol[k][c]));
                }
            }
            return Some(rem);
        }
        if rules & TRAP != 0 {
            let mut rem = vec![];
            for c in 0..81 {
                if s.v[c] != 0 {
                    continue;
                }
                let coloured = cellcol[0][c] | cellcol[1][c];
                let mut m = 0u16;
                for d in digits(s.k[c] & !coloured) {
                    let both_in_cell = cellcol[0][c] != 0 && cellcol[1][c] != 0;
                    let sees0 = digcol[0][d] & s.g.sees[c] != 0;
                    let sees1 = digcol[1][d] & s.g.sees[c] != 0;
                    let mixed = (cellcol[0][c] != 0 && sees1) || (cellcol[1][c] != 0 && sees0);
                    if both_in_cell || (sees0 && sees1) || mixed {
                        m |= 1 << d;
                    }
                }
                if m != 0 {
                    rem.push((c, m));
                }
            }
            if !rem.is_empty() {
                return Some(rem);
            }
        }
    }
    None
}

// ---------- General AIC by implication closure: singles, optional groups and ALS nodes ----------
// Every link is a fact about the current grid, so any implication path is sound.
fn aic_general(s: &S, groups: bool, als_max: usize, cap: u32, als_house: bool) -> Option<Removals> {
    use std::collections::HashMap;
    let mut nodes: Vec<(Cells, usize)> = vec![];
    let mut index: HashMap<(Cells, usize), usize> = HashMap::new();
    let mut add = |m: Cells, d: usize, nodes: &mut Vec<(Cells, usize)>| -> usize {
        *index.entry((m, d)).or_insert_with(|| {
            nodes.push((m, d));
            nodes.len() - 1
        })
    };
    for c in 0..81 {
        for d in digits(s.k[c]) {
            add(bit(c), d, &mut nodes);
        }
    }
    if groups {
        for d in 1..=9 {
            let sp = s.spots[d];
            for b in 0..9 {
                let bh = s.g.house[18 + b];
                for r in (b / 3) * 3..(b / 3) * 3 + 3 {
                    let m = sp & bh & s.g.house[r];
                    if m.count_ones() >= 2 {
                        add(m, d, &mut nodes);
                    }
                }
                for c in (b % 3) * 3..(b % 3) * 3 + 3 {
                    let m = sp & bh & s.g.house[9 + c];
                    if m.count_ones() >= 2 {
                        add(m, d, &mut nodes);
                    }
                }
            }
        }
    }
    let mut als_pairs: Vec<(usize, usize)> = vec![];
    let first_als = nodes.len();
    if als_max >= 2 {
        for a in als_list_max(s, als_max).iter().filter(|a| a.set.count_ones() >= 2) {
            let ids: Vec<usize> = digits(a.digits).map(|d| add(a.spots[d], d, &mut nodes)).collect();
            for i in 0..ids.len() {
                for j in i + 1..ids.len() {
                    als_pairs.push((ids[i], ids[j]));
                }
            }
        }
    }
    let v = nodes.len();
    let w = v.div_ceil(64);
    let mut strong = vec![0u64; v * w];
    let mut weak = vec![0u64; v * w];
    let set = |rows: &mut Vec<u64>, i: usize, j: usize| {
        rows[i * w + j / 64] |= 1 << (j % 64);
        rows[j * w + i / 64] |= 1 << (i % 64);
    };
    let lookup: HashMap<(Cells, usize), usize> =
        nodes.iter().enumerate().map(|(i, &(m, d))| ((m, d), i)).collect();
    for (i, &(m, d)) in nodes.iter().enumerate() {
        for h in 0..27 {
            if m & !s.g.house[h] != 0 {
                continue;
            }
            let comp = s.spots[d] & s.g.house[h] & !m;
            if let Some(&j) = lookup.get(&(comp, d)) {
                if !als_house && (i >= first_als || j >= first_als) {
                    continue;
                }
                set(&mut strong, i, j);
            }
        }
    }
    for c in 0..81 {
        let ds: Vec<usize> = digits(s.k[c]).collect();
        if ds.len() == 2 {
            set(&mut strong, lookup[&(bit(c), ds[0])], lookup[&(bit(c), ds[1])]);
        }
        for a in 0..ds.len() {
            for b in a + 1..ds.len() {
                set(&mut weak, lookup[&(bit(c), ds[a])], lookup[&(bit(c), ds[b])]);
            }
        }
    }
    for &(i, j) in &als_pairs {
        set(&mut strong, i, j);
    }
    let mut by_digit: Vec<Vec<usize>> = vec![vec![]; 10];
    for (i, &(_, d)) in nodes.iter().enumerate() {
        by_digit[d].push(i);
    }
    for list in &by_digit {
        for a in 0..list.len() {
            for b in a + 1..list.len() {
                let (mi, mj) = (nodes[list[a]].0, nodes[list[b]].0);
                if mi & mj == 0 && cells_in(mi).all(|c| mj & !s.g.sees[c] == 0) {
                    set(&mut weak, list[a], list[b]);
                }
            }
        }
    }
    let row_or = |rows: &Vec<u64>, frontier: &[u64], out: &mut Vec<u64>| {
        for (wi, &fw) in frontier.iter().enumerate() {
            let mut f = fw;
            while f != 0 {
                let i = wi * 64 + f.trailing_zeros() as usize;
                f &= f - 1;
                for k in 0..w {
                    out[k] |= rows[i * w + k];
                }
            }
        }
    };
    for st in 0..v {
        let mut falses = vec![0u64; w];
        let mut trues = vec![0u64; w];
        falses[st / 64] |= 1 << (st % 64);
        let mut frontier = falses.clone();
        let mut depth = 0;
        loop {
            let mut nt = vec![0u64; w];
            row_or(&strong, &frontier, &mut nt);
            for k in 0..w {
                nt[k] &= !trues[k];
            }
            depth += 1;
            if nt.iter().all(|&x| x == 0) || (cap > 0 && depth > cap) {
                break;
            }
            for k in 0..w {
                trues[k] |= nt[k];
            }
            let mut nf = vec![0u64; w];
            row_or(&weak, &nt, &mut nf);
            for k in 0..w {
                nf[k] &= !falses[k];
                falses[k] |= nf[k];
            }
            depth += 1;
            if nf.iter().all(|&x| x == 0) || (cap > 0 && depth > cap) {
                break;
            }
            frontier = nf;
        }
        // st false => q true, so st or q is true
        let (ms, ds) = nodes[st];
        for (wi, &tw) in trues.iter().enumerate() {
            let mut f = tw;
            while f != 0 {
                let q = wi * 64 + f.trailing_zeros() as usize;
                f &= f - 1;
                let (mq, dq) = nodes[q];
                if ds == dq {
                    let ends = ms | mq;
                    let mut t = s.spots[ds] & !ends;
                    for c in cells_in(ends) {
                        t &= s.g.sees[c];
                    }
                    if q == st && ms.count_ones() == 1 {
                        let c = ms.trailing_zeros() as usize;
                        let other = s.k[c] & !(1 << ds);
                        if other != 0 {
                            return Some(vec![(c, other)]);
                        }
                    }
                    if t != 0 {
                        return Some(as_removals(t, ds));
                    }
                } else if ms.count_ones() == 1 && mq.count_ones() == 1 {
                    let (a, b) = (ms.trailing_zeros() as usize, mq.trailing_zeros() as usize);
                    let mut rem = vec![];
                    if a == b {
                        let other = s.k[a] & !(1 << ds) & !(1 << dq);
                        if other != 0 {
                            rem.push((a, other));
                        }
                    } else if s.g.sees[a] & bit(b) != 0 {
                        if s.k[a] & (1 << dq) != 0 {
                            rem.push((a, 1 << dq));
                        }
                        if s.k[b] & (1 << ds) != 0 {
                            rem.push((b, 1 << ds));
                        }
                    }
                    if !rem.is_empty() {
                        return Some(rem);
                    }
                }
            }
        }
    }
    None
}

fn als_list_max(s: &S, max: usize) -> Vec<Als> {
    let mut seen = HashSet::new();
    let mut out = vec![];
    for h in 0..27 {
        let cells: Vec<usize> = cells_in(s.g.house[h]).filter(|&c| s.v[c] == 0).collect();
        grow_max(s, &cells, 0, 0, 0, 0, max, &mut seen, &mut out);
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn grow_max(
    s: &S,
    cells: &[usize],
    from: usize,
    set: Cells,
    digs: u16,
    n: usize,
    max: usize,
    seen: &mut HashSet<Cells>,
    out: &mut Vec<Als>,
) {
    for i in from..cells.len() {
        let c = cells[i];
        let d2 = digs | s.k[c];
        if d2.count_ones() as usize > max + 1 {
            continue;
        }
        let set2 = set | bit(c);
        if d2.count_ones() as usize == n + 2 && seen.insert(set2) {
            let mut spots = [0; 10];
            let mut seers = [0; 10];
            for d in digits(d2) {
                seers[d] = !0;
                for x in cells_in(set2).filter(|&x| s.k[x] & (1 << d) != 0) {
                    spots[d] |= bit(x);
                    seers[d] &= s.g.sees[x];
                }
            }
            out.push(Als { set: set2, digits: d2, spots, seers });
        }
        if n + 1 < max {
            grow_max(s, cells, i + 1, set2, d2, n + 1, max, seen, out);
        }
    }
}

// ---------- ALS-XZ with bigger sets, singly and doubly linked ----------
fn als_xz_big(s: &S, max: usize) -> Option<Removals> {
    let sets = als_list_max(s, max);
    for i in 0..sets.len() {
        for j in i + 1..sets.len() {
            let (a, b) = (&sets[i], &sets[j]);
            let common = a.digits & b.digits;
            if a.set & b.set != 0 || common.count_ones() < 2 {
                continue;
            }
            let rcc: Vec<usize> = digits(common).filter(|&x| b.spots[x] & !a.seers[x] == 0).collect();
            if rcc.is_empty() {
                continue;
            }
            let both = a.set | b.set;
            let mut rem: Vec<(usize, u16)> = vec![];
            let push = |t: Cells, d: usize, rem: &mut Vec<(usize, u16)>| {
                for c in cells_in(t) {
                    rem.push((c, 1 << d));
                }
            };
            for &x in &rcc {
                for z in digits(common & !(1 << x)) {
                    push(a.seers[z] & b.seers[z] & s.spots[z] & !both, z, &mut rem);
                }
            }
            if rcc.len() >= 2 {
                for &x in &rcc {
                    push(a.seers[x] & b.seers[x] & s.spots[x] & !both, x, &mut rem);
                }
                let linked: u16 = rcc.iter().fold(0, |m, &x| m | 1 << x);
                for set in [a, b] {
                    for d in digits(set.digits & !linked) {
                        push(set.seers[d] & s.spots[d] & !both, d, &mut rem);
                    }
                }
            }
            if !rem.is_empty() {
                return Some(rem);
            }
        }
    }
    None
}

// ---------- Forcing chains with singles propagation (reference only: a spec non-goal) ----------
fn place(v: &mut Board, k: &mut [u16; 81], g: &Geo, c: usize, d: usize) {
    v[c] = d as u8;
    k[c] = 0;
    for p in cells_in(g.sees[c]) {
        k[p] &= !(1 << d);
    }
}

fn propagate(v: &mut Board, k: &mut [u16; 81], g: &Geo) -> bool {
    loop {
        let mut changed = false;
        for c in 0..81 {
            if v[c] == 0 {
                if k[c] == 0 {
                    return false;
                }
                if k[c].count_ones() == 1 {
                    let d = k[c].trailing_zeros() as usize;
                    place(v, k, g, c, d);
                    changed = true;
                }
            }
        }
        for h in 0..27 {
            for d in 1..=9usize {
                if cells_in(g.house[h]).any(|c| v[c] as usize == d) {
                    continue;
                }
                let sp: Vec<usize> = cells_in(g.house[h]).filter(|&c| k[c] & (1 << d) != 0).collect();
                if sp.is_empty() {
                    return false;
                }
                if sp.len() == 1 {
                    place(v, k, g, sp[0], d);
                    changed = true;
                }
            }
        }
        if !changed {
            return true;
        }
    }
}

fn forcing(s: &S) -> Option<Removals> {
    let mut branch: std::collections::HashMap<(usize, usize), Option<[u16; 81]>> = Default::default();
    for c in 0..81 {
        for d in digits(s.k[c]) {
            let (mut v, mut k) = (*s.v, *s.k);
            place(&mut v, &mut k, s.g, c, d);
            let ok = propagate(&mut v, &mut k, s.g);
            if !ok {
                return Some(vec![(c, 1 << d)]); // contradiction
            }
            // a placed cell keeps only its digit, for intersecting
            for x in 0..81 {
                if v[x] != 0 {
                    k[x] = 1 << v[x];
                }
            }
            branch.insert((c, d), Some(k));
        }
    }
    let check = |opts: Vec<(usize, usize)>| -> Option<Removals> {
        let mut keep = [0u16; 81];
        for o in &opts {
            let k = branch[o].unwrap();
            for x in 0..81 {
                keep[x] |= k[x];
            }
        }
        let rem: Removals = (0..81)
            .filter(|&x| s.v[x] == 0 && s.k[x] & !keep[x] != 0)
            .map(|x| (x, s.k[x] & !keep[x]))
            .collect();
        (!rem.is_empty()).then_some(rem)
    };
    for c in 0..81 {
        if s.v[c] == 0 {
            if let Some(r) = check(digits(s.k[c]).map(|d| (c, d)).collect()) {
                return Some(r);
            }
        }
    }
    for h in 0..27 {
        for d in 1..=9 {
            let sp: Vec<usize> = cells_in(s.g.house[h] & s.spots[d]).collect();
            if sp.len() >= 2 {
                if let Some(r) = check(sp.iter().map(|&c| (c, d)).collect()) {
                    return Some(r);
                }
            }
        }
    }
    None
}

// ---------- harness ----------
#[derive(Clone, Copy, PartialEq, Debug)]
enum New {
    Ur5,
    HiddenRect,
    AvoidRect,
    YWing567,
    GroupedXChain,
    Medusa(u8),
    Aic { groups: bool, als: usize, cap: u32, house: bool },
    AlsXzBig(usize),
    Forcing,
}

fn new_level(n: New) -> usize {
    match n {
        New::Ur5 | New::HiddenRect | New::AvoidRect => 2,
        New::YWing567 => 3,
        _ => 4,
    }
}

fn before(n: New) -> Option<Technique> {
    match n {
        New::Ur5 | New::HiddenRect | New::AvoidRect => Some(Technique::Swordfish),
        New::YWing567 => Some(Technique::FinnedJellyfish),
        New::GroupedXChain | New::Medusa(_) => Some(Technique::XYChain),
        _ => None, // after everything
    }
}

fn detect(s: &S, n: New) -> Option<Removals> {
    match n {
        New::Ur5 => ur5(s),
        New::HiddenRect => hidden_rect(s),
        New::AvoidRect => avoidable_rect(s),
        New::YWing567 => bent(s, 5, 7),
        New::GroupedXChain => grouped_x_chain(s, 11),
        New::Medusa(r) => medusa(s, r),
        New::Aic { groups, als, cap, house } => aic_general(s, groups, als, cap, house),
        New::AlsXzBig(m) => als_xz_big(s, m),
        New::Forcing => forcing(s),
    }
}

#[derive(Default, Clone, Copy)]
struct Out {
    level: u8, // 0-4, 5 = stuck
    fired: u16,
    violations: u32,
    yw_total: u32,
    yw_covered: u32,
}

fn solve(puzzle: &Board, solution: &Board, cfg: &[New]) -> Out {
    let g = geo();
    let mut out = Out::default();
    let mut grid = Grid::new(puzzle);
    let mut lvl = 0usize;
    for _ in 0..3000 {
        if grid.is_solved() {
            out.level = lvl as u8;
            return out;
        }
        let k = *grid.cands();
        let v = *grid.values();
        let s = S { g, v: &v, k: &k, givens: puzzle, spots: spots_of(&k) };
        let mut moved = false;
        let try_new = |i: usize, n: New, grid: &mut Grid, out: &mut Out, lvl: &mut usize| -> bool {
            let Some(rem) = detect(&s, n) else { return false };
            for &(c, m) in &rem {
                if m & (1 << solution[c]) != 0 {
                    out.violations += 1;
                }
            }
            if n == New::YWing567 {
                let cov = als_xz_all(&s);
                out.yw_total += 1;
                if rem.iter().all(|&(c, m)| cov.contains(&(c, m.trailing_zeros() as usize))) {
                    out.yw_covered += 1;
                }
            }
            let mut nk = k;
            for &(c, m) in &rem {
                nk[c] &= !m;
            }
            *grid = Grid::with_candidates(&v, &nk);
            *lvl = (*lvl).max(new_level(n));
            out.fired |= 1 << i;
            true
        };
        'outer: for &t in Technique::ALL {
            for (i, &n) in cfg.iter().enumerate() {
                if before(n) == Some(t) && try_new(i, n, &mut grid, &mut out, &mut lvl) {
                    moved = true;
                    break 'outer;
                }
            }
            if let Some(st) = grid.find(t) {
                lvl = lvl.max(level_of(st.technique).index());
                grid.apply(&st);
                moved = true;
                break 'outer;
            }
        }
        if !moved {
            for (i, &n) in cfg.iter().enumerate() {
                if before(n).is_none() && try_new(i, n, &mut grid, &mut out, &mut lvl) {
                    moved = true;
                    break;
                }
            }
        }
        if !moved {
            break;
        }
    }
    out.level = 5;
    out
}

fn puzzle(i: u64) -> (Board, Board) {
    let mut rng = StdRng::seed_from_u64(7 * 1_000_000_007 + i);
    let sol = sudoku::full_solution(&mut rng);
    let p = sudoku::dig(&sol, CELLS, &mut rng);
    (p, sol)
}

fn run_on(ids: &[u64], cfg: &[New]) -> Vec<Out> {
    let threads = 16usize;
    let ids = std::sync::Arc::new(ids.to_vec());
    let cfg = std::sync::Arc::new(cfg.to_vec());
    let next = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let hs: Vec<_> = (0..threads)
        .map(|_| {
            let (ids, cfg, next) = (ids.clone(), cfg.clone(), next.clone());
            std::thread::spawn(move || {
                let mut v = vec![];
                loop {
                    let j = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if j >= ids.len() {
                        break;
                    }
                    let (p, sol) = puzzle(ids[j]);
                    v.push((j, solve(&p, &sol, &cfg)));
                }
                v
            })
        })
        .collect();
    let mut all = vec![Out::default(); ids.len()];
    for h in hs {
        for (j, o) in h.join().unwrap() {
            all[j] = o;
        }
    }
    all
}

fn run(n: u64, cfg: &[New]) -> Vec<Out> {
    let ids: Vec<u64> = (0..n).collect();
    run_on(&ids, cfg)
}

const LEVELS: [&str; 6] = ["Easy", "Medium", "Hard", "Master", "Zen", "stuck"];

fn beyond(n: u64) {
    let base = [New::HiddenRect, New::GroupedXChain, New::Medusa(TRAP | WRAP)];
    let t0 = std::time::Instant::now();
    let res = run(n, &base);
    let stalled: Vec<u64> = (0..n).filter(|&i| res[i as usize].level == 5).collect();
    let viol: u32 = res.iter().map(|o| o.violations).sum();
    println!(
        "with HR + GXC + Medusa(t+w): {} of {n} still stall  (violations {viol}, {:.1}s)",
        stalled.len(),
        t0.elapsed().as_secs_f64()
    );
    let cands: Vec<(&str, New)> = vec![
        ("AIC, no length cap", New::Aic { groups: false, als: 0, cap: 0, house: true }),
        ("Grouped AIC, cap 11", New::Aic { groups: true, als: 0, cap: 11, house: true }),
        ("Grouped AIC, no cap", New::Aic { groups: true, als: 0, cap: 0, house: true }),
        ("ALS: house strong links, no groups, cap 11", New::Aic { groups: false, als: 4, cap: 11, house: true }),
        ("ALS: inside-ALS strong only, no groups, cap 11", New::Aic { groups: false, als: 4, cap: 11, house: false }),
        ("ALS: inside-ALS strong only + groups, cap 11", New::Aic { groups: true, als: 4, cap: 11, house: false }),
        ("ALS: house strong links + groups, cap 11", New::Aic { groups: true, als: 4, cap: 11, house: true }),
        ("ALS: house strong links + groups, no cap", New::Aic { groups: true, als: 4, cap: 0, house: true }),
        ("ALS-XZ, sets up to 7 cells, doubly linked", New::AlsXzBig(7)),
        ("Medusa 'cell emptied by colour' rule", New::Medusa(TRAP | WRAP | EMPTY)),
        ("Forcing chains (reference, spec non-goal)", New::Forcing),
    ];
    let which: String = std::env::args().nth(3).unwrap_or_default();
    for (name, x) in cands {
        if !which.is_empty() && !name.to_lowercase().contains(&which.to_lowercase()) {
            continue;
        }
        let mut cfg = base.to_vec();
        cfg.push(x);
        let t = std::time::Instant::now();
        let r = run_on(&stalled, &cfg);
        let unlocked = r.iter().filter(|o| o.level < 5).count();
        let viol: u32 = r.iter().map(|o| o.violations).sum();
        println!(
            "  {name:<44} unlocks {unlocked:>5} / {}  ({:.1}%)  violations {viol}  ({:.1}s)",
            stalled.len(),
            100.0 * unlocked as f64 / stalled.len() as f64,
            t.elapsed().as_secs_f64()
        );
    }
}

/// What tudoku's own solver does with a puzzle: the techniques that
/// fired (bit per `Technique` index), the hardest, whether it stalled, and
/// how many steps contradicted the solution.
#[derive(Default, Clone, Copy)]
struct Built {
    fired: u64,
    hardest: usize,
    stalled: bool,
    wrong: u32,
}

fn built_one(i: u64) -> Built {
    let (puzzle, solution) = puzzle(i);
    let mut grid = Grid::new(&puzzle);
    let mut out = Built::default();
    while !grid.is_solved() {
        let Some(step) = grid.next_step() else {
            out.stalled = true;
            return out;
        };
        match &step.effect {
            Effect::Place { cell, digit } => out.wrong += u32::from(solution[*cell] != *digit),
            Effect::Eliminate(removals) => {
                for &(cell, mask) in removals {
                    out.wrong += u32::from(mask & (1 << solution[cell]) != 0);
                }
            }
        }
        let t = step.technique as usize;
        out.fired |= 1 << t;
        out.hardest = out.hardest.max(t);
        grid.apply(&step);
    }
    out
}

/// Grade the puzzles with tudoku's own `next_step` (all its strategies,
/// including the four added on 2026-11-26), check every step against the
/// solution, and count what the new strategies do.
fn built(n: u64) {
    let t0 = std::time::Instant::now();
    let threads = 16u64;
    let hs: Vec<_> = (0..threads)
        .map(|t| std::thread::spawn(move || (t..n).step_by(threads as usize).map(built_one).collect::<Vec<_>>()))
        .collect();
    let all: Vec<Built> = hs.into_iter().flat_map(|h| h.join().unwrap()).collect();
    let wrong: u32 = all.iter().map(|b| b.wrong).sum();
    let stalled = all.iter().filter(|b| b.stalled).count();
    println!(
        "built: {n} puzzles graded by tudoku's {} strategies ({:.1}s)",
        Technique::ALL.len(),
        t0.elapsed().as_secs_f64()
    );
    println!("  steps that contradict the solution: {wrong}");
    println!("  still stall: {stalled} ({:.2}%)", 100.0 * stalled as f64 / n as f64);
    for t in [Technique::HiddenRectangle, Technique::GroupedXChain, Technique::Medusa, Technique::AicWithAls] {
        let k = t as usize;
        let fired = all.iter().filter(|b| b.fired & (1 << k) != 0).count();
        let hardest = all.iter().filter(|b| !b.stalled && b.hardest == k).count();
        println!("  {:<18} fires in {fired:>6} puzzles, the hardest step in {hardest:>6}", t.name());
    }
}

fn main() {
    let n: u64 = std::env::args().nth(1).unwrap().parse().unwrap();
    let which: String = std::env::args().nth(2).unwrap_or_else(|| "all".into());
    if which == "beyond" {
        beyond(n);
        return;
    }
    if which == "built" {
        built(n);
        return;
    }
    let t0 = std::time::Instant::now();
    let base = run(n, &[]);
    let base_stuck = base.iter().filter(|o| o.level == 5).count();
    println!("baseline: {n} puzzles, stuck {base_stuck}  ({:.1}s)", t0.elapsed().as_secs_f64());
    let configs: Vec<(&str, Vec<New>)> = vec![
        ("UR Type 5", vec![New::Ur5]),
        ("Hidden Rectangle", vec![New::HiddenRect]),
        ("Avoidable Rectangle", vec![New::AvoidRect]),
        ("5/6/7 Y-Wing", vec![New::YWing567]),
        ("Grouped X-Chain", vec![New::GroupedXChain]),
        ("3D Medusa: trap", vec![New::Medusa(TRAP)]),
        ("3D Medusa: trap+wrap", vec![New::Medusa(TRAP | WRAP)]),
        ("3D Medusa: trap+wrap+empty", vec![New::Medusa(TRAP | WRAP | EMPTY)]),
        ("ADD: UR5 + GXC + Medusa(t+w)", vec![New::Ur5, New::GroupedXChain, New::Medusa(TRAP | WRAP)]),
        (
            "ALL six",
            vec![
                New::Ur5,
                New::HiddenRect,
                New::AvoidRect,
                New::YWing567,
                New::GroupedXChain,
                New::Medusa(TRAP | WRAP | EMPTY),
            ],
        ),
    ];
    for (name, cfg) in configs {
        if which != "all" && !name.to_lowercase().contains(&which.to_lowercase()) {
            continue;
        }
        let t = std::time::Instant::now();
        let res = run(n, &cfg);
        let viol: u32 = res.iter().map(|o| o.violations).sum();
        let unlocked = base.iter().zip(&res).filter(|(b, r)| b.level == 5 && r.level < 5).count();
        let fired_any = res.iter().filter(|o| o.fired != 0).count();
        let mut moves = std::collections::BTreeMap::new();
        for (b, r) in base.iter().zip(&res) {
            if b.level != r.level {
                *moves.entry((b.level, r.level)).or_insert(0u32) += 1;
            }
        }
        let yt: u32 = res.iter().map(|o| o.yw_total).sum();
        let yc: u32 = res.iter().map(|o| o.yw_covered).sum();
        println!(
            "\n{name}  ({:.1}s)\n  violations {viol}  fired in {fired_any} puzzles  stalled unlocked {unlocked}/{base_stuck}",
            t.elapsed().as_secs_f64()
        );
        if yt > 0 {
            println!("  Y-Wing firings {yt}, same eliminations found by tudoku-style ALS-XZ: {yc}");
        }
        let moves: Vec<String> = moves
            .iter()
            .map(|((a, b), c)| format!("{}->{} {c}", LEVELS[*a as usize], LEVELS[*b as usize]))
            .collect();
        println!("  level changes: {}", moves.join(", "));
    }
}
