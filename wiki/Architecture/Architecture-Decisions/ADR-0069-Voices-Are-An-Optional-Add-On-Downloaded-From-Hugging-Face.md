---
title: "ADR-0069: Voices are an optional editor add-on, downloaded from Hugging Face and run in a Python of their own"
type: adr
adr: 69
adr_status: Accepted
date: 2026-12-24
supersedes:
superseded_by:
affects: [voice, editor, avatar]
source: [crates/voice/src/install.rs, crates/voice/src/models.rs, crates/voice/src/speaker.rs, crates/voice/helper/axcenity_voice.py, crates/editor/src/app/voice_settings.rs, crates/editor/src/character_workspace/speech.rs]
docs: [docs/editor/voices.md]
tags: [adr, editor, speech]
---

# ADR-0069: Voices are an optional editor add-on, downloaded from Hugging Face and run in a Python of their own

- **Status:** Accepted (Paul, 2026-12-24: Qwen3 described and preset "as an optional feature for developers to use and install in the engine for voice lines"; ZONOS3 "as an option to install"; "I dont want to host any AI in the main repo or in a seperate repo so see if it can download from hugging face and get setup automatically")
- **Date:** 2026-12-24
- **Affected systems:** the new `voice` crate, the editor (Settings ▸ Voices, Character Studio's Speak a line), `avatar` (a character's `voice`)

## Context and problem

Characters should say their lines in voices that sound like people, with real emotion and emphasis. Paul listened to three rounds of samples (Kokoro, Chatterbox, ZONOS3, Qwen3, 60 clips) and picked Qwen3-TTS (a voice from a description, and its preset speakers), with ZONOS3 as another choice. They are gigabytes of weights; Qwen3 runs only in PyTorch; ZONOS3's quick runtime is a C++ ggml server with no released binaries. No model may be kept in any repository.

## Considered alternatives

| Option | For | Against |
|---|---|---|
| An optional add-on: pinned files from Hugging Face, a Python made by `uv`, ZONOS3 built from source, all in the editor's data folder | Nothing in a repository; installed only by those who want it; PyTorch for each graphics card | Needs a network on install; building ZONOS3 needs Git, Rust and a C++ compiler |
| Ship the models with the engine | Works offline at once | Gigabytes in every download; Paul ruled out hosting models |
| Port Qwen3 to ONNX or Rust | No Python | A large port of a model that changes; its own runtime per graphics card |
| Ask developers to install Python and the libraries themselves | Least code | Not learnable without help; versions drift |
| A hosted text-to-speech service | No downloads | Keys, costs and a service between developers and their lines |

## Decision

Voices are an editor-only add-on (`axcenity-voice`). Settings ▸ Voices installs each model on request into the editor's data folder's `Voices`: `uv` from PyPI pinned by SHA-256 makes a Python 3.13 of its own; Qwen3 gets PyTorch for the graphics card it finds, `qwen-tts` and pinned libraries; each model's files come from Hugging Face at a pinned commit, checked by size and SHA-256; ZONOS3 is built from its pinned source into one program. A thread (`Speaker`) runs the Qwen3 helper or the ZONOS3 server and makes one line at a time. A character keeps its voice in its file (`Description::voice`); Character Studio saves a voiced line as a WAV and a lip sync, and games play only those (`Face:PlayLipSync`). The player and games never depend on the add-on.

## Reasons

- Paul's rule: no model in a repository; Hugging Face is where the models are published.
- Pinning every file, `uv` and every library keeps installs the same on every computer and refuses a changed file.
- A Python of its own never touches the developer's own Python, and removal deletes one folder.
- Saved lines are ordinary assets, so built games need no add-on, no Python and no graphics card.

## Consequences

- Installing needs a network and gigabytes (4.5 GB per Qwen3 model, 1.2 GB for ZONOS3); a CPU takes about 45 s (Qwen3) or 13 s (ZONOS3) for a 4 to 5 s line.
- AMD graphics cards get PyTorch through ROCm on Linux only; Windows with AMD runs Qwen3 on the CPU. ZONOS3 uses Vulkan when the Vulkan SDK is installed.
- No voice cloning: presets and described voices only.
- Revisit if a model of the same quality runs in ONNX or Rust, or when a newer revision is pinned.

## Implementation references

- `crates/voice/` (install, models with their pinned files, mood, speaker, the Qwen3 helper, the ZONOS3 client)
- `crates/editor/src/app/voice_settings.rs`, `crates/editor/src/voices.rs`, `crates/editor/src/character_workspace/speech.rs`, `panel/speech.rs`
- Checked in the cloud 2026-12-24: Qwen3 preset and ZONOS3 installed through `install.rs` (ZONOS3 built for the CPU), a line from each heard word for word by Whisper.
