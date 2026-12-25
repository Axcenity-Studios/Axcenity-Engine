# `voice`

- The optional voice add-on (Settings ▸ Voices, Character Studio's Speak a line): `models.rs` (the three models, pinned Hugging Face files), `install.rs` (uv, Python, PyTorch, downloads, the ZONOS3 build), `mood.rs` (a mood as Qwen3 words and ZONOS3 dials), `qwen.rs` (`helper/axcenity_voice.py` over stdin/stdout), `zonos.rs` (its local server), `speaker.rs` (the worker thread). Topic: `docs/editor/voices.md`.
- Editor only: the player must never depend on this crate. Nothing here is ever in the repo or a game: models download from Hugging Face into the editor's data folder.
- Every downloaded file is pinned by size and SHA-256 (`models.rs`); a new model revision means new pins.
