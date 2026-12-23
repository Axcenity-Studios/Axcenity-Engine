---
date: 2026-12-23
history: MCP server page gains the Assistant panel section (decisions, cost for small models); System inventory row for the Assistant panel
pages: Editor/MCP-Server, Architecture/System-Inventory
by: Claude
---
- **Assistant panel: chat with an AI model that builds in the editor** (new crate `assistant` (`axcenity-assistant`: provider presets, Anthropic Messages and OpenAI Chat Completions over `ureq`, context trimming, tool calls salvaged from text); editor `app/assistant.rs`, `app/assistant_settings.rs`, `app/mcp/assistant.rs` `Runner`, Pane::Assistant, Settings ▸ AI assistant; Paul 2026-12-23; `docs/editor/assistant.md`). The MCP tools run in the window for a model the user chats with: Claude, OpenAI, Gemini, OpenRouter, Groq, Mistral, DeepSeek, xAI, Together, Ollama, LM Studio or any OpenAI-compatible address, switchable mid-chat. **Decisions:** two wire formats and raw HTTP cover every provider (no SDKs, no `tokio`); the user answers destructive confirms on an Allow card, never the model; keys go to the Git credential store or the provider's environment variable, never a project or settings; local models get the `lite` tools automatically (≈2,000 tokens with the prompt). See [MCP server](../../Editor/MCP-Server.md#the-assistant-panel-2026-12-23).
