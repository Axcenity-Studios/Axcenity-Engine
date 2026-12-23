# Units and lengths

How long a unit is, the unit the editor shows lengths in, lengths typed with a unit, and importing at real size. Milestone M0 of the engineering toolkit plan (Paul, 2026-12-23). Code: `core/src/units.rs`, `editor-kit/src/lengths.rs`, `editor-kit/src/number_math.rs`, the import dialog's Settings tab (`editor/src/import_dialog/settings.rs`).

## The unit

- **1 unit = 0.35 m.** The 1.75 m default humanoid is 5 units tall, and physics, characters and saved worlds are tuned to that. `core::units::UNITS_PER_METRE` (5 / 1.75) and `METRES_PER_UNIT` are the one place this is written. Sound (`core::sound::UNITS_PER_METRE`), firearms (`gameplay::firearm::UNITS_PER_METRE`), the default humanoid (`project::STUDS_PER_METRE`) and VR (`vr-play`) read it from there.
- Paul decided on 2026-12-23 to keep 0.35 m rather than change to 1 m, because a change would re-tune physics, characters and every saved project.
- Two looks use their own scale on purpose, and aren't unit conversions: water waves take gravity as 35 units/s² ("about real gravity at 0.28 m a unit", `docs/rendering/water.md`), and distance haze counts a unit of haze as 2 m of air (`AIR_METRES_PER_STUD`, `docs/rendering/fog.md`). Both were tuned by eye. Changing them would change how scenes look, so they stay until physical light units (milestone M7) revisit the atmosphere.
- Axes: Y up, right-handed. The sun rises at +X, so +X is east and −Z is north (`core/src/sun.rs`).

## Showing lengths

- **Settings > Viewport > Units > Show lengths in**: Units (the default, 3 decimals, no suffix, as before), Millimetres, Centimetres, Metres, Inches, Feet, or Feet and inches (`5' 8 7/8"`, to the nearest sixteenth). It's saved between runs (`lengths`, `LengthUnit::key`), and it applies to every project.
- Where it shows: the movement guide's distance (`viewport/move_overlay.rs`), the measuring grid's corner label ("Grid 0.35 m, heavy line every 3.5 m"; the numbers along the rows stay in units), floor plan wall, opening, stair and railing sizes (`viewport/floor_plan.rs`), and sketch sizes (`viewport/sketch.rs`).
- Properties boxes still show and store units. Only what's typed into them can carry a unit (below).
- `editor_kit::lengths::{set, shown, text}` hold the choice for the whole editor, as the interface language is held. `core::units::format_length(units, unit)` writes one.

## Typing a length with a unit

Any number box that takes typed math also takes a unit after a length (`number_math::evaluate`). It's worked out into units:

| Typed | Means |
|---|---|
| `2m`, `1.75 m` | metres (`1.75 m` is 5 units) |
| `30cm`, `450 mm` | centimetres, millimetres |
| `6ft`, `6 feet`, `6'` | feet |
| `4in`, `4"` | inches |
| `3u`, `2 units` | units (as a bare number is) |
| `5' 6"`, `5'6"`, `5ft 6in`, `1m 20cm` | lengths one after another add up |
| `6 1/2"`, `5' 6 1/2"` | a mixed number is one number |
| `1/2"`, `2*1.5m`, `(1+2)m`, `1m*2` | a unit applies to the math before it |
| `+=1m` | a change, as with any `+=` |

A thousands gap is a space before exactly three digits (`1 000`). That keeps `6 1/2` a mixed number, where it used to read as 61/2. A bare number is in units. A unit means the same in any box, including an angle or brightness box.

## Importing at real size

The import dialog's Settings tab has a **Real size** button beside Scale's `1` and `0.01`. It sets the scale to 2.857 (`UNITS_PER_METRE`), so a metre in the file is a metre in the world, and a 1.75 m figure stands as tall as a character. At 1 (the default, unchanged) a glTF, FBX or USD metre comes in as one unit, 0.35 m beside a character. Use Real size for buildings, furniture and CAD models. A preset can save it, as it saves any scale.

## Tests

`core` `units::tests` (the constant, writing each unit, keys, suffixes), `editor-kit` `number_math::tests::lengths_with_units_become_units` and `lengths::tests`, and the editor's settings search test (the new row is found on the Viewport page).
