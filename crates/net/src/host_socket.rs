//! A host's UDP socket and netcode server (in place of `renet_netcode`'s
//! server transport, which it follows): the same, plus players who reach
//! the host through a relay (MP5). Their packets arrive from the relay
//! inside `Data` packets with the relay's number for the player; netcode
//! sees each such player at an address of its own in `fd61:7872::/32`
//! (never a real one), and packets to that address go back through the
//! relay.

use std::collections::VecDeque;
use std::io;
use std::net::{Ipv6Addr, SocketAddr, SocketAddrV6, UdpSocket};
use std::time::Duration;
use web_time::Instant;

use axcenity_relay::protocol::Packet;
use renet::{ClientId, RenetServer};
use renetcode::{NETCODE_MAX_PACKET_BYTES, NetcodeServer, ServerConfig, ServerResult};

use crate::transport::Conditions;

/// A worse network than the real one, on a host's UDP socket (engineering
/// audit EA07-10): every datagram in and out is held `latency` (give or
/// take `jitter`) and `loss` of them are dropped, so real-process runs
/// (`axcenity-server --emulate`, the bots) see the round trips and loss the
/// loopback tests emulate. Both directions are held here, so the round
/// trip grows by twice the latency, as on the loopback.
struct Emulator {
    conditions: Conditions,
    /// Datagrams that came in, each with when it's due.
    incoming: VecDeque<(Instant, SocketAddr, Vec<u8>)>,
    /// Datagrams to send, each with when it's due and where to.
    outgoing: VecDeque<(Instant, SocketAddr, Vec<u8>)>,
    /// xorshift's state, for loss and jitter.
    seed: u64,
}

impl Emulator {
    fn new(conditions: Conditions) -> Emulator {
        Emulator {
            conditions,
            incoming: VecDeque::new(),
            outgoing: VecDeque::new(),
            seed: 0x9e37_79b9_7f4a_7c15,
        }
    }

    /// A number from 0 up to 1.
    fn random(&mut self) -> f64 {
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.seed = x;
        (x >> 11) as f64 / (1u64 << 53) as f64
    }

    /// When a datagram sent or received `now` is due, or `None` if it's
    /// lost.
    fn due(&mut self, now: Instant) -> Option<Instant> {
        if self.conditions.loss > 0.0 && self.random() < self.conditions.loss {
            return None;
        }
        let jitter = self.conditions.jitter.as_secs_f64() * (self.random() * 2.0 - 1.0);
        let delay = (self.conditions.latency.as_secs_f64() + jitter).max(0.0);
        Some(now + Duration::from_secs_f64(delay))
    }

    /// Takes the datagrams of `queue` due by `now`, in the order they're due.
    fn take_due(
        queue: &mut VecDeque<(Instant, SocketAddr, Vec<u8>)>,
        now: Instant,
    ) -> Vec<(SocketAddr, Vec<u8>)> {
        let (due, later): (Vec<_>, Vec<_>) = queue.drain(..).partition(|(at, ..)| *at <= now);
        queue.extend(later);
        let mut due = due;
        due.sort_by_key(|(at, ..)| *at);
        due.into_iter().map(|(_, to, bytes)| (to, bytes)).collect()
    }

    /// The soonest a held datagram is due.
    fn next_due(&self) -> Option<Instant> {
        self.incoming
            .iter()
            .chain(&self.outgoing)
            .map(|(at, ..)| *at)
            .min()
    }
}

pub(crate) struct HostSocket {
    socket: UdpSocket,
    netcode: NetcodeServer,
    buffer: Box<[u8; 2048]>,
    /// The relay the host is reached through.
    relay: Option<SocketAddr>,
    /// Netcode packets wrapped for the relay go here.
    wrapped: Vec<u8>,
    /// A worse network, when one is emulated.
    emulator: Option<Emulator>,
}

/// The address netcode knows relayed player `player` by.
pub(crate) fn relayed_address(player: u32) -> SocketAddr {
    let ip = Ipv6Addr::new(
        0xfd61,
        0x7872,
        0,
        0,
        0,
        0,
        (player >> 16) as u16,
        player as u16,
    );
    SocketAddrV6::new(ip, 1, 0, 0).into()
}

