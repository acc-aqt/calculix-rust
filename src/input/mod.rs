//! Turns a deck into a typed `Deck`. Every keyword, parameter or element type not handled
//! here is a hard error naming it and its line, except the whitelist in `is_ignored`.
//! Keyword and parameter names match exactly (blank-stripped, uppercase), not by ccx's
//! prefix rule, so e.g. `*STATICXYZ` is an error rather than `*STATIC`.

mod cards;

use std::collections::BTreeSet;

use crate::error::{Error, Result};
use crate::model::{
    Deck, Dof, Element, ElementType, IsotropicElastic, Material, Model, NodeId, NodeOutput,
    NodePrint, Step, Totals,
};
use cards::{Card, DataLine};

/// Reads the deck at `path`; it and all `*INCLUDE` files are opened relative to the working
/// directory, as in ccx.
pub fn read_deck(path: &str) -> Result<Deck> {
    let mut heading = Vec::new();
    let mut seen_step = false;
    let mut cards = Vec::new();
    for card in cards::read_cards(path)? {
        match card.keyword.as_str() {
            "*HEADING" => {
                card.check_params(&[])?;
                if seen_step {
                    return Err(card.error("*HEADING is only allowed before the first *STEP"));
                }
                heading.extend(card.data.iter().map(|d| d.fields[0].clone()));
                continue;
            }
            "*STEP" => seen_step = true,
            _ => {}
        }
        if is_ignored(&card) {
            continue;
        }
        if processing_category(&card.keyword).is_none() {
            return Err(card.error(format!("unsupported keyword {}", card.keyword)));
        }
        cards.push(card);
    }
    // ccx (keystart.f) processes cards by category, keeping file order within a category.
    cards.sort_by_key(|card| processing_category(&card.keyword));
    let mut reader = DeckReader::default();
    for card in &cards {
        reader.read(card)?;
    }
    let mut deck = reader.finish()?;
    deck.heading = heading;
    Ok(deck)
}

/// Keywords skipped with their data lines because they cannot affect a v1 analysis: ccx
/// ignores them or uses them only for features (heat transfer, dynamics, fluids,
/// electromagnetics, restart files, nonlinear increment control) whose activating keywords
/// are themselves unsupported.
fn is_ignored(card: &Card) -> bool {
    match card.keyword.as_str() {
        "*"
        | "*PART"
        | "*ENDPART"
        | "*ASSEMBLY"
        | "*ENDASSEMBLY"
        | "*INSTANCE"
        | "*ENDINSTANCE"
        | "*MEMBRANE"
        | "*OUTPUT"
        | "*EXPANSION"
        | "*CONDUCTIVITY"
        | "*SPECIFICHEAT"
        | "*PHYSICALCONSTANTS"
        | "*DAMPING"
        | "*FLUIDCONSTANTS"
        | "*SPECIFICGASCONSTANT"
        | "*ELECTRICALCONDUCTIVITY"
        | "*MAGNETICPERMEABILITY"
        | "*CONTROLS" => true,
        "*RESTART" => {
            card.params.iter().any(|p| p.name == "WRITE")
                && !card.params.iter().any(|p| p.name == "READ")
        }
        _ => false,
    }
}

/// Processing order of ccx's calinput (keystart.f: NODE, ELEMENT, NSET, ELSET, SURFACE,
/// TRANSFORM, MATERIAL, ORIENTATION, ..., AMPLITUDE, ..., then the rest in file order);
/// `None` for keywords ccx-rs does not support. Gaps leave room for those categories.
fn processing_category(keyword: &str) -> Option<u8> {
    match keyword {
        "*NODE" => Some(0),
        "*ELEMENT" => Some(10),
        "*NSET" => Some(20),
        "*ELSET" => Some(30),
        "*MATERIAL" | "*ELASTIC" => Some(60),
        "*SOLIDSECTION" | "*BOUNDARY" | "*STEP" | "*STATIC" | "*CLOAD" | "*NODEPRINT"
        | "*ENDSTEP" => Some(100),
        _ => None,
    }
}

