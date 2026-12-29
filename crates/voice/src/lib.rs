//! The optional voice add-on: characters say typed lines out loud.
//!
//! Nothing here ships with the engine or lives in a repository. When a
//! developer asks for a voice in Settings ▸ Voices, the editor downloads
//! it from Hugging Face into its own data folder and sets it up there
//! ([`install`]). Three models can be installed, alone or together:
//!
//! - Qwen3-TTS VoiceDesign ([`Model::Described`]): a voice written in words.
//! - Qwen3-TTS CustomVoice ([`Model::Preset`]): nine preset speakers.
//! - ZONOS3-Mini ([`Model::Zonos`]): ten preset voices, mood dials and
//!   stress on single words.
//!
//! Qwen3 runs in a Python of the add-on's own (made with `uv`, with
//! PyTorch for the computer's graphics card, or its CPU) through a small
//! helper ([`qwen`]); ZONOS3 runs as its own local server, built from its
//! source on install ([`zonos`]). [`Speaker`] keeps whichever is needed
//! running on a thread of its own and makes one line at a time. The
//! editor saves what it makes as a sound and a lip sync: a game only ever
//! plays those.

pub mod install;
pub mod models;
pub mod mood;
mod qwen;
mod speaker;
mod zonos;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub use models::Model;
pub use speaker::Speaker;

/// A preset voice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preset {
    /// What the model calls it, and what the editor shows.
    pub name: &'static str,
    /// What it sounds like.
    pub about: &'static str,
}

/// Qwen3's preset speakers (CustomVoice), the native English ones first:
/// the others speak English with their own language's accent.
pub const QWEN_SPEAKERS: &[Preset] = &[
    Preset {
        name: "Ryan",
        about: "Man, dynamic, with a strong rhythm (English)",
    },
    Preset {
        name: "Aiden",
        about: "Man, sunny American, clear (English)",
    },
    Preset {
        name: "Serena",
        about: "Young woman, warm and gentle (Chinese: English with a Chinese accent)",
    },
    Preset {
        name: "Vivian",
        about: "Young woman, bright, slightly edgy (Chinese: English with a Chinese accent)",
    },
    Preset {
        name: "Sohee",
        about: "Woman, warm, full of feeling (Korean: English with a Korean accent)",
    },
    Preset {
        name: "Ono_Anna",
        about: "Woman, playful and light (Japanese: English with a Japanese accent)",
    },
    Preset {
        name: "Uncle_Fu",
        about: "Older man, low and mellow (Chinese: English with a Chinese accent)",
    },
    Preset {
        name: "Dylan",
        about: "Young man, clear and natural (Beijing Chinese: English with a Chinese accent)",
    },
    Preset {
        name: "Eric",
        about: "Man, lively, slightly husky (Sichuan Chinese: English with a Chinese accent)",
    },
];

/// ZONOS3's English preset voices (its `gguf/voices/English`).
pub const ZONOS_VOICES: &[Preset] = &[
    Preset {
        name: "Savannah",
        about: "Woman, American",
    },
    Preset {
        name: "Wyatt",
        about: "Man, American",
    },
    Preset {
        name: "Imogen",
        about: "Woman, British",
    },
    Preset {
        name: "Rupert",
        about: "Man, British",
    },
    Preset {
        name: "Cillian",
        about: "Man, Irish",
    },
    Preset {
        name: "Jett",
        about: "Man, energetic",
    },
    Preset {
        name: "Thaddeus",
        about: "Man, announcer",
    },
    Preset {
        name: "Morgana",
        about: "Woman, a witch",
    },
    Preset {
        name: "Willow",
        about: "Woman, soft and close (ASMR)",
    },
    Preset {
        name: "Sakura",
        about: "Woman, anime style",
    },
];

/// The voice a description written in words starts from.
pub const DEFAULT_DESCRIPTION: &str =
    "A woman in her early thirties with a warm, clear, natural American voice";

/// [`DEFAULT_DESCRIPTION`] for a man's body.
pub const DEFAULT_MAN_DESCRIPTION: &str =
    "A man in his early thirties with a warm, clear, natural American voice";

/// Which voice says a line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoiceChoice {
    pub model: Model,
    /// For [`Model::Described`], what the voice sounds like; for the
    /// others, a preset's name.
    pub voice: String,
}

/// One line to say.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// The words, without stress marks.
    pub text: String,
    /// The stressed words, as byte ranges of `text`.
    pub stressed: Vec<std::ops::Range<usize>>,
    /// The expression it's said in (`Angry`), or empty for calm.
    pub mood: String,
    pub voice: VoiceChoice,
    /// The same seed and line give the same take.
    pub seed: u64,
}

impl Line {
    /// A line from text with `*stressed*` words, as Character Studio's
    /// Speak a line takes it.
    pub fn from_marked(marked: &str, mood: &str, voice: VoiceChoice) -> Line {
        let mut text = String::new();
        let mut stressed = Vec::new();
        let mut start = None;
        for c in marked.chars() {
            if c == '*' {
                match start.take() {
                    Some(at) => stressed.push(at..text.len()),
                    None => start = Some(text.len()),
                }
            } else {
                text.push(c);
            }
        }
        stressed.retain(|range| !range.is_empty());
        Line {
            text,
            stressed,
            mood: mood.to_owned(),
            voice,
            seed: 7,
        }
    }

    /// The stressed words themselves.
    pub fn stressed_words(&self) -> Vec<&str> {
        self.stressed
            .iter()
            .filter_map(|range| self.text.get(range.clone()))
            .collect()
    }
}

