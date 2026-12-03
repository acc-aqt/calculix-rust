//! *SURFACE / *DLOAD behaviour beyond the stored ccx comparisons in ccx_reference.rs.

mod common;

fn run_stored_deck(name: &str) -> common::JobRun {
    let deck = std::fs::read_to_string(common::repo_path(&format!("tests/decks/{name}.inp")))
        .expect("read deck");
    let run = common::run_deck(name, &deck);
    assert!(run.succeeded(), "{name} failed:\n{}", run.stderr);
    run
}

#[test]
fn pressure_by_surface_name_equals_pressure_by_element_face_label() {
    let by_element = run_stored_deck("c3d8_pressure_elements");
    let by_surface = run_stored_deck("c3d8_pressure_surface");
    assert_eq!(by_element.dat_text(), by_surface.dat_text());
}

const MESH: &str = "\
*NODE,NSET=NALL
1,0,0,0
2,1,0,0
3,1,1,0
4,0,1,0
5,0,0,1
6,1,0,1
7,1,1,1
8,0,1,1
*ELEMENT,TYPE=C3D8,ELSET=EALL
1,1,2,3,4,5,6,7,8
*BOUNDARY
1,1,3
2,1,3
3,1,3
4,1,3
*MATERIAL,NAME=STEEL
*ELASTIC
210000.,0.3
*SOLID SECTION,ELSET=EALL,MATERIAL=STEEL
";

fn run_with(model_extra: &str, loads: &str) -> common::JobRun {
    let deck = format!(
        "{MESH}{model_extra}*STEP\n*STATIC\n*DLOAD\n{loads}\n*NODE PRINT,NSET=NALL\nU\n*END STEP\n"
    );
    common::run_deck("dload", &deck)
}

fn assert_fails_with(run: &common::JobRun, needles: &[&str]) {
    assert!(
        !run.succeeded(),
        "expected failure, stdout:\n{}",
        run.stdout
    );
    for needle in needles {
        assert!(
            run.stderr.contains(needle),
            "stderr lacks {needle:?}:\n{}",
            run.stderr
        );
    }
}

#[test]
fn gravity_without_density_is_an_error() {
    let run = run_with("", "EALL,GRAV,9810.,0.,0.,-1.");
    assert_fails_with(&run, &["GRAV", "STEEL", "*DENSITY"]);
}

#[test]
fn pressure_on_undefined_set_or_surface_names_it_and_its_line() {
    let run = run_with("", "NOPE,P2,1.");
    assert_fails_with(&run, &["NOPE", "line 24 of dload.inp"]);
}

#[test]
fn pressure_on_a_face_the_element_lacks_is_an_error() {
    let run = run_with("", "1,P7,1.");
    assert_fails_with(&run, &["face 7", "line 24 of dload.inp"]);
}

#[test]
fn node_surfaces_are_rejected() {
    let run = run_with("*SURFACE,NAME=S,TYPE=NODE\n5\n", "S,P,1.");
    assert_fails_with(&run, &["TYPE=NODE", "line 21 of dload.inp"]);
}
