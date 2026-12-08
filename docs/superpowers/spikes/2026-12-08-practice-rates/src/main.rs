//! Throwaway: how often each strategy is a dealt puzzle's hardest step,
//! digging the way deal.rs does (Easy: 50 holes; others: to minimal).
use rand::SeedableRng;
use rand::rngs::StdRng;
use std::time::Instant;
use tudoku_core::deal::{Difficulty, level_of};
use tudoku_core::logic::{Technique, grade_within};
use tudoku_core::sudoku::{self, CELLS};

fn one(i: u64, holes: usize) -> (Option<Technique>, u128) {
    let t0 = Instant::now();
    let mut rng = StdRng::seed_from_u64(7 * 1_000_000_007 + i);
    let sol = sudoku::full_solution(&mut rng);
    let p = sudoku::dig(&sol, holes, &mut rng);
    let last = *Technique::ALL.last().unwrap();
    let g = grade_within(&p, last).map(|g| g.hardest);
    (g, t0.elapsed().as_nanos())
}

fn run(n: u64, holes: usize, offset: u64) -> (Vec<u64>, u64, u128) {
    let threads = 8u64;
    let hs: Vec<_> = (0..threads)
        .map(|t| {
            std::thread::spawn(move || {
                let mut counts = vec![0u64; Technique::ALL.len()];
                let mut stall = 0u64;
                let mut ns = 0u128;
                let mut i = t;
                while i < n {
                    let (g, d) = one(offset + i, holes);
                    ns += d;
                    match g {
                        Some(t) => counts[t as usize] += 1,
                        None => stall += 1,
                    }
                    i += threads;
                }
                (counts, stall, ns)
            })
        })
        .collect();
    let mut counts = vec![0u64; Technique::ALL.len()];
    let (mut stall, mut ns) = (0, 0);
    for h in hs {
        let (c, s, d) = h.join().unwrap();
        for k in 0..c.len() {
            counts[k] += c[k];
        }
        stall += s;
        ns += d;
    }
    (counts, stall, ns)
}

fn main() {
    let n: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(200_000);
    let (easy, _, easy_ns) = run(n / 4, 50, 900_000_000);
    let (hard, stall, hard_ns) = run(n, CELLS, 0);
    println!("dug to minimal: {n}, stalled {stall}; mean attempt {:.2} ms (full grade, 1 thread)", hard_ns as f64 / n as f64 / 1e6);
    println!("dug 50 holes:   {}; mean attempt {:.2} ms", n / 4, easy_ns as f64 / (n / 4) as f64 / 1e6);
    println!("{:<20} {:<7} {:>9} {:>12}", "strategy", "level", "hardest", "1 in");
    for &t in Technique::ALL {
        let lvl = level_of(t);
        let (c, total) = if lvl == Difficulty::Easy { (easy[t as usize], n / 4) } else { (hard[t as usize], n) };
        let one_in = if c == 0 { "never".to_string() } else { format!("{:.0}", total as f64 / c as f64) };
        println!("{:<20} {:<7} {:>9} {:>12}", t.name(), lvl.name(), c, one_in);
    }
}
