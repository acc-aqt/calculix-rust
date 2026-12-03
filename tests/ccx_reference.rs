//! Decks in tests/decks compared against stored ccx 2.24 output (tests/reference).

mod common;

#[test]
fn single_distorted_c3d8_with_point_load_matches_ccx() {
    common::assert_deck_matches_ccx("c3d8_single_cload");
}

#[test]
fn single_distorted_c3d8r_with_point_load_matches_ccx() {
    common::assert_deck_matches_ccx("c3d8r_single_cload");
}

#[test]
fn c3d8r_pressure_on_warped_faces_matches_ccx() {
    common::assert_deck_matches_ccx("c3d8r_pressure_surface");
}

#[test]
fn mixed_c3d8r_and_c3d8_mesh_under_gravity_matches_ccx() {
    common::assert_deck_matches_ccx("c3d8r_mixed_gravity");
}

#[test]
fn c3d8r_orthotropic_hourglass_uses_global_d1111_like_ccx() {
    common::assert_deck_matches_ccx("c3d8r_ortho_orientation");
}

#[test]
fn c3d8_cantilever_matches_ccx() {
    common::assert_deck_matches_ccx("c3d8_cantilever");
}

#[test]
fn node_and_element_sets_with_generate_and_set_references_match_ccx() {
    common::assert_deck_matches_ccx("parser_sets");
}

#[test]
fn nested_includes_match_ccx() {
    common::assert_deck_matches_ccx("parser_include");
}

#[test]
fn ccx_syntax_conventions_and_whitelisted_keywords_match_ccx() {
    common::assert_deck_matches_ccx("parser_syntax");
}

#[test]
fn c3d8_pressure_by_element_and_element_set_matches_ccx() {
    common::assert_deck_matches_ccx("c3d8_pressure_elements");
}

#[test]
fn c3d8_pressure_by_surface_matches_ccx() {
    common::assert_deck_matches_ccx("c3d8_pressure_surface");
}

#[test]
fn c3d8_gravity_matches_ccx() {
    common::assert_deck_matches_ccx("c3d8_gravity");
}

#[test]
fn dload_pressure_and_gravity_across_steps_with_op_new_and_amplitude_match_ccx() {
    common::assert_deck_matches_ccx("c3d8_dload_multistep");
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
fn blocks_tied_by_equations_match_ccx() {
    common::assert_deck_matches_ccx("c3d8_equation_tie");
}

#[test]
fn face_coupled_to_reference_node_by_equations_matches_ccx() {
    common::assert_deck_matches_ccx("c3d8_equation_coupling");
}

#[test]
fn element_prints_follow_set_order_and_interleave_with_node_prints_like_ccx() {
    common::assert_deck_matches_ccx("c3d8_el_print_order");
}

#[test]
fn orthotropic_material_with_rotated_orientation_prints_local_axes_like_ccx() {
    common::assert_deck_matches_ccx("c3d8_ortho_orientation");
}

#[test]
fn engineering_constants_skew_and_isotropic_orientations_and_global_prints_match_ccx() {
    common::assert_deck_matches_ccx("c3d8_ortho_mixed_orientations");
}

#[test]
fn node_and_element_print_requests_persist_independently_across_steps_like_ccx() {
    common::assert_deck_matches_ccx("multistep_print_persistence");
}

#[test]
fn equations_with_multistep_nonzero_prescribed_displacements_match_ccx() {
    common::assert_deck_matches_ccx("multistep_equation_prescribed");
}

#[test]
fn c3d4_beam_under_point_loads_matches_ccx() {
    common::assert_deck_matches_ccx("c3d4_cload");
}

#[test]
fn c3d4_beam_under_surface_and_element_face_pressure_matches_ccx() {
    common::assert_deck_matches_ccx("c3d4_pressure");
}

#[test]
fn c3d4_beam_under_gravity_matches_ccx() {
    common::assert_deck_matches_ccx("c3d4_gravity");
}

#[test]
fn c3d10_beam_with_curved_edges_under_point_loads_matches_ccx() {
    common::assert_deck_matches_ccx("c3d10_cload");
}

#[test]
fn c3d10_beam_with_curved_edges_under_surface_and_element_face_pressure_matches_ccx() {
    common::assert_deck_matches_ccx("c3d10_pressure");
}

#[test]
fn c3d10_beam_with_curved_edges_under_gravity_matches_ccx() {
    common::assert_deck_matches_ccx("c3d10_gravity");
}

#[test]
fn frd_mesh_blocks_sort_by_number_skip_orphan_nodes_and_number_materials_like_ccx() {
    common::assert_deck_matches_ccx("c3d8_frd_mesh_layout");
}

#[test]
fn frd_requests_persist_across_steps_and_blocks_are_numbered_per_file_like_ccx() {
    common::assert_deck_matches_ccx("multistep_file_requests");
}

#[test]
fn c3d20_beam_with_point_loads_matches_ccx() {
    common::assert_deck_matches_ccx("c3d20_cload");
}

#[test]
fn c3d20_beam_with_face_pressures_matches_ccx() {
    common::assert_deck_matches_ccx("c3d20_pressure");
}

#[test]
fn c3d20_beam_under_gravity_matches_ccx() {
    common::assert_deck_matches_ccx("c3d20_gravity");
}

#[test]
fn c3d20r_beam_with_point_loads_matches_ccx() {
    common::assert_deck_matches_ccx("c3d20r_cload");
}

#[test]
fn c3d20r_beam_with_face_pressures_matches_ccx() {
    common::assert_deck_matches_ccx("c3d20r_pressure");
}

#[test]
fn c3d20r_beam_under_gravity_matches_ccx() {
    common::assert_deck_matches_ccx("c3d20r_gravity");
}

#[test]
fn single_distorted_c3d20_with_face_pressure_matches_ccx() {
    common::assert_deck_matches_ccx("c3d20_single_pressure");
}

#[test]
fn single_distorted_orthotropic_c3d20r_with_orientation_matches_ccx() {
    common::assert_deck_matches_ccx("c3d20r_single_ortho");
}
