//! A web server for one folder on this computer only, for Play in Browser
//! (browser plan W5): a web build's page must come from a server, as
//! browsers don't run WebAssembly from a file they opened. Plain HTTP on
//! 127.0.0.1, GET and HEAD of the folder's files, nothing else; each
//! request on a thread of its own, so the page's parallel downloads (the
//! engine, the game, `engine/` files) don't wait in line.

use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A folder being served, until this is dropped.
pub struct Served {
    pub address: SocketAddr,
    stop: Arc<AtomicBool>,
}

impl Served {
    /// The page's address: `http://127.0.0.1:<port>/`.
    pub fn url(&self) -> String {
        format!("http://{}/", self.address)
    }
}

impl Drop for Served {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Wakes the listening thread so it sees the stop and lets go.
        let _ = TcpStream::connect(self.address);
    }
}

/// Serves `folder` on a free port of 127.0.0.1 (only this computer can
/// reach it).
pub fn serve(folder: &Path) -> std::io::Result<Served> {
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let address = listener.local_addr()?;
    let stop = Arc::new(AtomicBool::new(false));
    let root = folder.to_path_buf();
    {
        let stop = Arc::clone(&stop);
        std::thread::Builder::new()
            .name("play in browser".to_owned())
            .spawn(move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let Ok(stream) = stream else { continue };
                    let root = root.clone();
                    let _ = std::thread::Builder::new()
                        .name("play in browser request".to_owned())
                        .spawn(move || {
                            let _ = answer(stream, &root);
                        });
                }
            })?;
    }
    Ok(Served { address, stop })
}

/// Reads one request and answers it, then closes the connection.
fn answer(stream: TcpStream, root: &Path) -> std::io::Result<()> {
    stream.set_read_timeout(Some(std::time::Duration::from_secs(10)))?;
    let mut reader = BufReader::new(&stream);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;
    // The headers aren't needed: read past them.
    let mut header = String::new();
    while reader.read_line(&mut header)? > 2 {
        header.clear();
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default();
    let target = parts.next().unwrap_or_default();
    let mut stream = &stream;
    if method != "GET" && method != "HEAD" {
        return respond(
            &mut stream,
            "405 Method Not Allowed",
            "text/plain",
            b"",
            true,
        );
    }
    let Some(path) = file_for(root, target) else {
        return respond(
            &mut stream,
            "404 Not Found",
            "text/plain",
            b"not found",
            true,
        );
    };
    match std::fs::read(&path) {
        Ok(bytes) => respond(
            &mut stream,
            "200 OK",
            content_type(&path),
            &bytes,
            method == "GET",
        ),
        Err(_) => respond(
            &mut stream,
            "404 Not Found",
            "text/plain",
            b"not found",
            true,
        ),
    }
}

fn respond(
    stream: &mut impl Write,
    status: &str,
    content_type: &str,
    body: &[u8],
    with_body: bool,
) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\
         Cache-Control: no-cache\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    if with_body {
        stream.write_all(body)?;
    }
    stream.flush()
}

/// The file a request's target names in `root`: `/` is `index.html`, the
/// query (`?verbose`) is left off, `%20` and the like are decoded, and
/// nothing outside `root` (`..`, an absolute path) is ever named.
fn file_for(root: &Path, target: &str) -> Option<PathBuf> {
    let path = target.split(['?', '#']).next()?;
    let path = decode(path)?;
    let path = path.trim_start_matches('/');
    let path = if path.is_empty() || path.ends_with('/') {
        format!("{path}index.html")
    } else {
        path.to_owned()
    };
    let relative = Path::new(&path);
    if !relative
        .components()
        .all(|component| matches!(component, Component::Normal(_)))
    {
        return None;
    }
    let file = root.join(relative);
    file.is_file().then_some(file)
}

/// `%xx` decoded; `None` for a broken escape or text that isn't UTF-8.
fn decode(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = text.get(index + 1..index + 3)?;
            decoded.push(u8::from_str_radix(hex, 16).ok()?);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).ok()
}

/// What a file is, for the browser: WebAssembly must say so to be compiled
/// as it downloads.
fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|extension| extension.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("wasm") => "application/wasm",
        Some("json") => "application/json",
        Some("txt") => "text/plain; charset=utf-8",
        Some("ttf") => "font/ttf",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("png") => "image/png",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn get(served: &Served, target: &str) -> String {
        let mut stream = TcpStream::connect(served.address).unwrap();
        write!(stream, "GET {target} HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
        let mut text = String::new();
        stream.read_to_string(&mut text).unwrap();
        text
    }

    #[test]
    fn serves_a_folders_files_and_nothing_outside_it() {
        let root = std::env::temp_dir().join(format!("axcenity-web-server-{}", std::process::id()));
        let site = root.join("Web");
        std::fs::create_dir_all(site.join("engine/fonts")).unwrap();
        std::fs::write(site.join("index.html"), "<p>page</p>").unwrap();
        std::fs::write(site.join("engine/fonts/A B.ttf"), "font").unwrap();
        std::fs::write(root.join("secret.txt"), "secret").unwrap();
        let served = serve(&site).unwrap();
        assert!(served.url().starts_with("http://127.0.0.1:"));

        let page = get(&served, "/?verbose");
        assert!(page.starts_with("HTTP/1.1 200 OK"), "{page}");
        assert!(page.contains("Content-Type: text/html"), "{page}");
        assert!(page.ends_with("<p>page</p>"), "{page}");
        let font = get(&served, "/engine/fonts/A%20B.ttf");
        assert!(
            font.contains("font/ttf") && font.ends_with("font"),
            "{font}"
        );
        for outside in ["/../secret.txt", "/%2e%2e/secret.txt", "/missing.js"] {
            let answer = get(&served, outside);
            assert!(answer.starts_with("HTTP/1.1 404"), "{outside}: {answer}");
        }

        drop(served);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn webassembly_says_what_it_is() {
        assert_eq!(content_type(Path::new("pkg/a_bg.wasm")), "application/wasm");
        assert_eq!(
            content_type(Path::new("game.axgame")),
            "application/octet-stream"
        );
    }
}
