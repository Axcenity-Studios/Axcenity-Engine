//! Each player after the first is told apart as they spawn: a character
//! still in the default navy shirt is put in a plain shirt of their own
//! colour (`axcenity_avatar::looks`), by changing the AvatarLook kept in
//! its Avatar, which every device then applies ([`crate::description`]'s
//! sync). The first player, a player on a Team (their team's look wins)
//! and a character not in just the default outfit (a player's own saved
//! character, clothes the developer picked) keep their look.

use axcenity_core::{ClassName, InstanceId, Value, World};
use axcenity_script::ScriptRuntime;

use crate::description;

/// The attribute that marks a character already looked at, so a player's
/// later change to its look isn't undone.
const TOLD_APART: &str = "ToldApart";

/// Frame step on the server, after characters spawn (in `step_health`).
pub fn step_server(runtime: &ScriptRuntime, world: &mut World) {
    if runtime.is_client_only() {
        return;
    }
    let players: Vec<InstanceId> = world
        .get(world.players())
        .map(|service| service.children().to_vec())
        .unwrap_or_default()
        .into_iter()
        .filter(|&id| {
            world
                .get(id)
                .is_some_and(|p| p.class() == ClassName::Player)
        })
        .collect();
    let mut library = None;
    for (n, player) in players.into_iter().enumerate().skip(1) {
        // A player on a team looks like their team.
        let on_a_team = world
            .get(player)
            .and_then(|player| player.property("Team"))
            .is_some_and(|team| matches!(team, Value::Instance(Some(_))));
        if on_a_team {
            continue;
        }
        let Some(character) = world
            .get(player)
            .and_then(|player| player.property("Character"))
            .and_then(|value| match value {
                Value::Instance(id) => *id,
                _ => None,
            })
            .filter(|&id| world.contains(id))
        else {
            continue;
        };
        if world
            .get(character)
            .is_some_and(|model| model.attribute(TOLD_APART).is_some())
        {
            continue;
        }
        let _ = world.set_attribute(character, TOLD_APART, Some(Value::Bool(true)));
        let Some(look) = description::applied_instance(world, character) else {
            continue;
        };
        let library = library.get_or_insert_with(|| description::library(&runtime.assets()));
        let Ok(mut worn) = description::description_of(world, look, library) else {
            continue;
        };
        let colour = axcenity_avatar::looks::player_colour(n - 1);
        if axcenity_avatar::looks::wear_plain_top(&mut worn, library, colour) {
            description::write_description(world, look, &worn);
        }
    }
}
