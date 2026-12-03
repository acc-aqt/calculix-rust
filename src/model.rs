//! Typed model and step data produced by the input reader.

use std::collections::{BTreeMap, HashMap};

pub type NodeId = usize;
pub type ElementId = usize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementType {
    C3D8,
    /// Reduced (1-point) integration with hourglass control.
    C3D8R,
    C3D4,
    C3D10,
    C3D6,
    C3D15,
    C3D20,
    C3D20R,
}

impl ElementType {
    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "C3D8" => Some(ElementType::C3D8),
            "C3D8R" => Some(ElementType::C3D8R),
            "C3D4" => Some(ElementType::C3D4),
            "C3D10" => Some(ElementType::C3D10),
            "C3D6" => Some(ElementType::C3D6),
            "C3D15" => Some(ElementType::C3D15),
            "C3D20" => Some(ElementType::C3D20),
            "C3D20R" => Some(ElementType::C3D20R),
            _ => None,
        }
    }

    pub fn node_count(self) -> usize {
        match self {
            ElementType::C3D8 | ElementType::C3D8R => 8,
            ElementType::C3D4 => 4,
            ElementType::C3D10 => 10,
            ElementType::C3D6 => 6,
            ElementType::C3D15 => 15,
            ElementType::C3D20 | ElementType::C3D20R => 20,
        }
    }

    /// Number of faces addressable by `Pn` / `Sn` labels (ccx face numbering).
    pub fn face_count(self) -> usize {
        match self {
            ElementType::C3D8 | ElementType::C3D8R => 6,
            ElementType::C3D4 | ElementType::C3D10 => 4,
            ElementType::C3D6 | ElementType::C3D15 => 5,
            ElementType::C3D20 | ElementType::C3D20R => 6,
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
    /// Index into `Model::orientations`, assigned by `*SOLID SECTION, ORIENTATION=`.
    pub orientation: Option<usize>,
}

#[derive(Debug, Clone, Copy)]
pub struct IsotropicElastic {
    pub youngs_modulus: f64,
    pub poissons_ratio: f64,
}

/// ccx elcon(1..9) order: D1111, D1122, D2222, D1133, D2233, D3333, D1212, D1313, D2323
/// (material axes, engineering shear moduli for the last three).
pub type OrthotropicConstants = [f64; 9];

#[derive(Debug, Clone, Copy)]
pub enum Elastic {
    Isotropic(IsotropicElastic),
    /// `TYPE=ORTHO`; `TYPE=ENGINEERING CONSTANTS` is converted to this form when read.
    Orthotropic(OrthotropicConstants),
}

#[derive(Debug, Clone)]
pub struct Material {
    pub name: String,
    pub elastic: Option<Elastic>,
    pub density: Option<f64>,
}

/// Rectangular material axes (ccx transformatrix.f): columns of `axes` are the local unit
/// vectors e1, e2, e3 in global coordinates.
#[derive(Debug, Clone)]
pub struct Orientation {
    pub name: String,
    pub axes: [[f64; 3]; 3],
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
    /// Element-face surfaces: (element, 1-based face), input order, duplicates kept.
    pub surfaces: HashMap<String, Vec<(ElementId, usize)>>,
    pub materials: Vec<Material>,
    pub orientations: Vec<Orientation>,
    /// `*EQUATION` constraints in input order.
    pub equations: Vec<Equation>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EquationTerm {
    pub node: NodeId,
    pub dof: Dof,
    pub coefficient: f64,
}

/// Homogeneous linear multi-point constraint Σ cᵢ·uᵢ = 0. The first term is the
/// dependent DOF, which is eliminated from the system (ccx convention).
#[derive(Debug, Clone, PartialEq)]
pub struct Equation {
    pub terms: Vec<EquationTerm>,
}

impl Equation {
    pub fn dependent(&self) -> &EquationTerm {
        &self.terms[0]
    }

    pub fn independents(&self) -> &[EquationTerm] {
        &self.terms[1..]
    }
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
    /// `GLOBAL=YES`; otherwise elements with an orientation print in their material axes.
    pub global: bool,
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
    /// Uniform face pressure per (element, 1-based face); positive pushes into the element.
    pub pressures: BTreeMap<(ElementId, usize), f64>,
    /// Gravitational acceleration vector per element (`*DLOAD GRAV`, magnitude times unit direction).
    pub gravity: BTreeMap<ElementId, [f64; 3]>,
    pub prints: Vec<PrintRequest>,
    pub files: FileRequests,
}

#[derive(Debug)]
pub struct Deck {
    pub model: Model,
    pub steps: Vec<Step>,
    /// `*HEADING` lines: case and blanks kept, at most 66 characters each (for the .frd).
    pub heading: Vec<String>,
}
