//! Crash reports a test game sends, after its player agrees (a testing
//! feature: axcenity.com gives keys only to test games its admins set up).
//!
//! A game whose `axcenity.json` has `crash_reports` (`url` and `key`) is
//! [`arm`]ed as it starts. If it then panics, [`on_panic`] writes the panic
//! and [`axcenity_release::crash::details`], scrubbed of user names, emails
//! and addresses ([`axcenity_release::crash::scrub`]), to
//! `pending-crash.json` beside the game's logs; nothing is sent while the
//! game is going down. The next start ([`offer_pending`]) takes that file
//! away first (so a crash while asking can't ask forever), asks the player
//! with a dialog that shows the panic, and only on "Send report" posts it
//! (`Authorization: CrashKey <key>`, JSON) on a thread of its own, so the
//! game never waits on it.
//!
//! A game without `crash_reports` never writes, asks or sends. Android and
//! iOS have no dialog here yet, so they never send either.

use axcenity_platform::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use axcenity_project::CrashReports;
use axcenity_release::crash::{PANIC_LIMIT, REPORT_LIMIT, scrub};
use serde_json::{Value, json};

/// The file a crash leaves for the next start.
pub const PENDING: &str = "pending-crash.json";

/// What a crash needs to leave a report: where, and which game.
struct Armed {
    folder: PathBuf,
    game: String,
    game_version: String,
}

static ARMED: OnceLock<Armed> = OnceLock::new();

/// Whether `url` may be sent to: HTTPS, or plain HTTP to this computer.
pub fn allowed(url: &str) -> bool {
    url.starts_with("https://")
        || url.starts_with("http://127.0.0.1")
        || url.starts_with("http://localhost")
        || url.starts_with("http://[::1]")
}

/// Whether the manifest's `crash_reports` can be used: an allowed address
/// and a key.
pub fn usable(setup: Option<&CrashReports>) -> Option<&CrashReports> {
    setup.filter(|setup| allowed(&setup.url) && !setup.key.trim().is_empty())
}

/// From now on, a panic leaves a report in `folder` (the game's logs).
pub fn arm(folder: &Path, game: &str, game_version: &str) {
    let _ = ARMED.set(Armed {
        folder: folder.to_owned(),
        game: game.to_owned(),
        game_version: game_version.to_owned(),
    });
}

/// The report for `panic` (`message (at file:line)`), scrubbed.
pub fn report(panic: &str, details: &str, game: &str, game_version: &str) -> Value {
    let build = axcenity_release::BuildInfo::current();
    json!({
        "panic": scrub(panic, PANIC_LIMIT),
        "report": scrub(details, REPORT_LIMIT),
        "game": scrub(game, 60),
        "game_version": scrub(game_version, 60),
        "engine_version": build.version.to_string(),
        "commit": build.commit,
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
    })
}

/// Called by the panic hook: leaves the report for the next start when the
/// game is armed. Never sends.
pub fn on_panic(panic: &str, details: &str) {
    let Some(armed) = ARMED.get() else {
        return;
    };
    let report = report(panic, details, &armed.game, &armed.game_version);
    let _ = fs::create_dir_all(&armed.folder);
    let _ = fs::write(armed.folder.join(PENDING), report.to_string());
}

/// Takes the report a crash left in `folder`, if any: the file is gone
/// afterwards, whatever happens next.
pub fn take_pending(folder: &Path) -> Option<Value> {
    let path = folder.join(PENDING);
    let text = fs::read_to_string(&path).ok();
    let _ = fs::remove_file(&path);
    serde_json::from_str::<Value>(&text?)
        .ok()
        .filter(|report| report.get("panic").and_then(Value::as_str).is_some())
}

/// What the dialog says.
pub fn question(game: &str, report: &Value) -> (String, String) {
    let panic = report.get("panic").and_then(Value::as_str).unwrap_or("");
    (
        format!("{game} closed unexpectedly"),
        format!(
            "{game} crashed the last time it ran:\n\n{panic}\n\n\
             Send a crash report to help fix it? It holds the error, where in the \
             game engine it happened, the game's and engine's versions, and your \
             operating system and processor type. User names in folder paths are \
             taken out. It's sent once and kept for 30 days."
        ),
    )
}

/// At start: if the last run left a report, takes it, asks the player with
/// `ask`, and on yes sends it with `send`. Without `setup` (the game no
/// longer sends) a leftover report is deleted unasked. Returns whether a
/// report was handed to `send`.
pub fn offer_pending(
    folder: &Path,
    game: &str,
    setup: Option<&CrashReports>,
    ask: impl FnOnce(&str, &str) -> bool,
    send: impl FnOnce(CrashReports, Value),
) -> bool {
    let Some(report) = take_pending(folder) else {
        return false;
    };
    let Some(setup) = usable(setup) else {
        return false;
    };
    let (title, text) = question(game, &report);
    if !ask(&title, &text) {
        return false;
    }
    send(setup.clone(), report);
    true
}

/// Asks with a native dialog: "Send report" or "Don't send". On Android
/// and iOS there's none yet, so the answer is no.
pub fn ask_with_dialog(title: &str, text: &str) -> bool {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        let answer = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title(title)
            .set_description(text)
            .set_buttons(rfd::MessageButtons::OkCancelCustom(
                "Send report".to_owned(),
                "Don't send".to_owned(),
            ))
            .show();
        matches!(answer, rfd::MessageDialogResult::Custom(ref label) if label == "Send report")
            || matches!(answer, rfd::MessageDialogResult::Ok)
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let _ = (title, text);
        false
    }
}

