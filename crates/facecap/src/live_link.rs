//! Faces from an iPhone's depth camera, through Epic's free Live Link Face
//! app, which sends what Apple's ARKit measures over the local network
//! (face capture C4). Each packet is one frame: ARKit's 52 face weights,
//! the head's turn and each eye's turn. No picture is sent.
//!
//! A packet (version 6, all numbers big-endian): the version (1 byte); the
//! phone's id and the subject's name (each a 4-byte length, then that many
//! bytes of text); the frame number, sub-frame, and frame rate as a
//! numerator and denominator (4 bytes each); the count of values (1 byte,
//! 61); then 61 4-byte floats: the 52 weights in [`SHAPES`] order, the
//! head's yaw, pitch and roll, and each eye's (left, then right). This is
//! how Unreal Engine's own receiver reads it (`AppleARKitLiveLinkSource`).
//!
//! [`solve`] turns a frame into the same [`Solved`] the webcam's
//! [`crate::Solver`] gives, so previews, recordings and clips work the
//! same with either.

use std::net::UdpSocket;
use std::time::Duration;

use glam::{EulerRot, Quat, Vec2, Vec3};

use crate::solve::{LookLimits, Solved, look_values, mirrored};

/// The port Live Link Face sends to by default.
pub const PORT: u16 = 11111;

/// ARKit's face weights in the order Live Link Face sends them.
pub const SHAPES: [&str; 52] = [
    "eyeBlinkLeft",
    "eyeLookDownLeft",
    "eyeLookInLeft",
    "eyeLookOutLeft",
    "eyeLookUpLeft",
    "eyeSquintLeft",
    "eyeWideLeft",
    "eyeBlinkRight",
    "eyeLookDownRight",
    "eyeLookInRight",
    "eyeLookOutRight",
    "eyeLookUpRight",
    "eyeSquintRight",
    "eyeWideRight",
    "jawForward",
    "jawLeft",
    "jawRight",
    "jawOpen",
    "mouthClose",
    "mouthFunnel",
    "mouthPucker",
    "mouthLeft",
    "mouthRight",
    "mouthSmileLeft",
    "mouthSmileRight",
    "mouthFrownLeft",
    "mouthFrownRight",
    "mouthDimpleLeft",
    "mouthDimpleRight",
    "mouthStretchLeft",
    "mouthStretchRight",
    "mouthRollLower",
    "mouthRollUpper",
    "mouthShrugLower",
    "mouthShrugUpper",
    "mouthPressLeft",
    "mouthPressRight",
    "mouthLowerDownLeft",
    "mouthLowerDownRight",
    "mouthUpperUpLeft",
    "mouthUpperUpRight",
    "browDownLeft",
    "browDownRight",
    "browInnerUp",
    "browOuterUpLeft",
    "browOuterUpRight",
    "cheekPuff",
    "cheekSquintLeft",
    "cheekSquintRight",
    "noseSneerLeft",
    "noseSneerRight",
    "tongueOut",
];

/// Values in a packet: the 52 weights and nine turns.
const VALUES: usize = 61;

/// The index of an ARKit weight by name in [`SHAPES`].
pub fn shape(name: &str) -> Option<usize> {
    SHAPES.iter().position(|s| *s == name)
}

/// What the depth camera measured of a face in one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DepthFace {
    /// ARKit's weights, 0 to 1, in [`SHAPES`] order.
    pub shapes: [f32; 52],
    /// The head's yaw, pitch and roll as sent.
    pub head: Vec3,
    /// Each eye's yaw, pitch and roll as sent, left then right.
    pub eyes: [Vec3; 2],
}

impl DepthFace {
    /// A face's numbers in a packet and a take: the weights, then the
    /// head's and each eye's turn.
    pub const NUMBERS: usize = VALUES;

    pub fn get(&self, name: &str) -> f32 {
        shape(name).map_or(0.0, |i| self.shapes[i])
    }

    pub fn numbers(&self) -> [f32; VALUES] {
        let mut out = [0.0; VALUES];
        out[..52].copy_from_slice(&self.shapes);
        for (i, turn) in [self.head, self.eyes[0], self.eyes[1]].iter().enumerate() {
            out[52 + i * 3..55 + i * 3].copy_from_slice(&turn.to_array());
        }
        out
    }

