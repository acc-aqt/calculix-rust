//! C3D20 / C3D20R patch test: a distorted 2x2x2 mesh of the unit cube under a uniform tension
//! applied as a face pressure must reproduce the exact linear displacement field and the exact
//! constant stress and strain at every integration point. C3D20 is also given curved edges;
//! C3D20R gets straight edges only, because its 2x2x2 rule does not integrate the internal
//! forces of a curved element exactly (it is not expected to pass the patch test there).

mod common;

use std::collections::BTreeMap;
use std::fmt::Write as _;

use common::patch::{PatchMesh, STRESS, assert_patch_reproduces_uniaxial_field};

const GRID: usize = 5;

/// Nodes live on a 5x5x5 half-step grid: corners at even indices, midside nodes where
/// exactly one index is odd.
fn node_id([i, j, k]: [usize; 3]) -> usize {
    1 + i + GRID * (j + GRID * k)
}

fn is_node(index: [usize; 3]) -> bool {
    index.iter().filter(|&&n| n % 2 == 1).count() <= 1
}

#[derive(Clone, Copy)]
enum Edges {
    /// Midside nodes at the midpoints of their (moved) corners.
    Straight,
    /// Some midside nodes off their chord.
    Curved,
}

/// Position of a grid point as the mean of the (possibly moved) corners of its edge.
fn midpoint(index: [usize; 3], moved: &BTreeMap<[usize; 3], [f64; 3]>) -> [f64; 3] {
    let corner = |index: [usize; 3]| *moved.get(&index).unwrap_or(&index.map(|n| n as f64 * 0.25));
    match index.iter().position(|&n| n % 2 == 1) {
        None => corner(index),
        Some(d) => {
            let (mut low, mut high) = (index, index);
            low[d] -= 1;
            high[d] += 1;
            let (a, b) = (corner(low), corner(high));
            [0, 1, 2].map(|i| (a[i] + b[i]) / 2.0)
        }
    }
}

/// Interior and in-plane boundary corner nodes are moved;
/// the loaded face x=1 stays a regular plane.
fn coordinates(edges: Edges) -> BTreeMap<usize, [f64; 3]> {
    let moved: BTreeMap<[usize; 3], [f64; 3]> = [
        ([2, 2, 2], [0.55, 0.45, 0.6]),
        ([0, 2, 2], [0.0, 0.6, 0.42]),
        ([2, 0, 2], [0.4, 0.0, 0.58]),
        ([2, 2, 0], [0.57, 0.43, 0.0]),
        ([2, 4, 2], [0.45, 1.0, 0.55]),
        ([2, 2, 4], [0.42, 0.56, 1.0]),
        ([0, 0, 2], [0.0, 0.0, 0.47]),
    ]
    .into();
    let curved: BTreeMap<[usize; 3], [f64; 3]> = [
        ([1, 2, 2], [0.3, 0.55, 0.5]),
        ([2, 3, 2], [0.48, 0.75, 0.62]),
        ([0, 1, 2], [0.0, 0.27, 0.46]),
    ]
    .into();
    let mut coords = BTreeMap::new();
    for k in 0..GRID {
        for j in 0..GRID {
            for i in 0..GRID {
                let index = [i, j, k];
                if !is_node(index) {
                    continue;
                }
                let position = match moved.get(&index) {
                    Some(&x) => x,
                    None => match (edges, curved.get(&index)) {
                        (Edges::Curved, Some(&x)) => x,
                        _ => midpoint(index, &moved),
                    },
                };
                coords.insert(node_id(index), position);
            }
        }
    }
    coords
}

/// Grid offsets of the 20 nodes in ccx order (corners, then midsides 9(1-2) ... 20(4-8)).
const ELEMENT_OFFSETS: [[usize; 3]; 20] = [
    [0, 0, 0],
    [2, 0, 0],
    [2, 2, 0],
    [0, 2, 0],
    [0, 0, 2],
    [2, 0, 2],
    [2, 2, 2],
    [0, 2, 2],
    [1, 0, 0],
    [2, 1, 0],
    [1, 2, 0],
    [0, 1, 0],
    [1, 0, 2],
    [2, 1, 2],
    [1, 2, 2],
    [0, 1, 2],
    [0, 0, 1],
    [2, 0, 1],
    [2, 2, 1],
    [0, 2, 1],
];

/// Elements in the order of their ids 1 + i + 2 (j + 2 k).
fn hex_mesh(edges: Edges) -> PatchMesh {
    let mut elements = Vec::new();
    for k in 0..2 {
        for j in 0..2 {
            for i in 0..2 {
                elements.push(
                    ELEMENT_OFFSETS
                        .iter()
                        .map(|&[a, b, c]| node_id([2 * i + a, 2 * j + b, 2 * k + c]))
                        .collect(),
                );
            }
        }
    }
    PatchMesh {
        nodes: coordinates(edges),
        elements,
    }
}

/// A uniform tension as pressure on face 4 (x=1) of the elements at i=1.
fn loads() -> String {
    let mut cards = String::from("*DLOAD\n");
    for id in (2..=8).step_by(2) {
        writeln!(cards, "{id},P4,{}", -STRESS).unwrap();
    }
    cards
}

fn assert_hex_patch(element_type: &str, points_per_element: usize, edges: Edges, nu: f64) {
    assert_patch_reproduces_uniaxial_field(
        element_type,
        &hex_mesh(edges),
        nu,
        &loads(),
        points_per_element,
    );
}

#[test]
fn distorted_c3d20_patch_reproduces_uniaxial_strain_without_poisson_coupling() {
    assert_hex_patch("C3D20", 27, Edges::Curved, 0.0);
}

#[test]
fn distorted_c3d20_patch_reproduces_uniaxial_strain_with_poisson_contraction() {
    assert_hex_patch("C3D20", 27, Edges::Curved, 0.3);
}

#[test]
fn distorted_c3d20r_patch_reproduces_uniaxial_strain_without_poisson_coupling() {
    assert_hex_patch("C3D20R", 8, Edges::Straight, 0.0);
}

#[test]
fn distorted_c3d20r_patch_reproduces_uniaxial_strain_with_poisson_contraction() {
    assert_hex_patch("C3D20R", 8, Edges::Straight, 0.3);
}
