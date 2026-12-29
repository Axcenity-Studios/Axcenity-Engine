//! Hand combat's rules (`docs/research/hand-combat.md`): what an attack
//! is, how a fighter goes through one (wind-up, the window it can hit in,
//! recovery), how presses chain attacks into combos, and what a blow does
//! to whoever it lands on (a hit, a block, a parry or a miss) and how hard
//! they react.
//!
//! It is pure: [`Fighter`] is stepped with the time and the presses and
//! says what happened ([`FighterEvent`]); [`resolve`] judges one contact.
//! The combat system plays the states, finds the contacts with
//! `anim::strike` and applies the outcome to Health, the Ragdoll and the
//! character controller.
//!
//! The feel comes from rules that action games share:
//!
//! - **Buffered presses.** A press made while an attack is busy waits up
//!   to [`BUFFER_SECONDS`] for the moment the attack can be cancelled, and
//!   a later press replaces it, so a combo never drops a press that came a
//!   little early.
//! - **Cancel windows.** An attack's follow-up can start from the end of
//!   its window (after the blow, never before it, so mashing can't skip the
//!   hit), and a block or a dodge can cut its recovery short
//!   ([`Attack::cancel_into_defence`]).
//! - **Hit stop.** Both fighters hold still for a few hundredths of a
//!   second when a blow lands, longer for a heavier one, which is what
//!   makes it read as solid.
//! - **Reactions by weight.** A light blow flinches the body where it
//!   lands and lets the fight go on; a medium one plays a hit reaction and
//!   staggers; a heavy one knocks back; a knockdown throws the ragdoll.

use glam::Vec3;

/// Seconds a press waits for its attack to be able to start.
pub const BUFFER_SECONDS: f32 = 0.3;
/// A block raised this many seconds or less before a blow lands parries
/// it.
pub const PARRY_SECONDS: f32 = 0.18;
/// How far round from straight ahead (degrees) a block covers.
pub const BLOCK_HALF_ANGLE: f32 = 70.0;
/// The share of a blow's damage a block still lets through.
pub const BLOCKED_DAMAGE: f64 = 0.0;
/// The share a block lets through of a heavy blow (a guard break).
pub const GUARD_BREAK_DAMAGE: f64 = 0.25;

/// How hard a blow is, which picks the reaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Weight {
    /// A flinch where it lands; the fight goes on.
    Light,
    /// A hit reaction and a short stagger.
    Medium,
    /// Knocked back a step.
    Heavy,
    /// Thrown to the ground (the ragdoll).
    Knockdown,
}

impl Weight {
    pub const ALL: [Weight; 4] = [
        Weight::Light,
        Weight::Medium,
        Weight::Heavy,
        Weight::Knockdown,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Weight::Light => "Light",
            Weight::Medium => "Medium",
            Weight::Heavy => "Heavy",
            Weight::Knockdown => "Knockdown",
        }
    }

    pub fn from_name(name: &str) -> Option<Weight> {
        Weight::ALL.into_iter().find(|w| w.name() == name)
    }

    /// Seconds both fighters hold still as it lands.
    pub fn hit_stop(self) -> f32 {
        match self {
            Weight::Light => 0.05,
            Weight::Medium => 0.08,
            Weight::Heavy => 0.11,
            Weight::Knockdown => 0.14,
        }
    }

    /// Seconds the one hit can't attack or block (hit stun).
    pub fn stun(self) -> f32 {
        match self {
            Weight::Light => 0.25,
            Weight::Medium => 0.5,
            Weight::Heavy => 0.85,
            Weight::Knockdown => 1.8,
        }
    }

    /// Seconds a block holds the blocker still (block stun).
    pub fn block_stun(self) -> f32 {
        match self {
            Weight::Light => 0.15,
            Weight::Medium => 0.25,
            Weight::Heavy => 0.45,
            Weight::Knockdown => 0.6,
        }
    }
}

/// What an attack strikes with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Striker {
    RightFist,
    LeftFist,
    RightFoot,
    LeftFoot,
    /// A Tool held in the right hand: its Handle, swept as the hand goes.
    RightWeapon,
}

