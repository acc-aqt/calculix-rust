//! Generic isoparametric solid kernels (ccx e_c3d.f / resultsmech.f) over any node count:
//! an element supplies its shape functions and integration rule, this module does the
//! Jacobian, B matrix, stiffness, body forces and IP strains.

use super::ElementStiffness;
use crate::material::ElasticityMatrix;

/// A volume integration point: natural coordinates and weight.
pub type VolumePoint = ([f64; 3], f64);

/// Shape functions N(xi) and their natural derivatives dN/d(xi, eta, zeta).
pub struct ShapeFunctions {
    pub values: fn([f64; 3]) -> Vec<f64>,
    pub derivatives: fn([f64; 3]) -> Vec<[f64; 3]>,
}

/// Global derivatives dN/dx and det J at a natural point.
fn global_derivatives(
    shape: &ShapeFunctions,
    coords: &[[f64; 3]],
    point: [f64; 3],
) -> Result<(Vec<[f64; 3]>, f64), String> {
    let local = (shape.derivatives)(point);
    // jacobian[i][j] = d x_j / d xi_i
    let mut jacobian = [[0.0; 3]; 3];
    for (dn, x) in local.iter().zip(coords) {
        for i in 0..3 {
            for j in 0..3 {
                jacobian[i][j] += dn[i] * x[j];
            }
        }
    }
    let (inverse, det) = invert3(&jacobian);
    if det < 1e-20 {
        return Err(format!("nonpositive jacobian ({det:e})"));
    }
    let global = local
        .iter()
        .map(|dn| {
            let mut g = [0.0; 3];
            for (j, gj) in g.iter_mut().enumerate() {
                *gj = (0..3).map(|i| inverse[j][i] * dn[i]).sum();
            }
            g
        })
        .collect();
    Ok((global, det))
}

fn invert3(m: &[[f64; 3]; 3]) -> ([[f64; 3]; 3], f64) {
    let cofactor = |r: usize, c: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (c1, c2) = ((c + 1) % 3, (c + 2) % 3);
        m[r1][c1] * m[r2][c2] - m[r1][c2] * m[r2][c1]
    };
    let det = (0..3).map(|c| m[0][c] * cofactor(0, c)).sum::<f64>();
    let mut inverse = [[0.0; 3]; 3];
    for (r, row) in inverse.iter_mut().enumerate() {
        for (c, value) in row.iter_mut().enumerate() {
            *value = cofactor(c, r) / det;
        }
    }
    (inverse, det)
}

/// Strain-displacement matrix (6 x 3n), engineering shear, order xx, yy, zz, xy, xz, yz.
fn b_matrix(dn: &[[f64; 3]]) -> [Vec<f64>; 6] {
    let mut b: [Vec<f64>; 6] = std::array::from_fn(|_| vec![0.0; 3 * dn.len()]);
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

/// `K = sum_ip B^T D B detJ w`.
pub fn stiffness(
    shape: &ShapeFunctions,
    points: &[VolumePoint],
    coords: &[[f64; 3]],
    d: &ElasticityMatrix,
) -> Result<ElementStiffness, String> {
    let size = 3 * coords.len();
    let mut k = vec![0.0; size * size];
    for &(point, weight) in points {
        let (dn, det) = global_derivatives(shape, coords, point)?;
        let b = b_matrix(&dn);
        let db: [Vec<f64>; 6] = std::array::from_fn(|i| {
            (0..size)
                .map(|c| (0..6).map(|j| d[i][j] * b[j][c]).sum::<f64>() * det * weight)
                .collect()
        });
        for r in 0..size {
            for c in 0..size {
                k[r * size + c] += (0..6).map(|i| b[i][r] * db[i][c]).sum::<f64>();
            }
        }
    }
    Ok(ElementStiffness { size, values: k })
}

/// `f_a = sum_ip N_a f detJ w` for a uniform force per unit volume.
pub fn body_forces(
    shape: &ShapeFunctions,
    points: &[VolumePoint],
    coords: &[[f64; 3]],
    force_per_volume: [f64; 3],
) -> Result<Vec<f64>, String> {
    let mut forces = vec![0.0; 3 * coords.len()];
    for &(point, weight) in points {
        let (_, det) = global_derivatives(shape, coords, point)?;
        for (a, n_a) in (shape.values)(point).into_iter().enumerate() {
            for j in 0..3 {
                forces[3 * a + j] += force_per_volume[j] * n_a * det * weight;
            }
        }
    }
    Ok(forces)
}

/// Engineering strains at the integration points, in rule order.
pub fn strains(
    shape: &ShapeFunctions,
    points: &[VolumePoint],
    coords: &[[f64; 3]],
    u: &[f64],
) -> Result<Vec<[f64; 6]>, String> {
    points
        .iter()
        .map(|&(point, _)| {
            let (dn, _) = global_derivatives(shape, coords, point)?;
            let b = b_matrix(&dn);
            Ok(b.map(|row| row.iter().zip(u).map(|(bi, ui)| bi * ui).sum()))
        })
        .collect()
}
