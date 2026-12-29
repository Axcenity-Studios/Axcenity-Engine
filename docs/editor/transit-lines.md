# Transit lines

Metro, train and bus lines: a **TransitLine** (its name, colour, badge, what runs it and how often) and its stops, the **TransitStop**s inside it in the order it calls at them. Stage L1 of the transit lines plan: lines and stops on railways, the Lines panel and the route in the Scene view. Trains running a line, signs, announcements, bus lines and driving come in later stages.

## Code

- `core` `ClassName::TransitLine`, `ClassName::TransitStop`; `Enum.TransitMode` (Metro, Train, Bus), `Enum.TransitLineEnds` (TurnBack, Loop).
- `procedural/src/transit.rs`: `LineSettings::of` (the line's properties, clamped), `stops_of`, `railways` (every TerrainPath with a Track surface, as a `RailPiece`), `line_route` (each stop's place on the railways and name, the route, and problems in words), `round_trip_seconds`, `vehicles_needed`.
- `procedural/src/transit/route.rs`: `build(pieces, stops, looped)`, the route along the railways. Railways join where their ends are within 1 m (`JOIN`), at no sharper than 45° (`SHARPEST_JOIN`), so a train never doubles back; a railway may join itself (a ring). Each leg between stops is the shortest run over joined railways (Dijkstra over railway ends). A turn-back line is two legs, out and back; on a double track each leg keeps to the right-hand track the way it runs (`keep_right`) and crosses over within `CROSSOVER` (40 m) from the track it arrived on. A looped line is one leg coming round to its first stop. `Route::single_track` says when both ways share one track (one train only). Its `Leg`s are what a line's trains run (the trains thread's `make_on_route`).
- `editor/src/app/transit_lines.rs`: the Lines panel and its state (`TransitLines`), `insert_transit_line`, `add_transit_stop`, `refresh_transit_view` (what the Scene view draws, kept until the world changes).
- `editor/src/viewport/line_tool.rs`: the route drawn in the line's colour, numbered stop discs, red dashed gaps where no railway joins two stops; with Add stops on, white rings on every station, hover labels and clicks that add stops.

## How a stop finds its place

A stop is at the railway nearest its `Position` within 25 m (`STOP_REACH`), or at its `Station` railway when that's set. Within 25 m of the railway's platforms it snaps to their middle and opens the doors on the platforms' sides; elsewhere trains stop but no doors open. Its name is its `StopName`, else the railway's `StationName`, else "Stop N".

## The Lines panel

Insert ▸ Transit Line (or **New metro line** / **New train line** in the panel) makes a line with a made-up name, colour and badge (Copper Line C, Teal Line T, Plum Line P, …, never a real system's), selects it, opens the Lines panel and turns **Add stops** on. Steps:

1. **Name and colour**: name, badge (up to 3 characters), colour, Metro or Train.
2. **Stops**: Add stops, then click stations in the Scene view in order; each click is one undo step and the line stays selected. Each stop has a name box, ↑ ↓ to call earlier or later, and ✕. What keeps the line from running is said in red under the stop it's about.
3. **How it runs**: Turn back at each end or Loop, Every (minutes), Cars, Top speed, Wait at stops, and how long a round trip takes and so how many trains run it.

Bus lines wait for the city bus (the button is greyed with a note).

## Tests

`procedural/src/transit_tests.rs` (routes on double track, joins either way round, gaps, sharp joins, loops, names from stations, problems in words) and `editor/src/app/transit_lines_tests.rs` (`a_new_line_takes_its_stops_from_clicks_and_draws_its_route`, `stops_trade_places_and_gaps_are_drawn_where_no_railway_joins`).
