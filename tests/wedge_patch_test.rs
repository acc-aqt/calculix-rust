//! Wedge patch tests (displacement patch test): a distorted mesh of the unit cube, each of
//! its 2x2x2 hexahedral cells split into two wedges, with the exact linear field
//! u = eps * x prescribed on every boundary node. Interior displacements and the stress and
//! strain at every integration point must be exact. Strain, coordinates and material are
//! chosen so the exact values are short decimals that the 7-digit .dat prints exactly.

mod common;

use std::collections::BTreeMap;
use std::fmt::Write as _;

/// Tensor strain (symmetric).
const EPS: [[f64; 3]; 3] = [
    [1e-3, 2e-4, -3e-4],
    [2e-4, -5e-4, 1e-4],
    [-3e-4, 1e-4, 8e-4],
];
const E: f64 = 1000.0;
const NU: f64 = 0.25;

type Corner = (usize, usize, usize);

fn corner_position((i, j, k): Corner) -> [f64; 3] {
    let moved: BTreeMap<Corner, [f64; 3]> = [
        ((1, 1, 1), [0.55, 0.45, 0.6]),
        ((1, 0, 1), [0.4, 0.0, 0.58]),
        ((0, 1, 1), [0.0, 0.6, 0.42]),
        ((1, 1, 0), [0.57, 0.43, 0.0]),
        ((1, 2, 1), [0.45, 1.0, 0.55]),
        ((1, 1, 2), [0.42, 0.56, 1.0]),
        ((2, 1, 1), [1.0, 0.53, 0.44]),
    ]
    .into();
    moved
        .get(&(i, j, k))
        .copied()
        .unwrap_or([i as f64 * 0.5, j as f64 * 0.5, k as f64 * 0.5])
}

#[derive(Default)]
struct Mesh {
    nodes: BTreeMap<usize, [f64; 3]>,
    ids: BTreeMap<String, usize>,
    boundary: Vec<usize>,
    elements: Vec<Vec<usize>>,
}

impl Mesh {
    fn node(&mut self, key: String, position: [f64; 3], on_boundary: bool) -> usize {
        if let Some(&id) = self.ids.get(&key) {
            return id;
        }
        let id = self.nodes.len() + 1;
        self.ids.insert(key, id);
        self.nodes.insert(id, position);
        if on_boundary {
            self.boundary.push(id);
        }
        id
    }

    fn corner(&mut self, c: Corner) -> usize {
        let on_boundary = [c.0, c.1, c.2].iter().any(|&v| v == 0 || v == 2);
        self.node(format!("{c:?}"), corner_position(c), on_boundary)
    }

    /// Midside node at the edge midpoint (straight edges: with curved edges the quadrature
    /// no longer integrates the patch-test equilibrium exactly).
    fn midside(&mut self, a: Corner, b: Corner) -> usize {
        let (a, b) = if a < b { (a, b) } else { (b, a) };
        let (pa, pb) = (corner_position(a), corner_position(b));
        let on_boundary = (0..3).any(|d| {
            let (va, vb) = ([a.0, a.1, a.2][d], [b.0, b.1, b.2][d]);
            va == vb && (va == 0 || va == 2)
        });
        let position = std::array::from_fn(|d| (pa[d] + pb[d]) / 2.0);
        self.node(format!("{a:?}{b:?}"), position, on_boundary)
    }
}

fn wedge_mesh(quadratic: bool) -> Mesh {
    let mut mesh = Mesh::default();
    for k in 0..2 {
        for j in 0..2 {
            for i in 0..2 {
                let (p00, p10, p11, p01) = ((i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1));
                for tri in [[p00, p10, p11], [p00, p11, p01]] {
                    let bottom = tri.map(|(a, b)| (a, b, k));
                    let top = tri.map(|(a, b)| (a, b, k + 1));
                    let mut nodes: Vec<usize> =
                        bottom.iter().chain(&top).map(|&c| mesh.corner(c)).collect();
                    if quadratic {
                        for (a, b) in [
                            (bottom[0], bottom[1]),
                            (bottom[1], bottom[2]),
                            (bottom[2], bottom[0]),
                            (top[0], top[1]),
                            (top[1], top[2]),
                            (top[2], top[0]),
                            (bottom[0], top[0]),
                            (bottom[1], top[1]),
                            (bottom[2], top[2]),
                        ] {
                            nodes.push(mesh.midside(a, b));
                        }
                    }
                    mesh.elements.push(nodes);
                }
            }
        }
    }
    mesh
}

