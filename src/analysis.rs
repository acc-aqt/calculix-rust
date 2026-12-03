//! Linear static step: DOF numbering, assembly, solve, reaction forces.

use crate::elements::{self, ElementStiffness};
use crate::error::{Error, Result};
use crate::material;
use crate::model::{Element, Model, Step};
use crate::solver::{LinearSolver, SolverError, SymmetricMatrix};

/// Nodal results indexed by node id (unused ids hold zeros).
pub struct StepResult {
    pub displacements: Vec<[f64; 3]>,
    /// Assembled element internal forces K·u at every node (ccx `fn`), global axes.
    pub forces: Vec<[f64; 3]>,
}

/// Equation number per (node id, direction); `None` for constrained or inactive DOFs.
struct DofMap {
    equations: Vec<[Option<usize>; 3]>,
    count: usize,
}

impl DofMap {
    /// Active DOFs are those of nodes used by elements, numbered node-major.
    fn new(model: &Model, step: &Step) -> Self {
        let mut active = vec![false; model.nodes.len()];
        for element in &model.elements {
            for &node in &element.nodes {
                active[node] = true;
            }
        }
        let mut equations = vec![[None; 3]; model.nodes.len()];
        let mut count = 0;
        for (node, slots) in equations
            .iter_mut()
            .enumerate()
            .filter(|(node, _)| active[*node])
        {
            for (direction, slot) in slots.iter_mut().enumerate() {
                if !step.fixed_dofs.contains(&(node, direction + 1)) {
                    *slot = Some(count);
                    count += 1;
                }
            }
        }
        DofMap { equations, count }
    }

    fn element_equations(&self, element: &Element) -> Vec<Option<usize>> {
        element
            .nodes
            .iter()
            .flat_map(|&node| self.equations[node])
            .collect()
    }
}

pub fn solve_static_step(
    model: &Model,
    step: &Step,
    solver: &dyn LinearSolver,
) -> Result<StepResult> {
    let dofs = DofMap::new(model, step);
    let mut matrix = SymmetricMatrix {
        size: dofs.count,
        upper: Vec::new(),
    };
    for element in &model.elements {
        let k = element_stiffness(model, element)?;
        let eqs = dofs.element_equations(element);
        for (r, row_eq) in eqs.iter().enumerate() {
            for (c, col_eq) in eqs.iter().enumerate() {
                if let (Some(i), Some(j)) = (row_eq, col_eq)
                    && i <= j
                {
                    matrix.upper.push((*i, *j, k.get(r, c)));
                }
            }
        }
    }

    let mut rhs = vec![0.0; dofs.count];
    for (node, force) in external_forces(model, step)?.iter().enumerate() {
        for (direction, value) in force.iter().enumerate() {
            // Loads on constrained or element-less DOFs have no effect, as in ccx.
            if let Some(eq) = dofs.equations[node][direction] {
                rhs[eq] += value;
            }
        }
    }

    let solution = solver.solve(&matrix, &rhs).map_err(|e| match e {
        SolverError::Singular => Error::Singular(
            "the stiffness matrix is singular: the model has rigid-body modes \
             (insufficient boundary conditions) or unconnected degrees of freedom"
                .into(),
        ),
        SolverError::Failed(message) => Error::Singular(format!("linear solver failed: {message}")),
    })?;

    let displacements: Vec<[f64; 3]> = dofs
        .equations
        .iter()
        .map(|slots| slots.map(|eq| eq.map_or(0.0, |eq| solution[eq])))
        .collect();
    let forces = internal_forces(model, &displacements)?;
    Ok(StepResult {
        displacements,
        forces,
    })
}

/// Nodal external forces (concentrated loads plus element face and body loads), by node id.
fn external_forces(model: &Model, step: &Step) -> Result<Vec<[f64; 3]>> {
    let mut forces = vec![[0.0; 3]; model.nodes.len()];
    for (&(node, dof), &value) in &step.concentrated_loads {
        forces[node][dof - 1] += value;
    }
    for (&(id, face), &pressure) in &step.pressures {
        let element = &model.elements[model.element_index[&id]];
        let f = elements::pressure_forces(
            element.kind,
            &element_coords(model, element),
            face,
            pressure,
        );
        scatter(&mut forces, element, &f);
    }
    for (&id, &acceleration) in &step.gravity {
        let element = &model.elements[model.element_index[&id]];
        let material = &model.materials[element.material.expect("validated section")];
        let density = material.density.expect("validated density");
        let f = elements::body_forces(
            element.kind,
            &element_coords(model, element),
            acceleration.map(|a| density * a),
        )
        .map_err(|e| Error::Model(format!("element {id}: {e}")))?;
        scatter(&mut forces, element, &f);
    }
    Ok(forces)
}

fn scatter(forces: &mut [[f64; 3]], element: &Element, element_forces: &[f64]) {
    for (a, &node) in element.nodes.iter().enumerate() {
        for direction in 0..3 {
            forces[node][direction] += element_forces[3 * a + direction];
        }
    }
}

fn element_coords(model: &Model, element: &Element) -> Vec<[f64; 3]> {
    element
        .nodes
        .iter()
        .map(|&n| model.node(n).expect("validated node"))
        .collect()
}

fn element_stiffness(model: &Model, element: &Element) -> Result<ElementStiffness> {
    let coords = element_coords(model, element);
    let material = &model.materials[element.material.expect("validated section")];
    let d = material::isotropic(material.elastic.expect("validated elastic"));
    elements::stiffness(element.kind, &coords, &d)
        .map_err(|e| Error::Model(format!("element {}: {e}", element.id)))
}

fn internal_forces(model: &Model, displacements: &[[f64; 3]]) -> Result<Vec<[f64; 3]>> {
    let mut forces = vec![[0.0; 3]; displacements.len()];
    for element in &model.elements {
        let k = element_stiffness(model, element)?;
        let u: Vec<f64> = element
            .nodes
            .iter()
            .flat_map(|&n| displacements[n])
            .collect();
        scatter(&mut forces, element, &k.times(&u));
    }
    Ok(forces)
}
