//! A fake Steam for tests: accounts on one [`FakeSteamNetwork`] in this
//! process, each a [`Backend`].

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;

use crate::{
    Backend, Connection, ConnectionChange, ConnectionState, ListenSocket, LobbyEvent, SteamId,
};

/// The first fake account's SteamID64: an individual account in the
/// public universe, as real ones are.
const FIRST_ACCOUNT: u64 = 76_561_197_960_265_728 + 1_000;

#[derive(Default)]
struct Account {
    name: String,
    rich_presence: BTreeMap<String, String>,
    launch_command_line: String,
}

struct FakeConnection {
    owner: SteamId,
    peer: SteamId,
    /// The other end's handle.
    other: Connection,
    incoming: bool,
    state: ConnectionState,
    inbox: VecDeque<Vec<u8>>,
}

/// The first fake lobby's SteamID64: a chat-room ID, as real lobbies have.
const FIRST_LOBBY: u64 = 109_775_240_917_319_680 + 1;

struct FakeLobby {
    /// Members in the order they entered; the first is the owner.
    members: Vec<SteamId>,
    data: BTreeMap<String, String>,
    max_members: u32,
}

#[derive(Default)]
struct Hub {
    app_id: u32,
    accounts: BTreeMap<SteamId, Account>,
    listening: BTreeMap<SteamId, ListenSocket>,
    connections: BTreeMap<Connection, FakeConnection>,
    /// Each account's connection changes, until taken.
    changes: BTreeMap<SteamId, Vec<ConnectionChange>>,
    last_handle: u32,
    /// Packets sent, for tests.
    sent: u64,
    lobbies: BTreeMap<SteamId, FakeLobby>,
    lobbies_made: u64,
    /// Each account's lobby events, until taken.
    lobby_events: BTreeMap<SteamId, Vec<LobbyEvent>>,
    /// The lobbies each account opened the invite dialog for.
    invites_opened: BTreeMap<SteamId, Vec<SteamId>>,
}

impl Hub {
    fn handle(&mut self) -> u32 {
        self.last_handle += 1;
        self.last_handle
    }

    fn tell(&mut self, connection: Connection) {
        let Some(link) = self.connections.get(&connection) else {
            return;
        };
        let change = ConnectionChange {
            connection,
            peer: link.peer,
            incoming: link.incoming,
            state: link.state.clone(),
        };
        self.changes.entry(link.owner).or_default().push(change);
    }

    fn lobby_event(&mut self, account: SteamId, event: LobbyEvent) {
        self.lobby_events.entry(account).or_default().push(event);
    }

    fn set_state(&mut self, connection: Connection, state: ConnectionState) {
        if let Some(link) = self.connections.get_mut(&connection) {
            link.state = state;
        }
        self.tell(connection);
    }
}

/// Fake Steam: every account on it is in this process.
#[derive(Clone, Default)]
pub struct FakeSteamNetwork {
    hub: Rc<RefCell<Hub>>,
}

impl FakeSteamNetwork {
    /// Fake Steam running the game `app_id`.
    pub fn new(app_id: u32) -> FakeSteamNetwork {
        let network = FakeSteamNetwork::default();
        network.hub.borrow_mut().app_id = app_id;
        network
    }

    /// Signs in a new account called `name`.
    pub fn sign_in(&self, name: &str) -> FakeSteam {
        let mut hub = self.hub.borrow_mut();
        let id = SteamId(FIRST_ACCOUNT + hub.accounts.len() as u64);
        hub.accounts.insert(
            id,
            Account {
                name: name.to_owned(),
                ..Account::default()
            },
        );
        FakeSteam {
            hub: self.hub.clone(),
            id,
        }
    }

    /// What `account` shows friends under `key`.
    pub fn rich_presence(&self, account: SteamId, key: &str) -> Option<String> {
        self.hub
            .borrow()
            .accounts
            .get(&account)?
            .rich_presence
            .get(key)
            .cloned()
    }

    /// Packets sent over fake Steam so far.
    pub fn packets_sent(&self) -> u64 {
        self.hub.borrow().sent
    }

    /// `account`'s connections end as if its computer lost the network:
    /// the other ends are told `reason`.
    pub fn cut(&self, account: SteamId, reason: &str) {
        let mut hub = self.hub.borrow_mut();
        let ends: Vec<(Connection, Connection)> = hub
            .connections
            .iter()
            .filter(|(_, link)| link.owner == account)
            .map(|(&connection, link)| (connection, link.other))
            .collect();
        for (mine, other) in ends {
            hub.set_state(mine, ConnectionState::Closed(reason.to_owned()));
            hub.connections.remove(&mine);
            hub.set_state(other, ConnectionState::Closed(reason.to_owned()));
        }
    }

