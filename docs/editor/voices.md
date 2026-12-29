# Voices (optional)

Characters can say their lines out loud in Character Studio, in a voice that
sounds like a person and in the mood of their expression. The voices are an
add-on: nothing of them ships with the engine or lives in a repository. A
developer installs the ones they want in **Settings ▸ Voices**, the editor
downloads them from Hugging Face into its own data folder, and games only
ever get the voice lines saved from them (a sound and a lip sync each).

Code: the `axcenity-voice` crate (`crates/voice`), the editor's
`voices.rs` (names, where it's installed), `app/voice_settings.rs` (the
page) and `character_workspace/speech.rs` with `panel/speech.rs` (Speak a
line). The decision: [ADR-0069](../../wiki/Architecture/Architecture-Decisions/ADR-0069-Voices-Are-An-Optional-Add-On-Downloaded-From-Hugging-Face.md).

## The models

| Model | What it does | Download |
| --- | --- | --- |
| Qwen3, a voice you describe (`qwen3-described`, Qwen3-TTS 12 Hz 1.7B VoiceDesign) | A voice written in words ("a man in his fifties with a low, gravelly voice"), with the mood said as a direction. The most natural. | 4.5 GB |
| Qwen3 preset speakers (`qwen3-preset`, Qwen3-TTS 12 Hz 1.7B CustomVoice) | Nine speakers (Ryan and Aiden native English; the others speak English with their own language's accent, which the picker says), with the mood as a direction. | 4.5 GB |
| ZONOS3 preset voices (`zonos3`, ZONOS3-Mini) | Ten voices, mood dials (arousal, valence and the emotions' own) and stress on single words. Quicker. | 1.2 GB |

All three are Apache-2.0 (ZONOS3's code is MIT). Each file is pinned to a
commit of its repository with its size and SHA-256 (`models.rs`), checked
as it downloads; a download cut short goes on where it stopped.

## Installing (`install.rs`)

One install or removal runs at a time (a lock file in the folder: two
editors can't both write it), on a thread of its own; Cancel stops at the
next chance and keeps what was downloaded. Everything goes in the editor's
data folder's `Voices` (Settings ▸ Voices shows where and how big, and
`install.log` there keeps the last install's output):

1. `uv` (0.14.0, from its wheel on PyPI, pinned by SHA-256) makes a Python
   3.13 of the add-on's own (`python-installs/`, `python/`; it never uses
   or changes the computer's own Python).
2. For Qwen3: PyTorch for the graphics card (NVIDIA: CUDA 12.8; AMD on
   Linux: ROCm 7.1, 7.0 or 6.4; Apple: PyPI's, with Metal; none: CPU), then
   `qwen-tts` 0.1.1 and its libraries at pinned versions, and the helper
   (`helper/axcenity_voice.py`), which says which device it found.
   `AXCENITY_VOICE_TORCH_INDEX` (an index address, or `pypi`) picks another
   PyTorch. torchaudio isn't installed: only the 25 Hz tokenizer the 12 Hz
   models don't use needs it, so the helper answers its import itself.
3. The model's files from `huggingface.co/<repo>/resolve/<commit>/<file>`.
4. For ZONOS3: its source at a pinned commit (Git, with two submodules),
   built with CMake (the computer's, else one installed into the add-on's
   Python) into a single program, with Vulkan when the Vulkan SDK is there
   (else the CPU; Metal on macOS); a build cut short carries on. The source
   and build are deleted after. Building needs Git, Rust (cargo) and a C++
   compiler: the page says which are missing before Install, and the
   install refuses at once without them.
5. A marker per part in `ready/`: a model counts as installed only with
   its marker and its runtime's.

Remove deletes a model's files (and ZONOS3's program); with none left, the
whole folder.

## Saying a line (`speaker.rs`, `qwen.rs`, `zonos.rs`, `mood.rs`)

`Speaker` keeps a thread that starts what a line needs the first time it's
needed and says one line at a time. Qwen3 runs the helper (`serve`: one
JSON request a line on its input, one answer on its output; the model stays
loaded) with the mood in words (`mood::words`: "angrily, with a tight,
rising voice and hard stress. Put natural emphasis on "dare"."). ZONOS3
runs its server on a free local port and gets the mood as dials
(`mood::dials`, about half the model's full doses: full doses shout; Angry, Frustrated and Menacing are held in, with half the anger dial and a little less energy, while Furious, Enraged and Screaming get the full anger dial and grow louder over the line) and
the stressed words as emphasis spans. Every built-in expression has a mood
family (a test checks). A line with the same text, mood, voice and seed
gives the same take.

On a CPU a line takes about 45 s with Qwen3 and 13 s with ZONOS3 (cloud
test, 4 cores, a 4 to 5 s line); a graphics card is much quicker.

Where Qwen3 makes lines is a choice in Settings ▸ Voices (`RunsOn`, kept in
the add-on folder's `runs-on.json`, read for each line), shown when its
Python found a graphics card. **Shared with the screen** is the default:
the helper waits for the card at the end of each step of the talker and of
its code predictor (forward hooks, `Pace`) and pauses for a quarter of the
time (`CARD_SHARE` 0.75), so the desktop, drawn on the same card, gets its
frames: on Paul's card it stayed about 75 % busy instead of 99 %, and lines
took about as long (2.9 and 4.2 s for 2.7 and 3.9 s of speech; the warm
full-speed line took 7.4 s). **Full speed** doesn't
pause. **The processor** loads the model on the CPU even with a card
(float32; 13 s for 3.4 s of speech on his 16-core processor, the card at 1 %). Why (2026-12-29, Paul: graphics glitches across the screen
while a line is made): on his RX 9070 XT, Qwen3 held the card 97 to 100 %
busy for the whole of each line (15 to 20 s), with 5 of 16 GB of its memory
and no driver fault. The helper's answer says how long it paused and on
which device. Character Studio's preview also draws 10 frames a second
instead of every frame while a line is being made (not while it's said).

## In Character Studio

See [character-studio.md](character-studio.md), Speak a line: the
character's Voice (kept in its file as `voice`), Speak, New take and Save
line (`Voice Lines/<character>/<line>.wav` with its `.lipsync.json`). The
line's mood is the expression picked; with none (Neutral) it is the mood
the line's words read in (`anim` `line_mood`), and the face follows its
phrases. The voice's lines are kept while the character is open.
Describe made-up voices only, never a real person's: the add-on has no
voice cloning.

## Tests

`crates/voice/src/tests.rs` (stars marking stressed words, every model's
files pinned, the status an install leaves, PyTorch picked by graphics
card), `mood.rs` and `zonos.rs`'s own (every expression's family, the
mood's words, a ZONOS3 request's dials and spans in character offsets, a
WAV's length); the editor's `speech_tests.rs`. A real install and line:
`cargo run -p axcenity-voice --example voice -- install <folder> preset
zonos`, then `-- say <folder> zonos Wyatt Angry "Don't you *dare* lie to
me." out.wav` (it downloads gigabytes, so no test does it).
