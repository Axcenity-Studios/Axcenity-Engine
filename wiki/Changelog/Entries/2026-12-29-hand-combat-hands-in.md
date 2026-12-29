---
date: 2026-12-29
---
- **Hands in while getting up** (`docs/scripting/api-combat.md`, How a blow lands): a knocked-down fighter gets up with `BoxingGetUp` (`body_blows.py` v5), the library's `GetUp` with the hands brought in to the chest and the elbows bent as it comes up, so the stance's guard rises from the chest. Over `GetUp`, both forearms pointed straight ahead for about 0.15 s on the way into the guard. A state machine without `BoxingGetUp` still gets `GetUp`. The default character has 112 animations.
