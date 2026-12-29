//! A line's mood, the expression the face wears while it speaks, as each
//! model takes it: plain words for Qwen3 ("angrily, with a tight, rising
//! voice") and steering dials for ZONOS3 (`emotions.angry` 2, ...).
//!
//! The 49 built-in expressions fall into a few families; a family's dials
//! are about half of ZONOS3's full strength, since full strength turned
//! every mood into shouting in the round 3 trial.

/// How a family of moods sounds.
struct Family {
    /// For Qwen3, after "speaking".
    words: &'static str,
    /// ZONOS3 dials, `<set>.<direction>` and dose.
    dials: &'static [(&'static str, f32)],
}

const CALM: Family = Family {
    words: "in a calm, matter-of-fact way",
    dials: &[],
};
const HAPPY: Family = Family {
    words: "happily and warmly, smiling as they speak",
    dials: &[("emotions.happy", 2.5), ("mood.valence", 1.0)],
};
const EXCITED: Family = Family {
    words: "excitedly, fast and bright, barely able to contain it",
    dials: &[
        ("emotions.happy", 2.0),
        ("mood.arousal", 1.5),
        ("delivery.tempo", 0.5),
    ],
};
/// Angry but held in: firm and hard on the stressed words, without the
/// climb to a shout that the full anger dial brings over a line.
const ANGRY: Family = Family {
    words: "angrily, with a tight, rising voice and hard stress",
    dials: &[
        ("emotions.angry", 1.0),
        ("mood.valence", -1.5),
        ("mood.dominance", 1.0),
        ("mood.arousal", -0.5),
    ],
};
/// Raging: louder and louder over the line, for a screaming face.
const FURIOUS: Family = Family {
    words: "furiously, shouting, voice rising and cracking with rage",
    dials: &[("emotions.angry", 2.0), ("mood.valence", -1.5)],
};
const SAD: Family = Family {
    words: "sadly and quietly, slow, with a heavy, tired voice close to tears",
    dials: &[("emotions.sad", 3.0), ("mood.arousal", -1.0)],
};
const SCARED: Family = Family {
    words: "fearfully, in a hushed, shaky voice, breath held",
    dials: &[("emotions.scared", 5.0), ("delivery.whisper", 0.5)],
};
const SUSPICIOUS: Family = Family {
    words: "suspiciously, slow and measured, doubting every word",
    dials: &[
        ("emotions.confused", 1.5),
        ("mood.valence", -1.0),
        ("delivery.tempo", -0.5),
        ("expressive.expressive", 2.0),
    ],
};
const TENDER: Family = Family {
    words: "tenderly and softly, gentle and close",
    dials: &[
        ("emotions.serene", 3.0),
        ("mood.valence", 1.5),
        ("mood.arousal", -1.0),
    ],
};
const SURPRISED: Family = Family {
    words: "in surprise, voice jumping up, caught off guard",
    dials: &[("mood.arousal", 2.0), ("expressive.expressive", 3.0)],
};
const TIRED: Family = Family {
    words: "wearily, slow and low, worn out",
    dials: &[("mood.arousal", -2.0), ("delivery.tempo", -1.0)],
};
const CONFUSED: Family = Family {
    words: "uncertainly, puzzled, searching for the words",
    dials: &[("emotions.confused", 2.0)],
};
const SCORNFUL: Family = Family {
    words: "with cold contempt, flat and cutting",
    dials: &[("mood.valence", -2.0), ("mood.dominance", 2.0)],
};
const DETERMINED: Family = Family {
    words: "firmly and steadily, with quiet resolve",
    dials: &[("mood.dominance", 2.0), ("mood.arousal", 0.5)],
};

