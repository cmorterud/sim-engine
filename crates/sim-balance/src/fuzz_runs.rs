//! Many fuzzed matches at once (`sim_core::fuzz`), for `--fuzz` and the nightly fuzz job: each
//! seed's match played with random orders mixed into the AIs', every rule checked every tick.
//! A failure prints the seed, the tick and the rule, the command that plays the same match again,
//! and saves its replay, which the game opens with `--replay`.
#![allow(clippy::disallowed_types)]

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use sim_core::fuzz::{fuzz_match, FuzzSettings};
use sim_core::invariants::Invariants;
use sim_core::replay::MapRef;

/// One fuzzed match's result, as printed.
pub struct FuzzLine {
    pub seed: u64,
    pub failed: bool,
    pub text: String,
}

/// Plays `count` fuzzed matches from `first_seed` on `threads` threads, prints each failure as it
/// comes and a summary at the end, saves failures' replays in `out`, and returns whether every
/// match kept every rule.
pub fn run_fuzz(first_seed: u64, count: u64, threads: usize, settings: &FuzzSettings, out: &Path) -> bool {
    let next = Arc::new(AtomicU64::new(0));
    let lines = Arc::new(Mutex::new(Vec::<FuzzLine>::new()));
    let repro = repro_args(settings);
    let workers: Vec<_> = (0..threads.max(1))
        .map(|_| {
            let (next, lines, settings, out, repro) = (Arc::clone(&next), Arc::clone(&lines), settings.clone(), out.to_path_buf(), repro.clone());
            thread::spawn(move || loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                if index >= count {
                    return;
                }
                let seed = first_seed + index;
                let line = match fuzz_match(&settings, seed, Invariants::new()) {
                    Err(why) => FuzzLine { seed, failed: true, text: format!("seed {seed}: the match could not be set up: {why}") },
                    Ok(outcome) => {
                        let mut text = vec![format!("seed {seed}: {} ticks, {}", outcome.ticks, outcome.result.map_or("unfinished".to_string(), |result| format!("{result:?}")))];
                        text.extend(outcome.violations.iter().map(|broken| format!("  {broken}")));
                        if let Some((tick, message)) = &outcome.panic {
                            text.push(format!("  panicked on tick {tick}: {message}"));
                        }
                        if !outcome.replay_matches {
                            text.push("  the replay played differently: a fuzzed order broke determinism".to_string());
                        }
                        if outcome.failed() {
                            let options = if repro.is_empty() { String::new() } else { format!("{repro} ") };
                            text.push(format!("  again: sim-engine {options}--fuzz 1 --seed {seed}"));
                            let path: PathBuf = out.join(format!("fuzz-{}-seed{seed}.simreplay", map_label(&settings.map, settings.per_team)));
                            match std::fs::create_dir_all(&out).and_then(|()| std::fs::write(&path, outcome.replay.to_bytes())) {
                                Ok(()) => text.push(format!("  watch: sim-engine --replay {}", path.display())),
                                Err(error) => text.push(format!("  the replay could not be saved to {}: {error}", path.display())),
                            }
                        }
                        FuzzLine { seed, failed: outcome.failed(), text: text.join("\n") }
                    }
                };
                if line.failed {
                    println!("{}", line.text);
                }
                lines.lock().expect("no worker panicked").push(line);
            })
        })
        .collect();
    for worker in workers {
        worker.join().expect("a fuzzed match panicked outside the simulation");
    }
    let mut lines = std::mem::take(&mut *lines.lock().expect("no worker panicked"));
    lines.sort_by_key(|line| line.seed);
    let failed: Vec<u64> = lines.iter().filter(|line| line.failed).map(|line| line.seed).collect();
    println!("fuzz: {} matches on {}, {} random orders a minute a player", lines.len(), map_label(&settings.map, settings.per_team), settings.orders_permille * 600 / 1000);
    println!("  failed {}", failed.len());
    if !failed.is_empty() {
        println!("  failed seeds: {failed:?}");
    }
    println!("  result: {}", if failed.is_empty() { "PASS" } else { "FAIL" });
    failed.is_empty()
}

/// The command-line options that play the same map and teams again.
fn repro_args(settings: &FuzzSettings) -> String {
    let mut args = match &settings.map {
        MapRef::Bundled { name } => format!("--map {name}"),
        MapRef::Skirmish => String::new(),
        other => format!("(map {other:?})"),
    };
    if settings.per_team > 1 {
        args.push_str(&format!(" --teams {0}v{0}", settings.per_team));
    }
    if settings.max_ticks != FuzzSettings::default().max_ticks {
        args.push_str(&format!(" --fuzz-ticks {}", settings.max_ticks));
    }
    args.trim().to_string()
}

fn map_label(map: &MapRef, per_team: usize) -> String {
    let name = match map {
        MapRef::Skirmish => "skirmish".to_string(),
        MapRef::Bundled { name } => name.clone(),
        _ => "map".to_string(),
    };
    if per_team > 1 { format!("{name}-{per_team}v{per_team}") } else { name }
}