#[derive(Default)]
struct DeckReader {
    model: Model,
    model_fixed_dofs: BTreeSet<(NodeId, Dof)>,
    steps: Vec<Step>,
    open_step: Option<OpenStep>,
}

struct OpenStep {
    step: Step,
    has_procedure: bool,
}

impl DeckReader {
    fn read(&mut self, card: &Card) -> Result<()> {
        match card.keyword.as_str() {
            "*NODE" => self.read_nodes(card),
            "*ELEMENT" => self.read_elements(card),
            "*NSET" => self.read_set(card, SetKind::Node),
            "*ELSET" => self.read_set(card, SetKind::Element),
            "*MATERIAL" => self.read_material(card),
            "*ELASTIC" => self.read_elastic(card),
            "*SOLIDSECTION" => self.read_solid_section(card),
            "*BOUNDARY" => self.read_boundary(card),
            "*STEP" => self.read_step(card),
            "*STATIC" => self.read_static(card),
            "*CLOAD" => self.read_cload(card),
            "*NODEPRINT" => self.read_node_print(card),
            "*ENDSTEP" => self.read_end_step(card),
            other => unreachable!("keyword {other} passed the support check"),
        }
    }

    fn finish(self) -> Result<Deck> {
        if self.open_step.is_some() {
            return Err(Error::Model("the last *STEP has no *END STEP".into()));
        }
        if self.steps.is_empty() {
            return Err(Error::Model("the deck contains no *STEP".into()));
        }
        for element in &self.model.elements {
            let material = element.material.ok_or_else(|| {
                Error::Model(format!("element {} has no *SOLID SECTION", element.id))
            })?;
            if self.model.materials[material].elastic.is_none() {
                let name = &self.model.materials[material].name;
                return Err(Error::Model(format!("material {name} has no *ELASTIC")));
            }
        }
        Ok(Deck {
            model: self.model,
            steps: self.steps,
            heading: Vec::new(),
        })
    }

