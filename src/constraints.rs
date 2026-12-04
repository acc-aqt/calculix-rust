//! Constraint elimination: every displacement DOF is expressed as an affine combination of
//! the free unknowns, u = T·u_free + u_p (SPCs give u_p, MPCs give rows of T). Assembly
//! then forms TᵀKT and Tᵀ(f − K·u_p), as ccx does implicitly (mastruct.c, mafillsm.f).

use std::collections::{HashMap, HashSet};

use crate::error::{Error, Result};
use crate::model::{Dof, Equation, EquationTerm, Model, NodeId, Step};

/// Independent terms with a smaller coefficient are dropped after cascading (cascade.c).
const ZERO_COEFFICIENT: f64 = 1e-10;

/// u = Σ coefficient·u_free[equation] + offset.
#[derive(Debug, Clone, Default)]
pub struct Affine {
    pub terms: Vec<(usize, f64)>,
    pub offset: f64,
}

#[derive(Debug, Clone, Copy)]
enum DofKind {
    /// Not part of the system (no element, no active equation): displacement 0, loads ignored.
    Inactive,
    Free(usize),
    Prescribed(f64),
    /// Dependent DOF of the equation with this index in `DofMap::equations`.
    Dependent(usize),
}

pub struct DofMap {
    kinds: Vec<[DofKind; 3]>,
    expansions: Vec<[Affine; 3]>,
    /// Equations after cascading: no independent term is the dependent DOF of an equation.
    equations: Vec<Equation>,
    in_element: Vec<bool>,
    pub count: usize,
}

impl DofMap {
    pub fn new(model: &Model, step: &Step) -> Result<Self> {
        reject_equation_cycles(&model.equations)?;
        let spcs = SpcSet::new(model, step)?;
        let node_count = model.nodes.len() + spcs.hidden_nodes;
        let equations = cascade(&spcs.equations)?;
        let mut in_element = vec![false; node_count];
        for element in &model.elements {
            for &node in &element.nodes {
                in_element[node] = true;
            }
        }

        let mut active: Vec<[bool; 3]> = in_element.iter().map(|&a| [a; 3]).collect();
        // mastruct.c: in input order, an equation activates all its DOFs if at least one is
        // already active; otherwise all of them stay inactive.
        for equation in &equations {
            if equation.terms.iter().any(|t| active[t.node][t.dof - 1]) {
                for t in &equation.terms {
                    active[t.node][t.dof - 1] = true;
                }
            }
        }

        let mut kinds = vec![[DofKind::Inactive; 3]; node_count];
        for (node, slots) in active.iter().enumerate() {
            for (direction, &is_active) in slots.iter().enumerate() {
                if is_active {
                    kinds[node][direction] = DofKind::Free(0);
                }
            }
        }
        for &((node, dof), value) in &spcs.prescribed {
            kinds[node][dof - 1] = DofKind::Prescribed(value);
        }
        for (index, equation) in equations.iter().enumerate() {
            let EquationTerm { node, dof, .. } = *equation.dependent();
            if matches!(kinds[node][dof - 1], DofKind::Prescribed(_)) {
                return Err(Error::Model(format!(
                    "node {node} in direction {dof} is the dependent DOF of an equation \
                     and also has a boundary condition"
                )));
            }
            if active[node][dof - 1] {
                kinds[node][dof - 1] = DofKind::Dependent(index);
            }
        }
        let mut count = 0;
        for slot in kinds.iter_mut().flatten() {
            if let DofKind::Free(eq) = slot {
                *eq = count;
                count += 1;
            }
        }

        let mut map = DofMap {
            expansions: Vec::new(),
            kinds,
            equations,
            in_element,
            count,
        };
        map.expansions = (0..node_count)
            .map(|node| std::array::from_fn(|direction| map.expand(node, direction)))
            .collect();
        Ok(map)
    }

    fn expand(&self, node: NodeId, direction: usize) -> Affine {
        match self.kinds[node][direction] {
            DofKind::Inactive => Affine::default(),
            DofKind::Free(eq) => Affine {
                terms: vec![(eq, 1.0)],
                offset: 0.0,
            },
            DofKind::Prescribed(value) => Affine {
                terms: Vec::new(),
                offset: value,
            },
            DofKind::Dependent(index) => {
                let equation = &self.equations[index];
                let scale = -1.0 / equation.dependent().coefficient;
                let mut result = Affine::default();
                for term in equation.independents() {
                    // Cascading guarantees independents are never dependent DOFs.
                    let inner = self.expand(term.node, term.dof - 1);
                    let factor = scale * term.coefficient;
                    result
                        .terms
                        .extend(inner.terms.iter().map(|&(eq, c)| (eq, factor * c)));
                    result.offset += factor * inner.offset;
                }
                result
            }
        }
    }

