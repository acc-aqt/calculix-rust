//! C3D4 / C3D10 patch tests: a distorted mesh of the unit cube (each hexahedral cell split
//! into 6 conforming Kuhn tetrahedra) under a uniform tension applied as face pressure on
//! x=1 must reproduce the exact linear displacement field and the exact constant stress
//! and strain at every integration point.

mod common;

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use common::patch::{PatchMesh, STRESS, assert_patch_reproduces_uniaxial_field};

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

/// Kuhn split of every cell; with `quadratic`, straight-edged C3D10 with midside nodes at
/// the edge midpoints (shared between neighbours).
fn tet_mesh(quadratic: bool) -> PatchMesh {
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
    PatchMesh {
        nodes: coords,
        elements,
    }
}

/// A uniform tension as pressure on every element face in the plane x=1.
fn loads(mesh: &PatchMesh) -> String {
    let mut cards = String::from("*DLOAD\n");
    for (index, nodes) in mesh.elements.iter().enumerate() {
        for (face, corners) in TET_FACES.iter().enumerate() {
            if corners.iter().all(|&a| mesh.nodes[&nodes[a]][0] == 1.0) {
                writeln!(cards, "{},P{},{}", index + 1, face + 1, -STRESS).unwrap();
            }
        }
    }
    cards
}

fn assert_tet_patch(element_type: &str, nu: f64, points_per_element: usize) {
    let mesh = tet_mesh(element_type == "C3D10");
    assert_patch_reproduces_uniaxial_field(
        element_type,
        &mesh,
        nu,
        &loads(&mesh),
        points_per_element,
    );
}

#[test]
fn distorted_c3d4_patch_reproduces_uniaxial_strain_without_poisson_coupling() {
    assert_tet_patch("C3D4", 0.0, 1);
}

#[test]
fn distorted_c3d4_patch_reproduces_uniaxial_strain_with_poisson_contraction() {
    assert_tet_patch("C3D4", 0.3, 1);
}

#[test]
fn distorted_c3d10_patch_reproduces_uniaxial_strain_without_poisson_coupling() {
    assert_tet_patch("C3D10", 0.0, 4);
}

#[test]
fn distorted_c3d10_patch_reproduces_uniaxial_strain_with_poisson_contraction() {
    assert_tet_patch("C3D10", 0.3, 4);
}