    /// From [`numbers`](Self::numbers) (at least [`Self::NUMBERS`] of them).
    pub fn from_numbers(values: &[f32]) -> Option<DepthFace> {
        let values = values.get(..VALUES)?;
        let mut shapes = [0.0; 52];
        for (shape, v) in shapes.iter_mut().zip(values) {
            *shape = v.clamp(0.0, 1.0);
        }
        let turn = |i: usize| Vec3::new(values[i], values[i + 1], values[i + 2]);
        Some(DepthFace {
            shapes,
            head: turn(52),
            eyes: [turn(55), turn(58)],
        })
    }
}

/// One frame from the phone.
#[derive(Clone, Debug, PartialEq)]
pub struct LiveLinkFrame {
    pub version: u8,
    /// The phone's id and the name it sends as (the app's Subject Name).
    pub device: String,
    pub subject: String,
    pub frame: u32,
    /// Frames a second, as numerator and denominator.
    pub rate: (u32, u32),
    pub face: DepthFace,
}

impl LiveLinkFrame {
    pub fn get(&self, name: &str) -> f32 {
        self.face.get(name)
    }
}

/// A packet that isn't a Live Link Face frame.
#[derive(Debug, PartialEq, thiserror::Error)]
pub enum PacketError {
    #[error("the packet ends early")]
    Short,
    #[error("the packet has {0} values, not 61")]
    Count(u8),
    #[error("the packet's values aren't face weights")]
    NotWeights,
}

/// Reads one packet.
pub fn parse(packet: &[u8]) -> Result<LiveLinkFrame, PacketError> {
    let mut at = 0usize;
    let mut take = |n: usize| -> Result<&[u8], PacketError> {
        let bytes = packet.get(at..at + n).ok_or(PacketError::Short)?;
        at += n;
        Ok(bytes)
    };
    let word = |b: &[u8]| u32::from_be_bytes([b[0], b[1], b[2], b[3]]);
    let version = take(1)?[0];
    let device_length = word(take(4)?) as usize;
    let device = String::from_utf8_lossy(take(device_length)?).into_owned();
    let subject_length = word(take(4)?) as usize;
    let subject = String::from_utf8_lossy(take(subject_length)?).into_owned();
    let frame = word(take(4)?);
    let _sub_frame = take(4)?;
    let rate = (word(take(4)?), word(take(4)?));
    let count = take(1)?[0];
    if count as usize != VALUES {
        return Err(PacketError::Count(count));
    }
    let floats = take(VALUES * 4)?;
    let read = |big: bool| -> Vec<f32> {
        floats
            .chunks_exact(4)
            .map(|b| {
                let b = [b[0], b[1], b[2], b[3]];
                if big {
                    f32::from_be_bytes(b)
                } else {
                    f32::from_le_bytes(b)
                }
            })
            .collect()
    };
    // Big-endian as Unreal reads them; little-endian is taken too, should
    // a sender write them that way. Read the wrong way round, a weight
    // comes out huge or vanishingly small, so only one way fits.
    let fits = |x: f32, most: f32| x == 0.0 || (x.abs() >= 1e-6 && x.abs() <= most);
    let weights = |v: &[f32]| {
        v[..52].iter().all(|&w| fits(w, 1.01) && w > -0.01)
            && v[52..].iter().all(|&t| fits(t, 10.0))
    };
    let values = [read(true), read(false)]
        .into_iter()
        .find(|v| weights(v))
        .ok_or(PacketError::NotWeights)?;
    Ok(LiveLinkFrame {
        version,
        device,
        subject,
        frame,
        rate,
        face: DepthFace::from_numbers(&values).ok_or(PacketError::Short)?,
    })
}

/// Listens for the phone's frames on a UDP port.
pub struct Receiver {
    socket: UdpSocket,
    buffer: Vec<u8>,
}

impl Receiver {
    /// Listens on `port` (normally [`PORT`]) on every network the computer
    /// is on, so the phone can reach it by the computer's address.
    pub fn open(port: u16) -> std::io::Result<Receiver> {
        let socket = UdpSocket::bind(("0.0.0.0", port))?;
        Ok(Receiver {
            socket,
            buffer: vec![0; 2048],
        })
    }

