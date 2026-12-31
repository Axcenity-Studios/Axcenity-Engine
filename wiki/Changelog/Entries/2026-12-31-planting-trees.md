---
date: 2026-12-31
history: Planting trees from the Terrain Studio shows the Place panel's tree cards with their heights, a ghost as tall as the tree, and clicks through crowns to the ground
pages: Engine-Systems/Terrain
by: Claude
---
- **Planting trees** (`editor/src/app/place_plants.rs`, `place_browser.rs`, `layout.rs`). On the beginner's walk the Terrain Studio's Plant a tree or bush opened the Place panel squeezed above the studio, showing only slivers of the cards' tops, and a click by a tree planted the next one on its crown. Now that button brings the Place panel to the front with at least 60% of the column (`Layout::give_height`). Each tree card has a badge with how tall it grows, since trees are placed at their real size (`height_label`, from the recipe's height, the project's own recipe when it has one). The ghost before the click is that tall, and the ground under the mouse is found through the crowns of trees already placed. Tests `a_tree_is_planted_through_another_trees_crown_at_the_height_its_tile_says`, `a_panel_given_height_gets_that_share_of_its_column`. `docs/editor/place.md`.
