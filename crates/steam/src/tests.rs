use std::path::PathBuf;

use super::*;

fn temp_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!(
        "axcenity-steam-{name}-{}",
        axcenity_platform::process_id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn a_fake_account_knows_who_it_is() {
    let steam = FakeSteamNetwork::new(480);
    let alice = Steam::with_backend(Box::new(steam.sign_in("Alice")));
    let bob = Steam::with_backend(Box::new(steam.sign_in("Bob")));
    assert_ne!(alice.user(), bob.user());
    assert_eq!(alice.name(), "Alice");
    assert_eq!(bob.app_id(), 480);
    assert_eq!(
        alice.describe(),
        format!(
            "Steam: signed in as Alice (account {}), App ID 480",
            alice.user().account_id()
        )
    );
}

#[test]
fn a_steam_id_gives_its_account_number() {
    // Valve's example: STEAM_0:0:11101 is SteamID64 76561197960287930.
    assert_eq!(SteamId(76_561_197_960_287_930).account_id(), 22_202);
}

#[test]
fn rich_presence_and_the_launch_line_go_through_the_backend() {
    let steam = FakeSteamNetwork::new(480);
    let alice = Steam::with_backend(Box::new(steam.sign_in("Alice")));
    alice.set_rich_presence("connect", "+connect_lobby 1");
    assert_eq!(
        steam.rich_presence(alice.user(), "connect").as_deref(),
        Some("+connect_lobby 1")
    );
    alice.clear_rich_presence();
    assert_eq!(steam.rich_presence(alice.user(), "connect"), None);
    steam.set_launch_command_line(alice.user(), "+connect_lobby 7");
    assert_eq!(alice.launch_command_line(), "+connect_lobby 7");
}

#[test]
fn the_library_is_found_beside_the_game_or_in_an_sdk() {
    let name = library_file_name();
    let beside = temp_folder("beside");
    std::fs::write(beside.join(name), b"").unwrap();
    assert_eq!(
        find_library(std::slice::from_ref(&beside)),
        Some(beside.join(name))
    );

    let sdk = temp_folder("sdk");
    let platform = if cfg!(windows) {
        "win64"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux64"
    };
    let inside = sdk.join("sdk").join("redistributable_bin").join(platform);
    std::fs::create_dir_all(&inside).unwrap();
    std::fs::write(inside.join(name), b"").unwrap();
    let empty = temp_folder("empty");
    assert_eq!(
        find_library(&[empty.clone(), sdk.clone()]),
        Some(inside.join(name))
    );
    assert_eq!(find_library(std::slice::from_ref(&empty)), None);
    for folder in [beside, sdk, empty] {
        let _ = std::fs::remove_dir_all(folder);
    }
}

#[test]
fn without_the_library_steam_says_where_it_looked() {
    let empty = temp_folder("none");
    let error = Steam::start(&Settings {
        app_id: 480,
        places: vec![empty.clone()],
        through_steam: false,
    })
    .err()
    .expect("no library");
    assert_eq!(
        error,
        StartError::NoLibrary {
            places: vec![empty.clone()]
        }
    );
    let text = error.to_string();
    assert!(text.contains(library_file_name()), "{text}");
    assert!(text.contains(&empty.display().to_string()), "{text}");
    let _ = std::fs::remove_dir_all(empty);
}

#[test]
fn a_library_that_isnt_steams_is_refused_with_why() {
    let folder = temp_folder("junk");
    std::fs::write(folder.join(library_file_name()), b"not a library").unwrap();
    let error = Steam::start(&Settings {
        app_id: 480,
        places: vec![folder.clone()],
        through_steam: false,
    })
    .err()
    .expect("a junk library");
    assert!(
        matches!(&error, StartError::Failed(why) if why.contains("can't load")),
        "{error}"
    );
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn the_callback_message_has_the_sdks_layout() {
    // `CallbackMsg_t`: 24 bytes on Windows (pack 8), 20 elsewhere (pack 4),
    // the pointer at 8 and the size at 16 (bindgen's layout tests of the
    // SDK headers, steamworks-sys 0.12).
    let size = std::mem::size_of::<ffi::CallbackMsg>();
    assert_eq!(size, if cfg!(windows) { 24 } else { 20 });
    let message = ffi::CallbackMsg::empty();
    let base = std::ptr::addr_of!(message) as usize;
    assert_eq!(std::ptr::addr_of!(message.param) as usize - base, 8);
    assert_eq!(std::ptr::addr_of!(message.size) as usize - base, 16);
}

#[test]
fn an_invites_command_line_names_its_lobby() {
    assert_eq!(
        lobby_in_command_line("+connect_lobby 109775240917319681"),
        Some(SteamId(109_775_240_917_319_681))
    );
    assert_eq!(
        lobby_in_command_line("-dev +connect_lobby  109775240917319681 +map castle"),
        Some(SteamId(109_775_240_917_319_681))
    );
    assert_eq!(lobby_in_command_line(""), None);
    assert_eq!(lobby_in_command_line("+connect_lobby"), None);
    assert_eq!(lobby_in_command_line("+connect_lobby castle"), None);
    assert_eq!(lobby_in_command_line("+connect_lobby 0"), None);
}

#[test]
fn a_fake_lobby_is_made_entered_and_ends_when_its_last_member_leaves() {
    let network = FakeSteamNetwork::new(480);
    let alice = Steam::with_backend(Box::new(network.sign_in("Alice")));
    let bob = Steam::with_backend(Box::new(network.sign_in("Bob")));
    let carol = Steam::with_backend(Box::new(network.sign_in("Carol")));
    alice.create_lobby(2);
    let events = alice.take_lobby_events();
    let Some(LobbyEvent::Created(Ok(lobby))) = events.first().cloned() else {
        panic!("{events:?}");
    };
    assert_eq!(
        events[1],
        LobbyEvent::Entered {
            lobby,
            result: Ok(())
        }
    );
    assert!(alice.set_lobby_data(lobby, "game", "Castle"));
    assert_eq!(alice.lobby_owner(lobby), alice.user());

    bob.join_lobby(lobby);
    assert_eq!(
        bob.take_lobby_events(),
        [LobbyEvent::Entered {
            lobby,
            result: Ok(())
        }]
    );
    assert_eq!(bob.lobby_data(lobby, "game"), "Castle");
    // Only the owner sets the lobby's data.
    assert!(!bob.set_lobby_data(lobby, "game", "Tower"));
    carol.join_lobby(lobby);
    assert_eq!(
        carol.take_lobby_events(),
        [LobbyEvent::Entered {
            lobby,
            result: Err("That Steam lobby is full.".to_owned())
        }]
    );
    // Carol can't read a lobby she isn't in.
    assert_eq!(carol.lobby_data(lobby, "game"), "");

    alice.invite_friends(lobby);
    assert_eq!(network.invites_opened(alice.user()), [lobby]);
    alice.leave_lobby(lobby);
    assert_eq!(bob.lobby_owner(lobby), bob.user());
    bob.leave_lobby(lobby);
    assert!(network.lobby_members(lobby).is_empty());
    carol.join_lobby(lobby);
    assert_eq!(
        carol.take_lobby_events(),
        [LobbyEvent::Entered {
            lobby,
            result: Err("That Steam lobby is gone: its game has ended.".to_owned())
        }]
    );
}

#[test]
fn each_systems_library_is_found_in_an_sdk() {
    let sdk = temp_folder("each-system");
    for (platform, folder) in [
        (Platform::Windows, "win64"),
        (Platform::MacOS, "osx"),
        (Platform::Linux, "linux64"),
    ] {
        let bin = sdk.join("sdk/redistributable_bin").join(folder);
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(bin.join(platform.library_file_name()), b"library").unwrap();
    }
    let places = [sdk.clone()];
    assert_eq!(
        find_library_for(&places, Platform::Windows),
        Some(sdk.join("sdk/redistributable_bin/win64/steam_api64.dll"))
    );
    assert_eq!(
        find_library_for(&places, Platform::MacOS),
        Some(sdk.join("sdk/redistributable_bin/osx/libsteam_api.dylib"))
    );
    assert_eq!(
        find_library_for(&places, Platform::Linux),
        Some(sdk.join("sdk/redistributable_bin/linux64/libsteam_api.so"))
    );
    let _ = std::fs::remove_dir_all(&sdk);
}
