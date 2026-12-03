//! Linear static step: assembly with eliminated constraints, solve, reaction forces.

use crate::constraints::{Affine, DofMap};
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

pub fn solve_static_step(
    model: &Model,
    step: &Step,
    solver: &dyn LinearSolver,
) -> Result<StepResult> {
    let dofs = &DofMap::new(model, step)?;
    let mut matrix = SymmetricMatrix {
        size: dofs.count,
        upper: Vec::new(),
    };
    let mut rhs = vec![0.0; dofs.count];
    for element in &model.elements {
        let k = element_stiffness(model, element)?;
        let expansions: Vec<&Affine> = element
            .nodes
            .iter()
            .flat_map(|&node| (0..3).map(move |direction| dofs.expansion(node, direction)))
            .collect();
        // Element contribution to TᵀKT and to −Tᵀ·K·u_p.
        for (r, row) in expansions.iter().enumerate() {
            for (c, col) in expansions.iter().enumerate() {
                let k_rc = k.get(r, c);
                for &(i, a) in &row.terms {
                    for &(j, b) in &col.terms {
                        if i <= j {
                            matrix.upper.push((i, j, a * b * k_rc));
                        }
                    }
                    rhs[i] -= a * k_rc * col.offset;
                }
            }
        }
    }

    for (&(node, dof), &value) in &step.concentrated_loads {
        // Loads on inactive or prescribed DOFs have no effect, as in ccx.
        for &(eq, coefficient) in &dofs.expansion(node, dof - 1).terms {
            rhs[eq] += coefficient * value;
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

    let displacements: Vec<[f64; 3]> = (0..model.nodes.len())
        .map(|node| std::array::from_fn(|direction| dofs.displacement(node, direction, &solution)))
        .collect();
    let mut forces = internal_forces(model, &displacements)?;
    dofs.add_equation_reactions(&mut forces);
    Ok(StepResult {
        displacements,
        forces,
    })
}

fn element_stiffness(model: &Model, element: &Element) -> Result<ElementStiffness> {
    let coords: Vec<[f64; 3]> = element
        .nodes
        .iter()
        .map(|&n| model.node(n).expect("validated node"))
        .collect();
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
        let f = k.times(&u);
        for (a, &node) in element.nodes.iter().enumerate() {
            for direction in 0..3 {
                forces[node][direction] += f[3 * a + direction];
            }
        }
    }
    Ok(forces)
}
