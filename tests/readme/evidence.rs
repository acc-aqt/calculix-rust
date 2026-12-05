//! The keywords and element types used by the compared test decks: the in-scope CalculiX suite
//! decks, the decks compared with stored ccx 2.24 output (tests/decks, also used by the analytical
//! and NAFEMS tests) and the decks the patch tests build as Rust strings.

use std::collections::BTreeSet;
use std::path::Path;

use crate::inventory::keyword_key;

const DECK_DIRS: [&str; 2] = ["tests/suite/decks", "tests/decks"];
/// Tests that build their decks in Rust strings and check them against a known solution.
const RUST_DECK_TESTS: [&str; 5] = [
    "tests/patch_test.rs",
    "tests/patch_test_quadratic_hex.rs",
    "tests/tet_patch_test.rs",
    "tests/wedge_patch_test.rs",
    "tests/orthotropic_block.rs",
];

#[derive(Debug, Default)]
pub struct Evidence {
    /// Blank-stripped uppercase keywords, e.g. `*SOLIDSECTION`.
    pub keywords: BTreeSet<String>,
    /// `*ELEMENT, TYPE=` values, uppercase.
    pub elements: BTreeSet<String>,
}

impl Evidence {
    pub fn collect() -> Self {
        let mut evidence = Evidence::default();
        for dir in DECK_DIRS {
            for path in inp_files(&crate::repo_path(dir)) {
                let text = std::fs::read_to_string(&path)
                    .unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
                evidence.scan_deck(&text);
            }
        }
        for test in RUST_DECK_TESTS {
            evidence.scan_rust_strings(&crate::read(test));
        }
        evidence
    }

    fn scan_deck(&mut self, text: &str) {
        for line in text.lines() {
            let card: String = line.split_whitespace().collect::<String>().to_uppercase();
            if card.starts_with('*') && !card.starts_with("**") {
                self.add_card(&card);
            }
        }
    }

    /// Keyword lines inside string literals: a `*` right after an opening quote or a `\n` escape.
    fn scan_rust_strings(&mut self, source: &str) {
        for (start, _) in source.match_indices('*') {
            let before = &source[..start];
            if !(before.ends_with('"') || before.ends_with("\\n")) {
                continue;
            }
            let rest = &source[start..];
            let end = rest.find(['"', '\\']).unwrap_or(rest.len());
            let card = keyword_key(&rest[..end]);
            if !card.starts_with("**") {
                self.add_card(&card);
            }
        }
    }

    /// `card` is a blank-stripped uppercase keyword line.
    fn add_card(&mut self, card: &str) {
        let mut fields = card.split(',');
        let keyword = fields.next().unwrap_or_default();
        if keyword == "*ELEMENT" {
            let types = fields.filter_map(|f| f.strip_prefix("TYPE="));
            self.elements
                .extend(types.filter(|t| !t.contains('{')).map(str::to_string));
        }
        self.keywords.insert(keyword.to_string());
    }
}

fn inp_files(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    let entries =
        std::fs::read_dir(dir).unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display()));
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(inp_files(&path));
        } else if path.extension().is_some_and(|e| e == "inp") {
            files.push(path);
        }
    }
    files
}
