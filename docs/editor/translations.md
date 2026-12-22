# Editor translations

The editor's own interface text in other languages: the language setting, the catalogs, how text is marked for translation, and the fonts for Chinese, Japanese and Korean. Games' own text is not covered here (game localization is a separate, later piece of work).

## What the person sees

**Settings › Appearance › Language** lists **Match my computer (…)** and every language, each named in itself and in English ("Deutsch (German)"). The choice is saved with the rest of the appearance (`Appearance.language`, `"system"` for Match my computer) and applies at once, without a restart.

Languages: English, Simplified Chinese (`zh-Hans`), Russian (`ru`), Spanish (`es`), Brazilian Portuguese (`pt-BR`), German (`de`), Japanese (`ja`), French (`fr`), Korean (`ko`), Polish (`pl`), Turkish (`tr`) and Italian (`it`): the biggest Steam languages after English. Arabic, Hebrew and the Indic scripts are left out because egui doesn't shape right-to-left or joined text yet.

**Match my computer** reads the operating system's language (`sys-locale`) and takes the closest catalog: `pt-PT` uses Brazilian Portuguese, `zh-TW`, `zh-HK` and `zh-Hant` stay English (there's no Traditional Chinese catalog), and `C`/`POSIX` mean English. `AXCENITY_LANGUAGE=de` overrides the computer's language, for trying a language without changing the OS.

Text not translated yet stays English in every language; the setting's note says so.

## What is translated so far

