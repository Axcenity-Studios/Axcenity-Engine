//! Multiplayer readiness MP4: secured servers hand out connect tokens over
//! TLS, players check the certificate, and netcode encrypts the rest.

use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use web_time::Instant;

use crate::identity::PlayerKey;
use crate::rejoin_tests::game;
use crate::secure::{
    FetchError, Recent, Secured, ServerCert, TokenPort, TokenRequest, TokenRules, Trust,
    fetch_token, join_link, split_join_link,
};
use crate::session::{Host, HostSettings, Join, SessionEvent};
use crate::transport::{Client, Server};

const FRAME: Duration = Duration::from_millis(16);

fn rules(password: Option<&str>) -> TokenRules {
    TokenRules {
        game: game(),
        password: password.map(str::to_owned),
        turn_away: crate::TurnAway::default(),
    }
}

fn local(port: u16) -> SocketAddr {
    ([127, 0, 0, 1], port).into()
}

fn request(password: Option<&str>, port: u16) -> TokenRequest {
    TokenRequest::new(&game(), password.map(str::to_owned), local(port))
}

/// A token port on a free port, for `cert`.
fn token_port(cert: ServerCert, password: Option<&str>) -> TokenPort {
    TokenPort::start(0, &Secured::new(cert), rules(password)).expect("a free port")
}

fn refused(result: Result<renet_netcode::ConnectToken, FetchError>) -> String {
    match result {
        Err(FetchError::Refused(reason)) => reason,
        Err(other) => panic!("expected a refusal, got {other:?}"),
        Ok(_) => panic!("expected a refusal, got a token"),
    }
}

fn temp_file(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-secure-{name}-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    folder.join("known-servers.json")
}

#[test]
fn the_token_port_checks_the_password_and_the_game_before_a_token() {
    let port = token_port(ServerCert::generate(), Some("swordfish"));
    let p = port.port();
    assert!(fetch_token(local(p), &request(Some("swordfish"), p), &Trust::Any).is_ok());

    let wrong = refused(fetch_token(
        local(p),
        &request(Some("guess"), p),
        &Trust::Any,
    ));
    assert!(wrong.contains("password"), "{wrong}");
    let mut other_version = request(Some("swordfish"), p);
    other_version.version = "2.0".to_owned();
    let version = refused(fetch_token(local(p), &other_version, &Trust::Any));
    assert!(
        version.contains("2.0") || version.contains("1.0"),
        "{version}"
    );
    assert_eq!(port.issued(), 1, "refusals get no token");
    let log = port.take_log();
    assert_eq!(log.len(), 2, "{log:?}");
}

#[test]
fn a_pinned_fingerprint_must_match() {
    let cert = ServerCert::generate();
    let fingerprint = cert.fingerprint();
    let port = token_port(cert, None);
    let p = port.port();
    let right = Trust::Pinned(fingerprint.to_ascii_uppercase());
    assert!(fetch_token(local(p), &request(None, p), &right).is_ok());

    let other = ServerCert::generate().fingerprint();
    let reason = refused(fetch_token(
        local(p),
        &request(None, p),
        &Trust::Pinned(other),
    ));
    assert!(reason.contains("isn't the one you expected"), "{reason}");
    assert_eq!(port.issued(), 1);
}

#[test]
fn a_remembered_server_with_a_new_certificate_is_refused() {
    let known = temp_file("remember");
    let first = token_port(ServerCert::generate(), None);
    let p = first.port();
    let trust = Trust::Remember(known.clone());
    assert!(fetch_token(local(p), &request(None, p), &trust).is_ok());
    assert!(crate::secure::is_known(&known, local(p)));
    // Again: the same certificate is still trusted.
    assert!(fetch_token(local(p), &request(None, p), &trust).is_ok());
    drop(first);

    // Another certificate on the same address: someone else, or a server
    // whose certificate was replaced. The password never goes out.
    let second = TokenPort::start(p, &Secured::new(ServerCert::generate()), rules(None))
        .expect("the same port again");
    let reason = refused(fetch_token(local(p), &request(None, p), &trust));
    assert!(reason.contains("isn't the one you expected"), "{reason}");
    assert_eq!(second.issued(), 0);
    let _ = std::fs::remove_dir_all(known.parent().unwrap());
}