    /// The node of each free unknown, by unknown index.
    pub fn unknown_nodes(&self) -> Vec<NodeId> {
        let mut nodes = vec![0; self.count];
        for (node, slots) in self.kinds.iter().enumerate() {
            for slot in slots {
                if let DofKind::Free(eq) = *slot {
                    nodes[eq] = node;
                }
            }
        }
        nodes
    }

    /// The displacement of (node, direction 0..3) in terms of the free unknowns.
    pub fn expansion(&self, node: NodeId, direction: usize) -> &Affine {
        &self.expansions[node][direction]
    }

    pub fn displacement(&self, node: NodeId, direction: usize, solution: &[f64]) -> f64 {
        let affine = self.expansion(node, direction);
        affine.offset
            + affine
                .terms
                .iter()
                .map(|&(eq, c)| c * solution[eq])
                .sum::<f64>()
    }

    /// ccx resultsforc.c: nodes in no element receive the equation reactions
    /// −cₖ·λ with λ = f(dependent)/c(dependent); element nodes keep their element forces.
    pub fn add_equation_reactions(&self, forces: &mut [[f64; 3]]) {
        for equation in &self.equations {
            let dependent = equation.dependent();
            let lambda = forces[dependent.node][dependent.dof - 1] / dependent.coefficient;
            for term in equation.independents() {
                // Hidden nodes of transformed SPCs (beyond `forces`) have no output.
                if term.node < forces.len() && !self.in_element[term.node] {
                    forces[term.node][term.dof - 1] -= term.coefficient * lambda;
                }
            }
            if !self.in_element[dependent.node] {
                forces[dependent.node][dependent.dof - 1] = 0.0;
            }
        }
    }
}

/// The step's SPCs with those on transformed nodes rewritten as in ccx bounadd.f: an SPC
/// u_local(i) = value becomes the equation Σ_j a(j,i)·u_j − u_i(hidden) = 0 plus the SPC
/// u_i(hidden) = value on a hidden node (one per transformed node, ids after the model's).
struct SpcSet {
    prescribed: Vec<((NodeId, Dof), f64)>,
    /// The model's equations followed by the generated ones.
    equations: Vec<Equation>,
    hidden_nodes: usize,
}

/// Coefficients below this are not eligible for the dependent side of a transformed SPC.
const SMALL_DEPENDENT_COEFFICIENT: f64 = 1e-5;
/// Coefficients below this are dropped from a transformed SPC's equation.
const NEGLIGIBLE_COEFFICIENT: f64 = 1e-30;

impl SpcSet {
    fn new(model: &Model, step: &Step) -> Result<Self> {
        let mut set = SpcSet {
            prescribed: Vec::new(),
            equations: model.equations.clone(),
            hidden_nodes: 0,
        };
        let mut dependents: HashSet<(NodeId, Dof)> = model
            .equations
            .iter()
            .map(|e| (e.dependent().node, e.dependent().dof))
            .collect();
        let mut hidden: HashMap<NodeId, NodeId> = HashMap::new();
        for (&(node, dof), &value) in &step.prescribed_displacements {
            let Some(axes) = model.local_axes(node) else {
                set.prescribed.push(((node, dof), value));
                continue;
            };
            let hidden_node = *hidden.entry(node).or_insert_with(|| {
                set.hidden_nodes += 1;
                model.nodes.len() + set.hidden_nodes - 1
            });
            let column = dof - 1;
            // Global directions by decreasing |a(j,i)|; the first free one is dependent.
            let mut order = [0, 1, 2];
            order.sort_by(|&p, &q| axes[q][column].abs().total_cmp(&axes[p][column].abs()));
            let first = (0..3)
                .find(|&k| {
                    let direction = order[k];
                    axes[direction][column].abs() >= SMALL_DEPENDENT_COEFFICIENT
                        && !dependents.contains(&(node, direction + 1))
                })
                .ok_or_else(|| {
                    Error::Model(format!(
                        "the boundary condition on node {node} in local direction {dof} cannot \
                         be applied: all global DOFs of the node are dependent DOFs of other \
                         equations or have too small a coefficient"
                    ))
                })?;
            dependents.insert((node, order[first] + 1));
            let mut terms: Vec<EquationTerm> = (0..3)
                .map(|k| order[(first + k) % 3])
                .filter(|&direction| axes[direction][column].abs() >= NEGLIGIBLE_COEFFICIENT)
                .map(|direction| EquationTerm {
                    node,
                    dof: direction + 1,
                    coefficient: axes[direction][column],
                })
                .collect();
            terms.push(EquationTerm {
                node: hidden_node,
                dof,
                coefficient: -1.0,
            });
            set.equations.push(Equation { terms });
            set.prescribed.push(((hidden_node, dof), value));
        }
        Ok(set)
    }
}

