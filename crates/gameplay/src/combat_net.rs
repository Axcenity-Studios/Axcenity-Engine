//! Hand combat across the network (hand combat C5, part 1): what the
//! server's fights ask of a joined player's movement reaches the device
//! that moves their character, and a joined player's blows are judged
//! where they saw the one they struck.
//!
//! - **Orders.** Combat moves characters through their controllers: a
//!   request while attacking or blocking (slower, turning less, a lunge
//!   at the target), a stagger or a knockdown with its push, a jolt of the
//!   body camera ([`Order`]). With `Players.CharacterAuthority` "Client"
//!   (the default) a joined player's device moves their character, and
//!   the server's controller for it does nothing, so the server tells
//!   that device each order ([`FIGHTER_ORDER`], reliable and in order;
//!   `system::tell_player`), which gives it to its own controller. A
//!   request the device already has isn't sent again. Under "Server" the
//!   server's controller takes it too, and the device's prediction
//!   matches.
//! - **Lag compensation.** A joined player sees the others where they
//!   were half a round trip and the smoothing delay ago (Phase 81's
//!   rewind, the same one their gun's shots get). Their blows sweep
//!   against the others' bodies moved back to where their root part was
//!   then, and their lunge goes where they saw the target.

use axcenity_character::Controllers;
use axcenity_core::locomotion::{Face, Interrupt, MoveKind, MoveRequest, Warp};
use axcenity_core::{InstanceId, Vector3, World};
use axcenity_script::RemoteValue;

/// What the server tells a player's device to give its controller
/// (`MessageKind::Request` to the client, the controller as its target).
pub const FIGHTER_ORDER: &str = "FighterOrder";

/// What combat asks of a character's movement controller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Order {
    Request(MoveRequest),
    Clear,
    Interrupt(Interrupt),
    /// The body camera snaps along `push`, by `strength` (0 to 1).
    Jolt(Vector3, f32),
}

impl Order {
    /// Gives it to `controller` here, and notes it in `orders` for the
    /// device that moves that character, if another does.
    pub(crate) fn give(
        self,
        controllers: &mut Controllers,
        controller: InstanceId,
        orders: &mut Vec<(InstanceId, Order)>,
    ) {
        self.apply(controllers, controller);
        orders.push((controller, self));
    }

    pub(crate) fn apply(self, controllers: &mut Controllers, controller: InstanceId) {
        match self {
            Order::Request(request) => controllers.set_request(controller, request),
            Order::Clear => controllers.clear_request(controller),
            Order::Interrupt(interrupt) => controllers.interrupt(controller, interrupt),
            Order::Jolt(push, strength) => controllers.jolt(controller, push, strength),
        }
    }

    /// How fast (units a second across) and for how long (seconds) the
    /// server's movement check must let the character go for this: a
    /// lunge's or a knockback's speed, with a fifth more, while it lasts
    /// and [`ROUND_TRIP_SLACK`] after, since the device's updates reach
    /// the server a round trip after the order left.
    pub(crate) fn allowance(&self) -> Option<(f64, f64)> {
        let (speed, seconds) = match *self {
            Order::Request(MoveRequest {
                warp: Some(warp), ..
            }) => (warp.max_distance / warp.seconds.max(0.05), warp.seconds),
            Order::Interrupt(interrupt) => {
                (interrupt.push.x.hypot(interrupt.push.z), interrupt.seconds)
            }
            _ => return None,
        };
        (speed > 0.0).then(|| {
            (
                f64::from(speed) * 1.2,
                f64::from(seconds) + ROUND_TRIP_SLACK,
            )
        })
    }

