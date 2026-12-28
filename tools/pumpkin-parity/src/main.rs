//! Answers the calls `Golden.java` recorded on vanilla with the Rust code and lists the differences.
//!
//! `cargo run -p pumpkin-parity -- <golden file> [name filter]`
//!
//! With `PARITY_ALL=<file>` every difference is written there as `name TAB arguments TAB vanilla TAB rust`.

mod data;
mod functions;

use std::{
    collections::BTreeMap,
    fs::File,
    io::{BufRead, BufReader, Write},
    process::ExitCode,
};

/// The arguments of one recorded call.
pub struct Args<'a>(Vec<&'a str>);

impl<'a> Args<'a> {
    fn text(&self, i: usize) -> &'a str {
        self.0.get(i).copied().unwrap_or_default()
    }

    fn int(&self, i: usize) -> i32 {
        self.text(i).parse().unwrap_or_default()
    }

    fn long(&self, i: usize) -> i64 {
        self.text(i).parse().unwrap_or_default()
    }

    /// Floats are written as their raw bits.
    fn float(&self, i: usize) -> f32 {
        f32::from_bits(u32::from_str_radix(self.text(i), 16).unwrap_or_default())
    }

    fn double(&self, i: usize) -> f64 {
        f64::from_bits(u64::from_str_radix(self.text(i), 16).unwrap_or_default())
    }
}

#[must_use]
pub fn float(value: f32) -> String {
    format!("{:08x}", value.to_bits())
}

#[must_use]
pub fn double(value: f64) -> String {
    format!("{:016x}", value.to_bits())
}

#[derive(Default)]
struct Outcome {
    calls: usize,
    different: usize,
    examples: Vec<String>,
}

/// Raw bits are unreadable in an example, so floats get their value too.
fn readable(text: &str) -> String {
    let value = |word: &str| match word.len() {
        8 => u32::from_str_radix(word, 16).map(|bits| f32::from_bits(bits).to_string()),
        16 => u64::from_str_radix(word, 16).map(|bits| f64::from_bits(bits).to_string()),
        _ => Ok(word.to_owned()),
    };
    let words = text
        .split([' ', ';'])
        .map(|word| value(word).unwrap_or_else(|_| word.to_owned()));
    let mut line = words.collect::<Vec<_>>().join(" ");
    if line.chars().count() > 300 {
        line = line.chars().take(300).chain("...".chars()).collect();
    }
    line
}

/// The generated tables need more stack than a Windows main thread has in a debug build.
const STACK_SIZE: usize = 256 << 20;

fn main() -> ExitCode {
    std::thread::Builder::new()
        .stack_size(STACK_SIZE)
        .spawn(compare)
        .ok()
        .and_then(|thread| thread.join().ok())
        .unwrap_or(ExitCode::FAILURE)
}

#[expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a command line tool"
)]
fn compare() -> ExitCode {
    pumpkin_command::component_predicate::install_snbt_reader();
    let mut args = std::env::args().skip(1);
    let Some(path) = args.next() else {
        eprintln!("usage: pumpkin-parity <golden file> [name filter]");
        return ExitCode::FAILURE;
    };
    let filter = args.next().unwrap_or_default();
    let file = match File::open(&path) {
        Ok(file) => file,
        Err(err) => {
            eprintln!("{path}: {err}");
            return ExitCode::FAILURE;
        }
    };

    let mut all = std::env::var_os("PARITY_ALL").and_then(|path| File::create(path).ok());

    let mut outcomes: BTreeMap<String, Outcome> = BTreeMap::new();
    let mut unknown: BTreeMap<String, usize> = BTreeMap::new();
    for line in BufReader::new(file).lines().map_while(Result::ok) {
        let mut parts = line.splitn(3, '\t');
        let (Some(name), Some(args), Some(expected)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        if !name.contains(&filter) {
            continue;
        }
        let call = Args(args.split(' ').collect());
        let Some(actual) = functions::answer(name, &call).or_else(|| data::answer(name, &call))
        else {
            *unknown.entry(name.to_owned()).or_default() += 1;
            continue;
        };
        let outcome = outcomes.entry(name.to_owned()).or_default();
        outcome.calls += 1;
        if actual != expected.trim_end() {
            outcome.different += 1;
            if let Some(all) = &mut all
                && let Err(err) = writeln!(all, "{name}\t{args}\t{expected}\t{actual}")
            {
                eprintln!("PARITY_ALL: {err}");
                return ExitCode::FAILURE;
            }
            if outcome.examples.len() < 5 {
                outcome.examples.push(format!(
                    "{}\n      vanilla {}\n      rust    {}",
                    readable(args),
                    readable(expected),
                    readable(&actual)
                ));
            }
        }
    }

    let (same, different): (Vec<_>, Vec<_>) = outcomes.iter().partition(|(_, o)| o.different == 0);
    println!("== the same ({})", same.len());
    for (name, outcome) in same {
        println!("{name}: {}", outcome.calls);
    }
    println!("== different ({})", different.len());
    for (name, outcome) in &different {
        println!("{name}: {} of {}", outcome.different, outcome.calls);
        for example in &outcome.examples {
            println!("    {example}");
        }
    }
    if !unknown.is_empty() {
        println!("== no Rust answer: {unknown:?}");
    }
    if different.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