/// The relay's number for the player at `address`, if it's a relayed one.
pub(crate) fn relayed_player(address: SocketAddr) -> Option<u32> {
    let SocketAddr::V6(address) = address else {
        return None;
    };
    let segments = address.ip().segments();
    (segments[..6] == [0xfd61, 0x7872, 0, 0, 0, 0])
        .then(|| (u32::from(segments[6]) << 16) | u32::from(segments[7]))
}

impl HostSocket {
    pub fn new(config: ServerConfig, socket: UdpSocket) -> io::Result<HostSocket> {
        socket.set_nonblocking(true)?;
        Ok(HostSocket {
            socket,
            netcode: NetcodeServer::new(config),
            buffer: Box::new([0; 2048]),
            relay: None,
            wrapped: Vec::with_capacity(NETCODE_MAX_PACKET_BYTES + 16),
            emulator: None,
        })
    }

    /// Makes every datagram in and out as late and as often lost as
    /// `conditions` say; the default conditions stop emulating.
    pub fn emulate(&mut self, conditions: Conditions) {
        if conditions == Conditions::default() {
            // What's held still goes, as it is due.
            if let Some(emulator) = &mut self.emulator {
                emulator.conditions = conditions;
            }
        } else {
            match &mut self.emulator {
                Some(emulator) => emulator.conditions = conditions,
                None => self.emulator = Some(Emulator::new(conditions)),
            }
        }
    }

    /// Takes players through `relay` from now on.
    pub fn set_relay(&mut self, relay: Option<SocketAddr>) {
        self.relay = relay;
    }

    /// The same socket, for the relay link's packets.
    pub fn socket_clone(&self) -> io::Result<UdpSocket> {
        self.socket.try_clone()
    }

    pub fn local_port(&self) -> Option<u16> {
        self.socket.local_addr().ok().map(|address| address.port())
    }

    pub fn client_addr(&self, id: ClientId) -> Option<SocketAddr> {
        self.netcode.client_addr(id)
    }

    pub fn disconnect_all(&mut self, server: &mut RenetServer) {
        for id in self.netcode.clients_id() {
            let result = self.netcode.disconnect(id);
            handle(
                result,
                &self.socket,
                self.relay,
                &mut self.wrapped,
                &mut self.emulator,
                server,
            );
        }
        // A host that stops sends its goodbyes now, however late the
        // emulated network would make them.
        if let Some(emulator) = &mut self.emulator {
            let mut held: Vec<_> = emulator.outgoing.drain(..).collect();
            held.sort_by_key(|(at, ..)| *at);
            for (_, to, bytes) in held {
                let _ = self.socket.send_to(&bytes, to);
            }
        }
    }

    /// Waits up to `timeout` for a packet to arrive, leaving it for
    /// [`HostSocket::update`]: true if one did. The socket blocks only for
    /// this wait, the host's rest between frames (performance initiative
    /// PI-1b); it is non-blocking again before this returns, or the error
    /// says it couldn't be, and the host must stop rather than block in a
    /// frame.
    pub fn wait_for_packet(&self, timeout: Duration) -> io::Result<bool> {
        // A held datagram falling due ends the rest too.
        let mut timeout = timeout;
        if let Some(due) = self.emulator.as_ref().and_then(Emulator::next_due) {
            let until = due.saturating_duration_since(Instant::now());
            if until < timeout {
                if until.is_zero() {
                    return Ok(true);
                }
                timeout = until;
            }
        }
        if timeout.is_zero() {
            return Ok(false);
        }
        self.socket.set_read_timeout(Some(timeout))?;
        self.socket.set_nonblocking(false)?;
        let mut probe = [0; 1];
        let peeked = self.socket.peek_from(&mut probe);
        // Twice, should the first fail: a blocking socket would hang the
        // next frame's `recv_from`.
        self.socket
            .set_nonblocking(true)
            .or_else(|_| self.socket.set_nonblocking(true))?;
        Ok(match peeked {
            Ok(_) => true,
            // Nothing came in time.
            Err(err)
                if matches!(
                    err.kind(),
                    io::ErrorKind::WouldBlock
                        | io::ErrorKind::TimedOut
                        | io::ErrorKind::Interrupted
                ) =>
            {
                false
            }
            // Anything else means something arrived (Windows reports a
            // datagram longer than the probe as an error, and resets): the
            // frame's `update` deals with it.
            Err(_) => true,
        })
    }

