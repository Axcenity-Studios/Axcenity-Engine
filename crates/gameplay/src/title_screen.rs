//! Title screens (the game jobs walk, 2026-12-30: a title with a Start
//! button needed a script, and nothing kept the player safe before it).
//!
//! A `TitleScreen` inside a Screen makes it the game's title screen. Each
//! **device** shows it to its own player as the game starts, writing the
//! Screen's Label named `Title`, Label named `Subtitle` and Button named
//! `Start` from the TitleScreen's `Title`, `Subtitle` and `ButtonText`
//! (`step`). Start is pressed by a click or a tap on the button (its
//! `Activated`, which the system connects to), or by the UI's confirm
//! action (Enter, a controller's A) or a controller's Start
//! (`step_input`). Then the Screen hides on that device and the device
//! tells the server, which fires `Started(player)`.
//!
//! With `HoldPlayer`, the device holds its player still while it shows
//! (`holds_input`, as a dialogue does), and the **server** keeps that
//! player's character from harm until they've pressed Start: it turns
//! their Health's `Invulnerable` on, and back off afterwards (only when it
//! was the one that turned it on). So a Damage Zone or an enemy can't hurt
//! a player who is still reading the title.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use axcenity_core::input::UI_CONFIRM;
use axcenity_core::{ClassName, InstanceId, KeyCode, Value, World};
use axcenity_script::system::{self, GameSystem};
use axcenity_script::{LuaInstance, PromptInput, ScriptRuntime, Side, lent_world_mut as world_mut};
use mlua::{Function, Lua};

/// What a device asks the server when its player presses Start.
pub const START_REQUEST: &str = "TitleScreenStarted";

/// Shows title screens on each device and keeps players safe on the
/// server until they press Start: see the module documentation. One per
/// runtime; [`crate::install`] adds it.
#[derive(Default)]
pub struct TitleScreenSystem {
    state: Rc<RefCell<State>>,
}

#[derive(Default)]
struct State {
    /// This device: the title screens its player has pressed Start on (or
    /// a script hid).
    started_here: HashSet<InstanceId>,
    /// This device: Start pressed on these since the server was last told.
    to_tell: Vec<InstanceId>,
    /// This device: the Start buttons whose `Activated` it listens to.
    connected: HashSet<InstanceId>,
    /// This device: Start buttons clicked or tapped since the last step.
    clicked: Rc<RefCell<Vec<InstanceId>>>,
    /// This device: whether a title screen that holds the player shows.
    holding: bool,
    /// This device: whether the confirm action was down last frame.
    confirm_down: bool,
    /// The server: the players who have pressed Start.
    started: HashSet<InstanceId>,
    /// The server: (player, title screen) Start presses to serve.
    requests: Vec<(InstanceId, InstanceId)>,
    /// The server: `Started` events to fire, (title screen, player).
    events: Vec<(InstanceId, InstanceId)>,
    /// The server: the Healths it turned Invulnerable on.
    shielded: HashSet<InstanceId>,
}

fn text<'a>(world: &'a World, id: InstanceId, name: &str) -> &'a str {
    world
        .get(id)
        .and_then(|i| i.property(name))
        .and_then(Value::as_str)
        .unwrap_or("")
}

fn flag(world: &World, id: InstanceId, name: &str) -> bool {
    world.get(id).and_then(|i| i.property(name)) == Some(&Value::Bool(true))
}

/// Every TitleScreen in the World.
pub fn title_screens(world: &World) -> Vec<InstanceId> {
    world.all_below(world.root(), |class| class == ClassName::TitleScreen)
}

/// The Screen a TitleScreen is in, if it's in one.
pub fn screen_of(world: &World, title: InstanceId) -> Option<InstanceId> {
    let parent = world.get(title)?.parent()?;
    (world.get(parent)?.class() == ClassName::ScreenGui).then_some(parent)
}

/// The element named `name` of class `class` in the TitleScreen's Screen.
fn element(world: &World, title: InstanceId, name: &str, class: ClassName) -> Option<InstanceId> {
    let screen = screen_of(world, title)?;
    world.descendants(screen).into_iter().find(|&id| {
        world
            .get(id)
            .is_some_and(|i| i.class() == class && i.name() == name)
    })
}