fn exact_displacement(x: [f64; 3]) -> [f64; 3] {
    std::array::from_fn(|i| (0..3).map(|j| EPS[i][j] * x[j]).sum())
}

fn patch_deck(kind: &str, mesh: &Mesh) -> String {
    let mut deck = String::from("*NODE,NSET=NALL\n");
    for (id, [x, y, z]) in &mesh.nodes {
        writeln!(deck, "{id},{x},{y},{z}").unwrap();
    }
    writeln!(deck, "*ELEMENT,TYPE={kind},ELSET=EALL").unwrap();
    for (index, nodes) in mesh.elements.iter().enumerate() {
        let ids: Vec<String> = nodes.iter().map(ToString::to_string).collect();
        let (first, rest) = ids.split_at(ids.len().min(15));
        write!(deck, "{},{}", index + 1, first.join(",")).unwrap();
        if rest.is_empty() {
            deck.push('\n');
        } else {
            writeln!(deck, ",\n{}", rest.join(",")).unwrap();
        }
    }
    deck.push_str("*BOUNDARY\n");
    for id in &mesh.boundary {
        let u = exact_displacement(mesh.nodes[id]);
        for (dof, value) in u.iter().enumerate() {
            writeln!(deck, "{id},{},{},{value}", dof + 1, dof + 1).unwrap();
        }
    }
    write!(
        deck,
        "*MATERIAL,NAME=M\n*ELASTIC\n{E},{NU}\n*SOLID SECTION,ELSET=EALL,MATERIAL=M\n\
         *STEP\n*STATIC\n*NODE PRINT,NSET=NALL\nU\n*EL PRINT,ELSET=EALL\nS,E\n*END STEP\n"
    )
    .unwrap();
    deck
}

fn assert_close(what: &str, got: &[f64], want: &[f64], scale: f64) {
    for (g, w) in got.iter().zip(want) {
        assert!(
            (g - w).abs() <= 1e-10 * scale,
            "{what}: {got:?} vs exact {want:?}"
        );
    }
}

fn assert_patch_is_exact(kind: &str, quadratic: bool, points_per_element: usize) {
    let mesh = wedge_mesh(quadratic);
    let run = common::run_deck("patch", &patch_deck(kind, &mesh));
    assert!(run.succeeded(), "ccx-rs failed:\n{}", run.stderr);
    let dat = run.dat();

    let displacements = dat.block(0, "displacements (vx,vy,vz)", "NALL");
    assert_eq!(displacements.rows.len(), mesh.nodes.len());
    assert!(mesh.boundary.len() < mesh.nodes.len(), "no free nodes");
    for row in &displacements.rows {
        let id = row.ids[0] as usize;
        let exact = exact_displacement(mesh.nodes[&id]);
        assert_close(&format!("U at node {id}"), &row.values, &exact, 1e-3);
    }

    let tensor = |t: [[f64; 3]; 3]| [t[0][0], t[1][1], t[2][2], t[0][1], t[0][2], t[1][2]];
    let lambda = E * NU / ((1.0 + NU) * (1.0 - 2.0 * NU));
    let mu = E / (2.0 * (1.0 + NU));
    let trace = EPS[0][0] + EPS[1][1] + EPS[2][2];
    let stress: [[f64; 3]; 3] = std::array::from_fn(|i| {
        std::array::from_fn(|j| 2.0 * mu * EPS[i][j] + if i == j { lambda * trace } else { 0.0 })
    });
    for (kind_label, exact, scale) in [
        (
            "stresses (elem, integ.pnt.,sxx,syy,szz,sxy,sxz,syz)",
            tensor(stress),
            1.0,
        ),
        (
            "strains (elem, integ.pnt.,exx,eyy,ezz,exy,exz,eyz)",
            tensor(EPS),
            1e-3,
        ),
    ] {
        let block = dat.block(0, kind_label, "EALL");
        assert_eq!(
            block.rows.len(),
            mesh.elements.len() * points_per_element,
            "{kind_label}"
        );
        for row in &block.rows {
            let what = format!("{kind_label}, element {} point {}", row.ids[0], row.ids[1]);
            assert_close(&what, &row.values, &exact, scale);
        }
    }
}

#[test]
fn distorted_c3d6_patch_reproduces_a_general_linear_field_exactly() {
    assert_patch_is_exact("C3D6", false, 2);
}

#[test]
fn distorted_c3d15_patch_reproduces_a_general_linear_field_exactly() {
    assert_patch_is_exact("C3D15", true, 9);
}
