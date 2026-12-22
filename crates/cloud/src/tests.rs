use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axcenity_repo::Secret;
use axcenity_repo::credentials::MemoryCredentials;

use crate::account::{Account, Accounts, host_of};
use crate::client::{Client, CloudError};
use crate::scan;
use crate::signin::{self, Poll};
use crate::state;
use crate::sync::{self, Stage, conflict_name};
use crate::testing::{BASE, FakeHub, TOKEN};

/// A fresh, empty folder under the system's temporary folder.
fn folder(name: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "axcenity-cloud-{}-{}-{name}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn put(dir: &Path, path: &str, bytes: &[u8]) {
    let file = dir.join(path);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, bytes).unwrap();
}

fn read(dir: &Path, path: &str) -> Option<Vec<u8>> {
    std::fs::read(dir.join(path)).ok()
}

fn client(hub: &FakeHub) -> Client {
    Client::new(BASE, Arc::new(hub.clone())).with_token(Secret::new(TOKEN))
}

fn quiet() -> impl FnMut(sync::Progress) {
    |_| {}
}

fn project_with(hub: &FakeHub, files: &[(&str, &[u8])]) -> (PathBuf, String) {
    let dir = folder("here");
    for (path, bytes) in files {
        put(&dir, path, bytes);
    }
    sync::link(&client(hub), &dir, "Lumen Pier", "Laptop", &mut quiet()).unwrap();
    let uid = state::read(&dir).unwrap().project;
    (dir, uid)
}

#[test]
fn signing_in_waits_for_the_member_then_keeps_the_token_in_the_credential_store() {
    let hub = FakeHub::default();
    let signed_out = Client::new(BASE, Arc::new(hub.clone()));
    let mut pending = signin::start(&signed_out, "Laptop").unwrap();
    assert_eq!(pending.user_code, "BCDF-GHJK");
    assert!(pending.page.ends_with("/connect/?code=BCDF-GHJK"));
    assert!(format!("{pending:?}").contains("Secret(***)"));
    assert!(matches!(
        signin::poll(&signed_out, &mut pending),
        Ok(Poll::Waiting)
    ));
    hub.hub().approved = true;
    let Ok(Poll::SignedIn(done)) = signin::poll(&signed_out, &mut pending) else {
        panic!("not signed in");
    };
    assert_eq!(done.username, "paul");

    let accounts = Accounts::new(BASE, Arc::new(MemoryCredentials::default()));
    assert!(accounts.load().is_none());
    accounts.save(&Account {
        username: done.username,
        token: done.token.clone(),
    });
    let kept = accounts.load().unwrap();
    assert_eq!(kept.token, done.token);
    let me = Client::new(BASE, Arc::new(hub.clone()))
        .with_token(kept.token)
        .me()
        .unwrap();
    assert_eq!(me.username, "paul");
    accounts.forget();
    assert!(accounts.load().is_none());
    assert_eq!(host_of("https://axcenity.com/x"), "axcenity.com");
}

#[test]
fn signing_out_revokes_the_token_and_later_calls_say_signed_out() {
    let hub = FakeHub::default();
    let client = client(&hub);
    client.sign_out().unwrap();
    assert_eq!(client.me(), Err(CloudError::SignedOut));
}

#[test]
fn a_project_syncs_up_once_and_then_has_nothing_to_send() {
    let hub = FakeHub::default();
    let same = b"same bytes".as_slice();
    let (dir, uid) = project_with(
        &hub,
        &[
            ("world.json", b"{}"),
            ("assets/a.png", same),
            ("assets/b.png", same),
        ],
    );
    // Two files with the same bytes are one upload.
    assert_eq!(hub.hub().uploads, 2);
    assert_eq!(hub.hub().projects[&uid].states.len(), 1);
    let again = sync::sync(&client(&hub), &dir, "Laptop", &mut quiet()).unwrap();
    assert!(!again.changed(), "{again:?}");
    assert_eq!(again.summary(), "Up to date");
    assert_eq!(hub.hub().uploads, 2);
    assert_eq!(hub.hub().projects[&uid].states.len(), 1);
}