    /// `account`'s player accepts an invite to `lobby`, or chooses Join
    /// Game on a friend in it, while their game runs.
    pub fn request_join(&self, account: SteamId, lobby: SteamId) {
        self.hub
            .borrow_mut()
            .lobby_event(account, LobbyEvent::JoinRequested { lobby });
    }

    /// The lobbies `account` opened Steam's invite dialog for.
    pub fn invites_opened(&self, account: SteamId) -> Vec<SteamId> {
        self.hub
            .borrow()
            .invites_opened
            .get(&account)
            .cloned()
            .unwrap_or_default()
    }

    /// `lobby`'s `key`, as anyone in it sees it.
    pub fn lobby_data(&self, lobby: SteamId, key: &str) -> Option<String> {
        self.hub
            .borrow()
            .lobbies
            .get(&lobby)?
            .data
            .get(key)
            .cloned()
    }

    /// Who is in `lobby`; empty once it's gone.
    pub fn lobby_members(&self, lobby: SteamId) -> Vec<SteamId> {
        self.hub
            .borrow()
            .lobbies
            .get(&lobby)
            .map(|lobby| lobby.members.clone())
            .unwrap_or_default()
    }

    /// Sets `lobby`'s `key` as its owner would, for a test's lobby that
    /// isn't an Axcenity game's.
    pub fn set_lobby_data(&self, lobby: SteamId, key: &str, value: &str) {
        if let Some(lobby) = self.hub.borrow_mut().lobbies.get_mut(&lobby) {
            lobby.data.insert(key.to_owned(), value.to_owned());
        }
    }

    /// Starts `account`'s game as Steam would with `line` (an invite's
    /// `+connect_lobby <id>`).
    pub fn set_launch_command_line(&self, account: SteamId, line: &str) {
        if let Some(account) = self.hub.borrow_mut().accounts.get_mut(&account) {
            account.launch_command_line = line.to_owned();
        }
    }
}

/// One account signed in to fake Steam.
pub struct FakeSteam {
    hub: Rc<RefCell<Hub>>,
    id: SteamId,
}

impl FakeSteam {
    fn with<T>(&self, read: impl FnOnce(&mut Account) -> T) -> T {
        let mut hub = self.hub.borrow_mut();
        read(hub.accounts.get_mut(&self.id).expect("a signed-in account"))
    }
}

impl Backend for FakeSteam {
    fn user(&self) -> SteamId {
        self.id
    }

    fn name(&self) -> String {
        self.with(|account| account.name.clone())
    }

    fn app_id(&self) -> u32 {
        self.hub.borrow().app_id
    }

    fn run_frame(&self) {}

    fn set_rich_presence(&self, key: &str, value: &str) {
        self.with(|account| {
            account
                .rich_presence
                .insert(key.to_owned(), value.to_owned())
        });
    }

    fn clear_rich_presence(&self) {
        self.with(|account| account.rich_presence.clear());
    }

    fn launch_command_line(&self) -> String {
        self.with(|account| account.launch_command_line.clone())
    }

    fn listen(&self) -> Result<ListenSocket, String> {
        let mut hub = self.hub.borrow_mut();
        let socket = hub.handle();
        hub.listening.insert(self.id, socket);
        Ok(socket)
    }

    fn stop_listening(&self, socket: ListenSocket) {
        let mut hub = self.hub.borrow_mut();
        if hub.listening.get(&self.id) == Some(&socket) {
            hub.listening.remove(&self.id);
        }
    }

    fn connect(&self, host: SteamId) -> Result<Connection, String> {
        let mut hub = self.hub.borrow_mut();
        let mine = hub.handle();
        let theirs = hub.handle();
        let listening = hub.listening.contains_key(&host);
        hub.connections.insert(
            mine,
            FakeConnection {
                owner: self.id,
                peer: host,
                other: theirs,
                incoming: false,
                state: ConnectionState::Connecting,
                inbox: VecDeque::new(),
            },
        );
        hub.tell(mine);
        if listening {
            hub.connections.insert(
                theirs,
                FakeConnection {
                    owner: host,
                    peer: self.id,
                    other: mine,
                    incoming: true,
                    state: ConnectionState::Connecting,
                    inbox: VecDeque::new(),
                },
            );
            hub.tell(theirs);
        } else {
            // As Steam does after it gives up finding the host.
            hub.set_state(
                mine,
                ConnectionState::Closed("Nobody is hosting on that Steam account.".to_owned()),
            );
        }
        Ok(mine)
    }

