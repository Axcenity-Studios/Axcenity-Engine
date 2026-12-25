---
date: 2026-12-24
history: Message boards and radar speed trailers: LED message signs showing one message or two in turn, and speed displays that flash over the limit
pages: Engine-Systems/Splines-and-Procedural
by: Claude
---
- **WorkZoneDevice** gains `MessageBoard` and `SpeedTrailer` (`procedural/src/signals/work_zone.rs`), on the arrow board's trailer and frame (`add_trailer`, `add_panel`, `add_frame`). A message board is a 130 × 76 in panel, its bottom 7 ft up, of three lines of eight 18 in characters in 5 × 7 amber LEDs (`glyph`, `led_matrix`, `led_model`): `Message` (lines split at `|`), and `SecondMessage` shown in turn every 2.5 s (`Pattern::Alternate`). A speed trailer carries SPEED LIMIT (`SpeedLimit`) over YOUR SPEED over a two-digit LED display of `ShownSpeed`, which flashes over the limit; 0 shows nothing. Each LED face is a MeshPart (`Message`, `SpeedDisplay`) switched between two pictures' models by `Generators::run_signals`. Details: `docs/editor/traffic-control.md`.