impl Striker {
    pub const ALL: [Striker; 5] = [
        Striker::RightFist,
        Striker::LeftFist,
        Striker::RightFoot,
        Striker::LeftFoot,
        Striker::RightWeapon,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Striker::RightFist => "RightFist",
            Striker::LeftFist => "LeftFist",
            Striker::RightFoot => "RightFoot",
            Striker::LeftFoot => "LeftFoot",
            Striker::RightWeapon => "RightWeapon",
        }
    }

    pub fn from_name(name: &str) -> Option<Striker> {
        Striker::ALL.into_iter().find(|s| s.name() == name)
    }
}

/// One attack of a moveset.
#[derive(Clone, Debug, PartialEq)]
pub struct Attack {
    /// What scripts and combos call it, such as `"Jab"`.
    pub name: String,
    /// The Animator state it plays, such as `"PunchJab"`.
    pub state: String,
    pub striker: Striker,
    pub damage: f64,
    pub weight: Weight,
    /// How hard it pushes where it lands (kilogram metres a second), for
    /// the flinch and the ragdoll.
    pub impulse: f32,
    /// How fast its state plays (1 as the clip is).
    pub speed: f32,
    /// The attack a light press during it chains into, if any.
    pub next: Option<String>,
    /// The attack a heavy press during it chains into, if any.
    pub heavy_next: Option<String>,
    /// Metres it may close toward its target as it winds up (a lunge).
    pub lunge: f32,
    /// If true, no block stops it (a parry still can't either).
    pub unblockable: bool,
    /// If true, a block or a dodge can cut its recovery short.
    pub cancel_into_defence: bool,
    /// Metres past its striking parts it lands, for a blow thrown with
    /// the body's weight behind it (a shoulder charge): two characters
    /// can't stand closer than their controllers let them, a gap a fist
    /// reaches across but a forearm held to the chest doesn't.
    pub contact: f32,
}

impl Attack {
    /// An attack named `name` playing `state`, striking with `striker`, with
    /// the defaults for a light blow.
    pub fn new(name: &str, state: &str, striker: Striker) -> Attack {
        Attack {
            name: name.to_owned(),
            state: state.to_owned(),
            striker,
            damage: 8.0,
            weight: Weight::Light,
            impulse: 25.0,
            speed: 1.0,
            next: None,
            heavy_next: None,
            lunge: 1.0,
            unblockable: false,
            cancel_into_defence: true,
            contact: 0.0,
        }
    }
}

/// A fighter's attacks, light ones started by the Attack press and heavy
/// ones by the Heavy press when nothing chains.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moveset {
    pub attacks: Vec<Attack>,
    /// The attack a light press starts from rest.
    pub first: Option<String>,
    /// The attack a heavy press starts from rest.
    pub heavy: Option<String>,
}

impl Moveset {
    pub fn attack(&self, name: &str) -> Option<&Attack> {
        self.attacks.iter().find(|attack| attack.name == name)
    }

    /// Bare hands on the default humanoid's starter animations: jab, cross,
    /// hook (each chains into the next; the hook knocks back), and a heavy
    /// shoulder charge that knocks down.
    pub fn unarmed() -> Moveset {
        let mut jab = Attack::new("Jab", "BoxingJab", Striker::LeftFist);
        jab.damage = 6.0;
        jab.impulse = 18.0;
        jab.next = Some("Cross".into());
        jab.heavy_next = Some("Hook".into());
        let mut cross = Attack::new("Cross", "BoxingCross", Striker::RightFist);
        cross.damage = 9.0;
        cross.weight = Weight::Medium;
        cross.impulse = 30.0;
        cross.next = Some("Hook".into());
        let mut hook = Attack::new("Hook", "BoxingHook", Striker::RightFist);
        hook.damage = 14.0;
        hook.weight = Weight::Heavy;
        hook.impulse = 45.0;
        hook.lunge = 1.5;
        // The lead shoulder drives in with the forearm folded under it.
        let mut bash = Attack::new("Charge", "ShoulderCharge", Striker::LeftFist);
        bash.damage = 12.0;
        bash.weight = Weight::Knockdown;
        bash.impulse = 70.0;
        bash.lunge = 2.5;
        bash.cancel_into_defence = false;
        bash.contact = 0.15;
        Moveset {
            attacks: vec![jab, cross, hook, bash],
            first: Some("Jab".into()),
            heavy: Some("Charge".into()),
        }
    }

