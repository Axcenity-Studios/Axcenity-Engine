//! How English words are said: text to phonemes for speech (lip sync from
//! a typed line, and lining a line up with its recording).
//!
//! Words are looked up in the CMU Pronouncing Dictionary (126,000 words,
//! BSD-2-Clause, `speech/cmudict.txt.gz`, credited in NOTICE). A word it
//! hasn't got is tried without a common ending (`-s`, `-ed`, `-ing`,
//! `-ly`, `'s`...), then as two words it has ("trainyard"), and last by
//! spelling rules, which are rough but put the mouth through the right
//! kind of shapes. Numbers are said as words.
//!
//! Phonemes are ARPAbet, as the dictionary writes them: vowels carry a
//! stress digit (`1` main stress, `2` secondary, `0` none).

use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

/// The dictionary, gzipped `word PH PH...` lines (first pronunciation of
/// each word only).
const DICTIONARY: &[u8] = include_bytes!("../speech/cmudict.txt.gz");

/// One phoneme of a word: ARPAbet without its digit, and its stress for a
/// vowel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phone {
    /// `AA`, `B`, `CH`... (upper case, no digit).
    pub name: String,
    /// For a vowel: 0 none, 1 main, 2 secondary. `None` for a consonant.
    pub stress: Option<u8>,
}

impl Phone {
    /// Reads `AA1`, `b`, `IY0`.
    pub fn parse(text: &str) -> Self {
        let upper = text.trim().to_ascii_uppercase();
        let digit = upper.chars().last().and_then(|c| c.to_digit(10));
        let name: String = upper.chars().filter(|c| !c.is_ascii_digit()).collect();
        let stress = if is_vowel(&name) {
            Some(digit.unwrap_or(0) as u8)
        } else {
            None
        };
        Self { name, stress }
    }

    /// Whether it's a vowel (the centre of a syllable).
    pub fn is_vowel(&self) -> bool {
        is_vowel(&self.name)
    }

    /// As ARPAbet, with the stress digit on a vowel (`AA1`).
    pub fn arpabet(&self) -> String {
        match self.stress {
            Some(stress) => format!("{}{stress}", self.name),
            None => self.name.clone(),
        }
    }
}

/// The 15 ARPAbet vowels.
pub const VOWELS: [&str; 15] = [
    "AA", "AE", "AH", "AO", "AW", "AY", "EH", "ER", "EY", "IH", "IY", "OW", "OY", "UH", "UW",
];

/// Whether `name` (no digit) is an ARPAbet vowel.
pub fn is_vowel(name: &str) -> bool {
    VOWELS.contains(&name)
}

fn dictionary() -> &'static HashMap<String, Box<str>> {
    static WORDS: OnceLock<HashMap<String, Box<str>>> = OnceLock::new();
    WORDS.get_or_init(|| {
        let mut text = String::new();
        flate2::read::GzDecoder::new(DICTIONARY)
            .read_to_string(&mut text)
            .expect("the built-in pronouncing dictionary");
        let mut words = HashMap::with_capacity(130_000);
        for line in text.lines() {
            if let Some((word, phones)) = line.split_once(' ') {
                words.insert(word.to_owned(), phones.into());
            }
        }
        words
    })
}

/// How `word` is said, from the dictionary only (any case; `None` when
/// it isn't there).
pub fn dictionary_phones(word: &str) -> Option<Vec<Phone>> {
    let word = word.trim().to_lowercase();
    dictionary()
        .get(&word)
        .map(|phones| phones.split_whitespace().map(Phone::parse).collect())
}

/// How `word` is said: the dictionary, else the word less a common ending,
/// else two dictionary words, else spelling rules. Digits are read as a
/// number. Empty for a word with no letters or digits.
pub fn pronounce(word: &str) -> Vec<Phone> {
    let clean: String = word
        .chars()
        .filter(|c| c.is_alphanumeric() || *c == '\'')
        .collect::<String>()
        .trim_matches('\'')
        .to_lowercase();
    if clean.is_empty() {
        return Vec::new();
    }
    if clean.chars().all(|c| c.is_ascii_digit()) {
        return number_words(&clean)
            .iter()
            .flat_map(|word| pronounce(word))
            .collect();
    }
    if let Some(phones) = dictionary_phones(&clean) {
        return phones;
    }
    if let Some(phones) = with_ending(&clean) {
        return phones;
    }
    if let Some(phones) = compound(&clean) {
        return phones;
    }
    spell(&clean)
}