    /// The port it listens on.
    pub fn port(&self) -> u16 {
        self.socket.local_addr().map_or(0, |a| a.port())
    }

    /// The newest frame that arrived, waiting up to `wait` for one when
    /// none has; older frames waiting are skipped. Packets that aren't
    /// frames are ignored.
    pub fn next(&mut self, wait: Duration) -> std::io::Result<Option<LiveLinkFrame>> {
        let mut newest = None;
        self.socket
            .set_read_timeout(Some(wait.max(Duration::from_millis(1))))?;
        loop {
            match self.socket.recv(&mut self.buffer) {
                Ok(n) => {
                    if let Ok(frame) = parse(&self.buffer[..n]) {
                        newest = Some(frame);
                    }
                    // Then take whatever else is waiting, without waiting.
                    self.socket.set_nonblocking(true)?;
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    break;
                }
                Err(e) => {
                    self.socket.set_nonblocking(false)?;
                    return Err(e);
                }
            }
        }
        self.socket.set_nonblocking(false)?;
        Ok(newest)
    }
}

/// Each control from ARKit's weights: the weights it is the mean of. The
/// names are the webcam solver's ([`crate::solve::controls`]), so a take
/// from either keys the same tracks, and the tongue, which only the depth
/// camera sees. The look controls come from the gaze.
const CONTROLS: &[(&str, &[&str])] = &[
    ("Blink_Left", &["eyeBlinkLeft"]),
    ("Blink_Right", &["eyeBlinkRight"]),
    ("Eye_Squint_Left", &["eyeSquintLeft"]),
    ("Eye_Squint_Right", &["eyeSquintRight"]),
    ("Eye_Wide_Left", &["eyeWideLeft"]),
    ("Eye_Wide_Right", &["eyeWideRight"]),
    ("Brow_Raise_Left", &["browOuterUpLeft"]),
    ("Brow_Raise_Right", &["browOuterUpRight"]),
    ("Brow_Lower_Left", &["browDownLeft"]),
    ("Brow_Lower_Right", &["browDownRight"]),
    ("Brow_Inward_Left", &["browInnerUp"]),
    ("Brow_Inward_Right", &["browInnerUp"]),
    ("Mouth_Smile_Left", &["mouthSmileLeft"]),
    ("Mouth_Smile_Right", &["mouthSmileRight"]),
    ("Mouth_Frown_Left", &["mouthFrownLeft"]),
    ("Mouth_Frown_Right", &["mouthFrownRight"]),
    ("Mouth_Wide", &["mouthStretchLeft", "mouthStretchRight"]),
    ("Mouth_Narrow", &["mouthFunnel"]),
    ("Mouth_Pucker", &["mouthPucker"]),
    ("Mouth_Left", &["mouthLeft"]),
    ("Mouth_Right", &["mouthRight"]),
    ("Upper_Lip_Raise_Left", &["mouthUpperUpLeft"]),
    ("Upper_Lip_Raise_Right", &["mouthUpperUpRight"]),
    ("Lower_Lip_Lower_Left", &["mouthLowerDownLeft"]),
    ("Lower_Lip_Lower_Right", &["mouthLowerDownRight"]),
    ("Lip_Corner_Pull_Left", &["mouthDimpleLeft"]),
    ("Lip_Corner_Pull_Right", &["mouthDimpleRight"]),
    ("Cheek_Raise_Left", &["cheekSquintLeft"]),
    ("Cheek_Raise_Right", &["cheekSquintRight"]),
    ("Cheek_Puff", &["cheekPuff"]),
    ("Nose_Sneer_Left", &["noseSneerLeft"]),
    ("Nose_Sneer_Right", &["noseSneerRight"]),
    ("Jaw_Open", &["jawOpen"]),
    ("Jaw_Forward", &["jawForward"]),
    ("Jaw_Left", &["jawLeft"]),
    ("Jaw_Right", &["jawRight"]),
    ("Tongue_Out", &["tongueOut"]),
    ("Mouth_Press", &["mouthPressLeft", "mouthPressRight"]),
    ("Chin_Raise", &["mouthShrugLower"]),
];

