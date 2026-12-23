---
date: 2026-12-23
history: Web player keeps its data folder in IndexedDB, wakes sound and the pointer lock on a click, and knows touch screens (browser plan W3)
pages: Roadmap/Known-Limitations
by: Claude
---
- **The web player in a real browser** (`platform` `fs.rs` `memory::keep`, `player-web`, `web/browser.js`): stage W3 of the browser plan. The data folder (saves, settings, the player's identity, not logs) is kept in IndexedDB per page folder and put back on the next visit; a hidden tab is the background (`Occluded`: the game waits and writes its saves); sound and the pointer lock are asked for again on the next click or key; a page on a coarse-pointer device is a touch screen (`axcenity_player::set_touch_screen`), so the touch controls show. Details: `docs/architecture/portability.md` (Web).