/// Posts `report` to `setup.url` once and returns the status, or why it
/// couldn't. Every status is an answer; a refusal is only logged.
pub fn post(setup: &CrashReports, report: &Value) -> Result<u16, String> {
    if !allowed(&setup.url) {
        return Err(format!("{} isn't https", setup.url));
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .user_agent(concat!("Axcenity/", env!("CARGO_PKG_VERSION")))
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into();
    let response = agent
        .post(&setup.url)
        .header("Authorization", format!("CrashKey {}", setup.key.trim()))
        .header("Content-Type", "application/json")
        .send(report.to_string())
        .map_err(|e| e.to_string())?;
    Ok(response.status().as_u16())
}

/// Sends `report` on a thread of its own and logs how it went.
pub fn send_in_background(setup: CrashReports, report: Value) {
    let _ = std::thread::Builder::new()
        .name("crash-report".to_owned())
        .spawn(move || match post(&setup, &report) {
            Ok(201) => log::info!("crash report sent"),
            Ok(status) => log::warn!("the crash report wasn't taken (HTTP {status})"),
            Err(err) => log::warn!("could not send the crash report: {err}"),
        });
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!(
            "axcenity-crash-upload-{name}-{}",
            axcenity_platform::process_id()
        ));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn setup(url: &str) -> CrashReports {
        CrashReports {
            url: url.to_owned(),
            key: "axcr_test".to_owned(),
        }
    }

    #[test]
    fn a_report_is_scrubbed_and_names_the_build() {
        let report = report(
            "boom (at crates/x.rs:3)",
            "at /home/ada/game/src/main.rs:3 for ada@example.com",
            "Lumen Pier",
            "1.0",
        );
        assert_eq!(report["panic"], "boom (at crates/x.rs:3)");
        let details = report["report"].as_str().unwrap();
        assert!(details.contains("/home/<user>/game"), "{details}");
        assert!(!details.contains("ada"), "{details}");
        assert_eq!(report["os"], std::env::consts::OS);
        assert_eq!(report["game"], "Lumen Pier");
        assert!(
            report["engine_version"]
                .as_str()
                .is_some_and(|v| !v.is_empty())
        );
    }

    #[test]
    fn a_pending_report_is_asked_about_once_and_sent_only_on_yes() {
        let folder = folder("offer");
        let leave = |panic: &str| {
            fs::write(
                folder.join(PENDING),
                report(panic, "details", "Game", "1").to_string(),
            )
            .unwrap()
        };
        let https = setup("https://axcenity.com/api/v1/crash-reports/");

        // No: nothing sent, and the file is gone.
        leave("first");
        let mut asked = String::new();
        let sent = offer_pending(
            &folder,
            "Game",
            Some(&https),
            |title, text| {
                asked = format!("{title}\n{text}");
                false
            },
            |_, _| panic!("sent after no"),
        );
        assert!(!sent);
        assert!(asked.starts_with("Game closed unexpectedly\n"), "{asked}");
        assert!(asked.contains("first"), "the panic is shown: {asked}");
        assert!(!folder.join(PENDING).exists());

        // Nothing left: not asked again.
        assert!(!offer_pending(
            &folder,
            "Game",
            Some(&https),
            |_, _| panic!("asked with nothing pending"),
            |_, _| panic!("sent"),
        ));

        // Yes: sent once, with the game's key.
        leave("second");
        let mut got = None;
        assert!(offer_pending(
            &folder,
            "Game",
            Some(&https),
            |_, _| true,
            |to, report| got = Some((to, report)),
        ));
        let (to, report) = got.unwrap();
        assert_eq!(to.key, "axcr_test");
        assert_eq!(report["panic"], "second");

        // A game that no longer sends deletes a leftover report unasked, as
        // does one with an address that isn't https.
        for to in [None, Some(setup("http://example.com/"))] {
            leave("third");
            assert!(!offer_pending(
                &folder,
                "Game",
                to.as_ref(),
                |_, _| panic!("asked"),
                |_, _| panic!("sent"),
            ));
            assert!(!folder.join(PENDING).exists());
        }
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_damaged_pending_file_is_dropped() {
        let folder = folder("damaged");
        fs::write(folder.join(PENDING), "not json").unwrap();
        assert!(take_pending(&folder).is_none());
        assert!(!folder.join(PENDING).exists());
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_report_is_posted_with_the_key_as_json() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut buffer = [0; 4096];
            // Read until the JSON body's end.
            while !request.ends_with(b"}") {
                let n = stream.read(&mut buffer).unwrap();
                if n == 0 {
                    break;
                }
                request.extend_from_slice(&buffer[..n]);
            }
            stream
                .write_all(b"HTTP/1.1 201 Created\r\ncontent-length: 2\r\n\r\n{}")
                .unwrap();
            String::from_utf8(request).unwrap()
        });
        let status = post(
            &setup(&format!("http://127.0.0.1:{port}/api/v1/crash-reports/")),
            &report("boom", "details", "Game", "1"),
        );
        assert_eq!(status, Ok(201));
        let request = server.join().unwrap();
        assert!(
            request.starts_with("POST /api/v1/crash-reports/ "),
            "{request}"
        );
        let lower = request.to_lowercase();
        assert!(
            lower.contains("authorization: crashkey axcr_test"),
            "{request}"
        );
        assert!(
            lower.contains("content-type: application/json"),
            "{request}"
        );
        assert!(request.contains(r#""panic":"boom""#), "{request}");
    }

    #[test]
    fn only_https_or_this_computer() {
        assert!(allowed("https://axcenity.com/api/v1/crash-reports/"));
        assert!(allowed("http://127.0.0.1:8000/api/v1/crash-reports/"));
        assert!(!allowed("http://axcenity.com/api/v1/crash-reports/"));
        assert!(usable(Some(&setup("https://x/"))).is_some());
        let mut keyless = setup("https://x/");
        keyless.key = " ".to_owned();
        assert!(usable(Some(&keyless)).is_none());
    }
}
