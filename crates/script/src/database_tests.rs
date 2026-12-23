//! Roblox parity RP-02: `DatabaseService`, a game's lasting data shared by
//! its servers.

use std::path::PathBuf;

use axcenity_core::{ClassName, World};

use super::*;

fn scratch(test: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-database-{test}-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

/// A dedicated server's runtime on the database file `path`.
fn server(path: &std::path::Path) -> (ScriptRuntime, World) {
    let mut runtime = ScriptRuntime::new();
    runtime.set_dedicated();
    runtime.set_store_path(Some(path.to_owned()));
    (runtime, World::new())
}

fn run(runtime: &mut ScriptRuntime, world: &mut World, class: ClassName, source: &str) {
    let parent = match class {
        ClassName::LocalScript => world.starter_player_scripts(),
        _ => world.server_script_service(),
    };
    let script = world.create(class).unwrap();
    world.set_parent(script, Some(parent)).unwrap();
    runtime.start_script(world, script, "scripts/main.server.lua", source);
}

/// Steps until no script waits on the database (at most 10 s).
fn settle(runtime: &mut ScriptRuntime, world: &mut World) -> Vec<String> {
    let mut lines = Vec::new();
    let start = web_time::Instant::now();
    loop {
        runtime.step(world, 1.0 / 60.0);
        lines.extend(
            runtime
                .take_output()
                .into_iter()
                .map(|line| match line.kind {
                    OutputKind::Print => line.text.replace('\t', " "),
                    OutputKind::Error => format!("error: {}", line.text),
                    OutputKind::Warning => format!("warning: {}", line.text),
                }),
        );
        if !runtime.database_busy() || start.elapsed().as_secs() > 10 {
            return lines;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[test]
fn a_store_keeps_tables_with_versions_and_gives_them_back_after_a_restart() {
    let path = scratch("restart").join("store.sqlite3");
    let (mut runtime, mut world) = server(&path);
    run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
        local profiles = game:GetService("DatabaseService"):GetStore("Profiles")
        print("first", profiles:Get("101"))
        print("version", profiles:Set("101", { coins = 5, items = { "sword", "shield" } }))
        print("version", profiles:Set(101, { coins = 7, items = { "sword" } }))
        local value, info = profiles:Get("101")
        print("got", value.coins, #value.items, value.items[1], info.Version, info.Updated > 1e9)
        local versions = profiles:GetVersions("101")
        print("versions", #versions, versions[1].Version, versions[2].Value.coins)
    "#,
    );
    let lines = settle(&mut runtime, &mut world);
    assert_eq!(
        lines,
        [
            "first nil",
            "version 1",
            "version 2",
            "got 7 1 sword 2 true",
            "versions 2 2 5"
        ]
    );
    drop(runtime);

    let (mut runtime, mut world) = server(&path);
    run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
        local profiles = game:GetService("DatabaseService"):GetStore("Profiles")
        print("after", profiles:Get("101").coins, profiles:Remove("101").coins, profiles:Get("101"))
    "#,
    );
    assert_eq!(settle(&mut runtime, &mut world), ["after 7 7 nil"]);
}

#[test]
fn two_servers_incrementing_and_updating_the_same_keys_lose_nothing() {
    let path = scratch("race").join("store.sqlite3");
    let script = r#"
        local coins = game:GetService("DatabaseService"):GetStore("Coins")
        local done = 0
        for i = 1, 40 do
            task.spawn(function()
                coins:Increment("pot", 1)
                coins:Update("list", function(old)
                    old = old or { n = 0 }
                    old.n += 2
                    return old
                end)
                done += 1
                if done == 40 then
                    print("finished")
                end
            end)
        end
    "#;
    let (mut first, mut first_world) = server(&path);
    let (mut second, mut second_world) = server(&path);
    run(&mut first, &mut first_world, ClassName::Script, script);
    run(&mut second, &mut second_world, ClassName::Script, script);
    let mut lines = [Vec::new(), Vec::new()];
    let start = web_time::Instant::now();
    while lines
        .iter()
        .any(|lines| !lines.contains(&"finished".to_owned()))
        && start.elapsed().as_secs() < 60
    {
        for (index, (runtime, world)) in [
            (&mut first, &mut first_world),
            (&mut second, &mut second_world),
        ]
        .into_iter()
        .enumerate()
        {
            runtime.step(world, 1.0 / 60.0);
            lines[index].extend(
                runtime
                    .take_output()
                    .into_iter()
                    .map(|line| match line.kind {
                        OutputKind::Print => line.text,
                        _ => format!("error: {}", line.text),
                    }),
            );
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    assert_eq!(lines, [["finished"], ["finished"]]);
    run(
        &mut first,
        &mut first_world,
        ClassName::Script,
        r#"
        local coins = game:GetService("DatabaseService"):GetStore("Coins")
        print("totals", coins:Get("pot"), coins:Get("list").n)
    "#,
    );
    assert_eq!(settle(&mut first, &mut first_world), ["totals 80 160"]);
}

#[test]
fn a_session_lock_keeps_a_second_server_out_until_it_is_let_go() {
    let path = scratch("lock").join("store.sqlite3");
    let (mut first, mut first_world) = server(&path);
    let (mut second, mut second_world) = server(&path);
    run(
        &mut first,
        &mut first_world,
        ClassName::Script,
        r#"
        print("first holds", game:GetService("DatabaseService"):GetStore("Sessions"):Lock("101", 30))
    "#,
    );
    assert_eq!(settle(&mut first, &mut first_world), ["first holds true"]);
    run(
        &mut second,
        &mut second_world,
        ClassName::Script,
        r#"
        local held, by = game:GetService("DatabaseService"):GetStore("Sessions"):Lock("101", 30)
        print("second holds", held, by ~= nil)
    "#,
    );
    assert_eq!(
        settle(&mut second, &mut second_world),
        ["second holds false true"]
    );
    run(
        &mut first,
        &mut first_world,
        ClassName::Script,
        r#"
        print("let go", game:GetService("DatabaseService"):GetStore("Sessions"):Unlock("101"))
    "#,
    );
    assert_eq!(settle(&mut first, &mut first_world), ["let go true"]);
    run(
        &mut second,
        &mut second_world,
        ClassName::Script,
        r#"
        print("now", game:GetService("DatabaseService"):GetStore("Sessions"):Lock("101"))
    "#,
    );
    assert_eq!(settle(&mut second, &mut second_world), ["now true"]);
}

#[test]
fn a_ranking_gives_the_top_scores_in_order() {
    let path = scratch("ranking").join("store.sqlite3");
    let (mut runtime, mut world) = server(&path);
    run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
        local wins = game:GetService("DatabaseService"):GetRanking("Wins")
        for name, score in { ann = 5, bo = 12, cy = 8, di = 12, ed = 1 } do
            wins:Set(name, score)
        end
        local line = {}
        for _, entry in wins:GetTop(3) do
            table.insert(line, entry.Key .. "=" .. entry.Score)
        end
        print("top", table.concat(line, " "))
        local low = wins:GetTop(2, 0, true)
        print("lowest", low[1].Key, low[2].Key, wins:Get("cy"), wins:Get("nobody"))
        print("second page", wins:GetTop(2, 2)[1].Key)
    "#,
    );
    assert_eq!(
        settle(&mut runtime, &mut world),
        [
            "top bo=12 di=12 cy=8",
            "lowest ed ann 8 nil",
            "second page cy"
        ]
    );
}

#[test]
fn mistakes_are_errors_at_the_scripts_line_and_client_scripts_cannot_reach_it() {
    let path = scratch("mistakes").join("store.sqlite3");
    let (mut runtime, mut world) = server(&path);
    run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
        local store = game:GetService("DatabaseService"):GetStore("S")
        print(pcall(store.Set, store, "k", function() end))
        print(pcall(store.Set, store, "k", nil))
        store:Set("text", "hello")
        print(pcall(store.Increment, store, "text", 1))
        print(pcall(store.Update, store, "k", 5))
        print("cancelled", store:Update("k", function() return nil end), store:Get("k"))
    "#,
    );
    let lines = settle(&mut runtime, &mut world);
    assert!(
        lines[0].starts_with("false") && lines[0].contains("can't write a function"),
        "{lines:?}"
    );
    assert!(lines[1].contains("Use Remove"), "{lines:?}");
    assert!(
        lines[2].contains("holds a string, not a number"),
        "{lines:?}"
    );
    assert!(lines[3].contains("give a function"), "{lines:?}");
    assert_eq!(lines[4], "cancelled nil nil");

    let mut client = ScriptRuntime::new();
    let mut world = World::new();
    run(
        &mut client,
        &mut world,
        ClassName::LocalScript,
        r#"
        print(pcall(function() return game:GetService("DatabaseService") end))
    "#,
    );
    let lines = settle(&mut client, &mut world);
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("false") && line.contains("DatabaseService")),
        "{lines:?}"
    );
}

#[test]
fn a_damaged_value_is_an_error_that_says_so_not_nothing() {
    let path = scratch("damaged").join("store.sqlite3");
    let (mut runtime, mut world) = server(&path);
    run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
        game:GetService("DatabaseService"):GetStore("S"):Set("k", { 1 })
    "#,
    );
    settle(&mut runtime, &mut world);
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute("UPDATE records SET value = '[1' WHERE key = 'k'", [])
        .unwrap();
    run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
        print(pcall(function() return game:GetService("DatabaseService"):GetStore("S"):Get("k") end))
    "#,
    );
    let lines = settle(&mut runtime, &mut world);
    assert!(
        lines[0].starts_with("false") && lines[0].contains("damaged"),
        "{lines:?}"
    );
}
