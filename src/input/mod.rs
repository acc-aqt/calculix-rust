//! Turns a deck into a typed `Deck`. Every keyword, parameter or element type not handled
//! here is a hard error naming it and its line.

mod cards;
mod loads;

use crate::error::{Error, Result};
use crate::model::{
    Deck, Dof, Element, ElementOutput, ElementPrint, ElementType, FileRequests, IsotropicElastic,
    Material, Model, NodeId, NodeOutput, NodePrint, PrintRequest, Step, Totals,
};
use cards::{Card, DataLine};
use loads::{Amplitude, Amplitudes, LoadDatabase};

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
        "*AMPLITUDE" => Some(4),
        "*SOLIDSECTION" | "*BOUNDARY" | "*STEP" | "*STATIC" | "*CLOAD" | "*NODEPRINT"
        | "*ELPRINT" | "*NODEFILE" | "*ELFILE" | "*ENDSTEP" => Some(5),
        _ => None,
    }
}

#[derive(Default)]
struct DeckReader {
    model: Model,
    amplitudes: Amplitudes,
    /// Loads and BCs as currently defined; carried over from step to step.
    loads: LoadDatabase,
    /// Print requests in input order. The first `*NODE PRINT` (`*EL PRINT`) of a step
    /// replaces the node (element) requests; otherwise they carry over.
    prints: Vec<PrintRequest>,
    /// `.frd` requests; the first `*NODE FILE` (`*EL FILE`) of a step replaces the node
    /// (element) requests, otherwise they carry over.
    files: FileRequests,
    /// Sum of the periods of the finished steps.
    total_time: f64,
    steps: Vec<Step>,
    open_step: Option<OpenStep>,
}

struct OpenStep {
    time_period: f64,
    has_procedure: bool,
    node_print_seen: bool,
    element_print_seen: bool,
    node_file_seen: bool,
    element_file_seen: bool,
}

impl DeckReader {
    fn read(&mut self, card: &Card) -> Result<()> {
        match card.keyword.as_str() {
            "*NODE" => self.read_nodes(card),
            "*ELEMENT" => self.read_elements(card),
            "*NSET" => self.read_node_set(card),
            "*MATERIAL" => self.read_material(card),
            "*ELASTIC" => self.read_elastic(card),
            "*AMPLITUDE" => self.read_amplitude(card),
            "*SOLIDSECTION" => self.read_solid_section(card),
            "*BOUNDARY" => self.read_boundary(card),
            "*STEP" => self.read_step(card),
            "*STATIC" => self.read_static(card),
            "*CLOAD" => self.read_cload(card),
            "*NODEPRINT" => self.read_node_print(card),
            "*ELPRINT" => self.read_element_print(card),
            "*NODEFILE" => self.read_node_file(card),
            "*ELFILE" => self.read_element_file(card),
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

    fn read_amplitude(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["NAME", "TIME", "DEFINITION"])?;
        let name = card.required_param("NAME")?.to_string();
        let total_time = match card.param("TIME") {
            None => false,
            Some("TOTALTIME") => true,
            Some(other) => return Err(card.error(format!("unsupported TIME={other}"))),
        };
        if let Some(definition) = card.param("DEFINITION")
            && definition != "TABULAR"
        {
            return Err(card.error(format!("unsupported DEFINITION={definition}")));
        }
        let mut values = Vec::new();
        for data in &card.data {
            if data.fields.len() % 2 != 0 {
                return Err(data.error("*AMPLITUDE data must be (time, amplitude) pairs"));
            }
            for index in 0..data.fields.len() {
                values.push(data.real(index)?);
            }
        }
        let points: Vec<(f64, f64)> = values.chunks(2).map(|p| (p[0], p[1])).collect();
        if points.is_empty() {
            return Err(card.error(format!("amplitude {name} has no data points")));
        }
        if points.windows(2).any(|w| w[1].0 <= w[0].0) {
            return Err(card.error(format!("amplitude {name}: times must increase")));
        }
        if self.amplitudes.contains_key(&name) {
            return Err(card.error(format!("amplitude {name} is defined twice")));
        }
        self.amplitudes
            .insert(name, Amplitude { points, total_time });
        Ok(())
    }

    fn read_boundary(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["OP", "AMPLITUDE"])?;
        let op_new = op_new(card)?;
        let amplitude = self.amplitude_param(card)?;
        let mut definitions = Vec::new();
        for data in &card.data {
            let nodes = self.target_nodes(data)?;
            let first = data.int(1)?;
            let last = if data.field(2).is_empty() {
                first
            } else {
                data.int(2)?
            };
            if !(1..=3).contains(&first) || !(first..=3).contains(&last) {
                return Err(data.error(format!(
                    "unsupported degree of freedom range {first}..{last}"
                )));
            }
            let value = data.real(3)?;
            for node in nodes {
                for dof in first..=last {
                    definitions.push(((node, dof as Dof), value));
                }
            }
        }
        let table = &mut self.loads.boundaries;
        if table.register_card() {
            if op_new {
                table.clear();
            }
        } else if op_new {
            print_op_new_ignored("*BOUNDARY");
        }
        for (key, value) in definitions {
            table
                .define(key, value, amplitude.clone())
                .map_err(|e| card.error(e))?;
        }
        Ok(())
    }

    fn read_step(&mut self, card: &Card) -> Result<()> {
        card.check_params(&[])?;
        card.expect_no_data()?;
        if self.open_step.is_some() {
            return Err(card.error("*STEP inside an open step (missing *END STEP)"));
        }
        self.loads.begin_step();
        self.open_step = Some(OpenStep {
            time_period: 1.0,
            has_procedure: false,
            node_print_seen: false,
            element_print_seen: false,
            node_file_seen: false,
            element_file_seen: false,
        });
        Ok(())
    }

