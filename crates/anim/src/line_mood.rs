//! Reading a line's mood from its words, so a face can follow what it
//! says without an expression being picked: "I'm *so* sorry" reads Sad,
//! "How dare you!" Angry, "Wait, what?" Surprised. Each phrase reads on
//! its own, so a line can change mood as it goes ("Thank you. But I can't
//! stay." goes from Happy to Sad); a phrase with nothing to read keeps the
//! mood before it.
//!
//! The words are a short list of plain English cues, not a language
//! model: it reads the obvious, and an expression picked by hand always
//! wins over it.

use crate::speech::{Phrase, PhraseEnd};

/// The mood a phrase reads in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhraseMood {
    /// A built-in expression (`Happy`, `Angry`...).
    pub mood: &'static str,
    /// How strongly, 0 to 1.
    pub strength: f32,
}

/// Words (and two-word cues) that carry a mood, and how much.
const CUES: &[(&str, &str, f32)] = &[
    // Angry
    ("dare", "Angry", 0.9),
    ("damn", "Angry", 0.7),
    ("damned", "Angry", 0.7),
    ("hell", "Angry", 0.5),
    ("hate", "Angry", 0.8),
    ("stupid", "Angry", 0.6),
    ("idiot", "Angry", 0.8),
    ("liar", "Angry", 0.8),
    ("lied", "Angry", 0.6),
    ("shut up", "Angry", 0.9),
    ("get out", "Angry", 0.8),
    ("enough", "Angry", 0.5),
    ("angry", "Angry", 0.7),
    ("furious", "Angry", 0.9),
    ("told you", "Frustrated", 0.8),
    ("anyway", "Frustrated", 0.4),
    ("again", "Frustrated", 0.3),
    ("seriously", "Frustrated", 0.5),
    ("ugh", "Frustrated", 0.8),
    ("every time", "Frustrated", 0.6),
    ("sick of", "Frustrated", 0.8),
    ("tired of", "Frustrated", 0.7),
    // Happy
    ("thank", "Happy", 0.6),
    ("thanks", "Happy", 0.6),
    ("glad", "Happy", 0.7),
    ("great", "Happy", 0.6),
    ("love", "Happy", 0.7),
    ("lovely", "Happy", 0.7),
    ("wonderful", "Happy", 0.8),
    ("beautiful", "Happy", 0.6),
    ("happy", "Happy", 0.7),
    ("nice", "Happy", 0.4),
    ("welcome", "Happy", 0.5),
    ("haha", "Laughing", 0.9),
    ("ha", "Laughing", 0.5),
    ("awesome", "Excited", 0.8),
    ("amazing", "Excited", 0.8),
    ("yes", "Excited", 0.3),
    ("can't wait", "Excited", 0.9),
    ("finally", "Relieved", 0.6),
    ("phew", "Relieved", 0.9),
    ("safe", "Relieved", 0.4),
    ("proud", "Proud", 0.8),
    // Sad
    ("sorry", "Sad", 0.7),
    ("miss", "Sad", 0.5),
    ("lost", "Sad", 0.5),
    ("gone", "Sad", 0.5),
    ("died", "Sad", 0.9),
    ("dead", "Sad", 0.6),
    ("alone", "Sad", 0.6),
    ("goodbye", "Sad", 0.5),
    ("sad", "Sad", 0.7),
    ("cry", "Sad", 0.7),
    ("can't stay", "Sad", 0.6),
    ("my fault", "Guilty", 0.8),
    ("forgive", "Guilty", 0.6),
    ("disappointed", "Disappointed", 0.8),
    // Afraid
    ("afraid", "Fearful", 0.8),
    ("scared", "Fearful", 0.8),
    ("help", "Fearful", 0.5),
    ("run", "Fearful", 0.4),
    ("hide", "Fearful", 0.5),
    ("please", "Pleading", 0.5),
    ("worried", "Worried", 0.7),
    ("careful", "Worried", 0.5),
    ("what if", "Worried", 0.6),
    ("hope", "Worried", 0.3),
    // Surprised, doubting
    ("wow", "Surprised", 0.8),
    ("whoa", "Surprised", 0.8),
    ("no way", "Surprised", 0.8),
    ("really", "Surprised", 0.3),
    ("oh", "Surprised", 0.4),
    ("huh", "Confused", 0.7),
    ("mean", "Confused", 0.2),
    ("sure", "Skeptical", 0.2),
    ("suppose", "Thoughtful", 0.4),
    ("maybe", "Thoughtful", 0.3),
    ("hmm", "Thoughtful", 0.8),
    ("gross", "Disgusted", 0.9),
    ("disgusting", "Disgusted", 0.9),
    ("ew", "Disgusted", 0.8),
    ("yuck", "Disgusted", 0.9),
    ("won't stop", "Determined", 0.8),
    ("let's go", "Determined", 0.6),
];

/// Words that turn a mood word around ("not happy", "don't be sad", "no
/// need to be afraid"): a mood word up to four words after one counts
/// for nothing, rather than for its opposite.
const TURNING: &[&str] = &[
    "not", "no", "never", "don't", "didn't", "isn't", "wasn't", "won't", "aren't", "nothing",
    "without", "stop",
];

/// How many words back a turning word reaches.
const TURN_REACH: usize = 4;

/// The mood each of `phrases` reads in (None: nothing to read; it keeps
/// the one before).
pub fn phrase_moods(phrases: &[Phrase]) -> Vec<Option<PhraseMood>> {
    let mut moods = Vec::with_capacity(phrases.len());
    let mut before: Option<PhraseMood> = None;
    for phrase in phrases {
        let read = read_phrase(phrase);
        let mood = match read {
            Some(read) => {
                before = Some(read);
                Some(read)
            }
            // Kept a little weaker, until something new is said.
            None => before.map(|mood| PhraseMood {
                strength: mood.strength * 0.85,
                ..mood
            }),
        };
        moods.push(mood);
    }
    moods
}

