//! docs/code-quality-report.md cites code as `path:line`. These tests keep the citations true:
//! a refactor that moves or deletes the cited code must update the report too.

use std::path::Path;

const REPORT: &str = "docs/code-quality-report.md";

/// Every `path:line` or `path:start–end` citation in backticks, as (path, last line).
fn citations(report: &str) -> Vec<(String, usize)> {
    report
        .split('`')
        .skip(1)
        .step_by(2)
        .filter_map(|span| {
            let (path, lines) = span.rsplit_once(':')?;
            if !(path.ends_with(".rs") || path.ends_with(".md")) {
                return None;
            }
            let last = lines.rsplit(['–', '-']).next()?.parse().ok()?;
            Some((path.to_string(), last))
        })
        .collect()
}

fn read_report() -> String {
    std::fs::read_to_string(REPORT).unwrap_or_else(|e| panic!("cannot read {REPORT}: {e}"))
}

#[test]
fn report_cites_code_by_line() {
    assert!(
        citations(&read_report()).len() >= 10,
        "{REPORT} should point at the code it describes"
    );
}

#[test]
fn every_cited_line_exists() {
    for (path, line) in citations(&read_report()) {
        let text = std::fs::read_to_string(Path::new(&path))
            .unwrap_or_else(|e| panic!("{REPORT} cites `{path}:{line}`, but: {e}"));
        let count = text.lines().count();
        assert!(
            line >= 1 && line <= count,
            "{REPORT} cites `{path}:{line}`, but the file has {count} lines"
        );
    }
}
