//! RP-05's checks: the allowlist, which addresses are public, a request to
//! an allowed host answered, and every way out refused: a name that
//! resolves to this machine, a redirect to a private address, an
//! oversized answer, too many at once or a minute, and forbidden headers.

use std::io::{Read, Write};
use std::net::{IpAddr, TcpListener};
use std::time::{Duration, Instant};

use super::*;

/// A one-route HTTP server on this machine: each connection gets
/// `answer(request text)`; what it asked is sent back on the channel.
fn serve(
    answer: impl Fn(&str) -> Vec<u8> + Send + 'static,
) -> (u16, std::sync::mpsc::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let (asked, heard) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            let mut request = Vec::new();
            let mut chunk = [0u8; 4096];
            while let Ok(n) = stream.read(&mut chunk) {
                if n == 0 {
                    break;
                }
                request.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&request);
                if let Some(end) = text.find("\r\n\r\n") {
                    let length = text
                        .lines()
                        .find_map(|line| {
                            line.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|n| n.trim().parse::<usize>().unwrap_or(0))
                        })
                        .unwrap_or(0);
                    if request.len() >= end + 4 + length {
                        break;
                    }
                }
            }
            let text = String::from_utf8_lossy(&request).into_owned();
            let _ = stream.write_all(&answer(&text));
            let _ = asked.send(text);
        }
    });
    (port, heard)
}