/// The line's mood overall: the one its phrases read strongest in, all
/// told.
pub fn line_mood(phrases: &[Phrase]) -> Option<PhraseMood> {
    let mut totals: Vec<(&'static str, f32, f32)> = Vec::new();
    for read in phrases.iter().filter_map(read_phrase) {
        match totals.iter_mut().find(|(mood, _, _)| *mood == read.mood) {
            Some((_, sum, most)) => {
                *sum += read.strength;
                *most = most.max(read.strength);
            }
            None => totals.push((read.mood, read.strength, read.strength)),
        }
    }
    totals
        .into_iter()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(mood, _, most)| PhraseMood {
            mood,
            strength: most,
        })
}

/// What one phrase reads as from its words and how it ends.
fn read_phrase(phrase: &Phrase) -> Option<PhraseMood> {
    let words: Vec<String> = phrase
        .words
        .iter()
        .map(|word| {
            word.text
                .to_lowercase()
                .trim_matches(|c: char| !c.is_alphanumeric() && c != '\'')
                .replace('’', "'")
        })
        .collect();
    let mut totals: Vec<(&'static str, f32)> = Vec::new();
    for (index, word) in words.iter().enumerate() {
        let turned = words[index.saturating_sub(TURN_REACH)..index]
            .iter()
            .any(|before| TURNING.contains(&before.as_str()));
        let pair = words.get(index + 1).map(|next| format!("{word} {next}"));
        for &(cue, mood, strength) in CUES {
            let hit = if cue.contains(' ') {
                pair.as_deref() == Some(cue)
            } else {
                word == cue
            };
            if !hit || turned {
                continue;
            }
            // A stressed word counts for more.
            let marked = phrase.words[index].marked;
            let strength = strength * if marked { 1.3 } else { 1.0 };
            match totals.iter_mut().find(|(m, _)| *m == mood) {
                Some((_, sum)) => *sum += strength,
                None => totals.push((mood, strength)),
            }
        }
    }
    // "What?!" on its own.
    if words.len() == 1
        && words[0] == "what"
        && matches!(phrase.end, PhraseEnd::Question | PhraseEnd::Exclaim)
    {
        totals.push(("Surprised", 0.7));
    }
    let Some((mood, strength)) = totals.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)) else {
        // A phrase in capitals with no mood word is shouted in anger.
        let letters: Vec<char> = phrase
            .words
            .iter()
            .flat_map(|word| word.text.chars())
            .filter(|c| c.is_alphabetic())
            .collect();
        let shouted = letters.len() >= 4 && letters.iter().all(|c| c.is_uppercase());
        return shouted.then_some(PhraseMood {
            mood: "Angry",
            strength: 0.6,
        });
    };
    let lift = match phrase.end {
        PhraseEnd::Exclaim => 1.35,
        PhraseEnd::Question if mood == "Surprised" => 1.5,
        _ => 1.0,
    };
    Some(PhraseMood {
        mood,
        strength: (strength * lift).clamp(0.0, 1.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::read_line;

    fn moods(text: &str) -> Vec<Option<&'static str>> {
        phrase_moods(&read_line(text))
            .into_iter()
            .map(|read| read.map(|read| read.mood))
            .collect()
    }

    #[test]
    fn a_line_reads_in_the_mood_of_its_words() {
        let line = |text| line_mood(&read_line(text)).map(|read| read.mood);
        assert_eq!(
            line("I *told* you this would happen. And you went ahead anyway."),
            Some("Frustrated")
        );
        assert_eq!(line("How dare you!"), Some("Angry"));
        assert_eq!(line("I'm so sorry for your loss."), Some("Sad"));
        assert_eq!(line("Thank you, that's wonderful."), Some("Happy"));
        assert_eq!(line("Please, I'm scared."), Some("Fearful"));
        assert_eq!(line("Wait. What?"), Some("Surprised"));
        assert_eq!(line("GET DOWN NOW"), Some("Angry"), "shouted");
        for plain in [
            "The train leaves at nine.",
            "Put the box on the table, then close the door.",
            "Where did you park the car?",
            "It was raining when we got there...",
        ] {
            assert_eq!(line(plain), None, "{plain}: nothing to read, so neutral");
        }
    }

    #[test]
    fn each_phrase_reads_on_its_own_and_keeps_the_mood_before() {
        assert_eq!(
            moods("Thank you. But I can't stay. Not tonight."),
            [Some("Happy"), Some("Sad"), Some("Sad")]
        );
        assert_eq!(moods("The door was open, and then."), [None, None]);
    }

    #[test]
    fn a_word_turned_around_counts_for_nothing_and_a_stressed_one_for_more() {
        for turned in [
            "I'm not happy.",
            "Don't be sad.",
            "There's no need to be afraid.",
            "I'm not sorry.",
        ] {
            assert_eq!(
                line_mood(&read_line(turned)),
                None,
                "{turned}: no mood, not its opposite"
            );
        }
        let plain = line_mood(&read_line("I miss her.")).unwrap();
        let stressed = line_mood(&read_line("I *miss* her.")).unwrap();
        assert!(stressed.strength > plain.strength);
        let calm = line_mood(&read_line("How dare you.")).unwrap();
        let shouted = line_mood(&read_line("How dare you!")).unwrap();
        assert!(shouted.strength >= calm.strength);
    }
}