/// The Start button of a TitleScreen: the Button named `Start` in its
/// Screen.
pub fn start_button(world: &World, title: InstanceId) -> Option<InstanceId> {
    element(world, title, "Start", ClassName::TextButton)
}

fn set(world: &mut World, id: InstanceId, name: &str, value: Value) {
    if world.get(id).and_then(|i| i.property(name)) != Some(&value) {
        let _ = world.set_property(id, name, value);
    }
}

/// Writes a TitleScreen's Screen as `showing` says, its texts from its
/// settings.
fn show(world: &mut World, title: InstanceId, showing: bool) {
    set(world, title, "IsShowing", Value::Bool(showing));
    if let Some(screen) = screen_of(world, title) {
        set(world, screen, "Enabled", Value::Bool(showing));
    }
    let heading = text(world, title, "Title").to_owned();
    let subtitle = text(world, title, "Subtitle").to_owned();
    let button = text(world, title, "ButtonText").to_owned();
    if let Some(label) = element(world, title, "Title", ClassName::TextLabel) {
        set(world, label, "Text", Value::String(heading));
    }
    if let Some(label) = element(world, title, "Subtitle", ClassName::TextLabel) {
        set(world, label, "Visible", Value::Bool(!subtitle.is_empty()));
        set(world, label, "Text", Value::String(subtitle));
    }
    if let Some(start) = start_button(world, title) {
        set(world, start, "Text", Value::String(button));
    }
}

/// The players in the game.
fn players(world: &World) -> Vec<InstanceId> {
    world
        .get(world.players())
        .map_or_else(Vec::new, |p| p.children().to_vec())
        .into_iter()
        .filter(|&p| world.get(p).is_some_and(|p| p.class() == ClassName::Player))
        .collect()
}

/// The Health in `player`'s character, if they have one.
fn health_of(world: &World, player: InstanceId) -> Option<InstanceId> {
    let character = world.get(player)?.property("Character")?.as_instance()?;
    world
        .get(character)?
        .children()
        .iter()
        .copied()
        .find(|&child| {
            world
                .get(child)
                .is_some_and(|c| c.class() == ClassName::Health)
        })
}

impl State {
    /// This device's player pressed Start on `title` (or a script hid it).
    fn start(&mut self, title: InstanceId) {
        if self.started_here.insert(title) {
            self.to_tell.push(title);
        }
    }

    /// The server: serves Start presses and keeps the players who haven't
    /// pressed Start from harm.
    fn step_server(&mut self, world: &mut World) {
        for (player, title) in std::mem::take(&mut self.requests) {
            if world.contains(player) && self.started.insert(player) {
                self.events.push((title, player));
            }
        }
        let holds = title_screens(world)
            .into_iter()
            .any(|title| flag(world, title, "HoldPlayer"));
        for player in players(world) {
            let Some(health) = health_of(world, player) else {
                continue;
            };
            let waiting = holds && !self.started.contains(&player);
            if waiting && !flag(world, health, "Invulnerable") {
                let _ = world.set_property(health, "Invulnerable", Value::Bool(true));
                self.shielded.insert(health);
            } else if !waiting && self.shielded.remove(&health) {
                let _ = world.set_property(health, "Invulnerable", Value::Bool(false));
            }
        }
    }
}

impl GameSystem for TitleScreenSystem {
    fn methods(&self, lua: &Lua) -> mlua::Result<Vec<(ClassName, &'static str, Function)>> {
        let on_device = |lua: &Lua, call: &str| -> mlua::Result<()> {
            if system::side(lua) == Side::Server {
                return Err(mlua::Error::runtime(format!(
                    "TitleScreen:{call} can only be called from a LocalScript: each player's \
                     device shows its own title screen"
                )));
            }
            Ok(())
        };
        let state = self.state.clone();
        let show = lua.create_function(move |lua, this: LuaInstance| {
            on_device(lua, "Show")?;
            state.borrow_mut().started_here.remove(&this.0);
            Ok(())
        })?;
        let state = self.state.clone();
        let hide = lua.create_function(move |lua, this: LuaInstance| {
            on_device(lua, "Hide")?;
            state.borrow_mut().start(this.0);
            Ok(())
        })?;
        Ok(vec![
            (ClassName::TitleScreen, "Show", show),
            (ClassName::TitleScreen, "Hide", hide),
        ])
    }

