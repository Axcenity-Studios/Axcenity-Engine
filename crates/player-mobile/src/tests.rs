use std::path::{Path, PathBuf};

use super::*;

#[test]
fn an_android_app_keeps_data_in_its_files_folder_and_caches_beside_it() {
    let folders = android_folders(Path::new("/data/user/0/com.example.game/files"));
    assert_eq!(
        folders.data,
        Some(PathBuf::from("/data/user/0/com.example.game/files"))
    );
    assert_eq!(
        folders.cache,
        Some(PathBuf::from("/data/user/0/com.example.game/cache"))
    );
    assert_eq!(
        folders.temp,
        Some(PathBuf::from("/data/user/0/com.example.game/cache/tmp"))
    );
    assert_eq!(folders_to_make(&folders).len(), 3);
}

#[test]
fn a_files_folder_with_no_parent_keeps_its_cache_inside_it() {
    let folders = android_folders(Path::new("/"));
    assert_eq!(folders.cache, Some(PathBuf::from("/cache")));
}

#[test]
fn arguments_split_on_spaces() {
    assert_eq!(
        split_arguments("  --dev   --quality low "),
        ["--dev", "--quality", "low"]
    );
    assert!(split_arguments("").is_empty());
    assert!(split_arguments("   ").is_empty());
}

#[test]
fn quotes_keep_spaces_inside_one_argument() {
    assert_eq!(
        split_arguments(r#"--bench "my run" --name 'a b'"#),
        ["--bench", "my run", "--name", "a b"]
    );
    // An empty quoted argument is still an argument.
    assert_eq!(split_arguments(r#"--name """#), ["--name", ""]);
    // A quote inside a word joins it.
    assert_eq!(split_arguments(r#"--size=1280"x"720"#), ["--size=1280x720"]);
}

#[test]
fn a_backslash_keeps_the_next_character() {
    assert_eq!(split_arguments(r"a\ b c"), ["a b", "c"]);
    assert_eq!(split_arguments(r#""say \"hi\"""#), [r#"say "hi""#]);
}

#[test]
fn an_ios_app_keeps_data_and_caches_in_its_library() {
    let folders = ios_folders(
        Path::new("/var/mobile/Containers/Data/Application/ABC"),
        Path::new("/var/mobile/Containers/Data/Application/ABC/tmp"),
    );
    let home = PathBuf::from("/var/mobile/Containers/Data/Application/ABC");
    assert_eq!(
        folders.data,
        Some(home.join("Library/Application Support/Axcenity"))
    );
    assert_eq!(folders.cache, Some(home.join("Library/Caches/Axcenity")));
    assert_eq!(folders.temp, Some(home.join("tmp")));
}

#[test]
fn a_debug_environment_line_gives_name_and_value_pairs() {
    assert_eq!(
        environment_settings(r#"RUST_LOG=info,wgpu_core=info AXCENITY_X="a b" stray =lost EMPTY="#),
        [
            ("RUST_LOG".to_owned(), "info,wgpu_core=info".to_owned()),
            ("AXCENITY_X".to_owned(), "a b".to_owned()),
            ("EMPTY".to_owned(), String::new()),
        ]
    );
    assert!(environment_settings("").is_empty());
}
