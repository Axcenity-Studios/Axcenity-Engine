//! Roblox parity RP-04 on the host: what a game's server Scripts ask of
//! `TravelService`. A move between rooms goes to the multi-room server's
//! router (`rooms`), which moves the connection as a device's own
//! `TransferRoom` would, carrying the data in the process; a send to
//! another server is the console's `redirect`. A move that can't be made
//! fires `MoveFailed` and leaves the player where they are.

use axcenity_core::{InstanceId, World};
use axcenity_script::{ScriptRuntime, TravelRequest};

use super::{Network, Session};
use crate::rooms::RoomRequest;

/// Why a move between rooms fails on a server without them.
pub const NO_ROOMS: &str = "This server has no rooms: start it with rooms (--server-mode instanced, lobby or persistent) to move players between them.";

impl Network {
    /// Does what Scripts asked of `TravelService` since the last frame, in
    /// the order asked, and tells them of moves the router refused.
    pub(super) fn follow_travel_requests(
        &mut self,
        world: &mut World,
        scripts: &mut ScriptRuntime,
    ) {
        let mut failed: Vec<(InstanceId, String)> = Vec::new();
        for request in scripts.take_travel_requests() {
            match request {
                TravelRequest::Room { player, to, data } => {
                    let Some(peer) = self.peer_of(player) else {
                        failed.push((player, "They aren't connected to this server.".to_owned()));
                        continue;
                    };
                    let Session::Hosting(host) = &mut self.session else {
                        failed.push((player, NO_ROOMS.to_owned()));
                        continue;
                    };
                    if !host.server().is_routed() {
                        failed.push((player, NO_ROOMS.to_owned()));
                    } else if !host.move_to_room(peer, RoomRequest::from_text(&to), data) {
                        failed.push((player, "They aren't connected to this server.".to_owned()));
                    }
                }
                TravelRequest::Server { player, link } => {
                    if let Err(why) = self
                        .join_target(&link, None)
                        .and_then(|to| check_address(&to.address))
                    {
                        failed.push((player, why));
                    } else if self.redirect(player, &link) {
                        self.log.push(format!("A Script sent a player to {link}."));
                    } else {
                        failed.push((player, "They aren't connected to this server.".to_owned()));
                    }
                }
            }
        }
        if let Session::Hosting(host) = &mut self.session {
            for (peer, reason) in host.take_refused_moves() {
                if let Some(&player) = self.players.get(&peer) {
                    failed.push((player, reason));
                }
            }
        }
        for (player, reason) in failed {
            self.log.push(format!(
                "warning: A Script's move of a player failed: {reason}"
            ));
            scripts.fire_move_failed(world, player, &reason);
        }
    }

    /// The peer id of `player`'s connection.
    fn peer_of(&self, player: InstanceId) -> Option<u32> {
        self.players
            .iter()
            .find(|(_, id)| **id == player)
            .map(|(peer, _)| *peer)
    }
}

/// Whether a join target's address is one a device can join: `host:port`
/// with a port, or a Steam host. `join_target` takes any text as a host
/// name, which a device would only find out about when it can't connect.
fn check_address(address: &str) -> Result<(), String> {
    if address.starts_with("steam:") {
        return Ok(());
    }
    let port = address
        .rsplit_once(':')
        .and_then(|(host, port)| (!host.is_empty()).then_some(port))
        .and_then(|port| port.parse::<u16>().ok());
    if port.is_none() || address.chars().any(char::is_whitespace) {
        return Err(format!(
            "\"{address}\" isn't a server's address: give its join link \
             (axcenity://join/host:port#fingerprint) or host:port."
        ));
    }
    Ok(())
}
