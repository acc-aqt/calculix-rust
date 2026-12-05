//! Turns a deck into a typed `Deck`. Every keyword, parameter or element type not handled
//! here is a hard error naming it and its line; `KEYWORDS` lists what is handled or skipped.
//! Keyword and parameter names match exactly (blank-stripped, uppercase), not by ccx's
//! prefix rule, so e.g. `*STATICXYZ` is an error rather than `*STATIC`.

mod cards;
mod loads;
mod source;

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::constraints::SMALL_DEPENDENT_COEFFICIENT;
use crate::error::{Error, Result};
use crate::material;
use crate::model::{
    Deck, Dof, Elastic, Element, ElementId, ElementOutput, ElementPrint, ElementType, Equation,
    EquationTerm, FileRequests, IsotropicElastic, Material, Model, NodeId, NodeOutput, NodePrint,
    Orientation, PrintRequest, Step, Totals, Transform, TransformKind,
};
use cards::{Card, DataLine};
use loads::{Amplitude, Amplitudes, BodyLoadSlots, LoadDatabase};
pub use source::DeckSource;

/// A message from reading the deck that does not stop the run.
#[derive(Debug, Clone, PartialEq)]
pub enum Diagnostic {
    /// A ccx `*INFO` notice; the binary prints it on stdout.
    Info(String),
    /// A `*WARNING`; the binary prints it on stderr.
    Warning(String),
}

/// The reader's diagnostics, in the order they arise.
type DiagnosticLog = Rc<RefCell<Vec<Diagnostic>>>;

/// Reads the deck `path` and its `*INCLUDE` files from `source`. The diagnostics found up to
/// the end of reading, or up to the error, are appended to `diagnostics`.
pub fn read_deck(
    source: &DeckSource,
    path: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> Result<Deck> {
    let log = DiagnosticLog::default();
    let deck = read_logged_deck(source, path, &log);
    diagnostics.append(&mut log.borrow_mut());
    deck
}

fn read_logged_deck(source: &DeckSource, path: &str, log: &DiagnosticLog) -> Result<Deck> {
    let mut heading = Vec::new();
    let mut seen_step = false;
    let mut cards = Vec::new();
    for card in cards::read_cards(source, path, log)? {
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
            "*TRANSFORM" if seen_step => {
                return Err(card.error("*TRANSFORM must be placed before the first *STEP"));
            }
            _ => {}
        }
        if let Some((order, read)) = ordered_reader(&card)? {
            cards.push((order, read, card));
        }
    }
    cards.sort_by_key(|(order, ..)| *order);
    let mut reader = DeckReader {
        diagnostics: Rc::clone(log),
        ..DeckReader::default()
    };
    for (_, Reader(read), card) in &cards {
        read(&mut reader, card)?;
    }
    let mut deck = reader.finish()?;
    deck.heading = heading;
    Ok(deck)
}

/// How the reader treats a keyword.
#[derive(Debug, Clone, Copy)]
pub enum Handling {
    /// Read by `read` in ccx's processing order: cards are processed by ascending `order`
    /// (keystart.f: NODE, ELEMENT, NSET, ELSET, SURFACE, TRANSFORM, MATERIAL, ORIENTATION, ...,
    /// AMPLITUDE, ..., then the rest in file order), keeping file order within one value. Gaps
    /// leave room for categories ccx-rs does not support yet.
    Ordered { order: u8, read: Reader },
    /// Handled while reading the file, before ordering (`*HEADING`, `*INCLUDE`).
    BeforeOrdering,
    /// Skipped with its data lines because it cannot affect a supported analysis: ccx ignores
    /// it or uses it only for features (heat transfer, dynamics, fluids, electromagnetics,
    /// restart files, nonlinear increment control) whose activating keywords are themselves
    /// unsupported.
    Skipped,
    /// Skipped like `Skipped` when the card meets the condition, otherwise unsupported
    /// (`*RESTART` only with WRITE and without READ).
    SkippedIf(SkipCondition),
}

