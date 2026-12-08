//! Throwaway spike (2026-12-08): snapshot tudoku's solver over 200,000 seeded
//! puzzles, so that after the three new strategies (BUG+n, Extended
//! Rectangle, Unique Loop) land, `check` can show that nothing earlier
//! changed and nothing is wrong, and `deal-times` that dealing got no slower.
//!
//!     cargo run --release --bin built -- snapshot N PATH
//!     cargo run --release --bin built -- check N PATH
//!     cargo run --release --bin built -- deal-times
//!
//! Snapshot file (little endian): magic "TSNAP1", u64 puzzle count, u8
//! technique count, then each name of `Technique::ALL` at snapshot time
//! (u8 length, bytes). Then per puzzle: u8 level (0-4, 5 = stalled), u64
//! `used` (bit i = the technique at header position i was applied), u32 step
//! count n, and n u64 prefix hashes h[1..=n]. Techniques are keyed by name,
//! never by enum discriminant, because new variants renumber the later ones.
//! h[k] is FNV-1a over the first k steps (technique name, then the effect),
//! h[0] being the FNV offset basis.

use rand::SeedableRng;
use rand::rngs::StdRng;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tudoku_core::deal::{self, Difficulty, level_of};
use tudoku_core::logic::{Effect, Grid, Technique};
use tudoku_core::sudoku::{self, Board, CELLS};

const THREADS: usize = 8;
const MAGIC: &[u8] = b"TSNAP1";
const FNV_OFFSET: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const LEVELS: [&str; 6] = ["Easy", "Medium", "Hard", "Master", "Zen", "stuck"];
const NEW_NAMES: [&str; 3] = ["BUG+n", "Extended Rectangle", "Unique Loop"];

fn fnv(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h = (h ^ b as u64).wrapping_mul(FNV_PRIME);
    }
    h
}

/// One puzzle graded: a step's technique and what it did.
struct Graded {
    level: u8,
    used: u64, // bit = index in the current `Technique::ALL`
    hashes: Vec<u64>,
    first_new: Option<usize>, // steps before the first step of a new strategy
    wrong: [u32; 3],          // wrong removals or placements per new strategy
    news_used: [bool; 3],
}

fn puzzle(i: u64) -> (Board, Board) {
    let mut rng = StdRng::seed_from_u64(7 * 1_000_000_007 + i);
    let sol = sudoku::full_solution(&mut rng);
    let p = sudoku::dig(&sol, CELLS, &mut rng);
    (p, sol)
}

fn new_techs() -> [Option<Technique>; 3] {
    NEW_NAMES.map(Technique::from_name)
}

fn index_of(t: Technique) -> usize {
    Technique::ALL.iter().position(|&x| x == t).unwrap()
}

fn grade(i: u64, news: &[Option<Technique>; 3]) -> Graded {
    let (p, sol) = puzzle(i);
    let mut grid = Grid::new(&p);
    let mut g = Graded { level: 0, used: 0, hashes: vec![], first_new: None, wrong: [0; 3], news_used: [false; 3] };
    let mut h = FNV_OFFSET;
    while let Some(st) = grid.next_step() {
        g.level = g.level.max(level_of(st.technique).index() as u8);
        g.used |= 1 << index_of(st.technique);
        if let Some(n) = news.iter().position(|&x| x == Some(st.technique)) {
            g.first_new.get_or_insert(g.hashes.len());
            g.news_used[n] = true;
            g.wrong[n] += match &st.effect {
                Effect::Eliminate(v) => v.iter().filter(|&&(c, m)| m & (1 << sol[c]) != 0).count() as u32,
                Effect::Place { cell, digit } => (sol[*cell] != *digit) as u32,
            };
        }
        h = fnv(h, st.technique.name().as_bytes());
        match &st.effect {
            Effect::Place { cell, digit } => h = fnv(h, &[1, *cell as u8, *digit]),
            Effect::Eliminate(v) => {
                h = fnv(h, &[2]);
                for &(c, m) in v {
                    h = fnv(h, &[c as u8]);
                    h = fnv(h, &m.to_le_bytes());
                }
            }
        }
        g.hashes.push(h);
        grid.apply(&st);
    }
    if !grid.is_solved() {
        g.level = 5;
    }
    g
}

/// Grades puzzles 0..n on `THREADS` threads, handing each to `f` (which
/// returns a per-thread accumulator to merge afterwards).
fn run<T: Send + 'static>(n: usize, init: impl Fn() -> T, f: impl Fn(&mut T, usize, Graded) + Send + Sync + 'static) -> Vec<T> {
    let next = Arc::new(AtomicUsize::new(0));
    let f = Arc::new(f);
    let hs: Vec<_> = (0..THREADS)
        .map(|_| {
            let (next, f, mut acc) = (next.clone(), f.clone(), init());
            std::thread::spawn(move || {
                let news = new_techs();
                loop {
                    let j = next.fetch_add(1, Ordering::Relaxed);
                    if j >= n {
                        break;
                    }
                    f(&mut acc, j, grade(j as u64, &news));
                }
                acc
            })
        })
        .collect();
    hs.into_iter().map(|h| h.join().unwrap()).collect()
}

