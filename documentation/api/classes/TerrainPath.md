---
description: "Inside a Spline: a road or path on the terrain (procedural worlds PW4), Width units across along the Spline's curve."
---

# TerrainPath

```luau
Instance.new("TerrainPath")
```

Inside a Spline: a road or path on the terrain (procedural worlds PW4), Width units across along the Spline's curve. ScatterRules keep off it (ClearScatter) wherever it goes, on every device, without changing the terrain. In the editor, Apply to Terrain flattens the ground under it to the curve, paints its Layer and its ShoulderLayer out over Falloff with an edge EdgeNoise breaks up, and takes painted foliage off it, thinning it over ClearFalloff (one undo step), and Route lays the Spline's points over the terrain from its first point to its last, no stretch climbing more than MaxGrade degrees, so a road winds round or up a hill (one undo step). With a Surface it lays the road itself as anchored MeshParts, its children: asphalt or concrete with lane paint, curbs with gutters and sidewalks, made again whenever the spline or its settings change and never saved (Bake keeps them). In the editor, World > Terrain > Road draws one, and its Properties set it up as a Road, Street, Concrete Path, Footpath or Trail in one click.

It also has every member of [Instance](Instance.md).

### Properties

#### Enabled

```luau
TerrainPath.Enabled: boolean
```

If false, scatter rules don't keep off it and the editor's Apply and Route do nothing. True by default.

#### Width

```luau
TerrainPath.Width: number
```

Units across the road or path. Apply flattens and paints this strip fully. 8 by default.

#### Falloff

```luau
TerrainPath.Falloff: number
```

Units past each edge over which Apply's flattening and paint blend into the ground around. With a ShoulderLayer, the shoulder is this wide. 4 by default.

#### Flatten

```luau
TerrainPath.Flatten: boolean
```

If true (the default), Apply levels the strip to the height of its Spline's curve.

#### Layer

```luau
TerrainPath.Layer: string
```

The name of the TerrainLayer Apply paints the strip with. Empty (the default) paints nothing. The editor adds a built-in path ground to the terrain when a path names it: `Path Gravel` (grey gravel, 5 to 20 mm stones, the Footpath preset's; such a path no wider than 8 units also lays loose bigger stones along its edges), `Packed Earth`, `Bark Mulch`, `Gravel` (a fine sandy gravel) or `Dirt`.

#### ShoulderLayer

```luau
TerrainPath.ShoulderLayer: string
```

The name of the TerrainLayer Apply paints the road's shoulders with (gravel or dust, say): full at each edge and fading into the ground over Falloff, while the road's own Layer blends into it over the first quarter of that. Empty (the default) paints no shoulder, and Layer itself fades over Falloff.

#### EdgeNoise

```luau
TerrainPath.EdgeNoise: number
```

0 to 1: how much noise breaks up the outer edge of what Apply paints, so the road doesn't end in a clean line. The paint reaches Falloff times 1 - EdgeNoise to 1 + EdgeNoise units past the road's edge, from place to place. The flattening is never ragged. 0.5 by default; 0 is an even edge.

#### NoiseScale

```luau
TerrainPath.NoiseScale: number
```

Units across the edge noise's patches: how long each bulge and bite of the ragged edge is. 10 by default.

#### ClearScatter

```luau
TerrainPath.ClearScatter: boolean
```

If true (the default), the terrain's ScatterRules place nothing within Width / 2 + ClearMargin units of the curve, seen from above, and fewer over ClearFalloff past that. They keep off it as soon as it's there and wherever its points move, on every device. The editor's Apply also takes the painted foliage (the Scatter pane's) off the same strip.

#### ClearMargin

```luau
TerrainPath.ClearMargin: number
```

Units past each edge that scatter rules keep clear, so trees don't stand on the verge. 1 by default.

#### ClearFalloff

```luau
TerrainPath.ClearFalloff: number
```

Units past the cleared strip over which scatter thins out: nearly none beside the strip, all of it this far away, so plants close in on the road gradually. 4 by default; 0 is a clean edge.

#### MaxGrade

```luau
TerrainPath.MaxGrade: number
```

The steepest the editor's Route lets the road climb, in degrees. 8 by default.

#### Surface

```luau
TerrainPath.Surface: any
```

What it lays on the ground along the curve: `Enum.TerrainPathSurface.None` (the default) lays nothing, so only Apply's painted ground shows (a footpath or trail); `Asphalt`, `Concrete` and `Cobblestone` (stone setts) lay a paved surface Width units across, with its lines, curbs and sidewalks; `Planks` lays a boardwalk of separate boards across it. `Track` lays a railway: a crushed stone ballast bed Width units across at its foot, and on it `Tracks` tracks of standard gauge steel rails on ties (see `Ties`). Pieces Surface (the ballast), Rails, RailHeads, and Ties, RailPads and RailClips or WoodTies, WoodTiesDark, WoodTiesOld and TiePlates.

#### SurfaceMaterialVariant

```luau
TerrainPath.SurfaceMaterialVariant: string
```

