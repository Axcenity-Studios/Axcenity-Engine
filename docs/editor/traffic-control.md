# Traffic control: road signs and signals

Signs, signals and work zone devices for roads (Paul's sheet 3 of
2026-12-24). This file covers what exists now: the **RoadSign** and the
**TrafficSignal**, the **PedestrianSignal**, the **SignalCabinet** and the
**WorkZoneDevice**, and the signs and signals a road puts up at its
junctions.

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

## TrafficSignal

Insert ▸ Gameplay ▸ Traffic Signal (beside Road Sign) stands one where
the view looks, its heads turned toward the camera. It's a generator
(`procedural/src/signals.rs`): one MeshPart, `Signal`
(`:runtime/signal<N>.glb`, pole, arm, housings, visors, backplates,
hardware), and a MeshPart for each lamp named for it (`RedLamp`,
`YellowArrowLamp`, ...). No Bake.

- **Frame**: `Position` is the pole's foot; heads look along -Z, toward
  the traffic they serve, and a mast arm or span wire reaches along +X,
  from the right curb out over the road.
- **Mount** (`Enum.TrafficSignalMount`): MastArm (a 12 in galvanized pole
  tapering 0.14 in a foot on a concrete foundation, base plate and anchor
  bolts, a handhole and cap; the arm tapers 9 to 5.5 in, rises 2.5% of
  its length, and is bolted to a flange clamp; heads hang on rigid
  mounts), Pedestal (a 4.5 in aluminium post on a cast base, one head 10
  ft up) or SpanWire (two class 3 wooden poles `Reach` apart, the wire
  sagging 4% of the span, heads on hangers round its middle).
- **Reach** (26 units, 30 ft), **Heads** (2, one a 12 ft lane, from the
  arm's end inward), **TurnHead** (`Enum.TrafficSignalTurnHead`: None,
  Arrows, FlashingYellowArrow, at the arm's end), **PoleHead** (a head on
  the pole's road side, its bottom 9 ft up), **Clearance** (14.4 units,
  16.5 ft, to the bottom of the heads over the road: the arm or wire is as
  high as that takes).
- **Backplates** (black, 5 in past the head, a 2.5 in retroreflective
  yellow border, `Reflectivity`), **HousingColor** (black by default),
  **PreemptionDetector** (an emergency vehicle detector under the arm).
- **StreetName** (empty: none): on a mast arm, a D3-1 street name sign
  hung level under the arm by the pole (`signs::faces::
  overhead_street_name`: 18 in high, white words 10 in tall on green, 4
  to 12 ft long in 6 in steps, in the shared sheeting), on a channel and
  two straps round the arm; the heads move out along the arm past it. An
  arm too short to hold it and a head past it (`signals::
  street_sign_needs`) hangs none.
- Heads are 12 in sections (14 by 13 in, 7.5 in deep), each lens a
  domed disc of LEDs in its door ring under a tunnel visor longer at its
  top. A lens is drawn with one of two models every signal shares
  (`:runtime/signal-lens-<colour>[-arrow]-<lit|dark>.glb`): dark tinted
  glass, or lit (its colour glowing 4 times as bright as white, the LED
  dots and arrow a picture).

### What it shows

