# Panel gallery

A page of numbered pictures of every editor settings panel, to review the
panels without clicking through the editor: the Properties panel for every
object (every section and Advanced fold open), each dock panel (the Terrain
panel once per tool, the building panels in their sample projects), the
Sketch panel and each Character Studio page, every Settings page, the menu
bar's menus and each ribbon tab.

## Drawing it

```sh
python3 scripts/panel-gallery/panel-gallery.py            # ~/Documents/Axcenity Panel Gallery
python3 scripts/panel-gallery/panel-gallery.py --out DIR
```

The script builds the editor's test binary, runs the ignored
`app::panel_gallery::panel_gallery_*` tests (`crates/editor/src/app/panel_gallery.rs`)
and the ribbon test one at a time with `AXCENITY_GALLERY` naming a scratch
folder, crops the pictures and writes `index.html`, `img/` and `state.json`
to the gallery folder. It needs Pillow. The tests draw offscreen through
the kit's `snapshot::Recorder` at twice the size; in the cloud that is
lavapipe (`mesa-vulkan-drivers`). Drawing tests the gallery needs:

- `properties::open_every_section(ctx)` draws every Properties section and
  Advanced fold open;
- `settings::tall_settings_window(ctx, height)` draws the Settings window
  tall enough for a whole page.

## Numbers, changes and notes

`state.json` keeps each picture's number (`P-12`: P Properties, D panels,
S studios, W Settings, M menus, R ribbon), so a number stays with its panel
from one run to the next and a new panel gets the next free one. A picture
that looks different from the last run is tagged Changed with the date,
and its old picture is kept in `img/before/` (the Before button). The page
keeps notes typed under the pictures in the browser and copies them as one
list.

Each picture's tag (New style, Partly new, In progress, Next up, Planned,
Shared controls, Not planned yet) comes from the first matching rule in
`scripts/panel-gallery/status.json`; update it as the inspector overhaul's
batches land.

## Keeping it up to date

```sh
python3 scripts/panel-gallery/panel-gallery.py --install-timer
```

On Linux this makes a git worktree for the gallery beside the checkout
(`<checkout>-panel-gallery`) and a systemd user timer,
`axcenity-panel-gallery.timer`, that every hour runs `--update` there at
the lowest priority. `--update` fetches `origin/main` and redraws only when
something under `crates/`, `assets/locales/` or `scripts/panel-gallery/`
changed since the gallery was last drawn, and the computer is free: load
average under half the cores, at least 16 GB of memory free, and no other
build (cargo, rustc), editor or engine test running. Otherwise it skips
and tries the next hour. `--install-timer --timer-off` installs the timer
switched off. The build uses 2 cargo
jobs (`--jobs` changes it), the timer's run is capped at 10 GB of memory,
and pictures are drawn in a `.drawing-*` folder inside the gallery folder,
not in `/tmp`. Its log:
`journalctl --user -u axcenity-panel-gallery`. Stop it with
`systemctl --user disable --now axcenity-panel-gallery.timer`. No GitHub
Actions are involved.
