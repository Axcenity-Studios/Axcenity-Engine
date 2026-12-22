//! A Hub in memory for tests: the sign-in, `me/`, and cloud projects with
//! the real one's rules (holds earned by uploading, the parent check, the
//! quota), answering through [`Http`] without a network.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::http::{Body, Http, Reply, Request};
use crate::scan::hex;

pub const BASE: &str = "https://hub.test";
pub const TOKEN: &str = "axh_test-token";

#[derive(Default)]
pub struct Project {
    pub name: String,
    /// Each saved state's files: path → (sha256, size).
    pub states: Vec<BTreeMap<String, (String, u64)>>,
}

#[derive(Default)]
pub struct Hub {
    pub approved: bool,
    pub blobs: BTreeMap<String, Vec<u8>>,
    pub held: BTreeSet<String>,
    pub projects: BTreeMap<String, Project>,
    pub quota: u64,
    pub max_file: u64,
    pub uploads: usize,
    pub signed_out: bool,
    /// Before the next commit, another computer saves this state.
    pub sneak_in: Option<BTreeMap<String, (String, u64)>>,
}

#[derive(Clone)]
pub struct FakeHub(pub Arc<Mutex<Hub>>);

impl Default for FakeHub {
    fn default() -> FakeHub {
        FakeHub(Arc::new(Mutex::new(Hub {
            quota: 1 << 30,
            max_file: 1 << 20,
            ..Hub::default()
        })))
    }
}

impl FakeHub {
    pub fn hub(&self) -> std::sync::MutexGuard<'_, Hub> {
        self.0.lock().unwrap()
    }

    /// Another computer saving `files` (path → bytes) as the project's newest
    /// state, uploading what it needs.
    pub fn save_elsewhere(&self, uid: &str, files: &[(&str, &[u8])]) {
        let mut hub = self.hub();
        let mut state = BTreeMap::new();
        for (path, bytes) in files {
            let sha = hex(&Sha256::digest(bytes));
            hub.blobs.insert(sha.clone(), bytes.to_vec());
            hub.held.insert(sha.clone());
            state.insert((*path).to_owned(), (sha, bytes.len() as u64));
        }
        hub.projects.get_mut(uid).unwrap().states.push(state);
    }
}

fn reply(status: u16, body: Value) -> Result<Reply, String> {
    Ok(Reply {
        status,
        body: body.to_string(),
    })
}

fn project_json(uid: &str, project: &Project) -> Value {
    let head = project.states.last();
    json!({
        "uid": uid, "name": project.name, "head": project.states.len(),
        "file_count": head.map_or(0, |s| s.len()),
        "size": head.map_or(0, |s| s.values().map(|(_, n)| n).sum::<u64>()),
        "computer": "", "updated": "2026-12-22T00:00:00Z",
    })
}