/// A line made.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    /// A WAV file's bytes.
    pub wav: Vec<u8>,
    /// How long it is.
    pub seconds: f64,
    /// How long it took to make.
    pub took: f64,
}

/// Where the add-on's files are, all under one folder, so removing it
/// removes everything.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub root: PathBuf,
}

impl Layout {
    pub fn new(root: impl Into<PathBuf>) -> Layout {
        Layout { root: root.into() }
    }

    /// The `uv` program that makes the Python.
    pub fn uv(&self) -> PathBuf {
        self.root.join("bin").join(exe("uv"))
    }

    /// The add-on's Python environment.
    pub fn python_env(&self) -> PathBuf {
        self.root.join("python")
    }

    /// Its Python program.
    pub fn python(&self) -> PathBuf {
        if cfg!(windows) {
            self.python_env().join("Scripts").join("python.exe")
        } else {
            self.python_env().join("bin").join("python")
        }
    }

    /// The Qwen3 helper script, written on install.
    pub fn helper(&self) -> PathBuf {
        self.root.join("axcenity_voice.py")
    }

    /// `model`'s downloaded files.
    pub fn model_dir(&self, model: Model) -> PathBuf {
        self.root.join("models").join(model.id())
    }

    /// ZONOS3's source, from its repository.
    pub fn zonos_source(&self) -> PathBuf {
        self.root.join("zonos3-source")
    }

    /// Where Qwen3 makes lines ([`RunsOn::CardShared`] until one is set).
    pub fn runs_on(&self) -> RunsOn {
        std::fs::read_to_string(self.root.join("runs-on.json"))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Keeps `runs` for the next lines (and the next time the editor runs).
    pub fn set_runs_on(&self, runs: RunsOn) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.root)?;
        std::fs::write(
            self.root.join("runs-on.json"),
            serde_json::to_string(&runs).unwrap_or_default(),
        )
    }

    /// The marker an install leaves when a part is ready (its contents say
    /// how: the device, the build).
    fn marker(&self, part: &str) -> PathBuf {
        self.root.join("ready").join(format!("{part}.json"))
    }
}

/// Where Qwen3 makes lines, chosen in Settings ▸ Voices and kept in the
/// add-on's folder (`runs-on.json`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RunsOn {
    /// The graphics card, with pauses so the screen keeps drawing (on
    /// Paul's RX 9070 XT, lines took about as long and the card stayed
    /// about 75 % busy instead of 99 %).
    #[default]
    CardShared,
    /// The graphics card, as fast as it goes: the screen can stutter or
    /// flicker while a line is made, since the voice holds the card.
    CardFull,
    /// The processor: the card is left alone, a line takes about four
    /// times as long (13 s for 3.4 s of speech on a 16-core processor).
    Processor,
}

impl RunsOn {
    pub const ALL: [RunsOn; 3] = [RunsOn::CardShared, RunsOn::CardFull, RunsOn::Processor];

    /// How much of the time the voice may keep the graphics card busy
    /// (1 for all of it; the helper pauses between steps for the rest).
    pub fn card_share(self) -> f64 {
        match self {
            RunsOn::CardShared => CARD_SHARE,
            RunsOn::CardFull | RunsOn::Processor => 1.0,
        }
    }
}

/// [`RunsOn::CardShared`]'s share of the card: the voice works for three
/// quarters of the time and pauses for a quarter, so the desktop gets a
/// slot each frame.
pub const CARD_SHARE: f64 = 0.75;

/// What's installed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    /// The models ready to use.
    pub models: Vec<Model>,
    /// Where Qwen3 runs (`"NVIDIA GeForce ... "`, `"cpu"`), once its
    /// Python is ready.
    pub python_device: Option<String>,
    /// How ZONOS3 was built (`"vulkan"`, `"cpu"`, `"metal"`).
    pub zonos_build: Option<String>,
    /// Bytes on disk.
    pub bytes: u64,
}

impl Status {
    pub fn has(&self, model: Model) -> bool {
        self.models.contains(&model)
    }
}

/// A part's marker, read.
fn read_marker(layout: &Layout, part: &str) -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(layout.marker(part)).ok()?;
    serde_json::from_str(&text).ok()
}

/// The models ready to use in `layout` (quick: it reads the markers only).
pub fn installed(layout: &Layout) -> Vec<Model> {
    let python = layout.marker("python").is_file();
    let zonos = layout.marker("zonos3-server").is_file();
    Model::ALL
        .into_iter()
        .filter(|model| read_marker(layout, model.id()).is_some())
        .filter(|model| match model {
            Model::Described | Model::Preset => python,
            Model::Zonos => zonos,
        })
        .collect()
}

/// What `layout` holds now (it adds up the files' sizes too).
pub fn status(layout: &Layout) -> Status {
    let python = read_marker(layout, "python");
    let zonos = read_marker(layout, "zonos3-server");
    Status {
        models: installed(layout),
        python_device: python.and_then(|value| value["name"].as_str().map(str::to_owned)),
        zonos_build: zonos.and_then(|value| value["build"].as_str().map(str::to_owned)),
        bytes: folder_size(&layout.root),
    }
}

/// Bytes in `folder` and below.
fn folder_size(folder: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => folder_size(&entry.path()),
            Ok(_) => entry.metadata().map_or(0, |meta| meta.len()),
            Err(_) => 0,
        })
        .sum()
}

/// `name` with the platform's program extension.
fn exe(name: &str) -> String {
    if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    }
}

#[cfg(test)]
mod tests;
