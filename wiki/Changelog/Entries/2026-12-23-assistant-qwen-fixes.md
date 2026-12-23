---
date: 2026-12-23
---
- **MCP bare names resolve, and the Assistant reads before a relative change** (editor `app/mcp/refs.rs` `resolve`, `not_here`; `app/mcp/assistant.rs` `instructions`; `docs/editor/mcp.md`). Found by a real run of the Assistant panel with Qwen3 8B in LM Studio (passed twice, ~30 s a run): a bare name that only one object has (`"Crate"`) now resolves to it instead of suggesting `World/Crate`, which cost the model a retry every time (two objects with the name still get the suggestion); "twice as wide" set an absolute size, so the chat prompt says to read the current value first, and the live test checks only the width doubled.
