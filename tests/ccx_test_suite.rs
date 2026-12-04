//! In-scope decks of the CalculiX test suite (tests/suite/decks, chosen by
//! scripts/classify_test_suite.py via `ccx-rs --check`) compared against stored ccx 2.24 output.
//!
//! Decks in tests/suite/expected_failures.txt may fail; any other failure, and any listed deck
//! that now passes (remove it from the list), fails the test. Run with `-- --nocapture` for the
//! per-deck listing and the coverage summary.

mod common;

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

fn suite_decks() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(common::repo_path("tests/suite/decks"))
        .map(|dir| {
            dir.map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// `name  reason` lines; blank lines and `#` comments are ignored.
fn read_list(relative: &str) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(common::repo_path(relative))
        .unwrap_or_else(|e| panic!("cannot read {relative}: {e}"));
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let (name, reason) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            (name.to_string(), reason.trim().to_string())
        })
        .collect()
}

/// Runs every deck on all cores; returns the comparison result per deck.
fn run_all(names: &[String]) -> BTreeMap<String, Result<(), String>> {
    let next = AtomicUsize::new(0);
    let results = Mutex::new(BTreeMap::new());
    let reference_dir = common::repo_path("tests/suite/reference");
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                while let Some(name) = names.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let run = common::run_suite_deck(name);
                    let result = common::compare_with_reference(&run, &reference_dir);
                    results.lock().unwrap().insert(name.clone(), result);
                }
            });
        }
    });
    results.into_inner().unwrap()
}

fn classification_summary() -> String {
    let text = std::fs::read_to_string(common::repo_path("tests/suite/classification.txt"))
        .expect("read tests/suite/classification.txt (run scripts/classify_test_suite.py)");
    text.lines()
        .skip(1)
        .take_while(|line| line.starts_with('#'))
        .map(|line| line.trim_start_matches('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn in_scope_test_suite_decks_match_ccx() {
    let names = suite_decks();
    let expected_failures = read_list("tests/suite/expected_failures.txt");
    let stale: Vec<&String> = expected_failures
        .keys()
        .filter(|name| !names.contains(name))
        .collect();
    assert!(
        stale.is_empty(),
        "expected_failures.txt names decks that are not in tests/suite/decks: {stale:?}"
    );

    let results = run_all(&names);
    let mut unexpected = Vec::new();
    let mut passing = 0;
    for (name, result) in &results {
        let expected = expected_failures.contains_key(name);
        let status = match (result, expected) {
            (Ok(()), false) => {
                passing += 1;
                "pass".to_string()
            }
            (Ok(()), true) => {
                unexpected.push(format!(
                    "{name}: passes now, remove it from expected_failures.txt"
                ));
                "UNEXPECTED PASS".to_string()
            }
            (Err(e), true) => format!("expected failure: {e}"),
            (Err(e), false) => {
                unexpected.push(format!("{name}: {e}"));
                format!("FAIL: {e}")
            }
        };
        println!("  {name:<32} {status}");
    }
    println!(
        "CalculiX test suite coverage:{}\n ran {} in-scope decks: {passing} passing, {} expected failures",
        classification_summary(),
        results.len(),
        expected_failures.len()
    );
    assert!(
        unexpected.is_empty(),
        "test-suite regressions:\n{}",
        unexpected.join("\n")
    );
}