The first pass covers the window chrome and the start: the menus (File, Edit, View, Viewport, Debug, Help and the native macOS menu), the ribbon (tabs, groups, buttons, tooltips), the toolbar and Play-in settings, the start screen (navigation, Projects, Characters, Team, Learn, Documentation, API Reference, its dialogs), the Welcome page, panel and layout names, view modes, gizmo tool names, theme and accent names, and Settings (every page's labels and hints, and the names universal search finds).

The second pass adds the Explorer (its filter, row badges and right-click menu), Properties (section titles, the Advanced group, multi-selection notes, file, sky, sound, clip and curve pickers, prefab overrides, attributes and tags) and Output (its toolbar, empty state and filter). Property names themselves are API names and stay English.

The third pass adds Tree Studio (its picker, every section, slider and hint), Character Studio (the character workspace's toolbar, browser, filters, wardrobe, sliders, face expressions, stage and comparison, and the Expressions, Lip Sync and Face Rig tabs) and the Sequencer (lanes, inspector, Add menu, timeline hints, rendering). It also picked up icon buttons missed in the earlier passes.

The fourth pass adds the Animation editor: the opener and New menu, the clip editor (dope sheet, curves, key tools, poses, retargeting, the timeline), the state machine editor (the simple chain view, graph, inspector, transitions, parameters, layers, blend trees, blend spaces, motion matching), the rig tab and motion capture. Default names that a script or a saved file reads (the parameters Speed and Jump, the layer Upper Body, the class name Clip) stay English.

The fifth pass adds Model Studio: the mode bar and its tips, the Mesh menu (every operation and its hint), the tool panel, the rig steps (skeleton, weights, test pose), paint and its layers, sculpt, the UV editor, modifiers, materials and face paint, LODs, collision, bake, surface and physics, the game-ready checks and the status-bar hints. Words that mean something else elsewhere in the editor use a context key: `tr_ctx("mesh", "Face")`, `tr_ctx("bone", "Length")` and `tr_ctx("texture", "Bake")`. Plurals built in code ("{n} cut{s}", "{n} check{s} to review") stay English for now.

The sixth pass adds UI Designer: the toolbar (scale modes, design size, preview screens), the tabs, the element palette, the component palette and its groups, the inspector sections (position and anchor, text, widget, bevel, slice, states, code and animation), the style panel and the ready-made style sets, Pages, the Strings tab and Live Preview. What a game saves stays English: the names given to inserted components and elements, CSS values, class names and property names (Text Scaled, Orientation values Horizontal and Vertical, Toggle styles Switch and Checkbox). The tables of component names, style sets, screen sizes and scale modes are `tr_key` and are translated where they're drawn.

The seventh pass adds the world-building panels: the Terrain Studio (its tabs, the tool palette's names and hints, every brush and generator setting, layers, auto-material rules, biomes, scatter rules, grass, water, tiles and world presets), the Scatter panel's palettes, items and decals, and the Weather inspector. What a game saves stays English: the names of preset biomes, ground layers, grass types, scatter rules and world presets (they become Instance names, and Wild Meadow or Forest Grass are matched by name), property names and values (Precipitation None, Rain, Snow and Sleet are drawn translated but written in English), the default palette name, and undo labels. The grass presets' hints and the layer maps' labels are `tr_key` and are translated where they're drawn. Unit suffixes on sliders (" units", "°", " st") stay English.

The eighth pass adds the building tools' side panels (move, scale and rotate settings, pivot editing, Paint, Material, Anchor, lights, glow and emitters, and the angular copy and Extend tools), the Team Board (its views, the add bar, item cards, checklists, links, comments and the goal list), the Animator inspector, the Render movie window and the Data Table editor. The Team Board's kinds, priorities, severities and statuses come from the `teamwork` crate as English names; they're listed once as `tr_key` in `team_board.rs` and drawn with `tr`, so the board file on disk stays English. The Data Table's column kinds are `tr_key` too (Vector3 stays as it is). Still English: the transform rows (Position, Orientation, Size are property names), material and light property labels, undo labels, the sample hints `Melee, Ranged` and `{ "tag": "…" }`, the date hint YYYY-MM-DD, and data-table test fixtures.

The ninth pass adds the model import dialog (objects, materials and maps, animation, packages, settings and presets) and the animation import window, the Camera view panel, Collaborate (sharing, joining, collaborators, invites, recovered changes and the Collaborate settings page), the project repository window (GitHub sign-in, connect, history and conflicts), Version History and backups, Plugins, the Material editor (values, shading, water, maps, graph and shader), Layers and Regions, and the Input map. Still English: undo labels (such as "Move {name}" and "Rename layer {old} to {new}"), Output messages, the material editor's field names that name undo steps, the default names a new layer or clip gets, class and property names (Position, Orientation, Anchored), and the import summary that is built from counted English words. The Material editor's presets are `tr_key` and drawn with `tr`.

The tenth pass adds the Block editor: the palette and its categories, every block's words, the Lua preview, the Graph view's node titles, pin names and menus, and the wiring messages. A block's sentence is translated piece by piece (`label(tr("set color of"))`), so a language with another word order reads it in the block's order; short pieces that mean something else elsewhere use `tr_ctx("block", …)` (to, of, at, for, into, when), and pin names that clash use `tr_ctx("graph", …)` (Target, Filter, Side, Body…). Graph nodes translate their titles and pin names where `graph/nodes.rs` builds them, so `block_names` and `value_names` return `Vec`s now. Still English: the Lua keyword blocks (local, while, function, return…), default block values and example names (Health, Hazard, Hello!), class and property names, single-letter pins (A, B, R, G, H, S, V, T) and Lua names such as KeyCode and Nil.

The eleventh pass adds the Axcenity Account window (File > Axcenity Account…: sign-in, storage, sync and the cloud project list). The sync stages are named in `app/cloud_account.rs` (`stage_words`), since the `cloud` crate has no `locale` dependency, and "5 minutes ago" style times go through `tr_args`. Still English: Output log messages and the default folder name "Cloud project".

The twelfth pass adds the Assets panel (its sources, folders, favorites, tiles, menus and dialogs, packages and global assets), the Downloaded and imported list, Check Assets, and the viewport tools: the view mode hints, the FPS and grid snap tooltips in the viewport bar, the grid, LOD, overdraw, ray hits and path tracing legends, the light probe and streaming overlays, the ray tracing badge and the Wind Dial. Counted phrases are whole sentences, one for one and one for more ("1 problem", "{count} problems"), so each language can word them its own way; Polish and Russian put the number after a label ("Problemy: {count}") because one plural form can't fit every number there. The package summary ("1 model, 25 textures") is built from `tr_key` pairs. Still English: Output log messages (the constraint tool's prompt), the frame log, Instance names such as Baseplate, property names (Position, Size), the default names Package and Prefab, and the sleeping-body "z".

Still English on purpose: product and feature names (Model Studio, Tree Studio, Character Studio, Sequencer, Explorer, UI Designer, Event Graph, the Strings tab, Profiler, Collaborate, Axcenity Shield, Play, Stop), class and API names, theme proper names (Dracula, Nord…), code samples, the Graphics page's measured-cost notes and the settings-search descriptions. Text built with `format!` outside the studios and the property tooltips that come from the class reference come in later passes.

## How it works

The `locale` crate (`crates/locale`) has no egui. Catalogs are JSON objects in `assets/locales/<code>.json`, keyed by the English text, embedded with `include_str!` and parsed the first time a language is used. English has no catalog: the key is the text.

- `tr("Save")` returns the current language's text, or the English if the catalog has none.
- `tr_args("Match my computer ({language})", &[("language", &name)])` fills `{name}` placeholders after translating, so a translation may move them.
- `tr_ctx("theme", "Light")` looks up `"[theme] Light"`, for an English word with two meanings (the theme, the lamp).
- `tr_key("Theme")` translates nothing: it marks a literal that is stored (a table entry, a settings-search key) and translated where it is drawn. Settings rows and sections keep English keys so search matching and highlights work in every language; `section()` and the search rows call `tr` when they draw. Properties section titles work the same way: `groups.rs` stores them as `tr_key` because `section_titled` matches the English title to pick its icon and uses it as the header's id (so open and closed state survives a language change), and only the drawn header goes through `tr`.
- `set_language` is called by `theme::install` and `theme::apply` from the saved appearance, so every `tr` after that uses it. Universal search's Settings rows rebuild when the language changes (`current_index` is part of their stamp).

Fonts: the bundled interface fonts cover Latin and Cyrillic. For Chinese, Japanese and Korean, `theme::system_font` asks `fontdb` for a font already on the computer (Microsoft YaHei, PingFang, Noto Sans CJK, Source Han, Yu Gothic, Meiryo, Malgun Gothic, Apple SD Gothic Neo and others, `system_font_families`) and adds it first in the fallbacks as `"System script font"`. Shipping Noto CJK would add about 20 MB per script. If no such font is found, `theme::interface_language` keeps the editor English and the Language setting says which font to install.

## Adding or changing text

Run the tools from the repository root.

- `python scripts/i18n/strings.py check`: every `tr`, `tr_args`, `tr_key` and `tr_ctx` literal in the crates (outside test modules) has a non-empty entry in every catalog, and no catalog keeps keys nothing uses. Run it before committing; `cargo test -p axcenity-locale` checks that translations keep their `{placeholders}` and a closing "…".
- `python scripts/i18n/strings.py missing de`: the strings German lacks, as JSON to fill in; `add FILE.json` merges a filled `{code: {english: text}}` file; `prune` drops unused keys.
- `python scripts/i18n/strings.py wrap FILE…`: wraps the string literals passed to labels, buttons, tooltips and menu items in `tr(…)` and adds the import (`--also=f,g` for local helpers). It also wraps the text of icon buttons (`theme::with_icon`, `menu_button` with an icon, `toggle_value`). Text it can't see needs a hand edit: labels returned from an enum's `label()` (wrap each arm in `tr`), `const` tables (mark them `tr_key` and `tr` them where drawn) and `format!` strings. Read the diff: code samples, API names and stored keys must stay unwrapped (use `tr_key` for stored keys).

Writing translations: German uses "du", French "vous", Spanish "tú", Brazilian Portuguese "você"; keep product, feature, class and API names in English; keep the trailing "…" on items that open a dialog.

## Tests

- `crates/locale/src/tests.rs`: catalogs parse and share one key set, translations keep placeholders and ellipses, locale fitting, the saved choice.
- `scripts/i18n/strings.py check` (above).
- The editor's settings tests (`app::settings::tests`, `every_searchable_setting_is_found_on_its_page`) still pass with English keys.
