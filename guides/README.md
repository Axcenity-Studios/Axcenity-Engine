# Guides

Illustrated, step-by-step HTML guides to Axcenity's bigger tools, written for people new to the engine. Every picture is a real capture of the editor. Open `index.html` in a browser to read them.

| Guide | File |
|---|---|
| Scripting with Luau | `scripting.html` |
| Blocks and the Graph view | `visual-scripting.html` |
| The Animation tab: keyframes and curves | `animation.html` |
| Bones, IK and retargeting | `rigging-and-ik.html` |
| State machines, blend trees and motion matching | `state-machines.html` |
| Sequencer, cameras and filmmaking | `sequencer-and-film.html` |
| Textures and materials | `materials.html` |
| Terrain Studio | `terrain.html` |
| UI Designer, themes and CSS | `ui-designer.html` |
| Character Studio | `character-studio.html` |
| Collaborate | `collaborate.html` |

These sit beside `documentation/` (the Markdown user docs that Learn and the Hub's documentation sync read) rather than inside it: the Hub's sync takes only Markdown and raster images from `documentation/`, and refuses HTML.

## Layout

```
guides/
  index.html, <guide>.html   the pages (generated; see "Editing a guide")
  guides.css                 one stylesheet for every page
  images/<guide>/<shot>.webp the screenshots
  source/                    the page fragments and the generator
```

## Editing a guide

Each page is built from `source/src/<guide>.html`: a few `key: value` header lines (title, group, description, lede, time, level, sample, where), a `---` line, then the article. In the article:

- `[[shot NAME | alt text | caption]]` becomes a figure of `images/NAME.webp`, its width and height read from the file.
- `<h2>` and `<h3>` get ids and `#` anchors; the `<h2>`s make the page's "On this page" list. Link between guides by those ids, such as `animation.html#events-telling-scripts-now`.
- `<pre class="luau">` becomes a highlighted code block (the Hub's `luau-*` classes); `<pre class="text">` a plain one.

Then run, from the repository root (needs Python 3 with Pillow):

```
python3 guides/source/build.py guides
```

It writes every page, the previous and next links between them (the order is `ORDER` in `build.py`) and `index.html`, whose cards are grouped by each guide's `group`.

## Screenshots

The captures come from the editor's own renderer, drawn offscreen by the ignored test `guide_snapshots` (`crates/editor/src/app/guide_snapshots.rs`). Each shot opens a fresh copy of a sample project, sets up the state (a script open, a camera looked through, a terrain tool picked) and saves `guide-<name>.png` at 1600 × 900. No graphics card is needed: on Linux it runs on Mesa's software Vulkan (lavapipe, `mesa-vulkan-drivers`).

```
RUST_MIN_STACK=16777216 AXCENITY_SNAPSHOTS=/tmp/shots \
  cargo test -p axcenity-editor --bin axcenity-editor guide_snapshots -- --ignored
```

`TOUR_ONLY=<parts of names, comma-separated>` takes only matching shots. Convert each PNG to WebP (quality 85) at the path the guide names; `source/shots.py /tmp/shots guides/images` does it with the mapping from test names to guide images. Look at every picture before committing it: a capture shows exactly what the editor draws, including a temporary folder's name or a half-loaded model.

## Porting to Axcenity Hub

The pages use the Hub's own documentation classes (`docs-article`, `docs-crumbs`, `doc-prose`, `doc-code`, `doc-table`, `doc-figure`, `doc-caption`, `doc-anchor`, `docs-pager`, `luau-*`) and its colour tokens (`--color-panel`, `--color-fg`, `--color-ink` and the rest), with dark as the default and light under `html[data-scheme="light"]`, as the Hub does. To move a guide into the Hub:

1. Copy the `<article class="docs-article">` element into a Hub template that extends its base layout. Everything outside the article (the `guide-site` header) is for reading the files on their own.
2. In `guides.css`, drop the **TOKENS** and **BASE** sections (the Hub defines both) and the **THE HUB'S DOCS CLASSES** section (a copy of the Hub's). Add the **GUIDE EXTRAS** section to the Hub's `source.css`: it's plain CSS on the Hub's tokens, so Tailwind's build keeps it as is.
3. Copy `images/` to the Hub's static files and point the `src` attributes at them (for example with `{% static %}`).
4. Point the links between guides at the Hub's URLs.

No script, web font or build step is needed by the pages themselves.
