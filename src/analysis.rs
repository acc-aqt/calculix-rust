//! Linear static step: DOF numbering, assembly, solve, reaction forces, stress recovery.

use crate::elements::{self, ElementStiffness};
use crate::error::{Error, Result};
use crate::material::{self, ElasticityMatrix};
use crate::model::{Element, Model, Step};
use crate::solver::{LinearSolver, SolverError, SymmetricMatrix};

/// Nodal results indexed by node id (unused ids hold zeros).
pub struct StepResult {
    pub displacements: Vec<[f64; 3]>,
    /// Assembled element internal forces K·u at every node (ccx `fn`), global axes.
    pub forces: Vec<[f64; 3]>,
    /// Per element (in `Model::elements` order), per integration point in ccx order.
    pub integration_points: Vec<Vec<IntegrationPointResult>>,
}

/// Components xx, yy, zz, xy, xz, yz, global axes.
#[derive(Debug, Clone, Copy)]
pub struct IntegrationPointResult {
    pub stress: [f64; 6],
    /// Tensor shear components (ccx `eei`), not engineering shear.
    pub strain: [f64; 6],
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
                if !step
                    .prescribed_displacements
                    .contains_key(&(node, direction + 1))
                {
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
    let prescribed = prescribed_field(model, step);
    let mut matrix = SymmetricMatrix {
        size: dofs.count,
        upper: Vec::new(),
    };
    // Prescribed displacements enter as rhs -= K_fp · u_p.
    let mut rhs = vec![0.0; dofs.count];
    for element in &model.elements {
        let k = element_stiffness(model, element)?;
        let eqs = dofs.element_equations(element);
        let u_p: Vec<f64> = element.nodes.iter().flat_map(|&n| prescribed[n]).collect();
        for (r, row_eq) in eqs.iter().enumerate() {
            let Some(i) = row_eq else { continue };
            for (c, col_eq) in eqs.iter().enumerate() {
                match col_eq {
                    Some(j) if i <= j => matrix.upper.push((*i, *j, k.get(r, c))),
                    Some(_) => {}
                    None => rhs[*i] -= k.get(r, c) * u_p[c],
                }
            }
        }
    }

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
        .zip(&prescribed)
        .map(|(slots, u_p)| std::array::from_fn(|d| slots[d].map_or(u_p[d], |eq| solution[eq])))
        .collect();
    let forces = internal_forces(model, &displacements)?;
    let integration_points = model
        .elements
        .iter()
        .map(|element| integration_point_results(model, element, &displacements))
        .collect::<Result<_>>()?;
    Ok(StepResult {
        displacements,
        forces,
        integration_points,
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

/// Prescribed displacement values per node id (zero where nothing is prescribed).
fn prescribed_field(model: &Model, step: &Step) -> Vec<[f64; 3]> {
    let mut field = vec![[0.0; 3]; model.nodes.len()];
    for (&(node, dof), &value) in &step.prescribed_displacements {
        field[node][dof - 1] = value;
    }
    field
}

fn element_coords(model: &Model, element: &Element) -> Vec<[f64; 3]> {
    element
        .nodes
        .iter()
        .map(|&n| model.node(n).expect("validated node"))
        .collect()
}

fn element_elasticity(model: &Model, element: &Element) -> ElasticityMatrix {
    let material = &model.materials[element.material.expect("validated section")];
    material::isotropic(material.elastic.expect("validated elastic"))
}

fn element_error(element: &Element, message: String) -> Error {
    Error::Model(format!("element {}: {message}", element.id))
}

fn element_stiffness(model: &Model, element: &Element) -> Result<ElementStiffness> {
    let d = element_elasticity(model, element);
    elements::stiffness(element.kind, &element_coords(model, element), &d)
        .map_err(|e| element_error(element, e))
}

fn element_displacements(element: &Element, displacements: &[[f64; 3]]) -> Vec<f64> {
    element
        .nodes
        .iter()
        .flat_map(|&n| displacements[n])
        .collect()
}

/// ccx resultsmech.f/linel.f: stress = D * engineering strain; printed strain uses tensor shear.
fn integration_point_results(
    model: &Model,
    element: &Element,
    displacements: &[[f64; 3]],
) -> Result<Vec<IntegrationPointResult>> {
    let d = element_elasticity(model, element);
    let u = element_displacements(element, displacements);
    let strains = elements::strains(element.kind, &element_coords(model, element), &u)
        .map_err(|e| element_error(element, e))?;
    Ok(strains
        .into_iter()
        .map(|engineering| {
            let stress = d.map(|row| row.iter().zip(&engineering).map(|(a, b)| a * b).sum());
            let mut strain = engineering;
            for shear in &mut strain[3..] {
                *shear /= 2.0;
            }
            IntegrationPointResult { stress, strain }
        })
        .collect())
}

fn internal_forces(model: &Model, displacements: &[[f64; 3]]) -> Result<Vec<[f64; 3]>> {
    let mut forces = vec![[0.0; 3]; displacements.len()];
    for element in &model.elements {
        let k = element_stiffness(model, element)?;
        scatter(
            &mut forces,
            element,
            &k.times(&element_displacements(element, displacements)),
        );
    }
    Ok(forces)
}
