//! Decks in tests/decks compared against stored ccx 2.24 output (tests/reference).

mod common;

#[test]
fn single_distorted_c3d8_with_point_load_matches_ccx() {
    common::assert_deck_matches_ccx("c3d8_single_cload");
}

#[test]
fn c3d8_cantilever_matches_ccx() {
    common::assert_deck_matches_ccx("c3d8_cantilever");
}

#[test]
fn multistep_cload_and_boundary_persistence_and_op_new_match_ccx() {
    common::assert_deck_matches_ccx("multistep_op");
}

#[test]
fn boundary_op_new_in_first_step_removes_model_data_spcs_like_ccx() {
    common::assert_deck_matches_ccx("multistep_op_new_first_step");
}

#[test]
fn amplitude_scaled_loads_and_prescribed_displacements_match_ccx() {
    common::assert_deck_matches_ccx("multistep_amplitude");
}
