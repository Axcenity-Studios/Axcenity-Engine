//! Roblox parity RP-03b: the hub's memory store as Scripts use it, from
//! two servers' runtimes on one hub (rooms of a multi-room server).

use axcenity_core::{ClassName, World};

use super::*;

fn run(runtime: &mut ScriptRuntime, world: &mut World, class: ClassName, source: &str) {
    let parent = match class {
        ClassName::LocalScript => world.starter_player_scripts(),
        _ => world.server_script_service(),
    };
    let script = world.create(class).unwrap();
    world.set_parent(script, Some(parent)).unwrap();
    runtime.start_script(world, script, "scripts/main.server.lua", source);
}

fn lines(runtime: &mut ScriptRuntime) -> Vec<String> {
    runtime
        .take_output()
        .into_iter()
        .map(|line| match line.kind {
            OutputKind::Print => line.text.replace('\t', " "),
            OutputKind::Error => format!("error: {}", line.text),
            OutputKind::Warning => format!("warning: {}", line.text),
        })
        .collect()
}

/// Steps the servers until none waits on the hub (and 20 frames more,
/// for waits), then their output.
fn settle(servers: &mut [(&mut ScriptRuntime, &mut World)]) -> Vec<Vec<String>> {
    let start = std::time::Instant::now();
    let mut quiet = 0;
    while quiet < 20 && start.elapsed().as_secs() < 10 {
        for (runtime, world) in servers.iter_mut() {
            runtime.step(world, 1.0 / 30.0);
        }
        // The hub's times (a queue's hidden time) are real time: keep the
        // game's clock close to it.
        std::thread::sleep(std::time::Duration::from_millis(33));
        if servers.iter().all(|(runtime, _)| !runtime.hub_busy()) {
            quiet += 1;
        } else {
            quiet = 0;
        }
    }
    servers
        .iter_mut()
        .map(|(runtime, _)| lines(runtime))
        .collect()
}

fn server(hub: &axcenity_hub::Hub, name: &str) -> (ScriptRuntime, World) {
    let mut runtime = ScriptRuntime::new();
    runtime.set_dedicated();
    runtime.set_hub(Some(hub.connect(name)), name);
    (runtime, World::new())
}

