---
title: UI
type: system
status: current
implementation: implemented
crates: [ui]
source: [crates/ui/src/lib.rs, crates/ui/src/style.rs, crates/ui/src/kit.rs, crates/script/src/progress.rs, crates/ui/src/css.rs, crates/ui/src/paint.rs, crates/ui/src/interact.rs, crates/ui/src/widget.rs, crates/ui/src/transition.rs, crates/ui/src/scroll.rs, crates/ui/src/gamepad.rs, crates/ui/src/loading.rs, crates/ui/src/accessibility.rs]
docs: [docs/ui.md, crates/ui/CLAUDE.md, docs/scripting/ui-graphs.md]
verified: 2026-11-11
verified_commit: 19c7179d
tags: [system/ui]
---

# UI

> [!summary]
> Game UI is **Instances** (`ScreenGui`, `Frame`, `TextLabel`, `TextButton`, `ImageLabel`, `TextBox`, `PageLayout`, `Table`, `ScrollingFrame`, `Slider`, `Toggle`, `Dropdown`, `ProgressBar`, `BillboardGui`) styled by **CSS** stylesheets and laid out with **taffy** (flex and absolute; `UDim2` scale plus offset). `ui` turns them into screen-space draw items in the `DrawList` (text shaped by glyphon in `render`), handles hover, press, focus (keyboard and controller via `gilrs`), scrolling, widgets, transitions, rich text, rotation, safe areas, localization and accessibility settings, and draws the built-in hotbar, prompts, ability bar, dialogue box, leaderboard and chat. The **UI kit** (`kit.rs`) adds theme presets (`Theme` on ScreenGui, BillboardGui, Frame and ScrollingFrame) and ready-made component classes (`btn primary`, `card`, `tabs`, `progress`…) as a built-in stylesheet that applies only inside a themed element. A ProgressBar can be a ring (`Shape`) and a loading animation (`Indeterminate`), timed by the UI's own clock, and scripts make it follow work by itself (`bar:Track`, `Bind`, `Watch`: `script/src/progress.rs`). **Implemented.** The editor's own UI is egui, not this.

## Execution flow

```mermaid
flowchart LR
  W[(UI Instances)] --> SC["StyleCache (M14):<br/>matched rules per element, one frame"]
  CSS[ui/*.css parsed at load] --> SC
  SC --> T["taffy layout<br/>(one TaffyTree per thread, reused)"]
  T --> P1["pass 1: nothing hovered → hit test"]
  P1 --> P2["pass 2: :hover/:active rematched for<br/>hovered subtrees only"]
  P2 --> PAINT[paint: boxes, text, images, widgets]
  PAINT --> DL[DrawList UI items]
  IN[pointer, keys, gamepad] --> UI[UiInteraction] --> P1
  UI --> EV[UiEvents → ScriptRuntime]
```

- Hosts keep one `UiInteraction`. Layout happens in the player's `draw.ui` / draw-list build and in the editor viewport; editor Play reuses the hit-test layout as `layout`'s first pass (`hit_layout`).
- Siblings lay out in tree order and draw in `z_order`; `Rotation` turns after layout; `ScrollingFrame` and `overflow` clip.
- **The default game menu** (2026-11-30) is not engine code: it's UI Instances in the templates (`GameMenu` prefab, `menu.css`, `GameMenu.client.lua`; `docs/project/templates.md`). The engine's part is `GuiService.MenuIsOpen` (free cursor, character held, input processed, overlays not drawn: `OverlayView::menu_open`) and `GuiService:LeaveGame()`. Settings rows bind by name, so developers add or remove settings in the UI Designer without code.
- **Where the overlays go** (2026-12-20, `ui::add_overlays`): InteractPrompts beneath the game's own Screens, since they belong to the 3D world (a shop window opened beside a prompt covers it); the hotbar, ability bar, quest tracker, dialogue box, leaderboard and chat over them. While a Sequence with `LockPlayerInput` plays (`OverlayView::cutscene`, `GuiService.CutsceneIsPlaying`) only the dialogue box is drawn.
- **Touch controls** (2026-12-22, `ui::TouchControls`, layout in `core::touch`; `docs/touch-controls.md`): on a touch screen the player draws a stick and buttons over everything, after the overlays (`host_io::draw_ui`). They aren't UI Instances, so every game has them with no setup; a game changes them in `touch_controls.json` and players in an edit mode (`GuiService:EditTouchControls`). Fingers reach the game's GUI first (one at a time, as the mouse: `App::process_touches`), then the controls, then the game. A held control is the touch controls' own controller (`TOUCH_PAD`, 255) pressing its action's controller button, so everything reads it through the input map.
- **The HUD's defaults** (hotbar, ability bar, leaderboard, chat, dialogue box, quest tracker, prompts) come from one place, `ui/src/hud_look.rs`, matching the game menu's `menu.css`. Panels stay nearly opaque (alpha 0.94): the UI blends in linear light, so a lower alpha greys over a bright sky. The chat's input bar is its own part, `TextChatService::input`.