/// Reads one card of an `Ordered` keyword into the deck.
#[derive(Debug, Clone, Copy)]
pub struct Reader(fn(&mut DeckReader, &Card) -> Result<()>);

/// When a `SkippedIf` card is skipped rather than unsupported.
#[derive(Debug, Clone, Copy)]
pub struct SkipCondition(fn(&Card) -> bool);

/// A keyword ccx-rs accepts; every keyword not in `KEYWORDS` is a hard error.
pub struct Keyword {
    /// Blank-stripped uppercase name, e.g. `*SOLIDSECTION`.
    pub name: &'static str,
    pub handling: Handling,
    /// Not a keyword of its own (the bare `*` card), so left out of feature listings.
    pub hidden: bool,
}

impl Keyword {
    const fn new(name: &'static str, handling: Handling) -> Self {
        Keyword {
            name,
            handling,
            hidden: false,
        }
    }

    const fn ordered(
        name: &'static str,
        order: u8,
        read: fn(&mut DeckReader, &Card) -> Result<()>,
    ) -> Self {
        Keyword::new(
            name,
            Handling::Ordered {
                order,
                read: Reader(read),
            },
        )
    }

    const fn before_ordering(name: &'static str) -> Self {
        Keyword::new(name, Handling::BeforeOrdering)
    }

    const fn skipped(name: &'static str) -> Self {
        Keyword::new(name, Handling::Skipped)
    }

    const fn skipped_if(name: &'static str, condition: fn(&Card) -> bool) -> Self {
        Keyword::new(name, Handling::SkippedIf(SkipCondition(condition)))
    }

    const fn hidden(self) -> Self {
        Keyword {
            hidden: true,
            ..self
        }
    }
}

/// Every keyword ccx-rs handles or skips. It drives both the processing order and the
/// reader dispatch.
pub const KEYWORDS: &[Keyword] = &[
    Keyword::ordered("*NODE", 0, DeckReader::read_nodes),
    Keyword::ordered("*ELEMENT", 10, DeckReader::read_elements),
    Keyword::ordered("*NSET", 20, |r, card| r.read_set(card, SetKind::Node)),
    Keyword::ordered("*ELSET", 30, |r, card| r.read_set(card, SetKind::Element)),
    Keyword::ordered("*SURFACE", 40, DeckReader::read_surface),
    Keyword::ordered("*TRANSFORM", 50, DeckReader::read_transform),
    Keyword::ordered("*MATERIAL", 60, DeckReader::read_material),
    Keyword::ordered("*ELASTIC", 60, DeckReader::read_elastic),
    Keyword::ordered("*DENSITY", 60, DeckReader::read_density),
    Keyword::ordered("*ORIENTATION", 70, DeckReader::read_orientation),
    Keyword::ordered("*AMPLITUDE", 80, DeckReader::read_amplitude),
    Keyword::ordered("*SOLIDSECTION", 100, DeckReader::read_solid_section),
    Keyword::ordered("*BOUNDARY", 100, DeckReader::read_boundary),
    Keyword::ordered("*EQUATION", 100, DeckReader::read_equation),
    Keyword::ordered("*STEP", 100, DeckReader::read_step),
    Keyword::ordered("*STATIC", 100, DeckReader::read_static),
    Keyword::ordered("*CLOAD", 100, DeckReader::read_cload),
    Keyword::ordered("*DLOAD", 100, DeckReader::read_dload),
    Keyword::ordered("*NODEPRINT", 100, DeckReader::read_node_print),
    Keyword::ordered("*ELPRINT", 100, DeckReader::read_element_print),
    Keyword::ordered("*NODEFILE", 100, DeckReader::read_node_file),
    Keyword::ordered("*ELFILE", 100, DeckReader::read_element_file),
    Keyword::ordered("*ENDSTEP", 100, DeckReader::read_end_step),
    Keyword::before_ordering("*HEADING"),
    Keyword::before_ordering("*INCLUDE"),
    Keyword::skipped("*").hidden(),
    Keyword::skipped("*PART"),
    Keyword::skipped("*ENDPART"),
    Keyword::skipped("*ASSEMBLY"),
    Keyword::skipped("*ENDASSEMBLY"),
    Keyword::skipped("*INSTANCE"),
    Keyword::skipped("*ENDINSTANCE"),
    Keyword::skipped("*MEMBRANE"),
    Keyword::skipped("*OUTPUT"),
    Keyword::skipped("*EXPANSION"),
    Keyword::skipped("*CONDUCTIVITY"),
    Keyword::skipped("*SPECIFICHEAT"),
    Keyword::skipped("*PHYSICALCONSTANTS"),
    Keyword::skipped("*DAMPING"),
    Keyword::skipped("*FLUIDCONSTANTS"),
    Keyword::skipped("*SPECIFICGASCONSTANT"),
    Keyword::skipped("*ELECTRICALCONDUCTIVITY"),
    Keyword::skipped("*MAGNETICPERMEABILITY"),
    Keyword::skipped("*CONTROLS"),
    Keyword::skipped_if("*RESTART", is_restart_write_only),
];

