//! The optional voice add-on (`axcenity-voice`) as the editor shows it:
//! where it's installed and what its models and voices are called.
//! Settings ▸ Voices installs it (`app/voices.rs`); Character Studio's
//! Speak a line uses it (`character_workspace/speech.rs`).

use axcenity_locale::tr;
use axcenity_voice::{Layout, Model, Preset};

/// Where the add-on goes: the editor's data folder's `Voices`. None on a
/// computer with no data folder, and in tests unless
/// `AXCENITY_VOICES_TEST_DIR` names an installed one (the hand test,
/// `app/guide_steps/voices.rs`).
pub fn default_layout() -> Option<Layout> {
    if cfg!(test) {
        return std::env::var_os("AXCENITY_VOICES_TEST_DIR")
            .map(|dir| Layout::new(std::path::PathBuf::from(dir)));
    }
    eframe::storage_dir(crate::APP_ID).map(|data| Layout::new(data.join("Voices")))
}

/// A model's name.
pub fn name(model: Model) -> &'static str {
    match model {
        Model::Described => tr("Qwen3, a voice you describe"),
        Model::Preset => tr("Qwen3 preset speakers"),
        Model::Zonos => tr("ZONOS3 preset voices"),
    }
}

/// What a model does, for Settings ▸ Voices.
pub fn about(model: Model) -> &'static str {
    match model {
        Model::Described => tr(
            "Write what the voice sounds like (age, accent, tone) and characters speak in it, \
             in the mood of their expression. The most natural of the three.",
        ),
        Model::Preset => tr(
            "Nine ready-made speakers, in the mood of the character's expression. Ryan and \
             Aiden are native English speakers.",
        ),
        Model::Zonos => tr(
            "Ten ready-made voices with mood dials and stress on single words. Quicker than \
             Qwen3. It's built on this computer when installed, which needs Git, Rust and a C++ \
             compiler (with the Vulkan SDK it uses the graphics card).",
        ),
    }
}

/// A model's preset voices (none for [`Model::Described`]).
pub fn presets(model: Model) -> &'static [Preset] {
    match model {
        Model::Described => &[],
        Model::Preset => axcenity_voice::QWEN_SPEAKERS,
        Model::Zonos => axcenity_voice::ZONOS_VOICES,
    }
}

/// The voice a character starts with on `model`: a woman's or a man's to
/// match its body when `feminine` says which it is.
pub fn first_voice(model: Model, feminine: Option<bool>) -> String {
    let presets = presets(model);
    if presets.is_empty() {
        return match feminine {
            Some(false) => axcenity_voice::DEFAULT_MAN_DESCRIPTION,
            _ => axcenity_voice::DEFAULT_DESCRIPTION,
        }
        .to_owned();
    }
    let womans = |preset: &&Preset| {
        let about = preset.about.to_ascii_lowercase();
        about.starts_with("woman") || about.starts_with("young woman")
    };
    let matching = match feminine {
        Some(true) => presets.iter().find(womans),
        Some(false) => presets.iter().find(|preset| !womans(preset)),
        None => None,
    };
    matching.unwrap_or(&presets[0]).name.to_owned()
}

/// `bytes` as gigabytes (or megabytes, under one).
pub fn size(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.1} GB", bytes as f64 / 1e9)
    } else {
        format!("{:.0} MB", bytes as f64 / 1e6)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_voice_matches_the_body() {
        assert_eq!(first_voice(Model::Zonos, Some(false)), "Wyatt");
        assert_eq!(first_voice(Model::Zonos, Some(true)), "Savannah");
        assert_eq!(first_voice(Model::Preset, Some(false)), "Ryan");
        assert_eq!(first_voice(Model::Preset, Some(true)), "Serena");
        assert!(first_voice(Model::Described, Some(false)).starts_with("A man"));
        assert!(first_voice(Model::Described, Some(true)).starts_with("A woman"));
        // A body that's neither: the first voice.
        assert_eq!(first_voice(Model::Zonos, None), "Savannah");
    }
}