impl Http for FakeHub {
    fn send(&self, request: Request<'_>) -> Result<Reply, String> {
        let path = request
            .url
            .strip_prefix(BASE)
            .ok_or("wrong host")?
            .to_owned();
        let body: Value = match &request.body {
            Body::Json(text) => serde_json::from_str(text).unwrap(),
            _ => Value::Null,
        };
        let mut hub = self.hub();
        // Signing in needs no token.
        match (request.method, path.as_str()) {
            ("POST", "/api/v1/editor/sign-in/") => {
                return reply(
                    201,
                    json!({
                        "device_code": "device-secret", "user_code": "BCDF-GHJK",
                        "verification_uri": format!("{BASE}/connect/"),
                        "verification_uri_complete": format!("{BASE}/connect/?code=BCDF-GHJK"),
                        "expires_in": 600, "interval": 5,
                    }),
                );
            }
            ("POST", "/api/v1/editor/sign-in/token/") => {
                return if hub.approved {
                    reply(
                        200,
                        json!({"token": TOKEN, "token_type": "Token", "username": "paul"}),
                    )
                } else {
                    reply(
                        400,
                        json!({"error": "authorization_pending", "message": "Waiting"}),
                    )
                };
            }
            _ => {}
        }
        if hub.signed_out || request.token.map(|t| t.expose()) != Some(TOKEN) {
            return reply(401, json!({"detail": "Invalid token."}));
        }
        let used: u64 = hub.held.iter().map(|sha| hub.blobs[sha].len() as u64).sum();
        let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
        match (request.method, parts.as_slice()) {
            ("GET", ["api", "v1", "me"]) => reply(
                200,
                json!({
                    "username": "paul", "name": "Paul", "photo": "", "profile_url": "",
                    "cloud": {"used": used, "quota": hub.quota},
                }),
            ),
            ("DELETE", ["api", "v1", "me"]) => {
                hub.signed_out = true;
                Ok(Reply {
                    status: 204,
                    body: String::new(),
                })
            }
            ("GET", ["api", "v1", "cloud"]) => reply(
                200,
                json!({
                    "used": used, "quota": hub.quota, "max_file": hub.max_file,
                    "project_count": hub.projects.len(), "project_limit": 50,
                    "keep_revisions": 20, "transfer_url": format!("{BASE}/api/v1/cloud/files/"),
                }),
            ),
            ("GET", ["api", "v1", "cloud", "projects"]) => {
                let results: Vec<Value> = hub
                    .projects
                    .iter()
                    .map(|(uid, p)| project_json(uid, p))
                    .collect();
                reply(200, json!({ "results": results }))
            }
            ("POST", ["api", "v1", "cloud", "projects"]) => {
                let uid = format!("00000000-0000-4000-8000-{:012}", hub.projects.len() + 1);
                let project = Project {
                    name: body["name"].as_str().unwrap().to_owned(),
                    states: Vec::new(),
                };
                let json = project_json(&uid, &project);
                hub.projects.insert(uid, project);
                reply(201, json)
            }
            ("GET", ["api", "v1", "cloud", "projects", uid]) => match hub.projects.get(*uid) {
                Some(project) => reply(200, project_json(uid, project)),
                None => reply(404, json!({"detail": "Not found."})),
            },
            ("DELETE", ["api", "v1", "cloud", "projects", uid]) => {
                hub.projects.remove(*uid);
                Ok(Reply {
                    status: 204,
                    body: String::new(),
                })
            }
            ("GET", ["api", "v1", "cloud", "projects", uid, "revisions", number]) => {
                let number: usize = number.parse().unwrap();
                let state = &hub.projects[*uid].states[number - 1];
                let files: Vec<Value> = state
                    .iter()
                    .map(|(path, (sha, size))| json!({"path": path, "sha256": sha, "size": size}))
                    .collect();
                reply(200, json!({ "number": number, "files": files }))
            }
            ("POST", ["api", "v1", "cloud", "projects", uid, "revisions"]) => {
                if let Some(state) = hub.sneak_in.take() {
                    hub.projects.get_mut(*uid).unwrap().states.push(state);
                }
                let head = hub.projects[*uid].states.len() as u64;
                if body["parent"].as_u64() != Some(head) {
                    return reply(
                        409,
                        json!({"error": "conflict", "message": "Conflict", "head": head}),
                    );
                }
                let mut state = BTreeMap::new();
                for file in body["files"].as_array().unwrap() {
                    let sha = file["sha256"].as_str().unwrap().to_owned();
                    if !hub.held.contains(&sha) {
                        return reply(
                            400,
                            json!({"error": "missing_files", "message": "Upload first"}),
                        );
                    }
                    state.insert(
                        file["path"].as_str().unwrap().to_owned(),
                        (sha, file["size"].as_u64().unwrap()),
                    );
                }
                let project = hub.projects.get_mut(*uid).unwrap();
                project.states.push(state);
                reply(201, json!({ "number": project.states.len() }))
            }
            ("POST", ["api", "v1", "cloud", "files", "missing"]) => {
                let missing: Vec<&str> = body["sha256"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(Value::as_str)
                    .filter(|sha| !hub.held.contains(*sha))
                    .collect();
                reply(200, json!({ "missing": missing }))
            }
            ("PUT", ["api", "v1", "cloud", "files", sha]) => {
                let Body::File(file) = &request.body else {
                    return Err("no body".into());
                };
                let bytes = std::fs::read(file).map_err(|e| e.to_string())?;
                if hex(&Sha256::digest(&bytes)) != *sha {
                    return reply(
                        400,
                        json!({"error": "hash_mismatch", "message": "Mismatch"}),
                    );
                }
                if used + bytes.len() as u64 > hub.quota {
                    return reply(
                        507,
                        json!({"error": "quota", "message": "Full", "used": used, "quota": hub.quota}),
                    );
                }
                hub.uploads += 1;
                hub.blobs.insert((*sha).to_owned(), bytes);
                hub.held.insert((*sha).to_owned());
                reply(201, json!({}))
            }
            ("GET", ["api", "v1", "cloud", "files", sha]) => {
                if !hub.held.contains(*sha) {
                    return reply(404, json!({"detail": "Not found."}));
                }
                std::fs::write(request.save_to.unwrap(), &hub.blobs[*sha])
                    .map_err(|e| e.to_string())?;
                Ok(Reply {
                    status: 200,
                    body: String::new(),
                })
            }
            _ => reply(
                404,
                json!({"detail": format!("no route {} {path}", request.method)}),
            ),
        }
    }
}
