//! C3D6: 6-node linear wedge, 2-point rule gauss3d7 (ccx shape6w.f, e_c3d.f).
//! Triangle (xi, eta) with node 1 at (0,0), 2 at (1,0), 3 at (0,1); zeta = -1 for
//! nodes 1-3 and +1 for nodes 4-6.

use super::ElementStiffness;
use super::face::{self, FaceShape, QUAD_GAUSS_1, TRI_GAUSS_1};
use super::isoparametric::{self, Isoparametric, VolumePoint};
use crate::material::ElasticityMatrix;

const NODES: usize = 6;

/// gauss3d7: triangle centroid at zeta = -+1/sqrt(3).
const POINTS: [VolumePoint; 2] = {
    const T: f64 = 1.0 / 3.0;
    const G: f64 = 0.577_350_269_189_625_8;
    [([T, T, -G], 0.5), ([T, T, G], 0.5)]
};

const ELEMENT: Isoparametric = Isoparametric {
    shape: shape_functions,
    points: &POINTS,
};

fn shape_functions([xi, eta, zeta]: [f64; 3]) -> (Vec<f64>, Vec<[f64; 3]>) {
    let a = 1.0 - xi - eta;
    let (lo, hi) = (0.5 * (1.0 - zeta), 0.5 * (1.0 + zeta));
    let n = vec![a * lo, xi * lo, eta * lo, a * hi, xi * hi, eta * hi];
    let dn = vec![
        [-lo, -lo, -0.5 * a],
        [lo, 0.0, -0.5 * xi],
        [0.0, lo, -0.5 * eta],
        [-hi, -hi, 0.5 * a],
        [hi, 0.0, 0.5 * xi],
        [0.0, hi, 0.5 * eta],
    ];
    debug_assert_eq!(n.len(), NODES);
    (n, dn)
}

/// Face node tables (ccx e_c3d.f `ifacew`, 0-based), ordered for an outward normal.
/// Faces 1-2 are triangles, 3-5 quads.
const FACES: [&[usize]; 5] = [
    &[0, 2, 1],
    &[3, 4, 5],
    &[0, 1, 4, 3],
    &[1, 2, 5, 4],
    &[3, 5, 2, 0],
];

pub fn stiffness(coords: &[[f64; 3]], d: &ElasticityMatrix) -> Result<ElementStiffness, String> {
    ELEMENT.stiffness(coords, d)
}

pub fn body_forces(coords: &[[f64; 3]], force_per_volume: [f64; 3]) -> Result<Vec<f64>, String> {
    ELEMENT.body_forces(coords, force_per_volume)
}

/// Engineering strains at the two integration points, in gauss3d7 order.
pub fn strains(coords: &[[f64; 3]], u: &[f64]) -> Result<Vec<[f64; 6]>, String> {
    ELEMENT.strains(coords, u)
}

/// Triangular faces use the 1-point gauss2d4 rule, quad faces the 1-point gauss2d1 rule.
pub fn pressure_forces(coords: &[[f64; 3]], face: usize, pressure: f64) -> Vec<f64> {
    let nodes = FACES[face - 1];
    let (shape, points): (_, &[face::FacePoint]) = if face <= 2 {
        (FaceShape::Tri3, &TRI_GAUSS_1)
    } else {
        (FaceShape::Quad4, &QUAD_GAUSS_1)
    };
    face::element_pressure_forces(coords, nodes, shape, pressure, points)
}

/// ccx extrapolate.f `a2` (literal values, rows = nodes, columns = integration points).
/// ccx assigns the upper point to nodes 2, 4 and 6; reproduced as is to match its output.
const EXTRAPOLATION: [[f64; 2]; NODES] = [
    [1.1455, -0.1455],
    [-0.1455, 1.1455],
    [1.1455, -0.1455],
    [-0.1455, 1.1455],
    [1.1455, -0.1455],
    [-0.1455, 1.1455],
];

/// Integration-point tensors extrapolated to the six nodes.
pub fn extrapolate(at_points: &[[f64; 6]]) -> Vec<[f64; 6]> {
    isoparametric::extrapolate(&EXTRAPOLATION, &[], at_points)
}
