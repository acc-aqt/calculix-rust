//! docs/ccx-decks.toml: the keywords and element types each CalculiX test deck uses, generated
//! by the `CCX_SOURCE` refresh so that no CalculiX checkout is needed afterwards.

use crate::render::{Column, Inputs};

pub const PATH: &str = "docs/ccx-decks.toml";

/// One test deck. Keywords are inventory item names (ccx's prefix matching already applied);
/// element types are `*ELEMENT, TYPE=` values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deck {
    pub name: String,
    pub keywords: Vec<String>,
    pub elements: Vec<String>,
}

pub fn load() -> Vec<Deck> {
    let table: toml::Table = crate::read(PATH)
        .parse()
        .unwrap_or_else(|e| panic!("{PATH} is not valid TOML: {e}"));
    let strings = |value: &toml::Value| -> Vec<String> {
        value
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap().to_string())
            .collect()
    };
    let decks = table["decks"].as_table().expect("[decks] table");
    decks
        .iter()
        .map(|(name, deck)| Deck {
            name: name.clone(),
            keywords: strings(&deck["keywords"]),
            elements: strings(&deck["elements"]),
        })
        .collect()
}

/// The deck-count columns of the inventory tables.
pub fn columns(_inputs: &Inputs) -> Vec<Column<'_>> {
    Vec::new()
}