/// The family of `mood` (an expression's name; any case).
fn family(mood: &str) -> Option<&'static Family> {
    let family = match mood.trim().to_ascii_lowercase().as_str() {
        "" | "neutral" | "thoughtful" | "concentrating" | "bored" => &CALM,
        "happy" | "proud" | "relieved" | "smirk" | "winking" => &HAPPY,
        "excited" | "laughing" | "awestruck" => &EXCITED,
        "angry" | "frustrated" | "menacing" => &ANGRY,
        "furious" | "enraged" | "screaming" => &FURIOUS,
        "sad" | "grief" | "crying" | "disappointed" | "guilty" | "pleading" | "pouting" => &SAD,
        "fearful" | "scared" | "terrified" | "worried" | "paranoid" | "shivering" | "wincing"
        | "pain" => &SCARED,
        "suspicious" | "skeptical" | "sneaky" | "eyeroll" => &SUSPICIOUS,
        "tender" | "embarrassed" => &TENDER,
        "surprised" | "shocked" | "disbelief" => &SURPRISED,
        "sleepy" | "exhausted" | "yawning" | "dazed" | "panting" | "straining" => &TIRED,
        "confused" => &CONFUSED,
        "disgusted" | "contempt" => &SCORNFUL,
        "determined" | "resolute" => &DETERMINED,
        _ => return None,
    };
    Some(family)
}

/// How a line in `mood` is said, for Qwen3: words that follow
/// "speaking", then which words to stress. A mood with no family is said
/// "in a <mood> way".
pub fn words(mood: &str, stressed: &[&str]) -> String {
    let mut words = match family(mood) {
        Some(family) => family.words.to_owned(),
        None => format!("in a {} way", mood.trim().to_lowercase()),
    };
    words.push('.');
    if !stressed.is_empty() {
        let list: Vec<String> = stressed.iter().map(|word| format!("\"{word}\"")).collect();
        words.push_str(" Put natural emphasis on ");
        words.push_str(&list.join(", "));
        words.push('.');
    }
    words
}

/// ZONOS3's dials for `mood` (none for a calm line or an unknown mood).
pub fn dials(mood: &str) -> &'static [(&'static str, f32)] {
    family(mood).map_or(&[], |family| family.dials)
}

/// ZONOS3's dials on one stressed word: the studio's own Emphasis control
/// (a 6 semitone lift, about 65 ms longer, 1.6 dB louder at 4.5).
pub const EMPHASIS: &[(&str, f32)] = &[("emphasis_nv_nodur.emphasis", 5.0), ("mood.arousal", 0.5)];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_built_in_expression_has_a_family() {
        // The built-in expressions' names (crates/anim/faces/expressions).
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../anim/faces/expressions");
        let mut names = 0;
        for entry in std::fs::read_dir(folder).unwrap() {
            let name = entry.unwrap().file_name().to_string_lossy().into_owned();
            let Some(mood) = name.strip_suffix(".expression.json") else {
                continue;
            };
            names += 1;
            assert!(family(mood).is_some(), "{mood} has no voice family");
        }
        assert!(names >= 40, "only {names} expressions found");
    }

    #[test]
    fn words_name_the_mood_and_the_stressed_words() {
        assert_eq!(
            words("Angry", &["dare", "right"]),
            "angrily, with a tight, rising voice and hard stress. Put natural emphasis on \"dare\", \"right\"."
        );
        assert_eq!(words("Wistful", &[]), "in a wistful way.");
        assert!(dials("neutral").is_empty());
        assert_eq!(dials("ANGRY")[0], ("emotions.angry", 1.0));
    }

    #[test]
    fn furious_is_angry_without_holding_it_in() {
        let anger = |mood: &str| {
            dials(mood)
                .iter()
                .find(|(dial, _)| *dial == "emotions.angry")
                .map_or(0.0, |(_, dose)| *dose)
        };
        assert!(anger("Furious") > anger("Angry"));
        assert_eq!(anger("Screaming"), anger("Furious"));
        assert_eq!(anger("Frustrated"), anger("Angry"));
        assert!(words("Furious", &[]).starts_with("furiously"));
    }
}
