//! ccx-rs: a Rust reimplementation of CalculiX (linear static, solid elements).
//! Usage: `ccx-rs -i job` reads `job.inp` and writes `job.dat`.

mod analysis;
mod constraints;
mod dat;
mod elements;
mod error;
mod input;
mod material;
mod model;
mod solver;

use std::process::ExitCode;

use error::{Error, Result};
use solver::FaerCholesky;

/// ccx exits with 201 on fatal errors; ccx-rs uses it for every failure.
const FAILURE_EXIT_CODE: u8 = 201;

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(FAILURE_EXIT_CODE)
        }
    }
}

fn run(args: Vec<String>) -> Result<()> {
    let job = job_name(&args)?;
    let input_path = format!("{job}.inp");
    let text = std::fs::read_to_string(&input_path)
        .map_err(|e| Error::Io(format!("cannot open input file {input_path}: {e}")))?;
    let deck = input::read_deck(&text)?;

    let mut dat = String::new();
    let mut total_time = 0.0;
    for (index, step) in deck.steps.iter().enumerate() {
        println!(" STEP {:>12}\n\n Static analysis was selected\n", index + 1);
        let result = analysis::solve_static_step(&deck.model, step, &FaerCholesky)?;
        total_time += step.time_period;
        dat::write_step(&mut dat, &deck.model, index + 1, total_time, step, &result);
    }
    let dat_path = format!("{job}.dat");
    std::fs::write(&dat_path, dat)
        .map_err(|e| Error::Io(format!("cannot write {dat_path}: {e}")))?;
    println!(" Job finished");
    Ok(())
}

/// Accepts `-i job` or `-i job.inp`, like ccx.
fn job_name(args: &[String]) -> Result<String> {
    match args {
        [flag, job] if flag == "-i" => Ok(job.strip_suffix(".inp").unwrap_or(job).to_string()),
        _ => Err(Error::Io("usage: ccx-rs -i <jobname>".into())),
    }
}