#[test]
fn a_sorted_map_is_shared_by_servers_and_read_in_order() {
    let hub = axcenity_hub::Hub::new();
    let (mut lobby, mut lobby_world) = server(&hub, "lobby");
    let (mut arena, mut arena_world) = server(&hub, "arena");
    run(
        &mut arena,
        &mut arena_world,
        ClassName::Script,
        r#"
        local map = game:GetService("HubService"):GetSortedMap("servers")
        map:Set("arena-1", { players = 7 }, 60, 7)
        map:Set("arena-2", { players = 2 }, 60, 2)
        map:Set("arena-3", { players = 12 }, 60, 12)
        print("set")
    "#,
    );
    assert_eq!(settle(&mut [(&mut arena, &mut arena_world)]), [["set"]]);
    run(
        &mut lobby,
        &mut lobby_world,
        ClassName::Script,
        r#"
        local map = game:GetService("HubService"):GetSortedMap("servers")
        local value, sortKey = map:Get("arena-1")
        print("get", value.players, sortKey)
        print("missing", map:Get("nowhere"))
        local page = map:GetRange("Ascending", 2)
        print("first page", page[1].Key, page[2].Key, #page)
        local rest = map:GetRange("Ascending", 2, page[#page])
        print("next page", rest[1].Key, #rest)
        local top = map:GetRange("Descending", 1)
        print("fullest", top[1].Key, top[1].Value.players, top[1].SortKey)
        print("removed", map:Remove("arena-2"), map:Remove("arena-2"))
    "#,
    );
    assert_eq!(
        settle(&mut [(&mut lobby, &mut lobby_world)]),
        [[
            "get 7 7",
            "missing nil nil",
            "first page arena-2 arena-1 2",
            "next page arena-3 1",
            "fullest arena-3 12 12",
            "removed true false",
        ]]
    );
}

#[test]
fn updates_from_two_servers_at_once_lose_nothing() {
    let hub = axcenity_hub::Hub::new();
    let (mut a, mut a_world) = server(&hub, "a");
    let (mut b, mut b_world) = server(&hub, "b");
    let counter = r#"
        local map = game:GetService("HubService"):GetSortedMap("counts")
        for i = 1, 20 do
            task.spawn(function()
                map:Update("total", function(value)
                    return (value or 0) + 1
                end, 60)
            end)
        end
    "#;
    run(&mut a, &mut a_world, ClassName::Script, counter);
    run(&mut b, &mut b_world, ClassName::Script, counter);
    let out = settle(&mut [(&mut a, &mut a_world), (&mut b, &mut b_world)]);
    assert_eq!(out, [Vec::<String>::new(), Vec::new()]);
    run(
        &mut a,
        &mut a_world,
        ClassName::Script,
        r#"
        local map = game:GetService("HubService"):GetSortedMap("counts")
        print("total", map:Get("total"))
        -- Returning nil changes nothing.
        print("kept", map:Update("total", function() return nil end, 60))
    "#,
    );
    assert_eq!(
        settle(&mut [(&mut a, &mut a_world)]),
        [["total 40 nil", "kept nil"]]
    );
}

#[test]
fn a_queue_hands_each_item_to_one_server_and_takes_it_back_unless_removed() {
    let hub = axcenity_hub::Hub::new();
    let (mut lobby, mut lobby_world) = server(&hub, "lobby");
    let (mut matcher, mut matcher_world) = server(&hub, "matcher");
    run(
        &mut lobby,
        &mut lobby_world,
        ClassName::Script,
        r#"
        local queue = game:GetService("HubService"):GetQueue("duels")
        queue:Add({ player = 1 }, 60)
        queue:Add({ player = 2 }, 60)
        queue:Add({ player = 99 }, 60, 10)
        print("queued")
    "#,
    );
    assert_eq!(settle(&mut [(&mut lobby, &mut lobby_world)]), [["queued"]]);
    run(
        &mut matcher,
        &mut matcher_world,
        ClassName::Script,
        r#"
        local hub = game:GetService("HubService")
        -- Hidden for 0.2 s: what isn't removed comes back after that.
        local queue = hub:GetQueue("duels", 0.2)
        local items, read = queue:Read(2)
        print("read", items[1].player, items[2].player, type(read))
        local others, none = queue:Read(5)
        print("then", #others, others[1].player, none ~= nil)
        print("removed", queue:Remove(read))
        local empty, nothing = queue:Read(5)
        print("empty", #empty, nothing)
        task.wait(0.3)
        local back = queue:Read(5)
        print("back", #back, back[1].player)
        -- Waiting for an item that comes.
        task.delay(0.2, function()
            hub:GetQueue("later"):Add("hello", 60)
        end)
        local waited = hub:GetQueue("later"):Read(1, 3)
        print("waited", waited[1])
        local nobody, id = hub:GetQueue("never"):Read(1, 0.3)
        print("gave up", #nobody, id)
    "#,
    );
    let out = settle(&mut [(&mut matcher, &mut matcher_world)]);
    assert_eq!(
        out,
        [[
            "read 99 1 string",
            "then 1 2 true",
            "removed 2",
            "empty 0 nil",
            "back 1 2",
            "waited hello",
            "gave up 0 nil",
        ]]
    );
}

#[test]
fn mistakes_are_errors_at_the_scripts_line() {
    let hub = axcenity_hub::Hub::new();
    let (mut runtime, mut world) = server(&hub, "s");
    run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
        local hub = game:GetService("HubService")
        local map = hub:GetSortedMap("m")
        local queue = hub:GetQueue("q")
        print(pcall(map.Set, map, "k", 1))
        print(pcall(map.Set, map, "k", nil, 10))
        print(pcall(map.Set, map, "k", 1, 10, {}))
        print(pcall(map.GetRange, map, "Up", 5))
        print(pcall(map.GetRange, map, "Ascending", 500))
        print(pcall(queue.Read, queue, 0))
        print(pcall(queue.Remove, queue, nil))
        print(pcall(map.Update, map, "k", "not a function", 10))
        print(pcall(hub.GetQueue, hub, "q", 99999))
        print(pcall(function() return map.Fly end))
        print("still running")
    "#,
    );
    let out = settle(&mut [(&mut runtime, &mut world)]).remove(0);
    let expect = [
        "seconds it stays",
        "can't be nil",
        "a sort key is a number or text",
        "\"Ascending\" or \"Descending\"",
        "count must be 1 to 200",
        "count must be 1 to 100",
        "the read ID",
        "give a function",
        "at most 3600 seconds",
        "not a valid member of a SortedMap",
    ];
    assert_eq!(out.len(), expect.len() + 1, "{out:?}");
    for (line, words) in out.iter().zip(expect) {
        assert!(
            line.starts_with("false") && line.contains(words),
            "{line} / {words}"
        );
    }
    assert_eq!(out.last().unwrap(), "still running");
}

#[test]
fn a_call_to_a_hub_that_cannot_be_reached_is_an_error_not_a_hang() {
    let mut runtime = ScriptRuntime::new();
    runtime.set_dedicated();
    // A hub nobody runs: the address refuses connections.
    runtime.set_hub(
        Some(axcenity_hub::HubClient::connect(
            "127.0.0.1:9",
            "a long enough secret",
            "lonely",
        )),
        "lonely",
    );
    let mut world = World::new();
    run(
        &mut runtime,
        &mut world,
        ClassName::Script,
        r#"
        local map = game:GetService("HubService"):GetSortedMap("m")
        print(pcall(map.Get, map, "k"))
    "#,
    );
    let out = settle(&mut [(&mut runtime, &mut world)]).remove(0);
    assert_eq!(out.len(), 1, "{out:?}");
    assert!(out[0].contains("can't be reached"), "{out:?}");
}
