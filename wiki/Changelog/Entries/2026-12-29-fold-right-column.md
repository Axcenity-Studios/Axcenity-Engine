---
date: 2026-12-29
---
- **The right column folds to a strip** (`editor` `layout/fold.rs`, `app/fold.rs`): off by default; the » button on the right column's tab bar, View › Fold the Right Column or the palette folds the Explorer and Properties to a 40-point strip of tabs and gives the Scene the room (47 clickables with a part selected, from 106). A strip tab slides its panel out over the Scene and back on Escape or a click elsewhere; selecting never opens it; the fold is saved with the layout and unfolding puts the column back as it was. Tests `folding_takes_the_right_column_out_and_unfolding_puts_it_back`, `the_right_column_folds_to_a_strip_and_a_tab_slides_its_panel_out`. `docs/editor/shell.md`.
