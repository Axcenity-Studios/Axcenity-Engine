//! Server Scripts' HTTP requests (`HttpService:Request`, Roblox parity
//! RP-05): `axcenity_fetch` behind the script runtime's `HttpBackend`,
//! with the game's allowlist (`multiplayer.http_allow`). Each room has its
//! own, so the caps are per room; its threads start at the first request.

use axcenity_fetch::{Fetcher, Request, Rules};
use axcenity_script::{HttpBackend, HttpCall, HttpReply};

pub struct FetchBackend {
    rules: Rules,
    fetcher: Option<Fetcher>,
}

impl FetchBackend {
    pub fn new(rules: Rules) -> FetchBackend {
        FetchBackend {
            rules,
            fetcher: None,
        }
    }
}

impl HttpBackend for FetchBackend {
    fn submit(&mut self, id: u64, call: HttpCall) -> Result<(), String> {
        let request = Request {
            method: call.method,
            url: call.url,
            headers: call.headers,
            body: call.body,
        };
        // Refused before any thread starts, if it would be.
        self.rules.check(&request)?;
        let rules = &self.rules;
        self.fetcher
            .get_or_insert_with(|| Fetcher::new(rules.clone()))
            .submit(id, request)
    }

    fn poll(&mut self) -> Vec<(u64, Result<HttpReply, String>)> {
        let Some(fetcher) = &mut self.fetcher else {
            return Vec::new();
        };
        fetcher
            .poll()
            .into_iter()
            .map(|(id, result)| {
                (
                    id,
                    result.map(|response| HttpReply {
                        status: response.status,
                        reason: response.reason,
                        headers: response.headers,
                        body: response.body,
                    }),
                )
            })
            .collect()
    }
}
