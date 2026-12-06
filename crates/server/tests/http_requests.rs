//! Roblox parity RP-05 on a real server: a server Script's HTTP request to
//! a host in the game's allowlist is answered, one to a name that resolves
//! to this machine is refused, and both are kept as Shield evidence.

mod common;

use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

use common::{copy_folder, example, scratch, server_with};

/// A back end on this machine that answers every request with `body`.
fn back_end(body: &'static str) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            let mut chunk = [0u8; 4096];
            let _ = stream.read(&mut chunk);
            let _ = stream.write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .as_bytes(),
            );
        }
    });
    port
}

#[test]
fn a_server_script_reaches_an_allowed_host_and_nothing_else() {
    let port = back_end("the back end says hi");
    let folder = scratch("http-requests");
    let game = folder.join("game");
    copy_folder(std::path::Path::new(&example("part")), &game);
    // The allowlist names the back end by its IP, which may be private,
    // and this machine by name, which never may.
    std::fs::write(
        game.join("axcenity.json"),
        format!(
            r#"{{ "name": "Hello Part", "format_version": 6, "multiplayer": {{ "http_allow": ["http://127.0.0.1:{port}", "http://localhost:{port}"] }} }}"#
        ),
    )
    .unwrap();
    std::fs::write(
        game.join("scripts/Script.server.lua"),
        format!(
            r#"
local http = game:GetService("HttpService")
print("[HTTPTEST] allowed:", http:Get("http://127.0.0.1:{port}/hello?key=secret"))
print("[HTTPTEST] by name:", pcall(http.Get, http, "http://localhost:{port}/hello"))
print("[HTTPTEST] elsewhere:", pcall(http.Get, http, "https://example.com/"))
"#
        ),
    )
    .unwrap();
    let run = server_with(game.to_str().unwrap(), 0, &[], &[]);
    let said = run.wait_for_all(
        &[
            "[HTTPTEST] allowed:\tthe back end says hi",
            "[HTTPTEST] by name:\tfalse",
            "[HTTPTEST] elsewhere:\tfalse",
            "Scripts may send HTTP requests to:",
        ],
        30,
    );
    let line = |text: &str| {
        said.iter()
            .find(|line| line.contains(text))
            .unwrap()
            .clone()
    };
    assert!(
        line("[HTTPTEST] by name:").contains("private address"),
        "{said:?}"
    );
    assert!(
        line("[HTTPTEST] elsewhere:").contains("allowlist"),
        "{said:?}"
    );
    // Kept as Shield evidence, without the query's key.
    let evidence = said
        .iter()
        .find_map(|line| line.split("Shield evidence goes to ").nth(1))
        .map(|path| std::path::PathBuf::from(path.trim()))
        .expect("the server says where evidence goes");
    let start = Instant::now();
    loop {
        let text = std::fs::read_to_string(&evidence).unwrap_or_default();
        let http: Vec<&str> = text
            .lines()
            .filter(|line| line.contains("shield.script.http"))
            .collect();
        if http.len() >= 3 {
            assert!(http.iter().any(|l| l.contains("/hello: 200")), "{http:?}");
            assert!(
                http.iter()
                    .any(|l| l.contains("refused") || l.contains("failed")),
                "{http:?}"
            );
            assert!(!text.contains("key=secret"), "the query was kept");
            break;
        }
        assert!(
            start.elapsed() < Duration::from_secs(15),
            "no HTTP evidence: {text}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}
