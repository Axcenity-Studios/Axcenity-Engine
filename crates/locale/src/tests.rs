use super::*;

#[test]
fn every_catalog_reads_and_has_the_same_strings_as_the_others() {
    let mut keys_of_first: Option<(&str, Vec<String>)> = None;
    for language in LANGUAGES.iter().skip(1) {
        let _: HashMap<String, String> = serde_json::from_str(language.catalog)
            .unwrap_or_else(|error| panic!("{}.json doesn't read: {error}", language.code));
        let entries = entries(language);
        let mut keys: Vec<String> = entries.keys().cloned().collect();
        keys.sort();
        match &keys_of_first {
            None => keys_of_first = Some((language.code, keys)),
            Some((first, first_keys)) => {
                let missing: Vec<_> = first_keys.iter().filter(|k| !keys.contains(k)).collect();
                let extra: Vec<_> = keys.iter().filter(|k| !first_keys.contains(k)).collect();
                assert!(
                    missing.is_empty() && extra.is_empty(),
                    "{}.json differs from {first}.json: missing {missing:?}, extra {extra:?} \
                     (run `python scripts/i18n/strings.py check`)",
                    language.code
                );
            }
        }
    }
}

#[test]
fn translations_are_filled_in_and_keep_their_placeholders() {
    for language in LANGUAGES.iter().skip(1) {
        for (key, translation) in &entries(language) {
            // A key with a context, `[theme] Light`, is checked as its text.
            let english = match key.strip_prefix('[').and_then(|rest| rest.split_once("] ")) {
                Some((_, text)) => text,
                None => key.as_str(),
            };
            assert!(
                !translation.trim().is_empty(),
                "{}: {english:?} has no translation",
                language.code
            );
            let mut want = placeholders(english);
            let mut have = placeholders(translation);
            want.sort();
            have.sort();
            assert_eq!(
                want, have,
                "{}: {english:?} -> {translation:?} changes its placeholders",
                language.code
            );
            // An ellipsis on a menu item says it asks for more: keep it.
            assert_eq!(
                english.ends_with('…'),
                translation.ends_with('…'),
                "{}: {english:?} -> {translation:?} adds or drops the closing …",
                language.code
            );
        }
    }
}

#[test]
fn english_is_the_text_itself_and_unknown_text_comes_back_unchanged() {
    assert_eq!(tr_in(ENGLISH, "Save"), "Save");
    let german = language("de").unwrap();
    assert_eq!(
        tr_in(german, "Some text no catalog has"),
        "Some text no catalog has"
    );
}

#[test]
fn a_translated_string_is_found_in_its_catalog() {
    let german = language("de").unwrap();
    if let Some((english, translation)) = entries(german).iter().next() {
        assert_eq!(tr_in(german, english), translation);
    }
}

#[test]
fn locales_fit_the_closest_language() {
    let code = |locale: &str| best_fit(locale).map(|language| language.code);
    assert_eq!(code("de-DE"), Some("de"));
    assert_eq!(code("de_AT.UTF-8"), Some("de"));
    assert_eq!(code("fr_CA"), Some("fr"));
    assert_eq!(code("pt-PT"), Some("pt-BR"));
    assert_eq!(code("pt_BR"), Some("pt-BR"));
    assert_eq!(code("zh-CN"), Some("zh-Hans"));
    assert_eq!(code("zh-Hans-SG"), Some("zh-Hans"));
    assert_eq!(code("zh-TW"), None);
    assert_eq!(code("zh-Hant-HK"), None);
    assert_eq!(code("ja-JP"), Some("ja"));
    assert_eq!(code("ko_KR.UTF-8"), Some("ko"));
    assert_eq!(code("en-GB"), Some("en"));
    assert_eq!(code("C"), None);
    assert_eq!(code("POSIX"), None);
    assert_eq!(code("nb-NO"), None);
    assert_eq!(code("sr@latin"), None);
}

#[test]
fn a_saved_choice_names_its_language_or_the_computers() {
    assert_eq!(resolve("ja").code, "ja");
    assert!(std::ptr::eq(resolve(MATCH_COMPUTER), system_language()));
    assert!(std::ptr::eq(resolve("xx"), system_language()));
}

#[test]
fn placeholders_are_filled_by_name_in_any_order() {
    let args: &[(&str, &dyn std::fmt::Display)] = &[("count", &3), ("name", &"Door")];
    assert_eq!(
        fill("Delete {count} copies of {name}", args),
        "Delete 3 copies of Door"
    );
    assert_eq!(fill("{name}: {count}", args), "Door: 3");
    assert_eq!(fill("{missing} stays", args), "{missing} stays");
    assert_eq!(fill("an open { brace", args), "an open { brace");
    assert_eq!(placeholders("{a} and {b}"), vec!["a", "b"]);
}

#[test]
fn the_language_list_names_each_language_in_itself_and_in_english() {
    assert_eq!(ENGLISH.label(), "English");
    assert_eq!(language("de").unwrap().label(), "Deutsch (German)");
    let mut codes: Vec<_> = LANGUAGES.iter().map(|language| language.code).collect();
    codes.sort();
    codes.dedup();
    assert_eq!(codes.len(), LANGUAGES.len(), "two languages share a code");
}

#[test]
fn every_translation_change_reads_and_covers_every_language() {
    for change in CHANGES {
        let by_language: HashMap<String, HashMap<String, String>> = serde_json::from_str(change)
            .unwrap_or_else(|error| {
                panic!("a file in assets/locales/changes/ doesn't read: {error}")
            });
        let mut first: Option<Vec<&String>> = None;
        for language in LANGUAGES.iter().skip(1) {
            let texts = by_language.get(language.code).unwrap_or_else(|| {
                panic!(
                    "a translation change has no {:?} (keys: {:?}; run `python scripts/i18n/strings.py check`)",
                    language.code,
                    by_language.values().next().map(|texts| texts.keys().collect::<Vec<_>>())
                )
            });
            let mut keys: Vec<&String> = texts.keys().collect();
            keys.sort();
            match &first {
                None => first = Some(keys),
                Some(first) => assert_eq!(
                    &keys, first,
                    "a translation change's {} strings aren't the other languages'",
                    language.code
                ),
            }
        }
    }
}

/// A language set inside `on_this_thread` is that thread's alone: another
/// thread keeps the program's, and the thread goes back to it after.
#[test]
fn a_language_on_one_thread_leaves_the_others_alone() {
    let program = current_index();
    let german = language("de").unwrap();
    on_this_thread(|| {
        set_language(german);
        assert!(std::ptr::eq(current(), german));
        let elsewhere = std::thread::spawn(current_index).join().unwrap();
        assert_eq!(
            elsewhere, program,
            "another thread keeps the program's language"
        );
    });
    assert_eq!(current_index(), program);
}