/// `word` as a dictionary word plus an ending.
fn with_ending(word: &str) -> Option<Vec<Phone>> {
    // (ending, what's put back on the stem, how the ending is said)
    const ENDINGS: &[(&str, &str, &str)] = &[
        ("'s", "", "Z"),
        ("s'", "", "Z"),
        ("ies", "y", "Z"),
        ("es", "", "IH0 Z"),
        ("s", "", "Z"),
        ("ied", "y", "D"),
        ("ed", "", "D"),
        ("ed", "e", "D"),
        ("d", "", "D"),
        ("ing", "", "IH0 NG"),
        ("ing", "e", "IH0 NG"),
        ("ly", "", "L IY0"),
        ("ily", "y", "L IY0"),
        ("er", "", "ER0"),
        ("ers", "", "ER0 Z"),
        ("est", "", "AH0 S T"),
        ("ness", "", "N AH0 S"),
        ("ful", "", "F AH0 L"),
        ("less", "", "L AH0 S"),
        ("ment", "", "M AH0 N T"),
        ("able", "", "AH0 B AH0 L"),
        ("ish", "", "IH0 SH"),
    ];
    for (ending, back, said) in ENDINGS {
        let Some(stem) = word.strip_suffix(ending) else {
            continue;
        };
        if stem.len() < 2 {
            continue;
        }
        let stem = format!("{stem}{back}");
        // A doubled last letter before -ed/-ing/-er: "stopped".
        let undoubled = {
            let bytes = stem.as_bytes();
            let n = bytes.len();
            (back.is_empty() && n >= 3 && bytes[n - 1] == bytes[n - 2])
                .then(|| stem[..n - 1].to_owned())
        };
        let found =
            dictionary_phones(&stem).or_else(|| undoubled.as_deref().and_then(dictionary_phones));
        if let Some(mut phones) = found {
            let mut said: Vec<Phone> = said.split_whitespace().map(Phone::parse).collect();
            // -s and -ed sound as the stem ends.
            let last = phones.last().map(|p| p.name.clone()).unwrap_or_default();
            if *said == [Phone::parse("Z")] && ["P", "T", "K", "F", "TH"].contains(&last.as_str()) {
                said = vec![Phone::parse("S")];
            }
            if *said == [Phone::parse("Z")]
                && ["S", "Z", "SH", "ZH", "CH", "JH"].contains(&last.as_str())
            {
                said = vec![Phone::parse("IH0"), Phone::parse("Z")];
            }
            if *said == [Phone::parse("D")] {
                if ["T", "D"].contains(&last.as_str()) {
                    said = vec![Phone::parse("IH0"), Phone::parse("D")];
                } else if ["P", "K", "F", "S", "SH", "CH", "TH"].contains(&last.as_str()) {
                    said = vec![Phone::parse("T")];
                }
            }
            phones.extend(said);
            return Some(phones);
        }
    }
    None
}

/// `word` as two dictionary words, the first as long as it can be.
fn compound(word: &str) -> Option<Vec<Phone>> {
    let chars: Vec<char> = word.chars().collect();
    for split in (3..chars.len().saturating_sub(2)).rev() {
        let (a, b): (String, String) = (
            chars[..split].iter().collect(),
            chars[split..].iter().collect(),
        );
        if let (Some(mut first), Some(second)) = (dictionary_phones(&a), dictionary_phones(&b)) {
            // The second word's main stress drops to secondary.
            first.extend(second.into_iter().map(|mut phone| {
                if phone.stress == Some(1) {
                    phone.stress = Some(2);
                }
                phone
            }));
            return Some(first);
        }
    }
    None
}

