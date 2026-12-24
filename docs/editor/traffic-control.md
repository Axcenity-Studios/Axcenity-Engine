# Traffic control: road signs

Signs, signals and work zone devices for roads (Paul's sheet 3 of
2026-12-24). This file covers what exists now: the **RoadSign**. Signals
and work zone devices come next.

## RoadSign

Insert ▸ Gameplay ▸ Road Sign (beside Building) puts one in front of the camera, standing on
what the view looks at, its face turned toward the camera. It's a
generator (`procedural/src/signs.rs`, made by `Generators::update`): its
one MeshPart, `Sign` (`:runtime/sign<N>.glb`), is made again on every
device when a setting changes and is never saved. There's no Bake: the
faces are drawn in memory (an in-file texture would be lost by
`save_pieces`).

- **Box**: `Position`, `Orientation`, `Size` like a BuildingGenerator.
  The sign stands on the box's bottom; `Size.Y` is how high its top is
  (8.3 units: 7 ft to the bottom of a 30 in sign); `Size.X` scales its
  plates, 2.18 (30 in) being each sign's conventional size whatever its
  shape (`signs::CONVENTIONAL_WIDTH`). The face looks along -Z.
- **Sign** (`Enum.RoadSignKind`, 33 kinds, `signs/faces.rs`): regulatory
  R1-1 Stop, R1-2 Yield, R2-1 SpeedLimit, R5-1 DoNotEnter, R6-1 OneWay,
  R3-1/R3-2/R3-4 turn bans, R8-3 NoParking, R11-2 RoadClosed and
  Regulatory (your words); warning W1-1 Turn, W1-2 Curve, W1-8 Chevron,
  W3-1 StopAhead, W3-3 SignalAhead, W11-2 PedestrianCrossing, S1-1
  SchoolCrossing, W10-1 RailroadAhead and Warning; work zone (orange, 48
  in) W20-1, W21-1a Workers, W20-3, W20-4, W3-4, M4-10 Detour and
  WorkZone; guide D3-1 StreetName, M1-1 Interstate, M1-4 USRoute, M1-5
  StateRoute and Guide; R15-1 Crossbuck (RAILROAD and CROSSING, each word split either side of the crossing).
- **Text**: the speed, street, route number, or the lines of the "your
  words" kinds, split at `|` or a new line; empty gives the usual wording.
  Regulatory, warning and work zone words are capitals; street names are
  as typed. **CrossStreet** adds the upper blade, turned a quarter round.
  **Direction** flips arrows, curves, chevrons and walking figures.
- **Fluorescent** (default true): pedestrian and school signs in
  fluorescent yellow-green; false gives yellow, and the pedestrian sign
  becomes the older one with its walker on a crosswalk's lines.
- **Plaque** (`Enum.RoadSignPlaque`): AllWay (R1-3P), Ahead (W16-9P) or
  Text (`PlaqueText` in the sign family's colours), an inch under it.
- **Post** (`Enum.RoadSignPost`): UChannel (3 lb/ft, 3/8 in holes every
  inch, cut out of the web), SquareTube (2 in, 7/16 in holes on all four
  walls, in a 2.25 in ground sleeve), RoundPipe (2-3/8 in, the plates
  0.75 in off it in band clamps), Wood (4x4) or None. Street names sit in
  brackets on the post's top; others are bolted through their face
  (button heads and washers) on the post's line.
- **Reflectivity** (0 to 1, default 1) is the sheeting's
  retroreflection ([rendering/retroreflection.md](../rendering/retroreflection.md)).

## How a face is drawn

`signs/canvas.rs` draws in the sign book's inches round the face's
middle (X right, Y up as the reader sees it): outlines filled with
`ab_glyph_rasterizer` (solids and holes wound opposite ways, overlaps
add), rounded and inset convex outlines for borders, strokes, arrows,
and words in Overpass Bold (OFL, `assets/fonts/Overpass-Bold.ttf`)
squeezed narrower when a line is too wide, as Highway Gothic's narrower
series are. 16 pixels an inch (256 to 1024 across), half an inch of bleed
past the plate. Faces are kept by what they show (`faces::kept`), so a
street of the same sign shares one picture; a face drawn before the
font arrives (the web) is drawn again once it does.

Each plate is an 0.080 in aluminium sheet: its face textured (both sides
for street names, mirrored behind), its back and edge brushed mill
finish. Posts and hardware are galvanized, their spangle a small
repeating picture (`signs/finish.rs`, made once), a punched wall's holes
cut out of it; a wooden post takes the built-in Wood look, its grain up
the post. Bolted plates have a nut on the post's back; a pipe's band
clamps have ears and a bolt behind it.
Plates, post and hardware are one model with far copies
(`Model::from_primitives_with_copies`) and a collision piece each.