fn ok(body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nX-Reply: yes\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

fn wait(fetcher: &mut Fetcher) -> Vec<(u64, Result<Response, String>)> {
    let start = Instant::now();
    loop {
        let done = fetcher.poll();
        if !done.is_empty() {
            return done;
        }
        assert!(start.elapsed() < Duration::from_secs(15), "no answer");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn get(url: &str) -> Request {
    Request {
        method: "GET".to_owned(),
        url: url.to_owned(),
        ..Request::default()
    }
}

#[test]
fn the_allowlist_lets_through_only_what_it_names() {
    let rules = Rules::parse(&[
        "api.example.com",
        "*.hooks.example.org",
        "https://cdn.example.net:8443/",
        "http://plain.example.com",
        "203.0.113.9",
        "[2001:db8::1]:9000",
    ])
    .unwrap();
    let allowed = [
        "https://api.example.com/v1/scores?x=1",
        "https://API.Example.com",
        "https://a.hooks.example.org/x",
        "https://a.b.hooks.example.org/",
        "https://cdn.example.net:8443/file",
        "http://plain.example.com/",
        "https://plain.example.com/",
        "https://203.0.113.9/",
        "https://[2001:db8::1]:9000/",
    ];
    for url in allowed {
        assert!(
            rules.check_url(url).is_ok(),
            "{url}: {:?}",
            rules.check_url(url)
        );
    }
    let refused = [
        "http://api.example.com/",           // plain HTTP not named
        "https://api.example.com:8080/",     // another port
        "https://evil.com/api.example.com",  // the path doesn't count
        "https://api.example.com.evil.com/", // nor a longer name
        "https://hooks.example.org/",        // a wildcard is subdomains only
        "https://xhooks.example.org/",
        "https://cdn.example.net/", // its port was named
        "https://user@api.example.com/",
        "https://api.example.com@evil.com/",
        "ftp://api.example.com/",
        "api.example.com",
        "https://203.0.113.10/",
        "https://api.example.com/a b",
    ];
    for url in refused {
        assert!(rules.check_url(url).is_err(), "{url} got through");
    }
    for bad in [
        "",
        "*",
        "*.com",
        "a.*.com",
        "example.com/path",
        "user@example.com",
        "example.com:0",
        "example.com:99999",
    ] {
        assert!(Rules::parse(&[bad]).is_err(), "`{bad}` parsed");
    }
    let empty = Rules::parse::<&str>(&[]).unwrap();
    assert!(
        empty
            .check_url("https://api.example.com/")
            .unwrap_err()
            .contains("empty")
    );
    // Only a named IP may be private.
    let lan = Rules::parse(&["http://192.168.1.20:8080", "nas.local"]).unwrap();
    assert!(lan.private_ok("192.168.1.20"));
    assert!(!lan.private_ok("nas.local"));
    assert!(!lan.private_ok("192.168.1.21"));
}

#[test]
fn only_public_addresses_are_public() {
    let public = [
        "1.1.1.1",
        "8.8.8.8",
        "93.184.216.34",
        "2606:4700::1111",
        "::ffff:1.1.1.1",
    ];
    for ip in public {
        assert!(is_public(ip.parse().unwrap()), "{ip}");
    }
    let private = [
        "0.0.0.0",
        "10.1.2.3",
        "127.0.0.1",
        "127.8.8.8",
        "100.64.0.1",
        "169.254.169.254",
        "172.16.0.1",
        "172.31.255.255",
        "192.168.1.1",
        "192.0.2.1",
        "198.18.0.1",
        "224.0.0.1",
        "255.255.255.255",
        "::",
        "::1",
        "fc00::1",
        "fd12:3456::1",
        "fe80::1",
        "ff02::1",
        "2001:db8::1",
        "::ffff:127.0.0.1",
        "::ffff:169.254.169.254",
        "::127.0.0.1",
        "64:ff9b::a9fe:a9fe",
        "2002:7f00:1::",
        "2001::1",
    ];
    for ip in private {
        let ip: IpAddr = ip.parse().unwrap();
        assert!(!is_public(ip), "{ip}");
    }
}

#[test]
fn an_allowed_host_is_answered_with_its_status_headers_and_body() {
    let (port, heard) = serve(|_| ok("hello from the back end"));
    let rules = Rules::parse(&[format!("http://127.0.0.1:{port}")]).unwrap();
    let mut fetcher = Fetcher::new(rules);
    fetcher
        .submit(
            1,
            Request {
                method: "POST".to_owned(),
                url: format!("http://127.0.0.1:{port}/scores"),
                headers: vec![
                    ("Content-Type".to_owned(), "application/json".to_owned()),
                    ("X-Game".to_owned(), "castle".to_owned()),
                ],
                body: br#"{"score":10}"#.to_vec(),
            },
        )
        .unwrap();
    let done = wait(&mut fetcher);
    let (id, response) = &done[0];
    assert_eq!(*id, 1);
    let response = response.as_ref().unwrap();
    assert_eq!(response.status, 200);
    assert!(response.success());
    assert_eq!(response.body, b"hello from the back end");
    assert!(
        response
            .headers
            .iter()
            .any(|(n, v)| n == "x-reply" && v == "yes")
    );
    let asked = heard.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(asked.starts_with("POST /scores HTTP/1.1"), "{asked}");
    assert!(
        asked.contains("x-game: castle") || asked.contains("X-Game: castle"),
        "{asked}"
    );
    assert!(asked.contains("Axcenity-Server/"), "{asked}");
    assert!(asked.ends_with(r#"{"score":10}"#), "{asked}");
    assert_eq!(fetcher.in_flight(), 0);
}

#[test]
fn a_name_that_resolves_to_this_machine_is_refused() {
    let (port, heard) = serve(|_| ok("secret"));
    // The allowlist names it, but by a name: never a private address.
    let rules = Rules::parse(&[format!("http://localhost:{port}")]).unwrap();
    let mut fetcher = Fetcher::new(rules);
    fetcher
        .submit(1, get(&format!("http://localhost:{port}/")))
        .unwrap();
    let done = wait(&mut fetcher);
    let err = done[0].1.as_ref().unwrap_err();
    assert!(err.contains("private address"), "{err}");
    assert!(
        heard.recv_timeout(Duration::from_millis(300)).is_err(),
        "it was reached"
    );
}

#[test]
fn a_redirect_comes_back_to_the_script_and_is_never_followed() {
    let (inside, heard_inside) = serve(|_| ok("internal"));
    let (port, _) = serve(move |_| {
        format!(
            "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:{inside}/admin\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
        )
        .into_bytes()
    });
    let rules = Rules::parse(&[format!("http://127.0.0.1:{port}")]).unwrap();
    let mut fetcher = Fetcher::new(rules);
    fetcher
        .submit(1, get(&format!("http://127.0.0.1:{port}/go")))
        .unwrap();
    let done = wait(&mut fetcher);
    let response = done[0].1.as_ref().unwrap();
    assert_eq!(response.status, 302);
    assert!(!response.success());
    assert!(
        heard_inside
            .recv_timeout(Duration::from_millis(300))
            .is_err(),
        "it followed"
    );
}

#[test]
fn an_answer_over_the_cap_is_an_error() {
    let (port, _) = serve(|_| {
        let body = vec![b'x'; MAX_RESPONSE_BYTES + 10];
        let mut answer = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .into_bytes();
        answer.extend(body);
        answer
    });
    let rules = Rules::parse(&[format!("http://127.0.0.1:{port}")]).unwrap();
    let mut fetcher = Fetcher::new(rules);
    fetcher
        .submit(1, get(&format!("http://127.0.0.1:{port}/big")))
        .unwrap();
    let done = wait(&mut fetcher);
    let err = done[0].1.as_ref().unwrap_err();
    assert!(err.contains("over"), "{err}");
}

#[test]
fn bad_requests_and_too_many_are_refused_before_they_go() {
    let (port, _) = serve(|_| {
        std::thread::sleep(Duration::from_millis(300));
        ok("slow")
    });
    let base = format!("http://127.0.0.1:{port}");
    let rules = Rules::parse(std::slice::from_ref(&base)).unwrap();
    let mut fetcher = Fetcher::new(rules);
    let with = |method: &str, headers: &[(&str, &str)], body: &[u8]| Request {
        method: method.to_owned(),
        url: format!("{base}/"),
        headers: headers
            .iter()
            .map(|(n, v)| ((*n).to_owned(), (*v).to_owned()))
            .collect(),
        body: body.to_vec(),
    };
    let refusals = [
        with("CONNECT", &[], b""),
        with("GET", &[], b"body"),
        with("GET", &[("Host", "internal")], b""),
        with("GET", &[("Proxy-Authorization", "x")], b""),
        with("GET", &[("X-Fine", "a\r\nInjected: yes")], b""),
        with("GET", &[("Bad Name", "x")], b""),
        with("POST", &[], &vec![0; MAX_REQUEST_BYTES + 1]),
    ];
    for request in refusals {
        assert!(
            fetcher.submit(9, request.clone()).is_err(),
            "{request:?} went"
        );
    }
    assert_eq!(fetcher.in_flight(), 0);
    fetcher.set_limits(2, 3);
    fetcher.submit(1, get(&format!("{base}/"))).unwrap();
    fetcher.submit(2, get(&format!("{base}/"))).unwrap();
    let busy = fetcher.submit(3, get(&format!("{base}/"))).unwrap_err();
    assert!(busy.contains("going already"), "{busy}");
    let mut finished = 0;
    while finished < 2 {
        finished += wait(&mut fetcher).len();
    }
    fetcher.submit(3, get(&format!("{base}/"))).unwrap();
    let minute = fetcher.submit(4, get(&format!("{base}/"))).unwrap_err();
    assert!(minute.contains("last minute"), "{minute}");
}
