//! What every screen adds to the game's own UI, so the player and editor
//! Play always match. The ProximityPrompts go beneath the game's Screens,
//! because they belong to the 3D world (a shop window opened beside a
//! prompt covers it). The hotbar, the ability bar, the quest tracker and
//! dialogue box, the leaderboard and the chat window go over them, in that
//! order, then the captions. While a cutscene plays only the dialogue box
//! and captions are drawn.

use axcenity_core::ability::AbilitySlot;
use axcenity_core::dialogue::{DialogueView, QuestView};
use axcenity_core::{InstanceId, World};
use axcenity_render::{Camera, UiDrawItem};

use crate::{
    PromptView, Stylesheet, ability_bar_items, caption_items, chat_items, dialogue_box_items,
    hotbar_items, leaderboard_items, prompt_items, quest_tracker_items,
};

/// One chat line: who said it (`None` for a system message) and what.
pub type ChatLine = (Option<String>, String);

/// What the overlays show, as the host gathered it this frame.
pub struct OverlayView<'a> {
    /// The player character's Inventory, whose hotbar is drawn.
    pub inventory: Option<InstanceId>,
    pub abilities: &'a [AbilitySlot],
    pub quests: &'a [QuestView],
    pub dialogue: Option<&'a DialogueView>,
    /// False while Tab has hidden the leaderboard.
    pub leaderboard: bool,
    /// The chat window's lines and the line being typed. `None` where the
    /// chat isn't drawn.
    pub chat: Option<(&'a [ChatLine], Option<&'a str>)>,
    pub prompts: &'a [PromptView],
    /// The game menu is open (`GuiService.MenuIsOpen`): nothing is drawn,
    /// so the menu isn't covered.
    pub menu_open: bool,
    /// A Sequence with `LockPlayerInput` plays (a cutscene,
    /// `ScriptRuntime::input_locked`): only the dialogue box is drawn, so
    /// no HUD widget or prompt is in the shot.
    pub cutscene: bool,
    /// The captions shown, nearest first (`core::sound::captions`), and
    /// the boxes the touch controls cover, which they keep clear of
    /// (`TouchControls::covered`).
    pub captions: &'a [String],
    pub touch_covered: &'a [[f32; 4]],
}

/// Adds the overlays to `ui`, the game's own UI draw items (bottom first):
/// the prompts beneath them, the rest over them.
pub fn add_overlays(
    ui: &mut Vec<UiDrawItem>,
    world: &World,
    view: &OverlayView,
    stylesheets: &[Stylesheet],
    camera: &Camera,
    width: u32,
    height: u32,
) {
    if view.menu_open {
        return;
    }
    let scale = world.ui_settings().text_scale as f32;
    let captions = caption_items(view.captions, scale, view.touch_covered, width, height);
    if view.cutscene {
        if let Some(dialogue) = view.dialogue {
            ui.extend(dialogue_box_items(
                world,
                dialogue,
                stylesheets,
                width,
                height,
            ));
        }
        ui.extend(captions);
        return;
    }
    let prompts = prompt_items(world, view.prompts, stylesheets, camera, width, height);
    ui.splice(0..0, prompts);
    ui.extend(top_items(world, view, stylesheets, width, height));
    ui.extend(captions);
}

/// The overlays drawn over the game's Screens, bottom first.
fn top_items(
    world: &World,
    view: &OverlayView,
    stylesheets: &[Stylesheet],
    width: u32,
    height: u32,
) -> Vec<UiDrawItem> {
    let mut items = Vec::new();
    if let Some(inventory) = view.inventory {
        items.extend(hotbar_items(world, inventory, stylesheets, width, height));
    }
    items.extend(ability_bar_items(
        world,
        view.abilities,
        stylesheets,
        width,
        height,
    ));
    items.extend(quest_tracker_items(
        world,
        view.quests,
        stylesheets,
        width,
        height,
    ));
    if let Some(dialogue) = view.dialogue {
        items.extend(dialogue_box_items(
            world,
            dialogue,
            stylesheets,
            width,
            height,
        ));
    }
    if view.leaderboard {
        items.extend(leaderboard_items(world, stylesheets, width, height));
    }
    if let Some((lines, typing)) = view.chat {
        items.extend(chat_items(world, lines, typing, stylesheets, width, height));
    }
    items
}
