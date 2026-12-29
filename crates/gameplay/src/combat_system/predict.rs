//! Hand combat C5 part 2: on a joined player's device, their own attack
//! starts the moment they press, not a round trip later.
//!
//! The device keeps its own copy of its character's Fighter rules, fed
//! the presses it sends the server, and plays the attack's clip on a
//! track of its own (a replica's own Instances never clash with the
//! server's). When the server's track for that attack arrives, the device
//! hands over to it at the time its own had reached, so the swing carries
//! on unbroken; the server's track then decides everything after (hit
//! stop, recovery, being cut short by a blow). If no server track comes
//! within [`WAIT`] (the server didn't start the attack: the fighter was
//! hit first, or swimming), the device's own fades out. While the server
//! has the fighter stunned or blocking, presses aren't guessed at.
//!
//! The device's own fight clips also take the legs (`LowerBodyWeight`)
//! from its own keys, as the server's do from what the server hears.

use super::*;

/// Seconds a guessed attack waits for the server's track before it's
/// taken back (lag compensation looks back at most this far, too).
const WAIT: f32 = 1.0;

/// The device's guess at its own character's Fighter.
pub(super) struct Guess {
    fighter: InstanceId,
    moveset: String,
    rules: Fighter,
    /// The device's own tracks, by clip.
    own: HashMap<String, InstanceId>,
    /// Every attack clip and recovery clip of the moveset on this body.
    clips: Vec<String>,
    /// The attack the device shows: its track (its own while `waited` is
    /// some, else the server's) and its clip.
    playing: Option<Playing>,
    /// How much the fight clips move the hips and legs (as `Run::legs`).
    legs: f32,
}

struct Playing {
    track: InstanceId,
    clip: String,
    /// Seconds the device's own track has waited for the server's.
    waited: Option<f32>,
}

impl Guess {
    fn new(fighter: InstanceId, moveset: &str) -> Guess {
        Guess {
            fighter,
            moveset: moveset.to_owned(),
            rules: varied(Fighter::new(moveset_named(moveset)), fighter),
            own: HashMap::new(),
            clips: Vec::new(),
            playing: None,
            legs: 1.0,
        }
    }

    /// Whether the guess has the fighter busy (for `combat_weight`).
    pub(super) fn busy(&self) -> Option<InstanceId> {
        (self.rules.phase != Phase::Ready).then_some(self.fighter)
    }

    /// Takes back the device's own track, if it shows one.
    fn take_back(&mut self, world: &mut World, fade: f32) {
        if let Some(Playing {
            track,
            waited: Some(_),
            ..
        }) = self.playing.take()
        {
            stop_track(world, track, fade);
        }
    }

    /// Plays `clip` on the device's own track from its start.
    fn play_own(
        &mut self,
        world: &mut World,
        animator: InstanceId,
        clip: &str,
        speed: f32,
    ) -> Option<InstanceId> {
        let track = match self.own.get(clip) {
            Some(&track) if world.animation_track(track).is_some() => track,
            _ => {
                let animation = world.create(ClassName::Animation).ok()?;
                let name = clip
                    .rsplit('/')
                    .next()
                    .unwrap_or(clip)
                    .trim_end_matches(".anim.json");
                let _ = world.set_name(animation, name);
                let _ = world.set_property(animation, "Clip", Value::String(clip.to_owned()));
                let _ = world.set_parent(animation, Some(animator));
                let track = world.load_animation(animator, animation)?;
                self.own.insert(clip.to_owned(), track);
                track
            }
        };
        let order = world.animator_mut(animator)?.start_order();
        let state = world.animation_track_mut(track)?;
        state.playing = true;
        state.stopping = false;
        state.time = 0.0;
        state.speed = f64::from(speed);
        state.target_weight = 1.0;
        state.fade = f64::from(FADE_IN);
        state.order = order;
        state.lower_body = f64::from(self.legs);
        Some(track)
    }

