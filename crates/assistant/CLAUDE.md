# `assistant`

- The built-in AI assistant's engine-free half: `provider.rs` (presets, `Connection`, where keys live), `chat.rs` (the provider-neutral transcript, trimming for small contexts, salvaging tool calls a small model wrote as text), `anthropic.rs` and `openai.rs` (the two wire formats every provider speaks), `http.rs` (the `Http` seam and `ureq`). Behavior: `docs/editor/assistant.md`.
- The tools are the MCP toolkit's (`axcenity_mcp::ToolSpec`); the editor runs them (`editor/src/app/assistant.rs`). Never add a tool here: a new tool goes in the MCP toolkit, under its profile's token budget.
- Keys never go in a project or the settings file: the credential store or an environment variable. Never log a request's headers.
