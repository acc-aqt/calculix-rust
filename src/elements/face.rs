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

/// ccx gauss2d1: one point at the quad centre, weight 4.
pub const QUAD_GAUSS_1: [FacePoint; 1] = [([0.0, 0.0], 4.0)];

/// ccx gauss2d4: one point at the triangle centroid, weight 1/2.
pub const TRI_GAUSS_1: [FacePoint; 1] = [([1.0 / 3.0, 1.0 / 3.0], 0.5)];

/// ccx gauss2d5: three points, weights 1/6.
pub const TRI_GAUSS_3: [FacePoint; 3] = [
    ([1.0 / 6.0, 1.0 / 6.0], 1.0 / 6.0),
    ([2.0 / 3.0, 1.0 / 6.0], 1.0 / 6.0),
    ([1.0 / 6.0, 2.0 / 3.0], 1.0 / 6.0),
];

/// Face interpolation (shape3tri.f, shape6tri.f, shape4q.f, shape8q.f). Triangles have
/// node 1 at (0,0), 2 at (1,0), 3 at (0,1) and midsides 4(1-2) 5(2-3) 6(3-1); quads have
/// corners at (-+1, -+1) counter-clockwise and midsides 5(1-2) 6(2-3) 7(3-4) 8(4-1).
#[derive(Debug, Clone, Copy)]
pub enum FaceShape {
    Tri3,
    Tri6,
    Quad4,
    Quad8,
}

impl FaceShape {
    /// N and dN/d(xi, eta) for all face nodes at a point.
    fn evaluate(self, [xi, eta]: [f64; 2]) -> (Vec<f64>, Vec<[f64; 2]>) {
        match self {
            FaceShape::Tri3 => (
                vec![1.0 - xi - eta, xi, eta],
                vec![[-1.0, -1.0], [1.0, 0.0], [0.0, 1.0]],
            ),
            FaceShape::Tri6 => {
                let a = 1.0 - xi - eta;
                (
                    vec![
                        a * (2.0 * a - 1.0),
                        xi * (2.0 * xi - 1.0),
                        eta * (2.0 * eta - 1.0),
                        4.0 * xi * a,
                        4.0 * xi * eta,
                        4.0 * eta * a,
                    ],
                    vec![
                        [1.0 - 4.0 * a, 1.0 - 4.0 * a],
                        [4.0 * xi - 1.0, 0.0],
                        [0.0, 4.0 * eta - 1.0],
                        [4.0 * (a - xi), -4.0 * xi],
                        [4.0 * eta, 4.0 * xi],
                        [-4.0 * eta, 4.0 * (a - eta)],
                    ],
                )
            }
            FaceShape::Quad4 => QUAD4_CORNERS
                .iter()
                .map(|&[a, b]| {
                    (
                        (1.0 + a * xi) * (1.0 + b * eta) / 4.0,
                        [a * (1.0 + b * eta) / 4.0, b * (1.0 + a * xi) / 4.0],
                    )
                })
                .unzip(),
            FaceShape::Quad8 => {
                let (mut n, mut dn): (Vec<f64>, Vec<[f64; 2]>) = QUAD4_CORNERS
                    .iter()
                    .map(|&[a, b]| {
                        (
                            (1.0 + a * xi) * (1.0 + b * eta) * (a * xi + b * eta - 1.0) / 4.0,
                            [
                                a * (1.0 + b * eta) * (2.0 * a * xi + b * eta) / 4.0,
                                b * (1.0 + a * xi) * (a * xi + 2.0 * b * eta) / 4.0,
                            ],
                        )
                    })
                    .unzip();
                n.extend([
                    (1.0 - xi * xi) * (1.0 - eta) / 2.0,
                    (1.0 + xi) * (1.0 - eta * eta) / 2.0,
                    (1.0 - xi * xi) * (1.0 + eta) / 2.0,
                    (1.0 - xi) * (1.0 - eta * eta) / 2.0,
                ]);
                dn.extend([
                    [-xi * (1.0 - eta), -(1.0 - xi * xi) / 2.0],
                    [(1.0 - eta * eta) / 2.0, -eta * (1.0 + xi)],
                    [-xi * (1.0 + eta), (1.0 - xi * xi) / 2.0],
                    [-(1.0 - eta * eta) / 2.0, -eta * (1.0 - xi)],
                ]);
                (n, dn)
            }
        }
    }
}

/// Element nodal forces (node-major, `3 * coords.len()`) of a uniform pressure on the face
/// whose element-local nodes are `face_nodes` (face-table order, corners then midsides):
/// `f_a = -N_a p (t_xi x t_eta) w` summed over `points`.
pub fn element_pressure_forces(
    coords: &[[f64; 3]],
    face_nodes: &[usize],
    shape: FaceShape,
    pressure: f64,
    points: &[FacePoint],
) -> Vec<f64> {
    let mut forces = vec![0.0; 3 * coords.len()];
    for &(point, weight) in points {
        let (n, dn) = shape.evaluate(point);
        let mut t_xi = [0.0; 3];
        let mut t_eta = [0.0; 3];
        for (&node, [dn_dxi, dn_deta]) in face_nodes.iter().zip(&dn) {
            for j in 0..3 {
                t_xi[j] += dn_dxi * coords[node][j];
                t_eta[j] += dn_deta * coords[node][j];
            }
        }
        let normal = cross(t_xi, t_eta);
        for (&node, n_a) in face_nodes.iter().zip(n) {
            for j in 0..3 {
                forces[3 * node + j] -= n_a * pressure * normal[j] * weight;
            }
        }
    }
    forces
}
