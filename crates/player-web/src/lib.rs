//! The Axcenity player in a web page (proof of concept).
//!
//! The page (`web/index.html`) fetches a packed game (`game.axgame`, as
//! Build Game makes) and calls [`start`] with its bytes. The player unpacks
//! it into an in-memory file system (`axcenity_platform::fs`), opens a
//! canvas through winit and draws with the browser's WebGPU through wgpu,
//! the same renderer and shaders as desktop. Luau runs interpreted (no
//! native code generation in a page), compiled with wasi-sdk's C++ library.

#[cfg(target_arch = "wasm32")]
mod web {
    use std::path::PathBuf;

    use wasm_bindgen::prelude::*;

    /// Writes log records to the browser's console.
    struct Console;

    impl log::Log for Console {
        fn enabled(&self, metadata: &log::Metadata) -> bool {
            metadata.level() <= log::max_level()
        }

        fn log(&self, record: &log::Record) {
            if !self.enabled(record.metadata()) {
                return;
            }
            let text = JsValue::from_str(&format!("[{}] {}", record.target(), record.args()));
            match record.level() {
                log::Level::Error => web_sys::console::error_1(&text),
                log::Level::Warn => web_sys::console::warn_1(&text),
                _ => web_sys::console::log_1(&text),
            }
        }

        fn flush(&self) {}
    }

    static CONSOLE: Console = Console;

    /// Plays the packed game `bytes` in the page. Doesn't return while the
    /// game plays (the browser runs its frames).
    #[wasm_bindgen]
    pub fn start(bytes: Vec<u8>, verbose: bool) -> Result<(), JsValue> {
        std::panic::set_hook(Box::new(|info| {
            web_sys::console::error_1(&JsValue::from_str(&format!("panic: {info}")));
        }));
        if log::set_logger(&CONSOLE).is_ok() {
            log::set_max_level(if verbose {
                log::LevelFilter::Info
            } else {
                log::LevelFilter::Warn
            });
        }
        axcenity_platform::set_clock(|| {
            std::time::Duration::from_secs_f64(js_sys::Date::now() / 1000.0)
        });
        // The page's in-memory folders: the game is unpacked into temp,
        // saves and logs go to data. They last as long as the page.
        axcenity_platform::set_host_folders(axcenity_platform::HostFolders {
            data: Some(PathBuf::from("/data")),
            cache: Some(PathBuf::from("/cache")),
            temp: Some(PathBuf::from("/tmp")),
        });
        axcenity_player::run(axcenity_player::Launch {
            arguments: Vec::new(),
            game: Some(axcenity_player::Game::Bytes(bytes)),
            event_loop: None,
            safe_area: None,
        })
        .map_err(|err| JsValue::from_str(&format!("{err:#}")))
    }
}
