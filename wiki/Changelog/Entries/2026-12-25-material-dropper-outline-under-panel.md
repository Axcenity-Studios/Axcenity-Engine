---
date: 2026-12-25
---
- **Material dropper: hover outlines stay under the tool panel** (`editor` `app/material_dropper.rs`, `app/chrome/panes.rs`): the washes and outlines of what a click will cover are drawn on the Scene view's own layer, so the Material tool's panel and any window over the view stay on top (they were drawn over the panel's text, found in the PC click test of the reaches). The words by the mouse stay on top, like a tooltip.
