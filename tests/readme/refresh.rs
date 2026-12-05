//! `CCX_SOURCE` refresh: extracts the inventory from a CalculiX checkout (doc/CalculiX.tex,
//! cross-checked against src/calinput.f) and the keyword and element sets of its test decks
//! (test/*.inp), then rewrites docs/ccx-inventory.toml and docs/ccx-decks.toml.

use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use crate::decks::{self, Deck};
use crate::inventory::{self, Inventory, Item};

/// The keywords that select a procedure: the routines that set `nmethod` in src/*.f.
const PROCEDURES: [&str; 20] = [
    "*BUCKLE",
    "*CFD",
    "*COMPLEX FREQUENCY",
    "*COUPLED TEMPERATURE-DISPLACEMENT",
    "*CRACK PROPAGATION",
    "*DYNAMIC",
    "*ELECTROMAGNETICS",
    "*FEASIBLE DIRECTION",
    "*FREQUENCY",
    "*GREEN",
    "*HEAT TRANSFER",
    "*MODAL DYNAMIC",
    "*NO ANALYSIS",
    "*ROBUST DESIGN",
    "*SENSITIVITY",
    "*STATIC",
    "*STEADY STATE DYNAMICS",
    "*SUBSTRUCTURE GENERATE",
    "*UNCOUPLED TEMPERATURE-DISPLACEMENT",
    "*VISCO",
];

const CALINPUT: &str = "calinput.f";
const TEST_DECKS: &str = "test decks";

pub fn refresh(source: &Path) {
    let read = |relative: &str| {
        let path = source.join(relative);
        let bytes =
            std::fs::read(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
        String::from_utf8_lossy(&bytes).into_owned()
    };
    let manual = read("doc/CalculiX.tex");
    let input_format = between(
        &manual,
        "\\section{Input deck format}",
        "\\section{User subroutines.}",
    );
    let mut keywords = keyword_items(
        &manual_keywords(input_format),
        &calinput_keywords(&read("src/calinput.f")),
    );
    let mut elements: Vec<Item> = manual_elements(input_format)
        .into_iter()
        .map(|name| Item { name, source: None })
        .collect();
    let deck_cards = read_decks(&source.join("test"));
    let decks = summarise_decks(&deck_cards, &mut keywords, &mut elements);

    for procedure in PROCEDURES {
        assert!(
            keywords.iter().any(|k| k.item.name == procedure),
            "procedure {procedure} is not in the manual"
        );
    }
    let mut keywords: Vec<Item> = keywords.into_iter().map(|k| k.item).collect();
    keywords.sort_by(|a, b| a.name.cmp(&b.name));
    elements.sort_by(|a, b| a.name.cmp(&b.name));
    let procedures: Vec<Item> = PROCEDURES
        .iter()
        .map(|name| Item {
            name: name.to_string(),
            source: None,
        })
        .collect();
    let inventory = Inventory {
        ccx_version: ccx_version(source),
        procedures,
        elements,
        keywords,
    };
    crate::write(inventory::PATH, &inventory_toml(&inventory));
    crate::write(decks::PATH, &decks_toml(&decks));
}

fn between<'a>(text: &'a str, start: &str, end: &str) -> &'a str {
    let from = text
        .find(start)
        .unwrap_or_else(|| panic!("`{start}` not found"));
    let to = text[from..]
        .find(end)
        .unwrap_or_else(|| panic!("`{end}` not found after `{start}`"));
    &text[from..from + to]
}

/// `development version (57a4e71)` from the manual title and the checkout's git commit.
fn ccx_version(source: &Path) -> String {
    let commit = Command::new("git")
        .arg("-C")
        .arg(source)
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string());
    match commit {
        Some(commit) => format!("development version ({commit})"),
        None => "development version".to_string(),
    }
}

