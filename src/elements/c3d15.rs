//! C3D15: 15-node quadratic wedge, 9-point rule gauss3d8 (ccx shape15w.f, e_c3d.f).
//! Corners as C3D6; midsides 7(1-2) 8(2-3) 9(3-1) 10(4-5) 11(5-6) 12(6-4) 13(1-4)
//! 14(2-5) 15(3-6).

use super::ElementStiffness;
use super::face::{self, FaceShape, QUAD_GAUSS_2X2, TRI_GAUSS_3};
use super::isoparametric::{self, Isoparametric, VolumePoint};
use crate::material::ElasticityMatrix;

/// gauss3d8: 3-point triangle rule (fastest) times 3-point Gauss in zeta.
const POINTS: [VolumePoint; 9] = {
    const A: f64 = 1.0 / 6.0;
    const B: f64 = 2.0 / 3.0;
    const G: f64 = 0.774_596_669_241_483_4;
    const W1: f64 = 5.0 / 54.0;
    const W2: f64 = 8.0 / 54.0;
    [
        ([A, A, -G], W1),
        ([B, A, -G], W1),
        ([A, B, -G], W1),
        ([A, A, 0.0], W2),
        ([B, A, 0.0], W2),
        ([A, B, 0.0], W2),
        ([A, A, G], W1),
        ([B, A, G], W1),
        ([A, B, G], W1),
    ]
};

const ELEMENT: Isoparametric = Isoparametric {
    shape: shape_functions,
    points: &POINTS,
};

fn shape_functions([xi, et, ze]: [f64; 3]) -> (Vec<f64>, Vec<[f64; 3]>) {
    let a = 1.0 - xi - et;
    let (zm, zp, zz) = (1.0 - ze, 1.0 + ze, 1.0 - ze * ze);
    let n = vec![
        -0.5 * a * zm * (2.0 * xi + 2.0 * et + ze),
        0.5 * xi * zm * (2.0 * xi - 2.0 - ze),
        0.5 * et * zm * (2.0 * et - 2.0 - ze),
        -0.5 * a * zp * (2.0 * xi + 2.0 * et - ze),
        0.5 * xi * zp * (2.0 * xi - 2.0 + ze),
        0.5 * et * zp * (2.0 * et - 2.0 + ze),
        2.0 * xi * a * zm,
        2.0 * xi * et * zm,
        2.0 * et * a * zm,
        2.0 * xi * a * zp,
        2.0 * xi * et * zp,
        2.0 * et * a * zp,
        a * zz,
        xi * zz,
        et * zz,
    ];
    let dn = vec![
        [
            0.5 * zm * (4.0 * xi + 4.0 * et + ze - 2.0),
            0.5 * zm * (4.0 * xi + 4.0 * et + ze - 2.0),
            a * (xi + et + ze - 0.5),
        ],
        [0.5 * zm * (4.0 * xi - ze - 2.0), 0.0, xi * (-xi + ze + 0.5)],
        [0.0, 0.5 * zm * (4.0 * et - ze - 2.0), et * (-et + ze + 0.5)],
        [
            0.5 * zp * (4.0 * xi + 4.0 * et - ze - 2.0),
            0.5 * zp * (4.0 * xi + 4.0 * et - ze - 2.0),
            a * (-xi - et + ze + 0.5),
        ],
        [0.5 * zp * (4.0 * xi + ze - 2.0), 0.0, xi * (xi + ze - 0.5)],
        [0.0, 0.5 * zp * (4.0 * et + ze - 2.0), et * (et + ze - 0.5)],
        [
            2.0 * zm * (1.0 - 2.0 * xi - et),
            -2.0 * xi * zm,
            -2.0 * xi * a,
        ],
        [2.0 * et * zm, 2.0 * xi * zm, -2.0 * xi * et],
        [
            -2.0 * et * zm,
            2.0 * zm * (1.0 - xi - 2.0 * et),
            -2.0 * et * a,
        ],
        [
            2.0 * zp * (1.0 - 2.0 * xi - et),
            -2.0 * xi * zp,
            2.0 * xi * a,
        ],
        [2.0 * et * zp, 2.0 * xi * zp, 2.0 * xi * et],
        [
            -2.0 * et * zp,
            2.0 * zp * (1.0 - xi - 2.0 * et),
            2.0 * et * a,
        ],
        [-zz, -zz, -2.0 * a * ze],
        [zz, 0.0, -2.0 * xi * ze],
        [0.0, zz, -2.0 * et * ze],
    ];
    (n, dn)
}

