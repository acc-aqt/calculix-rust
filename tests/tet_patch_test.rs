//! C3D4 / C3D10 patch tests: a distorted mesh of the unit cube (each hexahedral cell split
//! into 6 conforming Kuhn tetrahedra) under a uniform tension applied as face pressure on
//! x=1 must reproduce the exact linear displacement field and the exact constant stress
//! and strain at every integration point.

mod common;

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

const E: f64 = 1000.0;
const STRESS: f64 = 1.0;

/// ccx `ifacet` corner nodes (0-based) of the four tet faces.
const TET_FACES: [[usize; 3]; 4] = [[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]];
/// C3D10 midside nodes 5..10 as corner pairs (0-based).
const TET_EDGES: [[usize; 2]; 6] = [[0, 1], [1, 2], [2, 0], [0, 3], [1, 3], [2, 3]];

fn grid_id(i: usize, j: usize, k: usize) -> usize {
    1 + i + 3 * (j + 3 * k)
}

/// Grid nodes of a 2x2x2 cube mesh with moved interior and in-plane boundary nodes.
fn grid_coordinates() -> BTreeMap<usize, [f64; 3]> {
    let moved: HashMap<usize, [f64; 3]> = [
        (grid_id(1, 1, 1), [0.55, 0.45, 0.6]),
        (grid_id(0, 1, 1), [0.0, 0.6, 0.42]),
        (grid_id(1, 0, 1), [0.4, 0.0, 0.58]),
        (grid_id(1, 1, 0), [0.57, 0.43, 0.0]),
        (grid_id(1, 2, 1), [0.45, 1.0, 0.55]),
        (grid_id(1, 1, 2), [0.42, 0.56, 1.0]),
        (grid_id(2, 1, 1), [1.0, 0.53, 0.44]),
    ]
    .into();
    let mut coords = BTreeMap::new();
    for k in 0..3 {
        for j in 0..3 {
            for i in 0..3 {
                let id = grid_id(i, j, k);
                let regular = [i as f64 * 0.5, j as f64 * 0.5, k as f64 * 0.5];
                coords.insert(id, *moved.get(&id).unwrap_or(&regular));
            }
        }
    }
    coords
}

fn signed_volume(c: [[f64; 3]; 4]) -> f64 {
    let d = |a: usize| [0, 1, 2].map(|j| c[a][j] - c[0][j]);
    let (a, b, e) = (d(1), d(2), d(3));
    a[0] * (b[1] * e[2] - b[2] * e[1]) - a[1] * (b[0] * e[2] - b[2] * e[0])
        + a[2] * (b[0] * e[1] - b[1] * e[0])
}

struct Mesh {
    coords: BTreeMap<usize, [f64; 3]>,
    elements: Vec<Vec<usize>>,
}

/// Kuhn split of every cell; with `quadratic`, straight-edged C3D10 with midside nodes at
/// the edge midpoints (shared between neighbours).
fn tet_mesh(quadratic: bool) -> Mesh {
    let mut coords = grid_coordinates();
    let mut midside: HashMap<(usize, usize), usize> = HashMap::new();
    let mut elements = Vec::new();
    let axes = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    for k in 0..2 {
        for j in 0..2 {
            for i in 0..2 {
                for order in axes {
                    let mut at = [i, j, k];
                    let mut corners = vec![grid_id(at[0], at[1], at[2])];
                    for axis in order {
                        at[axis] += 1;
                        corners.push(grid_id(at[0], at[1], at[2]));
                    }
                    let points = |n: &[usize]| [0, 1, 2, 3].map(|a| coords[&n[a]]);
                    if signed_volume(points(&corners)) < 0.0 {
                        corners.swap(1, 2);
                    }
                    assert!(signed_volume(points(&corners)) > 1e-3, "inverted tet");
                    let mut nodes = corners.clone();
                    if quadratic {
                        for [a, b] in TET_EDGES {
                            let key = (corners[a].min(corners[b]), corners[a].max(corners[b]));
                            let next = 100 + midside.len();
                            let id = *midside.entry(key).or_insert(next);
                            let (pa, pb) = (coords[&corners[a]], coords[&corners[b]]);
                            coords.insert(id, [0, 1, 2].map(|d| 0.5 * (pa[d] + pb[d])));
                            nodes.push(id);
                        }
                    }
                    elements.push(nodes);
                }
            }
        }
    }
    Mesh { coords, elements }
}

fn nset(deck: &mut String, name: &str, coords: &BTreeMap<usize, [f64; 3]>, axis: usize) {
    let ids: Vec<String> = coords
        .iter()
        .filter(|(_, x)| x[axis] == 0.0)
        .map(|(id, _)| id.to_string())
        .collect();
    writeln!(deck, "*NSET,NSET={name}").unwrap();
    for chunk in ids.chunks(8) {
        writeln!(deck, "{}", chunk.join(",")).unwrap();
    }
}

