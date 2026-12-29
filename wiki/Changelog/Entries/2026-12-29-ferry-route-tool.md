---
date: 2026-12-29
---
- **Ferry route in the Transit panel** (`editor` `app/transit_ferry.rs`, hooks in `transit_lines.rs`, `chrome/transport.rs`, `command_palette.rs`; `procedural` `ferry::placed::route_check`, `route_to`, `docked_at`): Transport ▸ Ferries ▸ Ferry route, New ferry route or the palette open the panel on a ferry in three cards like a line's (a ferry at a slip, click the far slip, Play). The Scene view draws its route on the water, blue if it can sail it, orange with a mark where it can't (land, too shallow, the far slip's ramp facing land), and a blocked ferry stays in its slip in a game with the same words from its generator. `docs/editor/ferries.md`.
