//! C3D8 and C3D8R patch test: a distorted 2x2x2 mesh of the unit cube under uniaxial tension must
//! reproduce the exact linear displacement field (constant strain) of elasticity theory,
//! and the exact constant stress and strain at every integration point.

mod common;

use std::collections::HashMap;
use std::fmt::Write as _;

const E: f64 = 1000.0;
const STRESS: f64 = 1.0;

fn node_id(i: usize, j: usize, k: usize) -> usize {
    1 + i + 3 * (j + 3 * k)
}

/// Interior and in-plane boundary nodes are moved; the loaded face x=1 stays regular so the
/// nodal loads below are the exact consistent loads of a unit traction.
fn coordinates() -> HashMap<usize, [f64; 3]> {
    let moved: HashMap<usize, [f64; 3]> = [
        (node_id(1, 1, 1), [0.55, 0.45, 0.6]),
        (node_id(0, 1, 1), [0.0, 0.6, 0.42]),
        (node_id(1, 0, 1), [0.4, 0.0, 0.58]),
        (node_id(1, 1, 0), [0.57, 0.43, 0.0]),
        (node_id(1, 2, 1), [0.45, 1.0, 0.55]),
        (node_id(1, 1, 2), [0.42, 0.56, 1.0]),
        (node_id(0, 0, 1), [0.0, 0.0, 0.47]),
    ]
    .into();
    let mut coords = HashMap::new();
    for k in 0..3 {
        for j in 0..3 {
            for i in 0..3 {
                let id = node_id(i, j, k);
                let regular = [i as f64 * 0.5, j as f64 * 0.5, k as f64 * 0.5];
                coords.insert(id, *moved.get(&id).unwrap_or(&regular));
            }
        }
    }
    coords
}

fn nset(deck: &mut String, name: &str, pick: impl Fn(usize, usize, usize) -> bool) {
    let ids: Vec<String> = (0..27)
        .map(|n| (n % 3, (n / 3) % 3, n / 9))
        .filter(|&(i, j, k)| pick(i, j, k))
        .map(|(i, j, k)| node_id(i, j, k).to_string())
        .collect();
    writeln!(deck, "*NSET,NSET={name}\n{}", ids.join(",")).unwrap();
}

fn patch_deck(element_type: &str, nu: f64, coords: &HashMap<usize, [f64; 3]>) -> String {
    let mut deck = String::from("*NODE,NSET=NALL\n");
    for id in 1..=27 {
        let [x, y, z] = coords[&id];
        writeln!(deck, "{id},{x},{y},{z}").unwrap();
    }
    writeln!(deck, "*ELEMENT,TYPE={element_type},ELSET=EALL").unwrap();
    for k in 0..2 {
        for j in 0..2 {
            for i in 0..2 {
                let n = [
                    node_id(i, j, k),
                    node_id(i + 1, j, k),
                    node_id(i + 1, j + 1, k),
                    node_id(i, j + 1, k),
                    node_id(i, j, k + 1),
                    node_id(i + 1, j, k + 1),
                    node_id(i + 1, j + 1, k + 1),
                    node_id(i, j + 1, k + 1),
                ];
                let n: Vec<String> = n.iter().map(ToString::to_string).collect();
                writeln!(deck, "{},{}", 1 + i + 2 * (j + 2 * k), n.join(",")).unwrap();
            }
        }
    }
    nset(&mut deck, "XMIN", |i, _, _| i == 0);
    nset(&mut deck, "YMIN", |_, j, _| j == 0);
    nset(&mut deck, "ZMIN", |_, _, k| k == 0);
    write!(
        deck,
        "*BOUNDARY\nXMIN,1\nYMIN,2\nZMIN,3\n*MATERIAL,NAME=M\n*ELASTIC\n{E},{nu}\n\
         *SOLID SECTION,ELSET=EALL,MATERIAL=M\n*STEP\n*STATIC\n*CLOAD\n"
    )
    .unwrap();
    let edge_weight = |n: usize| if n == 1 { 0.5 } else { 0.25 };
    for k in 0..3 {
        for j in 0..3 {
            let force = STRESS * edge_weight(j) * edge_weight(k);
            writeln!(deck, "{},1,{force}", node_id(2, j, k)).unwrap();
        }
    }
    deck.push_str("*NODE PRINT,NSET=NALL\nU\n*NODE PRINT,NSET=XMIN,TOTALS=ONLY\nRF\n*EL PRINT,ELSET=EALL\nS,E\n*END STEP\n");
    deck
}

fn assert_patch_reproduces_uniaxial_field(element_type: &str, points_per_element: usize, nu: f64) {
    let coords = coordinates();
    let run = common::run_deck("patch", &patch_deck(element_type, nu, &coords));
    assert!(run.succeeded(), "ccx-rs failed:\n{}", run.stderr);
    let dat = run.dat();

    let strain = STRESS / E;
    let u_max = strain;
    let tolerance = 1e-10 * u_max;
    let displacements = dat.block(0, "displacements (vx,vy,vz)", "NALL");
    assert_eq!(displacements.rows.len(), 27);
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
    for (kind, exact) in [
        (
            "stresses (elem, integ.pnt.,sxx,syy,szz,sxy,sxz,syz)",
            exact_stress,
        ),
        (
            "strains (elem, integ.pnt.,exx,eyy,ezz,exy,exz,eyz)",
            exact_strain,
        ),
    ] {
        let block = dat.block(0, kind, "EALL");
        assert_eq!(block.rows.len(), 8 * points_per_element, "{kind}");
        let scale = exact[0];
        for row in &block.rows {
            for (got, want) in row.values.iter().zip(exact) {
                assert!(
                    (got - want).abs() <= 1e-10 * scale,
                    "{kind}, element {} point {}: {:?} vs exact {exact:?}",
                    row.ids[0],
                    row.ids[1],
                    row.values
                );
            }
        }
    }
}

#[test]
fn distorted_c3d8_patch_reproduces_uniaxial_strain_without_poisson_coupling() {
    assert_patch_reproduces_uniaxial_field("C3D8", 8, 0.0);
}

#[test]
fn distorted_c3d8_patch_reproduces_uniaxial_strain_with_poisson_contraction() {
    assert_patch_reproduces_uniaxial_field("C3D8", 8, 0.3);
}

#[test]
fn distorted_c3d8r_patch_reproduces_uniaxial_strain_without_poisson_coupling() {
    assert_patch_reproduces_uniaxial_field("C3D8R", 1, 0.0);
}

#[test]
fn distorted_c3d8r_patch_reproduces_uniaxial_strain_with_poisson_contraction() {
    assert_patch_reproduces_uniaxial_field("C3D8R", 1, 0.3);
}
