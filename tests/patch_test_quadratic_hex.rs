//! C3D20 / C3D20R patch test: a distorted 2x2x2 mesh of the unit cube under a uniform tension
//! applied as a face pressure must reproduce the exact linear displacement field and the exact
//! constant stress and strain at every integration point. C3D20 is also given curved edges;
//! C3D20R gets straight edges only, because its 2x2x2 rule does not integrate the internal
//! forces of a curved element exactly (it is not expected to pass the patch test there).

mod common;

use std::collections::BTreeMap;
use std::fmt::Write as _;

const E: f64 = 1000.0;
const STRESS: f64 = 1.0;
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

fn nset(deck: &mut String, name: &str, pick: impl Fn([usize; 3]) -> bool) {
    let mut ids = Vec::new();
    for k in 0..GRID {
        for j in 0..GRID {
            for i in 0..GRID {
                if is_node([i, j, k]) && pick([i, j, k]) {
                    ids.push(node_id([i, j, k]).to_string());
                }
            }
        }
    }
    for chunk in ids.chunks(16) {
        if chunk.as_ptr() == ids.as_ptr() {
            writeln!(deck, "*NSET,NSET={name}").unwrap();
        }
        writeln!(deck, "{}", chunk.join(",")).unwrap();
    }
}

fn patch_deck(kind: &str, nu: f64, coords: &BTreeMap<usize, [f64; 3]>) -> String {
    let mut deck = String::from("*NODE,NSET=NALL\n");
    for (id, [x, y, z]) in coords {
        writeln!(deck, "{id},{x},{y},{z}").unwrap();
    }
    writeln!(deck, "*ELEMENT,TYPE={kind},ELSET=EALL").unwrap();
    let mut loaded = Vec::new();
    for k in 0..2 {
        for j in 0..2 {
            for i in 0..2 {
                let id = 1 + i + 2 * (j + 2 * k);
                let nodes: Vec<String> = ELEMENT_OFFSETS
                    .iter()
                    .map(|&[a, b, c]| node_id([2 * i + a, 2 * j + b, 2 * k + c]).to_string())
                    .collect();
                writeln!(
                    deck,
                    "{id},{}\n{}",
                    nodes[..15].join(","),
                    nodes[15..].join(",")
                )
                .unwrap();
                if i == 1 {
                    loaded.push(id);
                }
            }
        }
    }
    nset(&mut deck, "XMIN", |[i, _, _]| i == 0);
    nset(&mut deck, "YMIN", |[_, j, _]| j == 0);
    nset(&mut deck, "ZMIN", |[_, _, k]| k == 0);
    write!(
        deck,
        "*BOUNDARY\nXMIN,1\nYMIN,2\nZMIN,3\n*MATERIAL,NAME=M\n*ELASTIC\n{E},{nu}\n\
         *SOLID SECTION,ELSET=EALL,MATERIAL=M\n*STEP\n*STATIC\n*DLOAD\n"
    )
    .unwrap();
    for id in loaded {
        writeln!(deck, "{id},P4,{}", -STRESS).unwrap();
    }
    deck.push_str(
        "*NODE PRINT,NSET=NALL\nU\n*NODE PRINT,NSET=XMIN,TOTALS=ONLY\nRF\n\
         *EL PRINT,ELSET=EALL\nS,E\n*END STEP\n",
    );
    deck
}

fn assert_patch_reproduces_uniaxial_field(
    kind: &str,
    points_per_element: usize,
    edges: Edges,
    nu: f64,
) {
    let coords = coordinates(edges);
    let run = common::run_deck("patch", &patch_deck(kind, nu, &coords));
    assert!(run.succeeded(), "ccx-rs failed:\n{}", run.stderr);
    let dat = run.dat();

    let strain = STRESS / E;
    let tolerance = 1e-10 * strain;
    let displacements = dat.block(0, "displacements (vx,vy,vz)", "NALL");
    assert_eq!(displacements.rows.len(), coords.len());
    for row in &displacements.rows {
        let [x, y, z] = coords[&(row.ids[0] as usize)];
        let exact = [strain * x, -nu * strain * y, -nu * strain * z];
        for (got, want) in row.values.iter().zip(exact) {
            assert!(
                (got - want).abs() <= tolerance,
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
        assert_eq!(block.rows.len(), 8 * points_per_element, "{block_kind}");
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
fn distorted_c3d20_patch_reproduces_uniaxial_strain_without_poisson_coupling() {
    assert_patch_reproduces_uniaxial_field("C3D20", 27, Edges::Curved, 0.0);
}

#[test]
fn distorted_c3d20_patch_reproduces_uniaxial_strain_with_poisson_contraction() {
    assert_patch_reproduces_uniaxial_field("C3D20", 27, Edges::Curved, 0.3);
}

#[test]
fn distorted_c3d20r_patch_reproduces_uniaxial_strain_without_poisson_coupling() {
    assert_patch_reproduces_uniaxial_field("C3D20R", 8, Edges::Straight, 0.0);
}

#[test]
fn distorted_c3d20r_patch_reproduces_uniaxial_strain_with_poisson_contraction() {
    assert_patch_reproduces_uniaxial_field("C3D20R", 8, Edges::Straight, 0.3);
}
