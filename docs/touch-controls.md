# Touch controls

On a phone or tablet a game has no keyboard, mouse or controller, so the
player draws on-screen controls over it: a movement stick and buttons
bound to the input map's actions. Every game gets them with no setup; its
maker can change them; each player can move, size and hide them.

Code: `core::touch` (the layout), `ui::touch_controls` (`TouchControls`:
fingers, drawing, edit mode), `project::touch_controls`
(`touch_controls.json`), `player`'s `touch.rs` and `PlayerInput::push` /
`press_touch_controls` (`input.rs`), and `App::process_touches` /
`step_touch_controls` (`lib.rs`).

## When they show

- On Android and iOS builds, always (`player::touch::TOUCH_DEVICE`), and in a
  web page on a phone or tablet (no mouse: `(pointer: coarse)`; the web host
  calls `axcenity_player::set_touch_screen`, read by `touch::touch_screen`).
- On a computer once its touch screen is touched, or with
  `axcenity-player --touch` (or `AXCENITY_MOUSE_AS_TOUCH=1`), which also
  makes the left mouse button finger 0, to try a phone game on desktop.
- Not while the game menu is open (`GuiService.MenuIsOpen`), a cutscene
  locks input, a TextBox or the chat bar is typed in, in a VR headset, or
  when a LocalScript sets `GuiService.TouchControlsEnabled = false` (a game
  that draws its own).

`InputService.TouchEnabled` is true when they're on; `KeyboardEnabled`
and `MouseEnabled` are false on a phone or tablet. A game without a menu
of its own gets the built-in game menu on a touch screen (a phone has no
Escape key), as it does in a headset.

## The default layout

`TouchLayout::default_for(input map)`: the `Move` stick bottom left; Jump
bottom right with Crouch and Run (a toggle) beside it; Use (`Interact`)
while a ProximityPrompt shows; Fire (`Primary`), Aim (`Secondary`) and
Drop while a Tool is in hand. A control whose action the game's input map
doesn't have is left out. A finger anywhere else turns the camera, as the
mouse does (scaled to the screen, so the same share of the screen turns as
far on any screen), unless a script holds the camera.

Places and sizes are in short sides (the screen's shorter edge is 1),
measured from a corner, inside the phone's safe area
(`TouchControls::set_safe_area`, called by the Android and iOS hosts), so a
layout looks the same on any screen.

## What a held control does

The stick and buttons are the touch controls' own controller,
`core::touch::TOUCH_PAD` (number 255): a stick pushes its action's
controller stick (`Thumbstick1` for `Move`), a button holds its action's
first controller button (`ButtonA` for Jump), or its first key when it has
none. So the built-in character controllers, ProximityPrompts and every
action read them through the input map, with the player's rebinds. Scripts
hear those presses as controller input with `UserInputType.None` (never as
`Gamepad1`: the touch pad isn't a connected controller, and prompts don't
switch to controller labels for it).

A finger on a control is that control's until it lifts, and scripts hear
it with `gameProcessedEvent` true. A camera finger is the game's (false).

## Fingers and the game's GUI

`App::process_touches` takes each frame's fingers in order. A finger that
lands on the game's GUI (a button, TextBox, Slider, Toggle, Dropdown or
ScrollingFrame) while no other finger is there is the mouse on it until it
lifts: it presses, drags and clicks as the left button does, and its touch
events are processed. Every other finger goes to the touch controls, then
the game. **Limitation:** one finger at a time works the GUI.

## A game's own controls: `touch_controls.json`

Optional, in the project folder (built games include it). Each entry
changes the default control of its `name` or adds a new one (a new one
needs `corner` and `offset`); `"remove": true` takes a default away;
`"replace": true` starts from no controls.

```json
{
  "opacity": 0.7,
  "controls": [
    { "name": "Jump", "label": "Hop", "size": 0.26 },
    { "name": "Crouch", "remove": true },
    { "name": "Dash", "action": "Dash", "label": "Dash",
      "corner": "bottom-right", "offset": [0.45, 0.45], "size": 0.14 }
  ]
}
```

Fields: `kind` (`button` or `stick`), `action`, `label`, `corner`
(`top-left`, `top-right`, `bottom-left`, `bottom-right`), `offset` (two
numbers, from the corner in), `size` (0.08 to 0.6), `show` (`always`,
`tool`, `prompt`), `toggle`, `visible`. A damaged file is a load problem,
and the defaults are used.

Scripts add buttons too: `ActionService:BindAction(name, handler, true,
...)` gives the action a touch button (in a column down the right edge,
text from `ActionService:SetTitle`), whose presses call the handler with a
Touch InputObject, Begin and End.

## The player's own layout

`GuiService:EditTouchControls()` (the game menu's Controls page has a
"Touch controls: Edit layout" row on a touch screen) opens the edit mode:
every control shows, a touched one is chosen and dragged, a second finger
pinches it, and the toolbar has Smaller, Bigger, Hide/Show, Fainter,
Bolder, Reset (the game's layout) and Done. Done keeps the changes in
`touch_controls.json` in the game's player data folder (beside
`graphics.json`), by control name, so a game update that adds or removes
controls keeps the rest.

## Pictures

`AXCENITY_SHOTS=folder cargo test -p axcenity-player write_touch_controls_shots -- --ignored`
draws them over the character sample on a 20:9 screen (needs a GPU, or
`mesa-vulkan-drivers` in the cloud).
