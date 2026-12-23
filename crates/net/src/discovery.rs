//! Finding games on the local network by broadcast.
//!
//! A host answers on the discovery port ([`DISCOVERY_PORT`](crate::DISCOVERY_PORT)):
//! a [`LanSearch`] broadcasts a question there (and asks this computer
//! too), and each [`LanAnswerer`] replies with its game, version, port and
//! players. Only one host on a computer can answer, the first to take the
//! port; others still take joins by address. Questions from outside the
//! local networks get no answer ([`is_local`]).

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::Duration;

use axcenity_script::LanGame;
use serde::{Deserialize, Serialize};

/// The question, which also tells Axcenity's packets from others'.
const QUESTION: &[u8] = b"AXCENITY-LAN?1";
/// How long a search listens for answers.
pub const SEARCH_TIME: Duration = Duration::from_millis(1000);
/// A search asks again this often, in case a packet was lost.
const ASK_EVERY: Duration = Duration::from_millis(300);

#[derive(Serialize, Deserialize)]
struct Answer {
    /// A number for this host, so one found at two addresses is listed once.
    host: u64,
    game: String,
    version: String,
    port: u16,
    players: u32,
    max_players: u32,
    password: bool,
}

/// What a host says about itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostInfo {
    pub game: String,
    pub version: String,
    /// The game's UDP port, for joining.
    pub port: u16,
    pub players: u32,
    pub max_players: u32,
    pub password: bool,
}

/// A host's answers to searches.
pub struct LanAnswerer {
    socket: UdpSocket,
    host: u64,
    /// This computer's network address, which is answered whatever range
    /// it's in: a search on this computer can ask there.
    own: Option<IpAddr>,
}

impl LanAnswerer {
    /// Listens for searches on `port` of every address (0 picks a free one,
    /// for tests). An error when another host on this computer has it.
    pub fn bind(port: u16) -> io::Result<LanAnswerer> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
        socket.set_nonblocking(true)?;
        let host = axcenity_platform::system_now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64
            ^ u64::from(axcenity_platform::process_id());
        let own = crate::port_map::this_computers_address().map(IpAddr::V4);
        Ok(LanAnswerer { socket, host, own })
    }

    /// The port it listens on (the one picked, when bound to port 0).
    pub fn port(&self) -> Option<u16> {
        self.socket.local_addr().ok().map(|address| address.port())
    }

    /// Answers every question that arrived.
    pub fn answer(&self, info: &HostInfo) {
        let mut buffer = [0u8; 64];
        while let Ok((length, from)) = self.socket.recv_from(&mut buffer) {
            let asker = from.ip();
            if &buffer[..length] != QUESTION || !(is_local(asker) || Some(asker) == self.own) {
                continue;
            }
            let answer = Answer {
                host: self.host,
                game: info.game.clone(),
                version: info.version.clone(),
                port: info.port,
                players: info.players,
                max_players: info.max_players,
                password: info.password,
            };
            let bytes = serde_json::to_vec(&answer).expect("answers always serialize");
            if let Err(err) = self.socket.send_to(&bytes, from) {
                log::debug!("LAN answer to {from}: {err}");
            }
        }
    }
}

/// Whether a question from `address` gets an answer (besides this
/// computer's own network address): only from this computer and local
/// networks (private, link-local, and the shared
/// 100.64.0.0/10 range Tailscale and carrier NAT use), never from the
/// internet. A server on a public address would otherwise answer anyone's
/// 14-byte question with a ten times bigger packet (a reflection
/// amplifier) and tell scanners about its game (EA07-9).
pub(crate) fn is_local(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(v4) => {
            let [a, b, ..] = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || (a == 100 && (64..128).contains(&b))
        }
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => is_local(IpAddr::V4(v4)),
            // Loopback, unique local (fc00::/7) and link-local (fe80::/10).
            None => {
                let first = v6.segments()[0];
                v6.is_loopback() || (first & 0xfe00) == 0xfc00 || (first & 0xffc0) == 0xfe80
            }
        },
    }
}