    pub(crate) fn remote(&self) -> Vec<RemoteValue> {
        let text = |s: &str| RemoteValue::String(s.as_bytes().to_vec());
        let number = |n: f32| RemoteValue::Number(f64::from(n));
        match *self {
            Order::Request(request) => {
                let mut args = vec![
                    text("Request"),
                    number(request.speed_scale),
                    request.turn_limit.map_or(RemoteValue::Nil, number),
                    request
                        .face
                        .map_or(RemoteValue::Nil, |face| RemoteValue::Instance(face.target)),
                    RemoteValue::Bool(request.face.is_some_and(|face| face.while_moving)),
                ];
                if let Some(warp) = request.warp {
                    args.extend([
                        RemoteValue::Vector3(warp.to),
                        number(warp.seconds),
                        number(warp.max_distance),
                        warp.face.map_or(RemoteValue::Nil, RemoteValue::Vector3),
                    ]);
                }
                args
            }
            Order::Clear => vec![text("Clear")],
            Order::Interrupt(interrupt) => vec![
                text(if interrupt.kind == MoveKind::Down {
                    "Down"
                } else {
                    "Stagger"
                }),
                number(interrupt.seconds),
                RemoteValue::Vector3(interrupt.push),
            ],
            Order::Jolt(push, strength) => {
                vec![text("Jolt"), RemoteValue::Vector3(push), number(strength)]
            }
        }
    }

    /// Reads [`Self::remote`] back. Anything else, or a number that isn't
    /// finite, is `None`; values are held to what combat itself asks.
    pub(crate) fn from_remote(args: &[RemoteValue]) -> Option<Order> {
        let number = |i: usize| match args.get(i) {
            Some(RemoteValue::Number(n)) if n.is_finite() => Some(*n as f32),
            Some(RemoteValue::Integer(n)) => Some(*n as f32),
            _ => None,
        };
        let vector = |i: usize| match args.get(i) {
            Some(RemoteValue::Vector3(v)) if [v.x, v.y, v.z].iter().all(|n| n.is_finite()) => {
                Some(*v)
            }
            _ => None,
        };
        let name = match args.first() {
            Some(RemoteValue::String(bytes)) => std::str::from_utf8(bytes).ok()?,
            _ => return None,
        };
        Some(match name {
            "Request" => {
                let warp = match vector(5) {
                    Some(to) => Some(Warp {
                        to,
                        seconds: number(6)?.clamp(0.0, 2.0),
                        max_distance: number(7)?.clamp(0.0, MOST_LUNGE),
                        face: vector(8),
                    }),
                    None => None,
                };
                Order::Request(MoveRequest {
                    speed_scale: number(1)?.clamp(0.0, 2.0),
                    turn_limit: number(2).map(|limit| limit.max(0.0)),
                    warp,
                    face: match args.get(3) {
                        Some(RemoteValue::Instance(target)) => Some(Face {
                            target: *target,
                            while_moving: matches!(args.get(4), Some(RemoteValue::Bool(true))),
                        }),
                        _ => None,
                    },
                })
            }
            "Clear" => Order::Clear,
            "Stagger" | "Down" => Order::Interrupt(Interrupt {
                kind: if name == "Down" {
                    MoveKind::Down
                } else {
                    MoveKind::Stagger
                },
                seconds: number(1)?.clamp(0.0, 5.0),
                push: held(vector(2)?, MOST_PUSH),
            }),
            "Jolt" => Order::Jolt(vector(1)?, number(2)?.clamp(0.0, 1.0)),
            _ => return None,
        })
    }
}

/// The farthest a lunge goes and the hardest a blow pushes, in units and
/// units a second: more than any built-in attack, so a server's orders
/// are never cut, but a bound on what a device takes.
const MOST_LUNGE: f32 = 20.0;
/// Seconds an [`Order::allowance`] lasts beyond its move (the longest
/// rewind, `script`'s `MAX_REWIND`).
const ROUND_TRIP_SLACK: f64 = 1.0;
const MOST_PUSH: f32 = 60.0;

