//! Throwaway spike (2026-12-08): the shortlist for the next round of
//! strategies, bolted onto tudoku's solver from outside, each alone at its
//! proposed place in the order. Counts how often each is used, whether it
//! is ever wrong, what it unlocks, and whether a strategy tudoku already has
//! makes the same removals. Harness copied from the 2026-11-26 coverage
//! spike. Not product code: detectors are written for counting, not showing.
//!
//!     cargo run --release --bin candidates -- rates 200000 [filter]
//!     cargo run --release --bin candidates -- times [filter]
//!
//! Definitions (HoDoKu's numbering, which Sudoku Coach follows):
//! - UR type 6: a unique rectangle whose two diagonal corners hold only the
//!   pair {a,b} and whose other two corners hold extras. If u (a or b) fits
//!   only in the rectangle's corners in both its rows (or both its columns),
//!   u goes in the two-digit corners, so u is removed from the other two.
//!   "strict" is HoDoKu's: locked in both rows AND both columns.
//! - Extended unique rectangle: six empty cells, two rows of one band by
//!   three columns of three stacks (or transposed). Six such cells holding
//!   only three digits could swap rows: a second solution. Type 1: five
//!   cells fit only three digits, so the sixth isn't any of them. Type 2:
//!   the six fit four digits, z being the fourth, in two or more cells; one
//!   of those is z, so z goes from every cell that sees them all.
//! - Unique loop: six, eight or ten empty cells that all fit a and b, where
//!   every row, column and box holding one of them holds exactly two. All
//!   of them a or b would be a second solution. Type 1: one cell has extras,
//!   so it isn't a or b. Type 2: the cells with extras all have the same one
//!   extra, z; one of them is z, so z goes from every cell seeing them all.
//! - BUG+n (n >= 2): take n candidates away and every empty cell would fit
//!   two digits, each digit fitting twice in every house: a grid with no
//!   solution or several. So one of the n is true, and any candidate that
//!   every one of the n would rule out is false.
//! - Franken fish: a fish whose base houses are rows and boxes (covers:
//!   columns and boxes) or columns and boxes (covers: rows and boxes), with
//!   at least one box somewhere, sizes 2 to 4. Cover candidates outside the
//!   base go; so does a base candidate in two covers. Finned: base cells left
//!   uncovered, and cells in two bases, are fins, all in one box; only
//!   removals that see every fin.

use rand::SeedableRng;
use rand::rngs::StdRng;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tudoku_core::deal::level_of;
use tudoku_core::logic::{Effect, Grid, Step, Technique};
use tudoku_core::sudoku::{self, Board, CELLS, HOUSES};

type Cells = u128;
type Removals = Vec<(usize, u16)>;

const THREADS: usize = 8;

