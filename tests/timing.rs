//! `--timing` per-phase wall-clock report and the solver thread count (OMP_NUM_THREADS).

mod common;

const PHASES: [&str; 8] = [
    "parse",
    "assemble",
    "order",
    "factorize",
    "solve",
    "recovery",
    "write",
    "total",
];

/// Value of the `--timing` report line `name`, e.g. `   assemble      0.001234`.
fn report_value(stderr: &str, name: &str) -> f64 {
    let report = stderr
        .split_once(" ccx-rs timing")
        .unwrap_or_else(|| panic!("no timing report on stderr:\n{stderr}"))
        .1;
    report
        .lines()
        .find_map(|line| {
            let mut fields = line.split_whitespace();
            (fields.next() == Some(name)).then(|| fields.next().unwrap().parse().unwrap())
        })
        .unwrap_or_else(|| panic!("no {name} line in timing report:\n{report}"))
}

#[test]
fn timing_flag_reports_every_phase_and_keeps_results_unchanged() {
    let run = common::run_stored_deck_with("c3d20r_pressure", &["--timing"], &[]);
    common::assert_run_matches_ccx("c3d20r_pressure", &run);
    assert!(!run.stdout.contains("ccx-rs timing"), "{}", run.stdout);
    let phases: Vec<f64> = PHASES
        .iter()
        .map(|p| report_value(&run.stderr, p))
        .collect();
    assert!(phases.iter().all(|&t| t >= 0.0), "{phases:?}");
    let (total, parts) = phases.split_last().unwrap();
    assert!(
        parts.iter().sum::<f64>() <= total + 1e-5,
        "phases exceed total: {phases:?}"
    );
}

#[test]
fn no_timing_report_without_the_flag() {
    let run = common::run_stored_deck("c3d8_single_cload");
    assert!(run.succeeded(), "{}", run.stderr);
    assert!(!run.stderr.contains("ccx-rs timing"), "{}", run.stderr);
}

#[test]
fn solver_threads_follow_omp_num_threads() {
    for threads in ["1", "4"] {
        let run = common::run_stored_deck_with(
            "c3d10_gravity",
            &["--timing"],
            &[("OMP_NUM_THREADS", threads)],
        );
        common::assert_run_matches_ccx("c3d10_gravity", &run);
        assert_eq!(
            report_value(&run.stderr, "threads"),
            threads.parse::<f64>().unwrap()
        );
    }
}
