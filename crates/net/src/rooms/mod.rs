//! A multi-room host (Pelican-ready dedicated server, PR B): one process,
//! one UDP socket and token port, and many rooms, each its own world,
//! scripts and `Network` on a thread of its own.
//!
//! The [`Router`] owns the one real [`Server`](crate::Server): netcode
//! decrypts and checks every packet there, and renet keeps each
//! connection's sequence numbers, acknowledgements and resends there, once
//! for the connection's whole life. It reads only the first message of a
//! connection (its `Hello`, to pick a room with the [`RoomManager`]) and
//! the first bytes of the rest (to catch `TransferRoom`); everything else
//! goes to the connection's room as it came, over a [`RoomPort`], and the
//! room's messages come back the same way. A room hosts with
//! [`Server::routed`](crate::Server::routed), so the handshake, Shield,
//! replication and prediction run in it as on any host.
//!
//! A move between rooms (`TransferRoom`) takes the player out of their
//! room (it sees them leave), tells their device `Transferred`, and sends
//! the device's next `Hello` to the new room: same connection, same
//! encryption, no new token.

pub mod link;
pub mod manager;
mod router;

#[cfg(test)]
mod manager_tests;
#[cfg(test)]
mod rooms_tests;

pub use link::{ConnectionInfo, FromRoom, RoomPort, ToRoom};
pub use manager::{
    PlaceError, Placement, RoomId, RoomInfo, RoomKind, RoomManager, RoomRequest, RoomRules,
    ServerMode, fresh_room_id,
};
pub use router::{NewRoom, Router, RouterEvent, RouterSettings};
