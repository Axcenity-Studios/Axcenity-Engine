//! Translations of the editor's interface.
//!
//! Text in the code stays English and is wrapped where it's shown:
//! `ui.button(tr("Save"))`. [`tr`] looks the English text up in the chosen
//! language's catalog (`assets/locales/<code>.json`, keyed by the English
//! text, like gettext) and gives the English back when there is no
//! translation yet, so a screen that isn't translated still reads.
//!
//! - [`tr`] for fixed text, [`tr_args`] for text with `{name}` placeholders,
//!   [`tr_ctx`] for a word that needs a context to translate.
//! - [`tr_key`] marks text kept in a constant or a table, translated later
//!   with `tr(CONSTANT)` where it's drawn. It changes nothing by itself.
//! - [`set_language`] picks the language for the whole program (the editor
//!   does so from Settings > Appearance > Language); [`on_this_thread`]
//!   gives one thread its own, for a test that draws other languages.
//!
//! `python scripts/i18n/strings.py check` finds every `tr`, `tr_args` and
//! `tr_key` literal in the code and checks each catalog has it.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

/// The writing system a language needs from the interface font.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Script {
    /// Latin letters with accents: Axcenity Sans has them.
    Latin,
    /// Cyrillic: Axcenity Sans has it.
    Cyrillic,
    /// Chinese characters, simplified forms.
    SimplifiedChinese,
    /// Kana and kanji.
    Japanese,
    /// Hangul.
    Korean,
}

impl Script {
    /// Whether the interface font lacks these characters, so a font from
    /// the computer has to be found for them.
    pub fn needs_system_font(self) -> bool {
        matches!(
            self,
            Script::SimplifiedChinese | Script::Japanese | Script::Korean
        )
    }
}

/// A language the interface can be shown in.
#[derive(Debug)]
pub struct Language {
    /// Its BCP 47 tag, also the catalog's file name: `de`, `pt-BR`, `zh-Hans`.
    pub code: &'static str,
    /// Its name in English: "German".
    pub english: &'static str,
    /// Its name in itself: "Deutsch".
    pub native: &'static str,
    pub script: Script,
    /// The catalog's JSON, or empty for English.
    catalog: &'static str,
}

impl Language {
    /// "Deutsch (German)", or "English" for English: how the language picker
    /// names it, readable whichever language is showing.
    pub fn label(&self) -> String {
        if self.native == self.english {
            self.native.to_owned()
        } else {
            format!("{} ({})", self.native, self.english)
        }
    }

    pub fn is_english(&self) -> bool {
        self.code == ENGLISH.code
    }
}

macro_rules! language {
    ($code:literal, $english:literal, $native:literal, $script:ident) => {
        Language {
            code: $code,
            english: $english,
            native: $native,
            script: Script::$script,
            catalog: include_str!(concat!("../../../assets/locales/", $code, ".json")),
        }
    };
}

/// English, the language the code is written in.
pub const ENGLISH: &Language = &LANGUAGES[0];

/// Every language, English first, then roughly by how many Steam users read
/// it (Valve's hardware survey).
pub static LANGUAGES: [Language; 12] = [
    Language {
        code: "en",
        english: "English",
        native: "English",
        script: Script::Latin,
        catalog: "",
    },
    language!(
        "zh-Hans",
        "Chinese (Simplified)",
        "简体中文",
        SimplifiedChinese
    ),
    language!("ru", "Russian", "Русский", Cyrillic),
    language!("es", "Spanish", "Español", Latin),
    language!("pt-BR", "Portuguese (Brazil)", "Português (Brasil)", Latin),
    language!("de", "German", "Deutsch", Latin),
    language!("ja", "Japanese", "日本語", Japanese),
    language!("fr", "French", "Français", Latin),
    language!("ko", "Korean", "한국어", Korean),
    language!("pl", "Polish", "Polski", Latin),
    language!("tr", "Turkish", "Türkçe", Latin),
    language!("it", "Italian", "Italiano", Latin),
];

