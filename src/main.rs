//! ccx-rs: a Rust reimplementation of CalculiX (linear static, solid elements).
//! Usage: `ccx-rs -i job` reads `job.inp` and writes `job.dat` and `job.frd`.
//! `ccx-rs --check -i job` only reads the deck: exit 0 iff it is within the supported
//! feature set (nothing is solved or written).

mod analysis;
mod constraints;
mod dat;
mod elements;
mod error;
mod error_estimator;
mod frd;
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
    let (check_only, job) = parse_args(&args)?;
    let input_path = format!("{job}.inp");
    let mut deck = input::read_deck(&input_path)?;
    if check_only {
        println!(" {input_path}: all keywords, parameters and element types are supported");
        return Ok(());
    }

    let mut dat = String::new();
    let mut frd = frd::FrdWriter::new(&deck.model, &deck.heading);
    let mut total_time = 0.0;
    let mut fixed = analysis::FixedDisplacements::default();
    for (index, step) in deck.steps.iter_mut().enumerate() {
        println!(" STEP {:>12}\n\n Static analysis was selected\n", index + 1);
        fixed.apply(step);
        let step = &*step;
        let result = analysis::solve_static_step(&deck.model, step, &FaerCholesky)?;
        fixed.finish_step(&result.displacements);
        total_time += step.time_period;
        dat::write_step(&mut dat, &deck.model, index + 1, total_time, step, &result);
        frd.write_step(&deck.model, index + 1, total_time, step, &result);
    }
    write_file(&format!("{job}.dat"), &dat)?;
    write_file(&format!("{job}.frd"), &frd.finish())?;
    println!(" Job finished");
    Ok(())
}

fn write_file(path: &str, contents: &str) -> Result<()> {
    std::fs::write(path, contents).map_err(|e| Error::Io(format!("cannot write {path}: {e}")))
}

/// Accepts `[--check] -i job` or `[--check] -i job.inp`, like ccx. Returns (check_only, job).
fn parse_args(args: &[String]) -> Result<(bool, String)> {
    let (check_only, rest) = match args {
        [first, rest @ ..] if first == "--check" => (true, rest),
        _ => (false, args),
    };
    match rest {
        [flag, job] if flag == "-i" => Ok((
            check_only,
            job.strip_suffix(".inp").unwrap_or(job).to_string(),
        )),
        _ => Err(Error::Io("usage: ccx-rs [--check] -i <jobname>".into())),
    }
}