    /// Advances netcode by `elapsed` and takes in every packet that came.
    pub fn update(&mut self, elapsed: Duration, server: &mut RenetServer) -> io::Result<()> {
        self.netcode.update(elapsed);
        self.send_held();
        let mut held = Vec::new();
        if let Some(emulator) = &mut self.emulator {
            let now = Instant::now();
            loop {
                let (len, from) = match self.socket.recv_from(&mut self.buffer[..]) {
                    Ok(got) => got,
                    Err(err) if err.kind() == io::ErrorKind::WouldBlock => break,
                    Err(err) if err.kind() == io::ErrorKind::Interrupted => break,
                    Err(err) if err.kind() == io::ErrorKind::ConnectionReset => continue,
                    Err(err) => return Err(err),
                };
                if let Some(due) = emulator.due(now) {
                    emulator
                        .incoming
                        .push_back((due, from, self.buffer[..len].to_vec()));
                }
            }
            held = Emulator::take_due(&mut emulator.incoming, now);
        }
        let mut held = held.into_iter();
        loop {
            let (len, from) = if self.emulator.is_some() {
                let Some((from, bytes)) = held.next() else {
                    break;
                };
                self.buffer[..bytes.len()].copy_from_slice(&bytes);
                (bytes.len(), from)
            } else {
                match self.socket.recv_from(&mut self.buffer[..]) {
                    Ok(got) => got,
                    Err(err) if err.kind() == io::ErrorKind::WouldBlock => break,
                    Err(err) if err.kind() == io::ErrorKind::Interrupted => break,
                    // A packet to a player who has gone shows here on Windows.
                    Err(err) if err.kind() == io::ErrorKind::ConnectionReset => continue,
                    Err(err) => return Err(err),
                }
            };
            // A relayed player's packet, one of the relay's own, or a
            // netcode packet straight from a player.
            let relayed = match Packet::read(&self.buffer[..len]) {
                Some(Packet::Data { player, .. }) if Some(from) == self.relay => Some(player),
                Some(_) => continue,
                None => None,
            };
            let (from, packet) = match relayed {
                // The relay's header is 8 bytes: `AXR`, the kind and the
                // player.
                Some(player) => (relayed_address(player), &mut self.buffer[8..len]),
                None => (from, &mut self.buffer[..len]),
            };
            let result = self.netcode.process_packet(from, packet);
            handle(
                result,
                &self.socket,
                self.relay,
                &mut self.wrapped,
                &mut self.emulator,
                server,
            );
        }
        for id in self.netcode.clients_id() {
            let result = self.netcode.update_client(id);
            handle(
                result,
                &self.socket,
                self.relay,
                &mut self.wrapped,
                &mut self.emulator,
                server,
            );
        }
        for id in server.disconnections_id() {
            let result = self.netcode.disconnect(id);
            handle(
                result,
                &self.socket,
                self.relay,
                &mut self.wrapped,
                &mut self.emulator,
                server,
            );
        }
        Ok(())
    }

    /// Sends what renet has for each of its players (netcode's: Steam's,
    /// WebSockets' and the loopback's go their own ways).
    pub fn send_packets(&mut self, server: &mut RenetServer) {
        for id in self.netcode.clients_id() {
            let Ok(packets) = server.get_packets_to_send(id) else {
                continue;
            };
            for packet in packets {
                match self.netcode.generate_payload_packet(id, &packet) {
                    Ok((to, payload)) => {
                        if send(
                            &self.socket,
                            self.relay,
                            &mut self.wrapped,
                            &mut self.emulator,
                            payload,
                            to,
                        )
                        .is_err()
                        {
                            break;
                        }
                    }
                    Err(err) => {
                        log::warn!("network: can't seal a packet for {id}: {err}");
                        break;
                    }
                }
            }
        }
        self.send_held();
    }

