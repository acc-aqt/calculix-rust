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
fn element_prints_follow_set_order_and_interleave_with_node_prints_like_ccx() {
    common::assert_deck_matches_ccx("c3d8_el_print_order");
}
