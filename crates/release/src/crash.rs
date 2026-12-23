//! Crash reports (engineering audit EA08-7): when a program panics, a file
//! that says which build it was, on what, which thread, the panic and where
//! in the engine it was, with a backtrace.
//!
//! The editor and the dedicated server call [`install`] at start with their
//! crash folder (`Crashes`, or `crashes` on Linux, in the engine's data
//! folder): each panic writes `crash-<seconds>-<pid>.log`
//! there, the newest [`KEPT`] are kept, and the program's log says where.
//! The player keeps its own `latest.log` (Phase 71) and writes [`details`]
//! into it.
//!
//! A panic the editor survives (Play, asset loaders and the MCP server catch
//! theirs) is written too: the backtrace is what a bug report needs. Release
//! builds keep line tables (`docs/development.md`), so the backtrace names
//! files and lines; a `dist` build has function names only.

use axcenity_platform::fs;
use axcenity_platform::fs::PathExt as _;
use std::backtrace::Backtrace;
use std::io;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::BuildInfo;

/// How many crash reports a folder keeps; older ones are deleted as a new
/// one is written.
pub const KEPT: usize = 10;

/// The panic's message and where it happened: `message (at file:line)`.
pub fn panic_text(info: &PanicHookInfo<'_>) -> String {
    let payload = info.payload();
    let message = payload
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "an unknown error".to_owned());
    match info.location() {
        Some(at) => format!("{message} (at {}:{})", at.file(), at.line()),
        None => message,
    }
}

/// What a report says after the panic: the build, the OS, the thread and
/// the backtrace (captured even when `RUST_BACKTRACE` is off).
pub fn details() -> String {
    let thread = std::thread::current();
    let thread = thread.name().unwrap_or("unnamed");
    format!(
        "build:\n{}\nos: {} {}\nthread: {thread}\nbacktrace:\n{}",
        BuildInfo::current(),
        std::env::consts::OS,
        std::env::consts::ARCH,
        Backtrace::force_capture()
    )
}

/// The whole report for `app`'s panic `panic` (from [`panic_text`]).
pub fn report(app: &str, panic: &str) -> String {
    format!("{app} panicked: {panic}\n{}\n", details())
}

/// The most a report sent off the computer holds (`scrub`'s `limit` for the
/// report; the panic line gets [`PANIC_LIMIT`]).
pub const REPORT_LIMIT: usize = 32_000;
pub const PANIC_LIMIT: usize = 500;

