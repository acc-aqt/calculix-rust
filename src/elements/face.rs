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

/// ccx gauss2d4: 1-point triangle rule in area coordinates (xi, eta), ccx literals.
pub const TRI_GAUSS_1: [FacePoint; 1] = [([0.333_333_333_333_333, 0.333_333_333_333_333], 0.5)];

/// ccx gauss2d5: 3-point triangle rule, ccx literals.
pub const TRI_GAUSS_3: [FacePoint; 3] = {
    const A: f64 = 0.166_666_666_666_667;
    const B: f64 = 0.666_666_666_666_667;
    const W: f64 = 0.166_666_666_666_666;
    [([A, A], W), ([B, A], W), ([A, B], W)]
};

/// Nodal forces on a linear triangle face (shape3tri.f, corners 1, 2, 3 at (0,0), (1,0),
/// (0,1)): `f_a = -N_a p (t_xi x t_eta) w` summed over `points`.
pub fn tri3_pressure(
    corners: &[[f64; 3]; 3],
    pressure: f64,
    points: &[FacePoint],
) -> [[f64; 3]; 3] {
    let mut forces = [[0.0; 3]; 3];
    for &([xi, eta], weight) in points {
        let shape = [1.0 - xi - eta, xi, eta];
        let derivatives = [[-1.0, -1.0], [1.0, 0.0], [0.0, 1.0]];
        add_face_point(&mut forces, corners, &shape, &derivatives, pressure, weight);
    }
    forces
}

/// Nodal forces on a quadratic triangle face (shape6tri.f): corners 1-3, then midside
/// nodes 4 (1-2), 5 (2-3), 6 (3-1).
pub fn tri6_pressure(nodes: &[[f64; 3]; 6], pressure: f64, points: &[FacePoint]) -> [[f64; 3]; 6] {
    let mut forces = [[0.0; 3]; 6];
    for &([xi, eta], weight) in points {
        let a = 1.0 - xi - eta;
        let shape = [
            a * (2.0 * a - 1.0),
            xi * (2.0 * xi - 1.0),
            eta * (2.0 * eta - 1.0),
            4.0 * xi * a,
            4.0 * xi * eta,
            4.0 * eta * a,
        ];
        let derivatives = [
            [1.0 - 4.0 * a, 1.0 - 4.0 * a],
            [4.0 * xi - 1.0, 0.0],
            [0.0, 4.0 * eta - 1.0],
            [4.0 * (a - xi), -4.0 * xi],
            [4.0 * eta, 4.0 * xi],
            [-4.0 * eta, 4.0 * (a - eta)],
        ];
        add_face_point(&mut forces, nodes, &shape, &derivatives, pressure, weight);
    }
    forces
}

/// Adds one integration point's `-N_a p (t_xi x t_eta) w` to `forces`, given the face shape
/// functions and their (xi, eta) derivatives at the point.
fn add_face_point(
    forces: &mut [[f64; 3]],
    nodes: &[[f64; 3]],
    shape: &[f64],
    derivatives: &[[f64; 2]],
    pressure: f64,
    weight: f64,
) {
    let mut t_xi = [0.0; 3];
    let mut t_eta = [0.0; 3];
    for (&[dn_dxi, dn_deta], x) in derivatives.iter().zip(nodes) {
        for j in 0..3 {
            t_xi[j] += dn_dxi * x[j];
            t_eta[j] += dn_deta * x[j];
        }
    }
    let normal = cross(t_xi, t_eta);
    for (force, n_a) in forces.iter_mut().zip(shape) {
        for j in 0..3 {
            force[j] -= n_a * pressure * normal[j] * weight;
        }
    }
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Nodal forces on a quadratic (serendipity) quad face (shape8q.f): corners 1-4 as in
/// `quad4_pressure`, then midside nodes 5 (1-2), 6 (2-3), 7 (3-4), 8 (4-1).
pub fn quad8_pressure(nodes: &[[f64; 3]; 8], pressure: f64, points: &[FacePoint]) -> [[f64; 3]; 8] {
    let mut forces = [[0.0; 3]; 8];
    for &([xi, eta], weight) in points {
        let mut shape = [0.0; 8];
        let mut derivatives = [[0.0; 2]; 8];
        for (a, [a_xi, a_eta]) in QUAD4_CORNERS.into_iter().enumerate() {
            let (s, t) = (1.0 + a_xi * xi, 1.0 + a_eta * eta);
            shape[a] = s * t * (a_xi * xi + a_eta * eta - 1.0) / 4.0;
            derivatives[a] = [
                a_xi * t * (2.0 * a_xi * xi + a_eta * eta) / 4.0,
                a_eta * s * (a_xi * xi + 2.0 * a_eta * eta) / 4.0,
            ];
        }
        let (xm, xp, ym, yp) = (1.0 - xi, 1.0 + xi, 1.0 - eta, 1.0 + eta);
        let (xx, yy) = (1.0 - xi * xi, 1.0 - eta * eta);
        shape[4..].copy_from_slice(&[xx * ym / 2.0, xp * yy / 2.0, xx * yp / 2.0, xm * yy / 2.0]);
        derivatives[4..].copy_from_slice(&[
            [-xi * ym, -xx / 2.0],
            [yy / 2.0, -eta * xp],
            [-xi * yp, xx / 2.0],
            [-yy / 2.0, -eta * xm],
        ]);
        add_face_point(&mut forces, nodes, &shape, &derivatives, pressure, weight);
    }
    forces
}
