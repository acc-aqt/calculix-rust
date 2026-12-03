//! Element kernels. Each element type provides its stiffness matrix in global
//! coordinates, with DOFs ordered node-major (u1x, u1y, u1z, u2x, ...), and its strains at
//! the integration points in ccx order, and their extrapolation to the nodes.

mod c3d8;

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
        ElementType::C3D8 => c3d8::stiffness(coords, d),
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
        ElementType::C3D8 => c3d8::strains(coords, u),
    }
}

/// Tensors given at the integration points (ccx order) extrapolated to the element nodes
/// exactly as ccx extrapolate.f does (before nodal averaging).
pub fn extrapolate_to_nodes(kind: ElementType, at_points: &[[f64; 6]]) -> Vec<[f64; 6]> {
    match kind {
        ElementType::C3D8 => c3d8::extrapolate(at_points),
    }
}
