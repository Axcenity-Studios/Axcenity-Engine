//! Android's entry point: NativeActivity loads `libaxcenity_player_mobile.so`
//! and calls [`android_main`] on its own thread with the activity.
//!
//! The few C calls the host needs are here and nowhere else: carrying the
//! process's standard output and error to the system log, and reading one
//! system property (wiki/Development/Coding-Standards.md lists this file).
#![allow(unsafe_code)]

use std::ffi::{CStr, CString, c_char, c_int};
use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::os::fd::FromRawFd;

use anyhow::{Context, Result};
use axcenity_player::{Game, Launch};
use winit::event_loop::EventLoop;
use winit::platform::android::EventLoopBuilderExtAndroid;
use winit::platform::android::activity::AndroidApp;

use crate::{ARGUMENTS_PROPERTY, GAME_ASSET, android_folders, folders_to_make, split_arguments};

/// The system log's tag: `adb logcat -s Axcenity`.
const TAG: &CStr = c"Axcenity";

/// Android log priorities (`android/log.h`).
const INFO: c_int = 4;
const ERROR: c_int = 6;

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

/// Writes one line to the system log.
fn log_line(priority: c_int, line: &str) {
    // A line with a NUL in it is cut there rather than lost.
    let text = CString::new(line.split('\0').next().unwrap_or_default()).unwrap_or_default();
    // SAFETY: both pointers are NUL-terminated strings that outlive the call.
    unsafe {
        __android_log_write(priority, TAG.as_ptr(), text.as_ptr());
    }
}

/// Called by NativeActivity (through `android-activity`) when the app
/// starts. Runs the game until its window goes away for good, then ends the
/// process: a new activity in the same process would need a second event
/// loop, which winit allows only once.
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    send_output_to_log();
    let code = match start(app) {
        Ok(()) => 0,
        Err(err) => {
            log_line(ERROR, &format!("the game stopped: {err:#}"));
            1
        }
    };
    std::process::exit(code);
}

fn start(app: AndroidApp) -> Result<()> {
    let files = app
        .internal_data_path()
        .context("Android gave the app no internal storage folder")?;
    let folders = android_folders(&files);
    for folder in folders_to_make(&folders) {
        std::fs::create_dir_all(&folder)
            .with_context(|| format!("could not make `{}`", folder.display()))?;
    }
    axcenity_platform::set_host_folders(folders);

    let game = read_game(&app)?;
    let arguments = property(ARGUMENTS_PROPERTY)
        .map(|line| split_arguments(&line))
        .unwrap_or_default();
    log_line(
        INFO,
        &format!(
            "starting the game ({} bytes){}",
            game.len(),
            if arguments.is_empty() {
                String::new()
            } else {
                format!(" with {}", arguments.join(" "))
            }
        ),
    );
    let event_loop = EventLoop::builder()
        .with_android_app(app)
        .build()
        .context("could not start the app's event loop")?;
    axcenity_player::run(Launch {
        arguments: arguments.into_iter().map(Into::into).collect(),
        game: Some(Game::Bytes(game)),
        event_loop: Some(event_loop),
    })
}

/// The packed game from the APK's `assets` folder.
fn read_game(app: &AndroidApp) -> Result<Vec<u8>> {
    let name = CString::new(GAME_ASSET).expect("the asset name has no NUL");
    let mut asset = app.asset_manager().open(&name).with_context(|| {
        format!("the app has no `assets/{GAME_ASSET}`: build it with scripts/android/build-apk.sh")
    })?;
    let mut game = Vec::with_capacity(asset.length());
    asset
        .read_to_end(&mut game)
        .with_context(|| format!("could not read `assets/{GAME_ASSET}`"))?;
    Ok(game)
}

/// A system property's value, `None` when it isn't set (or is empty).
fn property(name: &str) -> Option<String> {
    let name = CString::new(name).ok()?;
    let mut value = [0 as c_char; libc::PROP_VALUE_MAX as usize];
    // SAFETY: `name` is NUL-terminated, and `value` has the PROP_VALUE_MAX
    // bytes the call may write (it NUL-terminates what it writes).
    let length = unsafe { libc::__system_property_get(name.as_ptr(), value.as_mut_ptr()) };
    if length <= 0 {
        return None;
    }
    // SAFETY: the call wrote a NUL-terminated string into `value`.
    let text = unsafe { CStr::from_ptr(value.as_ptr()) };
    Some(text.to_string_lossy().into_owned()).filter(|text| !text.trim().is_empty())
}

/// An Android app's standard output and error go nowhere. This sends both
/// through a pipe to the system log, a line at a time, so the player's log
/// lines (it logs to standard error) and a panic's message show in
/// `adb logcat`. Does nothing if the pipe can't be made.
fn send_output_to_log() {
    let mut ends = [0 as c_int; 2];
    // SAFETY: `ends` has room for the two descriptors `pipe` writes; dup2
    // only replaces this process's descriptors 1 and 2 with the pipe's
    // write end, which stays open for the life of the process.
    let made = unsafe {
        libc::pipe(ends.as_mut_ptr()) == 0
            && libc::dup2(ends[1], libc::STDOUT_FILENO) != -1
            && libc::dup2(ends[1], libc::STDERR_FILENO) != -1
    };
    if !made {
        log_line(ERROR, "could not send the game's output to the system log");
        return;
    }
    // SAFETY: `ends[0]` is the pipe's read end, just made and owned by
    // nothing else; the `File` closes it if the thread ends.
    let reader = unsafe { File::from_raw_fd(ends[0]) };
    let started = std::thread::Builder::new()
        .name("axcenity-log".into())
        .spawn(move || {
            for line in BufReader::new(reader).lines() {
                match line {
                    Ok(line) => log_line(INFO, &line),
                    Err(_) => break,
                }
            }
        });
    if started.is_err() {
        log_line(ERROR, "could not start the system log thread");
    }
}