## Dependencies

`core`, `anim` (transition easing), `render` (draw types), `taffy`, `gilrs`.

## Performance

**Measured** (M14, cloud container, 500-element inventory, `bench_inventory_ui`): one layout pass 12.8–13.5 → 1.88–1.90 ms; a player frame's `UiInteraction::layout` 27.3–28.2 → 3.58–3.66 ms; editor Play 53.4–55.8 → 3.60–3.69 ms. The cascade had been 88% of the frame; editor Play laid UI out four times. What's left: painting (CSS values resolved from strings each read), taffy, transitions. Nothing is kept between frames; a retained layout is the next step if a game needs it.

**UI kit** (2026-11-30, same bench with the ScreenGui themed, so all 500 elements are matched against the kit too): a player frame 3.0–3.2 ms with or without a Theme, after indexing the kit's rules by class (`style::KitIndex`); matching every kit rule against every element had doubled it (6.5 ms).

## Testing

106 tests; `cargo test -p axcenity-ui --release --test bench_inventory_ui -- --ignored --nocapture` for the benchmark; `crates/samples/projects/css`, `ui`, `rich-text`, `accessibility` render in `every_example_renders`.

## Development guidance

- Stylesheets nest SCSS-style (`&:hover` inside `#play`); `parse_stylesheet` flattens them, so code reading `Stylesheet` rules sees `#play:hover` either way. Code writing a rule for a state or part should nest it with `Stylesheet::nest_point` + `style_panel::add_nested_rule`, and add declarations at `Stylesheet::declarations_end` (above the nested rules), not `rule_end`.
- Resolve styles through `resolve_styles` / `shared_styles` with the pass's `PseudoClasses`; never walk ancestors yourself.
- Text is inset by the element's CSS `padding` when it sets one, else 4 px (`paint::text_inset`); `flex-shrink` defaults to 1 as in CSS.
- Translucent panels blend in linear light: a 94% dark panel still shows ~25% of bright text behind it. Use solid panels where nothing should show through.
- Keep `render` free of Instances: `ui` produces draw data.
- The UI kit's rules cascade before the project's and only where `kit::applies` (a `Theme`, or an inherited `--ax-kit`); give every kit rule a class in its last part, or it lands in `KitIndex`'s always-tried list. `kit/themes.css` is generated by `scripts/ui-kit/themes.py`. Pictures of every theme: `write_ui_kit_shots` in the player crate (ignored test). Anything that moves by itself (an indeterminate ProgressBar) reads `PseudoClasses::time` and sets `UiLayout::animating`, so a host that only redraws on input keeps drawing; it must stand still under reduced motion.

## Related documentation

`docs/ui.md` (UI kit section), `documentation/reference/ui-kit.md`, `docs/scripting/ui-graphs.md`; [Blocks and graphs](Blocks-and-Graphs.md); [Specialized editors](../Editor/Specialized-Editors.md#ui-designer)
