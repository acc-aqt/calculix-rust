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
