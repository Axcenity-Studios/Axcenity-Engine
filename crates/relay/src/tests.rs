use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::time::Duration;

use super::protocol::{
    Bound, FromRelay, Packet, ToRelay, display_code, normalize_code, read_line, send_line,
};
use super::{Relay, RelaySettings, secret_from_hex};

fn relay() -> Relay {
    Relay::start(RelaySettings {
        port: 0,
        max_games: 2,
        max_players: 2,
    })
    .expect("a free port")
}

fn local(port: u16) -> SocketAddr {
    ([127, 0, 0, 1], port).into()
}

fn tcp(relay: &Relay) -> TcpStream {
    let stream = TcpStream::connect(local(relay.port())).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    stream
}

fn udp() -> UdpSocket {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    socket
}

/// A host: its connection, code, secret and game socket (the relay knows
/// where it is).
fn host(relay: &Relay) -> (TcpStream, String, [u8; 16], UdpSocket) {
    let mut control = tcp(relay);
    send_line(
        &mut control,
        &ToRelay::Host {
            game: "Castle".to_owned(),
            reclaim: None,
        },
    )
    .unwrap();
    let FromRelay::Hosted { code, secret } = read_line(&mut control).unwrap() else {
        panic!("not hosted");
    };
    let secret = secret_from_hex(&secret).unwrap();
    let game = udp();
    game.send_to(&Packet::Host { secret }.to_bytes(), local(relay.port()))
        .unwrap();
    // Until the relay has taken it in.
    std::thread::sleep(Duration::from_millis(200));
    (control, code, secret, game)
}

fn receive(socket: &UdpSocket) -> (Vec<u8>, SocketAddr) {
    let mut buffer = [0u8; 2048];
    let (len, from) = socket.recv_from(&mut buffer).expect("a packet");
    (buffer[..len].to_vec(), from)
}

fn bind(relay: &Relay, player: &UdpSocket, code: &str) -> Bound {
    let code: [u8; 6] = code.as_bytes().try_into().unwrap();
    player
        .send_to(&Packet::Bind { code }.to_bytes(), local(relay.port()))
        .unwrap();
    let (bytes, _) = receive(player);
    match Packet::read(&bytes) {
        Some(Packet::Bound(bound)) => bound,
        other => panic!("{other:?}"),
    }
}

#[test]
fn packets_and_codes_read_back() {
    let to: SocketAddr = "203.0.113.4:47800".parse().unwrap();
    for packet in [
        Packet::Data {
            player: 7,
            payload: b"netcode",
        },
        Packet::Punch,
        Packet::Host { secret: [9; 16] },
        Packet::Bind { code: *b"K7QM2P" },
        Packet::Bound(Bound::To {
            host: None,
            you: to,
        }),
        Packet::Bound(Bound::To {
            host: Some(to),
            you: to,
        }),
        Packet::Bound(Bound::NoGame),
        Packet::Bound(Bound::Full),
    ] {
        assert_eq!(Packet::read(&packet.to_bytes()), Some(packet));
    }
    assert_eq!(Packet::read(b"\x05netcode"), None);
    assert_eq!(normalize_code(" k7q-m2p "), Some("K7QM2P".to_owned()));
    assert_eq!(normalize_code("K7QM2"), None);
    assert_eq!(normalize_code("K7QM2O"), None, "no O: it looks like 0");
    assert_eq!(display_code("K7QM2P"), "K7Q-M2P");
}

#[test]
fn a_player_bound_by_code_learns_where_the_host_is_and_the_host_is_asked_to_punch() {
    let relay = relay();
    let (mut control, code, _, game) = host(&relay);
    let player = udp();
    let Bound::To { host, you } = bind(&relay, &player, &code) else {
        panic!("not bound");
    };
    assert_eq!(host, Some(game.local_addr().unwrap()));
    assert_eq!(you, player.local_addr().unwrap());
    assert_eq!(
        read_line::<FromRelay>(&mut control).unwrap(),
        FromRelay::Punch { to: you }
    );
    assert_eq!(bind(&relay, &udp(), "ZZZZZZ"), Bound::NoGame);
}

