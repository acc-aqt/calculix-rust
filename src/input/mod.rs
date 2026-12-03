//! Turns a deck into a typed `Deck`. Every keyword, parameter or element type not handled
//! here is a hard error naming it and its line.

mod cards;

use std::collections::BTreeSet;

use crate::error::{Error, Result};
use crate::material;
use crate::model::{
    Deck, Dof, Elastic, Element, ElementOutput, ElementPrint, ElementType, IsotropicElastic,
    Material, Model, NodeId, NodeOutput, NodePrint, Orientation, PrintRequest, Step, Totals,
};
use cards::{Card, DataLine};

pub fn read_deck(text: &str) -> Result<Deck> {
    let mut cards = cards::split_cards(text)?;
    for card in &cards {
        if processing_category(&card.keyword).is_none() {
            return Err(card.error(format!("unsupported keyword {}", card.keyword)));
        }
    }
    // ccx (keystart.f) processes cards by category, keeping file order within a category.
    cards.sort_by_key(|card| processing_category(&card.keyword));
    let mut reader = DeckReader::default();
    for card in &cards {
        reader.read(card)?;
    }
    reader.finish()
}

/// Processing order of ccx's calinput; `None` for keywords ccx-rs does not support.
fn processing_category(keyword: &str) -> Option<u8> {
    match keyword {
        "*NODE" => Some(0),
        "*ELEMENT" => Some(1),
        "*NSET" => Some(2),
        "*MATERIAL" | "*ELASTIC" => Some(3),
        "*ORIENTATION" => Some(4),
        "*SOLIDSECTION" | "*BOUNDARY" | "*STEP" | "*STATIC" | "*CLOAD" | "*NODEPRINT"
        | "*ELPRINT" | "*ENDSTEP" => Some(5),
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
            "*NSET" => self.read_node_set(card),
            "*MATERIAL" => self.read_material(card),
            "*ELASTIC" => self.read_elastic(card),
            "*ORIENTATION" => self.read_orientation(card),
            "*SOLIDSECTION" => self.read_solid_section(card),
            "*BOUNDARY" => self.read_boundary(card),
            "*STEP" => self.read_step(card),
            "*STATIC" => self.read_static(card),
            "*CLOAD" => self.read_cload(card),
            "*NODEPRINT" => self.read_node_print(card),
            "*ELPRINT" => self.read_element_print(card),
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
                orientation: None,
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

    fn read_node_set(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["NSET"])?;
        let name = card.required_param("NSET")?.to_string();
        let mut ids = Vec::new();
        for data in &card.data {
            for index in 0..data.fields.len() {
                let id = positive_id(data, index)?;
                if self.model.node(id).is_none() {
                    return Err(data.error(format!("node {id} in set {name} is not defined")));
                }
                ids.push(id);
            }
        }
        self.model.node_sets.entry(name).or_default().extend(ids);
        Ok(())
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
        let elastic = match card.param("TYPE") {
            None => read_isotropic(card)?,
            Some(kind) if kind.starts_with("ISO") => read_isotropic(card)?,
            Some("ORTHO") => Elastic::Orthotropic(read_nine_constants(card)?),
            Some("ENGINEERINGCONSTANTS") => {
                Elastic::Orthotropic(material::engineering_constants(read_nine_constants(card)?))
            }
            Some(kind) => return Err(card.error(format!("unsupported *ELASTIC TYPE={kind}"))),
        };
        let material = self
            .model
            .materials
            .last_mut()
            .ok_or_else(|| card.error("*ELASTIC outside *MATERIAL"))?;
        material.elastic = Some(elastic);
        Ok(())
    }

    /// `*ORIENTATION, NAME=, SYSTEM=R`: points a and b on local axes 1 and 2, then an
    /// optional line `axis, angle` for an extra rotation about that local axis.
    fn read_orientation(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["NAME", "SYSTEM", "DEFINITION"])?;
        let name = card.required_param("NAME")?.to_string();
        if let Some(system) = card.param("SYSTEM")
            && !system.starts_with('R')
        {
            return Err(card.error(format!("unsupported *ORIENTATION SYSTEM={system}")));
        }
        if card.param("DEFINITION").is_some_and(|d| d != "COORDINATES") {
            return Err(card.error("only DEFINITION=COORDINATES is supported"));
        }
        if self.model.orientations.iter().any(|o| o.name == name) {
            return Err(card.error(format!("orientation {name} is defined twice")));
        }
        let (points, rotation) = match card.data.as_slice() {
            [points] => (points, None),
            [points, rotation] => (points, Some(rotation)),
            _ => return Err(card.error("*ORIENTATION needs one or two data lines")),
        };
        let a = [points.real(0)?, points.real(1)?, points.real(2)?];
        let b = [points.real(3)?, points.real(4)?, points.real(5)?];
        let mut axes = material::rectangular_axes(a, b).ok_or_else(|| {
            points.error("orientation points a and b must be non-zero and not parallel")
        })?;
        if let Some(line) = rotation {
            let axis = line.int(0)?;
            if !(1..=3).contains(&axis) {
                return Err(line.error(format!("rotation axis must be 1, 2 or 3, got {axis}")));
            }
            axes = material::rotate_about_local_axis(&axes, axis as usize - 1, line.real(1)?);
        }
        self.model.orientations.push(Orientation { name, axes });
        Ok(())
    }

    fn read_solid_section(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["ELSET", "MATERIAL", "ORIENTATION"])?;
        card.expect_no_data()?;
        let orientation = match card.param("ORIENTATION") {
            None => None,
            Some(name) => Some(
                self.model
                    .orientations
                    .iter()
                    .position(|o| o.name == name)
                    .ok_or_else(|| card.error(format!("orientation {name} is not defined")))?,
            ),
        };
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
            let element = &mut self.model.elements[self.model.element_index[id]];
            element.material = Some(material);
            element.orientation = orientation;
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
        card.check_params(&[])?;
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
        card.check_params(&[])?;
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
                prints.push(PrintRequest::Node(NodePrint {
                    set: set.clone(),
                    output,
                    totals,
                }));
            }
        }
        step_of(&mut self.open_step, card)?
            .step
            .prints
            .extend(prints);
        Ok(())
    }

    fn read_element_print(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["ELSET", "GLOBAL"])?;
        let set = card.required_param("ELSET")?.to_string();
        if !self.model.element_sets.contains_key(&set) {
            return Err(card.error(format!("element set {set} is not defined")));
        }
        // ccx elprints.f defaults to the material axes of oriented elements.
        let global = match card.param("GLOBAL") {
            None | Some("NO") => false,
            Some("YES") => true,
            Some(other) => return Err(card.error(format!("unsupported GLOBAL={other}"))),
        };
        let mut prints = Vec::new();
        for data in &card.data {
            for label in data.fields.iter().filter(|f| !f.is_empty()) {
                let output = match label.as_str() {
                    "S" => ElementOutput::Stress,
                    "E" => ElementOutput::Strain,
                    other => {
                        return Err(data.error(format!("unsupported *EL PRINT output {other}")));
                    }
                };
                prints.push(PrintRequest::Element(ElementPrint {
                    set: set.clone(),
                    output,
                    global,
                }));
            }
        }
        step_of(&mut self.open_step, card)?
            .step
            .prints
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

/// `*ELASTIC` (TYPE=ISO): one line `E, nu[, T]`.
fn read_isotropic(card: &Card) -> Result<Elastic> {
    let [data] = card.data.as_slice() else {
        return Err(
            card.error("*ELASTIC needs exactly one data line (temperature tables are unsupported)")
        );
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
    Ok(Elastic::Isotropic(elastic))
}

/// `*ELASTIC, TYPE=ORTHO | ENGINEERING CONSTANTS` (ccx elastics.f): eight constants on the
/// first line, the ninth and an optional temperature on the second.
fn read_nine_constants(card: &Card) -> Result<[f64; 9]> {
    let [first, second] = card.data.as_slice() else {
        return Err(card.error(
            "*ELASTIC needs exactly two data lines for nine constants \
             (temperature tables are unsupported)",
        ));
    };
    if first.fields.len() > 8 || second.fields.len() > 2 {
        return Err(first.error("expected 8 constants on the first line and the 9th on the next"));
    }
    let mut values = [0.0; 9];
    for (index, value) in values[..8].iter_mut().enumerate() {
        *value = first.real(index)?;
    }
    values[8] = second.real(0)?;
    Ok(values)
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