/// The processing order and reader of a card that is read in processing order; `None` if the
/// card is skipped or was already handled while reading the file, and an "unsupported keyword"
/// error if ccx-rs does not handle it.
fn ordered_reader(card: &Card) -> Result<Option<(u8, Reader)>> {
    let unsupported = || card.error(format!("unsupported keyword {}", card.keyword));
    let keyword = KEYWORDS
        .iter()
        .find(|k| k.name == card.keyword)
        .ok_or_else(unsupported)?;
    match keyword.handling {
        Handling::Ordered { order, read } => Ok(Some((order, read))),
        Handling::SkippedIf(SkipCondition(skip)) if !skip(card) => Err(unsupported()),
        Handling::SkippedIf(_) | Handling::Skipped | Handling::BeforeOrdering => Ok(None),
    }
}

fn is_restart_write_only(card: &Card) -> bool {
    card.params.iter().any(|p| p.name == "WRITE") && !card.params.iter().any(|p| p.name == "READ")
}

#[derive(Default)]
struct DeckReader {
    model: Model,
    amplitudes: Amplitudes,
    /// Loads and BCs as currently defined; carried over from step to step.
    loads: LoadDatabase,
    body_load_slots: BodyLoadSlots,
    /// Print requests in input order. The first `*NODE PRINT` (`*EL PRINT`) of a step
    /// replaces the node (element) requests; otherwise they carry over.
    prints: Vec<PrintRequest>,
    /// `.frd` requests; the first `*NODE FILE` (`*EL FILE`) of a step replaces the node
    /// (element) requests, otherwise they carry over.
    files: FileRequests,
    /// `*BOUNDARY,FIXED` DOFs currently defined, with the number of steps finished when they
    /// were defined: their value is the displacement at the end of that step (0: zero).
    fixed_boundaries: BTreeMap<(NodeId, Dof), usize>,
    /// Sum of the periods of the finished steps.
    total_time: f64,
    steps: Vec<Step>,
    open_step: Option<OpenStep>,
    diagnostics: DiagnosticLog,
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
            let material = self.model.material_of(element);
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