    fn read_only(&self, class: ClassName, key: &str) -> Option<String> {
        axcenity_core::schema::SCRIPT_READ_ONLY
            .iter()
            .find(|(c, k, _)| *c == class && *k == key)
            .filter(|_| class == ClassName::TitleScreen)
            .map(|(_, _, why)| (*why).to_owned())
    }

    /// On each device, shows its player's title screens and hears their
    /// Start buttons; on the server, serves Start and keeps waiting
    /// players from harm.
    fn step(&self, lua: &Lua) {
        if system::side(lua) == Side::Server {
            if let Ok(mut world) = world_mut(lua) {
                self.state.borrow_mut().step_server(&mut world);
            }
            return;
        }
        let player = system::local_player(lua);
        let mut to_connect = Vec::new();
        let to_tell = {
            let Ok(mut world) = world_mut(lua) else {
                return;
            };
            let mut state = self.state.borrow_mut();
            let clicked = std::mem::take(&mut *state.clicked.borrow_mut());
            let titles = title_screens(&world);
            let mut holding = false;
            for &title in &titles {
                let button = start_button(&world, title);
                if button.is_some_and(|b| clicked.contains(&b)) {
                    state.start(title);
                }
                let showing = !state.started_here.contains(&title);
                show(&mut world, title, showing);
                holding |= showing && flag(&world, title, "HoldPlayer");
                if let Some(button) = button
                    && state.connected.insert(button)
                {
                    to_connect.push(button);
                }
            }
            state.holding = holding;
            std::mem::take(&mut state.to_tell)
        };
        for button in to_connect {
            let clicked = self.state.borrow().clicked.clone();
            let heard = lua.create_function(move |_, ()| {
                clicked.borrow_mut().push(button);
                Ok(())
            });
            let connected = heard.and_then(|heard| {
                let signal = system::get_property(lua, button, "Activated")?;
                // `signal:Connect(heard)`, as a script would.
                let connect: Function = lua
                    .load("local signal, heard = ...; return signal:Connect(heard)")
                    .into_function()?;
                connect.call::<mlua::Value>((signal, heard))
            });
            if let Err(err) = connected {
                system::report_error(lua, &err);
            }
        }
        let Some(player) = player else {
            return;
        };
        for title in to_tell {
            if system::is_following(lua) {
                system::send_request(lua, START_REQUEST, title, player, Vec::new());
            } else {
                self.state.borrow_mut().requests.push((player, title));
            }
        }
    }

    fn holds_input(&self) -> bool {
        self.state.borrow().holding
    }

    /// Plays the game again from the title screen: every player sees it
    /// again and is kept safe until they press Start (Play again). The
    /// server forgets who started, and each device that they did.
    fn start_over(&self, _runtime: &ScriptRuntime, _world: &mut World) {
        let mut state = self.state.borrow_mut();
        state.started_here.clear();
        state.to_tell.clear();
        state.started.clear();
        state.requests.clear();
    }

    /// Enter or a controller's A (the UI's confirm action), or a
    /// controller's Start, presses Start on every title screen showing.
    fn step_input(&self, _runtime: &mut ScriptRuntime, world: &mut World, input: &PromptInput) {
        let down = input.map.is_pressed(UI_CONFIRM, &input.game)
            || input.game.is_key_down(KeyCode::ButtonStart);
        let mut state = self.state.borrow_mut();
        let pressed = down && !state.confirm_down;
        state.confirm_down = down;
        if !pressed || !state.holding {
            return;
        }
        for title in title_screens(world) {
            if !state.started_here.contains(&title) {
                state.start(title);
            }
        }
    }

    fn requested(
        &self,
        name: &str,
        target: InstanceId,
        player: InstanceId,
        _args: &[axcenity_script::RemoteValue],
    ) {
        if name == START_REQUEST {
            self.state.borrow_mut().requests.push((player, target));
        }
    }

    /// Fires `Started(player)` on the server.
    fn fire_events(&self, runtime: &mut ScriptRuntime, world: &mut World) -> bool {
        if runtime.is_client_only() {
            return false;
        }
        let events = std::mem::take(&mut self.state.borrow_mut().events);
        if events.is_empty() {
            return false;
        }
        runtime.run_on(Side::Server, world, |lua| {
            for &(title, player) in &events {
                system::fire_instance_event(lua, title, "Started", LuaInstance(player));
            }
        });
        runtime.fire_change_rounds(world);
        true
    }
}
