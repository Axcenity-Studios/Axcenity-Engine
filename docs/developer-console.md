# Game Console and logs

Phase 71. A console over the game (F9), a game's own commands (`ConsoleService`), and the player's log files.

## Who has it

- **Editor Play**: always. F9 over the viewport (not while an editor text field has the keyboard).
- **Player, project folder** (`cargo run -p axcenity-player -- crates/samples/projects/x`): a development run, always.
- **Player, built game** (`.axgame`, or one bundled next to the player): only when the project setting is on (`developer_console` in `axcenity.json`; File ▸ Build Game ▸ Game Console (F9), also in the command palette), or the player is started with `--dev`. Otherwise F9 is an ordinary key for the game. The rule is `player::dev_console::console_allowed`.

## The console

`axcenity_ui::DevConsole` (`ui/src/console.rs`) keeps the state and draws itself as draw items (`console_items`) over everything, in the top 55% of the view, in JetBrains Mono. While it's open it takes every key; opening it lets go of the game's held keys.

- **Log**: what scripts and the engine printed. `L` cycles the level filter (all, warnings and errors, errors), `S` the side (both, server, client). Lines from the engine have no side and always show. The last 500 lines are kept.
- **Stats**: frame rate (averaged over 60 frames), the last frame's time, the readout line below, each step's time (player: Network, Characters, Agents, Input, Scripts, Physics, Heartbeat, Animation, Draw list, UI, Render and Present wait, the same timer as `--bench` ([benchmarks.md](benchmarks.md)); editor: Scripts, Physics, Audio, Animation), the drawing's numbers (`axcenity_ui::render_lines`: each GPU pass, draw calls, batches, triangles, vertices, items drawn and culled, shadow casters, levels of detail, GPU memory by kind, and while anything is traced a Ray tracing line: items traced, meshes and their triangles, meshes waiting, swaying copies and how far ray traced shadows reach), process memory, then the game's memory by kind (roadmap G7: the Profiler's Memory tab's rows, `core::memory::MemoryBreakdown`, with Lua and the Instances among them; the player asks for it every 30 frames, only while the Stats tab is showing; the editor shows the Profiler's during Play, and both Lua heaps and the Instance count without it), and, hosting or joined, players, the worst ping and the bytes sent and received a second.
- **Commands**: the log with a line to type under it. `Up`/`Down` go through earlier lines, `PageUp`/`PageDown` scroll, `Tab` changes tab, `Escape` or F9 closes.

A typed line is, in order:

1. A built-in (`axcenity_ui::built_in`): `help`, `clear`, `fps` (readout at the top right: frame rate, frame time, the 1% low over the last 1,000 frames, the CPU's work, the GPU's time and what limits the frame, `GPU-bound`, `CPU-bound` or `sync-bound`; `fps full` adds each step and the drawing's numbers; the same command again hides it). The player times the GPU only while the readout or the Stats tab is shown (`Renderer::set_gpu_timing`), so it costs nothing otherwise; the editor's viewport is always timed, `wireframe` (the renderer's wireframe debug view; the player builds `render` with `debug-views` for it), `collisions` (collider outlines from `physics::debug_colliders`, green solid and amber sensors; in the editor, the collider overlay), `noclip` (the character flies through everything: Jump up, Crouch down, no gravity; `Controllers::set_noclip`), `timescale <0–100>` (game seconds per real second), `teleport <x> <y> <z>` (the character's feet, else the fly camera), and `crash` (a panic, to try the crash log; in the editor it stops Play as a crash).
2. A game's command registered with `ConsoleService` (LocalScripts' first, then Scripts').
3. On a device joined to a server elsewhere, a line that reads as a command (`looks_like_command`: a name, then only words, numbers and `_ - . + : , / @`) whose first word isn't a Lua global goes to the server (`Message::Console`, protocol 6).
4. Otherwise Lua, as the editor's Console runs it (server side; client side on a joined device). A command-looking line whose word means nothing to Lua says "Unknown command".

## ConsoleService

`game:GetService("ConsoleService")` (not an Instance; `script/src/console_service.rs`):

- `RegisterCommand(name, help, callback)`: `name` is one word. Typed as `name a b`, it calls `callback(player, "a", "b")` in a task of its own (so it can `task.wait`). A LocalScript's runs on that device; a Script's on the server. A stopped script's commands go with it.
- `AllowedUserIds` (server): the `UserId`s that may run the server's commands from another device, when the player proved that `UserId`: joined a secured server with their key (engineering audit R21.3), or over Steam. On an unsecured (LAN) server nobody else may, since anyone can say any `UserId` there. The host's own device, and single player, always may. Refusals and unknown commands are in the server's log.

Block: **when console command *name* is run, help *text*** (Events), which becomes `ConsoleService:RegisterCommand(name, help, function() … end)` and comes back from Lua.

Tests: `script` `console_service_tests`, `net` `a_joined_players_console_command_runs_on_the_server_only_when_their_user_id_is_allowed`, `blocks` `a_when_command_run_block_runs_its_blocks_when_the_command_is_typed`, `player` `console_tests`, `editor` `dev_console_tests`.

## Logs

Everything the player prints goes through `player::logs::line`: to the terminal, to the log file, and to the console. `log` records go there too (`logs::Logger` wraps `env_logger`).

- The file is `logs/latest.log` in the player's data folder for the game (beside its saves: `axcenity_save::game_folder`). Each start moves it to `previous-1.log`, and those along to `previous-4.log`, so five runs are kept.
- A panic (`logs::install_panic_hook`) writes `panic: message (at file:line)` to the log, followed by the build (version, commit, profile), the OS and architecture, the thread and a backtrace (`axcenity_release::crash::details`, captured whatever `RUST_BACKTRACE` says; release builds keep line tables, `dist` builds name functions only), then prints "The game crashed: … The log is at …" on stderr before the player exits. On Windows a release player has no console window (`windows_subsystem = "windows"`), so when nothing shows its standard error it also shows the message in an error dialog box (`axcenity_release::console::tell_error`); run from a terminal, it prints there instead.

- The editor and the dedicated server write the same report to a file of its own (engineering audit EA08-7, `axcenity_release::crash::install`): `crash-<seconds>-<pid>.log` in `Crashes` (`crashes` on Linux) in the engine's data folder (`%APPDATA%\Axcenity\Crashes`, `~/Library/Application Support/Axcenity/Crashes`, `~/.local/share/axcenity/crashes`), after the standard panic message, and say on stderr where it went. The newest 10 are kept. A panic the editor survives (Play, asset loaders, the MCP server) is written too.
- **Crash reports from test games** (a testing feature, Paul 2026-12-22; `player/src/crash_reports.rs`): a game whose `axcenity.json` has `"crash_reports": {"url": "https://axcenity.com/api/v1/crash-reports/", "key": "axcr_…"}` (an `https://` address, or `http://` to this computer; the key comes from axcenity.com's Crash reports page, which only the site's superusers see, and there is no editor setting) also leaves the panic and the report above, scrubbed (`axcenity_release::crash::scrub`: user names in home folders, email and IP addresses; cut to 500 and 32,000 characters), in `logs/pending-crash.json`. Nothing is sent while the game goes down. The next start deletes the file first, then shows the panic in a dialog ("<game> closed unexpectedly", **Send report** or **Don't send**) and only on Send posts it once, on a thread of its own (`Authorization: CrashKey <key>`, JSON: `panic`, `report`, `game`, `game_version`, `engine_version`, `commit`, `os`, `arch`). A game without `crash_reports`, a `--bench` or `--replay` run, and Android and iOS (no dialog yet) never ask or send. What the site does with it: the Hub's `docs/architecture/crash-reports.md`.
- A lost graphics device (a driver reset or timeout, the card removed) is logged as an error by the player's renderer and the editor (`axcenity_render::adapters::watch_device`) instead of passing silently. wgpu's uncaptured errors keep their default, a panic, so they get a report.

Tests: `logs::tests::a_forced_panic_leaves_a_log_with_the_panic_and_says_where_the_log_is`; `release` `crash::tests` (the report's contents, a forced backtrace, keeping the newest 10, the hook writing a file, scrubbing); `player` `crash_reports::tests` (asked once and sent only on yes, a damaged or orphaned file dropped, the request's key and JSON).
