//! Throwaway: how long the built practice search (`deal::Search`, every
//! core) takes to hand back a puzzle for each strategy. Median of five.
use std::time::{Duration, Instant};
use tudoku_core::deal::{Progress, Search, level_of};
use tudoku_core::logic::Technique;

fn main() {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    println!("practice search, {cores} cores, median of 5 (and the slowest)");
    for &t in Technique::ALL {
        let mut times: Vec<Duration> = (0..5)
            .map(|_| {
                let started = Instant::now();
                let search = Search::start(t);
                loop {
                    match search.poll() {
                        Progress::Found(_) => break started.elapsed(),
                        Progress::Failed => panic!("the search failed"),
                        Progress::Waiting => {}
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
            })
            .collect();
        times.sort();
        println!(
            "{:<20} {:<7} {:>8.2?} {:>8.2?}",
            t.name(),
            level_of(t).name(),
            times[2],
            times[4]
        );
    }
}