#[test]
fn per_computer_folders_and_litter_never_sync() {
    let hub = FakeHub::default();
    let (_, uid) = project_with(
        &hub,
        &[
            ("world.json", b"{}"),
            (".axcenity/cache/x.bin", b"cache"),
            (".git/HEAD", b"ref"),
            ("movies/take.mp4", b"film"),
            ("notes.tmp", b"scratch"),
            ("Thumbs.db", b"db"),
            ("brick (cloud copy 3).png", b"old"),
        ],
    );
    let synced: Vec<String> = hub.hub().projects[&uid].states[0].keys().cloned().collect();
    assert_eq!(synced, ["world.json"]);
}

#[test]
fn another_computer_gets_the_project_and_both_follow_each_others_changes() {
    let hub = FakeHub::default();
    let (laptop, uid) = project_with(
        &hub,
        &[("world.json", b"v1"), ("scripts/a.lua", b"print(1)")],
    );
    let desktop = folder("desktop");
    let got = sync::download_project(
        &client(&hub),
        &uid,
        &desktop.join("Lumen Pier"),
        "Desktop",
        &mut quiet(),
    )
    .unwrap();
    let desktop = desktop.join("Lumen Pier");
    assert_eq!(got.downloaded.len(), 2);
    assert_eq!(read(&desktop, "world.json").unwrap(), b"v1");

    // The desktop changes one file, adds one, deletes one.
    put(&desktop, "world.json", b"v2");
    put(&desktop, "assets/new.png", b"png");
    std::fs::remove_file(desktop.join("scripts/a.lua")).unwrap();
    let sent = sync::sync(&client(&hub), &desktop, "Desktop", &mut quiet()).unwrap();
    assert_eq!(sent.uploaded.len(), 2);

    // The laptop follows.
    let came = sync::sync(&client(&hub), &laptop, "Laptop", &mut quiet()).unwrap();
    assert_eq!(read(&laptop, "world.json").unwrap(), b"v2");
    assert_eq!(read(&laptop, "assets/new.png").unwrap(), b"png");
    assert!(read(&laptop, "scripts/a.lua").is_none());
    assert_eq!(came.deleted, ["scripts/a.lua"]);
    assert!(came.uploaded.is_empty());
    assert_eq!(state::read(&laptop).unwrap().base, 2);
}

#[test]
fn a_file_changed_on_both_computers_keeps_ours_with_theirs_beside_it() {
    let hub = FakeHub::default();
    let (dir, uid) = project_with(&hub, &[("world.json", b"start")]);
    hub.save_elsewhere(&uid, &[("world.json", b"theirs")]);
    put(&dir, "world.json", b"ours");
    let outcome = sync::sync(&client(&hub), &dir, "Laptop", &mut quiet()).unwrap();
    assert_eq!(read(&dir, "world.json").unwrap(), b"ours");
    assert_eq!(read(&dir, "world (cloud copy 2).json").unwrap(), b"theirs");
    assert_eq!(
        outcome.conflicts,
        [(
            "world.json".to_owned(),
            "world (cloud copy 2).json".to_owned()
        )]
    );
    // Ours is the cloud's now; the copy stays on this computer.
    let head = hub.hub().projects[&uid].states.last().unwrap().clone();
    assert_eq!(head.keys().collect::<Vec<_>>(), ["world.json"]);
    assert!(outcome.summary().contains("changed on both computers"));
}

#[test]
fn a_save_from_another_computer_mid_sync_is_merged_not_overwritten() {
    let hub = FakeHub::default();
    let (dir, uid) = project_with(&hub, &[("world.json", b"start")]);
    put(&dir, "scripts/mine.lua", b"mine");
    let sha = scan::hex(&<sha2::Sha256 as sha2::Digest>::digest(b"theirs"));
    {
        let mut h = hub.hub();
        h.blobs.insert(sha.clone(), b"theirs".to_vec());
        h.held.insert(sha.clone());
        let mut state = h.projects[&uid].states[0].clone();
        state.insert("scripts/theirs.lua".into(), (sha, 6));
        h.sneak_in = Some(state);
    }
    sync::sync(&client(&hub), &dir, "Laptop", &mut quiet()).unwrap();
    assert_eq!(read(&dir, "scripts/theirs.lua").unwrap(), b"theirs");
    let head = hub.hub().projects[&uid].states.last().unwrap().clone();
    assert!(head.contains_key("scripts/mine.lua") && head.contains_key("scripts/theirs.lua"));
}