/// The look controls, as the webcam's solver names them.
const LOOKS: [&str; 4] = [
    "Eye_Look_Left",
    "Eye_Look_Right",
    "Eye_Look_Up",
    "Eye_Look_Down",
];

/// Every control [`solve`] gives, in its order.
pub fn controls() -> Vec<&'static str> {
    CONTROLS.iter().map(|(c, _)| *c).chain(LOOKS).collect()
}

/// The lips count as touching while the jaw's opening is this much more
/// than ARKit's lips-together weight, or less.
const SEALED_WITHIN: f32 = 0.05;

/// The performer's face `frame` as the engine's controls, each eye's
/// turn and the head's turn. `neutral` is the performer's still face (a
/// frame taken while they look ahead, relaxed): each weight then counts
/// from it, and the head turns from where it was. `limits` are the face
/// profile's look limits; `mirror` swaps sides, as a mirror shows it.
///
/// The head's yaw, pitch and roll are read as radians, turning toward the
/// performer's left, down and toward their left shoulder; to check on a
/// phone (C5).
pub fn solve(
    frame: &DepthFace,
    neutral: Option<&DepthFace>,
    limits: LookLimits,
    mirror: bool,
) -> Solved {
    let weight = |name: &str| {
        let v = frame.get(name);
        let n = neutral.map_or(0.0, |n| n.get(name));
        ((v - n) / (1.0 - n).max(0.05)).clamp(0.0, 1.0)
    };
    let mean = |names: &[&str]| names.iter().map(|n| weight(n)).sum::<f32>() / names.len() as f32;
    let mut controls: Vec<(&'static str, f32)> =
        CONTROLS.iter().map(|(c, from)| (*c, mean(from))).collect();

    // Each eye's turn in degrees, x toward the character's left, y up: the
    // look weights over the profile's limits, as the webcam's solver
    // turns them into look controls.
    let eye = |side: &str, toward_left: &str, toward_right: &str| {
        let get = |name: String| weight(&name);
        Vec2::new(
            get(format!("eyeLook{toward_left}{side}")) * limits.side
                - get(format!("eyeLook{toward_right}{side}")) * limits.side,
            get(format!("eyeLookUp{side}")) * limits.up
                - get(format!("eyeLookDown{side}")) * limits.down,
        )
    };
    // The left eye looks toward the face's left by looking out, the right
    // eye by looking in.
    let gaze = [eye("Right", "In", "Out"), eye("Left", "Out", "In")];
    let both = (gaze[0] + gaze[1]) * 0.5;
    controls.extend(
        LOOKS
            .iter()
            .zip(look_values(both, limits))
            .map(|(n, v)| (*n, v)),
    );

    let turn = |t: Vec3| Quat::from_euler(EulerRot::YXZ, t.x, t.y, -t.z);
    let head = turn(frame.head);
    let head = match neutral {
        Some(n) => turn(n.head).inverse() * head,
        None => head,
    };
    let lips_sealed = frame.get("jawOpen") - frame.get("mouthClose") < SEALED_WITHIN
        && frame
            .get("mouthLowerDownLeft")
            .max(frame.get("mouthLowerDownRight"))
            < 0.2;
    let solved = Solved {
        controls,
        gaze,
        head,
        lips_sealed,
        confidence: 1.0,
        found: true,
    };
    if mirror { mirrored(solved) } else { solved }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A packet as Live Link Face writes it, with `weights` set.
    fn packet(weights: &[(&str, f32)], head: [f32; 3], little: bool) -> Vec<u8> {
        let mut p = vec![6u8];
        for text in ["A1B2-phone", "iPhone"] {
            p.extend((text.len() as u32).to_be_bytes());
            p.extend(text.as_bytes());
        }
        for n in [1234u32, 0, 60, 1] {
            p.extend(n.to_be_bytes());
        }
        p.push(61);
        let mut values = [0.0f32; 61];
        for (name, v) in weights {
            values[shape(name).unwrap()] = *v;
        }
        values[52..55].copy_from_slice(&head);
        for v in values {
            p.extend(if little {
                v.to_le_bytes()
            } else {
                v.to_be_bytes()
            });
        }
        p
    }

    fn limits() -> LookLimits {
        crate::SolverOptions::default().look_limits
    }

    #[test]
    fn a_packet_reads_back_its_weights_and_turns() {
        let bytes = packet(
            &[("jawOpen", 0.6), ("tongueOut", 0.25)],
            [0.1, -0.2, 0.05],
            false,
        );
        let frame = parse(&bytes).unwrap();
        assert_eq!(
            (frame.device.as_str(), frame.subject.as_str()),
            ("A1B2-phone", "iPhone")
        );
        assert_eq!((frame.frame, frame.rate), (1234, (60, 1)));
        assert_eq!(frame.get("jawOpen"), 0.6);
        assert_eq!(frame.get("tongueOut"), 0.25);
        assert_eq!(frame.face.head, Vec3::new(0.1, -0.2, 0.05));
        assert_eq!(
            DepthFace::from_numbers(&frame.face.numbers()),
            Some(frame.face)
        );
        // Written little-endian, it still reads.
        let frame = parse(&packet(&[("jawOpen", 0.6)], [0.0; 3], true)).unwrap();
        assert_eq!(frame.get("jawOpen"), 0.6);
        // Cut short, or another count, it doesn't.
        assert_eq!(parse(&bytes[..bytes.len() - 1]), Err(PacketError::Short));
        let mut other = bytes.clone();
        let count = 1 + 4 + 10 + 4 + 6 + 16;
        other[count] = 52;
        assert_eq!(parse(&other), Err(PacketError::Count(52)));
    }

    #[test]
    fn a_frame_solves_to_the_webcams_controls_from_the_performers_still_face() {
        let still = parse(&packet(&[("mouthSmileLeft", 0.2)], [0.05, 0.0, 0.0], false)).unwrap();
        let frame = parse(&packet(
            &[
                ("mouthSmileLeft", 0.6),
                ("eyeBlinkRight", 1.0),
                ("eyeLookOutLeft", 0.5),
                ("eyeLookInRight", 0.5),
                ("jawOpen", 0.4),
            ],
            [0.35, 0.0, 0.0],
            false,
        ))
        .unwrap();
        let solved = solve(&frame.face, Some(&still.face), limits(), false);
        let get = |name| solved.get(name).unwrap();
        // From the still face's 0.2: half of the rest of the way.
        assert!((get("Mouth_Smile_Left") - 0.5).abs() < 1e-5);
        assert_eq!(get("Blink_Right"), 1.0);
        assert_eq!(get("Jaw_Open"), 0.4);
        // Both eyes half way to the face's left: 15° of 30°.
        assert!((solved.gaze[0].x - 15.0).abs() < 1e-4 && (solved.gaze[1].x - 15.0).abs() < 1e-4);
        assert!((get("Eye_Look_Left") - 0.5).abs() < 1e-5);
        assert!(!solved.lips_sealed, "the jaw is open");
        // The head turned 0.3 from where it was, toward the face's left.
        let ahead = solved.head * Vec3::Z;
        assert!((ahead.x - 0.3f32.sin()).abs() < 1e-4, "{ahead}");
        // Every control is one of the engine's.
        for name in controls() {
            assert!(axcenity_core::face::face_control(name).is_some(), "{name}");
        }
        // Mirrored, the sides swap.
        let mirrored = solve(&frame.face, Some(&still.face), limits(), true);
        assert_eq!(mirrored.get("Blink_Left"), Some(1.0));
    }

    #[test]
    fn the_receiver_keeps_the_newest_frame_waiting() {
        let mut receiver = Receiver::open(0).unwrap();
        let to = ("127.0.0.1", receiver.port());
        let sender = UdpSocket::bind("127.0.0.1:0").unwrap();
        assert_eq!(receiver.next(Duration::from_millis(5)).unwrap(), None);
        for jaw in [0.1, 0.2, 0.3] {
            sender
                .send_to(&packet(&[("jawOpen", jaw)], [0.0; 3], false), to)
                .unwrap();
        }
        sender.send_to(b"not a frame", to).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        let frame = receiver.next(Duration::from_millis(200)).unwrap().unwrap();
        assert!((frame.get("jawOpen") - 0.3).abs() < 1e-6);
        assert_eq!(receiver.next(Duration::from_millis(5)).unwrap(), None);
    }
}