#[test]
fn a_bound_players_packets_reach_the_host_and_its_answers_come_back() {
    let relay = relay();
    let (_control, code, _, game) = host(&relay);
    let player = udp();
    bind(&relay, &player, &code);
    player.send_to(b"\x05hello", local(relay.port())).unwrap();
    let (bytes, from) = receive(&game);
    assert_eq!(from, local(relay.port()));
    let Some(Packet::Data {
        player: id,
        payload,
    }) = Packet::read(&bytes)
    else {
        panic!("{bytes:?}");
    };
    assert_eq!(payload, b"\x05hello");
    game.send_to(
        &Packet::Data {
            player: id,
            payload: b"\x05back",
        }
        .to_bytes(),
        local(relay.port()),
    )
    .unwrap();
    let (bytes, from) = receive(&player);
    assert_eq!(
        (bytes.as_slice(), from),
        (&b"\x05back"[..], local(relay.port()))
    );

    // Two players at most: a third is told the game is full.
    bind(&relay, &udp(), &code);
    assert_eq!(bind(&relay, &udp(), &code), Bound::Full);
    assert_eq!(relay.players(), 2);
}

#[test]
fn a_join_by_code_is_spliced_to_a_connection_the_host_opens() {
    let relay = relay();
    let (mut control, code, secret, _game) = host(&relay);
    let mut player = tcp(&relay);
    send_line(
        &mut player,
        &ToRelay::Join {
            code: display_code(&code).to_lowercase(),
        },
    )
    .unwrap();
    let FromRelay::Open { id, from } = read_line(&mut control).unwrap() else {
        panic!("no open");
    };
    assert_eq!(from, player.local_addr().unwrap());
    let mut data = tcp(&relay);
    send_line(
        &mut data,
        &ToRelay::Data {
            id,
            secret: super::protocol::to_hex(&secret),
        },
    )
    .unwrap();
    assert_eq!(
        read_line::<FromRelay>(&mut player).unwrap(),
        FromRelay::Joined
    );
    player.write_all(b"client hello").unwrap();
    let mut got = [0u8; 12];
    data.read_exact(&mut got).unwrap();
    assert_eq!(&got, b"client hello");
    data.write_all(b"token").unwrap();
    drop(data);
    let mut answer = String::new();
    player.read_to_string(&mut answer).unwrap();
    assert_eq!(answer, "token");

    // No such game.
    let mut stranger = tcp(&relay);
    send_line(
        &mut stranger,
        &ToRelay::Join {
            code: "ZZZZZZ".to_owned(),
        },
    )
    .unwrap();
    let FromRelay::Refused { reason } = read_line(&mut stranger).unwrap() else {
        panic!("not refused");
    };
    assert!(reason.contains("ZZZ-ZZZ"), "{reason}");
}

#[test]
fn a_host_whose_connection_dropped_takes_its_code_back() {
    let relay = relay();
    let (control, code, secret, _game) = host(&relay);
    drop(control);
    std::thread::sleep(Duration::from_millis(1500));
    let mut again = tcp(&relay);
    send_line(
        &mut again,
        &ToRelay::Host {
            game: "Castle".to_owned(),
            reclaim: Some((code.clone(), super::protocol::to_hex(&secret))),
        },
    )
    .unwrap();
    let FromRelay::Hosted { code: same, .. } = read_line(&mut again).unwrap() else {
        panic!("not hosted");
    };
    assert_eq!(same, code);
    assert_eq!(relay.games(), 1);

    // A wrong secret gets a new code, and the relay's limit holds.
    let (_c, other, _, _) = host(&relay);
    assert_ne!(other, code);
    let mut third = tcp(&relay);
    send_line(
        &mut third,
        &ToRelay::Host {
            game: "Castle".to_owned(),
            reclaim: Some((code, "00".repeat(16))),
        },
    )
    .unwrap();
    assert!(matches!(
        read_line::<FromRelay>(&mut third).unwrap(),
        FromRelay::Refused { .. }
    ));
}