    /// The server's newest attack track on `animator`, started after the
    /// device's own `ours`: its ID and clip.
    fn server_track(
        &self,
        world: &World,
        animator: InstanceId,
        ours: InstanceId,
    ) -> Option<(InstanceId, String)> {
        let after = world.animation_track(ours).map_or(0, |state| state.order);
        world
            .animator(animator)?
            .tracks
            .iter()
            .filter(|track| !track.is_local())
            .filter_map(|&track| {
                let state = world.animation_track(track)?;
                if !state.playing || state.stopping || state.order <= after {
                    return None;
                }
                let clip = clip_of_track(world, track)?;
                self.clips
                    .contains(&clip)
                    .then_some((track, clip, state.order))
            })
            .max_by_key(|&(_, _, order)| order)
            .map(|(track, clip, _)| (track, clip))
    }

    /// Hands the attack over from the device's own track to the server's
    /// (`same`: the same clip, carried on where the device's own was), or
    /// lets the server's other attack take over.
    fn hand_over(&mut self, world: &mut World, server: InstanceId, clip: String) {
        let Some(Playing {
            track: own,
            clip: guessed,
            waited: Some(_),
        }) = self.playing.take()
        else {
            return;
        };
        if guessed == clip {
            let reached = world
                .animation_track(own)
                .map(|state| (state.time, state.weight));
            if let Some((time, weight)) = reached
                && let Some(state) = world.animation_track_mut(server)
            {
                state.time = time;
                state.weight = state.weight.max(weight);
            }
            if let Some(state) = world.animation_track_mut(own) {
                state.playing = false;
                state.stopping = true;
                state.weight = 0.0;
                state.target_weight = 0.0;
                state.fade = 0.0;
            }
        } else {
            // The server chose another attack (the guess was off): its
            // track plays over the device's, which fades.
            stop_track(world, own, FADE_IN);
            self.rules.phase = Phase::Ready;
        }
        self.playing = Some(Playing {
            track: server,
            clip,
            waited: None,
        });
    }
}

/// The clip an AnimationTrack's Animation plays.
fn clip_of_track(world: &World, track: InstanceId) -> Option<String> {
    let animation = world.animation_track(track)?.animation;
    world
        .get(animation)?
        .property("Clip")?
        .as_str()
        .map(str::to_owned)
}