#[test]
fn a_server_certificate_is_kept_in_its_folder() {
    let path = temp_file("cert").with_file_name("server-certificate.json");
    let made = ServerCert::load_or_make(&path).unwrap();
    let again = ServerCert::load_or_make(&path).unwrap();
    assert_eq!(made.fingerprint(), again.fingerprint());
    assert_eq!(made.fingerprint().len(), 64);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "only its owner may read the key");
    }
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn join_links_carry_the_fingerprint() {
    let link = join_link("203.0.113.5:47800", "ABCDEF");
    assert_eq!(link, "axcenity://join/203.0.113.5:47800#ABCDEF");
    assert_eq!(
        split_join_link(&link),
        ("203.0.113.5:47800".to_owned(), Some("abcdef".to_owned()))
    );
    assert_eq!(
        split_join_link(" 10.0.0.2:4000 "),
        ("10.0.0.2:4000".to_owned(), None)
    );
}

#[test]
fn one_address_gets_a_limited_number_of_tokens_a_minute() {
    let recent = Recent::default();
    let start = Instant::now();
    let stranger: IpAddr = [203, 0, 113, 7].into();
    let granted = (0..40).filter(|_| recent.allow(stranger, start)).count();
    assert_eq!(granted, 30);
    // Another address has its own; a minute later this one has again.
    assert!(recent.allow([203, 0, 113, 8].into(), start));
    assert!(recent.allow(stranger, start + Duration::from_secs(61)));
    // Bots and tests on this computer aren't held to it.
    assert!((0..100).all(|_| recent.allow([127, 0, 0, 1].into(), start)));
}

/// A dedicated host on a free UDP port asking for `password`, secured
/// with `cert` unless it's None.
fn udp_host(cert: Option<ServerCert>, password: Option<&str>) -> Host {
    let server = match cert {
        Some(cert) => {
            Server::listen_secure(0, 4, Secured::new(cert), rules(password)).expect("a free port")
        }
        None => Server::listen(0, 4).expect("a free port"),
    };
    Host::new(
        server,
        HostSettings {
            game: game(),
            max_players: 2,
            password: password.map(str::to_owned),
            own_player: None,
        },
    )
}

fn joining(host: &Host, password: Option<&str>, trust: Trust) -> Join {
    let address = format!("127.0.0.1:{}", host.port().unwrap());
    let owned = password.map(str::to_owned);
    let client = Client::join(
        &address,
        |to| TokenRequest::new(&game(), owned.clone(), to),
        trust,
    )
    .unwrap();
    Join::start(client, &game(), "Ann", password.map(str::to_owned), 1)
}

/// A player saying they're `user_id`, proving it with `key` if they have
/// one.
fn joining_as(host: &Host, user_id: u64, key: Option<Arc<PlayerKey>>) -> Join {
    let address = format!("127.0.0.1:{}", host.port().unwrap());
    let client = Client::join(
        &address,
        move |to| TokenRequest::new(&game(), None, to).signed_by(user_id, key),
        Trust::Any,
    )
    .unwrap();
    Join::start(client, &game(), "Ann", None, user_id)
}

/// Runs real-time frames until the join is in or over (at most 10 s).
fn run(host: &mut Host, join: &mut Join) -> Vec<SessionEvent> {
    let start = Instant::now();
    let mut seen = Vec::new();
    while join.you().is_none() && !join.is_over() && start.elapsed() < Duration::from_secs(10) {
        join.flush();
        seen.extend(join.update(FRAME));
        host.update(FRAME);
        host.flush();
        std::thread::sleep(FRAME);
    }
    seen
}

