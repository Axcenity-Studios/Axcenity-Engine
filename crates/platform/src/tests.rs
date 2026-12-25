use super::*;

/// An environment holding only `vars`.
fn vars(vars: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<OsString> {
    move |name| {
        vars.iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| OsString::from(value))
    }
}

fn path(text: &str) -> Option<PathBuf> {
    Some(PathBuf::from(text))
}

#[test]
fn desktop_data_folders_are_the_ones_the_engine_always_used() {
    let windows = vars(&[("APPDATA", "C:/Users/a/AppData/Roaming"), ("HOME", "/h")]);
    assert_eq!(
        data_with(Os::Windows, None, &windows),
        path("C:/Users/a/AppData/Roaming/Axcenity")
    );
    let mac = vars(&[("HOME", "/Users/a")]);
    assert_eq!(
        data_with(Os::Mac, None, &mac),
        path("/Users/a/Library/Application Support/Axcenity")
    );
    let linux = vars(&[("HOME", "/home/a")]);
    assert_eq!(
        data_with(Os::Other, None, &linux),
        path("/home/a/.local/share/axcenity")
    );
    let xdg = vars(&[("XDG_DATA_HOME", "/d"), ("HOME", "/home/a")]);
    assert_eq!(data_with(Os::Other, None, &xdg), path("/d/axcenity"));
    // Empty counts as unset; nothing set means no folder.
    let empty = vars(&[("XDG_DATA_HOME", ""), ("HOME", "/home/a")]);
    assert_eq!(
        data_with(Os::Other, None, &empty),
        path("/home/a/.local/share/axcenity")
    );
    for os in [Os::Windows, Os::Mac, Os::Other] {
        assert_eq!(data_with(os, None, &vars(&[])), None);
    }
}

#[test]
fn desktop_cache_folders_are_the_ones_the_engine_always_used() {
    let windows = vars(&[("LOCALAPPDATA", "C:/Users/a/AppData/Local")]);
    assert_eq!(
        cache_with(Os::Windows, None, &windows),
        path("C:/Users/a/AppData/Local/Axcenity/Cache")
    );
    let mac = vars(&[("HOME", "/Users/a")]);
    assert_eq!(
        cache_with(Os::Mac, None, &mac),
        path("/Users/a/Library/Caches/Axcenity")
    );
    let linux = vars(&[("HOME", "/home/a")]);
    assert_eq!(
        cache_with(Os::Other, None, &linux),
        path("/home/a/.cache/axcenity")
    );
    // XDG_CACHE_HOME must be absolute, and "/c" is absolute only on Unix
    // (on Windows a path needs its drive).
    if cfg!(unix) {
        let xdg = vars(&[("XDG_CACHE_HOME", "/c"), ("HOME", "/home/a")]);
        assert_eq!(cache_with(Os::Other, None, &xdg), path("/c/axcenity"));
    }
    // A relative XDG_CACHE_HOME is ignored, as the XDG spec says.
    let relative = vars(&[("XDG_CACHE_HOME", "c"), ("HOME", "/home/a")]);
    assert_eq!(
        cache_with(Os::Other, None, &relative),
        path("/home/a/.cache/axcenity")
    );
    for os in [Os::Windows, Os::Mac, Os::Other] {
        assert_eq!(cache_with(os, None, &vars(&[])), None);
    }
}

#[test]
fn folders_the_host_sets_win_over_the_environment() {
    let host = HostFolders {
        data: path("/data/user/0/game/files"),
        cache: path("/data/user/0/game/cache"),
        temp: path("/data/user/0/game/cache/tmp"),
    };
    let desktop = vars(&[("APPDATA", "/a"), ("LOCALAPPDATA", "/l"), ("HOME", "/h")]);
    for os in [Os::Windows, Os::Mac, Os::Other] {
        assert_eq!(data_with(os, Some(&host), &desktop), host.data);
        assert_eq!(cache_with(os, Some(&host), &desktop), host.cache);
        // Android sets no HOME: the host's folders are all there is.
        assert_eq!(data_with(os, Some(&host), &vars(&[])), host.data);
    }
    assert_eq!(Some(temp_with(Some(&host))), host.temp);
}

#[test]
fn a_folder_the_host_leaves_out_keeps_the_os_answer() {
    let host = HostFolders {
        data: path("/app/data"),
        ..HostFolders::default()
    };
    let linux = vars(&[("HOME", "/home/a")]);
    assert_eq!(
        cache_with(Os::Other, Some(&host), &linux),
        path("/home/a/.cache/axcenity")
    );
    assert_eq!(temp_with(Some(&host)), std::env::temp_dir());
    assert_eq!(temp_with(None), std::env::temp_dir());
}

#[test]
fn subfolder_names_follow_each_os() {
    assert_eq!(folder_name_on(Os::Windows, "Saves"), "Saves");
    assert_eq!(folder_name_on(Os::Mac, "Pipelines"), "Pipelines");
    assert_eq!(folder_name_on(Os::Other, "Saves"), "saves");
}