/// The keyword reference headings, e.g. `\subsection{\label{solidsection}*SOLID SECTION}`.
fn manual_keywords(input_format: &str) -> Vec<String> {
    let names: Vec<String> = input_format
        .lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("\\subsection{\\label{")?;
            let (label, rest) = rest.split_once('}')?;
            let name = rest.trim_end().strip_suffix('}')?.trim_end();
            let valid_label = !label.is_empty() && label.chars().all(|c| c.is_ascii_lowercase());
            let valid_name = name.strip_prefix('*').is_some_and(|n| {
                n.starts_with(|c: char| c.is_ascii_uppercase())
                    && n.chars()
                        .all(|c| c.is_ascii_uppercase() || c == ' ' || c == '-')
            });
            (valid_label && valid_name).then(|| name.to_string())
        })
        .collect();
    assert!(names.len() > 100, "only {} manual keywords", names.len());
    names
}

/// The `\item` list under the manual's `*ELEMENT` keyword, e.g. `\item C3D8 (...)`.
fn manual_elements(input_format: &str) -> Vec<String> {
    let list = between(
        input_format,
        "\\subsection{\\label{element}*ELEMENT}",
        "Notice that the S8",
    );
    let names: Vec<String> = list
        .lines()
        .filter_map(|line| {
            let rest = line.trim_start().strip_prefix("\\item ")?;
            let end = rest
                .find(|c: char| !c.is_ascii_uppercase() && !c.is_ascii_digit())
                .unwrap_or(rest.len());
            let (name, after) = rest.split_at(end);
            let valid = name.starts_with(|c: char| c.is_ascii_uppercase())
                && (after.starts_with(" (") || after.starts_with(':'));
            valid.then(|| name.to_string())
        })
        .collect();
    assert!(
        names.len() > 50,
        "only {} manual element types",
        names.len()
    );
    names
}

/// A keyword literal of calinput.f's dispatch, `textpart(1)(1:n).eq.'*NAME'`. ccx matches it as
/// a prefix of the card's keyword, except when the literal ends in a blank (`'*GAP '`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Literal {
    key: String,
    exact: bool,
}

impl Literal {
    fn matches(&self, keyword: &str) -> bool {
        if self.exact {
            keyword == self.key
        } else {
            keyword.starts_with(&self.key)
        }
    }
}

fn calinput_keywords(source: &str) -> Vec<Literal> {
    let joined = join_continuation_lines(source);
    let dispatch = between(&joined, "loop: do", "check for zero-character-lines");
    let mut literals: Vec<Literal> = Vec::new();
    for (start, _) in dispatch.match_indices("textpart(1)(1:") {
        let rest = &dispatch[start + "textpart(1)(1:".len()..];
        let digits = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(0);
        let Some(rest) = rest[digits..].strip_prefix(").eq.") else {
            continue;
        };
        let Some(rest) = rest.trim_start().strip_prefix("'*") else {
            continue;
        };
        let Some(end) = rest.find('\'') else {
            continue;
        };
        let text = &rest[..end];
        let literal = Literal {
            key: format!("*{}", text.trim_end()),
            exact: text.ends_with(' '),
        };
        if digits > 0 && !literals.contains(&literal) {
            literals.push(literal);
        }
    }
    assert!(
        literals.len() > 100,
        "only {} calinput literals",
        literals.len()
    );
    literals
}

/// Appends each fixed-form continuation line (non-blank, non-zero column 6) to the line before.
fn join_continuation_lines(source: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for line in source.lines() {
        let bytes = line.as_bytes();
        let continuation = bytes.len() > 5
            && bytes[..5].iter().all(|&b| b == b' ')
            && bytes[5] != b' '
            && bytes[5] != b'0';
        match lines.last_mut() {
            Some(last) if continuation => {
                last.push(' ');
                last.push_str(line[6..].trim());
            }
            _ => lines.push(line.to_string()),
        }
    }
    lines.join("\n")
}

