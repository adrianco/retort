//! Command-line front end for the simulator.
//!
//! plausibility-sim list                       list scenarios
//! plausibility-sim score [NAME]               score one scenario, or all of them
//! plausibility-sim corpus DIR                 write the golden corpus for every scenario into DIR
//! plausibility-sim truth NAME                 print the ground-truth log for NAME
//! plausibility-sim stream NAME                print the input stream for NAME as JSON Lines

use plausibility_core::Record;
use plausibility_sim::*;
use std::path::Path;

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(2);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    match cmd {
        "list" => {
            for s in scenarios() {
                println!("{:<14} {}", s.name, s.description);
            }
            Ok(())
        }
        "score" => {
            let list: Vec<_> = match args.get(1) {
                Some(name) => vec![find_scenario(name).ok_or_else(|| format!("unknown scenario {name}"))?],
                None => scenarios(),
            };
            let scores: Vec<_> = list
                .iter()
                .map(|s| {
                    let records: Vec<Record> = run_filter(&generate(s), sim_config());
                    score(s, &records)
                })
                .collect();
            print!("{}", scoreboard(&scores));
            Ok(())
        }
        "corpus" => {
            let dir = args.get(1).ok_or("usage: corpus DIR")?;
            for s in scenarios() {
                write_corpus(&s, &Path::new(dir).join(s.name)).map_err(|e| e.to_string())?;
            }
            println!("wrote {} scenarios to {dir}", scenarios().len());
            Ok(())
        }
        "truth" | "stream" => {
            let name = args.get(1).ok_or("usage: truth|stream NAME")?;
            let s = find_scenario(name).ok_or_else(|| format!("unknown scenario {name}"))?;
            if cmd == "truth" {
                for inj in &s.injections {
                    println!("{}", ground_truth_line(s.name, inj));
                }
            } else {
                for e in generate(&s) {
                    println!("{}", input_line(&e));
                }
            }
            Ok(())
        }
        _ => {
            println!("usage: plausibility-sim <list|score [NAME]|corpus DIR|truth NAME|stream NAME>");
            Ok(())
        }
    }
}
