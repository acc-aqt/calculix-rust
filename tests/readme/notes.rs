//! docs/ccx-notes.toml: hand-written item notes, behaviour differences and report-only entries,
//! shared with bench/report.py. The file's header comment documents its shape.

use std::collections::BTreeMap;

use crate::render::{Column, Inputs};

pub const PATH: &str = "docs/ccx-notes.toml";

/// Where an entry is rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Render {
    Readme,
    Report,
}

#[derive(Debug, Clone)]
pub struct ItemNote {
    pub note: String,
    pub partial: bool,
}

#[derive(Debug, Clone)]
pub struct Difference {
    pub render: Vec<Render>,
    pub what: String,
    pub ccx: String,
    pub ccx_rs: String,
    pub why: String,
}

#[derive(Debug)]
pub struct Notes {
    /// Keyed by inventory item name as the tables show it.
    pub items: BTreeMap<String, ItemNote>,
    pub differences: Vec<Difference>,
}

impl Notes {
    pub fn load() -> Self {
        let table = crate::read_toml(PATH);
        check_keys(
            &table,
            "the top level",
            &[
                "items",
                "differences",
                "tolerance_decisions",
                "comparison_notes",
                "dev_vs_2_24",
            ],
        );
        // Rendered only by bench/report.py; checked here so a typo fails `cargo test`.
        for report_only in ["tolerance_decisions", "comparison_notes", "dev_vs_2_24"] {
            entries(&table, report_only, &["render", "title", "text"], |entry| {
                render(entry);
                string(entry, "title");
                string(entry, "text");
            });
        }
        let items = table["items"].as_table().expect("[items] table");
        Notes {
            items: items
                .iter()
                .map(|(name, entry)| (name.clone(), item_note(name, entry)))
                .collect(),
            differences: entries(
                &table,
                "differences",
                &["render", "what", "ccx", "ccx_rs", "why"],
                |e| Difference {
                    render: render(e),
                    what: string(e, "what"),
                    ccx: string(e, "ccx"),
                    ccx_rs: string(e, "ccx_rs"),
                    why: string(e, "why"),
                },
            ),
        }
    }
}

fn item_note(name: &str, entry: &toml::Value) -> ItemNote {
    let entry = entry
        .as_table()
        .unwrap_or_else(|| panic!("{PATH}: [items.\"{name}\"] must be a table"));
    check_keys(entry, name, &["note", "partial"]);
    ItemNote {
        note: string(entry, "note"),
        partial: entry
            .get("partial")
            .map(|p| p.as_bool().expect("partial must be true or false"))
            .unwrap_or(false),
    }
}

/// The array of tables `name`, each checked to have only `fields` and passed to `read`.
fn entries<T>(
    table: &toml::Table,
    name: &str,
    fields: &[&str],
    read: impl Fn(&toml::Table) -> T,
) -> Vec<T> {
    let array = table[name]
        .as_array()
        .unwrap_or_else(|| panic!("{PATH}: `{name}` must be an array of tables"));
    array
        .iter()
        .map(|entry| entry.as_table().expect("array of tables"))
        .map(|entry| {
            check_keys(entry, name, fields);
            read(entry)
        })
        .collect()
}

fn render(entry: &toml::Table) -> Vec<Render> {
    let tags = entry["render"].as_array().expect("render must be an array");
    tags.iter()
        .map(|tag| match tag.as_str() {
            Some("readme") => Render::Readme,
            Some("report") => Render::Report,
            other => panic!("{PATH}: render tag {other:?} is not \"readme\" or \"report\""),
        })
        .collect()
}

fn string(entry: &toml::Table, key: &str) -> String {
    entry
        .get(key)
        .and_then(toml::Value::as_str)
        .unwrap_or_else(|| panic!("{PATH}: missing string `{key}` in {entry:?}"))
        .to_string()
}

fn check_keys(table: &toml::Table, context: &str, allowed: &[&str]) {
    if let Some(key) = table.keys().find(|k| !allowed.contains(&k.as_str())) {
        panic!("{PATH}: unknown key `{key}` in {context} (allowed: {allowed:?})");
    }
}

/// The Note column of the inventory tables.
pub fn columns(inputs: &Inputs) -> Vec<Column<'_>> {
    vec![Column::new("Note", |row| {
        inputs
            .notes
            .items
            .get(&row.name)
            .map(|n| markdown(&n.note))
            .unwrap_or_default()
    })]
}

/// The behaviour-differences table: the differences tagged `readme`.
pub fn differences_section(notes: &Notes) -> String {
    let mut out = String::from(
        "### Behaviour differences from ccx 2.24\n\n\
         | What | ccx 2.24 | ccx-rs | Why |\n| --- | --- | --- | --- |\n",
    );
    for d in notes
        .differences
        .iter()
        .filter(|d| d.render.contains(&Render::Readme))
    {
        let cells = [&d.what, &d.ccx, &d.ccx_rs, &d.why].map(|text| markdown(text));
        out += &format!("| {} |\n", cells.join(" | "));
    }
    out + "\n"
}

/// Escapes the characters that would turn plain text into emphasis or a cell break.
fn markdown(text: &str) -> String {
    text.replace('*', "\\*").replace('|', "\\|")
}
