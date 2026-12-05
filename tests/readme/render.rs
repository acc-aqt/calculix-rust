//! Renders the migration-status region from the library tables and the checked-in data files.

use std::fmt;

use ccx_rs::{ElementType, Handling, KEYWORDS};

use crate::decks::{self, Deck};
use crate::inventory::{Inventory, Item, keyword_key};
use crate::notes::{self, Notes};

pub struct Inputs {
    pub inventory: Inventory,
    pub decks: Vec<Deck>,
    pub classification: Classification,
    pub notes: Notes,
    /// The inventory tables, built from `inventory` and `notes`.
    pub tables: Tables,
}

impl Inputs {
    pub fn load() -> Self {
        let inventory = Inventory::load();
        let notes = Notes::load();
        Inputs {
            tables: Tables::new(&inventory, &notes),
            inventory,
            decks: decks::load(),
            classification: Classification::load(),
            notes,
        }
    }
}

/// tests/suite/classification.txt: every CalculiX test deck and whether ccx-rs runs it.
pub struct Classification {
    pub decks: Vec<String>,
    pub in_scope: usize,
}

impl Classification {
    const PATH: &str = "tests/suite/classification.txt";

    fn load() -> Self {
        let mut decks = Vec::new();
        let mut in_scope = 0;
        for line in crate::read(Self::PATH).lines() {
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let mut fields = line.split('\t');
            decks.push(fields.next().unwrap().to_string());
            if fields.next() == Some("in-scope") {
                in_scope += 1;
            }
        }
        Classification { decks, in_scope }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Supported,
    Partial,
    AcceptedNoEffect,
    NotSupported,
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Status::Supported => "Supported",
            Status::Partial => "Partial",
            Status::AcceptedNoEffect => "Accepted (no effect)",
            Status::NotSupported => "Not supported",
        })
    }
}

impl Status {
    /// Supported, fully or partially.
    pub fn is_supported(self) -> bool {
        matches!(self, Status::Supported | Status::Partial)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Procedure,
    Element,
    Keyword,
}

/// One line of an inventory table. `source` is set for items missing from the manual's lists;
/// `partial` when the notes file marks the item partial.
#[derive(Debug, Clone)]
pub struct Row {
    pub kind: Kind,
    pub name: String,
    pub source: Option<String>,
    pub partial: bool,
}

impl Row {
    fn new(kind: Kind, item: &Item, notes: &Notes) -> Self {
        Row {
            kind,
            name: item.name.clone(),
            source: item.source.clone(),
            partial: notes.items.get(&item.name).is_some_and(|n| n.partial),
        }
    }

    /// Handled keywords and element types are Supported, or Partial if the notes say so;
    /// skipped keywords are Accepted (no effect); anything else is Not supported. A procedure
    /// follows the keyword rule.
    pub fn status(&self) -> Status {
        let status = match self.kind {
            Kind::Element => element_status(&self.name),
            Kind::Procedure | Kind::Keyword => keyword_status(&keyword_key(&self.name)),
        };
        match status {
            Status::Supported if self.partial => Status::Partial,
            status => status,
        }
    }
}

fn keyword_status(key: &str) -> Status {
    match KEYWORDS.iter().find(|k| k.name == key).map(|k| k.handling) {
        Some(Handling::Ordered { .. } | Handling::BeforeOrdering) => Status::Supported,
        Some(Handling::Skipped | Handling::SkippedIf(_)) => Status::AcceptedNoEffect,
        None => Status::NotSupported,
    }
}

fn element_status(label: &str) -> Status {
    match ElementType::from_label(label) {
        Some(_) => Status::Supported,
        None => Status::NotSupported,
    }
}

/// A column of the inventory tables: its header and how to fill a cell.
pub struct Column<'a> {
    pub header: &'static str,
    pub cell: Box<dyn Fn(&Row) -> String + 'a>,
}

impl<'a> Column<'a> {
    pub fn new(header: &'static str, cell: impl Fn(&Row) -> String + 'a) -> Self {
        Column {
            header,
            cell: Box::new(cell),
        }
    }
}

fn columns(inputs: &Inputs) -> Vec<Column<'_>> {
    let mut columns = vec![
        Column::new("Name", name_cell),
        Column::new("Status", |row| row.status().to_string()),
    ];
    columns.extend(notes::columns(inputs));
    columns.extend(decks::columns(inputs));
    columns
}

fn name_cell(row: &Row) -> String {
    let marker = if row.source.is_some() { " †" } else { "" };
    format!("`{}`{marker}", row.name)
}

pub struct Tables {
    pub procedures: Vec<Row>,
    pub elements: Vec<Row>,
    pub keywords: Vec<Row>,
}