/// An inventory keyword and the literals a deck keyword is matched against.
struct KeywordItem {
    item: Item,
    literals: Vec<Literal>,
}

/// The manual keywords, each with the calinput literals that name it (equal, or an abbreviation
/// such as `*GEOMETRICTOLERANCE`), plus the calinput literals that name no manual keyword.
/// A manual keyword without a literal (handled outside calinput.f) is matched as a prefix.
fn keyword_items(manual: &[String], calinput: &[Literal]) -> Vec<KeywordItem> {
    let mut items: Vec<KeywordItem> = manual
        .iter()
        .map(|name| KeywordItem {
            item: Item {
                name: name.clone(),
                source: None,
            },
            literals: Vec::new(),
        })
        .collect();
    for literal in calinput {
        let owner = items
            .iter()
            .position(|k| k.item.key() == literal.key)
            .or_else(|| {
                items
                    .iter()
                    .position(|k| k.item.source.is_none() && k.item.key().starts_with(&literal.key))
            });
        match owner {
            Some(index) => items[index].literals.push(literal.clone()),
            None => items.push(KeywordItem {
                item: Item {
                    name: literal.key.clone(),
                    source: Some(CALINPUT.to_string()),
                },
                literals: vec![literal.clone()],
            }),
        }
    }
    for item in &mut items {
        if item.literals.is_empty() {
            item.literals.push(Literal {
                key: item.item.key(),
                exact: false,
            });
        }
    }
    items
}

/// A deck's keyword cards (blank-stripped, uppercase), with `*INCLUDE` files spliced in.
struct DeckCards {
    name: String,
    cards: Vec<String>,
}

fn read_decks(test_dir: &Path) -> Vec<DeckCards> {
    let mut paths: Vec<_> = std::fs::read_dir(test_dir)
        .unwrap_or_else(|e| panic!("cannot read {}: {e}", test_dir.display()))
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "inp"))
        .collect();
    paths.sort();
    paths
        .iter()
        .map(|path| {
            let mut cards = Vec::new();
            read_cards(test_dir, path, 0, &mut cards);
            DeckCards {
                name: path.file_stem().unwrap().to_string_lossy().into_owned(),
                cards,
            }
        })
        .collect()
}