    /// Sends the held datagrams that are due.
    fn send_held(&mut self) {
        let Some(emulator) = &mut self.emulator else {
            return;
        };
        for (to, bytes) in Emulator::take_due(&mut emulator.outgoing, Instant::now()) {
            let _ = self.socket.send_to(&bytes, to);
        }
    }
}

/// Sends `packet` to `to`, through the relay for a relayed player; held
/// by `emulator` when one is emulating.
fn send(
    socket: &UdpSocket,
    relay: Option<SocketAddr>,
    wrapped: &mut Vec<u8>,
    emulator: &mut Option<Emulator>,
    packet: &[u8],
    to: SocketAddr,
) -> io::Result<()> {
    let (bytes, to): (&[u8], SocketAddr) = match (relayed_player(to), relay) {
        (Some(player), Some(relay)) => {
            wrapped.clear();
            wrapped.extend(
                Packet::Data {
                    player,
                    payload: packet,
                }
                .to_bytes(),
            );
            (wrapped, relay)
        }
        (Some(_), None) => return Ok(()),
        (None, _) => (packet, to),
    };
    if let Some(emulator) = emulator {
        if let Some(due) = emulator.due(Instant::now()) {
            emulator.outgoing.push_back((due, to, bytes.to_vec()));
        }
        return Ok(());
    }
    socket.send_to(bytes, to).map(|_| ())
}

fn handle(
    result: ServerResult,
    socket: &UdpSocket,
    relay: Option<SocketAddr>,
    wrapped: &mut Vec<u8>,
    emulator: &mut Option<Emulator>,
    server: &mut RenetServer,
) {
    match result {
        ServerResult::None => {}
        ServerResult::PacketToSend { payload, addr } => {
            let _ = send(socket, relay, wrapped, emulator, payload, addr);
        }
        ServerResult::Payload { client_id, payload } => {
            // A packet renet can't read is the player's problem; renet
            // drops it.
            let _ = server.process_packet_from(payload, client_id);
        }
        ServerResult::ClientConnected {
            client_id,
            addr,
            payload,
            ..
        } => {
            server.add_connection(client_id);
            let _ = send(socket, relay, wrapped, emulator, payload, addr);
        }
        ServerResult::ClientDisconnected {
            client_id,
            addr,
            payload,
        } => {
            server.remove_connection(client_id);
            if let Some(payload) = payload {
                let _ = send(socket, relay, wrapped, emulator, payload, addr);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relayed_players_have_addresses_of_their_own() {
        for player in [1, 2, 65_536, u32::MAX] {
            assert_eq!(relayed_player(relayed_address(player)), Some(player));
        }
        assert_eq!(relayed_player("203.0.113.4:47800".parse().unwrap()), None);
        assert_eq!(relayed_player("[2001:db8::1]:47800".parse().unwrap()), None);
    }

    #[test]
    fn a_rest_ends_when_a_packet_comes_and_leaves_the_socket_non_blocking() {
        use web_time::Instant;
        let mut server = crate::transport::Server::listen(0, 4).unwrap();
        let port = server.port().unwrap();
        let started = Instant::now();
        assert!(!server.wait_for_packet(Duration::from_millis(50)).unwrap());
        assert!(started.elapsed() >= Duration::from_millis(40));
        assert!(!server.wait_for_packet(Duration::ZERO).unwrap());

        let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
        let sending = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            sender.send_to(b"not netcode", ("127.0.0.1", port)).unwrap();
        });
        let started = Instant::now();
        assert!(server.wait_for_packet(Duration::from_secs(5)).unwrap());
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "woke when it came"
        );
        sending.join().unwrap();
        // The frame takes the packet, and finds nothing more without
        // waiting: a socket left blocking would wait out its timeout here.
        let started = Instant::now();
        server.update(Duration::from_millis(1));
        server.update(Duration::from_millis(1));
        assert!(started.elapsed() < Duration::from_secs(1));
    }
}
