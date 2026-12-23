---
description: Screen UI with Screens, frames, text, buttons and widgets, the UI Designer, styling with CSS, event graphs, and UI in the 3D world.
icon: cursor
samples: [ui, buttons, css, ui-graph, settings]
---

# UI for your game

Game UI is made of Instances, like the rest of the world: a **Screen** is a layer drawn over the game, and the elements inside it are laid out in it.

## The elements

| Element | Use it for |
|---|---|
| Screen | A layer: a HUD, a menu, a pause screen. Turn one on and off with **Enabled**; **DisplayOrder** puts layers in front of each other. |
| Panel | A box that holds other elements. |
| Label | Text. |
| Button | A button with text, an image or both. Called **Button** on the toolbar. |
| Image | A picture. |
| TextInput | A field the player types in. |
| ScrollPanel | A box that scrolls its contents. |
| PageLayout | Pages (Panels) shown one at a time; set **CurrentPage** to switch. |
| Table | Children laid out in equal cells, **Columns** wide. |
| Slider, Toggle, Dropdown, ProgressBar | Ready-made widgets for settings and health bars. |
| Billboard | UI that floats over a part in the 3D world, such as a name tag. |

## The UI Designer

![Diagram of responsive Screen layout using Span2 (Scale fraction plus pixel Offset) and AnchorPoint presets for top-left HUDs, centered modals, and bottom-right buttons.](../images/ui-layout-udim2.png)

The **UI Designer** tab (beside the Scene) shows the selected Screen on an artboard the size of a screen; with none it offers **New Screen**. Drag elements from the palette, move and resize them with handles, and set **anchors** so they stay in a corner or stretch as the screen changes size. **Preview** shows the layout on other screens, from 4:3 desktops to phones. Drag guides out of the rulers to line things up, and select several elements to move or align them together. The inspector shows the selected element's position, its anchor and its style, and the **States** editor sets how a button looks when hovered, pressed or disabled.

The Scene shows your Screens in Play. While you build, it hides them so a HUD isn't in front of your level, except while you have a Screen or one of its elements selected. Turn on **Viewport > Game UI** to keep them showing.

## Styling with CSS

Give elements a **Class** or an **Id**, then style them from `.css` files in the project folder: colours, fonts, padding, borders, rounded corners, flex layout, transitions and `:hover` states. One stylesheet styles every screen, so changing a colour changes it everywhere. Properties also has a **Style (CSS)** section that shows and edits the rules that apply to the selected element. The **css** sample shows the supported rules.

```css
.primary {
  background-color: #2f6fed;
  color: white;
  border-radius: 6px;
  padding: 8px 16px;
}
.primary:hover {
  background-color: #4b84f0;
}
```

## Making buttons do something

Screens live in the World. Use a **ClientScript**, since UI runs on each player's side:

```lua
local gui = world.MainMenu
local start = gui.Buttons.Start
start.Activated:Connect(function()
	gui.Enabled = false
end)
```

Or, without code, switch the UI Designer to **Event Graph**: wire a button's click to nodes that switch pages, change text or set values. The graph compiles to an ordinary ClientScript. The **ui-graph** sample has one.

## Text for every language

Write text through the **string table** so the game can be translated: the UI Designer's **Strings** tab lists the languages and keys (such as `menu.play`) with a text for each language, and an element's **TextKey** picks a key. The **strings** sample shows how.

## Built-in game UI

Some UI comes with the engine and is styled with the same CSS: the hotbar for Tools, the leaderboard, chat, proximity prompts, dialogue boxes and the quest tracker. **Insert ▸ UI ▸ Health bar** adds a health bar that follows a Health with no script.

> **Known limits.** There's no UI drawn onto a part's surface yet: in the 3D world, use a Billboard. The CSS covers the common rules, not all of CSS.
