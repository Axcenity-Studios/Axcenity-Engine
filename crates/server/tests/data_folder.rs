//! `--data` holds a server's certificate, saves and replays, and only one
//! server at a time may use a save folder (EA07-3).

mod common;

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use common::{example, scratch, server_with};

/// Every file under `folder`, as paths relative to it.
fn files(folder: &std::path::Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![folder.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.map_while(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let relative = path.strip_prefix(folder).unwrap();
                found.push(relative.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found.sort();
    found
}

#[test]
fn a_second_server_on_the_same_data_folder_refuses_and_another_folder_works() {
    let folder = scratch("data-folder");
    let game = example("part");
    let shared = folder.join("a");
    let other = folder.join("b");
    // The real data folder must stay out of it: any save outside `--data`
    // would land here instead.
    let elsewhere = folder.join("elsewhere");
    let envs = [("AXCENITY_SAVE_DIR", elsewhere.as_path())];
    let shared_arg = shared.to_str().unwrap();
    let first = server_with(&game, 0, &["--data", shared_arg], &envs);

    let started = Instant::now();
    let second = Command::new(env!("CARGO_BIN_EXE_axcenity-server"))
        .args([
            game.as_str(),
            "--port",
            "0",
            "--no-port-map",
            "--data",
            shared_arg,
        ])
        .env("AXCENITY_SAVE_DIR", &elsewhere)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .expect("the second server runs");
    assert!(started.elapsed() < Duration::from_secs(60));
    let said = String::from_utf8_lossy(&second.stderr);
    assert!(!second.status.success(), "{said}");
    assert!(said.contains("already keeps this game's saves"), "{said}");
    // Windows won't let another process read a locked file: no note there.
    if cfg!(unix) {
        assert!(
            said.contains(&format!("process {}", first.process.0.id())),
            "{said}"
        );
    }
    assert!(said.contains("--data <folder>"), "{said}");

    let third = server_with(&game, 0, &["--data", other.to_str().unwrap()], &envs);
    let lock = "saves/Hello Part/server.lock";
    assert!(
        files(&shared).contains(&lock.to_owned()),
        "{:?}",
        files(&shared)
    );
    assert!(
        files(&other).contains(&lock.to_owned()),
        "{:?}",
        files(&other)
    );
    // Each kept its certificate beside its saves, and nothing went to the
    // default folder.
    assert!(files(&shared).len() > 1, "{:?}", files(&shared));
    assert!(files(&other).len() > 1, "{:?}", files(&other));
    assert_eq!(files(&elsewhere), Vec::<String>::new());
    drop(first);

    // A clean stop takes its lock file away, and keeps the rest (readiness
    // P5: a stopped server left `server.lock` behind).
    let mut third = third;
    let mut input = third.process.0.stdin.take().unwrap();
    writeln!(input, "quit").unwrap();
    let started = Instant::now();
    while third.process.0.try_wait().unwrap().is_none() {
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "the server stops"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        !files(&other).contains(&lock.to_owned()),
        "{:?}",
        files(&other)
    );
    assert!(!files(&other).is_empty(), "the certificate and saves stay");
    let _ = std::fs::remove_dir_all(&folder);
}