    fn read_nodes(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["NSET"])?;
        let set = card.param("NSET").map(str::to_string);
        for data in &card.data {
            let id = positive_id(data, 0)?;
            let coords = [data.real(1)?, data.real(2)?, data.real(3)?];
            if self.model.nodes.len() <= id {
                self.model.nodes.resize(id + 1, None);
            }
            self.model.nodes[id] = Some(coords);
            if let Some(set) = &set {
                self.model
                    .node_sets
                    .entry(set.clone())
                    .or_default()
                    .push(id);
            }
        }
        Ok(())
    }

    fn read_elements(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["TYPE", "ELSET"])?;
        let label = card.required_param("TYPE")?;
        let kind = ElementType::from_label(label)
            .ok_or_else(|| card.error(format!("unsupported element type {label}")))?;
        let set = card.param("ELSET").map(str::to_string);
        let mut lines = card.data.iter();
        while let Some(first) = lines.next() {
            let id = positive_id(first, 0)?;
            let mut nodes = Vec::with_capacity(kind.node_count());
            let mut current = first;
            let mut field = 1;
            while nodes.len() < kind.node_count() {
                if field >= current.fields.len() {
                    current = lines.next().ok_or_else(|| {
                        first.error(format!("element {id} needs {} nodes", kind.node_count()))
                    })?;
                    field = 0;
                    continue;
                }
                let node = positive_id(current, field)?;
                if self.model.node(node).is_none() {
                    return Err(current.error(format!("element {id} uses undefined node {node}")));
                }
                nodes.push(node);
                field += 1;
            }
            if self
                .model
                .element_index
                .insert(id, self.model.elements.len())
                .is_some()
            {
                return Err(first.error(format!("element {id} is defined twice")));
            }
            self.model.elements.push(Element {
                id,
                kind,
                nodes,
                material: None,
            });
            if let Some(set) = &set {
                self.model
                    .element_sets
                    .entry(set.clone())
                    .or_default()
                    .push(id);
            }
        }
        Ok(())
    }

    /// `*NSET`/`*ELSET` (ccx noelsets.f). Sets are ordered lists with duplicates; re-opening
    /// a set appends; a set name in a data line copies that set's current contents (a
    /// reference to the set itself is ignored).
    fn read_set(&mut self, card: &Card, kind: SetKind) -> Result<()> {
        let name_param = kind.parameter();
        card.check_params(&[name_param, "GENERATE"])?;
        let name = card.required_param(name_param)?.to_string();
        let generate = card.params.iter().any(|p| p.name == "GENERATE");
        let mut ids = Vec::new();
        for data in &card.data {
            if generate {
                ids.extend(self.generated_set_ids(data, kind, &name)?);
            } else {
                for index in 0..data.fields.len() {
                    ids.extend(self.listed_set_ids(data, index, kind, &name)?);
                }
            }
        }
        let sets = match kind {
            SetKind::Node => &mut self.model.node_sets,
            SetKind::Element => &mut self.model.element_sets,
        };
        // ccx drops a newly opened set that received no entries.
        if !ids.is_empty() || sets.contains_key(&name) {
            sets.entry(name).or_default().extend(ids);
        }
        Ok(())
    }

    /// A GENERATE line `first, last[, increment=1]`. As in ccx, `last` beyond the highest
    /// id is clamped; element ids inside the range that are not defined are skipped.
    fn generated_set_ids(&self, data: &DataLine, kind: SetKind, set: &str) -> Result<Vec<usize>> {
        let first = positive_id(data, 0)?;
        let last = data.int(1)?;
        let increment = if data.field(2).is_empty() {
            1
        } else {
            data.int(2)?
        };
        let highest = self.highest_id(kind);
        if first > highest {
            return Err(data.error(format!(
                "start value {first} of set {set} exceeds the highest {} id {highest}",
                kind.noun()
            )));
        }
        let increment = usize::try_from(increment)
            .ok()
            .filter(|&inc| inc > 0)
            .ok_or_else(|| data.error(format!("increment of set {set} must be positive")))?;
        let last = usize::try_from(last).unwrap_or(0).min(highest);
        Ok((first..=last)
            .step_by(increment)
            .filter(|&id| kind == SetKind::Node || self.model.element_index.contains_key(&id))
            .collect())
    }

    /// One field of a non-GENERATE line: an id, or else the name of a set of the same kind.
    fn listed_set_ids(
        &self,
        data: &DataLine,
        index: usize,
        kind: SetKind,
        set: &str,
    ) -> Result<Vec<usize>> {
        let field = data.field(index);
        if field.is_empty() {
            return Ok(Vec::new());
        }
        if field.parse::<i64>().is_err() {
            if field == set {
                return Ok(Vec::new());
            }
            let sets = match kind {
                SetKind::Node => &self.model.node_sets,
                SetKind::Element => &self.model.element_sets,
            };
            return sets.get(field).cloned().ok_or_else(|| {
                data.error(format!(
                    "{} set {field} has not been defined yet",
                    kind.noun()
                ))
            });
        }
        let id = positive_id(data, index)?;
        // Node ids up to the highest node id stay in the set even if undefined (ccx prints
        // them with zero results); element sets only hold defined elements.
        let defined = match kind {
            SetKind::Node => id <= self.highest_id(kind),
            SetKind::Element => self.model.element_index.contains_key(&id),
        };
        if !defined {
            return Err(data.error(format!("{} {id} in set {set} is not defined", kind.noun())));
        }
        Ok(vec![id])
    }

    fn highest_id(&self, kind: SetKind) -> usize {
        match kind {
            SetKind::Node => self.model.nodes.len().saturating_sub(1),
            SetKind::Element => self.model.element_index.keys().copied().max().unwrap_or(0),
        }
    }

    fn read_material(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["NAME"])?;
        card.expect_no_data()?;
        let name = card.required_param("NAME")?.to_string();
        if self.model.materials.iter().any(|m| m.name == name) {
            return Err(card.error(format!("material {name} is defined twice")));
        }
        self.model.materials.push(Material {
            name,
            elastic: None,
        });
        Ok(())
    }

    fn read_elastic(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["TYPE"])?;
        if let Some(kind) = card.param("TYPE")
            && !kind.starts_with("ISO")
        {
            return Err(card.error(format!("unsupported *ELASTIC TYPE={kind}")));
        }
        let material = self
            .model
            .materials
            .last_mut()
            .ok_or_else(|| card.error("*ELASTIC outside *MATERIAL"))?;
        let [data] = card.data.as_slice() else {
            return Err(card.error(
                "*ELASTIC needs exactly one data line (temperature tables are unsupported)",
            ));
        };
        let elastic = IsotropicElastic {
            youngs_modulus: data.real(0)?,
            poissons_ratio: data.real(1)?,
        };
        if elastic.youngs_modulus <= 0.0
            || elastic.poissons_ratio >= 0.5
            || elastic.poissons_ratio <= -1.0
        {
            return Err(data.error("invalid isotropic constants (need E > 0, -1 < nu < 0.5)"));
        }
        material.elastic = Some(elastic);
        Ok(())
    }

    fn read_solid_section(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["ELSET", "MATERIAL"])?;
        card.expect_no_data()?;
        let set = card.required_param("ELSET")?;
        let material_name = card.required_param("MATERIAL")?;
        let material = self
            .model
            .materials
            .iter()
            .position(|m| m.name == material_name)
            .ok_or_else(|| card.error(format!("material {material_name} is not defined")))?;
        let ids = self
            .model
            .element_sets
            .get(set)
            .ok_or_else(|| card.error(format!("element set {set} is not defined")))?;
        for id in ids {
            let index = self.model.element_index[id];
            self.model.elements[index].material = Some(material);
        }
        Ok(())
    }

    fn read_boundary(&mut self, card: &Card) -> Result<()> {
        card.check_params(&[])?;
        for data in &card.data {
            let nodes = self.target_nodes(data)?;
            let first = data.int(1)?;
            let last = if data.field(2).is_empty() {
                first
            } else {
                data.int(2)?
            };
            if data.real(3)? != 0.0 {
                return Err(data.error("non-zero prescribed displacements are not supported yet"));
            }
            if !(1..=3).contains(&first) || !(first..=3).contains(&last) {
                return Err(data.error(format!(
                    "unsupported degree of freedom range {first}..{last}"
                )));
            }
            let fixed = match &mut self.open_step {
                Some(open) => &mut open.step.fixed_dofs,
                None => &mut self.model_fixed_dofs,
            };
            for node in &nodes {
                for dof in first..=last {
                    fixed.insert((*node, dof as Dof));
                }
            }
        }
        Ok(())
    }

    fn read_step(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["INC", "INCF"])?;
        card.expect_no_data()?;
        if self.open_step.is_some() {
            return Err(card.error("*STEP inside an open step (missing *END STEP)"));
        }
        if !self.steps.is_empty() {
            return Err(card.error("multiple steps are not supported yet"));
        }
        let step = Step {
            time_period: 1.0,
            fixed_dofs: self.model_fixed_dofs.clone(),
            ..Step::default()
        };
        self.open_step = Some(OpenStep {
            step,
            has_procedure: false,
        });
        Ok(())
    }

    fn read_static(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["SOLVER"])?;
        let open = step_of(&mut self.open_step, card)?;
        if let Some(data) = card.data.first() {
            let period = data.real(1)?;
            if period > 0.0 {
                open.step.time_period = period;
            }
        }
        open.has_procedure = true;
        Ok(())
    }

    fn read_cload(&mut self, card: &Card) -> Result<()> {
        card.check_params(&[])?;
        let mut loads = Vec::new();
        for data in &card.data {
            let nodes = self.target_nodes(data)?;
            let dof = data.int(1)?;
            if !(1..=3).contains(&dof) {
                return Err(data.error(format!("unsupported degree of freedom {dof}")));
            }
            let value = data.real(2)?;
            loads.extend(nodes.into_iter().map(|node| ((node, dof as Dof), value)));
        }
        let open = step_of(&mut self.open_step, card)?;
        for (key, value) in loads {
            // Within one step a repeated (node, dof) load adds (ccx forcadd.f).
            *open.step.concentrated_loads.entry(key).or_insert(0.0) += value;
        }
        Ok(())
    }

    fn read_node_print(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["NSET", "TOTALS"])?;
        let set = card.required_param("NSET")?.to_string();
        if !self.model.node_sets.contains_key(&set) {
            return Err(card.error(format!("node set {set} is not defined")));
        }
        let totals = match card.param("TOTALS") {
            None | Some("NO") => Totals::No,
            Some("YES") => Totals::Yes,
            Some("ONLY") => Totals::Only,
            Some(other) => return Err(card.error(format!("unsupported TOTALS={other}"))),
        };
        let mut prints = Vec::new();
        for data in &card.data {
            for label in data.fields.iter().filter(|f| !f.is_empty()) {
                let output = match label.as_str() {
                    "U" => NodeOutput::Displacement,
                    "RF" => NodeOutput::ReactionForce,
                    other => {
                        return Err(data.error(format!("unsupported *NODE PRINT output {other}")));
                    }
                };
                prints.push(NodePrint {
                    set: set.clone(),
                    output,
                    totals,
                });
            }
        }
        step_of(&mut self.open_step, card)?
            .step
            .node_prints
            .extend(prints);
        Ok(())
    }

    fn read_end_step(&mut self, card: &Card) -> Result<()> {
        card.check_params(&[])?;
        card.expect_no_data()?;
        let open = self
            .open_step
            .take()
            .ok_or_else(|| card.error("*END STEP without *STEP"))?;
        if !open.has_procedure {
            return Err(card.error("step has no procedure (only *STATIC is supported)"));
        }
        self.steps.push(open.step);
        Ok(())
    }

    /// Field 1 of a load/BC line: a node number, or else a node set name.
    fn target_nodes(&self, data: &DataLine) -> Result<Vec<NodeId>> {
        let field = data.field(0);
        if let Ok(id) = field.parse::<usize>() {
            if self.model.node(id).is_none() {
                return Err(data.error(format!("node {id} is not defined")));
            }
            return Ok(vec![id]);
        }
        self.model
            .node_sets
            .get(field)
            .cloned()
            .ok_or_else(|| data.error(format!("node set {field} is not defined")))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SetKind {
    Node,
    Element,
}

impl SetKind {
    fn parameter(self) -> &'static str {
        match self {
            SetKind::Node => "NSET",
            SetKind::Element => "ELSET",
        }
    }

    fn noun(self) -> &'static str {
        match self {
            SetKind::Node => "node",
            SetKind::Element => "element",
        }
    }
}

fn step_of<'a>(open_step: &'a mut Option<OpenStep>, card: &Card) -> Result<&'a mut OpenStep> {
    open_step
        .as_mut()
        .ok_or_else(|| card.error(format!("{} is only allowed inside a *STEP", card.keyword)))
}

fn positive_id(data: &DataLine, index: usize) -> Result<usize> {
    let value = data.int(index)?;
    usize::try_from(value)
        .ok()
        .filter(|&id| id > 0)
        .ok_or_else(|| {
            data.error(format!(
                "field {} must be a positive id, got {value}",
                index + 1
            ))
        })
}