/// Lines for one host from many threads arrive whole, one after another
/// (REM-P0-13): its writer thread writes each line in one go.
#[test]
fn lines_told_from_two_threads_at_once_each_arrive_whole() {
    use std::io::BufRead;
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let reader = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
    let (writer, _) = listener.accept().unwrap();
    let first = FromRelay::Hosted {
        code: "ABCDEF".to_owned(),
        secret: "00".to_owned(),
    };
    let control = super::Control::start(&writer, first).unwrap();
    let threads: Vec<_> = (0..2)
        .map(|n| {
            let lines = control.lines.clone();
            std::thread::spawn(move || {
                for port in 0..1000u16 {
                    let to = SocketAddr::from(([10, 0, 0, n], port));
                    lines.send(FromRelay::Punch { to }).unwrap();
                }
            })
        })
        .collect();
    let mut lines = std::io::BufReader::new(reader).lines();
    let first: FromRelay = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
    assert!(
        matches!(first, FromRelay::Hosted { .. }),
        "Hosted goes first"
    );
    for _ in 0..2000 {
        let line = lines.next().unwrap().unwrap();
        let message: FromRelay = serde_json::from_str(&line).unwrap_or_else(|_| panic!("{line}"));
        assert!(matches!(message, FromRelay::Punch { .. }));
    }
    for thread in threads {
        thread.join().unwrap();
    }
}

/// A host that stops reading never holds the relay up: its queue fills,
/// and what doesn't fit is dropped and noted.
#[test]
fn telling_a_host_that_doesnt_read_never_waits() {
    let relay = relay();
    let (lines, _queue) = std::sync::mpsc::sync_channel(1);
    let start = std::time::Instant::now();
    for port in 0..100u16 {
        let to = SocketAddr::from(([10, 0, 0, 1], port));
        super::tell(&relay.shared, Some(lines.clone()), FromRelay::Punch { to });
    }
    assert!(start.elapsed() < Duration::from_millis(100));
    let log = relay.take_log();
    assert_eq!(
        log.iter()
            .filter(|line| line.contains("isn't reading"))
            .count(),
        99,
        "{log:?}"
    );
}

#[test]
fn new_players_are_counted_per_second() {
    let now = std::time::Instant::now();
    let mut window = (0, now);
    let allowed = (0..15)
        .filter(|_| super::allow_per_second(&mut window, now, 10))
        .count();
    assert_eq!(allowed, 10);
    let later = now + Duration::from_secs(1);
    assert!(super::allow_per_second(&mut window, later, 10));
}

/// SH-001: a forged `Bind` from an address that is already bound isn't a
/// new player, so the per-address limit didn't apply, and each one got a
/// `Bound` several times its size: the relay reflected it at any rate.
#[test]
fn a_bound_players_repeated_binds_are_answered_at_most_every_200_ms() {
    let relay = relay();
    let (_control, code, _, _game) = host(&relay);
    let player = udp();
    bind(&relay, &player, &code);
    let code_bytes: [u8; 6] = code.as_bytes().try_into().unwrap();
    let packet = Packet::Bind { code: code_bytes }.to_bytes();
    // Past the first answer's window, then a burst well inside one window.
    std::thread::sleep(Duration::from_millis(250));
    for _ in 0..50 {
        player.send_to(&packet, local(relay.port())).unwrap();
    }
    player
        .set_read_timeout(Some(Duration::from_millis(150)))
        .unwrap();
    let mut answers = 0;
    let mut buffer = [0u8; 2048];
    while let Ok((len, _)) = player.recv_from(&mut buffer) {
        if matches!(Packet::read(&buffer[..len]), Some(Packet::Bound(_))) {
            answers += 1;
        }
    }
    assert_eq!(answers, 1, "one answer for a burst of 50 Binds");
    // A player whose answer was lost asks again 250 ms later, and is
    // answered.
    std::thread::sleep(Duration::from_millis(250));
    player
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    assert!(matches!(bind(&relay, &player, &code), Bound::To { .. }));
}

/// xorshift64*: enough randomness for fuzzing, no dependency (as `net`'s
/// `decode_fuzz_tests`).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }

    /// `bytes` with a few bytes changed, cut, repeated or added.
    fn mutate(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut out = bytes.to_vec();
        for _ in 0..1 + self.below(4) {
            match self.below(5) {
                0 if !out.is_empty() => {
                    let at = self.below(out.len());
                    out[at] = self.next() as u8;
                }
                1 if !out.is_empty() => out.truncate(self.below(out.len())),
                2 => {
                    let at = self.below(out.len() + 1);
                    out.insert(at, self.next() as u8);
                }
                3 if !out.is_empty() => {
                    let from = self.below(out.len());
                    let piece = out[from..].to_vec();
                    out.extend(piece);
                }
                _ => out.push(self.next() as u8),
            }
        }
        out
    }
}