/// The language with this code, if there is one.
pub fn language(code: &str) -> Option<&'static Language> {
    LANGUAGES
        .iter()
        .find(|language| language.code.eq_ignore_ascii_case(code))
}

/// The language that best fits a locale name such as `de-DE`, `de_AT.UTF-8`,
/// `pt-PT`, `zh-CN` or `zh-Hans-CN`. Traditional Chinese (`zh-TW`, `zh-HK`,
/// `zh-Hant`) has no catalog yet, so it fits none rather than the
/// simplified forms.
pub fn best_fit(locale: &str) -> Option<&'static Language> {
    // Drop the encoding and any modifier (`.UTF-8`, `@euro`), then split
    // the parts however they're joined.
    let locale = locale.split(['.', '@']).next().unwrap_or("");
    let parts: Vec<String> = locale
        .split(['-', '_'])
        .map(|part| part.to_ascii_lowercase())
        .collect();
    let primary = parts.first()?.as_str();
    match primary {
        "" | "c" | "posix" => None,
        "zh" => {
            let traditional = parts
                .iter()
                .skip(1)
                .any(|part| matches!(part.as_str(), "hant" | "tw" | "hk" | "mo"));
            (!traditional).then(|| language("zh-Hans")).flatten()
        }
        // Brazilian Portuguese serves every Portuguese reader until a
        // European catalog exists.
        "pt" => language("pt-BR"),
        // Norwegian Bokmål and others have no catalog: English.
        other => language(other),
    }
}

/// The computer's display language, if the interface has it:
/// `AXCENITY_LANGUAGE` first (a code such as `de`, for trying a language
/// without changing the setting), then the system's preferred languages in
/// order. English when none fits.
pub fn system_language() -> &'static Language {
    if let Ok(code) = std::env::var("AXCENITY_LANGUAGE")
        && let Some(language) = best_fit(code.trim())
    {
        return language;
    }
    sys_locale::get_locales()
        .find_map(|locale| best_fit(&locale))
        .unwrap_or(ENGLISH)
}

/// The language a saved setting means: [`MATCH_COMPUTER`] (or anything
/// unknown) is [`system_language`].
pub fn resolve(choice: &str) -> &'static Language {
    if choice == MATCH_COMPUTER {
        system_language()
    } else {
        language(choice).unwrap_or_else(system_language)
    }
}

/// The saved setting for "use the computer's language".
pub const MATCH_COMPUTER: &str = "system";

static CURRENT: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// The language [`on_this_thread`] gave this thread alone, as its place
    /// in [`LANGUAGES`].
    static ON_THIS_THREAD: Cell<Option<usize>> = const { Cell::new(None) };
}

/// Shows the whole interface in `language` from the next frame on. Inside
/// [`on_this_thread`], only this thread's language changes.
pub fn set_language(language: &'static Language) {
    let index = LANGUAGES
        .iter()
        .position(|candidate| std::ptr::eq(candidate, language))
        .unwrap_or(0);
    if ON_THIS_THREAD.get().is_some() {
        ON_THIS_THREAD.set(Some(index));
    } else {
        CURRENT.store(index, Ordering::Relaxed);
    }
}

/// Runs `f` with a language of this thread's own, starting from the
/// current one: [`set_language`] inside `f` changes only this thread's, and
/// the rest of the program keeps its language. So a test can draw the
/// editor in every language while other tests in the same process draw it
/// in English at the same time.
pub fn on_this_thread<R>(f: impl FnOnce() -> R) -> R {
    let before = ON_THIS_THREAD.replace(Some(current_index()));
    let result = f();
    ON_THIS_THREAD.set(before);
    result
}

/// The language the interface is shown in.
pub fn current() -> &'static Language {
    &LANGUAGES[current_index()]
}

/// Where [`current`] is in [`LANGUAGES`]: a number that changes when the
/// language does, for caches of translated text.
pub fn current_index() -> usize {
    ON_THIS_THREAD
        .get()
        .unwrap_or_else(|| CURRENT.load(Ordering::Relaxed))
}

type Catalog = HashMap<&'static str, &'static str>;