fn patch_deck(kind: &str, mesh: &Mesh, nu: f64) -> String {
    let mut deck = String::from("*NODE,NSET=NALL\n");
    for (id, [x, y, z]) in &mesh.coords {
        writeln!(deck, "{id},{x},{y},{z}").unwrap();
    }
    writeln!(deck, "*ELEMENT,TYPE={kind},ELSET=EALL").unwrap();
    for (index, nodes) in mesh.elements.iter().enumerate() {
        let nodes: Vec<String> = nodes.iter().map(ToString::to_string).collect();
        writeln!(deck, "{},{}", index + 1, nodes.join(",")).unwrap();
    }
    nset(&mut deck, "XMIN", &mesh.coords, 0);
    nset(&mut deck, "YMIN", &mesh.coords, 1);
    nset(&mut deck, "ZMIN", &mesh.coords, 2);
    write!(
        deck,
        "*BOUNDARY\nXMIN,1\nYMIN,2\nZMIN,3\n*MATERIAL,NAME=M\n*ELASTIC\n{E},{nu}\n\
         *SOLID SECTION,ELSET=EALL,MATERIAL=M\n*STEP\n*STATIC\n*DLOAD\n"
    )
    .unwrap();
    for (index, nodes) in mesh.elements.iter().enumerate() {
        for (face, corners) in TET_FACES.iter().enumerate() {
            if corners.iter().all(|&a| mesh.coords[&nodes[a]][0] == 1.0) {
                writeln!(deck, "{},P{},{}", index + 1, face + 1, -STRESS).unwrap();
            }
        }
    }
    deck.push_str(
        "*NODE PRINT,NSET=NALL\nU\n*NODE PRINT,NSET=XMIN,TOTALS=ONLY\nRF\n\
         *EL PRINT,ELSET=EALL\nS,E\n*END STEP\n",
    );
    deck
}

fn assert_patch_reproduces_uniaxial_field(kind: &str, nu: f64, points_per_element: usize) {
    let mesh = tet_mesh(kind == "C3D10");
    let run = common::run_deck("patch", &patch_deck(kind, &mesh, nu));
    assert!(run.succeeded(), "ccx-rs failed:\n{}", run.stderr);
    let dat = run.dat();

    let strain = STRESS / E;
    let displacements = dat.block(0, "displacements (vx,vy,vz)", "NALL");
    assert_eq!(displacements.rows.len(), mesh.coords.len());
    for row in &displacements.rows {
        let [x, y, z] = mesh.coords[&(row.ids[0] as usize)];
        let exact = [strain * x, -nu * strain * y, -nu * strain * z];
        for (got, want) in row.values.iter().zip(exact) {
            assert!(
                (got - want).abs() <= 1e-10 * strain,
                "node {}: U {:?} vs exact {exact:?}",
                row.ids[0],
                row.values
            );
        }
    }

    let total = &dat.block(0, "total force (fx,fy,fz)", "XMIN").rows[0].values;
    for (got, want) in total.iter().zip([-STRESS, 0.0, 0.0]) {
        assert!(
            (got - want).abs() <= 1e-10 * STRESS,
            "reaction total {total:?}"
        );
    }

    let exact_stress = [STRESS, 0.0, 0.0, 0.0, 0.0, 0.0];
    let exact_strain = [strain, -nu * strain, -nu * strain, 0.0, 0.0, 0.0];
    for (block_kind, exact) in [
        (
            "stresses (elem, integ.pnt.,sxx,syy,szz,sxy,sxz,syz)",
            exact_stress,
        ),
        (
            "strains (elem, integ.pnt.,exx,eyy,ezz,exy,exz,eyz)",
            exact_strain,
        ),
    ] {
        let block = dat.block(0, block_kind, "EALL");
        assert_eq!(
            block.rows.len(),
            mesh.elements.len() * points_per_element,
            "{block_kind}"
        );
        for row in &block.rows {
            for (got, want) in row.values.iter().zip(exact) {
                assert!(
                    (got - want).abs() <= 1e-10 * exact[0],
                    "{block_kind}, element {} point {}: {:?} vs exact {exact:?}",
                    row.ids[0],
                    row.ids[1],
                    row.values
                );
            }
        }
    }
}

#[test]
fn distorted_c3d4_patch_reproduces_uniaxial_strain_without_poisson_coupling() {
    assert_patch_reproduces_uniaxial_field("C3D4", 0.0, 1);
}

#[test]
fn distorted_c3d4_patch_reproduces_uniaxial_strain_with_poisson_contraction() {
    assert_patch_reproduces_uniaxial_field("C3D4", 0.3, 1);
}

#[test]
fn distorted_c3d10_patch_reproduces_uniaxial_strain_without_poisson_coupling() {
    assert_patch_reproduces_uniaxial_field("C3D10", 0.0, 4);
}

#[test]
fn distorted_c3d10_patch_reproduces_uniaxial_strain_with_poisson_contraction() {
    assert_patch_reproduces_uniaxial_field("C3D10", 0.3, 4);
}