    fn accept(&self, connection: Connection) -> bool {
        let mut hub = self.hub.borrow_mut();
        let Some(link) = hub.connections.get(&connection) else {
            return false;
        };
        if link.owner != self.id || !link.incoming || link.state != ConnectionState::Connecting {
            return false;
        }
        let other = link.other;
        hub.set_state(connection, ConnectionState::Connected);
        hub.set_state(other, ConnectionState::Connected);
        true
    }

    fn close(&self, connection: Connection, reason: &str) {
        let mut hub = self.hub.borrow_mut();
        let Some(link) = hub.connections.remove(&connection) else {
            return;
        };
        let other_open = hub
            .connections
            .get(&link.other)
            .is_some_and(|other| !matches!(other.state, ConnectionState::Closed(_)));
        if other_open {
            hub.set_state(link.other, ConnectionState::Closed(reason.to_owned()));
        }
    }

    fn send(&self, connection: Connection, packet: &[u8]) -> bool {
        let mut hub = self.hub.borrow_mut();
        let Some(link) = hub.connections.get(&connection) else {
            return false;
        };
        if link.state != ConnectionState::Connected {
            return false;
        }
        let other = link.other;
        let Some(other) = hub.connections.get_mut(&other) else {
            return false;
        };
        other.inbox.push_back(packet.to_vec());
        hub.sent += 1;
        true
    }

    fn receive(&self, connection: Connection) -> Vec<Vec<u8>> {
        let mut hub = self.hub.borrow_mut();
        hub.connections
            .get_mut(&connection)
            .map(|link| link.inbox.drain(..).collect())
            .unwrap_or_default()
    }

    fn take_connection_changes(&self) -> Vec<ConnectionChange> {
        self.hub
            .borrow_mut()
            .changes
            .remove(&self.id)
            .unwrap_or_default()
    }
    fn create_lobby(&self, max_members: u32) {
        let mut hub = self.hub.borrow_mut();
        hub.lobbies_made += 1;
        let lobby = SteamId(FIRST_LOBBY + hub.lobbies_made);
        hub.lobbies.insert(
            lobby,
            FakeLobby {
                members: vec![self.id],
                data: BTreeMap::new(),
                max_members: max_members.max(1),
            },
        );
        hub.lobby_event(self.id, LobbyEvent::Created(Ok(lobby)));
        hub.lobby_event(
            self.id,
            LobbyEvent::Entered {
                lobby,
                result: Ok(()),
            },
        );
    }

    fn join_lobby(&self, lobby: SteamId) {
        let mut hub = self.hub.borrow_mut();
        let result = match hub.lobbies.get_mut(&lobby) {
            None => Err("That Steam lobby is gone: its game has ended.".to_owned()),
            Some(found) if found.members.contains(&self.id) => Ok(()),
            Some(found) if found.members.len() >= found.max_members as usize => {
                Err("That Steam lobby is full.".to_owned())
            }
            Some(found) => {
                found.members.push(self.id);
                Ok(())
            }
        };
        hub.lobby_event(self.id, LobbyEvent::Entered { lobby, result });
    }

    fn leave_lobby(&self, lobby: SteamId) {
        let mut hub = self.hub.borrow_mut();
        let Some(found) = hub.lobbies.get_mut(&lobby) else {
            return;
        };
        found.members.retain(|&member| member != self.id);
        // Steam hands an owner's lobby to the next member, and ends it
        // when the last one leaves.
        if found.members.is_empty() {
            hub.lobbies.remove(&lobby);
        }
    }

    fn set_lobby_data(&self, lobby: SteamId, key: &str, value: &str) -> bool {
        let mut hub = self.hub.borrow_mut();
        match hub.lobbies.get_mut(&lobby) {
            Some(found) if found.members.first() == Some(&self.id) => {
                found.data.insert(key.to_owned(), value.to_owned());
                true
            }
            _ => false,
        }
    }

    fn lobby_data(&self, lobby: SteamId, key: &str) -> String {
        let hub = self.hub.borrow();
        hub.lobbies
            .get(&lobby)
            .filter(|found| found.members.contains(&self.id))
            .and_then(|found| found.data.get(key).cloned())
            .unwrap_or_default()
    }

    fn lobby_owner(&self, lobby: SteamId) -> SteamId {
        let hub = self.hub.borrow();
        hub.lobbies
            .get(&lobby)
            .and_then(|found| found.members.first().copied())
            .unwrap_or(SteamId(0))
    }

    fn invite_friends(&self, lobby: SteamId) {
        self.hub
            .borrow_mut()
            .invites_opened
            .entry(self.id)
            .or_default()
            .push(lobby);
    }

    fn take_lobby_events(&self) -> Vec<LobbyEvent> {
        self.hub
            .borrow_mut()
            .lobby_events
            .remove(&self.id)
            .unwrap_or_default()
    }
}
