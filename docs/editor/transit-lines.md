# Transit lines

Metro, train and bus lines: a **TransitLine** (its name, colour, badge, what runs it and how often) and its stops, the **TransitStop**s inside it in the order it calls at them. Stage L1 of the transit lines plan: lines and stops on railways, the Lines panel and the route in the Scene view; stage L2 (first part): the stations' signs; stage L3 (first part): the platforms' announcements. Trains running a line, headsigns and in-car signs, announcements in the cars, bus lines and driving come in later stages.

## Code

- `core` `ClassName::TransitLine`, `ClassName::TransitStop`; `Enum.TransitMode` (Metro, Train, Bus), `Enum.TransitLineEnds` (TurnBack, Loop).
- `procedural/src/transit.rs`: `LineSettings::of` (the line's properties, clamped), `stops_of`, `railways` (every TerrainPath with a Track surface, as a `RailPiece`), `line_route` (each stop's place on the railways and name, the route, and problems in words), `round_trip_seconds`, `vehicles_needed`.
- `procedural/src/transit/route.rs`: `build(pieces, stops, looped)`, the route along the railways. Railways join where their ends are within 1 m (`JOIN`), at no sharper than 45° (`SHARPEST_JOIN`), so a train never doubles back; a railway may join itself (a ring). Each leg between stops is the shortest run over joined railways (Dijkstra over railway ends). A turn-back line is two legs, out and back; on a double track each leg keeps to the right-hand track the way it runs (`keep_right`) and crosses over within `CROSSOVER` (40 m) from the track it arrived on. A looped line is one leg coming round to its first stop. `Route::single_track` says when both ways share one track (one train only). Its `Leg`s are what a line's trains run (the trains thread's `make_on_route`).
- `editor/src/app/transit_lines.rs`: the Lines panel and its state (`TransitLines`), `insert_transit_line`, `add_transit_stop`, `refresh_transit_view` (what the Scene view draws, kept until the world changes).
- `editor/src/viewport/line_tool.rs`: the route drawn in the line's colour, numbered stop discs, red dashed gaps where no railway joins two stops; with Add stops on, white rings on every station, hover labels and clicks that add stops.

## How a stop finds its place

A stop is at the railway nearest its `Position` within 25 m (`STOP_REACH`), or at its `Station` railway when that's set. Within 25 m of the railway's platforms it snaps to their middle and opens the doors on the platforms' sides; elsewhere trains stop but no doors open. Its name is its `StopName`, else the railway's `StationName`, else "Stop N".

## Station signs

A TransitLine is a generator (`core::spline::is_generator`; its TransitStops are kept, `kept_in_generator`). At each station it calls at it puts up, as MeshParts it makes again when any line or railway changes:

