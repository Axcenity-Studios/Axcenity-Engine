---
description: The UI kit's theme presets and ready-made components (buttons, cards, modals, tabs, menus, badges, alerts, progress bars and more), each a CSS class with tones, fills and sizes.
icon: palette
---

# UI kit: themes and components

The UI kit is a set of ready-made looks for game UI. Give a ScreenGui (or any Frame) a **Theme**, then give elements inside it a component class such as `btn primary`, and they're drawn in that theme. Change the Theme and everything restyles at once, in the editor or from a script.

Nothing changes for UI without a Theme, and your own CSS always wins over the kit, so you can use as much or as little of it as you like.

## Themes

Set `ScreenGui.Theme` (or `Frame.Theme`, `ScrollingFrame.Theme`, `BillboardGui.Theme`) to one of the built-in presets:

| Theme | What it's like |
|---|---|
| Axcenity | Charcoal and blue, like the editor |
| Daylight | Bright and clean, white cards on soft grey |
| Midnight | Deep navy with violet and neon touches |
| Ember | Warm charcoal, fire orange, bold condensed type |
| Forest | Moss and pine greens with golden accents |
| Ocean | Deep teal water with coral highlights |
| Candy | Pastel pinks, round and playful |
| Arcade | Neon on black, square pixel corners |
| Parchment | Old paper and ink, for fantasy and story games |
| Terminal | Green phosphor on black, monospaced |
| Frost | Icy blues and white, calm and airy |
| Royal | Purple and gold, rich and regal |

A Theme on a Frame inside a themed ScreenGui themes only that Frame and what's inside it, so one panel can stand out.

```lua
local gui = script.Parent
gui.Theme = "Midnight"

-- A settings toggle that switches to a light look.
gui.DarkMode.ValueChanged:Connect(function(on)
	gui.Theme = if on then "Midnight" else "Daylight"
end)
```

## Components

The quickest way in is the UI Designer's **Components** list: switch the top of its left panel from Elements to Components. Pick a **Theme** for the ScreenGui (each shows its colours), a **tone** and a **size**, then drag a component onto the artboard or click it to add it to the selected frame: a button, an alert, a card with its title and buttons, a modal, tabs, a menu, a loading bar and more. Its parts have names (a card's `Title`, `Body` and `Actions.Primary`), so scripts can find them. If the ScreenGui has no Theme yet, it gets the Axcenity theme at the same time. Each is one undo step.

A component is a class on an ordinary element. Add modifiers in the same `Class`, separated by spaces: `btn primary lg pill` is a large, round primary button. The element's `Size` still decides how big it is.

| Component | Element | Classes |
|---|---|---|
| Button | TextButton | `btn`; fills `soft`, `outline`, `ghost`, `link`; sizes `xs`, `sm`, `lg`, `xl`; shapes `pill`, `circle`, `square`, `wide`, `block`; `glow` |
| Badge | TextLabel | `badge`; `soft`, `outline`, `ghost`; `xs`, `sm`, `lg` |
| Status dot | Frame | `dot` |
| Alert | Frame or TextLabel | `alert` (info unless toned); `solid`, `outline`; inside: `alert-icon`, `alert-title`, `alert-text` |
| Card | Frame | `card`; `flat`, `bordered`, `raised`, `glass`, `compact`, `tinted`, `solid`; inside: `card-image`, `card-title`, `card-text`, `card-actions` |
| Modal | Frame over the screen | `modal` (the dimmed backdrop), with a `modal-box` holding `modal-title`, `modal-text` and `modal-actions` |
| Tabs | Frame of TextButtons | `tabs` with a `tab` each; the shown one also has `active`; `pills`, `line` |
| Menu | Frame of TextButtons | `menu`; `horizontal`; inside: `menu-title`, `menu-item` (`active`) |
| Navbar | Frame | `navbar` |
| Breadcrumbs | Frame | `breadcrumbs` with `crumb` buttons (`active`) and `crumb-sep` labels |
| List | Frame of Frames | `list` with a `list-row` each (`active`) |
| Avatar | ImageLabel, or TextLabel with initials | `avatar` (`circle`, `ring`), `avatar-text` |
| Steps | Frame | `steps` with `step` labels (`current`, `done`) and `step-line` frames between them (`done`) |
| Stat | Frame of labels | `stat` with `stat-title`, `stat-value`, `stat-desc` |
| Text box | TextBox | `field`; `ghost`, `line`, `invalid`; `sm`, `lg` |
| Dropdown | Dropdown | `select`; `sm`, `lg` |
| Switch, checkbox, radio | Toggle | `switch` (Style Switch), `checkbox` or `radio` (Style Checkbox) |
| Range | Slider | `range`; `sm`, `lg` |
| Progress | ProgressBar | `progress`; `soft`, `glow`, `gradient`, `thin`, `thick`, `bare`. Set `Shape` to `Ring` for a circle and `Indeterminate` for a spinner |
| Key | TextLabel | `kbd` |
| Divider, skeleton | Frame | `divider`, `skeleton` |
| Chat bubble | TextLabel | `chat-bubble`; `mine` |
| Rating | TextButtons showing ★ | `star`; `on` |
| Toasts | Frame | `toast` (a column of alerts) |
| Collapse | Frame | `collapse` with a `collapse-title` button and `collapse-content` |

