//! C3D8 and C3D8R patch test: a distorted 2x2x2 mesh of the unit cube under uniaxial tension must
//! reproduce the exact linear displacement field (constant strain) of elasticity theory,
//! and the exact constant stress and strain at every integration point.

mod common;

use std::collections::BTreeMap;
use std::fmt::Write as _;

use common::patch::{PatchMesh, STRESS, assert_patch_reproduces_uniaxial_field};

fn node_id(i: usize, j: usize, k: usize) -> usize {
    1 + i + 3 * (j + 3 * k)
}

/// Interior and in-plane boundary nodes are moved; the loaded face x=1 stays regular so the
/// nodal loads below are the exact consistent loads of a unit traction.
fn hex_mesh() -> PatchMesh {
    let moved: BTreeMap<usize, [f64; 3]> = [
        (node_id(1, 1, 1), [0.55, 0.45, 0.6]),
        (node_id(0, 1, 1), [0.0, 0.6, 0.42]),
        (node_id(1, 0, 1), [0.4, 0.0, 0.58]),
        (node_id(1, 1, 0), [0.57, 0.43, 0.0]),
        (node_id(1, 2, 1), [0.45, 1.0, 0.55]),
        (node_id(1, 1, 2), [0.42, 0.56, 1.0]),
        (node_id(0, 0, 1), [0.0, 0.0, 0.47]),
    ]
    .into();
    let mut nodes = BTreeMap::new();
    let mut elements = Vec::new();
    for k in 0..3 {
        for j in 0..3 {
            for i in 0..3 {
                let id = node_id(i, j, k);
                let regular = [i as f64 * 0.5, j as f64 * 0.5, k as f64 * 0.5];
                nodes.insert(id, *moved.get(&id).unwrap_or(&regular));
                if i < 2 && j < 2 && k < 2 {
                    elements.push(vec![
                        node_id(i, j, k),
                        node_id(i + 1, j, k),
                        node_id(i + 1, j + 1, k),
                        node_id(i, j + 1, k),
                        node_id(i, j, k + 1),
                        node_id(i + 1, j, k + 1),
                        node_id(i + 1, j + 1, k + 1),
                        node_id(i, j + 1, k + 1),
                    ]);
                }
            }
        }
    }
    PatchMesh { nodes, elements }
}

/// Consistent nodal loads of a unit traction on the regular face x=1.
fn loads() -> String {
    let mut cards = String::from("*CLOAD\n");
    let edge_weight = |n: usize| if n == 1 { 0.5 } else { 0.25 };
    for k in 0..3 {
        for j in 0..3 {
            let force = STRESS * edge_weight(j) * edge_weight(k);
            writeln!(cards, "{},1,{force}", node_id(2, j, k)).unwrap();
        }
    }
    cards
}

fn assert_hex_patch(element_type: &str, points_per_element: usize, nu: f64) {
    assert_patch_reproduces_uniaxial_field(
        element_type,
        &hex_mesh(),
        nu,
        &loads(),
        points_per_element,
    );
}

#[test]
fn distorted_c3d8_patch_reproduces_uniaxial_strain_without_poisson_coupling() {
    assert_hex_patch("C3D8", 8, 0.0);
}

#[test]
fn distorted_c3d8_patch_reproduces_uniaxial_strain_with_poisson_contraction() {
    assert_hex_patch("C3D8", 8, 0.3);
}

#[test]
fn distorted_c3d8r_patch_reproduces_uniaxial_strain_without_poisson_coupling() {
    assert_hex_patch("C3D8R", 1, 0.0);
}

#[test]
fn distorted_c3d8r_patch_reproduces_uniaxial_strain_with_poisson_contraction() {
    assert_hex_patch("C3D8R", 1, 0.3);
}