#[test]
fn files_too_large_for_the_cloud_are_left_out_and_named() {
    let hub = FakeHub::default();
    hub.hub().max_file = 10;
    let dir = folder("big");
    put(&dir, "world.json", b"{}");
    put(&dir, "assets/huge.exr", &[0u8; 64]);
    let outcome = sync::link(&client(&hub), &dir, "Big", "Laptop", &mut quiet()).unwrap();
    assert_eq!(outcome.too_large, ["assets/huge.exr"]);
    assert_eq!(outcome.uploaded, ["world.json"]);
}

#[test]
fn a_full_cloud_space_says_so() {
    let hub = FakeHub::default();
    hub.hub().quota = 4;
    let dir = folder("full");
    put(&dir, "world.json", b"too many bytes");
    let error = sync::link(&client(&hub), &dir, "Full", "Laptop", &mut quiet()).unwrap_err();
    assert!(
        matches!(error, CloudError::Full { quota: 4, .. }),
        "{error:?}"
    );
    assert!(error.to_string().contains("cloud space is full"));
}

#[test]
fn a_path_from_the_hub_that_could_leave_the_folder_is_never_written() {
    let hub = FakeHub::default();
    let (dir, uid) = project_with(&hub, &[("world.json", b"{}")]);
    hub.save_elsewhere(&uid, &[("../escaped.txt", b"x")]);
    let error = sync::sync(&client(&hub), &dir, "Laptop", &mut quiet()).unwrap_err();
    assert!(
        error.to_string().contains("can't be written safely"),
        "{error}"
    );
    assert!(!dir.parent().unwrap().join("escaped.txt").exists());
    for bad in [
        "../x",
        "/etc/passwd",
        "a//b",
        "C:/x",
        "a\\b",
        ".axcenity/cloud.json",
        "a/./b",
        "",
    ] {
        assert!(scan::safe_path(&dir, bad).is_none(), "{bad}");
    }
    assert_eq!(
        scan::safe_path(&dir, "assets/a.png"),
        Some(dir.join("assets").join("a.png"))
    );
}

#[test]
fn unchanged_files_arent_hashed_again() {
    let hub = FakeHub::default();
    let (dir, _) = project_with(&hub, &[("a.png", b"aaaa"), ("b.png", b"bbbb")]);
    put(&dir, "c.png", b"cccc");
    let mut hashed = Vec::new();
    sync::sync(&client(&hub), &dir, "Laptop", &mut |p: sync::Progress| {
        if p.stage == Stage::Hashing {
            hashed.push(p.file);
        }
    })
    .unwrap();
    assert_eq!(hashed, ["c.png"]);
}

#[test]
fn a_project_downloads_only_into_an_empty_folder() {
    let hub = FakeHub::default();
    let (_, uid) = project_with(&hub, &[("world.json", b"{}")]);
    let busy = folder("busy");
    put(&busy, "mine.txt", b"keep me");
    let error =
        sync::download_project(&client(&hub), &uid, &busy, "Desktop", &mut quiet()).unwrap_err();
    assert!(error.to_string().contains("isn't empty"));
    assert_eq!(read(&busy, "mine.txt").unwrap(), b"keep me");
}

#[test]
fn conflict_copies_are_named_beside_the_file() {
    assert_eq!(
        conflict_name("assets/brick.png", 7),
        "assets/brick (cloud copy 7).png"
    );
    assert_eq!(conflict_name("Makefile", 2), "Makefile (cloud copy 2)");
    assert_eq!(conflict_name(".env", 2), ".env (cloud copy 2)");
    assert!(scan::is_conflict_copy("assets/brick (cloud copy 7).png"));
    assert!(!scan::is_conflict_copy("assets/brick (cloud copy x).png"));
    assert!(!scan::is_conflict_copy("assets/brick.png"));
}

#[test]
fn sizes_read_as_words() {
    assert_eq!(crate::client::size(512), "512 bytes");
    assert_eq!(crate::client::size(5 * 1024 * 1024 * 1024), "5.0 GB");
}
