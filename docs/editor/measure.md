# Measuring

The Measure tool: distances, path lengths, the area inside a closed path, slopes, and the volume and surface area of the selected parts. The Clearances overlay: floor plans' doors and stairs against building limits. Section views: the Scene View cut open to see inside. The sun study: the real sun for a date and place, and its path. Milestones M1, M2 and M3 of the engineering toolkit plan (Paul, 2026-12-23). Code: `editor-tools/src/measure.rs` (the arithmetic), `editor/src/viewport/measure.rs` (drawing and clicks), `editor/src/app/measure.rs` (the tool's state and the box in the corner).

## Using it

- **Shape > Measure > Measure** (or search "measure", "distance", "area", "volume") turns it on; the button again, or Esc with no points, turns it off. Turning on the Constraint tool turns it off, and the other way round: both take the left button.
- Each click puts a point on the part, terrain or ground under the mouse. With **Snap Points** on, a click near a corner or an edge's or face's middle lands exactly on it, and the part's markers show.
- Each segment shows its length beside it, and a live segment follows the mouse from the last point.
- **Close**: click the first point again (with 3 or more points). The path fills and shows its area. A loop can lie on any plane: a floor, a wall, a roof slope. For a loop that isn't flat, the area is that of its shadow on the plane that fits it best (Newell's method).
- **End**: click the last point again, or press Enter. The next click starts a new path.
- **Shift** keeps the new point straight along X, Y or Z from the last one, whichever the mouse is furthest along. The live segment takes that axis's colour.
- **Backspace** takes back the last point (a closed path opens first). **Esc** clears the path, and a second Esc puts the tool away. Alt + left-drag still orbits.
- Nothing the tool does changes the world, so it has no undo step and isn't saved.

## The box in the corner

The Scene View's top-left corner shows, in the unit chosen in Settings > Viewport > Units ([units.md](units.md)):

- Two points: **Distance**, and when they differ in height, **Rise … over …: a slope of 1 in N (degrees)**. A 1:12 ramp reads "1 in 12.0 (4.8°)".
- More points: **Path length** and how many segments.
- Closed: **Perimeter** and **Area**.
- With parts selected: how many, their **Volume** and **Surface area**, added up.

Areas are in square units, m² for any metric unit, in² for inches and ft² for feet (`core::units::format_area`); volumes the same in cubes (`format_volume`). Plans give room areas in m² or ft², so millimetres still give m².

## Volume and surface area

- A Part uses its shape's formula, not its drawn triangles, so a Ball's volume is exact (`measure::shape_bulk`). A Ball's diameter is its smallest size, and a Cylinder's and Capsule's the smaller of Y and Z, as the shapes are drawn.
- A MeshPart, union or other part with a model uses its triangles (`measure::mesh_bulk`, through `mesh_edit::solid_of`): volume by the divergence theorem, area by adding up triangles. A mesh with holes in its surface (an edge not shared by exactly two triangles, matching corners by position) says "about … (open mesh)": its volume is only a guess.
- Terrain has none. The sum is worked out again only when the selection or the world changes (`World::revision_version`).

## Clearances (Code Checks)