/// Rewrites the equations so that no independent term is the dependent DOF of an equation
/// (ccx cascade.c), merging repeated DOFs and dropping vanishing independent terms. This is
/// Gauss-Jordan elimination of the dependent DOFs in input order, so equations that refer to
/// each other's dependents (e.g. several transformed SPCs on one node) are resolved exactly.
/// `*EQUATION` cycles are rejected beforehand by `DofMap::new` (deliberate deviation).
pub fn cascade(equations: &[Equation]) -> Result<Vec<Equation>> {
    let mut equations: Vec<Equation> = equations.iter().map(merged).collect();
    let dependent_of: HashMap<(NodeId, Dof), usize> = equations
        .iter()
        .enumerate()
        .map(|(index, e)| ((e.dependent().node, e.dependent().dof), index))
        .collect();
    for index in 0..equations.len() {
        // Equations before `index` are free of each other's dependents; substituting them
        // never brings one of those dependents back.
        while let Some((position, source)) = equations[index]
            .independents()
            .iter()
            .enumerate()
            .find_map(|(k, t)| match dependent_of.get(&(t.node, t.dof)) {
                Some(&s) if s < index => Some((k + 1, s)),
                _ => None,
            })
        {
            equations[index] = substituted(&equations[index], position, &equations[source]);
        }
        let d = *equations[index].dependent();
        if d.coefficient.abs() < ZERO_COEFFICIENT {
            return Err(Error::Model(format!(
                "the coefficient of the dependent DOF (node {} in direction {}) of an equation \
                 is zero (after substituting dependent DOFs of other equations)",
                d.node, d.dof
            )));
        }
        for earlier in 0..index {
            if let Some(position) = equations[earlier]
                .independents()
                .iter()
                .position(|t| (t.node, t.dof) == (d.node, d.dof))
            {
                equations[earlier] =
                    substituted(&equations[earlier], position + 1, &equations[index]);
            }
        }
    }
    Ok(equations)
}

/// `equation` with its term at `position` replaced by that DOF's expression from `source`
/// (whose dependent DOF it is).
fn substituted(equation: &Equation, position: usize, source: &Equation) -> Equation {
    let mut terms = equation.terms.clone();
    let replaced = terms.remove(position);
    let factor = -replaced.coefficient / source.dependent().coefficient;
    terms.extend(source.independents().iter().map(|t| EquationTerm {
        coefficient: factor * t.coefficient,
        ..*t
    }));
    merged(&Equation { terms })
}

/// Rejects `*EQUATION`s whose dependent DOFs depend on themselves through other equations.
pub fn reject_equation_cycles(equations: &[Equation]) -> Result<()> {
    let dependent_of: HashMap<(NodeId, Dof), usize> = equations
        .iter()
        .enumerate()
        .map(|(index, e)| ((e.dependent().node, e.dependent().dof), index))
        .collect();
    reject_cycles(equations, &dependent_of)
}

/// Depth-first search over "independent term is the dependent DOF of equation j" edges.
fn reject_cycles(
    equations: &[Equation],
    dependent_of: &HashMap<(NodeId, Dof), usize>,
) -> Result<()> {
    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        New,
        InProgress,
        Done,
    }
    let mut marks = vec![Mark::New; equations.len()];
    for root in 0..equations.len() {
        if marks[root] != Mark::New {
            continue;
        }
        marks[root] = Mark::InProgress;
        let mut stack = vec![(root, 0)];
        while let Some((index, next_term)) = stack.pop() {
            let Some(term) = equations[index].independents().get(next_term) else {
                marks[index] = Mark::Done;
                continue;
            };
            stack.push((index, next_term + 1));
            let Some(&child) = dependent_of.get(&(term.node, term.dof)) else {
                continue;
            };
            match marks[child] {
                Mark::New => {
                    marks[child] = Mark::InProgress;
                    stack.push((child, 0));
                }
                Mark::InProgress => {
                    return Err(Error::Model(format!(
                        "equations are cyclic: node {} in direction {} depends on itself \
                         through other equations",
                        term.node, term.dof
                    )));
                }
                Mark::Done => {}
            }
        }
    }
    Ok(())
}

fn merged(equation: &Equation) -> Equation {
    let mut terms: Vec<EquationTerm> = Vec::with_capacity(equation.terms.len());
    for term in &equation.terms {
        match terms
            .iter_mut()
            .find(|t| t.node == term.node && t.dof == term.dof)
        {
            Some(existing) => existing.coefficient += term.coefficient,
            None => terms.push(*term),
        }
    }
    let independents = terms.split_off(1);
    terms.extend(
        independents
            .into_iter()
            .filter(|t| t.coefficient.abs() >= ZERO_COEFFICIENT),
    );
    Equation { terms }
}
