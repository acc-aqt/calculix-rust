//! Input reader behaviour through the binary: decks that use reader features give the same
//! output as their flattened equivalent, and bad input fails with keyword and line.

mod common;

fn assert_same_output_as_flat_deck(name: &str) {
    let flat = common::run_stored_deck("parser_sets");
    let run = common::run_stored_deck(name);
    assert!(run.succeeded(), "{name} failed:\n{}", run.stderr);
    assert_eq!(run.dat_text(), flat.dat_text(), "{name} vs parser_sets");
}

#[test]
fn nested_includes_give_the_same_output_as_the_flat_deck() {
    assert_same_output_as_flat_deck("parser_include");
}

#[test]
fn case_blanks_comments_heading_and_whitelist_give_the_same_output_as_the_flat_deck() {
    assert_same_output_as_flat_deck("parser_syntax");
}

/// A complete valid deck; `{MODEL}` and `{STEP}` mark where tests splice extra cards.
const DECK: &str = "\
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
*NSET,NSET=FIX
1,4,5,8
*BOUNDARY
FIX,1,3
*MATERIAL,NAME=STEEL
*ELASTIC
210000.,0.3
*SOLID SECTION,ELSET=EALL,MATERIAL=STEEL
{MODEL}*STEP
*STATIC
{STEP}*CLOAD
7,3,1.
*NODE PRINT,NSET=NALL
U
*END STEP
";

fn deck(model: &str, step: &str) -> String {
    DECK.replace("{MODEL}", model).replace("{STEP}", step)
}

/// Line number of the first card spliced in at `{MODEL}`.
const MODEL_LINE: usize = 20;

fn assert_fails_with(run: &common::JobRun, needles: &[&str]) {
    assert!(
        !run.succeeded(),
        "expected failure, stdout:\n{}",
        run.stdout
    );
    assert_eq!(run.exit_code, Some(201));
    for needle in needles {
        assert!(
            run.stderr.contains(needle),
            "stderr lacks {needle:?}:\n{}",
            run.stderr
        );
    }
}

#[test]
fn real_fields_longer_than_ccx_reads_are_read_in_full_with_a_warning() {
    // 21 characters: ccx 2.24 would read only "-9.52380952380952e-0" = -9.52.
    let long = common::run_deck("long", &deck("", "*CLOAD\n7,1,-9.52380952380952e-05\n"));
    let short = common::run_deck("long", &deck("", "*CLOAD\n7,1,-9.52380952380952e-5\n"));
    assert!(long.succeeded(), "{}", long.stderr);
    assert!(short.succeeded(), "{}", short.stderr);
    assert_eq!(long.dat_text(), short.dat_text());
    for needle in [
        "*WARNING reading input, line 23 of long.inp",
        "-9.52380952380952E-05",
        "ccx 2.24 would truncate it to -9.52380952380952E-0",
    ] {
        assert!(
            long.stderr.contains(needle),
            "stderr lacks {needle:?}:\n{}",
            long.stderr
        );
    }
    assert!(!short.stderr.contains("WARNING"), "{}", short.stderr);
}

#[test]
fn the_error_test_deck_is_valid() {
    let run = common::run_deck("valid", &deck("", ""));
    assert!(run.succeeded(), "{}", run.stderr);
}

#[test]
fn unsupported_keyword_in_an_included_file_names_file_keyword_and_line() {
    let run = common::run_deck_with_files(
        "job",
        &deck("*INCLUDE,INPUT=inc/a.inp\n", ""),
        &[
            ("inc/a.inp", "*INCLUDE,INPUT=inc/b.inp\n"),
            ("inc/b.inp", "** comment\n\n*Surface Interaction,Name=X\n"),
        ],
    );
    assert_fails_with(
        &run,
        &[
            "unsupported keyword *SURFACEINTERACTION",
            "line 3 of inc/b.inp",
        ],
    );
}

#[test]
fn keywords_match_exactly_not_by_ccx_prefix() {
    let run = common::run_deck("prefix", &deck("", "").replace("*STATIC\n", "*STATICS\n"));
    assert_fails_with(
        &run,
        &["unsupported keyword *STATICS", "line 21 of prefix.inp"],
    );
}