**View > Overlays > Code Checks** (the Clearances overlay; also the **Code Checks** switch in the Floor Plan panel's header, Settings > Viewport "Show code checks", and search "code checks"; saved between runs) checks every floor plan against common building limits. While it's on, the switch says how many notes are amber ("Code Checks · 2", its tooltip "2 to review"), and its tooltip says "All clear" when none are. The checks are design hints drawn from the US residential code (IRC 2024) and the ADA, never a verdict that a building meets a code: the local code and building official decide, and many places amend these figures. Green meets the limit and amber doesn't. The overlay only reads floor plans (`procedural::floor_plan`) and never changes them. The marks are worked out again after the world changes, once nothing is being dragged, at most every 0.3 s (`app/clearances.rs`). They're drawn by `viewport/clearance.rs`.

| Check | Limit | Where it comes from |
|---|---|---|
| Door opening width | 32 in (0.813 m) or more | ADA clear width, checked here against the hole's width |
| Stair riser | 7¾ in (0.197 m) or less | US residential code, IRC R311.7.5.1 |
| Stair tread | 10 in (0.254 m) or more | IRC R311.7.5.2 |
| Headroom over the nosings | 6 ft 8 in (2.032 m) or more | IRC R311.7.2 |
| Risers, and treads, within one flight | within ⅜ in (9.5 mm) of each other | IRC R318.7.5.1, R318.7.5.2 (2024 numbering; R311.7.5 before) |
| A hinged door's swing | not over stairs (or a stairwell from the level below), nor over another door's swing | design practice (stairs: IRC R318.7.6's landing at a door) |
| A room's ceiling | 7 ft (2.134 m) or more over at least half its floor; 6 ft 8 in (2.032 m) in a room named bath, toilet, WC, laundry, powder or utility | IRC R305.1 and its sloped-ceiling exception |
| Anything low overhead in a room (a beam, a duct) | 80 in (2.032 m) or more | IRC R318.7.2's headroom, ADA 307.4's 80 in vertical clearance |
| A way in | each room has a door or plain opening on its walls, or stairs in it or up into it from the level below | |
| A way out of a bedroom | a room whose name has "bed" has a window or a door to the outside | IRC emergency escape and rescue openings |

- **Doors**: each leaf's swing is drawn on the floor as a quarter circle on the side it opens to (`floor_plan::inside_side`), hung as `opening_blocks` hangs it. The note gives the opening's width. For now the swing and width come from the hole, not the frame's inner span. The building tools thread is adding a shared `floor_plan::swings` that the overlay will switch to.
- **Stairs** (straight ones; L, U and spiral aren't checked yet) are measured from what they built, not from their settings. Rays go down onto the stair's own parts every 0.05 units along its line to find each riser and tread, from the floor at its foot to the top of its last riser. A "tread" longer than 2.5 units is a landing and isn't checked. Rays then go up from just past each nosing, past the stair's own parts, to whatever is overhead: the floor above, a beam or a part placed by hand. The note gives how many risers there are, the tallest riser, the shallowest tread and the least headroom. A line marks where the headroom is least.
- **Even stairs** (straight ones): each nosing found every 0.05 units is moved back to its edge (`code_checks::refined_nosings`, to under a millimetre), and treads are compared between edges found on the steps only: the first nosing reaches past the line's start and the last tread ends at the floor above, so those two aren't compared. Risers come from the same walk. The unseen ramp smooth stairs are walked on by (Transparency 1) is left out of the walk, as is every unseen part in the ceiling rays.
- **Door swings** use `floor_plan::swings` (the leaf's own width from its jambs), drawn amber over the usual swing when they reach more than 0.02 units over a stair's outline (`Stair::outlines`), a stairwell from the level below (`Plan::wells_below`) or another opening's swing. A pair's own two leaves don't count.
- **Ceilings** are measured from what the plan built: rays straight up from 0.2 units above the floor, on a grid at least 0.75 units apart (at most about 8 across), kept 0.3 units in from the walls' faces and off stairs and stairwells, to the plan's own first seen part overhead (its ceilings, beams, roofs and the levels inside it). Parts placed by hand outside the FloorPlan, such as furniture, aren't counted. The note gives the ceiling's height, or its lowest and highest when it slopes. A sample at least 0.1 units lower than the samples on both sides of it, across or along, is something overhead (a beam), not a sloping ceiling; the lowest of those is checked against 80 in. A room with nothing overhead (no ceiling or roof) gets no ceiling note.
- **Ways in and out** look a little past each face of an opening's wall at its middle: a door or plain opening with this room on one side is a way in, and one whose other side is in no room is a door to the outside. Room names are read in English only.
- Code: `app/clearances/code_checks.rs` (tests in `code_checks_tests.rs`), hooked in by `clearances()` and `stair_marks`; the panel's switch is `code_checks::toggle`.
- The limits are residential ones, and a project can't change them yet. Ramps come with the building tools thread's PlanRamp, whose MaxGrade (1:12 by default) the overlay will read.

## Overlaps

**Shape > Measure > Overlaps** (or search "overlaps", "interference", "clash") is the interference check (tool comparison stage 9; Fusion's Interference, Revit's clash checks). It lists the parts that go into each other, deepest first, in a window. With something selected it checks only those objects and what's inside them; with nothing selected, the whole Workspace. Each row names both parts and how far one goes into the other (in the length unit chosen in Settings, or "overlap" when two triangle-mesh shapes can't say how far). Clicking a row picks both and frames them in the Scene View, and **Check Again** checks the same objects as they are now. Nothing in the world changes.

- The shapes are the colliders physics uses (`axcenity_physics::overlaps`, `physics/src/overlaps.rs`), whether or not `CanCollide` is on, so a MeshPart counts by its collision shape (its hull, or its pieces with a precise fidelity). Terrains aren't checked.
- Parts that only touch (stacked bricks, a wall standing on a floor) don't count: an overlap has to be deeper than 1 mm.
- The pieces one generator makes (all of a floor plan's walls, floors and roofs; a road's pieces) aren't checked against each other, since they're meant to meet. A part placed through a wall is.
- Code: the window and button are `editor/src/app/overlaps.rs`. Tests: `physics` `overlaps::tests`, the editor's `app::overlaps::tests`.

## Section views

**Model > Measure > Section** (search "section", "cutaway" or "plan view") cuts the Scene View open. It starts as a plan view: everything more than 1.2 m (4 ft, about 3.4 units) above the bottom of the selection, or above the ground with nothing selected, is cut away. The **Section** menu, at the bottom left at first, sets how (a tool menu like every other: drag it by its name, dock it as a tab, close it; `docs/editor/shell.md`, Tool menus):

- **Height**: everything above **Cut at** is cut away. Drag the box, or type a length in any unit (`1.2m`, `4ft`, `+=2`).
- **Box**: only what's inside the box is kept. **Box Around Selection** fits it round the selected objects with half a unit to spare; **From** and **To** are its corners. Its edges are drawn in blue.
- **Off** (or the Section button again) shows everything.

Walls, floors and other closed parts the cut goes through are filled solid in their own colour, a little darker than what's lit, so a cut wall reads as a wall. Clicks go through what's cut away, to select or measure what's inside. Stairs aren't filled: a floor plan stair's steps, landings and railings that the cut would go through are left out whole (`section::whole_items`), so a flight shows its steps up to the cut instead of a solid block (2026-12-29, test `a_stairs_steps_through_the_cut_are_left_out_whole_and_those_under_it_stay`). A section is only for editing: Play and built games are never cut, and it isn't saved with the project.

How it works ([ADR-0067](../../wiki/Architecture/Architecture-Decisions/ADR-0067-Section-Views-Cut-In-The-Pixel-Shader-And-Fill-Back-Faces.md)): the editor puts the planes in `DrawList::section` (`viewport/section.rs` `cut_open`), the renderer's pixel shaders discard what's past them (`sectioned_out`), and solid items are drawn from both sides so their back faces, seen only through the cut, are filled (`fs_capped`), drawn a hair toward the eye so the floor a wall stands on can't show through. Items cut away whole are left out of the draw list, so they cast no shadow into what's kept. Clicks use `Section::clip` to start the ray where the kept part begins.

- **Floor plans**: the Floor Plan panel's level view sets the height through `EditorApp::set_section_height(Some(height))` (world units; `None` shows everything), so its Cutaway is this section. The panel itself belongs to the building tools.
- Limits: parts the cut goes through still cast their whole shadow; open meshes, see-through, cut-out and two-sided parts aren't filled where cut; grass and water aren't cut.

## Sun study

Select **Lighting**: its **Time of Day** rows set the sun, and the Scene View draws the day's sun path round what the camera looks at (`viewport/sun_path.rs`): an amber arc across the sky with a dot each hour and a label every two, the sun where `ClockTime` puts it, and a compass ring on the ground with N, E, S and W.

- **Sun Mode** Simple is the equinox day the engine always had (up at 6, down at 18), from **Clock Time** and **Geographic Latitude** alone. Geographic is the real sun ([../rendering/sky.md](../rendering/sky.md), "The real sun for a date and place").
- **Date** is a slider through the days of its year, shown as the date; type `2026-06-21` to jump (another year too) or a day number.
- **Geographic Longitude** (degrees east, west negative), **Time Zone** (hours ahead of UTC, in quarter hours) and **North Offset** (degrees north is turned from −Z, clockwise seen from above; the compass shows it).
- A shadow study is the Clock Time slider dragged through the day, or Clock Time (and Date) keyed in the Sequencer and rendered with Render Movie.

## Renovation phases

**Model > Measure > Phases** opens the Phases window, for drawing a renovation: what's there now and stays (**Existing**), what comes down (**Demolish**) and what's built (**New**).

- **Mark the selection** sets the attribute `RenovationPhase` (`"Existing"`, `"Demolish"` or `"New"`) on each selected thing in the Workspace, as one undo step; **Clear** takes it off. Something takes the nearest mark at or above it (`phases::phase_of`), so marking a Model, a FloorPlan or one of its walls marks everything in it and everything it builds; what isn't marked is Existing. The window says what the selection is in now.
- **Show in the Scene View** picks the phase view: **Everything** (as built), **Phases in Color** (Existing grey, Demolish red, New in its own colours), **Before** (as it is: New left out), **Demolition** (New left out, Existing grey, Demolish red) and **After** (as it will be: Demolish left out, Existing grey). What a view leaves out is hidden like a hidden layer (`EditorApp::update_layer_sets`): not drawn, not in the Explorer, and clicks go through it. The colours are laid over the draw list after the section cut (`PhaseMarks::tint`; plain parts are matched by where they're drawn, MeshParts by their item ID). Terrain and characters keep their colours.
- The view is this editor's, like the section view: not saved, not sent to others in a Collaborate session, never an undo step. Play shows everything in its own colours.
- The quantity takeoff counts each phase (below, "By renovation phase").
- Code: `core` `renovation.rs` (`Phase`, `phase_of`, shared with the takeoff), the editor's `phases.rs` (the views, `PhaseMarks`) and `app/phases.rs` (the window, `set_phase`, `set_phase_view`). Tests: `phases::tests` (a mark covering what's inside, each view's hidden set) and `app::phases_tests` (one undo step, the views hiding and colouring, Play).

## Quantity takeoff

**View > Panels > World & Scene > Quantities** counts what the world's floor plans and parts are made of, in the unit lengths are shown in (Settings > Units; areas in m², ft² or square units, volumes the same). The figures come from `procedural::quantities` (`quantities.rs`), which reads each FloorPlan and measures what its generators build, so they match the parts in the world:

- **Walls**: each wall's length along its middle, height, thickness, one face's area before and after its holes (doors, windows and openings, kept inside the wall as they're cut), and the volume it fills (its mitred pieces from under the floor to its top, the corner hubs it fills, less the holes). **Summary** adds them up by material (the plan's wall material, or its material file's name).
- **Rooms**: floor area inside the walls' faces less the stairwells through it (0 when the room has no floor), ceiling area the same, the length round it, painted wall face and its baseboard and crown (measured on the strips it builds, so doors leave gaps).
- **Doors & Windows**: a schedule. Openings built alike (kind, preset or Custom, the size of the hole, sill, leaves, how it opens) share a line, with a count and their names as marks.
- **Stairs & Trims**: risers, riser height, the treads and landings built and handrail length per stair; per plan, baseboard, crown and handrail (stairs and PlanRailings), posts and balusters.
- **Parts**: ordinary parts (not made by a floor plan, and not zones or volumes) by class and material, with the volume their shapes fill (a Ball, Cylinder, Wedge or Capsule by its own formula). Mesh parts and unions count by the box round them, marked "about … (box)".
- **By renovation phase**: once anything is marked Demolish or New ([Renovation phases](#renovation-phases)), every wall, room, opening, stair, railing and part carries its phase, Summary adds a table of what each phase adds up to (walls and their net area, doors, windows, floor area, parts; `Quantities::phase_totals`), and Parts gets a Phase column (alike parts in two phases are two rows). CSV adds a "By renovation phase" table after "Walls by material" and the same Phase column in Parts; JSON gives each row a `phase` and adds `phaseTotals`. The door and window schedule doesn't split by phase.
- **Only the plan being edited** narrows it to the floor plan the selection is in, with its levels.
- **CSV…** and **JSON…** (and **File > Export Quantities as CSV… / JSON…**) save the same figures. CSV is one table after another, each with a title and a header naming its unit (`Net area (m2)`), for a spreadsheet; names that start like a formula get a `'` so a spreadsheet never runs them. JSON (`format` 1, `unit`, `plans`, `wallTotals`, `schedule`, `parts`) is for other programs. Millimetres and centimetres write metres; feet and inches write feet or inches.
- Scripts get a plan's own figures with `FloorPlan:GetQuantities(unit)` (`"units"` if left out; the same keys as the JSON's plan, with `unit`, `wallTotals` and `schedule`).

Not counted yet: roofs (their area and pitch), the frames and leaves inside openings as pieces, and sketch bodies' real volume (they count by their box).

## Not yet

- A measured path is kept only by **Keep as Dimensions**, which turns it into Dimension lines ([annotations.md](annotations.md)).

## Tests

`editor-tools` `measure::tests` (segments, closed loops on any plane, slope, every shape's formula, a closed and an open mesh), `core` `units::tests::areas_and_volumes_use_square_and_cubic_units`, the editor's `app::measure::tests` (clicks, Backspace, the readout's lines, a Block's bulk) and `viewport::measure::tests` (Shift's axis, filling an L-shaped loop), the ribbon and command palette tests, `app::clearances::tests` (reading steps from sampled heights, the limits in units, and a floor plan's door swing and a straight stair measured from its parts, matching its own riser count and height), and for section views `render` `renderer::tests::section` (planes kept and hidden, ray clipping, the frame's planes, the shaders validating; two picture tests that need a GPU and skip without one), `viewport::section::tests` (a block over the cut left out, a click through a ceiling to the floor) and `app::sections::tests`; for the sun study `core` `sun::geographic_tests` and `viewport::sun_path::tests` (the equinox day's path, London's long midsummer and short midwinter); for the takeoff `procedural` `quantities::tests` (a box room's lengths, areas and holes, wall volume against the parts built, the schedule, part counts, stairs, trims and paint, the writers' units and CSV quoting, levels' names), `script` `floor_plan_tests::a_script_reads_a_plan_s_quantities_in_metres` and the editor's `app::quantities::tests`.
