//! A fake Steam for tests: accounts on one [`FakeSteamNetwork`] in this
//! process, each a [`Backend`].

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;

use crate::{Backend, Connection, ConnectionChange, ConnectionState, ListenSocket, SteamId};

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
}
