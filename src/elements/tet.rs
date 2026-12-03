//! C3D4 (linear, 1-point gauss3d4) and C3D10 (quadratic, 4-point gauss3d5) tetrahedra
//! (ccx shape4tet.f, shape10tet.f, e_c3d.f). Natural coordinates: node 1 at the origin,
//! nodes 2, 3, 4 on the xi, eta, zeta axes; C3D10 midside nodes 5 (1-2), 6 (2-3),
//! 7 (3-1), 8 (1-4), 9 (2-4), 10 (3-4).

use super::ElementStiffness;
use super::face::{self, TRI_GAUSS_1, TRI_GAUSS_3};
use super::isoparametric::{self, Point, Shape};
use crate::material::ElasticityMatrix;

#[derive(Debug, Clone, Copy)]
pub enum Tet {
    Linear,
    Quadratic,
}

/// Face node tables (ccx e_c3d.f `ifacet`, 0-based): corners, then midside nodes,
/// ordered for an outward normal.
const FACES: [[usize; 6]; 4] = [
    [0, 2, 1, 6, 5, 4],
    [0, 1, 3, 4, 8, 7],
    [1, 2, 3, 5, 9, 8],
    [0, 3, 2, 7, 9, 6],
];

/// ccx gauss3d4 / weight3d4 literals.
const GAUSS_1: [Point; 1] = [([0.25, 0.25, 0.25], 0.166_666_666_666_667)];

/// ccx gauss3d5 / weight3d5 literals.
const GAUSS_4: [Point; 4] = {
    const A: f64 = 0.138_196_601_125_011;
    const B: f64 = 0.585_410_196_624_968;
    const W: f64 = 0.041_666_666_666_667;
    [
        ([A, A, A], W),
        ([B, A, A], W),
        ([A, B, A], W),
        ([A, A, B], W),
    ]
};

impl Tet {
    fn rule(self) -> &'static [Point] {
        match self {
            Tet::Linear => &GAUSS_1,
            Tet::Quadratic => &GAUSS_4,
        }
    }
}

impl Shape for Tet {
    fn values(&self, [xi, eta, zeta]: [f64; 3]) -> Vec<f64> {
        let a = 1.0 - xi - eta - zeta;
        match self {
            Tet::Linear => vec![a, xi, eta, zeta],
            Tet::Quadratic => vec![
                a * (2.0 * a - 1.0),
                xi * (2.0 * xi - 1.0),
                eta * (2.0 * eta - 1.0),
                zeta * (2.0 * zeta - 1.0),
                4.0 * xi * a,
                4.0 * xi * eta,
                4.0 * eta * a,
                4.0 * zeta * a,
                4.0 * xi * zeta,
                4.0 * eta * zeta,
            ],
        }
    }

    fn derivatives(&self, [xi, eta, zeta]: [f64; 3]) -> Vec<[f64; 3]> {
        let a = 1.0 - xi - eta - zeta;
        match self {
            Tet::Linear => vec![
                [-1.0, -1.0, -1.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 1.0],
            ],
            Tet::Quadratic => vec![
                [1.0 - 4.0 * a; 3],
                [4.0 * xi - 1.0, 0.0, 0.0],
                [0.0, 4.0 * eta - 1.0, 0.0],
                [0.0, 0.0, 4.0 * zeta - 1.0],
                [4.0 * (a - xi), -4.0 * xi, -4.0 * xi],
                [4.0 * eta, 4.0 * xi, 0.0],
                [-4.0 * eta, 4.0 * (a - eta), -4.0 * eta],
                [-4.0 * zeta, -4.0 * zeta, 4.0 * (a - zeta)],
                [4.0 * zeta, 0.0, 4.0 * xi],
                [0.0, 4.0 * zeta, 4.0 * eta],
            ],
        }
    }
}

pub fn stiffness(
    tet: Tet,
    coords: &[[f64; 3]],
    d: &ElasticityMatrix,
) -> Result<ElementStiffness, String> {
    isoparametric::stiffness(&tet, tet.rule(), coords, d)
}

/// C3D4 faces use the 1-point gauss2d4 rule, C3D10 faces the 3-point gauss2d5 rule.
pub fn pressure_forces(tet: Tet, coords: &[[f64; 3]], face: usize, pressure: f64) -> Vec<f64> {
    let table = FACES[face - 1];
    let mut forces = vec![0.0; 3 * coords.len()];
    let mut scatter = |nodes: &[usize], face_forces: &[[f64; 3]]| {
        for (&node, force) in nodes.iter().zip(face_forces) {
            forces[3 * node..3 * node + 3].copy_from_slice(force);
        }
    };
    match tet {
        Tet::Linear => {
            let nodes = [table[0], table[1], table[2]];
            let corners = nodes.map(|n| coords[n]);
            scatter(
                &nodes,
                &face::tri3_pressure(&corners, pressure, &TRI_GAUSS_1),
            );
        }
        Tet::Quadratic => {
            let points = table.map(|n| coords[n]);
            scatter(
                &table,
                &face::tri6_pressure(&points, pressure, &TRI_GAUSS_3),
            );
        }
    }
    forces
}

pub fn body_forces(
    tet: Tet,
    coords: &[[f64; 3]],
    force_per_volume: [f64; 3],
) -> Result<Vec<f64>, String> {
    isoparametric::body_forces(&tet, tet.rule(), coords, force_per_volume)
}

/// Engineering strains at the integration points, in gauss3d4 / gauss3d5 order.
pub fn strains(tet: Tet, coords: &[[f64; 3]], u: &[f64]) -> Result<Vec<[f64; 6]>, String> {
    isoparametric::strains(&tet, tet.rule(), coords, u)
}

/// C3D10 midside nodes 5..10 as their edge corners (ccx extrapolate.f `nonei10`, 0-based).
const EDGES: [[usize; 2]; 6] = [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]];

/// ccx extrapolate.f `a4` literals: IP i (gauss3d5) to corner node i.
const A4_DIAGONAL: f64 = 1.92705;
const A4_OFF_DIAGONAL: f64 = -0.30902;

/// Integration-point tensors extrapolated to the nodes (extrapolate.f): C3D4 copies its
/// single point to all nodes; C3D10 applies `a4` to the corners and takes the mean of the
/// two edge corners at each midside node.
pub fn extrapolate(tet: Tet, at_points: &[[f64; 6]]) -> Vec<[f64; 6]> {
    match tet {
        Tet::Linear => vec![at_points[0]; 4],
        Tet::Quadratic => {
            let mut nodes: Vec<[f64; 6]> = (0..4)
                .map(|corner| {
                    let mut value = [0.0; 6];
                    for (ip, point) in at_points.iter().enumerate() {
                        let weight = if ip == corner {
                            A4_DIAGONAL
                        } else {
                            A4_OFF_DIAGONAL
                        };
                        for (v, p) in value.iter_mut().zip(point) {
                            *v += weight * p;
                        }
                    }
                    value
                })
                .collect();
            for [a, b] in EDGES {
                let mean = std::array::from_fn(|k| 0.5 * (nodes[a][k] + nodes[b][k]));
                nodes.push(mean);
            }
            nodes
        }
    }
}

/// Midside nodes of C3D10 as their two edge corners (0-based); empty for C3D4.
pub fn midside_edges(tet: Tet) -> &'static [[usize; 2]] {
    match tet {
        Tet::Linear => &[],
        Tet::Quadratic => &EDGES,
    }
}
