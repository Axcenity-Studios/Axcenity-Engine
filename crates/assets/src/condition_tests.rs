use super::*;

#[test]
fn a_bad_condition_says_which_part_is_wrong() {
    let error = |text| Condition::parse(text).unwrap_err();
    assert!(error("{").starts_with("isn't JSON"));
    assert_eq!(
        error(r#"{ "attribute": "Mana" }"#),
        "the attribute Mana needs `atLeast`, `atMost` or `equals`"
    );
    assert_eq!(
        error(r#"{ "colour": "red" }"#),
        "a condition needs one of all, any, not, tag, attribute, faction or relation; this one has colour"
    );
    assert_eq!(
        error(r#"{ "all": { "tag": "A" } }"#),
        r#"`all` is a list of conditions, not {"tag":"A"}"#
    );
    assert_eq!(
        error(r#"{ "tag": "A", "of": "them" }"#),
        r#"`of` is "subject" or "other", not "them""#
    );
}

#[test]
fn conditions_read_every_leaf() {
    let parsed = Condition::parse(
        r#"{ "any": [
            { "tag": "Shop", "of": "other" },
            { "attribute": "Gold", "atLeast": 5 },
            { "faction": "Town", "not": true },
            { "relation": "Hostile", "toward": "Bandits" }
        ] }"#,
    )
    .unwrap();
    let Condition::Any(leaves) = &parsed else {
        panic!("{parsed:?}")
    };
    assert_eq!(leaves.len(), 4);
    assert_eq!(
        leaves[3],
        Condition::Relation {
            relation: Relation::Hostile,
            toward: Some("Bandits".to_owned()),
            of: Who::Subject
        }
    );
    assert_eq!(leaves[2].described(), "not: it's in the faction Town");
}
