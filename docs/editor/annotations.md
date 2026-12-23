# Annotations

Review pins and kept dimensions: notes left in the world for someone else to read, and the Measure tool's lengths kept in the scene. Milestone M9 of the engineering toolkit plan (Paul, 2026-12-23). Code: `core/src/annotations.rs` (reading pins and dimensions), `editor/src/app/annotations.rs` (Pin and Keep as Dimensions), `editor/src/viewport/annotations.rs` (drawing them), `scene/src/draw_list/lights.rs` (the pin's marker).

## Using it

- **Build > Measure > Pin** (or search "note", "comment", "review") puts an **Annotation** in the Workspace's **Annotations** folder and selects it. With an object selected, the pin stands half a unit above the top of the object's box and its **About** (`Adornee`) is that object; with nothing selected it stands where the view is centred.
- Type the pin's **Label** (shown beside the pin) and **Note** (`Text`) in Properties. **Status** is Open, In Progress or Resolved; a resolved pin's label is drawn faded. **Pin colour** sets the marker's colour.
- **Author** and **Created** (under Advanced) are filled in when the pin is made: the signed-in account's name (else this computer's user name) and the time in UTC as `YYYY-MM-DDTHH:MM:SSZ`. **Extra data** (`Metadata`) is free text for a tool of your own, such as an issue number.
- A pin has a marker in the Scene View like a light or a camera: click it to select it, drag its Move handles to move it.
- **Build > Measure > Keep as Dimensions** turns the Measure tool's path into **Dimension** lines in the same folder, one for each segment, and the closing one for a closed path. It needs two or more points ([measure.md](measure.md)).
- A Dimension is drawn between its **Start** and **End** with end ticks, its length in the unit chosen in Settings > Viewport > Units ([units.md](units.md)) in the middle, or its **Text** instead when that is set. **Offset** moves the line off the measured points, with leaders back to them.
- Each Pin and each Keep as Dimensions is one undo step. Pins and dimensions are saved with the world, and drawn only while editing: not in Play, and not while looking through a camera.

## Review panel

**Build > Measure > Review Panel** (or search "review") adds a review panel to a saved project, for walking a client or a team through a design in Play or in a built game (M9 part 2). It's a kit, like the game menu: files the project owns and can change.

- It writes `assets/prefabs/Review.prefab.json` (a Screen with a **Review** button at the top right and a hidden panel), `review.css`, `scripts/Review.server.lua` and `scripts/Review.client.lua`, plus the game menu kit's `scripts/LocalGui.module.lua` if the project has none (`project::add_review_kit`, which keeps every file the project has). Then it places the prefab in the Workspace and selects it, as one undo step. A second insert only selects the one already there.
- In Play, **Review** opens the panel:
  - **Pins** lists every Annotation, shown as "label · status", with its text as the tooltip. Clicking one moves your character to stand in front of it.
  - **Options** lists the DataLayerService's VariantSets, with an **As built** button and one button for each variant (the active one is marked). Clicking a variant activates it on the server, so in a hosted game everyone sees the same option.
  - Each pin gets a Billboard label (`ReviewLabel`) in the world, dimmed once it's Resolved.
- The server script answers through SharedStorage: `ReviewOptions` (a NetworkFunction listing the sets) and the NetworkEvents `ReviewChoose` and `ReviewGoTo`. Change the look in `review.css` (`rv-*` classes) or the panel in the UI Designer.
- For a group review, host the game (`--host`) and have the others join.

## Scripts

`Annotation` and `Dimension` are ordinary classes: a script can make them, read `Status` (`Enum.AnnotationStatus`) and list a world's notes. Neither draws anything in a game.

## Not yet

- The review panel can't edit pins: adding or resolving them is done in the editor. A built game has no read-only mode of its own yet.
- Measure doesn't snap to the modeling tools' Guides yet.

## Tests

- `core annotations::tests`: pins and lines are read from the world, statuses by name.
- `editor app::annotations::tests`: a pin about the selection stands above it in the folder as one step; a measured path becomes one dimension a segment, and a closed one closes.
- `editor app::review_kit_tests`: the review panel inserts once, labels each pin in Play, lists and switches the design options and walks to a pin.
- `project tests::the_review_kit_goes_into_any_project_without_touching_its_files`.