/// One `FindLanGames`: asks for [`SEARCH_TIME`], then lists what answered.
pub struct LanSearch {
    socket: UdpSocket,
    port: u16,
    /// Only this game's hosts are listed.
    game: String,
    /// Where questions go: the whole network, and this computer (a
    /// broadcast may not come back to the computer that sent it).
    ask_at: Vec<Ipv4Addr>,
    elapsed: Duration,
    asked: Option<Duration>,
    found: Vec<(u64, LanGame)>,
}

impl LanSearch {
    /// Starts asking on the discovery `port` for hosts of `game`.
    pub fn start(port: u16, game: &str) -> io::Result<LanSearch> {
        let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
        socket.set_nonblocking(true)?;
        socket.set_broadcast(true)?;
        Ok(LanSearch {
            socket,
            port,
            game: game.to_owned(),
            ask_at: vec![Ipv4Addr::BROADCAST, Ipv4Addr::LOCALHOST],
            elapsed: Duration::ZERO,
            asked: None,
            found: Vec::new(),
        })
    }

    /// Asks only at `address`, as a question from another computer arrives
    /// at this one's network address (tests).
    #[cfg(test)]
    pub(crate) fn asking_only(mut self, address: Ipv4Addr) -> LanSearch {
        self.ask_at = vec![address];
        self
    }

    fn ask(&mut self) {
        for &to in &self.ask_at {
            if let Err(err) = self.socket.send_to(QUESTION, (to, self.port)) {
                log::debug!("LAN search to {to}: {err}");
            }
        }
        self.asked = Some(self.elapsed);
    }

    /// Asks and listens; the games found once the search time is up.
    pub fn update(&mut self, elapsed: Duration) -> Option<Vec<LanGame>> {
        self.elapsed += elapsed;
        if self
            .asked
            .is_none_or(|asked| self.elapsed - asked >= ASK_EVERY)
        {
            self.ask();
        }
        let mut buffer = [0u8; 1024];
        while let Ok((length, from)) = self.socket.recv_from(&mut buffer) {
            if let Ok(answer) = serde_json::from_slice::<Answer>(&buffer[..length]) {
                self.note(answer, from);
            }
        }
        (self.elapsed >= SEARCH_TIME).then(|| self.found.iter().map(|(_, g)| g.clone()).collect())
    }

    fn note(&mut self, answer: Answer, from: SocketAddr) {
        if answer.game != self.game {
            return;
        }
        let address = SocketAddr::new(from.ip(), answer.port);
        let game = LanGame {
            name: answer.game,
            version: answer.version,
            address: address.to_string(),
            players: answer.players,
            max_players: answer.max_players,
            has_password: answer.password,
        };
        match self.found.iter_mut().find(|(host, _)| *host == answer.host) {
            // Found again at another address: the network one is the one
            // other computers can join too.
            Some((_, known)) => {
                let known_is_local = known
                    .address
                    .parse::<SocketAddr>()
                    .is_ok_and(|known| known.ip().is_loopback());
                if known_is_local && !from.ip().is_loopback() {
                    *known = game;
                }
            }
            None => self.found.push((answer.host, game)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_local;

    #[test]
    fn only_local_networks_get_answers() {
        for address in [
            "127.0.0.1",
            "192.168.1.5",
            "10.0.0.7",
            "172.16.4.1",
            "169.254.3.3",
            "100.64.0.1",
            "100.127.255.254",
            "::1",
            "fe80::1",
            "fd12::1",
            "::ffff:192.168.1.5",
        ] {
            assert!(is_local(address.parse().unwrap()), "{address}");
        }
        for address in [
            "203.0.113.5",
            "8.8.8.8",
            "100.128.0.1",
            "172.32.0.1",
            "2001:db8::1",
            "::ffff:203.0.113.5",
        ] {
            assert!(!is_local(address.parse().unwrap()), "{address}");
        }
    }
}