    fn read_static(&mut self, card: &Card) -> Result<()> {
        card.check_params(&[])?;
        let open = step_of(&mut self.open_step, card)?;
        if let Some(data) = card.data.first() {
            let period = data.real(1)?;
            if period > 0.0 {
                open.time_period = period;
            }
        }
        open.has_procedure = true;
        Ok(())
    }

    fn read_cload(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["OP", "AMPLITUDE"])?;
        let op_new = op_new(card)?;
        let amplitude = self.amplitude_param(card)?;
        let mut definitions = Vec::new();
        for data in &card.data {
            let nodes = self.target_nodes(data)?;
            let dof = data.int(1)?;
            if !(1..=3).contains(&dof) {
                return Err(data.error(format!("unsupported degree of freedom {dof}")));
            }
            let value = data.real(2)?;
            definitions.extend(nodes.into_iter().map(|node| ((node, dof as Dof), value)));
        }
        step_of(&mut self.open_step, card)?;
        let table = &mut self.loads.concentrated_loads;
        if table.register_card() {
            if op_new {
                table.clear();
            }
        } else if op_new {
            print_op_new_ignored("*CLOAD");
        }
        for (key, value) in definitions {
            table
                .define(key, value, amplitude.clone())
                .map_err(|e| card.error(e))?;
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
        let open = step_of(&mut self.open_step, card)?;
        if !std::mem::replace(&mut open.node_print_seen, true) {
            self.prints.retain(|p| !matches!(p, PrintRequest::Node(_)));
        }
        self.prints.extend(prints);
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
        let open = step_of(&mut self.open_step, card)?;
        if !std::mem::replace(&mut open.element_print_seen, true) {
            self.prints
                .retain(|p| !matches!(p, PrintRequest::Element(_)));
        }
        self.prints.extend(prints);
        Ok(())
    }

    fn read_node_file(&mut self, card: &Card) -> Result<()> {
        let labels = file_labels(card, &["U", "RF"])?;
        let open = step_of(&mut self.open_step, card)?;
        if !std::mem::replace(&mut open.node_file_seen, true) {
            self.files.displacement = false;
            self.files.reaction_force = false;
        }
        for label in labels {
            match label.as_str() {
                "U" => self.files.displacement = true,
                _ => self.files.reaction_force = true,
            }
        }
        Ok(())
    }

    fn read_element_file(&mut self, card: &Card) -> Result<()> {
        let labels = file_labels(card, &["S", "E"])?;
        let open = step_of(&mut self.open_step, card)?;
        if !std::mem::replace(&mut open.element_file_seen, true) {
            self.files.stress = false;
            self.files.strain = false;
        }
        for label in labels {
            match label.as_str() {
                "S" => self.files.stress = true,
                _ => self.files.strain = true,
            }
        }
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
        let step_time = open.time_period;
        let end_time = self.total_time + step_time;
        let loads = &self.loads;
        self.steps.push(Step {
            time_period: step_time,
            prescribed_displacements: loads.boundaries.values_at_step_end(
                &self.amplitudes,
                step_time,
                end_time,
            ),
            concentrated_loads: loads.concentrated_loads.values_at_step_end(
                &self.amplitudes,
                step_time,
                end_time,
            ),
            prints: self.prints.clone(),
            files: self.files,
        });
        self.loads
            .freeze_step_amplitudes(&self.amplitudes, step_time);
        self.total_time = end_time;
        Ok(())
    }

    /// `AMPLITUDE=` of a load/BC card; the amplitude must exist.
    fn amplitude_param(&self, card: &Card) -> Result<Option<String>> {
        match card.param("AMPLITUDE") {
            None => Ok(None),
            Some(name) if self.amplitudes.contains_key(name) => Ok(Some(name.to_string())),
            Some(name) => Err(card.error(format!("amplitude {name} is not defined"))),
        }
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

/// `OP=NEW` (true) or `OP=MOD` (false, the default).
fn op_new(card: &Card) -> Result<bool> {
    match card.param("OP") {
        None | Some("MOD") => Ok(false),
        Some("NEW") => Ok(true),
        Some(other) => Err(card.error(format!("unsupported OP={other}"))),
    }
}

/// ccx honours OP=NEW only on the first card of its kind in a step and says so.
fn print_op_new_ignored(keyword: &str) {
    println!(
        " *INFO reading {keyword}: OP=NEW only makes sense\n       on the first {keyword} card \
         within a step.\n       No further action is taken.\n"
    );
}

/// Output labels of a `*NODE FILE` / `*EL FILE` card, each one of `supported`.
fn file_labels(card: &Card, supported: &[&str]) -> Result<Vec<String>> {
    card.check_params(&["GLOBAL"])?;
    // GLOBAL only matters with *TRANSFORM or orientations, which are not supported yet.
    if let Some(global) = card.param("GLOBAL")
        && global != "YES"
        && global != "NO"
    {
        return Err(card.error(format!("unsupported GLOBAL={global}")));
    }
    let mut labels = Vec::new();
    for data in &card.data {
        for label in data.fields.iter().filter(|f| !f.is_empty()) {
            if !supported.contains(&label.as_str()) {
                return Err(data.error(format!("unsupported {} output {label}", card.keyword)));
            }
            labels.push(label.clone());
        }
    }
    Ok(labels)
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