    /// `*TRANSFORM, NSET=, TYPE=R|C` with one line `a1,a2,a3,b1,b2,b3` (ccx transforms.f).
    fn read_transform(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["NSET", "TYPE"])?;
        let set = card.required_param("NSET")?;
        let kind = match card.param("TYPE") {
            None => TransformKind::Rectangular,
            Some(t) if t.starts_with('R') => TransformKind::Rectangular,
            Some(t) if t.starts_with('C') => TransformKind::Cylindrical,
            Some(other) => return Err(card.error(format!("unsupported *TRANSFORM TYPE={other}"))),
        };
        let [data] = card.data.as_slice() else {
            return Err(card.error("*TRANSFORM needs exactly one data line a1,a2,a3,b1,b2,b3"));
        };
        let a = [data.real(0)?, data.real(1)?, data.real(2)?];
        let b = [data.real(3)?, data.real(4)?, data.real(5)?];
        match kind {
            TransformKind::Rectangular if material::rectangular_axes(a, b).is_none() => {
                return Err(
                    data.error("transform vectors a and b must be non-zero and not parallel")
                );
            }
            TransformKind::Cylindrical if a == b => {
                return Err(
                    data.error("the two axis points of a cylindrical transform must differ")
                );
            }
            _ => {}
        }
        let nodes = self
            .model
            .node_sets
            .get(set)
            .ok_or_else(|| card.error(format!("node set {set} is not defined")))?;
        let index = self.model.transforms.len();
        for &node in nodes {
            self.model.node_transforms.insert(node, index);
        }
        self.model.transforms.push(Transform { kind, a, b });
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
        let elastic = match card.param("TYPE") {
            None => read_isotropic(card)?,
            Some(kind) if kind.starts_with("ISO") => read_isotropic(card)?,
            // elastics.f compares fixed-length prefixes of the value.
            Some(kind) if kind.starts_with("ORTHO") => {
                Elastic::Orthotropic(read_nine_constants(card)?)
            }
            Some(kind) if kind.starts_with("ENGINEERINGCONSTANTS") => {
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
        card.check_params(&["OP", "AMPLITUDE", "FIXED"])?;
        let op_new = op_new(card)?;
        let amplitude = self.amplitude_param(card)?;
        // ccx bounadd.f: FIXED takes the value from the displacement at the end of the
        // previous step (vold), ignoring any value on the data line.
        let fixed = card.params.iter().any(|p| p.name == "FIXED");
        if fixed && amplitude.is_some() {
            return Err(card.error("AMPLITUDE together with FIXED is not supported"));
        }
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
            let value = if fixed { 0.0 } else { data.real(3)? };
            for node in nodes {
                if fixed && self.model.node_transforms.contains_key(&node) {
                    return Err(data.error(format!(
                        "FIXED on node {node} with a *TRANSFORM is not supported"
                    )));
                }
                for dof in first..=last {
                    definitions.push(((node, dof as Dof), value));
                }
            }
        }
        let table = &mut self.loads.boundaries;
        if table.register_card() {
            if op_new {
                table.clear();
                self.fixed_boundaries.clear();
            }
        } else if op_new {
            op_new_ignored(&self.diagnostics, "*BOUNDARY");
        }
        for (key, value) in definitions {
            table
                .define(key, value, amplitude.clone())
                .map_err(|e| card.error(e))?;
            if fixed {
                self.fixed_boundaries.insert(key, self.steps.len());
            } else {
                self.fixed_boundaries.remove(&key);
            }
        }
        Ok(())
    }

    /// Line 1: number of terms; then (node, dof, coefficient) triples, any number per line,
    /// until all terms are read. The first term is the dependent DOF.
    fn read_equation(&mut self, card: &Card) -> Result<()> {
        card.check_params(&[])?;
        if self.open_step.is_some() || !self.steps.is_empty() {
            return Err(card.error("*EQUATION must be placed before the first *STEP"));
        }
        let mut lines = card.data.iter();
        while let Some(header) = lines.next() {
            let count = header.int(0)?;
            if count < 1 || header.fields.len() > 1 {
                return Err(header.error(format!(
                    "the first line of an equation must hold only its number of terms (>= 1), got {}",
                    header.fields.join(",")
                )));
            }
            let count = count as usize;
            let mut terms = Vec::with_capacity(count);
            // ccx equations.f: a node set in place of the first node repeats the equation for
            // every node of the set (other terms unchanged).
            let mut set_nodes = None;
            while terms.len() < count {
                let data = lines.next().ok_or_else(|| {
                    header.error(format!(
                        "equation is incomplete: {count} terms announced, {} given",
                        terms.len()
                    ))
                })?;
                if data.fields.len() % 3 != 0 || terms.len() + data.fields.len() / 3 > count {
                    return Err(data.error(format!(
                        "expected (node, dof, coefficient) triples completing {count} terms"
                    )));
                }
                for triple in 0..data.fields.len() / 3 {
                    let first = 3 * triple;
                    let node = if terms.is_empty() && data.field(first).parse::<i64>().is_err() {
                        let nodes = self.equation_set_nodes(data, first)?;
                        let node = nodes[0];
                        set_nodes = Some(nodes);
                        node
                    } else {
                        self.equation_node(data, first)?
                    };
                    terms.push(equation_term(data, first, node)?);
                }
            }
            for node in set_nodes.unwrap_or_else(|| vec![terms[0].node]) {
                terms[0].node = node;
                self.add_equation(header, &terms)?;
            }
        }
        Ok(())
    }

