---
date: 2026-12-31
---
- **Game screens out of the way while building** (the first-game walk, stumble 10). With an element of a Screen selected, the Scene View draws only that Screen (`EditorApp::game_screen_alone`, new `UiInteraction::set_only`), so the Win or Lose settings left selected after Stop no longer show the title card. While editing, `UiInteraction::set_covered_edges` lays every ScreenGui out below the Scene bar (whatever its `ScreenInsets`; the wider of that and the device's safe insets wins).
