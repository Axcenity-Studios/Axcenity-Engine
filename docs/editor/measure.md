# Measuring

The Measure tool: distances, path lengths, the area inside a closed path, slopes, and the volume and surface area of the selected parts. Milestone M1 of the engineering toolkit plan (Paul, 2026-12-23). Code: `editor-tools/src/measure.rs` (the arithmetic), `editor/src/viewport/measure.rs` (drawing and clicks), `editor/src/app/measure.rs` (the tool's state and the box in the corner).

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

## Not yet

- Clearance checks on floor plans (door swings, stair headroom, ramp slopes) come next, as a Clearances overlay that only reads floor plans (agreed with the building tools thread, 2026-12-23).
- Measurements aren't kept: annotations and dimensions that stay come with milestone M9.

## Tests

`editor-tools` `measure::tests` (segments, closed loops on any plane, slope, every shape's formula, a closed and an open mesh), `core` `units::tests::areas_and_volumes_use_square_and_cubic_units`, the editor's `app::measure::tests` (clicks, Backspace, the readout's lines, a Block's bulk) and `viewport::measure::tests` (Shift's axis, filling an L-shaped loop), and the ribbon and command palette tests.