    fn add_equation(&mut self, header: &DataLine, terms: &[EquationTerm]) -> Result<()> {
        let terms = self.expand_transformed_terms(header, terms)?;
        let dependent = terms[0];
        if self
            .model
            .equations
            .iter()
            .any(|e| (e.dependent().node, e.dependent().dof) == (dependent.node, dependent.dof))
        {
            return Err(header.error(format!(
                "node {} in direction {} is the dependent DOF of two different equations",
                dependent.node, dependent.dof
            )));
        }
        self.model.equations.push(Equation { terms });
        Ok(())
    }

    /// ccx equations.f: a term c·u_local(dir) on a transformed node becomes Σ_j c·a(j,dir)·u_j
    /// (global directions starting at dir, |a| < 1e-5 dropped). For the first term the
    /// global direction that comes first is the dependent one: the first from dir on that is
    /// not the dependent DOF of an earlier equation and has |a| >= 1e-5.
    fn expand_transformed_terms(
        &self,
        header: &DataLine,
        terms: &[EquationTerm],
    ) -> Result<Vec<EquationTerm>> {
        let mut expanded = Vec::with_capacity(terms.len());
        for (index, term) in terms.iter().enumerate() {
            let Some(axes) = self.model.local_axes(term.node) else {
                expanded.push(*term);
                continue;
            };
            let column = term.dof - 1;
            let usable =
                |direction: usize| axes[direction][column].abs() >= SMALL_DEPENDENT_COEFFICIENT;
            let mut start = column;
            if index == 0 {
                start = (0..3)
                    .map(|k| (column + k) % 3)
                    .find(|&direction| {
                        usable(direction)
                            && !self.model.equations.iter().any(|e| {
                                (e.dependent().node, e.dependent().dof)
                                    == (term.node, direction + 1)
                            })
                    })
                    .ok_or_else(|| {
                        header.error(format!(
                            "the local direction {} of node {} cannot be the dependent side of \
                             an equation: all its global DOFs are used by other equations",
                            term.dof, term.node
                        ))
                    })?;
            }
            expanded.extend(
                (0..3)
                    .map(|k| (start + k) % 3)
                    .filter(|&direction| usable(direction))
                    .map(|direction| EquationTerm {
                        node: term.node,
                        dof: direction + 1,
                        coefficient: term.coefficient * axes[direction][column],
                    }),
            );
        }
        Ok(expanded)
    }

    fn equation_node(&self, data: &DataLine, first: usize) -> Result<NodeId> {
        let node = positive_id(data, first)?;
        if self.model.node(node).is_none() {
            return Err(data.error(format!("equation references undefined node {node}")));
        }
        Ok(node)
    }

    fn equation_set_nodes(&self, data: &DataLine, first: usize) -> Result<Vec<NodeId>> {
        let name = data.field(first);
        let nodes = self
            .model
            .node_sets
            .get(name)
            .ok_or_else(|| data.error(format!("node set {name} is not defined")))?;
        if let Some(&node) = nodes.iter().find(|&&n| self.model.node(n).is_none()) {
            return Err(data.error(format!("equation references undefined node {node}")));
        }
        Ok(nodes.clone())
    }