#[test]
fn a_player_joins_a_secured_server_encrypted() {
    let cert = ServerCert::generate();
    let fingerprint = cert.fingerprint();
    let mut host = udp_host(Some(cert), None);
    assert_eq!(host.server().fingerprint(), Some(fingerprint.as_str()));
    let mut join = joining(&host, None, Trust::Pinned(fingerprint));
    let seen = run(&mut host, &mut join);
    assert!(join.you().is_some(), "not in: {seen:?}");
    assert!(join.is_secured());
    assert_eq!(host.server().tokens_issued(), 1);
}

#[test]
fn a_player_without_a_token_never_gets_in() {
    let mut host = udp_host(Some(ServerCert::generate()), None);
    let address = format!("127.0.0.1:{}", host.port().unwrap());
    let mut join = Join::start(Client::connect(&address).unwrap(), &game(), "Eve", None, 2);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(2) {
        join.flush();
        join.update(FRAME);
        let events = host.update(FRAME);
        assert!(events.is_empty(), "{events:?}");
        host.flush();
        std::thread::sleep(FRAME);
    }
    assert!(join.you().is_none());
    assert_eq!(host.players().len(), 0);
}

#[test]
fn a_wrong_password_is_refused_at_the_token_port() {
    let mut host = udp_host(Some(ServerCert::generate()), Some("swordfish"));
    let mut join = joining(&host, Some("guess"), Trust::Any);
    let seen = run(&mut host, &mut join);
    assert!(join.is_over(), "{seen:?}");
    let failed = seen.iter().find_map(|event| match event {
        SessionEvent::Failed(reason) => Some(reason.clone()),
        _ => None,
    });
    assert!(
        failed.is_some_and(|reason| reason.contains("password")),
        "{seen:?}"
    );
    assert_eq!(host.server().tokens_issued(), 0);
}

#[test]
fn an_unsecured_server_is_joined_unsecured_unless_it_was_secured_before() {
    let mut host = udp_host(None, None);
    let mut join = joining(&host, None, Trust::Any);
    let seen = run(&mut host, &mut join);
    assert!(join.you().is_some(), "not in: {seen:?}");
    assert!(!join.is_secured());

    // A player with a fingerprint for it expects a secured server and
    // won't connect unsecured.
    let pinned = Trust::Pinned(ServerCert::generate().fingerprint());
    let mut join = joining(&host, None, pinned);
    let seen = run(&mut host, &mut join);
    assert!(join.is_over(), "{seen:?}");
    assert!(
        seen.iter().any(
            |event| matches!(event, SessionEvent::Failed(reason) if reason.contains("token port"))
        ),
        "{seen:?}"
    );
}

#[test]
fn any_port_gives_the_game_and_its_token_port_one_number_and_a_taken_one_is_refused() {
    // QA-026: port 0 binds UDP first, then TCP on the same number, which
    // another program may hold; port 0 tries again, a chosen port doesn't.
    let held = std::net::TcpListener::bind(("0.0.0.0", 0)).unwrap();
    let taken = held.local_addr().unwrap().port();
    let secured = Secured::new(ServerCert::generate());
    let err = crate::transport::bind_game_and_token_ports(taken, &secured, rules(None))
        .err()
        .expect("a chosen port that TCP can't have is refused");
    assert_eq!(err.kind(), std::io::ErrorKind::AddrInUse);

    let (socket, tokens) =
        crate::transport::bind_game_and_token_ports(0, &secured, rules(None)).unwrap();
    assert_eq!(socket.local_addr().unwrap().port(), tokens.port());
}

