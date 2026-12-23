//! Pins this crate's persisted formats to `releases/formats.toml`, which the
//! release tools copy into each release record: changing a format's number
//! without changing the file fails a test, and `axcenity-release check` then
//! asks for a `breaking` change (engineering audit EA01-9).

/// `name`'s number in the repository's `releases/formats.toml`.
pub(crate) fn released(name: &str) -> u32 {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../releases/formats.toml");
    let text = axcenity_platform::fs::read_to_string(&path).unwrap();
    text.lines()
        .find_map(|line| {
            let (key, value) = line.split_once('=')?;
            (key.trim() == name).then(|| value.trim().parse().unwrap())
        })
        .unwrap_or_else(|| panic!("releases/formats.toml has no `{name}`"))
}