/// Face node tables (ccx e_c3d.f `ifacew`, 0-based), corners then midsides, ordered for an
/// outward normal. Faces 1-2 are triangles, 3-5 quads.
const FACES: [&[usize]; 5] = [
    &[0, 2, 1, 8, 7, 6],
    &[3, 4, 5, 9, 10, 11],
    &[0, 1, 4, 3, 6, 13, 9, 12],
    &[1, 2, 5, 4, 7, 14, 10, 13],
    &[3, 5, 2, 0, 11, 14, 8, 12],
];

pub fn stiffness(coords: &[[f64; 3]], d: &ElasticityMatrix) -> Result<ElementStiffness, String> {
    ELEMENT.stiffness(coords, d)
}

pub fn body_forces(coords: &[[f64; 3]], force_per_volume: [f64; 3]) -> Result<Vec<f64>, String> {
    ELEMENT.body_forces(coords, force_per_volume)
}

/// Engineering strains at the nine integration points, in gauss3d8 order.
pub fn strains(coords: &[[f64; 3]], u: &[f64]) -> Result<Vec<[f64; 6]>, String> {
    ELEMENT.strains(coords, u)
}

/// Triangular faces use the 3-point gauss2d5 rule, quad faces 2x2 gauss2d2.
pub fn pressure_forces(coords: &[[f64; 3]], face: usize, pressure: f64) -> Vec<f64> {
    let nodes = FACES[face - 1];
    let (shape, points): (_, &[face::FacePoint]) = if face <= 2 {
        (FaceShape::Tri6, &TRI_GAUSS_3)
    } else {
        (FaceShape::Quad8, &QUAD_GAUSS_2X2)
    };
    face::element_pressure_forces(coords, nodes, shape, pressure, points)
}

/// Midside nodes 7..15 as 0-based (corner, corner) pairs (extrapolate.f `nonei15`).
pub const MIDSIDES: [(usize, usize); 9] = [
    (0, 1),
    (1, 2),
    (2, 0),
    (3, 4),
    (4, 5),
    (5, 3),
    (0, 3),
    (1, 4),
    (2, 5),
];

/// ccx extrapolate.f `a9` (literal values, rows = corner nodes, columns = gauss3d8 points).
const EXTRAPOLATION: [[f64; 9]; 6] = [
    [
        1.63138, -0.32628, -0.32628, 0.55556, -0.11111, -0.11111, -0.52027, 0.10405, 0.10405,
    ],
    [
        -0.32628, 1.63138, -0.32628, -0.11111, 0.55556, -0.11111, 0.10405, -0.52027, 0.10405,
    ],
    [
        -0.32628, -0.32628, 1.63138, -0.11111, -0.11111, 0.55556, 0.10405, 0.10405, -0.52027,
    ],
    [
        -0.52027, 0.10405, 0.10405, 0.55556, -0.11111, -0.11111, 1.63138, -0.32628, -0.32628,
    ],
    [
        0.10405, -0.52027, 0.10405, -0.11111, 0.55556, -0.11111, -0.32628, 1.63138, -0.32628,
    ],
    [
        0.10405, 0.10405, -0.52027, -0.11111, -0.11111, 0.55556, -0.32628, -0.32628, 1.63138,
    ],
];

/// Integration-point tensors extrapolated to the corners; midside nodes get the mean of
/// their edge corners.
pub fn extrapolate(at_points: &[[f64; 6]]) -> Vec<[f64; 6]> {
    isoparametric::extrapolate(&EXTRAPOLATION, &MIDSIDES, at_points)
}
