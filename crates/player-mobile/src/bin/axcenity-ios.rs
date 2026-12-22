//! The program inside an Axcenity game's iOS app (`<Game>.app/<Game>`):
//! `scripts/ios/build-app.sh` builds it for the phone or the simulator and
//! puts the game beside it. On other systems it only says what it is.

fn main() {
    #[cfg(target_os = "ios")]
    if let Err(err) = axcenity_player_mobile::ios::main() {
        eprintln!("the game stopped: {err:#}");
        std::process::exit(1);
    }
    #[cfg(not(target_os = "ios"))]
    {
        eprintln!(
            "axcenity-ios is the program of a game's iOS app: build one with scripts/ios/build-app.sh"
        );
        std::process::exit(2);
    }
}