    /// A one-handed sword (a Tool in the right hand): three slashes and a
    /// heavy combo.
    pub fn sword() -> Moveset {
        let mut a = Attack::new("SlashA", "SwordSlashA", Striker::RightWeapon);
        a.damage = 12.0;
        a.weight = Weight::Medium;
        a.impulse = 30.0;
        a.next = Some("SlashB".into());
        let mut b = Attack::new("SlashB", "SwordSlashB", Striker::RightWeapon);
        b.damage = 12.0;
        b.weight = Weight::Medium;
        b.impulse = 30.0;
        b.next = Some("SlashC".into());
        let mut c = Attack::new("SlashC", "SwordSlashC", Striker::RightWeapon);
        c.damage = 18.0;
        c.weight = Weight::Heavy;
        c.impulse = 50.0;
        c.lunge = 1.5;
        let mut heavy = Attack::new("Heavy", "SwordHeavyCombo", Striker::RightWeapon);
        heavy.damage = 26.0;
        heavy.weight = Weight::Knockdown;
        heavy.impulse = 80.0;
        heavy.lunge = 2.0;
        heavy.cancel_into_defence = false;
        Moveset {
            attacks: vec![a, b, c, heavy],
            first: Some("SlashA".into()),
            heavy: Some("Heavy".into()),
        }
    }
}

/// When an attack's state can hit and how long it lasts, in seconds of its
/// clip (from `anim::strike::StrikePath`); [`Fighter`] scales them by the
/// attack's speed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timing {
    pub duration: f32,
    pub window_start: f32,
    pub window_end: f32,
}

impl Timing {
    fn scaled(self, speed: f32) -> Timing {
        let speed = if speed > 0.0 { speed } else { 1.0 };
        Timing {
            duration: self.duration / speed,
            window_start: self.window_start / speed,
            window_end: self.window_end / speed,
        }
    }
}

/// A press a fighter is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Attack,
    Heavy,
}

/// What a fighter is doing.
#[derive(Clone, Debug, PartialEq)]
pub enum Phase {
    /// Free: can attack, block and move.
    Ready,
    /// In an attack, `time` seconds into it (at its speed).
    Attacking {
        attack: String,
        time: f32,
        timing: Timing,
    },
    /// Holding a block since `since` (the fighter's clock).
    Blocking { since: f32 },
    /// Can't act for `left` more seconds: hit stun, block stun, a parried
    /// attack's recoil, or lying knocked down.
    Stunned { left: f32, weight: Weight },
}

/// Something a fighter did, for the system to play.
#[derive(Clone, Debug, PartialEq)]
pub enum FighterEvent {
    /// Play `attack`'s state from its start.
    Started { attack: String },
    /// The window it can hit in has opened.
    WindowOpened { attack: String },
    /// ... and closed.
    WindowClosed { attack: String },
    /// It has played out (or was cut short by a block), back to Ready.
    Ended { attack: String },
    /// A stun has worn off.
    Recovered,
}

/// One character's fight: its moveset, what it's doing and the press it's
/// holding on to.
#[derive(Clone, Debug, PartialEq)]
pub struct Fighter {
    pub moveset: Moveset,
    pub phase: Phase,
    /// The fighter's own clock, seconds (it stops during hit stop).
    pub clock: f32,
    /// Seconds of hit stop left: everything holds still.
    pub frozen: f32,
    buffered: Option<(Press, f32)>,
    block_held: bool,
    /// Whether the window of the attack playing is open now.
    window_open: bool,
    /// How much each blow's pace may differ from the attack's own speed,
    /// either way (0.06: up to 6 % quicker or slower), so no two jabs are
    /// alike; 0 (the default) keeps every one the same.
    pub variation: f32,
    /// The pace of the attack playing: its timing and its clip go at the
    /// attack's speed times this.
    pub pace: f32,
    /// Where the paces come from: a small generator of the fighter's own.
    seed: u32,
}

impl Fighter {
    pub fn new(moveset: Moveset) -> Fighter {
        Fighter {
            moveset,
            phase: Phase::Ready,
            clock: 0.0,
            frozen: 0.0,
            buffered: None,
            block_held: false,
            window_open: false,
            variation: 0.0,
            pace: 1.0,
            seed: 0x9E37_79B9,
        }
    }