Text and surfaces: `text`, `muted`, `title`, `heading`, `caption`, `mono`, `ink` (the tone's colour), `surface`, `surface-2`, `surface-3`, `rounded`, `round`, `shadow`, `shadow-lg`, `glass`. Tooltips in a themed UI take the theme too.

## Progress that updates itself

A ProgressBar can follow work by itself, so a loading screen or a quest bar needs no code to move it. `Track` returns a tracker: tell it what's done and every bar following it moves, with its label saying the step and how far.

```lua
local loading = script.Parent.Loading
local tracker = loading.Bar:Track({"Map", "Sounds", "Players"}, loading.Status)

-- Each step's function runs in turn; the bar moves after each one,
-- and the label reads "Sounds… 33%", then "Done".
local ok, why = tracker:Run({
	{"Map", function() task.wait(1) end},
	{"Sounds", function() task.wait(0.5) end},
	{"Players", function() task.wait(0.5) end},
})
if ok then
	loading.Visible = false
end
```

Without a list of steps, the bar shows its loading animation until the tracker knows the total: `tracker:Set(3, 10)`. Call `tracker:Advance()`, `tracker:Begin("Sounds")`, `tracker:Complete()` or `tracker:Fail("No connection")` from anywhere in your code, and listen with `tracker.Changed`, `tracker.Completed` and `tracker.Failed`. Pass the same tracker to a second bar's `Track` and both follow it.

Two more ways to drive a bar:

- `bar:Bind(instance, "Property", "MaxProperty")` keeps it showing a number: `bar:Bind(humanoid, "Health", "MaxHealth")`.
- `bar:Watch(event, count)` fills a step each time an event fires: `bar:Watch(coinCollected.OnClientEvent, 10)`.

`bar:Unbind()` stops it following anything. In the UI Designer, a ProgressBar's **Code & animation** section has **Track steps** and **Show health** buttons that write this code into the ScreenGui's script for you. To refer to any element from a script, copy its path from the same section; components inserted from the Designer have named parts (a card's `Title`, `Body` and `Actions.Primary`), and the script editor completes those names as you type.

## Tones

`primary`, `secondary`, `accent`, `neutral`, `info`, `success`, `warning` and `danger` colour a component: `btn danger`, `badge success soft`, `alert warning`. Buttons and badges are neutral and alerts are info until you give them a tone. Other components take the tone of the nearest element around them that has one, so `steps success` colours every step in it, and `card tinted accent` tints a card.

Scripts can change classes to show state, for example marking the tab that's open:

```lua
local tabs = script.Parent.Tabs

local function open(chosen)
	for _, tab in tabs:GetChildren() do
		tab.Class = if tab == chosen then "tab active" else "tab"
	end
end

for _, tab in tabs:GetChildren() do
	tab.Activated:Connect(function()
		open(tab)
	end)
end
```

## Your own theme

A Theme that isn't a preset names your own CSS rule: `Theme = "Night Sky"` uses `.theme-night-sky`. It starts from the Axcenity theme, so set only the variables you want to change:

```css
.theme-night-sky {
    --ax-primary: #4f7cff;
    --ax-primary-hover: #6b91ff;
    --ax-base-1: #10162b;
    --ax-base-2: #0b1020;
    --ax-text: #e8edff;
    --ax-font: "Poppins";
    --ax-radius-field: 999px;
}
```

To change a component everywhere, write a rule for its class (`.btn { font-weight: 800; }`); to change one element, use its `Id`. Both beat the kit.

The variables a theme sets:

| Variable | What it is |
|---|---|
| `--ax-font`, `--ax-font-display` | Body text and titles |
| `--ax-base-1`, `--ax-base-2`, `--ax-base-3` | Cards and boxes, insets and fields, tracks and lines |
| `--ax-text`, `--ax-muted`, `--ax-border` | Text, quieter text, and borders |
| `--ax-glass`, `--ax-backdrop` | See-through cards, and the dimming behind a modal |
| `--ax-shadow`, `--ax-shadow-lg` | Shadows |
| `--ax-radius-box`, `--ax-radius-field`, `--ax-radius-chip` | Corners of cards, of buttons and fields, and of badges |
| `--ax-border-width`, `--ax-focus` | Border width, and the ring round a focused control |
| `--ax-primary` and the other tones | Each tone, with `-hover`, `-soft`, `-soft-hover`, `-text` (text on it) and `-ink` (it as text) |

See [UI](ui.md) for the CSS the engine reads.