/// `text` ready to leave this computer: the user name in a home folder
/// (`/home/ada/`, `/Users/ada/`, `C:\Users\Ada Lovelace\`) becomes
/// `<user>`, email addresses `<email>` and IP addresses `<ip>`, and it's cut
/// to `limit` characters. axcenity.com scrubs the same way again
/// (`crashes/scrub.py` in the Hub).
pub fn scrub(text: &str, limit: usize) -> String {
    use regex::Regex;
    use std::sync::LazyLock;

    const ROOT: &str =
        r"(?P<root>(?:[A-Za-z]:)?[\\/]+(?:home|Users|users|Documents and Settings)[\\/]+)";
    // A Windows user name may have spaces: up to the next separator when
    // there is one; anywhere else, up to a space.
    static HOMES: LazyLock<[Regex; 2]> = LazyLock::new(|| {
        [
            Regex::new(&format!(r#"{ROOT}[^\\/:*?"<>|\r\n]+(?P<after>[\\/])"#)).unwrap(),
            Regex::new(&format!(r#"{ROOT}[^\\/\s:"'<>|]+"#)).unwrap(),
        ]
    });
    static OTHERS: LazyLock<[(Regex, &str); 3]> = LazyLock::new(|| {
        [
            (
                Regex::new(r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+").unwrap(),
                "<email>",
            ),
            (Regex::new(r"\b(?:\d{1,3}\.){3}\d{1,3}\b").unwrap(), "<ip>"),
            (
                Regex::new(r"\b(?:[0-9A-Fa-f]{1,4}:){7}[0-9A-Fa-f]{1,4}\b").unwrap(),
                "<ip>",
            ),
        ]
    });
    let text: String = text
        .chars()
        .filter(|c| !c.is_control() || *c == '\n' || *c == '\t')
        .collect();
    let text = HOMES[0].replace_all(&text, "${root}<user>${after}");
    let mut text = HOMES[1].replace_all(&text, "${root}<user>").into_owned();
    for (pattern, with) in OTHERS.iter() {
        text = pattern.replace_all(&text, *with).into_owned();
    }
    if text.chars().count() > limit {
        text = text.chars().take(limit.saturating_sub(1)).collect();
        text.push('…');
    }
    text
}

/// Writes `text` as a new report in `folder` (made if missing), deleting
/// all but the newest [`KEPT`]. Returns the report's path.
pub fn write_report(folder: &Path, text: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(folder)?;
    let seconds = axcenity_platform::system_now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    // Zero-padded, so names sort oldest first.
    let mut path = folder.join(format!(
        "crash-{seconds:012}-{}.log",
        axcenity_platform::process_id()
    ));
    let mut n = 1;
    while path.fs_exists() {
        n += 1;
        path = folder.join(format!(
            "crash-{seconds:012}-{}-{n}.log",
            axcenity_platform::process_id()
        ));
    }
    fs::write(&path, text)?;
    prune(folder);
    Ok(path)
}

/// Deletes the oldest reports past [`KEPT`].
fn prune(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    let mut reports: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("crash-") && name.ends_with(".log"))
        })
        .collect();
    reports.sort();
    let extra = reports.len().saturating_sub(KEPT);
    for old in &reports[..extra] {
        let _ = fs::remove_file(old);
    }
}

/// Writes a report to `folder` for each panic, after the standard hook has
/// printed it, and logs where it went. With no folder, the report goes to
/// standard error instead.
pub fn install(app: &'static str, folder: Option<PathBuf>) {
    let standard = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        standard(info);
        let text = report(app, &panic_text(info));
        match folder.as_deref().map(|folder| write_report(folder, &text)) {
            Some(Ok(path)) => eprintln!("{app}: crash report written to {}", path.display()),
            Some(Err(err)) => eprintln!("{app}: could not write a crash report ({err}):\n{text}"),
            None => eprintln!("{text}"),
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_names_the_build_the_os_the_thread_and_has_a_backtrace() {
        let text = report("axcenity-editor", "forced (at src/x.rs:3)");
        assert!(
            text.starts_with("axcenity-editor panicked: forced (at src/x.rs:3)\nbuild:\n"),
            "{text}"
        );
        assert!(text.contains("commit: "), "{text}");
        assert!(
            text.contains(&format!("os: {} ", std::env::consts::OS)),
            "{text}"
        );
        assert!(text.contains("thread: "), "{text}");
        // A forced capture, whatever RUST_BACKTRACE says: frames, not
        // "disabled backtrace".
        let backtrace = text.split("backtrace:\n").nth(1).unwrap();
        assert!(!backtrace.contains("disabled"), "{backtrace}");
        assert!(backtrace.lines().count() > 2, "{backtrace}");
    }

    #[test]
    fn scrubbing_takes_out_user_names_emails_and_addresses() {
        let text = "at C:\\Users\\Paul Janota\\.cargo\\x.rs:4\n\
                    main at /home/ada/game/src/main.rs:3\n\
                    open /Users/ada for ada@example.com from 192.168.1.20\u{1b}[0m";
        let clean = scrub(text, 1000);
        for personal in [
            "Paul Janota",
            "/home/ada",
            "/Users/ada",
            "ada@example.com",
            "192.168.1.20",
        ] {
            assert!(!clean.contains(personal), "{personal}: {clean}");
        }
        assert!(clean.contains("C:\\Users\\<user>\\.cargo"), "{clean}");
        assert!(clean.contains("/home/<user>/game"), "{clean}");
        assert!(
            clean.contains("/Users/<user> for <email> from <ip>"),
            "{clean}"
        );
        assert!(!clean.contains('\u{1b}'), "{clean}");
        let cut = scrub(&"x".repeat(50), 10);
        assert_eq!(cut.chars().count(), 10);
        assert!(cut.ends_with('…'));
    }

    #[test]
    fn a_folder_keeps_the_newest_reports() {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-crash-reports-{}-{:?}",
            axcenity_platform::process_id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        // Older reports from earlier runs, and a file that isn't one.
        for n in 0..KEPT {
            fs::write(folder.join(format!("crash-{n:012}-1.log")), "old").unwrap();
        }
        fs::write(folder.join("notes.txt"), "mine").unwrap();
        let path = write_report(&folder, "new").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        let mut names: Vec<String> = fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names.len(), KEPT + 1, "{names:?}");
        assert!(
            !names.contains(&format!("crash-{:012}-1.log", 0)),
            "{names:?}"
        );
        assert!(names.contains(&"notes.txt".to_owned()));
        // Two in the same second don't overwrite each other.
        let again = write_report(&folder, "newer").unwrap();
        assert_ne!(again, path);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_hook_writes_a_report_for_a_panic() {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-crash-hook-{}-{:?}",
            axcenity_platform::process_id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&folder);
        let before = std::panic::take_hook();
        install("axcenity-test", Some(folder.clone()));
        let crashed = std::panic::catch_unwind(|| panic!("forced for the test"));
        std::panic::set_hook(before);
        assert!(crashed.is_err());
        let reports: Vec<PathBuf> = fs::read_dir(&folder)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(reports.len(), 1, "{reports:?}");
        let text = fs::read_to_string(&reports[0]).unwrap();
        assert!(
            text.starts_with("axcenity-test panicked: forced for the test (at "),
            "{text}"
        );
        assert!(text.contains("backtrace:\n"), "{text}");
        let _ = fs::remove_dir_all(&folder);
    }
}
