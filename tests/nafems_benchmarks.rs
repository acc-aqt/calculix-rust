//! Fast subset of the NAFEMS LE1 / LE10 benchmarks (#18): coarse decks from bench/benchmarks.py
//! (`scripts/gen_benchmark_decks.py`) run through ccx-rs, checked against the NAFEMS target
//! values and against stored ccx 2.24 output. The refinement series to the 2% criterion runs
//! in bench/accuracy.py.

mod common;

use common::frd::FrdFile;

/// NAFEMS LE1 target: hoop stress syy at D = (2, 0) on the inner ellipse, MPa.
const LE1_SYY_AT_D: f64 = 92.7;
/// NAFEMS LE10 target: syy at D = (2, 0, 0.3) on the loaded top face, MPa.
const LE10_SYY_AT_D: f64 = -5.38;

/// Mean .frd nodal syy over the nodes at (2, 0) in plan whose z satisfies `select_z`.
fn syy_at_d(frd: &FrdFile, select_z: impl Fn(f64) -> bool) -> f64 {
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let picked: Vec<usize> = frd
        .nodes
        .iter()
        .filter(|n| close(n.values[0], 2.0) && close(n.values[1], 0.0) && select_z(n.values[2]))
        .map(|n| n.node)
        .collect();
    assert!(!picked.is_empty(), "no node at D");
    let stress = frd.result(1, "STRESS");
    let total: f64 = stress
        .rows
        .iter()
        .filter(|r| picked.contains(&r.node))
        .map(|r| r.values[1])
        .sum();
    total / picked.len() as f64
}

fn relative_error(name: &str, exact: f64, select_z: impl Fn(f64) -> bool) -> f64 {
    let run = common::run_stored_deck(name);
    assert!(run.succeeded(), "ccx-rs failed on {name}:\n{}", run.stderr);
    (syy_at_d(&run.frd(), select_z) - exact) / exact.abs()
}

#[test]
fn le1_coarse_c3d20_hoop_stress_at_d_is_within_two_percent() {
    let error = relative_error("nafems_le1_c3d20_n4", LE1_SYY_AT_D, |_| true);
    assert!(error.abs() < 0.02, "LE1 C3D20 n=4: error {error}");
}

#[test]
fn le10_coarse_c3d20_stress_at_d_is_within_five_percent() {
    let error = relative_error("nafems_le10_c3d20_n2", LE10_SYY_AT_D, |z| {
        (z - 0.3).abs() < 1e-9
    });
    assert!(error.abs() < 0.05, "LE10 C3D20 n=2: error {error}");
}

#[test]
fn benchmark_nafems_le1_c3d20_n4_matches_ccx() {
    common::assert_deck_matches_ccx("nafems_le1_c3d20_n4");
}

#[test]
fn benchmark_nafems_le1_c3d8_n4_matches_ccx() {
    common::assert_deck_matches_ccx("nafems_le1_c3d8_n4");
}

#[test]
fn benchmark_nafems_le10_c3d20_n2_matches_ccx() {
    common::assert_deck_matches_ccx("nafems_le10_c3d20_n2");
}

#[test]
fn benchmark_nafems_le10_c3d10_n1_matches_ccx() {
    common::assert_deck_matches_ccx("nafems_le10_c3d10_n1");
}
