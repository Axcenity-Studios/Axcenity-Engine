# The README's pictures

Every picture on the repository's front page (`README.md`) is in `assets/readme/` and is made here from **real captures of the engine**: the editor with a real project open, and games drawn by the engine's own renderer. Nothing is mocked up or redrawn; the frames around the captures are drawn in the Axcenity Hub's look.

## Branding

The frames follow the Hub's website (Axcenity-Hub `styles/source.css`, `templates/marketing/home/`), so the README and the site read as one product:

- **Colour**: the editor's dark theme as the Hub uses it (`#171717` page, `#1E1E1E` panels, 1 px `#303030` lines, `#E8E8EA` text), and the Hub's light storm grey for light mode (`#CACCCE` panels, `#111214` text). The chrome is monochrome; the one accent is the selection blue (`#19A0FF`, `#0B67B8` in light), used for the main button, the badge dot, links and the callout numbers.
- **Type**: Plus Jakarta Sans for headlines (the Hub's `.headline`/`.display`), Inter for text, JetBrains Mono uppercase with wide tracking for micro labels (`.micro`). The fonts are the ones in `assets/fonts/`.
- **Pieces**: the Hub's 1 px panels with the dot grid, its version badge with the accent dot, its outlined oversized step numerals and line icons (the workflow strip's), and its "Engine capture · …" caption on every capture.
- **Logo**: the white wordmark from `assets/branding/` on the photo banner.

Pictures with chrome come in `-dark` and `-light` versions; the README picks one with `<picture>` and `prefers-color-scheme`, as GitHub supports. The banner is photo-led and has one version.

## Making them

1. **Capture** on a desktop GPU (hardware ray tracing on), from a checkout of this repository, with the showcase projects in `$AXCENITY_PROJECTS` (Desert Homestead and Overgrown Street, which aren't in the repository):

   ```bash
   export AXCENITY_README_PLAN=scripts/readme/plan.json AXCENITY_README_SHOTS=<folder> \
          AXCENITY_PROJECTS=<folder with the projects> AXCENITY_RAY_TRACING=1
   cargo test -p axcenity-editor --release --bin axcenity-editor --no-run
   cargo test -p axcenity-editor --release --bin axcenity-editor readme_game_shots -- --ignored --test-threads 1
   README_ONLY=editor-homestead cargo test -p axcenity-editor --release --bin axcenity-editor readme_editor_shots -- --ignored --test-threads 1
   ```

   `crates/editor/src/app/readme_shots.rs` reads the plan. `readme_game_shots` draws each game shot with the editor's Render Movie job (Ultra, every ray traced effect, 120 warm-up frames so TAA and GI settle): a still from a view (`eye`, `target`, `fov`), a frame of the project's own sequence (`at`), or a run of frames (`from`, `to`, `fps`) for the animated clip. `readme_editor_shots` opens the project in the whole editor offscreen on the same card, points the Scene camera, selects an object, opens a panel or presses Play, draws until nothing is loading, and saves the picture with a JSON of where each panel's tab was drawn (for the numbered callouts). Run one editor shot per process (`README_ONLY`): each opens a whole project. The projects are opened in place and nothing is saved to them, though the import step may refresh their model cache in `.axcenity/imported/`.

   The editor pictures for the Logic card and the Script step are the guides' own captures (`guides/images/`), made in the cloud by `guide_snapshots` (see `guides/README.md`).

2. **Build** the pictures (needs Pillow with WebP and Google Chrome or Chromium):

   ```bash
   python3 scripts/readme/build.py <captures folder>          # all of them
   python3 scripts/readme/build.py <captures folder> --only features,steps
   ```

   Each picture is a small HTML page (the Hub's tokens, fonts and panels) around its captures, rendered by headless Chrome at twice its size and saved as WebP (the buttons as PNG). Captures are cropped and scaled, never retouched.

| File | What | Captures |
|---|---|---|
| `hero.webp` | The banner: wordmark, badge, headline and pitch over a ray traced frame | `homestead-crane` |
| `button-*-{dark,light}.png` | The link buttons under the banner (Download is the accent) | none |
| `feature-*-{dark,light}.webp` | The four pillars (the Hub's Renderer, World, Logic, Editor), each linking to its docs | `street-canopy`, `editor-terrain`, the guides' Blocks view, `editor-homestead` |
| `step-*-{dark,light}.webp` | Build, Script, Test, Export | `editor-homestead`, the guides' script tab, `editor-play`, `homestead-porch` |
| `editor-tour-{dark,light}.webp` | The editor with numbered callouts | `editor-homestead`, `editor-homestead-light` (+ their JSON) |
| `gallery-*.webp` | Plain frames of the two scenes | `homestead-truck`, `homestead-porch`, `homestead-hero` (cropped above the tour title), `street-high` |
| `homestead-tour.webp` | Five seconds of the Desert Homestead tour, animated | `homestead-tour/` |

Keep the whole folder small (it's cloned with the repository): about 3 MB now, most of it the animated clip and the gallery.

## Rules

- Captures only of content the repository may show: the showcase projects are built by their own scripts from CC0 sources and the engine's own characters. Never show a model, texture or character whose license doesn't allow it (`docs/project/licensing.md`).
- Axcenity's own names and look only; no other product's branding or likeness.
- When the editor's look changes (theme, ribbon, panels), retake the editor shots; when the README's copy changes, change it in `build.py` too.