fn snapshot(n: usize, path: &str) {
    let t0 = Instant::now();
    let parts = run(n, Vec::new, |v: &mut Vec<(usize, Graded)>, j, g| v.push((j, g)));
    let mut all: Vec<Option<Graded>> = (0..n).map(|_| None).collect();
    for (j, g) in parts.into_iter().flatten() {
        all[j] = Some(g);
    }
    let mut w = BufWriter::new(File::create(path).unwrap());
    w.write_all(MAGIC).unwrap();
    w.write_all(&(n as u64).to_le_bytes()).unwrap();
    w.write_all(&[Technique::ALL.len() as u8]).unwrap();
    for t in Technique::ALL {
        w.write_all(&[t.name().len() as u8]).unwrap();
        w.write_all(t.name().as_bytes()).unwrap();
    }
    let mut stuck = 0;
    for g in all.into_iter().map(Option::unwrap) {
        stuck += (g.level == 5) as usize;
        w.write_all(&[g.level]).unwrap();
        w.write_all(&g.used.to_le_bytes()).unwrap();
        w.write_all(&(g.hashes.len() as u32).to_le_bytes()).unwrap();
        for h in &g.hashes {
            w.write_all(&h.to_le_bytes()).unwrap();
        }
    }
    w.flush().unwrap();
    println!("snapshot of {n} puzzles, {stuck} stall, {} techniques, written to {path} ({:.1}s)", Technique::ALL.len(), t0.elapsed().as_secs_f64());
}

struct Snap {
    level: u8,
    used: u64, // bit = index in the current `Technique::ALL`
    hashes: Vec<u64>,
}

fn read_snapshot(n: usize, path: &str) -> Vec<Snap> {
    let mut r = BufReader::new(File::open(path).unwrap());
    let mut b = vec![0u8; MAGIC.len()];
    r.read_exact(&mut b).unwrap();
    assert_eq!(b, MAGIC, "not a snapshot file");
    let mut u8b = [0u8; 1];
    let mut u32b = [0u8; 4];
    let mut u64b = [0u8; 8];
    r.read_exact(&mut u64b).unwrap();
    let count = u64::from_le_bytes(u64b) as usize;
    assert_eq!(count, n, "snapshot holds {count} puzzles, asked for {n}");
    r.read_exact(&mut u8b).unwrap();
    // Header position -> current index in Technique::ALL.
    let map: Vec<usize> = (0..u8b[0])
        .map(|_| {
            r.read_exact(&mut u8b).unwrap();
            let mut name = vec![0u8; u8b[0] as usize];
            r.read_exact(&mut name).unwrap();
            let name = String::from_utf8(name).unwrap();
            index_of(Technique::from_name(&name).unwrap_or_else(|| panic!("technique {name:?} no longer exists")))
        })
        .collect();
    (0..n)
        .map(|_| {
            r.read_exact(&mut u8b).unwrap();
            let level = u8b[0];
            r.read_exact(&mut u64b).unwrap();
            let old = u64::from_le_bytes(u64b);
            let used = map.iter().enumerate().filter(|&(i, _)| old & (1 << i) != 0).fold(0u64, |m, (_, &c)| m | 1 << c);
            r.read_exact(&mut u32b).unwrap();
            let hashes = (0..u32::from_le_bytes(u32b))
                .map(|_| {
                    r.read_exact(&mut u64b).unwrap();
                    u64::from_le_bytes(u64b)
                })
                .collect();
            Snap { level, used, hashes }
        })
        .collect()
}

#[derive(Default)]
struct Stats {
    wrong: [u32; 3],
    prefix_diff: u32,
    plain_puzzles: u32,
    level_diff: u32,
    used_diff: u32,
    hash_diff: u32,
    at_master: [u32; 3],
    zen_to_master: [u32; 3],
    users: [u32; 3],
    moves: BTreeMap<(u8, u8), u32>,
    master_before: BTreeMap<usize, u32>,
    master_after: BTreeMap<usize, u32>,
}

fn merge(a: &mut BTreeMap<usize, u32>, b: BTreeMap<usize, u32>) {
    for (k, v) in b {
        *a.entry(k).or_default() += v;
    }
}

