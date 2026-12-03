//! Element kernels. Each element type provides, in global coordinates with DOFs ordered
//! node-major (u1x, u1y, u1z, u2x, ...): its stiffness matrix, its strains at the
//! integration points in ccx order, the extrapolation of integration-point values to the
//! nodes, and the consistent nodal forces of a face pressure and of a body force.

mod c3d15;
mod c3d6;
mod c3d8;
mod face;
mod isoparametric;

use crate::material::ElasticityMatrix;
use crate::model::ElementType;

/// Dense row-major element stiffness of size `3 * nodes`.
pub struct ElementStiffness {
    pub size: usize,
    pub values: Vec<f64>,
}

impl ElementStiffness {
    pub fn get(&self, row: usize, col: usize) -> f64 {
        self.values[row * self.size + col]
    }

    pub fn times(&self, u: &[f64]) -> Vec<f64> {
        (0..self.size)
            .map(|r| (0..self.size).map(|c| self.get(r, c) * u[c]).sum())
            .collect()
    }
}

/// Fails with `Err(message)` on a degenerate (non-positive Jacobian) element.
pub fn stiffness(
    kind: ElementType,
    coords: &[[f64; 3]],
    d: &ElasticityMatrix,
) -> std::result::Result<ElementStiffness, String> {
    match kind {
        ElementType::C3D6 => c3d6::stiffness(coords, d),
        ElementType::C3D15 => c3d15::stiffness(coords, d),
        ElementType::C3D8 => c3d8::stiffness(coords, d),
    }
}

/// Consistent nodal forces (node-major, `3 * nodes`) of a uniform `pressure` on `face`
/// (1-based ccx face number, checked against `ElementType::face_count` by the reader).
/// Positive pressure pushes into the element; undeformed geometry.
pub fn pressure_forces(
    kind: ElementType,
    coords: &[[f64; 3]],
    face: usize,
    pressure: f64,
) -> Vec<f64> {
    match kind {
        ElementType::C3D6 => c3d6::pressure_forces(coords, face, pressure),
        ElementType::C3D15 => c3d15::pressure_forces(coords, face, pressure),
        ElementType::C3D8 => c3d8::pressure_forces(coords, face, pressure),
    }
}

/// Consistent nodal forces (node-major, `3 * nodes`) of a uniform body force per unit
/// volume (e.g. density times gravitational acceleration), integrated over the stiffness rule.
pub fn body_forces(
    kind: ElementType,
    coords: &[[f64; 3]],
    force_per_volume: [f64; 3],
) -> std::result::Result<Vec<f64>, String> {
    match kind {
        ElementType::C3D6 => c3d6::body_forces(coords, force_per_volume),
        ElementType::C3D15 => c3d15::body_forces(coords, force_per_volume),
        ElementType::C3D8 => c3d8::body_forces(coords, force_per_volume),
    }
}

/// Engineering strains (xx, yy, zz, xy, xz, yz) at each integration point, in ccx order,
/// for node-major element displacements `u`.
pub fn strains(
    kind: ElementType,
    coords: &[[f64; 3]],
    u: &[f64],
) -> std::result::Result<Vec<[f64; 6]>, String> {
    match kind {
        ElementType::C3D6 => c3d6::strains(coords, u),
        ElementType::C3D15 => c3d15::strains(coords, u),
        ElementType::C3D8 => c3d8::strains(coords, u),
    }
}

/// Tensors given at the integration points (ccx order) extrapolated to the element nodes
/// exactly as ccx extrapolate.f does (before nodal averaging).
pub fn extrapolate_to_nodes(kind: ElementType, at_points: &[[f64; 6]]) -> Vec<[f64; 6]> {
    match kind {
        ElementType::C3D6 => c3d6::extrapolate(at_points),
        ElementType::C3D15 => c3d15::extrapolate(at_points),
        ElementType::C3D8 => c3d8::extrapolate(at_points),
    }
}

/// Midside nodes of a quadratic element in node order, as 0-based (corner, corner) edge
/// pairs; empty for linear elements.
pub fn midside_edges(kind: ElementType) -> &'static [(usize, usize)] {
    match kind {
        ElementType::C3D15 => &c3d15::MIDSIDES,
        ElementType::C3D6 | ElementType::C3D8 => &[],
    }
}