    /// Varies each blow's pace by up to `variation` either way, from
    /// `seed` (a fighter's own, so two fighters don't vary alike).
    pub fn vary(&mut self, variation: f32, seed: u32) {
        self.variation = variation.max(0.0);
        self.seed = seed | 1;
    }

    /// The attack playing, if any.
    pub fn attack(&self) -> Option<&Attack> {
        match &self.phase {
            Phase::Attacking { attack, .. } => self.moveset.attack(attack),
            _ => None,
        }
    }

    /// Whether the attack playing can hit now.
    pub fn can_hit(&self) -> bool {
        self.window_open && self.frozen <= 0.0
    }

    /// Seconds into the attack playing, in its clip's time (for its strike
    /// path).
    pub fn clip_time(&self) -> Option<f32> {
        match &self.phase {
            Phase::Attacking { attack, time, .. } => {
                let speed = self.moveset.attack(attack).map_or(1.0, |a| a.speed);
                Some(time * if speed > 0.0 { speed } else { 1.0 })
            }
            _ => None,
        }
    }

    pub fn is_blocking(&self) -> bool {
        matches!(self.phase, Phase::Blocking { .. })
    }

    /// Seconds the block has been up, if it is.
    pub fn block_age(&self) -> Option<f32> {
        match self.phase {
            Phase::Blocking { since } => Some(self.clock - since),
            _ => None,
        }
    }

    /// A press: it starts or chains an attack at the next moment it can,
    /// within [`BUFFER_SECONDS`].
    pub fn press(&mut self, press: Press) {
        self.buffered = Some((press, self.clock));
    }

    /// Holds or lets go of the block. A block raised during an attack's
    /// recovery cuts it short if the attack lets it.
    pub fn set_block(&mut self, held: bool) {
        self.block_held = held;
    }

    /// Moves on by `seconds`. `timing` gives an attack's clip timing by
    /// name (its strike path); an attack without one can't start.
    pub fn step(
        &mut self,
        seconds: f32,
        timing: &dyn Fn(&Attack) -> Option<Timing>,
    ) -> Vec<FighterEvent> {
        let mut events = Vec::new();
        if seconds.is_nan() || seconds <= 0.0 {
            return events;
        }
        let mut dt = seconds;
        if self.frozen > 0.0 {
            let held = self.frozen.min(dt);
            self.frozen -= held;
            dt -= held;
            if dt <= 0.0 {
                return events;
            }
        }
        self.clock += dt;
        if let Some((_, at)) = self.buffered
            && self.clock - at > BUFFER_SECONDS
        {
            self.buffered = None;
        }
        match &mut self.phase {
            Phase::Ready => {}
            Phase::Blocking { .. } => {}
            Phase::Stunned { left, .. } => {
                *left -= dt;
                if *left <= 0.0 {
                    self.phase = Phase::Ready;
                    events.push(FighterEvent::Recovered);
                }
            }
            Phase::Attacking {
                attack,
                time,
                timing: t,
            } => {
                *time += dt;
                let name = attack.clone();
                let open = *time >= t.window_start && *time <= t.window_end;
                if open && !self.window_open {
                    events.push(FighterEvent::WindowOpened {
                        attack: name.clone(),
                    });
                }
                if !open && self.window_open {
                    events.push(FighterEvent::WindowClosed {
                        attack: name.clone(),
                    });
                }
                // A window shorter than a frame still opens and closes.
                if !open && !self.window_open && *time > t.window_end && *time - dt < t.window_start
                {
                    events.push(FighterEvent::WindowOpened {
                        attack: name.clone(),
                    });
                    events.push(FighterEvent::WindowClosed {
                        attack: name.clone(),
                    });
                }
                self.window_open = open;
                if *time >= t.duration {
                    self.window_open = false;
                    self.phase = Phase::Ready;
                    events.push(FighterEvent::Ended { attack: name });
                }
            }
        }
        self.act(timing, &mut events);
        events
    }