fn check(n: usize, path: &str) {
    let t0 = Instant::now();
    let snap = Arc::new(read_snapshot(n, path));
    let news = new_techs();
    let master: Vec<usize> = (0..Technique::ALL.len()).filter(|&i| level_of(Technique::ALL[i]) == Difficulty::Master).collect();
    let s2 = snap.clone();
    let parts = run(n, Stats::default, move |s, j, g| {
        let o = &s2[j];
        for k in 0..3 {
            s.wrong[k] += g.wrong[k];
            if g.news_used[k] {
                s.users[k] += 1;
                s.at_master[k] += (g.level == 3) as u32;
                s.zen_to_master[k] += (o.level == 4 && g.level == 3) as u32;
            }
        }
        if let Some(k) = g.first_new {
            // The steps before the first new-strategy step must be as before.
            if o.hashes.len() < k || o.hashes[..k] != g.hashes[..k] {
                s.prefix_diff += 1;
            }
        } else {
            s.plain_puzzles += 1;
            s.level_diff += (o.level != g.level) as u32;
            s.used_diff += (o.used != g.used) as u32;
            s.hash_diff += (o.hashes != g.hashes) as u32;
        }
        if o.level != g.level {
            *s.moves.entry((o.level, g.level)).or_default() += 1;
        }
        for i in 0..Technique::ALL.len() {
            if level_of(Technique::ALL[i]) == Difficulty::Master {
                *s.master_before.entry(i).or_default() += (o.used & (1 << i) != 0 && o.level == 3) as u32;
                *s.master_after.entry(i).or_default() += (g.used & (1 << i) != 0 && g.level == 3) as u32;
            }
        }
    });
    let mut t = Stats::default();
    for p in parts {
        for k in 0..3 {
            t.wrong[k] += p.wrong[k];
            t.at_master[k] += p.at_master[k];
            t.zen_to_master[k] += p.zen_to_master[k];
            t.users[k] += p.users[k];
        }
        t.prefix_diff += p.prefix_diff;
        t.plain_puzzles += p.plain_puzzles;
        t.level_diff += p.level_diff;
        t.used_diff += p.used_diff;
        t.hash_diff += p.hash_diff;
        for (k, v) in p.moves {
            *t.moves.entry(k).or_default() += v;
        }
        merge(&mut t.master_before, p.master_before);
        merge(&mut t.master_after, p.master_after);
    }
    println!("check of {n} puzzles against {path} ({:.1}s)", t0.elapsed().as_secs_f64());
    println!("\nwrong removals or placements by the new strategies: {}", t.wrong.iter().sum::<u32>());
    println!("puzzles whose steps before their first new-strategy step differ: {}", t.prefix_diff);
    println!("puzzles using no new strategy: {}", t.plain_puzzles);
    println!("  level changed: {}", t.level_diff);
    println!("  used techniques changed: {}", t.used_diff);
    println!("  full step hash changed: {}", t.hash_diff);
    println!("\nper new strategy (puzzles using it; at Master; moved Zen -> Master; wrong removals):");
    for k in 0..3 {
        if news[k].is_none() {
            println!("  {:20} not in tudoku yet", NEW_NAMES[k]);
        } else {
            println!("  {:20} {:>7} {:>7} {:>7} {:>7}", NEW_NAMES[k], t.users[k], t.at_master[k], t.zen_to_master[k], t.wrong[k]);
        }
    }
    println!("\nlevel changes:");
    if t.moves.is_empty() {
        println!("  none");
    }
    for ((a, b), c) in &t.moves {
        println!("  {} -> {}: {c}", LEVELS[*a as usize], LEVELS[*b as usize]);
    }
    println!("\nMaster strategies used at Master, before -> after:");
    for &i in &master {
        let (b, a) = (t.master_before.get(&i).copied().unwrap_or(0), t.master_after.get(&i).copied().unwrap_or(0));
        println!("  {:30} {b:>7} -> {a:>7}{}", Technique::ALL[i].name(), if a < b { format!("  (down {})", b - a) } else { String::new() });
    }
}

fn deal_times() {
    for level in Difficulty::ALL {
        let mut ms: Vec<f64> = (0..300u64)
            .map(|i| {
                let t = Instant::now();
                deal::deal(level, &mut StdRng::seed_from_u64(1_000 + i));
                t.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!("{:8} median {:8.1} ms   p95 {:8.1} ms", level.name(), ms[150], ms[284]);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let n = || args.get(2).and_then(|x| x.parse().ok()).expect("N");
    let path = || args.get(3).expect("PATH").clone();
    match args.get(1).map(String::as_str) {
        Some("snapshot") => snapshot(n(), &path()),
        Some("check") => check(n(), &path()),
        Some("deal-times") => deal_times(),
        _ => eprintln!("usage: built snapshot N PATH | check N PATH | deal-times"),
    }
}