impl Tables {
    /// The inventory rows, plus keywords that ccx-rs skips but CalculiX does not know (hidden
    /// entries excepted), each table sorted by name.
    pub fn new(inventory: &Inventory, notes: &Notes) -> Self {
        let rows = |kind, items: &[Item]| -> Vec<Row> {
            items
                .iter()
                .map(|item| Row::new(kind, item, notes))
                .collect()
        };
        let mut keywords = rows(Kind::Keyword, &inventory.keywords);
        let known: Vec<String> = inventory.keywords.iter().map(Item::key).collect();
        let ccx_rs_only = KEYWORDS
            .iter()
            .filter(|k| !k.hidden && !known.contains(&keyword_key(k.name)))
            .map(|k| Item {
                name: k.name.to_string(),
                source: Some("ccx-rs".to_string()),
            });
        keywords.extend(ccx_rs_only.map(|item| Row::new(Kind::Keyword, &item, notes)));
        let mut tables = Tables {
            procedures: rows(Kind::Procedure, &inventory.procedures),
            elements: rows(Kind::Element, &inventory.elements),
            keywords,
        };
        for table in [
            &mut tables.procedures,
            &mut tables.elements,
            &mut tables.keywords,
        ] {
            table.sort_by(|a, b| a.name.cmp(&b.name));
        }
        tables
    }

    pub fn rows(&self) -> impl Iterator<Item = &Row> {
        self.procedures
            .iter()
            .chain(&self.elements)
            .chain(&self.keywords)
    }
}

/// The whole generated region, markers included.
pub fn region(inputs: &Inputs) -> String {
    let tables = &inputs.tables;
    let columns = columns(inputs);
    let mut out = String::from("## Migration status\n\n");
    out += &headline(&inputs.classification, tables);
    out += "### Analysis procedures\n\n";
    out += &table(&tables.procedures, &columns);
    out += &details("Element types", &tables.elements, &columns);
    out += &details("Keywords", &tables.keywords, &columns);
    out += &notes::differences_section(&inputs.notes);
    out += &footnote(inputs);
    crate::wrap_region(&out)
}

fn headline(classification: &Classification, tables: &Tables) -> String {
    let total = classification.decks.len();
    let in_scope = classification.in_scope;
    let accepted = count(&tables.keywords, Status::AcceptedNoEffect);
    let partial = tables
        .rows()
        .filter(|row| row.status() == Status::Partial)
        .count();
    format!(
        "**{in_scope} of {total} CalculiX test decks** ({:.1}%) are in scope: ccx-rs runs them and \
         their output is compared with ccx 2.24.\n\n\
         Supported: {} of {} analysis procedures, {} of {} element types and {} of {} keywords \
         ({partial} of these items partially; {accepted} more keywords are accepted but have no \
         effect).\n\n",
        100.0 * in_scope as f64 / total as f64,
        supported(&tables.procedures),
        tables.procedures.len(),
        supported(&tables.elements),
        tables.elements.len(),
        supported(&tables.keywords),
        tables.keywords.len(),
    )
}

fn count(rows: &[Row], status: Status) -> usize {
    rows.iter().filter(|row| row.status() == status).count()
}

/// Rows that are Supported or Partial.
fn supported(rows: &[Row]) -> usize {
    rows.iter()
        .filter(|row| row.status().is_supported())
        .count()
}

fn table(rows: &[Row], columns: &[Column]) -> String {
    let line = |cells: Vec<String>| format!("| {} |\n", cells.join(" | "));
    let mut out = line(columns.iter().map(|c| c.header.to_string()).collect());
    out += &line(columns.iter().map(|_| "---".to_string()).collect());
    for row in rows {
        out += &line(columns.iter().map(|c| (c.cell)(row)).collect());
    }
    out + "\n"
}

fn details(title: &str, rows: &[Row], columns: &[Column]) -> String {
    format!(
        "<details>\n<summary>{title}: {} of {} supported</summary>\n\n{}</details>\n\n",
        supported(rows),
        rows.len(),
        table(rows, columns)
    )
}

fn footnote(inputs: &Inputs) -> String {
    format!(
        "The inventory comes from the manual (doc/CalculiX.tex) of the CalculiX {}, cross-checked \
         against its keyword parser (src/calinput.f) and test decks. That version is newer than \
         ccx 2.24, the baseline for ccx-rs's behaviour and accuracy. † marks items missing from \
         the manual's lists: keywords found only in calinput.f or in the test decks, element types \
         found only in the test decks, and Abaqus-style cards that ccx-rs skips. {}\n\n",
        inputs.inventory.ccx_version,
        decks::FOOTNOTE
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(kind: Kind, name: &str, partial: bool) -> Row {
        Row {
            kind,
            name: name.to_string(),
            source: None,
            partial,
        }
    }

    #[test]
    fn headline_counts_partial_items_of_every_table() {
        let tables = Tables {
            procedures: vec![row(Kind::Procedure, "*STATIC", true)],
            elements: vec![
                row(Kind::Element, "C3D8", true),
                row(Kind::Element, "S8R", false),
            ],
            keywords: vec![
                row(Kind::Keyword, "*STATIC", true),
                row(Kind::Keyword, "*NODE", false),
                row(Kind::Keyword, "*PART", false),
            ],
        };
        let classification = Classification {
            decks: vec!["a".to_string(), "b".to_string()],
            in_scope: 1,
        };
        let text = headline(&classification, &tables);
        assert!(
            text.contains(
                "Supported: 1 of 1 analysis procedures, 1 of 2 element types and 2 of 3 keywords \
                 (3 of these items partially; 1 more keywords are accepted but have no effect)."
            ),
            "{text}"
        );
    }
}
