//! Engineering audit EA07-10: a host's UDP socket can emulate a worse
//! network (`Server::emulate_udp`, `axcenity-server --emulate`), so real
//! processes see real round trips and loss.

use std::time::Duration;
use web_time::Instant;

use crate::rejoin_tests::game;
use crate::session::{Host, HostSettings, Join};
use crate::transport::{Client, Conditions, Server};

const FRAME: Duration = Duration::from_millis(5);

fn udp_host() -> Host {
    Host::new(
        Server::listen(0, 4).expect("a free port"),
        HostSettings {
            game: game(),
            max_players: 2,
            password: None,
            own_player: None,
        },
    )
}

/// Real-time frames until the join is in, or `limit` passes: how long it
/// took, or `None`.
fn join_time(host: &mut Host, limit: Duration) -> Option<Duration> {
    let address = format!("127.0.0.1:{}", host.port().unwrap());
    let mut join = Join::start(Client::connect(&address).unwrap(), &game(), "Ann", None, 1);
    let start = Instant::now();
    while start.elapsed() < limit {
        join.flush();
        join.update(FRAME);
        host.update(FRAME);
        host.flush();
        if join.you().is_some() {
            return Some(start.elapsed());
        }
        std::thread::sleep(FRAME);
    }
    None
}

#[test]
fn an_emulated_delay_makes_every_round_trip_of_a_udp_join_that_much_longer() {
    let mut plain = udp_host();
    let quick = join_time(&mut plain, Duration::from_secs(10)).expect("joins");

    let mut slow = udp_host();
    slow.server_mut().emulate_udp(Conditions {
        latency: Duration::from_millis(100),
        jitter: Duration::from_millis(10),
        loss: 0.0,
    });
    let late = join_time(&mut slow, Duration::from_secs(10)).expect("joins, later");
    // netcode's request and challenge, then Hello and Welcome: at least
    // two round trips of 200 ms (each way held 90 to 110 ms).
    assert!(
        late >= Duration::from_millis(360),
        "{late:?} (plain {quick:?})"
    );
    assert!(
        late > quick + Duration::from_millis(300),
        "{late:?} vs {quick:?}"
    );
}

#[test]
fn an_emulated_total_loss_lets_nothing_through_until_it_stops() {
    let mut host = udp_host();
    host.server_mut().emulate_udp(Conditions {
        latency: Duration::ZERO,
        jitter: Duration::ZERO,
        loss: 1.0,
    });
    assert_eq!(join_time(&mut host, Duration::from_millis(800)), None);
    host.server_mut().emulate_udp(Conditions::default());
    assert!(join_time(&mut host, Duration::from_secs(10)).is_some());
}
