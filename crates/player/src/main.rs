//! The desktop `axcenity-player` program: the player library ([`run`]) with
//! this process's command line. Android and iOS host the same library from
//! their own entry points.

// Release builds on Windows are GUI programs, so no terminal window opens
// beside them; `attach_parent_console` still prints to a terminal that
// started one (`axcenity_release::console`).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use axcenity_player::{Launch, adopt_installed_vr_runtime, run};

fn main() -> anyhow::Result<()> {
    // First, while this is the program's only thread (it sets an
    // environment variable): a VR runtime that is installed but not set
    // as the active one is used for this run.
    adopt_installed_vr_runtime();
    axcenity_release::console::attach_parent_console();
    run(Launch::from_command_line())
}
