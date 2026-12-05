//! ccx-rs: a Rust reimplementation of CalculiX (linear static, solid elements).
//! Usage: `ccx-rs -i job [--timing]` reads `job.inp` and writes `job.dat` and `job.frd`;
//! `--timing` prints wall-clock time per phase to stderr. The solver uses `OMP_NUM_THREADS` threads
//! (default: all cores), like ccx.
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
mod ordering;
mod solver;
mod timing;

use std::time::Instant;

use analysis::{StepEvent, StepOutcome};
pub use error::{Error, Result};
pub use input::{Handling, KEYWORDS, Keyword};
pub use model::ElementType;
use solver::FaerCholesky;
use timing::{PhaseTimes, timed};

/// Runs ccx-rs with the command-line arguments (without the program name).
pub fn run(args: Vec<String>) -> Result<()> {
    let start = Instant::now();
    let options = Options::parse(&args)?;
    let threads = solver_threads();
    if threads > 1 {
        // Fails only if the pool already exists, which cannot happen this early.
        let _ = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build_global();
    }
    let solver = FaerCholesky::new(threads);
    let mut times = PhaseTimes::default();
    let job = &options.job;
    let input_path = format!("{job}.inp");
    let deck = timed(&mut times.parse, || input::read_deck(&input_path))?;
    if options.check_only {
        println!(" {input_path}: all keywords, parameters and element types are supported");
        return Ok(());
    }

    let mut dat = String::new();
    let mut frd = timed(&mut times.write, || {
        frd::FrdWriter::new(&deck.model, &deck.heading)
    });
    analysis::analyze(&deck, &solver, &mut times, |event, times| {
        match event {
            StepEvent::Started(number) => {
                println!(" STEP {number:>12}\n\n Static analysis was selected\n");
            }
            StepEvent::Finished(outcome) => timed(&mut times.write, || {
                let StepOutcome {
                    number,
                    total_time,
                    step,
                    result,
                } = outcome;
                dat::write_step(&mut dat, &deck.model, number, total_time, step, &result);
                frd.write_step(&deck.model, number, total_time, step, &result);
            }),
        }
        Ok(())
    })?;
    timed(&mut times.write, || {
        write_file(&format!("{job}.dat"), &dat)?;
        write_file(&format!("{job}.frd"), &frd.finish())
    })?;
    println!(" Job finished");
    if options.timing {
        eprint!("\n{}", times.report(threads, start.elapsed()));
    }
    Ok(())
}

fn write_file(path: &str, contents: &str) -> Result<()> {
    std::fs::write(path, contents).map_err(|e| Error::Io(format!("cannot write {path}: {e}")))
}

/// Solver threads: `OMP_NUM_THREADS` like ccx, else every available core.
fn solver_threads() -> usize {
    std::env::var("OMP_NUM_THREADS")
        .ok()
        .and_then(|value| value.trim().parse().ok())
        .filter(|&n: &usize| n > 0)
        .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
}

struct Options {
    job: String,
    /// Only read the deck and report whether it is supported.
    check_only: bool,
    /// Print wall-clock time per phase after the run.
    timing: bool,
}

impl Options {
    /// Accepts `-i job` or `-i job.inp`, like ccx, plus optional `--check` and `--timing`.
    fn parse(args: &[String]) -> Result<Self> {
        let usage = || Error::Usage("usage: ccx-rs [--check] -i <jobname> [--timing]".into());
        let mut job = None;
        let mut check_only = false;
        let mut timing = false;
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "-i" if job.is_none() => {
                    let name = args.next().ok_or_else(usage)?;
                    job = Some(name.strip_suffix(".inp").unwrap_or(name).to_string());
                }
                "--check" => check_only = true,
                "--timing" => timing = true,
                _ => return Err(usage()),
            }
        }
        Ok(Self {
            job: job.ok_or_else(usage)?,
            check_only,
            timing,
        })
    }
}
