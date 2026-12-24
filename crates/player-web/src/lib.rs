//! The Axcenity player in a web page.
//!
//! The page (`web/index.html`) fetches a packed game (`game.axgame`, as
//! Build Game makes) and calls [`start`] with its bytes. The player unpacks
//! it into an in-memory file system (`axcenity_platform::fs`), opens a
//! canvas through winit and draws with the browser's WebGPU through wgpu,
//! the same renderer and shaders as desktop. Luau runs interpreted (no
//! native code generation in a page), compiled with wasi-sdk's C++ library.
//!
//! The player's data folder (`/data`: saves, settings, the player's
//! identity) is kept in the browser: the page passes the files it stored
//! last time to [`start`], and is told of each change to them
//! (`axcenity.keepFile` and `axcenity.forgetFile`, which store them in
//! IndexedDB). Logs aren't kept.

#[cfg(target_arch = "wasm32")]
mod web {
    use std::path::{Component, Path, PathBuf};

    use axcenity_platform::fs;
    use wasm_bindgen::prelude::*;

    /// The folder the page keeps between visits.
    const DATA: &str = "/data";

    #[wasm_bindgen]
    extern "C" {
        /// The page stores `bytes` as the file at `path`.
        #[wasm_bindgen(js_namespace = axcenity, js_name = keepFile, catch)]
        fn keep_file(path: &str, bytes: &[u8]) -> Result<(), JsValue>;
        /// The page forgets the file at `path`.
        #[wasm_bindgen(js_namespace = axcenity, js_name = forgetFile, catch)]
        fn forget_file(path: &str) -> Result<(), JsValue>;
    }

    /// Whether a file at `path` is kept: everything in the data folder but
    /// the logs, which are written line by line and only matter while the
    /// game runs.
    fn is_kept(path: &Path) -> bool {
        path.starts_with(DATA)
            && !path
                .components()
                .any(|part| part == Component::Normal("logs".as_ref()))
    }

    /// Puts back the files the page kept, `[path, bytes]` pairs, and tells
    /// the page of changes from now on. Returns how many came back.
    fn restore_and_keep(kept: &js_sys::Array) -> usize {
        let mut restored = 0;
        for entry in kept.iter() {
            let entry = js_sys::Array::from(&entry);
            let (Some(path), bytes) = (entry.get(0).as_string(), entry.get(1)) else {
                continue;
            };
            let path = PathBuf::from(path);
            if !is_kept(&path) {
                continue;
            }
            let bytes = js_sys::Uint8Array::new(&bytes).to_vec();
            let written = path
                .parent()
                .map_or(Ok(()), fs::create_dir_all)
                .and_then(|()| fs::write(&path, bytes));
            match written {
                Ok(()) => restored += 1,
                Err(err) => log::warn!("could not put back {}: {err}", path.display()),
            }
        }
        fs::keep(DATA, |change| {
            let result = match change {
                fs::Change::Wrote(path, bytes) if is_kept(path) => {
                    keep_file(&path.to_string_lossy(), bytes)
                }
                fs::Change::Removed(path) if is_kept(path) => forget_file(&path.to_string_lossy()),
                _ => Ok(()),
            };
            if let Err(err) = result {
                log::debug!("the page couldn't keep a file: {err:?}");
            }
        });
        restored
    }

    /// Whether the page's device has a touch screen and no mouse: its
    /// touch controls show, as on a phone.
    fn touch_screen() -> bool {
        web_sys::window()
            .and_then(|window| window.match_media("(pointer: coarse)").ok().flatten())
            .is_some_and(|query| query.matches())
    }

    /// Writes log records to the browser's console: warnings and errors,
    /// what the game prints (its scripts' `print`, as on desktop's standard
    /// output), and the engine's other lines with `?verbose`.
    struct Console;

    /// Whether the page asked for the engine's own lines (`?verbose`).
    static VERBOSE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    impl log::Log for Console {
        fn enabled(&self, metadata: &log::Metadata) -> bool {
            metadata.level() <= log::Level::Warn
                || metadata.target() == axcenity_player::GAME_OUTPUT
                || (VERBOSE.load(std::sync::atomic::Ordering::Relaxed)
                    && metadata.level() <= log::Level::Info)
        }

        fn log(&self, record: &log::Record) {
            if !self.enabled(record.metadata()) {
                return;
            }
            let text = if record.target() == axcenity_player::GAME_OUTPUT {
                record.args().to_string()
            } else {
                format!("[{}] {}", record.target(), record.args())
            };
            let text = JsValue::from_str(&text);
            match record.level() {
                log::Level::Error => web_sys::console::error_1(&text),
                log::Level::Warn => web_sys::console::warn_1(&text),
                _ => web_sys::console::log_1(&text),
            }
        }

        fn flush(&self) {}
    }

    static CONSOLE: Console = Console;

    /// The built-in files to fetch from `engine/` beside the page once the
    /// engine is loaded (fonts, materials' maps): the game starts without
    /// them and takes each as it comes ([`engine_file_arrived`]).
    #[wasm_bindgen]
    pub fn engine_files() -> Vec<String> {
        axcenity_player::streamed_files()
            .into_iter()
            .map(str::to_owned)
            .collect()
    }

    /// The page fetched `engine/<path>`.
    #[wasm_bindgen]
    pub fn engine_file_arrived(path: &str, bytes: Vec<u8>) {
        axcenity_platform::streamed::arrive(path, bytes);
    }

    /// Plays the packed game `bytes` in the page, with the data folder's
    /// files the page kept from last time (`kept`, `[path, bytes]` pairs)
    /// and the player's launch options (`arguments`, such as `--join
    /// ws://host:port` from the page's `?join=`).
    /// Doesn't return while the game plays (the browser runs its frames).
    #[wasm_bindgen]
    pub fn start(
        bytes: Vec<u8>,
        verbose: bool,
        kept: js_sys::Array,
        arguments: Vec<String>,
    ) -> Result<(), JsValue> {
        std::panic::set_hook(Box::new(|info| {
            web_sys::console::error_1(&JsValue::from_str(&format!("panic: {info}")));
        }));
        VERBOSE.store(verbose, std::sync::atomic::Ordering::Relaxed);
        if log::set_logger(&CONSOLE).is_ok() {
            // Info for the game's prints; `Console` drops the engine's own.
            log::set_max_level(log::LevelFilter::Info);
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
        let restored = restore_and_keep(&kept);
        if restored > 0 {
            log::info!("put back {restored} saved files");
        }
        axcenity_player::set_touch_screen(touch_screen());
        axcenity_player::run(axcenity_player::Launch {
            arguments: arguments.into_iter().map(Into::into).collect(),
            game: Some(axcenity_player::Game::Bytes(bytes)),
            event_loop: None,
            safe_area: None,
        })
        .map_err(|err| JsValue::from_str(&format!("{err:#}")))
    }
}
