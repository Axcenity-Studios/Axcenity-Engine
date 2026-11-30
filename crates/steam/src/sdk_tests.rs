//! Checks against a real Steamworks SDK, when `AXCENITY_STEAM_SDK` names
//! one (its folder, or a folder holding the library): every function the
//! binding uses is in the library, and starting Steam either works or says
//! why. Without the variable these tests pass at once.

use std::path::PathBuf;

use crate::ffi::Api;
use crate::{Settings, StartError, Steam, find_library};

fn sdk() -> Option<PathBuf> {
    std::env::var_os("AXCENITY_STEAM_SDK").map(PathBuf::from)
}

#[test]
fn the_sdks_library_has_every_function_the_binding_uses() {
    let Some(sdk) = sdk() else {
        return;
    };
    let path = find_library(std::slice::from_ref(&sdk))
        .expect("a steam_api library in AXCENITY_STEAM_SDK");
    if let Err(why) = Api::load(&path) {
        panic!("{why}");
    }
    assert!(Api::SYMBOLS.len() >= 10);
}

#[test]
fn starting_steam_works_or_says_why() {
    let Some(sdk) = sdk() else {
        return;
    };
    match Steam::start(&Settings {
        app_id: 480,
        places: vec![sdk],
        through_steam: false,
    }) {
        Ok(steam) => {
            println!("{}", steam.describe());
            assert_eq!(steam.app_id(), 480);
            steam.run_frame();
        }
        Err(StartError::Failed(why)) => {
            println!("Steam didn't start: {why}");
            assert!(!why.is_empty());
        }
        Err(other) => panic!("{other}"),
    }
}
