//! array — interactive growable-array CLI.
use std::env;
use std::io::{BufRead, Write};
use std::process::ExitCode;

fn usage() -> ! {
    eprintln!("usage: array <cmd> [args]  (or pipe commands on stdin)");
    eprintln!("commands: push <v> | pop | len | cap | get <i> | set <i> <v> |");
    eprintln!("          insert <i> <v> | remove <i> | swapremove <i> |");
    eprintln!("          sort | reverse | show | stats | clear | quit");
    std::process::exit(2);
}

fn run(a: &mut array::SigmaArray<i64>, words: &[&str], out: &mut dyn Write) -> bool {
    match words.first().copied() {
        Some("push") => {
            if let Ok(v) = words.get(1).unwrap_or(&"").parse() {
                a.push(v);
            }
        }
        Some("pop") => println!("{:?}", a.pop()),
        Some("len") => println!("{}", a.len()),
        Some("cap") => println!("{}", a.capacity()),
        Some("get") => {
            let i: usize = words
                .get(1)
                .and_then(|s| s.parse().ok())
                .unwrap_or(usize::MAX);
            println!("{:?}", a.get(i).copied());
        }
        Some("set") => {
            let i = words
                .get(1)
                .and_then(|s| s.parse().ok())
                .unwrap_or(usize::MAX);
            let v: i64 = words.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
            match a.set(i, v) {
                Ok(()) => println!("ok"),
                Err(e) => println!("error: {e}"),
            }
        }
        Some("insert") => {
            let i = words
                .get(1)
                .and_then(|s| s.parse().ok())
                .unwrap_or(usize::MAX);
            let v: i64 = words.get(2).and_then(|s| s.parse().ok()).unwrap_or(0);
            match a.insert(i, v) {
                Ok(()) => println!("ok"),
                Err(e) => println!("error: {e}"),
            }
        }
        Some("remove") | Some("swapremove") => {
            let i = words
                .get(1)
                .and_then(|s| s.parse().ok())
                .unwrap_or(usize::MAX);
            let r = if words[0] == "remove" {
                a.remove(i)
            } else {
                a.swap_remove(i)
            };
            match r {
                Ok(v) => println!("{v}"),
                Err(e) => println!("error: {e}"),
            }
        }
        Some("sort") => a.sort(),
        Some("reverse") => a.reverse(),
        Some("show") => println!("{:?}", a.iter().copied().collect::<Vec<_>>()),
        Some("stats") => {
            let s = a.stats();
            println!(
                "pushes={} resizes={} peak_cap={}",
                s.pushes, s.resizes, s.peak_capacity
            );
        }
        Some("clear") => a.clear(),
        Some("quit") | Some("exit") => return false,
        Some(other) => println!("unknown command: {other}"),
        None => {}
    }
    out.flush().ok();
    true
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut a = array::SigmaArray::new();
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    if args.is_empty() {
        // REPL over stdin
        for line in stdin.lock().lines() {
            let line = line.unwrap_or_default();
            let words: Vec<&str> = line.split_whitespace().collect();
            if !run(&mut a, &words, &mut out) {
                break;
            }
        }
        return ExitCode::SUCCESS;
    }
    let argv: Vec<&str> = args.iter().map(String::as_str).collect();
    if !run(&mut a, &argv, &mut out) {
        return ExitCode::SUCCESS;
    }
    usage()
}
