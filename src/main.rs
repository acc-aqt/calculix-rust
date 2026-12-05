//! Command-line entry point; see the library crate for usage.

use std::process::ExitCode;

/// ccx exits with 201 on fatal errors; ccx-rs uses it for every failure.
const FAILURE_EXIT_CODE: u8 = 201;

fn main() -> ExitCode {
    match ccx_rs::run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(FAILURE_EXIT_CODE)
        }
    }
}