/// Mutated packets per test: 100,000 unless `AXCENITY_FUZZ_ROUNDS` says
/// otherwise.
fn rounds() -> usize {
    std::env::var("AXCENITY_FUZZ_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100_000)
}

fn seed_packets() -> Vec<Vec<u8>> {
    let to: SocketAddr = "[2001:db8::1]:47800".parse().unwrap();
    [
        Packet::Data {
            player: 7,
            payload: b"netcode",
        },
        Packet::Punch,
        Packet::Host { secret: [9; 16] },
        Packet::Bind { code: *b"K7QM2P" },
        Packet::Bound(Bound::To {
            host: Some(to),
            you: "203.0.113.4:47800".parse().unwrap(),
        }),
        Packet::Bound(Bound::NoGame),
        Packet::Bound(Bound::Full),
    ]
    .iter()
    .map(Packet::to_bytes)
    .collect()
}

/// Anyone on the internet can send the relay UDP (B3): changed, cut short
/// and random packets are read as a relay packet or as none, never a
/// panic, and a packet that reads back writes the same bytes again.
#[test]
fn mutated_and_random_relay_packets_never_panic() {
    let seeds = seed_packets();
    let mut rng = Rng(0x5eed_0001);
    for round in 0..rounds() {
        let bytes = if round % 8 == 0 {
            let mut random = b"AXR".to_vec();
            random.extend((0..rng.below(64)).map(|_| rng.next() as u8));
            random
        } else {
            {
                let seed = rng.below(seeds.len());
                rng.mutate(&seeds[seed])
            }
        };
        if let Some(packet) = Packet::read(&bytes) {
            // Reading is total and writing is its inverse for what reads.
            let again = packet.to_bytes();
            assert_eq!(Packet::read(&again), Some(packet));
        }
    }
}

/// Control lines come from anyone who opens a TCP connection: changed and
/// over-long lines are an error, never a panic, and no line longer than
/// the limit is read.
#[test]
fn mutated_control_lines_are_errors_not_panics() {
    let seeds: Vec<Vec<u8>> = [
        serde_json::to_vec(&ToRelay::Host {
            game: "Castle".to_owned(),
            reclaim: Some(("K7QM2P".to_owned(), "00".repeat(16))),
        }),
        serde_json::to_vec(&ToRelay::Data {
            id: 9,
            secret: "ab".repeat(16),
        }),
        serde_json::to_vec(&ToRelay::Join {
            code: "K7QM2P".to_owned(),
        }),
    ]
    .into_iter()
    .map(Result::unwrap)
    .collect();
    let mut rng = Rng(0x5eed_0002);
    for _ in 0..rounds() / 4 {
        let mut line = {
            let seed = rng.below(seeds.len());
            rng.mutate(&seeds[seed])
        };
        line.retain(|b| *b != b'\n');
        line.push(b'\n');
        let _ = read_line::<ToRelay>(&mut line.as_slice());
    }
    // A line past the limit stops at the limit.
    let mut long = vec![b'a'; super::protocol::MOST_LINE_BYTES * 4];
    long.push(b'\n');
    let mut reader = long.as_slice();
    assert!(read_line::<ToRelay>(&mut reader).is_err());
    assert!(reader.len() > super::protocol::MOST_LINE_BYTES * 2);
}

/// A live relay that is sent thousands of hostile datagrams still binds a
/// real player and forwards its packets.
#[test]
fn a_relay_sent_hostile_datagrams_keeps_working() {
    let relay = relay();
    let (_control, code, _, game) = host(&relay);
    let attacker = udp();
    let seeds = seed_packets();
    let mut rng = Rng(0x5eed_0003);
    for _ in 0..5_000 {
        let bytes = {
            let seed = rng.below(seeds.len());
            rng.mutate(&seeds[seed])
        };
        let _ = attacker.send_to(&bytes, local(relay.port()));
    }
    let player = udp();
    assert!(matches!(bind(&relay, &player, &code), Bound::To { .. }));
    player.send_to(b"\x05hello", local(relay.port())).unwrap();
    loop {
        let (bytes, _) = receive(&game);
        if let Some(Packet::Data { payload, .. }) = Packet::read(&bytes)
            && payload == b"\x05hello"
        {
            break;
        }
    }
}