#[test]
fn a_password_never_goes_unsecured_to_an_internet_address() {
    use crate::transport::{is_local_network, may_join_unsecured};
    let public: IpAddr = [203, 0, 113, 9].into();
    assert!(!may_join_unsecured(public, Some("swordfish")));
    assert!(
        may_join_unsecured(public, None),
        "no password, nothing to leak"
    );
    assert!(may_join_unsecured(public, Some("")));
    for local in [
        "127.0.0.1",
        "10.1.2.3",
        "172.16.0.5",
        "172.31.255.1",
        "192.168.1.20",
        "169.254.10.1",
        "100.64.0.1",
        "100.127.255.254",
        "::1",
        "fd12:3456::1",
        "fe80::1",
        "::ffff:192.168.0.2",
    ] {
        let ip: IpAddr = local.parse().unwrap();
        assert!(is_local_network(ip), "{local}");
        assert!(may_join_unsecured(ip, Some("swordfish")), "{local}");
    }
    for internet in [
        "8.8.8.8",
        "172.32.0.1",
        "100.128.0.1",
        "2001:db8::1",
        "::ffff:8.8.8.8",
    ] {
        let ip: IpAddr = internet.parse().unwrap();
        assert!(!is_local_network(ip), "{internet}");
    }
}

#[test]
fn a_password_still_joins_an_unsecured_server_on_this_computer() {
    let mut host = udp_host(None, Some("swordfish"));
    let mut join = joining(&host, Some("swordfish"), Trust::Any);
    let seen = run(&mut host, &mut join);
    assert!(join.you().is_some(), "not in: {seen:?}");
    assert!(!join.is_secured());
}

#[test]
fn five_wrong_passwords_a_minute_and_the_next_is_refused_before_the_password_is_checked() {
    let port = token_port(ServerCert::generate(), Some("swordfish"));
    let p = port.port();
    for guess in 0..5 {
        let wrong = refused(fetch_token(
            local(p),
            &request(Some(&format!("guess{guess}")), p),
            &Trust::Any,
        ));
        assert!(wrong.contains("Wrong password"), "{wrong}");
    }
    // Even the right one waits now: the limit comes first.
    let held = refused(fetch_token(
        local(p),
        &request(Some("swordfish"), p),
        &Trust::Any,
    ));
    assert!(held.contains("Too many wrong passwords"), "{held}");
    assert_eq!(port.issued(), 0);
}

#[test]
fn one_address_holding_requests_open_doesnt_hold_up_another() {
    use crate::secure::Busy;
    let busy = Busy::default();
    let stranger: IpAddr = [203, 0, 113, 7].into();
    assert!((0..4).all(|_| busy.enter(stranger)));
    assert!(!busy.enter(stranger), "a fifth at once is refused");
    assert!(
        busy.enter([203, 0, 113, 8].into()),
        "another address still may"
    );
    busy.leave(stranger);
    assert!(busy.enter(stranger), "and one more once one is done");
    // This computer's own (bots, scale tests) aren't held to it.
    assert!((0..100).all(|_| busy.enter([127, 0, 0, 1].into())));
}

#[test]
fn passwords_are_compared_whole() {
    use crate::handshake::password_matches;
    assert!(password_matches(None, None));
    assert!(password_matches(None, Some("anything")));
    assert!(password_matches(Some("swordfish"), Some("swordfish")));
    assert!(!password_matches(Some("swordfish"), Some("swordfis")));
    assert!(!password_matches(Some("swordfish"), Some("swordfish!")));
    assert!(!password_matches(Some("swordfish"), Some("Swordfish")));
    assert!(!password_matches(Some("swordfish"), None));
    assert!(!password_matches(Some(""), None));
}

