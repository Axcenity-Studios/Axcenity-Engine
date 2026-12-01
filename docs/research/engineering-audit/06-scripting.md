# 06 — Scripting and visual development (Agent 06)

Audit of main at 6044416 (2026-11-30), read-only. Scope: `crates/script` (incl. `definitions/`), `crates/blocks`, `crates/blocks-runtime`, `crates/editor-node-graph`, `crates/plugins`, the editor's code tabs, completion, luau-lsp checks and block editor, root `definitions/`, `docs/scripting*`, and the research notes scripting-coverage.md, scripts-in-objects.md, naming.md and native-vector-check.md. No cargo builds were run. Where a claim needs luau-lsp or selene, which aren't in the container, the finding says so.

Existing registers checked so nothing here repeats them: competitive roadmap (G4, G6, G10, section 9, 11.1 matrix), engine-gap-analysis, modernization report (L3, M6), performance-initiative matrix (Scripting row), qa-audit, ADR-0004, ADR-0023 and ADR-0055, and the earlier engineering audit in `docs/engineering/{audit,remediation}` (REM-P0-05, REM-P0-11, REC-P3-02). Findings that overlap those IDs extend them and don't restate them.

## Summary

Verdict: the runtime is strong; the API metadata around it is weak. The Luau runtime is well engineered and well tested. It has an allowlist `safeenv` sandbox with read-only libraries, opt-in `--!native`, a pinned Luau version guarded by tests, a binary-heap scheduler, a compiled-chunk cache, reuse of handler coroutines, `path:line` stack traces, state-keeping hot reload, and a full debugger (stepping, watches, conditions, logpoints, and the scripts' own coroutines). Blocks, the Graph view and UI Event Graphs really do run on one runtime, and the Lua→blocks round trip is lossless by construction (`lua::same_code` plus grey Lua blocks). SC1–SC6 are all built.

Strongest parts: the sandbox and its hardening tests; M6 performance work that was measured and written up; the debugger; `from_lua` with its sweep over every `.lua` in the repo; and one generator that writes the luau-lsp definitions, the API Reference, F1 and `documentation/api/`.

Top 3 problems:
1. **The API has no single source of truth.** Classes, properties, events and enums come from `core`. Methods, value types, libraries, services and globals are written by hand in up to 10 separate places: Rust bindings, `tables.rs`, `docs.rs`, selene's `axcenity.yml`, the highlighter, the Console completer, `from_lua`'s service list, three service lists in `instance.rs`, the plugin `.d.luau` and its test list. Tests check only some of these, and in one direction only. This drift has already produced a real bug (`game.PhysicsService`, EA06-03) and stale lists (EA06-02). The rename-with-aliases work (ADR-0055) would multiply it.
2. **The definitions carry little type information.** There are no abstract classes (`BasePart`, `GuiObject`). `GetService` and `FindFirstChildOfClass` return `Instance`. Events are an untyped `Signal` with `...any`. The editor's own completion knows more than the definitions it shares with VS Code. The editor's checker and the VS Code setup also use different luau-lsp platforms (EA06-04/05/06).
3. **Block kinds are registered in too many places.** There are 209 `BlockKind` variants. Each new kind is described in about 11 per-kind `match`es across 7 production files, including a 2,014-line `write_statement`, a 1,725-line `sections()` and four mirrored visitor functions. The UI Event Graph has its own node catalogue and its own Lua emitter, which duplicate parts of the block translator (EA06-13/14).

Also P0/P1, already on record and still open at this commit: project plugins run without opt-in trust (REM-P0-05, confirmed in EA06-10); the debugger is always installed in editor Play, so every instruction is hooked and `--!native` never runs there (EA06-11, extends REM-P0-11); there is no Luau memory cap while editor Play runs in-process (EA06-12, extends REC-P3-02).

## Inventory

| Subsystem | Status | Key files | Note |
|---|---|---|---|
| Luau via mlua, Luau version pin | 1 | `Cargo.toml:135-147`, `crates/script/src/luau_pin_tests.rs:13-35` | `luau0-src =0.22.0` (Luau 0.740); a bytecode-version test guards the pin |
| Sandbox: allowlist, `safeenv`, read-only libs, bytecode refused | 1 | `crates/script/src/sandbox.rs:21-70,286-360`, `sandbox_tests.rs`, `docs/scripting/sandbox.md` | Hardened in Phase 15; no memory cap (EA06-12) |
| Native code (`--!native`, `@native`) | 2 | `crates/script/src/chunks.rs:136-230`, `native_tests.rs` | Works in the player; never in editor Play (EA06-11) |
| Native `vector` for Vector3 (L3 part 2) | 5 | `docs/research/native-vector-check.md` | Deliberately not yet; the check doc lists what would decide it |
| Scheduler, watchdog, `task` | 1 | `crates/script/src/scheduler.rs:33-60`, `watchdog.rs`, `task.rs` | Binary heap, game-time clock; `task.synchronize`/`desynchronize` exist |
| Script / LocalScript / ModuleScript lifecycle, scripts in objects (G2) | 2 | `crates/script/src/modules.rs`, `lib.rs`, `crates/core/src/class.rs:1144-1146` | No `Enabled` on scripts, no `warn` (EA06-16) |
| Hot reload keeping state (ADR-0023) | 1 | `crates/script/src/hot_reload.rs:1-60`, `crates/blocks/src/hot_reload.rs:1-60` | Rewrites top-level locals on the same line; falls back to a fresh run |
| Errors with stack traces | 1 | `crates/script/src/errors.rs`, `docs/scripting/errors.md` | `path:line: in <function>` with engine frames left out |
| Debugger (G6) | 1 (perf 3) | `crates/script/src/debugger.rs:1-80,1116-1150`, `debugger_tests.rs:187` | Breakpoints, steps, watches, conditions, logpoints, scripts' own coroutines; always on in editor Play (EA06-11) |
| Definitions generator (`axcenity.d.luau`) | 3 | `crates/script/src/definitions.rs`, `definitions/tables.rs` (5,063 lines), `definitions/docs.rs` (6,629 lines) | Classes, props and events generated; methods and types hand-declared (EA06-01, 04, 05, 17) |
| API Reference, F1, `documentation/api/`, examples (SC5) | 1 | `definitions.rs` `api_reference`, `definitions/markdown.rs`, `definitions/examples.rs` | Same descriptions; examples compile-checked |
| In-editor completion, lint, go to definition (G4) | 2 | `crates/editor/src/script_completion.rs`, `script_completion/lint.rs`, `scripts/assist.rs` | Own type follower; no rename, find references or formatter (EA06-15) |
| luau-lsp diagnostics in code tabs | 3 | `crates/editor/src/luau_check.rs:31-40,551-572`, `luau_lsp.rs`, `packaging/luau-lsp.toml` | Shipped (1.70.1); a cold `analyze` per check; platform differs from VS Code (EA06-06); plugin and spec files mis-checked (EA06-07) |
| VS Code setup (File ▸ Set Up VS Code Autocomplete) | 1 | `crates/editor/src/autocomplete.rs:40-60` | Writes definitions, settings and extension hints without overwriting the creator's own |
| selene std (`axcenity.yml`) | 3 | `axcenity.yml:1-24`, `selene.toml` | Stale: 13 globals missing (EA06-02) |
| Syntax highlighter | 3 | `crates/editor-kit/src/lua_syntax.rs:26-66,72-131` | Lua 5.x keywords, no backtick strings (EA06-02) |
| Formatter | 6 | — | No StyLua or "Format Document" (EA06-19) |
| Game tests (`describe`/`it`/`expect`, Phase 53) | 2 | `crates/script/src/spec.rs`, `crates/testing`, `docs/project/game-tests.md` | Works; no type definitions for its globals (EA06-07) |
| Script package manager | 6 | — | Not recommended now (see the last section) |
| Blocks model and translation | 1 (arch 3) | `crates/blocks-runtime/src/lib.rs` (4,415), `translate.rs` (4,148), `catalogue.rs` | Per-kind registration sprawl (EA06-13) |
| Lua → Blocks (`from_lua`) | 1 | `crates/blocks/src/from_lua.rs` (3,470), `lua.rs` (1,403), `luau_tests.rs` | Lossless by construction; sweeps every `.lua` in the repo |
| Block Graph view | 1 | `crates/editor/src/block_editor/graph.rs` (2,091), `docs/scripting/graphs.md` | A view of the same `BlockScript`; draws its own nodes on the shared canvas |
| UI Event Graph | 3 | `crates/blocks-runtime/src/ui_graph.rs:104,735-759`, `crates/project/src/ui_graphs.rs` | Second node catalogue and Lua emitter (EA06-14) |
| Behavior tree and dialogue node sets | 1 (docs 3) | `crates/blocks-runtime/src/behavior_tree.rs:1-12`, `dialogue.rs:1-14`, `crates/nav/src/behavior.rs`, `crates/gameplay/src/dialogue.rs` | Run natively, not compiled to Lua; the ADR and wiki say otherwise (EA06-18) |
| Generic node-graph editor and shared canvas | 1 | `crates/editor-node-graph/src/canvas.rs`, `lib.rs` | Phase 91 shared the canvas across all graph views |
| Plugins (G10) | 2 | `crates/plugins/src/api.rs`, `lib.rs:48-61`, `definitions/axcenity-plugin.d.luau` | Toolbars, docks, drawing, handles, rows, importers, actions, `OpenScript`; cannot run editor commands (EA06-09); hand-kept types (EA06-08) |
| Plugin trust | 3 | `crates/editor/src/plugins.rs:259-261`, `app/plugins.rs:66-108` | Opt-out; REM-P0-05 still open (EA06-10) |
| Scripts reaching editor controls (SC1–SC6) | 1 | `crates/script/src/terrain.rs`, `weather.rs`, `user_settings.rs`, `definitions/examples.rs`, `crates/blocks-runtime/src/lib.rs:1055-1066` | All six stages are built |
| Script hot paths (M6) | 1 | `docs/benchmarks.md:351-380`, `crates/script/src/chunks.rs`, `handler_threads.rs` | Measured; what remains is mlua's own per-call cost |
| Parallel Luau | 7 (deferred) | `docs/research/competitive-development-roadmap.md:961,1066` | Deliberately deferred |

## Findings

### EA06-01 — Method, value-type and library declarations live apart from their implementations, checked one way only
- **Status:** 3
- **Evidence:**
  - Per-class methods are implemented in about 27 modules and registered by a hand-written list in `Context::new` (`crates/script/src/context.rs:94-202`). Their declarations are typed again by hand in `crates/script/src/definitions/tables.rs:2344` (`CLASS_METHODS`, 176 entries), `:4043` (`CLASS_FIELDS`) and `:4694` (`LIBRARIES`).
  - The only test, `described_fields_and_methods_exist` (`crates/script/src/definitions/tests.rs:217`), checks that each *declared* member exists (`type(x.M) == 'function'`). It doesn't check that every *registered* method is declared, and it never checks parameters or return types.
  - `ClassMethods::new` and `extend` silently keep the first function when two modules register the same `(class, name)` (`crates/script/src/instance.rs:498-523`).
  - Game systems in `gameplay` register methods (`crates/gameplay/src/humanoid.rs:391`, `tool.rs:715`, `health.rs:196`, `ability.rs:848`), but their declarations and descriptions sit in `script`'s `tables.rs` (`:2805` onward for Humanoid). The `GameSystem` trait has no hook for describing its API (`crates/script/src/system.rs:33-95`); its services are special-cased instead (`system.rs:162` `DESCRIBED_SYSTEM_SERVICES`).
  - The recipe `wiki/Guides/Recipes/Add-a-Script-API.md` lists 8 manual steps.
- **Impact:** A new or changed method can ship undocumented, without autocomplete, or with a wrong signature, and no test fails. The `gameplay` crate can't own its API description. Duplicate registrations fail silently. The rename work (ADR-0055) doubles every one of these entries.
- **Recommendation:** Extend the existing registration tuples rather than add a new system. Make each `methods(lua)` return `(ClassName, &'static Function /* tables.rs's own struct: name, doc, params, returns */, mlua::Function)`, and build `CLASS_METHODS` from what is registered. Do the same for `GameSystem::methods`, so `gameplay` describes its own methods. Make a duplicate `(class, name)` a debug assertion. Add a reverse test: every key in `ClassMethods` is declared.
- **Acceptance criteria:**
  - `CLASS_METHODS` is no longer a hand-written list in `tables.rs`.
  - A new test fails when a registered method has no declaration, and when two registrations collide.
  - Humanoid, Tool, Health and Ability method docs live in `crates/gameplay`.
  - `definitions_file_is_up_to_date` still passes with a byte-identical `axcenity.d.luau`, or with the diff reviewed.
- **Priority:** P2 · **Size:** L · **Extends:** NEW (sits on L7's `GameSystem`)
- **Compares:** Godot's `ClassDB::bind_method` registers name, arguments and defaults where the method is bound, and the docs XML is checked against ClassDB. Roblox ships one generated API dump that its tooling reads.

### EA06-02 — Global, keyword and service lists are copied by hand and have drifted
- **Status:** 3
- **Evidence:**
  - Engine globals are defined in `crates/script/src/api.rs:17-50`, and the sandbox has its own `ENGINE_GLOBALS` with `global_names()` (`crates/script/src/sandbox.rs:286,319`). Hand copies:
    - selene's `axcenity.yml:5-24` lists only game, workspace, script, Enum, Instance, Vector3, Color3, UDim2 and task. It is missing Vector2, CFrame, PhysicalProperties, NumberSequence, NumberSequenceKeypoint, ColorSequence, ColorSequenceKeypoint, Random, TweenInfo, RaycastParams and OverlapParams. 15 sample scripts under `crates/samples/projects` use some of them.
    - `.vscode/settings.json:26-36` (`Lua.diagnostics.globals`, same short list).
    - The highlighter's `BUILTINS` (`crates/editor-kit/src/lua_syntax.rs:32-66`) lacks Vector2, UDim2, CFrame, `typeof`, `require`, `bit32` and `buffer`.
    - The Console completer's `BUILT_INS` (`crates/editor/src/console.rs:19`).
  - Keywords: the highlighter uses Lua 5.x keywords (`lua_syntax.rs:26-29`, has `goto`, no `continue`) and has no backtick-string handling (`lua_syntax.rs:86-91`), so `` `-- x {y}` `` is coloured as a comment. Completion's list is Luau's (`crates/editor/src/script_completion.rs:27`).
  - luau-lsp's `disabledGlobals` list is written three times: `crates/editor/src/autocomplete.rs:51`, `crates/editor/src/luau_check.rs:37`, `.vscode/settings.json:14`.
  - Engine services are listed four times: `ENGINE_SERVICES` (`crates/script/src/instance.rs:1209`), the `service()` match (`:1253-1290`), the `class_member` DataModel arms (`:534-560`), and `from_lua`'s `SERVICES` (`crates/blocks/src/from_lua.rs:27`).
  - `docs/scripting/language.md:9` says "a new global needs adding there too", so the drift is a known manual step.
- **Impact:** selene reports false undefined-variable warnings. Unchecked hand lists have already caused one service bug (EA06-03). Most important, ADR-0055's aliases (`world`, `SharedStorage`, `Transform`, `InputService`…) must be added to every one of these lists, or they work in one tool and are flagged or uncoloured in another.
- **Recommendation:** Make `sandbox::global_names()` plus a new `instance::engine_service_names()` the only sources. Derive the highlighter's builtins from them (the editor passes them in, since `editor-kit` doesn't depend on `script`). Generate `axcenity.yml` and the `disabledGlobals` list with the `lua-definitions` bin, with an up-to-date test like the definitions'. Give the highlighter Luau keywords and backtick strings. **For the naming thread:** register every alias once, in one `(old, new, kind)` table that all of these consumers read: `ClassName::from_str`, `GetService`, globals, definitions `@deprecated`, completion, lint, selene and `from_lua`.
- **Acceptance criteria:**
  - A test fails if `axcenity.yml`, the highlighter's builtins or any service list differs from `global_names()` / `engine_service_names()`.
  - `selene crates/samples/projects` reports no `undefined_variable`. This needs selene, which isn't in the container.
  - `` `{x}` `` highlights as a string and `continue` as a keyword.
  - Adding one alias touches one table.
- **Priority:** P2 (P1 before the naming thread's alias PR) · **Size:** M · **Extends:** NEW; naming thread (alias machinery, PR 3 in `docs/research/naming.md:57`)

### EA06-03 — `game.PhysicsService` fails although `game:GetService("PhysicsService")` works
- **Status:** 3
- **Evidence:** `PhysicsService` is in `ENGINE_SERVICES` and the `service()` match (`crates/script/src/instance.rs:1220,1286`). It has no arm in `class_member`'s DataModel list (`instance.rs:534-560`), whose own comment says "`game.UserInputService` works too". The read falls through to children and errors with "PhysicsService is not a valid member of DataModel" (`instance.rs:1304-1317`).
- **Impact:** Dot access to services is inconsistent, and the same thing will happen to every alias added in one list but not the other.
- **Recommendation:** Make `class_member`'s DataModel case call the same `service()` lookup that `GetService` uses, instead of its own arms. This is part of EA06-02 and can land alone.
- **Acceptance criteria:** A test that `game.<S>` and `game:GetService("<S>")` return the same value (`typeof` and `==`) for every name in `service_names()`.
- **Priority:** P2 · **Size:** S · **Extends:** NEW

### EA06-04 — Definitions lack the class hierarchy and typed lookups that the runtime and in-editor completion already know
- **Status:** 2
- **Evidence:**
  - Every class is emitted as `declare extern type X extends Instance`, for example `definitions/axcenity.d.luau:1961` (Part), `:2074` (MeshPart) and `:2398` (Seat). No `BasePart`, `PVInstance`, `GuiObject`, `LuaSourceContainer` or `Constraint` type exists, although `ClassName::superclasses()` (`crates/core/src/class.rs:836-868`) and `IsA` (`:871`) know them.
  - `DataModel:GetService` and `FindService` return `Instance` (`definitions/axcenity.d.luau:1799`), and so do `FindFirstChildOfClass` and `FindFirstChildWhichIsA` (`:1690-1692`).
  - The editor's own completion special-cases exactly these calls (`crates/editor/src/script_completion.rs:604-621`), and the generator already writes an overload intersection for `Instance.new` (`definitions/axcenity.d.luau:6611`).
  - Every Instance type carries `[string]: any` (`crates/script/src/definitions.rs:49`), so `part.Sise = 1` is never reported by luau-lsp.
- **Impact:** In VS Code (standard platform), `game:GetService("UserInputService"):` offers nothing and `local p: BasePart` is an unknown type. Typos on Instance members go unreported outside the editor's own lint. Two consumers of the same "single source" disagree.
- **Recommendation:**
  1. Emit the abstract classes from `superclasses()` (`declare extern type BasePart extends PVInstance`, `Part extends BasePart`), declaring shared properties once, on the base.
  2. Emit `GetService`, `FindService`, `FindFirstChildOfClass`, `FindFirstChildWhichIsA` and `FindFirstAncestorOfClass` as overload intersections, as `Instance.new` already is. Services come from `engine_service_names()` (EA06-02) and classes from `ClassName::ALL`.
  3. Try dropping the child indexer in the in-editor checker's copy only (`luau_check.rs` already writes its own trimmed definitions, `:329-350`), so the sourcemap supplies children.
- **Acceptance criteria:**
  - With `luau-lsp analyze --platform=standard`, `local uis = game:GetService("UserInputService"); uis:Nope()` is an error under `--!strict`.
  - `local p: BasePart = Instance.new("Part")` checks clean.
  - `axcenity.d.luau` shrinks by at least 15% from not repeating base properties.
  - All example scripts still check clean (`every_example_script_checks_without_errors`).
- **Priority:** P2 · **Size:** M · **Extends:** G4
- **Compares:** Roblox's luau-lsp definitions carry the full class hierarchy and typed `GetService`.

### EA06-05 — Events are untyped: `Signal` has no payload types
- **Status:** 2
- **Evidence:**
  - `declare extern type Signal` declares `Connect(self, callback: (...any) -> ())` and `Wait(self): ...any` (`definitions/axcenity.d.luau:1637-1645`).
  - `core` declares events as names only (`crates/core/src/class.rs:3502` `events() -> &[&str]`), and `EVENT_DOCS` (`crates/script/src/definitions/docs.rs:5782`, 93 entries) holds only prose. The arguments appear only in prose: "The handler gets the other part" (`definitions/axcenity.d.luau:2032`).
- **Impact:** In `part.Touched:Connect(function(other) other.` there is no completion or check, in VS Code or in the editor. The most common script pattern gets the least help.
- **Recommendation:** Add a payload signature to each `EVENT_DOCS` row (for example `"(otherPart: BasePart)"`) and to `INSTANCE_EVENT_DOCS`. Emit a generic `Signal<T...>` with `Connect(self, callback: (T...) -> ()): Connection` and `Wait(self): T...`. Add a test that every event row has a signature.
- **Acceptance criteria:**
  - Every one of the 93 class events and the Instance events has a typed payload.
  - Hover over `other` in the example above shows `BasePart` in luau-lsp.
  - A strict script that reads `other.Sise` is flagged.
- **Priority:** P2 · **Size:** M · **Extends:** G4
- **Compares:** Roblox's `RBXScriptSignal<T...>`; Godot's typed signals.

### EA06-06 — The in-editor checker and the VS Code set-up use different luau-lsp platforms; the code comment says otherwise
- **Status:** 3
- **Evidence:**
  - `luau_check.rs`'s module doc says the settings "match `autocomplete.rs`'s (the standard platform…)" (`crates/editor/src/luau_check.rs:14-16`). Its `SETTINGS` and command line use `roblox` with a sourcemap (`luau_check.rs:34-36,557-563`).
  - `autocomplete.rs:46-47` and the repo's `.vscode/settings.json:9-10` use `standard` with no sourcemap.
  - `docs/scripting/language.md:7` describes only `standard`. `docs/research/naming.md:66` correctly says the checker uses `roblox`.
- **Impact:** The same script can be clean in VS Code and flagged in the editor, or the reverse, because `require` through the sourcemap and the platform's magic functions differ. The doc comment misleads whoever maintains this next.
- **Recommendation:** Pick one configuration for both. VS Code can't use the editor's in-memory sourcemap unless the editor writes `sourcemap.json` into the project. Either have Set Up VS Code Autocomplete write and refresh a sourcemap and use `roblox` in both places, or document the difference as intended. Fix the comment either way.
- **Acceptance criteria:**
  - One shared `const` (or generated file) holds the luau-lsp settings used by `autocomplete.rs` and `luau_check.rs`, and a test asserts both use it.
  - `language.md` states the platform the editor uses.
- **Priority:** P2 · **Size:** S · **Extends:** G4

### EA06-07 — Plugin and test-spec files are checked as game scripts; spec globals have no types at all
- **Status:** 2
- **Evidence:**
  - Every `.lua` code tab is checked (`crates/editor/src/app/luau_checks.rs:203-207`) with only the game definitions (`crates/editor/src/luau_check.rs:565`). The file has no plugin or spec branch.
  - Specs open in code tabs (`crates/editor/src/app/game_tests.rs:34`).
  - `plugin`, `Selection` and `ChangeHistoryService` are declared only in `definitions/axcenity-plugin.d.luau:292-296`.
  - `describe`, `it`, `expect`, `beforeEach` and `Test` (`docs/project/game-tests.md`) are declared nowhere: a grep of `definitions/` and `crates/testing` finds none.
  - `script_completion` reads only `api_reference()`.
- **Impact:** Probably "unknown global" diagnostics in every plugin and spec tab, and certainly no completion for their APIs. This could not be confirmed without luau-lsp in the container.
- **Recommendation:** Generate `definitions/axcenity-test.d.luau` from the runner's API, or hand-write it with a test like the plugin file's. Choose the definitions by path: files under `plugins/` get the plugin file, `tests/**/*.spec.lua` the test file, and the rest the game file. Do this in `luau_check.rs`, `script_completion` and Set Up VS Code Autocomplete (as a `luau-lsp.types.definitionFiles` glob or a nested `.vscode` workspace).
- **Acceptance criteria:**
  - Opening `crates/samples/projects/plugins/.../init.lua` and a sample spec in the editor shows no unknown-global diagnostics.
  - `plugin:` completes `CreateToolbar` and `expect(x).` completes `toBe`.
- **Priority:** P2 · **Size:** S–M · **Extends:** G4, G10, Phase 53

### EA06-08 — The plugin API's types are a third hand-kept copy, checked by scraping source text, and absent from the API Reference
- **Status:** 3
- **Evidence:**
  - `definitions/axcenity-plugin.d.luau:7` says "Kept by hand". Its test (`crates/plugins/src/tests.rs:674-760`) holds its own list of about 60 names, and scans `api.rs`, `draw.rs`, `rows.rs`, `assets.rs` and `actions.rs` for the literal text `methods.add_method("` / `fields.add_field_method_get("`. Members registered any other way, and every parameter type, go unchecked.
  - `crate::start::reference` and `script_completion` read only `axcenity_script::api_reference()`, so plugin APIs have no API Reference page, F1 or completion.
- **Impact:** Plugin authors (G10's audience) get worse tooling than game scripters, and API drift shows up only for names.
- **Recommendation:** Describe the plugin API with the same `Function`/`Field`/`ValueType` structs `tables.rs` uses (or EA06-01's co-located specs), and generate `axcenity-plugin.d.luau` with the same writer. Expose an `ApiEntry` list from `axcenity_plugins` that the API Reference shows under a "Plugins" section.
- **Acceptance criteria:**
  - `axcenity-plugin.d.luau` carries the generated header and an up-to-date test.
  - The name-list test is deleted.
  - The API Reference lists `plugin:CreateToolbar` with its signature.
- **Priority:** P2 · **Size:** M · **Extends:** G10

### EA06-09 — Plugins can't run editor commands or reach the script editor beyond `OpenScript`
- **Status:** 6
- **Evidence:**
  - The plugin API (`definitions/axcenity-plugin.d.luau`, 33 functions) has toolbars, docks, drawing, handles, rows, importers, actions, Explorer items, `OpenScript` and `Notify`.
  - The editor has one command list (`crates/editor/src/app/command_palette.rs:147`, about 115 `Command`s, used by Ctrl+K and the ribbon), and none of it is reachable from plugins.
  - There is no way to read or edit a code tab's text or to add completions or diagnostics.
  - The roadmap lists only "native ABI (deliberately)" and "permissions beyond files" as not done (`docs/research/competitive-development-roadmap.md:437`).
- **Impact:** Automation plugins (bake then build, batch "Update scripts", lint or format plugins) are impossible. Each such feature has to be built into the editor instead.
- **Recommendation:** Add `plugin:GetCommands()` and `plugin:RunCommand(id)` over the existing `Command` list, with an allowlist that leaves out quit, open project and collaborate commands, and route each call through undo like other plugin edits. Add a small script-editor surface: `plugin:GetScriptText(script)`, `SetScriptText(script, text)` (one undo step), and `plugin:AddDiagnostic(script, line, message)`. Bump `plugin.ApiVersion` to 4.
- **Acceptance criteria:**
  - A sample plugin runs "Bake probes" and "Save" from a button.
  - A plugin that upper-cases a selected script's text is undone by one Ctrl+Z.
  - The denied commands raise an error that names the allowlist.
- **Priority:** P2 · **Size:** M · **Extends:** G10
- **Compares:** Unity `EditorApplication.ExecuteMenuItem`; Godot `EditorInterface`; Roblox `ScriptEditorService` (plugins read and edit script text and register autocomplete callbacks).

### EA06-10 — Project plugins still start with no opt-in trust (REM-P0-05 unchanged at 6044416)
- **Status:** 3
- **Evidence:** `is_enabled` is `!self.saved.disabled.contains(key)` (`crates/editor/src/plugins.rs:259-261`), and `load_plugins` starts every plugin found under `<project>/plugins` on project open (`crates/editor/src/app/plugins.rs:66-108`). Plugins with the `files` permission can write any file in the project, including `plugins/*/init.lua`, the very place plugins are loaded from.
- **Impact, recommendation and acceptance criteria:** as REM-P0-05, `docs/engineering/remediation/REMEDIATION_PLAN.md:63-73`. This finding only confirms the item is still open.
- **Priority:** P0 · **Size:** M · **Extends:** REM-P0-05 (route to whoever owns security; this audit adds nothing beyond confirming it)

### EA06-11 — Editor Play always installs the debugger: every Luau instruction calls the step hook, and `--!native` never runs in the editor
- **Status:** 3
- **Evidence:**
  - `session.sim.scripts.enable_debugger()` runs on every Play, whether or not any breakpoint is set (`crates/editor/src/play.rs:262`).
  - `debugger::enter` turns on `lua_singlestep` for every resumed coroutine (`crates/script/src/debugger.rs:485-487,610`). The hook then runs before every instruction and returns early only after `Lua::get_or_init_from_ptr` and an app-data borrow (`debugger.rs:1137-1150,1073-1082`).
  - `chunks.rs:211` compiles natively only when `!debugger::is_installed`. So `--!native` (L3, about 2× on numeric code per `docs/scripting/language.md:6`) never takes effect in editor Play, and the editor's Profiler shows interpreter timings.
  - Scripts are also compiled at debug level 2 (`chunks.rs:66`).
  - REM-P0-11 records the idle overhead. The native-code effect is not recorded anywhere.
- **Impact:**
  - Script-heavy games run slower in editor Play than in the player, by an amount no one has measured.
  - Creators who tune with `--!native` see no gain where they test.
  - Performance numbers taken in editor Play mislead (S10k Scripts is small, but compute-heavy scripts are exactly the `--!native` audience).
- **Recommendation:** Install the hook lazily.
  - Set single-step only while there is a breakpoint, a step, a pause request or a held coroutine. `is_idle()` already computes this, so `enter` can skip `single_step` when it is true.
  - Pause-on-error needs no hook: it reads a failed coroutine's stack (`debugger.rs:71-74`).
  - Compile `--!native` chunks natively while the script's file has no breakpoint. When a breakpoint is set in such a file during Play, reload that one script interpreted through the existing hot-reload path (ADR-0023) and say so in Output.
- **Acceptance criteria:**
  - Add a bench like `bench_member_access`: with the debugger installed and no breakpoints, a numeric loop of 10⁷ iterations runs within 10% of the time with no debugger.
  - A `--!native` script reports native execution in editor Play when its file has no breakpoints (a test via `native_tests.rs`'s mechanism).
  - Setting a breakpoint mid-Play in a native script pauses at it within one resume.
  - `debugger_tests.rs` and `debugger_step_tests.rs` pass unchanged.
- **Priority:** P1 · **Size:** M · **Extends:** REM-P0-11 (adds the native-code part and a lazy-install design); PI matrix "Scripting" row
- **Compares:** Roblox Studio and Godot attach the debugger hook only while breakpoints are set; Unity's Mono debugger costs nothing until a debugger is attached.

### EA06-12 — No Luau memory cap, and editor Play runs in the editor's process
- **Status:** 6
- **Evidence:**
  - There is no `set_memory_limit` anywhere in `crates/script`, `editor`, `player`, `server` or `sim`. `docs/scripting/sandbox.md` lists "memory limits" as not covered.
  - The watchdog doesn't interrupt one long C call such as `string.rep` (`wiki/Engine-Systems/Scripting.md:84`).
  - Editor Play steps `session.sim.scripts` in the editor's own process (`crates/editor/src/play.rs:245-275`).
  - Filed as REC-P3-02 (`docs/engineering/remediation/REMEDIATION_PLAN.md:494-506`).
- **Impact:** `local t = {} while true do t[#t+1] = table.create(1e6, 0) task.wait() end` grows until the OS kills the editor, and unsaved work since the last autorecover is lost. Imported packages and Depot models can carry scripts (`docs/project/packages.md:10`).
- **Recommendation:** Call `Lua::set_memory_limit` on both sides of the runtime. Use a project setting with a generous default (for example 1 GiB in editor Play and the player, configurable for the server). On hitting it, the failing script gets Luau's "not enough memory" error and Output names the script. Raise REC-P3-02's script half to P1 for the editor case.
- **Acceptance criteria:**
  - A test with a 64 MiB limit: the loop above raises "not enough memory" in that script, another script keeps printing, and the runtime survives.
  - `string.rep("x", 2^31)` errors instead of aborting.
  - Editor Play survives the same script.
- **Priority:** P1 · **Size:** S · **Extends:** REC-P3-02
- **Compares:** Roblox caps memory per place and reports it by script in the Developer Console.

### EA06-13 — Each block kind is described in about 11 per-kind matches across 7 production files
- **Status:** 3
- **Evidence:**
  - `BlockKind` has about 209 variants (`crates/blocks-runtime/src/lib.rs:347-1773`) and `Expression` about 91 (`:3506-3926`).
  - Per-kind matches:
    - `shape`, `is_event` and `client_only` (`lib.rs:1902-1983`).
    - Four hand-mirrored visitors: `bodies` and `bodies_mut` (`:1983,2100`), `expressions_mut` and `expressions` (`:2349,2984`), about 1,250 lines.
    - `write_event` (`crates/blocks-runtime/src/translate.rs:783`, 616 lines) and `write_statement` (`translate.rs:1456-3470`, 2,014 lines in one function).
    - The catalogue's `block_info` (`catalogue.rs:29`).
    - `from_lua` recognizers (`crates/blocks/src/from_lua.rs:529` `event`, 419 lines).
    - The editor's `sections()` (`crates/editor/src/block_editor.rs:1352`, 1,725 lines in one function), `block_category` (`:329`) and `block_icon` (`:608`).
    - The palette (`block_editor/palette.rs`).
    - Graph node titles and pins (`block_editor/graph/nodes.rs`, 327 `BlockKind::` mentions).
  - Total `BlockKind::` mentions: block_editor.rs 625, lib.rs 610, translate.rs 323, palette.rs 210 and from_lua.rs 204, plus tests.
  - The organize skill flags files of about 1,500+ lines (`.claude/skills/organize/SKILL.md:37`).
  - Meanwhile `NodeSpec` (`crates/blocks-runtime/src/node_graph.rs:168-179`: title, category, help, fields, pins) already describes UI, behavior-tree and dialogue nodes as data.
- **Impact:** Every new block (SC6 added several) touches all of these places. Reviews of 2,000-line functions are slow. The mirrored visitors can drift apart without a compile error when a variant gains a field.
- **Recommendation:** Extend existing structures; don't replace the block model.
  1. Generate `bodies`, `bodies_mut`, `expressions` and `expressions_mut` from one declarative macro over the variant list, or derive a `Visit`/`VisitMut` pair.
  2. Move the editor-only per-kind facts (category, icon, title, pin names) into the existing catalogue entry, reusing `NodeSpec`'s fields, and have `palette.rs`, `nodes.rs`, `block_category` and `block_icon` read from it.
  3. Split `write_statement` and `sections()` by block category (Motion, Looks, Sound, Events…) into child modules, per the Coding Standards' parent-plus-folder rule.
- **Acceptance criteria:**
  - Adding a plain statement block (a "set X to Y" kind) touches at most 4 production files: the enum and its catalogue entry, `translate`, `from_lua`, and the tests' exhaustive match. Demonstrate it with one real block in the PR.
  - `lib.rs` loses at least 800 lines.
  - No function in `translate.rs` or `block_editor.rs` is over 400 lines.
  - `blocks` and `blocks-runtime` tests, the repo-wide `.lua` sweep and `every_block_and_reporter_has_a_node_with_every_pin_named` pass unchanged.
- **Priority:** P2 · **Size:** L · **Extends:** NEW (organize pass)
- **Compares:** Each Unreal Blueprint node (`UK2Node`) declares its pins, title and compilation in one class. Scratch defines each block's shape and text in one JSON spec.

### EA06-14 — The UI Event Graph has a second node catalogue and Lua emitter that overlap the block translator
- **Status:** 3
- **Evidence:**
  - `UI_NODES` (`crates/blocks-runtime/src/ui_graph.rs:104`) and its compiler format their own Lua for Tween, Play Sound and Fire RemoteEvent (`ui_graph.rs:735-759`). They do the same for Set Property, Branch and Print (`docs/scripting/ui-graphs.md`, node table).
  - The block translator writes the same calls separately (`translate.rs:1849-1931` for tweens).
  - The UI graph imports only `quote` and `valid_identifier` from `translate` (`ui_graph.rs:17`).
  - The graph is one-way: there is no Lua→UI-graph path, and the generated `EventGraph` LocalScript can't be edited.
  - The editor also has two node drawers on one canvas: `block_editor/graph.rs` (2,091 lines) and `editor-node-graph/src/draw.rs`. The wiki notes "the nodes each view draws stay its own" (`wiki/Engine-Systems/Blocks-and-Graphs.md`, Limitations).
- **Impact:**
  - Two places to keep right for every shared action's Lua, including the coming renames: `RemoteEvent`→`NetworkEvent`, `ReplicatedStorage`→`SharedStorage` and `Heartbeat`→`Update`.
  - Behaviour can differ subtly; for example, the UI graph's Tween always passes an easing direction and the block's does not.
  - Two node-drawing codebases to maintain.
- **Recommendation:** Keep the `.uigraph.json` format and editor. Make the UI compiler lower each action node to the corresponding `BlockKind` or `Expression` and emit it through `translate::block_lua`, keeping custom code only for UI-specific nodes (Show Page, Screen Shown). Longer term, draw the block Graph view's nodes with `editor-node-graph`'s drawer through a `NodeSpec` adapter (EA06-13 step 2).
- **Acceptance criteria:**
  - `ui_graph.rs` has no hand-formatted Lua for any node that has a block equivalent (tween, sound, remote, set property, branch, print).
  - `ui_graph_tests.rs` golden outputs are unchanged, or each diff is reviewed and recorded.
  - Changing the Lua a block emits for `FireServer` changes the UI graph's output with no edit to `ui_graph.rs`.
- **Priority:** P2 · **Size:** M · **Extends:** NEW (coordinate with the naming thread)

### EA06-15 — Completion is a separate hand-written type follower; luau-lsp is used only through cold `analyze` runs
- **Status:** 2
- **Evidence:**
  - `script_completion.rs:1-10` says "No type checking: anything it can't follow simply offers nothing". It follows locals up to depth 6 (`:25`), but not function returns or table fields.
  - Diagnostics come from spawning `luau-lsp analyze` for each check, with a 10 s cap (`luau_check.rs:29,551-572`), loading the 6,930-line definitions every time.
  - There is no rename symbol, find all references, folding or format (`crates/editor/src/scripts.rs`, `docs/editor/scripts.md`).
  - The Console has a third completer with its own built-ins (`crates/editor/src/console.rs:19,225`).
  - Roadmap 4.3 called G4 "Implemented" (`docs/research/competitive-development-roadmap.md:175`), and the packaged luau-lsp is now shipped (`packaging/stage.py:6-7`).
- **Impact:**
  - No completion of `local t = {a = 1}; t.` or of a module's returned table.
  - Diagnostics lag behind typing by a process start.
  - Two completion engines plus a Console completer to keep in step with the API.
- **Recommendation (G4 stage 3):**
  - Since luau-lsp now ships in every package, keep one long-lived `luau-lsp lsp` child per project, fed the same sourcemap and definitions.
  - Use its completion, hover, rename and references when present, and keep `script_completion` as the fallback and for Instance children from the live world, which luau-lsp can't see.
  - Make the Console reuse `script_completion` rather than its own list.
- **Acceptance criteria:**
  - With luau-lsp present: the table-field example above completes `a`; F2 renames a local across one file; Shift+F12 lists references across modules.
  - Diagnostics appear within 300 ms of typing pausing on a 5,000-line script (p95). The existing G4 test already asks for no frame over budget while typing.
  - Without luau-lsp, today's behaviour is unchanged, and `luau_check/tests.rs` passes.
- **Priority:** P2 · **Size:** L · **Extends:** G4
- **Compares:** Roblox Studio's Script Editor has its type solver built in. Godot runs one language server inside the editor.

### EA06-16 — Script lifecycle and API completeness gaps: no `Enabled` on scripts, no `warn`
- **Status:** 6
- **Evidence:**
  - Script, LocalScript and ModuleScript have one property, `SourceFile` (`crates/core/src/class.rs:1144-1146`). Nothing in `script` or `project` disables a script.
  - The sandbox's globals have no `warn` (`crates/script/src/sandbox.rs:21-37,286-316`), although `OutputKind::Warning` exists and the Console shows warnings in amber (`docs/scripting/errors.md`).
- **Impact:** Creators can't turn a script off without deleting or moving it, either while testing in the editor or from another script at runtime. Warnings from game code look like prints.
- **Recommendation:**
  - Add `Enabled: boolean` (default true) to the three script classes. Setting it false stops the script as Destroy does (handlers disconnected, threads dropped, through `Scheduler::forget_script`); setting it true starts it again. The Explorer shows disabled scripts dimmed.
  - Add `warn(...)`, formatted as `print` is, that pushes `OutputKind::Warning` with `path:line:`.
  - Pick names with the naming thread (`Enabled` and `warn` are plain words).
- **Acceptance criteria:**
  - A test where `script.Enabled = false` stops a loop printing each frame and `true` restarts it from the top.
  - A disabled script in `world.json` doesn't start in Play.
  - `warn("x")` produces one Warning line `scripts/a.server.lua:1: x`.
  - Definitions, API Reference and blocks updated (the existing tests enforce this).
- **Priority:** P2 (`Enabled`), P3 (`warn`) · **Size:** S–M · **Extends:** NEW
- **Compares:** Roblox `Script.Enabled` and `warn`; Unity's component `enabled` and `Debug.LogWarning`; Godot's `process_mode` and `push_warning`.

### EA06-17 — Property descriptions are repeated per concrete class (29% duplicates)
- **Status:** 3
- **Evidence:**
  - `PROPERTY_DOCS` (`crates/script/src/definitions/docs.rs:4-5775`) has 1,173 `(class, property, text)` rows but only 835 distinct texts, so 338 rows repeat. For example "Locked" appears with identical text for Part, MeshPart, Model, Folder, Camera… (`docs.rs:5-30`).
  - Common repeated names: `Enabled` ×55, `Position` ×28, `Size` ×22, `Color` ×21.
  - The cause is that docs are keyed by concrete class, while `core` adds shared properties by trait (`crates/core/src/class.rs:1091-1120`: screen-element and `can_lock` groups).
- **Impact:** A wording fix must be made N times. `docs.rs` is the largest file in the scope (6,629 lines).
- **Recommendation:** Allow a doc row keyed by an abstract class from `superclasses()` or by a property group (`"BasePart"`, `"GuiObject"`, "lockable"), used when no concrete row exists. This pairs with EA06-04's emitted base types. Split `docs.rs` into a folder by area.
- **Acceptance criteria:**
  - `every_property_has_a_description` still passes.
  - The generated `axcenity.d.luau` and API pages are unchanged.
  - `PROPERTY_DOCS` has at most 900 rows.
  - No file in `definitions/` is over 2,500 lines.
- **Priority:** P3 · **Size:** M · **Extends:** NEW

### EA06-18 — Behavior-tree and dialogue node kinds are defined twice, and the ADR says they compile to Lua
- **Status:** 3 (mostly documentation)
- **Evidence:**
  - Behavior trees are run by `nav` (`crates/blocks-runtime/src/behavior_tree.rs:7-9`, `crates/nav/src/behavior.rs`), and dialogues by `gameplay` (`crates/gameplay/src/dialogue.rs`). Neither is translated to Lua.
  - The node kinds are duplicated: `BEHAVIOR_NODES` vs `nav`'s `BEHAVIOR_NODE_KINDS`, and the dialogue nodes vs `DIALOGUE_NODE_KINDS`, kept equal only by a test (`wiki/Engine-Systems/Blocks-and-Graphs.md`, Limitations).
  - ADR-0004 states "Block scripts, their Graph view, UI Event Graphs and behavior-tree/dialogue nodes all translate to Lua" (`wiki/Architecture/Architecture-Decisions/ADR-0004-Luau-As-The-Only-Script-Runtime.md`, Decision), and so does the wiki summary (`Blocks-and-Graphs.md:17`).
- **Impact:** Readers assume one debugger and one sandbox cover AI and dialogue logic, which isn't so. Node lists can still diverge between a test run and a build.
- **Recommendation:** Correct ADR-0004 (by amendment) and the wiki: data graphs run natively, and gameplay node sets are data. Have `nav` and `gameplay` import the kind names from `blocks-runtime`, which has no engine dependencies and is player-safe, instead of keeping their own lists.
- **Acceptance criteria:** One definition of each node-kind list; the comparison test is removed or becomes trivial; ADR-0004 and the wiki state the native runners.
- **Priority:** P3 · **Size:** S · **Extends:** NEW

### EA06-19 — No formatter
- **Status:** 6
- **Evidence:** There is no StyLua config and no "Format Document" in the editor or packaging. A search of `crates/editor/src`, `packaging` and `docs` for `stylua`, `format_document` or `reformat` finds nothing.
- **Impact:** Collaborate teams and code review get inconsistent style. Block→Lua output has its own style (`translate.rs` `indent_unit`), and handwritten code drifts from it.
- **Recommendation:** Pin StyLua the way luau-lsp is pinned (`packaging/luau-lsp.toml` and `luau_lsp.rs` download/verify), and offer Format Document (Shift+Alt+F) and format-on-save in code tabs as one undo step. Write a `stylua.toml` matching the block translator's style in Set Up VS Code Autocomplete.
- **Acceptance criteria:**
  - Format Document is idempotent on every sample script.
  - Formatting a translated block script and running `from_lua` on it still gives blocks (`same_code` holds), as a test.
  - Ctrl+Z undoes a format in one step.
- **Priority:** P3 · **Size:** M · **Extends:** G4
- **Compares:** Godot ships no formatter (gdformat is external). Roblox Studio's Script Editor formats on demand.

## Outdated docs

| Doc | What it says | What the code does |
|---|---|---|
| `docs/research/competitive-development-roadmap.md:66,287,1064,1149` | G6 limit: "a coroutine the script made itself can't pause" | Scripts' own coroutines pause, step and relay (`crates/script/src/debugger.rs:25-40`, `debugger_tests.rs:187`). Only Lua called from C can't pause (`wiki/Roadmap/Known-Limitations.md:20` is correct) |
| `docs/research/competitive-development-roadmap.md:175,1062` | "luau-lsp isn't shipped with the editor" / "needs luau-lsp installed" | Every package ships `tools/luau-lsp` (`packaging/stage.py:6-7`, `crates/editor/src/luau_lsp.rs:5-11`), and a source build can download it |
| `crates/editor/src/luau_check.rs:14-16` | Settings "match `autocomplete.rs`'s (the standard platform…)" | Uses `roblox` with a sourcemap (`luau_check.rs:34-36,557-563`) |
| `docs/scripting/language.md:7` | Describes only the `standard` platform for luau-lsp | The editor's checker uses `roblox` (see above) |
| `docs/scripting/language.md:9` | "`selene examples` reports nothing" | There is no `examples/` folder (samples are in `crates/samples/projects`), and `axcenity.yml` lacks 11 engine globals those samples use |
| `wiki/Engine-Systems/Blocks-and-Graphs.md:17` and ADR-0004 (Decision) | Behavior-tree and dialogue nodes compile to Lua | Run natively by `nav` and `gameplay` (`crates/blocks-runtime/src/behavior_tree.rs:7-9`) |
| `wiki/Engine-Systems/Blocks-and-Graphs.md:28`, `wiki/Editor/Specialized-Editors.md:27`, `crates/blocks-runtime/src/dialogue.rs:10`, `crates/blocks-runtime/CLAUDE.md:6` | `script::dialogue` runs dialogues | Moved to `crates/gameplay/src/dialogue.rs` (the script crate's own CLAUDE.md says Phase 77 dialogues are in `gameplay` now) |
| `docs/research/scripts-in-objects.md:3` | "Nothing here is built yet." | G2 is built (`project` `object_scripts`, `docs/project/world.md`; roadmap matrix `competitive-development-roadmap.md:1059`) |
| `packaging/luau-lsp.toml:4` | `packaging/fetch-luau-lsp.py` | The file is `packaging/fetch_luau_lsp.py` |
| `wiki/Guides/Recipes/Add-a-Script-API.md` (Steps) | 8 steps | Leaves out the highlighter builtins, `ENGINE_SERVICES`, `service()`, the `class_member` arms, `from_lua` `SERVICES`, the editor palette/sections/icon/nodes and the SC5 examples (see EA06-02/13) |
| `crates/script/CLAUDE.md` | A steering file meant to stay small (the organize skill wants crate CLAUDE.md files under 10 lines, `.claude/skills/organize/SKILL.md:16`) | 9.3 KB of phase-by-phase history in 5 very long lines; most of it duplicates `docs/scripting/*` |

## Deliberately not recommended

- **Native `vector` for Vector3 now (L3 part 2).** `docs/research/native-vector-check.md` already sets the gate: a decision on `0.1` vs `0.10000000149011612`, a luau-lsp check, and 32 conversion sites. Nothing found here changes that.
- **Parallel Luau / actors.** Deferred in the roadmap (`competitive-development-roadmap.md:961,1066`; scripts are 0.74 ms of XB10k). EA06-11's editor-only overhead is the scripting cost to fix first.
- **Replacing mlua's Instance `__index` path to cut the ~4,000 instructions per property read.** `docs/benchmarks.md` (M6 part 2) measured the alternatives, and dropping `add_method` loses Luau's `__namecall` fast path. It needs mlua upstream work, as the PI matrix already says.
- **A script package manager (Wally/pesde-style).** No registry, no demand shown, and the "no infrastructure before needed" rule. `.axpkg` already carries scripts with an opt-in "Keep its scripts" step (`docs/project/packages.md:10`).
- **Replacing the hand-written Luau reader (`crates/blocks/src/lua.rs`) with Luau's C++ AST.** It handles interpolation, attributes, generics and if-expressions. `from_lua` checks every choice with `same_code`, and hot reload falls back to a full rerun when it can't read a script, so failure is safe. A C++ AST binding would add FFI and `unsafe` for little gain.
- **A second visual scripting runtime or interpreter.** ADR-0004's single-runtime decision holds. EA06-14 moves the UI graph onto the block translator rather than away from Lua.
- **A native extension ABI for plugins.** Deliberately rejected in the roadmap (`competitive-development-roadmap.md:437`).
- **Switching game scripts to strict mode by default.** `language.md:7` explains why: beginners would get untyped-code warnings everywhere. EA06-04/05 make strict mode more useful for those who opt in.
