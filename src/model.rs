//! Typed model and step data produced by the input reader.

use std::collections::{BTreeMap, HashMap};

pub type NodeId = usize;
pub type ElementId = usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementType {
    C3D8,
}

impl ElementType {
    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "C3D8" => Some(ElementType::C3D8),
            _ => None,
        }
    }

    pub fn node_count(self) -> usize {
        match self {
            ElementType::C3D8 => 8,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Element {
    pub id: ElementId,
    pub kind: ElementType,
    pub nodes: Vec<NodeId>,
    /// Index into `Model::materials`, assigned by `*SOLID SECTION`.
    pub material: Option<usize>,
}

#[derive(Debug, Clone, Copy)]
pub struct IsotropicElastic {
    pub youngs_modulus: f64,
    pub poissons_ratio: f64,
}

#[derive(Debug, Clone)]
pub struct Material {
    pub name: String,
    pub elastic: Option<IsotropicElastic>,
}

/// Sets keep ccx semantics: input order, duplicates kept.
#[derive(Debug, Default)]
pub struct Model {
    /// Indexed by node id; `None` for unused ids.
    pub nodes: Vec<Option<[f64; 3]>>,
    pub elements: Vec<Element>,
    pub element_index: HashMap<ElementId, usize>,
    pub node_sets: HashMap<String, Vec<NodeId>>,
    pub element_sets: HashMap<String, Vec<ElementId>>,
    pub materials: Vec<Material>,
}

impl Model {
    pub fn node(&self, id: NodeId) -> Option<[f64; 3]> {
        self.nodes.get(id).copied().flatten()
    }
}

/// A displacement DOF: 1, 2 or 3 (x, y, z).
pub type Dof = usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeOutput {
    Displacement,
    ReactionForce,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Totals {
    No,
    Yes,
    Only,
}

#[derive(Debug, Clone)]
pub struct NodePrint {
    pub set: String,
    pub output: NodeOutput,
    pub totals: Totals,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementOutput {
    Stress,
    Strain,
}

#[derive(Debug, Clone)]
pub struct ElementPrint {
    pub set: String,
    pub output: ElementOutput,
}

/// `.dat` print requests; ccx keeps node and element requests in one list (prlab) and
/// writes them in that order.
#[derive(Debug, Clone)]
pub enum PrintRequest {
    Node(NodePrint),
    Element(ElementPrint),
}

/// `.frd` output requests. ccx writes the blocks in a fixed order (DISP, STRESS,
/// TOSTRAIN, FORC, ERROR), independent of the request order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FileRequests {
    /// `*NODE FILE` U.
    pub displacement: bool,
    /// `*NODE FILE` RF.
    pub reaction_force: bool,
    /// `*EL FILE` S; also requests the stress error estimate (ERROR block), as in ccx.
    pub stress: bool,
    /// `*EL FILE` E.
    pub strain: bool,
}

#[derive(Debug, Default)]
pub struct Step {
    /// Step time period of `*STATIC` (output time).
    pub time_period: f64,
    /// SPCs active in the step with their end-of-step values (amplitudes applied).
    pub prescribed_displacements: BTreeMap<(NodeId, Dof), f64>,
    /// Concentrated loads active in the step, end-of-step values (amplitudes applied).
    pub concentrated_loads: BTreeMap<(NodeId, Dof), f64>,
    pub prints: Vec<PrintRequest>,
    pub files: FileRequests,
}

#[derive(Debug)]
pub struct Deck {
    pub model: Model,
    pub steps: Vec<Step>,
}