fn held(v: Vector3, most: f32) -> Vector3 {
    let length = (v.x * v.x + v.y * v.y + v.z * v.z).sqrt();
    if length <= most {
        v
    } else {
        let scale = most / length;
        Vector3::new(v.x * scale, v.y * scale, v.z * scale)
    }
}

/// The last request each controller's device was told, so a request it
/// already has isn't sent again every frame.
#[derive(Default)]
pub(crate) struct Told {
    requests: std::collections::HashMap<InstanceId, Order>,
}

impl Told {
    /// Whether `order` for `controller` is news to its device (and notes
    /// it as told).
    pub(crate) fn is_news(&mut self, controller: InstanceId, order: Order) -> bool {
        match order {
            Order::Request(_) | Order::Clear => {
                if self.requests.get(&controller) == Some(&order) {
                    return false;
                }
                self.requests.insert(controller, order);
                true
            }
            Order::Interrupt(_) | Order::Jolt(..) => true,
        }
    }

    /// Forgets controllers that went away.
    pub(crate) fn keep(&mut self, world: &World) {
        self.requests
            .retain(|&controller, _| world.contains(controller));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_order_goes_over_the_wire_and_comes_back_the_same() {
        let orders = [
            Order::Request(MoveRequest {
                speed_scale: 0.5,
                turn_limit: Some(240.0),
                warp: Some(Warp {
                    to: Vector3::new(1.0, 2.0, 3.0),
                    seconds: 0.2,
                    max_distance: 2.5,
                    face: Some(Vector3::new(4.0, 5.0, 6.0)),
                }),
                face: Some(Face {
                    target: InstanceId::from_bits(9),
                    while_moving: true,
                }),
            }),
            Order::Request(MoveRequest {
                speed_scale: 0.3,
                turn_limit: None,
                warp: None,
                face: None,
            }),
            Order::Clear,
            Order::Interrupt(Interrupt {
                kind: MoveKind::Down,
                seconds: 1.4,
                push: Vector3::new(10.0, 6.0, 0.0),
            }),
            Order::Interrupt(Interrupt {
                kind: MoveKind::Stagger,
                seconds: 0.5,
                push: Vector3::new(0.0, 0.0, -5.0),
            }),
            Order::Jolt(Vector3::new(0.0, 0.0, 1.0), 0.55),
        ];
        for order in orders {
            assert_eq!(Order::from_remote(&order.remote()), Some(order));
        }
    }

    #[test]
    fn a_forged_order_is_held_to_what_combat_asks_or_refused() {
        let text = |s: &str| RemoteValue::String(s.as_bytes().to_vec());
        let Some(Order::Interrupt(interrupt)) = Order::from_remote(&[
            text("Down"),
            RemoteValue::Number(1e9),
            RemoteValue::Vector3(Vector3::new(1e6, 0.0, 0.0)),
        ]) else {
            panic!("a knockdown");
        };
        assert_eq!(interrupt.seconds, 5.0);
        assert!((interrupt.push.x - MOST_PUSH).abs() < 1e-3);
        assert_eq!(
            Order::from_remote(&[text("Jolt"), RemoteValue::Number(f64::NAN)]),
            None
        );
        assert_eq!(Order::from_remote(&[text("Fly")]), None);
        assert_eq!(Order::from_remote(&[]), None);
    }

    #[test]
    fn a_request_the_device_has_is_told_once_and_a_blow_every_time() {
        let mut told = Told::default();
        let id = InstanceId::from_bits(7);
        let slow = Order::Request(MoveRequest {
            speed_scale: 0.3,
            turn_limit: None,
            warp: None,
            face: None,
        });
        assert!(told.is_news(id, slow));
        assert!(!told.is_news(id, slow));
        assert!(told.is_news(id, Order::Clear));
        assert!(!told.is_news(id, Order::Clear));
        let jolt = Order::Jolt(Vector3::new(0.0, 0.0, 1.0), 0.3);
        assert!(told.is_news(id, jolt));
        assert!(told.is_news(id, jolt));
    }
}