struct Geo {
    sees: [Cells; 81],
    house: [Cells; 27], // rows 0-8, columns 9-17, boxes 18-26
    row: [usize; 81],
    col: [usize; 81],
    bx: [usize; 81],
    rects: Vec<[usize; 4]>, // r1c1 r1c2 r2c1 r2c2, spanning exactly two boxes
    ext: Vec<[usize; 6]>,   // 2x3 / 3x2 extended rectangles over three boxes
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
            ext: vec![],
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
        // Two lines of one band (or stack), three cross lines in three
        // different stacks (or bands).
        for band in 0..3 {
            for i in 0..3 {
                for j in i + 1..3 {
                    let (a, b) = (band * 3 + i, band * 3 + j);
                    for x in 0..3 {
                        for y in 3..6 {
                            for z in 6..9 {
                                g.ext.push([a * 9 + x, a * 9 + y, a * 9 + z, b * 9 + x, b * 9 + y, b * 9 + z]);
                                g.ext.push([x * 9 + a, y * 9 + a, z * 9 + a, x * 9 + b, y * 9 + b, z * 9 + b]);
                            }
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

fn mask_of(cs: &[usize]) -> Cells {
    cs.iter().fold(0, |m, &c| m | bit(c))
}

struct S<'a> {
    g: &'a Geo,
    v: &'a Board,
    k: &'a [u16; 81],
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

/// Cells outside `exclude` and `holders` where `d` fits and that see every
/// holder.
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

// ---------- Unique Rectangle type 6 ----------
fn ur6(s: &S, strict: bool) -> Option<(Removals, u8)> {
    let g = s.g;
    for cs in &g.rects {
        if cs.iter().any(|&c| s.v[c] != 0) {
            continue;
        }
        let rect = mask_of(cs);
        let rows = g.house[g.row[cs[0]]] | g.house[g.row[cs[2]]];
        let cols = g.house[9 + g.col[cs[0]]] | g.house[9 + g.col[cs[1]]];
        for (b1, b2, e1, e2) in [(cs[0], cs[3], cs[1], cs[2]), (cs[1], cs[2], cs[0], cs[3])] {
            let pair = s.k[b1];
            if pair.count_ones() != 2 || s.k[b2] != pair {
                continue;
            }
            if s.k[e1] & pair != pair || s.k[e2] & pair != pair || s.k[e1] == pair || s.k[e2] == pair {
                continue;
            }
            for u in digits(pair) {
                let in_rows = s.spots[u] & rows & !rect == 0;
                let in_cols = s.spots[u] & cols & !rect == 0;
                let ok = if strict { in_rows && in_cols } else { in_rows || in_cols };
                if ok {
                    let variant = match (in_rows, in_cols) {
                        (true, true) => 2,
                        (true, false) => 0,
                        _ => 1,
                    };
                    return Some((vec![(e1, 1 << u), (e2, 1 << u)], variant));
                }
            }
        }
    }
    None
}

// ---------- Extended unique rectangle (2x3) ----------
fn ext_ur(s: &S) -> Option<(Removals, u8)> {
    for cs in &s.g.ext {
        if cs.iter().any(|&c| s.v[c] != 0) {
            continue;
        }
        let all = cs.iter().fold(0u16, |m, &c| m | s.k[c]);
        let n = all.count_ones();
        if n > 5 {
            continue;
        }
        for i in 0..6 {
            let five = cs.iter().enumerate().filter(|&(j, _)| j != i).fold(0u16, |m, (_, &c)| m | s.k[c]);
            let x = cs[i];
            if five.count_ones() == 3 && s.k[x] & !five != 0 && s.k[x] & five != 0 {
                return Some((vec![(x, s.k[x] & five)], 0));
            }
        }
        if n == 4 {
            let shape = mask_of(cs);
            for z in digits(all) {
                let holders = cs.iter().filter(|&&c| s.k[c] & (1 << z) != 0).fold(0u128, |m, &c| m | bit(c));
                if holders.count_ones() < 2 {
                    continue;
                }
                let t = targets_seeing_all(s, z, holders, shape);
                if t != 0 {
                    return Some((as_removals(t, z), 1));
                }
            }
        }
    }
    None
}

// ---------- Unique loop ----------
fn unique_loop(s: &S, max_len: usize) -> Option<(Removals, u8)> {
    for a in 1..=9 {
        for b in a + 1..=9 {
            let pair = (1u16 << a) | (1u16 << b);
            let cells: Vec<usize> = (0..81).filter(|&c| s.v[c] == 0 && s.k[c] & pair == pair).collect();
            if cells.len() < 6 {
                continue;
            }
            let mut seen = HashSet::new();
            for &start in &cells {
                let mut path = vec![start];
                let mut cnt = [0u8; 27];
                bump(s.g, &mut cnt, start, 1);
                if let Some(r) = loop_dfs(s, &cells, &mut path, &mut cnt, start, max_len, pair, &mut seen) {
                    return Some(r);
                }
            }
        }
    }
    None
}

fn bump(g: &Geo, cnt: &mut [u8; 27], c: usize, up: i8) {
    for h in [g.row[c], 9 + g.col[c], 18 + g.bx[c]] {
        cnt[h] = (cnt[h] as i8 + up) as u8;
    }
}

#[allow(clippy::too_many_arguments)]
fn loop_dfs(
    s: &S,
    cells: &[usize],
    path: &mut Vec<usize>,
    cnt: &mut [u8; 27],
    start: usize,
    max_len: usize,
    pair: u16,
    seen: &mut HashSet<Cells>,
) -> Option<(Removals, u8)> {
    let g = s.g;
    let last = *path.last().unwrap();
    for &n in cells {
        if n <= start || path.contains(&n) || g.sees[last] & bit(n) == 0 {
            continue;
        }
        if cnt[g.row[n]] >= 2 || cnt[9 + g.col[n]] >= 2 || cnt[18 + g.bx[n]] >= 2 {
            continue;
        }
        path.push(n);
        bump(g, cnt, n, 1);
        if path.len() >= 6 && cnt.iter().all(|&x| x == 0 || x == 2) {
            let m = mask_of(path);
            if seen.insert(m)
                && let Some(r) = eval_loop(s, m, pair)
            {
                return Some(r);
            }
        }
        if path.len() < max_len
            && let Some(r) = loop_dfs(s, cells, path, cnt, start, max_len, pair, seen)
        {
            return Some(r);
        }
        bump(g, cnt, n, -1);
        path.pop();
    }
    None
}

fn eval_loop(s: &S, m: Cells, pair: u16) -> Option<(Removals, u8)> {
    let len = m.count_ones();
    let li = (len / 2 - 3).min(7) as u8;
    let extras: Vec<usize> = cells_in(m).filter(|&c| s.k[c] != pair).collect();
    if extras.len() == 1 {
        return Some((vec![(extras[0], pair)], li));
    }
    if extras.len() >= 2 {
        let ex = extras.iter().fold(0u16, |acc, &c| acc | (s.k[c] & !pair));
        if ex.count_ones() == 1 && extras.iter().all(|&c| s.k[c] & !pair == ex) {
            let z = ex.trailing_zeros() as usize;
            let t = targets_seeing_all(s, z, mask_of(&extras), m);
            if t != 0 {
                return Some((as_removals(t, z), 8 + li));
            }
        }
    }
    None
}

// ---------- BUG+n ----------
fn bug_n(s: &S) -> Option<(Removals, u8)> {
    let g = s.g;
    let empty: Vec<usize> = (0..81).filter(|&c| s.v[c] == 0).collect();
    if empty.iter().any(|&c| s.k[c].count_ones() < 2) {
        return None;
    }
    let multi: Vec<usize> = empty.iter().copied().filter(|&c| s.k[c].count_ones() > 2).collect();
    if multi.is_empty() || multi.len() > 4 {
        return None;
    }
    let extra: u32 = multi.iter().map(|&c| s.k[c].count_ones() - 2).sum();
    if !(2..=6).contains(&extra) {
        return None;
    }
    let mut need = [[0i8; 10]; 27];
    for h in 0..27 {
        for d in 1..=9 {
            let n = (s.spots[d] & g.house[h]).count_ones() as i8;
            if n == 0 {
                continue;
            }
            if n < 2 {
                return None;
            }
            need[h][d] = n - 2;
        }
    }
    let touch = multi.iter().fold(0u32, |m, &c| m | 1 << g.row[c] | 1 << (9 + g.col[c]) | 1 << (18 + g.bx[c]));
    for (h, row) in need.iter().enumerate() {
        if touch & (1 << h) == 0 && row.iter().any(|&x| x != 0) {
            return None;
        }
    }
    let mut sols = vec![];
    let mut cur = vec![];
    bug_bt(0, &multi, s, &mut need, &mut cur, &mut sols);
    let mut rem = [0u16; 81];
    for e in &sols {
        for &c in &empty {
            for d in digits(s.k[c]) {
                if e.contains(&(c, d)) {
                    continue;
                }
                let killed = e
                    .iter()
                    .all(|&(ce, de)| (ce == c && de != d) || (de == d && ce != c && g.sees[ce] & bit(c) != 0));
                if killed {
                    rem[c] |= 1 << d;
                }
            }
        }
    }
    let out: Removals = (0..81).filter(|&c| rem[c] != 0).map(|c| (c, rem[c])).collect();
    (!out.is_empty()).then(|| (out, extra.min(7) as u8))
}

fn bug_bt(
    i: usize,
    multi: &[usize],
    s: &S,
    need: &mut [[i8; 10]; 27],
    cur: &mut Vec<(usize, usize)>,
    sols: &mut Vec<Vec<(usize, usize)>>,
) {
    if sols.len() >= 4 {
        return;
    }
    let g = s.g;
    if i == multi.len() {
        if need.iter().all(|r| r.iter().all(|&x| x == 0)) {
            sols.push(cur.clone());
        }
        return;
    }
    let c = multi[i];
    let k = s.k[c];
    let take = k.count_ones() - 2;
    let hs = [g.row[c], 9 + g.col[c], 18 + g.bx[c]];
    // Every subset of k with `take` digits.
    let mut sub = k;
    loop {
        if sub.count_ones() == take && digits(sub).all(|d| hs.iter().all(|&h| need[h][d] > 0)) {
            for d in digits(sub) {
                for &h in &hs {
                    need[h][d] -= 1;
                }
                cur.push((c, d));
            }
            bug_bt(i + 1, multi, s, need, cur, sols);
            for d in digits(sub) {
                for &h in &hs {
                    need[h][d] += 1;
                }
                cur.pop();
            }
        }
        if sub == 0 {
            break;
        }
        sub = (sub - 1) & k;
    }
}

// ---------- Franken fish ----------
fn franken(s: &S, finned: bool) -> Option<(Removals, u8)> {
    let g = s.g;
    for d in 1..=9 {
        let sp = s.spots[d];
        if sp == 0 {
            continue;
        }
        for (base_line, cover_line) in [(0usize, 9usize), (9, 0)] {
            let bases: Vec<usize> = (base_line..base_line + 9)
                .chain(18..27)
                .filter(|&h| (sp & g.house[h]).count_ones() >= 2)
                .collect();
            for size in 2..=4 {
                let mut combo = vec![];
                let mut ctx = Fr { s, d, cover_line, size, finned };
                if let Some(r) = fr_pick(&mut ctx, &bases, 0, &mut combo) {
                    return Some(r);
                }
            }
        }
    }
    None
}

struct Fr<'a, 'b> {
    s: &'b S<'a>,
    d: usize,
    cover_line: usize,
    size: usize,
    finned: bool,
}

fn fr_pick(f: &mut Fr, bases: &[usize], from: usize, combo: &mut Vec<usize>) -> Option<(Removals, u8)> {
    if combo.len() == f.size {
        return fr_bases(f, combo);
    }
    for i in from..bases.len() {
        combo.push(bases[i]);
        let r = fr_pick(f, bases, i + 1, combo);
        combo.pop();
        if r.is_some() {
            return r;
        }
    }
    None
}

fn fr_bases(f: &Fr, combo: &[usize]) -> Option<(Removals, u8)> {
    let g = f.s.g;
    let sp = f.s.spots[f.d];
    let mut b = 0u128;
    let mut endo = 0u128;
    for &h in combo {
        let x = sp & g.house[h];
        endo |= b & x;
        b |= x;
    }
    if endo != 0 && (!f.finned || endo.count_ones() > 2) {
        return None;
    }
    let mut covers = vec![];
    fr_cover(f, combo, b, endo, 0, &mut covers)
}

fn fr_cover(f: &Fr, combo: &[usize], b: Cells, fins: Cells, covered: Cells, covers: &mut Vec<usize>) -> Option<(Removals, u8)> {
    let g = f.s.g;
    let left = b & !covered & !fins;
    if left == 0 {
        return if covers.len() == f.size { fr_eval(f, combo, b, fins, covers) } else { None };
    }
    let x = left.trailing_zeros() as usize;
    let line = f.cover_line + if f.cover_line == 9 { g.col[x] } else { g.row[x] };
    if covers.len() < f.size {
        for h in [line, 18 + g.bx[x]] {
            if covers.contains(&h) || combo.contains(&h) {
                continue;
            }
            covers.push(h);
            let r = fr_cover(f, combo, b, fins, covered | (f.s.spots[f.d] & g.house[h]), covers);
            covers.pop();
            if r.is_some() {
                return r;
            }
        }
    }
    let nf = fins | bit(x);
    if f.finned && nf.count_ones() <= 3 && cells_in(nf).all(|c| g.bx[c] == g.bx[x]) {
        return fr_cover(f, combo, b, nf, covered, covers);
    }
    None
}

fn fr_eval(f: &Fr, combo: &[usize], b: Cells, fins: Cells, covers: &[usize]) -> Option<(Removals, u8)> {
    let g = f.s.g;
    let sp = f.s.spots[f.d];
    let boxes = combo.iter().chain(covers).any(|&h| h >= 18);
    if !boxes {
        return None; // a plain fish: tudoku has those
    }
    let mut c = 0u128;
    let mut twice = 0u128;
    for &h in covers {
        let x = sp & g.house[h];
        twice |= c & x;
        c |= x;
    }
    let mut t = (c & !b) | (twice & b & !fins);
    if fins != 0 {
        for fc in cells_in(fins) {
            t &= g.sees[fc];
        }
        t &= !fins;
    }
    (t != 0).then(|| (as_removals(t, f.d), (f.size * 2) as u8 + (fins != 0) as u8))
}

// ---------- harness ----------
#[derive(Clone, Copy, PartialEq, Debug)]
enum New {
    Ur6 { strict: bool },
    ExtUr,
    Loop,
    BugN,
    BugNLate,
    Franken { finned: bool },
}

fn name(n: New) -> &'static str {
    match n {
        New::Ur6 { strict: false } => "UR type 6",
        New::Ur6 { strict: true } => "UR type 6 (HoDoKu strict)",
        New::ExtUr => "Extended UR (2x3)",
        New::Loop => "Unique Loop",
        New::BugN => "BUG+n (n>=2)",
        New::BugNLate => "BUG+n (n>=2) at the end of Master",
        New::Franken { finned: false } => "Franken fish",
        New::Franken { finned: true } => "Franken fish (finned too)",
    }
}

fn new_level(n: New) -> usize {
    match n {
        New::Ur6 { .. } => 2,
        _ => 3,
    }
}

/// The candidate is tried just before this technique.
fn before(n: New) -> Technique {
    match n {
        New::Ur6 { .. } => Technique::Swordfish,
        New::BugN => Technique::Jellyfish,
        New::BugNLate | New::ExtUr | New::Loop | New::Franken { .. } => Technique::XChain,
    }
}

fn detect(s: &S, n: New) -> Option<(Removals, u8)> {
    match n {
        New::Ur6 { strict } => ur6(s, strict),
        New::ExtUr => ext_ur(s),
        New::Loop => unique_loop(s, 10),
        New::BugN | New::BugNLate => bug_n(s),
        New::Franken { finned } => franken(s, finned),
    }
}

fn variant_name(n: New, v: usize) -> String {
    match n {
        New::Ur6 { .. } => ["rows", "columns", "rows and columns"][v].into(),
        New::ExtUr => ["type 1", "type 2"][v].into(),
        New::Loop => format!("type {}, {} cells", 1 + v / 8, 6 + 2 * (v % 8)),
        New::BugN | New::BugNLate => format!("BUG+{v}"),
        New::Franken { .. } => format!("size {}{}", v / 2, if v % 2 == 1 { ", finned" } else { "" }),
    }
}

#[derive(Default, Clone, Copy)]
struct Out {
    level: u8, // 0-4, 5 = stuck
    fired: u32,
    violations: u32,
    covered: u32,     // firings whose removals one later tudoku step also makes
    cover_tech: u64,  // which techniques covered (bit per Technique)
    variants: u32,    // bit per variant id
    used: u64,        // tudoku techniques used (bit per Technique)
}

/// What a step removes, a placement counted as the removals it causes.
fn implied(st: &Step, k: &[u16; 81], g: &Geo) -> [u16; 81] {
    let mut m = [0u16; 81];
    match &st.effect {
        Effect::Eliminate(v) => {
            for &(c, mask) in v {
                m[c] |= mask;
            }
        }
        Effect::Place { cell, digit } => {
            m[*cell] |= k[*cell] & !(1u16 << *digit);
            for p in cells_in(g.sees[*cell]) {
                m[p] |= k[p] & (1u16 << *digit);
            }
        }
    }
    m
}

fn solve(puzzle: &Board, solution: &Board, cfg: &[New], check_cover: bool) -> Out {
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
        let s = S { g, v: &v, k: &k, spots: spots_of(&k) };
        let mut moved = false;
        'outer: for (ti, &t) in Technique::ALL.iter().enumerate() {
            for &n in cfg {
                if before(n) != t {
                    continue;
                }
                let Some((rem, var)) = detect(&s, n) else { continue };
                for &(c, m) in &rem {
                    if m & (1 << solution[c]) != 0 {
                        out.violations += 1;
                    }
                }
                out.fired += 1;
                out.variants |= 1 << var;
                if check_cover {
                    for &t2 in &Technique::ALL[ti..] {
                        if let Some(st) = grid.find(t2) {
                            let m = implied(&st, &k, g);
                            if rem.iter().all(|&(c, r)| r & !m[c] == 0) {
                                out.covered += 1;
                                out.cover_tech |= 1 << (t2 as u64);
                                break;
                            }
                        }
                    }
                }
                let mut nk = k;
                for &(c, m) in &rem {
                    nk[c] &= !m;
                }
                grid = Grid::with_candidates(&v, &nk);
                lvl = lvl.max(new_level(n));
                moved = true;
                break 'outer;
            }
            if let Some(st) = grid.find(t) {
                lvl = lvl.max(level_of(st.technique).index());
                out.used |= 1 << (st.technique as u64);
                grid.apply(&st);
                moved = true;
                break 'outer;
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

fn run(n: usize, cfg: &[New]) -> Vec<Out> {
    let cfg = Arc::new(cfg.to_vec());
    let next = Arc::new(AtomicUsize::new(0));
    let hs: Vec<_> = (0..THREADS)
        .map(|_| {
            let (cfg, next) = (cfg.clone(), next.clone());
            std::thread::spawn(move || {
                let mut v = vec![];
                loop {
                    let j = next.fetch_add(1, Ordering::Relaxed);
                    if j >= n {
                        break;
                    }
                    let (p, sol) = puzzle(j as u64);
                    v.push((j, solve(&p, &sol, &cfg, true)));
                }
                v
            })
        })
        .collect();
    let mut all = vec![Out::default(); n];
    for h in hs {
        for (j, o) in h.join().unwrap() {
            all[j] = o;
        }
    }
    all
}

const LEVELS: [&str; 6] = ["Easy", "Medium", "Hard", "Master", "Zen", "stuck"];

const ALL_NEW: [New; 8] = [
    New::Ur6 { strict: false },
    New::Ur6 { strict: true },
    New::ExtUr,
    New::Loop,
    New::BugN,
    New::BugNLate,
    New::Franken { finned: false },
    New::Franken { finned: true },
];

fn wanted(n: New, filter: &str) -> bool {
    filter.is_empty() || name(n).to_lowercase().contains(&filter.to_lowercase())
}

fn rates(n: usize, filter: &str) {
    let t0 = Instant::now();
    let base = run(n, &[]);
    let stuck = base.iter().filter(|o| o.level == 5).count();
    println!("baseline: {n} puzzles dug to minimal, {stuck} stall with tudoku's 43 ({:.1}s)", t0.elapsed().as_secs_f64());
    for cand in ALL_NEW {
        if !wanted(cand, filter) {
            continue;
        }
        let t = Instant::now();
        let res = run(n, &[cand]);
        let viol: u32 = res.iter().map(|o| o.violations).sum();
        let fired = res.iter().filter(|o| o.fired > 0).count();
        let at_level = res.iter().filter(|o| o.fired > 0 && o.level as usize == new_level(cand)).count();
        let unlocked = base.iter().zip(&res).filter(|(b, r)| b.level == 5 && r.level < 5).count();
        let firings: u32 = res.iter().map(|o| o.fired).sum();
        let covered: u32 = res.iter().map(|o| o.covered).sum();
        let one_in = |x: usize| if x == 0 { "never".to_string() } else { format!("1 in {}", n / x) };
        println!("\n{} ({}, before {:?}) ({:.1}s)", name(cand), LEVELS[new_level(cand)], before(cand), t.elapsed().as_secs_f64());
        println!("  wrong removals {viol}");
        println!("  used at its level: {at_level} puzzles ({})", one_in(at_level));
        println!("  used at any level: {fired} puzzles ({})", one_in(fired));
        println!("  stalled puzzles unlocked: {unlocked}/{stuck}");
        let mut cover_counts = vec![0u32; Technique::ALL.len()];
        for o in &res {
            for &t in Technique::ALL {
                if o.cover_tech & (1 << (t as u64)) != 0 {
                    cover_counts[t as usize] += 1;
                }
            }
        }
        let mut top: Vec<(u32, Technique)> = Technique::ALL.iter().map(|&t| (cover_counts[t as usize], t)).filter(|x| x.0 > 0).collect();
        top.sort_by(|a, b| b.0.cmp(&a.0));
        let top: Vec<String> = top.iter().take(4).map(|(c, t)| format!("{} {c}", t.name())).collect();
        println!(
            "  same removals from one later tudoku step: {covered} of {firings} firings ({:.0}%){}",
            if firings == 0 { 0.0 } else { 100.0 * covered as f64 / firings as f64 },
            if top.is_empty() { String::new() } else { format!("; puzzles by strategy: {}", top.join(", ")) }
        );
        let mut vs = vec![];
        for v in 0..32 {
            let c = res.iter().filter(|o| o.variants & (1 << v) != 0).count();
            if c > 0 {
                vs.push(format!("{} {c}", variant_name(cand, v)));
            }
        }
        println!("  puzzles by variant: {}", vs.join(", "));
        let mut moves = std::collections::BTreeMap::new();
        for (b, r) in base.iter().zip(&res) {
            if b.level != r.level {
                *moves.entry((b.level, r.level)).or_insert(0u32) += 1;
            }
        }
        let moves: Vec<String> = moves.iter().map(|((a, b), c)| format!("{}->{} {c}", LEVELS[*a as usize], LEVELS[*b as usize])).collect();
        println!("  level changes: {}", moves.join(", "));
        let at_own = |v: &[Out], t: Technique| {
            v.iter().filter(|o| o.used & (1 << (t as u64)) != 0 && o.level as usize == level_of(t).index()).count()
        };
        let mut shifts = vec![];
        for &t in Technique::ALL {
            let (b, r) = (at_own(&base, t), at_own(&res, t));
            if b != r {
                shifts.push(format!("{} {b}->{r}", t.name()));
            }
        }
        println!("  existing strategies used at their own level: {}", if shifts.is_empty() { "no change".into() } else { shifts.join(", ") });
    }
}

// ---------- practice-deal timing, simulated ----------
#[derive(Clone, Copy)]
enum Target {
    New(New),
    Tech(Technique),
}

/// One practice search the way `deal::Search` runs it (8 workers, own level
/// for the first second, any level after), but grading with this harness:
/// slower than tudoku's own grader, which stops at the level's ceiling.
fn practice_once(target: Target) -> Duration {
    let (cfg, level) = match target {
        Target::New(n) => (vec![n], new_level(n)),
        Target::Tech(t) => (vec![], level_of(t).index()),
    };
    let cfg = Arc::new(cfg);
    let stop = Arc::new(AtomicBool::new(false));
    let found = Arc::new(Mutex::new(None));
    let start = Instant::now();
    let hs: Vec<_> = (0..THREADS)
        .map(|_| {
            let (cfg, stop, found) = (cfg.clone(), stop.clone(), found.clone());
            std::thread::spawn(move || {
                let mut rng = rand::rng();
                while !stop.load(Ordering::Relaxed) {
                    let wide = start.elapsed() >= Duration::from_secs(1);
                    let sol = sudoku::full_solution(&mut rng);
                    let p = sudoku::dig(&sol, CELLS, &mut rng);
                    let o = solve(&p, &sol, &cfg, false);
                    let hit = match target {
                        Target::New(_) => o.fired > 0,
                        Target::Tech(t) => o.used & (1 << (t as u64)) != 0,
                    };
                    if hit && (o.level as usize == level || (wide && o.level < 5)) {
                        stop.store(true, Ordering::Relaxed);
                        found.lock().unwrap().get_or_insert(start.elapsed());
                    }
                    if start.elapsed() > Duration::from_secs(120) {
                        stop.store(true, Ordering::Relaxed);
                    }
                }
            })
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
    let t = *found.lock().unwrap();
    t.unwrap_or(Duration::from_secs(999))
}

fn times(filter: &str) {
    let mut targets: Vec<(String, Target)> = vec![];
    if filter.is_empty() || filter == "calibrate" {
        for t in [Technique::HiddenQuad, Technique::RemotePair, Technique::Jellyfish, Technique::BugPlusOne, Technique::DeathBlossom] {
            targets.push((format!("(tudoku) {}", t.name()), Target::Tech(t)));
        }
    }
    for n in ALL_NEW {
        // UR type 6 is never used (see results/candidates-200k.txt): no puzzle to time.
        if filter != "calibrate" && wanted(n, filter) && !matches!(n, New::Ur6 { .. }) {
            targets.push((name(n).into(), Target::New(n)));
        }
    }
    println!("simulated practice search, {THREADS} threads, median of 5 (and the slowest)");
    for (label, t) in targets {
        let mut v: Vec<Duration> = (0..5).map(|_| practice_once(t)).collect();
        v.sort();
        let f = |d: Duration| {
            if d.as_secs() >= 999 {
                "none in 120s".to_string()
            } else if d.as_secs_f64() >= 1.0 {
                format!("{:.2}s", d.as_secs_f64())
            } else {
                format!("{:.0}ms", d.as_secs_f64() * 1000.0)
            }
        };
        println!("{label:30} {:>10} {:>10}", f(v[2]), f(v[4]));
    }
}

/// Sanity check: along tudoku's own solve of each puzzle, in how many
/// puzzles does each pattern exist at some point (first step or not), and
/// is it ever wrong?
fn presence(n: usize) {
    let counts = Arc::new(Mutex::new(vec![(0usize, 0u32); ALL_NEW.len()]));
    let next = Arc::new(AtomicUsize::new(0));
    let hs: Vec<_> = (0..THREADS)
        .map(|_| {
            let (counts, next) = (counts.clone(), next.clone());
            std::thread::spawn(move || {
                let g = geo();
                loop {
                    let j = next.fetch_add(1, Ordering::Relaxed);
                    if j >= n {
                        break;
                    }
                    let (p, sol) = puzzle(j as u64);
                    let mut grid = Grid::new(&p);
                    let mut seen = [false; ALL_NEW.len()];
                    let mut wrong = [0u32; ALL_NEW.len()];
                    while let Some(st) = grid.next_step() {
                        let k = *grid.cands();
                        let v = *grid.values();
                        let s = S { g, v: &v, k: &k, spots: spots_of(&k) };
                        for (i, &cand) in ALL_NEW.iter().enumerate() {
                            if let Some((rem, _)) = detect(&s, cand) {
                                seen[i] = true;
                                wrong[i] += rem.iter().filter(|&&(c, m)| m & (1 << sol[c]) != 0).count() as u32;
                            }
                        }
                        grid.apply(&st);
                    }
                    let mut c = counts.lock().unwrap();
                    for i in 0..ALL_NEW.len() {
                        c[i].0 += seen[i] as usize;
                        c[i].1 += wrong[i];
                    }
                }
            })
        })
        .collect();
    for h in hs {
        h.join().unwrap();
    }
    println!("pattern present somewhere along tudoku's solve, {n} puzzles:");
    for (i, &cand) in ALL_NEW.iter().enumerate() {
        let (p, w) = counts.lock().unwrap()[i];
        println!("  {:30} {p:>7} puzzles, wrong removals {w}", name(cand));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("presence") => presence(args.get(2).and_then(|x| x.parse().ok()).unwrap_or(2000)),
        Some("rates") => {
            let n = args.get(2).and_then(|x| x.parse().ok()).unwrap_or(200_000);
            rates(n, args.get(3).map(String::as_str).unwrap_or(""));
        }
        Some("times") => times(args.get(2).map(String::as_str).unwrap_or("")),
        _ => eprintln!("usage: candidates rates N [filter] | times [filter|calibrate]"),
    }
}