#[test]
fn unsupported_parameter_names_parameter_keyword_and_line() {
    let run = common::run_deck("param", &deck("", "").replace("*STEP", "*STEP,NLGEOM"));
    assert_fails_with(
        &run,
        &[
            "unsupported parameter NLGEOM on *STEP",
            "line 20 of param.inp",
        ],
    );
}

#[test]
fn missing_include_file_names_file_and_line() {
    let run = common::run_deck("inc", &deck("*INCLUDE,INPUT=nope.inp\n", ""));
    let line = format!("line {MODEL_LINE} of inc.inp");
    assert_fails_with(&run, &["cannot open include file nope.inp", &line]);
}

#[test]
fn undefined_set_reference_is_an_error() {
    let run = common::run_deck("set", &deck("*NSET,NSET=A\nFIX,LATER\n", ""));
    let line = format!("line {} of set.inp", MODEL_LINE + 1);
    assert_fails_with(&run, &["node set LATER has not been defined yet", &line]);
}

#[test]
fn node_beyond_the_highest_node_id_in_a_set_is_an_error() {
    let run = common::run_deck("big", &deck("*NSET,NSET=A\n9\n", ""));
    assert_fails_with(&run, &["node 9 in set A is not defined"]);
}

#[test]
fn restart_read_is_unsupported() {
    let run = common::run_deck("restart", &deck("*RESTART,READ\n", ""));
    assert_fails_with(&run, &["unsupported keyword *RESTART"]);
}

#[test]
fn more_than_sixteen_fields_on_a_line_is_an_error() {
    let fields = vec!["1"; 17].join(",");
    let run = common::run_deck("fields", &deck(&format!("*NSET,NSET=A\n{fields}\n"), ""));
    assert_fails_with(&run, &["more than 16 fields"]);
}

#[test]
fn heading_after_the_first_step_is_an_error() {
    let run = common::run_deck("heading", &deck("", "*HEADING\ntext\n"));
    assert_fails_with(&run, &["*HEADING is only allowed before the first *STEP"]);
}

#[test]
fn whitelisted_keywords_are_accepted_silently() {
    let run = common::run_stored_deck("parser_syntax");
    assert!(run.succeeded(), "{}", run.stderr);
    assert_eq!(run.stderr, "", "whitelisted keywords must not warn");
}

#[test]
fn data_lines_before_the_first_keyword_are_ignored_like_ccx() {
    let plain = common::run_deck("plain", &deck("", ""));
    let run = common::run_deck("lead", &format!(">**\njunk,1,2\n{}", deck("", "")));
    assert!(run.succeeded(), "{}", run.stderr);
    assert_eq!(run.dat_text(), plain.dat_text());
}

#[test]
fn equation_with_a_node_set_as_first_term_repeats_it_for_every_node_like_ccx() {
    let explicit = deck("*EQUATION\n2\n7,3,1.,3,3,-1.\n2\n6,3,1.,3,3,-1.\n", "");
    let with_set = deck("*NSET,NSET=TOP\n7,6\n*EQUATION\n2\nTOP,3,1.,3,3,-1.\n", "");
    let reference = common::run_deck("explicit", &explicit);
    assert!(reference.succeeded(), "{}", reference.stderr);
    let run = common::run_deck("eqset", &with_set);
    assert!(run.succeeded(), "{}", run.stderr);
    assert_eq!(run.dat_text(), reference.dat_text());
}

#[test]
fn elastic_type_values_match_by_ccx_prefix() {
    let text = std::fs::read_to_string(common::repo_path("tests/decks/c3d8_ortho_orientation.inp"))
        .unwrap();
    let ortho = common::run_deck("ortho", &text);
    let run = common::run_deck(
        "orthotropic",
        &text.replace("TYPE=ORTHO", "TYPE=ORTHOTROPIC"),
    );
    assert!(run.succeeded(), "{}", run.stderr);
    assert_eq!(run.dat_text(), ortho.dat_text());
}
