//! Writes the Shield rule bundle `scripts/shield-cost.py` measures Strict
//! under (Phase 11): every network rule flags at most every half second
//! (the default is a second), 1,000 known-bad builds, 100 revoked
//! developer keys and 1,000 Steam bans, none of them the bots'. It's
//! signed with a key made for the run, whose secret is never written:
//! `cost.shield-rules.json`, its `.minisig` and `cost.pub` in the folder.
//!
//! `cargo run --release -p axcenity-server --example shield-cost-bundle -- <folder>`

use std::path::PathBuf;

use axcenity_net::shield::{BanList, BanTarget, ENGINE_RULES, Identity, Moment, NewBan};

fn main() {
    let Some(folder) = std::env::args().nth(1).map(PathBuf::from) else {
        eprintln!("usage: shield-cost-bundle <folder>");
        std::process::exit(2);
    };
    std::fs::create_dir_all(&folder).expect("the folder can be made");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("the clock is after 1970")
        .as_millis() as u64;

    let rules: serde_json::Map<String, serde_json::Value> = ENGINE_RULES
        .iter()
        .filter(|rule| rule.name.starts_with("net."))
        .map(|rule| {
            let tighter = serde_json::json!({ "flag_every_seconds": 0.5 });
            (rule.name.to_owned(), tighter)
        })
        .collect();
    let blocked: serde_json::Map<String, serde_json::Value> = (0..1000u32)
        .map(|n| (format!("{n:064x}"), "a known-bad build".into()))
        .collect();
    let revoked: serde_json::Map<String, serde_json::Value> = (0..100u32)
        .map(|n| (format!("{:032x}", n + 1), "a leaked key".into()))
        .collect();
    let mut bans = BanList::default();
    for n in 0..1000u64 {
        bans.add(NewBan {
            target: BanTarget::Player {
                user_id: 76_561_000_000 + n,
                name: format!("Cheater{n}"),
                identity: Identity::Steam,
            },
            reason: "speed hacking on another server".to_owned(),
            decided_by: "enforcement.steps[2]".to_owned(),
            at: Moment {
                game_seconds: 0.0,
                unix_ms: now - 60_000,
            },
            days: Some(30.0),
            session: "elsewhere".to_owned(),
            evidence: Vec::new(),
        })
        .expect("a valid ban");
    }
    let json = serde_json::json!({
        "format_version": 1,
        "name": "Shield cost run",
        "version": 1,
        "issued_unix_ms": now,
        "rules": rules,
        "blocked_content": blocked,
        "revoked_keys": revoked,
        "bans": bans.all(),
    })
    .to_string();

    let keys = minisign::KeyPair::generate_unencrypted_keypair().expect("a key");
    let signature = minisign::sign(
        Some(&keys.pk),
        &keys.sk,
        std::io::Cursor::new(json.as_bytes()),
        Some("axcenity shield rules"),
        None,
    )
    .expect("signed");
    let bundle = folder.join("cost.shield-rules.json");
    std::fs::write(&bundle, &json).expect("written");
    std::fs::write(
        folder.join("cost.shield-rules.json.minisig"),
        signature.to_string(),
    )
    .expect("written");
    let key = folder.join("cost.pub");
    std::fs::write(&key, keys.pk.to_box().expect("a key box").to_string()).expect("written");
    println!("{}\n{}", bundle.display(), key.display());
}
