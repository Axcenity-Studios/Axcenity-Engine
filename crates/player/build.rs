//! Gives the program's main thread an 8 MiB stack on Windows, as the
//! editor's `build.rs` does.

// A build script runs on the computer that builds, where std has files.
#![allow(clippy::disallowed_methods)]

use std::env;

/// The main thread's stack, in bytes: the 8 MiB Linux and macOS give it.
const MAIN_THREAD_STACK: u64 = 8 * 1024 * 1024;

/// Windows gives a program's main thread the stack its executable asks for,
/// 1 MiB unless told otherwise, an eighth of what the same game gets on
/// Linux and macOS. Only address space is set aside: pages are used as the
/// stack grows into them.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:{MAIN_THREAD_STACK}");
    } else {
        // MinGW's linkers (GNU ld and LLVM's lld).
        println!("cargo:rustc-link-arg-bins=-Wl,--stack,{MAIN_THREAD_STACK}");
    }
}