    /// Starts what the presses and the block ask for, if the phase lets it.
    fn act(&mut self, timing: &dyn Fn(&Attack) -> Option<Timing>, events: &mut Vec<FighterEvent>) {
        // Blocking: from Ready, or out of an attack's recovery when it lets.
        match &self.phase {
            Phase::Blocking { .. } if !self.block_held => self.phase = Phase::Ready,
            Phase::Ready if self.block_held => {
                self.phase = Phase::Blocking { since: self.clock };
                return;
            }
            Phase::Attacking {
                attack,
                time,
                timing: t,
            } if self.block_held => {
                let lets = self
                    .moveset
                    .attack(attack)
                    .is_some_and(|a| a.cancel_into_defence);
                if lets && *time > t.window_end {
                    let attack = attack.clone();
                    events.push(FighterEvent::Ended { attack });
                    self.window_open = false;
                    self.phase = Phase::Blocking { since: self.clock };
                    self.buffered = None;
                    return;
                }
            }
            _ => {}
        }
        let Some((press, _)) = self.buffered else {
            return;
        };
        let next = match &self.phase {
            Phase::Ready => match press {
                Press::Attack => self.moveset.first.clone(),
                Press::Heavy => self.moveset.heavy.clone(),
            },
            Phase::Attacking {
                attack,
                time,
                timing: t,
            } => {
                // Only after the blow: from the window's end on.
                if *time < t.window_end {
                    return;
                }
                let current = self.moveset.attack(attack);
                match press {
                    Press::Attack => current.and_then(|a| a.next.clone()),
                    Press::Heavy => current
                        .and_then(|a| a.heavy_next.clone())
                        .or_else(|| self.moveset.heavy.clone()),
                }
            }
            _ => return,
        };
        let Some(next) = next else {
            // Nothing chains from here: the press waits for Ready.
            return;
        };
        let Some(attack) = self.moveset.attack(&next) else {
            self.buffered = None;
            return;
        };
        let Some(t) = timing(attack) else {
            self.buffered = None;
            return;
        };
        self.pace = 1.0;
        if self.variation > 0.0 {
            self.seed = self
                .seed
                .wrapping_mul(1_664_525)
                .wrapping_add(1_013_904_223);
            let r = (self.seed >> 8) as f32 / (1u32 << 24) as f32;
            self.pace = 1.0 + self.variation * (2.0 * r - 1.0);
        }
        let t = t.scaled(attack.speed * self.pace);
        if let Phase::Attacking { attack: old, .. } = &self.phase {
            events.push(FighterEvent::Ended {
                attack: old.clone(),
            });
        }
        self.buffered = None;
        self.window_open = false;
        self.phase = Phase::Attacking {
            attack: next.clone(),
            time: 0.0,
            timing: t,
        };
        events.push(FighterEvent::Started { attack: next });
    }

    /// Hit stop: hold still for `seconds` (the longer of what's left and
    /// this).
    pub fn freeze(&mut self, seconds: f32) {
        self.frozen = self.frozen.max(seconds);
    }

    /// Stunned for `seconds` (cuts short what it was doing; a longer stun
    /// already running stays).
    pub fn stun(&mut self, seconds: f32, weight: Weight) {
        if let Phase::Stunned { left, .. } = self.phase
            && left >= seconds
        {
            return;
        }
        self.window_open = false;
        self.buffered = None;
        self.phase = Phase::Stunned {
            left: seconds,
            weight,
        };
    }
}

/// Which way a blow came from, as the one it lands on faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HitFrom {
    Front,
    Back,
    Left,
    Right,
}

impl HitFrom {
    pub fn name(self) -> &'static str {
        match self {
            HitFrom::Front => "Front",
            HitFrom::Back => "Back",
            HitFrom::Left => "Left",
            HitFrom::Right => "Right",
        }
    }
}

/// Which way a blow going `travel` comes from for someone facing
/// `facing` (both across the ground; Y is up). A blow travelling the way
/// they face comes from behind.
pub fn coming_from(facing: Vec3, travel: Vec3) -> HitFrom {
    let facing = Vec3::new(facing.x, 0.0, facing.z).normalize_or_zero();
    let toward = -Vec3::new(travel.x, 0.0, travel.z).normalize_or_zero();
    if facing == Vec3::ZERO || toward == Vec3::ZERO {
        return HitFrom::Front;
    }
    let ahead = facing.dot(toward);
    let side = facing.cross(Vec3::Y).dot(toward);
    if ahead.abs() >= side.abs() {
        if ahead >= 0.0 {
            HitFrom::Front
        } else {
            HitFrom::Back
        }
    } else if side > 0.0 {
        // `facing × up` points to the right.
        HitFrom::Right
    } else {
        HitFrom::Left
    }
}

