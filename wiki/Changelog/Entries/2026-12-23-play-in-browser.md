---
date: 2026-12-23
history: Play menu's Play in Browser (browser plan W5); the web page keeps its cover until frames come steadily, after tracing a 6 s first compile in Chrome's GPU process
pages: Roadmap/Known-Limitations
by: Claude
---
- **Play in Browser** (`editor` `app/files/play_in_browser.rs`, `build_game/web_server.rs`): stage W5 of the browser plan. The Play menu builds the project for the web into the editor's cache folder, serves it on 127.0.0.1 (a std-only file server, no new dependency) and opens the default browser. Details: `docs/architecture/play-mode.md`.
- **Starting cover** (`player-web` `web/index.html`): a Chrome trace on the Fedora PC showed the first frame waiting about 6 s for the GPU process to compile every pipeline in RADV, on cold and warm visits alike, so the page keeps its cover ("Starting…") until frames come steadily. Details and what would make it faster: `docs/architecture/portability.md` (Web, Shaders).
