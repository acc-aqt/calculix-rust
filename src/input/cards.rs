//! Splits a deck into keyword cards following ccx's line conventions (readinput.c,
//! splitline.f): blanks are stripped everywhere, `**` lines and empty lines are skipped,
//! text is uppercased, fields are comma separated.

use crate::error::{Error, Result};

#[derive(Debug, Clone)]
pub struct Card {
    /// Keyword without blanks, uppercase, e.g. `*NODEPRINT`.
    pub keyword: String,
    pub params: Vec<Param>,
    pub data: Vec<DataLine>,
    pub line: usize,
    /// The stripped keyword line, for error messages.
    pub text: String,
}

#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub value: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DataLine {
    pub line: usize,
    pub fields: Vec<String>,
}

pub fn split_cards(text: &str) -> Result<Vec<Card>> {
    let mut cards: Vec<Card> = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let stripped: String = raw
            .chars()
            .filter(|c| !matches!(c, ' ' | '\t' | '\r'))
            .collect();
        if stripped.is_empty() || stripped.starts_with("**") {
            continue;
        }
        let stripped = stripped.to_uppercase();
        let fields: Vec<String> = split_fields(&stripped);
        if stripped.starts_with('*') {
            let params = fields[1..]
                .iter()
                .map(|f| match f.split_once('=') {
                    Some((name, value)) => Param {
                        name: name.to_string(),
                        value: Some(value.to_string()),
                    },
                    None => Param {
                        name: f.clone(),
                        value: None,
                    },
                })
                .collect();
            cards.push(Card {
                keyword: fields[0].clone(),
                params,
                data: Vec::new(),
                line,
                text: stripped,
            });
        } else {
            let card = cards.last_mut().ok_or_else(|| {
                Error::input(line, &stripped, "data line before the first keyword")
            })?;
            card.data.push(DataLine { line, fields });
        }
    }
    Ok(cards)
}

/// A trailing comma does not create an empty field; inner empty fields are kept.
fn split_fields(line: &str) -> Vec<String> {
    let mut fields: Vec<String> = line.split(',').map(str::to_string).collect();
    while fields.len() > 1 && fields.last().is_some_and(String::is_empty) {
        fields.pop();
    }
    fields
}

impl Card {
    pub fn error(&self, message: impl Into<String>) -> Error {
        Error::input(self.line, &self.text, message)
    }

    /// Fails on any parameter not in `allowed`.
    pub fn check_params(&self, allowed: &[&str]) -> Result<()> {
        match self
            .params
            .iter()
            .find(|p| !allowed.contains(&p.name.as_str()))
        {
            Some(p) => Err(self.error(format!(
                "unsupported parameter {} on {}",
                p.name, self.keyword
            ))),
            None => Ok(()),
        }
    }

    pub fn param(&self, name: &str) -> Option<&str> {
        self.params
            .iter()
            .find(|p| p.name == name)
            .and_then(|p| p.value.as_deref())
    }

    pub fn required_param(&self, name: &str) -> Result<&str> {
        self.param(name)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| self.error(format!("{} requires {name}=", self.keyword)))
    }

    pub fn expect_no_data(&self) -> Result<()> {
        match self.data.first() {
            Some(d) => Err(Error::input(
                d.line,
                &d.fields.join(","),
                format!("unexpected data line for {}", self.keyword),
            )),
            None => Ok(()),
        }
    }
}

impl DataLine {
    pub fn error(&self, message: impl Into<String>) -> Error {
        Error::input(self.line, &self.fields.join(","), message)
    }

    pub fn field(&self, index: usize) -> &str {
        self.fields.get(index).map_or("", String::as_str)
    }

    /// Fortran `i10` semantics: blank reads as 0.
    pub fn int(&self, index: usize) -> Result<i64> {
        let text = self.field(index);
        if text.is_empty() {
            return Ok(0);
        }
        text.parse()
            .map_err(|_| self.error(format!("field {} is not an integer: {text}", index + 1)))
    }

    /// Fortran `f20.0` semantics: blank reads as 0, `D` exponents and a missing exponent
    /// letter (`1.5-3`) are accepted.
    pub fn real(&self, index: usize) -> Result<f64> {
        let text = self.field(index);
        parse_fortran_real(text)
            .ok_or_else(|| self.error(format!("field {} is not a number: {text}", index + 1)))
    }
}

fn parse_fortran_real(text: &str) -> Option<f64> {
    if text.is_empty() {
        return Some(0.0);
    }
    let text = text.replace(['D', 'd'], "E");
    if let Ok(value) = text.parse() {
        return Some(value);
    }
    let split = text
        .rfind(['+', '-'])
        .filter(|&p| p > 0 && !text[..p].ends_with('E'))?;
    format!("{}E{}", &text[..split], &text[split..])
        .parse()
        .ok()
}
