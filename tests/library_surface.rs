//! The library surface used by documentation tooling (README status generator).

use ccx_rs::{ElementType, Handling, KEYWORDS};

fn keyword(name: &str) -> Option<&'static ccx_rs::Keyword> {
    KEYWORDS.iter().find(|k| k.name == name)
}

#[test]
fn handled_keywords_carry_ccx_processing_order() {
    let order = |name| match keyword(name).map(|k| k.handling) {
        Some(Handling::Ordered(order)) => order,
        other => panic!("{name}: {other:?}"),
    };
    assert!(order("*NODE") < order("*ELEMENT"));
    assert!(order("*ELEMENT") < order("*NSET"));
    assert!(order("*NSET") < order("*ELSET"));
    assert!(order("*MATERIAL") == order("*ELASTIC"));
    assert!(order("*AMPLITUDE") < order("*STEP"));
    assert_eq!(order("*STATIC"), order("*ENDSTEP"));
}

#[test]
fn keywords_without_effect_are_skipped() {
    for name in ["*EXPANSION", "*CONDUCTIVITY", "*PART", "*RESTART"] {
        let entry = keyword(name).unwrap_or_else(|| panic!("{name} missing"));
        assert_eq!(entry.handling, Handling::Skipped, "{name}");
    }
}

#[test]
fn heading_and_include_are_handled_before_ordering() {
    for name in ["*HEADING", "*INCLUDE"] {
        let entry = keyword(name).unwrap_or_else(|| panic!("{name} missing"));
        assert_eq!(entry.handling, Handling::BeforeOrdering, "{name}");
    }
}

#[test]
fn unsupported_keywords_are_not_in_the_table() {
    assert!(keyword("*FREQUENCY").is_none());
    assert!(keyword("*CONTACTPAIR").is_none());
}

#[test]
fn keyword_names_are_unique() {
    let mut names: Vec<_> = KEYWORDS.iter().map(|k| k.name).collect();
    names.sort();
    let before = names.len();
    names.dedup();
    assert_eq!(names.len(), before);
}

#[test]
fn element_list_names_every_supported_type() {
    let labels: Vec<_> = ElementType::ALL.iter().map(|t| t.label()).collect();
    assert_eq!(
        labels,
        [
            "C3D4", "C3D6", "C3D8", "C3D8R", "C3D10", "C3D15", "C3D20", "C3D20R"
        ]
    );
    for label in labels {
        assert_eq!(ElementType::from_label(label).unwrap().label(), label);
    }
}
