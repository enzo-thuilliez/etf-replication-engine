//! Regenerates `data/returns.csv` from `data/securities.csv` with the fixed seed.
//!
//! Run from anywhere: `cargo run -p engine --bin gen-returns`. Commit the result; the test
//! `committed_returns_match_the_generator_byte_for_byte` fails while the file is stale.

use std::process::ExitCode;

use engine::dataset::{parse_securities, BUILTIN_SECURITIES_CSV};
use engine::synthetic::{generate_returns_csv, SEED, TRADING_DAYS};

const OUTPUT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../data/returns.csv");

fn main() -> ExitCode {
    let securities = match parse_securities(BUILTIN_SECURITIES_CSV) {
        Ok(securities) => securities,
        Err(error) => {
            eprintln!("gen-returns: {error}");
            return ExitCode::FAILURE;
        }
    };
    let csv = generate_returns_csv(&securities, SEED, TRADING_DAYS);
    if let Err(error) = std::fs::write(OUTPUT, csv) {
        eprintln!("gen-returns: cannot write {OUTPUT}: {error}");
        return ExitCode::FAILURE;
    }
    println!(
        "gen-returns: wrote {TRADING_DAYS} days for {} securities (seed {SEED})",
        securities.len()
    );
    ExitCode::SUCCESS
}
