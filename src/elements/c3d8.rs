//! C3D8: 8-node trilinear hexahedron, full 2x2x2 Gauss integration (ccx shape8h.f,
//! gauss3d2, e_c3d.f). Strain order xx, yy, zz, xy, xz, yz with engineering shear.

use super::ElementStiffness;
use super::face::{self, QUAD_GAUSS_2X2};
use crate::material::ElasticityMatrix;

pub(super) const NODES: usize = 8;
pub(super) const SIZE: usize = 3 * NODES;

/// Natural coordinates of the corner nodes (Abaqus/ccx numbering).
const CORNERS: [[f64; 3]; NODES] = [
    [-1.0, -1.0, -1.0],
    [1.0, -1.0, -1.0],
    [1.0, 1.0, -1.0],
    [-1.0, 1.0, -1.0],
    [-1.0, -1.0, 1.0],
    [1.0, -1.0, 1.0],
    [1.0, 1.0, 1.0],
    [-1.0, 1.0, 1.0],
];

/// Face node tables (ccx e_c3d.f `ifaceq`, 0-based), ordered for an outward normal.
pub(super) const FACES: [[usize; 4]; 6] = [
    [3, 2, 1, 0],
    [4, 5, 6, 7],
    [0, 1, 5, 4],
    [1, 2, 6, 5],
    [2, 3, 7, 6],
    [3, 0, 4, 7],
];

/// gauss3d2 order: xi fastest, then eta, then zeta; all weights are 1.
pub(super) fn integration_points() -> [[f64; 3]; 8] {
    let g = 1.0 / 3f64.sqrt();
    let mut points = [[0.0; 3]; 8];
    for (index, point) in points.iter_mut().enumerate() {
        let sign = |bit: usize| if index >> bit & 1 == 0 { -g } else { g };
        *point = [sign(0), sign(1), sign(2)];
    }
    points
}

fn shape_functions([xi, eta, zeta]: [f64; 3]) -> [f64; NODES] {
    CORNERS.map(|[a, b, c]| (1.0 + a * xi) * (1.0 + b * eta) * (1.0 + c * zeta) / 8.0)
}

/// dN/d(xi, eta, zeta) for all nodes at a point.
fn local_derivatives([xi, eta, zeta]: [f64; 3]) -> [[f64; 3]; NODES] {
    CORNERS.map(|[a, b, c]| {
        [
            a * (1.0 + b * eta) * (1.0 + c * zeta) / 8.0,
            b * (1.0 + a * xi) * (1.0 + c * zeta) / 8.0,
            c * (1.0 + a * xi) * (1.0 + b * eta) / 8.0,
        ]
    })
}

/// Global derivatives dN/dx and det J at a point.
fn global_derivatives(
    coords: &[[f64; 3]],
    point: [f64; 3],
) -> Result<([[f64; 3]; NODES], f64), String> {
    let (scaled, det) = det_scaled_derivatives(coords, point);
    if det < 1e-20 {
        return Err(format!("nonpositive jacobian ({det:e})"));
    }
    Ok((scaled.map(|g| g.map(|v| v / det)), det))
}

/// `det J · dN/dx` for all nodes and `det J` at a point (adjugate form, no inversion).
pub(super) fn det_scaled_derivatives(
    coords: &[[f64; 3]],
    point: [f64; 3],
) -> ([[f64; 3]; NODES], f64) {
    let local = local_derivatives(point);
    // jacobian[i][j] = d x_j / d xi_i
    let mut jacobian = [[0.0; 3]; 3];
    for (dn, x) in local.iter().zip(coords) {
        for i in 0..3 {
            for j in 0..3 {
                jacobian[i][j] += dn[i] * x[j];
            }
        }
    }
    let (adjugate, det) = adjugate3(&jacobian);
    let scaled = local.map(|dn| {
        let mut g = [0.0; 3];
        for (j, gj) in g.iter_mut().enumerate() {
            *gj = (0..3).map(|i| adjugate[j][i] * dn[i]).sum();
        }
        g
    });
    (scaled, det)
}

/// Adjugate (transposed cofactor matrix) and determinant: `inverse = adjugate / det`.
fn adjugate3(m: &[[f64; 3]; 3]) -> ([[f64; 3]; 3], f64) {
    let cofactor = |r: usize, c: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (c1, c2) = ((c + 1) % 3, (c + 2) % 3);
        m[r1][c1] * m[r2][c2] - m[r1][c2] * m[r2][c1]
    };
    let det = (0..3).map(|c| m[0][c] * cofactor(0, c)).sum::<f64>();
    let mut adjugate = [[0.0; 3]; 3];
    for (r, row) in adjugate.iter_mut().enumerate() {
        for (c, value) in row.iter_mut().enumerate() {
            *value = cofactor(c, r);
        }
    }
    (adjugate, det)
}