    fn read_step(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["INC", "INCF"])?;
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
        card.check_params(&["SOLVER"])?;
        // ccx's direct solvers all give the same results; its iterative ones do not.
        match card.param("SOLVER") {
            None | Some("SPOOLES" | "PARDISO" | "PASTIX") => {}
            Some(other) => return Err(card.error(format!("unsupported *STATIC SOLVER={other}"))),
        }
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
            op_new_ignored(&self.diagnostics, "*CLOAD");
        }
        for (key, value) in definitions {
            table
                .define(key, value, amplitude.clone())
                .map_err(|e| card.error(e))?;
        }
        Ok(())
    }

    fn read_dload(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["OP", "AMPLITUDE"])?;
        let op_new = op_new(card)?;
        let amplitude = self.amplitude_param(card)?;
        let mut pressures = Vec::new();
        let mut gravity = Vec::new();
        for data in &card.data {
            let label = data.field(1);
            let magnitude = data.real(2)?;
            if label == "GRAV" {
                let direction = gravity_direction(data)?;
                let elements = self.target_elements(data)?;
                let slot = self
                    .body_load_slots
                    .slot(data.field(0), direction, elements);
                gravity.push((slot, magnitude));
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
        step_of(&mut self.open_step, card)?;
        let loads = &mut self.loads;
        let first_in_step = loads.pressures.register_card();
        loads.gravity.register_card();
        if first_in_step {
            // OP=NEW on *DLOAD removes pressures and body loads alike (ccx dloads.f).
            if op_new {
                loads.pressures.clear();
                loads.gravity.clear();
            }
        } else if op_new {
            op_new_ignored(&self.diagnostics, "*DLOAD or *DSLOAD");
        }
        for (key, value) in pressures {
            loads
                .pressures
                .define(key, value, amplitude.clone())
                .map_err(|e| card.error(e))?;
        }
        for (slot, magnitude) in gravity {
            loads
                .gravity
                .define(slot, magnitude, amplitude.clone())
                .map_err(|e| card.error(e))?;
        }
        Ok(())
    }

    fn read_node_print(&mut self, card: &Card) -> Result<()> {
        card.check_params(&["NSET", "TOTALS", "GLOBAL"])?;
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
        // ccx nodeprints.f defaults to the local axes of transformed nodes.
        let global = global_param(card, false)?;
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
                    global,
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
        // ccx elprints.f defaults to the material axes of oriented elements.
        let global = global_param(card, false)?;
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
        let open = step_of(&mut self.open_step, card)?;
        if !std::mem::replace(&mut open.element_print_seen, true) {
            self.prints
                .retain(|p| !matches!(p, PrintRequest::Element(_)));
        }
        self.prints.extend(prints);
        Ok(())
    }

    fn read_node_file(&mut self, card: &Card) -> Result<()> {
        // ccx noelfiles.f defaults to global axes; the setting belongs to each label.
        let (labels, global) = file_labels(card, &["U", "RF"])?;
        let local = !global;
        let open = step_of(&mut self.open_step, card)?;
        if !std::mem::replace(&mut open.node_file_seen, true) {
            self.files.displacement = false;
            self.files.reaction_force = false;
        }
        for label in labels {
            match label.as_str() {
                "U" => {
                    self.files.displacement = true;
                    self.files.displacement_local = local;
                }
                _ => {
                    self.files.reaction_force = true;
                    self.files.reaction_force_local = local;
                }
            }
        }
        Ok(())
    }

    fn read_element_file(&mut self, card: &Card) -> Result<()> {
        let (labels, _) = file_labels(card, &["S", "E", "ERR", "NOE"])?;
        let open = step_of(&mut self.open_step, card)?;
        if !std::mem::replace(&mut open.element_file_seen, true) {
            self.files.stress = false;
            self.files.strain = false;
            self.files.stress_error = false;
        }
        for label in labels {
            match label.as_str() {
                "S" => {
                    self.files.stress = true;
                    self.files.stress_error = true;
                }
                "E" => self.files.strain = true,
                "ERR" => self.files.stress_error = true,
                _ => self.files.stress_error = false,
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
            fixed_displacements: self.fixed_boundaries.clone(),
            concentrated_loads: loads.concentrated_loads.values_at_step_end(
                &self.amplitudes,
                step_time,
                end_time,
            ),
            pressures: loads
                .pressures
                .values_at_step_end(&self.amplitudes, step_time, end_time),
            gravity: self
                .body_load_slots
                .accelerations(&loads.gravity.values_at_step_end(
                    &self.amplitudes,
                    step_time,
                    end_time,
                )),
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

/// `OP=NEW` (true) or `OP=MOD` (false, the default).
fn op_new(card: &Card) -> Result<bool> {
    match card.param("OP") {
        None | Some("MOD") => Ok(false),
        Some("NEW") => Ok(true),
        Some(other) => Err(card.error(format!("unsupported OP={other}"))),
    }
}

/// ccx honours OP=NEW only on the first card of its kind in a step and says so.
fn op_new_ignored(diagnostics: &DiagnosticLog, keyword: &str) {
    diagnostics.borrow_mut().push(Diagnostic::Info(format!(
        " *INFO reading {keyword}: OP=NEW only makes sense\n       on the first {keyword} card \
         within a step.\n       No further action is taken.\n"
    )));
}

/// One `node, dof, coefficient` triple of an `*EQUATION` line, starting at field `first`.
fn equation_term(data: &DataLine, first: usize, node: NodeId) -> Result<EquationTerm> {
    let dof = data.int(first + 1)?;
    if !(1..=3).contains(&dof) {
        return Err(data.error(format!("unsupported degree of freedom {dof} in *EQUATION")));
    }
    Ok(EquationTerm {
        node,
        dof: dof as Dof,
        coefficient: data.real(first + 2)?,
    })
}

/// Output labels of a `*NODE FILE` / `*EL FILE` card, each one of `supported`, and its
/// `GLOBAL=` setting (default YES).
fn file_labels(card: &Card, supported: &[&str]) -> Result<(Vec<String>, bool)> {
    card.check_params(&["GLOBAL"])?;
    let global = global_param(card, true)?;
    let mut labels = Vec::new();
    for data in &card.data {
        for label in data.fields.iter().filter(|f| !f.is_empty()) {
            if !supported.contains(&label.as_str()) {
                return Err(data.error(format!("unsupported {} output {label}", card.keyword)));
            }
            labels.push(label.clone());
        }
    }
    Ok((labels, global))
}

/// `GLOBAL=YES|NO`, or `default` without the parameter.
fn global_param(card: &Card, default: bool) -> Result<bool> {
    match card.param("GLOBAL") {
        None => Ok(default),
        Some("YES") => Ok(true),
        Some("NO") => Ok(false),
        Some(other) => Err(card.error(format!("unsupported GLOBAL={other}"))),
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

#[cfg(test)]
mod tests {
    use super::*;

    fn order(name: &str) -> u8 {
        match KEYWORDS.iter().find(|k| k.name == name).map(|k| k.handling) {
            Some(Handling::Ordered { order, .. }) => order,
            other => panic!("{name}: {other:?}"),
        }
    }

    #[test]
    fn keywords_follow_ccx_processing_order() {
        assert!(order("*NODE") < order("*ELEMENT"));
        assert!(order("*ELEMENT") < order("*NSET"));
        assert!(order("*NSET") < order("*ELSET"));
        assert!(order("*MATERIAL") == order("*ELASTIC"));
        assert!(order("*AMPLITUDE") < order("*STEP"));
        assert_eq!(order("*STATIC"), order("*ENDSTEP"));
    }

    #[test]
    fn keyword_names_are_unique() {
        let mut names: Vec<_> = KEYWORDS.iter().map(|k| k.name).collect();
        names.sort();
        let before = names.len();
        names.dedup();
        assert_eq!(names.len(), before);
    }
}
