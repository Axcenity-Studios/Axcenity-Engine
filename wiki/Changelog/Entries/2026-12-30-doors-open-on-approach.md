---
date: 2026-12-30
---
- **Doors can open as you walk up** (`DoorOpens` enum, `Opens` on PlanOpening and Mechanism, `gameplay/src/doors.rs` `Approach`). The game jobs walk found that a beginner's "door that opens when you walk up to it" needed a script. Now a door's Properties have Opens: When you press E or When you walk up. On the server, a "WhenNear" door opens when a player's character is within 8 units of its parts, closes 1 s after the last one leaves, and makes no prompt. Locked ones open for a key holder.