/// Spelling rules, longest match first, for a word the dictionary hasn't
/// got (names, made-up words). The first vowel gets the main stress.
fn spell(word: &str) -> Vec<Phone> {
    // (letters, phonemes; `V`/`C` mark what must come next: a vowel letter
    // or a consonant letter or the end).
    const RULES: &[(&str, &str)] = &[
        ("tion", "SH AH N"),
        ("sion", "ZH AH N"),
        ("ough", "AO"),
        ("augh", "AO"),
        ("eigh", "EY"),
        ("igh", "AY"),
        ("tch", "CH"),
        ("dge", "JH"),
        ("sch", "SH"),
        ("ch", "CH"),
        ("sh", "SH"),
        ("th", "TH"),
        ("ph", "F"),
        ("wh", "W"),
        ("ck", "K"),
        ("ng", "NG"),
        ("qu", "K W"),
        ("kn", "N"),
        ("wr", "R"),
        ("gh", "G"),
        ("ee", "IY"),
        ("ea", "IY"),
        ("ie", "IY"),
        ("ei", "EY"),
        ("ai", "EY"),
        ("ay", "EY"),
        ("oa", "OW"),
        ("oo", "UW"),
        ("ou", "AW"),
        ("ow", "OW"),
        ("oi", "OY"),
        ("oy", "OY"),
        ("au", "AO"),
        ("aw", "AO"),
        ("ew", "UW"),
        ("ue", "UW"),
        ("ar", "AA R"),
        ("er", "ER"),
        ("ir", "ER"),
        ("ur", "ER"),
        ("or", "AO R"),
        ("a", "AE"),
        ("e", "EH"),
        ("i", "IH"),
        ("o", "AA"),
        ("u", "AH"),
        ("y", "IY"),
        ("b", "B"),
        ("c", "K"),
        ("d", "D"),
        ("f", "F"),
        ("g", "G"),
        ("h", "HH"),
        ("j", "JH"),
        ("k", "K"),
        ("l", "L"),
        ("m", "M"),
        ("n", "N"),
        ("p", "P"),
        ("q", "K"),
        ("r", "R"),
        ("s", "S"),
        ("t", "T"),
        ("v", "V"),
        ("w", "W"),
        ("x", "K S"),
        ("z", "Z"),
    ];
    let letters: Vec<char> = word.chars().filter(|c| c.is_ascii_alphabetic()).collect();
    let is_vowel_letter = |c: char| "aeiou".contains(c);
    let mut phones: Vec<Phone> = Vec::new();
    let mut at = 0;
    while at < letters.len() {
        let rest: String = letters[at..].iter().collect();
        let next = |n: usize| letters.get(at + n).copied();
        // A silent final e, and a vowel made long by one ("cake", "mine").
        if letters[at] == 'e' && at + 1 == letters.len() && at > 0 && !phones.is_empty() {
            break;
        }
        let magic_e = next(1).is_some_and(|c| !is_vowel_letter(c))
            && next(2) == Some('e')
            && at + 3 == letters.len();
        if is_vowel_letter(letters[at]) && magic_e {
            let long = match letters[at] {
                'a' => "EY",
                'e' => "IY",
                'i' => "AY",
                'o' => "OW",
                _ => "UW",
            };
            phones.push(Phone::parse(long));
            at += 1;
            continue;
        }
        // c and g go soft before e, i and y.
        if (letters[at] == 'c' || letters[at] == 'g') && next(1).is_some_and(|c| "eiy".contains(c))
        {
            phones.push(Phone::parse(if letters[at] == 'c' { "S" } else { "JH" }));
            at += 1;
            continue;
        }
        // A final y after a consonant: "happy".
        if letters[at] == 'y' && at == 0 {
            phones.push(Phone::parse("Y"));
            at += 1;
            continue;
        }
        let (letters_used, said) = RULES
            .iter()
            .find(|(spelt, _)| rest.starts_with(spelt))
            .map(|(spelt, said)| (spelt.len(), *said))
            .unwrap_or((1, ""));
        // A doubled consonant is said once.
        let said_phones: Vec<Phone> = said.split_whitespace().map(Phone::parse).collect();
        let doubled = said_phones.len() == 1
            && !said_phones[0].is_vowel()
            && phones.last() == said_phones.first();
        if !doubled {
            phones.extend(said_phones);
        }
        at += letters_used;
    }
    let mut stressed = false;
    for phone in &mut phones {
        if phone.is_vowel() {
            phone.stress = Some(if stressed { 0 } else { 1 });
            stressed = true;
        }
    }
    phones
}