#[test]
fn a_player_keeps_their_user_id_only_with_the_key_that_first_proved_it() {
    let key = || PlayerKey::load_or_create(None).map(Arc::new);
    let folder = temp_file("player-keys");
    let folder = folder.parent().unwrap();
    let mut host = udp_host(Some(ServerCert::generate()), None);
    host.set_key_folder(Some(folder));
    let mut ann = joining_as(&host, 1, key());
    run(&mut host, &mut ann);
    let you = ann.you().expect("Ann is in").clone();
    assert_eq!(you.user_id, 1);
    assert!(host.is_verified(you.id));

    // Someone else saying they're UserId 1, with their own key: another
    // UserId, still verified (it's theirs from now on).
    let mut eve = joining_as(&host, 1, key());
    run(&mut host, &mut eve);
    let eve_is = eve.you().expect("Eve is in").clone();
    assert_ne!(eve_is.user_id, 1);
    assert!(host.is_verified(eve_is.id));

    // An older player without a key, saying the same, once the server has
    // started again (the keys are in its data folder): another, and
    // unverified (no console).
    drop(host);
    let mut host = udp_host(Some(ServerCert::generate()), None);
    host.set_key_folder(Some(folder));
    let mut old = joining_as(&host, 1, None);
    run(&mut host, &mut old);
    let old_is = old.you().expect("the older player is in").clone();
    assert_ne!(old_is.user_id, 1);
    assert!(!host.is_verified(old_is.id));
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_proof_that_doesnt_hold_gets_no_token() {
    let cert = ServerCert::generate();
    let port = token_port(cert, None);
    let p = port.port();
    // Signed for another server: the key is right, the fingerprint isn't.
    let key = PlayerKey::load_or_create(None).unwrap();
    let mut forged = request(None, p);
    forged.user_id = 1;
    (forged.key, forged.proof) = key.prove(&ServerCert::generate().fingerprint(), 1);
    let reason = refused(fetch_token(local(p), &forged, &Trust::Any));
    assert!(reason.contains("check who you are"), "{reason}");
    // With the right signer, the request is signed once the certificate
    // is known, and gets a token.
    let signed = request(None, p).signed_by(1, Some(Arc::new(key)));
    assert!(fetch_token(local(p), &signed, &Trust::Any).is_ok());
}

/// Shield Phase 6: the token port turns away what the host turned away,
/// an address cooling off and a banned range, before it reads anything
/// else, and lets it back once it's over.
#[test]
fn the_token_port_turns_away_an_address_the_host_cooled_off_or_banned() {
    let mut with_turn_away = rules(None);
    let turn_away = crate::TurnAway::default();
    with_turn_away.turn_away = turn_away.clone();
    let port = TokenPort::start(0, &Secured::new(ServerCert::generate()), with_turn_away).unwrap();
    let p = port.port();
    let loopback: std::net::IpAddr = [127, 0, 0, 1].into();
    turn_away.cool_off(loopback, 0.3);
    let cooling = refused(fetch_token(local(p), &request(None, p), &Trust::Any));
    assert!(cooling.contains("try again in 1 minute"), "{cooling}");
    std::thread::sleep(std::time::Duration::from_millis(350));
    assert!(fetch_token(local(p), &request(None, p), &Trust::Any).is_ok());
    let mut bans = axcenity_shield::BanList::default();
    bans.add(axcenity_shield::NewBan {
        target: axcenity_shield::BanTarget::Addresses {
            range: "127.0.0.0/24".parse().unwrap(),
        },
        reason: "a test range".to_owned(),
        decided_by: "console".to_owned(),
        at: axcenity_shield::Moment {
            game_seconds: 0.0,
            unix_ms: crate::turn_away::unix_ms(),
        },
        days: Some(1.0),
        session: "s".to_owned(),
        evidence: Vec::new(),
    })
    .unwrap();
    turn_away.set_bans(&bans);
    let banned = refused(fetch_token(local(p), &request(None, p), &Trust::Any));
    assert!(
        banned.contains("banned") && banned.contains("a test range"),
        "{banned}"
    );
    turn_away.set_bans(&axcenity_shield::BanList::default());
    assert!(fetch_token(local(p), &request(None, p), &Trust::Any).is_ok());
    assert_eq!(port.issued(), 2);
}
