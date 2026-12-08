//! Throwaway: how often each strategy is USED in a puzzle that deals at the
//! strategy's own level (hardest step in the same level), vs hardest step.
use rand::SeedableRng;
use rand::rngs::StdRng;
use tudoku_core::deal::{Difficulty, level_of};
use tudoku_core::logic::{Grid, Technique};
use tudoku_core::sudoku::{self, CELLS};

fn one(i: u64, holes: usize) -> Option<(u64, Technique)> {
    let mut rng = StdRng::seed_from_u64(7 * 1_000_000_007 + i);
    let sol = sudoku::full_solution(&mut rng);
    let p = sudoku::dig(&sol, holes, &mut rng);
    let mut g = Grid::new(&p);
    let mut used = 0u64;
    let mut hardest = Technique::FullHouse;
    while !g.is_solved() {
        let s = Technique::ALL.iter().find_map(|&t| g.find(t))?;
        used |= 1 << (s.technique as u64);
        hardest = hardest.max(s.technique);
        g.apply(&s);
    }
    Some((used, hardest))
}

fn run(n: u64, holes: usize, offset: u64) -> Vec<u64> {
    let threads = 8u64;
    let hs: Vec<_> = (0..threads)
        .map(|t| {
            std::thread::spawn(move || {
                let mut c = vec![0u64; Technique::ALL.len()];
                let mut i = t;
                while i < n {
                    if let Some((used, hardest)) = one(offset + i, holes) {
                        for &x in Technique::ALL {
                            if used & (1 << (x as u64)) != 0 && (std::env::var("ANY").is_ok() || level_of(x) == level_of(hardest)) {
                                c[x as usize] += 1;
                            }
                        }
                    }
                    i += threads;
                }
                c
            })
        })
        .collect();
    let mut c = vec![0u64; Technique::ALL.len()];
    for h in hs {
        for (k, v) in h.join().unwrap().into_iter().enumerate() {
            c[k] += v;
        }
    }
    c
}

fn main() {
    let n: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(200_000);
    let easy = run(n / 4, 50, 900_000_000);
    let hard = run(n, CELLS, 0);
    println!("{:<20} {:<7} {:>9} {:>10}", "strategy", "level", "used-in", "1 in");
    for &t in Technique::ALL {
        let (c, total) = if level_of(t) == Difficulty::Easy { (easy[t as usize], n / 4) } else { (hard[t as usize], n) };
        let one_in = if c == 0 { "never".to_string() } else { format!("{:.0}", total as f64 / c as f64) };
        println!("{:<20} {:<7} {:>9} {:>10}", t.name(), level_of(t).name(), c, one_in);
    }
}
