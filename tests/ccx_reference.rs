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