- **StationPylon**: 1.5 m beyond the platforms' start (or their end, when they start at the railway's), behind the first platform, its two faces turned along the line. A charcoal pylon (30 by 100 in) with a train-front pictogram on a white tile, the station's name, and each line calling there as its disc and name.
- **ArrivalBoard** and **ArrivalBoardScreen**: on each platform, 44% along it, on a post at its back, the board (60 by 20 in, lit) held out over the platform with its lowest edge 2.3 m up, both faces turned along the platform. Each row is a line's disc, where its trains go from that platform (the leg's last stop; "Loop via" the next stop on a loop; "Terminates here" for a line whose trains only end at that platform), and when. While editing, when is "every N min"; in a game it counts down to that line's next train there ("3 min", "1 min", "Arriving" within half a minute or while one stands at the platform), the screen part's model swapped as the words change (`Generators::run_transit`, from the script runtime's frame). With no rows it says "No service"; a line with no route yet says "Not in service".

A station's signs belong to the first line in the tree calling there, so lines sharing it share one set; delete that line and the next one puts them up. The look is our own (`procedural/src/signs/faces/transit.rs`): a disc in the line's colour with a thin ring and its badge letters, amber words on a black board. Minutes to the next train come once trains run the line.

Code: `procedural/src/transit/signs.rs` (`inputs`, `make_line_signs`, `board_rows`, `Boards::run`); faces `signs::faces::{station_pylon, arrival_board}`.

## Timetable

`procedural/src/transit/timetable.rs`: `LineTimetable::new(route, settings)` is when a line's trains are where, on the clock every device shares (`signal_clock`, seconds since 1970), so boards and trains never disagree and nothing is sent between devices. A train goes round the whole route for good, easing in and out of each stop at 0.9 m/s² and waiting `StopTime` at each (a turn-back's wait at the end once). Its trains are spaced evenly round it, as many as `vehicles_needed` says for Every (one on single track): train `k` is where the first was `k` headways ago (`phase`, `place`). `next_at(leg, stop, now)` is the seconds to the next train at a stop (0 while one stands there); `when_words` is what a board says. The Lines panel's round trip (`round_trip_seconds`) is the timetable's round. The trains that will run a line (the trains thread's `make_on_route`) are placed by `place(phase(k, now))`.

## Announcements

`procedural/src/transit/announce.rs`. Each ArrivalBoardScreen has a **PlatformSpeaker**, a Spatial Sound heard from 8 m and fading out by 45 m. Half a minute before a train comes (`PLATFORM_BEFORE`) it plays the attention chime with its words as the Sound's `Caption` ("A Copper Line train to Harbor Point is arriving."), so every player who hears it reads it too ([captions](../scripting/api-sound.md)). The chimes are made by the engine (`chime_wav`: three rising notes for attention, three short beeps for the doors; kept in `Assets` as `:runtime/transit-chime-*.wav`), our own, not a real system's.

A voice line is the same words read aloud: when the project has `assets/voice/transit/<words>-<hash>.wav` (`voice_file`, the first four words and a hash of the whole), the board's **PlatformVoice** Sound plays it 1.6 s after the chime (`VOICE_AFTER`). Without one, the announcement is the chime and its caption. A train's own announcements (`round`: welcome, next stop, arriving, doors closing, from `LineTimetable::stop_times` and the `Wording` templates) play from each train's speakers as its timetable reaches them (see Trains); `all_words` lists every announcement a world can make, platform and train.

**Make voice lines** (the Lines panel's step 4, `editor/src/app/transit_voices.rs`) reads every announcement without a voice line aloud with the voice add-on ([voices](voices.md)): Qwen3's described voice with an announcer we describe in words (nobody real), else a preset voice, else ZONOS3, one line at a time on the add-on's own thread, each saved where the game looks for it. Without the add-on the step says how to install it and that announcements chime and show their words until then. Voice lines are the project's own files; none are in the engine's repository.

## Trains

`procedural/src/transit/service.rs`. A line makes a Model for each train its timetable runs ("Train 1", "Train 2", …, as many as `vehicles_needed`), made again with its signs and never saved. In each is a hidden part, **TrainSpeakers**, that rides the route at the train's middle, 2 m above the rails, where `place(phase(k, now))` has it in a game, carrying **TrainSpeaker** (the chime, its words the caption) and **TrainVoice** (the voice line), heard to half the train's length and 10 m beyond. As the timetable passes each announcement of the line's round (`announce::due`) the train says it: its welcome and where it goes, the next stop, the stop's name as it slows with the doors' side and changes, the doors closing. While editing they stand still and say nothing. The cars come from the trains thread's `make_on_route`, put in the same Model.

## The Lines panel

Insert ▸ Transit Line (or **New metro line** / **New train line** in the panel) makes a line with a made-up name, colour and badge (Copper Line C, Teal Line T, Plum Line P, …, never a real system's), selects it, opens the Lines panel and turns **Add stops** on. Steps:

1. **Name and colour**: name, badge (up to 3 characters), colour, Metro or Train.
2. **Stops**: Add stops, then click stations in the Scene view in order; each click is one undo step and the line stays selected. Each stop has a name box, ↑ ↓ to call earlier or later, and ✕. What keeps the line from running is said in red under the stop it's about.
3. **How it runs**: Turn back at each end or Loop, Every (minutes), Cars, Top speed, Wait at stops, and how long a round trip takes and so how many trains run it. Lines don't run their own trains yet, so a note under these says to insert a Train on the railway (Vehicle ▸ Train) to see one in Play; the Transit Line insert tip says the same.
4. **Announcements**: **Make voice lines (N)** reads the N announcements that have no voice line yet aloud and saves them in the project, with a count while it works; it says when every announcement has one, or how to install a voice.

Bus lines wait for the city bus (the button is greyed, its tip saying they aren't ready yet).

Other pointers for newcomers: the ribbon's Road button tip says it draws railways too, the Vehicle button tip names Train, and the Roads panel says to set Station before drawing when a railway kind is picked.

## Tests

`procedural/src/transit_tests.rs` (routes on double track, joins either way round, gaps, sharp joins, loops, names from stations, problems in words) `procedural/src/transit/signs_tests.rs` (a pylon and a board per platform at each station, one set where lines share a station, each board's rows, each line's own colour on the signs, boards counting down in a game by the timetable, a platform speaker chiming and captioning each train half a minute before it comes, a made voice line read after the chime), `procedural/src/transit/announce_tests.rs` (each train's announcements and when, the wording, the chimes), `procedural/src/transit/service_tests.rs` (a Model per train with its speakers, made again as many; in a game the speakers ride the whole route and say each stop), `procedural/src/transit/timetable_tests.rs` (a round's runs and waits, standing at a stop exactly when the board says so, trains a headway apart, loops, the words), and `editor/src/app/transit_lines_tests.rs` (`a_new_line_takes_its_stops_from_clicks_and_draws_its_route`, `stops_trade_places_and_gaps_are_drawn_where_no_railway_joins`).
