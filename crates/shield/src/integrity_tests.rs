//! Shield Phase 7's tests, written before the code they test: what a
//! policy's `matching_content` does about a player whose game content
//! isn't the host's (nothing, a note, a refusal), what each end is told,
//! and the evidence it leaves.

use crate::*;

fn join(content: ContentMatch) -> JoinFacts {
    JoinFacts {
        link: Link::Secured,
        verified: true,
        content,
    }
}

const EVERY_MATCH: [ContentMatch; 4] = [
    ContentMatch::Same,
    ContentMatch::Different,
    ContentMatch::Missing,
    ContentMatch::Unchecked,
];

fn who() -> PlayerRef {
    PlayerRef {
        connection: 4,
        user_id: 31,
        name: "Mallory".to_owned(),
        identity: Identity::Key,
    }
}

fn at() -> Moment {
    Moment {
        game_seconds: 2.0,
        unix_ms: 1_764_600_000_000,
    }
}

#[test]
fn standard_basic_and_custom_neither_check_nor_note_content() {
    for profile in [Profile::Basic, Profile::Standard, Profile::Custom] {
        let requirements = Policy::profile(profile).requirements;
        assert_eq!(requirements.matching_content, ContentCheck::Off);
        for content in EVERY_MATCH {
            assert_eq!(requirements.check_join(&join(content)), None);
            assert_eq!(requirements.note_join(&join(content)), None);
        }
    }
}

#[test]
fn enhanced_lets_an_edited_game_in_and_notes_it() {
    let requirements = Policy::profile(Profile::Enhanced).requirements;
    assert_eq!(requirements.matching_content, ContentCheck::Record);
    for content in EVERY_MATCH {
        assert_eq!(requirements.check_join(&join(content)), None, "{content:?}");
    }
    assert_eq!(requirements.note_join(&join(ContentMatch::Same)), None);
    assert_eq!(requirements.note_join(&join(ContentMatch::Unchecked)), None);
    let note = requirements
        .note_join(&join(ContentMatch::Different))
        .expect("noted");
    assert_eq!(note.rule, CONTENT_DIFFERS);
    assert_eq!(note.category, Category::Integrity);
    assert!(note.for_host.contains("files"), "{}", note.for_host);
    let note = requirements
        .note_join(&join(ContentMatch::Missing))
        .expect("noted");
    assert!(note.for_host.contains("older engine"), "{}", note.for_host);
}

#[test]
fn strict_refuses_an_edited_game_and_one_that_says_nothing_with_why() {
    let requirements = Policy::profile(Profile::Strict).requirements;
    assert_eq!(requirements.matching_content, ContentCheck::Require);
    assert_eq!(requirements.check_join(&join(ContentMatch::Same)), None);
    // A host with no hash of its own can't hold anyone to one.
    assert_eq!(
        requirements.check_join(&join(ContentMatch::Unchecked)),
        None
    );
    let refusal = requirements
        .check_join(&join(ContentMatch::Different))
        .expect("refused");
    assert_eq!(refusal.rule, JOIN_CONTENT);
    assert_eq!(refusal.category, Category::Integrity);
    assert!(
        refusal.to_player.contains("Download the game again"),
        "{}",
        refusal.to_player
    );
    assert!(
        refusal.for_host.contains("matching_content"),
        "{}",
        refusal.for_host
    );
    let refusal = requirements
        .check_join(&join(ContentMatch::Missing))
        .expect("refused");
    assert!(
        refusal.to_player.contains("update"),
        "{}",
        refusal.to_player
    );
    // Nothing is noted for a refused join here: the refusal is the record.
    assert_eq!(requirements.note_join(&join(ContentMatch::Different)), None);
}

#[test]
fn the_identity_checks_come_before_content() {
    let requirements = Policy::profile(Profile::Strict).requirements;
    let facts = JoinFacts {
        link: Link::Internet,
        verified: false,
        content: ContentMatch::Different,
    };
    assert_eq!(
        requirements.check_join(&facts).unwrap().rule,
        JOIN_UNSECURED
    );
}

#[test]
fn shield_json_sets_matching_content_and_a_wrong_value_names_the_field() {
    let policy = Policy::parse(
        r#"{ "format_version": 1, "requirements": { "matching_content": "require" } }"#,
    )
    .unwrap();
    assert_eq!(policy.requirements.matching_content, ContentCheck::Require);
    // Other requirements keep their profile's values.
    assert!(!policy.requirements.verified_identity);
    let error = Policy::parse(
        r#"{ "format_version": 1, "requirements": { "matching_content": "sometimes" } }"#,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("matching_content"), "{error}");
    // A policy written out reads back the same.
    let enhanced = Policy::profile(Profile::Enhanced);
    let again = Policy::parse(&enhanced.to_json()).unwrap();
    assert_eq!(again.requirements, enhanced.requirements);
}

#[test]
fn a_noted_content_is_information_that_never_counts_towards_a_step() {
    let mut policy = Policy::profile(Profile::Enhanced);
    policy.enforcement.kick_after_flags = 1;
    let mut shield = Shield::new(policy, SessionRef::default());
    let note = shield
        .policy()
        .requirements
        .note_join(&join(ContentMatch::Different))
        .unwrap();
    for _ in 0..5 {
        shield.record_join_note(at(), &who(), &note);
    }
    let event = shield.evidence().recent().next().expect("kept");
    assert_eq!(event.rule.name, CONTENT_DIFFERS);
    assert_eq!(event.severity, Severity::Info);
    assert_eq!(event.outcome, Outcome::Allowed);
    assert_eq!(event.player.user_id, 31);
    assert!(shield.take_actions().is_empty());
}

#[test]
fn the_hosts_own_signature_check_is_kept_and_never_counts() {
    let mut policy = Policy::standard();
    policy.enforcement.kick_after_flags = 1;
    let mut shield = Shield::new(policy, SessionRef::default());
    shield.record_content_signature(at(), "signed by 4f2a…, but its files changed since", false);
    let event = shield.evidence().recent().next().expect("kept");
    assert_eq!(event.rule.name, CONTENT_SIGNATURE);
    assert_eq!(event.category, Category::Integrity);
    assert_eq!(event.severity, Severity::Info);
    assert_eq!(
        event.context.get("sound"),
        Some(&EvidenceValue::Bool(false))
    );
    assert!(shield.take_actions().is_empty());
}