`Mode` (`Enum.TrafficSignalMode`): Cycle (green `GreenTime` 25 s, yellow
`YellowTime` 4 s, red `RedTime` 31 s), FlashingYellow, FlashingRed (lit
half of each second), Dark, or Manual (shows `Light`). `Light`
(`Enum.TrafficSignalLight`): Green, Yellow, Red, GreenArrow or
YellowArrow (the turn heads' arrow, the through heads red).

Signals keep time by the time of day (`signals::clock`, seconds since
1970), so every signal and every device agree without sending anything:
the cycle starts `Offset` seconds into it. With the defaults a cross
street's Offset is 30 (green + yellow + 1): each road gets a second of all
red. A FlashingYellowArrow head flashes its arrow while the through heads
are green (turn when it's clear), shows the yellow arrow with yellow and
the red arrow with red; an Arrows head goes with the through heads (for
split phasing) or shows GreenArrow and YellowArrow in Manual.

`Generators::run_signals(world, now, report)` lights the lamps each frame
after `update` (it changes only a lamp's `MeshId`), in a game
(`script` runtime `frame.rs`, `report` true: a cycling signal keeps its
`Light` saying what it shows) and while editing (`report` false: `Light`
is saved, so it's left as set; the editor draws again when a lamp next
changes, `next_signal_change`). `Mode`, `Light`, the times and `Offset`
are left out of what the signal is made from (`signals::RUNNING`), so
changing them never makes it again.

## PedestrianSignal

Insert ▸ Gameplay ▸ Pedestrian Signal (beside Traffic Signal) stands one
facing the camera; with a TrafficSignal selected, it follows that one
(`Signal`). It's a generator (`procedural/src/signals/pedestrian.rs`):
`Signal` (post or clamp, the 18.5 in housing with its hood), `SymbolLamp`,
`CountdownLamp` and `PushButton` (holding a ProximityPrompt, `Prompt`, for
players and scripts). No Bake.

- **Frame**: `Position` is the post's foot (or, with **Mount** Pole, the
  middle of the pole it's clamped to, 5.5 in round: a mast arm pole); the
  head looks along -Z, across the street, its bottom 8 ft up; the push
  button faces +X, 42 in up, under its R10-3 sign (PUSH BUTTON FOR, the
  walking person, an arrow along the crosswalk, **ButtonArrow**).
- **Countdown** (default true): the hand and the person overlaid on the
  lens's left half, two seven-segment digits on its right; false puts the
  hand and the person side by side. Hand Portland orange, person lunar
  white; unlit, both show faintly.
- **What it shows**: in `Mode` Follow, WALK for `WalkTime` (7 s, never
  past the green) when its Signal turns green, then the flashing hand
  counting down the seconds to the yellow (the yellow and red are the
  buffer after it), then the steady hand; dark while the signal flashes
  or is dark, the steady hand with no Signal. A Manual signal's green is
  WALK (no countdown). In Manual it shows `Light` (Walk,
  FlashingDontWalk, DontWalk); in a game, Follow keeps `Light` saying
  what it shows. `Signal`, `WalkTime`, `Mode` and `Light` never make it
  again (`pedestrian::RUNNING`).
- Its lens models are shared like a traffic signal's:
  `:runtime/signal-walk-<over|side>-<walk|hand|dark>.glb` and
  `:runtime/signal-countdown-<n|dark>.glb`, made as they're first shown.

## At junctions (a road's JunctionControl)

A paved TerrainPath's **JunctionControl** (`Enum.TerrainPathJunctionControl`,
the Roads panel's "At junctions" row) puts signs or signals up where it
gives way to a bigger road (`procedural/src/junction_control.rs`, called
once from `roads.rs` `make_road`, reading only `junctions`' public API).
A junction gets the more of what its two roads ask for: None, Yield,
Stop, AllWayStop, then Signals, so a bigger road set to Signals gets them
at every road that comes into it.

- **Yield** and **Stop**: a RoadSign (YieldSign or StopSign) by each of
  the road's ways in, matched to its stop line
  (`junctions::stop_lines`), at the near right corner: 1.75 units (2 ft,
  `SET_BACK`) behind the curb, a unit before the curb return begins
  (`RAMP_CLEAR`, so it stays clear of the curb ramp in the return's
  middle) and no nearer the junction than the stop line; where there's no
  corner, 1.75 past the road's edge, level with the stop line. Its face
  looks back at the traffic coming in; its foot is on the curb's top.
- **AllWayStop**: STOP signs with the ALL WAY plaque, on the bigger
  road's two ways in as well.
- **Signals**: a mast arm TrafficSignal (JunctionSignal) at the far right
  corner of every way in, the bigger road's too. Its pole stands at the
  back of the corner, on the line from the curb return's middle through
  the curb ramp, 2.2 units (`POLE_BEHIND`, its footing and a foot) behind
  the sidewalk (curb, verge and sidewalk of the wider of the two roads'):
  out of the ramp, both crosswalks and the walk round the corner. On the
  straight side of a T it stands behind that side's sidewalk, between its
  crosswalks. Its arm (`Reach`) reaches back to just short of the road's
  middle, a head for each lane coming in (at most 4), and carries a street
  name sign naming the street it crosses (made longer if the sign needs
  it).
- A road's name on those signs is its **StreetName**, or when that's
  empty its Spline's name once renamed (not a drawn road's own, such as
  Street2: `junction_control::street_name`); with neither, no sign. The two roads take turns: 25 s green, 4 s yellow, then red
  for the other road's green and yellow and a second of all red each way
  (`RedTime` 31); the smaller road's `Offset` is half the 60 s cycle.
- A road crossing a bigger one gives way on both sides: its two mouths
  make one junction, so the bigger road's ways in are signed once.
- A road coming into a roundabout (its stop line's `roundabout`) gets a
  YIELD sign whatever it asks for, and never signals; the ring gets
  nothing.
- An **Intersection** set on the junction (click it in the Scene view:
  its **Signs or signals** choice) wins over the two roads': None, Yield,
  Stop, AllWayStop or Signals there, and with a **Main road** set, that
  road gets no signs (unless every way stops) and the others do.
- Where Yield controls the junction, the ways in paint a dashed yield
  line (two rows of dashes, as coming into a roundabout) where their stop
  line would be, so the paint agrees with the YIELD sign.
- They're the road's results, made again with it and never saved; each is
  a generator of its own, made the frame after. Right-hand traffic.
  Tests: `junction_control_tests.rs`.
- Not yet: pedestrian signals at signalled crosswalks, a stop line
  painted on the bigger road at an all-way stop, and two different
  smaller roads meeting the bigger one at one spot sign its ways in
  twice.

## SignalCabinet

Insert ▸ Gameplay ▸ Signal Cabinet (beside Pedestrian Signal) stands the
controller's cabinet facing the camera. It's a generator
(`procedural/src/signals/cabinet.rs`) making one MeshPart, `Cabinet`
(`:runtime/cabinet<N>.glb`), made again when a setting changes. No Bake
(its brushed finish is drawn in memory). It doesn't run the signals: each
signal keeps its own timing.

- **Frame**: `Position` is the ground under its middle (with **Kind**
  PoleMounted, under the middle of the 12 in pole it's strapped to, which
  it doesn't draw); the door looks along -Z.
- **Kind**: BaseMounted (default; 44 × 56 × 26 in, a NEMA "P" size) or
  Tall (24 × 66 × 30 in) on a concrete pad 4 in up and 3 in into the
  ground, reaching 4 in round the back and sides and 8 in in front;
  PoleMounted (24 × 40 × 16 in) 30 in up on two band clamps with
  channels and bolts.
- **What's on it**: a roof with a drip edge an inch out and a crown, the
  vent under its front edge, a base rail, a full-height door standing out
  an eighth with a dark gap round it, a continuous hinge on the reader's
  right with knuckles every 4 in, a three-point latch handle and lock on
  the left, the 9 × 11 in police door in the top left corner with its own
  lock and hinge, and filtered louvres (slats turned 40° down in a frame)
  at the door's foot.
- **BatteryBackup**: a 16 in battery cabinet (as tall as the main one less
  10 in, at most 44 in, 18 in deep at most) on its left (+X), front flush,
  on the same pad. **ServiceMeter**: the power company's meter pedestal
  (a galvanized box 52 in tall, the meter's ring and glass dome, the
  disconnect handle) on its own pad 16 in to its right (-X).
- **Painted** (default false) paints it `PaintColor` (dark green by
  default); otherwise it's mill-finish aluminium.

## WorkZoneDevice

Insert ▸ Gameplay ▸ Work Zone Device (beside Signal Cabinet) stands a
traffic cone facing the camera. It's a generator
(`procedural/src/signals/work_zone.rs`) making one MeshPart, `Device`
(`:runtime/workzone<N>.glb`), and a `WarningLamp` part for each warning
light. No Bake. MUTCD Part 6 sizes, inches:

- **Device**: Cone (28, 14 square base; white bands 6 in at 3.5 from the
  top and 4 in 2 below), SmallCone (18, plain), ChannelizerCone (42 on a
  16 in base, white stripes 33–38 and 23–28 so the top stripe is orange,
  a lifting loop), TubularMarker (3.2 in tube 42 tall on a 12 in rubber
  base, 3 in white bands 2 in from the top and 6 in apart), Drum (36 × 18,
  ribbed, white stripes 12–18 and 24–30, a handle, a tyre-rubber ring),
  TypeIIBarricade (two 36 × 8 rails on a folding steel A-frame, 40 high),
  TypeIIIBarricade (three 72 × 8 rails on posts, each post on a 60 in
  flat steel skid running front to back with rubber pads and a brace each
  way, 62 high, the ROAD CLOSED sign R11-2 when **RoadClosed**),
  FoldingBarricade (a moulded plastic A-frame 38 high at its ridge: each
  leaf a striped band over two windows, a foot at each corner, a handle
  on the ridge), HazardBeacon (a 12 in
  amber section with its visor on a post, a solar panel over it),
  RumbleStrip (132 × 13 × 0.75, three ridges, along X), ArrowBoard (a
  Type C 96 × 48 black panel of 35 hooded amber lamps, its bottom 84 up on
  a two-post orange frame with cross rails over a two-wheel trailer with fenders, four levelling jacks, a
  tongue jack and a battery box under a solar panel; `Position` is the
  ground under the panel, the tongue runs back along +Z) and RollUpSign
  (the **Sign** face in fabric, any `Enum.RoadSignKind`, RoadWorkAhead by
  default, fluorescent, so a little of its face glows in its own colour, on two crossed fibreglass ribs, its lowest point 13 up on a
  short mast over two springs and four splayed legs; a black vinyl back).
- **MessageBoard**: a portable changeable message sign (MUTCD 6K.02) on
  the same trailer and frame: a 130 × 76 black panel, its bottom 84 up,
  of three lines of eight 18 in characters in 5 × 7 amber LEDs, each line
  centred. **Message** is its lines split at `|` (ROAD|WORK|AHEAD by
  default; letters, digits and `- . , / ! ? : < > & '`); with a
  **SecondMessage** it shows the two in turn, 2.5 s each, every board
  together. **SpeedTrailer**: a radar speed trailer: a small white trailer (the
  boards' one at 0.7 the size) with one white 38 × 48 panel on a white
  mast, SPEED across its top over a two-digit LED display of
  **ShownSpeed** (set it from a script; 0 shows nothing), which flashes
  when it's over **SpeedLimit** (25); with **LimitSign** the SPEED LIMIT
  sign stands over the panel. A message board's solar panel sits over
  the board; the arrow board's on its battery box. Lit LEDs fill most of
  their cell and glow strongly, so the words read amber in full sun. Each LED face is one MeshPart (`Message`,
  `SpeedDisplay`) switched between its two pictures' models by
  `run_signals`; changing the words makes the device again.
- **ArrowMode** (arrow boards, `Enum.WorkZoneArrowMode`, MUTCD 6K.04),
  pointing toward **PassSide**: FlashingArrow, SequentialArrow (the shaft
  a third at a time, then the head), SequentialChevron (three chevrons in
  turn), DoubleArrow and Caution (the four corner lamps). Every pattern
  takes 1.6 s (37.5 a minute): flashing ones are lit for the first half,
  sequences light step by step and stay lit until a last dark step. Each
  group of lamps is one MeshPart, `ArrowLamps`, switched between its own
  lit and dark models (`:runtime/arrow-board-<mode>-<side>-<group>-lit.glb`)
  by `run_signals` on the signals' clock, so every board is in step; the
  panel keeps all 35 lamps' hoods whatever it shows.
- **Sheeting**: white bands and rails are retroreflective (`Reflectivity`);
  rail stripes are 6 in at 45°, sloping down toward **PassSide** (the side
  traffic passes, seen from the front).
- **Wear**: the plastic and the white bands look a season old: road
  grime splashed up the foot to a wandering edge 4 to 9 in up, specks of
  it higher, scuffs (more of them low down) and slightly uneven colour.
  It is one picture made once (`work_zone::worn`), laid round each
  device by height. A Weathering over a device ages it further.
- **WarningLight** (drums and barricades; None by default): Flashing (Type
  A) or Steady (Type C), a 7 in lens in a yellow housing on a bracket
  (one on a drum or folding barricade, two on a Type II or III). A
  HazardBeacon always has its lamp: it flashes unless Steady. The lamps
  switch between the traffic signals' shared yellow lens models in
  `run_signals`, lit for the first half of each second, so every
  flashing light in the world flashes together, and the editor redraws
  in time with them.