/// Strain-displacement matrix (6 x 24).
pub(super) fn b_matrix(dn: &[[f64; 3]; NODES]) -> [[f64; SIZE]; 6] {
    let mut b = [[0.0; SIZE]; 6];
    for (a, [dx, dy, dz]) in dn.iter().copied().enumerate() {
        let (ux, uy, uz) = (3 * a, 3 * a + 1, 3 * a + 2);
        b[0][ux] = dx;
        b[1][uy] = dy;
        b[2][uz] = dz;
        b[3][ux] = dy;
        b[3][uy] = dx;
        b[4][ux] = dz;
        b[4][uz] = dx;
        b[5][uy] = dz;
        b[5][uz] = dy;
    }
    b
}

pub fn stiffness(coords: &[[f64; 3]], d: &ElasticityMatrix) -> Result<ElementStiffness, String> {
    let mut k = vec![0.0; SIZE * SIZE];
    for point in integration_points() {
        let (dn, det) = global_derivatives(coords, point)?;
        let b = b_matrix(&dn);
        let mut db = [[0.0; SIZE]; 6];
        for i in 0..6 {
            for c in 0..SIZE {
                db[i][c] = (0..6).map(|j| d[i][j] * b[j][c]).sum::<f64>() * det;
            }
        }
        for r in 0..SIZE {
            for c in 0..SIZE {
                k[r * SIZE + c] += (0..6).map(|i| b[i][r] * db[i][c]).sum::<f64>();
            }
        }
    }
    Ok(ElementStiffness {
        size: SIZE,
        values: k,
    })
}

pub fn pressure_forces(coords: &[[f64; 3]], face: usize, pressure: f64) -> Vec<f64> {
    let nodes = FACES[face - 1];
    let corners = nodes.map(|n| coords[n]);
    let face_forces = face::quad4_pressure(&corners, pressure, &QUAD_GAUSS_2X2);
    let mut forces = vec![0.0; SIZE];
    for (node, force) in nodes.into_iter().zip(face_forces) {
        forces[3 * node..3 * node + 3].copy_from_slice(&force);
    }
    forces
}

pub fn body_forces(coords: &[[f64; 3]], force_per_volume: [f64; 3]) -> Result<Vec<f64>, String> {
    let mut forces = vec![0.0; SIZE];
    for point in integration_points() {
        let (_, det) = global_derivatives(coords, point)?;
        for (a, n_a) in shape_functions(point).into_iter().enumerate() {
            for j in 0..3 {
                forces[3 * a + j] += force_per_volume[j] * n_a * det;
            }
        }
    }
    Ok(forces)
}

/// Engineering strains at the integration points, in gauss3d2 order.
pub fn strains(coords: &[[f64; 3]], u: &[f64]) -> Result<Vec<[f64; 6]>, String> {
    integration_points()
        .into_iter()
        .map(|point| {
            let (dn, _) = global_derivatives(coords, point)?;
            let b = b_matrix(&dn);
            Ok(b.map(|row| row.iter().zip(u).map(|(bi, ui)| bi * ui).sum()))
        })
        .collect()
}

/// ccx extrapolate.f `a8` (literal rounded values), rows = nodes, columns = integration
/// points in gauss3d2 order.
const EXTRAPOLATION: [[f64; 8]; NODES] = [
    [2.549, -0.683, -0.683, 0.183, -0.683, 0.183, 0.183, -0.04904],
    [-0.683, 2.549, 0.183, -0.683, 0.183, -0.683, -0.04904, 0.183],
    [0.183, -0.683, -0.683, 2.549, -0.04904, 0.183, 0.183, -0.683],
    [-0.683, 0.183, 2.549, -0.683, 0.183, -0.04904, -0.683, 0.183],
    [-0.683, 0.183, 0.183, -0.04904, 2.549, -0.683, -0.683, 0.183],
    [0.183, -0.683, -0.04904, 0.183, -0.683, 2.549, 0.183, -0.683],
    [-0.04904, 0.183, 0.183, -0.683, 0.183, -0.683, -0.683, 2.549],
    [0.183, -0.04904, -0.683, 0.183, -0.683, 0.183, 2.549, -0.683],
];

/// Integration-point tensors extrapolated to the nodes.
pub fn extrapolate(at_points: &[[f64; 6]]) -> Vec<[f64; 6]> {
    EXTRAPOLATION
        .iter()
        .map(|weights| {
            let mut value = [0.0; 6];
            for (weight, point) in weights.iter().zip(at_points) {
                for (v, p) in value.iter_mut().zip(point) {
                    *v += weight * p;
                }
            }
            value
        })
        .collect()
}