A material file the surface is drawn with, such as "assets/materials/Asphalt.material.json" (the editor's Road and Street presets write that one into the project). Empty draws it in the built-in look of its Surface.

#### Roundabout

```luau
TerrainPath.Roundabout: boolean
```

Whether it's the ring of a roundabout: every road meeting it gives way at a dashed line, even a bigger one, and paints that line even without a centre line. Off by default (on for a road drawn with the Roundabout mode of the Draw Road tool).

#### Manholes

```luau
TerrainPath.Manholes: boolean
```

Whether a paved road with curbs has cast-iron manhole covers, flush with the road, in the middle of a lane about every 100 m, taking turns side to side and keeping clear of junctions and bridges. On by default.

#### StormDrains

```luau
TerrainPath.StormDrains: boolean
```

Whether a paved road with curbs has storm drains: a 1 m cast-iron curb box with a low opening in its face and an iron grate in the gutter in front of it, on each side at the low end of every stretch of curb between junctions, at dips, and at least every 90 m; none on a bridge or in a tunnel. On by default.

#### CenterLine

```luau
TerrainPath.CenterLine: any
```

The line painted down a paved road's middle: `Enum.TerrainPathLine.None` (the default), `Dashed`, `Solid` or `DoubleSolid`, in CenterLineColor.

#### CenterLineColor

```luau
TerrainPath.CenterLineColor: Color
```

The center line's color. Road yellow by default; white for roads that drive on one side without a yellow line.

#### LanesEachWay

```luau
TerrainPath.LanesEachWay: number
```

Lanes each side of the center, 1 to 8. With more than one, white dashed lines part them. 1 by default.

#### EdgeLines

```luau
TerrainPath.EdgeLines: boolean
```

If true, a solid white line runs along each edge of a paved road, half a unit in from it (or from its gutter). False by default.

#### LineMarkings

```luau
TerrainPath.LineMarkings: string
```

Changes to its painted lines one by one, over the whole line or a stretch of it, over what CenterLine, LanesEachWay and EdgeLines paint. Changes are separated by `;`, each `Line [from-to]: [Style] [Color] [Wear N]`: Line is `Center`, `LaneR1`, `LaneL1`... (between lanes, counted out from the middle, right and left as the road runs from its Spline's first point) or `EdgeR`/`EdgeL`; from and to are places along the Spline (1.5 is half way from its second point to its third), `to` may be `end` (the road's end), and without them it is the whole line; Style is `None`, `Dashed` (passing allowed), `Solid`, `DoubleSolid` (no passing), `SolidDashed` (traffic on the right may pass) or `DashedSolid`; Color is `Yellow`, `White` or `#RRGGBB`; Wear 0 to 1 fades the paint and, from about 0.35, chips it. What a change leaves out stays as it was, and a later change wins where two overlap. For example `Center 1-2.5: DoubleSolid; EdgeL: None`. Empty by default.

#### Curbs

```luau
TerrainPath.Curbs: boolean
```

If true, a concrete curb stands along each edge of a paved road with a gutter in front of it, and Apply raises the ground beyond it to the curb's top. False by default.

#### CurbHeight

```luau
TerrainPath.CurbHeight: number
```

How tall the curbs stand above the road, in units. 0.45 (about 16 cm) by default.

#### SidewalkWidth

```luau
TerrainPath.SidewalkWidth: number
```

Units of concrete sidewalk beyond each curb (or each edge without curbs), poured as slabs of broom-finished concrete scored across every 1.5 m (the editor writes its material file, assets/materials/SidewalkConcrete.material.json, into the project). 0, none, by default.

#### Crosswalks

```luau
TerrainPath.Crosswalks: boolean
```

Whether a crosswalk of continental bars (600 mm wide, 3 m long) is painted in front of the stop line where this road gives way to a bigger one, the stop line set 1.4 m back from it. Off by default (on for the Street preset).

#### StopLines

```luau
TerrainPath.StopLines: boolean
```

Whether a solid white stop line is painted across its lanes coming in where it stops at a junction (a road with a centre line). True by default. An Intersection at a junction can turn them on or off there.

#### JunctionControl

```luau
TerrainPath.JunctionControl: any
```

What it puts up where it gives way to a bigger road: `Enum.TerrainPathJunctionControl.None` (the default), `Yield` or `Stop` (a YIELD or STOP RoadSign at the near right corner of each of its ways in), `AllWayStop` (STOP signs with ALL WAY plaques on every way in, the bigger road's too) or `Signals` (a mast arm TrafficSignal at the far right corner of every way in, its arm over the lanes coming in; the bigger road's signals are green while this road's are red, 25 s green, 4 s yellow and a second of all red each way). A junction gets the more of what its two roads ask for. They're its results: RoadSigns named StopSign or YieldSign and TrafficSignals named JunctionSignal, made again with the road.

#### StreetName

```luau
TerrainPath.StreetName: string
```

Its name on the street name signs hung on the signals' mast arms where it's crossed: what traffic crossing it reads. Empty by default, when its Spline's name is used once you've renamed it (a drawn road's own name, such as Street2, isn't shown).

#### Verge

```luau
TerrainPath.Verge: number
```

Units of planting strip between each curb (or edge) and the sidewalk, only with a sidewalk: 2.6 to 5 units (0.9 to 1.8 m) is usual. It ends before a corner, where the sidewalk's concrete wraps round. 0, none, by default.

#### VergeSurface

```luau
TerrainPath.VergeSurface: any
```

What the planting strip is: `Enum.TerrainPathVerge.Grass` (the default: the ground itself, which Apply lifts to the curb's top, with its own paint and grass and uneven bare soil along its edges), `Mulch` (dark bark mulch a little lower) or `Pavers` (brick pavers in running bond level with the curb; the editor writes their material file, assets/materials/BrickPavers.material.json, into the project).

#### TreeGrateSpacing

```luau
TerrainPath.TreeGrateSpacing: number
```

Units between the street trees in the planting strip (0, none, by default; at least 4.5 m apart). They keep 7.5 m clear of a junction (its corners and curb ramps) and 3 m clear of a street light. In a paver strip each stands in a cast iron grate (1.2 m across, in a steel angle frame flush with the pavers, over a pit of mulch): a grate is laid only under a tree.

#### TreeGrateShape

```luau
TerrainPath.TreeGrateShape: any
```

The shape of the tree grates in a paver planting strip: `Enum.TerrainPathTreeGrate.Square` (the default: square rings of bars) or `Round` (round rings of bars in a round frame, pavers filling round it).

#### StreetTree

```luau
TerrainPath.StreetTree: any
```

The kind of street tree the planting strip holds (`TreeGrateSpacing`): `Enum.TerrainPathStreetTree.Maple` (the default), `Oak`, `Birch` or `Poplar`, each the engine's own tree grown young (8.5 m tall, its limbs starting 2.7 m up). The editor writes its recipe and model into the project's assets/trees (such as StreetMaple.axtree, open it in the Tree Studio to change them). Each tree is a StreetTree MeshPart that doesn't collide, over a trunk that does.

#### StripBenches

```luau
TerrainPath.StripBenches: boolean
```

Whether a paver planting strip 1.2 m or wider holds benches: a backed bench of wooden slats on cast iron ends, facing the sidewalk, in every third gap between its trees (or every 30 m with none), clear of junctions and street lights. On by default.

#### CurbRamps

```luau
TerrainPath.CurbRamps: boolean
```

Whether curb ramps are laid where two roads with curbs and sidewalks meet: at the middle of each corner the curb drops flush with the gutter and the sidewalk slopes down to it at about 1:12, its sides flared, with a yellow truncated dome pad at the bottom. A corner too short for one keeps its curb. On by default; both roads must have it on.

#### BoardwalkRailing

```luau
TerrainPath.BoardwalkRailing: any
```

What stands along each edge of a boardwalk (a `Surface` of `Planks`): `Enum.TerrainPathBoardwalkRailing.None` (the default: bare edges), `Posts` (140 mm timber posts 600 mm high over a board on edge that stops wheels) or `Railing` (a guard 1.07 m high: the posts, a flat cap rail on them, two rails between and the edge board). The posts stand every `RailingPostSpacing` units and it all collides. The Roads panel's Boardwalk starts with `Railing`.

#### RailingPostSpacing

```luau
TerrainPath.RailingPostSpacing: number
```

Units between the posts of a boardwalk's `BoardwalkRailing` (5 by default, 1.75 m; 2 to 60). Each stretch of boardwalk is shared out evenly, so it starts and ends on a post.

#### PlankGap

```luau
TerrainPath.PlankGap: number
```

Units between a boardwalk's boards (0.05 by default, about 18 mm; 0 to 0.3). Each board is 0.4 units (14 cm) along the walk.

#### HillSteps

```luau
TerrainPath.HillSteps: boolean
```

Whether a path people walk (no wider than 8 units, without curbs or sidewalks, painted or `Concrete`, not `WheelTracks`) lays steps where it climbs steeper than 1 in 7 (off on a bare TerrainPath, so one saved before steps came keeps its slope; the Footpath, Trail and ConcretePath presets turn it on): even steps about 150 mm high, landscape timbers holding treads of its own gravel or earth on a painted path, cast concrete steps on a concrete one. They're walked on by an unseen slab along their front edges (`StepsRamp`), so a character goes up and down them in one smooth slope.

#### PathEdging

```luau
TerrainPath.PathEdging: any
```

What holds a painted path's edges (one with no `Surface`, curbs or sidewalks, not `WheelTracks`): `Enum.TerrainPathEdging.None` (the default: the paint's own edge, ragged by `EdgeNoise`), `Steel` (a 5 mm weathering steel strip, its top 15 mm up), `Timber` (a 25 by 150 mm treated board on edge, 20 mm up) or `Concrete` (50 by 150 mm bullnosed precast edgings, 915 mm long, 25 mm up). With edging the path's layer stops just past it instead of fading over `Falloff`, and its edge isn't ragged. It's left out where the path meets another and up a flight of steps (`HillSteps`). The Footpath preset starts with Timber.

#### BikeLanes

```luau
TerrainPath.BikeLanes: any
```

Bike lanes along each edge of a paved road: `Enum.TerrainPathBikeLane.None` (the default), `Painted` (a 1.5 m lane between the gutter or edge line and a solid white line) or `Buffered` (and a 600 mm buffer, hatched every 3 m, between two lines). Each has a bicycle symbol, lying along the lane facing the way riders go, and an arrow ahead of it, just past where it starts and every 50 m; for the last 15 m before a junction its lines are dotted and its buffer bare, so turning cars can merge across. All of it is flat worn paint (assets/materials/WornRoadPaint.material.json, which the editor writes into the project). The travel lanes share what's left, each at least 3 m; a road too narrow for that has none (the Roads panel widens it).

#### BikeLaneGreen

```luau
TerrainPath.BikeLaneGreen: boolean
```

Whether the bike lanes are painted green. Off by default.

#### BikeLaneJunctions

```luau
TerrainPath.BikeLaneJunctions: boolean
```

Whether the bike lanes carry on through junctions as dotted lines (600 mm of paint, 1.8 m gaps), with dashes of green between them when `BikeLaneGreen` is on, where cars cross them. On by default.

#### ParkingLanes

```luau
TerrainPath.ParkingLanes: boolean
```

Whether the road has a 2.4 m parking lane inside each gutter, where cars park along the curb: a solid white line sets it off from the travel lanes (the edge line, where the road has one) and a tick from that line to the curb marks each 6.1 m space. They stop 6 m short of a junction. Any bike lanes go inside them, and the travel lanes share what's left, each at least 3 m wide; a road too narrow for that has none. Off by default; the editor's switch widens the road by both lanes.

#### BikeLaneSeparator

```luau
TerrainPath.BikeLaneSeparator: any
```

What stands down the middle of a `Buffered` bike lane's buffer to keep cars out of the lane: `Enum.TerrainPathBikeSeparator.None` (the default: paint only), `FlexPosts` (white flexible posts 1.2 m tall with three reflective bands and a domed cap on rubber bases, every 6 m; they bend when hit), `Armadillos` (black rubber humps 600 mm long and 100 mm high with yellow reflective inserts on both sloped ends, every 2.4 m) or `CurbBlocks` (precast concrete blocks 1.8 m long and 150 mm high with a yellow reflector on the end traffic reaches first, 900 mm apart). They stop 15 m short of a junction, where the lane's lines turn dotted, so turning cars can cross. Armadillos and curb blocks collide.

#### Wear

```luau
TerrainPath.Wear: number
```

How worn it is, 0 to 1: the share of places along it that get a wear decal. On asphalt, cracks, patched potholes, tyre marks and oil stains; against curbs, gravel and leaves; down an unpaved path (not a gravel one), a worn dirt trail. 0, none, by default.

#### TireWear

```luau
TerrainPath.TireWear: number
```

How much of its Wear on asphalt is from tyres, 0 to 1: worn wheel paths down its lanes and skid marks, at Wear times this. 1 for a busy road, 0 for none; 0.5 by default.

#### Dip

```luau
TerrainPath.Dip: number
```

Units Apply sinks the ground in the strip's middle, rising smoothly to its edges, as feet and wheels wear a trail. Applying again sinks it no further. 0 by default.

#### WheelTracks

```luau
TerrainPath.WheelTracks: boolean
```

Whether Apply wears a dirt or gravel road (one that lays nothing, only its Layer's paint) into two ruts where the wheels run, 1.64 m apart and about 0.5 m wide, their edges ragged: they're painted with its Layer, sunk by Dip and 0.07 m more, and the strip between them hardly at all, so it keeps the field's own ground and grass but for bare patches here and there, with grass beside the ruts too. Its shoulder isn't painted. Applying again wears it no further. Off by default.

#### Camber

```luau
TerrainPath.Camber: number
```

Percent the road's surface falls from its crown (its middle, or each side of a median) down to each edge, so rain runs off, 0 to 8. Its edges stay where they are, so curbs, sidewalks and the ground beside it don't move. Where it comes into a bigger road it flattens over its last 10 units to meet that road's edge. A boardwalk has none. 2 by default.

#### FollowGround

```luau
TerrainPath.FollowGround: boolean
```

If true, the road follows the ground beside it (smoothed) instead of its Spline's points' heights: draw it from above and it lies on the hills. Apply shapes the ground under it to that line. False by default.

#### UtilityPoles

```luau
TerrainPath.UtilityPoles: any
```

Utility poles beside the road, strung with their lines: `Enum.TerrainPathUtilityPoles.None` (the default), `Wood` (12 m creosoted wooden poles with a timber crossarm and porcelain insulators) or `Concrete` (11 m spun concrete poles with a steel crossarm and polymer insulators). Each pole carries three primary lines, a neutral, three secondaries on a rack and two phone or cable lines, each sagging between poles; about one pole in four carries a transformer, and the poles at the ends of a row and where it turns are guyed to the ground.

#### UtilityPoleSides

```luau
TerrainPath.UtilityPoleSides: any
```

Which edge the utility poles stand on: `Enum.TerrainPathSides.Right` (the default), `Left` or `Both` (a row on each edge, the left's poles halfway between the right's). They stand behind the curb or sidewalk, or behind a barrier or the streetlights on that edge.

#### UtilityPoleSpacing

```luau
TerrainPath.UtilityPoleSpacing: number
```

Units between one utility pole and the next on the same edge, 40 to 400. 115 (about 40 m) by default.

#### UtilityPolesSeparate

```luau
TerrainPath.UtilityPolesSeparate: boolean
```

If true, its utility poles stand as StreetFixtures inside it, each one to select, move or delete, instead of being drawn as part of the road. False in a road saved before there were separate poles, so it looks as it did; the Roads panel turns it on.

#### UtilityPolesOtherSide

```luau
TerrainPath.UtilityPolesOtherSide: boolean
```

If true, separate poles on one edge stand on the other edge from the one UtilityPoleSides picks. The side is picked the same way whichever way the road was drawn. False by default.

#### PlacedPoles

```luau
TerrainPath.PlacedPoles: string
```

The spots it has stood a separate pole on, so a pole deleted from it stays gone. The road keeps it; it isn't set by hand. "" by default.

#### Barrier

```luau
TerrainPath.Barrier: any
```

What runs along the road's edges: `Enum.TerrainPathBarrier.None` (the default), `Guardrail` (a steel W-beam, 310 mm tall with two crests, its top 787 mm up, on galvanized steel I-beam posts 1.905 m apart with steel blockouts), `ThrieBeam` (the same with a 508 mm beam of three crests, for heavier vehicles) or `ConcreteBarrier` (precast New Jersey concrete segments, 810 mm tall, pinned together, with forklift slots and a scupper through the foot, a reflector on top of each, and the runs' ends flaring away from the road), `FShape` (precast concrete F-shape segments 1070 mm tall for trucks, 6.1 m long, the toe's slope breaking to the upright face at 255 mm, pinned and slotted like the Jersey) or `ConstantSlope` (a 1070 mm concrete barrier cast in place, each face one plane 10.8° off upright, with a sawn joint every 6.1 m and a reflector on top), `Cable` (four 19 mm steel wire ropes from 530 to 890 mm up, strung on thin posts 3.2 m apart with a white band, coming down over 10.5 m to a concrete anchor at each end) or `WaterFilled` (moulded plastic segments 1.83 m long, 810 mm tall and 460 mm across the foot, orange and white by turns: a wide foot with two fork pockets, two round-cornered windows through a ribbed middle, a thick top rail notched in the middle with a fill cap, interlocking knuckles at the ends with a steel pin through them and a short chain between eye bolts over each joint; scuffed and grimy towards the foot; they don't flare). It stands just past the shoulder, or behind the curb and sidewalk, and stops where a side road joins; `BarrierEnds` says how a guardrail's runs end.

#### BarrierSides

```luau
TerrainPath.BarrierSides: any
```

Which edges have the Barrier: `Enum.TerrainPathSides.Both` (the default), `Right` or `Left`, as seen going from the Spline's first point to its last. `Staggered` is the same as Both here.

#### MedianBarrier

```luau
TerrainPath.MedianBarrier: boolean
```

If true, a concrete barrier (the same precast Jersey segments, with yellow reflectors facing both ways) runs down the road's middle, stopping at junctions, and the centre line is painted each side of it. False by default.

#### MedianGlareScreen

```luau
TerrainPath.MedianGlareScreen: boolean
```

If true (and MedianBarrier is), a glare screen runs along the median barrier's top: dark green plastic paddles 30 inches tall and 9 inches wide, 2 ft apart, each turned 20 degrees to the road in a galvanized channel along each barrier segment, so the other way's headlights are hidden from a driver looking ahead. False by default. Pieces GlareScreenPaddles and GlareScreenChannels.

#### StreetLights

```luau
TerrainPath.StreetLights: any
```

The streetlights along the road: `Enum.TerrainPathLights.None` (the default), `Arm` (a cobra-head streetlight: a tapered galvanized pole 9.1 m tall on a bolted base plate and concrete footing, an upswept arm over the road and a cobra-head luminaire shining down), `Lantern` (a short black post with a glowing lantern) or `HighMast` (a 16-sided galvanized mast 30 m tall with a ring of six floodlights, one wide light shining down; stand them far apart). Each shines a real light, named StreetLight.

#### StreetLightSides

```luau
TerrainPath.StreetLightSides: any
```

Which edges have streetlights: `Enum.TerrainPathSides.Both` (the default, facing each other), `Right`, `Left` or `Staggered` (taking turns from one side to the other).

#### StreetLightSpacing

```luau
TerrainPath.StreetLightSpacing: number
```

Units between one streetlight and the next on the same side, 10 to 1000. 90 (about 31 m) by default.

#### StreetLightBase

```luau
TerrainPath.StreetLightBase: any
```

What a cobra-head streetlight (`StreetLights` = `Arm`) stands on: `Enum.TerrainPathLightBases.Cover` (the default, a tapered square cover over the base plate and its anchor bolts) or `Plate` (the bare base plate, its four anchor bolts and nuts showing), on a round concrete foundation either way.

#### StreetLightColor

```luau
TerrainPath.StreetLightColor: Color
```

The color of the streetlights' lamps and the light they shine. A warm white by default.

#### StreetLightsSeparate

```luau
TerrainPath.StreetLightsSeparate: boolean
```

If true, its streetlights stand as StreetFixtures inside it, each one to select, move or delete and shining its own light, instead of being drawn as part of the road. False in a road saved before there were separate streetlights, so it looks as it did; the Roads panel turns it on.

#### PlacedLights

```luau
TerrainPath.PlacedLights: string
```

The spots it has stood a separate streetlight on, so one deleted from it stays gone. The road keeps it; it isn't set by hand. "" by default.

#### Delineators

```luau
TerrainPath.Delineators: any
```

The posts marking the road's edges where no barrier stands, just past the shoulder or behind the curb: `Enum.TerrainPathDelineators.None` (the default), `WhitePosts` or `YellowPosts` (flexible posts 1.2 m tall on a black rubber base, with three bands of reflective sheeting near the top; they bend when hit, so they don't stop a car) or `SnowPoles` (orange fibreglass poles 1.8 m tall with a reflective band near the top, that show where the road is under snow). Pieces DelineatorPosts, DelineatorBands and DelineatorBases.

#### DelineatorSides

```luau
TerrainPath.DelineatorSides: any
```

Which edges have Delineators: `Enum.TerrainPathSides.Both` (the default), `Right` or `Left`, as seen going from the Spline's first point to its last. `Staggered` is the same as Both here. A side with a barrier has none.

#### DelineatorSpacing

```luau
TerrainPath.DelineatorSpacing: number
```

Units between one delineator and the next on the straight, 10 to 1000. 140 (about 50 m) by default. On a curve they stand closer, as highway rules space them (3√(R − 50) feet for a radius of R feet), so a bend shows ahead.

#### Gantries

```luau
TerrainPath.Gantries: any
```

The overhead sign gantries over the road: `Enum.TerrainPathGantries.None` (the default), `SignBridge` (a galvanized box truss 1.5 m deep and 1.2 m front to back across the whole road, its bottom chord 6.4 m over the road, on a braced two-column frame each side on a concrete pedestal, behind any barrier) or `Cantilever` (the same truss on one frame on the right-hand side, reaching over that side's lanes to the middle). Streetlights and edge posts keep clear of them. Pieces GantryFrames, GantryBases, GantryBolts and GantryCatwalks.

#### GantrySpacing

```luau
TerrainPath.GantrySpacing: number
```

Units between one sign gantry and the next along the road, 60 to 5000, the first half a spacing in. 400 (140 m) by default. None stands at a junction or on a bridge.

#### GantryCatwalk

```luau
TerrainPath.GantryCatwalk: boolean
```

On, each sign gantry has a catwalk along its front for servicing a message board: a 1 m steel floor 1 m under the truss, hung from its bottom chords, with a 1.07 m rail and a toe board. Off by default.

#### GantryLaneSignals

```luau
TerrainPath.GantryLaneSignals: boolean
```

On, each sign gantry has a lane control signal hung under its bottom chord over the middle of each lane it serves: a black box with a 760 mm (30 in) square face and a visor, its green LED arrow pointing down at the lane (open). Off by default. Pieces GantrySignalHeads, GantrySignalHangers and GantrySignalLights.

#### GantryMessageBoard

```luau
TerrainPath.GantryMessageBoard: boolean
```

On, each sign gantry carries an LED message board in front of its truss over each direction's lanes (a cantilever's over its right-hand lanes): a grey cabinet 4.5 to 8.8 m wide and 1.9 m tall, centred on the truss, its black face (in a grey frame) showing GantryMessage in amber 5 by 7 dot characters 350 mm tall. Off by default. Pieces GantryBoards, GantryBoardFaces, GantryBoardBrackets and GantryBoardLights.

#### GantryMessage

```luau
TerrainPath.GantryMessage: string
```

What the message boards show (with GantryMessageBoard): up to three lines, a `/` between one and the next, in capitals; letters, digits and `- . , : ' ! ? & + %` show, anything else is left blank, and a line longer than the board is cut. Default "ROAD WORK AHEAD/EXPECT DELAYS"; empty leaves the boards dark.

#### GantryClosedLanes

```luau
TerrainPath.GantryClosedLanes: string
```

The lanes whose lane signals (with GantryLaneSignals) show a red X, closed, a comma between each: `R1` is the lane next to the middle on the right of the road's line (the traffic going along it), `R2` the next out, `L1` the lane next to the middle on its left. Every other lane's signal shows a green arrow, open. Empty by default (every lane open). A script can set it to open and close lanes as the game runs: `road.GantryClosedLanes = "R2"`. Pieces GantrySignalClosedLights.

#### GantryMessageBack

```luau
TerrainPath.GantryMessageBack: string
```

What the message boards over the traffic coming back (left of the road's line) show, written as GantryMessage is. Empty by default: those boards show GantryMessage too.

#### Mileposts

```luau
TerrainPath.Mileposts: any
```

The mileposts along the road's right edge, as the MUTCD's reference location signs: `Enum.TerrainPathMileposts.None` (the default), `Miles` (one at each whole mile, 4,598 units apart) or `Tenths` (one every tenth of a mile, showing the tenth after a point). Each is a green plate with a white border reading MILE over the mile's stacked digits, 10 inches wide with 6 inch numerals (12 inches with 10 inch numerals on a road with a median), its foot 4 feet over the road's edge, on a galvanized U-channel post in a patch of gravel, behind any barrier. A two-way road has its plates back to back; a divided road has a post on each side across from one another. Each moves up to 50 feet to keep clear of a junction, a bridge or a gantry, or is left out. Pieces MilepostPosts, MilepostPlates, MilepostFaces (MilepostFacesLarge), MilepostBolts, MilepostGravel and MilepostGrass.

#### MilepostStart

```luau
TerrainPath.MilepostStart: number
```

The mile the road's line starts at, 0 to 999: the first milepost shows the next whole mile (or tenth) after it, and each mile counts on along the line. 0 by default.

#### RoadsideFence

```luau
TerrainPath.RoadsideFence: any
```

The fence or wall along the road's sides out at its right of way (`TerrainPathRoadsideFence`): None (the default), WovenWire (a highway's field fence: 47 inches of woven wire under two strands of barbed wire on green steel T-posts, braced wooden posts at its ends), ChainLink (galvanized chain link on pipe posts), Ranch (three boards on wooden posts), SplitRail (rough split rails) or NoiseWall (14 ft of ribbed precast concrete panels between capped steel H-posts, stepping down slopes). It stands RoadsideFenceOffset units out past the road's outermost piece (its sidewalk, barrier, streetlights or poles), on the ground there, and stops short of each side road so its mouth stays open.

#### RoadsideFenceSides

```luau
TerrainPath.RoadsideFenceSides: any
```

Which sides of the road its RoadsideFence stands on (`TerrainPathSides`): Both (the default), Right or Left, seen from the Spline's first point toward its last.

#### RoadsideFenceOffset

```luau
TerrainPath.RoadsideFenceOffset: number
```

Units from the road's outermost piece out to its RoadsideFence, 0 to 200. 12 by default (about 4 m).

#### RetainingWalls

```luau
TerrainPath.RetainingWalls: boolean
```

If true, a concrete wall holds the ground back wherever it stands more than about half a metre higher than the road beside it, as tall as the ground behind. False by default.

#### Bridge

```luau
TerrainPath.Bridge: any
```

What the road's bridges are, where its points' `Elevation` is `Enum.RoadElevation.Bridge` and it stands more than 3 units over the ground: `Enum.TerrainPathBridge.Girder` (the default: a concrete deck on prestressed concrete girders, on bents of round columns about 16 m apart), `SteelGirder` (steel plate girders, stiffened and braced, on hammerhead piers about 25 m apart), `Arch` (stone arches with stone walls up to the road: an old country bridge or a culvert), `Truss` (a steel truss each side of the deck), `Suspension` (two towers with cables the deck hangs from; a span under 14 m is a Girder), `Viaduct` (a concrete box deck on tall single columns) or `Pilings` (a timber trestle: pairs of round timber piles about 2.4 m apart under cap beams, with a rim board along each side and X bracing where tall, as a boardwalk stands on; a `Planks` path's `Girder` bridges are built this way too, and it stands on piles wherever it's more than 0.6 units over the ground). Girders rest on rubber bearing pads, and columns stand on stepped pedestals. Each but `Pilings` has a concrete abutment at both ends, and a parapet along each edge without a Barrier.

#### Tunnel

```luau
TerrainPath.Tunnel: any
```

What the road's tunnels are, where its points' `Elevation` is `Enum.RoadElevation.Tunnel` and it runs more than 18 units under the ground: `Enum.TerrainPathTunnel.Mountain` (the default: a round-topped concrete-lined bore with stone wing walls at its portals) or `Box` (a square concrete box, as under a road or a railway). Each has a walkway along each side (unless the road has sidewalks) and a portal at each end where Apply's cutting stops.

#### TunnelLights

```luau
TerrainPath.TunnelLights: boolean
```

If true, a row of glowing lamps runs along each wall of the road's tunnels, with real lights named TunnelLight every 27 units. True by default.

#### Culverts

```luau
TerrainPath.Culverts: any
```

What the road lays through its fill where the fill crosses a low point of the ground (a stream's bed), for water to pass under it: `Enum.TerrainPathCulvert.None` (the default) or `Box` (a precast concrete box culvert, sized to the fill's height, with a headwall, flared wing walls and a concrete apron at each end; Apply lowers the ground to each apron and opens the box's mouths). Only where the road stands off the ground on an embankment or a ramp's fill.

#### EmbankmentSides

```luau
TerrainPath.EmbankmentSides: any
```

What covers the sloped sides where the road stands on raised earth (an `Enum.RoadElevation.Embankment`, or a ramp up to a bridge): `Enum.TerrainPathEmbankment.Earth` (the default: the ground as Apply shapes it), `Riprap` (rough stone, as a causeway over wetland or water has) or `Gabions` (stepped welded-wire baskets of stone, as a road over a stream or soft ground has).

#### RiprapDensity

```luau
TerrainPath.RiprapDensity: number
```

How much of a `Riprap` side's slope its loose stones cover, from 0.2 (a few stones scattered over the dark bedding) to 1 (the default: packed, no spot of the slope far from a stone). The row of bigger stones along the slope's foot is always laid, and the same stones stay as it changes.

#### BarrierEnds

```luau
TerrainPath.BarrierEnds: any
```

How each run of a `Guardrail` or `ThrieBeam` ends: `Enum.TerrainPathBarrierEnds.TurnedDown` (the default: it curves down into a heap of earth on the ground and flares away from the road), `ExtruderHead` (an energy-absorbing crash terminal: a tapered steel housing on the rail's end with a rimmed yellow and black striped impact face, a striped marker on the rail behind it, and a post with a ground strut and anchor cable under it) or `Rounded` (a rounded end shoe: a flat steel sheet as tall as the rail, bolted over its end and bent round in a half turn away from the road).

#### BarrierCushions

```luau
TerrainPath.BarrierCushions: any
```

What shields a `ConcreteBarrier` or `MedianBarrier` where its run begins in front of oncoming traffic: `Enum.TerrainPathCushions.None` (the default; the barrier's end flares away from the road), `SandBarrels` (an array of yellow sand-filled plastic barrels with black lids, 0.9 m across: rows of three, three, two and one before an edge barrier, two, two and one before a median's ends) or `CrashCushion` (a steel crash cushion 5.5 m long: telescoping thrie-beam side panels over steel diaphragms on a ground track, with a yellow nose striped yellow and black towards the traffic). On a road's edge only the end that traffic meets first has one; a median has one at both ends. Pieces SandBarrels and SandBarrelLids, or CrashCushionPanels, CrashCushionFrames, CrashCushionNoses and CrashCushionStripes.

#### Tracks

```luau
TerrainPath.Tracks: number
```

With `Surface` set to `Track`: how many railway tracks lie side by side in its ballast bed, 1 to 4. 1 by default (2 for the Double Track kind).

#### TrackSpacing

```luau
TerrainPath.TrackSpacing: number
```

With `Surface` set to `Track` and two or more `Tracks`: units between the middles of two tracks side by side, from 10.3 (3.6 m, an old yard's) to 100. 11.7 by default (4.1 m, a main line's).

#### Ties

```luau
TerrainPath.Ties: any
```

With `Surface` set to `Track`: what the rails are laid on, across the track: `Enum.TerrainPathTies.Concrete` (the default: precast concrete ties 2.6 m long, 0.6 m apart, the rails clipped down on rubber pads) or `Wood` (creosoted wooden ties 2.59 m long, about 0.5 m apart, each a little askew, the rails on steel tie plates spiked down).

#### RailRust

```luau
TerrainPath.RailRust: number
```

With `Surface` set to `Track`: 0 to 1, how rusty its rails are, their running faces too at 1, as on a line no train has used in years. 0 by default (0.8 for the Siding kind).

#### LineSpeed

```luau
TerrainPath.LineSpeed: number
```

With `Surface` set to `Track`: the speed in km/h the railway is laid for. On its curves the outer rail is raised (cant) for trains at that speed, up to 150 mm, and none under 40 km/h; the Draw Road tool won't draw a curve tighter than such a line may take (a 455 m radius at 100 km/h, never under 100 m). 100 by default (120 for the Double Track kind, 60 for Branch Line, 20 for Siding).

#### BufferStops

```luau
TerrainPath.BufferStops: boolean
```

With `Surface` set to `Track`: whether each end of its track has a buffer stop, a rail-built frame with two buffers and a red lamp that a train can't run past, which collides. Not on a ring, or where a stretch of the track is cut away. True by default; false lets the track run on off the edge of a map.

#### Platforms

```luau
TerrainPath.Platforms: any
```

With `Surface` set to `Track`: a station on it, its platforms on the `Right`, `Left` or `Both` sides of its tracks (seen from the line's start), or `None` (the default). A platform's edge is 1.65 m from its track's middle and 0.76 m over the rails' tops, it is 4 m deep with a light coping, dark paving and a yellow line 1 m back from the edge, ramps down at 1 in 8 at its ends, a fence along its back, lamps and benches, and a canopy over its middle when it is 40 m or longer. It collides.

#### PlatformCanopy

```luau
TerrainPath.PlatformCanopy: any
```

With `Platforms` set: the roof over the middle 40% of each platform 40 m or longer. `Modern` (the default): steel columns and arms under a profiled steel roof with a fascia, a gutter and light battens. `Traditional`: cast-iron columns and brackets under a slate roof with a valance of pointed boards and hanging lanterns. `None`: no canopy, and a glazed waiting shelter on each platform instead.

#### PlatformLength

```luau
TerrainPath.PlatformLength: number
```

With `Platforms` set: how long the platforms are in units, ramps and all, never longer than the line. 100 m (285.7 units) by default, at least 20 m.

#### PlatformAt

```luau
TerrainPath.PlatformAt: number
```

With `Platforms` set: where along the line the middle of the station is, 0 at its first point to 1 at its last; 0.5 by default. The platforms stay on the line.

#### StationName

```luau
TerrainPath.StationName: string
```

With `Platforms` set: the name on the station's boards, white on dark blue, two to a platform. Empty by default, for no boards.

#### StationStyle

```luau
TerrainPath.StationStyle: any
```

With `Platforms` set: what kind of station (Enum.TerrainPathStationStyle). `Surface` (the default) is a main-line station as `Platforms` says. `Underground` and `Elevated` are a metro's: platforms 5 m deep and 1.04 m over the rails' tops, level with a metro car's floor, with a granite edge whose lights glow, a dark tactile strip and a hexagon tiled floor, and no ramps. `Underground` puts them under a coffered concrete vault lit from below along the platforms' backs, with escalators rising from one end and tunnels at both; `Elevated` gives them a canopy instead, for a railway raised on a viaduct (its `Bridge`).

### Functions

#### Apply

```luau
TerrainPath:Apply(): boolean
```

Applies this TerrainPath to every Terrain in the World, as its Apply to Terrain button does: flattens the ground along its Spline, paints its Layer and ShoulderLayer and clears scatter. Returns whether anything changed. Edits from server Scripts reach every player.

```lua
-- A road the player has unlocked.
world.NewRoad.Path:Apply()
```

