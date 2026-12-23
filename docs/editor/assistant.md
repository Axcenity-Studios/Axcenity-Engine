# AI assistant panel

The **Assistant** panel (the chat button beside Settings in the title bar, the Assistant group in Panels, or Ctrl+K "Assistant") lets you chat with an AI model that works in the open project. It uses the same tools as outside AI apps over MCP ([mcp.md](mcp.md)), run in this window, so every change is a step in Undo labelled `AI (<model>): …`. It is an extra: everything it does has a menu, panel or tool of its own.

Code: the provider client is the `assistant` crate (`axcenity-assistant`: `provider.rs` presets and connections, `chat.rs` turns, trimming and salvaging, `anthropic.rs` and `openai.rs` the two wire formats, `http.rs`); the panel is `editor/src/app/assistant.rs`, its settings page `app/assistant_settings.rs`, and the bridge to the MCP tools `app/mcp/assistant.rs`. Tests: `crates/assistant/src/tests.rs`, `editor/src/app/assistant/tests.rs` (a provider that answers from a list).

## Models

Settings ▸ **AI assistant** lists the models and adds them. A model is a provider, an address, a model name and a name to show; the panel's model menu switches between them, also in the middle of a chat (the next message goes to the new one, with the chat so far).

| Provider | Wire format | Address filled in | Key |
| --- | --- | --- | --- |
| Anthropic (Claude) | Messages API | `https://api.anthropic.com/v1` | `ANTHROPIC_API_KEY` |
| OpenAI | Chat Completions | `https://api.openai.com/v1` | `OPENAI_API_KEY` |
| Google Gemini | Chat Completions (Gemini's OpenAI-compatible endpoint) | `https://generativelanguage.googleapis.com/v1beta/openai` | `GEMINI_API_KEY` |
| OpenRouter, Groq, Mistral, DeepSeek, xAI, Together | Chat Completions | each provider's | `<NAME>_API_KEY` |
| Ollama, LM Studio (this computer) | Chat Completions | `http://localhost:11434/v1`, `http://localhost:1234/v1` | none |
| Other (any OpenAI-compatible server: llama.cpp, vLLM, a company proxy) | Chat Completions | `http://localhost:8080/v1`, change it | optional |

**Get models** asks the provider's `/models` for its list, which also checks the address and key at no cost. Addresses must be `https://`, or `http://` only for this computer and private networks (`http::allowed`), so a key is never sent in the clear over the internet.

**Keys** are never written into a project or the editor's settings file. A key typed on the page goes into the system's credential store through Git's credential helper (`axcenity_repo::credentials`, host `assistant-<id>.axcenity`), like the Version Control sign-in; without a helper it is kept only until the editor closes, and the page says so. Without a stored key, the provider's environment variable is used. Removing a model forgets its key. Request headers are never logged (`Request`'s `Debug` hides them).

## What it sees

- **Tools.** Each model has a tool set: Basic (MCP `lite`), Standard, Everything (`full`), or Automatic: Basic for a model on this computer, Standard for the others. The page shows the count and token cost. Basic plus the system prompt is about 2,000 tokens, so an 8k-context local model keeps most of its room for the work (test `the_prompt_and_basic_tools_stay_small_enough_for_local_models`). `view_capture` is left out when the model can't see pictures.
- **System prompt.** The MCP server's own instructions for that profile plus a short paragraph: the user sees each change, work one step at a time, answer briefly, save only when asked, don't retry what the user declined (`mcp::instructions`).
- **The selection.** Each message carries what is selected in the editor, as `(Selected in the editor: "Door" (ID 17), …)`, so "make this red" works.

## How a turn runs

The request goes out on a thread; the panel shows Thinking with seconds. The model's tool calls run one at a time on the editor's thread, as MCP calls do, through a session of the panel's own (`Runner`: its mode, its confirm tokens, the `Before AI session` version before its first change). Depot downloads run on a thread and come back later, as in the open editor over MCP. Results go back to the model, which answers or calls again. **Stop** stops after the step in progress.

- **Modes**: Look only (MCP `read`), Ask first (`edit`, the default), Don't ask (`full`). In Ask first, a call the tools mark destructive (deleting many things, `project_save`, replacing terrain) shows a card with its preview: **Allow** runs it with the confirm token, **Don't allow** tells the model `the user said no to this`. The model never sees the token, so it can't confirm for itself.
- **Errors go back to the model** in the MCP error shape (`error <code>: … fix: …`): an unknown tool gets the closest name, bad arguments the argument check's message. Nulls in arguments are dropped (small models send `"color": null`).
- **Tool calls written as text** (`<tool_call>{…}</tool_call>`, a ```json block, bare JSON naming a tool) are read and run, with a note that a model with tool calling turned on works better (`chat::salvage_calls`).
- **A cap of 30 rounds** a message, so a model going round in circles stops; saying "go on" carries on.
- A new project clears the chat.

## Provider details

- **Anthropic**: raw Messages API, `anthropic-version: 2026-10-21`, `max_tokens` 16000, no sampling settings, thinking left to the model (adaptive), top-level `cache_control` so the tools and history are cached. For Opus, Sonnet and Fable 5 models it opts into server-side refusal fallbacks (`anthropic-beta: server-side-fallback-2026-07-01`, `fallbacks: "default"`); a `refusal` stop shows the explanation. The assistant's content is replayed exactly as it came, and the history is never trimmed.
- **Chat Completions**: tools as functions, results as `tool` messages (Mistral also gets `name`), pictures as a following user message. The assistant message is replayed as it came minus reasoning fields, so Gemini's thought signatures survive. When the chat outgrows the model's **Context** setting (32,768 for local presets, 128,000 otherwise), the oldest tool results are replaced by a short note (`chat::fit`).
- Usage is summed from what the providers report and shown under the chat, with cached tokens.

## Limits

- Tests use scripted providers. `a_real_model_places_and_edits_parts_and_undo_takes_them_back` (ignored; `AXCENITY_LIVE_MODEL`, `AXCENITY_LIVE_ADDRESS`, `AXCENITY_LIVE_MODEL2`) drives a real OpenAI-compatible server: place, colour, switch model, make twice as wide, undo all. Run it by hand after changing a wire format. Qwen3 8B in LM Studio (2026-12-23) took 4-18 s a message; before the fixes it named objects bare (`"Crate"`) and set an absolute size for "twice as wide".
- No streaming: an answer appears whole.
- Only one chat; it isn't saved with the project.
