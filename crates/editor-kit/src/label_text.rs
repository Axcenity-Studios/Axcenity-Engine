//! Plain labels from code names (the inspector overhaul, Paul
//! 2026-12-24): a property's code name, such as `ExposureAdaptationSpeed`,
//! shown as spaced Title Case without the word its section already says
//! ("Adaptation Speed" under Exposure). Scripts keep the code name, which
//! the inspector shows in the hover.

/// `code` (PascalCase, camelCase or snake_case) as spaced Title Case, with
/// the leading word that repeats a one-word `section` title left out: under
/// "Shadows", `ShadowSoftness` is "Softness"; under "Exposure",
/// `MinExposure` stays "Min Exposure" (only a leading word goes). A name
/// that is only its section's word keeps it, and a title of several words
/// ("Tone & Bloom") takes nothing away, where what's left could be
/// unclear. Runs of capitals stay together
/// ("UI", "HDR", "RGB").
pub fn humanize(code: &str, section: &str) -> String {
    let words = words(code);
    let section: Vec<String> = section
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| word.to_lowercase())
        .collect();
    let skip = match &section[..] {
        [title] if words.len() > 1 && same_word(&words[0].to_lowercase(), title) => 1,
        _ => 0,
    };
    words[skip..]
        .iter()
        .map(|word| title(word))
        .collect::<Vec<_>>()
        .join(" ")
}

/// The words of a code name: split at underscores, at a lower-case letter
/// or digit followed by a capital, and before the last capital of a run
/// followed by a lower-case letter (`HDRImage` is HDR, Image).
fn words(code: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for part in code.split(['_', ' ', '-']).filter(|part| !part.is_empty()) {
        let chars: Vec<char> = part.chars().collect();
        let mut word = String::new();
        for (index, &c) in chars.iter().enumerate() {
            let previous = index.checked_sub(1).map(|i| chars[i]);
            let next = chars.get(index + 1).copied();
            let boundary = match previous {
                None => false,
                Some(previous) => {
                    (c.is_uppercase() && (previous.is_lowercase() || previous.is_ascii_digit()))
                        || (c.is_uppercase()
                            && previous.is_uppercase()
                            && next.is_some_and(char::is_lowercase))
                }
            };
            if boundary && !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            word.push(c);
        }
        if !word.is_empty() {
            words.push(word);
        }
    }
    if words.is_empty() {
        words.push(code.to_owned());
    }
    words
}

/// Whether a name's word repeats a section title's word: the same, or one
/// is the other with an "s" (Shadow under Shadows).
fn same_word(word: &str, title: &str) -> bool {
    word == title || word.strip_suffix('s') == Some(title) || title.strip_suffix('s') == Some(word)
}

/// `word` with its first letter capital; an all-capitals word (an
/// acronym) as it is.
fn title(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::humanize;

    #[test]
    fn code_names_read_as_spaced_title_case_without_their_section() {
        for (code, section, shown) in [
            ("ExposureAdaptationSpeed", "Exposure", "Adaptation Speed"),
            ("ExposureDarkKeep", "Exposure", "Dark Keep"),
            ("LocalExposure", "Exposure", "Local Exposure"),
            ("MinExposure", "Exposure", "Min Exposure"),
            ("ShadowSoftness", "Shadows", "Softness"),
            ("Exposure", "Exposure", "Exposure"),
            ("CastShadow", "Appearance", "Cast Shadow"),
            ("CanCollide", "Behavior", "Can Collide"),
            ("BloomEnabled", "Tone & Bloom", "Bloom Enabled"),
            ("ToneMapping", "Tone & Bloom", "Tone Mapping"),
            ("BloomIntensity", "Bloom", "Intensity"),
            ("max_step_height", "Movement", "Max Step Height"),
            ("HDRImage", "Sky", "HDR Image"),
            ("UIScale", "Other", "UI Scale"),
            ("Brightness", "Light", "Brightness"),
            ("Level2Height", "Other", "Level2 Height"),
        ] {
            assert_eq!(humanize(code, section), shown, "{code} in {section}");
        }
    }
}