impl State {
    /// A following device's step for its own character's Fighter: the
    /// presses it just sent (`asks`) start their attacks here at once.
    pub(super) fn predict(
        &mut self,
        world: &mut World,
        assets: &Assets,
        controllers: &Controllers,
        mine: Option<InstanceId>,
        asks: &[(InstanceId, Ask)],
        seconds: f32,
    ) {
        let found = mine.and_then(|holder| {
            let fighter = fighter_in(world, holder).filter(|&f| flag(world, f, "Enabled"))?;
            let me = Character::of(world, holder).filter(|me| me.alive(world))?;
            Some((fighter, me))
        });
        let Some((fighter, me)) = found else {
            if let Some(mut guess) = self.guess.take() {
                guess.take_back(world, FADE_OUT);
            }
            return;
        };
        let Some(animator) = me.animator else {
            return;
        };
        let wanted = moveset_property(world, fighter);
        let mut guess = match self.guess.take() {
            Some(guess)
                if guess.fighter == fighter
                    && (guess.moveset == wanted || guess.rules.phase != Phase::Ready) =>
            {
                guess
            }
            old => {
                if let Some(mut old) = old {
                    old.take_back(world, FADE_OUT);
                }
                Guess::new(fighter, &wanted)
            }
        };
        let shown = world
            .get(fighter)
            .and_then(|f| f.property("State"))
            .and_then(Value::as_str)
            .unwrap_or("Ready")
            .to_owned();
        let movement = me.controller.and_then(|c| controllers.movement(c));
        let busy_moving = movement.is_some_and(|m| {
            m.kind.holds_on() || matches!(m.kind, MoveKind::Swim | MoveKind::Seated)
        });
        let held_off = matches!(shown.as_str(), "Stunned" | "Blocking");
        if held_off && guess.rules.phase != Phase::Ready {
            guess.rules.phase = Phase::Ready;
            guess.take_back(world, FADE_IN);
        }
        let mine: Vec<&Ask> = asks
            .iter()
            .filter(|(id, _)| *id == fighter)
            .map(|(_, ask)| ask)
            .collect();
        for ask in &mine {
            match ask {
                Ask::Block(held) => guess.rules.set_block(*held),
                _ if held_off || busy_moving => {}
                Ask::Attack(_) => guess.rules.press(Press::Attack),
                Ask::Heavy => guess.rules.press(Press::Heavy),
            }
        }
        let prepared = if mine.is_empty() && guess.rules.phase == Phase::Ready {
            HashMap::new()
        } else {
            self.prepare(world, assets, &guess.rules.moveset, &me)
        };
        if !prepared.is_empty() {
            guess.clips = prepared
                .values()
                .flat_map(|ready| {
                    std::iter::once(ready.clip.clone())
                        .chain(ready.recover.as_ref().map(|(clip, _)| clip.clone()))
                })
                .collect();
        }
        // The server's hit stop holds its track still: the guess holds too.
        let frozen = guess
            .playing
            .as_ref()
            .filter(|playing| playing.waited.is_none())
            .and_then(|playing| world.animation_track(playing.track))
            .is_some_and(|state| state.playing && state.speed == 0.0);
        if frozen {
            guess.rules.freeze(seconds);
        }
        let timing = |attack: &Attack| prepared.get(&attack.name).map(Prepared::timing);
        for event in guess.rules.step(seconds, &timing) {
            match event {
                FighterEvent::Started { attack } => {
                    guess.take_back(world, FADE_IN);
                    let speed = guess.rules.attack().map_or(1.0, |a| a.speed) * guess.rules.pace;
                    if let Some(ready) = prepared.get(&attack)
                        && let Some(track) = guess.play_own(world, animator, &ready.clip, speed)
                    {
                        guess.playing = Some(Playing {
                            track,
                            clip: ready.clip.clone(),
                            waited: Some(0.0),
                        });
                    }
                }
                FighterEvent::Ended { .. } => {
                    guess.take_back(world, FADE_OUT);
                    guess.playing = None;
                }
                _ => {}
            }
        }
        // The server's track takes over once it's here.
        if let Some(Playing {
            track,
            waited: Some(waited),
            ..
        }) = &mut guess.playing
        {
            let ours = *track;
            *waited += seconds;
            let late = *waited > WAIT;
            if let Some((server, clip)) = guess.server_track(world, animator, ours) {
                guess.hand_over(world, server, clip);
            } else if late {
                guess.take_back(world, FADE_OUT);
                guess.rules.phase = Phase::Ready;
            }
        }
        // The legs: the walk's while the player walks.
        let walk = me
            .controller
            .and_then(|c| controllers.intent(c))
            .map_or(0.0, |intent| intent.velocity.x.hypot(intent.velocity.z));
        let step = LEGS_RATE * seconds;
        let target = if walk > WALKING { 0.0 } else { 1.0 };
        guess.legs += (target - guess.legs).clamp(-step, step);
        let fight_tracks: Vec<InstanceId> = world
            .animator(animator)
            .map(|state| state.tracks.clone())
            .unwrap_or_default()
            .into_iter()
            .filter(|&track| {
                world
                    .animation_track(track)
                    .is_some_and(|state| state.playing || state.stopping)
                    && clip_of_track(world, track).is_some_and(|clip| guess.clips.contains(&clip))
            })
            .collect();
        for track in fight_tracks {
            if let Some(state) = world.animation_track_mut(track) {
                state.lower_body = f64::from(guess.legs);
            }
        }
        self.guess = Some(guess);
    }
}
