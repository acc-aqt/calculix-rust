//! Face-load integration shared by the solid elements (ccx e_c3d.f face loop,
//! shape4q.f). Face nodes are given in the element's face-table order, which makes
//! `t_xi x t_eta` the outward normal scaled by the area Jacobian.

/// A face integration point: natural coordinates (xi, eta) and weight.
pub type FacePoint = ([f64; 2], f64);

/// ccx gauss2d2: 2x2 Gauss, xi fastest; all weights are 1.
pub const QUAD_GAUSS_2X2: [FacePoint; 4] = {
    const G: f64 = 0.577_350_269_189_625_8;
    [
        ([-G, -G], 1.0),
        ([G, -G], 1.0),
        ([-G, G], 1.0),
        ([G, G], 1.0),
    ]
};

/// ccx gauss2d1: one point at the face centre, weight 4.
pub const QUAD_GAUSS_1: [FacePoint; 1] = [([0.0, 0.0], 4.0)];

/// Natural coordinates of the 4-node quad face corners (shape4q.f).
const QUAD4_CORNERS: [[f64; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];

/// Nodal forces on a bilinear quad face: `f_a = -N_a p (t_xi x t_eta) w` summed over `points`.
pub fn quad4_pressure(
    corners: &[[f64; 3]; 4],
    pressure: f64,
    points: &[FacePoint],
) -> [[f64; 3]; 4] {
    let mut forces = [[0.0; 3]; 4];
    for &([xi, eta], weight) in points {
        let mut t_xi = [0.0; 3];
        let mut t_eta = [0.0; 3];
        let mut shape = [0.0; 4];
        for (a, [a_xi, a_eta]) in QUAD4_CORNERS.into_iter().enumerate() {
            shape[a] = (1.0 + a_xi * xi) * (1.0 + a_eta * eta) / 4.0;
            let dn_dxi = a_xi * (1.0 + a_eta * eta) / 4.0;
            let dn_deta = a_eta * (1.0 + a_xi * xi) / 4.0;
            for j in 0..3 {
                t_xi[j] += dn_dxi * corners[a][j];
                t_eta[j] += dn_deta * corners[a][j];
            }
        }
        let normal = cross(t_xi, t_eta);
        for (force, n_a) in forces.iter_mut().zip(shape) {
            for j in 0..3 {
                force[j] -= n_a * pressure * normal[j] * weight;
            }
        }
    }
    forces
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
