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

#[test]
fn element_prints_follow_set_order_and_interleave_with_node_prints_like_ccx() {
    common::assert_deck_matches_ccx("c3d8_el_print_order");
}

#[test]
fn node_and_element_print_requests_persist_independently_across_steps_like_ccx() {
    common::assert_deck_matches_ccx("multistep_print_persistence");
}

#[test]
fn frd_mesh_blocks_sort_by_number_skip_orphan_nodes_and_number_materials_like_ccx() {
    common::assert_deck_matches_ccx("c3d8_frd_mesh_layout");
}

#[test]
fn frd_requests_persist_across_steps_and_blocks_are_numbered_per_file_like_ccx() {
    common::assert_deck_matches_ccx("multistep_file_requests");
}
