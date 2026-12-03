//! Turns a deck into a typed `Deck`. Every keyword, parameter or element type not handled
//! here is a hard error naming it and its line.

mod cards;

use std::collections::BTreeSet;

use crate::error::{Error, Result};
use crate::model::{
    Deck, Dof, Element, ElementId, ElementOutput, ElementPrint, ElementType, IsotropicElastic,
    Material, Model, NodeId, NodeOutput, NodePrint, PrintRequest, Step, Totals,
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
        "*SURFACE" => Some(3),
        "*MATERIAL" | "*ELASTIC" | "*DENSITY" => Some(4),
        "*SOLIDSECTION" | "*BOUNDARY" | "*STEP" | "*STATIC" | "*CLOAD" | "*DLOAD"
        | "*NODEPRINT" | "*ELPRINT" | "*ENDSTEP" => Some(5),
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
            "*SURFACE" => self.read_surface(card),
            "*MATERIAL" => self.read_material(card),
            "*ELASTIC" => self.read_elastic(card),
            "*DENSITY" => self.read_density(card),
            "*SOLIDSECTION" => self.read_solid_section(card),
            "*BOUNDARY" => self.read_boundary(card),
            "*STEP" => self.read_step(card),
            "*STATIC" => self.read_static(card),
            "*CLOAD" => self.read_cload(card),
            "*DLOAD" => self.read_dload(card),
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
        for id in self.steps.iter().flat_map(|step| step.gravity.keys()) {
            let element = &self.model.elements[self.model.element_index[id]];
            let material = &self.model.materials[element.material.expect("checked above")];
            if material.density.is_none() {
                return Err(Error::Model(format!(
                    "element {id} has a GRAV load but material {} has no *DENSITY",
                    material.name
                )));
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

    fn read_surface(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["NAME", "TYPE"])?;
        let name = card.required_param("NAME")?.to_string();
        if let Some(kind) = card.param("TYPE")
            && kind != "ELEMENT"
        {
            return Err(card.error(format!("unsupported *SURFACE TYPE={kind}")));
        }
        let mut faces = Vec::new();
        for data in &card.data {
            let label = data.field(1);
            let face = label
                .strip_prefix('S')
                .and_then(|digit| digit.parse::<usize>().ok())
                .ok_or_else(|| data.error(format!("unsupported surface face label {label}")))?;
            for id in self.target_elements(data)? {
                self.check_face(data, id, face)?;
                faces.push((id, face));
            }
        }
        // A repeated *SURFACE with the same name extends it (ccx surfaces.f).
        self.model.surfaces.entry(name).or_default().extend(faces);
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
            density: None,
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

    fn read_density(&mut self, card: &Card) -> Result<()> {
        card.check_params(&[])?;
        let material = self
            .model
            .materials
            .last_mut()
            .ok_or_else(|| card.error("*DENSITY outside *MATERIAL"))?;
        let [data] = card.data.as_slice() else {
            return Err(card.error(
                "*DENSITY needs exactly one data line (temperature tables are unsupported)",
            ));
        };
        if !data.field(1).is_empty() {
            return Err(data.error("temperature-dependent density is not supported"));
        }
        material.density = Some(data.real(0)?);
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

    fn read_dload(&mut self, card: &Card) -> Result<()> {
        card.check_params(&[])?;
        let mut pressures = Vec::new();
        let mut gravity = Vec::new();
        for data in &card.data {
            let label = data.field(1);
            let magnitude = data.real(2)?;
            if label == "GRAV" {
                let direction = gravity_direction(data)?;
                let acceleration = direction.map(|n| magnitude * n);
                for id in self.target_elements(data)? {
                    gravity.push((id, acceleration));
                }
                continue;
            }
            let face = label
                .strip_prefix('P')
                .map(|digit| digit.parse::<usize>().ok());
            match (face, self.dload_target(data)?) {
                (Some(Some(face)), DloadTarget::Elements(ids)) => {
                    for id in ids {
                        self.check_face(data, id, face)?;
                        pressures.push(((id, face), magnitude));
                    }
                }
                // On a surface the face comes from the surface; a digit after P is ignored (ccx dloads.f).
                (Some(_), DloadTarget::Surface(faces)) => {
                    pressures.extend(faces.into_iter().map(|key| (key, magnitude)));
                }
                _ => return Err(data.error(format!("unsupported *DLOAD label {label}"))),
            }
        }
        let step = &mut step_of(&mut self.open_step, card)?.step;
        for (key, value) in pressures {
            // Within one step a repeated (element, face) load adds (ccx loadadd.f).
            *step.pressures.entry(key).or_insert(0.0) += value;
        }
        for (id, acceleration) in gravity {
            let total = step.gravity.entry(id).or_insert([0.0; 3]);
            for (t, a) in total.iter_mut().zip(acceleration) {
                *t += a;
            }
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
        // GLOBAL only matters for elements with an orientation, which are not supported yet.
        if let Some(global) = card.param("GLOBAL")
            && global != "YES"
            && global != "NO"
        {
            return Err(card.error(format!("unsupported GLOBAL={global}")));
        }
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

impl DeckReader {
    fn check_face(&self, data: &DataLine, id: ElementId, face: usize) -> Result<()> {
        let kind = self.model.elements[self.model.element_index[&id]].kind;
        if !(1..=kind.face_count()).contains(&face) {
            return Err(data.error(format!("element {id} has no face {face}")));
        }
        Ok(())
    }

    /// Field 1 of a *DLOAD line: an element number, an element set name or, failing
    /// that, a surface name (ccx dloads.f).
    fn dload_target(&self, data: &DataLine) -> Result<DloadTarget> {
        let field = data.field(0);
        if field.parse::<usize>().is_ok() || self.model.element_sets.contains_key(field) {
            return self.target_elements(data).map(DloadTarget::Elements);
        }
        self.model
            .surfaces
            .get(field)
            .map(|faces| DloadTarget::Surface(faces.clone()))
            .ok_or_else(|| data.error(format!("element set or surface {field} is not defined")))
    }

    /// Field 1 of an element-load line: an element number, or else an element set name.
    fn target_elements(&self, data: &DataLine) -> Result<Vec<ElementId>> {
        let field = data.field(0);
        if let Ok(id) = field.parse::<usize>() {
            if !self.model.element_index.contains_key(&id) {
                return Err(data.error(format!("element {id} is not defined")));
            }
            return Ok(vec![id]);
        }
        self.model
            .element_sets
            .get(field)
            .cloned()
            .ok_or_else(|| data.error(format!("element set {field} is not defined")))
    }
}

enum DloadTarget {
    Elements(Vec<ElementId>),
    Surface(Vec<(ElementId, usize)>),
}

/// Unit gravity direction from fields 4-6 of a GRAV line (ccx bodyadd.f normalises it).
fn gravity_direction(data: &DataLine) -> Result<[f64; 3]> {
    let direction = [data.real(3)?, data.real(4)?, data.real(5)?];
    let length = direction.iter().map(|c| c * c).sum::<f64>().sqrt();
    if length == 0.0 {
        return Err(data.error("GRAV needs a non-zero direction"));
    }
    Ok(direction.map(|c| c / length))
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