/// What the one a blow lands on is doing, for [`resolve`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Defender {
    /// The way they face, across the ground.
    pub facing: Vec3,
    /// Seconds their block has been up, if it is.
    pub block_age: Option<f32>,
    /// If true, nothing lands (a dodge's invulnerable frames).
    pub invulnerable: bool,
}

/// What a blow does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outcome {
    /// It lands: `damage`, and a reaction of `weight` from `from`.
    Hit {
        damage: f64,
        weight: Weight,
        from: HitFrom,
    },
    /// A block took it: `damage` gets through (chip, or a guard break's),
    /// and the blocker is held for `stun` seconds.
    Blocked { damage: f64, stun: f32, broke: bool },
    /// A block raised just in time: no damage, and the attacker recoils
    /// for `stun` seconds.
    Parried { stun: f32 },
    /// It passed through (invulnerable).
    Missed,
}

/// Judges a blow of `attack`, travelling `travel`, landing on `defender`.
pub fn resolve(attack: &Attack, travel: Vec3, defender: &Defender) -> Outcome {
    if defender.invulnerable {
        return Outcome::Missed;
    }
    let from = coming_from(defender.facing, travel);
    let facing = Vec3::new(defender.facing.x, 0.0, defender.facing.z).normalize_or_zero();
    let toward = -Vec3::new(travel.x, 0.0, travel.z).normalize_or_zero();
    let covered = facing.dot(toward) >= BLOCK_HALF_ANGLE.to_radians().cos();
    if let Some(age) = defender.block_age
        && covered
        && !attack.unblockable
    {
        if age <= PARRY_SECONDS {
            return Outcome::Parried {
                stun: 0.6 + 0.2 * attack.weight as u8 as f32,
            };
        }
        let broke = attack.weight >= Weight::Heavy;
        let share = if broke {
            GUARD_BREAK_DAMAGE
        } else {
            BLOCKED_DAMAGE
        };
        return Outcome::Blocked {
            damage: attack.damage * share,
            stun: attack.weight.block_stun() * if broke { 1.5 } else { 1.0 },
            broke,
        };
    }
    Outcome::Hit {
        damage: attack.damage,
        weight: attack.weight,
        from,
    }
}

/// The best of `candidates` (each an id and where it stands) to attack for
/// a fighter at `position` facing `facing`: within `range` metres and
/// `half_angle` degrees of straight ahead, scored by how near and how
/// straight ahead. A soft lock: the fighter turns to it and lunges at it.
pub fn pick_target<T: Copy>(
    position: Vec3,
    facing: Vec3,
    candidates: &[(T, Vec3)],
    range: f32,
    half_angle: f32,
) -> Option<T> {
    let facing = Vec3::new(facing.x, 0.0, facing.z).normalize_or_zero();
    let cos_limit = half_angle.to_radians().cos();
    candidates
        .iter()
        .filter_map(|&(id, at)| {
            let to = Vec3::new(at.x - position.x, 0.0, at.z - position.z);
            let distance = to.length();
            if distance > range {
                return None;
            }
            let ahead = if distance > 1.0e-4 {
                facing.dot(to / distance)
            } else {
                1.0
            };
            if ahead < cos_limit {
                return None;
            }
            // Half for nearness, half for straightness.
            let score = 0.5 * (1.0 - distance / range.max(1.0e-4)) + 0.5 * ahead;
            Some((id, score))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

/// Where a lunge toward a target at `target` should end for an attacker at
/// `position` whose blow reaches `reach` metres: `reach` short of the
/// target, but no more than `most` metres from where it starts (and
/// nowhere if it's already close enough).
pub fn lunge_to(position: Vec3, target: Vec3, reach: f32, most: f32) -> Option<Vec3> {
    let to = Vec3::new(target.x - position.x, 0.0, target.z - position.z);
    let distance = to.length();
    let gap = distance - reach;
    if gap <= 0.02 || most <= 0.0 || distance <= 1.0e-4 {
        return None;
    }
    Some(position + to / distance * gap.min(most))
}