/// `digits` said as words, up to the billions ("1947" is "nineteen forty
/// seven" as a year would be when it's four digits from 1100 to 2099).
pub fn number_words(digits: &str) -> Vec<String> {
    let Ok(number) = digits.parse::<u64>() else {
        return digits
            .chars()
            .filter_map(|c| c.to_digit(10))
            .flat_map(|d| number_words(&d.to_string()))
            .collect();
    };
    if digits.len() == 4
        && (1100..2100).contains(&number)
        && number % 100 != 0
        && number / 100 != 20
    {
        let mut words = below_hundred(number / 100);
        let rest = number % 100;
        if rest < 10 {
            words.push("oh".into());
        }
        words.extend(below_hundred(rest));
        return words;
    }
    say_number(number)
}

fn say_number(number: u64) -> Vec<String> {
    if number == 0 {
        return vec!["zero".into()];
    }
    let mut words = Vec::new();
    let mut rest = number;
    for (size, name) in [
        (1_000_000_000, "billion"),
        (1_000_000, "million"),
        (1000, "thousand"),
    ] {
        if rest >= size {
            words.extend(say_number(rest / size));
            words.push(name.into());
            rest %= size;
        }
    }
    if rest >= 100 {
        words.extend(below_hundred(rest / 100));
        words.push("hundred".into());
        rest %= 100;
    }
    if rest > 0 {
        words.extend(below_hundred(rest));
    }
    words
}

fn below_hundred(number: u64) -> Vec<String> {
    const ONES: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 10] = [
        "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    if number < 20 {
        return vec![ONES[number as usize].into()];
    }
    let mut words = vec![TENS[(number / 10) as usize].to_string()];
    if !number.is_multiple_of(10) {
        words.push(ONES[(number % 10) as usize].into());
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(word: &str) -> String {
        pronounce(word)
            .iter()
            .map(Phone::arpabet)
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn dictionary_words_come_with_their_stress() {
        assert_eq!(said("hello"), "HH AH0 L OW1");
        assert_eq!(said("Window,"), "W IH1 N D OW0");
        assert_eq!(said("that's"), "DH AE1 T S");
    }

    #[test]
    fn endings_and_compounds_are_found_from_dictionary_words() {
        // Not in the dictionary as written.
        assert!(dictionary_phones("trainyards").is_none());
        assert_eq!(said("trainyards"), "T R EY1 N Y AA2 R D Z");
        assert!(said("lockpicking").starts_with("L AA1 K P IH2 K"));
    }

    #[test]
    fn unknown_words_are_spelled_out_with_one_main_stress() {
        let phones = pronounce("zorvath");
        assert_eq!(
            phones.iter().filter(|p| p.stress == Some(1)).count(),
            1,
            "{phones:?}"
        );
        assert_eq!(phones.first().unwrap().name, "Z");
        assert_eq!(phones.last().unwrap().name, "TH");
        assert_eq!(said("blake"), "B L EY1 K", "a long vowel before a silent e");
    }

    #[test]
    fn numbers_are_said_as_words() {
        assert_eq!(number_words("42"), ["forty", "two"]);
        assert_eq!(number_words("1947"), ["nineteen", "forty", "seven"]);
        assert_eq!(number_words("2000"), ["two", "thousand"]);
        assert_eq!(number_words("305"), ["three", "hundred", "five"]);
        assert_eq!(said("7"), "S EH1 V AH0 N");
    }
}
