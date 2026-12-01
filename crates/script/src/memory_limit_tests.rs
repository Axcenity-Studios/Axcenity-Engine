//! The memory limit: a script that allocates past it gets "not enough
//! memory", and the runtime and the other scripts carry on.

use axcenity_core::{ClassName, World};

use super::*;

/// Small, so the tests are quick. The real limit is [`MEMORY_LIMIT`].
const LIMIT: usize = 64 << 20;

fn runtime() -> ScriptRuntime {
    let mut runtime = ScriptRuntime::new();
    runtime.set_memory_limit(LIMIT);
    runtime
}

fn start(runtime: &mut ScriptRuntime, world: &mut World, path: &str, source: &str) {
    let script = world.create(ClassName::Script).unwrap();
    let name = path.rsplit('/').next().unwrap().split('.').next().unwrap();
    world.set_name(script, name).unwrap();
    world
        .set_parent(script, Some(world.server_script_service()))
        .unwrap();
    runtime.start_script(world, script, path, source);
}

fn lines(runtime: &mut ScriptRuntime) -> Vec<String> {
    runtime
        .take_output()
        .into_iter()
        .map(|line| match line.kind {
            OutputKind::Print => line.text,
            OutputKind::Error => format!("error: {}", line.text),
            OutputKind::Warning => format!("warning: {}", line.text),
        })
        .collect()
}

#[test]
fn the_limit_is_one_gibibyte() {
    assert_eq!(MEMORY_LIMIT, 1 << 30);
}

#[test]
fn a_script_that_keeps_growing_is_stopped_and_the_others_carry_on() {
    let mut world = World::new();
    let mut runtime = runtime();
    start(
        &mut runtime,
        &mut world,
        "scripts/grow.server.lua",
        "local t = {}\nwhile true do\n  t[#t + 1] = table.create(1e6, 0)\n  task.wait()\nend",
    );
    start(
        &mut runtime,
        &mut world,
        "scripts/tick.server.lua",
        "local n = 0\nwhile true do\n  n += 1\n  print('tick ' .. n)\n  task.wait()\nend",
    );
    let mut output = lines(&mut runtime);
    for _ in 0..20 {
        runtime.step(&mut world, 1.0 / 60.0);
        output.extend(lines(&mut runtime));
    }

    let errors: Vec<&String> = output.iter().filter(|l| l.starts_with("error")).collect();
    assert_eq!(errors.len(), 1, "{output:?}");
    assert_eq!(
        errors[0],
        "error: scripts/grow.server.lua: memory error: not enough memory"
    );
    // The other script printed on every frame, after the error too.
    let ticks = output.iter().filter(|l| l.starts_with("tick ")).count();
    assert!(ticks >= 20, "{output:?}");
    assert!(output.last().unwrap().starts_with("tick "), "{output:?}");

    // And a script started afterwards can still allocate.
    start(
        &mut runtime,
        &mut world,
        "scripts/after.server.lua",
        "local t = table.create(1e6, 1)\nprint('after ' .. #t)",
    );
    let after = lines(&mut runtime);
    assert!(
        after.contains(&"after 1000000".to_owned()),
        "the runtime kept the grown script's memory: {after:?}"
    );
}

#[test]
fn one_huge_string_is_an_error_not_an_abort() {
    let mut world = World::new();
    let mut runtime = runtime();
    start(
        &mut runtime,
        &mut world,
        "scripts/rep.server.lua",
        "local ok, err = pcall(string.rep, 'x', 2^31)\nprint(ok, err)\n\
         local ok2, err2 = pcall(string.rep, 'x', 2^28)\nprint(ok2, err2)\nprint('done')",
    );
    let output = lines(&mut runtime);
    assert_eq!(output.len(), 3, "{output:?}");
    // Luau takes 2^31 as a negative count: an empty string, no abort.
    assert_eq!(output[0], "true\t");
    assert!(output[1].starts_with("false"), "{output:?}");
    assert!(output[1].contains("not enough memory"), "{output:?}");
    assert_eq!(output[2], "done");
}

#[test]
fn a_script_that_runs_out_while_starting_frees_what_it_held() {
    let mut world = World::new();
    let mut runtime = runtime();
    start(
        &mut runtime,
        &mut world,
        "scripts/greedy.server.lua",
        "local t = {}\nwhile true do\n  t[#t + 1] = table.create(1e6, 0)\nend",
    );
    start(
        &mut runtime,
        &mut world,
        "scripts/after.server.lua",
        "print(#table.create(2e6, 1))",
    );
    assert_eq!(
        lines(&mut runtime),
        [
            "error: scripts/greedy.server.lua: memory error: not enough memory",
            "2000000"
        ]
    );
}