/// Keyword lines start with `*` but not `**`; blanks are insignificant. `*INCLUDE` paths are
/// relative to the job directory, nested at most 9 deep.
fn read_cards(job_dir: &Path, path: &Path, depth: usize, cards: &mut Vec<String>) {
    assert!(depth < 10, "*INCLUDE nested too deep at {}", path.display());
    let bytes =
        std::fs::read(path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
    for line in String::from_utf8_lossy(&bytes).lines() {
        let line = line.trim_start();
        if !line.starts_with('*') || line.starts_with("**") {
            continue;
        }
        let card = inventory::keyword_key(line);
        if card.split(',').next() == Some("*INCLUDE") {
            let included = include_path(line);
            read_cards(job_dir, &job_dir.join(included), depth + 1, cards);
        }
        cards.push(card);
    }
}

/// The `INPUT=` file of an `*INCLUDE` line, keeping its case.
fn include_path(line: &str) -> String {
    let compact: String = line.chars().filter(|c| !c.is_whitespace()).collect();
    compact
        .split(',')
        .find_map(|field| {
            let (name, value) = field.split_once('=')?;
            name.eq_ignore_ascii_case("INPUT")
                .then(|| value.trim_matches('"').to_string())
        })
        .unwrap_or_else(|| panic!("*INCLUDE without INPUT=: {line}"))
}

/// Maps each deck's cards to inventory keywords with ccx's matching (the longest matching literal
/// wins) and collects its `*ELEMENT, TYPE=` values. Keywords and element types that are not in
/// the inventory yet are added, marked as found in the test decks. The bare `*` card is ignored.
fn summarise_decks(
    decks: &[DeckCards],
    keywords: &mut Vec<KeywordItem>,
    elements: &mut Vec<Item>,
) -> Vec<Deck> {
    decks
        .iter()
        .map(|deck| {
            let mut deck_keywords = BTreeSet::new();
            let mut deck_elements = BTreeSet::new();
            for card in &deck.cards {
                let mut fields = card.split(',');
                let keyword = fields.next().unwrap();
                if keyword == "*" {
                    continue;
                }
                let name = matching_keyword(keywords, keyword)
                    .unwrap_or_else(|| add_deck_keyword(keywords, keyword));
                if name == "*ELEMENT"
                    && let Some(label) = fields.find_map(|f| f.strip_prefix("TYPE="))
                {
                    if !elements.iter().any(|e| e.name == label) {
                        elements.push(Item {
                            name: label.to_string(),
                            source: Some(TEST_DECKS.to_string()),
                        });
                    }
                    deck_elements.insert(label.to_string());
                }
                deck_keywords.insert(name);
            }
            Deck {
                name: deck.name.clone(),
                keywords: deck_keywords.into_iter().collect(),
                elements: deck_elements.into_iter().collect(),
            }
        })
        .collect()
}

/// The inventory keyword whose longest matching literal is longest; on a tie, the
/// alphabetically first name.
fn matching_keyword(keywords: &[KeywordItem], keyword: &str) -> Option<String> {
    keywords
        .iter()
        .filter_map(|k| {
            let length = k
                .literals
                .iter()
                .filter(|l| l.matches(keyword))
                .map(|l| l.key.len())
                .max()?;
            Some((length, &k.item.name))
        })
        .max_by_key(|&(length, name)| (length, Reverse(name)))
        .map(|(_, name)| name.clone())
}

/// Adds a keyword found only in the test decks to the inventory, matched exactly.
fn add_deck_keyword(keywords: &mut Vec<KeywordItem>, keyword: &str) -> String {
    keywords.push(KeywordItem {
        item: Item {
            name: keyword.to_string(),
            source: Some(TEST_DECKS.to_string()),
        },
        literals: vec![Literal {
            key: keyword.to_string(),
            exact: true,
        }],
    });
    keyword.to_string()
}

fn quote(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn inventory_toml(inventory: &Inventory) -> String {
    let mut out = format!(
        "# Generated by tests/readme (CCX_SOURCE=<CalculiX checkout>) -- do not edit.\n\
         # Procedures, element types and keywords of CalculiX: the manual's keyword reference and\n\
         # *ELEMENT list, plus items found only in src/calinput.f or the test decks (`source`).\n\
         ccx_version = {}\n",
        quote(&inventory.ccx_version)
    );
    for (category, items) in [
        ("procedures", &inventory.procedures),
        ("elements", &inventory.elements),
        ("keywords", &inventory.keywords),
    ] {
        out += &format!("\n{category} = [\n");
        for item in items {
            let source = match &item.source {
                Some(source) => format!(", source = {}", quote(source)),
                None => String::new(),
            };
            out += &format!("  {{ name = {}{source} }},\n", quote(&item.name));
        }
        out += "]\n";
    }
    out
}

fn decks_toml(decks: &[Deck]) -> String {
    let list = |names: &[String]| {
        let quoted: Vec<String> = names.iter().map(|n| quote(n)).collect();
        format!("[{}]", quoted.join(", "))
    };
    let mut out = String::from(
        "# Generated by tests/readme (CCX_SOURCE=<CalculiX checkout>) -- do not edit.\n\
         # Keywords (inventory names, ccx's prefix matching applied) and *ELEMENT types per\n\
         # CalculiX test deck (test/*.inp, *INCLUDE files spliced in).\n\
         \n[decks]\n",
    );
    for deck in decks {
        out += &format!(
            "{} = {{ keywords = {}, elements = {} }}\n",
            quote(&deck.name),
            list(&deck.keywords),
            list(&deck.elements)
        );
    }
    out
}
