//! Generic isoparametric solid element (ccx e_c3d.f / resultsmech.f): stiffness, body
//! forces and integration-point strains from a shape-function routine and a volume rule.
//! Strain order xx, yy, zz, xy, xz, yz with engineering shear; DOFs node-major.

use super::ElementStiffness;
use crate::material::ElasticityMatrix;

/// A volume integration point: natural coordinates and weight.
pub type VolumePoint = ([f64; 3], f64);

/// Shape functions N and their local derivatives dN/d(xi, eta, zeta) at a point.
pub type ShapeFunctions = fn([f64; 3]) -> (Vec<f64>, Vec<[f64; 3]>);

pub struct Isoparametric {
    pub shape: ShapeFunctions,
    /// The stiffness rule; strains are reported at these points, in this order.
    pub points: &'static [VolumePoint],
}

impl Isoparametric {
    pub fn stiffness(
        &self,
        coords: &[[f64; 3]],
        d: &ElasticityMatrix,
    ) -> Result<ElementStiffness, String> {
        let size = 3 * coords.len();
        let mut k = vec![0.0; size * size];
        for &(point, weight) in self.points {
            let (_, dn, det) = self.evaluate(coords, point)?;
            let b = b_matrix(&dn);
            let scale = det * weight;
            let db: Vec<Vec<f64>> = d
                .iter()
                .map(|d_row| {
                    (0..size)
                        .map(|c| (0..6).map(|j| d_row[j] * b[j][c]).sum::<f64>() * scale)
                        .collect()
                })
                .collect();
            for r in 0..size {
                for c in 0..size {
                    k[r * size + c] += (0..6).map(|i| b[i][r] * db[i][c]).sum::<f64>();
                }
            }
        }
        Ok(ElementStiffness { size, values: k })
    }

    pub fn body_forces(
        &self,
        coords: &[[f64; 3]],
        force_per_volume: [f64; 3],
    ) -> Result<Vec<f64>, String> {
        let mut forces = vec![0.0; 3 * coords.len()];
        for &(point, weight) in self.points {
            let (n, _, det) = self.evaluate(coords, point)?;
            for (a, n_a) in n.into_iter().enumerate() {
                for j in 0..3 {
                    forces[3 * a + j] += force_per_volume[j] * n_a * det * weight;
                }
            }
        }
        Ok(forces)
    }

    pub fn strains(&self, coords: &[[f64; 3]], u: &[f64]) -> Result<Vec<[f64; 6]>, String> {
        self.points
            .iter()
            .map(|&(point, _)| {
                let (_, dn, _) = self.evaluate(coords, point)?;
                let b = b_matrix(&dn);
                Ok(std::array::from_fn(|i| {
                    b[i].iter().zip(u).map(|(bi, ui)| bi * ui).sum()
                }))
            })
            .collect()
    }

    /// N, global derivatives dN/dx and det J at a point.
    fn evaluate(
        &self,
        coords: &[[f64; 3]],
        point: [f64; 3],
    ) -> Result<(Vec<f64>, Vec<[f64; 3]>, f64), String> {
        let (n, local) = (self.shape)(point);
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
            .map(|dn| std::array::from_fn(|j| (0..3).map(|i| inverse[j][i] * dn[i]).sum()))
            .collect();
        Ok((n, global, det))
    }
}

fn invert3(m: &[[f64; 3]; 3]) -> ([[f64; 3]; 3], f64) {
    let cofactor = |r: usize, c: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (c1, c2) = ((c + 1) % 3, (c + 2) % 3);
        m[r1][c1] * m[r2][c2] - m[r1][c2] * m[r2][c1]
    };
    let det = (0..3).map(|c| m[0][c] * cofactor(0, c)).sum::<f64>();
    let inverse = std::array::from_fn(|r| std::array::from_fn(|c| cofactor(c, r) / det));
    (inverse, det)
}

/// Strain-displacement matrix (6 x 3n).
fn b_matrix(dn: &[[f64; 3]]) -> [Vec<f64>; 6] {
    let mut b: [Vec<f64>; 6] = std::array::from_fn(|_| vec![0.0; 3 * dn.len()]);
    for (a, &[dx, dy, dz]) in dn.iter().enumerate() {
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

/// Integration-point tensors extrapolated to nodes with a literal ccx extrapolate.f matrix
/// (rows = nodes, columns = integration points), followed by the midside nodes `(a, b)`
/// (0-based edge corners), each the mean of its two corners (extrapolate.f).
pub fn extrapolate<const P: usize>(
    matrix: &[[f64; P]],
    midsides: &[(usize, usize)],
    at_points: &[[f64; 6]],
) -> Vec<[f64; 6]> {
    let mut nodes: Vec<[f64; 6]> = matrix
        .iter()
        .map(|weights| {
            std::array::from_fn(|k| weights.iter().zip(at_points).map(|(w, p)| w * p[k]).sum())
        })
        .collect();
    for &(a, b) in midsides {
        let value = std::array::from_fn(|k| (nodes[a][k] + nodes[b][k]) / 2.0);
        nodes.push(value);
    }
    nodes
}
