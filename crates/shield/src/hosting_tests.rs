//! Shield Phase 3's tests, written before the code they test: what a
//! policy's `requirements` let join (secured connections, proved
//! identities), what a refused player and the host are told, and the
//! evidence a refusal leaves.

use crate::*;

fn join(link: Link, verified: bool) -> JoinFacts {
    JoinFacts {
        link,
        verified,
        content: ContentMatch::Same,
    }
}

/// Every way to reach a host, proved or not.
fn every_join() -> Vec<JoinFacts> {
    let links = [
        Link::Host,
        Link::Steam,
        Link::Secured,
        Link::LocalNetwork,
        Link::Internet,
    ];
    links
        .into_iter()
        .flat_map(|link| [join(link, true), join(link, false)])
        .collect()
}

#[test]
fn basic_standard_and_custom_let_everyone_join_as_before() {
    for profile in [Profile::Basic, Profile::Standard, Profile::Custom] {
        let requirements = Policy::profile(profile).requirements;
        for facts in every_join() {
            assert_eq!(
                requirements.check_join(&facts),
                None,
                "{profile:?} {facts:?}"
            );
        }
    }
}

#[test]
fn secure_connections_refuse_unsecured_joins_from_outside_the_local_network() {
    let requirements = Policy::profile(Profile::Enhanced).requirements;
    for link in [Link::Host, Link::Steam, Link::Secured, Link::LocalNetwork] {
        assert_eq!(
            requirements.check_join(&join(link, false)),
            None,
            "{link:?}"
        );
    }
    let refusal = requirements
        .check_join(&join(Link::Internet, false))
        .expect("refused");
    assert_eq!(refusal.rule, JOIN_UNSECURED);
    assert_eq!(refusal.category, Category::Network);
    // The player is told why, and what would work.
    assert!(
        refusal.to_player.contains("secured"),
        "{}",
        refusal.to_player
    );
    assert!(
        refusal.for_host.contains("secure_connections"),
        "{}",
        refusal.for_host
    );
}

#[test]
fn verified_identity_refuses_players_nothing_proved() {
    let requirements = Policy::profile(Profile::Strict).requirements;
    for link in [Link::Host, Link::Steam, Link::Secured] {
        assert_eq!(requirements.check_join(&join(link, true)), None, "{link:?}");
    }
    // Unproved on a secured server (an engine with no key), or on the
    // local network.
    for link in [Link::Secured, Link::LocalNetwork] {
        let refusal = requirements
            .check_join(&join(link, false))
            .expect("refused");
        assert_eq!(refusal.rule, JOIN_UNVERIFIED);
        assert_eq!(refusal.category, Category::Identity);
        assert!(
            refusal.for_host.contains("verified_identity"),
            "{}",
            refusal.for_host
        );
    }
    // From the internet unsecured, the connection is what's refused first.
    let refusal = requirements
        .check_join(&join(Link::Internet, false))
        .expect("refused");
    assert_eq!(refusal.rule, JOIN_UNSECURED);
    // Only verified_identity: an unproved player on the internet is
    // refused for that.
    let only = Requirements {
        verified_identity: true,
        ..Requirements::default()
    };
    let refusal = only.check_join(&join(Link::Internet, false)).unwrap();
    assert_eq!(refusal.rule, JOIN_UNVERIFIED);
    assert_eq!(only.check_join(&join(Link::Internet, true)), None);
}

#[test]
fn a_refused_join_is_kept_as_evidence_that_never_counts() {
    let mut shield = Shield::new(Policy::profile(Profile::Strict), SessionRef::default());
    let refusal = shield
        .policy()
        .requirements
        .check_join(&join(Link::LocalNetwork, false))
        .unwrap();
    let who = PlayerRef {
        connection: 0,
        user_id: 77,
        name: "Mallory".to_owned(),
        identity: Identity::Unverified,
    };
    let at = Moment {
        game_seconds: 3.0,
        unix_ms: 1_764_600_000_000,
    };
    shield.record_join_refusal(at, &who, &refusal);
    let event = shield.evidence().recent().next().expect("kept");
    assert_eq!(event.rule.name, JOIN_UNVERIFIED);
    assert_eq!(event.outcome, Outcome::Rejected);
    assert_eq!(event.severity, Severity::Info);
    assert_eq!(event.player.name, "Mallory");
    // Never a step towards a kick or a ban: they never got in.
    assert!(shield.take_actions().is_empty());
}

#[test]
fn a_policy_says_what_it_requires_in_words() {
    assert!(Policy::standard().requirements_in_words().is_empty());
    let enhanced = Policy::profile(Profile::Enhanced).requirements_in_words();
    assert_eq!(
        enhanced,
        [
            "refusing unsecured joins from outside the local network",
            // Phase 7.
            "noting players whose game content isn't the server's"
        ]
    );
    let strict = Policy::profile(Profile::Strict).requirements_in_words();
    assert_eq!(strict.len(), 4, "{strict:?}");
    assert!(strict.contains(&"refusing players whose game content isn't the server's"));
    assert!(strict.contains(&"refusing players whose identity nothing proved"));
    assert!(strict.contains(&"moving players' characters on the server"));
}
