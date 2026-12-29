---
date: 2026-12-26
history: Specialized editors (Tree Studio) full pine tops, needle tufts with light tips, a bottle-brush Pine Sapling
pages: Editor/Specialized-Editors
by: Claude
---

- **Pine tufts and sapling brushes** (`procedural` `tree/`, `assets/trees/textures/bake.py`): up the top of a tree each limb's leaves start nearer its base, so the top is full instead of a few loose cards (`TOP_FULL`); the pine needles are dark where they leave the shoot and light at their tips, and the any-colour needle picture leaves room for the light tips instead of clipping them to one flat tone (`paint_mean` 0.6, the three species in it a half again as bright); the White Pine is a lighter green with fewer, bigger tufts (100,000 triangles, was 110,000); the Pine Sapling is four whorls of upturned shoots, each a bottle brush of needles, with no twigs (about 6,000 triangles, was 20,000). `TREE_GENERATOR_VERSION` 37.