/// The catalog of the language at `index` in [`LANGUAGES`], read the first
/// time it's needed. Its strings live as long as the program: a catalog is
/// read once, so nothing builds up.
fn catalog(index: usize) -> &'static Catalog {
    static CATALOGS: [OnceLock<Catalog>; 12] = [const { OnceLock::new() }; 12];
    CATALOGS[index].get_or_init(|| parse(entries(&LANGUAGES[index])))
}

/// The translation changes not folded into the catalogs yet: each file of
/// `assets/locales/changes/`, `{code: {english: text}}`, in name order
/// (`build.rs`). A pull request adds one rather than editing the catalogs,
/// so two never change the same lines (`docs/editor/translations.md`).
static CHANGES: &[&str] = include!(concat!(env!("OUT_DIR"), "/changes.rs"));

/// `language`'s catalog with the changes laid over it (a change may also
/// correct a translation): English text to the translation.
pub(crate) fn entries(language: &Language) -> HashMap<String, String> {
    if language.catalog.is_empty() {
        return HashMap::new();
    }
    let mut entries: HashMap<String, String> =
        serde_json::from_str(language.catalog).unwrap_or_default();
    for change in CHANGES {
        let mut by_language: HashMap<String, HashMap<String, String>> =
            serde_json::from_str(change).unwrap_or_default();
        if let Some(texts) = by_language.remove(language.code) {
            entries.extend(texts);
        }
    }
    entries
}

fn parse(entries: HashMap<String, String>) -> Catalog {
    entries
        .into_iter()
        .filter(|(_, translation)| !translation.is_empty())
        .map(|(english, translation)| {
            (
                &*Box::leak(english.into_boxed_str()),
                &*Box::leak(translation.into_boxed_str()),
            )
        })
        .collect()
}

/// `english` in the interface's language, or `english` itself when the
/// catalog has no translation for it (and in English).
///
/// The lifetime ties the answer to the text given, so `tr("Save")` is a
/// `&'static str` like the literal; translations live for the whole program.
pub fn tr(english: &str) -> &str {
    tr_in(current(), english)
}

/// [`tr`] for a word that means different things in different places, such
/// as "Light" for a theme and for a lamp: the catalog keeps it under
/// `[context] english`, and without a translation it's `english`.
pub fn tr_ctx<'a>(context: &str, english: &'a str) -> &'a str {
    let index = current_index();
    if index == 0 {
        return english;
    }
    let key = format!("[{context}] {english}");
    catalog(index).get(key.as_str()).copied().unwrap_or(english)
}

/// [`tr`] in a given language rather than the interface's.
pub fn tr_in<'a>(language: &'static Language, english: &'a str) -> &'a str {
    let index = LANGUAGES
        .iter()
        .position(|candidate| std::ptr::eq(candidate, language))
        .unwrap_or(0);
    if index == 0 {
        return english;
    }
    catalog(index).get(english).copied().unwrap_or(english)
}

/// [`tr`] for text with `{name}` placeholders, filled from `args`:
/// `tr_args("Delete {count} items", &[("count", &3)])`. Translations keep
/// the placeholders and may put them in another order.
pub fn tr_args(english: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    fill(tr(english), args)
}

/// Puts `args` into `template`'s `{name}` placeholders. A placeholder with
/// no value stays as it is.
pub fn fill(template: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close) => {
                let name = &after[..close];
                match args.iter().find(|(key, _)| *key == name) {
                    Some((_, value)) => out.push_str(&value.to_string()),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = &after[close + 1..];
            }
            None => {
                out.push_str(&rest[open..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// Marks `english` for translation where it's kept (a constant, a table
/// of labels) without translating it: the code that draws it calls
/// [`tr`]. The strings check finds these too.
pub const fn tr_key(english: &str) -> &str {
    english
}

/// The `{name}` placeholders in `text`, in order.
pub fn placeholders(text: &str) -> Vec<&str> {
    let mut names = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else { break };
        names.push(&after[..close]);
        rest = &after[close + 1..];
    }
    names
}

#[cfg(test)]
mod tests;
